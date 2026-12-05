//! ccswitch(CC Switch 供应商切换工具)的方言判据 —— **全是纯函数与冻结事实,
//! 零 IO、零进程、零网络**(档案 #32:判据必须能在没有上游的机器上复跑)。
//!
//! 为什么这些不进 Spec:声明面只会说"挑哪个包、怎么起、怎么停",而本模块有五条
//! **判定逻辑 / 事实表**装不进字段 ——
//! ① 上游 tag 与资产名的双闸(hanxi 的精确名 + 后缀兜底两遍筛,引擎只有一遍 glob);
//! ② 单实例三件套的名字派生(`{identifier}-sim/-sic/-siw`,且**没有** `Global\` 前缀);
//! ③ 空闲退出的三因子判据(在跑 ∧ 非外部 ∧ 主窗不在场 ∧ 闲够 180s);
//! ④ 供应商切换到底改哪些文件、上游怎么备份(决定"百工不许自称切换成功"的依据);
//! ⑤ 交付形态与运行前置的实证结论(便携 zip 可装;需要的是 WebView2,**不是** node/npm)。
//!
//! 本文件被 `tests/ccswitch_spec.rs` 以 `#[path]` 直接编进测试 crate(ccswitch 的
//! `pub mod ccswitch;` 注册行由主会话代加),因此**这里不许出现 `crate::` 路径**;
//! 需要 spec 取值时用 `super::spec`(真实 crate 里 `super` = `crate::ccswitch`,
//! 测试 crate 里 = 测试根,两边都是同名兄弟模块 —— bcu 同法)。

use bg_artifact::fetch::Asset;

// ── 身份与落位常量(逐条一手出处)──────────────────────────────────────

/// 上游 Tauri identifier。一手实证(2026-12-06 Contents API 取 `src-tauri/tauri.conf.json`
/// @ tag v4.0.48):`:5` `"identifier": "com.ccswitch.desktop"`。
/// 下面三枚单实例名全部由它派生,**不是**手抄 hanxi 的字面量。
pub const UPSTREAM_IDENTIFIER: &str = "com.ccswitch.desktop";

/// 单实例互斥体名 = `{identifier}-sim`。一手实证:上游依赖 `tauri-plugin-single-instance = "2"`
/// (`src-tauri/Cargo.toml:102`),插件 Windows 实现 `plugins/single-instance/src/platform_impl/windows.rs:90`
/// `let mutex_name = encode_wide(format!("{id}-sim"));` + `:93` `CreateMutexW(null, true, mutex_name)`;
/// 二手实证:hanxi `ccswitch/instance/probe_windows.go:17` 同值 + 原注「真机验证过的 markeron 同款语义」。
/// **命名域是会话内而非全局**:`format!("{id}-sim")` 不带 `Global\`/`Local\` 前缀
/// (同文件 `:88-90` 三枚名皆然),`CreateMutexW` 对无域前缀的名按当前会话解析 ⇒
/// 百工侧 `Quirks::SINGLE_INSTANCE_GLOBAL` **不许置位**(与 bcu 的 `Global\BCU-singleinstance`
/// 不同族;判据钉在 `tests/ccswitch_spec.rs::mutex_is_session_scoped_so_global_bit_stays_clear`)。
pub const SINGLE_INSTANCE_MUTEX: &str = "com.ccswitch.desktop-sim";

/// 单实例**消息窗口**的类名 = `{identifier}-sic`(插件 windows.rs:88;hanxi
/// `instance/close_windows.go:19`)。刻意叫"消息窗":它是插件自建的对用户不可见的钩子窗,
/// **不是**主窗口 —— 百工侧 `process.window_class` 填它的唯一理由是"优雅退出投递目标",
/// 见 [`MAIN_WINDOW_TITLE`] 一侧的说明。
pub const SINGLE_INSTANCE_CLASS: &str = "com.ccswitch.desktop-sic";

/// 同一枚消息窗的窗口名 = `{identifier}-siw`(插件 windows.rs:89;hanxi `close_windows.go:20`)。
/// hanxi 的 `FindWindowW` 同时传类名与窗名两道判据(`close_windows.go:44-49`),再复核
/// `GetWindowThreadProcessId == 自有 PID`(`:53-57`,原注「类名/窗名是全局唯一…FindWindowW
/// 本身**不带归属过滤**:机主手动启动的 CC Switch 同样持有这个名字的窗口」)。
/// 百工执行面 `bg_win32::window::graceful_close_by_class(class, pid, …)` 取的是
/// "类名 + 自有 PID"两道(标题不参与),等价收紧在 PID 一侧 —— 差异如实记在这里,
/// 不额外往 Spec 塞第二个窗口名(声明面没有"消息窗标题"这一位)。
pub const SINGLE_INSTANCE_WINDOW: &str = "com.ccswitch.desktop-siw";

