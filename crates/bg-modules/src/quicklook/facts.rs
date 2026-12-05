//! quicklook 方言判据与**实测事实**的单源(数值与词表一律住这里,`spec.rs`/`mod.rs` 只引用)。
//!
//! # 取证口径(2026-12-06 05:21-05:25 现场重取,不采信 `docs/refactor/spec-draft-a.md:46-68` 的旧读数)
//! - 一手代码:`../hanxi/internal/modules/quicklook/` 全目录逐文件读完
//!   (`module.go`/`service.go`/`store.go`/`models.go` + `version/`6 件 + `instance/`6 件);
//! - 远程形制:`api.github.com/repos/QL-Win/QuickLook/releases?per_page=100` → HTTP 200、
//!   **57 条 release**(page 2 为空),**按任务书没有下载任何包文件**;
//! - 包内布局:对上述 releases 的 `QuickLook-<tag>.zip` 逐条 **HTTP Range 只读中央目录**
//!   (末尾 256 KiB 取 EOCD → 按 `cd_offset/cd_size` 取中央目录),**凡有同名 zip 资产的
//!   release 全部核过 = 55 个包**,逐版记录条目数、目录条目分隔符、三锚点在场与最长条目名;
//!   取证脚本与 JSON 中间物全部落在 OS 临时目录(`%TEMP%`),仓库内零残留。
//!   本文件只把**过闸 9 档**(4.1.0…4.6.0)的形制列成 [`MEASURED_PACKAGES`],
//!   出局档里挑三条有代表性的记进 [`MEASURED_LEGACY_SHAPES`]
//!   (3.7.3 = 锚点齐但无摘要;0.3.6.1 = 无 portable.lock;0.1.14 = 无 lock 也无 Native64)。
//!
//! # 本模块最重要的一条性质(先判性质,再谈档位)
//! **空格预览不是百工发起的,也不是 hanxi 发起的 —— 是机主自己按键盘触发的。**
//! 一手实证三处同口径:
//! - `instance/instance.go:104-107`「QuickLook 唯一启动语义即"无参拉起 → 驻托盘 + 全局键盘
//!   钩子生效"(预览窗口常态不可见,**由用户在资源管理器按空格按需触发**;设置窗口须用户经
//!   托盘菜单自行打开——上游无唤窗契约)」;
//! - `instance/prober.go:8-12`「全局键盘钩子是进程内低级钩子,非注入:`KeystrokeDispatcher` 用
//!   `SetWindowsHookEx(WH_KEYBOARD_LL)`…进程一旦终止,钩子由操作系统自动摘除,系统零残渣」;
//! - `service.go:445-447` 启动回执「已启动:在资源管理器选中文件按空格即可预览,样式设置请
//!   左键点击系统托盘图标」。
//!
//! hanxi 向命名管道投递的控制词**只有 `Quit` 与 `Reload`**(`instance/instance.go:31-32`,
//! 消费点 `:197`/`:215`),`module.go:11-13` 原文明确「命名管道消息(Toggle/Invoke/Reload/...)
//! 全为预览视图相关,**无 show-settings 契约**;设置唯一入口是托盘左键——前端以提示条如实指引,
//! 不造假按钮(同 keyviz 先例)」。
//! ⇒ 声明面**没有任何"预览一个文件 / 打开预览窗 / 打开设置"的动词**(连标 `Unwired` 都不许:
//! 那不是"待接线的欠账",是上游根本没有的契约,标出来就等于承认百工能代发预览)。
//! 冒充词表见 [`FORBIDDEN_PREVIEW_CLAIMS`],判据钉在 `tests/quicklook_spec.rs`。

use bg_artifact::fetch::Asset;

