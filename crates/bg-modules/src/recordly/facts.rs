//! recordly 方言判据与**实测事实**的单源(数值与词表一律住这里,`spec.rs`/`mod.rs` 只引用)。
//!
//! # 取证口径(2026-12-07 现场重取,不引用任何旧读数)
//! - 一手代码:`../hanxi/internal/modules/recordly/` 全目录逐文件读完
//!   (`module.go`/`service.go`/`store.go`/`models.go` + `version/` 7 件 + `instance/` 5 件),
//!   目录册条目 `../hanxi/internal/app/catalog.go:463-475`;
//! - 远程形制:`api.github.com/repos/webadderallorg/Recordly/releases?per_page=60`
//!   → HTTP 200、**51 条 release**(page 尾条 v1.0.1),**没有下载任何包文件**;
//!   逐条核对了资产矩阵、digest 覆盖、prerelease 旗与缺失 exe 的两条残发布;
//!   空壳 tag 复核:`/releases/tags/v1.3.4` → **HTTP 404**(hanxi remote.go:205-207
//!   点名的"有 tag 无 release"发布事故,实测复现);
//! - 上游真身:hanxi `version/remote.go:24-25` 直接读出的仓库身份
//!   `webadderallorg/Recordly`(Electron 应用,electron-builder NSIS 交付)。
//!
//! # 本家与托管家族最不同的三处形态(先记形制,再谈档位)
//! 1. **上游 Windows 只发在线安装器,托管"免安装"靠 `/S /D=` 静默装**
//!    (hanxi `module.go:8-9` 决策原文、`nsis_windows.go:33/:52` argv 定形);
//!    oneClick 语义 ⇒ **单版本覆盖式目录**(manager.go:30-33),百工 `artifact.Tree`
//!    的 `<entry>_<version>` 版本树模型表达不了它(hanxi 刻意不入树,同文件 :33-38);
//! 2. **裸名恒定资产**:`Recordly-windows-x64.exe` 实测 49/49 版一字不差、
//!    **名字里没有版本段** ⇒ `AssetRule::pick` 的"版本必须在名里"硬门恒落空,
//!    远程下载链今天走不通(拦路石,`spec.rs` 头注与判据 `bare_asset_name_defeats_pick`);
//! 3. **双通道不是双仓库**:stable/beta 同仓同一枚恒定资产名,分流只在
//!    **tag 后缀 + prerelease 旗**两层(remote.go:55-57、:138、:229;
//!    `Source::Channels` 的形制说在引擎注释里,但 fetch 层明写未接线,
//!    `crates/bg-artifact/src/fetch.rs:298-305`,在册先例 openidea 也是单源 + 列表全量)。

use bg_artifact::fetch::Asset;

// ─────────────────────────────────────────────────────────────────────────
// 上游身份与资产形制(hanxi 常量 + 2026-12-07 API 实测)
// ─────────────────────────────────────────────────────────────────────────

/// 上游仓库 owner(hanxi `version/remote.go:24` `repoOwner = "webadderallorg"`)。
pub const REPO_OWNER: &str = "webadderallorg";
/// 上游仓库名(hanxi `version/remote.go:25` `repoName = "Recordly"`)。
pub const REPO_NAME: &str = "Recordly";
/// 上游仓库页(hanxi `version/remote.go:44` `RepoURL()` 拼出的同一个值;
/// 2026-12-07 releases API 200 实证仓库在场)。
pub const REPO_URL: &str = "https://github.com/webadderallorg/Recordly";
/// hanxi 侧列表 API 的取数串(hanxi `version/remote.go:26`,per_page=60;
/// 百工引擎统一 per_page=100 = `bg-artifact/src/fetch.rs:332`,单页即全量)。
pub const API_RELEASES_PATH: &str =
    "https://api.github.com/repos/webadderallorg/Recordly/releases?per_page=60";
