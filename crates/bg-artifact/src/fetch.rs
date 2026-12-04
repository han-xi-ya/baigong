//! Fetch:版本列表 + 下载(摘要双核:GitHub digest / 官网 sha1 清单;镜像回退)。
//! 生产路径 = tokio::task::spawn_blocking 包 ureq(系统 schannel TLS,无 OpenSSL 负担)。

use std::io::{Read, Write};
use std::path::Path;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use serde::Deserialize;
use sha1::Sha1;
use sha2::Sha256;

use crate::spec::{Source, Spec};
use crate::{Error, Result};

/// 上游发布条目(归一化后;GitHub/Site 两核都折到这里)。
#[derive(Debug, Clone, Default, serde::Serialize, Deserialize)]
pub struct Release {
    /// 比较/展示之外的**归一化版本号**:GitHub tag 剥掉前导 `v` 的形态
    /// (`versioncmp` 的输入,亦是资产选型的键)。比较行为与改动前逐字一致。
    pub version: String,
    /// 上游 tag **原值**(GitHub `tag_name` 逐字保留)。
    /// 空串 = 上游没有 tag 概念(官网下载页解析、导入兜底行),
    /// **不拿 version 冒充**——版本表"直显原 tag,不剥 v"的判据是
    /// hanxi `frontend/src/components/managed/ManagedVersionPanel.vue:268-270`,
    /// 而 tag 前缀本就不统一(RustDesk 无 `v`、SubnetDesk 有,
    /// hanxi `docs/TROUBLESHOOTING.md:684`)。
    #[serde(default)]
    pub tag: String,
    pub pre_release: bool,
    pub published_at: Option<String>,
    pub assets: Vec<Asset>,
    /// 正文(变更点,雷达详情用)
    pub notes: Option<String>,
}

impl Release {
    /// `tag` 是否带前导 `v` —— [`crate::releaseinfo::release_url`] 的还原开关
    /// (它要求显式给出前缀档,注释点名"绝不猜",`releaseinfo.rs:522-527`)。
    ///
    /// 判据是**逐字关系** `tag == "v" + version`(落成 strip_prefix 比对),不是
    /// "tag 以 v 开头":后者会把 `V1.2.3`(大写 V,fetch 只剥小写 v)当成小写档,
    /// 而 `release_url` 内部防御性剥 `v`/`V`(`releaseinfo.rs:543`)会把大写形态摊平成
    /// `1.2.3`,拼出不存在的地址。判 false 时调用方仍拿 version 试拼,再回验结果是否
    /// 以原 tag 结尾(见 `crates/bg-app/src/host_view.rs`),回验不过一律发 null。
    /// `tag` 为空(无 tag 概念)→ false。
    pub fn tag_had_v(&self) -> bool {
        !self.tag.is_empty() && self.tag.strip_prefix('v') == Some(self.version.as_str())
    }
}

#[derive(Debug, Clone, serde::Serialize, Deserialize)]
pub struct Asset {
    pub name: String,
    pub url: String,
    /// 浏览器直链(GitHub browser_download_url;镜像前缀替换作用于它)
    pub browser: Option<String>,
    pub size: Option<u64>,
    /// 摘要 `algo:hex`(GitHub `digest` 原样;官网清单标 "sha1:");无=下载不核
    pub digest: Option<String>,
}

const CACHE_TTL: Duration = Duration::from_secs(600); // 10min(hanxi 同值,防匿名限流)
const HTTP_TIMEOUT_SECS: u64 = 12;
/// 下载的单次读空闲上限(不是总时长):链路仍在动就继续,卡死 120s 才判失败。
const DOWNLOAD_READ_IDLE_SECS: u64 = 120;

/// GitHub API 候选前缀:直连优先,镜像逐个回退(hanxi airsnip/markeron 同组)。
const API_BASES: &[&str] = &[
    "https://api.github.com",
    "https://ghfast.top/https://api.github.com",
    "https://gh-proxy.com/https://api.github.com",
    "https://ghproxy.net/https://api.github.com",
];