/// 主程序名(hanxi `version/manager.go:23` `exeName = "QuickLook.exe"`,原注「便携包主程序
/// (托盘 Manager,含全局键盘钩子与预览视图)」)。与 `spec.process.exe` **必须同名**
/// (裸 EXE/解包落位的定名纪律,`MODULES.md §6.1` 第 1 条)。
pub const EXE_NAME: &str = "QuickLook.exe";
/// 官方便携标记(hanxi `version/manager.go:24` `portableMarkName`,原注「exe 同目录即令配置随
/// exe 走(`SettingHelper.IsPortableVersion`)」)。**实测在场**:九条过闸 zip 的根目录全有。
pub const PORTABLE_MARK: &str = "portable.lock";
/// 原生 helper 哨兵(hanxi `version/manager.go:25` `nativeMarkName`,原注「查询焦点窗口选中项,
/// 布局自检哨兵」)。实测九条过闸 zip 根目录全有,同目录还有 `QuickLook.Native32.dll`。
pub const NATIVE_MARK: &str = "QuickLook.Native64.dll";
/// 版本目录前缀(hanxi `version/manager.go:28-31` `treeEntryName = "quicklook"` +
/// `dirPrefix = treeEntryName + "_"` ⇒ 实测布局 `quicklook_4.5.0` / `quicklook_imported-<hash>`)。
pub const TREE_PREFIX: &str = "quicklook_";
/// 便携 zip 的 glob(hanxi `version/remote.go:117-135` 的两遍筛:精确小写全等
/// `quicklook-<ver>.zip`,兜底 `.zip` 结尾且含 `quicklook-<ver>`)。百工引擎只有一遍 glob,
/// 取值理由与"为什么不会吞掉 .7z/.appx/.exe/.msi/.nupkg"见 `spec.rs::asset` 注。
pub const PORTABLE_PATTERN: &str = "quicklook-*.zip";
/// 单实例互斥体(hanxi `instance/probe_windows.go:11-14`,原注「`App.xaml.cs`
/// EnsureFirstInstance 内 `new Mutex(true, "QuickLook.App.Mutex")`;非 `Global\` 前缀 = 会话级」)。
/// 探针只申请 `SYNCHRONIZE`(`:23-31`),它同时是就绪判据的唯一因子(`:33-45`)。
pub const SINGLE_INSTANCE_MUTEX: &str = "QuickLook.App.Mutex";
/// 命名管道名前缀(hanxi `instance/pipes_windows.go:13-15` 逐字:`\\.\pipe\QuickLook.App.Pipe.`,
/// 完整名 = 前缀 + **当前用户令牌 SID**;百工侧组装函数已实装 =
/// `crates/bg-win32/src/pipes.rs:29` + `:186-188`,零消费点见 [`MISSING_PIPE_CONSUMER`])。
pub const PIPE_PREFIX: &str = r"\\.\pipe\QuickLook.App.Pipe.";
/// **本仓不是可用管道名,是形制模板**:真名的 SID 段必须运行时取
/// (`bg_win32::pipes::quicklook_pipe_name()` = 前缀 + `current_user_sid()`)。
/// 把它抄进 `Messenger::NamedPipe { name }` 当字面量去连,结果恒为 `Fail::NoServer`。
pub const PIPE_NAME_TEMPLATE: &str = r"\\.\pipe\QuickLook.App.Pipe.<用户SID>";
/// 管道控制词表(hanxi `instance/instance.go:28-34`,原注「与上游 PipeMessages 行首字段逐字
/// 对齐」;消费点 `:197` Quit、`:215` Reload)。**没有第三个词**:上游的 Toggle/Invoke
/// 类预览词 hanxi 从不投递(见本文件头注)。
pub const PIPE_MESSAGES: &[&str] = &["Quit", "Reload"];
/// 拨号上限(hanxi `instance/pipes_windows.go:17-19` `dialTimeout = 800 * time.Millisecond`,
/// 原注「若实例假死则不无限阻塞调用方;超时即放弃优雅路径转强杀兜底」;
/// 百工侧同值常数已存在 = `bg_win32::pipes::DEFAULT_DIAL_TIMEOUT`)。
pub const PIPE_DIAL_TIMEOUT_MS: u64 = 800;
/// 优雅退出宽限(hanxi `instance/instance.go:24-26` `closeGracePeriod = 3 * time.Second`,
/// 原注「QuickLook OnExit 需释放互斥体/管道/键盘钩子/托盘,给足几秒」)。
/// **注意它是管道 Quit 投递成功之后才消耗的宽度** —— 信令道未接线时没有任何东西要等
/// (见 `spec.rs::process.quit_signal` 注)。
pub const CLOSE_GRACE_MS: u64 = 3_000;
/// 冷启动就绪上限(hanxi `service.go:23` `readyTimeout = 20 * time.Second`,原注「单实例互斥体
/// 出现」;消费点 `service.go:434` `WaitReady`,超时话术 `:437-440`)。
pub const READY_TIMEOUT_MS: u64 = 20_000;
/// 就绪轮询节奏(hanxi `instance/probe_windows.go:33-45`:100ms 一拍 + 超时前末位复探一次)。
pub const READY_POLL_MS: u64 = 100;
/// 外部实例感知轮询(hanxi `service.go:24` `watchInterval = 5 * time.Second`,起法 `:107-126`,
/// 每拍只调 `engine.RefreshExternal()`;`instance/instance.go:271-277` 原注「仅对静止态生效」)。
pub const EXTERNAL_WATCH_INTERVAL_MS: u64 = 5_000;
/// "随宿主退出"开关默认值(hanxi `store.go:20` 字段注「默认 false:独立常驻运行,不随 Hanxi
/// 退出」+ `service.go:441` `Detached: !s.store.GetFollowOnExit()`)。`true` 的语义是"联动关闭",
/// 即**默认脱管** —— MODULES.md:56 那条「默认驻留政策不能被统一 kill 覆盖」指的就是它。
pub const FOLLOW_ON_EXIT_DEFAULT: bool = false;
/// 单次下载总预算(hanxi `version/manager.go:32-33` `fetchBudget = 10 * time.Minute`,原注
/// 「便携 zip 约 117MB」)。**实测上界已涨到 127.8 MiB**(v4.6.0 = 134,054,742 字节,见
/// [`MEASURED_ZIP_SIZES`]),10 分钟预算的依据本身随版本变,数值仍取 hanxi 那一份(引擎侧常数)。
pub const FETCH_BUDGET_MS: u64 = 600_000;
/// 上游仓库页(hanxi `version/remote.go:36` `RepoURL()`;2026-12-06 实测 releases API 200)。
pub const REPO_URL: &str = "https://github.com/QL-Win/QuickLook";
/// 许可(hanxi `module.go:19-20`「上游 GPL-3.0,托管模式仅启动上游官方二进制、不链接不分发
/// 其代码,无传染性」;`version/models.go:34` `hostedForm = FormPortable`)。
pub const LICENSE_NOTE: &str = "GPL-3.0(纯托管:只启动上游官方二进制,不链接、不分发其代码)";

