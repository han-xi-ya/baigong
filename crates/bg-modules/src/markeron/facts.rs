//! markeron（屏幕标注 MarkerOn，DECISIONS D52 批 G-1c / D56 批 G-1）的取证常量表与
//! 纯判据函数 —— 每条都是一个 `文件:行` 的离散事实，`spec.rs` 与判据只读这里，
//! 不在别处抄第二份（单源纪律同 `wsl/facts.rs`/`ccswitch/facts.rs`）。
//!
//! # 前置纠正（本波的一手起因，别按台账旧字面理解）
//! 台账曾说「markeron 不许开工，因为 A4 `msghost::encode_copydata` 未接线」——**挡错了对象**：
//! hanxi `internal/modules/markeron/instance/messenger.go:19-27` 的 `spawnMessenger` 做的是
//! **再拉起一个同路径 MarkerOn.exe**（`cmd.Start()` 后立即 `Process.Release()`），WM_COPYDATA
//! 那一跳由 **MarkerOn 自己的单实例协议**在收，hanxi 一行 COPYDATA 都没写
//! （`instance/instance.go:11-15`、`:146-148` 同口径）。编码件 `encode_copydata` 今天确实
//! 已按上游实证入库（`bg-process/src/msghost.rs`），但**它不是本家的前置**；本家真正缺的是
//! 「**不受治理的一次性拉起**」这一枚引擎件（见 [`MESSENGER_MISSING`]）。
//!
//! # 实证基线（2026-12-07 本机重跑，不引任何旧读数，档案 #41）
//! - hanxi 源仓逐文件读：`internal/modules/markeron/` 的 `module.go`/`models.go`/`service.go`/
//!   `store.go`/`instance/{instance,messenger,prober,probe_windows}.go`/
//!   `version/{manager,downloader,models,check_update}.go`，以及内核
//!   `packages/go/supervisor/engine.go`；`internal/app/catalog.go:282-293`；
//!   前端 `frontend/src/adapters/markeron.ts:1-140`、`frontend/src/constants/navigation.ts:210,275`；
//! - 上游一手（`github.com/ifer47/markeron` @ master，raw 直读）：
//!   `src-tauri/tauri.conf.json`（identifier）、`src-tauri/src/single_instance_win.rs`
//!   （:3-9 派生声明、:52 判别码、:54/:57/:59/:61 四枚超时、:137-139 三名、:143 闩名、
//!   :158 FindWindowW、:296-302 载荷编码、:307 SendMessageTimeoutW、:438 接收端复核）、
//!   `src-tauri/src/lib.rs:248-258`（`on_second_instance` → `toggle_drawing`）、
//!   `:314-319`（两枚插件同一回调、载荷内容不参与语义）；
//! - GitHub API 实测（`api.github.com/repos/ifer47/markeron`）：license **MIT**、
//!   default branch `master`；`releases?per_page=100` 两页 = **151 条 release**，
//!   `prerelease=true` **0 条**，tag **151/151** 中 `^v\d+\.\d+\.\d+$`；含
//!   `_x64_portable.zip` 的 release **83 条**，其资产名 **83/83 带版本段**（裸名 0 条 ⇒
//!   `PortableZipBareName` 那一档在本家**不许用**），**83/83 带官方 `digest`**；
//!   `latest.json`（tauri 更新清单）**126/151**；hanxi 的取数窗口只有
//!   `per_page=60`（`version/downloader.go:23`），而窗口内 **60/60 全含便携资产**；
//! - **包体实测**：下载 v2.41.0 的便携 zip 一枚（4,176,651 B，API 声明
//!   `sha256:0d9c6b8d9583d86a4c3fcbe4b0f6cac59eec0fa29c7c5420df4a7cf10764fa1c`，
//!   本机 `sha256sum` **逐字全等**），中央目录 = `MarkerOn.exe`(9,159,168 B) /
//!   `markeron.portable`(0 B) / `README.txt`(1,256 B) —— **平铺无包装目录**；
//!   包内 README 第 3/4/6 条是数据落点与升级口径的一手出处（见 [`DATA_DIR_NAME`] 注）。

use crate::registry::KindTag;
use serde_json::{json, Value};

// ───────────────────────────── 旧仓身份（逐字） ─────────────────────────────

/// hanxi `internal/app/catalog.go:283` `ID: "markeron"`（`module.go:17` 同值，两证）。
pub const HANXI_ID: &str = "markeron";
/// hanxi `catalog.go:284` 与 `module.go:33` 同值「MarkerOn 标注」（两证）。
pub const HANXI_NAME: &str = "MarkerOn 标注";
/// hanxi `catalog.go:285` 与 `module.go:35` 同值的原句（两证，整句 = 旧仓全功能面）。
pub const HANXI_DESCRIPTION: &str =
    "收纳屏幕标注工具 MarkerOn：版本管理、JobObject 托管启停与标注开关";
/// ENTRY 成品串:按 `registry.rs:26-45` 的「：」裁剪口径取首段
/// （「：」后是子功能列举，同先例 rufus `catalog.go:477`、mangodisk :273、termora :573）。
/// **裁的是描述文案，不是能力**:三件事里「标注开关」在接线之前(2026-12-07 04:5x 前)，那笔账由动作位
/// 由 `served` 位（今天 Wired）与缺件档回执承担，不靠改写描述遮羞。
pub const ENTRY_DESCRIPTION: &str = "收纳屏幕标注工具 MarkerOn";
/// hanxi `catalog.go:286` `Category: "desktop"`（`navigation.ts:210` 同词，两证）。
pub const HANXI_CATEGORY: &str = "desktop";
/// hanxi `catalog.go:287` `DeliveryBuiltinLogical`。
pub const HANXI_DELIVERY: &str = "内建逻辑件（代码随百工宿主发布，无上游二进制）";
/// hanxi `catalog.go:288` Capabilities 三枚，逐字。
pub const HANXI_CAPABILITIES: &[&str] = &["hosted-versions", "managed-process", "tray-commands"];
/// hanxi `catalog.go:289` Entrypoints 四枚（含 **EntryTray**，与 wsl 那条不同:本家有托盘命令）。
pub const HANXI_ENTRY_POINTS: &[&str] = &["rpc", "navigation", "search", "tray"];
/// hanxi `catalog.go:291` Permissions 空表;`:290` HostRange `*` + Platform windows。
pub const PERMISSIONS: &[&str] = &[];
pub const HOST_RANGE: &str = "*";
pub const PLATFORMS: &[&str] = &["windows"];
/// hanxi `module.go:34` 模块自身代码版本（本家没有上游二进制，这不是上游版本）。
pub const HANXI_MODULE_VERSION: &str = "0.1.0";

