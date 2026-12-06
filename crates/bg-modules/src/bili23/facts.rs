//! bili23 的取证常量表 —— 每条都是一个 `文件:行` 的离散事实,`spec.rs`/`mod.rs` 与
//! 判据只读这里,不在别处抄第二份(单源纪律同 `piik/facts.rs`、`recordly/facts.rs`)。
//!
//! # 取证口径(2026-12-07 现场重取,不引用任何旧读数)
//! - 一手代码:`../hanxi/internal/modules/bili23/` 全目录逐文件读(`module.go`/
//!   `service.go`/`store.go`/`models.go` + `instance/` 五件 + `version/` 六件),
//!   目录册条目 `../hanxi/internal/app/catalog.go:43-52`,前端话术
//!   `../hanxi/frontend/src/adapters/bili23.ts`;
//! - 上游实测:GitHub API `repos/ScottSloan/Bili23-Downloader/releases?per_page=100`
//!   → HTTP 200、**70 条 release**(单页即全量),逐条 tag/资产名/digest/size
//!   (全程**未下载任何包文件**);`releases/latest` → v2.22.1(2026-12-05 发布);
//!   仓库元数据 → license **GPL-3.0**、stargazers 9642、pushed_at 2026-12-05;
//! - 凭据面一手:`https://raw.githubusercontent.com/ScottSloan/Bili23-Downloader/main/
//!   src/util/common/config.py`(经镜像通道读取,2026-12-07 复核)——
//!   登录凭据在上游是 **DPAPI 加密落盘**,不是明文(见「凭据面」一节)。
//!
//! # 机主口径(必须进声明面,不许漂)
//! **「不承诺永远能下」**:解析与下载全部在 Bili23 自有窗口内完成(hanxi
//! `module.go:8-10` 纯托管决策),百工只装对版本、起停受控、状态如实
//! (`service.go:37-38`「本服务只做三件事」);B 站接口/风控变动导致的解析或下载
//! 失败由上游承担,百工侧**不写任何"保证可用/永远能下"式承诺**。落点见
//! [`AVAILABILITY_DISCLAIMER`] 与 [`FORBIDDEN_AVAILABILITY_CLAIMS`]。

// ───────────────────────────── 目录册与导航身份(hanxi 逐字) ─────────────────────────────

/// hanxi `app/catalog.go:43` `ID: "bili23"`(兼 versions/<id>/ 目录名与 RPC 路由键)。
pub const CATALOG_ID: &str = "bili23";
/// hanxi `app/catalog.go:44` `Name: "Bili23 Downloader"`;与 `module.go:48`
/// `Info().Name` 两处同值 ⇒ 展示名无歧义可裁(取值纪律同 recordly)。
pub const CATALOG_NAME: &str = "Bili23 Downloader";
/// hanxi `app/catalog.go:45` Description **原句全文**(逐字对照基准,判据在 tests)。
pub const CATALOG_DESCRIPTION_RAW: &str =
    "收纳开源 B 站视频下载器 Bili23 Downloader：版本管理、JobObject 托管启停与窗口唤起";
/// 按 registry.rs:29-46 的「：」裁剪口径:取到最先出现的「：」为止,
/// 其后的子功能列举整段丢弃(裁;与 rufus/piik/recordly 同口径,句内无括号,
/// 不存在「尾部括号附注丢不丢」的第二问)。
pub const CATALOG_DESCRIPTION_TRIMMED: &str = "收纳开源 B 站视频下载器 Bili23 Downloader";
/// hanxi `app/catalog.go:46` `Category: "media"`(与 `module.go:59` Nav
/// `GroupMedia`、`navigation.ts:230` `bili23: 'media'` 三处同词)。
pub const CATALOG_CATEGORY: &str = "media";
/// hanxi `app/catalog.go:48` Capabilities:`hosted-versions`/`managed-process`/
/// `tray-commands` 三条;`:49` Entrypoints = RPC/Navigation/Search/Tray;
/// `:50` Platform windows-only;`:51` Permissions 空(无任何权限申请)。
pub const CATALOG_CAPABILITIES: &[&str] = &["hosted-versions", "managed-process", "tray-commands"];
/// hanxi `module.go:59` Nav Title「Bili23 下载」(导航面另一档字面量,不参与展示名裁决)、
/// Icon `app:bili23`、Order 89;`navigation.ts:303` 同词。**图标入库轨另批接线**
/// (hanxi 已随其发布物分发 `internal/app/appicons/bili23.png`,百工 ui/ 资产目录本轮禁改)。
pub const NAV_TITLE: &str = "Bili23 下载";
pub const NAV_ICON_TRACK: &str = "app:bili23";