// ─────────────────────────────────────────────────────────────────────────
// 冻结的远程实测读数(2026-12-06;判据"为什么是这个值"全在这里,不在 spec 里重述)
// ─────────────────────────────────────────────────────────────────────────

/// releases API 全量条目数(**57 条**,page 2 空)。
pub const MEASURED_RELEASES_TOTAL: usize = 57;
/// 其中 `prerelease=true` 的 tag(实测 5 条)。注意 **`4.1.0` 也是预发布** —— 它是唯一
/// "既进列表、又被稳定档雷达跳过"的一条,所以 `RadarPolicy::StableOnly` 在本家今天
/// 有真实淘汰对象(与 ccswitch 同判据不同形状:那边是 4 条夹在中间,这边是列表下边界)。
pub const MEASURED_PRERELEASE_TAGS: &[&str] = &["latest", "4.1.0", "0.3.1", "0.3.0", "0.2.3"];
/// 零资产的 release(实测 1 条:`0.2.3`)—— 任何"按 tag 直接拼下载链接"的写法都会在这里翻车。
pub const MEASURED_ZERO_ASSET_TAGS: &[&str] = &["0.2.3"];
/// tag 形状闸 `^\d+\.\d+\.\d+$` 的命中数(实测 **47/57**;被挡的 10 条 = `latest` 滚动档 +
/// 三条四段号 `0.3.6.1`/`0.3.2.1`/`0.2.3.1` + 六条 `v0.1.x` 带 v 旧标签,
/// 逐字对 hanxi `version/remote.go:46-49` 的原注)。
pub const MEASURED_SHAPE_OK: usize = 47;
/// 资产名精确命中 `QuickLook-<tag>.zip` 的条数(实测 **55/57**;`latest` 的 zip 名是
/// `QuickLook-4.6.0-2-g688478dc.zip`(git describe 形),`0.2.3` 无资产)。
pub const MEASURED_EXACT_ASSET: usize = 55;
/// **hanxi 列表闸的三重合取实测只放行 9 条**(形状 ∧ 精确 zip ∧ 官方 sha256 齐):
/// 4.6.0 / 4.5.0 / 4.4.0 / 4.3.0 / 4.2.2 / 4.2.1 / 4.2.0 / 4.1.1 / 4.1.0。
/// 淘汰链:57 → 47(形状)→ 47(zip 全在)→ **9(摘要)**。摘要自 **4.1.0 起才有**
/// (`version/remote.go:190` 原注「实测 QuickLook 自 4.1.0 起 zip 资产带 digest;更早期缺失的
/// 按不可信跳过」)—— 本条实测复核**成立**:带 `digest` 的 zip 恰为 10 枚(9 条稳定档 +
/// `latest` 滚动档),4.0.2 及以下全为 `null`。
pub const GATE_PASSING_VERSIONS: &[&str] = &[
    "4.6.0", "4.5.0", "4.4.0", "4.3.0", "4.2.2", "4.2.1", "4.2.0", "4.1.1", "4.1.0",
];
/// 过闸版本里 `prerelease=true` 的(实测只有 4.1.0):列表收它,雷达的"最新稳定档"跳过它
/// (`version/check_update.go:33-38` 取**首个非 IsPre**)⇒ 今天的稳定档头是 4.6.0。
pub const PRERELEASE_IN_LIST: &[&str] = &["4.1.0"];
/// **草案/在册读数的过时处**:hanxi 包注与 `spec-draft-a.md:9` 写的是「实测 v4.5.0 布局」,
/// 2026-12-06 实测 **v4.6.0 已于 2026-11-30 发布**(published_at 原值 `2026-11-30T16:48:16Z`),
/// 并新增 `QuickLook.Common.4.6.0.nupkg` / `.snupkg` 两枚资产(同 release 并列,glob 不吞)。
pub const MEASURED_LATEST_STABLE: &str = "4.6.0";
/// 实测 zip 字节数(中央目录旁证;Range 请求头 `Accept-Ranges: bytes` 全部在场)。
pub const MEASURED_ZIP_SIZES: &[(&str, u64)] = &[
    ("4.6.0", 134_054_742),
    ("4.5.0", 122_534_056),
    ("4.4.0", 113_934_650),
    ("4.1.0", 101_260_565),
];
/// 单条 zip 的中央目录实测摘要(条目数 / 反斜杠目录条目数 / 最长条目名字节数 / 三锚点)。
/// 形制 = `(版本, 条目数, 以 `\` 结尾的目录条目数, 最长条目名长度, 最长条目名)`。
/// **三条一手结论**:
/// 1. 根目录**平铺无包装层** ⇒ `layout.anchor_at_root = true` 与 `fallback = None` 有据;
/// 2. 目录条目以**反斜杠**结尾:过闸 9 档实测 `/` 结尾条目数**恒为 0**,而 `/` 形只出现在
///    最旧的 `0.1.6`–`0.2.1` 那批(实测 9–10 枚),`0.2.2` 起上游整体换成 `\` —— 这条正是
///    hanxi 在 Go `archive/zip` 上翻车的形状;且这些目录条目**压缩后字节数全为 0**
///    (是真目录项,不是 0 字节文件,实测 `dirNonZero` 逐版为空);
/// 3. 过闸档最长条目名 **103** 字符(`QuickLook.Plugin\...\Microsoft.Extensions.DependencyInjection.Abstractions.dll`),
///    旧档(0.2.2–0.3.6.1)最长 115 字符,`runtimes` 最深一枚 85 字符
///    —— 见 [`MAX_PATH_SLACK`](距 260 还有多少余量,别照抄"极易越过")。
pub const MEASURED_PACKAGES: &[(&str, usize, usize, usize, &str)] = &[
    ("4.6.0", 1507, 34, 103, "QuickLook.Plugin\\QuickLook.Plugin.HelixViewer\\Microsoft.Extensions.DependencyInjection.Abstractions.dll"),
    ("4.5.0", 1343, 20, 103, "QuickLook.Plugin\\QuickLook.Plugin.HelixViewer\\Microsoft.Extensions.DependencyInjection.Abstractions.dll"),
    ("4.4.0", 1309, 18, 102, "QuickLook.Plugin\\QuickLook.Plugin.MarkdownViewer\\System.Runtime.InteropServices.RuntimeInformation.dll"),
    ("4.3.0", 1305, 18, 102, "QuickLook.Plugin\\QuickLook.Plugin.MarkdownViewer\\System.Runtime.InteropServices.RuntimeInformation.dll"),
    ("4.2.2", 1305, 18, 102, "QuickLook.Plugin\\QuickLook.Plugin.MarkdownViewer\\System.Runtime.InteropServices.RuntimeInformation.dll"),
    ("4.2.1", 1306, 18, 102, "QuickLook.Plugin\\QuickLook.Plugin.MarkdownViewer\\System.Runtime.InteropServices.RuntimeInformation.dll"),
    ("4.2.0", 1306, 18, 102, "QuickLook.Plugin\\QuickLook.Plugin.MarkdownViewer\\System.Runtime.InteropServices.RuntimeInformation.dll"),
    ("4.1.1", 998, 18, 99, "QuickLook.Plugin\\QuickLook.Plugin.HelixViewer\\System.Runtime.InteropServices.RuntimeInformation.dll"),
    ("4.1.0", 894, 20, 99, "QuickLook.Plugin\\QuickLook.Plugin.ImageViewer\\System.Runtime.InteropServices.RuntimeInformation.dll"),
];
/// 出局档的实测对照(证明"必含件"不是随手钉的):**老 release 的 zip 里没有 `portable.lock`**,
/// 0.1.x 连 `QuickLook.Native64.dll` 也没有(那两枚叫 `QuickLook.Native.Shell32.dll`/`.x64.dll`)。
/// ⇒ 摘要闸挡掉的 38 条里有相当一部分**在落位闸上也会再摔一次**,两条闸淘汰的对象并不完全重合
/// (实测样本:3.7.3 = 三锚点齐 + 无摘要;0.3.6.1 = 无 `portable.lock`;0.1.14 = 无 lock 无 Native64)。
pub const MEASURED_LEGACY_SHAPES: &[(&str, bool, bool)] = &[
    // (版本, 根含 portable.lock, 根含 QuickLook.Native64.dll)
    ("3.7.3", true, true),
    ("0.3.6.1", false, true),
    ("0.2.5", false, true),
    ("0.1.14", false, false),
];
/// Win32 传统路径上限(hanxi `version/manager.go:52-60` 里那个"260")。
pub const MAX_PATH_LIMIT: usize = 260;
/// `\\?\` 余量:最长条目名 103 字符,MAX_PATH = 260 ⇒ **落位根**长度超过
/// `260 - 103 = 157` 字符才可能撞线(实测百工数据根候选 `%APPDATA%\baigongdata` 约 49 字符,
/// 加 `versions\quicklook\quicklook_4.6.0\` 约 84 字符 ⇒ 余量 176,今天撞不到)。
/// **为什么仍要写这条**:hanxi `version/manager.go:52-60` 的原注是「深层树在版本基目录下
/// **极易越过** Win32 MAX_PATH(260)」,那是它自写 `extractAll` 的理由之一;实测数值说明
/// 风险落在"用户把数据根放在深路径"这一档,不是官方包本身 ⇒ 判据写在 [`PACKAGES_UNPACKABLE`]
/// 而不是拿"极易"当事实。
pub const MAX_PATH_SLACK: usize = MAX_PATH_LIMIT - 103;