/// hanxi `module.go:48` Nav 一枚:ID「markeron-annotate」、Route `/ext/markeron`、
/// Icon `app:markeron`（`navigation.ts:275` 同词，两证）、Order 55、Group Desktop。
pub const NAV_ID: &str = "markeron-annotate";
pub const NAV_TITLE: &str = "MarkerOn 标注";
pub const NAV_ROUTE: &str = "/ext/markeron";
pub const NAV_ICON: &str = "app:markeron";
pub const NAV_ORDER: u8 = 55;
/// hanxi `module.go:58` 托盘/轮盘命令:`ID: "toggle"`、Label「开启/停止屏幕标注」。
/// 原注（`module.go:52-55`）语义刻意取**切换**而非启动，复用页面同一个 ToggleAnnotate 入口。
pub const TRAY_COMMAND_ID: &str = "toggle";
pub const TRAY_COMMAND_LABEL: &str = "开启/停止屏幕标注";

// ───────────────────── 状态机与结果词表（逐字对源） ─────────────────────

/// hanxi `instance/instance.go:36-42` 状态词表五档（**没有 stopping**）。
pub const STATES: &[&str] = &["stopped", "starting", "running", "failed", "external"];
/// 内核有 stopping 而本家词表没有:`mapState`（`instance.go:258-271`）把
/// `sup.StateRunning | sup.StateStopping` 一并映射成 running（原注 `:254-255`
/// 「终止窗口对前端保持运行语义，收口后由 stopped/failed 终态广播纠正」）。
pub const STOPPING_FOLDS_INTO: &str = "running";
pub const STOPPING_PROOF: &str = "hanxi instance/instance.go:254-255、:262-263";
/// Snapshot 字段形状（`instance.go:45-55`）:version/state/pid/exitCode/error/
/// external/drawing/startedAt/stoppedAt。
pub const SNAPSHOT_FIELDS: &[&str] = &[
    "version",
    "state",
    "pid",
    "exitCode",
    "error",
    "external",
    "drawing",
    "startedAt",
    "stoppedAt",
];
/// hanxi `models.go:6` 的 outcome 三档**逐字**:`started`（冷启动，仅运行未标注）/
/// `toggled`（自有实例翻转）/`external-toggled`（外部实例翻转）。
/// 消费点 `service.go:384`/`:362`/`:351`。**第三档不是 `external`** ——
/// 写成 "external" 就是把「外部实例翻转」说成「这是个外部实例」（判据
/// `outcome_vocabulary_is_the_three_evidenced_rows` 钉这条反例）。
pub const OUTCOMES: &[&str] = &["started", "toggled", "external-toggled"];
/// 三档各自的中文语义（`models.go:6` 注释 + `service.go:351/362/384` 的话术）。
pub const OUTCOME_SEMANTICS: &[(&str, &str)] = &[
    (
        "started",
        "冷启动到后台运行，未进入标注（service.go:380-385）",
    ),
    ("toggled", "自有实例翻转标注态（service.go:354-363）"),
    ("external-toggled", "外部实例翻转（service.go:343-352）"),
];
/// outcome 账目的**归属**:三档值由「当前实例是不是自有 + 拉起是否成功」共同决定，
/// 这两件都在装配根/Guard 手里 ⇒ 方言层只出词表与语义，**不产 outcome**
/// （判据 `dialect_never_invents_the_outcome`；档案 #2 的第二份账形状）。
pub const OUTCOME_OWNER: &str = "装配根（实例档位与拉起结果都在它手里，方言不产 outcome）";

// ───────────────────── drawing：推算位必须自曝来源 ─────────────────────

/// 推算位的成文出处。四条一手:
/// - `models.go:7`「翻转后引擎推算的标注态（**仅自有实例可信**）」;
/// - `models.go:3-4`「标注态本身是奇偶推断，用户直接按全局快捷键会脱同步，
///   故不对外承诺精确状态」;
/// - `instance/instance.go:81`「自有实例标注态（我方 toggle 奇偶推算；
///   **用户直接按快捷键会脱同步**）」;
/// - `instance/instance.go:146-148` Toggle 的注释「仅对自有 running 实例维护奇偶推算，
///   external/stopped 下无本地标注态可言」。
pub const DRAWING_PROOF: &str =
    "hanxi models.go:3-4、:7；instance/instance.go:81、:146-148、:160-162、:221-224";
/// 推算依据的自曝词（**不许**写成"实测/回读/上游告知"）。
pub const DRAWING_BASIS: &str = "parity-inferred（我方 toggle 奇偶推算，不是上游回读）";
/// 失同步的原文（判据要求每条 drawing 报告都带上它，不许把推算演成一致）。
pub const DESYNC_NOTE: &str =
    "用户直接按全局快捷键 Ctrl+Shift+D 会让推算位与现场脱同步；百工没有回读通道";
/// 自有 running 档的可信度口径（`models.go:7`「仅自有实例可信」）。
pub const DRAWING_TRUST_OWN: &str = "仅自有实例可信（推算）";
/// 其余档:hanxi 自己也不给值 —— `snapshotLocked`（`instance.go:218-224`）在
/// stopped/external 时把 drawing 归 false，`instance.go:148` 说「无本地标注态可言」，
/// 前端 `markeron.ts:100` 对 external 写「外部实例状态未知」。
pub const DRAWING_TRUST_OTHER: &str =
    "该档无本地标注态可言（hanxi instance.go:148、:221-224；markeron.ts:100）";