/// 主窗口标题恒为空串:一手实证 `src-tauri/tauri.conf.json:12-15`(v4.0.48)的 windows[0]
/// = `{ "label": "main", "title": "", "titleBarStyle": "Overlay", "visible": false }`。
/// ⇒ 百工侧 `process.window_title_like` **必须留 None**:拿"标题模糊"去寻这扇窗永远不会命中
/// (引擎侧的按窗寻址判据是「可见 + 标题非空」,空标题天然出局,见 bg-win32::window 的
/// `pid_windows`/`focusable_only`)。
pub const MAIN_WINDOW_TITLE: &str = "";

/// 主窗口**建出来时不可见**:`tauri.conf.json:15` `"visible": false`(上游把首屏交给 JS 决定),
/// 另有"关窗驻托盘"的上游设置
/// (`docs/user-manual/zh/5-faq/5.1-config-files.md:66-67` 的 settings.json 样例
/// `showInTray` / `minimizeToTrayOnClose`)。后果:托管实例可以"进程在、窗不在",
/// 百工今天的唤窗执行面是 `bg-process::Guard::activate` → `bg_win32::window::focus_for_pid`
/// (判据「可见 + 标题非空」),驻托盘/轻量模式场**必然唤不动**;hanxi 的唤窗通道是
/// 无参二次拉起让插件回调 `reveal_main_window`(上游 `src-tauri/src/lib.rs:470-473`、`:515-524`)
/// ⇒ `Messenger::SecondInstance` 在装配根零消费点(实测 `grep -rn "SecondInstance"
/// crates/bg-app/src crates/bg-process/src` 只命中 `WinCommand` 档),故 `open_window`
/// 能力位留 `Unwired`。本位取值 **false** 就是"上游把主窗建成不可见"这件事本身。
pub const MAIN_WINDOW_VISIBLE_AT_START: bool = false;

/// 版本树目录前缀。hanxi `ccswitch/version/manager.go:26-30`:`treeEntryName = "ccswitch"`、
/// `dirPrefix = treeEntryName + "_"`,原注记历史布局实测 `ccswitch_3.20.0` /
/// `ccswitch_imported-<时间戳>`;百工侧目录名唯一出处是 `bg_artifact::tree::installed_dir_name`
/// (= `tree_prefix` + 版本原文),与之逐字同形。
pub const TREE_PREFIX: &str = "ccswitch_";

/// 落位主程序名。一手实证(2026-12-06):上游发布脚本 `.github/workflows/release.yml:243、246-247`
/// 的 exe 候选全为 `…/release/cc-switch.exe`,且 `src-tauri/wix/per-user-main.wxs:56、58` 的
/// `CloseApplication Target="cc-switch.exe"` 同值;hanxi `version/manager.go:23` 同值。
/// **注意上游文档自相矛盾**:`docs/user-manual/zh/1-getting-started/1.2-installation.md:71`
/// 写的是「运行 `CC-Switch.exe`」(首字母大写),而打包出来的文件名是小写 —— Windows 大小写
/// 不敏感,按**打包脚本**为准(与 wix 的进程名判据同值)。
pub const EXE_NAME: &str = "cc-switch.exe";

/// 绿色版标记文件名。一手实证:`release.yml:255-268` 在打包目录里**由上游自己写出**
/// `portable.ini`(内容 `# CC Switch portable build marker` + `portable=true`),
/// 然后 `:269-270` `Compress-Archive -Path "$portableDir/*"` 打成便携 zip ⇒ 便携包里
/// 恒有这一枚,且 zip 条目是**平铺根**(路径以 `/*` 展开,没有包装目录)。
/// 它的语义也是一手实证:`src-tauri/src/app_update.rs:58-62` 原文「便携版:可执行文件旁边有
/// `portable.ini`。便携版没有安装器,只能去下载页手动换」+ `:78` `!is_portable() && …`
/// ⇒ **在场即禁用内置 Updater**;hanxi 据此把它当安装完整性判据(`manager.go:106-110、318-327`,
/// 原注「缺失则内置 Updater 处于启用态,托管后可能被其自动更新干扰,视为安装损坏」)。
pub const PORTABLE_MARK: &str = "portable.ini";