// ───────────────────────────── 上游身份与资产形制 ─────────────────────────────

/// 上游仓库 owner(hanxi `version/remote.go:24` `repoOwner = "ScottSloan"`)。
pub const REPO_OWNER: &str = "ScottSloan";
/// 上游仓库名(hanxi `version/remote.go:25` `repoName = "Bili23-Downloader"`)。
pub const REPO_NAME: &str = "Bili23-Downloader";
/// 仓库页(hanxi `version/remote.go:36` `RepoURL()` 拼出的同一个值)。
pub const REPO_URL: &str = "https://github.com/ScottSloan/Bili23-Downloader";
/// hanxi 侧列表 API 取数串(hanxi `version/remote.go:26-27`,per_page=**60**;
/// 百工引擎统一 per_page=100 = `bg-artifact/src/fetch.rs:332`,单页即全量,见实测账)。
pub const API_RELEASES_PATH: &str =
    "https://api.github.com/repos/ScottSloan/Bili23-Downloader/releases?per_page=60";
/// 远程列表内存缓存时长(hanxi `version/remote.go:29-30` `cacheTTL = 10 * time.Minute`;
/// 百工引擎同值 `bg-artifact/src/fetch.rs:66`,判据同为「防未认证 60 次/小时限流」)。
pub const CACHE_TTL_SECS: u64 = 600;
/// GitHub API digest 字段前缀(hanxi `version/remote.go:32-33` `digestPrefix = "sha256:"`)。
pub const DIGEST_PREFIX: &str = "sha256:";
/// GitHub API 候选前缀(hanxi `version/remote.go:39-44` `apiBaseURLs`:直连优先 +
/// ghfast/gh-proxy/ghproxy.net 逐个回退);资产下载候选同族四前缀
/// (`version/downloader.go:15-22` `assetMirrors`:github.com + ghfast.top +
/// gh-proxy.com + mirror.ghproxy.com,原注「直连常在数 MB 处 Connection reset」)。
pub const API_BASE_URLS: &[&str] = &[
    "https://api.github.com",
    "https://ghfast.top/https://api.github.com",
    "https://gh-proxy.com/https://api.github.com",
    "https://ghproxy.net/https://api.github.com",
];

/// Windows x64 便携资产名 pattern —— **带版本段**(hanxi `version/remote.go:118`
/// 注释原例 `Bili23-Downloader_2.15.0_windows_x64_portable.zip` + `:121-139`
/// `findPortableAsset`:精确名 `bili23-downloader_<ver>_windows_x64_portable.zip`
/// 全等优先、后缀 `_windows_x64_portable.zip ∧ 名字含 ver` 兜底,两级都大小写不敏感)。
/// 与引擎 `AssetRule::PortableZip` 的「glob ∧ 版本必须在名里」单遍判据逐字同形
/// (`bg-artifact/src/spec.rs:150-168`):**本家资产名含版本段 ⇒ 裸名两档
/// (`PortableZipBareName`/`NsisBareName`)对百家一律禁选**——那是给「名字里根本没有
/// 版本段」的上游(piik/recordly)开的口子,百家 22/22 实测名都带版本段
/// ([`MEASURED_ASSET_NAME_HAS_VERSION`])。
pub const ASSET_PATTERN: &str = "Bili23-Downloader_*_windows_x64_portable.zip";
/// 实测样本名(v2.15.0 行,hanxi 注释同例)。
pub const ASSET_NAME_EXAMPLE: &str = "Bili23-Downloader_2.15.0_windows_x64_portable.zip";