/// 快捷键本身是上游功能（`service.go:329`、`:380`、`:469` 三处点到 Ctrl+Shift+D）；
/// 百工今天**不接管**任何全局热键（`bg-win32::hotkey` 在本家零消费点）⇒ 裁决项。
pub const HOTKEY_UPSTREAM: &str = "Ctrl+Shift+D";

// ─────────────────────────── 时序（逐字数值） ───────────────────────────

/// hanxi `service.go:27` `readyTimeout = 20 * time.Second`「冷启动就绪上限（互斥体出现）」，
/// 消费点 `service.go:373`；超时话术 `:378` 点名 WebView2 Runtime。
pub const READY_TIMEOUT_MS: u64 = 20_000;
/// hanxi `service.go:28` `settleDelay = 800 * time.Millisecond`，原注逐字:
/// 「互斥体就绪 → WM_COPYDATA 消息窗口注册完毕的缓冲，之后信使才可靠」；
/// 消费点 `service.go:355-358`（running 档刚启动就切换时先补足这段缓冲）。
pub const SETTLE_DELAY_MS: u64 = 800;
/// hanxi `service.go:29` `watchInterval = 5 * time.Second`「外部实例感知轮询间隔」，
/// 消费点 `service.go:94`（`RefreshExternal` 只在静止态生效，见 `instance.go:169-173`）。
pub const WATCH_INTERVAL_MS: u64 = 5_000;
/// hanxi `instance/probe_windows.go:29-41` 就绪轮询间隔 100ms + 末位复探；
/// `prober.go:14` 同口径（**内核基准是 150ms，本家探针自己写 100ms**，两账分清）。
pub const PROBE_POLL_MS: u64 = 100;
/// hanxi `version/manager.go:28` `fetchBudget = 10 * time.Minute`「单次下载的总超时预算」。
pub const FETCH_BUDGET_MS: u64 = 600_000;

// ─────────────────────────── 信使面（本家的拦路石） ───────────────────────────

/// hanxi `instance/prober.go:5-8` 单实例互斥体名，逐字 `com.markeron.app-sim`。
/// 上游一手:`ifer47/markeron` `src-tauri/src/single_instance_win.rs:139`
/// `format!("{id}-sim")` + `tauri.conf.json` identifier `com.markeron.app`；
/// 探针**只申请 SYNCHRONIZE**（`probe_windows.go:15-18` 原注:避免 MUTEX_ALL_ACCESS
/// 在特殊 ACL 场误判 access denied）。
pub const SINGLE_INSTANCE_MUTEX: &str = "com.markeron.app-sim";
pub const UPSTREAM_IDENTIFIER: &str = "com.markeron.app";
/// 单实例消息窗（WM_COPYDATA 收件窗）类名与标题:上游 :137-138 `{id}-sic` / `{id}-siw`，
/// 定位方式 :158 `FindWindowW(class, title)`。**直投帧路线**才需要这两名。
pub const MESSAGE_WINDOW_CLASS: &str = "com.markeron.app-sic";
pub const MESSAGE_WINDOW_TITLE: &str = "com.markeron.app-siw";
/// 上游唯一的可视窗（2026-12-07 raw 实测 `src-tauri/tauri.conf.json` 的
/// `app.windows[0]`）:`{ label: "overlay", title: "MarkerOn", transparent: true,
/// skipTaskbar: true, visible: false }` ⇒ 百工侧「按标题找窗」有这一手依据；
/// `src-tauri/src/lib.rs:474` 在 setup 里就 `get_webview_window("overlay")`，
/// 说明窗在启动时已创建（Hidden 态在场，不是"用时才建"）。
pub const UPSTREAM_WINDOW_TITLE: &str = "MarkerOn";
pub const UPSTREAM_WINDOW_LABEL: &str = "overlay";
/// 另有 `settings` 窗（`lib.rs:277-283` 用 `i18n::strings().window_title` 动态题名）与
/// `toolbar` 窗（`lib.rs:518`）⇒ 这两扇的标题**未实证**，不进台账，只登记事实。
pub const OTHER_WINDOWS_NOTE: &str = "settings 窗标题走 i18n 动态串（lib.rs:278）、toolbar 窗另建（lib.rs:518）—— 两扇标题未实证，不进 window 台账";

/// 上游闩名 `{id}-sin`（:143）与四枚超时（:54/:57/:59/:61）—— hanxi
/// `messenger.go:12-15`「健康主实例场 5s 内自退、挂死主实例场 8s 后接管」的出处。
pub const UPSTREAM_GATE_MUTEX: &str = "com.markeron.app-sin";
pub const UPSTREAM_NOTIFY_TIMEOUT_MS: u32 = 5_000;
pub const UPSTREAM_MAIN_ACK_TIMEOUT_MS: u32 = 5_000;
pub const UPSTREAM_GATE_TIMEOUT_MS: u32 = 8_000;
pub const UPSTREAM_MUTEX_ACQUIRE_TIMEOUT_MS: u32 = 8_000;
/// WM_COPYDATA 判别码:上游 :52 `WMCOPYDATA_SINGLE_INSTANCE_DATA = 1542`，
/// 接收端只认这一个值（:438）。百工侧同值常量已在 `bg-process/src/msghost.rs`（SI_DW_DATA）。
pub const SI_DW_DATA: u32 = 1542;
/// 载荷形状:上游 :296-297 `format!("{cwd}|{args}\0")`，**UTF-8、`|` 分隔、末位 NUL、
/// 无长度前缀**（:298-302 `cbData = bytes.len()`）；载荷内容不参与语义
/// （`lib.rs:314-319` 的回调 `|app, _args, _cwd| on_second_instance(app)` 直接忽略，
/// 帧本身 = 「敲一下单实例通道」= `toggle_drawing`，`lib.rs:248-258`）。
pub const COPYDATA_PAYLOAD_SHAPE: &str =
    "UTF-8 `{cwd}|{argv 用 | 连接}` + 末位 NUL，cbData 含 NUL，无长度前缀";

