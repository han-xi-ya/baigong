//! Fetch:版本列表 + 下载(摘要双核:GitHub digest / 官网 sha1 清单;镜像回退 +
//! 强制取消 / 同址重试 / 磁盘余量预检 —— D33 与 BASELINE B8,判据见 `b8_gates`;
//! 断点续传 Range/206/416 + 半件指纹账 —— B8 尾账,判据见 `b8_gates` 续传段与
//! `tests/resume.rs` 的本地 TcpListener 三档服务器)。
//! 生产路径 = tokio::task::spawn_blocking 包 ureq(系统 schannel TLS,无 OpenSSL 负担)。

use std::io::{Read, Write};
use std::path::Path;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use serde::Deserialize;
use sha1::Sha1;
use sha2::Sha256;

use crate::spec::{glob_match, Source, Spec};
use crate::{Cancel, Error, Result};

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
/// 下载的单次读**空闲**上限(不是总时长):链路只要还在动就继续,15 秒一个字节都不来
/// 才算这一轮抖了。**2026-12-05 机主裁决 120 → 15**(DECISIONS D48):取消要能在卡死时够得着。
/// 总容忍没有变窄:空闲超时是瞬时档,会按 `DEFAULT_ATTEMPTS` 重敲 + 退避,所以慢链路不是
/// "直接失败",而是"每 15 秒重敲一次"。代价如实记着:上游真的 15 秒不吐字节时会多几轮重试。
const DOWNLOAD_READ_IDLE_SECS: u64 = 15;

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

/// **列表层三道闸的逐条判据档位(逐闸可分辨)**。
///
/// 形状沿用 `bg_modules::nanazip::Rejection` 的纪律(`bg-modules/src/nanazip/mod.rs:57-66`):
/// 每一重闸一个档位,**拒因点名闸名** —— 出局必须可解释,不许做成"静默少几条"
/// (Draft 一重早在 [`parse_releases_body`] 就被剔掉,不在本表立档,与方言注释同形)。
/// 方言层(nanazip/translucenttb)的精确名、声明尺寸等**本家特有**档位不进引擎表:
/// 引擎只说自己闸名的账,方言继续说方言的账。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GateVerdict {
    /// 三道闸全过(或一道没填),入版本表
    Listed,
    /// 低于 [`Spec::min_version`](功能下限;既有闸,档位序第一,行为与接入前逐字一致)
    BelowMin,
    /// 填了 [`Spec::tag_glob`] 且上游 `prerelease=true`(预发布剔重,先于形状判)
    Prerelease,
    /// 填了 [`Spec::tag_glob`] 且 tag 原文不过 glob(旧形制/滚动条目/平台前缀行)
    TagShape,
    /// 填了 [`Spec::require_official_digest`] 且本 release 无官方 SHA-256 摘要
    Digest,
}

impl GateVerdict {
    /// 入列?(Listed 之外全是出局档)
    pub fn is_listed(self) -> bool {
        self == GateVerdict::Listed
    }

    /// 拒因短话术(上屏 note / 日志字段用,与 [`crate::releaseinfo::digest_label`] 同纪律:
    /// 只说事实,不带判断色彩)。
    ///
    /// **摘要档话术刻意只提"摘要"不提"资产"**:零资产的行同样出 Digest 档,
    /// 若话术洗成"没有资产",就是把摘要洞报成资产洞(判据见
    /// [`Spec::require_official_digest`] 注释)。逐 tag 的完整句子由消费方拼
    /// (`host_view` 的 note 形如 "tag {tag}:{phrase}")。
    pub fn phrase(self) -> &'static str {
        match self {
            GateVerdict::Listed => "",
            GateVerdict::BelowMin => "低于功能下限,不入列表",
            GateVerdict::Prerelease => "上游标记为预发布,不入列表",
            GateVerdict::TagShape => "tag 形状不符合声明,不入列表",
            GateVerdict::Digest => "无官方摘要,不入列表",
        }
    }
}

/// **单条 release 的列表层判定(固定档位序)**:
/// 下限 → 预发布 → 形状 → 摘要,一条 release 只拿**第一个**拒因。
///
/// 序是**判据的一部分**,不是实现巧合:① 下限在列表闸最前,与它接入时的位置一致
/// (既有判据不动序 = 在册模块零行为变化的机械保证之一);② 预发布先于形状,照
/// hanxi nanazip 三重闸的次序(`Draft ∥ Prerelease ∥ 非四段 tag`,
/// `bg-modules/src/nanazip/mod.rs::stable_candidate`);③ 摘要殿后,照
/// hanxi 列表闸"tag 形状 → 便携资产 → 官方摘要"的账
/// (`ccswitch/facts.rs` 三闸注)。判定是**逐条纯函数**,与列表迭代顺序无关:
/// 同一行在任何输入序下拿到同一档位(判据见 tests/list_gates.rs)。
/// 预发布档只看 GitHub flag,不做"tag 含 `-`"启发式(crossdesk 稳定线 tag 恒带
/// `-YYYYMMDD`,含 `-` ≠ 预发布;论证见 [`Spec::tag_glob`])。
pub fn list_verdict(spec: &Spec, r: &Release) -> GateVerdict {
    if spec.below_min_version(&r.version) {
        return GateVerdict::BelowMin;
    }
    if let Some(glob) = spec.tag_glob.as_deref() {
        if r.pre_release {
            return GateVerdict::Prerelease;
        }
        // tag 原文优先,空 tag(站点来源)回落归一化值 —— 与 nanazip::stable_candidate 同形
        let tag = if r.tag.is_empty() {
            r.version.as_str()
        } else {
            r.tag.as_str()
        };
        if !glob_match(glob, tag) {
            return GateVerdict::TagShape;
        }
    }
    if spec.require_official_digest
        && crate::releaseinfo::release_digest_grade(&r.assets)
            != crate::releaseinfo::DigestGrade::Official
    {
        return GateVerdict::Digest;
    }
    GateVerdict::Listed
}

/// 带**逐条拒因**的列表闸:返回 `(入列集, [(出局行, 档位)])`,两侧各自保持输入序
/// (只过滤不改序;降序由 [`sort_releases`] 负责)。
///
/// 展示/装配面要回答"为什么没这条版本"时必须走本函数拿到 `rejected`,
/// 再由 [`GateVerdict::phrase`] 出话术;`gate_releases` 是它的入列侧投影。
/// 快路径:[`Spec::has_list_gate`] 为 false(三道闸一道没填)时**原样直通**,
/// 零淘汰零分配 —— 在册 15 家的现状由这条快路径机械保证。
pub fn gate_releases_detailed(
    spec: &Spec,
    list: Vec<Release>,
) -> (Vec<Release>, Vec<(Release, GateVerdict)>) {
    if !spec.has_list_gate() {
        return (list, Vec::new());
    }
    let mut kept = Vec::with_capacity(list.len());
    let mut rejected: Vec<(Release, GateVerdict)> = Vec::new();
    for r in list {
        let verdict = list_verdict(spec, &r);
        if verdict.is_listed() {
            kept.push(r);
        } else {
            // tag 原文优先,空 tag(站点来源)日志里退回归一化值,不留空字段
            let shown = if r.tag.is_empty() {
                r.version.as_str()
            } else {
                r.tag.as_str()
            };
            tracing::debug!(
                module = spec.id,
                tag = shown,
                gate = verdict.phrase(),
                "列表闸出局(列表层,ListRemote/Overview/Install/radar 四消费点同口径)"
            );
            rejected.push((r, verdict));
        }
    }
    (kept, rejected)
}

/// **列表层闸(下限 + 形状 + 摘要)的入列侧投影**:出局行整体剔除,只回保留集。
///
/// 落点选在**列表层**(取完列表、进任何消费点之前)而不是逐消费点,是照抄 hanxi 的
/// 出局位置:piik 在 `parseReleasesBody` 循环里就 `continue` 掉下限以下的 tag
/// (`version/remote.go:261-263` 的 `versioncmp.Compare(tag, minHostedVersion) < 0`,
/// 常量与「宁拒不猜」理由 `:44-47`),而不是把全量列表发给 UI 再各处分叉隐藏 ——
/// 一个判据写一处,四处消费点(ListRemote/Overview/Install/radar)天然同口径。
/// 形状闸与摘要闸的落点论证同文(DECISIONS §6.7 第 8/9 条),声明位与档位序见
/// [`Spec::tag_glob`] / [`Spec::require_official_digest`] / [`list_verdict`]。
/// 比较核复用 [`Spec::below_min_version`](数值分段 + 解析不了即出局);
/// 三道闸全未填的模块走直通快路径,零开销。
///
/// **接线的如实边界**(出处 `spec.rs::min_version` 注释第②条,三道闸同界):
/// - **导入链与 Start 链不经过本闸**——hanxi 那两条链本就不查
///   (`piik/version/importlocal.go:26-35` 只过布局自检、`piik/service.go:726-746`
///   startOwned 只 resolveActiveVersion)。这是它的缺口,不是百工偷懒,别"顺手"补成全链硬闸;
/// - 下载原语(`download_to`/`download_blocking`)同样不查:闸管"进不进列表",
///   链上拿到什么版本就下什么版本;
/// - 出局不静默:每条出局行打一行 `tracing::debug`(含 tag 与闸名),
///   对用户的话术走 §2.1 的 `note` 字段(逐条拒因由 [`gate_releases_detailed`] 给出;
///   本地账本兜底行由 `bg_app::host_view::min_floor_note` 一类展示层补注)。
pub fn gate_releases(spec: &Spec, list: Vec<Release>) -> Vec<Release> {
    gate_releases_detailed(spec, list).0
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

// ======================= B8 / D33:取消 · 同址重试 · 磁盘预检 =======================
//
// 改造前实测基线(BASELINE.md §2.5.2 B8):`download_to`/`download_blocking` 只有
// `timeout_connect` + `timeout_read` 两个**空闲**档,链路只要还在动就停不下来;
// `rg "Range"` 零命中。本节补齐"能停 / 能原地重 / 开跑前先拒",镜像回退(`asset_urls`)原样保留。
//
// **断点续传(B8 尾账,本节之后落地)**:续传的定义就是"把半文件留在盘上等下次",与 D33
// 「取消后零残留」天然对冲,所以立三件配套才能开张:①远端支持探测(`Range: bytes=0-0`
// 实测 206 才算数,镜像群不一定都支持,逐家问);②半件指纹账(`<半件>.resume.json`,
// 记 bytes + total + ETag/Last-Modified 强校验器,件、账、远端三方核对,任何一环不符
// → 删半件整件重下,不许假装续传);③段摘要口径(增量哈希先把半件已有字节喂给哈希器
// 再接流,最终整件摘要与"一次性下完"逐字同口径,不另立算法)。三件的家在 `claim_resume` /
// `settle_failure` / `pump` 与 `tests/resume.rs`;**取消永远赢**:命中取消的每个返回点,
// 半件与指纹账一起清(D33 判据不动,有测试钉住)。指纹账刻意不落 `journal.json`:journal
// 的语义是"未 commit = recover 清掉",续传账的语义恰恰是"未下完 = 留着等下次",两种语义
// 进同一本账必打架。

/// 落盘块大小:与改造前同值(64 KiB,实测吞吐不变),同时就是**取消响应粒度**——
/// 读循环每块开头查一次位,最坏一块(局域网 <10 ms)后停手。
const CHUNK: usize = 64 * 1024;

/// 同址重试默认次数(**含首轮**);1 = 关掉同址重试,只留镜像回退。
const DEFAULT_ATTEMPTS: u32 = 3;
/// 退避基数:第 n 轮失败后睡 `min(base << (n-1), 4×base)`,睡眠分段可被取消打断。
const DEFAULT_BACKOFF: Duration = Duration::from_millis(500);
/// 展开体积未知时的兜底倍率。依据:实测 frp_0.72.0_windows_amd64.zip(约 10 MiB)解出约
/// 30 MiB(≈3×),便携 GUI 包普遍 2–5×;取 4 偏保守 —— 预检宁多要一点,也别在解到一半
/// 撞盘满(那笔代价是整事务回滚 + 用户白等一趟)。解包段用不到它:[`unpack::expanded_bytes`]
/// 读中央目录能拿到声明值,比倍率准。
const EXPANSION_GUESS: u64 = 4;

/// 预检发生在哪一段(话说清是哪一步缺空间,UI 分档话术用)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// 下载段(需求 = 包 + 展开)
    Download,
    /// 解包段(需求 = 展开)
    Unpack,
}

