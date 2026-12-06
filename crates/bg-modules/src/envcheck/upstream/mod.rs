//! envcheck 官网版本对照的**解析层**(`UpstreamProbe` 注入缝的"逐家抄完"半边)。
//!
//! ## 这块住什么、不住什么
//! 住:每家站点的**端点形状 + 正式版口径 + 纯解析函数**(站点原文 → 结构化版本行)。
//! 不住:HTTP(红线③:出网在装配根 `bg-app`,经 `bg_artifact::fetch::http_get_text`)、
//! 缓存与 TTL(旧仓 `remoteversion/cache.go:10-11` 的 10 分钟新鲜期 + stale-if-error
//! 由注入件实现)、把版本行投进屏上话术(`collect.rs::upstream_query`,原样不动)。
//!
//! ## 为什么不能一把注上去(主会话 2026-12-07 取证,MODULES §7.3 末段)
//! 这一族八家**每家一套站点/API**,`bg_artifact::fetch::releases_blocking(Source::Github)`
//! 只覆盖 GitHub Releases 形态;git 那家虽走 GitHub API,但口径是"tag 里必须带
//! `.windows.<非零修订>`",GitHub 源给不出这个筛选。本模块按家逐字抄清,抄完几家注几家。
//!
//! ## 本批已抄完的六家(端点逐字出处见各文件头注)
//! | 家 | 站点端点 | 正式版口径的一句话摘要 |
//! |---|---|---|
//! | `git` | `api.github.com/repos/git-for-windows/git/releases?per_page=10` | draft/prerelease 出局 + tag 必须 `X.Y.Z.windows.<非零>` + 截 5 |
//! | `go` | `go.dev/dl/?mode=json` | `stable` 字段为真才入 + `X.Y[.Z]` 三段补零 + 取两条版本线(stable/oldstable) |
//! | `node` | `nodejs.org/dist/index.json` + `raw.githubusercontent.com/nodejs/Release/main/schedule.json` | 版本必须 `v?X.Y.Z` 整三段(alpha/beta 后缀出局)+ 日期真实 + 按 schedule 判 LTS/Current 通道,LTS 行只认带 LTS 代号的那条 |
//! | `python` | `www.python.org/api/v2/downloads/release/?is_published=true&pre_release=false` + `devguide.python.org/versions/` | 名称必须逐字 `Python X.Y.Z` 三段(rc/beta/install manager 出局)+ `major==3` + 发布日 RFC3339 可解 + 生命周期表只认 bugfix/security |
//! | `dotnet` | `builds.dotnet.microsoft.com/dotnet/release-metadata/releases-index.json` | support-phase 只认 active/maintenance(preview/eol 整线出局)+ release-type 只认 lts/sts(未知值报错)+ 版本以 `latest-runtime` 为准且必须三段无后缀 + eol-date 已过出局 |
//! | `java` | `api.adoptium.net/v3/info/available_releases` + `/v3/assets/feature_releases/<N>/ga?...` | `release_type=="ga"` + `vendor=="eclipse"` + `version_data.major==N` + 必须挂着 windows/x64/jdk/hotspot/jdk 那条 binaries |
//!
//! ## 没抄的两家(见交付汇报"未做"栏)
//! `npmregistry`(registry.npmjs.org,包名口径与 dist-tags 语义未逐字核)、
//! `ompversion`/`ompofficial`(omp.sh 自有站点,响应形状未取证)。
//!
//! ## "今天"是参数,不是时钟
//! `node`(schedule 的 start/lts/maintenance/end 比较)与 `dotnet`(eol-date 过期判定)在旧仓读
//! `time.Now()`;这里一律收 `today: &str`(`YYYY-MM-DD`)由调用方传,判据才能离线钉死。
//! 调用方必须传**日期串**——旧仓是 `now.UTC().Format("2006-01-02")` 的字典序比较,
//! 传错形状会让 eol 判定整个失效。