/// 信使的三条生命周期纪律（**逐字对 hanxi `messenger.go:12-18` 原注**）:
/// 每条 = (纪律, 一手出处, 违反后果)。
pub const MESSENGER_LIFECYCLE: &[(&str, &str, &str)] = &[
    (
        "刻意不 Wait（避免阻塞 RPC 最长 8s）",
        "hanxi instance/messenger.go:14",
        "改成 Wait 会把冷启动/切换链路拖慢最长 8 秒（原注 :16「请勿好心改成 Wait」）",
    ),
    (
        "不进 Job Object（不属于托管生命周期）",
        "hanxi instance/messenger.go:15；instance.go:11-15",
        "进了 Job 就等于把信使算进托管实例账目:宿主退出会连带杀掉一个本来 5s 自退的短命进程",
    ),
    (
        "Start 后立即 Release，由操作系统回收句柄",
        "hanxi instance/messenger.go:15、:25",
        "留住句柄 = 百工替上游记账一个不属于它的进程，且给「代际收口」添一条假活口",
    ),
];

/// 信使拉起时**不设 HideWindow 等窗口干预**:hanxi `messenger.go:17-18` 与
/// `instance.go:124-125` 两处同文（MarkerOn 是 GUI 子系统程序，既不产生控制台窗口，
/// 且要保留原版行为 = 零 fork 承诺）。
pub const NO_WINDOW_INTERVENTION_PROOF: &str =
    "hanxi instance/messenger.go:17-18；instance/instance.go:124-125";

/// **本家缺的那一枚引擎件**（逐字交主会话；百工侧现状 = 实测 grep，2026-12-07 重跑）:
/// 声明位有（`bg-artifact/src/spec.rs:508` `Messenger::SecondInstance`），执行位没有:
/// `grep -rn "SecondInstance" crates/bg-app/src crates/bg-process/src` **零命中**，
/// `Guard::start` 恒建 Job（`bg-process/src/guard.rs:361-372`）且 `bg-win32::process::spawn`
/// 的调用点只有 Guard 一处。
/// **接线三件清单**（2026-12-07 全部落地：① `bg_process::messenger::spawn_untracked`；
/// ② `bootstrap::MarkerMessengerView` + `wire_native` 注入；③ drawing 奇偶账仍在装配根一侧待接，
/// 方言层不持账）。本清单今天只出现在**缺件档**里 —— 那条路指"装配根没跑到这一枚"
/// （非 Windows、或启动路径被改动后漏注入），不再是"引擎没有这件"的账。
pub const MESSENGER_MISSING: &[&str] = &[
    "引擎件 `Messenger::SecondInstance` 的执行消费点（声明位在 bg-artifact/src/spec.rs:508，bg-app/bg-process 零消费点=实测 2026-12-07）：需新增一枚不受治理的一次性拉起，建议签名 bg_process::messenger::spawn_untracked(exe: &Path, working_dir: &Path) -> bg_win32::Result<u32>，落点 crates/bg-process/src，本体=bg_win32::process::spawn(suspend_for_job=false) + drop(Spawned)，判据是「绝不 assign Job、绝不 wait」两条", 
    "消费点：bg-app::bootstrap::hosted_action 的 `toggle_annotate` 分支（照 win_command_flow 形制，落点与话术见本文件 TOGGLE_UNWIRED_MESSAGE）",
    "账目位：装配根/泵持有的 drawing 奇偶账（hanxi instance.go:81、:160-162 的对应物；方言层不持账，见 OUTCOME_OWNER）",
];

/// 备选路线（**不是本家的选择**，只登记事实）:直投 WM_COPYDATA 帧。
/// 需要的原语 `bg_win32::window::send_copydata` 今天仍是 `Err(NotWired)`、零调用者，
/// 而编码件已入库（`bg-process/src/msghost.rs` 的 `Command::SingleInstance`）。
/// 本家选 hanxi 同形的二次拉起（零 fork 承诺），不抢这条路线的裁决权。
pub const DIRECT_FRAME_ROUTE_NOTE: &str = "直投帧路线（send_copydata）今天 NotWired；本家按 hanxi 同形走二次拉起，路线归属属机主/主会话裁决";

// ─────────────────────────── 启停与外部实例 ───────────────────────────

/// 停止 = **零宽限整树强杀**:hanxi `Engine.Stop()` 调 `e.sup.Stop(0)`
/// （`instance/instance.go:136-137`），内核 `Stop(grace)` 在 `grace == 0` 时
/// **跳过优雅通道**（`packages/go/supervisor/engine.go:255、:291` 的条件是
/// `hook != nil && grace > 0 && done != nil`），直接落 `killSequence`
/// （`:300`、`:453-466` `job.Terminate(1)` 整树优先）。
/// ⇒ 百工侧 `quit_signal` 必须是 `Immediate`，`grace_ms` 无意义。
pub const STOP_GRACE_MS: u64 = 0;
pub const STOP_PROOF: &str = "hanxi instance/instance.go:134-137（sup.Stop(0)）；supervisor/engine.go:255、:291、:300、:453-466";
/// JobObject 语义:`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`（`instance.go:16-19` 包注原文
/// 「Hanxi 无论以何种方式退出（托盘退出/崩溃/强杀），内核都会连带终止 MarkerOn
/// 及其 WebView2 子进程树，杜绝孤儿标注进程」）。
pub const JOB_SEMANTICS: &str =
    "KILL_ON_JOB_CLOSE 整树（含 WebView2 子进程树）；DetachFromJob 位由 followOnExit 反相控制";