/// 资产下载镜像前缀。**与 API_BASES 是两套语义**:
/// 列表走 API 域名替换;下载直链只能在原 URL 前面加代理前缀。
/// 混用会拼出 `ghproxy.net/https://api.github.com/github.com/...` 这种废 URL(实测踩过)。
const ASSET_MIRRORS: &[&str] = &[
    "https://ghfast.top/",
    "https://gh-proxy.com/",
    "https://ghproxy.net/",
];

type ListCache = std::collections::HashMap<String, (Instant, Vec<Release>)>;

static LIST_CACHE: LazyLock<Mutex<ListCache>> = LazyLock::new(|| Mutex::new(Default::default()));

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    url: String,
    #[serde(default)]
    browser_download_url: Option<String>,
    #[serde(default)]
    size: Option<u64>,
    #[serde(default)]
    digest: Option<String>,
}

/// 拉版本列表(命中 TTL 缓存不回源);按 versioncmp 降序。
pub async fn releases(source: &Source) -> Result<Vec<Release>> {
    let src = source.clone();
    tokio::task::spawn_blocking(move || releases_blocking(&src, true))
        .await
        .map_err(|e| Error::Fetch {
            url: String::new(),
            reason: format!("blocking join: {e}"),
        })?
}

/// **下限闸的列表层出局**:低于 `spec.min_version` 的 release 从结果列表整体剔除。
///
/// 落点选在**列表层**(取完列表、进任何消费面之前)而不是逐消费点,是照抄 hanxi 的
/// 出局位置:piik 在 `parseReleasesBody` 循环里就 `continue` 掉下限以下的 tag
/// (`version/remote.go:261-263` 的 `versioncmp.Compare(tag, minHostedVersion) < 0`,
/// 常量与「宁拒不猜」理由 `:44-47`),而不是把全量列表发给 UI 再各处分叉隐藏 ——
/// 一个判据写一处,四处消费点(ListRemote/Overview/Install/radar)天然同口径。
/// 比较核复用 [`Spec::below_min_version`](数值分段 + 解析不了即出局,`spec.rs:1326`);
/// `min_version = None` 直通零开销。
///
/// **接线的如实边界**(出处 `spec.rs::min_version` 注释第②条):
/// - **导入链与 Start 链不经过本闸**——hanxi 那两条链本就不查下限
///   (`piik/version/importlocal.go:26-35` 只过布局自检、`piik/service.go:726-746`
///   startOwned 只 resolveActiveVersion)。这是它的缺口,不是百工偷懒,别"顺手"补成全链硬闸;
/// - 下载原语(`download_to`/`download_blocking`)同样不查:闸管"进不进列表",
///   链上拿到什么版本就下什么版本;
/// - 出局不静默:计数打 `tracing::debug` 留痕,对用户的话术走 §2.1 的 `note` 字段
///   (远端行已整体出局无从标注;本地账本兜底行由 `bg_app::host_view::min_floor_note` 补注)。
pub fn gate_releases(spec: &Spec, list: Vec<Release>) -> Vec<Release> {
    if spec.min_version.is_none() {
        return list;
    }
    let total = list.len();
    let kept: Vec<Release> = list
        .into_iter()
        .filter(|r| !spec.below_min_version(&r.version))
        .collect();
    if kept.len() < total {
        tracing::debug!(
            module = spec.id,
            floor = spec.min_version.as_deref().unwrap_or_default(),
            dropped = total - kept.len(),
            "下限闸出局(列表层,hanxi piik remote.go:261-263 同位)"
        );
    }
    kept
}

/// 源拉取闭包(每源型一个具体实现;统一签名)。
type Fetcher = Box<dyn FnOnce() -> Result<Vec<Release>> + Send>;