/// 远程列表内存缓存时长(hanxi `version/remote.go:29-30` `cacheTTL = 10 * time.Minute`;
/// 百工引擎同值 `bg-artifact/src/fetch.rs:66`,两侧同判据:防匿名 60 次/小时限流)。
pub const CACHE_TTL_SECS: u64 = 600;
/// GitHub API digest 字段前缀(hanxi `version/remote.go:32` `digestPrefix = "sha256:"`,
/// 解析剥前缀 :221;百工侧同判据在 `releaseinfo::digest_grade`)。
pub const DIGEST_PREFIX: &str = "sha256:";
/// **hanxi 原常量**(小写首字母,`version/remote.go:36`,原注「electron-builder
/// artifactName 固定为 ${productName}-windows-${arch}.${ext},实测 46 个 release
/// 全量一致」)。hanxi 的匹配是 `strings.EqualFold`(remote.go:131),大小写不参与判据;
/// 百工 `glob_match` 同为大小写不敏感(`bg-artifact/src/spec.rs:270-273`)。
pub const INSTALLER_ASSET_HANXI: &str = "recordly-windows-x64.exe";
/// **上游实测原名**(2026-12-07:49 枚同名资产逐字节一致,首字母大写 R;
/// hanxi 常量的差异只在大小写,EqualFold/glob 下恒同命中)。
/// 名字里**没有版本段** ⇒ 裸名拦路石的本体,见本文件头注第 2 条。
pub const INSTALLER_ASSET_MEASURED: &str = "Recordly-windows-x64.exe";
/// 官方随包校验清单(hanxi `version/remote.go:40` `sumsAssetName`;缺失不阻断,
/// 只作第二只眼交叉比对:`version/downloader.go:61-68`)。
pub const SUMS_ASSET: &str = "SHA256SUMS.txt";
/// 上游下载 URL 的形制(hanxi `version/downloader.go:13-21` `assetMirrors`:
/// `https://github.com/webadderallorg/Recordly/releases/download/<tag>/<资产名>` +
/// ghfast/gh-proxy/mirror.ghproxy 三镜像回退;API 面另有四个 api 前缀,remote.go:47-52)。
pub const DOWNLOAD_PATH_TEMPLATE: &str =
    "https://github.com/webadderallorg/Recordly/releases/download/{tag}/{asset}";

// ─────────────────────────────────────────────────────────────────────────
// 双通道与列表闸(hanxi 词表,逐字出处)
// ─────────────────────────────────────────────────────────────────────────

/// 更新通道常量(hanxi `service.go:30/:31` `ChannelStable = "stable"`、
/// `ChannelBeta = "beta"`;store 持久化 `store.go:21` 注「"stable"(默认)」)。
pub const CHANNEL_STABLE: &str = "stable";
/// 见 [`CHANNEL_STABLE`](hanxi `service.go:31`;beta 通道上游自注「需手动安装,
/// 可能不稳定」且缺 stable 自动更新元数据,`service.go:28-29` 原注,默认不开)。
pub const CHANNEL_BETA: &str = "beta";
/// 通道持久化键(hanxi `store.go:26` json `releaseChannel`;文件
/// `<stateDir>/recordly.json`,`:12/:32`)。
pub const STORE_CHANNEL_KEY: &str = "releaseChannel";
/// hanxi 接受的 tag 形制正则(hanxi `version/remote.go:58` `semverTag`,
/// `vX.Y.Z` 与 `vX.Y.Z-pre.N` 两类都收;原注 :55-57「beta 通道(v1.3.5-beta.2)是
/// 真实可用的发布资产……通道过滤在 IsPre 标记层面完成,而非在 tag 格式层面一刀切」)。
/// 非规范 tag(nightly 等)拒收。百工侧**不复刻 regex**(无依赖),用 [`tag_is_hosted_shape`]。
pub const SEMVER_TAG_PATTERN: &str = r"^v\d+\.\d+\.\d+(?:-[0-9A-Za-z][0-9A-Za-z.\-]*)?$";
/// 预发布判定的**双依据**取或(hanxi `version/remote.go:229`
/// `r.Prerelease || strings.Contains(r.TagName, "-")`,原注:上游 beta 手工发布时
/// 偶有 prerelease=false 但 tag 带 -beta.N 的场)。引擎 `fetch::list_verdict`
/// 只看 GitHub flag(`bg-artifact/src/fetch.rs:188-190` 判据注;`Spec::tag_glob`
/// 字段注点名「recordly 的双依据在 hanxi 是**通道层**判据,通道层今天未接线」)
/// —— 这一处差异登记在 `spec.rs` 的 tag_glob 注。
pub const IS_PRE_DOUBLE_BASIS: &str = "flag ∨ tag 含 '-'";
/// hanxi 列表闸的出局项(hanxi `version/remote.go:202-236` `parseReleasesBody`):
/// draft(:211 防御性,与非语义 tag 同判)、无 win-x64 安装器资产(:214-217,
/// :216 原注点名「如 v1.2.0:exe 资产缺失只剩 blockmap 的残缺发布,跳过」)、
/// 官方 sha256 缺失(:221-224「不入列表:完整性校验第一层不能缺位」)。
pub const HANXI_LIST_GATES: &[&str] = &[
    "draft",
    "非 semver tag",
    "无 windows-x64 exe 资产",
    "无官方 sha256",
];
/// 数据源铁律(hanxi `version/remote.go:199-201` 原文:「必须以 /releases 为准,
/// 绝不拿 /tags 匹配——实测上游存在'有 git tag 但 release 从未发布'(v1.3.4 空壳 tag,
/// API 404)的发布事故」;2026-12-07 实测复现该 404)。
pub const RELEASES_NOT_TAGS: bool = true;

// ─────────────────────────────────────────────────────────────────────────
// NSIS 静默安装与安装后清理(逐字 argv,不用"常见写法"补)
// ─────────────────────────────────────────────────────────────────────────