/// 「不随宿主关」开关:hanxi `store.go:17` 默认 **false**（独立运行），
/// `service.go:370` `Detached: !s.store.GetFollowOnExit()`，`service.go:432-434`
/// 只在开关为真时才联动 Stop。
pub const FOLLOW_ON_EXIT_DEFAULT: bool = false;
/// 外部实例纪律（本家最硬的一条）:`service.go:400-403` 原文
/// 「external 状态不越权强杀（互斥体探测拿不到 PID）：仅返回人性化指引」，
/// 指引逐字:
pub const EXTERNAL_GUIDANCE: &str = "当前是外部自行启动的实例，请在 MarkerOn 系统托盘图标上退出";
/// 引擎侧同口径:`instance/instance.go:120-127` 把内核 `ErrExternal` 映射成**无操作成功**
/// （按 markeron 既有契约），service 层给指引；`service.go:424` 原注
/// 「外部实例不受影响（非我方托管）」。
pub const EXTERNAL_STOP_IS_NOOP: &str =
    "hanxi instance/instance.go:134-141（ErrExternal → 无操作成功）；service.go:400-403、:424";
/// 冷启动**不自动进入标注**:`service.go:329`「stopped/failed：仅启动到后台运行
/// （不自动进入标注）——进入/退出标注交给下一次点击或 Ctrl+Shift+D」+ `:380-385`
/// 回执 `Drawing: false`。
pub const START_DOES_NOT_ANNOTATE: &str =
    "hanxi service.go:329、:380-385（started 回执 Drawing=false）";
/// 外部实例的借力条件:`service.go:343-352` external 档要「任一已装 exe」当信使；
/// 一个都没装时的话术逐字 `service.go:469`「尚未安装任何 MarkerOn 版本，无法代为切换外部
/// 实例——请使用快捷键 Ctrl+Shift+D」，前端 `markeron.ts:127-128` 同调。
pub const EXTERNAL_NEEDS_ANY_INSTALLED_EXE: &str = "hanxi service.go:344-347、:463-472";
/// 卸载闸:`service.go:272-275`「正在运行的版本拒绝卸载」（先剥 `v` 再大小写不敏感比较）。
pub const REMOVE_BLOCKED_WHEN_RUNNING: &str = "hanxi service.go:264-284";
/// 就绪失败话术:`service.go:378` 逐字「等待 MarkerOn 就绪超时（20 秒），请确认已安装 WebView2 Runtime」；
/// 异常退出文案 `instance/instance.go:291-301`「MarkerOn 异常退出（退出码 %d）。请确认已安装 WebView2 Runtime」。
pub const READY_TIMEOUT_MESSAGE: &str =
    "等待 MarkerOn 就绪超时（20 秒），请确认已安装 WebView2 Runtime";
pub const ABNORMAL_EXIT_MESSAGE: &str =
    "MarkerOn 异常退出（退出码 N）。请确认已安装 WebView2 Runtime";

// ─────────────────────── 版本面与落位（含实测数） ───────────────────────

pub const REPO_OWNER: &str = "ifer47";
pub const REPO_NAME: &str = "markeron";
/// hanxi `version/downloader.go:22-23` 的 release 列表 URL（`per_page=60`）；
/// 引擎侧 `bg-artifact/src/fetch.rs` 走 `per_page=100` —— **覆盖窗口不同**属已知差异，
/// 实测两档都全含便携资产（60/60、83/151），不影响取包判据。
pub const HANXI_FEED_URL: &str =
    "https://api.github.com/repos/ifer47/markeron/releases?per_page=60";
pub const REPO_URL: &str = "https://github.com/ifer47/markeron";
/// 上游许可证 **MIT**（`api.github.com/repos/ifer47/markeron` → `.license.spdx_id`，
/// 2026-12-07 实测）⇒ 再分发无红线，但仍按「只列官方下载链、不入库二进制」的家族口径。
pub const UPSTREAM_LICENSE: &str = "MIT";
/// hanxi `version/downloader.go:43-44` `plainSemverTag = ^v\d+\.\d+\.\d+$`（严格纯语义 tag）。
/// **百工引擎的 tag_glob 表达不了这条**（`bg-artifact/src/spec.rs` 的 tag_glob 字段注
/// 原文「`*` 说不出段数/数字段」），而实测 151/151 条 tag 已合规 ⇒ 声明位留 None，
/// 缺口登记见 [`TAG_GATE_GAP`]。
pub const HANXI_TAG_REGEX_SOURCE: &str =
    "hanxi version/downloader.go:43-44、:178（非纯 x.y.z 直接丢弃）";
pub const TAG_GATE_GAP: &str = "hanxi 有严格 tag 正则闸；引擎 glob 表达不了段数/数字段。2026-12-07 实测 151/151 条 tag 已合规 ⇒ 暂不收紧，上游出现不合规 tag 时要的是引擎侧新增形状判据（R 条目），不是方言私闸";
/// 便携资产命名:`MarkerOn_<ver>_x64_portable.zip`（hanxi `version/downloader.go:116-129`
/// `findPortableAsset` 两遍判名:先精确 `markeron_<ver>_x64_portable.zip`，后「后缀
/// `_x64_portable.zip` ∧ 含版本段」兜底；实测 83/83 全带版本段）。
pub const ASSET_PATTERN: &str = "MarkerOn_*_x64_portable.zip";
pub const ASSET_SUFFIX: &str = "_x64_portable.zip";
/// 同 Release 并挂的其它发布物（v2.41.0 实测 17 枚全量）⇒ 取包闸必须逐条拒掉。
pub const MEASURED_SIBLING_ASSETS: &[&str] = &[
    "latest.json",
    "MarkerOn_2.41.0_aarch64.dmg",
    "MarkerOn_2.41.0_x64-setup.exe",
    "MarkerOn_2.41.0_x64-setup.exe.sig",
    "MarkerOn_2.41.0_x64-setup.nsis.zip",
    "MarkerOn_2.41.0_x64-setup.nsis.zip.sig",
    "MarkerOn_2.41.0_x64.dmg",
    "MarkerOn_2.41.0_x64.msix",
    "MarkerOn_2.41.0_x64_zh-CN.msi",
    "MarkerOn_2.41.0_x64_zh-CN.msi.sig",
    "MarkerOn_2.41.0_x64_zh-CN.msi.zip",
    "MarkerOn_2.41.0_x64_zh-CN.msi.zip.sig",
    "MarkerOn_aarch64.app.tar.gz",
    "MarkerOn_aarch64.app.tar.gz.sig",
    "MarkerOn_x64.app.tar.gz",
    "MarkerOn_x64.app.tar.gz.sig",
];
/// 改名史的旧形制（实测最旧八条 release）:`MarkOn_*`（v0.0.4 及更早）与
/// `ZoomIt.Annotator-Windows-0.0.1-Setup.exe`（v0.0.1）⇒ 同一道 glob 闸顺手挡掉。
pub const MEASURED_LEGACY_NAME_ROWS: &[&str] = &[
    "v0.0.1 ZoomIt.Annotator-Windows-0.0.1-Setup.exe",
    "v0.0.5 MarkOn_0.0.5_x64-setup.exe",
    "v0.0.9 MarkerOn_0.0.9_x64-setup.exe（无便携资产）",
];
/// 实测账（2026-12-07，命令见本文件头注）。
pub const MEASURED_RELEASE_ROWS: usize = 151;
pub const MEASURED_PRERELEASE_ROWS: usize = 0;
pub const MEASURED_SEMVER_TAG_ROWS: usize = 151;
pub const MEASURED_PORTABLE_ROWS: usize = 83;
pub const MEASURED_PORTABLE_WITH_VERSION_IN_NAME: usize = 83;
pub const MEASURED_PORTABLE_WITH_DIGEST: usize = 83;
pub const MEASURED_LATEST_JSON_ROWS: usize = 126;
pub const MEASURED_HANXI_WINDOW_ROWS: usize = 60;
pub const MEASURED_HANXI_WINDOW_WITH_PORTABLE: usize = 60;
/// v2.41.0 便携包实测三件（API 声明与本机 `sha256sum` 全等）。
pub const MEASURED_ZIP_SHA256: &str =
    "0d9c6b8d9583d86a4c3fcbe4b0f6cac59eec0fa29c7c5420df4a7cf10764fa1c";
