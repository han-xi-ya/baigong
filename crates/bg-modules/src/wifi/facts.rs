//! wifi(已保存 WiFi 配置只读查询)的取证常量表 —— 每条都是一个 `文件:行` 的离散事实,
//! `spec.rs` 与判据只读这里,不在别处抄第二份(单源纪律同 `portkill/facts.rs`)。
//!
//! **实证基线(2026-12-07 重跑,不引旧读数)**:
//! - 一手代码:`../hanxi/internal/modules/wifi/` 四件全文读尽(`module.go` 74 行、
//!   `service.go` 41 行、`netsh.go` 78 行、`models.go` 7 行)与
//!   `../hanxi/internal/app/catalog.go:619-628`(登记形制);
//! - 上游能力本机实测(2026-12-07,同一分钟两查):`netsh wlan show interfaces` →
//!   1 接口 WLAN(Intel Wi-Fi 6 AX201,state disconnected,radio Software Off);
//!   `netsh wlan show profiles` → 寒夕 / CU_j5dD_5G 两份;
//!   `netsh wlan show profile name=寒夕 key=clear` → Authentication WPA2-Personal、
//!   Security key Present、Key Content 有值(汇报里已遮罩);
//!   重定向字节取证:英文标签 + UTF-8 的中文 SSID(`寒夕` = `e5 af 92 e5 a4 95`),
//!   ⇒ 解码走 UTF-8/UTF-16/CP_ACP 三级(取数件头注);
//! - 前端取证:`../hanxi/frontend/src/views/WifiView.vue` `onMounted` 即查(`:110-111`)、
//!   复制密码是显式钮(`:106-107`)、二维码钮(`:77-78`,百工本家不引入,见 `SCOPE_NOTE`)、
//!   哨兵串「未设置密码或无法读取」(`:21`,与 `netsh.go:32` 同值 —— 折叠档,见分歧 2)。

// ───────────────────────────── 旧仓身份(逐字) ─────────────────────────────

/// hanxi `module.go:13` `const ID = "wifi"`(同时是通知/事件的 moduleID;`catalog.go:619` 同值)。
pub const HANXI_ID: &str = "wifi";
/// hanxi `module.go:35` 与 `catalog.go:620` 同值「WiFi 密码」(两证)。
pub const HANXI_NAME: &str = "WiFi 密码";
/// hanxi `catalog.go:621` 与 `module.go:37` 同值的原句(两证)。**无「。/；/：」可裁,
/// 整句即成品**(尾部也没有括号附注)⇒ 百工 ENTRY.description 逐字直录,零偏离。
/// 句子里的「明文密码」三个字是**内容事实**(这页看的就是密码),不是"屏上默认明文"的
/// 宣称 —— 呈现档以红线为准(默认遮罩),这条与 D48③ 的关系见 [`D48_DISCIPLINE`]。
pub const HANXI_DESCRIPTION: &str = "查看本机已保存的 Wi-Fi 网络明文密码";
/// hanxi `module.go:36` 模块自身代码版本(本家没有上游二进制,这不是上游版本)。
pub const HANXI_MODULE_VERSION: &str = "0.1.0";
/// hanxi `catalog.go:623` `DeliveryBuiltinLogical`(与 sysinfo `:551`、portkill `:397` 同式)。
pub const HANXI_DELIVERY: &str = "内建逻辑件（代码随百工宿主发布，无上游二进制）";

/// hanxi `module.go:46-52` Nav 一枚入口:Title「WiFi 密码」(module.go:47)、
/// Route `/ext/wifi`、Icon `i:wifi`(module.go:49)、SectionExt、Order `45`(module.go:51)、
/// Group Network(module.go:52;`catalog.go:622` Category "network" 两证同组)。
pub const NAV_ID: &str = "wifi";
pub const NAV_TITLE: &str = "WiFi 密码";
pub const NAV_ROUTE: &str = "/ext/wifi";
pub const NAV_ORDER: u8 = 45;
/// hanxi `module.go:49` Icon。**已知缺口登记(2026-12-07 实测)**:矢量字形池
/// (`ui/` 全树 grep `wifi` **零命中**,对照 `button.slint:341` 的 `cpu` 在册)——
/// `i:wifi` 不在池里,不硬加、不改值,屏上今天走目录回落(主会话裁补字形或承认回落)。
pub const NAV_ICON: &str = "i:wifi";
/// 图标缺口的判据用串(值与上注同源)。
pub const ICON_TRACK_GAP: &str = "wifi 字形不在百工矢量字形池（ui/ 全树 grep 零命中）：目录记 i:wifi 屏上今天回落 —— 补字形或承认回落,二选一待裁";