/// 草案(`spec-draft-a.md:67`)断言"这一家走不了通用解包链"。**本仓实测结论相反**:
/// 引擎的 `bg_artifact::unpack::unpack_zip` 今天就能吃下这个形制,两条依据各自独立成立 ——
/// 1. **反斜杠目录条目**:Rust `zip` 2.6.1 的目录判定是
///    `zip-2.6.1/src/spec.rs:803-808`(`next_back() == '/' || == '\\'`),
///    `read.rs:1721-1723` 的 `ZipFile::is_dir()` 直接用它 ⇒ hanxi 在 Go `archive/zip`
///    上踩的坑(`manager.go:56-58` 原注「archive/zip 的 IsDir 判不出」)在百工侧**不存在**;
///    条目名进 [`crate::bg_artifact::unpack`] 前先过 `unpack.rs:235-276` 的 `sanitize_rel`,
///    它用 `Path::components()` 拆分量(Windows 下 `\` 就是分隔符)再重新拼装,尾部分隔符不进名字。
/// 2. **长路径**:`unpack.rs:152-157` 落位根先 `create_dir_all` 再 `canonicalize()`,
///    Windows 侧 `canonicalize` 返回 `\\?\` 形制,后续每个 `join` 都继承它 ⇒ 写盘走 verbatim 道。
///
/// 判据本体是 `tests/quicklook_spec.rs::backslash_directory_entries_and_deep_paths_survive_unpack`
/// (`#[ignore]` 的真机解包靶:自造两份 zip 落 OS 临时目录、解完即删,零触碰上游资产)。
pub const PACKAGES_UNPACKABLE: bool = false;