/// 同步核心(Github=API+镜像;Site=下载页+校验清单)。
pub fn releases_blocking(source: &Source, use_cache: bool) -> Result<Vec<Release>> {
    let (key, fetcher): (String, Fetcher) = match source {
        Source::Github { owner, name } => (
            format!("github:{owner}/{name}"),
            Box::new(fetch_github(owner.clone(), name.clone())),
        ),
        Source::Site {
            feed_url,
            manifest_url,
        } => (
            format!("site:{feed_url}"),
            Box::new(fetch_site(feed_url.clone(), manifest_url.clone())),
        ),
        Source::Channels { .. } => {
            // 多通道合并**刻意不提前造**:现无模块使用(openidea 实证为单仓库
            // prerelease 形态,见 crates/bg-modules/src/openidea/spec.rs 头注)。
            // 首个真需要通道的模块(guoheview 型 stable/beta 分渠道)开工时,
            // 按其已实证协议接线,而不是现在猜一套合并语义。
            return Err(Error::Fetch {
                url: String::new(),
                reason: "Source::Channels 未接线(暂无模块使用)".into(),
            });
        }
        Source::None => {
            return Err(Error::Fetch {
                url: String::new(),
                reason: "该模块无版本面(Source::None),不该被取列表".into(),
            })
        }
    };
    if use_cache {
        if let Some((at, list)) = LIST_CACHE.lock().unwrap().get(&key) {
            if at.elapsed() < CACHE_TTL {
                return Ok(list.clone());
            }
        }
    }
    let list = fetcher()?;
    LIST_CACHE
        .lock()
        .unwrap()
        .insert(key, (Instant::now(), list.clone()));
    Ok(list)
}

fn fetch_github(owner: String, name: String) -> impl FnOnce() -> Result<Vec<Release>> + Send {
    move || {
        let path = format!("/repos/{owner}/{name}/releases?per_page=100");
        let mut last = String::from("no bases");
        for base in API_BASES {
            let url = format!("{base}{path}");
            match get_bytes(&url) {
                Ok(body) => {
                    let mut list = parse_releases_body(&body)?;
                    sort_releases(&mut list);
                    return Ok(list);
                }
                Err(e) => last = format!("{url}: {e}"),
            }
        }
        Err(Error::Fetch {
            url: path,
            reason: format!("all mirrors failed, last={last}"),
        })
    }
}

fn fetch_site(
    feed_url: String,
    manifest_url: Option<String>,
) -> impl FnOnce() -> Result<Vec<Release>> + Send {
    move || {
        let page = String::from_utf8_lossy(&get_bytes(&feed_url).map_err(|e| Error::Fetch {
            url: feed_url.clone(),
            reason: e,
        })?)
        .into_owned();
        // 清单尽力而为:缺了只影响摘要核,不影响列表(hanxi 同纪律)
        let manifest = manifest_url
            .as_deref()
            .and_then(|u| get_bytes(u).ok())
            .and_then(|b| String::from_utf8(b).ok());
        Ok(parse_site_page(&page, manifest.as_deref(), "x64"))
    }
}

/// 版本降序(解析无效串的排最后)。
pub fn sort_releases(list: &mut [Release]) {
    list.sort_by(|a, b| {
        super::versioncmp::Version::parse(&b.version)
            .cmp(&super::versioncmp::Version::parse(&a.version))
    });
}

