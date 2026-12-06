//! heukms(HEU KMS Activator)方言判据与**实测事实**的单源
//! (数值与词表一律住这里,`spec.rs`/`mod.rs` 只引用)。
//!
//! # 取证口径(2026-12-07 现场重取,不采信任何二手读数)
//! - 一手代码:`../hanxi/internal/modules/heukms/` 全目录逐文件读完
//!   (`module.go`/`service.go`/`store.go`/`models.go` + `version/`6 件 + `instance/`4 件),
//!   目录册条目 `../hanxi/internal/app/catalog.go:211-220` 逐字抄;
//! - 上游真身:GitHub Releases **API 实测**(只读元数据,零下载包文件):
//!   `GET https://api.github.com/repos/zbezj/HEU_KMS_Activator/releases?per_page=60`
//!   → 55 条 release;逐条 `tag_name/assets[].name/assets[].digest` 冻结在 [`MEASURED_*`];
//!   `GET .../contents/`(master)→ 仓库根只有**两份 PDF + 19 字节 README**,**没有 LICENSE**;
//!   `GET .../license` → **HTTP 404**(GitHub 判定无许可证文件);
//!   README 原文逐字 = `# HEU_KMS_Activator`(无许可声明、无分发条款);
//! - 本机:HEU 未装、`%APPDATA%\baigongdata\versions` 无 heukms 目录 ⇒ 凡"包内 exe 名"
//!   这类要靠解包才能核对的取值,只引 hanxi/S3 spike 的实测,并就地标注推断档。
//!
//! # 本家在百工里的位置(三条已裁边界,一条都不越)
//! 1. **D65 未裁**:发行资产是 RAR5,百工引擎**没有 RAR5 解包器**——
//!    `unpack.rs:1` 模块头写着"Rar5(S3 结论:rar-rs 0.17,接线待波 3)"、
//!    `unpack.rs:280-284` 是返回 `Err` 的桩、`tree.rs:254-255` 对
//!    `AssetRule::PortableRar5` 直接 `Err("rar5 链待波3(S3 已过)")`,且 Cargo.toml 没有任何
//!    rar 依赖(DECISIONS.md:365 grep 命中 0)。⇒ 加不加依赖**等机主裁**,本层不碰 Cargo.toml;
//!    缺口逐条进 [`ENGINE_GAPS`],判据 `engine_gap_ledger_records_every_blocker` 钉住不许静默。
//! 2. **不代跑激活**:hanxi `module.go:4-5` 是机主拍板的"纯托管"——版本管理、落位收纳、
//!    启停治理与状态呈现,**激活动作全部在 HEU 自己的窗口里完成**。屏上话术与动作 id
//!    里不许出现"已激活/替你激活/一键激活"这一类承诺 ⇒ 词表 [`FORBIDDEN_ACTIVATION_CLAIMS`],
//!    三层扫描判据在 `tests/heukms_spec.rs`。
//! 3. **许可证单独裁**:上游是**无 LICENSE 的闭源工具**(取证见 [`LICENSE_*`] 一节),
//!    D56/MODULES.md:978 都把它列成需机主单独裁的点。本层只取证 + 登记裁决位,
//!    **不下"能分发/不能分发"的结论**;判据钉"不许把无许可抹成开源/可自由分发"
//!    (词表 [`FORBIDDEN_LICENSE_WHITWASH_CLAIMS`])。
//!
//! # 与 guoheview(同为"远程链接不通"先例)的形制差别
//! 果核是协议形状不通(自建 JSON 接口在 fetch 层没有解析器);本家是**协议通、解包不通**:
//! GitHub 源在引擎里是完整接线的现实通路(列表/下载/官方摘要核验都能跑),唯独
//! 解包落位一步返回 Err ⇒ "列得出、下得动、装不成"是今天的真实形状,
//! 声明面与缺口账都按这一条写,不拿 zip 形制冒充,也不把远程列表闸关掉装没事。

use bg_artifact::fetch::Asset;

// ─────────────────────────────────────────────────────────────────────────
// 一、身份与目录册(逐字对照 hanxi)
// ─────────────────────────────────────────────────────────────────────────

/// 模块 id(hanxi `module.go:34` `const ID = "heukms"`,兼作通知/事件的 moduleID)。
pub const ID: &str = "heukms";
/// 展示名(hanxi `catalog.go:212` `Name: "HEU KMS Activator"` 与 `module.go:54` 同值;
/// Nav Title「HEU_KMS激活工具」(`module.go:65`)是导航面另一档字面量,不拿来当展示名)。
pub const NAME_CN: &str = "HEU KMS Activator";
/// catalog.go:213 的**长 Description 原文**(与 `module.go:56` 的 `Info().Description`
/// 逐字相同,两处同源):
/// 「托管 HEU KMS 激活工具：从 GitHub Releases 下载 RAR5（官方摘要校验 + 纯 Go 解包）、
/// JobObject 启停与窗口唤起，另有本地导入兜底（iso 镜像不解析；程序 manifest 强制管理员权限）」
/// —— 注意那句「纯 Go 解包」说的是 **hanxi** 的实现(`module.go:10-12` 点名
/// nwaples/rardecode),百工引擎今天没有 RAR5 解包器([`ENGINE_GAPS`] 第 1 条),
/// 整句上屏就会替没接通的链路背书,这正是「：」裁剪口径在本家的第二重作用。
pub const CATALOG_DESCRIPTION_RAW: &str = "托管 HEU KMS 激活工具：从 GitHub Releases 下载 RAR5（官方摘要校验 + 纯 Go 解包）、JobObject 启停与窗口唤起，另有本地导入兜底（iso 镜像不解析；程序 manifest 强制管理员权限）";
/// 按 `crates/bg-modules/src/registry.rs:29-32` 的裁剪口径(取到最先出现的「。」/「；」/「：」
/// 为止)预裁的**成品**:原文首个分隔符 =「托管 HEU KMS 激活工具」之后的「：」,
/// 其后全是子功能列举 ⇒ 整段丢弃;裁剪式里唯一在句中的括号「(iso 镜像不解析；…)」
/// 在「：」之后,随列举一并出局,不参与"句中括号保留"判定。
pub const CATALOG_DESCRIPTION_CUT: &str = "托管 HEU KMS 激活工具";
/// 组归属(hanxi `catalog.go:214` `Category: "system"`;`module.go:65` Nav
/// `Group: extapi.GroupSystem` 同词 ⇒ 两证一致)。
pub const CATEGORY: &str = "system";
/// 默认隐藏(D6:「完整托管且默认隐藏」;代码侧在册证据
/// `crates/bg-modules/src/registry.rs:24`「默认隐藏但搜索可达(D6 heukms)」+
/// `crates/bg-app/src/host_view.rs:3413` 假目录条目 `hidden: true` + `:3630`
/// 「其它 = hidden + 未知 category」的分组断言)。
/// **落点是 `ENTRY.hidden` 这一枚**:`build_nav_groups` 真读它;
/// `Quirks::HIDDEN_DEFAULT`(bg-artifact/src/spec.rs:694)今天零消费点(在册七家
/// spec 的注释全部写"不置"),置它只是装饰数据——本家不置(判据
/// `hidden_by_default_is_carried_by_the_consumed_bit`)。
pub const HIDDEN_BY_DEFAULT: bool = true;
/// hanxi 目录册的 Capabilities(catalog.go:216):`hosted-versions` + `managed-process`。
/// **没有 `tray-commands`**——这是裁决不是遗漏:`module.go:93-101` 原注「HEU 是
/// "用完即关"的一次性操作工具…如后续要接,务必复用页面「启动」按钮同一个
/// OpenWindow() 入口」⇒ 声明面零个托盘动作。
pub const HANXI_CAPABILITIES: &[&str] = &["hosted-versions", "managed-process"];
/// hanxi 目录册的 Entrypoints(catalog.go:217):RPC/Navigation/Search 三件,无 Tray。
pub const HANXI_ENTRYPOINTS: &[&str] = &["rpc", "navigation", "search"];
/// hanxi 侧的实现版本(`module.go:55` `Version: "0.1.0"`)——与被管工具版本**无关**。
pub const HANXI_IMPL_VERSION: &str = "0.1.0";
/// Nav 条目(`module.go:65`):路由 `/ext/heukms`、Order 86(GroupSystem 空位)、
/// 图标 `app:heukms`。图标位在百工侧**永不进 `app:` 入库轨**(D31 红线:
/// `registry.rs:195` 原文「heukms 上游无 LICENSE 且主程序名带商标 → 刻意没有 app: 轨」+
/// `registry.rs:362` 已钉 `icon_track("heukms") == "i:box"` + `:365` 红线名单点名 heukms)
/// ⇒ 本层不申请图标、不改 registry(判据 `icon_rail_stays_generic_by_ruling`)。
pub const HANXI_NAV_ROUTE: &str = "/ext/heukms";