/// 上游数据目录名(用户主目录下)。hanxi `service.go:35-36` 原注「provider 配置、备份恒在
/// ~/.cc-switch(导入区注释实证,跨版本共享不迁移)」+ `:453-459` `userConfigDir()` 用
/// `os.UserHomeDir()` 拼接;上游一手实证
/// `docs/user-manual/zh/5-faq/5.1-config-files.md:7-9`「默认位置:`~/.cc-switch/`」。
pub const DATA_DIR_NAME: &str = ".cc-switch";

/// 上游仓库页。hanxi `version/remote.go:55` `RepoURL()`;2026-12-06 实测
/// `api.github.com/repos/farion1231/cc-switch` → HTTP 200(159318 stars、非 archived)。
pub const REPO_URL: &str = "https://github.com/farion1231/cc-switch";

/// 主资产 glob。引擎唯一执行面是 `bg_artifact::spec::AssetRule::pick`
/// (大小写不敏感 glob ∧ 版本号必须出现在资产名里)。
/// **为什么中间留 `*` 而不是写死 `cc-switch-v*-windows-portable.zip`**:实测 v4.0.48 的
/// x64 便携包名就是 `CC-Switch-v4.0.48-Windows-Portable.zip`,而 8 条早期 release 发的是
/// **无版本段**的 `CC-Switch-Windows-Portable.zip`(v3.4.0 等)—— 那一档必须被拒,
/// 拒它靠的是 pick 的版本号闸而不是 glob(见 `tests/ccswitch_spec.rs` 的形制表)。
/// 尾段 `-windows-portable.zip` 锚定后缀,天然排除 arm64 变体
/// (`…-windows-arm64-portable.zip` 以 `-arm64-portable.zip` 结尾)、msi、`.msi.sig`、
/// `latest.json`(内置更新器的清单,6KB JSON,把它当包装上去就是"装了一页 JSON")。
pub const PORTABLE_PATTERN: &str = "cc-switch-*-windows-portable.zip";

// ── 节奏常数(hanxi 侧的时长,声明面装不下的那部分记在这里)──────────────

/// 冷启动就绪上限 20s:hanxi `ccswitch/service.go:29` `readyTimeout = 20 * time.Second`
/// 原注「冷启动就绪上限(单实例互斥体出现)」,消费点 `service.go:517` `WaitReady(readyTimeout)`,
/// 超时话术 `:522`「等待 CC Switch 就绪超时(20 秒),请确认已安装 WebView2 Runtime」。
/// **为什么不进 `ReadyProbe`**:因子是"命名互斥体在场"(`instance/probe_windows.go:26-34`
/// `OpenMutex(SYNCHRONIZE,…)`),而 `ReadyProbe` 只有进程名/端口两种因子
/// (`bg_artifact::spec::ProcessRule::ready_probe` 字段注「互斥体单因子…本结构装不下」),
/// 与 openidea/bcu/rufus 同档:句柄名进 `process.mutex`,时长留这一位。
pub const READY_TIMEOUT_MS: u64 = 20_000;

/// 优雅退出宽限 2s:hanxi `ccswitch/instance/instance.go:26-29` `closeGracePeriod = 2 * time.Second`
/// 原注「覆盖"驻留托盘"设置场(WM_CLOSE 只藏窗不退进程)」。恰为百工引擎默认档
/// (`bg-process::guard::GRACEFUL_QUIT_MS`,档位谱见 `bg_artifact::spec::ProcessRule::grace_ms`
/// 字段注,清单点名 ccswitch:29)⇒ **spec 里 `grace_ms` 留 None,不在这里自钉第二常数**;
/// 本位的用途是"实测值与默认档相等"这件事有处可查,不是给装配根当输入。
pub const CLOSE_GRACE_MS: u64 = 2_000;

/// 外部实例感知轮询 5s:hanxi `service.go:30` `watchInterval = 5 * time.Second`,
/// 消费点 `service.go:110-121`(每拍 `engine.RefreshExternal()`,只校正静止态)。
pub const EXTERNAL_WATCH_INTERVAL_MS: u64 = 5_000;