//! ## R 条目:装配根(bg-app)落 `UpstreamProbe` 适配器时要写的东西
//! 本模块**不出网**(红线③:`xtask/src/gate.rs` 的层表把 `ureq` 只记在 `bg-artifact`,
//! 而 `bg-modules` 的允许边是 `bg-kernel`/`bg-artifact`/`bg-process`)。取数由装配根做,
//! 形状是**闭包交进来**的,所以本 crate 里既没有 socket 也没有测试用的假响应:
//!
//! ```ignore
//! // 1) 接缝本体(`collect.rs::UpstreamProbe`,已存在,一行没动):
//! //    fn releases(&self, tool: &str) -> Result<UpstreamView, String>;
//! // 2) 取数件:引擎已有的那颗(逐字签名,`bg-artifact/src/fetch.rs:1702-1707`):
//! //    pub fn http_get_text(url: &str, cancel: &Cancel, max_bytes: u64, user_agent: &str)
//! //        -> std::result::Result<String, GetFail>;
//! //    失败两档:`GetFail::Timeout` / `GetFail::Failed(原文)`;`Cancel` 来自 `bg_artifact::Cancel`。
//! impl UpstreamProbe for EnvUpstream {
//!     fn releases(&self, tool: &str) -> Result<UpstreamView, String> {
//!         // 每颗端点一次 GET;UA 与 publicip 那颗共用("curl/8.0.0")还是用宿主 UA
//!         // ("baigong/<版本>")由机主定 —— 六个端点今天用 `baigong/0.0.1` 实测全 200,
//!         // 所以**不必**照抄 hanxi 的 Accept/X-GitHub-Api-Version 头:`http_get_text` 也塞不进自定义头。
//!         let mut bodies = Vec::new();
//!         for req in upstream::plan(tool) {
//!             bodies.push(fetch_one(&req, &self.cancel)?); // http_get_text + 失败映射成 String
//!         }
//!         let mut reading = upstream::parse(tool, &today(), &self.local_version(tool), &bodies)?;
//!         if let Some(features) = reading.pending {
//!             // java:第二批端点由第一批的响应决定(旧仓 remote.go:71-76)
//!             let mut pages = Vec::new();
//!             for f in features {
//!                 let req = upstream::Request {
//!                     url: upstream::java::feature_endpoint(f),
//!                     headers: upstream::java::HEADERS,
//!                     max_bytes: upstream::java::PAGE_MAX_BYTES,
//!                 };
//!                 pages.push((f, fetch_one(&req, &self.cancel)?));
//!             }
//!             reading.channels = upstream::java::channels(
//!                 &pages.iter().map(|(f, b)| (*f, b.as_str())).collect::<Vec<_>>(),
//!             )?;
//!         }
//!         upstream::ordering::prioritize_local_line(&mut reading.channels, &self.local_version(tool), tool);
//!         Ok(UpstreamView {
//!             releases: upstream::ordering::flatten(&reading.channels, self.cache_is_stale(tool)),
//!             fetched_at_ms: self.cached_at_ms(tool),
//!         })
//!     }
//! }
//! ```
//! **口径逐条对齐旧仓**(`remoteversion/`):
//! - 缓存:每家一枚,新鲜期 `cache.go:10-11` 的 **10 分钟**;期内不发请求;
//!   过期后重取失败 ⇒ 回吐旧数据并把每行 `stale` 置真(`cache.go:44-52` +
//!   `gitversion/remote.go:76-84` 的同款折叠),**从未成功过**才 Err;
//! - 失败映射:`GetFail::Timeout` → 超时话术,`GetFail::Failed(原文)` → 原文透传;
//!   两档都**不许**折成 `Ok(空)`(`collect.rs::UpstreamProbe` 的头注就是这条);
//! - 并发合并:旧仓 `Cache` 全程持锁 ⇒ 同一家并发只走一次网络;百工侧同一颗 `Mutex` 即可;
//! - 取消:`Cancel` 是**可选**的(接缝签名里没有它),但 `http_get_text` 每次读体都查位,
//!   所以适配器自己带一颗 `Cancel` 并挂到 UI 的取消流上(`publicip::diag::RemoteProbe` 同形);
//! - 未注入 = `has_upstream()==false` ⇒ `collect.rs` 走缺件档(红线③),屏上说"这条链没接上"。
//!
//! **两条引擎缺口(接线前必须知道,别当"注上就好")**:
//! 1. **同步阻塞**:`http_get_text` 是同步的(12s 总超时,`fetch.rs:67,1666`),而
//!    `EnvCheck::rpc` 的只读分支今天直接跑在 async 任务上(`mod.rs` 的 `collect::reply`)⇒
//!    适配器要在 `bg-app` 侧把 `upstream.query` 那颗也裹进 `spawn_blocking`(npm 装/升已经这么做了,
//!    见 `mod.rs::rpc` 的头注),否则一次官网查询会把 worker 按住 12 秒。
//! 2. **重定向落点不复验**:旧仓 `remoteversion/http.go:33-44` 每跳都复验"仍在官方 host 白名单 + https";
//!    `http_get_text` 用的是 `get_agent()` 的默认跟随策略,拿不到中间 `Location` 也就没法拒。
//!    ⇒ 要么在 `bg-artifact` 另开一枚 `redirects(0)` 的复验版(改的是 bg-artifact,归主会话),
//!    要么承认这条偏差并记进 §7.3 —— 两种都行,**不能既不复验也不记**。
//!
//! **接缝今天给不出的三句话(旧仓有,百工的扁平 `UpstreamView` 装不下)**:
//! 1. python 的"跨 minor 版本线不视为普通补丁升级"(旧仓 `service.go:293-301`);
//! 2. java 的"本机发行版不是 Temurin ⇒ 补丁版本不能直接比较"(`service.go:253-256` +
//!    `javaversion.RelationFor` 的 vendor 闸 —— `facts::compare_versions` 不看 vendor);
//! 3. dotnet 的"本机线已超官方支持范围,仅展示最新支持线"(`models.go:34-47` 的
//!    `SelectChannels` 第二返回值 + `service.go:364-368`)。
//!    这三条都要**通道位 + 本机版本**一起才说得出口;要屏上原样,得把接缝从
//!    `Vec<Release>` 扩成带通道的形态(改 `collect.rs` 会破既有判据,归主会话裁)。
//!
//! **翻 `!has_upstream()` 的前置**(`crates/bg-app/tests/native_wiring.rs:135`):
//! 六家的解析与端点已逐字抄完(本模块),但 `npmregistry` / `ompversion` / `ompofficial`
//! 三家还没抄 ⇒ 要么接线时只注这六家、其余家 `releases()` 直接 Err(屏上那格落"查询失败",
//! 不是"没有新版"),要么等三家抄齐再注。这条断言由主会话裁,本子任务不动 bg-app。