// ─────────────────────────────────────────────────────────────────────────
// 二、上游与远程台账(GitHub Releases,2026-12-07 API 实测)
// ─────────────────────────────────────────────────────────────────────────

/// 上游仓库 owner(hanxi `version/remote.go:23` `repoOwner = "zbezj"`)。
pub const REPO_OWNER: &str = "zbezj";
/// 上游仓库名(hanxi `version/remote.go:24` `repoName = "HEU_KMS_Activator"`)。
pub const REPO_NAME: &str = "HEU_KMS_Activator";
/// releases API(hanxi `remote.go:25`,per_page=60;55 条实测全量覆盖)。
/// 镜像回退组 `remote.go:41-46` 的四址前缀与百工引擎 `fetch.rs:77-79` 同组。
pub const RELEASE_API: &str =
    "https://api.github.com/repos/zbezj/HEU_KMS_Activator/releases?per_page=60";
/// 仓库页(hanxi `remote.go:35` `RepoURL()`;消费点 `service.go:548/:558`
/// RepositoryURL/OpenRepository ⇒ 百工侧 `Spec::repo_url` 的取值来源)。
pub const REPO_URL: &str = "https://github.com/zbezj/HEU_KMS_Activator";
/// 发布页前缀(hanxi `remote.go:38` `ReleasePagePrefix()` = RepoURL + `/releases/tag/`;
/// 上游 tag **不带 v**,拼接串逐字对 65.0.1 的 `html_url` 实测成立)。
pub const RELEASE_PAGE_PREFIX: &str = "https://github.com/zbezj/HEU_KMS_Activator/releases/tag/";
/// 远程列表缓存 TTL(hanxi `remote.go:27-28` `cacheTTL = 10 * time.Minute`,
/// stale-if-error 降级 `remote.go:146-152`)。
pub const FEED_CACHE_TTL_MS: u64 = 600_000;
/// 上游 tag 形状(hanxi `remote.go:48-50` `^\d+\.\d+\.\d+$`,无 v 前缀;
/// 实测存在 `24.4.1RP`/`24.4.1Beta` 这类带后缀 tag ⇒ 入列闸第 2 条)。
pub const TAG_SHAPE: &str = "^\\d+\\.\\d+\\.\\d+$";
/// GitHub 官方摘要前缀(hanxi `remote.go:30-31` `digestPrefix = "sha256:"`,
/// 剥前缀后必须 64 hex 才入列,`remote.go:194-196` ⇒ 入列闸第 4 条)。
pub const DIGEST_PREFIX: &str = "sha256:";
/// hanxi 入列四条闸的原文清单(`version/remote.go:174-178` 注释 +
/// `parseReleasesBody` `remote.go:187-196` 的判据点):
/// ① 非 draft;② tag 过三段数字形状;③ 存在可解包的 **rar** 资产;④ 该资产挂官方摘要。
pub const ENTRY_GATES: &[&str] = &[
    "非 draft",
    "tag 为纯三段数字(丢弃 24.4.1RP/24.4.1Beta 之类)",
    "存在 .rar 资产(zip 时代与仅 iso 的形态不入列)",
    "该 rar 资产带官方 sha256 摘要(artifact.Fetch 强制摘要,无摘要装不了)",
];
/// 托管资产形态(hanxi `version/models.go:44` AssetName 恒为 rar + `:49-55`
/// Form 注释:机械判型落 archive,但安装链是"解包取单 exe 直启",语义即便携
/// `hostedForm = hostfeed.FormPortable`)。
pub const ASSET_FORM_SEMANTICS: &str =
    "裸压缩归档里的单 exe 直启 = 便携语义(即便机械判型是 archive)";
/// 上游发布三代际(hanxi `version/models.go:7-11` 实证注,2026-10 首侦):
/// zip(24.1.0~40.0.0,24 版)/ rar(26.2.0~61.0.0,19 版)/ iso+rar(61.1.0~起,当时 11 版)。
/// 2026-12-07 实测复核:zip 时代 24 条、iso+rar 时代已到 65.0.1。
pub const RELEASE_GENERATIONS: &str =
    "zip 24.1.0~40.0.0 → rar 26.2.0~61.0.0 → iso+rar 61.1.0~65.0.1(实测至今)";

/// 实测台账总数(2026-12-07 API,`?per_page=60` 全量)。
/// **同日二次复核无漂移**（只读取证子任务重跑同一端点：total 55、带摘要 release 10、
/// 带摘要资产 20、10 个 tag 逐名与 [`INSTALLABLE_TAGS`] 全等、65.0.1 两枚 sha256 与
/// 本文件下方常量逐字等）。⇒ 这四组数字今天不是"某一次的旧读数"，是两次独立 GET 同值。
pub const MEASURED_RELEASE_TOTAL: usize = 55;
/// 实测挂官方摘要的资产枚数(= 10 条 iso+rar 双发 × 2 枚;更早发布物 0 枚)。
pub const MEASURED_DIGESTED_ASSETS: usize = 20;
/// 实测**带摘要**的 release 总数(= 可安装表;与 [`INSTALLABLE_TAGS`] 同集)。
pub const MEASURED_DIGESTED_RELEASES: usize = 10;
/// 按 hanxi 四条闸在 2026-12-07 快照上算出的**可安装版本表**(降序逐字)。
/// 判据 `remote_list_gates_reproduce_hanxi_table` 拿 [`MEASURED_SNAPSHOT`]
/// 过 [`hanxi_installable`] 复算,结果必须与本表全等。
pub const INSTALLABLE_TAGS: &[&str] = &[
    "65.0.1", "64.0.0", "63.4.0", "63.3.4", "63.3.3", "63.3.2", "63.3.0", "63.2.0", "63.1.0",
    "63.0.0",
];
/// 最新稳定条目(2026-12-07 实测):tag、发布时间、页面、两枚资产名与字节数、双摘要。
/// sha 逐字来自 API 响应的 `digest` 字段(剥 `sha256:` 前缀后的小写 hex)。
pub const MEASURED_LATEST: &str = "65.0.1";
pub const MEASURED_LATEST_PUBLISHED: &str = "2026-12-01T08:29:39Z";
pub const MEASURED_LATEST_RAR: &str = "HEU_KMS_Activator_v65.0.1.rar";
pub const MEASURED_LATEST_RAR_BYTES: u64 = 5_139_713;
pub const MEASURED_LATEST_RAR_SHA256: &str =
    "cc75c6a39a5a89275d00b834b1441ef2c5d5ba83f2a1930f27318df8bc7396b3";