/// 百工引擎的静默参数**形状单源**(bg-win32 `SILENT_FLAG = "/S"` nsis.rs:31 +
/// `DIR_PREFIX = "/D="` nsis.rs:33 的拼接形;装配根闸 `bg-app/src/bootstrap.rs`
/// install_nsis 头段:声明与「"/S" + 空格 + "/D="」不符即拒装)。
pub const SILENT_ARGS_SHAPE: &str = "/S /D=";
/// hanxi 实际拼出的原始命令行(hanxi `version/nsis_windows.go:52` 逐字:
/// `` `"` + installer + `" /S /D=` + targetDir ``)——安装器路径**带引号**、
/// `/D=<目录>` **不带引号且恒为末位**(两条反直觉硬约束的原注 :35-37:
/// Go 默认 argv 拼接的引号会被 NSIS 算进目录名;`/D=` 不在末位即失效)。
pub const HANXI_RAW_CMDLINE_FORM: &str = "\"<installer>\" /S /D=<targetDir>";
/// NSIS 执行超时(hanxi `nsis_windows.go:43` `context.WithTimeout(..., 15*time.Minute)`,
/// 超时话术 :57-59「安装器可能卡在隐藏对话框,已强制终止」)。
pub const NSIS_INSTALL_TIMEOUT_S: u64 = 15 * 60;
/// 下载总预算(hanxi `version/manager.go:28` `fetchBudget = 20 * time.Minute`,
/// 原注「214MB NSIS 安装体」;2026-12-07 实测现行安装体 232,401,070 字节 ≈ 221.6 MiB,
/// v2.0.0-beta.3 行,预算口径仍取 hanxi 那一份)。
pub const FETCH_BUDGET_SECS: u64 = 20 * 60;
/// 外部安装卫兵比对的 DisplayName(hanxi `nsis_windows.go:114`
/// `strings.EqualFold(strings.TrimSpace(display), "Recordly")`;键位
/// `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall` :97-99;
/// 命中条件三条:名字匹配 ∧ InstallLocation 真实存在 ∧ 不在托管目录内 :114-130;
/// 读失败按"无外部安装"放行 :93 原注「卫兵只拦确定证据」)。
pub const GUARD_DISPLAY_NAME: &str = "Recordly";
/// oneClick 连带卸载的事实骨架(hanxi `nsis_windows.go:39-42` 原注:安装器启动时按
/// HKCU 卸载注册表指向的 InstallLocation **静默卸载旧实例**;若指向用户自装副本,
/// 程序目录会被连带删除(%APPDATA%\Recordly 不受影响)⇒ 卫兵是红线级前置)。
pub const ONECLICK_UNINSTALLS_PREVIOUS: bool = true;
/// 装后清理的快捷方式目标(hanxi `nsis_windows.go:139-158` `cleanupShortcuts`,
/// best-effort、全部静默跳过失败):
/// `<桌面>/Recordly.lnk`(注入目录 + home/Desktop + PUBLIC/Desktop 三候选)与
/// `<APPDATA>\Microsoft\Windows\Start Menu\Programs\Recordly`(整目录)+ 同名平铺 lnk)。
/// 理由 :135-137:「静默安装会顺手创建桌面/开始菜单快捷方式(指向托管目录、可绕过
/// Hanxi 启停)。托管模式装完后删掉」。
pub const STRIP_SHORTCUT_TARGETS: &[&str] = &[
    "<桌面>\\Recordly.lnk",
    "<开始菜单>\\Programs\\Recordly(整目录)",
    "<开始菜单>\\Programs\\Recordly.lnk",
];
/// NSIS 异常退出码的分族语义(hanxi `nsis_windows.go:62-88` `decodeInstallerExit`:
/// 0=成功;1223=UAC 取消;5=拒绝访问;0xC0000005=安装器崩溃(未签名 + 杀软注入,
/// **不是**文件占用——包完整性已由 sha256 四层校验背书);≥0xC0000000=NTSTATUS 族;
/// 其余=目标文件被运行中实例锁住的兜底话术)。
pub const EXIT_CODE_FAMILIES: &[(&str, &str)] = &[
    ("1223", "ERROR_CANCELLED:提权请求被取消"),
    ("5", "ERROR_ACCESS_DENIED:权限/安全策略拦截"),
    (
        "0xC0000005",
        "访问违例:安装器进程崩溃(未签名+杀软注入典型诱因)",
    ),
    (">=0xC0000000", "NTSTATUS 异常族:崩溃而非安装逻辑失败"),
    ("其他非零", "兜底:运行中实例锁住目标文件"),
];
/// 取消边界(hanxi `version/manager.go:178-180` 原注 + `:273` 起进程前的
/// `ctx.Err()` 末审:「下载流即时中止、NSIS 静默安装启动前最后审一次取消;
/// 安装程序一旦拉起即走完(半途放弃比跑完更危险——NSIS 覆盖式装机不可回滚)」;
/// 入口另有 `:185` 的 ctx 早退)。
/// 百工引擎同语义:装配根 install_nsis 在 exec.nsis_install 前 `cancel.check()?`,
/// 起进程后 `AfterExec::CommitAnyway`(`crates/bg-app/src/bootstrap.rs` Nsis 臂)。
pub const CANCEL_BOUNDARY: &str = "安装器拉起前可即时取消;拉起之后走完(覆盖式装机不可回滚)";