// ─────────────────────────────────────────────────────────────────────────
// 信使接线现状(本家的真拦路石;**判据单源在 `ToolAction::served`**)
// ─────────────────────────────────────────────────────────────────────────

/// 原语**已实装**的清单(2026-12-06 逐条读过):
/// - `crates/bg-win32/src/pipes.rs:105-177` `current_user_sid()`(OpenProcessToken +
///   GetTokenInformation + ConvertSidToStringSidW,串必 `LocalFree`)—— Windows 侧真实现;
/// - 同文件 `:196-259` `send_line()`(WaitNamedPipeW 带超时 → CreateFileW → WriteFile 写满才算送达)、
///   `:186-188` `quicklook_pipe_name()`、`:268-275` `quicklook_quit()` / `quicklook_reload()`;
/// - 自环验通记录:`docs/refactor/ACCEPTANCE.md:297`(A-NIGHT/14,PASS,含 `--ignored` 真管道靶)。
pub const PIPE_PRIMITIVES: &[&str] = &[
    "bg_win32::pipes::current_user_sid",
    "bg_win32::pipes::quicklook_pipe_name",
    "bg_win32::pipes::send_line",
    "bg_win32::pipes::quicklook_quit",
    "bg_win32::pipes::quicklook_reload",
];

/// **但产品侧零消费点**(今晚同类事故第三次,任务书点名要查的那条):
/// 实测命令与结果原文(2026-12-06,在本仓工作树根跑):
/// ```text
/// $ grep -rn "pipes::\|quicklook_quit\|quicklook_reload\|send_line\|PipeServer" --include=*.rs . \
///     | grep -v "^./crates/bg-win32/src/pipes.rs" | grep -v "^./target"
/// .\crates\bg-artifact\src\spec.rs:388:    /// `bg-win32::pipes::run_hidden`(…)是个占位实现,
/// (仅此一行注释命中;bg-app/bg-process/bg-rpc 各 0 处 —— bg-win32 自己的单测不算消费方,
///  复核口径见 docs/refactor/BASELINE.md:87-89「按符号名数,不按模块路径数」)
/// $ grep -rn "NamedPipe" --include=*.rs crates | grep -v "CreateNamedPipeW\|ConnectNamedPipe\|WaitNamedPipeW\|CallNamedPipe"
/// crates\bg-artifact\src\spec.rs:411:    NamedPipe { name: String },      # 枚举定义本身
/// crates\bg-win32\src\pipes.rs:399:    // 客户端会先 WaitNamedPipe 再开    # 注释
/// ```
/// 另外两条同向证据:`bg_process::msghost::decode_pipe_line`(`crates/bg-process/src/msghost.rs:45-49`)
/// 对任何输入返回 `Refused("命名管道信使解码未接线…")`;`QuitSignal` 枚举
/// (`bg-artifact/src/spec.rs:497-528`)只有 `WindowClose | StdinLine | Immediate` 三档,**没有管道档**。
pub const MISSING_PIPE_CONSUMER: &str =
    "bg_win32::pipes 产品侧零消费点;QuitSignal 无管道档;msghost::decode_pipe_line 显式拒绝";