/// 主入口 exe(hanxi `version/manager.go:19` `exeName = "Bili23.exe"`,原注
/// 「Python-Static 静态解释器改壳,GUI 子系统,进程常驻」)。
pub const EXE_NAME: &str = "Bili23.exe";
/// 引导脚本锚点(hanxi `version/manager.go:20` `bootstrapName = "_pystand_static.int"`,
/// 原注「与 exe 同级,缺失即布局损坏」;与 `instance/instance.go:135-136` 工作目录
/// 锁定同判据「引导脚本按 __file__ 相对路径加载 script/」)。
pub const BOOTSTRAP_NAME: &str = "_pystand_static.int";
/// 应用主模块锚点(hanxi `version/manager.go:21` `scriptMainRel = "script/main.py"`
/// 「布局自检第三锚点」;三锚点拒装原文 `:263-264`「zip 布局无效:缺少 … 三锚点」)。
pub const SCRIPT_MAIN_REL: &str = "script/main.py";
/// 官方 zip 的顶层包装目录(hanxi `version/manager.go:22` `topDirName =
/// "Bili23-Downloader"`,原注「收割展平的对象」;收割实现 `:351-400`
/// `harvestPayloadRoot`,复验收割结果「exe 落回 staging 根且非空」`:400-403`;
/// 上游若改扁平布局自然兼容=收割 no-op,`:258-259` 原注)。
/// 百工侧对应 `Layout::anchor_at_root = false`(锚点**在**单层包装目录内,
/// 引擎的剥壳定位就是这一步的等价物;钉成 true 会把远程链从第一天起全拒,
/// termora 那条包装层坑的对偶)。
pub const TOP_WRAPPER_DIR: &str = "Bili23-Downloader";
/// 版本隔离目录前缀(hanxi `version/manager.go:26-28` `treeEntryName = "bili23"`、
/// `dirPrefix = treeEntryName + "_"`;目录名 `bili23_<版本>` 消费点 `:492`)。
pub const TREE_PREFIX: &str = "bili23_";
/// 包体积账(hanxi `version/models.go:5-6` 原注「体积 ~43MB(108MB 展开)」+
/// `service.go:318-320` 导入话术「整目录复制(~108MB)」;实测 v2.22.1 zip
/// 40 333 413 字节,2026-12-07)。
pub const ZIP_BYTES_LATEST: u64 = 40_333_413;

// ───────────────────────────── 上游发布实测(2026-12-07,GitHub API) ─────────────────────────────