pub const MEASURED_ZIP_BYTES: u64 = 4_176_651;
pub const MEASURED_EXE_BYTES: u64 = 9_159_168;
/// zip 中央目录（实测）:平铺根、无包装目录。
pub const MEASURED_ZIP_ENTRIES: &[&str] = &["MarkerOn.exe", "markeron.portable", "README.txt"];

/// hanxi `version/manager.go:22` `exeName = "MarkerOn.exe"`（**大写 M/O**，
/// `ResolveExe` `:264-270` 与 `checkPortableLayout` `:298-307` 都按这个名字 stat）。
pub const EXE_NAME: &str = "MarkerOn.exe";
/// hanxi `version/manager.go:23` `portableMarkName = "markeron.portable"`，原注
/// 「0 字节标记：与 exe 同目录即激活便携模式」;`checkPortableLayout`（`:298-307`）
/// 把 exe 与标记**两件都当必含件**，缺任一件即判定安装无效并丢弃 staging。
pub const PORTABLE_MARK: &str = "markeron.portable";
/// hanxi `version/manager.go:25-26` `treeEntryName = "markeron"`，原注
/// 「版本树目录前缀（`<root>/markeron_<version>`，与历史布局 markeron_2.9.4 一致）」。
pub const TREE_PREFIX: &str = "markeron_";
/// 包内 README（v2.41.0 实测）第 3 条逐字:「配置、日志与 WebView 缓存写在**本目录下
/// 的 data\\ 文件夹**，不写系统 AppData」;第 4 条:「请保留同目录下的 markeron.portable
/// 标记文件（删除后会改回写入系统目录）」;第 6 条:「更新:下载新版 portable.zip，
/// 覆盖 MarkerOn.exe（可保留 data\\ 与 markeron.portable）」。
/// ⇒ 数据在 exe 同目录 = **在百工的托管版本目录里**;第 6 条的"覆盖 exe 保留 data"
/// 升级口径与百工的版本隔离目录**天然冲突**（每个版本各一份 data，切版本=换配置），
/// 这条冲突登记为机主裁决项，不由方言层偷偷选边。
pub const DATA_DIR_NAME: &str = "data";
pub const DATA_LAYOUT_PROOF: &str =
    "实测 v2.41.0 便携包内 README.txt 第 3/4/6 条（2026-12-07 下载解包）";
/// hanxi 侧没有"第二个数据目录"可开（`service.go` 的 RPC 面**无** OpenDir/OpenConfigDir，
/// 实测方法表:ListReleases/ListInstalledVersions/DownloadVersion/RemoveVersion/
/// SetActiveVersion/GetActiveVersion/GetStatus/ToggleAnnotate/StopAnnotate/Shutdown/
/// GetFollowOnExit/SetFollowOnExit/CreateDesktopShortcut/RepositoryURL/OpenRepository）
/// ⇒ `config_dir` 留空 + `open_dir` 这颗百工新增钮是**唯一迁出通道**（papertodo 同形）。
pub const HANXI_RPC_SURFACE: &[&str] = &[
    "ListReleases",
    "ListInstalledVersions",
    "DownloadVersion",
    "RemoveVersion",
    "SetActiveVersion",
    "GetActiveVersion",
    "GetStatus",
    "ToggleAnnotate",
    "StopAnnotate",
    "Shutdown",
    "GetFollowOnExit",
    "SetFollowOnExit",
    "CreateDesktopShortcut",
    "RepositoryURL",
    "OpenRepository",
];
/// 快捷方式名字面量:hanxi `service.go:514` `CreateDesktopShortcut("MarkerOn 标注", exe, dir)`。
pub const SHORTCUT_NAME: &str = "MarkerOn 标注";
/// 上游运行前置:WebView2 Runtime（包内 README 第 7 条 + hanxi 两处超时话术点名）。
/// 百工侧**没有运行前置探测档**（`grep WebView2 crates/` 只有各家话术），
/// 所以就绪超时话术必须指向它，不许甩锅下载失败（ccswitch 同形缺口）。
pub const RUNTIME_PREREQ: &str =
    "Microsoft Edge WebView2 Runtime（Win10/11 通常自带；便携 zip 里没有它）";