/// 接线完成后要翻的行(唯一判据在 `bg_artifact::spec::ToolAction::served`,消费点
/// `bg_app::host_view::capabilities` 的 `is_wired` 过滤 + `bootstrap::hosted_action` 的执行拒):
/// 1. `spec.rs` 动作表里 `id = "reload"` 那一条的 `served: ActionSupport::Unwired` → `Wired`;
/// 2. `spec.rs::process.quit_signal` 从 `Immediate` 换成新增的管道档(要 bg-artifact 先加
///    `QuitSignal::PipeLine` + `bg-process::Guard::stop` 的分派臂),并把 `grace_ms` 交还给它消耗;
/// 3. `mod.rs` 的 `pipe.contract` 里 `wired: false` 与 `action_support` 两键同步改口
///    (它们是同一事实的对外投影,不是第二份判据)。
///
/// UI 侧零改动:能力位一翻,`reload` 那颗钮自动下发。
pub const WIRING_FLIP_LINES: &[&str] = &[
    "quicklook/spec.rs: actions 里 id=\"reload\" 的 served: Unwired -> Wired",
    "quicklook/spec.rs: process.quit_signal: Immediate -> QuitSignal::PipeLine(需 bg-artifact 先加档)",
    "quicklook/mod.rs: pipe.contract 的 wired/action_support 两键随上两条改口",
];

/// **与信使无关、不许被这条误伤**的动作(2026-12-06 bcu 刚为反向谎报返工,判据同形):
/// 引擎面 handler 实测在场 ⇒ 必须 `Wired`,标 Unwired 就是"把能用的说成不能用"。
/// - `terminate_external`:`bootstrap::hosted_action` 的 `m if m == TERMINATE_ACTION` 臂
///   (`bg-app/src/bootstrap.rs:582-584`),不看模块;
/// - `import_local`:`bootstrap.rs:663` 臂 + 引擎件 `bg-app/src/importctl.rs`(递归 `copy_tree`
///   在 `:749-790`,深度上限 `MAX_DEPTH = 64`,`:69`);
/// - `open_dir`:`bootstrap.rs:585`;`open_repo`:`bootstrap.rs:646`。
pub const PIPE_INDEPENDENT_ACTIONS: &[&str] = &[
    "terminate_external",
    "import_local",
    "open_dir",
    "open_repo",
];