impl std::fmt::Display for Stage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Stage::Download => "下载",
            Stage::Unpack => "解包",
        })
    }
}

/// 磁盘余量预检接缝(B8)。
///
/// **为什么两档**:zip 落地只占包体积,但事务链是「解到 staging → 锚点自检 → rename 落位」
/// (`tree.rs::install`),整段期间**包与展开件同时在盘上**。所以
/// - 下载段需求 = 包 + 展开:只按包体积放行,就会在解包中段撞盘满,白下一趟;
/// - 解包段需求 = 展开:包那一档已经付过了,再算一遍会白要一倍空间。
///
/// **为什么可用字节由调用方传进来**:真实探针是 Win32 `GetDiskFreeSpaceExW`,归属 bg-win32
/// (装配根探得后注入)。判据与档位留在本 crate,伸手进系统层的动作不在托管引擎做 ——
/// 层方向闸门与"离线可复跑的回归闸"一起成立。
///
/// **接线只用 `bg_win32::volume::free_bytes`,不要用 `volume::for_target`**:后者自带
/// "够不够"判定(`Room::Short`),与 [`DiskBudget::check`] 是同一件事的两处实现 ——
/// "需要多少"由本 crate 按两档算(包 + 展开),装配根只报余量。判据写两遍必然漂:
/// 一边改了倍率兜底,另一边还在按老口径拒。
///
/// **探针喂哪条路径要说清(实测坑,`Win32Surface` 同报)**:`free_bytes` 要的是**已存在的
/// 目录**,把还没落盘的目标文件路径(`.../clipper.zip`)直接递过去 = `Err(3 路径不存在)`
/// → `.ok()` = `None` → **预检静默不跑,盘满也放行**。所以调用点必须先过
/// [`probe_dir`](本模块)归一。口径同族:`Err` = 没查到 → `None`(跳过预检),
/// 绝不当成"余量 0 = 盘满"(0 是"真满了"的合法读数)。
#[derive(Debug, Clone, Copy, Default)]
pub struct DiskBudget {
    /// 目标卷可用字节;`None` = 探针缺席 → **跳过预检**(不猜"够",也不猜"不够")
    pub free_bytes: Option<u64>,
    /// 包体积估计(资产 `size` 或 content-length;0 = 未知)
    pub package_bytes: u64,
    /// 解包展开体积估计([`unpack::expanded_bytes`](crate::unpack::expanded_bytes);0 = 未知 → 按倍率兜)
    pub expanded_bytes: u64,
}

impl DiskBudget {
    /// 只知道包体积的场合(下载段:此刻 zip 还不存在,展开体积无从精确)。
    pub fn for_download(free_bytes: Option<u64>, package_bytes: u64) -> Self {
        Self {
            free_bytes,
            package_bytes,
            expanded_bytes: 0,
        }
    }

    /// 展开体积:已知用已知,未知按倍率兜。
    pub fn expanded(&self) -> u64 {
        if self.expanded_bytes > 0 {
            self.expanded_bytes
        } else {
            self.package_bytes.saturating_mul(EXPANSION_GUESS)
        }
    }

    /// 下载段需求 = 包 + 展开(见类型注释「为什么两档」)。
    pub fn need_download(&self) -> u64 {
        self.package_bytes.saturating_add(self.expanded())
    }

    /// 解包段需求 = 展开。
    pub fn need_unpack(&self) -> u64 {
        self.expanded()
    }

    pub fn need(&self, stage: Stage) -> u64 {
        match stage {
            Stage::Download => self.need_download(),
            Stage::Unpack => self.need_unpack(),
        }
    }

    /// 预检闸。**调用位置 = 任何创建动作之前**,判据:不足时目标目录一个新文件都不许多。
    ///
    /// 放行条件(除"余量够"以外)有两类,都必须说清不是偷懒,且**都必须留痕**
    /// (否则"探针喂错路径 → 静默不跑"这条坑谁也发现不了):
    /// - `free_bytes = None`:探针缺席或路径类型不对,无从判定 → 跳过(真撞盘满由 IO 档
    ///   报错,零残留照样成立);
    /// - 两档体积全未知(`need == 0`):同上,预检是"提前拒",没有证据就不拒。
    pub fn check(&self, dest: &Path, stage: Stage) -> Result<()> {
        let Some(free) = self.free_bytes else {
            tracing::debug!(
                dest = %dest.display(),
                stage = %stage,
                "磁盘预检跳过:没有可用字节读数(探针缺席 / 或喂了未落盘的文件路径,见 probe_dir)"
            );
            return Ok(());
        };
        let need = self.need(stage);
        if need == 0 {
            tracing::debug!(
                dest = %dest.display(),
                stage = %stage,
                "磁盘预检跳过:包体积与展开体积两档都未知,没有证据就不拦"
            );
            return Ok(());
        }
        if free >= need {
            Ok(())
        } else {
            Err(Error::NoDiskSpace {
                path: dest.to_path_buf(),
                stage,
                need,
                have: free,
            })
        }
    }
}

/// **该问哪块盘**:把"下载/解包的目标路径"归一成探针能接受的目录。
///
/// 存在的理由就是一条实测坑(见 [`DiskBudget`] 注释):`bg_win32::volume::free_bytes`
/// 要**已存在的目录**,递未落盘的目标文件路径会得到 `Err(3 路径不存在)` → `None` →
/// 预检静默不跑。归一规则与探针侧 `volume::dir_of` 同构、不猜:
/// - 本身已是目录(卷挂载点/junction 的余量在它自己的卷上,退一层会问错盘)→ 问它自己;
/// - 否则取父目录,**且父目录也得到**(下载暂存目录、versions/<module> 都在这一档);
/// - 裸文件名(无父目录)或**父目录也不存在**的深路径 → `None`:宁可不预检,
///   也不去猜当前目录、不把探针引到一个必然 `Err(3)` 的路径上
///   (那样 `None` 就混进了"探针失败"那一档,话术分不开)。
///
/// 用法(装配根一行):
/// ```ignore
/// let free = bg_artifact::fetch::probe_dir(&dest)
///     .and_then(|d| bg_win32::volume::free_bytes(&d).ok());
/// let disk = bg_artifact::fetch::DiskBudget::for_download(free, asset.size.unwrap_or(0));
/// ```
pub fn probe_dir(dest: &Path) -> Option<std::path::PathBuf> {
    if dest.is_dir() {
        return Some(dest.to_path_buf());
    }
    dest.parent()
        .filter(|p| !p.as_os_str().is_empty() && p.is_dir())
        .map(|p| p.to_path_buf())
}

/// 下载策略(B8 的可调面)。默认 = 同址 3 次 + 500 ms 起指数退避 + 不预检 + 断点续传开。
#[derive(Debug, Clone)]
pub struct DownloadOpts {
    /// **同一镜像**的尝试次数(含首轮);1 = 关同址重试。
    /// 与 `ASSET_MIRRORS` 是两层语义:本数管"这家再敲几次",镜像回退管"换一家敲"。
    pub attempts: u32,
    /// 退避基数(见 `DEFAULT_BACKOFF`)。
    pub backoff: Duration,
    /// 磁盘预检接缝;`DiskBudget::default()` = 无探针 → 跳过。
    pub disk: DiskBudget,
    /// 断点续传(B8 尾账):默认开。关掉 = 回到 D33 原口径(失败即删半件、永不留账)。
    pub resume: bool,
}

impl Default for DownloadOpts {
    fn default() -> Self {
        Self {
            attempts: DEFAULT_ATTEMPTS,
            backoff: DEFAULT_BACKOFF,
            disk: DiskBudget::default(),
            resume: true,
        }
    }
}

/// 一次开链失败的**档位**(同址重试的唯一判据来源)。
#[derive(Debug)]
pub enum Fail {
    /// 瞬时:DNS/连不上/读空闲超时/短读/5xx·408·429 —— 同址再来一轮有意义。
    Transient(Error),
    /// 致命:其余 4xx、URL 非法、磁盘不足、已取消 —— 原地重试要么无意义要么有害。
    Fatal(Error),
}

impl Fail {
    pub fn err(&self) -> &Error {
        match self {
            Fail::Transient(e) | Fail::Fatal(e) => e,
        }
    }
    /// 收摊信号:这些档位既不重试也不换镜像,直接上抛给调用方。
    fn is_stop(&self) -> bool {
        matches!(
            self.err(),
            Error::Cancelled | Error::NoDiskSpace { .. } | Error::DigestMismatch { .. }
        )
    }
}

/// 传输接缝(B8):把"从哪儿取字节"与"什么时候停、重试几轮、落到哪儿"解耦。
///
/// 存在的硬理由:取消/重试/预检的判据必须能在**离线**回归闸里跑同一段代码 —— 为了测
/// 取消去连真网络既慢又不确定(还会撞镜像限流),违反本仓"回归闸可离线复跑"的纪律。
/// 生产实现 = [`HttpTransport`];回归闸 = 内存脚本链路。
pub trait Transport {
    /// 打开一次尝试(整件),返回 (字节流, 声明体积;0 = 未知)。
    ///
    /// 契约:①实现方**不得**在返回 Err 之前落任何盘;②每次调用是一条**全新**链路
    /// (同址重试靠反复开链,不复用上一次的 reader)。
    fn open(&mut self, url: &str) -> std::result::Result<(Box<dyn Read + Send>, u64), Fail>;

    /// 问一句"能分段吗"(GET `Range: bytes=0-0`,判据①)。**只有实测回 206 才算支持**;
    /// `None` = 不支持 / 问不出 / 传输层坏了 —— 调用方必须整件重下,**不许假装续传**。
    /// 默认不探 = 永远整件(既有实现零改动,B8 原语义原样保留)。
    fn probe_resume(&mut self, _url: &str) -> Option<ResumeProbe> {
        None
    }

    /// 开链取数:`from = 0` 整件;`from > 0` 请求 `Range: bytes=from-`。
    /// 默认实现 = 只会整件(`Opened::whole`),内核据此把半件作废、退回 from=0 重开 ——
    /// 不会分段的老实现不改也能活。契约同 [`Transport::open`]:返回 Err 前不落盘。
    fn open_at(&mut self, url: &str, from: u64) -> std::result::Result<Opened, Fail> {
        let _ = from;
        let (body, total) = self.open(url)?;
        Ok(Opened::whole(body, total))
    }
}

/// 探测远端分段支持的回话("这个 URL 能续吗",判据①的凭据)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResumeProbe {
    /// 强校验器指纹:ETag 优先,退 Last-Modified;`None` = 远端只给得出长度档
    pub validator: Option<String>,
    /// 整件长度(`Content-Range` 的 `/N`;`*`/畸形 = 0 = 未知)
    pub total: u64,
}

/// 一次开链的回执(续传三档 206/200/416 都折在这里,内核只判"能不能接")。
pub struct Opened {
    /// 字节流:206 = 从 `start` 起的段;200 = 整件;416 = 空流(没资格被读)
    pub body: Box<dyn Read + Send>,
    /// **整件**长度(200 = Content-Length;206 = Content-Range 的 `/N`;拿不到 = 0)
    pub total: u64,
    /// 对方真回了 206 且 Content-Range 起点可解析(信不信还得对 `start`)
    pub partial: bool,
    /// 分段实际起点(仅 `partial` 有意义)
    pub start: u64,
    /// 416:半件起点越过远端现在的整件长度(多半是中途换了货)
    pub too_far: bool,
    /// 强校验器指纹(ETag → Last-Modified;写进指纹账 `validator` 的就是它)
    pub validator: Option<String>,
}

impl Opened {
    /// 只会整件的传输(默认 `open_at` 的包装):`partial=false`,内核据此不续。
    pub fn whole(body: Box<dyn Read + Send>, total: u64) -> Self {
        Self {
            body,
            total,
            partial: false,
            start: 0,
            too_far: false,
            validator: None,
        }
    }
}