// ─────────────────────────────────────────────────────────────────────────
// 版本引擎、布局与账本
// ─────────────────────────────────────────────────────────────────────────

/// 主程序名(hanxi `version/manager.go:23` `exeName = "Recordly.exe"`;
/// `instance/probe_windows.go:19` `exeImageName` 同值,原注「electron-builder
/// executableName 固定」)。
pub const EXE_NAME: &str = "Recordly.exe";
/// Electron 主包相对路径(hanxi `version/manager.go:24` `asarRelPath`,布局自检
/// 双锚之一:exe 非空 + app.asar 在场 :309-317;ListInstalled 同闸 :97-104)。
pub const ASAR_REL_PATH: &str = "resources/app.asar";
/// 固定托管目录名(hanxi `version/manager.go:25` `installDirName = "recordly"`,
/// `<versions>/recordly` 单目录 :78;「多版本共存形同虚设」的 oneClick 论证 :30-33)。
pub const INSTALL_DIR_NAME: &str = "recordly";
/// 模块自持账本(hanxi `version/manager.go:302` 写入;键集 :294-301:
/// `installedAt/tag/source/installerSize/installerSHA256/verifiedHash`;
/// 导入账本另一形 :431-435:`installedAt/isImport/source`)。
/// `tag` 是已装版本的**唯一权威来源**——Windows PE FileVersion 承载不了 `-beta.N`
/// 后缀,electron-builder 会抹平(:134-137 原注);解析优先级
/// hanxi-meta tag → PE FileVersion → `vunknown-YYYYMMDD` 时间戳兜底(:137-151、:426)。
pub const META_FILE: &str = "hanxi-meta.json";
/// 已装版本兜底令牌前缀(hanxi `manager.go:149/:426` `vunknown-` + 日期;
/// 与其余各家的 `imported-<sha256 前 12 hex>` 兜底形制**不同**,登记为形制差异)。
pub const UNKNOWN_VERSION_PREFIX: &str = "vunknown-";
/// 版本号归一(hanxi `service.go:627-633` `normalizeVersion`:TrimSpace → 剥既有
/// v/V 前缀 → 统一补 `v`;裸号/大小写/带空白同落一个规范形)。
pub const NORMALIZE_FORM: &str = "trim → 剥 v/V → 补 v";
/// 事务步骤词汇(hanxi `service.go:230` `recordlyInstallSteps = ["download","verify","install"]`,
/// 原注:「与 zip 族的 unpack/place 差异系上游'覆盖式单目录'约束,不硬凑模板词汇」);
/// 进度事件词汇(hanxi `version/models.go:52` `Stage` 注:`resolve/downloading/verify/
/// install/done/error`,DownloadContext 实际 emit :239-286 五词,`resolve` 在 models 注释
/// 词表里有而链上无 emit 点——如实记录,百工投影取 emit 实集)。
pub const JOURNAL_STEPS: &[&str] = &["download", "verify", "install"];
/// 进度事件阶段词表(见 [`JOURNAL_STEPS`] 注;百工方言投影与事件载荷用这一份)。
pub const PROGRESS_STAGES: &[&str] = &["downloading", "verify", "install", "done", "error"];
/// 完整性三层(hanxi `manager.go:152-165` 原注):① 内核 artifact.Fetch 以 GitHub
/// digest 为信任根做**流式+落盘双核**与 Content-Length/流式上限双核;② 官方
/// SHA256SUMS.txt 交叉比对(downloader.go:61-101,清单缺失/网络失败降级放行,
/// 两官方源矛盾即硬失败);③ 无官方摘要的 release 根本不入列表(remote.go:221-224)。
pub const INTEGRITY_LAYERS: &[&str] = &[
    "GitHub digest 双核",
    "SHA256SUMS 交叉比对",
    "无摘要不入列表",
];
/// 导入链判据(hanxi `manager.go:388-441`:整套 Electron 目录搬迁;数据恒在
/// `%APPDATA%\Recordly` 与 exe 位置无关(:391-394 原注);**不支持导入裸安装器**
/// (oneClick 连带卸载不可控,:391-393 原注);源实例必须已退出
/// (`service.go:390-392` 运行中拒导入);托管目录已有版本先拒 :406-409)。
pub const IMPORT_IS_DIR_MOVE: bool = true;
/// 卸载口径(hanxi `manager.go:321-347`:**刻意不调 Uninstall.exe**——GUID 键在多次
/// 静默安装后指向不可靠,跑卸载器有误伤用户自装副本的风险(:322-324 原注);
/// RemoveAll 只删自家托管目录;卸载表残留与失效快捷方式定性"无害陈旧数据" :324;
/// `%APPDATA%\Recordly` 配置与录像不动 :325;运行中二次核对版本 :331-337)。
pub const UNINSTALL_RUNS_NO_UNINSTALLER: bool = true;

