//! guoheview(果核看图 / GuoheView)方言判据与**实测事实**的单源
//! (数值与词表一律住这里,`spec.rs`/`mod.rs` 只引用)。
//!
//! # 取证口径(2026-12-07 现场重取,不采信任何二手读数)
//! - 一手代码:`../hanxi/internal/modules/guoheview/` 全目录逐文件读完
//!   (`module.go`/`service.go`/`store.go`/`models.go` + `version/`5 件 + `instance/`4 件),
//!   目录册条目 `../hanxi/internal/app/catalog.go:199-208` 逐字抄;
//! - 版本面:**官方发布接口的原始响应**(DECISIONS D64 指定的取证途径 —— 只读接口文本,
//!   **没有下载任何包文件**):
//!   `GET https://rj.lovestu.com/download/gh_view` → HTTP 200 `application/json; charset=utf-8`,
//!   `GET 同址?channel=beta` → HTTP 200;两通道响应逐字段冻结在 [`MEASURED_FEED_ROWS`];
//!   另对便携 zip 的直链做了一次 `GET` + `Range: 0-0`(只为拿 `Location:` 头,验证它**是 302
//!   重定向**、真实载荷在 `/uploads/releases/190/rf_<随机>.zip` 上 ⇒ 资产名只存在于接口 JSON,
//!   重定向后的 URL 里没有任何版本/形态信息可核对;响应体 1 字节,未落盘);
//! - 本机取证:果核看图**未装在这台机器上**(`%APPDATA%\baigongdata\versions` 只有
//!   airsnip/flclash/frpc;全盘用户目录无 `GuoheView.exe`;hanxi 数据根 `hanxidata/` 不存在)
//!   ⇒ 包内布局只能引 hanxi 的 3.2.7 时代实测,**3.5.0.132 的 zip 内部形制 = 未证实**,
//!   凡依赖它的取值都在本文件就地标注,不假装复核过。
//!
//! # 本模块最重要的一条性质:它是**上游只有一个当前版本**的 JSON 接口
//! 与 GitHub Releases 家族的本质差别(逐条一手,勿照抄模板):
//! - 远程表**至多两条**(stable 一条 + 构建号更高的 beta 一条),**没有历史版本**
//!   (`version/remote.go:222-224` 的缓存合流、`module.go:9-10` 包注「远程列表至多两条、
//!   无历史版本,回滚依赖「导入本地」」);
//! - 版本号是**四段构建号** `version + "." + version_code`(`remote.go:120`,形状闸
//!   `^\d+\.\d+\.\d+\.\d+$` 在 `remote.go:39`),上游 JSON 里**没有 tag、没有发布时间**;
//! - 官方摘要**只有 MD5**(`remote.go:56-61` 的 apiFile 字段;`downloader.go:19-21` 原注
//!   「弱摘要仅作完整性、不作发布者信任」)⇒ 它落在百工 `digest_grade` 的
//!   **Weak 档**(`bg-artifact/src/releaseinfo.rs:399`),而 `require_official_digest`
//!   填 true 会把 Weak 一并剔掉(`spec.rs:1458-1462`)⇒ 本家**必须留 false**,
//!   否则版本表从第一天起就是空的;真正的"必检"缺口见 [`ENGINE_GAPS`] 第 2 条。
//!
//! # 文件关联(D64,本批明确不碰)
//! hanxi `internal/modules/guoheview/` 全目录 grep `assoc` / `HKCR` /
//! `Software\Classes` / `.jpg` / `文件关联` / `默认程序` = **零命中**(本波亲自复核),
//! 官方接口响应里也**没有任何"设为默认/关联"字段**([`MEASURED_FEED_KEYS`] 是全部键集)。
//! ⇒ 百工侧**未接管文件关联**,声明面与判据一律如实这么写;接管与否归机主裁决(D64)。

use bg_artifact::fetch::Asset;

// ─────────────────────────────────────────────────────────────────────────
// 一、身份与目录册(逐字对照 hanxi)
// ─────────────────────────────────────────────────────────────────────────

/// 模块 id(hanxi `module.go:34` `const ID = "guoheview"`,兼作通知/事件的 moduleID)。
pub const ID: &str = "guoheview";
/// 展示名(hanxi `catalog.go:200` `Name: "果核看图"` 与 `module.go:54` `Info().Name` 同值)。
pub const NAME_CN: &str = "果核看图";
/// catalog.go:201 的**长 Description 原文**(逐字,含全角冒号与其后的子功能枚举):
/// 「果核看图 GuoheView 极速 RAW 图片查看器：官方发布接口版本管理、JobObject 托管启停与窗口唤起」。
/// 与 `module.go:56` 的 `Info().Description` 逐字相同(两处同源,不存在裁不裁的分歧)。
pub const CATALOG_DESCRIPTION_RAW: &str =
    "果核看图 GuoheView 极速 RAW 图片查看器：官方发布接口版本管理、JobObject 托管启停与窗口唤起";