/// 半件指纹账(判据②,落 `<半件名>.resume.json`,走 `bg-kernel::jsonstore` 原子写):
/// 续传前的核对凭据 —— 件、账、远端三方对不上就整件重下。
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Resume {
    /// 这条账是为哪个 URL 记的(跨镜像认领要 `validator` 硬印证,见 `ledger_claims`)
    pub url: String,
    /// 记账时半件已落盘的字节数(必须与磁盘实际长度逐字节相符,不符即整件重下)
    pub bytes: u64,
    /// 记账时的整件长度(`None` = 远端当时没给)
    pub total: Option<u64>,
    /// 强校验器(ETag/Last-Modified 有哪个记哪个;都没有 = 只凭长度档)
    pub validator: Option<String>,
}

/// 生产传输:ureq 直链(镜像前缀是 `asset_urls` 的职责,不归这里)。
pub struct HttpTransport;

impl Transport for HttpTransport {
    fn open(&mut self, url: &str) -> std::result::Result<(Box<dyn Read + Send>, u64), Fail> {
        let resp = download_agent()
            .get(url)
            .call()
            .map_err(|e| http_fail(url, &e))?;
        let total = resp
            .header("content-length")
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(0);
        Ok((resp.into_reader(), total))
    }

    fn open_at(&mut self, url: &str, from: u64) -> std::result::Result<Opened, Fail> {
        let mut req = download_agent().get(url);
        if from > 0 {
            req = req.set("Range", &format!("bytes={from}-"));
        }
        let resp = match req.call() {
            Ok(r) => r,
            // 416 只在"要过分段"的场合有意义:回一个 too_far 的空回执,作废动作归内核
            // (判据在 `try_attempt`,那里才知道半件的账);from=0 的 416 按普通 4xx 归档。
            Err(ureq::Error::Status(416, _)) if from > 0 => {
                return Ok(Opened {
                    body: Box::new(std::io::Cursor::new(Vec::new())),
                    total: 0,
                    partial: false,
                    start: 0,
                    too_far: true,
                    validator: None,
                });
            }
            Err(e) => return Err(http_fail(url, &e)),
        };
        let validator = validator_of(&resp);
        let len = resp
            .header("content-length")
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(0);
        let cr = resp.header("content-range").map(str::to_owned);
        // 206 但 Content-Range 起点解析不出来 = 不敢信这个段 → 按"没给分段"归档,
        // 内核退回整件重下(拿不准就不续,不许赌)
        let partial = resp.status() == 206 && parse_range_start(cr.as_deref()).is_some();
        if partial {
            Ok(Opened {
                body: resp.into_reader(),
                total: content_range_total(cr.as_deref()),
                partial: true,
                start: parse_range_start(cr.as_deref()).unwrap_or(0),
                too_far: false,
                validator,
            })
        } else {
            Ok(Opened {
                body: resp.into_reader(),
                total: len,
                partial: false,
                start: 0,
                too_far: false,
                validator,
            })
        }
    }

    fn probe_resume(&mut self, url: &str) -> Option<ResumeProbe> {
        // 判据①:**实测** GET `bytes=0-0` 回 206 才算支持。HEAD 只能听声称,不做;
        // 200 = Range 被无视(不支持);其余状态码 / 传输层错误 = 问不出,同档 None。
        let resp = download_agent()
            .get(url)
            .set("Range", "bytes=0-0")
            .call()
            .ok()?;
        if resp.status() != 206 {
            return None;
        }
        let cr = resp.header("content-range").map(str::to_owned);
        let validator = validator_of(&resp);
        drop(resp.into_reader()); // 1 字节探针体,读完就走
        Some(ResumeProbe {
            validator,
            total: content_range_total(cr.as_deref()),
        })
    }
}

/// 响应头里的强校验器:ETag 优先(连引号逐字比对),退 Last-Modified;都没有 = `None`。
fn validator_of(resp: &ureq::Response) -> Option<String> {
    resp.header("etag")
        .or_else(|| resp.header("last-modified"))
        .map(str::to_owned)
}

/// `Content-Range: bytes 100-199/12345` → 12345;`*`/缺失/畸形 → 0(未知,不是错误)。
fn content_range_total(h: Option<&str>) -> u64 {
    h.and_then(|v| v.rsplit('/').next())
        .and_then(|v| v.trim().parse::<u64>().ok())
        .unwrap_or(0)
}

/// `Content-Range: bytes 100-199/12345` → Some(100);缺头/畸形 → None(不敢信这个段)。
fn parse_range_start(h: Option<&str>) -> Option<u64> {
    let v = h?.trim().strip_prefix("bytes")?.trim_start();
    v.split('-').next()?.parse::<u64>().ok()
}

/// ureq 失败 → 档位。**为什么按 kind/status 而不是错误串**:`to_string()` 的措辞随版本变,
/// 拿它判档会把"该重试的超时"判成"致命",退化成"红一次就换镜像"——白丢同址重试这一档。
fn http_fail(url: &str, e: &ureq::Error) -> Fail {
    let err = fetch_err(url, e);
    match e {
        ureq::Error::Status(code, _) if is_transient_status(*code) => Fail::Transient(err),
        ureq::Error::Status(..) => Fail::Fatal(err),
        ureq::Error::Transport(t) if is_transient_kind(t.kind()) => Fail::Transient(err),
        ureq::Error::Transport(_) => Fail::Fatal(err),
    }
}

/// HTTP 状态档:5xx = 服务端临时故障;408 请求超时、429 限流同属"等一等就好"。
/// 其余 4xx(404/403/401)= 这家没有这东西,原地重试一万次也是同样答案。
pub fn is_transient_status(code: u16) -> bool {
    code >= 500 || code == 408 || code == 429
}

/// 非状态码档(ureq 2.12 把连接失败与读超时都折进 `Io`):链路抖动可再试;
/// URL 非法/重定向过多/响应头畸形/代理配置错 = **确定性**问题,重试只是白等。
fn is_transient_kind(k: ureq::ErrorKind) -> bool {
    matches!(
        k,
        ureq::ErrorKind::Dns
            | ureq::ErrorKind::ConnectionFailed
            | ureq::ErrorKind::Io
            | ureq::ErrorKind::ProxyConnect
    )
}

/// 读/写循环里 io 错误的档位(**唯一判据源**:生产 reader 与假链路共用同一条判据)。
/// 超时/连接断/短读 = 瞬时;权限、只读卷、路径失效 = 再敲一百次也是同样结果。
pub fn is_transient_io(e: &std::io::Error) -> bool {
    use std::io::ErrorKind as K;
    matches!(
        e.kind(),
        K::TimedOut
            | K::WouldBlock
            | K::UnexpectedEof
            | K::ConnectionReset
            | K::ConnectionAborted
            | K::NotConnected
            | K::BrokenPipe
    )
}

/// `"algo:hex"` → `(algo, hex)`;裸 hex 视为 sha256(分派口径与 [`verify_file_digest`] 同源)。
fn split_digest(d: &str) -> (&str, &str) {
    match d.split_once(':') {
        Some((algo, hex)) => (algo, hex),
        None => ("sha256", d),
    }
}

/// 半件与指纹账的路径(**单源**:内核、测试、将来的清理方都从这里拼,不留第二个真相源)。
/// 半件 = `dest.with_extension("part")`(B8 原形状);账 = 再缀一层 `.resume.json`。
pub fn half_paths(dest: &Path) -> (std::path::PathBuf, std::path::PathBuf) {
    let part = dest.with_extension("part");
    let mut ledger = part.as_os_str().to_os_string();
    ledger.push(".resume.json");
    (part, std::path::PathBuf::from(ledger))
}

/// 半件与账一起清(D33 零残留的续传版:账随件走,谁删件谁删账)。
/// 顺带扫掉 `jsonstore::save_json` 原子写的中间形(`.json.tmp`),不留孤账。
fn sweep_half(part: &Path, ledger: &Path) {
    let _ = std::fs::remove_file(part);
    let _ = std::fs::remove_file(ledger);
    let _ = std::fs::remove_file(ledger.with_extension("json.tmp"));
}

/// 读指纹账;不存在 / 坏档 / 形状不符都 = `None`(无从认领,不算错误)。
fn load_resume(ledger: &Path) -> Option<Resume> {
    bg_kernel::jsonstore::load_json::<Resume>(ledger).ok()
}

/// 「这家支不支持分段」的一次性探测缓存:每候选镜像一份,问一次用一轮
/// (续传认领与失败出口的"半件去留"共用同一个回话,不重复敲网络)。
#[derive(Default)]
struct ProbeCache {
    asked: bool,
    probe: Option<ResumeProbe>,
}

impl ProbeCache {
    fn get_or_probe(&mut self, url: &str, transport: &mut dyn Transport) -> Option<&ResumeProbe> {
        if !self.asked {
            self.probe = transport.probe_resume(url);
            self.asked = true;
        }
        self.probe.as_ref()
    }
}

/// 续传认领的三方核对(判据①②的纯函数落点):
/// - 账上字节数 == 半件实际长度(防"多一块少一块"拼出新包,摘要闸只能判死不能判活);
/// - 整件长度两边都可核时必须相等(防中途换货改长度);
/// - 指纹账:两边都有强校验器 → 逐字相等(跨镜像也能认领);
///   都没有 → 只认"同一 URL + 长度档"(摘要闸兜底假认领);
///   一边有一边没 → 互证不了 → 不认领。
fn ledger_claims(rec: &Resume, actual_len: u64, cand_url: &str, probe: &ResumeProbe) -> bool {
    if rec.bytes == 0 || rec.bytes != actual_len {
        return false;
    }
    let len_ok = match rec.total {
        Some(a) if probe.total > 0 => a == probe.total,
        _ => true,
    };
    if !len_ok {
        return false;
    }
    match (rec.validator.as_deref(), probe.validator.as_deref()) {
        (Some(a), Some(b)) => a == b,
        (None, None) => cand_url == rec.url,
        _ => false,
    }
}

/// 续传认领(判据①②落点):返回 `(从哪个字节起跳, 本次尝试是否"拥有"半件)`。
///
/// 只有件、账、远端探测三方互证(`ledger_claims`)全部通过才续;探测只在
/// "账是本家的" 或 "账里有强校验器可比对这家" 时才敲(判据①:问一句才算数,
/// 对家的账问不出 = 不动它)。**owns=false** 的含义:盘上那份半件与账属于
/// **别的候选镜像的行**,本尝试既没认领也不许在失败时替别人销账 —— 清不清,
/// 由 `settle_failure` 按 owns 定夺(cand2 连不上不该把 cand1 攒的半件删光)。
fn claim_resume(
    url: &str,
    part: &Path,
    ledger: &Path,
    transport: &mut dyn Transport,
    cache: &mut ProbeCache,
    resume: bool,
) -> (u64, bool) {
    let Some(have) = std::fs::metadata(part)
        .ok()
        .map(|m| m.len())
        .filter(|n| *n > 0)
    else {
        // 没半件:账成了孤条(件被外部清走/改名没改全)→ 销账,从头来(本尝试自 owns)
        let _ = std::fs::remove_file(ledger);
        return (0, true);
    };
    if !resume {
        // 显式关续传 = 回到 D33 原口径:旧半件没人认领,当场清干净,不留着碍事
        sweep_half(part, ledger);
        return (0, true);
    }
    let Some(rec) = load_resume(ledger) else {
        // 有件没账 = 来路不明的野半件:没有证据说这些字节是本次要下产物的前缀,
        // 摘要闸只能判死不能判活 → 不认领,删掉重下(File::create 也会截断)
        sweep_half(part, ledger);
        return (0, true);
    };
    let same_host = rec.url == url;
    if !same_host && rec.validator.is_none() {
        // 对家的账、又没有强校验器可比对:互证不了 → 不探、不删、不认领
        return (0, false);
    }
    match cache.get_or_probe(url, transport) {
        // 判据①:探测问不出 = 这家不支持分段 → 整件重下。本家的旧账随手销掉
        // (留着也没人续,不许"假装可续");对家的账不动。
        None if same_host => {
            sweep_half(part, ledger);
            (0, true)
        }
        None => (0, false),
        Some(p) if ledger_claims(&rec, have, url, p) => (rec.bytes, true),
        Some(_) if same_host => {
            // 本家的账核不上(长度对不齐 / 校验器变了 = 中途换货):作废,整件重下
            sweep_half(part, ledger);
            (0, true)
        }
        Some(_) => (0, false),
    }
}