/// 空闲自动退出阈值 180s:hanxi `service.go:32` `idleQuitAfter = 3 * time.Minute`,
/// 判据 `service.go:165-172`。这是家族里**唯一有阈值档的在用模块**(spec.rs 的
/// `IdlePolicy::After` 字段注同口径),故 `spec.idle_policy` 填 `After(180)`。
pub const IDLE_QUIT_AFTER_SECS: u64 = 180;

/// 空闲巡检节拍 30s:hanxi `service.go:33` `idleCheckTick = 30 * time.Second`
/// (消费点 `service.go:123-134`,与外部感知共用 `watchStop` 生命周期)。
/// **阈值不是节拍**:180s 是"闲多久退",30s 是"多久看一次";百工侧两个数都进不了 Spec
/// (`IdlePolicy::After(secs)` 只有一个位),巡检循环归后续 ServiceGuard 波消费。
pub const IDLE_CHECK_TICK_SECS: u64 = 30;

/// 「随百工退出」开关默认值 false = 独立运行:hanxi `store.go:17、:26`
/// (`followOnExit: false`,原注「默认 false:独立运行,不随 Hanxi 退出;true:随 Hanxi 退出一起关闭」),
/// 消费点 `service.go:514` `Detached: !s.store.GetFollowOnExit()`、`:572-574`。
pub const FOLLOW_ON_EXIT_DEFAULT: bool = false;

/// 上游安装事务的步骤表:hanxi `service.go:200` `var ccswitchInstallSteps = []string{"download","unpack","place"}`,
/// 经 `ops.BeginTxnWithLifecycle` 落 journal(`:254-255`),原文纪律「journal 先落盘再副作用」。
/// 可取消段 = 这三步(取消收口话术 `:276`「托管操作已取消」,落 `operation-cancelled`);
/// **不可取消段**在 `version/manager.go:264` `tree.Commit`(staging 原子 rename + 写账本),
/// 那一步跨过去就是"已经装上了",只能按落位结果如实报账。
pub const INSTALL_STEPS: [&str; 3] = ["download", "unpack", "place"];

// ── 2026-12-06 上游实测的冻结读数(GitHub API,未下载任何包文件)──────────

/// 实测 release 总数:`releases?per_page=100` 第一页 100 条 + 第二页 4 条 = **104 条**;
/// 首页响应体 **4,740,441 字节 ≈ 4.52 MiB**(curl 原样读数)。
/// 对照 hanxi `version/remote.go:28-33` 的治理:它刻意从 per_page=40 起(原注「60 条实测响应约
/// 3.4 MB 距 8 MiB 上限余量仅 2.4×」),超限降 per_page=10;上限 `maxFeedBytes = 8 << 20`(`:52`)
/// 且用 limit+1 截断识别(`:160-169`)。
/// ⇒ **百工引擎现状两条都缺**:`fetch.rs:222` 恒 `per_page=100`, `get_bytes`(`fetch.rs:1577-1587`)
/// 是 `read_to_end` 无上限。余量今天还有 1.7×(8 MiB ÷ 4.52 MiB),但每版约 +45 KB 单调增长,
/// 且没有"超限降页"这一档可声明 —— 缺口列入汇报,不在 spec 里硬凑字段。
pub const MEASURED_RELEASE_ROWS: usize = 104;
/// 首页(per_page=100)响应体字节数实测值。
pub const MEASURED_PAGE1_BYTES: u64 = 4_740_441;
/// hanxi 侧的响应体上限(百工引擎无对应位,记在这里当对照基线)。
pub const HANXI_MAX_FEED_BYTES: u64 = 8 << 20;