// ─────────────────────────────────────────────────────────────────────────
// 运行面(启停、窗口、tray、空闲)
// ─────────────────────────────────────────────────────────────────────────

/// 冷启动就绪上限(hanxi `service.go:33` `readyTimeout = 30 * time.Second`,原注
/// 「Electron 主窗口出现;214MB 安装体首启偏慢,比 tauri 模块放宽」;消费点
/// `service.go:487` `WaitReady`;超时话术 :493 点名查杀软)。
pub const READY_TIMEOUT_S: u64 = 30;
/// 就绪信号 = **主窗口在场**(可见 + 标题非空、归属 Recordly.exe 的顶层窗),
/// 不是进程在场(hanxi `instance/probe_windows.go:30-55`:
/// `WaitForReady` 150ms 轮询、超时前末位复探;`IsMainWindowOpen` 走公共件
/// `HasFocusableTopWindowForPIDs`,无进程在场免枚举快路径 :52-54)。
pub const READY_POLL_MS: u64 = 150;
/// 外部实例感知轮询(hanxi `service.go:34` `watchInterval = 5 * time.Second`,
/// 起法 `service.go:105-140`:5s 轮询进程名校正 external/stopped;
/// 自有实例由 Job 句柄感知,不轮询 :107-108 原注)。
pub const WATCH_INTERVAL_S: u64 = 5;
/// 空闲自动退出阈值(hanxi `service.go:36` `idleQuitAfter = 5 * time.Minute`,
/// 巡检 tick `:37` 30s;判定纯函数 `shouldIdleQuit` :170-180:
/// **仅自有 running ∧ 非 external ∧ 无可见窗口 ∧ 空转 ≥ 阈值**,豁免条件原注 :155-159
/// 「可见窗口(录制 HUD 浮层在场同样命中——录制中绝不退出)」)。
pub const IDLE_QUIT_AFTER_S: u64 = 300;
/// 空闲巡检节奏(hanxi `service.go:37` `idleCheckTick = 30 * time.Second`)。
pub const IDLE_CHECK_TICK_S: u64 = 30;
/// 托管启动注入的上游官方开关(hanxi `service.go:41`
/// `disableAutoUpdateEnv = "RECORDLY_DISABLE_AUTO_UPDATES=1"`,updater.ts 源码实证,
/// 阻断 electron-updater 的 quitAndInstall 覆写托管目录;注入点
/// `service.go:483` OpenWindow 冷启动分支,落 `instance/instance.go:151` Env 通道)。
/// **信使进程刻意不注入**(它拿不到锁即退,不进主流程;`instance/messenger.go:21-22` 原注)。
pub const DISABLE_UPDATE_ENV_KEY: &str = "RECORDLY_DISABLE_AUTO_UPDATES";
pub const DISABLE_UPDATE_ENV_VALUE: &str = "1";
/// 上游 userData 目录名(hanxi `service.go:47` `dataDirName = "Recordly"`,原注
/// 「配置与录像恒在 %APPDATA%\Recordly」;`OpenConfigDir` 消费 :412-426——目录未创建时
/// 如实报「程序还未运行过」,不静默建目录)。
pub const DATA_DIR_NAME: &str = "Recordly";
/// Quit 优雅宽限(hanxi `instance/instance.go:31` `closeGracePeriod = 3 * time.Second`,
/// 原注「覆盖编辑器多窗口收起回 HUD 等非一步退出的场」;引擎 grace 档位谱 3000 档
/// 点名 recordly:31,`bg-artifact/src/spec.rs` ProcessRule.grace_ms 注)。
pub const CLOSE_GRACE_MS: u64 = 3_000;
/// 外部接管判定前的树级静默期(hanxi `instance/instance.go:39` `externalSettle =
/// 500 * time.Millisecond`,原注:自有主进程刚退时 Electron 同名 helper 残树需短暂
/// 时间随之消亡,立即探测会把"自己刚退"误判成"外部实例还在")。
pub const EXTERNAL_SETTLE_MS: u64 = 500;
/// 引擎状态词表(hanxi `instance/instance.go:18-24` 五态:
/// stopped/starting/running/failed/external;内核六态的 stopping **折并入 running**
/// ——`instance.go:282-288` mapState 原注「终止窗口对前端保持运行语义」)。
pub const STATE_VOCAB: &[&str] = &["stopped", "starting", "running", "failed", "external"];
/// OpenWindow 回执动作词表(hanxi `models.go:5` 注三态 `started/opened/external-opened`,
/// **代码实为四态**:`service.go:455-458` starting 分支另回 `Action:"starting"`
/// 「Recordly 正在启动中,请稍候」——注释与代码的口径差如实登记,百工投影取代码实集)。
pub const CONTROL_ACTIONS: &[&str] = &["started", "opened", "external-opened", "starting"];
/// tray 命令(hanxi `module.go:95-101`:`ID "launch"`、Label「启动 Recordly」,
/// 复用与页面启动按钮同一 service 入口 `OpenWindow`;目录册 EntryTray 已含,
/// catalog.go:470)。
pub const TRAY_COMMAND_ID: &str = "launch";
pub const TRAY_COMMAND_LABEL: &str = "启动 Recordly";
/// Nav 条目(hanxi `module.go:60`:ID `recordly-manager`、Title「Recordly 录屏」、
/// Route `/ext/recordly`、Icon `rt:recordly|i:video`、Order 78、Group Media;
/// 图标红线 :58 原注「rt: 运行期本机提取厂商图标(AGPL 品牌许可红线永不入仓)」)。
pub const NAV_TITLE: &str = "Recordly 录屏";
pub const NAV_ICON_TRACK: &str = "rt:recordly|i:video";
/// 信使协议(hanxi `instance/messenger.go:7-27` + `instance/instance.go:156-159`:
/// Electron `requestSingleInstanceLock`,第二实例拿不到锁即把 second-instance 事件
/// 转给主实例,主实例 `restoreWindowSafely`(show + moveTop + focus)唤窗,信使自退;
/// 信使**不 Wait、不进 Job、Start 后即 Release**(messenger.go:15-19 原注「请勿好心
/// 改成 Wait」),与百工 openidea 同款 `Messenger::SecondInstance`)。
pub const MESSENGER_SECOND_EXIT_CODE: &str = "拿不到锁 → app.quit() 即退";
/// 无托盘事实(hanxi `module.go:13-14` 包注「上游 Windows 版无托盘」;
/// `close_windows.go:36-38` 上游 main.ts 实证 shouldUseTray 仅 Linux,
/// 主窗口关闭 → window-all-closed → app.quit)⇒ 百工的窗口面没有托盘替身,
/// Quit 的优雅通道只有 WM_CLOSE。
pub const UPSTREAM_NO_TRAY_ON_WINDOWS: bool = true;
/// WM_CLOSE 投递纪律(hanxi `instance/close_windows.go:42-58`:只向**自有受管 PID**
/// 的可见+带标题顶层窗投递,Electron 类名是 Chromium 通用的 Chrome_WidgetWin_1,
/// **绝不能按类名 FindWindow**(误伤用户浏览器窗,原注点名事故 TROUBLESHOOTING #148);
/// 外部实例不代关——Quit 对 external 只给指引不越权 `service.go:509-511`)。
pub const WM_CLOSE_PID_ONLY: bool = true;

