//! wsl(D57a ⑪ 首片:发行版列表 + 启停)的取证常量表 —— 每条都是一个
//! `文件:行` 的离散事实,`spec.rs` 与判据只读这里,不在别处抄第二份
//! (单源纪律同 `wifi/facts.rs`/`portkill/facts.rs`)。
//!
//! **实证基线(2026-12-07 深夜重跑,不引旧读数)**:
//! - 一手代码:`../hanxi/internal/modules/wsl/` 的 `distro.go`(列表 87-133、
//!   quiet 名单 137-171、白名单 264-281、单飞 282-299、终止 467-489、重启 400-448、
//!   echo 探针 384/436)、`readiness/wslcli.go`(RunWsl 17-32、解码判别 54-67、
//!   ParseDistros 101-143)与 `internal/app/catalog.go:643-653` 逐行读;
//! - 本机实测(只读命令真跑,原文进 `bg-win32/tests/wsl.rs` 样本):
//!   `wsl -l -v` → `* Debian Running 2`(UTF-16LE 无 BOM,136 字节落盘取证);
//!   `wsl -l -q` → `Debian\r\n`(**本版本无 NUL 分隔**,hanxi 双分隔口径兼容);
//!   `wsl -l -q --running` → `Debian\r\n`;`wsl --help` → 中文帮助(含
//!   `--terminate, -t <Distro>` :208 行、`--running` :190 行 —— 两动词官方在册);
//! - **未实测项(如实,见交付汇报)**:启停两命令未真跑——机主在册发行版只有 Debian
//!   一个,任务书红线禁止拿它做靶子,今晚也没有自建测试发行版(`--install`/`--import`
//!   本身越界)。命令形状与预算参数全部逐字对旧仓实证代码,不靠猜;
//! - **在册计数当晚重测(规则:引数前先重跑,档案 #41)**:本批交付时 `bg-modules`
//!   `grep -c '^pub mod ' lib.rs` = 25(在册 23 家,envcheck/lan/publicip 已随主会话
//!   入册),`bg-win32` = 30,`xtask gate` ALL OK;wsl 入册后应为 26/在册 24 家
//!   (registry.rs:380/:550 计数 23→24,R 条目原文见交付汇报)。

use crate::registry::KindTag;

// ───────────────────────────── 旧仓身份(逐字) ─────────────────────────────

/// hanxi `module.go:13` `const ID = "wsl"`(catalog.go:643 同值)。
pub const HANXI_ID: &str = "wsl";
/// hanxi `module.go:30` 与 `catalog.go:644` 同值「WSL2」(两证)。
pub const HANXI_NAME: &str = "WSL2";
/// hanxi `catalog.go:645` 与 `module.go:32` 同值的原句(两证)。**整句是旧仓全功能面**
/// (就绪体检/版本管理/控制台/端口转发/USB),百工本家只有首片三件事 ⇒ 按「：」裁
/// 前段进 ENTRY,裁剪偏离在此登记(先例:portkill「执行子句裁剪」同流程,MODULES §6.5)。
pub const HANXI_DESCRIPTION: &str = "Windows Subsystem for Linux：就绪体检、GitHub 通道诊断、官方版本管理、发行版管理控制台（六操作+克隆/导入/取证/wsl.conf/瘦身）、端口转发与 USB 直通（usbipd-win 集成，面向 WSL2 完整内核工作流）";
/// ENTRY 成品串(裁剪口径:「：」前段 + 本家首片范围注,`!= name_cn` 与含空格形态闸双过)。
pub const ENTRY_DESCRIPTION: &str = "Windows Subsystem for Linux —— 本家仅列表与启停(首片)";
/// hanxi `module.go:31` 模块自身代码版本(本家没有上游二进制,这不是上游版本)。
pub const HANXI_MODULE_VERSION: &str = "0.3.0";
/// hanxi `catalog.go:646` `DeliveryBuiltinLogical`(与 sysinfo/portkill/wifi 同式)。
pub const HANXI_DELIVERY: &str = "内建逻辑件（代码随百工宿主发布，无上游二进制）";

/// hanxi `module.go:39-47` Nav 一枚入口:ID「wsl-main」、Title「WSL2」、
/// Route `/ext/wsl`、Icon `i:terminal`(navigation.ts:313 两证)、SectionExt、
/// Order 66、Group Developer(catalog.go:647 Category "developer" 同组)。
pub const NAV_ID: &str = "wsl-main";
pub const NAV_TITLE: &str = "WSL2";
pub const NAV_ROUTE: &str = "/ext/wsl";
pub const NAV_ICON: &str = "i:terminal";
pub const NAV_ORDER: u8 = 66;
pub const NAV_CATEGORY: &str = "developer";
/// hanxi `catalog.go:648` Capabilities 含 "background-listener"(就绪流推送);
/// 百工首片**零常驻零后台**——该能力位不进 ENTRY(登记于分歧,不冒充旧仓面)。
pub const HANXI_CAPABILITIES_NOTE: &str =
    "旧仓 background-listener 属就绪流(StartReadiness),不在首片面,不声明";

