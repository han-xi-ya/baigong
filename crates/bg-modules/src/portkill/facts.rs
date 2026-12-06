//! portkill 的取证常量表 —— 每条都是一个 `文件:行` 的离散事实,`spec.rs` 与判据只读这里,
//! 不在别处抄第二份(单源纪律同 `bg-modules/src/sysinfo/facts.rs`)。
//!
//! **实证基线(2026-12-07 重跑,不引旧读数)**:
//! - 一手代码:`../hanxi/internal/modules/portkill/`(`module.go` 79 行全文 + `service.go` 428 行全文)
//!   与 `../hanxi/internal/platform/windows/`(`port.go` 311 行全文 + `process.go:40-100`)逐行读;
//! - **路线裁决取证(任务书第 0 步当场重测)**:
//!   - hanxi `service.go:310` 的 `exec.Command("powershell", "-NoProfile", "-NonInteractive",
//!     "-Command", script)` 在 `KillProcessElevated` 内 —— `Start-Process -Verb RunAs` 的
//!     **提权查杀**通道(执行档,第④档的事);
//!   - 同包 grep `Get-NetTCPConnection` **零命中**;
//!   - `QueryPort`(`service.go:62-147`)四路表源全走 `platform.Port().TCPTable/UDPTable`
//!     (`:78-133`),其 Windows 实现 `port.go:16-29` 直调 `GetExtendedTcpTable/GetExtendedUdpTable`
//!     (iphlpapi `NewLazyDLL`),进程件 `process.go:55-97` 是 OpenProcess/GetProcessTimes/
//!     QueryFullProcessImageNameW 三件套 —— **零 PowerShell、零子进程**;
//!   - ⇒ 任务书"A 路 PowerShell = 照旧仓"的前提被证伪:**旧仓的查询就是 iphlpapi(B 路)**,
//!     裁决与逐条代价见交付汇报;百工引擎侧落点 `bg-win32/src/nettab.rs`。
//! - 百工侧引擎现状(同日实测):`nettab.rs` 解析/取数两层 + `tests/nettab.rs` 16 条判据
//!   (含真机只读三条)全绿;主会话 2026-12-07 裁决:`bg-modules → bg-win32` **依赖边已从
//!   gate 边表删除**——方言层只交判据与形状,取数件住装配根,经注入的 `PortProbe` 接缝进来
//!   (机器可验;本家已按该形制交付,见 `mod.rs` 头注)。

// ───────────────────────────── 旧仓身份与话术出处 ─────────────────────────────

/// hanxi `module.go:15` `const ID = "portkill"`(同时是通知/事件的 moduleID)。
pub const HANXI_ID: &str = "portkill";
/// hanxi `module.go:37` 与 `catalog.go:392` Name 同值「释放端口」;
/// `Nav().Title`(`module.go:49`)第三处同值。**查询档不改家族名**(家族在第④档补全),
/// 屏上能力位一律按本档的 QUERY_VERBS 说,不预先兑现"释放"。
pub const HANXI_NAME: &str = "释放端口";
/// hanxi `module.go:38` 原句「按端口定位占用进程，复核后安全结束」——
/// 「，」后是**执行档子句**(复核=KillGate 指纹、结束=TerminateProcess),本档裁剪见
/// `spec.rs` 的 ENTRY.description 注与汇报。
pub const HANXI_DESCRIPTION: &str = "按端口定位占用进程，复核后安全结束";
/// hanxi `module.go:39` 模块自身代码版本(不是上游版本:本家没有上游)。
pub const HANXI_MODULE_VERSION: &str = "0.1.0";
/// hanxi `module.go:42` `Level: extapi.LevelBuiltin`(catalog.go:397 DeliveryBuiltinLogical
/// 同义:代码随宿主发布,无第三方件)。
pub const HANXI_DELIVERY: &str = "内建逻辑件（代码随百工宿主发布，无上游二进制）";
/// hanxi `module.go:52-54`:Section `SectionExt`、Order `40`、Group `GroupSystem`;
/// `catalog.go:395` Category "system" 三证同组。
pub const NAV_ID: &str = "portkill";
pub const NAV_TITLE: &str = "释放端口";
pub const NAV_ROUTE: &str = "/ext/portkill";
/// hanxi `module.go:51` Icon `i:x-octagon`(navigation.ts:273 同值)。**已知缺口登记
/// (主会话 2026-12-07 实测裁决)**:该字形**不在百工的矢量字形池**
/// (`ui/ui_lib/slint/components/button.slint` 实测只有 cpu 等若干枚)⇒ 目录记
/// `i:x-octagon` 屏上今天**静默回落 `i:box`** —— "写了 ≠ 能用"。缺口两案待主会话裁:
/// ① 补字形(一次性,保旧仓家族形制);② 承认回落(零成本,图标与旧仓不同)。
/// 在裁决前 `NAV_ICON` 不改值:单源如实取旧仓,回落是渲染侧的事,注释不许停在"应该能用"。
pub const NAV_ICON: &str = "i:x-octagon";
/// 图标缺口的判据用串(装配根/真机验收引用;值与上注同源)。
pub const ICON_TRACK_GAP: &str =
    "x-octagon 不在百工矢量字形池（button.slint 实测）：屏上今天回落 i:box —— 补字形或承认回落,二选一待裁";