/// 按 `crates/bg-modules/src/registry.rs:29-32` 的裁剪口径(取到最先出现的「。」/「；」/「：」
/// 为止,尾部括号附注整段丢弃)预裁的**成品**:原文只有一个分隔符 = 首个「：」,
/// 其后是子功能列举 ⇒ 丢弃;无尾部括号 ⇒ 无第二段可丢。
pub const CATALOG_DESCRIPTION_CUT: &str = "果核看图 GuoheView 极速 RAW 图片查看器";
/// 组归属(hanxi `catalog.go:202` `Category: "desktop"`;`module.go:65` Nav
/// `Group: extapi.GroupDesktop` 同词 ⇒ 两证一致)。
pub const CATEGORY: &str = "desktop";
/// hanxi 目录册的 Capabilities(catalog.go:204,托管三件套 + 托盘命令)。
pub const HANXI_CAPABILITIES: &[&str] = &["hosted-versions", "managed-process", "tray-commands"];
/// hanxi 目录册的 Entrypoints(catalog.go:205):RPC/Navigation/Search/**Tray** 四件。
/// Tray 位在百工侧的对应物是 `module.go:97-103` 的 TrayCommands(id `launch`、
/// 标签「启动果核看图」),它复用同一个 OpenWindow 入口,不是第五个动词。
pub const HANXI_ENTRYPOINTS: &[&str] = &["rpc", "navigation", "search", "tray"];
/// hanxi 侧的实现版本(module.go:55 `Version: "0.1.0"`)—— 与被管工具版本**无关**。
pub const HANXI_IMPL_VERSION: &str = "0.1.0";
/// Nav 条目(module.go:65):路由 `/ext/guoheview`、Order 85、图标 `app:guoheview`。
/// 图标轨在百工侧**尚未登记**(`registry.rs:201-217` 的值对表里没有这一行 ⇒ 回落 `i:box`),
/// 见 [`ENGINE_GAPS`] 第 6 条。
pub const HANXI_NAV_ROUTE: &str = "/ext/guoheview";

// ─────────────────────────────────────────────────────────────────────────
// 二、发布接口形制(上游真身:果核自建 JSON 接口,非 GitHub)
// ─────────────────────────────────────────────────────────────────────────

/// stable 通道端点(hanxi `version/remote.go:27` `productBase`)。**上游闭源 freeware**
/// (`module.go:8`「闭源 freeware,发布源 rj.lovestu.com」)⇒ 没有仓库页可跟。
pub const PRODUCT_BASE: &str = "https://rj.lovestu.com/download/gh_view";
/// beta 通道的查询串(hanxi `remote.go:84-86`:`channel == "beta"` 才追加)。
pub const BETA_QUERY: &str = "?channel=beta";
/// beta 通道端点(remote.go:85 的拼接结果)。
pub const BETA_URL: &str = "https://rj.lovestu.com/download/gh_view?channel=beta";
/// 官网(hanxi `remote.go:28` `siteURL`,消费点 `remote.go:36 SiteURL()` →
/// `service.go:563 RepositoryURL()` / `:573 OpenRepository()`)。
/// 它是百工 `Spec::repo_url` 的取值来源:上游**未开源**,这颗入口指向的是官网页而非仓库页
/// (hanxi 前端的钮词就是「官网」,`frontend/src/adapters/guoheview.ts:180-186`)。
pub const SITE_URL: &str = "https://pic.ghxi.com";
/// 远程版本内存缓存 TTL(hanxi `remote.go:32` `cacheTTL = 10 * time.Minute`;
/// 消费点 `remote.go:204-207`,stale-if-error 降级在 `:209-213`)。
pub const FEED_CACHE_TTL_MS: u64 = 600_000;
/// 接口 `code` 字段**不可作判据**的实证:hanxi `remote.go:78-81` 原注「实测 stable 返 0、
/// public-files 类接口返 200,不可靠 —— 以 HTTP 200 + data.files 非空为准」。
pub const CODE_FIELD_IS_UNRELIABLE: bool = true;
/// 响应 JSON 的**全部键集**(2026-12-07 实测,逐字):外层 `code`/`data`;
/// `data` = `product_code`/`channel`/`version`/`version_code`/`download_url`/`files`;
/// `files[]` = `id`/`name`/`url`/`size`/`md5`。**没有** tag/published_at/摘要算法字段/
/// 关联开关 ⇒ D64 缺的那条证据"接口里是否带设为默认开关"当场有了答案:**没有**。
pub const MEASURED_FEED_KEYS: &[&str] = &[
    "code",
    "data.product_code",
    "data.channel",
    "data.version",
    "data.version_code",
    "data.download_url",
    "data.files[].id",
    "data.files[].name",
    "data.files[].url",
    "data.files[].size",
    "data.files[].md5",
];
/// 归一化四段版本形状(hanxi `remote.go:39` `fourSegVersion`)。
/// 百工侧的执行形态 = [`is_four_segment`](与正则同判据,零 regex 依赖,全仓纪律)。
pub const FOUR_SEG_SHAPE: &str = "^\\d+\\.\\d+\\.\\d+\\.\\d+$";
/// 官方摘要形状(hanxi `version/downloader.go:21` `md5HexRe = ^[0-9a-fA-F]{32}$`;
/// 拒无摘要安装的兜底闸在 `manager.go:198-202`)。
pub const MD5_SHAPE_LEN: usize = 32;
/// 通道字段缺省档(hanxi `remote.go:131-135`:`channel` 为空串时按 stable 处理)。
pub const DEFAULT_CHANNEL: &str = "stable";
/// beta 是否算预发布(hanxi `remote.go:139` `IsPre: channel == "beta"` 的判据形)。
pub const BETA_IS_PRE: bool = true;
/// beta 进列表的**唯一**条件:构建号严格大于 stable(hanxi `remote.go:222-224`
/// 「beta 构建号不高于 stable 时剔除(实测 beta 通道会滞后于已转正的正式版,
/// 列出只会误导用户"降级")」;比较核 `buildOf` 在 `remote.go:231-241`)。
pub const BETA_ENTRY_RULE: &str = "buildOf(beta) > buildOf(stable)";
/// 下载客户端总超时(hanxi `manager.go:64` `netx.NewClient(10*time.Minute, nil)`);
/// 同 URL 多轮重试、**无镜像生态**(`downloader.go:23-29` 原注 + `maxRetries = 2`)。
pub const DOWNLOAD_BUDGET_MS: u64 = 600_000;
pub const DOWNLOAD_RETRIES: u32 = 2;