// ─────────────────────────────────────────────────────────────────────────
// 目录册身份与描述裁剪(catalog.go 逐字)
// ─────────────────────────────────────────────────────────────────────────

/// hanxi 目录册原句(`../hanxi/internal/app/catalog.go:465`,Description 逐字)。
pub const CATALOG_DESCRIPTION_RAW: &str =
    "托管开源录屏工具 Recordly：双通道版本管理、NSIS 静默安装、JobObject 启停与窗口唤起";
/// 按 `crates/bg-modules/src/registry.rs:29-32` 的唯一成文口径预裁:取到最先出现的
/// 「。」/「；」/「：」为止 ⇒ 原句第一个「：」后是子功能列举,**裁**;句内无括号,
/// 无尾部附注可丢。裁后:
pub const CATALOG_DESCRIPTION_TRIMMED: &str = "托管开源录屏工具 Recordly";
/// 目录册其余身份字段(catalog.go:463-471):Name「Recordly」、Category「media」、
/// Capabilities「hosted-versions / managed-process / tray-commands」、
/// Entrypoints 含 EntryTray(百工在册首家带托盘命令的托管媒体模块)。
pub const CATALOG_NAME: &str = "Recordly";
pub const CATALOG_CATEGORY: &str = "media";

// ─────────────────────────────────────────────────────────────────────────
// 2026-12-07 上游 API 冻结读数(判据吃这张表,不再碰网络)
// ─────────────────────────────────────────────────────────────────────────