/// 镜像前缀（hanxi `version/manager.go:346-353` 与 `downloader.go:36-41` 两组:
/// 下载走 github+ghfast+gh-proxy+mirror.ghproxy，API 走 api.github+ghfast+gh-proxy+ghproxy.net）。
pub const HANXI_DOWNLOAD_MIRRORS: &[&str] = &[
    "https://github.com",
    "https://ghfast.top/https://github.com",
    "https://gh-proxy.com/https://github.com",
    "https://mirror.ghproxy.com/https://github.com",
];
pub const HANXI_API_MIRRORS: &[&str] = &[
    "https://api.github.com",
    "https://ghfast.top/https://api.github.com",
    "https://gh-proxy.com/https://api.github.com",
    "https://ghproxy.net/https://api.github.com",
];

/// 摘要闸的成文出处（`require_official_digest: true` 的依据，方言 `install.contract` 投影它）。
pub const DIGEST_GATE_PROOF: &str = "hanxi version/manager.go:173-180（官方摘要信任根，「缺失一律拒装，不做无校验安装」）+ 2026-12-07 实测 83/83 条便携资产带 sha256，本机对 v2.41.0 下载件 sha256sum 全等";
/// 布局闸的成文出处（`layout.required` 两件的依据）。
pub const LAYOUT_PROOF: &str = "hanxi version/manager.go:298-307 checkPortableLayout（exe 存在且非空 ∧ markeron.portable 在场，0 字节合法）+ 实测 v2.41.0 包体平铺三件";
/// 取数窗口差异的成文出处（hanxi 60 vs 引擎 100）。
pub const FEED_WINDOW_PROOF: &str = "hanxi version/downloader.go:23、:85 per_page=60；引擎 bg-artifact/src/fetch.rs per_page=100（实测两档窗口内便携覆盖 60/60、83/151）";
/// 镜像与下载预算的成文出处。
pub const MIRROR_PROOF: &str = "hanxi version/manager.go:346-353（下载四址）+ version/downloader.go:36-41（API 四址）+ version/manager.go:28 fetchBudget 10 分钟";

/// 本地账本:`store.go:10-16` `<stateDir>/markeron.json` 只存 `activeVersion` 与
/// `followOnExit` 两键（原子写 tmp+rename、损坏按空配置继续，见 `store.go:24-47`）。
pub const LEDGER_FILE: &str = "markeron.json";
pub const LEDGER_KEYS: &[&str] = &["activeVersion", "followOnExit"];
pub const LEDGER_PROOF: &str = "hanxi store.go:10-16、:24-47、:50-76";

// ─────────────────────────── 接线现状（实测） ───────────────────────────

/// 本家还缺的接线件（`toggle_annotate` 未接线时 `reply` 原样带出，不产假结果）。
pub const WIRING_ITEMS: &[&str] = &[
    "引擎件 `Messenger::SecondInstance` 的执行消费点（bg-artifact/src/spec.rs:508 只有声明位，bg-app/bg-process 零消费点：实测 grep 2026-12-07）",
    "方言接缝注入:装配根调 bg_modules::markeron::set_messenger(Arc<dyn MarkerMessenger>)（OnceLock，重复注入不静默换件，portkill/wsl 同形制）",
    "drawing 奇偶账的持有者（装配根/泵;hanxi 对应物 instance/instance.go:81、:160-162）",
    "host_view::native_page 之外无本家账（本家是 Hosted 轨道，页走通用托管控制台 + 这颗钮）",
];

/// 引擎侧现成件（逐件核对过，不含"看着像"）。
pub const ENGINE_READY: &[&str] = &[
    "bg_artifact::spec::Messenger::SecondInstance（声明位，spec.rs:508）",
    "bg_artifact::spec::ProcessRule::mutex（句柄名声明位 → bg-process 推导就绪判据，openidea/bcu 同档）",
    "bg_artifact::spec::QuitSignal::Immediate（不投不等直接 Job 强杀，对位 hanxi Stop(0)）",
    "bg_artifact::spec::ProcessRule::detached_ok + bg_win32::Job::create_detached（摘 KILL_ON_JOB_CLOSE 位，jobobject.rs:116-140、:162）",
    "bg_win32::process::spawn(suspend_for_job=false) 后 drop(Spawned)（不挂 Job、CloseHandle 不杀进程；一次性拉起的原语底子，但**没有**信使用的收口封装）",
    "bg_process::msghost::encode_copydata(Command::SingleInstance)（按上游实证接线的编码件；直投帧路线才需要它 + send_copydata）",
    "bg_app::bootstrap::hosted_action 的 terminate_flow 分支（外部实例结束，D23 平台件）",
];

/// 装配根接线现状（重跑时刻与命令）。
pub const WIRING_MEASURED_AT: &str = "2026-12-07";
pub const WIRING_MEASURED_CMD: &str = "grep -rn \"SecondInstance\" crates/bg-app/src crates/bg-process/src（零命中）；grep -rn \"fn send_copydata\" crates/bg-win32/src（只有 window.rs:941 那个 Err(NotWired) 占位，且入参是 &str payload_utf16——装不下本家 UTF-8 载荷）";

// ─────────────────────────── 话术与禁词 ───────────────────────────

/// 缺件档话术（**成文处**:方言 `reply` 与判据都读这一份，别在两处各写一遍）。
pub const TOGGLE_UNWIRED_MESSAGE: &str = "标注开关的引擎件还没接（缺「不受治理的一次性拉起」这一枚），这颗钮今天点不动：百工不猜协议、也不拿「投递成功」演给你看。要立刻切标注，用 MarkerOn 自己的快捷键 Ctrl+Shift+D";
/// 已接档话术:只说投递，不说结果。
pub const TOGGLE_ISSUED_MESSAGE: &str = "已拉起信使（同路径二次实例）；标注态由 MarkerOn 主实例自己翻转，百工没有回读通道，成败与当前标注态都不在这句话里";
/// 拉起失败话术（原因原文搬运）。
pub const TOGGLE_FAILED_PREFIX: &str = "拉起居信使失败";