/// 两通道的**实测行**(2026-12-07;`version`+`build` 合成 hanxi 的 `v<四段>` 形,
/// 见 [`four_segment`])。形制 = `(通道, version, version_code, 合成版本)`。
pub const MEASURED_FEED_ROWS: &[(&str, &str, u32, &str)] = &[
    ("stable", "3.5.0", 132, "v3.5.0.132"),
    ("beta", "3.5.7", 136, "v3.5.7.136"),
];
/// 实测资产名谱(逐字,含中文与 `(beta)` 括号段)。
/// **本家判据的第一号依据**:资产名里同时带四段版本段与中文形态词,
/// 且 beta 的形态词与扩展名之间多了一段 `(beta)` —— 任何把
/// 「`-便携版.zip`」当**尾锚**的 glob 会在 beta 行当场挑不中(判据
/// `tests/guoheview_spec.rs::portable_pattern_hits_both_channels_and_rejects_the_rest`)。
pub const MEASURED_ASSET_NAMES: &[&str] = &[
    "GuoheView_v3.5.0.132-安装包.exe",
    "GuoheView_v3.5.0.132-便携版.7z",
    "GuoheView_v3.5.0.132-便携版.zip",
    "GuoheView_v3.5.7.136-安装包(beta).exe",
    "GuoheView_v3.5.7.136-便携版(beta).7z",
    "GuoheView_v3.5.7.136-便携版(beta).zip",
];
/// 实测的便携 zip 资产三元组(name, size, md5)。
/// MD5 一律小写 32 hex(hanxi `remote.go:127-130` 先 ToLower 再比长度)。
pub const MEASURED_PORTABLE_ZIPS: &[(&str, u64, &str)] = &[
    (
        "GuoheView_v3.5.0.132-便携版.zip",
        9_974_502,
        "43d515734f333a502611a18ac9341b64",
    ),
    (
        "GuoheView_v3.5.7.136-便携版(beta).zip",
        10_533_742,
        "3098a0b587ec19595d43729cfc1c9cd2",
    ),
];
/// 实测的**非便携/非 zip** 资产(一律不许放行):安装包 exe 与便携 .7z
/// (hanxi 排除 .7z 的一手理由:`version/models.go:16-18`「.7z(需外部解压依赖)不适合隔离托管」;
/// 排除安装器的理由:`manager.go:26`「存在则 config.ini 落 exe 同目录」只在便携形态成立)。
pub const MEASURED_REJECTED_ASSETS: &[&str] = &[
    "GuoheView_v3.5.0.132-安装包.exe",
    "GuoheView_v3.5.0.132-便携版.7z",
    "GuoheView_v3.5.7.136-安装包(beta).exe",
    "GuoheView_v3.5.7.136-便携版(beta).7z",
];
/// 资产直链形制(实测 249 号):`GET https://rj.lovestu.com/api/v1/release-files/<id>/download`
/// → **HTTP 302** `Location: /uploads/releases/<releaseId>/rf_<16hex>.<rand>.zip`
/// ⇒ ① 接口 URL 就是唯一可声明的下载入口(重定向目标含随机段,**不可预测、不可做形制闸**);
/// ② 版本/形态核对**只能**按 `files[].name` 做,URL 里没有信息。
pub const DOWNLOAD_URL_PREFIX: &str = "https://rj.lovestu.com/api/v1/release-files/";
pub const DOWNLOAD_URL_SUFFIX: &str = "/download";

// ─────────────────────────────────────────────────────────────────────────
// 三、资产挑选:hanxi 的两遍筛 ≡ 百工的一遍 glob(等价性判据)
// ─────────────────────────────────────────────────────────────────────────