/// releases 全量条数(API 200,per_page=100 单页即全量;hanxi 的 per_page=60 只取
/// 前 60 条 = 最旧 10 条今天进不了它的列表,今天全部落在出局集里,零账实差)。
pub const MEASURED_RELEASES_TOTAL: usize = 70;
/// draft 旗命中数(实测 0)。
pub const MEASURED_DRAFT: usize = 0;
/// prerelease 旗命中数(v2.00.0-rc.1 / v2.00.0-rc.2 两条,tag 同时非三段)。
pub const MEASURED_PRERELEASE: usize = 2;
/// 非纯数字三段 tag 的条数(2 条 -rc + 19 条两段旧版 v1.50/v1.45/…/v1.12,
/// 逐条对照 hanxi `version/remote.go:49` `plainSemverTag`)。
pub const MEASURED_TAG_SHAPE_FAIL: usize = 21;
/// **hanxi 列表口径(形状 ∧ 便携 zip ∧ 摘要三闸,`remote.go:182-195`)今天实入列条数**。
pub const MEASURED_HANXI_KEPT: usize = 22;
/// 过形状闸但**没有** `_windows_x64_portable.zip` 资产的条数(v1.51.0~v1.70.4 族 +
/// v1.13.1,27 条;hanxi 在列表层剔,百工引擎列表层无「资产形制」闸 ⇒ 其中带
/// digest 的 13 条会入列、下载时 pick 恒回「无匹配资产」——差额账见
/// [`MEASURED_ZIPLESS_WITH_DIGEST`],登记在 `spec.rs` 头注拦路石)。
pub const MEASURED_ZIPLESS_SHAPED: usize = 27;
/// 上述 27 条里**带官方摘要**的 13 条(v1.63.0~v1.70.4;旧形制资产名如
/// `Bili23_Downloader-1.70.4-windows-x64.zip`、`Bili23_Downloader_v1.63.0_win_release.zip`,
/// 与现形制 `Bili23-Downloader_<ver>_windows_x64_portable.zip` 下划线/连字符两级都不同,
/// ASSET_PATTERN 挑不中)。
pub const MEASURED_ZIPLESS_WITH_DIGEST: usize = 13;
/// 那 13 条的 tag 列(百工引擎列表层**拦不住**的差额账,逐条 v1.63.0→v1.70.4;
/// spec.rs 头注拦路石 1 的点名清单)。
pub const MEASURED_ZIPLESS_WITH_DIGEST_TAGS: &[&str] = &[
    "v1.70.4", "v1.70.3", "v1.70.2", "v1.70.1", "v1.70.0", "v1.66.1", "v1.66.0", "v1.65.2",
    "v1.65.1", "v1.65.0", "v1.64.0", "v1.63.1", "v1.63.0",
];
/// 缺 zip 的 27 条里无摘要的 14 条(v1.62.0 及更早,含零资产的 v1.13.1)——
/// 这一批被摘要闸与 hanxi 同判剔除。
pub const MEASURED_ZIPLESS_NO_DIGEST: usize = 14;
/// 上述 14 条的 tag 列。
pub const MEASURED_ZIPLESS_NO_DIGEST_TAGS: &[&str] = &[
    "v1.62.0", "v1.61.1", "v1.61.0", "v1.60.1", "v1.60.0", "v1.56.1", "v1.56.0", "v1.55.0",
    "v1.54.0", "v1.53.0", "v1.52.0", "v1.51.1", "v1.51.0", "v1.13.1",
];
/// 两段式旧 tag 19 条(hanxi 正则与百工 `v*.*.*` 两判同剔):v1.50/1.45/…/v1.12。
pub const MEASURED_OLD_SHAPE_TAGS: usize = 19;
/// 资产名**旧形制**样本(2026-12-07 API 实读,判据用来钉"ASSET_PATTERN 对旧行恒挑不中"):
/// v1.70.4 行三枚 + v1.63.0 行三枚。
pub const LEGACY_ASSET_SAMPLES: &[&str] = &[
    "Bili23_Downloader-1.70.4-linux-amd64.deb",
    "Bili23_Downloader-1.70.4-windows-x64-setup.exe",
    "Bili23_Downloader-1.70.4-windows-x64.zip",
    "Bili23_Downloader_v1.63.0_release.zip",
    "Bili23_Downloader_v1.63.0_win_ffmpeg_release.zip",
    "Bili23_Downloader_v1.63.0_win_release.zip",
];
/// 过闸 22 行里资产名带版本段的条数(22/22 ⇒ 裸名两档对百家永久禁选,见
/// [`ASSET_PATTERN`] 注)。
pub const MEASURED_ASSET_NAME_HAS_VERSION: usize = 22;
/// 过闸 22 行里带官方 sha256 摘要的条数(22/22;hanxi `remote.go:186-190` 原注
/// 「GitHub 自 2024 年起所有新资产均带 digest,本仓库实测全量覆盖」今日复核成立)。
pub const MEASURED_DIGEST_COVERAGE: usize = 22;
/// 最新 release(hanxi 描述例 v2.15.0 之后已发到 v2.22.x;2026-12-05 发布,
/// pushed_at 同日 ⇒ 上游活跃)。
pub const MEASURED_LATEST_TAG: &str = "v2.22.1";
/// 上游仓库许可证(2026-12-07 API 实测 `license.spdx_id`;GPL-3.0 的随发布物义务
/// 归上游,B 站下载器的图标/名称许可口径见机主裁决点)。
pub const UPSTREAM_LICENSE: &str = "GPL-3.0";
/// 过闸 22 行的 tag 列(逐条 API 实读,2026-12-07;v2.00.1~v2.00.7 是**前导零段**
/// 变体,`remote.go:47-48` 原注点名 v2.00.7,字典序会错、数值分段才对 ——
/// `service.go:565-567` versionCompare 原注同账)。
pub const MEASURED_KEPT_TAGS: &[&str] = &[
    "v2.22.1", "v2.22.0", "v2.21.0", "v2.20.0", "v2.15.0", "v2.14.0", "v2.13.0", "v2.12.1",
    "v2.12.0", "v2.11.0", "v2.10.4", "v2.10.3", "v2.10.2", "v2.10.1", "v2.10.0", "v2.00.7",
    "v2.00.6", "v2.00.5", "v2.00.4", "v2.00.3", "v2.00.2", "v2.00.1",
];
/// v2.22.1 的**全资产矩阵**(13 枚,2026-12-07 API 逐名读取,不增不减):
/// 同 release 并列 installer(`_windows_x64.exe`)、win7 变体(`_windows_x64_for_win7.exe`)、
/// Linux AppImage/rpm/deb/tar.gz、macOS dmg —— 判据用它核对 ASSET_PATTERN 只挑中
/// 便携 zip 一枚(hanxi `remote.go:117-120` 原注「后缀兜底天然排除其余全部形态」)。
pub const MEASURED_ASSET_MATRIX_V2221: &[&str] = &[
    "Bili23-Downloader_2.22.1_linux_aarch64.AppImage",
    "Bili23-Downloader_2.22.1_linux_aarch64.rpm",
    "Bili23-Downloader_2.22.1_linux_amd64.deb",
    "Bili23-Downloader_2.22.1_linux_amd64_portable.tar.gz",
    "Bili23-Downloader_2.22.1_linux_arm64.deb",
    "Bili23-Downloader_2.22.1_linux_arm64_portable.tar.gz",
    "Bili23-Downloader_2.22.1_linux_x86_64.AppImage",
    "Bili23-Downloader_2.22.1_linux_x86_64.rpm",
    "Bili23-Downloader_2.22.1_macos_aarch64.dmg",
    "Bili23-Downloader_2.22.1_macos_x86_64.dmg",
    "Bili23-Downloader_2.22.1_windows_x64.exe",
    "Bili23-Downloader_2.22.1_windows_x64_for_win7.exe",
    "Bili23-Downloader_2.22.1_windows_x64_portable.zip",
];
/// v2.22.1 便携 zip 的官方 sha256(API `digest` 原样剥前缀,判据核长度与小写 hex)。
pub const MEASURED_SHA256_V2221: &str =
    "8713981f824f5703c6715d3d23e92fcc86ab58c8df138f7163a42812d463b49e";