/// releases API 全量条目数(实测 **51**,其中 prerelease **11**、stable **40**)。
pub const MEASURED_RELEASES_TOTAL: usize = 51;
pub const MEASURED_PRERELEASE_COUNT: usize = 11;
pub const MEASURED_STABLE_COUNT: usize = 40;
/// 稳定通道头(实测列表首个非预发布 = **v1.4.0**;hanxi
/// `check_update.go:26-35` 的取法:ListRemote(false) + 首个非 IsPre)。
pub const MEASURED_STABLE_HEAD: &str = "v1.4.0";
/// 全场最新(含 beta):**v2.0.0-beta.3**,published_at `2026-12-01T06:33:49Z`。
pub const MEASURED_LATEST_ANY: &str = "v2.0.0-beta.3";
/// 带 `Recordly-windows-x64.exe` 资产的 release 数(实测 **49/51**,同名 49 枚全部
/// 带 sha256 digest,0 枚缺失——hanxi remote.go:220 的「实测 46/46 覆盖」是 46 条
/// 快照时的读数,形制结论今日复核成立)。
pub const MEASURED_EXE_COVERAGE: usize = 49;
pub const MEASURED_EXE_WITH_DIGEST: usize = 49;
/// 缺 win-x64 exe 资产的两条残发布:v1.2.0(exe 缺失只剩 `.exe.blockmap`,
/// hanxi remote.go:213 原注点名的同款)、v1.0.0(零资产)。
pub const MEASURED_MISSING_EXE: &[&str] = &["v1.2.0", "v1.0.0"];
/// v1.3.4 = 有 git tag 但 release 从未发布的**空壳 tag**
/// (`/releases/tags/v1.3.4` 实测 HTTP 404;数据源铁律 RELEASES_NOT_TAGS 的反例实证)。
pub const MEASURED_SHELL_TAG: &str = "v1.3.4";
/// beta 通道的形制样本(hanxi remote.go:55 点名的那条;实测资产矩阵四枚:
/// exe + exe.blockmap + linux AppImage + SHA256SUMS.txt)。
pub const MEASURED_BETA_SAMPLE_ASSETS: &[&str] = &[
    "Recordly-windows-x64.exe",
    "Recordly-windows-x64.exe.blockmap",
    "Recordly-linux-x64.AppImage",
    "SHA256SUMS.txt",
];
/// **形制漂移实测**:v2.0.0-beta.1~3 三条 release 新增了 `Recordly-windows-x64.zip`
/// (Windows 便携 zip,278 MB 级)——hanxi `module.go:8` 包注「上游 Windows 仅提供
/// NSIS 在线安装器(无官方便携包)」在 2.0 beta 线**已被上游推翻**(1.x 线复核不成立,
/// 全表仅这三条带 windows zip)。百工侧恒名 exe 的 glob 天然选不中 zip,现状零影响;
/// "托管链要不要改吃便携 zip"属机主裁决(见交付汇报第 ⑥ 节)。
pub const MEASURED_WINDOWS_ZIP_TAGS: &[&str] = &["v2.0.0-beta.1", "v2.0.0-beta.2", "v2.0.0-beta.3"];
/// v2.0.0-beta.3 的**真实资产矩阵**(2026-12-07 API 逐条读取,18 枚,不增不减;
/// 判据拿它当选择核的靶)。exe 行 size/digest 为 API 原值。
pub const MEASURED_ASSET_MATRIX: &[&str] = &[
    "Recordly-arm64.dmg",
    "Recordly-arm64.dmg.blockmap",
    "Recordly-arm64.zip",
    "Recordly-arm64.zip.blockmap",
    "Recordly-linux-x64-ffmpeg-source.zip",
    "Recordly-linux-x64.AppImage",
    "Recordly-windows-x64-ffmpeg-source.zip",
    "Recordly-windows-x64.exe",
    "Recordly-windows-x64.exe.blockmap",
    "Recordly-windows-x64.zip",
    "Recordly-x64.dmg",
    "Recordly-x64.dmg.blockmap",
    "Recordly-x64.zip",
    "Recordly-x64.zip.blockmap",
    "SHA256SUMS.txt",
    "beta-linux.yml",
    "beta-mac.yml",
    "beta.yml",
];
/// 实测样本 digest(hanxi 剥前缀判据吃的同一份;`sha256:b3b97bbe70cdde76255d113b25cc701d37e0f3cf62396585a1339793def0690a`)。
pub const MEASURED_EXE_SHA256_V2BETA3: &str =
    "b3b97bbe70cdde76255d113b25cc701d37e0f3cf62396585a1339793def0690a";
/// 许可与分发红线 —— **两件事分开写**（2026-12-07 二次取证后改口径）：
/// · hanxi `module.go:5-7` 的集成决策原文确实写着「不移植 Recordly 代码(**AGPL-3.0 +
///   品牌/署名附加条款**:只做官方原版二进制的下载托管,绝不内嵌进分发包」，`module.go:58`
///   Nav 注「AGPL 品牌许可红线永不入仓」；
/// · 但**上游 LICENSE.md 实测里没有那半句附加条款**：
///   `raw.githubusercontent.com/webadderallorg/Recordly/main/LICENSE.md` = 34,020 B、
///   GitHub `license.spdx_id = AGPL-3.0`、逐字 GNU AGPL-3.0 原文、**全文 grep 不到一个
///   "Recordly"**（116/138 行的 "Additional permissions" 是 AGPL 正文自带的条款解释）。
/// ⇒ 结论不变（纯托管、不 fork、不内嵌、图标只走运行期本机提取），但**理由不能再算在上游头上**：
///   那是 hanxi 侧的口径。百工这条是**自我约束，比上游要求更严** —— 档案 #28 同族
///   （把旧仓的"模块描述"当"实现事实"）在这一格就差没踩上。
pub const LICENSE_NOTE: &str =
    "AGPL-3.0（上游 LICENSE.md 实测为逐字 AGPL-3.0 全文、无品牌/署名附加条款；「附加条款」一说出自 hanxi module.go:5-7 的集成决策注，未在上游文本中找到）。纯托管是百工自我约束、比上游要求更严：只下载运行上游官方原版二进制，不链接、不内嵌、不分发其代码；厂商图标永不入库";