/// 百工侧的便携 zip glob(hanxi `remote.go:181-196` `findPortableZip` 的数据化)。
/// 三段形状 `guoheview_` ∗ `便携版` ∗ `.zip` 的逐段依据:
/// - 前缀 `guoheview_`:实测六枚资产名全部以 `GuoheView_v` 起头(`glob_match` 大小写不敏感),
///   挡掉同接口的 `latest.json` 一类旁挂件(hanxi 侧靠 `hostfeed.IsMetadata`,
///   `remote.go:158-160`);**不带** `v`(hanxi 第一遍只判 `.zip` 后缀 + 含「便携版」,
///   上游哪天去掉文件名里的 `v` 也不该连带失效);
/// - 中段 `便携版`:hanxi 第一遍筛的中文形态词字面量(`remote.go:184`),
///   两侧都留 `*` 是因为 **beta 行在形态词与扩展名之间多一段 `(beta)`**(实测);
/// - 尾段 `.zip`:同时挡掉 `.7z`(外部解压依赖)与安装器 exe。
///
/// 引擎侧的"版本号必须在名字里"硬门(`bg-artifact/src/spec.rs:204-215`)在这里是**第三重**
/// 防线,实测六枚资产名全带四段版本段 ⇒ 与 hanxi 的第二遍兜底(`remote.go:189-194`)同结果。
pub const PORTABLE_PATTERN: &str = "guoheview_*便携版*.zip";
/// hanxi 第二遍兜底的判据(实测**单独命中 0 条**:两通道的便携 zip 名字里都有「便携版」)。
/// 兜底规则原文:`.zip` 后缀 ∧ 不含 `setup` ∧ 不含 `安装包`(`remote.go:189-194`)。
pub const HANXI_FALLBACK_EXTRA_HITS: usize = 0;

// ─────────────────────────────────────────────────────────────────────────
// 四、落位形制(便携 zip → 版本隔离目录)
// ─────────────────────────────────────────────────────────────────────────

/// 主程序名(hanxi `version/manager.go:25` `exeName = "GuoheView.exe"`,原注
/// 「自研解码内核经 ghde.dll 等同目录 DLL 加载」;`instance/probe_windows.go:20` 同值)。
pub const EXE_NAME: &str = "GuoheView.exe";
/// 官方便携标记(hanxi `version/manager.go:26` `portableMarkName`,原注
/// 「存在则 config.ini 落 exe 同目录,程序只读不改」)。
/// **本波未复核 3.5.0.132 包内是否自带**(本机没装、按任务书没下包)⇒
/// 它进不进 `layout.required` 的取舍写在 [`PORTABLE_MARK_IS_NOT_A_LAYOUT_GATE`]。
pub const PORTABLE_MARK: &str = "portable.ini";
/// 上游便携 zip 的包装目录名(hanxi `version/manager.go:335` 原注「zip 顶层是
/// GuoheViewPortable/ 包装目录(实测 3.2.7)」+ 收割件 `manager.go:339-407`)。
/// **3.5.0.132 未复测** ⇒ 形制沿用 hanxi 实测,判据只把它当"为什么 tree_prefix 不带下划线"
/// 的前提,不当"根上一定没有 exe"的断言(见 [`TREE_PREFIX_NO_UNDERSCORE`])。
pub const WRAPPER_DIR_NAME: &str = "GuoheViewPortable";
/// hanxi 侧的版本树目录前缀(`manager.go:30-32`:`treeEntryName = "guoheview"` +
/// `dirPrefix = treeEntryName + "_"`)⇒ 实测布局 `guoheview_3.2.7.98` /
/// `guoheview_imported-<hash>`(`manager.go:28-29` 原注)。
pub const HANXI_DIR_PREFIX: &str = "guoheview_";
/// 百工侧的 `layout.tree_prefix` 取值:**不带尾下划线**,与 termora 同判据
/// (引擎的包装层收割只认 `starts_with(tree_prefix)`,
/// `crates/bg-artifact/src/tree.rs:427-431`;固定名 `GuoheViewPortable` 小写后
/// 以 `guoheview` 开头但不以 `guoheview_` 开头 ⇒ 填下划线形会让**每一次远程安装**在
/// `locate_anchor` 落空拒装)。读侧兼容:去前缀后再剥一层 `_`
/// (`tree.rs:156-165`),所以 hanxi 形制的 `guoheview_3.5.0.132` 照样扫得出来。
/// **代价(如实)**:百工新写的目录名是 `guoheview3.5.0.132`(`tree.rs:396-398`
/// `installed_dir_name = tree_prefix + version`),与 hanxi 的 `guoheview_3.5.0.132`
/// **不同名** —— 两套数据根各写各的,不会互相误读,但同一台机器上两个家目录里的
/// 同名工具目录形状不同,这条差异必须让机主知道。
pub const TREE_PREFIX_NO_UNDERSCORE: &str = "guoheview";
/// 版本令牌形状(hanxi `manager.go:41` `dirNameRe`:`guoheview_` + 四段号 或
/// `imported-(12hex | YYYYMMDD-HHMMSS)`)。百工侧的对应件是
/// `tree::is_imported_token`(`crates/bg-artifact/src/tree.rs:373-389`),
/// 两档兜底形制逐字一致(见该函数头注引的 hanxi `importedDirRe`)。
pub const IMPORTED_TOKEN_SHAPES: &[&str] = &[
    "guoheview_3.5.0.132",
    "guoheview_imported-1a2b3c4d5e6f",
    "guoheview_imported-20261207-093015",
];
/// 导入链的版本兜底令牌(hanxi `manager.go:465-475`:PE FileVersion 探测失败 →
/// `imported-` + 被导入 exe 的 sha256 前 12 hex)。
pub const IMPORTED_FALLBACK_PREFIX: &str = "imported-";
/// 导入语义:**整套目录搬运**(hanxi `manager.go:452-458` 原注「果核看图是
/// "整套目录即程序"的便携形态(DLL + resources + plugins 缺一不可)」)+
/// `config.ini` 一并带走(`module.go` 包注与 `manager.go:455-457`)。
pub const IMPORT_IS_WHOLE_TREE: bool = true;
/// 运行中拒导入的硬前置(hanxi `service.go:344-349`「托管实例正在运行，请先退出再导入」,
/// 理由原文「运行中的文件被 Windows 独占,拷贝必然失败」)。
pub const IMPORT_REFUSES_WHEN_RUNNING: &str = "托管实例正在运行，请先退出再导入";
/// portable.ini 的补写件在 hanxi 侧存在(`manager.go:420-429` `portableMarkText` +
/// `ensurePortableMark`,下载链 `manager.go:268` 与导入链 `manager.go:483` 两处都补),
/// 在**百工引擎侧没有任何消费点**(`grep -rn "portable\.ini" crates/bg-app/src crates/bg-artifact/src`
/// 只命中 spec.rs 的字段注释两处)⇒ 本家把它记成引擎缺口,不当已具备的能力。
pub const PORTABLE_MARK_IS_NOT_A_LAYOUT_GATE: &str =
    "百工侧无 portable.ini 补写件 ⇒ 不列入 required(列了会把官方包里本就没有标记的包误拒装,而缺标记的真实后果是配置外溢 %APPDATA%,那是接线缺口不是布局缺陷)";