// ───────────────────────────── 列表闸与运行数值(hanxi 实证) ─────────────────────────────

/// hanxi 的 tag 硬闸正则(hanxi `version/remote.go:49` `plainSemverTag`,原注
/// 「允许前导零(2.00.7),只做结构过滤,防未来非规范 tag 污染列表」;出局点
/// `:182` `if r.Draft || !plainSemverTag.MatchString(...)`——**不查 prerelease 旗**
/// 的账登记在 `spec.rs` tag_glob 注)。
pub const TAG_PATTERN: &str = r"^v\d+\.\d+\.\d+$";
/// 摘要闸(hanxi `version/remote.go:186-190`:便携资产无 digest → 整行不入列,
/// 原注「完整性校验第一层不能缺位」;拒装面同口径 `manager.go:199-201`
/// 「上游未提供官方 SHA-256 摘要,拒绝无校验安装」)。
pub const HANXI_DIGEST_GATE: &str = "无官方摘要不入列表/拒绝无校验安装";
/// 冷启动就绪上限(hanxi `service.go:30` `readyTimeout = 30 * time.Second`,原注
/// 「单实例互斥体出现;Qt 首帧 + 网络栈预热」;超时话术 `:434` 点名
/// 「请确认系统为 Windows 10 1809 及以上」)。
pub const READY_TIMEOUT_MS: u64 = 30_000;
/// 外部实例感知轮询间隔(hanxi `service.go:31` `watchInterval = 5 * time.Second`,
/// 启动点 `service.go:88-107` activate 的 ticker 循环调 `engine.RefreshExternal()`)。
pub const EXTERNAL_WATCH_INTERVAL_S: u64 = 5;
/// Quit 第一相宽限(hanxi `instance/instance.go:40-43` `closeGracePeriod = 3s`,
/// 原注「WM_CLOSE 投递后观察进程是否即刻退出的宽限」;档位谱里 bili23=3000 的
/// 出处即此行——`bg-artifact/src/spec.rs:296-306` 点名 `bili23:42`)。
pub const CLOSE_GRACE_MS: u64 = 3_000;
/// Quit 第二相观察期(hanxi `instance/instance.go:45-51` `cleanupGracePeriod = 25s`,
/// 原注「上游 closeEvent 退出前等下载线程收敛、任务队列落盘……给足上限,避免把
/// 『正在优雅退出』误判为『驻留托盘』进而怂恿用户强杀」)。
/// **引擎面装不下这一相**:`ProcessRule` 只有一枚 grace,第二相属「无强杀兜底的
/// 停」编排,登记在 `spec.rs` 头注缺口 2(通用停机链 grace 耗尽会强杀,与 hanxi
/// 「Quit 绝不强杀」的裁决相反)。
pub const CLEANUP_GRACE_MS: u64 = 25_000;
/// 实例状态词表(hanxi `instance/instance.go:14-22`:stopped/starting/running/
/// failed/external 五态;前端覆写位 `bili23.ts:193-197`「running ∧ !windowVisible
/// ⇒ 运行中 · 已收入托盘」是**状态+窗可见性的合取投影**,不是第六态)。
pub const STATES: &[&str] = &["stopped", "starting", "running", "failed", "external"];
/// Quit 三态结果(hanxi `instance/instance.go:25-36` `QuitResult`:
/// exited/hidden/windowUp;service 层回执 `service.go:460-478` 逐态话术)。
pub const QUIT_RESULTS: &[&str] = &["exited", "hidden", "windowUp"];
/// 唤窗动作词表(hanxi `models.go:9-13` `ControlOutcome.Action`:
/// started(冷启动)/opened(自有实例唤窗)/external-opened(外部实例唤窗))。
pub const CONTROL_ACTIONS: &[&str] = &["started", "opened", "external-opened"];
/// 状态事件载荷字段(hanxi `models.go:29-42` `Status` 十字段,平铺进 Wails 绑定;
/// **逐字段核对无凭据位**——判据 `credentials_never_in_payload_logs_or_receipts`
/// 拿这张表扫「日志/事件」面)。
pub const STATUS_FIELDS: &[&str] = &[
    "version",
    "state",
    "pid",
    "exitCode",
    "error",
    "external",
    "startedAt",
    "stoppedAt",
    "windowVisible",
    "uptimeSeconds",
];
/// QuitOutcome 回执字段(hanxi `models.go:16-27`:stopped/external/hidden/asked/
/// message 五枚,同样无凭据位)。
pub const QUIT_OUTCOME_FIELDS: &[&str] = &["stopped", "external", "hidden", "asked", "message"];