/// tag 是否落在 hanxi 托管形状内(逐字翻译 hanxi `version/remote.go:58` 的 `semverTag`,
/// 零 regex 依赖:`v` + 三段数字 + 可选 `-prerelease` 段)。
/// 作用域要说清:它**两类通道都收**——beta 的分流靠 [`tag_is_pre`],不在这道闸里。
pub fn tag_is_hosted_shape(tag: &str) -> bool {
    let Some(rest) = tag.strip_prefix('v') else {
        return false;
    };
    let core = match rest.find('-') {
        Some(i) => {
            let pre = &rest[i + 1..];
            if pre.is_empty()
                || !(pre.as_bytes()[0].is_ascii_alphanumeric())
                || !pre
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
            {
                return false;
            }
            &rest[..i]
        }
        None => rest,
    };
    let segs: Vec<&str> = core.split('.').collect();
    segs.len() == 3
        && segs
            .iter()
            .all(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
}

/// hanxi 的预发布判定(双依据取或,hanxi `version/remote.go:229`:
/// GitHub prerelease 旗 **或** tag 含 `-`)。判据用它钉"flag=false 但 tag 带
/// -beta.N 的上游手工发布场"在 hanxi 侧仍会被正确划进 beta 通道。
pub fn tag_is_pre(tag: &str, flag: bool) -> bool {
    flag || tag.contains('-')
}

/// 资产行构造器(测试与投影共用;字段形照 `bg_artifact::fetch::Asset`)。
pub fn measured_asset(name: &str, sha: Option<&str>) -> Asset {
    Asset {
        name: name.into(),
        url: format!(
            "https://api.github.com/repos/{REPO_OWNER}/{REPO_NAME}/releases/assets/{name}"
        ),
        browser: Some(format!(
            "https://github.com/{REPO_OWNER}/{REPO_NAME}/releases/download/v2.0.0-beta.3/{name}"
        )),
        size: Some(232_401_070),
        digest: sha.map(|s| format!("{DIGEST_PREFIX}{s}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tag_shape_accepts_both_channels_and_rejects_noise() {
        // hanxi semverTag 两类都收(remote.go:53-58 原注)
        assert!(tag_is_hosted_shape("v1.4.0"));
        assert!(tag_is_hosted_shape("v1.3.5-beta.2"));
        assert!(tag_is_hosted_shape("v2.0.0-beta.3"));
        // 非规范形制一律拒(nightly 等,remote.go:57 原注)
        assert!(!tag_is_hosted_shape("1.4.0")); // 缺 v 前缀
        assert!(!tag_is_hosted_shape("v1.4")); // 两段
        assert!(!tag_is_hosted_shape("v1.4.0.1")); // 四段
        assert!(!tag_is_hosted_shape("nightly-20261201"));
        assert!(!tag_is_hosted_shape("v1.4.0-")); // 预发布段为空
        assert!(!tag_is_hosted_shape(""));
    }

    #[test]
    fn pre_detection_is_the_or_of_flag_and_dash() {
        // 上游 beta 手工发布偶有 prerelease=false 但 tag 带 -beta.N(remote.go:227-229)
        assert!(tag_is_pre("v1.3.5-beta.2", false));
        assert!(tag_is_pre("v2.0.0-beta.3", true));
        assert!(!tag_is_pre("v1.4.0", false));
        // 注意:引擎 list_verdict 只看 flag(fetch.rs:189-191 点名本家双依据属通道层)
    }

    #[test]
    fn trimmed_description_matches_hanxi_verbatim() {
        // registry.rs:29-32 口径:裁到最先出现的「。」/「；」/「：」
        let cut = CATALOG_DESCRIPTION_RAW
            .find(['。', '；', '：'])
            .unwrap_or(CATALOG_DESCRIPTION_RAW.len());
        assert_eq!(&CATALOG_DESCRIPTION_RAW[..cut], CATALOG_DESCRIPTION_TRIMMED);
        // 裁点后的第一个字符必须是「：」本身:被丢掉的正是它及其后的子功能列举
        assert_eq!(CATALOG_DESCRIPTION_RAW[cut..].chars().next(), Some('：'));
        assert_eq!(&CATALOG_DESCRIPTION_RAW[..cut], "托管开源录屏工具 Recordly");
    }
}