pub const NAV_ORDER: u8 = 40;
/// hanxi `module.go:59-60` `IsInitialized()` 恒真;`:76-77` 原注「查询与查杀均为按需短任务,
/// 无常驻资源可清理」⇒ 本档零清理面。
pub const ALWAYS_READY: bool = true;

// hanxi `catalog.go:398` Entrypoints = RPC + Navigation + Search(与 sysinfo `:553` 同式)、
// `catalog.go:399` Permissions 空表、平台 windows、HostRange `*`。
// **module.go 包注里的 PermKillProcess 是执行档权限**,查询档一律不声明
// (值表与判据住 `spec.rs`,这里只留行号证据——普通注释,不冒充下一条 const 的 rustdoc)。

// ───────────────────────────── 查询面的字段与档位出处 ─────────────────────────────

/// 旧仓实体模型(hanxi `service.go:22-33` `PortOccupant` 九字段)。本表列**裁后在场**的八位:
/// `isProtected`(红线位,`:33`/`:85-88` 的 `IsProtected`)被本档裁掉——那是执行档
/// `bg_win32::terminate::DenyReason` 的输入,出现在查询面就是把"可以杀"预先请进屏
/// (任务书:执行面零声明)。其余取数与档位单源在 `bg_win32::nettab`。
pub const HANXI_FIELDS: &[&str] = &[
    "port",
    "protocol",
    "localIp",
    "state",
    "pid",
    "processName",
    "exePath",
    "startedAt",
];
/// 本档裁剪后的对外字段表(顺序即屏上列序)。
pub const QUERY_FIELDS: &[&str] = &[
    "port",
    "protocol",
    "family",
    "localIp",
    "state",
    "pid",
    "processName",
    "imagePath",
    "startedAtMs",
];
/// hanxi `service.go:128`:UDP 行的状态列落 "—"(UDP 无连接状态,不是"状态未知")。
pub const UDP_STATE_DASH: &str = "—";
/// hanxi `process.go:58-66`:pid 0 = System Idle Process、4 = System,常量直名、不开对象。
pub const RESERVED_PIDS: &[(u32, &str)] = &[(0, "System Idle Process"), (4, "System")];

// ───────────────────────────── 诚实性口径(旧仓审查批次原文) ─────────────────────────────

/// hanxi `service.go:75-82` 审查 A6 原注:「四路表源全部失败时如实报错——此前错误逐个吞成
/// continue,iphelper 服务不可用的机器上"查无占用"是假话,用户会在正被占用的端口上直接起服务」;
/// `:136-138` 全灭上抛、`:139-145` 部分失败尽力返回 + warn。⇒ 百工把 warn 抬进类型
/// (`nettab::Outcome::Partial`),判据 `vacant_and_unreadable_are_two_facts` 钉住三态不合并。
pub const TRUTH_DISCIPLINE: &str =
    "「没人占用」与「查不到」是两种事实：部分路失败的空清单不升格为空闲，全灭必须报错";
/// hanxi `port.go:42-44` 审查 A2 原注:探测失败曾被吞成"空表+无错误";二次取表膨胀时按
/// 回报大小有限重试(122,上限 `:29` = 4 次),到顶如实报错不静默降级。
pub const PROBE_DISCIPLINE: &str = "表源失败一律上抛错误码，绝不伪装成“系统无连接”";

/// **Denied 档真机补测法**(已交主会话排真机验收清单;判据面今天只钉了码映射与话术表,
/// 真机样本在单用户常态下拿不到,这是登记过的缺口不是漏测):
/// ① 造第二属主进程:在辅账号会话里起任一监听(如 `runas /user:<辅账号> python -m http.server 8090`,
/// 或切换用户登录后随便起个服务);
/// ② 主会话(普通权限)对该端口跑一次 `portkill::reply(port.query, {"port":8090})`
/// (或引擎直调 `bg_win32::nettab::query_port(8090)`);
/// ③ 验收断言:该行 `ownerTier == "denied"`、`processName` 有快照回填基名、
/// `imagePath/startedAtMs == null`、`ownerSays` 含「在场」与「权限」两词,
/// 且结果档位是 `occupied`(不是 `vacant`,也不是 `unreadable`)。
pub const REAL_DENIED_HOWTO: &str = "第二登录会话起监听 → 普通权限查该端口 → 断言 tier=denied、基名回填、路径/时刻 null、话术含在场+权限、档位仍 occupied";