// ───────────────────────────── 单实例/信使/窗口面 ─────────────────────────────

/// 上游单实例互斥体(hanxi `instance/probe_windows.go:11-17` `mutexName`,原注
/// 「实证自 src/main.py 的 APP_MUTEX_NAME,与 Inno Setup 向导 AppMutex 同 GUID」;
/// 探测只申请 SYNCHRONIZE 最小权限 `:21-31`)。
pub const MUTEX_NAME: &str = "B096F0C1-D105-4EF9-86E1-5E87DA884EA4";
/// 上游唤窗信使通道(hanxi `instance/prober.go:14-17` 包注「主实例监听 QLocalServer
/// `bili23_downloader_single_instance`,二次无参拉起 exe 写 activate 唤醒主窗口后
/// 自行退出」;引擎等价档 = `Messenger::SecondInstance`,装配根今天零消费点,
/// `crates/bg-process/src/guard.rs:838` 只认 WinCommand 档 ⇒ 唤窗钮 served=Unwired)。
pub const MESSENGER_NAME: &str = "bili23_downloader_single_instance";
/// 窗口类名/标题:**都没有**(hanxi `instance/probe_windows.go:15-17` 原注
/// 「窗口无固定类名(Qt 动态注册),故存活判定以互斥体为准,窗口探测走
/// EnumWindows + PID 归属过滤」)⇒ `ProcessRule.window_class/window_title_like`
/// 留 None,填了就是给引擎一条不存在的寻窗路。
pub const WINDOW_CLASS: Option<&str> = None;

// ───────────────────────────── 凭据面(单独成条;机主裁决落点) ─────────────────────────────

/// **上游把登录凭据存哪、怎么存**(一手:upstream `src/util/common/config.py`,
/// main@2026-12-07 经镜像通道实读):
/// - `SESSDATA`/`bili_jct`/`DedeUserID`/`DedeUserID__ckMd5` 都是 **SecretConfigItem**
///   (`:475-481`),落盘受保护:**Windows DPAPI 加密,Linux/macOS 进系统密钥库**
///   (`:311-314` 类 docstring + `util/common/secret/dpapi.py` 等三件);
/// - 上游自述理由(`:475-477` 原文)「SESSDATA 足以完整登录账号,bili_jct 可以代替
///   用户发起操作,明文躺在配置文件里,用户把 config.json 附进 issue 或同步进网盘
///   就等于交出了账号」;
/// - **明文在场的只有非账号字段**:img_key/sub_key/uuid/b_lsid/b_nut(`:470-484`)
///   与代理账密 proxy_uname/proxy_password(`:455-456` 普通 ConfigItem);
/// - MCP 令牌 `mcp_token` 同为 SecretConfigItem(`:465-466`),MCP 服务器
///   **默认关闭**、端口 23330(`:459-463`);hanxi `module.go:10-11` 同口径
///   「上游另有可选 MCP 服务器(默认关闭),作为未来增值路线记录在案,本期不接」。
pub const UPSTREAM_SECRET_FIELDS: &[&str] = &[
    "SESSDATA",
    "bili_jct",
    "DedeUserID",
    "DedeUserID__ckMd5",
    "mcp_token",
];
/// 凭据落盘位置:`%APPDATA%\Bili23 Downloader\`(QConfig 在
/// `%APPDATA%\Bili23 Downloader\config.json`,密文段经 DPAPI;hanxi
/// `service.go:33-35` `dataDirName` 实证「QStandardPaths.AppDataLocation + 硬编码
/// 子目录」+ `store.go:15-16`「Bili23 自身配置恒在 %APPDATA%\Bili23 Downloader\,
/// 由上游管理,Hanxi 不碰」)。
pub const CREDENTIAL_HOME: &str = "%APPDATA%\\Bili23 Downloader";
/// **百工/hanxi 是否代存凭据:否**(逐条实证):
/// - hanxi 侧持久化文件 `bili23.json` **只有两个键**:`activeVersion` + `followOnExit`
///   (`store.go:11-24` 结构体与注释原文);
/// - `internal/modules/bili23/` 全目录 grep `cookie|token|凭据`(大小写不敏感)
///   只命中 `module.go:9` 包注的「扫码登录」一词——**零个凭据读写点、零个凭据 RPC**;
/// - 登录(Cookie)由机主在 Bili23 自有窗口内扫码完成(hanxi `module.go:8-10`
///   「解析与下载操作全部在 Bili23 自有窗口内完成」+ 前端 hint
///   `bili23.ts:211`「登录态、任务库与配置存于用户目录」)。
pub const BAIGONG_STORES_CREDENTIALS: bool = false;
/// 百工侧存储键白名单(托管偏好账单源:`store.go:22-24`;判据用它扫「回执/存储」面,
/// 表外任何键出现即红)。
pub const BAIGONG_PREF_KEYS: &[&str] = &["activeVersion", "followOnExit"];
/// **机主裁决(账本 DECISIONS D52 批 G)**:「密码/token 允许明文存」
/// ——这是**存储面**许可,**不是回显许可**:凭据原文一律不许出现在
/// ① 启动载荷(args/env)、② 日志与事件载荷、③ 动作回执与界面话术 三处
/// (三处分别扫的判据在 `tests/bili23_spec.rs::credentials_never_in_payload_logs_or_receipts`)。
/// 上游实际比该底线更严(DPAPI),百工侧连读都不读。
pub const CREDENTIAL_DISCIPLINE: &str =
    "允许明文存 ≠ 允许回显:载荷、日志、回执三处都不许出现凭据原文";