/// 实测「过完 hanxi 三闸(draft/tag 形状/便携资产/官方摘要)后入列」的条数 = **92**;
/// 其中 `prerelease=true` 但 tag 形状合规的有 **4** 条(v4.0.0/v4.0.1/v4.0.2/v4.0.3),
/// 它们是 `RadarPolicy::StableOnly` 今天真实存在的淘汰对象(见 [`stable_head`])。
pub const MEASURED_LISTABLE_ROWS: usize = 92;
/// 入列条目里 `prerelease=true` 的条数(实测 2026-12-06)。
pub const MEASURED_LISTABLE_PRERELEASES: usize = 4;
/// 实测 tag 形状不合规(`^v\d+\.\d+\.\d+$` 之外)的条数:3 条 `v3.9.0-1/2/3`。
/// **已知差异**:百工引擎 `parse_releases_body`(`fetch.rs:270-298`)只过 `draft`,没有 tag
/// 形状闸,而这 3 条**自带** `CC-Switch-v3.9.0-N-Windows-Portable.zip`(实测)⇒ 百工的版本表
/// 会多出这三条预发布行。声明面没有"tag 正则"这一位(`min_version` 是功能下限不是形状闸,
/// 拿它挡 v3.x 会误伤整条 3.x 线)⇒ 差异如实登记在汇报,不在 spec 里冒充已有闸。
pub const MEASURED_MALFORMED_TAG_ROWS: usize = 3;
/// 实测**没有** x64 便携 zip 的 release 条数(9 条:v3.4.0/v3.3.1/v3.3.0/v3.2.0/v3.1.2/
/// v3.1.1/v3.1.0/v3.0.1/v2.0.3)—— hanxi 在列表层直接丢弃(`remote.go:239-242`),
/// 百工侧靠 pick 落空(同样不进可下载集),两家用不同机制得到同一结果。
pub const MEASURED_ROWS_WITHOUT_PORTABLE: usize = 9;
/// 实测 95 枚 x64 便携 zip **全部**带 `sha256:<64hex>` 官方 digest(0 枚缺失)。
/// 与 rufus(digest 只覆盖最近 9 版)相反:本家不需要拿 `min_version` 或降级展示去补摘要洞,
/// hanxi 的「无摘要不入列表」硬闸(`remote.go:243-248`)在百工的降级展示档下今天零淘汰对象。
pub const MEASURED_PORTABLE_ASSETS: usize = 95;
pub const MEASURED_PORTABLE_ASSETS_WITHOUT_DIGEST: usize = 0;

// ── 判定逻辑 ──────────────────────────────────────────────────────────

/// hanxi 的 tag 形状闸:`version/remote.go:65-66` `plainSemverTag = ^v\d+\.\d+\.\d+$`
/// (原注「严格纯语义版本 tag（格式 vX.Y.Z），防未来非规范 tag 污染版本列表」)。
/// 无 regex 依赖的手写等价判定:小写 `v` + 恰好三段纯数字。
/// 实测淘汰对象:`v3.9.0-1`/`v3.9.0-2`/`v3.9.0-3`(带连字符的预发布补号)。
pub fn is_hosted_tag(tag: &str) -> bool {
    let Some(core) = tag.strip_prefix('v') else {
        return false;
    };
    let mut segs = 0usize;
    for seg in core.split('.') {
        if seg.is_empty() || !seg.bytes().all(|b| b.is_ascii_digit()) {
            return false;
        }
        segs += 1;
    }
    segs == 3
}

/// hanxi 的便携资产挑选规则(`version/remote.go:175-190`)的可测形态,两遍筛:
/// ① 全等小写名 `cc-switch-v<ver>-windows-portable.zip`;② 兜底 = 后缀
/// `-windows-portable.zip` ∧ 名字含版本号。返回值是命中的资产名,便于表驱动比对。
///
/// 与引擎 `AssetRule::pick` 的差别要说清:引擎只有"glob ∧ 含版本号"**一遍**,没有全等优先档。
/// 实测(2026-12-06,95 条)两遍筛与一遍 glob 的**选择结果恒等**——全等命中 95 次、兜底档
/// 单独命中 0 次 ⇒ 少一遍不影响挑包,差异登记在 `tests/ccswitch_spec.rs`。
pub fn pick_portable<'a>(assets: &'a [Asset], version: &str) -> Option<&'a Asset> {
    let ver = version.trim_start_matches('v').to_lowercase();
    let exact = format!("cc-switch-v{ver}-windows-portable.zip");
    if let Some(hit) = assets.iter().find(|a| a.name.to_lowercase() == exact) {
        return Some(hit);
    }
    assets.iter().find(|a| {
        let lower = a.name.to_lowercase();
        lower.ends_with("-windows-portable.zip") && lower.contains(&ver)
    })
}