/// 解析 GitHub releases JSON 体(纯函数;fixture 平移判据在此)。
pub fn parse_releases_body(body: &[u8]) -> Result<Vec<Release>> {
    let raw: Vec<GhRelease> = serde_json::from_slice(body).map_err(|e| Error::Fetch {
        url: "<body>".into(),
        reason: e.to_string(),
    })?;
    Ok(raw
        .into_iter()
        .filter(|r| !r.draft)
        .map(|r| Release {
            // 归一化值(比较用)与原 tag(展示/链接用)并存:改造前只留前者,
            // 原值从此处开始不丢(版本表 tag 列与逐版 Release 链接的依赖点)。
            version: r.tag_name.trim_start_matches('v').to_string(),
            tag: r.tag_name,
            pre_release: r.prerelease,
            published_at: r.published_at,
            notes: r.body,
            assets: r
                .assets
                .into_iter()
                .map(|a| Asset {
                    name: a.name,
                    browser: a.browser_download_url,
                    url: a.url,
                    size: a.size,
                    digest: a.digest.filter(|d| d.contains(':')),
                })
                .collect(),
        })
        .collect())
}

/// 官网下载页 → 版本列表(归档链接扫描 + sha1 清单核摘要;snipaste 型)。
/// 纯函数对(页 HTML, 清单文本);fixture 判据。name_pat=小写包含闸("x64")。
pub fn parse_site_page(page: &str, manifest: Option<&str>, name_pat: &str) -> Vec<Release> {
    // 1) 清单索引:文件名(小写)→ sha1
    let mut sha1s: std::collections::HashMap<String, String> = Default::default();
    if let Some(m) = manifest {
        for line in m.lines() {
            // "<40hex> [*]文件名"(hanxi sha1EntryRe 同形)
            let mut it = line.split([' ', '\t']);
            if let (Some(h), Some(n)) = (it.next(), it.next()) {
                if h.len() == 40 && h.bytes().all(|c| c.is_ascii_hexdigit()) {
                    sha1s.insert(
                        n.trim_start_matches('*').trim().to_lowercase(),
                        h.to_lowercase(),
                    );
                }
            }
        }
    }
    // 2) 扫 href 值(无 regex):含 /archives/ 且 .zip 结尾 + name_pat 闸;同版本留首个
    let mut seen: std::collections::HashMap<String, Release> = Default::default();
    for href in hrefs(page) {
        let Some(pos) = href.find("/archives/") else {
            continue;
        };
        let name = &href[pos + "/archives/".len()..];
        if name.is_empty() || name.contains('/') {
            continue;
        }
        let lower = name.to_lowercase();
        if !lower.ends_with(".zip") || !lower.contains(name_pat) {
            continue;
        }
        // 版本 = 第一个可解析段;紧随其后的 beta/rc/alpha 标记并入(Snipaste-2.9.2-Beta-x64 → 2.9.2-beta)
        let Some(stem) = lower.strip_suffix(".zip") else {
            continue;
        };
        let toks: Vec<&str> = stem.split('-').collect();
        let Some(iv) = toks
            .iter()
            .position(|t| crate::versioncmp::Version::parse(t).is_some())
        else {
            continue;
        };
        let mut ver = toks[iv].to_string();
        if iv + 1 < toks.len() {
            let nx = toks[iv + 1];
            if nx.starts_with("beta") || nx.starts_with("rc") || nx.starts_with("alpha") {
                ver.push('-');
                ver.push_str(nx);
            }
        }
        // URL 用页内 href 原样(域名不写死:引擎通用)
        let url = href.to_string();
        seen.entry(ver.clone()).or_insert_with(|| Release {
            version: ver,
            // 官网下载页没有 tag 概念:归档文件名(`Snipaste-2.9.2-Beta-x64.zip`)
            // 不是 git tag,拿它当 tag 是假账 → 留空,UI 回落直显 version。
            tag: String::new(),
            pre_release: false,
            published_at: None,
            notes: None,
            assets: vec![Asset {
                name: name.to_string(),
                browser: Some(url.clone()),
                url,
                size: None,
                digest: sha1s.get(&lower).map(|h| format!("sha1:{h}")),
            }],
        });
    }
    let mut list: Vec<Release> = seen.into_values().collect();
    sort_releases(&mut list);
    list
}