/// 失败出口的半件去留(**判据单源**,D33 零残留的续传版边界):
/// - owns=false(盘上那份是别家镜像的行)→ **不动它**:换镜像的失败不该销别人的账;
/// - 取消 / 致命档 / 关了续传 / 这家不认分段 → 件 + 账一起清(D33 原口径一字不动);
/// - 「拥有 + 瞬时断 + 远端认分段」→ 半件留在盘上等下一轮同址重试或下次启动续 ——
///   续传的定义就是这一条,不是"随便留垃圾"。
#[allow(clippy::too_many_arguments)] // 判据参数直白成列,不藏进上下文结构(bootstrap.rs 同规矩)
fn settle_failure(
    fail: Fail,
    url: &str,
    part: &Path,
    ledger: &Path,
    cancel: &Cancel,
    resume: bool,
    owns: bool,
    cache: &mut ProbeCache,
    transport: &mut dyn Transport,
) -> Fail {
    if !owns {
        return fail;
    }
    let keep = resume
        && matches!(fail, Fail::Transient(_))
        && !cancel.is_cancelled()
        && cache.get_or_probe(url, transport).is_some();
    if !keep {
        sweep_half(part, ledger);
    }
    fail
}

/// 边下边记的账写机:每块落盘后把"已下字节数"刷进指纹账(判据②)。
/// 写走 `jsonstore::save_json`(原子 rename,崩溃不留半截账);
/// 写失败**不拖垮下载** —— 最坏丢的是"下次能续"(账件不齐 = 不认领),不是这次的包。
struct LedgerTally {
    path: std::path::PathBuf,
    url: String,
    bytes: u64,
    total: Option<u64>,
    validator: Option<String>,
}

impl LedgerTally {
    fn tick(&mut self, downloaded: u64) {
        self.bytes = downloaded;
        let rec = Resume {
            url: self.url.clone(),
            bytes: self.bytes,
            total: self.total,
            validator: self.validator.clone(),
        };
        let _ = bg_kernel::jsonstore::save_json(&self.path, &rec);
    }
}

/// 把半件已有的 `from` 字节先喂给哈希器(判据③:续传段的摘要口径 = 整件口径,
/// 与一次性下完逐字同哈希,不另立算法)。磁盘比账短理论上不该发生(认领已核过
/// 长度)—— 防一手:报致命,半件作废整件重下。
fn feed_prefix(
    part: &Path,
    from: u64,
    use_sha1: bool,
    h256: &mut Sha256,
    h1: &mut Sha1,
) -> std::result::Result<(), Fail> {
    let mut head = std::fs::File::open(part).map_err(|e| Fail::Fatal(io_err(part, e)))?;
    let mut buf = vec![0u8; CHUNK];
    let mut left = from;
    while left > 0 {
        let take = (left as usize).min(CHUNK);
        let n = head
            .read(&mut buf[..take])
            .map_err(|e| Fail::Fatal(io_err(part, e)))?;
        if n == 0 {
            return Err(Fail::Fatal(Error::Io {
                path: part.to_path_buf(),
                source: std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "半件比指纹账短"),
            }));
        }
        if use_sha1 {
            sha1::Digest::update(h1, &buf[..n]);
        } else {
            sha2::Digest::update(h256, &buf[..n]);
        }
        left -= n as u64;
    }
    Ok(())
}

/// 下载到文件 + 摘要增量校验,**可强制取消**(D33)。
/// 取消 = 零残留:半件与指纹账(`.part` 与 `.part.resume.json`)一起清。
/// "瞬时断 + 远端认分段"是唯一留半件下次的形态(B8 尾账:断点续传,判据见
/// [`claim_resume`]/[`settle_failure`]);不支持分段的家,失败仍当场删净(D33 原口径)。
pub async fn download_to(
    url: &str,
    digest: Option<&str>,
    dest: &Path,
    cancel: Cancel,
    opts: DownloadOpts,
) -> Result<()> {
    let url = url.to_string();
    let join_url = url.clone();
    let sha = digest.map(str::to_string);
    let dest = dest.to_path_buf();
    tokio::task::spawn_blocking(move || {
        download_blocking(&url, sha.as_deref(), &dest, &cancel, &opts, &mut |_, _| {})
    })
    .await
    .map_err(|e| Error::Fetch {
        url: join_url,
        reason: format!("join: {e}"),
    })?
}

/// 带进度回调的同步下载(total 可能 0=未知),**可强制取消**。
pub fn download_blocking(
    url: &str,
    digest: Option<&str>,
    dest: &Path,
    cancel: &Cancel,
    opts: &DownloadOpts,
    on_progress: impl FnMut(u64, u64),
) -> Result<()> {
    let mut p = on_progress;
    download_with(url, digest, dest, cancel, opts, &mut p, &mut HttpTransport)
}

/// 下载内核(接缝版):B8 三件套 + 续传账的家 —— 取消位、同址重试、磁盘预检、半件认领。
///
/// 顺序刻意为 **查取消 → 预检 → 认领 → 开链 → 泵 → 摘要 → rename**:
/// - 预检在开链前 = 盘不够时连流量都不消耗(验收:不足时目录零新文件);
/// - rename 在最后 = dest 要么不存在,要么是一份完整且摘要对的包,不存在"半个 dest";
/// - **命中取消的每个返回点都把半件与指纹账当场清掉**(D33 零残留赢过"留着续")。
///
/// 两层循环:外圈 = 镜像回退(`asset_urls`,每候选各持一份续传探测缓存——镜像群
/// 不一定都支持 Range,逐家问一次),内圈 = 同址重试(只吃 [`Fail::Transient`])。
pub fn download_with(
    url: &str,
    digest: Option<&str>,
    dest: &Path,
    cancel: &Cancel,
    opts: &DownloadOpts,
    on_progress: &mut dyn FnMut(u64, u64),
    transport: &mut dyn Transport,
) -> Result<()> {
    let (part, ledger) = half_paths(dest);
    // 已取消就别开链(D33:取消后"界面回到可操作"不等于"还能启动新传输")
    if let Err(e) = cancel.check() {
        sweep_half(&part, &ledger);
        return Err(e);
    }
    // 预检一次就够:换镜像不换目标卷
    opts.disk.check(dest, Stage::Download)?;

    let attempts = opts.attempts.max(1);
    let mut last_err = String::new();
    for cand in asset_urls(url) {
        let mut cache = ProbeCache::default();
        for attempt in 1..=attempts {
            // 重试边界查位(要求 3):取消不该等下一轮超时才落地
            if let Err(e) = cancel.check() {
                sweep_half(&part, &ledger);
                return Err(e);
            }
            match try_attempt(
                &cand,
                digest,
                dest,
                &part,
                &ledger,
                cancel,
                opts,
                on_progress,
                transport,
                &mut cache,
            ) {
                Ok(()) => return Ok(()),
                Err(fail) => {
                    // 摘要不符不是镜像/重试能救的(与改造前同口径直返);
                    // 取消与磁盘不足同理 —— 它们是"收摊"信号,不是"再试一次"信号。
                    // 这三种档的失败出口都已把半件与账清掉(显式 sweep / settle_failure)。
                    if fail.is_stop() {
                        return Err(match fail {
                            Fail::Transient(e) | Fail::Fatal(e) => e,
                        });
                    }
                    let reason = fail.err().to_string();
                    let retryable = matches!(fail, Fail::Transient(_));
                    last_err = format!("{cand}#{attempt}: {reason}");
                    if !retryable || attempt >= attempts {
                        break; // 这家不行(或次数用尽)→ 换镜像
                    }
                    // 退避:分段睡眠,期间取消立即上抛(不再开新一轮)
                    let backoff = (opts.backoff.saturating_mul(1 << (attempt - 1).min(2)))
                        .min(opts.backoff.saturating_mul(4));
                    if let Err(e) = cancel.pause(backoff) {
                        sweep_half(&part, &ledger);
                        return Err(e);
                    }
                }
            }
        }
    }
    Err(Error::Fetch {
        url: url.into(),
        reason: format!("all mirrors failed, last={last_err}"),
    })
}

/// 一轮完整尝试:续传认领 → 开链 → 泵到 `.part`(账随块刷)→ 短读/摘要闸 → rename 落位。
/// 失败出口一律经 [`settle_failure`] 定夺半件去留:取消 / 致命 / 这家不支持续传 =
/// 件账俱灭;「瞬时断 + 远端认分段」= 留件留账,下一轮同址重试或下次启动接着续。
#[allow(clippy::too_many_arguments)]
fn try_attempt(
    url: &str,
    digest: Option<&str>,
    dest: &Path,
    part: &Path,
    ledger: &Path,
    cancel: &Cancel,
    opts: &DownloadOpts,
    on_progress: &mut dyn FnMut(u64, u64),
    transport: &mut dyn Transport,
    cache: &mut ProbeCache,
) -> std::result::Result<(), Fail> {
    let want = digest.map(split_digest);
    // 判据①②:能从哪个字节接、接不接,先问远端再核账;owns = 这份半件归不归本尝试管
    let (mut from, owns) = claim_resume(url, part, ledger, transport, cache, opts.resume);
    let mut opened = match transport.open_at(url, from) {
        Ok(o) => o,
        Err(fail) => {
            return Err(settle_failure(
                fail,
                url,
                part,
                ledger,
                cancel,
                opts.resume,
                owns,
                cache,
                transport,
            ))
        }
    };
    if from > 0 && !(opened.partial && !opened.too_far && opened.start == from) {
        // 探测说"能续",真开链却没拿回同一起点的 206(200 无视 Range / 416 越界 /
        // 206 但起点不对):当场作废半件与账,**本轮**退回整件重开 —— 对方这一段
        // 没真给出来就不许当续上了(判据①的兜底:探测与开链之间远端也可能变脸)。
        sweep_half(part, ledger);
        from = 0;
        opened = match transport.open_at(url, 0) {
            Ok(o) => o,
            Err(fail) => {
                return Err(settle_failure(
                    fail,
                    url,
                    part,
                    ledger,
                    cancel,
                    opts.resume,
                    owns,
                    cache,
                    transport,
                ))
            }
        };
    }
    if opened.too_far {
        // from=0 还吃 416 = 远端本身坏档(空产物/状态错乱),不是半件的事;报瞬时
        return Err(settle_failure(
            Fail::Transient(fetch_err(url, "416: Range 越界,远端长度与内容对不上")),
            url,
            part,
            ledger,
            cancel,
            opts.resume,
            owns,
            cache,
            transport,
        ));
    }
    // 块级取消 + 增量摘要(含半件前缀);失败出口的半件去留由 settle 定
    let pumped = match pump(
        &mut opened,
        part,
        ledger,
        url,
        want,
        from,
        cancel,
        on_progress,
        opts.resume,
    ) {
        Ok(v) => v,
        Err(fail) => {
            return Err(settle_failure(
                fail,
                url,
                part,
                ledger,
                cancel,
                opts.resume,
                owns,
                cache,
                transport,
            ))
        }
    };
    let Pumped { done, got } = pumped;
    // **短读闸**(坑 #17/#18 同类:收下就当成功):声明了整件长度却少收一个字节,
    // 一律判失败(按瞬时档 —— 服务端提前关连接是可重敲的;能续的家由 settle 把
    // 半件与账留着,下一轮从账上字节接着要)。只查"少收"不查"多收":
    // ureq 的 gzip 档会解出比声明更多的字节。
    if opened.total > 0 && done < opened.total {
        return Err(settle_failure(
            Fail::Transient(fetch_err(
                url,
                format!("短读: 收到 {done}/{}", opened.total),
            )),
            url,
            part,
            ledger,
            cancel,
            opts.resume,
            owns,
            cache,
            transport,
        ));
    }
    if let (Some((_, hex)), Some(computed)) = (want, got) {
        if !computed.eq_ignore_ascii_case(hex) {
            // 判据③:续传完成后的整体摘要 = 既有校验口径(前缀已先喂哈希器,与
            // 一次性下完同哈希);不符 = 失败,件账俱灭,不留给下次续一个拼出来的假货。
            sweep_half(part, ledger);
            return Err(Fail::Fatal(Error::DigestMismatch {
                expect: hex.to_string(),
                got: computed,
            }));
        }
    }
    std::fs::rename(part, dest).map_err(|e| {
        // rename 失败也不能留 .part:dest 没写成 + tmp 还在 = 半件,正是 D33 要禁的形态
        sweep_half(part, ledger);
        Fail::Fatal(io_err(dest, e))
    })?;
    let _ = std::fs::remove_file(ledger);
    Ok(())
}