/// hanxi `module.go:71-72` `IsInitialized()` 恒真(OnInit 无副作用)⇒ 本家零清理面。
pub const ALWAYS_READY: bool = true;

// ───────────────────────────── 取数面(旧仓两条命令,零第三条) ─────────────────────────────

/// hanxi `netsh.go:41` 名单命令与 `:63-64` 密码命令 —— 全包 grep 就这两条,
/// **没有任何 `set/delete/add/connect/disconnect` 形状**(红线 1 的旧仓侧证据)。
pub const NETSH_COMMANDS: &[&str] = &[
    "netsh wlan show profiles",
    "netsh wlan show profile name=<SSID> key=clear",
];
/// hanxi `netsh.go:12-16` 的静默启动(HideWindow + CREATE_NO_WINDOW=0x08000000,
/// `:10`)—— 百工 `bg_win32::wifi::query_profiles` 同旗同形制(std CommandExt 版)。
pub const NETSH_SILENT: &str =
    "CREATE_NO_WINDOW 0x08000000（netsh.go:10/:14-16 同值同义：不弹黑框）";
/// 双语标记表出处:名单行 `netsh.go:48`、密码行 `netsh.go:70`(取数件的常量表逐字取自此)。
pub const NETSH_MARKERS: &str = "双语标记：netsh.go:48「所有用户配置文件/User Profile/All User Profile」+ :70「关键内容/Key Content」";

/// hanxi `service.go:16` 原注:「创建无状态查询服务(每次调用即时执行 netsh,**不缓存明文密码**)」
/// ⇒ 红线 4 的旧仓证:百工同样零跨调用状态,两次查询 = 两次真读
/// (判据 `two_queries_are_two_real_reads`)。
pub const NO_CACHE: &str = "无缓存：每次查询现跑 netsh（hanxi service.go:16 原注「每次调用即时执行 netsh，不缓存明文密码」）";

// ───────────────────────────── 结果形状(字段表与档位键单源) ─────────────────────────────

/// 旧仓实体模型(hanxi `models.go:4-7` `Profile` 两字段 SSID/Password)。百工的行视图
/// 在它基础上**加档不减义**:密码从"一个串(读不出时被折成哨兵)"拆成
/// `keyTier`(五档)+ `keySays`(档位话术)+ `password`(仅 present 档在场)。
pub const HANXI_FIELDS: &[&str] = &["ssid", "password"];
/// 对外字段表(顺序即屏上列序;`security` 是 `show profile` 输出里的 Authentication 行,
/// hanxi 前端展示但没进它的 Profile 模型 —— 百工侧作为行事实带上,取证 `netsh.go` 未解析该
/// 行,属**百工新增**,不冒充旧仓字段)。
pub const ROW_FIELDS: &[&str] = &["ssid", "security", "keyTier", "password", "keySays"];
/// 结果档位键(单源 `bg_win32::wifi::Outcome::verdict` 的投影;红线 2 的四件事里
/// 三件住在这里,第四件「子进程起不来」走 Err 侧上抛,互不折叠)。
pub const VERDICT_KEYS: &[&str] = &["saved", "vacant", "no-interface", "unreadable"];
/// 行级密码档(单源 `bg_win32::wifi::KeyState::tier`;`absent`(确无)与 `unreadable`(读不出)
/// 与 `protected`(提权缺口)永不互换 —— 对旧仓分歧 2 的类型化)。
pub const KEY_TIER_KEYS: &[&str] = &["present", "absent", "protected", "unreadable", "refused"];
/// 遮罩档号(`ui/ui_lib/slint/components/native-report.slint:37` tone 四档里的 3;
/// 屏显遮罩算式在 `:65-67`,a11y 名同样遮罩 `:430`,copy 走原文 `:123`)。
pub const MASK_TONE: i32 = 3;