/// 页内 href="…" / href='…' 值扫描(简单可靠:逐 quote 配对;无引号 href 跳过)。
fn hrefs(page: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = page;
    while let Some((_, after)) = rest.split_once("href=") {
        rest = after;
        let Some(q) = after
            .as_bytes()
            .first()
            .copied()
            .filter(|c| *c == b'"' || *c == b'\'')
        else {
            continue; // 裸值 href=foo:罕见,跳过(不会误配后续)
        };
        let Some(end) = after[1..].find(q as char) else {
            break;
        };
        out.push(after[1..1 + end].to_string());
        rest = &after[1 + end + 1..];
    }
    out
}

/// 资产下载 URL 候选:直连 → 代理前缀逐个回退(hanxi assetMirrors 同构)。
fn asset_urls(browser_url: &str) -> Vec<String> {
    let mut out = vec![browser_url.to_string()];
    for mirror in ASSET_MIRRORS {
        out.push(format!("{mirror}{browser_url}"));
    }
    out
}

/// 下载到文件 + 摘要增量校验("algo:hex";不符=删半包;断网=半包留 .part)。
pub async fn download_to(url: &str, digest: Option<&str>, dest: &Path) -> Result<()> {
    let url = url.to_string();
    let join_url = url.clone();
    let sha = digest.map(str::to_string);
    let dest = dest.to_path_buf();
    tokio::task::spawn_blocking(move || download_blocking(&url, sha.as_deref(), &dest, |_, _| {}))
        .await
        .map_err(|e| Error::Fetch {
            url: join_url,
            reason: format!("join: {e}"),
        })?
}

/// 带进度回调的同步下载(total 可能 0=未知)。
pub fn download_blocking(
    url: &str,
    digest: Option<&str>,
    dest: &Path,
    mut on_progress: impl FnMut(u64, u64),
) -> Result<()> {
    let mut last_err = String::new();
    for cand in asset_urls(url) {
        match try_download(&cand, digest, dest, &mut on_progress) {
            Ok(()) => return Ok(()),
            // 摘要不符不是镜像能救的,直返
            Err(e @ Error::DigestMismatch { .. }) => return Err(e),
            Err(e) => last_err = format!("{cand}: {e}"),
        }
    }
    Err(Error::Fetch {
        url: url.into(),
        reason: format!("all mirrors failed, last={last_err}"),
    })
}

fn try_download(
    url: &str,
    digest: Option<&str>,
    dest: &Path,
    on_progress: &mut dyn FnMut(u64, u64),
) -> Result<()> {
    let resp = download_agent().get(url).call().map_err(net_err(url))?;
    let total = resp
        .header("content-length")
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0);
    let tmp = dest.with_extension("part");
    let mut file = std::fs::File::create(&tmp).map_err(|e| io_err(&tmp, e))?;
    // 摘要分派:"sha1:…" → Sha1,余(含裸 hex)→ Sha256
    let want = digest.map(|d| match d.split_once(':') {
        Some((algo, hex)) => (algo.to_lowercase(), hex.to_string()),
        None => ("sha256".to_string(), d.to_string()),
    });
    let use_sha1 = want.as_ref().is_some_and(|(a, _)| a == "sha1");
    let mut h256 = <Sha256 as sha2::Digest>::new();
    let mut h1 = <Sha1 as sha1::Digest>::new();
    let mut buf = vec![0u8; 64 * 1024];
    let mut done = 0u64;
    let mut body = resp.into_reader();
    loop {
        let n = body.read(&mut buf).map_err(|e| io_err(&tmp, e))?;
        if n == 0 {
            break;
        }
        if use_sha1 {
            sha1::Digest::update(&mut h1, &buf[..n]);
        } else {
            sha2::Digest::update(&mut h256, &buf[..n]);
        }
        file.write_all(&buf[..n]).map_err(|e| io_err(&tmp, e))?;
        done += n as u64;
        on_progress(done, total);
    }
    drop(file);
    if let Some((_, hex)) = want {
        let got = if use_sha1 {
            format!("{:x}", sha1::Digest::finalize(h1))
        } else {
            format!("{:x}", sha2::Digest::finalize(h256))
        };
        if !got.eq_ignore_ascii_case(&hex) {
            let _ = std::fs::remove_file(&tmp);
            return Err(Error::DigestMismatch { expect: hex, got });
        }
    }
    std::fs::rename(&tmp, dest).map_err(|e| io_err(&tmp, e))?;
    Ok(())
}