// ─────────────────────────────────────────────────────────────────────────
// 五、进程面与窗口唤起
// ─────────────────────────────────────────────────────────────────────────

/// 家族状态词表(hanxi `instance/instance.go:20-26`:stopped/starting/running/failed/external)。
/// **本家词表没有 `stopping`**:`instance.go:275-298` 的 `mapState` 把内核 `stopping`
/// 折回 `running`(原注「终止窗口对前端保持运行语义,收口后由 stopped/failed 终态广播纠正」)
/// ⇒ 分态话术不许出现 `stopping` 键(判据 `state_vocabulary_has_no_stopping_key`)。
pub const STATE_VOCABULARY: &[&str] = &["stopped", "starting", "running", "external", "failed"];
/// 启动 argv:**生产恒空**。一手依据两处 ——
/// `instance/instance.go:84-87` 字段注「生产果核看图恒无参拉起(nil,无参即开浏览主窗口)」+
/// `instance.go:127-133` `Args: e.specArgs`(注释「生产恒 nil；仅真机冒烟注入」)+
/// `instance.go:341-349` 独立窗口拉起同样 `exec.Command(exe)` 无参。
/// ⇒ 声明面**没有任何"带图打开"的动词或参数**(上游是否收文件路径 = 未证实,见 [`FILE_ARG_UNVERIFIED`])。
pub const ARGS_PRODUCTION: &[&str] = &[];
/// 环境变量:hanxi guoheview 全包 `cmd.Env`/`Setenv` **零命中**(本波实测 grep)⇒ 零注入。
pub const ENV_INJECTIONS: &[(&str, &str)] = &[];
/// 单实例互斥体:**不存在**。一手依据 `instance/prober.go:10-11` 原注「候选命名互斥体
/// (GuoheView / MagicView / {id}-sim 等)OpenMutex 全部 ERROR_FILE_NOT_FOUND ——
/// 不存在可依赖的单实例锁」。⇒ `process.mutex` 恒 None,填任何名字都是写进声明面一条
/// 上游没有的判据。
pub const SINGLE_INSTANCE_MUTEX_CANDIDATES_PROBED: &[&str] =
    &["GuoheView", "MagicView", "{id}-sim"];