pub mod dotnet;
pub mod git;
pub mod go;
pub mod java;
pub mod node;
pub mod ordering;
pub mod python;
mod util;

/// 一条官网正式版行(与 `collect::Release` 的差别:解析层不带 stale 位,那是缓存层的事)。`published` 是 `YYYY-MM-DD`,旧仓解析失败时给空串(不猜日期)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub version: String,
    pub published: String,
}

/// 一条官方发布通道(对应旧仓 `remoteversion.Channel` 的取数侧字段;
/// relation 那一档不在这里 —— `collect.rs::upstream_query` 自己算,别做第二套)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Channel {
    pub key: String,
    pub label: String,
    pub detail: String,
    pub releases: Vec<Row>,
}

impl Channel {
    /// 通道头版本(旧仓 `channels[i].Releases[0].Version` 的同款取法);空通道给空串。
    pub fn head(&self) -> &str {
        self.releases
            .first()
            .map(|r| r.version.as_str())
            .unwrap_or("")
    }
}

// ── 调度面:端点形状 + 一次解析(零 HTTP;取数由调用方经闭包交进来)──────────────

/// 一次出网请求的**形状**(URL + 固定头 + 正文上限),逐字抄旧仓的常量。
/// 上限的口径差异要记着:旧仓 `remoteversion.Fetch` 是 Content-Length 预检 + LimitReader
/// **超限报错**;百工的 `bg_artifact::fetch::http_get_text` 是**超限截断并如实标注**
/// (见 fetch.rs 头注)⇒ 超大响应会被截成半截 JSON,解析必然报错落 Err —— 结果同向
/// (都不演"没有新版"),但屏上的原因串不同,别按旧仓原文猜。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub url: String,
    pub headers: &'static [(&'static str, &'static str)],
    pub max_bytes: u64,
}