// ─────────────────────────────────────────────────────────────────────────
// 话术红线(声明面不许出现"百工代做了上游那件事"的字样)
// ─────────────────────────────────────────────────────────────────────────

/// 预览/设置面的冒充词:百工从不按空格、从不投递 Toggle/Invoke,也从不打开上游设置窗
/// (上游无唤窗契约,`module.go:11-13`)。没做成的事不许写成做成(档案 #28/#32)。
pub const FORBIDDEN_PREVIEW_CLAIMS: &[&str] = &[
    "已预览",
    "预览已打开",
    "预览窗口已出现",
    "已唤起预览",
    "已代发空格",
    "已打开设置窗口",
    "设置面板已唤起",
];
/// 管道两词的冒充词:信令未接线 ⇒ 既不许说"已投递 Quit/Reload"(那是真投了才配说的话),
/// 也不许说"已优雅退出"(百工今天只会走 JobObject 强杀兜底)。
pub const FORBIDDEN_PIPE_CLAIMS: &[&str] = &[
    "已投递 Quit",
    "已投递 Quit 信号",
    "已优雅退出",
    "已通知其退出",
    "已重载配置",
    "配置已重载",
    "已请求重载",
];
/// 卸载/导入面的冒充词:百工只删自己的版本目录、只搬自己的副本,
/// 从不碰机主自己解压/安装的那一份(hanxi `service.go:391-393` 同理,只读导航)。
pub const FORBIDDEN_FATE_CLAIMS: &[&str] = &["已卸载外部安装", "已清理系统", "已写注册表"];

/// `import_local` 与 hanxi 的一处**有意差异**(必须写在钮上,不许悄悄换口径):
/// hanxi 导入链在复制完成后**替残缺包补写 `portable.lock`**(`version/manager.go:402-404`
/// `ensureFile`,原注「导入残缺包时补齐,保证配置随 exe 走、不越界写用户 %APPDATA%」);
/// 百工的导入链**只闸不补** —— `importctl.rs:492-498` 在写盘之前用与安装链同一个
/// `check_required(&root, &spec.layout)`,缺必含件即整笔拒收。
/// 选这一侧的理由:替用户"造"一枚便携标记 = 把一个他以为不是便携装的目录改写成便携语义,
/// 那是拿百工的判断覆盖机主磁盘上的原件(与 ccswitch 拒收无标记 MSI 目录同判据同档)。
pub const IMPORT_REFUSES_MARKERLESS: &str =
    "百工不补写 portable.lock:源目录缺便携标记即当场拒收(与 hanxi ensureFile 的补齐路线相反)";

/// 版本号形状(hanxi `version/manager.go:37` `plainVersionRe = ^\d+\.\d+\.\d+$` 与
/// `remote.go:46-49` 同一个正则;`normalizeVersion` 的剥 v 兼容见 `service.go:77-91`)。
pub const TAG_SHAPE: &str = r"^\d+\.\d+\.\d+$";
/// 导入兜底版本名形状(hanxi `version/manager.go:39-41`
/// `^imported-(?:[0-9a-f]{12}|\d{8}-\d{6})$`;百工侧 `tree::is_imported_token`
/// 已认这两档,`crates/bg-artifact/src/tree.rs:363-387`)。**现行只造第一档**
/// (`imported-<sha256 前 12 hex>`,`MODULES.md §6.1` 第 2 条;时间戳档只为兼容存量目录)。
pub const IMPORTED_TOKEN_NOTE: &str = "imported-<sha256 前 12 hex>";

// ─────────────────────────────────────────────────────────────────────────
// 纯函数(判据核,全部可离线穷举)
// ─────────────────────────────────────────────────────────────────────────