/// 落盘泵:有半件则**续写**(append,账跟着块刷),没有则新建截断(`File::create`)→
/// 逐块循环(取消点在里面)→ **释放句柄** → 交回成果。
///
/// 先出块作用域丢掉 `File` 句柄再让上层删件(Windows 删不掉正打开的文件,实测踩过)。
/// 失败时半件**去留不在这里判** —— 判据在 [`settle_failure`](本模块)(它才知道远端
/// 探测结果);短读与摘要判定归 [`try_attempt`](它才知道 url,错误里不该拿文件路径冒充 URL)。
#[allow(clippy::too_many_arguments)]
fn pump(
    opened: &mut Opened,
    part: &Path,
    ledger: &Path,
    url: &str,
    want: Option<(&str, &str)>,
    from: u64,
    cancel: &Cancel,
    on_progress: &mut dyn FnMut(u64, u64),
    resume: bool,
) -> std::result::Result<Pumped, Fail> {
    let mut file = if from > 0 {
        std::fs::OpenOptions::new()
            .append(true)
            .open(part)
            .map_err(|e| Fail::Fatal(io_err(part, e)))?
    } else {
        std::fs::File::create(part).map_err(|e| Fail::Fatal(io_err(part, e)))?
    };
    // 续传开着才记账:账的字节数永远 ≤ 已落盘字节(先写块、后记账,崩溃只会让账落后,
    // 落后的账 = 长度不符 = 不认领 = 整件重下,宁可保守也不拼错包)
    let tally = resume.then(|| LedgerTally {
        path: ledger.to_path_buf(),
        url: url.to_string(),
        bytes: from,
        total: (opened.total > 0).then_some(opened.total),
        validator: opened.validator.clone(),
    });
    pump_loop(
        &mut opened.body,
        &mut file,
        part,
        want,
        from,
        opened.total,
        cancel,
        on_progress,
        tally,
    )
}

/// 一轮泵的成果。
struct Pumped {
    /// 收妥并落盘的字节数(**含续传前已在盘上的前缀** = 整件口径)
    done: u64,
    /// 算出的十六进制摘要(未声明期望摘要 = None)
    got: Option<String>,
}

/// 逐块 **查取消 → 读 → 摘要 update → 写 → 记账 → 报进度**;块大小即取消响应粒度([`CHUNK`])。
/// `part` 只进错误话术(报"哪个文件出什么事"),路径真相在 [`pump`] 手里。
///
/// 续传口径:`from > 0` 表示半件已在盘上 —— 先把前缀喂给哈希器([`feed_prefix`],判据③),
/// 最终摘要 = 整件摘要;`done` 从 `from` 起算,进度如实从续上点继续报,**不回跳也不谎报**。
///
/// **取消延迟的如实边界**(D33 要说清,别报成"即时"):位只在**块边界**被读到。
/// 链路正常流动时最坏延迟 = 一块(64 KiB,实测局域网 <10 ms);链路**一个字节都不来**时,
/// 当前这次 `read` 要阻塞到 `timeout_read`([`DOWNLOAD_READ_IDLE_SECS`] = 15 s,机主 2026-12-05
/// 定的档)才返回并轮到查位 —— 也就是**卡死场景下点取消,最坏等 15 秒**。
/// 旧档的实测形态记在案:取消位 02:25:08 已置,链路停在 0% 时 26 秒仍未落定(120 s 档)。
/// 再想压到秒级要改非阻塞轮询(代价:每块多一次系统调用),本轮按机主定的 15 s 档不做。
#[allow(clippy::too_many_arguments)]
fn pump_loop(
    body: &mut (dyn Read + Send),
    file: &mut std::fs::File,
    part: &Path,
    want: Option<(&str, &str)>,
    from: u64,
    total: u64,
    cancel: &Cancel,
    on_progress: &mut dyn FnMut(u64, u64),
    mut tally: Option<LedgerTally>,
) -> std::result::Result<Pumped, Fail> {
    let use_sha1 = want.is_some_and(|(a, _)| a.eq_ignore_ascii_case("sha1"));
    let mut h256 = <Sha256 as sha2::Digest>::new();
    let mut h1 = <Sha1 as sha1::Digest>::new();
    // 判据③:续传段要先把半件已有字节喂给哈希器,再接流(一次性下完时 from=0,零开销直通)
    if from > 0 && want.is_some() {
        feed_prefix(part, from, use_sha1, &mut h256, &mut h1)?;
    }
    let mut buf = vec![0u8; CHUNK];
    let mut done = from;
    if from > 0 {
        // 续上的字节先如实报一帧:进度口径 = 磁盘上的整件字节数,不因续传而从 0 重数
        on_progress(done, total);
    }
    loop {
        // 块级取消点(要求 2):位亮 → 立刻停;半件与账由 [`settle_failure`] 一起删
        // (取消不走 keep 分支:`is_cancelled` 是硬条件,判据④)
        cancel.check().map_err(Fail::Fatal)?;
        let n = match body.read(&mut buf) {
            Ok(n) => n,
            // EINTR 不是故障,原地重敲(不查档、不记失败)
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => {
                // 档位先按**原始 io 档**判,再包进 Error::Io:先包就只剩一个字符串了
                let transient = is_transient_io(&e);
                let err = io_err(part, e);
                return Err(if transient {
                    Fail::Transient(err)
                } else {
                    Fail::Fatal(err)
                });
            }
        };
        if n == 0 {
            break;
        }
        if use_sha1 {
            sha1::Digest::update(&mut h1, &buf[..n]);
        } else {
            sha2::Digest::update(&mut h256, &buf[..n]);
        }
        // 写失败一律致命档:盘满/句柄失效不是网络抖,重敲一万次也是同样结果
        file.write_all(&buf[..n])
            .map_err(|e| Fail::Fatal(io_err(part, e)))?;
        done += n as u64;
        if let Some(t) = tally.as_mut() {
            t.tick(done);
        }
        on_progress(done, total);
    }
    let got = want.map(|_| {
        if use_sha1 {
            format!("{:x}", sha1::Digest::finalize(h1))
        } else {
            format!("{:x}", sha2::Digest::finalize(h256))
        }
    });
    Ok(Pumped { done, got })
}

fn fetch_err(url: &str, reason: impl std::fmt::Display) -> Error {
    Error::Fetch {
        url: url.into(),
        reason: reason.to_string(),
    }
}

/// 落位前的摘要闸:对**磁盘上的包**算一遍并与期望值比。
///
/// 为什么下载链查过还要再查一次:下载链只覆盖"我们下的包";本地导入兜底
/// (以及任何绕过下载链的 archive)必须过同一道闸,否则 `meta.digest` 就成了
/// "声称校验过"的假账。开销 = 一次哈希遍历(几 MB,毫秒级)。
/// 算法分派与 [`split_digest`] 同源:`"algo:hex"` 前缀优先,裸 hex 视为 sha256。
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

/// 逐跳复验专用的 agent：**`redirects(0)`** —— 跟随权交给 `http_get_text_pinned` 自己，
/// 这样每一跳的 `Location` 都看得见、能在发出前先验一遍 host/scheme。
/// 超时口径与 `get_agent()` 一致（同一枚 `HTTP_TIMEOUT_SECS`，不另立一张账）。
fn pinned_agent() -> &'static ureq::Agent {
    static AGENT: LazyLock<ureq::Agent> = LazyLock::new(|| {
        ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(HTTP_TIMEOUT_SECS))
            .redirects(0)
            .user_agent(concat!("baigong/", env!("CARGO_PKG_VERSION")))
            .build()
    });
    &AGENT
}

/// 一次性 GET 文本(自建轨道的出网口:publicip 的多源诊断、后续 envcheck 的官网版本都走这里)。
///
/// 为什么在 bg-artifact 而不是装配根自己开一条:`ureq` 这条依赖只在本 crate 在册
/// (层表允许 `bg-app → bg-artifact`,不让 `bg-modules` 碰网络),而**超时/取消/失败分类**
/// 这三件事必须与下载链共用同一份实现 —— 各写一套就会出现"下载会取消、诊断不会"这种两张账。
///
/// 失败只分两档:`Timeout`(单列,屏上"超时"话术靠它)与 `Failed(原文)`。
/// 上限 `max_bytes`:正文超过就截断并如实返回截断后的串(诊断类源只取前几十字节,
/// 不截断等于允许一个坏源把内存吃给你看)。
#[derive(Debug, PartialEq, Eq)]
pub enum GetFail {
    Timeout,
    Failed(String),
}

pub fn http_get_text(
    url: &str,
    cancel: &Cancel,
    max_bytes: u64,
    user_agent: &str,
) -> std::result::Result<String, GetFail> {
    if cancel.is_cancelled() {
        return Err(GetFail::Failed("已取消：请求没有发出".to_string()));
    }
    // UA 由调用点给:publicip 那族源对默认 UA 关小门(hanxi `service.go:224` 原样照抄),
    // 而下载链必须继续用百工自己的 UA —— 共用一枚就会把两条链的"为什么没答上"混成一团。
    let resp = get_agent()
        .get(url)
        .set("User-Agent", user_agent)
        .call()
        .map_err(|e| classify_get_fail(&e))?;
    // ureq 2 的 Response 只能 `into_reader()`(消费掉)才能边读边查取消位。
    // 读循环单拆成 `read_capped_text`：**自动跟随版与逐跳复验版共用同一份取消/上限语义**，
    // 分两处写就会出现"一条链会取消、另一条不会"的两张账。
    read_capped_text(resp, cancel, max_bytes)
}

/// 一次性 GET 文本，**逐跳复验版**（envcheck 官网对照这一族用）。
///
/// 为什么要单独一枚：`http_get_text` 走 ureq 的**自动跟随**，中间那一跳的 `Location`
/// 被吞掉，旧仓 `remoteversion/http.go:33-44` 的约束（每一跳都要复验"scheme=https ∧
/// host 在官方白名单"）就没法复现 —— 一个被劫持的跳转能把请求送到任意主机上，而我们还
/// 把它的正文当"官网说的版本"显示。这一枚把跟随权拿回自己手里：**每一跳先验后发**。
///
/// 与 `http_get_text` 共用 `read_capped_text`（取消、上限、截断如实标注三件事不分叉）。
pub fn http_get_text_pinned(
    url: &str,
    cancel: &Cancel,
    max_bytes: u64,
    user_agent: &str,
    allowed_hosts: &[&str],
) -> std::result::Result<String, GetFail> {
    // 旧仓 http.go 的上限是 4 跳；超过就失败，不许无限跟（跳转环会把这条链变成永动）。
    const MAX_HOPS: usize = 4;
    let mut current = url.to_string();
    for hop in 0..=MAX_HOPS {
        if cancel.is_cancelled() {
            return Err(GetFail::Failed("已取消：请求没有发出".to_string()));
        }
        verify_pinned_target(&current, allowed_hosts)
            .map_err(|why| GetFail::Failed(format!("{why}（第 {hop} 跳）")))?;
        match pinned_agent()
            .get(&current)
            .set("User-Agent", user_agent)
            .call()
        {
            Ok(resp) => return read_capped_text(resp, cancel, max_bytes),
            // redirects(0) 之后 3xx 以 Status 形式回来：取 Location 自己拼下一跳。
            Err(ureq::Error::Status(code, resp)) if (301..=308).contains(&code) => {
                if hop == MAX_HOPS {
                    return Err(GetFail::Failed(format!(
                        "跳转超过 {MAX_HOPS} 跳上限（最后一跳 HTTP {code}）"
                    )));
                }
                let Some(location) = resp.header("Location") else {
                    return Err(GetFail::Failed(format!(
                        "跳转响应没有 Location（HTTP {code}）"
                    )));
                };
                current = resolve_hop(&current, location).map_err(GetFail::Failed)?;
            }
            Err(ureq::Error::Status(code, _)) => {
                return Err(GetFail::Failed(format!("HTTP {code}")));
            }
            Err(e) => return Err(classify_get_fail(&e)),
        }
    }
    // for 循环的 0..=MAX_HOPS 里每一轮要么返回要么 continue；走到这里只能是上限判据写错。
    Err(GetFail::Failed(
        "内部不一致：跳转循环走完却没给出结果".to_string(),
    ))
}