/// 信使面**禁词表**:缺件/已接/失败三档的任何字段都不许出现这些完成断言
/// （判据 `toggle_reply_never_claims_completion` 全文扫）。
/// 出处:档案 #32「不许把没做成说成做成」+ hanxi `models.go:3-4`（连上游都不承诺精确状态）。
pub const FORBIDDEN_TOGGLE_CLAIMS: &[&str] = &[
    "已切换",
    "已进入标注",
    "已开启标注",
    "标注已开启",
    "切换成功",
    "标注态已确认",
    "已送达主实例",
    "信使已退出",
];
/// external 档**禁词表**:指引话术不许出现任何"已终止/已杀掉"字样
/// （判据 `external_stop_never_kills`；hanxi `service.go:400-403` 拒杀原文）。
pub const FORBIDDEN_EXTERNAL_KILL_CLAIMS: &[&str] = &[
    "已停止外部实例",
    "已结束外部实例",
    "已杀掉",
    "已终止",
    "强杀完成",
];
/// 不许把推算演成实测的禁词（判据 `drawing_report_never_claims_measurement`）。
pub const FORBIDDEN_MEASURED_CLAIMS: &[&str] =
    &["实测", "已回读", "上游告知", "已确认一致", "状态一致"];

/// KindTag 位（托管家族，与 airsnip/openidea/ccswitch 同轨）。
pub const KIND: KindTag = KindTag::Hosted;

// ─────────────────────────────── 纯判据函数 ───────────────────────────────

/// 词表闸:状态串是否在 hanxi 实证五档内（`STATES`）。
pub fn is_state(s: &str) -> bool {
    STATES.contains(&s)
}

/// 词表闸:outcome 串是否在三档内（`OUTCOMES`）。
pub fn is_outcome(o: &str) -> bool {
    OUTCOMES.contains(&o)
}

/// 奇偶推算的**唯一**翻转条件（逐字对 hanxi `instance.go:160-162`）:
/// 只有内核态是 running 才翻，external/stopped/failed/starting 一律不动账。
/// 百工侧的账住装配根（`OUTCOME_OWNER`），本函数只是判据核。
pub fn parity_next(state: &str, current: bool) -> bool {
    if state == "running" {
        !current
    } else {
        current
    }
}

/// drawing 位的对外形状:**永远自曝来源**，永远 `measured: false`。
/// - `state == "running"` 才给推算值（缺账时给 false = hanxi 新进程初始 Hidden，
///   `instance.go:119` 「新进程初始 overlay 为 Hidden」）;
/// - 其余档给 `value: null` + 点名「无本地标注态可言」。
pub fn drawing_report(state: &str, inferred: Option<bool>) -> Value {
    let own_running = state == "running";
    json!({
        "state": state,
        "value": if own_running { Value::Bool(inferred.unwrap_or(false)) } else { Value::Null },
        "measured": false,
        "basis": DRAWING_BASIS,
        "trust": if own_running { DRAWING_TRUST_OWN } else { DRAWING_TRUST_OTHER },
        "desync": DESYNC_NOTE,
        "shortcut": HOTKEY_UPSTREAM,
        "proof": DRAWING_PROOF,
    })
}

/// 缺件档回执:`stage:"unwired"` + 三枚 false + 缺件清单;话术里不许出现完成断言。
pub fn toggle_unwired() -> Value {
    json!({
        "stage": "unwired",
        "outcome": Value::Null,
        "delivered": false,
        "confirmed": false,
        "killed": false,
        "drawing": drawing_report("unwired", None),
        "message": TOGGLE_UNWIRED_MESSAGE,
        "missing": MESSENGER_MISSING,
        "lifecycle": MESSENGER_LIFECYCLE,
        "outcomes": OUTCOMES,
        "proof": "hanxi instance/messenger.go:12-18；bg-artifact/src/spec.rs:508（声明位）；实测零消费点",
    })
}

/// 已接档回执:接缝返回 Ok 只等于「信使已拉起」，**不等于**标注已切换。
/// `state` = 点击时看到的实例档（处置前），outcome 由装配根按同档派生，方言不产。
pub fn toggle_issued(state: &str) -> Value {
    json!({
        "stage": "issued",
        "outcome": Value::Null,
        "delivered": true,
        "confirmed": false,
        "killed": false,
        "drawing": drawing_report(state, None),
        "message": TOGGLE_ISSUED_MESSAGE,
        "outcome_note": OUTCOME_OWNER,
        "proof": "hanxi instance/messenger.go:19-27（Start 即 Release）；instance.go:160-162（仅自有 running 翻奇偶）",
    })
}

/// 拉起失败档:原因原文，不折叠成"已投递"。
pub fn toggle_failed(cause: &str) -> Value {
    json!({
        "stage": "refused",
        "outcome": Value::Null,
        "delivered": false,
        "confirmed": false,
        "killed": false,
        "drawing": drawing_report("unknown", None),
        "message": format!("{TOGGLE_FAILED_PREFIX}：{cause}"),
        "proof": "hanxi instance/messenger.go:22-24（cmd.Start 失败即回错，不落任何完成态）",
    })
}

/// 停止回执的百工侧形状:hanxi 的 `StopOutcome.Stopped` 在静止态也为 true
/// （`service.go:404-407` 只看 err，不看场上有没有进程），本家另加 `killed` 位自曝
/// 「这次有没有真动过进程」——登记为与 hanxi 的有意分歧（这条分歧的判据是
/// `stopped_flag_is_not_a_kill_receipt`）。
pub fn stop_outcome(state: &str) -> Value {
    let external = state == "external";
    let killed = matches!(state, "running" | "starting");
    json!({
        "stopped": !external,
        "external": external,
        "killed": killed,
        "grace_ms": STOP_GRACE_MS,
        "signal": "Immediate（hanxi sup.Stop(0) → 内核跳过优雅通道 → job.Terminate(1) 整树）",
        "message": if external { EXTERNAL_GUIDANCE } else if killed { "MarkerOn 已停止（百工自有实例已整树终止）" } else { "MarkerOn 已在停止态（本次没有进程被终止）" },
        "proof": if external { EXTERNAL_STOP_IS_NOOP } else { STOP_PROOF },
    })
}