/// tag 是否落在托管形状内(逐字对 hanxi `plainSemverTag`,`remote.go:49`)。
/// 作用域要说清:它挡的是 `latest` 滚动档、四段号与 `v0.1.x` 旧标签,**不**判预发布
/// (预发布是另一条轴,见 [`stable_head`])。
pub fn tag_is_hosted(tag: &str) -> bool {
    let t = tag.trim();
    !t.is_empty()
        && t.bytes().all(|b| b.is_ascii_digit() || b == b'.')
        && t.split('.').count() == 3
        && t.split('.')
            .all(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
}

/// hanxi 第一遍筛:资产名小写全等 `quicklook-<tag>.zip`(`remote.go:117-125`)。
pub fn asset_exact(tag: &str, asset_name: &str) -> bool {
    asset_name.to_ascii_lowercase() == format!("quicklook-{}.zip", tag.to_ascii_lowercase())
}

/// hanxi 第二遍兜底:`.zip` 结尾且含 `quicklook-<tag>`(`remote.go:126-135`)。
/// 实测 57 条里**兜底档单独命中 0 条**(全等档已收 55 条,余下 2 条一条无资产、
/// 一条的 zip 名不含 tag)⇒ 两遍筛与百工的一遍 glob 在本家结果恒等,判据见测试。
pub fn asset_loose(tag: &str, asset_name: &str) -> bool {
    let n = asset_name.to_ascii_lowercase();
    n.ends_with(".zip") && n.contains(&format!("quicklook-{}", tag.to_ascii_lowercase()))
}

/// 官方摘要档:GitHub `digest` 原值形如 `sha256:<64 hex>`;hanxi 剥前缀后要求长度 64
/// (`remote.go:189-194`),百工侧同一判据在 `releaseinfo::digest_grade`。
pub fn has_official_sha256(digest: Option<&str>) -> bool {
    match digest {
        Some(d) => match d.split_once(':') {
            Some((algo, hex)) => {
                algo.eq_ignore_ascii_case("sha256")
                    && hex.len() == 64
                    && hex.bytes().all(|b| b.is_ascii_hexdigit())
            }
            None => d.len() == 64 && d.bytes().all(|b| b.is_ascii_hexdigit()),
        },
        None => false,
    }
}

/// hanxi 列表闸的三重合取(形状 ∧ 便携 zip 资产 ∧ 官方摘要)—— `remote.go:172-207`
/// `parseReleasesBody` 的逐字翻译,用来钉"百工的列表今天比 hanxi 宽 48 条"这件事。
pub fn hanxi_list_gate(tag: &str, assets: &[Asset]) -> bool {
    let Some(a) = assets.iter().find(|a| asset_exact(tag, &a.name)) else {
        return false;
    };
    tag_is_hosted(tag) && has_official_sha256(a.digest.as_deref())
}

/// 稳定档头(= hanxi `check_update.go:33-38` 的"首个非预发布"):列表已按版本降序排好时,
/// 取第一个 `!pre`。**不是"取表头"** —— 实测 4.1.0 是预发布且恰在列表下边界,
/// 若把"取表头"当实现会在只剩 4.1.0 一条时点亮一个不该亮的更新提示。
pub fn stable_head<'a>(versions: impl Iterator<Item = &'a VersionRow<'a>>) -> Option<&'a str> {
    versions
        .filter(|r| !r.pre_release)
        .map(|r| r.version)
        .next()
}

/// 列表行投影(只为 [`stable_head`] 的判据服务,不带任何 IO)。
pub struct VersionRow<'a> {
    pub version: &'a str,
    pub pre_release: bool,
}

/// 落位根的绝对路径会不会与最长条目名相加撞 MAX_PATH(见 [`MAX_PATH_SLACK`])。
/// 这是"什么时候真的需要 `\\?\`"的算术,不是猜测:超过即危险档。
pub fn root_risks_max_path(root_len: usize, longest_entry: usize) -> bool {
    root_len.saturating_add(longest_entry) > MAX_PATH_LIMIT
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tag_shape_matches_hanxi_regex() {
        for ok in ["4.6.0", "4.5.0", "4.1.0", "0.1.6", "3.7.3"] {
            assert!(tag_is_hosted(ok), "{ok} 该在托管形状内");
        }
        for no in [
            "latest", "v0.1.5", "0.3.6.1", "0.2.3.1", "4.6.0-2", "", "4.6.",
        ] {
            assert!(!tag_is_hosted(no), "{no} 该被形状闸挡掉");
        }
    }

    #[test]
    fn digest_gate_needs_full_sha256_hex() {
        assert!(has_official_sha256(Some(&format!(
            "sha256:{}",
            "a".repeat(64)
        ))));
        assert!(has_official_sha256(Some(&"b".repeat(64))), "裸 64 hex 同档");
        assert!(
            !has_official_sha256(None),
            "缺失即出局(hanxi remote.go:190-194)"
        );
        assert!(!has_official_sha256(Some("sha1:abc")));
        assert!(!has_official_sha256(Some("sha256:short")));
    }
}