/// 官方摘要闸(hanxi `remote.go:245-248`):digest 剥 `sha256:` 前缀后必须是 64 位 hex,
/// 否则整条 release 不入列表(原注「官方 sha256 缺失的 release 不入列表:完整性校验第一层不能缺位」)。
/// 与 `bg_artifact::releaseinfo::digest_grade` 的分工:那位是**分级展示**(Official/Weak/None),
/// 本位是 hanxi 那条**布尔硬闸**的可测形态 —— 两者都在测试里用,不许互相代替。
pub fn official_sha256(digest: Option<&str>) -> Option<&str> {
    let raw = digest?.trim();
    let hex = match raw.split_once(':') {
        // 算法名大小写不敏感(hanxi `remote.go:245` 先整体 ToLower 再剥前缀)
        Some((algo, hex)) if algo.eq_ignore_ascii_case("sha256") => hex,
        Some(_) => return None,
        None => raw,
    };
    (hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit())).then_some(hex)
}

/// 空闲退出判据(hanxi `service.go:165-172` 的纯函数形态):
/// 只在「自有实例在跑 ∧ 不是外部实例 ∧ 主窗口不在场 ∧ 空闲时长达标」时退。
/// 两条豁免的产品口径照原文注释(`:144-146`):「主窗口开着 = 用户可能正在用」;
/// 「用户侧"关窗驻托盘"（窗口隐藏）**不**豁免——无人操作 3 分钟即退出是明确需求」。
pub fn should_idle_quit(running: bool, external: bool, window_open: bool, idle_secs: u64) -> bool {
    running && !external && !window_open && idle_secs >= IDLE_QUIT_AFTER_SECS
}

/// `RadarPolicy::StableOnly` 的取头判据(hanxi `version/check_update.go:33-38`):
/// 在按新旧排序的列表里取**首个非预发布**条目的版本号;全无稳定档 → None
/// (=「无法判定」,原文「本机无托管资产、远程列表无稳定通道条目一律按"无法判定"返回 false」)。
/// 实测这 4 条 prerelease(v4.0.0~v4.0.3)夹在稳定档之间,不是表尾,所以"取首条"与"取首个稳定条"
/// 在 2026-10 那几天会给出不同答案 —— 这条判据因此不是装饰。
pub fn stable_head(rows: &[(String, bool)]) -> Option<&str> {
    rows.iter().find(|(_, pre)| !pre).map(|(v, _)| v.as_str())
}

// ── 「切换供应商」这件事的事实表(本模块最重要的一条红线)─────────────────

/// 上游"切换供应商"改写的文件(一手实证:`docs/user-manual/zh/2-providers/2.2-switch.md:112-159`,
/// 2026-12-06 Contents API @ v4.0.48)。列在这里的理由:百工的声明面**没有**任何一个动词碰它们,
/// 这张表就是"为什么没有"的证据 —— 宾语是**用户机器上第三方工具的全局配置**,不是百工的托管目录。
pub const SWITCH_TARGET_FILES: &[(&str, &str)] = &[
    ("Claude Code", "~/.claude/settings.json"),
    ("Codex", "~/.codex/config.toml"),
    ("Codex(官方登录)", "~/.codex/auth.json"),
    ("Gemini CLI", "~/.gemini/.env + ~/.gemini/settings.json"),
    ("Grok Build", "~/.grok/config.toml"),
    (
        "Claude Desktop",
        "Claude-3p/claude_desktop_config.json(3P profile)",
    ),
    (
        "CC Switch 自身状态",
        "~/.cc-switch/cc-switch.db + settings.json + live-state.json",
    ),
];

/// 上游自己的备份策略(一手实证 `docs/user-manual/zh/5-faq/5.1-config-files.md:20-24、:438-442`):
/// 第一次改写某个工具配置文件**之前**,原文件备份进 `~/.cc-switch/backups/live-first-write/`,
/// **每个文件只备份这一次**;数据库按「设置→数据→备份与恢复」的间隔(默认 24h)自动备份,
/// 覆盖类操作前也建,默认保留最近 10 份。备份归上游,**百工既不读它也不替它兜底**。
pub const UPSTREAM_FIRST_WRITE_BACKUP: &str = "~/.cc-switch/backups/live-first-write/";

/// 「生效要不要重启客户端」的上游口径(`2.2-switch.md:76-104`):Claude Code 热重载即时生效;
/// Codex / Gemini CLI / Grok Build / Claude Desktop 需彻底退出重开;路由/聚合模式需要 CC Switch
/// 常驻,**退出 CC Switch 即自动回到直连**。最后一句是百工「退出」钮的告示素材
/// (spec 的 `quit_advisory`),因为它对用户是当场可感的行为变化。
pub const RESTART_REQUIRED_NOTE: &str =
    "Claude Code 热重载即时生效;Codex / Gemini CLI / Grok Build / Claude Desktop 需重启客户端";