/// 四档话术的诚实性总纲(红线 2;判据 `the_four_states_never_collapse_into_each_other`)。
pub const TRUTH_DISCIPLINE: &str = "「成功 0 个」「子进程起不来」「解析读不出」「这台没无线网卡」是四件不同的事：四套说法,谁也不进谁的档";

// ───────────────────────────── 隐私与呈现(红线 3 的成文处) ─────────────────────────────

/// 屏上呈现档:明文密钥**默认遮罩**(NativeReport tone==3 档,屏显/a11y 双遮),
/// 看原文必须是显式动作(copy_value 通道)。
pub const SCREEN_MASK: &str =
    "屏上密码行默认遮罩（tone==3）：明文只在「复制该格」显式动作里出境，屏显与读屏通道都不给原文";
/// 日志投影档:日志只喂 `bg_win32::wifi::Profile::safe_log_line`
/// (SSID + 安全档 + 密码**档位词**,密钥原文永不进)。判据在取数件
/// `bg-win32/tests/wifi.rs::safe_log_line_and_display_carry_no_key`。
pub const LOG_PROJECTION: &str =
    "日志只喂 safe_log_line（SSID/安全档/密码档位词）；密钥原文不进日志也不进 Display";
/// D48③ 与本家的关系(任务书点名要写清的一条):D48③ 说的是**存储**口径(百工自己的
/// 密码/凭据怎么存),不是**呈现**口径 —— 已保存 WiFi 密码是"机器里本来就有明文可读"的
/// 内容,屏上默认必须遮罩(tone==3),日志里不许出现原文。两条通道各走各的
/// (纪律同 `nettab::Occupant::safe_log_line` 的"屏与日志分家")。
pub const D48_DISCIPLINE: &str =
    "D48③=存储口径 ≠ 屏上可明文：本家屏上默认遮罩档(tone==3)，日志通道零密钥原文，两条通道各走各的";

/// 本家不引入的旧仓前端两钮(登记,免得后批"顺手补上"越过只读边界):
/// 二维码生成(`WifiView.vue:36-50/77-78`,把 SSID+密码编进 `WIFI:` 串)与复制密码
/// (`:106-107`)。百工侧对应物只有 NativeReport 的 copy_value 显式动作(§4 通道);
/// 二维码是**呈现层外带**功能,不属本家只读查询面。
pub const SCOPE_NOTE: &str = "旧仓前端的二维码/复制两钮不进本家：复制走 NativeReport 显式 copy 通道，二维码属呈现外带（另批另裁）";

// ───────────────────────────── 接线状态与现成件 ─────────────────────────────

/// 本家还缺的接线件(`wifi.query` 未接线时如实回 Err 带清单,不产假结果;
/// 屏上"没接好"与"这台没网卡"永远是两句话)。
pub const WIRING_ITEMS: &[&str] = &[
    "取数件 bg_win32::wifi::query_profiles（本批实装，离线 20 条 + 真机只读判据在 tests/wifi.rs）",
    "装配根适配器（照 bootstrap::NettabProbe 形制：Outcome→ReportView 投影 + WifiError→String 透传，主会话代接）",
    "host_view::native_page 的 \"wifi\" 一条 + pump.rs 的 project_wifi 投影（R 编号条目见交付汇报）",
];
/// 引擎侧现成件(核对过签名与判据,不含"看着像"):
pub const ENGINE_READY: &[&str] = &[
    "bg_win32::wifi::query_profiles(四档 Outcome + WifiError::Spawn/Unsupported,零状态零缓存)",
    "bg_win32::wifi::Profile::safe_log_line(日志安全投影,无密钥;Display 同形)",
    "bg_win32::wifi::decode_output(UTF-8/UTF-16/CP_ACP 三级解码,netsh 重定向字节实测)",
    "bg_win32::wifi::classify_profiles/parse_ssids/parse_profile/ssid_arg_allowed(纯解析层,表驱动判据)",
];