// ───────────────────────────── 可用性与失败话术(机主口径) ─────────────────────────────

/// **机主口径原话**:「不承诺永远能下」——落进声明面(唤窗钮话术)与判据
/// (每处出现必须带「不承诺」前缀,判据在 tests)。支撑事实三条,逐字带出处:
/// - hanxi `module.go:8-10`:「解析与下载操作全部在 Bili23 自有窗口内完成——其 GUI
///   已高度完整(扫码登录/批量解析/命名规则引擎/弹幕字幕),内嵌重做性价比极低」;
/// - hanxi `service.go:37-38`:「本服务只做三件事:装对版本、起停受控、状态如实」;
/// - hanxi `frontend/src/adapters/bili23.ts:206-211`:running/stopped 档横幅与提示
///   同口径(「解析与下载任务在其窗口内操作」「登录态、任务库与配置存于用户目录」)。
pub const AVAILABILITY_DISCLAIMER: &str = "不承诺永远能下";
/// 禁词表(声明面/话术里一个都不许出现;判据逐串扫描):
/// 对 B 站**下载能力**的承诺式表述。`永远能下` 只许以「不承诺永远能下」的
/// 否定形出现(判据里做前缀核对)。
pub const FORBIDDEN_AVAILABILITY_CLAIMS: &[&str] = &[
    "保证可用",
    "保证永远能下",
    "保证能下载",
    "必定下载成功",
    "稳定下载",
];
/// 托管资产事务的 journal 步骤词汇(hanxi `service.go:135-141`
/// `bili23InstallSteps = ["download","unpack","place"]`,原注「下载+摘要双核由内核
/// artifact.Fetch 原子折进 download 步(无独立失败边界,journal 不造幻影步骤)」;
/// 解包后顶层目录收割「折进 unpack 步」`:144-146`)。
pub const INSTALL_STEPS: &[&str] = &["download", "unpack", "place"];
/// 下载失败话术骨架(hanxi `service.go:251` notify.Error「版本下载失败 / Bili23
/// Downloader <ver> 下载失败: <err>」;`version/manager.go:194`「远程列表不存在
/// 版本 <v>」、`:200`「上游未提供官方 SHA-256 摘要,拒绝无校验安装」——
/// 拒语点名对象与原因,不静默)。
pub const DOWNLOAD_FAIL_PHRASES: &[&str] =
    &["版本下载失败", "远程列表不存在版本", "拒绝无校验安装"];

// ───────────────────────────── 启停编排与数据账 ─────────────────────────────