/// 图标轨缺口(照 wifi `i:wifi` 先例的成文形制):`i:terminal` 在旧仓图标池在册
/// (hanxi `constants/icons.ts:47` `terminal` 路径),百工侧**原本**不在矢量字形池
/// (`button.slint:62-84` 实测无 terminal 档)。**2026-12-07 03:3x 主会话已裁"补字形"并落地**:
/// `BtnGlyph.terminal` + path 表 + `by_name` + `host_view::ICON_ATLAS` 四处同步,
/// `registry::icon_track("wsl") = "i:terminal"` ⇒ 屏上走真图,不再回落 `i:box`。
/// 本串保留在 DECL 的 `icon_gap` 位上,记的是**这条账的来龙去脉**,不是当前缺口。
pub const ICON_TRACK_GAP: &str =
    "terminal 字形缺口已闭合（2026-12-07 主会话补进 BtnGlyph/ICON_ATLAS）：屏上走真图，不再回落 i:box";

// ───────────────────────────── 命令面(本家全部 = 五式) ─────────────────────────────

/// 取数件全部命令面(单源 `bg_win32::wsl::WSL_COMMANDS`,这里只留判据用串):
/// 列表三路只读 + 启 + 停。`--set-default/--set-version/--export/--import/--unregister/
/// --manage/--mount/--shutdown` **一条都不存在**——红线 1「只认自己的账本」的机械形态
/// (旧仓同纪律:distro.go:9 原注「命令面全部为 wsl.exe 公开子命令…前端字符串绝不直接进命令」)。
pub const WSL_COMMANDS: &[&str] = &[
    "wsl -l -v",
    "wsl -l -q",
    "wsl -l -q --running",
    "wsl -d <名> --exec /bin/echo baigong-start-probe",
    "wsl --terminate <名>",
];

/// 启停锚点出处(逐字行号,判据引用):
pub const SRC_TERMINATE: &str =
    "hanxi distro.go:467-489(TerminateDistro:`--terminate` 用户态、数据无损、幂等)";
pub const SRC_START_PROBE: &str = "hanxi distro.go:376-384(OpenDistroFolder 的 `-d <名> --exec /bin/echo hanxi-start-probe` 静默拉起先例)/ :436(重启同款探针)";
pub const SRC_ALLOWED: &str =
    "hanxi distro.go:264-281(distroAllowed:`wsl -l -q` 实时名单白名单,EqualFold)";
pub const SRC_CONFIRM: &str =
    "hanxi distro.go:31/:33/:431/:449-464(10s/500ms 轮询上限与「返回≠已出名单」时序坑原注)";
pub const SRC_DECODE: &str =
    "hanxi readiness/wslcli.go:54-67(「含 NUL 且偶长」判 UTF-16LE;占比阈值法被 CJK 实测证伪)";
pub const SRC_EMPTY_OK: &str = "hanxi distro.go:89-92(「空即正常」:未装任何发行版不是错误)";

// ───────────────────────────── 结果形状(档位键单源) ─────────────────────────────

/// 列表对外档位(单源 `bg_win32::wsl::ListOutcome::verdict`):
/// 「已装且在枚举成功」/「已装零发行版」/「没装或未启用」/「读不出」——
/// 红线 4 的机器级四件事(wsl.exe 本体不存在走 Err 侧 `Spawn` 原文,是「没装」家族
/// 的第二条通道,与 not-installed 档**同一事实、不同证据**,永不与 unreadable 互换)。
pub const VERDICT_KEYS: &[&str] = &["installed", "vacant", "not-installed", "unreadable"];

/// 启停回执档位(单源 `bg_win32::wsl::ActionReceipt.stage`;
/// 词表与 says() 一一对应,方言不重写话术)。
pub const STAGE_KEYS: &[&str] = &[
    "already_running",
    "already_stopped",
    "confirmed_running",
    "confirmed_stopped",
    "issued_unconfirmed",
    "exec_failed",
    "run_timeout",
    "not_in_list",
    "name_rejected",
    "roster_unreadable",
];

/// `issued_unconfirmed` 的成文定义(红线 3 判据点名引用):
/// issued=true(请求确实发给了 wsl.exe)、confirmed=false(`--running` 名单在预算内
/// 未确认状态变化)——这一档的 says 词表**不含**「已启动/已关闭/已停止/已终止/已到位」
/// 任何完成断言(引擎判据 `unconfirmed_receipt_never_claims_closure`,方言层判据在
/// `tests/wsl_spec.rs::dialect_relay_keeps_the_honest_wording`)。
pub const IRREVERSIBLE_STAGE: &str = "issued_unconfirmed";
/// 对外字段表(列表行;键序即下发序,照 wifi ROW_FIELDS 形制)。
pub const ROW_FIELDS: &[&str] = &["name", "stateText", "version", "running", "default"];
/// 对外字段表(启停回执;issued/confirmed 两位分立 = 红线 3 的数据形状)。
pub const RECEIPT_FIELDS: &[&str] = &["stage", "issued", "confirmed", "detail", "says"];