/// 该家**第一批**要抓的端点(java 的第二批按通道信息派生,见 `java::features`)。
pub fn plan(tool: &str) -> Vec<Request> {
    match tool {
        "git" => vec![Request {
            url: git::ENDPOINT.to_string(),
            headers: git::HEADERS,
            max_bytes: git::MAX_BYTES,
        }],
        "go" => vec![Request {
            url: go::ENDPOINT.to_string(),
            headers: go::HEADERS,
            max_bytes: go::MAX_BYTES,
        }],
        "node" => vec![
            Request {
                url: node::INDEX_ENDPOINT.to_string(),
                headers: node::HEADERS,
                max_bytes: node::INDEX_MAX_BYTES,
            },
            Request {
                url: node::SCHEDULE_ENDPOINT.to_string(),
                headers: node::HEADERS,
                max_bytes: node::SCHEDULE_MAX_BYTES,
            },
        ],
        "python" => vec![
            Request {
                url: python::RELEASES_ENDPOINT.to_string(),
                headers: python::RELEASES_HEADERS,
                max_bytes: python::RELEASES_MAX_BYTES,
            },
            Request {
                url: python::LIFECYCLE_ENDPOINT.to_string(),
                headers: python::LIFECYCLE_HEADERS,
                max_bytes: python::LIFECYCLE_MAX_BYTES,
            },
        ],
        "dotnet" => vec![Request {
            url: dotnet::ENDPOINT.to_string(),
            headers: dotnet::HEADERS,
            max_bytes: dotnet::MAX_BYTES,
        }],
        // 第一批只要通道信息;feature 线的条数由响应决定(旧仓 remote.go:71-76)
        "java" => vec![Request {
            url: java::info_endpoint(),
            headers: java::HEADERS,
            max_bytes: java::INFO_MAX_BYTES,
        }],
        _ => Vec::new(),
    }
}

/// 下载页(屏上"去下载"跳转的固定地址;旧仓每家的 `DownloadPageURL()`)。
pub fn download_page(tool: &str) -> Option<&'static str> {
    match tool {
        "git" => Some(git::DOWNLOAD_PAGE),
        "go" => Some(go::DOWNLOAD_PAGE),
        "node" => Some(node::DOWNLOAD_PAGE),
        "python" => Some(python::DOWNLOAD_PAGE),
        "dotnet" => Some(dotnet::DOWNLOAD_PAGE),
        "java" => Some(java::DOWNLOAD_PAGE),
        _ => None,
    }
}

/// 一次官网读数的解析结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading {
    /// 通道(已按旧仓默认顺序排好;**未**做本机线置顶,见 `prioritize_local_line`)。
    pub channels: Vec<Channel>,
    /// java 专用:第一批响应里读出的 feature 线(其余家为 None)。
    pub pending: Option<Vec<u64>>,
}

/// 把一家的响应体解析成通道。`bodies` 与 `plan(tool)` 同序;java 的第二批走 `java::channels`。
pub fn parse(tool: &str, today: &str, local: &str, bodies: &[String]) -> Result<Reading, String> {
    let need = match tool {
        "git" | "go" | "dotnet" => 1,
        "node" | "python" => 2,
        "java" => 1,
        other => return Err(format!("未取证的官网源: {other}")),
    };
    if bodies.len() < need {
        return Err(format!(
            "{tool} 官网响应不足:需要 {need} 份,实到 {}",
            bodies.len()
        ));
    }
    let mut channels = match tool {
        "git" => git::releases(&bodies[0]).map(|rows| {
            vec![Channel {
                key: "stable".to_string(),
                label: "Stable".to_string(),
                detail: String::new(),
                releases: rows,
            }]
        })?,
        "go" => go::channels(&bodies[0])?,
        "node" => node::channels(&bodies[0], &bodies[1], today)?,
        "python" => {
            let catalog = python::catalog(&bodies[0], &bodies[1])?;
            python::channels(local, &catalog)
        }
        "dotnet" => dotnet::channels(&bodies[0], today)?,
        "java" => {
            let features = java::features(&bodies[0])?;
            return Ok(Reading {
                channels: Vec::new(),
                pending: Some(features),
            });
        }
        _ => unreachable!("上面的 need 已挡住"),
    };
    channels.retain(|c| !c.releases.is_empty());
    Ok(Reading {
        channels,
        pending: None,
    })
}