/// 启动形制(hanxi `instance/instance.go:133-136`:`exec.Command(opts.Exe)` **无参
/// 无 env 增量**,工作目录锁定 exe 所在目录;原注「Bili23 是 GUI 子系统程序(pythonw
/// 改壳),无需隐藏控制台窗口」⇒ `spawn_flags` 空集——与 piik/frpc 的 CREATE_NO_WINDOW
/// 两家相反,那两家是 CLI 改壳防闪黑框,本家是 GUI 子系统)。
pub const LAUNCH_ARGS: &[&str] = &[];
pub const LAUNCH_ENV: &[(&str, &str)] = &[];
/// JobObject 语义(hanxi `instance/prober.go:5-9` 包注:「绑定 JOB_OBJECT_LIMIT_
/// KILL_ON_JOB_CLOSE,无论以何种方式退出都连带终止 Bili23 及其 **FFmpeg 转码子进程树**」;
/// Detached 开关 `instance/instance.go:165-172` `SetAllowKillOnClose(false)`,
/// 触发源 = followOnExit 取反 `service.go:527-533` shutdown +
/// `store.go:17-18` 默认 false=**独立运行,不随宿主退出**)。
pub const JOB_KILL_ON_CLOSE: bool = true;
pub const FOLLOW_ON_EXIT_DEFAULT: bool = false;
/// **没有空闲自动退出**(hanxi `service.go:41-43` 包注原文「与 ccswitch service 的
/// 显著差异:没有空闲自动退出——下载器无法从外部感知任务活跃度(无 CLI 状态通道),
/// 静默退出打断在途下载的代价远大于省内存的收益」;`instance/prober.go:22-23` 同文)
/// ⇒ `idle_policy = Never` 的判据出处。
pub const NO_IDLE_QUIT: bool = true;
/// 强杀的唯一入口 = 用户显式「强制结束」(hanxi `service.go:481-499` ForceStop:
/// 「跳过优雅收尾,在途下载中断——上游断点续传 + SQLite WAL 保证下次启动可恢复」;
/// 确认框话术 `frontend/src/adapters/bili23.ts:81-86`)。
pub const FORCE_STOP_RECOVERY: &str = "断点续传 + SQLite WAL";
/// 数据目录(上游自管):`%APPDATA%\Bili23 Downloader\`(hanxi `service.go:33-35`
/// `dataDirName = "Bili23 Downloader"` + `:358-372` OpenConfigDir:「配置/任务库/
/// 日志所在……只读导航,不改写」;未运行过时如实报错 `:369`「数据目录尚未创建
/// (程序还未运行过)」)。
pub const DATA_DIR_NAME: &str = "Bili23 Downloader";
/// 跨版本共享账(hanxi `version/models.go:28`「用户配置恒在 %APPDATA%\Bili23
/// Downloader\,与安装位置无关」+ 前端卸载确认 `bili23.ts:126-128`「你的下载任务与
/// 配置存于 %APPDATA%\Bili23 Downloader,不受影响,后续版本继续共用」)
/// ⇒ `data_dir_shared_with_upstream: true`(托管实例与机主自跑副本读**同一份**)。
pub const DATA_SHARED_ACROSS_VERSIONS: bool = true;
/// 导入形制(hanxi `service.go:317-331` ImportLocal:Inno 安装版目录/手动解压便携目录
/// 均可、整目录复制、**运行中拒导入**(Windows 下运行中的 exe 被独占)三锚点自检
/// 同闸 `version/manager.go:439-446`;兜底令牌 `imported-<hash>` 归一化恒等透传
/// `service.go:628-633` normalizeVersion 原注)。
pub const IMPORT_REFUSED_WHEN_RUNNING: bool = true;
/// 卸载边界(hanxi `service.go:271-281` RemoveVersion:「正在运行的版本拒绝卸载」;
/// 删除只及版本隔离目录,%APPDATA% 数据不动——`version/models.go:28` 同账)。
pub const REMOVE_REFUSES_RUNNING: bool = true;
/// 桌面快捷方式名(hanxi `service.go:594-606` `CreateDesktopShortcut("Bili23
/// Downloader", exe, dir)`,同名覆盖)。
pub const SHORTCUT_NAME: &str = "Bili23 Downloader";
/// 版本目录名形制(hanxi `version/manager.go:492` `dirPrefix + version`,目录名
/// 带 v:`v2.15.0`;`service.go:565-567` versionCompare 原注「上游存在 2.00.7
/// 前导零段,字典序对 2.15.0/2.9.0 有误,必须数值分段」——百工引擎 versioncmp
/// 同判据,见 `bg-artifact/src/fetch.rs` 消费链)。
pub const VERSION_DIR_FORM: &str = "bili23_v<tag>";
/// hanxi 更新雷达**在册**(module.go:97-103 实现 extapi.UpdateChecker,转发
/// `version.Manager.CheckUpdate`)⇒ 百工侧 `radar_opt_out = false`,与 piik
/// 「刻意不挂」相反;`version/remote.go` 列表含 `IsPre` 标记(models.go:15),
/// 预发布判定不进百工引擎今天判据(flag-only)——实测两条 rc 同时被形状闸出局,
/// 零行为差。
pub const HANXI_UPDATE_CHECKER: bool = true;