/// 窗口类名 `UiCore_Window` 是果核 core-ui 框架的**共享类名**,hanxi 两处明令禁止拿它寻窗
/// (`instance/prober.go:15-16`、`instance/probe_windows.go:18-19`「严禁用作 FindWindow 条件」)
/// ⇒ `process.window_class` 恒 None;身份判据只有"进程名 + EnumWindows 按 PID 归属过滤"
/// (`probe_windows.go:17-20`)。
pub const FORBIDDEN_WINDOW_CLASS: &str = "UiCore_Window";
/// 唤窗就绪判据(hanxi `instance/probe_windows.go:82-89`):可见 ∧ 标题非空的顶层窗,
/// 按 PID 集合过滤;轮询 150ms 一拍(`:77`)+ 超时前末位复探(`:72-76`)。
pub const READY_POLL_MS: u64 = 150;
/// 冷启动就绪上限(hanxi `service.go:27` `readyTimeout = 20 * time.Second`,原注
/// 「可见窗口出现」;消费点 `service.go:429`,超时话术 `service.go:435`)。
/// **注意与"进程活着"不是一回事**:`ReadyProbe` 只有进程名/端口两种因子(`spec.rs:558-571`)
/// ⇒ 本家的就绪面装不进现形状,填 `None` 是"形状不够"而不是"没有就绪面"。
pub const READY_TIMEOUT_MS: u64 = 20_000;
/// 外部实例感知轮询(hanxi `service.go:28` `watchInterval = 5 * time.Second`,
/// 起法 `service.go:90-110`,每拍 `engine.RefreshExternal()`;`GetStatus` 前额外复探一次
/// 补轮询间隙的即时性 `service.go:375`)。
pub const EXTERNAL_WATCH_INTERVAL_MS: u64 = 5_000;
/// 优雅退出宽限(hanxi `instance/instance.go:31` `closeGracePeriod = 2 * time.Second`,
/// 原注「真机实测关窗即退在 3s 内完成,2s 宽限 + 强杀兜底足够收敛」)。
/// 数值 = 引擎默认档 2000ms(`bg-artifact/src/spec.rs:418-426` 的家族基准清单里
/// guoheview:31 在册)⇒ `grace_ms` 留 `None` 即等价,不重复声明一份数字。
pub const CLOSE_GRACE_MS: u64 = 2_000;
/// WM_CLOSE 常量(hanxi `instance/close_windows.go:9` `wmClose = 0x0010`)与投递范围
/// (`close_windows.go:21-41` **只投自有 PID** 的可见带标题窗,原注「用户双击图片自行打开的
/// 看图窗口绝不越权关闭」)⇒ `quit_signal = WindowClose` 有一手执行面,不是猜测。
pub const WM_CLOSE: u32 = 0x0010;
/// 「随宿主退出」开关默认值(hanxi `store.go:18` 字段注「默认 false:独立运行,不随 Hanxi
/// 退出一起关闭托管实例」+ `service.go:426` `Detached: !s.store.GetFollowOnExit()`)。
/// ⇒ 默认态是 **detached**(百工侧 `process.detached_ok = true` 的授权来源)。
pub const FOLLOW_ON_EXIT_DEFAULT: bool = false;
/// 持久化键名(hanxi `store.go:15-22`:`<stateDir>/guoheview.json`,键 `activeVersion` /
/// `followOnExit`;`followOnExit` 用 `*bool` 区分"未设定"与"设定为 false")。
pub const STORE_FILE: &str = "guoheview.json";
pub const STORE_KEYS: &[&str] = &["activeVersion", "followOnExit"];
/// 版本入参归一(hanxi `service.go:576-587`:TrimSpace → 剥既有 `v`/`V` → 统一补 `v`)。
/// 判据核 = [`normalize_version`];它是"三入口(去重/SetActive/Remove)对同一输入必须同形"
/// 这条修复的落点(原注点名旧形制把 `V1.2.3` 归成 `vV1.2.3` 的事故)。
pub const VERSION_NORMALIZE_RULE: &str = "trim → 剥 v/V → 补 v";

/// 「打开窗口」的四档回执词表(hanxi `service.go:387-443` 的 `ControlOutcome.Action`,
/// 逐字 + 行号):
/// - `starting` —— `:398`(启动中)/ `:417`(running 但窗口尚未出现)
/// - `external-focused` —— `:402`(唤回用户自己开的看图窗口)
/// - `external-window` —— `:412`(另开一个不进 JobObject 的独立窗口)
/// - `focused` —— `:419`(聚焦自有托管实例)
/// - `started` —— `:439`(冷启动并等到窗口出现)
///
/// 三分支语义的一手契约在 `module.go:11-13`(「无信使转发路径;托管实例进 JobObject,
/// 独立窗口与外部实例永不接管」)与 `instance/instance.go:158-176`。
pub const CONTROL_OUTCOME_ACTIONS: &[(&str, &str, &str)] = &[
    ("starting", "service.go:398", "果核看图正在启动中，请稍候"),
    (
        "external-focused",
        "service.go:402",
        "已唤回正在运行的果核看图窗口",
    ),
    (
        "external-window",
        "service.go:412",
        "已另开独立看图窗口（不受 Hanxi 生命周期管理）",
    ),
    ("focused", "service.go:419", "已唤起果核看图窗口"),
    ("started", "service.go:439", "果核看图 %s 已启动"),
];
/// ControlOutcome/QuitOutcome 的 JSON 键形(hanxi `models.go:4-17`:
/// `action`/`external`/`message`;`stopped`/`external`/`message`)。
pub const CONTROL_OUTCOME_KEYS: &[&str] = &["action", "external", "message"];
pub const QUIT_OUTCOME_KEYS: &[&str] = &["stopped", "external", "message"];
/// Quit 的 external 档不越权强杀(hanxi `service.go:451-455` 回执原文)。
pub const QUIT_EXTERNAL_MESSAGE: &str =
    "当前是用户自行打开的看图窗口，请在其窗口内关闭（Hanxi 不代关外部实例）";