/// 结果档位键(单源 `bg_win32::nettab::Outcome` 的对外投影键;`unwired` 是方言层
/// 取数件未接线的第五态,它**不是**结果,是接线状态)。
pub const VERDICT_KEYS: &[&str] = &["vacant", "occupied", "partial", "unreadable"];
/// 属主信息档位键(单源 `bg_win32::nettab::OwnerTier`;屏上话术跟着档位走,不另写)。
pub const OWNER_TIER_KEYS: &[&str] = &["full", "reserved", "denied", "gone"];

// ───────────────────────────── 隐私与日志(本档新增裁决) ─────────────────────────────

/// hanxi `service.go:349-360` recordQuery 把逐行 `%d %s %s`(PID/进程名/**ExePath**)写进
/// 统一历史 —— 完整可执行路径落盘留档。**百工查询档推翻该留档形制**:路径属机器信息,
/// 只随返回值上屏,日志/留档一律走 `bg_win32::nettab::Occupant::safe_log_line`
/// (端口/协议/状态/pid/基名,无路径无用户目录)。判据:
/// `bg-win32/tests/nettab.rs::safe_log_line_carries_no_image_path` + 本目录的投影键表。
pub const LOG_PROJECTION: &str =
    "日志只喂 safe_log_line（端口/协议/状态/pid/基名）；imagePath 只上屏、不入日志";
/// 屏上呈现路径的正当性:复核"是不是它"需要看到落点(旧仓 UI `PortKillView.vue` 同样展示
/// ExePath);**展示≠留档**,两条通道分家的判据在此与汇报。
pub const SCREEN_NEEDS_PATH: &str = "屏上要点名“是哪个程序”，路径只在返回值/渲染里出现";

// ───────────────────────────── 接线状态(2026-12-07 实测) ─────────────────────────────

/// 本档还缺的接线件(一次列齐;`port.query` 未接线时如实回缺件,不给空表。
/// **2026-12-07 主会话裁决更新**:`pub mod portkill;`/registry 计数/host_view 假目录/
/// dispatch_offline/terminate_action 过滤均已由主会话落地;`bg-modules → bg-win32`
/// **依赖边已从 gate 边表删除**(裁决:方言层只交判据与形状,取数件住装配根,经注入的
/// `Source`/`PortProbe` 接缝进来,机器可验)——**不要再提加依赖行**)。
/// **装配根读数入口(屏上"未接线"顺着这里找)**:`bg-app/src/bootstrap.rs` 的
/// `wire_native(state_root)` 一次注满 `set_probe`/`set_killer`/`set_gate_state_root`
/// 三枚(OnceLock 语义:重复注入 false),**返回本次生效数进启动日志 `native_wired`**
/// ——日志里 `native_wired=3` = 全接;小于 3 就是有人漏注,屏上缺件回执说的就是它。
pub const WIRING_ITEMS: &[&str] = &[
    "已接(装配根 bootstrap::NettabProbe,2026-12-07):bg_win32::nettab::query_port → ReportView 投影由 `bg-app/src/bootstrap.rs` 落地,`set_probe` 已注入;`bg-app/tests/native_wiring.rs` 自靶实测在场 —— 本条从欠账改记在案",
    "留档/日志接线时只喂 Occupant::safe_log_line(无路径件)——imagePath 只随返回值上屏(待装配根接留档面时执行)",
    "i:x-octagon 字形缺口裁决(见 ICON_TRACK_GAP):补字形或承认 i:box 回落(主会话已记档,待裁)",
];
/// 引擎侧现成件(核对过签名与判据,不含"看着像"):
pub const ENGINE_READY: &[&str] = &[
    "bg_win32::nettab::query_port(四路表源→Outcome 三态,含属主档位)",
    "bg_win32::nettab::parse_tcp_v4/parse_tcp_v6/parse_udp_v4/parse_udp_v6(纯解析,离线判据 16 条在案)",
    "bg_win32::nettab::OwnerTier::says(部分字段缺失档的屏上话术单源)",
    "bg_win32::nettab::Occupant::safe_log_line(日志安全投影,无路径)",
];