/// 落位前的摘要闸:对**磁盘上的包**算一遍并与期望值比。
///
/// 为什么下载链查过还要再查一次:下载链只覆盖"我们下的包";本地导入兜底
/// (以及任何绕过下载链的 archive)必须过同一道闸,否则 `meta.digest` 就成了
/// "声称校验过"的假账。开销 = 一次哈希遍历(几 MB,毫秒级)。
/// 算法分派与 [`try_download`] 同源:`"algo:hex"` 前缀优先,裸 hex 视为 sha256。
pub fn verify_file_digest(path: &Path, digest: &str) -> Result<()> {
    let (algo, hex) = match digest.split_once(':') {
        Some((a, h)) => (a.to_lowercase(), h.to_string()),
        None => ("sha256".to_string(), digest.to_string()),
    };
    let mut file = std::fs::File::open(path).map_err(|e| Error::Io {
        path: path.to_path_buf(),
        source: e,
    })?;
    let mut buf = vec![0u8; 64 * 1024];
    let got = if algo == "sha1" {
        let mut h = <Sha1 as sha1::Digest>::new();
        loop {
            let n = std::io::Read::read(&mut file, &mut buf).map_err(|e| Error::Io {
                path: path.to_path_buf(),
                source: e,
            })?;
            if n == 0 {
                break;
            }
            sha1::Digest::update(&mut h, &buf[..n]);
        }
        format!("{:x}", sha1::Digest::finalize(h))
    } else if algo == "sha256" {
        let mut h = <Sha256 as sha2::Digest>::new();
        loop {
            let n = std::io::Read::read(&mut file, &mut buf).map_err(|e| Error::Io {
                path: path.to_path_buf(),
                source: e,
            })?;
            if n == 0 {
                break;
            }
            sha2::Digest::update(&mut h, &buf[..n]);
        }
        format!("{:x}", sha2::Digest::finalize(h))
    } else {
        // 未知算法 = 无法证明,宁可拒装(hanxi windterm 降级链是显式策略,不是这里)
        return Err(Error::DigestMismatch {
            expect: format!("{algo}:<不支持>"),
            got: String::new(),
        });
    };
    if !got.eq_ignore_ascii_case(&hex) {
        return Err(Error::DigestMismatch { expect: hex, got });
    }
    Ok(())
}

fn get_agent() -> &'static ureq::Agent {
    static AGENT: LazyLock<ureq::Agent> = LazyLock::new(|| {
        ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(HTTP_TIMEOUT_SECS))
            .user_agent(concat!("baigong/", env!("CARGO_PKG_VERSION")))
            .build()
    });
    &AGENT
}

/// 下载专用 agent:**不能用总超时**。`get_agent()` 的 12s 是给 API/列表用的;
/// 套到 10MB 资产上会把每次下载都掐死(实测 frp_0.72.0_windows_amd64.zip 四路全 timeout)。
/// 这里只限"连接超时 + 单次读空闲超时":链路活着就一直下,卡住才断。
fn download_agent() -> &'static ureq::Agent {
    static AGENT: LazyLock<ureq::Agent> = LazyLock::new(|| {
        ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(HTTP_TIMEOUT_SECS))
            .timeout_read(Duration::from_secs(DOWNLOAD_READ_IDLE_SECS))
            .user_agent(concat!("baigong/", env!("CARGO_PKG_VERSION")))
            .build()
    });
    &AGENT
}