/// 安装事务的 journal 步骤词表(hanxi `service.go:139` `guoheviewInstallSteps`):
/// `verify`(官方 MD5 核验)是**独立一步**(`service.go:132-138` 原注:区别于 ccswitch 的
/// "verify 折进 download")。进度阶段词表在 `version/models.go:47-53`
/// (resolve/downloading/verify/extract/done/error)。
pub const INSTALL_JOURNAL_STEPS: &[&str] = &["download", "verify", "unpack", "place"];
pub const PROGRESS_STAGES: &[&str] = &[
    "resolve",
    "downloading",
    "verify",
    "extract",
    "done",
    "error",
];
/// 完整性四层(hanxi `manager.go:139-152` 的注释与实现):官方 MD5 + HTTPS(`:236-243`)、
/// 字节数等值(`:222-231`)、zip entry CRC32 全量(`artifact.UnpackZip` + DefaultLimits)、
/// 布局自检(exe 唯一且非空,`manager.go:391-407`)。
pub const INTEGRITY_LAYERS: &[&str] = &[
    "官方 MD5 + HTTPS 传输",
    "下载字节数 == 接口声明 size",
    "zip entry CRC32 全量(解包器闸门)",
    "布局自检(GuoheView.exe 唯一且非空)",
];

// ─────────────────────────────────────────────────────────────────────────
// 六、红线词表(声明面/话术里不许出现的东西)
// ─────────────────────────────────────────────────────────────────────────

/// **文件关联冒充词表**:百工没有接管关联(D64 未裁),任何一档话术、任何一个动作 id、
/// 任何一条 RPC 回执都不许出现下列说法。判据
/// `tests/guoheview_spec.rs::no_file_association_claim_anywhere`。
pub const FORBIDDEN_ASSOCIATION_CLAIMS: &[&str] = &[
    "已接管文件关联",
    "接管关联",
    "设为默认看图",
    "设为默认程序",
    "注册文件关联",
    "恢复原关联",
    "撤销关联",
    "默认应用",
];
/// **带图打开冒充词表**:argv 恒空 ⇒ 不许声称"能把某个文件交给看图器打开"。
pub const FORBIDDEN_FILE_ARG_CLAIMS: &[&str] = &[
    "带图打开",
    "打开这个文件",
    "把图片交给",
    "命令行预览",
    "open_file",
    "open_with",
    "--file",
];
/// 上游 CLI 收不收文件路径:**未证实**。依据 = hanxi 生产路径两处 `exec.Command(exe)`
/// 全部无参(`instance/instance.go:127-133`、`:343-349`)+ 上游闭源无文档可查 +
/// 本波按任务书**没有下载包文件**、本机没装 ⇒ 既不声称支持,也不声称不支持。
pub const FILE_ARG_UNVERIFIED: &str =
    "未证实:上游是否接受文件路径参数(hanxi 生产恒无参拉起,包内 argv 未取证)";
/// 关联开关**未进接口**:实测两通道响应的键集见 [`MEASURED_FEED_KEYS`],
/// 没有"设为默认/关联"类字段 ⇒ D64 记账的"缺的证据"一侧已补齐接口这一头,
/// 安装器 argv 那一头仍未取证。
pub const ASSOC_SWITCH_IN_FEED: bool = false;

// ─────────────────────────────────────────────────────────────────────────
// 七、引擎缺口账(逐条带"实现面在哪 / 消费点在哪",不许被"已实施"糊过去)
// ─────────────────────────────────────────────────────────────────────────

pub const ENGINE_GAPS: &[(&str, &str)] = &[
    (
        "Source::Channels 未接线",
        "crates/bg-artifact/src/fetch.rs:298-307 直接 return Err(「暂无模块使用」),\
         并在注释里点名 guoheview 型 stable/beta 是第一个真需要它的模块 ⇒ 本家进册当天\
         远程列表恒错。接线要按已实证协议来:两次 GET + `?channel=beta`、至多两行、\
         无历史,不是猜一套 GitHub 合并语义",
    ),
    (
        "JSON feed 解析器不存在",
        "fetch.rs:291-297 的 Source::Site 走 `parse_site_page`(HTML 链接扫描)。\
         上游响应是 JSON(application/json),没有 `<a href>` ⇒ 就算退一步填 Site 也解析不出行。\
         需要的是一小段适配器(归属 bg-artifact):接口 JSON → Release(version=四段合成、\
         tag 空、assets[].digest 写 `md5:<hex>`)",
    ),
    (
        "MD5 摘要核不认 md5",
        "fetch.rs:1614-1660 的 `verify_file_digest` 只分派 sha1/sha256,其余算法走\
         「未知算法 = 无法证明,宁可拒装」分支 ⇒ 把官方 md5 填进 Asset.digest 会让每次下载\
         都失败;填 None 则下载**不校验**(fetch.rs:63 字段注「无=下载不核」)。\
         hanxi 的口径是「官方摘要必检」(manager.go:198-202 拒无 MD5 安装),百工侧两头都做不到\
         ⇒ 需机主裁:要么扩 verify 到 md5(弱摘要,只判传输无损),要么显式接受「不校验安装」\
         并把徽章如实挂「无摘要」",
    ),
    (
        "portable.ini 补写无消费点",
        "RelocateVia::PortableIni 与 Quirks::DATA_RELOCATE 在 bg-app/bg-artifact/bg-process\
         零消费点(实测 grep),hanxi 的 ensurePortableMark 等价件不存在 ⇒ 缺标记的包落位后\
         配置可能写进 %APPDATA%,破坏「版本隔离」这条前提(见 `PORTABLE_MARK_IS_NOT_A_LAYOUT_GATE`)",
    ),
    (
        "Guard::with_detached 装配根零调用点",
        "quicklook/papertodo 两家已把同一条缺口记进交付汇报(实测 grep 只命中定义与注释);\
         本家的 detached 授权事实与它们同源(store.go:18 默认 false ⇒ Detached = true),\
         所以「不随百工关闭」今天同样做不到 —— 不许因为 spec 填了 true 就在话术里承诺它",
    ),
    (
        "图标轨未登记",
        "registry.rs:201-217 的值对表没有 guoheview 行 ⇒ icon_track 回落 `i:box`。\
         hanxi 侧 Nav 图标是 `app:guoheview`(module.go:65),厂商图标入库受 D31 约束,\
         且 ui/** 在本批禁改清单里 ⇒ 只记账不改",
    ),
];