pub const MEASURED_LATEST_ISO: &str = "HEU_KMS_Activator_v65.0.1.iso";
pub const MEASURED_LATEST_ISO_BYTES: u64 = 6_074_368;
/// iso 的官方摘要(实测存在,但**两方引擎都不解析 iso**,见 [`ISO_NEVER_PARSED`])。
pub const MEASURED_LATEST_ISO_SHA256: &str =
    "0c45df34cb61a3fdf2e426759579d37ac9a9153ca6e7ab20582631f2c4466fd8";

/// 实测快照行形制:`(tag, draft, prerelease, [(资产名, 是否挂官方摘要)])`。
pub type MeasuredRow = (&'static str, bool, bool, &'static [(&'static str, bool)]);
/// 实测快照(行形制见 [`MeasuredRow`])。
/// 收录规则:全部 10 条可安装行 + 四条代表性出局行(摘要缺位/zip 时代/形状外
/// tag/仅 iso 家族的反例在实测里不存在——iso 恒与 rar 同发,由闸 ③ 先选中 rar)。
/// 判据拿它同时跑 hanxi 闸(期望=可安装集)与百工引擎闸(期望同一集),两账必须一致。
pub const MEASURED_SNAPSHOT: &[MeasuredRow] = &[
    (
        "65.0.1",
        false,
        false,
        &[
            ("HEU_KMS_Activator_v65.0.1.iso", true),
            ("HEU_KMS_Activator_v65.0.1.rar", true),
        ],
    ),
    (
        "64.0.0",
        false,
        false,
        &[
            ("HEU_KMS_Activator_v64.0.0.iso", true),
            ("HEU_KMS_Activator_v64.0.0.rar", true),
        ],
    ),
    (
        "63.4.0",
        false,
        false,
        &[
            ("HEU_KMS_Activator_v63.4.0.iso", true),
            ("HEU_KMS_Activator_v63.4.0.rar", true),
        ],
    ),
    (
        "63.3.4",
        false,
        false,
        &[
            ("HEU_KMS_Activator_v63.3.4.iso", true),
            ("HEU_KMS_Activator_v63.3.4.rar", true),
        ],
    ),
    (
        "63.3.3",
        false,
        false,
        &[
            ("HEU_KMS_Activator_v63.3.3.iso", true),
            ("HEU_KMS_Activator_v63.3.3.rar", true),
        ],
    ),
    (
        "63.3.2",
        false,
        false,
        &[
            ("HEU_KMS_Activator_v63.3.2.iso", true),
            ("HEU_KMS_Activator_v63.3.2.rar", true),
        ],
    ),
    (
        "63.3.0",
        false,
        false,
        &[
            ("HEU_KMS_Activator_v63.3.0.iso", true),
            ("HEU_KMS_Activator_v63.3.0.rar", true),
        ],
    ),
    (
        "63.2.0",
        false,
        false,
        &[
            ("HEU_KMS_Activator_v63.2.0.iso", true),
            ("HEU_KMS_Activator_v63.2.0.rar", true),
        ],
    ),
    (
        "63.1.0",
        false,
        false,
        &[
            ("HEU_KMS_Activator_v63.1.0.iso", true),
            ("HEU_KMS_Activator_v63.1.0.rar", true),
        ],
    ),
    (
        "63.0.0",
        false,
        false,
        &[
            ("HEU_KMS_Activator_v63.0.0.iso", true),
            ("HEU_KMS_Activator_v63.0.0.rar", true),
        ],
    ),
    // 出局行(闸名逐条):
    (
        "62.0.0",
        false,
        false,
        &[
            ("HEU_KMS_Activator_v62.0.0.iso", false),
            ("HEU_KMS_Activator_v62.0.0.rar", false),
        ],
    ),
    (
        "61.1.0",
        false,
        false,
        &[
            ("HEU_KMS_Activator_v61.1.0.iso", false),
            ("HEU_KMS_Activator_v61.1.0.rar", false),
        ],
    ),
    (
        "41.0.0",
        false,
        true,
        &[("HEU_KMS_Activator_v41.0.0.rar", false)],
    ),
    (
        "40.0.0",
        false,
        false,
        &[("HEU_KMS_Activator_v40.0.0.zip", false)],
    ),
    (
        "24.4.1RP",
        false,
        true,
        &[("HEU_KMS_Activator_v24.4.1RP.zip", false)],
    ),
];

/// 资产名形制(实测 `HEU_KMS_Activator_v<tag>.<ext>`,iso/rar/zip 三 ext 同款)。
/// ⚠ 版本段在**资产名**里带 `v`(tag 本身不带)—— hanxi 的判据不吃这个细节
/// (`remote.go:119-131` 只按后缀挑 rar;`manager.go:215` 兜底话术直接指路导入),
/// 百工引擎的 `pick` 却要求版本段出现在名字里(`bg-artifact/src/spec.rs:215-240`)——
/// `HEU_KMS_Activator_v65.0.1.rar` 含 `65.0.1` ⇒ 该硬门实测全过,两判据在此不打架。
pub const ASSET_NAME_SHAPE: &str = "HEU_KMS_Activator_v<tag>.{rar,iso,zip}";
/// hanxi 挑资产的唯一判据(`remote.go:119-131` findHostedAsset:扩展名 `.rar`,
/// 大小写不敏感;iso/zip 一律不收的逐条理由在 `version/models.go:13-17` 与
/// `remote.go:120-124` 注释)。
pub const HOSTED_ASSET_EXT: &str = ".rar";
/// 百工侧的 rar glob(镜像 hanxi 判据的后缀档;版本段由引擎 `pick` 硬门兜第二道,
/// 实测资产名全带版本段 ⇒ 与 hanxi 同集合,判据
/// `hosted_asset_shape_is_rar_not_fake_zip`)。
pub const RAR_PATTERN: &str = "*.rar";
/// iso 路线两方一致**不碰**(hanxi `version/models.go:13-17`:ISO9660 侧只有
/// 3 条记录,真实内容全在 UDF 侧;go-diskfs 无 UDF 实现、系统 bsdtar 同样读不到,
/// 机主亦明确不走挂载解析镜像这条路;`module.go:9-10` 同口径)。
/// ⇒ 声明面零个 iso 形制,取 iso 的人自己双击挂载后走本地导入。
pub const ISO_NEVER_PARSED: &str =
    "iso 不解析(hanxi 与百工同判据:真实内容在 UDF 侧,两方实现都读不到;机主裁了不碰镜像)";
/// rar 包内布局(S3 spike 实测 64.0.0:`docs/refactor/spike/S3.md:22-25`):
/// 5 条目**根目录平铺**、含 3 条中文文件名(UTF-8 无乱码)、主 exe
/// `HEU_KMS_Activator_v64.0.0.exe`(4,707,840B,PE 头 MZ)。
/// hanxi 侧的解包三防线在 `version/unpack_rar.go:15-19`(平铺假设拒目录条目/
/// 压缩炸弹上限/CRC 读满才 rename),上限数值 `:33-36`(单条 64 MiB / 总量 128 MiB)。
pub const RAR_LAYOUT_MEASURED: &str =
    "5 条目根目录平铺(3 条中文名 + 主 exe + 更新日志),无包装目录(S3 实测 64.0.0)";
/// 包内**未加密**(hanxi `version/models.go:20-23`:解 64.0.0 的 rar 得
/// `6ad72af4…813e8a5c`,与上游逐版公布哈希逐字节一致;"解压密码 HEU168" 是作者
/// 信息栏文字,不构成包加密事实)。
pub const RAR_NOT_ENCRYPTED: bool = true;

// ─────────────────────────────────────────────────────────────────────────
// 三、主程序名漂移(本家区别于全仓其他托管模块的第一事实)
// ─────────────────────────────────────────────────────────────────────────

/// 主程序名**随版本漂移**:形制 `HEU_KMS_Activator_v<version>.exe`
/// (hanxi `version/manager.go:24-27` 原注实测 v64.0.0;S3 spike 对真实包
/// `HEU_KMS_Activator_v64.0.0.rar` 实测锚点 `HEU_KMS_Activator_v64.0.0.exe`)。
pub const EXE_NAME_PREFIX: &str = "HEU_KMS_Activator";
/// 一手实测在案的包内 exe 名(hanxi manager.go:25-27 原注 + S3.md:25 对真实包)——
/// **65.0.1 的包内名未取证**(按任务书没下载包文件),形制推断档见 [`exe_name_for_version`]。
pub const MEASURED_EXE_NAME: &str = "HEU_KMS_Activator_v64.0.0.exe";
/// 64.0.0 实测的包内主 exe 字节数(S3.md:25,4,707,840B = 包内声明)。
pub const MEASURED_EXE_BYTES: u64 = 4_707_840;
/// 上游文档里出现过的"定名" `HEU_KMS_Activator.exe` **不存在于真实包**
/// (S3.md:30-32 原话:「锚点不是文档里的 HEU_KMS_Activator.exe 定名,而是版本前缀
/// `HEU_KMS_Activator_` + `.exe`」)⇒ 拿定名当 anchor 是把上游没有的判据写进声明面。
pub const FABRICATED_STABLE_NAME: &str = "HEU_KMS_Activator.exe";
/// 改名后果(hanxi `instance/probe_windows.go:12-17` 原注):用户把主程序改名
/// (如 heu.exe)会让进程探测与外部实例感知双双落空;导入链保留上游原文件名。
pub const RENAME_BREAKS_PROBE: &str =
    "改名即探测落空(hanxi probe_windows.go:12-17);导入与落位都必须保住 HEU_KMS_Activator_ 前缀";

// ─────────────────────────────────────────────────────────────────────────
// 四、落位与本地导入(hanxi 侧的领域知识 + 百工引擎消费点)
// ─────────────────────────────────────────────────────────────────────────

/// hanxi 版本树目录前缀(`version/manager.go:38-39` `treeEntryName = "heukms"` +
/// `dirPrefix = treeEntryName + "_"`)⇒ 实测目录形制 `heukms_64.0.0` /
/// `heukms_imported-<兜底>`(`manager.go:132` 注释)。
pub const HANXI_DIR_PREFIX: &str = "heukms_";
/// 百工侧 `layout.tree_prefix` 取值:**不带尾下划线**(guoheview/termora 同判据:
/// 引擎包装层收割只认 `starts_with`,`tree.rs:427-431`;读侧去前缀后再剥一层 `_`,
/// `tree.rs:156-165`,所以 hanxi 形制的 `heukms_65.0.1` 在百工照样扫得出来)。
/// 代价如实:百工新写目录名 `heukms65.0.1` 与 hanxi 的 `heukms_65.0.1` **不同名**,
/// 两套数据根各写各的。
pub const TREE_PREFIX_NO_UNDERSCORE: &str = "heukms";
/// 正规版本令牌(hanxi `manager.go:45-46` `^\d+\.\d+\.\d+$`)与导入兜底令牌
/// (`manager.go:48-50` `^imported-(?:[0-9a-f]{12}|\d{8}-\d{6})$`:现行哈希档 +
/// 历史时间戳档)。百工侧读侧兼容由 `tree::is_imported_token` 承接(两档同形)。
pub const VERSION_TOKEN_SHAPES: &str =
    "三段数字(无 v)| imported-<12hex> | imported-<YYYYMMDD-HHMMSS>";
/// 导入兜底令牌前缀(hanxi `manager.go:382-386`:PE FileVersion 探测失败 ⇒
/// `imported-` + 被导入 exe 的 sha256 前 12 hex,同内容必同版本、与时钟无关;
/// 百工侧同款在 `crates/bg-app/src/importctl.rs:521-531`)。
pub const IMPORTED_FALLBACK_PREFIX: &str = "imported-";
/// hanxi 已装扫描三重健康闸(`manager.go:122-149`):① 目录内主 exe 可定位且非空;
/// ② 正规目录 PE FileVersion 归一后与目录令牌一致(核账);③ FileDescription
/// 以 `HEU KMS Activator` 开头的**身份闸**(`manager.go:29-33`/`:540-550`,
/// 防目录被换成无关 exe 后仍被当 HEU 拉起)。
/// 百工侧:① 由 DirAnchor 承担;**②③ 在已装扫描面零消费点**(`pe_file_version` 只在
/// 导入链用一次,`importctl.rs:521`;FileDescription 全仓无实现)⇒ [`ENGINE_GAPS`] 第 2 条。
pub const HANXI_INSTALLED_HEALTH_GATES: &[&str] = &[
    "目录内主 exe 可定位且非空(findHostedExe, manager.go:481-507)",
    "正规目录 PE FileVersion 归一 == 目录令牌(核账, manager.go:139-143)",
    "PE FileDescription 前缀 == \"HEU KMS Activator\"(身份闸, manager.go:145-148/:540-550)",
];
/// 导入源的三种形态(hanxi `manager.go:338-346` 原注):exe 所在目录、含 exe 的
/// 单层包装目录、**挂载后的虚拟光驱根目录**("不解析 iso"路线最顺手的一径);
/// 定位判据 `resolveImportExe`(`:515-538`)+ "目录内唯一 *.exe 优先、多枚按前缀筛"
/// (`findHostedExe` `:481-507`,两处都不拼死文件名)。
pub const IMPORT_SOURCE_FORMS: &[&str] = &[
    "exe 所在目录",
    "含 exe 的单层包装目录",
    "挂载后的虚拟光驱根",
];
/// 导入只留主程序(hanxi `manager.go:341-346`「Hanxi 把主 exe 拷进托管目录并
/// **只留主程序**」;5 条目平铺包里的中文名附件/更新日志**不入库**)。
/// 百工引擎的导入件(`bg-app/src/importctl.rs:471-531`)是**锚点根整树搬运**
/// (果核/airsnip 那种"整套目录即程序"的语义)⇒ 形态差一条,如实登记
/// [`ENGINE_GAPS`] 第 3 条,不在话术里承诺"只收主程序"。
pub const HANXI_IMPORT_KEEPS_EXE_ONLY: bool = true;
/// 运行中拒导入(hanxi `service.go:286-291` 回执原文「HEU KMS Activator 正在运行,
/// 请先退出再导入」——Windows 下运行中的 exe 被独占,拷贝必然失败)。
pub const IMPORT_REFUSES_WHEN_RUNNING: &str = "HEU KMS Activator 正在运行，请先退出再导入";
/// 版本入参归一(hanxi `store.go:83-88` `normalizeToken`:TrimSpace → 剥单个前导
/// `v`;"v64.0.0" 容忍回传,入库恒无前缀)。判据核 = [`normalize_token`]。
pub const VERSION_NORMALIZE_RULE: &str =
    "trim → 剥单个前导 v(版本串一律无前缀形态,与上游 tag 同形)";
/// 未装话术(hanxi `service.go:494` 原文)——冷启动找不到任何可用版本时的指路句,
/// 百工侧的对应档是"导入本地"这条兜底通道(判据不许把它洗成"请先下载")。
pub const NOTHING_INSTALLED_NOTE: &str =
    "尚未导入任何 HEU KMS Activator 版本，请在下方版本管理导入本地主程序";
/// 下载链缺资产话术(hanxi `manager.go:215` 原文)——更早版本无 rar 资产或未发布
/// 官方摘要 ⇒ 不入可安装表,下载失败话术**如实指路「导入本地」**。
pub const DOWNLOAD_MISS_DIRECTS_IMPORT: &str =
    "远程列表中不存在版本 %s（上游更早的版本无 rar 资产或未发布官方摘要，不入可安装表，请改用「导入本地」）";
/// 持久化(hanxi `store.go:11-27`):`<stateDir>/heukms.json`,键 `activeVersion`
/// (空 = 未指定,冷启动回退最新已装;`imported-` 兜底目录由 importedRank 显式沉底,
/// `service.go:506-522`)与 `followOnExit`(`*bool` 区分"未设定")。
pub const STORE_FILE: &str = "heukms.json";
pub const STORE_KEYS: &[&str] = &["activeVersion", "followOnExit"];

// ─────────────────────────────────────────────────────────────────────────
// 五、进程面(启停/唤窗/探测;hanxi instance 包的逐条一手)
// ─────────────────────────────────────────────────────────────────────────

/// 家族状态词表(hanxi `instance/instance.go:20-24`:stopped/starting/running/
/// failed/external;**内核 `stopping` 折并入 running**,`prober.go:13-15` 原注
/// 「终止窗口对前端保持运行语义,终态由后续广播给出」⇒ 分态话术不许出现 stopping 键)。
pub const STATE_VOCABULARY: &[&str] = &["stopped", "starting", "running", "external", "failed"];
/// 「打开窗口」四档回执词表(hanxi `models.go:5` Action 注释 + `service.go:380-431`:
/// starting `:392` / external-opened `:395-398` / opened `:400-402` / started `:428`;
/// JSON 键形 `action`/`external`/`message`)。
pub const CONTROL_OUTCOME_ACTIONS: &[&str] = &["started", "opened", "external-opened", "starting"];
pub const CONTROL_OUTCOME_KEYS: &[&str] = &["action", "external", "message"];
/// Quit 回执(hanxi `models.go:10-15` + `service.go:433-447`:自有实例 stopped=true、
/// **external 不越权强杀**,指引原文「当前是外部自行启动的实例,请在 HEU KMS
/// Activator 窗口内退出」`:441`)。
pub const QUIT_OUTCOME_KEYS: &[&str] = &["stopped", "external", "message"];
pub const QUIT_EXTERNAL_MESSAGE: &str =
    "当前是外部自行启动的实例，请在 HEU KMS Activator 窗口内退出";
/// 冷启动就绪上限(hanxi `service.go:27` `readyTimeout = 20 * time.Second`,原注
/// 「进程出现」;探测实现 `instance/probe_windows.go:48-56` 轮的是**进程在场**,
/// 不是窗口——与果核看图"可见窗口出现"不同)。消费点 `service.go:417`,超时话术
/// `service.go:421`「等待 … 就绪超时(20 秒),请确认主程序未被安全软件拦截或删除」。
pub const READY_TIMEOUT_MS: u64 = 20_000;
/// 就绪因子的形状缺口:hanxi 判据是"进程名**前缀**在场"(`probe_windows.go:37-45`),
/// 百工 `ReadyProbe` 只有进程名(全等)/端口两因子(`bg-artifact/src/spec.rs:598-609`)
/// ⇒ 现形状装不下前缀档 ⇒ `ready_probe` 留 None(是"形状不够",不是"没有就绪面")。
pub const READY_FACTOR: &str =
    "进程名 HEU_KMS_Activator 前缀在场(probe_windows.go:37-45);百工现形状无匹配档";
/// 外部实例感知轮询(hanxi `service.go:28` `watchInterval = 5 * time.Second`,
/// 起法 `service.go:97-118` 每拍 `RefreshExternal()`;`GetStatus` 前额外复探一次
/// 补轮询间隙 `service.go:370-373`)。
pub const EXTERNAL_WATCH_INTERVAL_MS: u64 = 5_000;
/// 优雅退出宽限(hanxi `instance/instance.go:27-29` `closeGracePeriod = 2 * time.Second`;
/// 百工引擎默认档 2000ms,家族基准清单**本家已在册**(`bg-artifact/src/spec.rs:418-426`
/// 逐字含 heukms:29)⇒ `grace_ms` 留 None 即等价。
pub const CLOSE_GRACE_MS: u64 = 2_000;
/// WM_CLOSE(hanxi `instance/close_windows.go:18` `wmClose = 0x0010`):Quit 宽限窗内
/// 按自有 PID 向全部顶层窗投递(`close_windows.go:26-40`);**"关窗是否即退进程"因上游
/// 闭源 + UPX 压段无法静态取证**(`close_windows.go:28-31` 原注),所以这条是
/// "尽力而为的优雅通道",JobObject 强杀兜底——话术不许承诺"关窗即退"。
pub const WM_CLOSE: u32 = 0x0010;
/// JobObject:`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`(`instance/prober.go:27-31`),
/// 宿主无论怎么退出都连带终止进程树(上游有无子进程无法静态取证,Job 语义不依赖该事实)。
pub const JOB_OBJECT: &str = "JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE(instance/prober.go:27-31)";
/// 「随宿主退出」开关默认 **false = 独立存活**(hanxi `store.go:22` 字段注;
/// 消费点 `service.go:403` `Detached: !s.store.GetFollowOnExit()` ⇒ 默认脱管)。
/// ⇒ 百工侧 `process.detached_ok = true` 的授权来源;接线现状同 guoheview/quicklook/
/// papertodo:`Guard::with_detached`(`bg-process/src/guard.rs:181`)装配根零调用点
/// ⇒ 今天做不到"随不随百工关",不许在话术里承诺([`ENGINE_GAPS`] 第 5 条)。
pub const FOLLOW_ON_EXIT_DEFAULT: bool = false;
/// manifest requireAdministrator 实证(hanxi `instance/prober.go:21-23` 与
/// `close_windows.go:20-24`:PE 资源 MANIFEST/1/2052,level="requireAdministrator"、
/// uiAccess="false";docs/TROUBLESHOOTING.md #108 取证记录)⇒ 未提权拉起直得
/// **errno 740** 且系统**不代弹 UAC**。
pub const ERROR_ELEVATION_REQUIRED: i32 = 740;
/// 740 指引文案必须含「管理员」关键词(hanxi `close_windows.go:54-65` elevateHint,
/// RPC 与事件两条通道共用同一份,`service.go:411-415`;前端 ElevateRestart 据此
/// 判定一键提权重启按钮显隐)。百工侧等价物:`bg-process/src/guard.rs:905-917`
/// map_spawn_error 的 740 档文案(同样含「管理员」);**一键通道未接线**
/// ([`ENGINE_GAPS`] 第 4 条)。
pub const ELEVATE_HINT_CONTAINS_ADMIN: &str = "HEU KMS Activator 要求管理员权限运行（上游 manifest 强制）：请以管理员身份重新启动 Hanxi 后重试";
/// 进程寻窗判据:外部实例按 **PID 直操作**(EnumWindows 归属过滤,
/// `instance/instance.go:163-178` + `close_windows.go:42-48`),**不走二次拉起信使**
/// ——上游单实例契约无法实证(`service.go:39-40`、`instance.go:167-171` 原文
/// 「请勿在后续维护中"好心"改成信使」)。⇒ `process.messenger = None`、
/// `mutex = None`(OpenMutex 从未取证,`prober.go:9-11` 明说放弃互斥体赌注)。
pub const NO_MESSENGER_NO_MUTEX: &str =
    "唤窗按 PID 直操作;无互斥体取证、无二次拉起信使(service.go:39-40、instance.go:167-176)";
/// 外部实例的 UIPI 边界(hanxi `service.go:394-398` 回执原文):机主以管理员自启的
/// HEU,未提权宿主**置不了前台**,话术要指路"以管理员身份重启宿主"。
pub const UIPI_EXTERNAL_NOTE: &str =
    "以管理员自启的外部实例,未提权的宿主受 UIPI 隔离无法置其前台(hanxi service.go:396-397)";
/// 无空闲自动退出(hanxi `service.go:43-44` 原注「本工具是用户主动打开、用完自关的
/// 一次性操作程序,"空闲即退"语义不成立(与 rammap 同类判断)」)⇒ `IdlePolicy::Never`。
pub const IDLE_AUTOEXIT: bool = false;
/// 零上游干预(hanxi `instance/prober.go:24-25`「不播种/不改写上游任何配置文件
/// (HEU 的选项全在它自己界面里,托管只负责启停与版本台账)」)
/// ⇒ 无 `open_config_dir` 钮、`config_dir` 空串、`data_relocate` None、
/// `data_dir_shared_with_upstream: false` 的取值依据。
pub const ZERO_UPSTREAM_INTERVENTION: &str = "不 fork、不播种、不改任何上游设置(prober.go:24-25)";
/// 启动形态(hanxi `instance/instance.go:124-131`:无 CLI 启动参数,唯一语义
/// "无参拉起 → 主窗口显示";32 位 GUI 子系统程序,无控制台窗口需隐藏)⇒
/// `args = []`、`spawn_flags` 空集、`has_stdout_log = false`。
pub const SPAWN_ARGS_EMPTY: bool = true;

// ─────────────────────────────────────────────────────────────────────────
// 六、动作面与数据目录(hanxi RPC ⇄ 百工引擎消费点)
// ─────────────────────────────────────────────────────────────────────────

/// hanxi `HeuKmsService` 的 RPC 导出面(逐条带行号):
/// ListReleases(`service.go:125`)、ListInstalledVersions(`:136`)、
/// DownloadVersion(`:155`)、ImportLocal(`:282`)、RemoveVersion(`:303`)、
/// SetActiveVersion(`:325`)、GetActiveVersion(`:342`)、OpenDir(`:356`)、
/// GetStatus(`:366`)、OpenWindow(`:380`)、Quit(`:433`)、Shutdown(`:451`)、
/// GetFollowOnExit(`:528`)、SetFollowOnExit(`:538`)、RepositoryURL(`:548`)、
/// OpenRepository(`:558`)、OpenReleasePage(`:571`)。
/// 百工侧的对应物分两类:启停装卸走装配根引擎面(`HostedCommand::*`/`hosted_action`),
/// 纯判据走本方言 rpc;**两边都不新造第二套"看着像"的动词**。
pub const HANXI_RPC_SURFACE: &[(&str, &str)] = &[
    (
        "ListReleases",
        "service.go:125 ⇒ 引擎通用面 fetch::releases",
    ),
    ("ListInstalledVersions", "service.go:136 ⇒ Tree::installed"),
    (
        "DownloadVersion",
        "service.go:155 ⇒ HostedCommand::Install(解包段今天见缺口账)",
    ),
    (
        "ImportLocal",
        "service.go:282 ⇒ bootstrap.rs:701 \"import_local\"",
    ),
    ("RemoveVersion", "service.go:303 ⇒ \"uninstall\" handler"),
    (
        "SetActiveVersion",
        "service.go:325 ⇒ \"set_active\"(typed 入口,不重复声明)",
    ),
    ("GetActiveVersion", "service.go:342 ⇒ 总览下发位"),
    ("OpenDir", "service.go:356 ⇒ \"open_dir\""),
    ("GetStatus", "service.go:366 ⇒ 引擎状态快照"),
    (
        "OpenWindow",
        "service.go:380 ⇒ HostedCommand::Activate/Start",
    ),
    ("Quit", "service.go:433 ⇒ HostedCommand::Quit"),
    ("Shutdown", "service.go:451 ⇒ 装配根收尾"),
    (
        "GetFollowOnExit/SetFollowOnExit",
        "service.go:528/:538 ⇒ detached_ok 授权位(接线见缺口)",
    ),
    (
        "RepositoryURL/OpenRepository",
        "service.go:548/:558 ⇒ \"open_repo\"",
    ),
    (
        "OpenReleasePage",
        "service.go:571 ⇒ 版本表 release_url 派生(host_view.rs:72-76)",
    ),
];
/// 事件词表(hanxi `service.go:89/:226`:`heukms:instance-state`、
/// `heukms:version-download`;进度阶段词表 `version/models.go:72-80` =
/// downloading/extract/done/error,verify 折进 download、install 折进 done,
/// 不造幻影步骤)。journal 步骤词表 `service.go:148` = download/unpack/place。
pub const PROGRESS_STAGES: &[&str] = &["downloading", "extract", "done", "error"];
pub const INSTALL_JOURNAL_STEPS: &[&str] = &["download", "unpack", "place"];
/// 单下载事务预算(hanxi `manager.go:42-43` `fetchBudget = 10 * time.Minute`;
/// 资产镜像组 `downloader.go:10-17`(github + ghfast/gh-proxy.com/mirror.ghproxy 三镜像,
/// 与百工 `fetch.rs:84-88` 同族),API 镜像组 `remote.go:41-46`)。
pub const DOWNLOAD_BUDGET_MS: u64 = 600_000;
/// 「打开位置」判据(hanxi `service.go:356-364` OpenDir → `windows.RevealDir`,
/// 原注「刻意不走 explorer.exe <file> 的"执行"语义」)⇒ 落点 = 版本隔离目录本身,
/// 与 config_dir(空)无第二扇门。
pub const OPEN_DIR_IS_VERSION_DIR: &str =
    "open_dir 开的是版本隔离目录(service.go:356-364);HEU 无独立配置目录可开(prober.go:24-25)";

// ─────────────────────────────────────────────────────────────────────────
// 七、许可证取证(2026-12-07 一手复核;裁决归机主,本层不下结论)
// ─────────────────────────────────────────────────────────────────────────

/// **复核结论:上游仓库无 LICENSE 文件**(比 registry.rs:195 那条既有取证更硬):
/// ① `GET api.github.com/repos/zbezj/HEU_KMS_Activator` → 仓库对象 `license: null`;
/// ② `GET .../license` → **HTTP 404**(GitHub 对"未识别/不存在许可证"的判定);
/// ③ `GET .../contents/`(master,唯一分支)→ 仓库根逐字只有
/// `HEU_KMS_Activator使用说明手册.pdf`、`HEU_KMS_Activator_v60使用说明.pdf`、
/// `README.md`(19 字节)三件——与 hanxi `instance/prober.go:9`「master 只剩两份
/// PDF 与 19 字节 README」互证;
/// ④ README 原文逐字 = `# HEU_KMS_Activator`(raw.githubusercontent,2026-12-07)
/// —— 一个标题,**没有任何许可/分发条款**。
pub const LICENSE_EVIDENCE: &str =
    "license 字段 null + /license 端点 404 + 仓库根仅两 PDF 与 19 字节 README(原文只有标题)⇒ 无 LICENSE 文件,取证 2026-12-07";
/// **未证实项(如实说,不猜)**:两份 PDF 说明手册内部是否含许可/分发条款——
/// 未下载未解析,`未证实`;取法 = 手册 PDF 原文逐页读(需要下载 2MB×2,归"允许
/// 本机取证"的裁决范围)。Release 页面正文是否含许可声明同理**未证实**(本次只核了
/// API 的结构字段与 tag/assets)。
pub const LICENSE_PDF_UNVERIFIED: &str =
    "两份 PDF 手册与 release 正文是否含许可条款:未下载未读,未证实(取法见 ENGINE_GAPS 之外的裁决清单)";
/// hanxi 侧的收录风险提示(hanxi `module.go:20-21` 原文「上游后期闭源、主程序无代码
/// 签名,Windows Defender 一类实时保护大概率拦截删除该文件——前端提示条与异常退出
/// 文案都写明」)。"后期闭源"与"源码未公开"两证:master 仓库结构(`LICENSE_EVIDENCE` ③)
/// + `prober.go:9` 原注。
pub const UPSTREAM_RISK_NOTE: &str =
    "闭源(源码未公开)且主程序无代码签名;实时防护大概率拦截删除文件(hanxi module.go:20-21)";
/// 在册的百工侧裁决证据:DECISIONS.md D56:290「heukms…②许可证与再分发口径(D31 红线
/// 名单里就有 heukms,不许把上游包打进发布物)」;MODULES.md:978 缺口表「许可证/分发
/// 边界待裁」;`registry.rs:347/:365` 与 `host_view.rs:2273/:3642/:3690` 四处闸钉死
/// heukms 永不进 `app:` 图标轨。⇒ **能不能收纳、能不能替机主下载分发、要不要屏上
/// 明写"闭源工具,风险自负",这三问归机主;本层只落证据与占位,判据不许抹。**
pub const LICENSE_PENDING_DECISION: &str =
    "待机主裁决(DECISIONS D56:290 / MODULES.md:978):能否收纳、能否代下载分发、屏上是否明写闭源风险";

// ─────────────────────────────────────────────────────────────────────────
// 八、红线词表(声明面/话术里不许出现的东西)
// ─────────────────────────────────────────────────────────────────────────

/// **代跑激活冒充词表**:百工只做"收纳 + 托管启停 + 唤窗 + 版本/目录",激活动作
/// 全在 HEU 自有窗口里完成(hanxi `module.go:4-5` 纯托管裁决)。屏上话术、动作 id、
/// 序列化声明面全文都不许出现下列承诺。判据 `no_run_activation_promise_anywhere`
/// 三层扫描(动作 id / 话术告示 / 序列化全文),零命中。
pub const FORBIDDEN_ACTIVATION_CLAIMS: &[&str] = &[
    "已激活",
    "替你激活",
    "一键激活",
    "代激活",
    "激活完成",
    "成功激活",
    "激活成功",
    "完成激活",
    "一键搞定",
    "已为你激活",
];
/// 动词面词表补充:动作 id 里不许出现 activate 类动词(引擎的 `HostedCommand::Activate`
/// 是唤窗语义,与本家的红线词在**声明面键位**上严格分家——动作 id 表用
/// `open_window`,不新开 "activate" 字样)。
pub const FORBIDDEN_ACTIVATION_ACTION_IDS: &[&str] = &[
    "activate",
    "run_activation",
    "quick_activate",
    "one_click_activate",
    "kms_activate",
];
/// **许可证抹白词表**:无 LICENSE(`LICENSE_EVIDENCE`)这件事不许在屏面话术里被
/// 写成下列说法。判据 `license_reality_not_whitewashed_anywhere`:序列化声明面
/// + 方言 rpc 全文零命中。
///
/// 反向要求:`license.note` 必须逐字带出 "闭源(源码未公开)"/"无 LICENSE"/"待机主裁决" 三个事实词。
pub const FORBIDDEN_LICENSE_WHITWASH_CLAIMS: &[&str] = &[
    "开源",
    "可自由分发",
    "自由分发",
    "允许再分发",
    "许可证允许",
    "已获授权分发",
    "开源许可",
];
/// 资产冒充词表:解包链不通 ⇒ 声明面不许出现"已安装/安装成功"式承诺,
/// 也不许拿 zip 形制冒充 rar(判据 `hosted_asset_shape_is_rar_not_fake_zip`)。
pub const FORBIDDEN_INSTALL_CLAIMS: &[&str] = &["已安装远程版本", "远程安装可用", "解包已接线"];

// ─────────────────────────────────────────────────────────────────────────
// 九、引擎缺口账(逐条带"实现面在哪 / 没有它哪条路走不通")
// ─────────────────────────────────────────────────────────────────────────

/// 缺口账:`(缺口, 实现面/消费点证据 + 它卡死哪条路)`。
/// 远程下载解包 vs 本地导入兜底的可用性按事实分列:
/// - **远程链**:列表 ✓(GitHub 源在 fetch 层全接线)→ 下载+官方摘要核验 ✓ →
///   **解包 ✗**(tree.rs:254-255 当场 Err)⇒ 远程安装整条今天走不通,断在解包一步;
/// - **本地导入链**:handler ✓(bootstrap.rs:701 → importctl),**当前实测锚点名**的
///   目录可用;其余版本目录因锚点全等闸判 `source_no_anchor` 拒入(整名档挡所有
///   "不是这一版"的原件,拒语点名缺件)——兜底通道"能用但脆",不是"通了"。
pub const ENGINE_GAPS: &[(&str, &str)] = &[
    (
        "缺 RAR5 解包器(D65 待裁)",
        "实现面证据:unpack.rs:1 模块头「Rar5(S3 结论:rar-rs 0.17,接线待波 3)」+ \
         unpack.rs:280-284 返回 Err 的桩 + tree.rs:254-255 对 PortableRar5 资产直接 \
         Err(「rar5 链待波3(S3 已过)」);Cargo.toml 无 rar 依赖(DECISIONS.md:365 实测 grep 0)。 \
         卡死的路:**远程下载→解包→落位**(列表与下载核验都能走,断在解包)。 \
         修法归机主裁 D65(rar-rs 依赖进不进,体积代价实测,别照抄「应该没涨」; \
         S3.md:34-36 附注:读路径无 GPL 传染,写路径涉 RAR 专利面,百工只读)。",
    ),
    (
        "动态锚点(版本漂移名)未接线",
        "上游主 exe 名形制 HEU_KMS_Activator_v<version>.exe(manager.go:24-27、S3.md:25), \
         hanxi 判据是「目录内唯一 *.exe 优先、多枚按前缀筛」(findHostedExe manager.go:481-507)。 \
         百工引擎的执行面全是**全等名**:tree.rs:464-471 has_anchor 全等比较、 \
         importctl.rs:472+440 导入认 anchor 全等、启动寻径 = 目录 + spec.process.exe 全等 \
         (bootstrap.rs:1981)。S3.md:30-32 自己写了修法:Layout 需要 Glob{prefix,suffix} 档, \
         今天没有。卡死的路:远程解包链的落位闸(解包通了也会卡锚点); \
         本地导入链只有与声明锚点**同名**的版本走得进,其余版本判 source_no_anchor。",
    ),
    (
        "已装扫描缺核账与身份闸",
        "hanxi 三重健康闸(manager.go:122-149:exe 非空 / FileVersion 核账 / \
         FileDescription 身份)在百工已装扫描面零消费点——pe_file_version 只在导入链 \
         用一次(importctl.rs:521),FileDescription 全仓无实现(实测 grep 0)。 \
         后果:目录内容被换/损坏时,百工的 ListInstalled 会把名对形不对的 exe 照列 \
         (hanxi 会跳过),「启动」就可能拉起无关程序——这是 hanxi 明说的安全边界 \
         (manager.go:366-370)。",
    ),
    (
        "提权一键通道未接线",
        "bg_win32::elevate 在产品路径零调用点(host_view.rs:798 注释自陈;bcu/spec.rs:204-219 \
         已同口径裁过先例);740 文案引擎有(guard.rs:905-917 含「管理员」,喂不喂 ElevateRestart \
         没有下文)。卡死的路:未提权百工的**冷启动拉起**(requireAdministrator 直得 740 \
         且系统不代弹 UAC,manager/module 取证见 CLOSE 侧常量)⇒ open_window 的 \
         running/external 唤窗分支可服务,stopped 冷启动档今天必败——钮整体 Unwired。",
    ),
    (
        "detached 授权无装配根消费点",
        "Guard::with_detached(guard.rs:181)在 bg-app 零调用点(实测 grep;guoheview/ \
         quicklook/papertodo 同款已登记)。本家授权事实同族:store.go:22 默认 false ⇒ \
         Detached=true(「不随宿主关闭」是默认档,service.go:403)⇒ spec 填 detached_ok=true \
         只是授权位;「随百工退出」开关今天同样做不到,不许在话术里承诺。",
    ),
    (
        "外部实例按全等名探测",
        "bg_win32::process::pids_by_name 全等比较(ready.rs:15 自陈),而 hanxi 判据是 \
         **前缀**(probe_windows.go:37-45)⇒ 外部实例只要版本漂移(改名/换版), \
         external 档探测就落空,terminate_external 的目标坐标(圈外 pid)取不到。 \
         本家仍按 D23 判据声明该钮(EXTERNAL_INSTANCES ∧ exe 非空),话术以实测名为准。",
    ),
    (
        "导入形态差异:整树搬运 vs 只留主程序",
        "hanxi 导入把主 exe **单独**拷进托管目录(manager.go:341-346,iso 根/解包目录里 \
         的其余条目不收);百工 importctl 是锚点根**整树**搬运(果核语义)。⇒ 选挂载光驱根 \
         或解包目录导入时,百工会把 README/more-info 等旁挂条目一并收进隔离目录。 \
         不谎称等价,也不当布局闸(required 留空,依据见 HANXI_IMPORT_KEEPS_EXE_ONLY)。",
    ),
    (
        "列表闸「非三段数字 tag 出局」的 glob 表达不了",
        "hanxi 闸 ② 是正则(remote.go:48-50);百工 tag_glob 只有 `*` 通配 \
         (bg-artifact/src/spec.rs glob 头注自陈「说不出段数/数字段」)。 \
         实测后果=0:形状外行(24.4.1RP/24.4.1Beta)同时踩摘要闸出局,两账今天重合 \
         (MEASURED_SNAPSHOT 判据复算钉住);上游哪天给畸形 tag 挂上 digest,引擎会多列, \
         这条要翻案时先补正则档。",
    ),
];

// ─────────────────────────────────────────────────────────────────────────
// 十、纯函数判据核(测试与方言共用同一份,不留第二套)
// ─────────────────────────────────────────────────────────────────────────

/// 版本令牌归一(hanxi `store.go:83-88` normalizeToken:trim → 剥**单个**前导 `v`)。
pub fn normalize_token(v: &str) -> String {
    v.trim().strip_prefix('v').unwrap_or(v.trim()).to_string()
}

/// 三段数字形状闸(hanxi `remote.go:48-50` 正则的零 regex 实现,windterm 同族写法)。
pub fn is_plain_three_segment(s: &str) -> bool {
    let mut segs = 0usize;
    for part in s.split('.') {
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return false;
        }
        segs += 1;
    }
    segs == 3
}

/// hanxi 入列闸(`remote.go:187-196`):非 draft ∧ tag 过形状 ∧ 存在 .rar ∧
/// 该 rar 挂官方摘要。返回 true ⇒ 进可安装表。
pub fn hanxi_installable(tag: &str, draft: bool, assets: &[(&str, bool)]) -> bool {
    if draft || !is_plain_three_segment(tag) {
        return false;
    }
    assets
        .iter()
        .any(|(name, has_sha)| name.to_lowercase().ends_with(HOSTED_ASSET_EXT) && *has_sha)
}

/// 百工引擎侧的列表闸(`fetch::list_verdict` 同序:形状/tag_glob → 摘要),
/// 本家声明的取值是 tag_glob=None + require_official_digest=true。
/// 与 [`hanxi_installable`] 的等价性判据在 tests(`remote_list_gates_reproduce_hanxi_table`)。
pub fn baigong_list_gates_pass(_tag: &str, draft: bool, assets: &[(&str, bool)]) -> bool {
    if draft {
        return false;
    }
    // tag_glob=None ⇒ 引擎不筛形状(「表达不了」一账进缺口清单);摘要闸开:任一资产带
    // 官方 sha256 即过(release_digest_grade 的 Official 档是"任一资产"口径,
    // bg-artifact/src/spec.rs require_official_digest 注)。
    assets.iter().any(|(_, has_sha)| *has_sha)
}

/// 把实测快照的资产行转成引擎 `Asset`(fixture 的单源构造点)。
/// url 按资产名拼 GitHub 形制;digest 在场填 `sha256:<hex>`(`MEASURED_LATEST_RAR_SHA256`
/// 一个真值,其余行只标"有摘要"形状)。
pub fn snapshot_asset(name: &str, version: &str, has_sha: bool) -> Asset {
    Asset {
        name: name.to_string(),
        url: format!("{REPO_URL}/releases/download/{version}/{name}"),
        browser: Some(format!("{REPO_URL}/releases/download/{version}/{name}")),
        size: Some(if name.ends_with(".rar") {
            MEASURED_LATEST_RAR_BYTES
        } else {
            MEASURED_LATEST_ISO_BYTES
        }),
        digest: has_sha.then(|| {
            format!(
                "{DIGEST_PREFIX}{}",
                if name.ends_with(".rar") {
                    MEASURED_LATEST_RAR_SHA256
                } else {
                    MEASURED_LATEST_ISO_SHA256
                }
            )
        }),
    }
}

/// hanxi 的挑资产判据(后缀 .rar)在名字谱上的等价实现(`remote.go:119-131`)。
pub fn hanxi_picks_rar(names: &[&str]) -> Option<usize> {
    names
        .iter()
        .position(|n| n.to_lowercase().ends_with(HOSTED_ASSET_EXT))
}

/// 按形制拼当前包内 exe 名(`HEU_KMS_Activator_v<version>.exe`;形制依据
/// manager.go:24-27 + S3.md:25,对未解包版本是**推断档**,判据只拿它验形状)。
pub fn exe_name_for_version(version: &str) -> String {
    format!("{EXE_NAME_PREFIX}_v{version}.exe")
}

/// 按形制拼托管 rar 资产名(实测:ASSET_NAME_SHAPE,65.0.1 逐字命中)。
pub fn rar_asset_name_for_version(version: &str) -> String {
    format!("{EXE_NAME_PREFIX}_v{version}.rar")
}

/// 排序权重闸(hanxi `service.go:504-522` versionCompare/importedRank:imported- 兜底
/// 目录恒沉底,防 versioncmp 对非规范形状退化字典序时"imported-…"反被误判最新)。
pub fn imported_rank(version: &str) -> u8 {
    if normalize_token(version).starts_with(IMPORTED_FALLBACK_PREFIX) {
        1
    } else {
        0
    }
}