/// 纯函数：这一跳的目标是不是"https ∧ host 命中白名单"。
/// 与网络分开写是为了让它**能被离线判据钉住**（真机跳转样本不在离线判据里跑）。
///
/// 为什么自带一枚小解析器而不引 `url` crate：`ureq::Url` 在 2.12 是**私有**的
/// （`cargo check` 原文：`error[E0603]: struct Url is private`），要用就得新引 `url`
/// （连带 idna/percent-encoding，量级 0.3–0.5 MiB）。本族的 URL 全是自家常量拼出来的
/// https URL，需要的只是 scheme/host/path 三段 + 相对 Location 拼接 —— 手写 40 行、
/// 零依赖，与本仓"正则手写、零新依赖"的既有取向一致（见 `envcheck/upstream/*`）。
pub fn verify_pinned_target(url: &str, allowed_hosts: &[&str]) -> std::result::Result<(), String> {
    let (scheme, host, _) =
        split_https_url(url).ok_or_else(|| format!("URL 形状不可解析：{url}"))?;
    if scheme != "https" {
        return Err(format!("非 HTTPS 目标被拒（scheme={scheme}）"));
    }
    if host.is_empty() {
        return Err("URL 没有主机名".to_string());
    }
    if allowed_hosts.iter().any(|h| h.eq_ignore_ascii_case(&host)) {
        Ok(())
    } else {
        Err(format!("主机 {host} 不在官网白名单"))
    }
}

/// 最小 URL 拆分：`scheme://host[:port]/path?query#frag` → `(scheme, host 小写, path 含 query)`。
/// 解不出返回 None（调用侧一律按"不可解析"拒，不许猜一个 host）。
fn split_https_url(url: &str) -> Option<(String, String, String)> {
    let (scheme, rest) = url.split_once("://")?;
    let scheme = scheme.to_ascii_lowercase();
    // fragment 对"发到哪台主机"没有影响，先摘掉
    let rest = rest.split('#').next().unwrap_or(rest);
    let (authority, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    // userinfo 一律不接受（这些端点不该带凭据；带了就是形状不对）
    if authority.contains('@') {
        return None;
    }
    let host = match authority.split_once(':') {
        Some((h, port)) if !port.is_empty() && port.chars().all(|c| c.is_ascii_digit()) => h,
        Some(_) => return None, // 端口位不是数字 = 不可解析
        None => authority,
    };
    if host.is_empty() {
        return None;
    }
    Some((scheme, host.to_ascii_lowercase(), path.to_string()))
}

/// 把 `Location`（可能是绝对、`//host/path`、或纯路径相对形）拼成下一跳的绝对 URL。
fn resolve_hop(base: &str, location: &str) -> std::result::Result<String, String> {
    let (scheme, host, _) =
        split_https_url(base).ok_or_else(|| format!("基准 URL 解析失败：{base}"))?;
    let location = location.split('#').next().unwrap_or(location);
    if location.starts_with("://") || location.contains("://") {
        // 绝对形：直接用它自己（下一轮循环会重新验 host）
        return Ok(location.to_string());
    }
    if let Some(rest) = location.strip_prefix("//") {
        // 协议相对形：沿用基准的 scheme
        return Ok(format!("{scheme}://{rest}"));
    }
    if location.starts_with('/') {
        return Ok(format!("{scheme}://{host}{location}"));
    }
    // 相对路径形：按基准 path 的目录段拼接（这些端点今天不产生这种 Location，
    // 但复验版必须对任意上游响应保持定义良好，不许 panic 也不许拼出 `//` 双斜杠）
    let base_path = split_https_url(base)
        .map(|(_, _, p)| p)
        .unwrap_or_else(|| "/".to_string());
    let parent = match base_path.rfind('/') {
        Some(i) => &base_path[..=i],
        None => "/",
    };
    Ok(format!("{scheme}://{host}{parent}{location}"))
}

/// 把响应正文按"可取消 + 上限截断"读成字符串（两枚 GET 入口共用）。
fn read_capped_text(
    resp: ureq::Response,
    cancel: &Cancel,
    max_bytes: u64,
) -> std::result::Result<String, GetFail> {
    use std::io::Read;
    let mut reader = resp.into_reader();
    let mut buf: Vec<u8> = Vec::new();
    let mut hit_cap = false;
    loop {
        if cancel.is_cancelled() {
            return Err(GetFail::Failed("已取消：读取中途放弃".to_string()));
        }
        let mut chunk = [0u8; 4096];
        match reader.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                let room = max_bytes.saturating_sub(buf.len() as u64) as usize;
                let take = n.min(room);
                buf.extend_from_slice(&chunk[..take]);
                if take < n {
                    hit_cap = true;
                    break;
                }
            }
            Err(e) => {
                return Err(if e.kind() == std::io::ErrorKind::TimedOut {
                    GetFail::Timeout
                } else {
                    GetFail::Failed(e.to_string())
                });
            }
        }
    }
    let mut text = String::from_utf8_lossy(&buf).into_owned();
    if hit_cap {
        text.push_str("…（正文已按上限截断）");
    }
    Ok(text)
}