// ─────────────────────────────────────────────────────────────────────────
// 八、纯函数判据核(测试与方言共用同一份,不留第二套)
// ─────────────────────────────────────────────────────────────────────────

/// 四段构建号合成(hanxi `version/remote.go:120` `build := d.Version + "." + version_code`,
/// `:137` `Version: "v" + build`)。形状闸 [`is_four_segment`] 不过的输入一律视为
/// 非法发布物(hanxi 在 `remote.go:121-124` 当场报错,不降级展示)。
pub fn four_segment(version: &str, code: u32) -> String {
    format!("v{version}.{code}")
}

/// 四段形状判据(hanxi `remote.go:39` 的正则 `^\d+\.\d+\.\d+\.\d+$` 的零 regex 实现)。
pub fn is_four_segment(s: &str) -> bool {
    let mut segs = 0usize;
    for part in s.split('.') {
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return false;
        }
        segs += 1;
    }
    segs == 4
}

/// 末段构建号(hanxi `remote.go:231-241` `buildOf`:取最后一个 `.` 之后的整数,
/// 形状异常按 0)。剥 `v` 前缀在这里做(hanxi 传进来的 `r.Version` 带 v,`:137`)。
pub fn build_of(version: &str) -> u64 {
    let v = version.strip_prefix('v').unwrap_or(version);
    match v.rsplit_once('.') {
        Some((_, tail)) => tail.parse().unwrap_or(0),
        None => 0,
    }
}

/// beta 是否该进列表(hanxi `remote.go:222-224` 的严格大于)。
pub fn beta_enters(beta: &str, stable: &str) -> bool {
    build_of(beta) > build_of(stable)
}

/// 版本入参归一(hanxi `service.go:581-587`)。`imported-` 兜底令牌经
/// "剥既有 v 再补 v"恒等透传(原注:绝不产出 `vvimported-`)。
pub fn normalize_version(v: &str) -> String {
    let t = v.trim();
    let body = t
        .strip_prefix('v')
        .or_else(|| t.strip_prefix('V'))
        .unwrap_or(t);
    format!("v{body}")
}

/// hanxi 的便携 zip 两遍筛(`remote.go:181-196`)在**资产名谱**上的等价实现:
/// 第一遍 `.zip` 后缀 ∧ 含「便携版」;第二遍 `.zip` ∧ 不含 `setup` ∧ 不含「安装包」。
/// 判据用它与百工引擎 [`bg_artifact::spec::AssetRule::pick`] 在 [`MEASURED_ASSET_NAMES`]
/// 上做双向对照(同一条测试函数里钉,不留两套账)。
pub fn hanxi_first_pass(names: &[&str]) -> Option<usize> {
    names
        .iter()
        .position(|n| n.to_lowercase().ends_with(".zip") && n.contains("便携版"))
}

pub fn hanxi_second_pass(names: &[&str]) -> Option<usize> {
    names.iter().position(|n| {
        let l = n.to_lowercase();
        l.ends_with(".zip") && !l.contains("setup") && !n.contains("安装包")
    })
}

/// 把实测资产行转成引擎的 `Asset`(判据 fixture 的单源构造点)。
/// `digest` 一律填 `"md5:<hex>"`:这是**上游事实的形状**,而引擎不认这个算法
/// —— 正是 [`ENGINE_GAPS`] 第 3 条要抓的形状,判据拿它验"填了 md5 会怎样"。
pub fn measured_asset(name: &str, url: &str, size: u64, md5: &str) -> Asset {
    Asset {
        name: name.into(),
        url: url.into(),
        browser: None,
        size: Some(size),
        digest: Some(format!("md5:{md5}")),
    }
}