/// 四档不互折的总纲(红线 4;判据 `the_four_states_never_collapse_into_each_other`)。
pub const TRUTH_DISCIPLINE: &str =
    "「在跑」「已停止」「这台没装或未启用」「读不出」是四件事四套话术:把「读不出」演成「没装」是 §0 头号禁句,把「已发出请求」演成「已关闭」是红线 3 禁句";

/// 只认自己账本(红线 1 成文处;判据 `no_foreign_ledger_touch`):
/// 本家五式之外零命令、零配置文件、零注册表写、零 `--set-*` 类外部状态。
pub const OWN_LEDGER: &str = "只认百工自己的账本：五式命令面之外零动作；不写 wsl 任何配置、不动 /etc/wsl.conf、不碰 --set-*、不清外部状态(DATA_MIGRATION.md:104)";

// ───────────────────────────── 接线状态与现成件 ─────────────────────────────

/// 本家还缺的接线件(`reply` 未接线时如实 Err 带清单,不产假结果;形制照
/// `wifi::facts::WIRING_ITEMS`)。
pub const WIRING_ITEMS: &[&str] = &[
    "取数件 bg_win32::wsl::list_distros/start_distro/stop_distro(本批实装;离线 24 条 + 真机只读判据在 bg-win32/tests/wsl.rs)",
    "装配根适配器(照 bootstrap::WifiProbeView 形制:ListOutcome→ListView 投影 + ActionReceipt→ReceiptView + WslError→String 透传,主会话代接)",
    "set_gate_state_root 注入(= Core.state_root;capswitch 授权档所在,主会话代接)",
    "host_view::native_page 的 \"wsl\" 一条 + pump.rs 的 wsl 投影(R 编号条目见交付汇报)",
];

/// 引擎侧现成件(核对过签名,不含"看着像"):
pub const ENGINE_READY: &[&str] = &[
    "bg_win32::wsl::list_distros(三路取数归一,四档 ListOutcome,零缓存)",
    "bg_win32::wsl::start_distro/stop_distro(白名单复核 + issued/confirmed 两位分立回执)",
    "bg_win32::wsl::decode_wsl_output(「含 NUL 且偶长」UTF-16LE 判别,wsl.exe 无 BOM 实测形)",
    "bg_win32::wsl::parse_lv/parse_quiet/normalize/classify_listing/distro_arg_allowed(纯解析层,表驱动判据)",
];

/// 能力开关档位(红线 2 成文处;判据 `gate_is_per_action_and_uncached`):
/// 2026-12-07 起是**两枚 Mutate 键**:`Capability::WslStart` / `Capability::WslStop`
/// (bg-kernel 已拆;伞键 `Wsl` 降为**墓碑** —— 盘名 `"wsl"` 保留只为让存量授权档不被连坐,
/// 它不再被任何动词 check,设置页也不为它出钮)。本家**不私造第二套键表**:启动与关闭各自
/// 独立调用 `check`(不共享结果、不缓存、每动词现读盘)。判据:
/// `gate_is_per_action_and_uncached` + `legacy_umbrella_grant_authorizes_nothing_but_keeps_the_file_legal`。
/// 「停止」确认框正文（D67 续：不可逆动作一律确认）。`\u{0}` 是发行版名的占位符，
/// 由 `view::row_actions` 用**行原文的名字**替换 —— 确认框必须指名道姓，
/// 一句"确定要停止吗"不告诉人机主正在关掉哪一个发行版。
/// 内容逐条对 `wsl --terminate` 的实际后果：发行版本身无损（再启动即回），
/// 但其中未存盘的工作会丢、连着它的终端/服务会断；这条是**百工新增文案**
/// （hanxi 那页没有这颗钮，确认框在 Vue 模板里也不是后端事实 ⇒ 不冒充旧仓措辞）。
pub const STOP_CONFIRM_BODY: &str =
    "将终止 \u{0}：这个发行版里未保存的工作会丢，连着它的终端与服务会立刻断开。\
     数据本身不会损坏 —— 再次启动即可回到原来的状态；但这一次中断无法撤回。";

pub const CAP_GATE_SPLIT_NOTE: &str = "启停两动词各自现调 capswitch::check(不共享、不缓存);Wsl 键拆分两枚属 bg-kernel(R 条目),方言层不私造键表";

/// KindTag 位(与 wifi/portkill 同判:自建轨道 Native)。
pub const KIND: KindTag = KindTag::Native;