/// **话术红线**:切换由上游 CC Switch 自己完成,百工从不回读 `~/.cc-switch` 或工具配置,
/// 所以任何一档文案都不许出现下列"做成了"的字样(与档案 #28「没回读就不许写已切换成功」同族,
/// 也是 `ProofClass` 头注「判据未回读之前,百工没有资格宣布成功」在本家的具体化)。
/// 判据钉在 `tests/ccswitch_spec.rs::switch_claims_are_absent_everywhere`。
pub const FORBIDDEN_SWITCH_CLAIMS: &[&str] = &[
    "已切换",
    "切换成功",
    "已生效",
    "已写入配置",
    "配置已改",
    "已改写",
    "供应商已更换",
];

/// 交付形态的实证结论(逐条一手出处,判据见 `tests/ccswitch_spec.rs::delivery_form_is_a_portable_zip`):
/// - 上游 Windows x64 便携资产 = **zip 容器**,里面只有 `cc-switch.exe` + `portable.ini`
///   (`release.yml:241-272`),百工的 `InstallChannel::PortableZip` 通路原样吃得下;
/// - **不是 npm/脚本型工具**:`docs/user-manual/zh/1-getting-started/1.2-installation.md:20`
///   原文「CC Switch 本身不需要 Node.js 或其他运行环境」——node/npm 是它**所管理的工具**
///   (Claude Code/Codex CLI 等)的安装途径,与 CC Switch 自身的交付无关;
/// - 真正的运行前置是 **WebView2 Runtime**:MSI 安装器内置引导件
///   (`src-tauri/wix/per-user-main.wxs:394、:405` 的 `MicrosoftEdgeWebview2Setup.exe` /
///   `MicrosoftEdgeWebView2RuntimeInstaller.exe`),**便携 zip 里没有**(zip 里只有两枚文件);
///   hanxi 的失败话术同口径(`ccswitch/service.go:522`、`instance/instance.go:301-305`
///   「请确认已安装 WebView2 Runtime」)。百工侧今天**没有**"运行前置探测"这一档
///   (`InstallChannel` 五档里没有 script/runtime 档,`grep -rn "WebView2" crates/` 零命中),
///   所以这里**不新增通道、不硬凑字段**,只把缺的这档留在汇报里 + 就绪失败话术不许甩锅成"下载失败"。
pub const DELIVERY_FORM: &str = "portable-zip";
/// 便携 zip 里的成员(上游打包脚本实证,平铺根、无包装目录)。
pub const PORTABLE_ZIP_MEMBERS: [&str; 2] = [EXE_NAME, PORTABLE_MARK];

/// 安装版(MSI)目录里**没有**便携标记:一手实证 `per-user-main.wxs:218-220`
/// 「An MSI install can reuse a directory previously used by the portable build.
/// Remove its marker so the installed app can use the in-app updater.」+
/// `<RemoveFile Name="portable.ini" On="install"/>`。
/// 这条读数是「导入本机副本」口径的根据:hanxi 声称「安装版或绿色版均可导入」
/// (`service.go:350-352`、`frontend/src/adapters/ccswitch.ts:59`),但它的已装扫描
/// **同样**要求便携标记在场(`version/manager.go:106-110`),而导入链只在标记在场时才搬它
/// (`manager.go:388-394`)⇒ 导入一个 MSI 安装目录的结果是"目录落了、列表里看不见"的幽灵安装。
/// 百工的取舍:把这道判据**前移到导入入口**(`layout.required` 在源侧与中转侧各跑一次,
/// 见 `bg-app/src/importctl.rs` 的同口径清单),缺标记即当场拒收并把缺哪条说出口,
/// 不留隐身目录。这是有意的收紧,差异已列进汇报。
pub const MSI_INSTALL_DIR_HAS_NO_MARKER: bool = true;

/// 「打开位置」的宾语必须是目录不是文件:hanxi `service.go:424-434` 收口到
/// `windows.RevealDir`,原注「刻意不走 explorer.exe `<file>` 的"执行"语义
/// (markeron「打开安装目录」按钮的事故教训)」。百工侧同判据在装配根
/// (`bg-app::host_view` 的 `open_dir` 只吃目录),这里留出处。
pub fn explorer_open_target(path: &str) -> Result<&str, &'static str> {
    if path.trim().is_empty() {
        return Err("空串路径不许交给 explorer");
    }
    Ok(path)
}