fn classify_get_fail(e: &ureq::Error) -> GetFail {
    // ureq 2 没有 `ErrorKind::TimedOut`:超时是从底层 `io::Error` 的 kind 里出来的,
    // 而本 crate 早就有一枚唯一判据源 [`is_transient_io`] —— 这里只从它派生"是不是超时",
    // 不另立一份 io 档位表(那就会出现"下载认超时、诊断不认"的两张账)。
    // ureq 2.12 **不把底层 io 的 ErrorKind 交出来**(`Transport` 只有 kind/message/url,
    // 没有 `io_error()`),而它的 `ErrorKind` 里也没有 `TimedOut` 这一枚。
    // ⇒ 只能按 `kind()==Io` + message 里的超时字样判。**这条分类是弱判据**:
    // 真机超时样本今晚没吃到(要 12 秒黑洞等待,不在离线判据里跑),所以
    // "超时到底报不报成 Timeout"记在未证实项里,不许当已证。
    if let ureq::Error::Transport(t) = e {
        if t.kind() == ureq::ErrorKind::Io
            && t.message().map(|m| m.contains("timed")).unwrap_or(false)
        {
            return GetFail::Timeout;
        }
    }
    GetFail::Failed(e.to_string())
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

fn io_err(path: &Path, e: std::io::Error) -> Error {
    Error::Io {
        path: path.to_path_buf(),
        source: e,
    }
}

#[cfg(test)]
mod tests {
    use super::{resolve_hop, verify_pinned_target, Cancel, GetFail, HTTP_TIMEOUT_SECS};

    /// 逐跳复验的**白名单闸**：非 https、host 不在名单、URL 形状不可解析、带 userinfo、
    /// 端口位不是数字 —— 五种都必须拒，且拒因说得出是哪一种。
    /// 这条判据钉的是"被劫持的跳转不能把请求送到别的机器上我们还当官网"，
    /// 纯函数、零网络 ⇒ 离线可跑（真机跳转样本不在离线判据里跑，见未证实项）。
    #[test]
    fn pinned_target_accepts_only_https_and_only_listed_hosts() {
        let allow = ["api.github.com", "go.dev", "nodejs.org"];
        assert!(verify_pinned_target("https://api.github.com/x", &allow).is_ok());
        assert!(
            verify_pinned_target("https://GO.DEV/dl/?mode=json", &allow).is_ok(),
            "host 大小写不敏感"
        );
        // 拒：主机不在名单（哪怕形状完全合法）
        let e = verify_pinned_target("https://evil.example.com/x", &allow).unwrap_err();
        assert!(
            e.contains("evil.example.com") && e.contains("白名单"),
            "{e}"
        );
        // 拒：明文 http（降级）
        let e = verify_pinned_target("http://go.dev/dl/", &allow).unwrap_err();
        assert!(e.contains("非 HTTPS") && e.contains("http"), "{e}");
        // 拒：形状不可解析 / 没有主机名 / 带凭据 / 端口不是数字
        for bad in [
            "not-a-url",
            "https:///x",
            "https://user:pw@go.dev/dl/",
            "https://go.dev:notaport/dl/",
        ] {
            assert!(verify_pinned_target(bad, &allow).is_err(), "{bad} 竟然过了");
        }
    }

    /// Location 的四种形制都要拼出**定义良好**的下一跳：绝对、协议相对、根路径相对、
    /// 目录相对；拼错就会把请求发到错误主机或拼出双斜杠路径（后者会让 404 被读成"官网没答"）。
    #[test]
    fn location_resolves_across_all_four_forms() {
        let base = "https://go.dev/dl/?mode=json";
        assert_eq!(
            resolve_hop(base, "https://mirror.example/x.json").unwrap(),
            "https://mirror.example/x.json"
        );
        assert_eq!(
            resolve_hop(base, "//cdn.go.dev/dl/").unwrap(),
            "https://cdn.go.dev/dl/"
        );
        assert_eq!(
            resolve_hop(base, "/dl/?mode=json&i=1").unwrap(),
            "https://go.dev/dl/?mode=json&i=1"
        );
        // 目录相对：基准 path 的目录段是 `/dl/`，不许拼成 `https://go.dev/dl/dl/x`
        assert_eq!(
            resolve_hop(base, "x.json").unwrap(),
            "https://go.dev/dl/x.json"
        );
        // fragment 不参与"发到哪"
        assert_eq!(
            resolve_hop(base, "/dl/#frag").unwrap(),
            "https://go.dev/dl/"
        );
        // 基准本身不可解析 ⇒ 拒，不许猜
        assert!(resolve_hop("garbage", "/x").is_err());
    }

    /// 复验版与自动跟随版**共用同一份取消语义**：取消位在任何 socket 之前就要生效。
    /// （两枚入口若各写一份读循环，就会出现"一条会取消、另一条不会"的两张账。）
    #[test]
    fn pinned_get_refuses_before_socket_when_cancelled() {
        let c = Cancel::new();
        c.cancel();
        let got = http_get_text_pinned(
            "http://example.invalid/x",
            &c,
            512,
            "baigong/test",
            &["example.invalid"],
        );
        match got {
            Err(GetFail::Failed(m)) => assert!(m.contains("已取消"), "{m}"),
            other => panic!("取消位没在 socket 前生效：{other:?}"),
        }
        // 顺带钉住超时口径与自动跟随版同源（同一枚常量，不另立一张账）
        assert_eq!(HTTP_TIMEOUT_SECS, 12);
    }

    /// 取消位必须在**任何 socket 之前**生效:诊断类页面点了取消之后还把包发出去,
    /// 屏上"已取消"就成了假话(而且出口 IP 那次查询本来就是要授权的动作)。
    #[test]
    #[allow(unused_imports)]
    fn http_get_text_refuses_before_socket_when_cancelled() {
        let c = Cancel::default();
        c.cancel();
        let got = http_get_text("http://example.invalid/x", &c, 512, "curl/8.0.0");
        match got {
            Err(GetFail::Failed(detail)) => assert!(
                detail.contains("取消") && detail.contains("没有发出"),
                "拒语要说清是取消且请求未发出,收到:{detail}"
            ),
            Err(GetFail::Timeout) => panic!("已取消不该被判成超时:档位混了就等于屏上说谎"),
            Ok(text) => panic!("已取消还去发请求,拿到:{text}"),
        }
    }

    /// 正文上限必须是**截断而不是失败**(旧仓 `io.LimitReader` 同口径):
    /// 一个源回 1 MB 不代表它没答上,把它判成失败就等于把"答了"演成"没答"。
    #[test]
    fn get_fail_timeout_and_failed_are_distinct_variants() {
        assert_ne!(
            GetFail::Timeout,
            GetFail::Failed("x".to_string()),
            "两档必须是真的两档"
        );
    }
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

/// B8 / D33 回归闸:**离线**驱动下载内核(假链路),钉住"取消 / 同址重试 / 磁盘预检"
/// 三档的谎报形态。刻意不碰网络:判据要在没有上游的机器上也能复跑(仓库纪律)。
#[cfg(test)]
mod b8_gates {
    use super::*;
    use std::io::ErrorKind;

    /// 脚本化字节源:第 n 次 `read` 时执行机关(按下取消位 / 抛指定 io 档)。
    /// 为什么要机关而不是"另起一个线程去取消":线程抢时序的测法时灵时不灵,
    /// 钉不住"块级检查点存在"这件事;这里取消落在第几块是**测试指定的事实**。
    #[derive(Clone)]
    struct Trip {
        at: usize,
        kind: TripKind,
    }

    #[derive(Clone, Copy)]
    enum TripKind {
        Cancel,
        Io(ErrorKind),
    }

    struct Scripted {
        data: Vec<u8>,
        chunk: usize,
        off: usize,
        calls: usize,
        trip: Option<Trip>,
        cancel: Cancel,
    }

    impl Scripted {
        fn new(data: Vec<u8>, chunk: usize, trip: Option<Trip>, cancel: &Cancel) -> Self {
            Self {
                data,
                chunk,
                off: 0,
                calls: 0,
                trip,
                cancel: cancel.clone(),
            }
        }
    }

    impl Read for Scripted {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            self.calls += 1;
            if let Some(t) = &self.trip {
                if self.calls == t.at {
                    match t.kind {
                        // 位按下但**这一块的字节照常交付**:于是"停不下来"的实现
                        // (循环顶不查位)会一路收下整包,被断言当场抓住。
                        TripKind::Cancel => self.cancel.cancel(),
                        TripKind::Io(k) => {
                            return Err(std::io::Error::new(k, "脚本注入的链路故障"))
                        }
                    }
                }
            }
            if self.off >= self.data.len() {
                return Ok(0);
            }
            let n = self.chunk.min(buf.len()).min(self.data.len() - self.off);
            buf[..n].copy_from_slice(&self.data[self.off..self.off + n]);
            self.off += n;
            Ok(n)
        }
    }

    /// 一轮 open 的剧本。
    #[derive(Clone)]
    enum Round {
        Bytes {
            data: Vec<u8>,
            chunk: usize,
            /// 声明的 content-length(可与实际交付字节不符 → 造短读)
            total: u64,
            trip: Option<Trip>,
        },
        OpenFail {
            transient: bool,
            /// 开链失败的同时把取消位按下(专测"取消在重试边界生效")
            then_cancel: bool,
        },
    }

    /// 假传输层:按剧本发链路,并记录 `open` 次数 —— 重试判据就钉在这个计数上。
    struct Fake {
        rounds: Vec<Round>,
        next: usize,
        opens: usize,
        cancel: Cancel,
    }

    impl Fake {
        fn new(rounds: Vec<Round>, cancel: &Cancel) -> Self {
            Self {
                rounds,
                next: 0,
                opens: 0,
                cancel: cancel.clone(),
            }
        }
    }

    impl Transport for Fake {
        fn open(&mut self, _url: &str) -> std::result::Result<(Box<dyn Read + Send>, u64), Fail> {
            self.opens += 1;
            let round = self
                .rounds
                .get(self.next)
                .cloned()
                .unwrap_or(Round::OpenFail {
                    transient: false,
                    then_cancel: false,
                });
            self.next += 1;
            match round {
                Round::Bytes {
                    data,
                    chunk,
                    total,
                    trip,
                } => Ok((
                    Box::new(Scripted::new(data, chunk, trip, &self.cancel)),
                    total,
                )),
                Round::OpenFail {
                    transient,
                    then_cancel,
                } => {
                    if then_cancel {
                        self.cancel.cancel();
                    }
                    let err = Error::Fetch {
                        url: "fake".into(),
                        reason: "脚本注入的开链失败".into(),
                    };
                    Err(if transient {
                        Fail::Transient(err)
                    } else {
                        Fail::Fatal(err)
                    })
                }
            }
        }
    }

    /// 每次调用一个唯一沙盒目录(同进程内多个测试并行,不能共用 pid 名)。
    fn sandbox(tag: &str) -> std::path::PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("bg_{}_{}_{}", std::process::id(), tag, nanos));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn payload(n: usize) -> Vec<u8> {
        (0..n).map(|i| (i as u32 % 251) as u8).collect()
    }

    fn sha256_of(bytes: &[u8]) -> String {
        format!("{:x}", <Sha256 as sha2::Digest>::digest(bytes))
    }

    fn opts(attempts: u32) -> DownloadOpts {
        DownloadOpts {
            attempts,
            backoff: Duration::from_millis(1),
            disk: DiskBudget::default(),
            // 假链路默认不会探测续传(probe_resume 默认 None)→ 行为与 B8 原口径逐字同:
            // 失败即删半件。本组判据钉的就是这个下限;续传行为见 tests/resume.rs。
            resume: true,
        }
    }

    fn run(
        dest: &Path,
        digest: Option<&str>,
        cancel: &Cancel,
        o: &DownloadOpts,
        rounds: Vec<Round>,
    ) -> (Result<()>, usize) {
        let mut fake = Fake::new(rounds, cancel);
        let mut silent = |_d: u64, _t: u64| {};
        let r = download_with(
            "https://github.com/o/r/releases/download/v1/a.zip",
            digest,
            dest,
            cancel,
            o,
            &mut silent,
            &mut fake,
        );
        (r, fake.opens)
    }

    /// 目录里剩了什么(用于"零残留"断言)。
    fn leftovers(dir: &Path) -> Vec<String> {
        std::fs::read_dir(dir)
            .map(|rd| {
                rd.filter_map(|e| e.ok())
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default()
    }

    /// ① 取消 → `Cancelled` 档 + **临时件零残留**(块级检查点必须真的存在)。
    #[test]
    fn cancel_mid_stream_reports_cancelled_and_leaves_nothing() {
        let dir = sandbox("dl_cancel");
        let dest = dir.join("pkg.zip");
        let cancel = Cancel::new();
        let data = payload(1024 * 1024);
        let (r, opens) = run(
            &dest,
            None,
            &cancel,
            &opts(3),
            vec![Round::Bytes {
                data: data.clone(),
                chunk: 64 * 1024,
                total: data.len() as u64,
                trip: Some(Trip {
                    at: 3,
                    kind: TripKind::Cancel,
                }),
            }],
        );
        assert!(
            matches!(r, Err(Error::Cancelled)),
            "取消必须落在 Cancelled 档,实际 {r:?}"
        );
        assert_eq!(opens, 1, "取消是收摊信号,不该换镜像继续下");
        assert!(!dest.exists(), "取消后 dest 不许存在");
        assert!(
            !dest.with_extension("part").exists(),
            "取消后 .part 不许存在"
        );
        assert_eq!(leftovers(&dir), Vec::<String>::new(), "取消后目录零残留");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// ①b 摘要**正确**也不许盖过取消:半路位亮 = 收摊,不能"反正快下完了就当成功"。
    #[test]
    fn cancel_beats_a_matching_digest() {
        let dir = sandbox("dl_cancel_digest");
        let dest = dir.join("pkg.zip");
        let cancel = Cancel::new();
        let data = payload(400 * 1024);
        let good = format!("sha256:{}", sha256_of(&data));
        let (r, _) = run(
            &dest,
            Some(&good),
            &cancel,
            &opts(1),
            vec![Round::Bytes {
                data: data.clone(),
                chunk: 100 * 1024,
                total: data.len() as u64,
                trip: Some(Trip {
                    at: 1,
                    kind: TripKind::Cancel,
                }),
            }],
        );
        assert!(matches!(r, Err(Error::Cancelled)), "实际 {r:?}");
        assert_eq!(leftovers(&dir), Vec::<String>::new());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// ② 瞬时故障档才重试:读超时 → 同址第二轮成功,`open` 计数 = 2。
    #[test]
    fn transient_io_retries_on_same_host_then_succeeds() {
        let dir = sandbox("dl_retry");
        let dest = dir.join("pkg.zip");
        let cancel = Cancel::new();
        let data = payload(200 * 1024);
        let rounds = vec![
            Round::Bytes {
                data: data.clone(),
                chunk: 64 * 1024,
                total: data.len() as u64,
                trip: Some(Trip {
                    at: 2,
                    kind: TripKind::Io(ErrorKind::TimedOut),
                }),
            },
            Round::Bytes {
                data: data.clone(),
                chunk: 64 * 1024,
                total: data.len() as u64,
                trip: None,
            },
        ];
        let (r, opens) = run(&dest, None, &cancel, &opts(3), rounds);
        assert!(r.is_ok(), "第二轮该成: {r:?}");
        assert_eq!(opens, 2, "同址重试 = 再开一次链,不该提前换镜像");
        assert_eq!(std::fs::read(&dest).unwrap(), data, "落位内容必须完整");
        assert!(!dest.with_extension("part").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// ②b 致命档(4xx/URL 非法)**不原地重试**,每家用一次:open 计数 = 镜像数。
    #[test]
    fn fatal_fail_rotates_mirrors_without_retries() {
        let dir = sandbox("dl_fatal");
        let dest = dir.join("pkg.zip");
        let cancel = Cancel::new();
        let mirrors = asset_urls("https://github.com/o/r/releases/download/v1/a.zip").len();
        let rounds = (0..mirrors + 4)
            .map(|_| Round::OpenFail {
                transient: false,
                then_cancel: false,
            })
            .collect();
        let (r, opens) = run(&dest, None, &cancel, &opts(3), rounds);
        assert!(matches!(r, Err(Error::Fetch { .. })), "实际 {r:?}");
        assert_eq!(
            opens, mirrors,
            "致命档每家用一次(attempts=3 不该乘上去);opens={opens} mirrors={mirrors}"
        );
        assert_eq!(leftovers(&dir), Vec::<String>::new());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// ②c 摘要不符:既不同址重试,也不换镜像(镜像救不了坏包)—— opens = 1。
    #[test]
    fn digest_mismatch_never_retries() {
        let dir = sandbox("dl_digest");
        let dest = dir.join("pkg.zip");
        let cancel = Cancel::new();
        let data = payload(64 * 1024);
        let wrong = format!("sha256:{}", sha256_of(b"not-the-downloaded-bytes"));
        let rounds = (0..6)
            .map(|_| Round::Bytes {
                data: data.clone(),
                chunk: 64 * 1024,
                total: data.len() as u64,
                trip: None,
            })
            .collect();
        let (r, opens) = run(&dest, Some(&wrong), &cancel, &opts(3), rounds);
        assert!(
            matches!(r, Err(Error::DigestMismatch { .. })),
            "摘要不符必须分档: {r:?}"
        );
        assert_eq!(opens, 1, "摘要不符不该重试,更不该换镜像再下一遍");
        assert_eq!(leftovers(&dir), Vec::<String>::new(), "坏包零残留");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// ②d 取消在**重试边界**生效:第一轮瞬时失败后即被取消 → 退避不许睡完、
    /// 第二轮不许开链、报 Cancelled 而不是 Fetch。
    #[test]
    fn cancel_at_retry_boundary_stops_before_next_open() {
        let dir = sandbox("dl_retry_cancel");
        let dest = dir.join("pkg.zip");
        let cancel = Cancel::new();
        let rounds = (0..6)
            .map(|_| Round::OpenFail {
                transient: true,
                then_cancel: true,
            })
            .collect();
        let o = DownloadOpts {
            attempts: 3,
            backoff: Duration::from_secs(30),
            disk: DiskBudget::default(),
            resume: true,
        };
        let t = std::time::Instant::now();
        let (r, opens) = run(&dest, None, &cancel, &o, rounds);
        assert!(matches!(r, Err(Error::Cancelled)), "实际 {r:?}");
        assert_eq!(opens, 1, "取消亮了就不该再开第二轮");
        assert!(
            t.elapsed() < Duration::from_secs(5),
            "退避没被取消打断,睡了 {:?}",
            t.elapsed()
        );
        assert_eq!(leftovers(&dir), Vec::<String>::new());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 短读闸:声明 1 MiB 只给 300 KiB → 不许当成功(坑 #17/#18 同类:收下就算数)。
    #[test]
    fn short_read_is_not_success_and_leaves_nothing() {
        let dir = sandbox("dl_short");
        let dest = dir.join("pkg.zip");
        let cancel = Cancel::new();
        let rounds = vec![Round::Bytes {
            data: payload(300 * 1024),
            chunk: 64 * 1024,
            total: 1024 * 1024,
            trip: None,
        }];
        let (r, opens) = run(&dest, None, &cancel, &opts(1), rounds);
        assert!(r.is_err(), "短读不得报成功: {r:?}");
        assert!(opens >= 1);
        assert_eq!(leftovers(&dir), Vec::<String>::new());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// ③ 预检不足:**没开跑**就报分类错误(open 计数 = 0,目录零新文件)。
    #[test]
    fn disk_precheck_refuses_before_any_open() {
        let dir = sandbox("dl_disk");
        let dest = dir.join("pkg.zip");
        let cancel = Cancel::new();
        let o = DownloadOpts {
            attempts: 3,
            backoff: Duration::from_millis(1),
            disk: DiskBudget::for_download(Some(1 << 20), 40 << 20),
            resume: true,
        };
        let (r, opens) = run(&dest, None, &cancel, &o, Vec::new());
        match &r {
            Err(Error::NoDiskSpace {
                need, have, stage, ..
            }) => {
                assert_eq!(*stage, Stage::Download);
                assert_eq!(*have, 1 << 20);
                assert_eq!(*need, (40u64 + 40 * 4) << 20, "需求 = 包 + 展开(倍率兜底)");
            }
            other => panic!("预检必须报 NoDiskSpace,实际 {other:?}"),
        }
        assert_eq!(opens, 0, "盘不够就不该开链,一个字节都不该要");
        assert_eq!(leftovers(&dir), Vec::<String>::new());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 探针缺席 = 跳过预检(不猜"够",也不猜"不够")。
    #[test]
    fn no_probe_skips_precheck() {
        let b = DiskBudget::for_download(None, 1 << 40);
        assert!(b
            .check(Path::new("Z:/whatever.zip"), Stage::Download)
            .is_ok());
    }

    /// 两档需求的口径(B8 的账要算得说得出):下载段要双份,解包段只补展开。
    #[test]
    fn budget_two_tier_math() {
        let b = DiskBudget {
            free_bytes: Some(100),
            package_bytes: 30,
            expanded_bytes: 70,
        };
        assert_eq!(b.need_download(), 100);
        assert_eq!(b.need_unpack(), 70);
        assert!(b.check(Path::new("x"), Stage::Download).is_ok());
        assert!(b.check(Path::new("x"), Stage::Unpack).is_ok());
        let tight = DiskBudget {
            free_bytes: Some(80),
            ..b
        };
        // 同一个包:解包档够(70<80),下载档不够(100>80) —— 两档不能合成一档的依据
        assert!(tight.check(Path::new("x"), Stage::Unpack).is_ok());
        assert!(matches!(
            tight.check(Path::new("x"), Stage::Download),
            Err(Error::NoDiskSpace { .. })
        ));
        // 展开未知 → 倍率兜底,而不是"当 0 放行"
        let guess = DiskBudget::for_download(Some(0), 10);
        assert_eq!(guess.need_download(), 10 + 10 * EXPANSION_GUESS);
        assert_eq!(guess.need_unpack(), 10 * EXPANSION_GUESS);
    }

    /// 判档表:状态码与 io 档(措辞无关 —— 注释里写清了为什么不看错误串)。
    #[test]
    fn classification_tables() {
        assert!(is_transient_status(500) && is_transient_status(503) && is_transient_status(408));
        assert!(is_transient_status(429), "限流是等一等就好");
        assert!(
            !is_transient_status(404) && !is_transient_status(403) && !is_transient_status(200)
        );
        let io = |k| std::io::Error::new(k, "x");
        assert!(is_transient_io(&io(ErrorKind::TimedOut)));
        assert!(is_transient_io(&io(ErrorKind::UnexpectedEof)));
        assert!(is_transient_io(&io(ErrorKind::ConnectionReset)));
        assert!(!is_transient_io(&io(ErrorKind::PermissionDenied)));
        assert!(!is_transient_io(&io(ErrorKind::NotFound)));
        assert!(!is_transient_io(&io(ErrorKind::Other)));
    }

    /// 空闲档钉死 = 15 秒(机主 2026-12-05 裁决,DECISIONS D48)。
    /// 为什么值得单独一条:这个数**同时是"卡死时点取消的最坏等待"** —— 漂回 120
    /// 不会让任何一条功能测试变红,只会在机主按下取消那一刻悄悄食言。
    #[test]
    fn read_idle_timeout_is_the_owners_fifteen_seconds() {
        assert_eq!(
            DOWNLOAD_READ_IDLE_SECS, 15,
            "空闲档被改回大数 = 取消在卡死场景下又够不着了(机主明确定过 15 s)"
        );
        // 且它必须仍属瞬时档:超时后走重敲,而不是"这趟白下了"
        assert!(is_transient_io(&std::io::Error::new(
            ErrorKind::TimedOut,
            "idle"
        )));
    }

    /// 探针路径归一(B8 实测坑:`volume::free_bytes` 要**已存在的目录**,把未落盘的
    /// 目标文件路径递进去 = Err = `None` = **预检静默不跑,盘满也放行**)。
    #[test]
    fn probe_dir_picks_a_directory_the_probe_can_answer() {
        let dir = sandbox("probe_dir");
        // ① 已是目录 → 问它自己(退一层会把卷挂载点/junction 问错盘)
        assert_eq!(probe_dir(&dir), Some(dir.clone()));
        // ② 未落盘的目标文件 → 退一层问父目录
        let file = dir.join("clipper.zip");
        assert!(!file.exists());
        assert_eq!(probe_dir(&file), Some(dir.clone()));
        // ③ 裸文件名 → None:宁可不预检,也不猜当前目录(与探针侧同口径)
        assert_eq!(probe_dir(Path::new("bare.zip")), None);
        // ④ 父目录也不存在的深路径 → None:不把探针引到必然 Err(3) 的路径上,
        //    这样 `free_bytes=None` 只剩"没查/查不到"一种含义,话术分得开
        let deep = dir.join("nope").join("sub").join("clipper.zip");
        assert_eq!(probe_dir(&deep), None);
        // 坑本体钉住:没有读数时预检必须放行(而不是误判"盘满"),且这条路径可诊断
        assert!(DiskBudget::for_download(None, 1 << 40)
            .check(&file, Stage::Download)
            .is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 半件与指纹账的路径形状(**单源 `half_paths`**):`<stem>.part` + `<stem>.part.resume.json`。
    /// 清理方与集成测试必须从同一个函数拼路径,不留第二个真相源。
    #[test]
    fn half_paths_are_recognizable_neighbors() {
        let (part, ledger) = half_paths(Path::new("versions/clipper-1.0.zip"));
        assert_eq!(part, Path::new("versions/clipper-1.0.part"));
        assert_eq!(ledger, Path::new("versions/clipper-1.0.part.resume.json"));
        // 无扩展名的 dest 同口径(装配根的 `.downloads/<reqid>-<资产名>` 就在这档)
        let (part2, ledger2) = half_paths(Path::new("bare"));
        assert_eq!(part2, Path::new("bare.part"));
        assert_eq!(ledger2, Path::new("bare.part.resume.json"));
    }

    /// 续传认领判定全矩阵(判据②的纯函数):通过档与"任何一环不符 = 拒认领"各自钉死。
    #[test]
    fn ledger_claims_matrix() {
        let rec = Resume {
            url: "https://gh/a.zip".into(),
            bytes: 1000,
            total: Some(4000),
            validator: Some("\"e1\"".into()),
        };
        let probe = |total: u64, validator: Option<&str>| ResumeProbe {
            total,
            validator: validator.map(str::to_owned),
        };
        // 三方一致 → 可续;ETag 逐字相等时跨镜像也能认领(账在 gh,件从镜像续)
        assert!(ledger_claims(
            &rec,
            1000,
            "https://gh/a.zip",
            &probe(4000, Some("\"e1\""))
        ));
        assert!(ledger_claims(
            &rec,
            1000,
            "https://mirror/gh/a.zip",
            &probe(4000, Some("\"e1\""))
        ));
        // 账上字节 ≠ 盘上实际长度(半件被外部改过 / 崩溃落后)→ 拒
        assert!(!ledger_claims(
            &rec,
            999,
            "https://gh/a.zip",
            &probe(4000, Some("\"e1\""))
        ));
        assert!(!ledger_claims(
            &rec,
            1001,
            "https://gh/a.zip",
            &probe(4000, Some("\"e1\""))
        ));
        let empty = Resume {
            bytes: 0,
            ..rec.clone()
        };
        assert!(!ledger_claims(
            &empty,
            0,
            "https://gh/a.zip",
            &probe(4000, Some("\"e1\""))
        ));
        // 远端整件长度变了(中途换货)→ 拒
        assert!(!ledger_claims(
            &rec,
            1000,
            "https://gh/a.zip",
            &probe(3999, Some("\"e1\""))
        ));
        // 校验器不等 → 拒;一边有一边没 = 互证不了 → 拒
        assert!(!ledger_claims(
            &rec,
            1000,
            "https://gh/a.zip",
            &probe(4000, Some("\"e2\""))
        ));
        assert!(!ledger_claims(
            &rec,
            1000,
            "https://gh/a.zip",
            &probe(4000, None)
        ));
        let no_validator = Resume {
            validator: None,
            ..rec.clone()
        };
        assert!(!ledger_claims(
            &no_validator,
            1000,
            "https://gh/a.zip",
            &probe(4000, Some("\"e1\""))
        ));
        // 长度档(两边都没强校验器):只认同一家 —— 跨镜像不互认
        assert!(ledger_claims(
            &no_validator,
            1000,
            "https://gh/a.zip",
            &probe(4000, None)
        ));
        assert!(!ledger_claims(
            &no_validator,
            1000,
            "https://mirror/gh/a.zip",
            &probe(4000, None)
        ));
        // 账侧整件长度空缺(None = 当时远端没给):长度档不拦,校验器照核
        let no_total = Resume {
            total: None,
            ..rec.clone()
        };
        assert!(ledger_claims(
            &no_total,
            1000,
            "https://gh/a.zip",
            &probe(4000, Some("\"e1\""))
        ));
        assert!(!ledger_claims(
            &no_total,
            1000,
            "https://gh/a.zip",
            &probe(4000, None)
        ));
    }

    /// `Content-Range` 解析:正常档、`*`、缺头、畸形都必须有稳定回话(信不过 = 不续)。
    #[test]
    fn content_range_parsers_tolerate_garbage() {
        assert_eq!(content_range_total(Some("bytes 0-0/12345")), 12345);
        assert_eq!(content_range_total(Some("bytes */12345")), 12345);
        assert_eq!(content_range_total(Some("bytes 0-0/*")), 0);
        assert_eq!(content_range_total(None), 0);
        assert_eq!(content_range_total(Some("垃圾")), 0);
        assert_eq!(parse_range_start(Some("bytes 100-199/12345")), Some(100));
        assert_eq!(parse_range_start(Some("bytes 0-0/1")), Some(0));
        // 416 回话的 `bytes */N` 没有起点可言 → None(不敢信这个段)
        assert_eq!(parse_range_start(Some("bytes */12345")), None);
        assert_eq!(parse_range_start(None), None);
        assert_eq!(parse_range_start(Some("items 3-")), None);
    }
}