fn get_bytes(url: &str) -> std::result::Result<Vec<u8>, String> {
    let mut buf = Vec::new();
    get_agent()
        .get(url)
        .call()
        .map_err(|e| e.to_string())?
        .into_reader()
        .read_to_end(&mut buf)
        .map_err(|e| e.to_string())?;
    Ok(buf)
}

fn net_err(url: &str) -> impl FnOnce(ureq::Error) -> Error + '_ {
    |e| Error::Fetch {
        url: url.into(),
        reason: e.to_string(),
    }
}

fn io_err(path: &Path, e: std::io::Error) -> Error {
    Error::Io {
        path: path.to_path_buf(),
        source: e,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// fixture 平移起点:GitHub releases 响应形状(airsnip 真结构)
    const FIXTURE: &str = r##"[
      {"tag_name":"v1.1.1","prerelease":false,"draft":false,"published_at":"2026-11-20T00:00:00Z",
       "body":"变更点 see CHANGELOG","assets":[
        {"name":"airsnip-v1.1.1-win-x64.exe","url":"https://x/exe","browser_download_url":"https://gh/exe","size":9000000,"digest":"sha256:aaa1"},
        {"name":"airsnip-v1.1.1-win-x64.zip","url":"https://x/zip","browser_download_url":"https://gh/zip","size":5000000,"digest":"sha256:bbb2"},
        {"name":"latest.json","url":"https://x/json","size":400,"digest":null}
       ]},
      {"tag_name":"v1.2.0-rc1","prerelease":true,"draft":false,"assets":[]},
      {"tag_name":"v0.9.0","draft":true,"assets":[]}
    ]"##;

    #[test]
    fn parses_normalizes() {
        let mut list = parse_releases_body(FIXTURE.as_bytes()).unwrap();
        assert_eq!(list.len(), 2, "draft 必须滤掉");
        // parse 保输入序(排序是独立职责)
        assert_eq!(list[0].version, "1.1.1");
        assert_eq!(list[1].version, "1.2.0-rc1");
        assert!(list[1].pre_release);
        assert_eq!(list[0].assets.len(), 3);
        assert_eq!(
            list[0].assets[1].digest.as_deref(),
            Some("sha256:bbb2"),
            "digest 原样保 algo"
        );
        assert_eq!(list[0].assets[2].digest, None, "无 digest 资产保持 None");
        assert_eq!(list[0].assets[1].browser.as_deref(), Some("https://gh/zip"));
        assert_eq!(list[0].notes.as_deref(), Some("变更点 see CHANGELOG"));
        assert_eq!(list[0].tag, "v1.1.1", "原 tag 必须留在结构体里");
        assert!(list[0].tag_had_v());
        sort_releases(&mut list);
        assert_eq!(list[0].version, "1.2.0-rc1", "1.2 数值段 > 1.1");
        assert_eq!(list[1].version, "1.1.1");
    }

    #[test]
    fn site_page_with_sha1_manifest() {
        // hanxi version_test fixture 形:下载页 + sha-1.txt 清单
        let page = r#"<tr><td>2026-08-01</td><td><a href="https://download.snipaste.com/archives/Snipaste-2.11.3-x64.zip">64-bit</a></td></tr>
            <a href="https://download.snipaste.com/archives/Snipaste-2.11.3-x86.zip">32-bit</a>
            <a href="https://download.snipaste.com/archives/Snipaste-2.9.2-Beta-x64.zip">64-bit</a>"#;
        let manifest = "a1b2c3d4e5f60718293a4b5c6d7e8f9012345678 *Snipaste-2.11.3-x64.zip\nffffffffffffffffffffffffffffffffffffffff  Snipaste-2.9.2-Beta-x64.zip\n";
        let list = parse_site_page(page, Some(manifest), "x64");
        assert_eq!(list.len(), 2, "x86 被 name_pat 挡掉");
        assert_eq!(list[0].version, "2.11.3");
        assert_eq!(
            list[0].assets[0].digest.as_deref(),
            Some("sha1:a1b2c3d4e5f60718293a4b5c6d7e8f9012345678")
        );
        assert_eq!(list[1].version, "2.9.2-beta");
        assert!(
            list.iter().all(|r| r.tag.is_empty()),
            "官网归档文件名不是 git tag,不得冒充"
        );
    }

    /// 下载候选必须是"原直链 + 代理前缀",绝不能把 API 域名拼进下载 URL。
    #[test]
    fn mirror_candidates_keep_direct_first() {
        let u = asset_urls("https://github.com/o/r/releases/download/v1/a.zip");
        assert_eq!(u[0], "https://github.com/o/r/releases/download/v1/a.zip");
        assert!(u.len() >= 2 && u[1].contains("ghfast.top"));
        for candidate in &u {
            assert!(
                !candidate.contains("api.github.com"),
                "下载 URL 混进了 API 域名:{candidate}"
            );
            assert!(
                candidate.contains("github.com/o/r/releases/download/v1/a.zip"),
                "原始路径被改写:{candidate}"
            );
        }
    }

    /// tag 原值保留全链(带 v / 不带 v / 导入兜底 / 大写 V / 双 v)。
    /// `version` 口径必须与改造前逐字一致:只 `trim_start_matches('v')`(小写、可重复),
    /// 大写 V 不剥 —— 本测试同时钉住"比较行为不变"。
    #[test]
    fn parses_keeps_original_tag() {
        const FIX: &str = r#"[
          {"tag_name":"v1.1.1","assets":[]},
          {"tag_name":"1.2.3","assets":[]},
          {"tag_name":"imported-3f2a1b9c8d7e","assets":[]},
          {"tag_name":"V2.0.0","assets":[]},
          {"tag_name":"vv3.0.0","assets":[]}
        ]"#;
        let list = parse_releases_body(FIX.as_bytes()).unwrap();
        assert_eq!(
            list.iter().map(|r| r.version.as_str()).collect::<Vec<_>>(),
            // imported-* 首字符不是 v,剥前缀空转;V2.0.0 大写不剥(同改造前)
            ["1.1.1", "1.2.3", "imported-3f2a1b9c8d7e", "V2.0.0", "3.0.0"],
            "version 归一化口径不许因保留 tag 而改变"
        );
        assert_eq!(
            list.iter().map(|r| r.tag.as_str()).collect::<Vec<_>>(),
            [
                "v1.1.1",
                "1.2.3",
                "imported-3f2a1b9c8d7e",
                "V2.0.0",
                "vv3.0.0"
            ],
            "tag 必须是上游原值"
        );
        assert!(list[0].tag_had_v(), "v1.1.1 → 带 v 档");
        assert!(!list[1].tag_had_v(), "无前缀(RustDesk 型)→ 不带 v 档");
        assert!(
            !list[2].tag_had_v(),
            "导入兜底 imported-<hash> 不是 v 前缀形态"
        );
        assert!(
            !list[3].tag_had_v(),
            "大写 V 不是小写剥前缀的产物,不能报\"带 v\""
        );
        assert!(
            !list[4].tag_had_v(),
            "vv3.0.0 还原不回去(version 已剥两个 v),交给调用方回验后发 null"
        );
    }

    /// 旧数据/异形输入不能因新增 tag 字段而反序列化失败。
    #[test]
    fn release_deserializes_without_tag() {
        let r: Release = serde_json::from_str(
            r#"{"version":"1.0.0","pre_release":false,
                "assets":[],"published_at":null,"notes":null}"#,
        )
        .unwrap();
        assert!(r.tag.is_empty(), "缺 tag 键 → 空串(未知,不是猜测)");
        assert!(!r.tag_had_v());
    }
}
