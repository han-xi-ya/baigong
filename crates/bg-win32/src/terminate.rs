//! 显式、单目标的进程结束面 —— 机主要求「有外部实例运行的时候,支持强杀」的**引擎层**。
//!
//! ## 这块代码为什么可以存在(而 `Guard::stop` 那条短路不许动)
//! 既有立场没被推翻,只是**在它旁边开了一个必须指名道姓才走得通的口**:
//! - `bg_process::guard::Guard::stop` 在 `Lifecycle::External` 分档仍**直接短路 + 回
//!   [`EXTERNAL_GUIDANCE`](bg_process::guard::EXTERNAL_GUIDANCE) 指引**,不投 WM_CLOSE、不强杀
//!   (`crates/bg-process/src/guard.rs` 的 `stop` 头部 + 档案 #23);本模块**没有任何入口被
//!   `stop` 调用**,也不接受"名单"作为输入 —— 它只吃**一个用户已经点名的 pid**。
//! - 档案 #23 纪律①/hanxi `docs/TROUBLESHOOTING.md:1925` #148 打的是**"按进程名/类名广播"**
//!   与**"自动顺手杀"**:hanxi 四个模块用按名广播的 WM_CLOSE 把机主自启的 Paseo / CC Switch /
//!   Recordly / TranslucentTB 全关掉了。红线**不是**"永远不许碰外部进程",而是"不许凭名字
//!   猜谁该死"。所以本模块的入口形状是 `pid` 而非 `name`,且**不提供任何按名批量结束的函数**
//!   (要按名结束,调用方必须先自行拿到每个 pid 的身份并逐个确认)。
//! - 优雅投递复用 [`crate::window::graceful_close_by_pid`] —— 它内部已强制 `wpid == pid`
//!   归属判断(档案 #23),这套纪律在本模块里**一处不放松**。
//!
//! ## 六道硬闸(顺序即代码顺序,`terminate_inner` 逐步执行)
//! 1. **永久拒杀名单**([`KillGate`]):pid 0..=4、系统关键进程名、`System`/`Secure System`/`Registry`
//!    内核对象、百工自身进程、调用方自己 —— 命中即 `Err(Protected)`,原因指名"为什么拒"。
//! 2. **身份必须先查清**:完整可执行路径取不到 → `Err(IdentityUnavailable)`;
//!    句柄根本打不开(无权限)→ `Err(AccessDenied)`;**"拿不到信息"永远不等于"可以杀"**
//!    (对标 hanxi 提权 helper 的"读不到路径就拒杀,不盲杀":`cmd/hanxi/main.go:127-131`)。
//! 3. **动手前二次复核**(防确认框期间 PID 被复用):重新探测,路径 + 启动时刻必须与
//!    交给它的那份身份一致(容差同 hanxi `internal/platform/windows/process.go:119-125` 的 1s)。
//! 4. **默认只结束那一个进程**:子孙只**枚举并报告**,要整树得走另一个显式入口
//!    [`terminate_tree`],其回执必列实际结束的 pid 与被名单挡下的 pid。
//! 5. **优雅优先**:[`TerminateMode::GracefulThenForce`] 先按 pid 投 WM_CLOSE、宽限内等真退,
//!    超时才 `TerminateProcess`;[`TerminateMode::Immediate`] 跳过宽限,而**"跳过"这件事进审计**
//!    (`AuditRecord::skipped_grace` / `stage = ForcedImmediate`)。
//! 6. **成败都留痕**:[`audit_record`] 是纯函数,成功、拒绝、失败三种结局都能生成记录,
//!    落盘/上报由调用方负责(bg-win32 无日志依赖,`unsafe` 与判据在这里,`tracing` 在 bg-process)。
//!
//! ## 给 UI 波的契约(本轮不做界面)
//! `probe_target(pid)` → 回显 `TargetInfo`(名字/完整路径/启动时刻/父 pid/同名其它实例/子孙/
//! 顶层窗数/门禁结论)→ 用户确认 → 把**同一份 `TargetInfo`** 交回 `terminate_target` /
//! `terminate_tree` → `Result<TerminateReport, TerminateError>` → 无论成败都用
//! `audit_record(&token, actor, mode, scope, &result)` 生成审计条目。

use std::time::{Duration, SystemTime};

/// 永久拒杀名单里"系统关键进程"的基名红线(小写)与**为什么拒**。
/// **表源 = hanxi 同名同表的两处**:`internal/platform/windows/process.go:44-48`
/// (`IsProtected`)与 `cmd/hanxi/main.go:104-107`(`criticalSystemProcs`,提权 helper 用),
/// hanxi 原注"修改必须两处同步"。百工收成一张表(单点真相),并**新增** hanxi 未列的
/// 内核对象名一档(见 [`SYSTEM_OBJECT_NAMES`])。
/// `svchost.exe` 拒的理由照机主口径:**共享服务宿主**,一个实例承载数十个服务,
/// 杀掉连带影响其它用户会话,不是"某个程序的实例"。
pub(crate) const CRITICAL_PROCESS_NAMES: &[(&str, &str)] = &[
    ("csrss.exe", "客户端/服务器运行时子系统(控制台与会话承载)"),
    ("wininit.exe", "Windows 启动初始化进程(拉起 services/lsass)"),
    ("services.exe", "服务控制管理器(杀掉全机服务停摆)"),
    ("lsass.exe", "本地安全授权进程(杀掉触发系统保护性关机)"),
    ("smss.exe", "会话管理器子系统(创建系统会话)"),
    (
        "svchost.exe",
        "共享服务宿主(一个实例承载数十个服务,影响其它用户会话)",
    ),
];

/// 内核对象进程的**快照名**(无 `.exe` 基名,`PROCESSENTRY32W.szExeFile` 直给)。
/// **hanxi 未实现,百工新增**:`internal/platform/windows/process.go:36-49` 只硬编码了
/// pid 0/4,`Registry` 与 `Secure System`(VBS 安全内核)在它那儿既不在名字表也没 pid 常量,
/// 提权 helper 只靠"读不到路径"间接挡住。百工把它们写成显式条目,理由是
/// **拒杀理由要能指名"为什么拒"**,而不是回一句"身份无法确认"。
pub(crate) const SYSTEM_OBJECT_NAMES: &[(&str, &str)] = &[
    ("system", "内核进程对象(pid 4,承载卷/内存管理器)"),
    ("secure system", "VBS 安全内核子系统进程"),
    ("registry", "内核注册表对象进程"),
];

/// 百工自身镜像的基名(小写)。**hanxi 未实现(它的 `hanxi.exe` 黑名单在 MCP 层,
/// `internal/mcp/tools_portkill.go:135-141`),百工新增**:托管端与被托管端同镜像时,
/// 只比 pid 挡不住"另一个百工实例"(界面卡上的外部实例可能正是它),
/// 而杀掉另一个 GUI 实例会连带毁掉撤闸/停止的通道本身。
pub(crate) const BAIGONG_IMAGE_NAMES: &[&str] = &["baigong.exe"];

/// 优雅档的默认宽限(毫秒)。档位出处同本仓 `bg-process::guard::GRACEFUL_QUIT_MS = 2000`
/// (hanxi `internal/modules/flclash/instance/instance.go:26-29`,同档 airsnip/bcu/openidea;
/// 驻托盘档 8000 = hanxi `paseo/instance/instance.go:30`,snipaste 实证 2500)。
pub const DEFAULT_GRACE_MS: u64 = 2000;

/// 宽限期内的观察步长(毫秒),同 `bg-process::guard::GRACE_POLL_MS`。
pub(crate) const GRACE_POLL_MS: u32 = 100;

/// 强杀后的收口窗口(毫秒)与轮询步长(毫秒)。**百工新增**:
/// `TerminateProcess` 返回 ≠ 进程对象已交卷 —— 内核还在拆线程,极短窗口内
/// `GetProcessTimes` 的退出时刻仍是 0、`GetExitCodeProcess` 仍是 259(实测本机
/// 2026-12-04:cmd 靶子被 TerminateProcess 后立刻查,两档都说"还在",几十毫秒内翻否;
/// 与档案 #29 记录的是同一个终结过程)。不给它一个 settle 窗口,回执会把
/// "已经杀掉的"谎报成 survivors。hanxi 侧无此复核(`process.go:138-145` 杀完即 return)。
pub(crate) const FORCE_SETTLE_MS: u64 = 1500;
pub(crate) const FORCE_SETTLE_POLL_MS: u64 = 20;

/// 一次 grace 循环最多推进多少 tick(防"时钟不前进"的病态注入把循环钉死);
/// 超上限按宽限耗尽处理(强杀),**绝不无限等**。
pub(crate) const MAX_GRACE_TICKS: usize = 4096;

const SYNCHRONIZE: u32 = 0x0010_0000;
const PROCESS_QUERY_LIMITED: u32 = 0x1000;
const PROCESS_TERMINATE: u32 = 0x0001;
const ERROR_ACCESS_DENIED: u32 = 5;
/// 动手句柄的权限合并:TERMINATE(强杀)+ SYNCHRONIZE(等真退,不空转轮询)+
/// QUERY_LIMITED(退出时刻判据)。一次开齐 = hanxi 提权 helper 同形制
/// (`cmd/hanxi/main.go:119` 用 `PROCESS_QUERY_LIMITED_INFORMATION|PROCESS_TERMINATE`,
/// 百工多要一个 SYNCHRONIZE 是为了 grace 走等待而不是轮询)。
const TERMINATE_ACCESS: u32 = PROCESS_TERMINATE | SYNCHRONIZE | PROCESS_QUERY_LIMITED;

/// 拒杀名单命中时的**指名原因**(UI 直接把它当按钮 tooltip / 拒绝回执正文)。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub enum DenyReason {
    /// pid 0..=4:系统核心(pid 0 = System Idle Process,4 = System;1..3 一并拒,
    /// 口径取 hanxi MCP 通道的 `pid <= 4` 判定 `internal/mcp/tools_portkill.go:150-152`,
    /// 比 hanxi 平台层只判 0/4 更严 —— 百工新增)
    ReservedPid { pid: u32, name: &'static str },
    /// 命中 [`CRITICAL_PROCESS_NAMES`]
    CriticalSystem { name: String, why: &'static str },
    /// 命中 [`SYSTEM_OBJECT_NAMES`]
    SystemObject { name: String, why: &'static str },
    /// 就是调用方自己(杀自己 = 正在执行的确认动作把执行者一起带走)
    SelfProcess,
    /// 百工自身的另一个实例(基名或完整路径命中)
    BaigongInstance { detail: String },
}

impl std::fmt::Display for DenyReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DenyReason::ReservedPid { pid, name } => {
                write!(f, "pid {pid} = {name},系统核心进程,永久拒杀")
            }
            DenyReason::CriticalSystem { name, why } => {
                write!(f, "{name} 是{why},永久拒杀")
            }
            DenyReason::SystemObject { name, why } => {
                write!(f, "{name} 是{why},永久拒杀")
            }
            DenyReason::SelfProcess => {
                write!(f, "目标就是百工当前进程自己,拒杀(会打断正在执行的操作)")
            }
            DenyReason::BaigongInstance { detail } => {
                write!(f, "目标是百工自身进程({detail}),永久拒杀")
            }
        }
    }
}

/// 永久拒杀名单的判定器。
/// **self pid 与自身镜像路径由构造时取一次并冻结**(`KillGate::current()`),
/// 判定本体 [`KillGate::check`] 是纯函数 —— 单测要能拿任意假身份逐条断言名单,
/// 而不能依赖"测试进程的 exe 正好叫 baigong.exe"。
#[derive(Debug, Clone)]
pub struct KillGate {
    /// 本进程 pid
    pub self_pid: u32,
    /// 本进程完整可执行路径(小写,便于与目标路径比对);取不到则只按基名判
    pub self_image_path: Option<String>,
}

impl KillGate {
    /// 按当前进程实况建闸(百工自身 = 本进程 pid + `std::env::current_exe()`)。
    pub fn current() -> Self {
        let self_image_path = std::env::current_exe()
            .ok()
            .map(|p| p.to_string_lossy().to_lowercase());
        Self {
            self_pid: std::process::id(),
            self_image_path,
        }
    }

    /// 名单判定:`pid` + 快照映像名(可空) + 完整路径(可空)三路同查,命中即回原因。
    /// **名字取两路**(快照 `szExeFile` 与路径基名),因为受保护进程的句柄常打不开、
    /// 路径读不到,只有快照名可用;反过来路径可读而快照已过期时基名也能兜住。
    /// 保守方向:**判不了的名字不放行,但也不因"名字像"就误伤真身**(见各分支注释)。
    pub fn check(
        &self,
        pid: u32,
        snapshot_name: Option<&str>,
        image_path: Option<&str>,
    ) -> Option<DenyReason> {
        // 1) pid 硬档(最先:pid 0/4 连句柄都开不了,后面两路都是 None)
        match pid {
            0 => {
                return Some(DenyReason::ReservedPid {
                    pid,
                    name: "System Idle Process",
                })
            }
            4 => {
                return Some(DenyReason::ReservedPid {
                    pid,
                    name: "System",
                })
            }
            1..=3 => {
                return Some(DenyReason::ReservedPid {
                    pid,
                    name: "系统核心进程(pid < 4)",
                })
            }
            _ => {}
        }
        if pid == self.self_pid {
            return Some(DenyReason::SelfProcess);
        }
        // 2) 名字档:两路名字逐个过表(小写比较,与 hanxi `strings.EqualFold` 同口径)
        let mut names: Vec<String> = Vec::with_capacity(2);
        if let Some(n) = snapshot_name {
            let t = n.trim().to_lowercase();
            if !t.is_empty() {
                names.push(t);
            }
        }
        if let Some(p) = image_path {
            let base = p
                .rsplit(['\\', '/'])
                .next()
                .unwrap_or_default()
                .trim()
                .to_lowercase();
            if !base.is_empty() && !names.contains(&base) {
                names.push(base);
            }
        }
        for name in &names {
            if let Some((n, why)) = CRITICAL_PROCESS_NAMES
                .iter()
                .find(|(n, _)| *n == name.as_str())
            {
                return Some(DenyReason::CriticalSystem {
                    name: (*n).to_string(),
                    why,
                });
            }
            if let Some((n, why)) = SYSTEM_OBJECT_NAMES
                .iter()
                .find(|(n, _)| *n == name.as_str())
            {
                return Some(DenyReason::SystemObject {
                    name: (*n).to_string(),
                    why,
                });
            }
            if BAIGONG_IMAGE_NAMES.contains(&name.as_str()) {
                return Some(DenyReason::BaigongInstance {
                    detail: image_path.unwrap_or(name).to_string(),
                });
            }
        }
        // 3) 完整路径与百工自身同镜像(改名跑的另一个实例也能挡住:路径等值优先于基名)
        if let (Some(mine), Some(path)) = (self.self_image_path.as_deref(), image_path) {
            if path.eq_ignore_ascii_case(mine) {
                return Some(DenyReason::BaigongInstance {
                    detail: format!("与百工自身同镜像:{path}"),
                });
            }
        }
        None
    }
}

/// 在场档(三态,口径与 hanxi 分道:hanxi 只有"句柄开得开吗"一档,
/// `internal/platform/windows/process.go:52-54` 把"不存在"与"无权限"混成 `err != nil`,
/// 调用方一律当"已消失";百工必须把**无权限**与**已退出**分开 ——
/// 前者要提权、后者要收行,档案 #29 的 `Liveness` 同族)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum Presence {
    /// 进程对象在场且未退出
    Alive,
    /// 已退出/进程对象已回收(或快照有、句柄打不开的非无权限档)
    Gone,
    /// 判不了:`OpenProcess` 报 ERROR_ACCESS_DENIED(更高完整性级别/受保护),进程很可能仍在跑
    Denied,
    /// 进程对象在场但创建时刻不可折算(时钟异常):按在场处理,只把疑点记进 `identity_notes`
    ClockSkew,
}

/// **身份回显**:动手前给用户看的那一份,也是动手时的复核令牌。
/// 拿它当 `terminate_target` 的入参(而不是让调用方自己拼 pid)是有意的:
/// **没探测过就没法调用**,PID 复用与"我杀的是谁"这两件事同时被结构堵住。
/// `Serialize` 是给 UI/RPC 波直接透出的形状(字段清单即契约)。
#[derive(Debug, Clone, serde::Serialize)]
pub struct TargetInfo {
    pub pid: u32,
    /// 进程名(优先取完整路径的基名;取不到时落快照 `szExeFile`)
    pub name: String,
    /// 完整可执行路径(`QueryFullProcessImageNameW`,hanxi `process.go:81-92` 同源);
    /// **None = 取不到 → `terminate_*` 必拒**(`AccessDenied` 或 `IdentityUnavailable`)
    pub image_path: Option<String>,
    /// 启动时刻(`crate::process::start_time`,hanxi `process.go:74-78` 同源)
    pub started_at: Option<SystemTime>,
    /// 父 pid(`crate::process::parent_pid`,档案 #29 的归因面);None = 快照里没有这个 pid
    pub parent_pid: Option<u32>,
    /// **除自身外**同名在场的其它实例(`crate::process::pids_by_name` 已逐个复核存活)。
    /// 非空 = "场上不止一个",UI 必须让用户看清选中了哪一个 —— 本模块只能选中一个:
    /// 入口只有 `token.pid` 一个坐标,没有任何"按名顺带处理"的代码路径。
    pub siblings_with_same_name: Vec<u32>,
    /// 直属子孙 + 更深层(裸快照 + 存活复核;默认**不结束**,只报告)
    pub descendants: Vec<DescendantProc>,
    /// 在场档
    pub presence: Presence,
    /// 顶层窗数(`crate::window::windows_for_pid`,含隐藏窗):0 = 优雅通道必然落回强杀
    pub top_windows: usize,
    /// 拒杀名单结论(None = 不在名单上)
    pub denied: Option<DenyReason>,
    /// 身份取样的疑点清单(哪一路查询失败、错误码是什么),审计与确认框都要带出去
    pub identity_notes: Vec<String>,
}

impl TargetInfo {
    /// 这份身份够不够格被结束(名单 + 路径在场)。UI 用它决定按钮是否可点。
    pub fn killable(&self) -> bool {
        self.denied.is_none()
            && self.image_path.is_some()
            && !matches!(self.presence, Presence::Gone)
    }
}

/// 子孙进程的一条记录。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct DescendantProc {
    pub pid: u32,
    /// 1 = 直属子进程,2 = 孙……
    pub depth: usize,
    pub name: String,
}

/// 结束后仍在场的进程 + 为什么还在。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ResidualProc {
    pub pid: u32,
    pub name: String,
    pub why: String,
}

/// 结束失败/拒绝的错误分类(**每档语义不同,UI 文案不能合并**)。
#[derive(Debug, thiserror::Error)]
pub enum TerminateError {
    /// pid 不存在 / 进程对象已回收 / 已退出未注销。`code` = `OpenProcess` 的 last error
    /// (拿不到真码时为 None,**不用 0 冒充一个错误码**)
    #[error("pid {pid} 不存在或已退出(进程对象打不开:{})",
        .code.map(|c| format!("code={c:#010X}")).unwrap_or_else(|| "无错误码".to_string()))]
    NotFound { pid: u32, code: Option<u32> },
    /// 权限不足:需要提权(与"不存在"严格分档 —— hanxi 把它折成 `NeedElevate` 布尔
    /// `internal/modules/portkill/service.go:243-251`,百工保留错误档,UI 自己决定怎么问)
    #[error("pid {pid} 权限不足,无法打开进程句柄(需要以管理员权限运行):code={code:#010X}")]
    AccessDenied { pid: u32, code: u32 },
    /// 命中永久拒杀名单(`reason` 指名为什么拒)
    #[error("拒绝结束 pid {pid}:{reason}")]
    Protected { pid: u32, reason: DenyReason },
    /// 身份取不到(路径读不出来 / 创建时刻读不出来):**不许当成"可以杀"**
    #[error("pid {pid} 身份无法确认({missing}),拒绝盲杀")]
    IdentityUnavailable { pid: u32, missing: &'static str },
    /// 二次复核不过:确认框期间原进程已退、PID 被复用成别人
    #[error("pid {pid} 身份与确认时不符({detail}),疑似 PID 复用,已中止")]
    IdentityMismatch { pid: u32, detail: String },
    /// 打开带 TERMINATE 权限的句柄失败(非无权限档)/ TerminateProcess 失败
    #[error("win32 {api}(pid {pid})失败:code={code:#010X}")]
    Win32 {
        api: &'static str,
        pid: u32,
        code: u32,
    },
    /// 非 Windows 没有这套数据源
    #[error("bg-win32::terminate 仅 Windows 有实现")]
    Unsupported,
}

/// 结束策略(至少区分"先优雅后强杀"与"立即强杀")。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum TerminateMode {
    /// 先按 pid 投 WM_CLOSE(仅 `wpid == pid` 的自有窗),宽限内等它自己退;超时才 `TerminateProcess`。
    /// `grace_ms = 0` 等价于"不等",落 [`TerminateMode::Immediate`] 的行为(投了也不等)。
    GracefulThenForce { grace_ms: u64 },
    /// 不投 WM_CLOSE、不耗宽限,直接 `TerminateProcess`(用户显式要求"立刻")。跳过宽限写进审计。
    Immediate,
}

impl TerminateMode {
    /// 宽限档(None = 不消耗宽限,即 Immediate)。
    pub fn grace_ms(&self) -> Option<u64> {
        match self {
            TerminateMode::Immediate => None,
            TerminateMode::GracefulThenForce { grace_ms } if *grace_ms == 0 => None,
            TerminateMode::GracefulThenForce { grace_ms } => Some(*grace_ms),
        }
    }
    /// 审计用的策略标签(稳定字符串,别改:历史检索按它过滤)。
    pub fn label(&self) -> &'static str {
        match self {
            TerminateMode::Immediate => "immediate_force",
            TerminateMode::GracefulThenForce { .. } => "graceful_then_force",
        }
    }
}

/// 作用域:单个进程 / 整棵进程树。**两个不同的函数入口**,不存在"参数开关"能把
/// 单目标升格成整树 —— 免得 UI 一个布尔传错就多杀一片。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum TerminateScope {
    /// 只结束 `token.pid` 这一个进程
    Single,
    /// 结束 `token.pid` 及其**本次枚举到**的子孙(自底向上)
    Tree,
}

impl TerminateScope {
    pub fn label(self) -> &'static str {
        match self {
            TerminateScope::Single => "single",
            TerminateScope::Tree => "tree",
        }
    }
}

/// 结束的终态(直接进回执与审计;`Forced*` 三档分别说明宽限为何没起作用)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum TerminateStage {
    /// 动手前就不在场:什么都没做(已退出 / 对象已回收)
    AlreadyGone,
    /// WM_CLOSE 投出后在宽限内自行退出:**没动用 TerminateProcess**
    ExitedGracefully,
    /// 立即强杀档(用户显式要求,未投信令、未耗宽限)
    ForcedImmediate,
    /// 目标没有任何自有顶层窗,优雅通道无处可投 → 跳过宽限强杀
    ForcedNoWindow,
    /// 宽限耗尽仍未退 → 强杀
    ForcedAfterGrace,
}

impl TerminateStage {
    pub fn label(self) -> &'static str {
        match self {
            TerminateStage::AlreadyGone => "already_gone",
            TerminateStage::ExitedGracefully => "exited_gracefully",
            TerminateStage::ForcedImmediate => "forced_immediate",
            TerminateStage::ForcedNoWindow => "forced_no_window",
            TerminateStage::ForcedAfterGrace => "forced_after_grace",
        }
    }
    /// 是否真的执行过 `TerminateProcess`。
    pub fn forced(self) -> bool {
        matches!(
            self,
            TerminateStage::ForcedImmediate
                | TerminateStage::ForcedNoWindow
                | TerminateStage::ForcedAfterGrace
        )
    }
}

/// 一次结束动作的回执。
#[derive(Debug, Clone, serde::Serialize)]
pub struct TerminateReport {
    /// 用户点名的那个目标
    pub pid: u32,
    pub stage: TerminateStage,
    pub mode: TerminateMode,
    pub scope: TerminateScope,
    /// 投出的 WM_CLOSE 个数(Immediate 档恒为 0)
    pub posted_windows: usize,
    /// 宽限期实际等了多久
    pub waited_ms: u64,
    /// **已结束**的 pid 全清单(含优雅自退的;整树必逐个列出)
    pub ended: Vec<u32>,
    /// 其中真被 `TerminateProcess` 带走的
    pub forced: Vec<u32>,
    /// 因命中拒杀名单而**没有动**的子孙(整树模式)
    pub skipped: Vec<(u32, DenyReason)>,
    /// 动作结束后仍在场的进程 + 原因(子孙默认不杀时,它们全在这儿)
    pub survivors: Vec<ResidualProc>,
    /// 强杀动作本身的逐 pid 失败(pid → 原因)。**非空 = 回执没杀干净**;
    /// 引擎此时仍回 `Ok(report)` —— 见 [`terminate_target`] 的"Ok = 已动手,成败看回执"口径。
    pub failures: Vec<(u32, String)>,
    /// 探测到的子孙清单(原样回显,给用户看"还剩什么在跑")
    pub descendants: Vec<DescendantProc>,
}

// ────────────────────────────── 状态机(纯函数面) ──────────────────────────────

/// grace 循环的单 tick 决策(注入时钟/观测 → 单测用假时钟钉死档位,零真 sleep)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    /// 目标已不在场:收工,强杀不必
    Gone,
    /// 宽限未耗尽且优雅信令投出去了 → 再等 `slice_ms`
    Wait { slice_ms: u32 },
    /// 放行 `TerminateProcess`
    Force,
}

/// 决策表。判据出处:
/// - hanxi `packages/go/supervisor/engine.go:286-293`:**钩子成功投递才等 grace**,
///   否则立即强制;grace 耗尽即 `killSequence`(`:294`)。
/// - 本仓同族三档:`bg-process::guard::quit_step`(档案 #23)。
///
/// `grace_ms = None` 即 [`TerminateMode::Immediate`](hanxi `Stop(0)` 立即强杀档,
/// `internal/modules/flclash/instance/instance.go:174-179`)。
pub(crate) fn next_step(
    alive: bool,
    waited_ms: u64,
    grace_ms: Option<u64>,
    posted_windows: usize,
    poll_ms: u32,
) -> Step {
    if !alive {
        return Step::Gone;
    }
    let Some(grace) = grace_ms else {
        return Step::Force;
    };
    if posted_windows == 0 {
        // 没有窗可投(或 UIPI 下投递被静默丢、一条都没出去):等也不会自己退
        return Step::Force;
    }
    if waited_ms >= grace {
        return Step::Force;
    }
    let remaining = grace - waited_ms;
    Step::Wait {
        slice_ms: remaining.min(u64::from(poll_ms.max(1))) as u32,
    }
}

/// 宽限窗口的走向(终态前的中间结论)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Settled {
    /// 一开始就不在场
    AlreadyGone,
    /// 宽限内退干净
    ExitedGracefully { waited_ms: u64 },
    /// 需要/已经强杀
    Forced { waited_ms: u64, reason: ForceReason },
}

/// 强杀为何发生(决定 `TerminateStage` 与审计里"跳过宽限"的说法)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ForceReason {
    /// 用户显式要求立刻
    Immediate,
    /// 无窗可投
    NoWindow,
    /// 宽限耗尽
    GraceExhausted,
}

/// 时间源(注入面):真实现 = 单调 `Instant`;单测 = 假时钟按授予的等待推进。
pub(crate) trait Clock {
    fn elapsed_ms(&mut self) -> u64;
}

/// 在场观测(注入面):`any_alive` 用退出时刻档判(见 [`presence_of`]),
/// 不用 `is_alive` 的 `STILL_ACTIVE=259` 猜码档(档案 #29 注:后者对真退出码 259 的进程会说谎)。
pub(crate) trait AliveProbe {
    fn any_alive(&mut self) -> bool;
    /// 阻塞至多 `ms`(实现可提前返回:根进程句柄被信号化)
    fn wait(&mut self, ms: u32);
}

/// 推进"在场 → 投优雅信令 → 宽限 → 强杀"的状态机;纯逻辑,时钟与观测由外部给。
pub(crate) fn settle<C: Clock + ?Sized, P: AliveProbe + ?Sized>(
    clock: &mut C,
    probe: &mut P,
    grace_ms: Option<u64>,
    posted_windows: usize,
    poll_ms: u32,
) -> Settled {
    for tick in 0..MAX_GRACE_TICKS {
        let alive = probe.any_alive();
        let waited_ms = if tick == 0 { 0 } else { clock.elapsed_ms() };
        match next_step(alive, waited_ms, grace_ms, posted_windows, poll_ms) {
            Step::Gone => {
                return if waited_ms == 0 && tick == 0 {
                    Settled::AlreadyGone
                } else {
                    Settled::ExitedGracefully { waited_ms }
                }
            }
            Step::Wait { slice_ms } => {
                probe.wait(slice_ms);
            }
            Step::Force => {
                let reason = match (grace_ms, posted_windows) {
                    (None, _) => ForceReason::Immediate,
                    (Some(_), 0) => ForceReason::NoWindow,
                    (Some(_), _) => ForceReason::GraceExhausted,
                };
                return Settled::Forced {
                    waited_ms: clock.elapsed_ms(),
                    reason,
                };
            }
        }
    }
    // tick 上限命中:时钟不前进一类的病态注入,按宽限耗尽强推,绝不"再等等"了事
    Settled::Forced {
        waited_ms: clock.elapsed_ms(),
        reason: ForceReason::GraceExhausted,
    }
}

// ────────────────────────────── 审计 ──────────────────────────────

/// 一条结束动作的审计记录:**谁、哪个 pid、什么路径、走了哪条 policy、结果如何**;
/// 失败/拒绝同样成条(hanxi 同口径:Q3 裁定"拒绝类失败同样入库并标 denied",
/// `internal/modules/portkill/service.go:390-406`;留痕字段形制照
/// `internal/mcp/guarded.go:353-377` 的 `portkillAudit(channel/stage/outcome/pid/exe/reason)`)。
#[derive(Debug, Clone, serde::Serialize)]
pub struct AuditRecord {
    /// 谁触发的(UI 波传来源标识,如 `ui:external-instance-card`;引擎不猜)
    pub actor: String,
    /// `single` / `tree`
    pub scope: &'static str,
    /// `graceful_then_force` / `immediate_force`
    pub policy: &'static str,
    pub pid: u32,
    pub name: String,
    pub image_path: Option<String>,
    pub started_at: Option<SystemTime>,
    pub parent_pid: Option<u32>,
    pub siblings_with_same_name: Vec<u32>,
    pub top_windows: usize,
    /// `ended_gracefully` / `forced` / `already_gone` / `denied` / `need_elevation` /
    /// `identity_refused` / `failed`
    pub outcome: &'static str,
    /// 显式跳过宽限(Immediate 档或无窗可投)= true,必须留痕
    pub skipped_grace: bool,
    pub posted_windows: usize,
    pub waited_ms: u64,
    pub ended: Vec<u32>,
    pub forced: Vec<u32>,
    pub skipped_pids: Vec<u32>,
    pub survivors: Vec<u32>,
    /// 失败/拒杀原因(成功时 None)
    pub error: Option<String>,
}

impl AuditRecord {
    /// 单行审计文本(tracing / 历史入库都吃它;字段序固定,便于 grep)。
    pub fn line(&self) -> String {
        let started = self
            .started_at
            .map(|t| {
                t.duration_since(SystemTime::UNIX_EPOCH)
                    .map(|d| d.as_secs().to_string())
                    .unwrap_or_else(|_| "pre-epoch".into())
            })
            .unwrap_or_else(|| "未知".into());
        format!(
            "actor={} scope={} policy={} pid={} name={} exe={} started_at={} ppid={} siblings={} \
             windows={} outcome={} skipped_grace={} posted={} waited_ms={} ended={} forced={} \
             skipped_pids={} survivors={} error={}",
            self.actor,
            self.scope,
            self.policy,
            self.pid,
            self.name,
            self.image_path.as_deref().unwrap_or("<取不到>"),
            started,
            self.parent_pid
                .map(|p| p.to_string())
                .unwrap_or_else(|| "未知".into()),
            self.siblings_with_same_name.len(),
            self.top_windows,
            self.outcome,
            self.skipped_grace,
            self.posted_windows,
            self.waited_ms,
            list(&self.ended),
            list(&self.forced),
            list(&self.skipped_pids),
            list(&self.survivors),
            self.error.as_deref().unwrap_or("-"),
        )
    }
}

fn list(items: &[u32]) -> String {
    if items.is_empty() {
        return "-".into();
    }
    items
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

/// 由身份令牌 + 结果生成审计条目(纯函数,成败拒三类都成条)。
pub fn audit_record(
    token: &TargetInfo,
    actor: &str,
    mode: TerminateMode,
    scope: TerminateScope,
    result: &Result<TerminateReport, TerminateError>,
) -> AuditRecord {
    let (outcome, skipped_grace, posted, waited, ended, forced, skipped_pids, survivors, error) =
        match result {
            Ok(report) => {
                // 强杀**有失败**时报 failed(即使 stage 是 Forced*):`stage` 说的是
                // "走了哪条路",`outcome` 说的是"结果如何",两者不许混为一谈。
                let outcome = if !report.failures.is_empty() {
                    "failed"
                } else {
                    match report.stage {
                        TerminateStage::AlreadyGone => "already_gone",
                        TerminateStage::ExitedGracefully => "ended_gracefully",
                        _ => "forced",
                    }
                };
                (
                    outcome,
                    matches!(
                        report.stage,
                        TerminateStage::ForcedImmediate | TerminateStage::ForcedNoWindow
                    ),
                    report.posted_windows,
                    report.waited_ms,
                    report.ended.clone(),
                    report.forced.clone(),
                    report.skipped.iter().map(|(p, _)| *p).collect(),
                    report.survivors.iter().map(|r| r.pid).collect(),
                    // 失败明细同样入审计:哪几个 pid、卡在哪一步
                    if report.failures.is_empty() {
                        None
                    } else {
                        Some(
                            report
                                .failures
                                .iter()
                                .map(|(p, w)| format!("pid {p}:{w}"))
                                .collect::<Vec<_>>()
                                .join(" | "),
                        )
                    },
                )
            }
            Err(e) => {
                let outcome = match e {
                    TerminateError::Protected { .. } => "denied",
                    TerminateError::AccessDenied { .. } => "need_elevation",
                    TerminateError::IdentityUnavailable { .. }
                    | TerminateError::IdentityMismatch { .. } => "identity_refused",
                    TerminateError::NotFound { .. } => "already_gone",
                    _ => "failed",
                };
                (
                    outcome,
                    mode.grace_ms().is_none(),
                    0,
                    0,
                    Vec::new(),
                    Vec::new(),
                    Vec::new(),
                    Vec::new(),
                    Some(e.to_string()),
                )
            }
        };
    AuditRecord {
        actor: actor.to_string(),
        scope: scope.label(),
        policy: mode.label(),
        pid: token.pid,
        name: token.name.clone(),
        image_path: token.image_path.clone(),
        started_at: token.started_at,
        parent_pid: token.parent_pid,
        siblings_with_same_name: token.siblings_with_same_name.clone(),
        top_windows: token.top_windows,
        outcome,
        skipped_grace,
        posted_windows: posted,
        waited_ms: waited,
        ended,
        forced,
        skipped_pids,
        survivors,
        error,
    }
}

// ────────────────────────────── 平台入口 ──────────────────────────────

/// **探测身份**(只读,零副作用):进程名 / 完整路径 / 启动时刻 / 父 pid / 同名其它实例 /
/// 子孙 / 顶层窗数 / 拒杀名单结论。
///
/// 错误档只有"这个 pid 不存在/已退出"一档([`TerminateError::NotFound`]);
/// **无权限不是错误** —— 它回一份 `image_path = None`、`presence = Denied` 的身份,
/// 让界面能把"有个外部实例但我看不见它是什么"如实说出来,并让 `terminate_*` 在闸前拒手。
pub fn probe_target(pid: u32) -> Result<TargetInfo, TerminateError> {
    #[cfg(not(windows))]
    {
        let _ = pid;
        Err(TerminateError::Unsupported)
    }
    #[cfg(windows)]
    {
        probe_windows(pid)
    }
}

/// **显式结束单个目标进程**(子孙只报告,绝不动)。
///
/// 返回口径(UI 波必须按这条写文案):
/// - `Err(..)` = **百工根本没有动手**(命中拒杀名单 / 身份不足 / 无权限开句柄 / PID 已被复用),
///   目标必然还在场,回执不存在,直接把错误档的话术给用户;
/// - `Ok(report)` = **已经动手或确认无需动手**,成不成功看回执四件套:
///   `stage`(哪条路走的)、`ended`(本次从在场变不在场的 pid)、`forced`(真被 TerminateProcess
///   带走的)、`failures` + `survivors`(没杀干净的部分)。「部分子孙杀不掉」不升格成 `Err`,
///   免得调用方丢了"已经杀掉了哪几个"这份证据(hanxi 同取向:
///   `internal/modules/portkill/service.go:223-256` 把成败装在 `KillResult` 里回,
///   错误档只留给"没做成这件事")。
pub fn terminate_target(
    token: &TargetInfo,
    mode: TerminateMode,
    actor: &str,
) -> Result<TerminateReport, TerminateError> {
    #[cfg(not(windows))]
    {
        let _ = (token, mode, actor);
        Err(TerminateError::Unsupported)
    }
    #[cfg(windows)]
    {
        terminate_inner(token, mode, actor, TerminateScope::Single)
    }
}

/// **显式结束目标及其子孙**(自底向上)。整树是独立入口,不是 `terminate_target` 的开关位;
/// 回执的 `ended` / `forced` 列出实际结束了哪些 pid,命中拒杀名单的子孙进 `skipped`。
/// 子孙身份只到"快照映像名"一档(没有逐个 `probe_target`),故名单闸按名逐个过,
/// 任一子孙命中即跳过它并留痕,**绝不因为"它是目标的儿子"就放松名单**。
pub fn terminate_tree(
    token: &TargetInfo,
    mode: TerminateMode,
    actor: &str,
) -> Result<TerminateReport, TerminateError> {
    #[cfg(not(windows))]
    {
        let _ = (token, mode, actor);
        Err(TerminateError::Unsupported)
    }
    #[cfg(windows)]
    {
        terminate_inner(token, mode, actor, TerminateScope::Tree)
    }
}

// ────────────────────────────── Windows 实现 ──────────────────────────────

/// 在场判据 = 能否读到进程对象 + `GetProcessTimes` 的**退出时刻**是否非 0。
/// 单一判据源 = [`crate::process::start_time`] 的类型化错误档
/// (`Exited` = 已退,`Denied` = 无权限,`Open` = 打不开/已注销,
/// `Clock`/`Api` = 句柄在场但时刻取不到 → [`Presence::ClockSkew`]);
/// 档案 #29 口径:本模块内部一律用它,别和 `is_alive` 的 `STILL_ACTIVE` 猜码档混着判,
/// 只在"结束后还有没有剩"这种保守复核里把两者并起来(任一说活就算剩,见 [`residual`])。
#[cfg(windows)]
fn presence_of(pid: u32) -> Presence {
    presence_from(&crate::process::start_time(pid))
}

/// [`presence_of`] 的判据核(吃已取到的 `start_time` 结果,免得再开一次句柄:
/// 一次动作里"在场吗"会被问很多遍,而**每遍都必须走同一档判据**)。
#[cfg(windows)]
fn presence_from(
    started: &std::result::Result<SystemTime, crate::process::StartTimeError>,
) -> Presence {
    match started {
        Ok(_) => Presence::Alive,
        Err(crate::process::StartTimeError::Denied { .. }) => Presence::Denied,
        Err(crate::process::StartTimeError::Open { .. }) => Presence::Gone,
        Err(crate::process::StartTimeError::Exited { .. }) => Presence::Gone,
        Err(crate::process::StartTimeError::Clock { .. }) => Presence::ClockSkew,
        Err(crate::process::StartTimeError::Api { .. }) => Presence::ClockSkew,
        // 非 Windows 的数据源缺失档:本函数只在 windows 编译,兜底不误判成在场
        Err(crate::process::StartTimeError::Unsupported) => Presence::Gone,
    }
}

/// 开进程句柄(裸 `OpenProcess`,与 `process::liveness` 同形制:**必须当场读
/// `GetLastError`** 才能把"无权限(5)"与"已注销(87)"分干净;windows crate 的类型化
/// `OpenProcess` 会把错误折成 HRESULT,拿到手上的码是二次信息)。
#[cfg(windows)]
fn open_process(pid: u32, access: u32) -> Result<crate::OwnedHandle, u32> {
    use std::ffi::c_void;
    unsafe extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
    }
    let h = unsafe { OpenProcess(access, 0, pid) };
    if h.is_null() {
        Err(crate::last_error())
    } else {
        Ok(crate::OwnedHandle::from_raw(h as isize))
    }
}

/// 完整可执行路径(`QueryFullProcessImageNameW`,PROCESS_NAME_WIN32 形式)。
/// **hanxi 同源**:`internal/platform/windows/process.go:81-92` 用同一函数同一 flag(0 = Win32 路径),
/// 缓冲同为 `MAX_LONG_PATH`;失败时回错误码而不回空串 —— 空路径与"读不到"必须能分开。
#[cfg(windows)]
fn full_image_path(pid: u32) -> std::result::Result<String, u32> {
    use std::ffi::c_void;
    unsafe extern "system" {
        fn QueryFullProcessImageNameW(
            h: *mut c_void,
            flags: u32,
            buf: *mut u16,
            size: *mut u32,
        ) -> i32;
    }
    // MAX_LONG_PATH(264)对 `\\?\` 长路径 + 深目录不够,按 hanxi 的 windows.MAX_LONG_PATH
    // 取值会卡在上限;这里直接给 4096 个 u16,够用且栈上零拷贝风险可控。
    const CAP: usize = 4096;
    let h = open_process(pid, PROCESS_QUERY_LIMITED)?;
    let mut buf = [0u16; CAP];
    let mut size = CAP as u32;
    let ok = unsafe {
        QueryFullProcessImageNameW(
            h.raw() as *mut c_void,
            0, // PROCESS_NAME_WIN32
            buf.as_mut_ptr(),
            &mut size,
        )
    };
    if ok == 0 {
        return Err(crate::last_error());
    }
    let n = (size as usize).min(CAP);
    Ok(String::from_utf16_lossy(&buf[..n]))
}

/// pid ≤ 4 的名字常量(hanxi `internal/platform/windows/process.go:58-61` 同形制:
/// 这两个 pid 的进程对象打不开、路径读不出,名字只能按系统常量回显)。
#[cfg(windows)]
fn reserved_pid_name(pid: u32) -> &'static str {
    match pid {
        0 => "System Idle Process",
        4 => "System",
        _ => "系统核心进程",
    }
}

#[cfg(windows)]
fn probe_windows(pid: u32) -> Result<TargetInfo, TerminateError> {
    let gate = KillGate::current();

    // pid ≤ 4:名单最先说话。**不**回 NotFound(它一直在场),也**不**去开句柄
    // —— 拒杀原因必须是"这是 pid 4 System",不是"身份无法确认"这种误导话术。
    if pid <= 4 {
        let name = reserved_pid_name(pid).to_string();
        return Ok(TargetInfo {
            denied: gate.check(pid, Some(&name), None),
            identity_notes: vec![
                "pid ≤ 4:不打开进程对象,身份按系统常量回显(名字/在场来自常量,路径与启动时刻无从取得)".to_string(),
            ],
            pid,
            name,
            image_path: None,
            started_at: None,
            parent_pid: None,
            siblings_with_same_name: Vec::new(),
            descendants: Vec::new(),
            presence: Presence::Alive,
            top_windows: 0,
        });
    }

    // 一次全表快照吃三件事:是否在表上 / 快照映像名 / 父 pid + 子孙
    // (分三次快照会让"名字、父链、子孙"来自三个时刻,自相矛盾又难归因)。
    let rows = crate::process::snapshot_rows();
    let row = rows.iter().find(|r| r.pid == pid);
    let started = crate::process::start_time(pid);
    let path = full_image_path(pid);
    let presence = presence_from(&started);

    // 打不开进程对象**且**不在进程表上 → 这个 pid 什么都不存在:如实 NotFound,
    // 错误码取 `start_time` 的 `Open` 档(唯一真码,不编)。
    if matches!(presence, Presence::Gone) && row.is_none() {
        let code = match &started {
            Err(crate::process::StartTimeError::Open { code, .. }) => Some(*code),
            _ => None,
        };
        return Err(TerminateError::NotFound { pid, code });
    }

    let mut notes: Vec<String> = Vec::new();
    let image_path = match &path {
        Ok(p) if p.trim().is_empty() => {
            notes.push("QueryFullProcessImageNameW 成功但路径为空".to_string());
            None
        }
        Ok(p) => Some(p.clone()),
        Err(code) if *code == ERROR_ACCESS_DENIED => {
            notes.push(format!(
                "OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION) 无权限:code={code:#010X} —— \
                 路径读不到,结束动作会被拒(不许拿不到信息就当可以杀)"
            ));
            None
        }
        Err(code) => {
            notes.push(format!("QueryFullProcessImageNameW 失败:code={code:#010X}"));
            None
        }
    };
    let started_at = match &started {
        Ok(t) => Some(*t),
        Err(e) => {
            notes.push(format!("启动时刻取不到:{e}"));
            None
        }
    };
    let snapshot_name = row.map(|r| r.name_raw.clone());
    let name = match (image_path.as_deref(), snapshot_name.as_deref()) {
        (Some(p), _) => p
            .rsplit(['\\', '/'])
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or(p)
            .to_string(),
        (None, Some(n)) => n.to_string(),
        (None, None) => "<名字取不到>".to_string(),
    };
    if image_path.is_none() {
        notes.push(format!(
            "名字仅来自进程表快照项 {name}(无完整路径):身份不足以支撑结束动作"
        ));
    }

    // 同名其它实例:**在场**名单(已逐个复核存活,档案 #29)减去自己;
    // 名字取不到时不猜(空清单 = "没有同名在场",与"无从判断"由 notes 区分)。
    let siblings_with_same_name = if image_path.is_some() || snapshot_name.is_some() {
        crate::process::pids_by_name(&name)
            .into_iter()
            .filter(|p| *p != pid)
            .collect()
    } else {
        notes.push("名字取不到 → 同名实例数无从判断(此清单为空不代表场上没有别人)".to_string());
        Vec::new()
    };

    // 子孙:裸快照候选 → 逐个存活复核(Gone 剔除),默认**不结束**,只报告。
    let descendants = crate::process::descendants_of(&rows, pid)
        .into_iter()
        .filter(|(_, r)| {
            !matches!(
                crate::process::liveness(r.pid),
                crate::process::Liveness::Gone
            )
        })
        .map(|(depth, r)| DescendantProc {
            pid: r.pid,
            depth,
            name: r.name_raw,
        })
        .collect();

    Ok(TargetInfo {
        top_windows: crate::window::windows_for_pid(pid).len(),
        denied: gate.check(pid, snapshot_name.as_deref(), image_path.as_deref()),
        identity_notes: notes,
        parent_pid: row.map(|r| r.ppid),
        pid,
        name,
        image_path,
        started_at,
        siblings_with_same_name,
        descendants,
        presence,
    })
}

/// 令牌身份与现场身份不一致时该报哪一档(路径读不到 vs 无权限 vs 时刻异常)。
#[cfg(windows)]
fn identity_gap(live: &TargetInfo) -> TerminateError {
    match live.presence {
        // Denied 档的判据就是 ERROR_ACCESS_DENIED(5):`start_time` 只在 last error 为 5
        // 时回 `Denied`,故这里的 code 不是猜的,是与该档同一定义。
        Presence::Denied => TerminateError::AccessDenied {
            pid: live.pid,
            code: ERROR_ACCESS_DENIED,
        },
        _ if live.image_path.is_none() => TerminateError::IdentityUnavailable {
            pid: live.pid,
            missing: "完整可执行路径",
        },
        _ => TerminateError::IdentityUnavailable {
            pid: live.pid,
            missing: "启动时刻",
        },
    }
}

/// 二次复核:路径逐字符不区分大小写等值 + 启动时刻差 ≤ 1s。
/// 判据出处 hanxi 两处同标准:`internal/platform/windows/process.go:116-125`
/// (`KillVerified` 的 token 比对)与 `cmd/hanxi/main.go:139-155`(提权 helper 的
/// "UAC 等待期间原进程退出、PID 被复用"防线,比对不过宁可拒杀)。
/// 1s 容差吸收"UI 回传只到秒"的粒度(FILETIME 本身是 100ns)。
fn identity_matches(token: &TargetInfo, live: &TargetInfo) -> std::result::Result<(), String> {
    match (token.image_path.as_deref(), live.image_path.as_deref()) {
        (Some(t), Some(l)) if !t.eq_ignore_ascii_case(l) => {
            return Err(format!("可执行路径已变:确认时 {t},现在 {l}"))
        }
        _ => {}
    }
    if let (Some(a), Some(b)) = (token.started_at, live.started_at) {
        // 绝对值:`SystemTime` 相减可能是负的(系统时钟被改过),`SystemTimeError::duration()`
        // 给的正是绝对值,不用手写分支(也绝不会 panic)
        let drift = a.duration_since(b).unwrap_or_else(|e| e.duration());
        if drift > Duration::from_secs(1) {
            return Err(format!(
                "启动时刻差 {}ms(> 1000ms 容差):原进程已退,PID 被复用",
                drift.as_millis()
            ));
        }
    } else if token.started_at.is_some() && live.started_at.is_none() {
        // 令牌有时刻、现场读不出时刻(句柄退化/时钟异常):身份弱了一档,不杀
        return Err("现场已读不到启动时刻,无法确认仍是同一个进程".to_string());
    }
    Ok(())
}

/// 真实时钟(单调)。
#[cfg(windows)]
struct InstantClock(std::time::Instant);

#[cfg(windows)]
impl Clock for InstantClock {
    fn elapsed_ms(&mut self) -> u64 {
        self.0.elapsed().as_millis() as u64
    }
}

/// 真实在场观测:根句柄 `WaitForSingleObject` 提前收(不空转),
/// 在场判据 = [`presence_of`](退出时刻档),`is_alive` 只作保守并集(见 [`residual`] )。
#[cfg(windows)]
struct TargetProbe<'a> {
    root: Option<&'a crate::OwnedHandle>,
    pids: Vec<u32>,
}

#[cfg(windows)]
impl AliveProbe for TargetProbe<'_> {
    fn any_alive(&mut self) -> bool {
        self.pids
            .iter()
            .any(|&p| !matches!(presence_of(p), Presence::Gone))
    }

    fn wait(&mut self, ms: u32) {
        if let Some(h) = self.root {
            // 根进程句柄被信号化即提前返回(子孙是否还在由 any_alive 下一 tick 判)
            if let Ok(Some(_)) = crate::process::wait_exit(h, ms) {
                return;
            }
        }
        std::thread::sleep(Duration::from_millis(u64::from(ms)));
    }
}

/// "结束后仍在场"的保守判据:退出时刻档与 `is_alive` **任一说活就算剩**
/// (回执宁多报一个"还在跑",绝不谎报"已收干净")。
/// **为什么两档都要**:本机实测(2026-12-04)`is_alive` 对 lsass/csrss/svchost/Registry
/// 恒为 false —— 它的既有语义是"判不了(开不了 SYNCHRONIZE 句柄)按不算存活"
/// (`process::is_alive` 的文档),而 `presence_of` 走 `PROCESS_QUERY_LIMITED_INFORMATION`
/// 能落到 [`Presence::Denied`]。少任一档就会把"看不见的受保护进程"或"刚退的薄进程"
/// 谎报成"已经不在了"。
#[cfg(windows)]
fn residual(pid: u32) -> bool {
    !matches!(presence_of(pid), Presence::Gone) || crate::process::is_alive(pid)
}

#[cfg(windows)]
fn already_gone_report(
    token: &TargetInfo,
    mode: TerminateMode,
    scope: TerminateScope,
) -> TerminateReport {
    // "已不在场"只对**根**成立:子孙可能还活着(父进程退了不会带走子进程),
    // 如实列进 survivors,别让回执读成"什么都没剩"。
    let survivors = token
        .descendants
        .iter()
        .filter(|d| residual(d.pid))
        .map(|d| ResidualProc {
            pid: d.pid,
            name: d.name.clone(),
            why: "根进程已不在场:子孙未动(整树请显式走 terminate_tree)".to_string(),
        })
        .collect();
    TerminateReport {
        pid: token.pid,
        stage: TerminateStage::AlreadyGone,
        mode,
        scope,
        posted_windows: 0,
        waited_ms: 0,
        ended: Vec::new(),
        forced: Vec::new(),
        skipped: Vec::new(),
        survivors,
        descendants: token.descendants.clone(),
        failures: Vec::new(),
    }
}

#[cfg(windows)]
fn terminate_inner(
    token: &TargetInfo,
    mode: TerminateMode,
    _actor: &str,
    scope: TerminateScope,
) -> Result<TerminateReport, TerminateError> {
    let gate = KillGate::current();

    // 闸 1:名单先看令牌(hanxi `KillVerified` 红线检查同样在查询之前,
    // `internal/platform/windows/process.go:100-103`)。被名单挡下时**一个句柄都不开**。
    if let Some(reason) = gate.check(token.pid, Some(&token.name), token.image_path.as_deref()) {
        return Err(TerminateError::Protected {
            pid: token.pid,
            reason,
        });
    }
    // 令牌自己就写着"已不在场":不必动手,也**不许**报"身份不足"(那是另一回事)。
    // 这一档在秒退的外部实例上真撞到了:句柄还被人持有时,进程对象仍在表上但
    // `QueryFullProcessImageNameW` 已读不到路径 —— 不先查在场,就会把"已经退了"
    // 谎报成"我看不清它是谁所以不杀"。
    if matches!(token.presence, Presence::Gone) {
        return Ok(already_gone_report(token, mode, scope));
    }
    // 闸 2:身份不完整 = 不动手。**hanxi 未实现,百工新增**:hanxi 平台层的
    // `KillVerified` 在 token.ExePath 为空时跳过比对直接硬杀(`process.go:116`),
    // 只有提权 helper 才拒盲杀(`cmd/hanxi/main.go:127-131`);百工把"没身份就不杀"
    // 提到共用路径上,不给"忘了传路径"留活口。
    if token.image_path.is_none() {
        return Err(identity_gap(token));
    }

    // 闸 3:动手前重新探测(PID 可能在确认框期间被复用)
    let live = match probe_windows(token.pid) {
        Ok(l) => l,
        Err(TerminateError::NotFound { .. }) => {
            return Ok(already_gone_report(token, mode, scope));
        }
        Err(e) => return Err(e),
    };
    if let Some(reason) = gate.check(live.pid, Some(&live.name), live.image_path.as_deref()) {
        return Err(TerminateError::Protected {
            pid: live.pid,
            reason,
        });
    }
    if matches!(live.presence, Presence::Gone) {
        return Ok(already_gone_report(token, mode, scope));
    }
    if live.image_path.is_none() || live.presence == Presence::Denied {
        return Err(identity_gap(&live));
    }
    if let Err(detail) = identity_matches(token, &live) {
        return Err(TerminateError::IdentityMismatch {
            pid: live.pid,
            detail,
        });
    }

    // 打开动手句柄:TERMINATE + SYNCHRONIZE(等真退)+ QUERY_LIMITED(退出时刻判据)。
    // 一次开齐(hanxi 提权 helper `cmd/hanxi/main.go:119` 同款合并)。
    let root = open_process(token.pid, TERMINATE_ACCESS).map_err(|code| {
        if code == ERROR_ACCESS_DENIED {
            TerminateError::AccessDenied {
                pid: token.pid,
                code,
            }
        } else {
            TerminateError::Win32 {
                api: "OpenProcess",
                pid: token.pid,
                code,
            }
        }
    })?;

    // 目标集合:单目标 = 只有根;整树 = 根 + 本次探测到的子孙(根先,子孙自底向上)。
    // 根先杀的理由:中间层常带看门狗,先杀叶子会被父进程再拉起来。
    let mut targets: Vec<(u32, String)> = vec![(live.pid, live.name.clone())];
    let mut skipped: Vec<(u32, DenyReason)> = Vec::new();
    if scope == TerminateScope::Tree {
        let mut kids: Vec<&DescendantProc> = live.descendants.iter().collect();
        kids.sort_by(|a, b| b.depth.cmp(&a.depth).then(a.pid.cmp(&b.pid)));
        for d in kids {
            match gate.check(d.pid, Some(&d.name), None) {
                // 子孙身份只到快照映像名一档:命中名单即跳过并留痕,**绝不因为
                // "它是目标的儿子"就放松名单**
                Some(reason) => skipped.push((d.pid, reason)),
                None => targets.push((d.pid, d.name.clone())),
            }
        }
    }
    let descendants = live.descendants.clone();

    // 进场前的在场态(用于算"本次动作使其从在场变不在场"的 ended)
    let initial: Vec<(u32, bool)> = targets
        .iter()
        .map(|(p, _)| (*p, !matches!(presence_of(*p), Presence::Gone)))
        .collect();

    // 优雅优先:只对**目标自己的** pid 逐个投 WM_CLOSE(`graceful_close_by_pid` 内部
    // 强制 `wpid == pid`,档案 #23 的纪律原样吃下),Immediate 档一次都不投。
    let mut posted_windows = 0usize;
    if mode.grace_ms().is_some() {
        for (p, _) in &targets {
            posted_windows += crate::window::graceful_close_by_pid(*p);
        }
    }

    let mut clock = InstantClock(std::time::Instant::now());
    let mut probe = TargetProbe {
        root: Some(&root),
        pids: targets.iter().map(|(p, _)| *p).collect(),
    };
    let settled = settle(
        &mut clock,
        &mut probe,
        mode.grace_ms(),
        posted_windows,
        GRACE_POLL_MS,
    );

    let stage = match settled {
        Settled::AlreadyGone => TerminateStage::AlreadyGone,
        Settled::ExitedGracefully { .. } => TerminateStage::ExitedGracefully,
        Settled::Forced { reason, .. } => match reason {
            ForceReason::Immediate => TerminateStage::ForcedImmediate,
            ForceReason::NoWindow => TerminateStage::ForcedNoWindow,
            ForceReason::GraceExhausted => TerminateStage::ForcedAfterGrace,
        },
    };
    let waited_ms = match settled {
        Settled::AlreadyGone => 0,
        Settled::ExitedGracefully { waited_ms } | Settled::Forced { waited_ms, .. } => waited_ms,
    };

    // 强杀段:只对**仍在场**的目标逐个 TerminateProcess(已自己退的不补刀,
    // 免得回执里出现"我们对一个不存在的进程动了手")。
    // 失败**不升格成 Err**,而是逐 pid 记进 `report.failures`:已结束的必须交回调用方,
    // 丢掉回执等于把"杀掉了哪几个、卡在哪个 pid"这份证据一起丢了
    // (hanxi 同取向:`internal/modules/portkill/service.go:296-324` 要求 helper 失败
    // 如实归因到结果里,禁止"失败仍报成功",也禁止把结果丢掉)。
    let mut forced: Vec<u32> = Vec::new();
    let mut failures: Vec<(u32, String)> = Vec::new();
    let mut extra_handles: Vec<crate::OwnedHandle> = Vec::new();
    if stage.forced() {
        for (p, _) in &targets {
            if !residual(*p) {
                continue;
            }
            let h: &crate::OwnedHandle = if *p == token.pid {
                &root
            } else {
                match open_process(*p, TERMINATE_ACCESS) {
                    Ok(h) => {
                        extra_handles.push(h);
                        // 刚 push 完必有元素(空 Vec 走不到这里),但仍不许 unwrap 猜:
                        // `expect` 的判据就在这条 match 的成功支上
                        extra_handles.last().expect("push 后必有尾元素")
                    }
                    Err(code) if code == ERROR_ACCESS_DENIED => {
                        failures.push((
                            *p,
                            format!("打开进程句柄无权限(code={code:#010X}):需要管理员权限"),
                        ));
                        continue;
                    }
                    Err(code) => {
                        failures.push((*p, format!("OpenProcess 失败:code={code:#010X}")));
                        continue;
                    }
                }
            };
            match crate::process::terminate(h, 1) {
                Ok(()) => forced.push(*p),
                Err(e) => failures.push((*p, format!("TerminateProcess 失败:{e}"))),
            }
        }
    }

    // 强杀后收口:等内核把对象交卷(见 [`FORCE_SETTLE_MS`] 的实测注),
    // 到点仍在场的才算 survivors —— 不在这里 sleep 到底,而是**一有人没了就再查一轮**,
    // 最坏 [`FORCE_SETTLE_MS`]。
    if stage.forced() {
        let deadline = std::time::Instant::now() + Duration::from_millis(FORCE_SETTLE_MS);
        while targets.iter().any(|(p, _)| residual(*p)) && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(FORCE_SETTLE_POLL_MS));
        }
    }

    let mut ended: Vec<u32> = Vec::new();
    let mut survivors: Vec<ResidualProc> = Vec::new();
    for ((p, was_alive), name) in initial.iter().zip(targets.iter().map(|(_, n)| n)) {
        if residual(*p) {
            let why = match failures.iter().find(|(fp, _)| fp == p) {
                Some((_, why)) => why.clone(),
                None => survivor_reason(scope, *p == token.pid),
            };
            survivors.push(ResidualProc {
                pid: *p,
                name: name.clone(),
                why,
            });
        } else if *was_alive {
            ended.push(*p);
        }
    }
    // 子孙在场而单目标模式**故意不动**它们:补进 survivors,回执必须让人看见
    if scope == TerminateScope::Single {
        for d in &descendants {
            if residual(d.pid) && !survivors.iter().any(|s| s.pid == d.pid) {
                survivors.push(ResidualProc {
                    pid: d.pid,
                    name: d.name.clone(),
                    why: "子孙进程:默认不结束(整树请显式走 terminate_tree)".to_string(),
                });
            }
        }
    }

    let report = TerminateReport {
        pid: token.pid,
        stage,
        mode,
        scope,
        posted_windows,
        waited_ms,
        ended,
        forced,
        skipped,
        survivors,
        descendants,
        failures,
    };
    // 动作已经做过了,回执必交出去(Err 只留给"根本没动手")。
    Ok(report)
}

/// 为什么这个 pid 还在场(强杀失败的原因另有 `failures` 带,这里只说归类)。
#[cfg(windows)]
fn survivor_reason(scope: TerminateScope, is_root: bool) -> String {
    if is_root {
        return if scope == TerminateScope::Tree {
            "整树动作后根进程仍在场".to_string()
        } else {
            "动作后目标进程仍在场".to_string()
        };
    }
    "子孙进程仍在场".to_string()
}

// ────────────────────────────── 单测 ──────────────────────────────

/// 测试靶子脚手架(**只在 `cfg(test)` 编译**):系统 `cmd.exe` 的**改名副本**做靶,
/// 名字带本进程 pid → 全局唯一,枚举结果只可能是它,绝不撞机主正在用的任何程序
/// (副作用红线,档案 #32;形制照 `tests/dead_pid_not_listed.rs` 的 `probe_path`)。
/// [`test_support::Target`] 在 Drop 时**必结束靶子并删副本**,所以断言中途 panic 也不留残留。
#[cfg(all(windows, test))]
pub(crate) mod test_support {
    use std::path::{Path, PathBuf};

    use crate::OwnedHandle;

    /// 长驻形态:cmd 自己跑 60 次 ping(≈60s),**没有自有顶层窗**。
    const PING_ARGS: &[&str] = &["/c", "ping", "-n", "60", "127.0.0.1"];
    /// 带子孙形态:cmd 先 `start /b` 拉一个 ping,自己再跑一个 ping。
    const PARENT_ARGS: &[&str] = &[
        "/c",
        "start /b ping -n 60 127.0.0.1 && ping -n 60 127.0.0.1",
    ];

    /// 复制一份 cmd.exe 到临时目录,文件名带本进程 pid 保证唯一。
    pub(crate) fn probe_path(tag: &str) -> PathBuf {
        let windir = std::env::var("WINDIR").expect("WINDIR");
        let src = PathBuf::from(windir).join("System32\\cmd.exe");
        let name = format!("bg_{tag}_{}.exe", std::process::id());
        let dst = std::env::temp_dir().join(&name);
        std::fs::copy(&src, &dst).expect("复制 cmd.exe 改名靶子");
        dst
    }

    /// 一个本用例自己拉起的靶子进程:用完(或 panic)即收。
    pub(crate) struct Target {
        pid: u32,
        proc: OwnedHandle,
        path: PathBuf,
    }

    impl Target {
        /// 长驻靶(`cmd /c ping -n 60`):**没有自己的顶层窗** → 优雅通道必然落回强杀,
        /// 正是 `ForcedNoWindow` 那一档的真机形状。
        /// `hide_window` + `spawn` 恒定的 CREATE_NO_WINDOW 双旗齐设(hanxi
        /// `internal/platform/windows/elevate_windows.go:42` 实测:单设一个仍闪黑框)
        /// ⇒ 机主桌面零可见变化。
        pub(crate) fn spawn(tag: &str) -> Self {
            Self::spawn_at(probe_path(tag), PING_ARGS)
        }

        /// 带子孙的靶:`cmd /c start /b ping …` → cmd 自己再挂一个 ping 子进程,
        /// 用来验"默认只动一个 + 子孙只报告"与"整树入口实际结束了哪些 pid"。
        pub(crate) fn spawn_with_child(tag: &str) -> Self {
            Self::spawn_at(probe_path(tag), PARENT_ARGS)
        }

        /// **复用同一个副本**再起一个靶子(不重新 copy:副本正被上一代进程占着,
        /// 重拷贝会因共享违反而失败)。同名多实例的用例靠它。
        pub(crate) fn respawn_at(path: &Path) -> Self {
            Self::spawn_at(path.to_path_buf(), PING_ARGS)
        }

        fn spawn_at(path: PathBuf, args: &[&str]) -> Self {
            let opts = crate::process::SpawnOptions {
                args: args.iter().map(|s| (*s).to_string()).collect(),
                hide_window: true,
                ..Default::default()
            };
            let spawned = crate::process::spawn(&path, &opts).expect("spawn 靶子");
            Self {
                pid: spawned.pid,
                proc: spawned.process,
                path,
            }
        }

        pub(crate) fn pid(&self) -> u32 {
            self.pid
        }

        /// 副本的完整路径(= 期望的 `image_path`,用来断言身份回显是真值)。
        pub(crate) fn path(&self) -> &Path {
            &self.path
        }

        /// 立刻收尸(用例结尾显式清,不依赖 Drop 的时机)。
        pub(crate) fn kill(&mut self) {
            let _ = crate::process::terminate(&self.proc, 1);
            let _ = crate::process::wait_exit(&self.proc, 5000);
        }
    }

    impl Drop for Target {
        fn drop(&mut self) {
            self.kill();
            // 进程对象彻底交卷前,镜像文件还被系统持着共享锁:删不动就短重试(最多 1s)。
            // 不留残副本 = 档案 #32 的"前置断言依赖上一次运行没留残留"这条毒化源。
            for _ in 0..50 {
                if std::fs::remove_file(&self.path).is_ok() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[cfg(windows)]
    use super::test_support;
    use super::*;

    fn gate() -> KillGate {
        KillGate {
            self_pid: 4242,
            self_image_path: Some("c:\\program files\\baigong\\baigong.exe".to_string()),
        }
    }

    fn token(pid: u32, name: &str, path: Option<&str>) -> TargetInfo {
        TargetInfo {
            pid,
            name: name.to_string(),
            image_path: path.map(str::to_string),
            started_at: None,
            parent_pid: Some(1234),
            siblings_with_same_name: Vec::new(),
            descendants: Vec::new(),
            presence: Presence::Alive,
            top_windows: 1,
            denied: None,
            identity_notes: Vec::new(),
        }
    }

    // ── 拒杀名单逐条断言 ──

    /// 名单逐条:pid 0/4/1..3、六个系统关键名、三个内核对象名、自身 pid、百工自身实例
    /// (基名命中与**同镜像不同目录**两条路)全部命中,且原因指名。
    #[test]
    fn gate_denies_every_listed_target_by_name() {
        let g = gate();
        for pid in 0..=4u32 {
            let reason = g
                .check(pid, Some("whatever.exe"), Some("c:\\x\\whatever.exe"))
                .unwrap_or_else(|| panic!("pid {pid} 必须被名单拒"));
            assert!(
                matches!(reason, DenyReason::ReservedPid { .. }),
                "pid {pid} 的原因该是 ReservedPid,实得 {reason}"
            );
        }
        // 系统关键进程名:两条路(快照名 / 路径基名)都算命中
        for (name, _) in CRITICAL_PROCESS_NAMES {
            let by_snapshot = g
                .check(9000, Some(name), None)
                .unwrap_or_else(|| panic!("{name} 必须按快照名拒"));
            let by_path = g
                .check(9000, None, Some(&format!("c:\\windows\\system32\\{name}")))
                .unwrap_or_else(|| panic!("{name} 必须按路径基名拒"));
            assert!(matches!(by_snapshot, DenyReason::CriticalSystem { .. }));
            assert!(matches!(by_path, DenyReason::CriticalSystem { .. }));
        }
        // 内核对象名(无 .exe 基名):hanxi 未列,百工新增
        for (name, _) in SYSTEM_OBJECT_NAMES {
            let reason = g
                .check(9001, Some(name), None)
                .unwrap_or_else(|| panic!("{name} 必须按内核对象名拒"));
            assert!(
                matches!(reason, DenyReason::SystemObject { .. }),
                "{name} 的原因该是 SystemObject,实得 {reason}"
            );
        }
        // 自身 pid
        assert_eq!(
            g.check(4242, Some("baigong.exe"), None),
            Some(DenyReason::SelfProcess)
        );
        // 百工另一个实例:基名命中
        assert!(matches!(
            g.check(9002, Some("Baigong.EXE"), Some("d:\\other\\baigong.exe")),
            Some(DenyReason::BaigongInstance { .. })
        ));
        // 百工另一个实例:**改名跑**也挡得住(同镜像完整路径等值)
        assert!(matches!(
            g.check(
                9003,
                Some("renamed-helper.exe"),
                Some("C:\\Program Files\\BaiGong\\baigong.exe")
            ),
            Some(DenyReason::BaigongInstance { .. })
        ));
    }

    /// 正对照:普通外部实例不得被名单误伤(否则"支持强杀"成了空话),
    /// 且**原因必须指名**(拒绝时不能只回"不允许")。
    #[test]
    fn gate_allows_ordinary_external_instance() {
        let g = gate();
        assert_eq!(
            g.check(
                31337,
                Some("airsnip_it.exe"),
                Some("d:\\tools\\airsnip\\airsnip_it.exe")
            ),
            None
        );
        // 拒绝时原因指名"为什么拒"
        let reason = g.check(0, Some("System Idle Process"), None).unwrap();
        let text = reason.to_string();
        assert!(
            text.contains("pid 0") && text.contains("System Idle Process"),
            "{text}"
        );
    }

    /// 同名不同路径的"李鬼 svchost"也**照拒**(保守档):名字命中名单就不问路径来自哪,
    /// 宁可让机主手动结束一个假冒者,也不给百工留"按名字放行"的判断面。
    #[test]
    fn gate_denies_name_lookalike_regardless_of_directory() {
        let g = gate();
        assert!(matches!(
            g.check(
                9004,
                Some("svchost.exe"),
                Some("c:\\users\\me\\svchost.exe")
            ),
            Some(DenyReason::CriticalSystem { .. })
        ));
    }

    /// 拒杀闸**先于**任何系统调用:`terminate_*` 对名单内 pid 必须原样 Err(Protected),
    /// 不打开句柄、不投消息(测试进程的 pid 若真被动过,后面的 `is_alive` 会红)。
    #[cfg(windows)]
    #[test]
    fn protected_token_is_refused_before_any_handle_is_opened() {
        let me = std::process::id();
        let t = token(me, "baigong.exe", Some("c:\\baigong\\baigong.exe"));
        for scope in [TerminateScope::Single, TerminateScope::Tree] {
            let err = terminate_inner(&t, TerminateMode::Immediate, "test", scope)
                .err()
                .unwrap_or_else(|| panic!("{scope:?} 模式对百工自身实例必须拒"));
            match err {
                TerminateError::Protected { pid, reason } => {
                    assert_eq!(pid, me);
                    assert!(
                        matches!(reason, DenyReason::SelfProcess),
                        "自身 pid 的原因该是 SelfProcess,实得 {reason}"
                    );
                }
                other => panic!("必须 Protected,实得 {other}"),
            }
            assert!(crate::process::is_alive(me), "闸命中后本进程必还在场");
        }
        // pid 0/4 同理:必须 Protected,不是 NotFound/IdentityUnavailable
        for pid in [0u32, 4] {
            let t = token(pid, reserved_pid_name(pid), None);
            let err = terminate_inner(&t, TerminateMode::Immediate, "test", TerminateScope::Single)
                .expect_err("pid 0/4 必须拒");
            assert!(
                matches!(err, TerminateError::Protected { .. }),
                "pid {pid} 必须走名单档,实得 {err}"
            );
        }
        // 系统关键进程名:即便给了一个**不存在**的 pid,也不许走到"开句柄探活"那一步
        // (否则"名单"只是建议)。这里用一个不可能存在的奇数 pid 证明顺序。
        let lsass = token(
            999_999_999,
            "lsass.exe",
            Some("c:\\windows\\system32\\lsass.exe"),
        );
        let err = terminate_inner(
            &lsass,
            TerminateMode::Immediate,
            "test",
            TerminateScope::Tree,
        )
        .expect_err("lsass 必须拒");
        match err {
            TerminateError::Protected { reason, .. } => assert!(
                matches!(reason, DenyReason::CriticalSystem { .. }),
                "原因必须指名是关键系统进程,实得 {reason}"
            ),
            other => {
                panic!("名单命中必须 Protected(而不是 NotFound/IdentityUnavailable),实得 {other}")
            }
        }
    }

    /// **"拿不到路径"不得当成"可以杀"**:身份缺路径的令牌必须原样被拒,
    /// 且拒因分两档(无权限 → AccessDenied / 其它 → IdentityUnavailable),
    /// 两档都**不许碰靶子**(断言靶子仍在场 = 动作根本没发生)。
    #[cfg(windows)]
    #[test]
    fn token_without_image_path_is_never_killed() {
        let target = test_support::Target::spawn("no_path_token");
        let pid = target.pid();

        let live = probe_windows(pid).expect("自产靶子的身份必取得到");
        assert!(live.image_path.is_some(), "前置:靶子路径本该读得到");

        // 把路径抹掉 = 模拟"受保护进程读不到镜像路径"
        let mut blind = live.clone();
        blind.image_path = None;
        let err = terminate_target(&blind, TerminateMode::Immediate, "test").err();
        assert!(
            matches!(err, Some(TerminateError::IdentityUnavailable { .. })),
            "路径取不到必须拒杀并指名,实得 {err:?}"
        );
        assert!(
            crate::process::is_alive(pid),
            "被拒后靶子必须还在场(没被动过):pid {pid}"
        );

        // 无权限档分道:句柄打不开 ⇒ 路径也读不到,presence = Denied
        // (真实形态就是"两者一起缺",所以这里同时抹掉)
        let mut denied = live.clone();
        denied.presence = Presence::Denied;
        denied.image_path = None;
        let err = terminate_target(&denied, TerminateMode::Immediate, "test")
            .expect_err("Denied presence 必须拒");
        assert!(
            matches!(err, TerminateError::AccessDenied { .. }),
            "无权限该归 AccessDenied 档(要提权),实得 {err}"
        );
        assert!(crate::process::is_alive(pid), "无权限档同样不许动手");

        // 身份已变的令牌(PID 复用)同样不许动手:换一份**别人的**路径进来
        let mut hijacked = live.clone();
        hijacked.image_path = Some("d:\\somewhere\\else.exe".to_string());
        let err = terminate_target(&hijacked, TerminateMode::Immediate, "test")
            .expect_err("路径与现场不符必须拒");
        assert!(
            matches!(err, TerminateError::IdentityMismatch { .. }),
            "疑似 PID 复用该归 IdentityMismatch,实得 {err}"
        );
        assert!(crate::process::is_alive(pid), "复用档同样不许动手");
    }

    // ── 真机自产靶子(全程只结束**本用例自己 spawn** 的进程,档案 #32) ──

    /// 身份回显的五个必填字段必须是**真值**,不是编出来的:名字 / 完整路径 /
    /// 启动时刻 / 父 pid / 同名实例。父 pid 直接钉"就是本测试进程"——
    /// 这是档案 #29 的归因面第一次被断言而不只是被打印。
    #[cfg(windows)]
    #[test]
    fn probe_echoes_identity_of_self_spawned_target() {
        let target = test_support::Target::spawn("identity_echo");
        let info = probe_windows(target.pid()).expect("自产靶子必探测得到");

        assert_eq!(info.pid, target.pid());
        assert_eq!(
            info.name.to_lowercase(),
            target
                .path()
                .file_name()
                .expect("靶子有文件名")
                .to_string_lossy()
                .to_lowercase(),
            "回显的名字该是靶子副本的基名"
        );
        assert_eq!(
            info.image_path.as_deref().map(str::to_lowercase),
            Some(target.path().to_string_lossy().to_lowercase()),
            "回显的完整路径必须就是那个副本(不是同名别人的)"
        );
        let started = info.started_at.expect("自产靶子必有启动时刻");
        let ago = started
            .elapsed()
            .unwrap_or_else(|_| panic!("靶子启动时刻不该在未来:{started:?}"));
        assert!(
            ago < Duration::from_secs(120),
            "刚 spawn 的靶子不该已跑 {ago:?}"
        );
        assert_eq!(
            info.parent_pid,
            Some(std::process::id()),
            "父 pid 必是测试进程自己(归因面)"
        );
        assert_eq!(info.presence, Presence::Alive);
        assert_eq!(info.denied, None, "自产靶子不该命中拒杀名单");
        assert!(info.killable(), "身份齐 + 名单清白才可结束");
        assert!(
            info.siblings_with_same_name.is_empty(),
            "只起了一个实例,siblings 该空: {:?}",
            info.siblings_with_same_name
        );
    }

    /// **同名多实例**:`siblings` 非空,而入口只有一个 pid ⇒ 只能选中那一个。
    /// 结束掉选中的那个之后,另一个必须**照旧在场**(按名广播的病灶就断在这条上)。
    #[cfg(windows)]
    #[test]
    fn siblings_are_listed_but_only_the_named_one_is_touched() {
        let first = test_support::Target::spawn("siblings");
        let second = test_support::Target::respawn_at(first.path());

        let info = probe_windows(first.pid()).expect("探测第一个实例");
        assert!(
            info.siblings_with_same_name.contains(&second.pid()),
            "同名另一实例 {:#?} 必须出现在 siblings 里: {:?}",
            second.pid(),
            info.siblings_with_same_name
        );
        assert!(
            !info.siblings_with_same_name.contains(&first.pid()),
            "siblings 必须**排除自身**,否则界面会把被点名的那一个也算成「还有别人」"
        );

        let report =
            terminate_target(&info, TerminateMode::Immediate, "test").expect("Immediate 档必成");
        assert_eq!(report.stage, TerminateStage::ForcedImmediate);
        assert_eq!(report.ended, vec![first.pid()], "只能结束被点名的那一个");
        assert!(!crate::process::is_alive(first.pid()), "被点名的该没了");
        assert!(
            crate::process::is_alive(second.pid()),
            "同名的另一个实例被顺手杀了 = #148 病灶复发"
        );

        // 名单口径:刚被我们结束的那个 pid 不许还赖在 siblings 里(档案 #29)
        let after = probe_windows(second.pid()).expect("探测第二个实例");
        assert!(
            !after.siblings_with_same_name.contains(&first.pid()),
            "已结束的 pid 仍在 siblings 名单里 = 快照残影当在场判据: {:?}",
            after.siblings_with_same_name
        );
    }

    /// 优雅档打在**无自有窗**的靶子上:一条 WM_CLOSE 都投不出去 → 不烧宽限、
    /// 直接强杀,且这件事在 `stage` 与审计里都指名(不许伪装成"优雅过了")。
    #[cfg(windows)]
    #[test]
    fn graceful_mode_without_any_window_forces_and_says_so() {
        let target = test_support::Target::spawn("no_window");
        let info = probe_windows(target.pid()).expect("探测靶子");
        let report = terminate_target(
            &info,
            TerminateMode::GracefulThenForce {
                grace_ms: DEFAULT_GRACE_MS,
            },
            "test",
        )
        .expect("无窗靶子也要能被结束");

        assert_eq!(report.posted_windows, 0, "cmd 靶子没有自有顶层窗");
        assert_eq!(report.stage, TerminateStage::ForcedNoWindow);
        let audit = audit_record(
            &info,
            "test",
            report.mode,
            report.scope,
            &Ok(report.clone()),
        );
        assert!(audit.skipped_grace, "跳过宽限这件事必须进审计:{audit:?}");
        assert_eq!(report.ended, vec![target.pid()]);
        assert_eq!(report.forced, vec![target.pid()]);
        assert!(report.failures.is_empty(), "{:?}", report.failures);
        // `waited_ms` 是**状态机自己记的宽限时长**(不含强杀后的收口窗口):
        // 无窗可投 ⇒ 一格宽限都没消耗
        assert_eq!(
            report.waited_ms, 0,
            "无窗可投却烧了宽限 = 违反 hanxi engine.go:286-293「投递成功才等 grace」"
        );
        assert!(!crate::process::is_alive(target.pid()));
    }

    /// 子孙:**默认只动被点名的那一个**,子孙只枚举报告;整树入口才动它们,
    /// 且回执逐个列出实际结束的 pid。两个靶子的清理都走百工自己的入口
    /// (不留孤儿,也不靠"杀进程名"——本模块压根没有那个口)。
    #[cfg(windows)]
    #[test]
    fn children_are_reported_by_default_and_only_ended_by_tree_entry() {
        // A) 单目标:根结束,子孙必须还活着**并被写进回执**
        let single = test_support::Target::spawn_with_child("tree_single");
        let info = wait_descendants(single.pid()).expect("靶子的子孙该能被枚举到");
        let kids: Vec<u32> = info.descendants.iter().map(|d| d.pid).collect();
        let report = terminate_target(&info, TerminateMode::Immediate, "test").expect("单目标结束");
        assert_eq!(
            report.ended,
            vec![single.pid()],
            "单目标只动一个: {:?}",
            report.ended
        );
        assert!(!report.descendants.is_empty(), "回执必须带上探测到的子孙");
        for d in &report.descendants {
            assert!(
                report.survivors.iter().any(|s| s.pid == d.pid),
                "子孙 {} 不在 survivors 里 = 用户看不到还剩什么在跑",
                d.pid
            );
        }
        for k in &kids {
            assert!(
                crate::process::is_alive(*k),
                "单目标模式顺手把子孙 {k} 一起带走了(该走整树入口才动它)"
            );
        }
        // 逐个收尾:每个孤儿都当作一次独立点名(引擎没有按名批量口)
        for k in &kids {
            if let Ok(t) = probe_windows(*k) {
                let _ = terminate_target(&t, TerminateMode::Immediate, "test-cleanup");
            }
        }

        // B) 整树:根 + 子孙要么被结束、要么说明为什么没动
        let tree = test_support::Target::spawn_with_child("tree_full");
        let info = wait_descendants(tree.pid()).expect("靶子的子孙该能被枚举到");
        let kids: Vec<u32> = info.descendants.iter().map(|d| d.pid).collect();
        let report = terminate_tree(&info, TerminateMode::Immediate, "test").expect("整树结束");
        assert!(
            report.ended.contains(&tree.pid()),
            "根没被结束: {:?}",
            report.ended
        );
        for k in &kids {
            assert!(
                report.ended.contains(k) || report.skipped.iter().any(|(p, _)| p == k),
                "子孙 {k} 既没被结束、也没说明被跳过的原因: ended={:?} skipped={:?}",
                report.ended,
                report.skipped.len()
            );
            assert!(
                !crate::process::is_alive(*k) || report.skipped.iter().any(|(p, _)| p == k),
                "整树模式下子孙 {k} 仍在场且没被说明跳过原因"
            );
        }
        assert!(report.failures.is_empty(), "{:?}", report.failures);
        assert!(
            report.survivors.is_empty(),
            "整树后仍有残留: {:?}",
            report.survivors
        );
    }

    /// 轮询等子孙在场(cmd 拉起 ping 需要几十毫秒),最多 5s;拿不到就返回 None
    /// (让用例**明确失败**,而不是拿"可能还没起"当软断言蒙过去)。
    #[cfg(windows)]
    fn wait_descendants(pid: u32) -> Option<TargetInfo> {
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        loop {
            if let Ok(info) = probe_windows(pid) {
                if !info.descendants.is_empty() {
                    return Some(info);
                }
            }
            if std::time::Instant::now() >= deadline {
                return None;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    // ── 状态机:假时钟钉死 ──

    /// 共享状态(假时钟与假观测必须看的是**同一个**"现在",否则"等了多久"与
    /// "还在不在场"会各说各话;形制照 `src/process.rs` 的注入探针决策表 ——
    /// 判据用假数据钉死,不拿真进程竞态当断言前提)。
    #[derive(Clone)]
    struct Shared {
        now: std::rc::Rc<std::cell::Cell<u64>>,
        waits: std::rc::Rc<std::cell::RefCell<Vec<u32>>>,
        alive_ticks: std::rc::Rc<std::cell::Cell<usize>>,
        frozen: bool,
    }

    /// 假时钟:`elapsed_ms` 读共享的 `now`。
    struct FakeClock(Shared);
    /// 假观测:前 `alive_ticks` 次答"在场",之后翻否;`wait` 把长度记账并推进 `now`
    /// (`frozen = true` 时不前进,用来钉"时钟说谎"那一档)。
    struct FakeProbe(Shared);

    fn fake(alive_ticks: usize, frozen: bool) -> (FakeClock, FakeProbe) {
        let shared = Shared {
            now: std::rc::Rc::new(std::cell::Cell::new(0)),
            waits: std::rc::Rc::new(std::cell::RefCell::new(Vec::new())),
            alive_ticks: std::rc::Rc::new(std::cell::Cell::new(alive_ticks)),
            frozen,
        };
        (FakeClock(shared.clone()), FakeProbe(shared))
    }

    impl Clock for FakeClock {
        fn elapsed_ms(&mut self) -> u64 {
            self.0.now.get()
        }
    }

    impl AliveProbe for FakeProbe {
        fn any_alive(&mut self) -> bool {
            let left = self.0.alive_ticks.get();
            if left == 0 {
                return false;
            }
            self.0.alive_ticks.set(left - 1);
            true
        }
        fn wait(&mut self, ms: u32) {
            self.0.waits.borrow_mut().push(ms);
            if !self.0.frozen {
                self.0.now.set(self.0.now.get() + u64::from(ms));
            }
        }
    }

    /// 决策表:在场 / 宽限档位 / 投递数三输入下的走向(零真 sleep)。
    #[test]
    fn next_step_decision_table() {
        // 不在场 → Gone 优先于一切(包括 Immediate)
        assert_eq!(next_step(false, 0, None, 0, 100), Step::Gone);
        assert_eq!(next_step(false, 9999, Some(2000), 3, 100), Step::Gone);
        // Immediate:不耗宽限,直接放行强杀
        assert_eq!(next_step(true, 0, None, 5, 100), Step::Force);
        // 无窗可投:等也不会自己退(hanxi engine.go:286-293 同判据)
        assert_eq!(next_step(true, 0, Some(2000), 0, 100), Step::Force);
        // 有窗在投:按步长切片等;余量不足一步时切片收缩到余量
        assert_eq!(
            next_step(true, 0, Some(300), 1, 100),
            Step::Wait { slice_ms: 100 }
        );
        assert_eq!(
            next_step(true, 250, Some(300), 1, 100),
            Step::Wait { slice_ms: 50 }
        );
        // 宽限耗尽那一 tick 必须放行强杀(否则停机链无限等)
        assert_eq!(next_step(true, 300, Some(300), 1, 100), Step::Force);
        // poll=0 的退化注入不许产生 0 长度死循环
        assert_eq!(
            next_step(true, 0, Some(10), 1, 0),
            Step::Wait { slice_ms: 1 }
        );
    }

    /// Immediate 档:一次都不等(信令都不投),直接强杀。
    #[test]
    fn settle_immediate_skips_grace_entirely() {
        let (mut clock, mut probe) = fake(usize::MAX, false);
        let out = settle(&mut clock, &mut probe, None, 0, GRACE_POLL_MS);
        assert_eq!(
            out,
            Settled::Forced {
                waited_ms: 0,
                reason: ForceReason::Immediate
            },
            "Immediate 档必须零等待直接强杀"
        );
        assert!(
            probe.0.waits.borrow().is_empty(),
            "Immediate 档不许进任何宽限等待"
        );
    }

    /// 无窗可投:跳过宽限(审计要留痕),归因 NoWindow 而不是 GraceExhausted。
    #[test]
    fn settle_no_window_skips_grace() {
        let (mut clock, mut probe) = fake(usize::MAX, false);
        let out = settle(&mut clock, &mut probe, Some(5000), 0, GRACE_POLL_MS);
        assert_eq!(
            out,
            Settled::Forced {
                waited_ms: 0,
                reason: ForceReason::NoWindow
            }
        );
        assert!(
            probe.0.waits.borrow().is_empty(),
            "无窗可投时白等 5s 是纯浪费"
        );
    }

    /// 优雅成:第 3 次探测发现在场变假 → ExitedGracefully,永不放行强杀。
    #[test]
    fn settle_graceful_exit_wins_before_force() {
        let (mut clock, mut probe) = fake(2, false);
        let out = settle(&mut clock, &mut probe, Some(300), 2, GRACE_POLL_MS);
        assert_eq!(out, Settled::ExitedGracefully { waited_ms: 200 });
        assert_eq!(
            probe.0.waits.borrow().clone(),
            vec![100, 100],
            "宽限内退出就不该再等第三段"
        );
    }

    /// 优雅→超时→强杀的完整走向用假时钟钉住:grace=300 / poll=100 ⇒ 恰好三段等待,
    /// 到点即 Force,总时长不越界(不靠真 sleep,故与机器负载无关)。
    #[test]
    fn settle_grace_timeout_then_force_on_fake_clock() {
        let (mut clock, mut probe) = fake(usize::MAX, false);
        let out = settle(&mut clock, &mut probe, Some(300), 1, GRACE_POLL_MS);
        assert_eq!(
            out,
            Settled::Forced {
                waited_ms: 300,
                reason: ForceReason::GraceExhausted
            }
        );
        assert_eq!(
            probe.0.waits.borrow().clone(),
            vec![100, 100, 100],
            "宽限切片必须吃满不超发"
        );
    }

    /// 非整除余量:grace=250 ⇒ 100 + 100 + 50,第三段收缩到余量,合计恰等于宽限。
    #[test]
    fn settle_slices_shrink_to_remaining_budget() {
        let (mut clock, mut probe) = fake(usize::MAX, false);
        let out = settle(&mut clock, &mut probe, Some(250), 1, GRACE_POLL_MS);
        assert_eq!(probe.0.waits.borrow().clone(), vec![100, 100, 50]);
        assert_eq!(
            out,
            Settled::Forced {
                waited_ms: 250,
                reason: ForceReason::GraceExhausted
            }
        );
    }

    /// 病态注入(时钟不前进 + 进程永不退)不许把循环钉死:到 tick 上限按宽限耗尽强推。
    #[test]
    fn settle_terminates_even_with_frozen_clock() {
        let (mut clock, mut probe) = fake(usize::MAX, true);
        let out = settle(&mut clock, &mut probe, Some(1000), 1, GRACE_POLL_MS);
        assert!(
            matches!(out, Settled::Forced { .. }),
            "时钟不前进时必须落强杀,实得 {out:?}"
        );
        assert_eq!(
            probe.0.waits.borrow().len(),
            MAX_GRACE_TICKS,
            "tick 上限即循环上限:既不许无限空转,也不许提前放弃"
        );
    }

    /// 进场即不在场 = AlreadyGone(不谎报"我把它杀了")。
    #[test]
    fn settle_reports_already_gone_without_waiting() {
        let (mut clock, mut probe) = fake(0, false);
        assert_eq!(
            settle(&mut clock, &mut probe, Some(2000), 3, GRACE_POLL_MS),
            Settled::AlreadyGone
        );
        assert!(probe.0.waits.borrow().is_empty());
    }

    // ── 身份复核与审计 ──

    /// PID 复用防线:路径变、时刻漂过 1s 都必须 Mismatch 拒杀;1s 内允许。
    #[test]
    fn identity_recheck_catches_path_change_and_starttime_drift() {
        let t = token(
            7777,
            "airsnip_it.exe",
            Some("d:\\tools\\airsnip\\airsnip_it.exe"),
        );
        let mut live = t.clone();
        assert!(identity_matches(&t, &live).is_ok(), "同一身份必须放行");

        live.image_path = Some("d:\\evil\\copy.exe".to_string());
        let err = identity_matches(&t, &live).unwrap_err();
        assert!(err.contains("可执行路径已变"), "{err}");

        let mut live = t.clone();
        live.image_path = Some("D:\\TOOLS\\airsnip\\AIRSNIP_IT.EXE".to_string());
        assert!(
            identity_matches(&t, &live).is_ok(),
            "路径比对不区分大小写(hanxi strings.EqualFold 同口径)"
        );

        let base = SystemTime::now();
        let mut t2 = t.clone();
        t2.started_at = Some(base);
        let mut live2 = t.clone();
        live2.started_at = Some(base + Duration::from_millis(900));
        assert!(
            identity_matches(&t2, &live2).is_ok(),
            "±1s 容差内不该误报复用"
        );
        let mut live3 = t.clone();
        live3.started_at = Some(base - Duration::from_millis(1600));
        let err = identity_matches(&t2, &live3).unwrap_err();
        assert!(err.contains("启动时刻差"), "{err}");
    }

    /// 审计记录:成功、拒杀、无权限、身份不足四例都成条,且 `outcome` 分档、
    /// `skipped_grace` 如实标出"跳过了宽限"这件事。
    #[test]
    fn audit_record_covers_success_denial_and_failure() {
        let t = token(
            31337,
            "airsnip_it.exe",
            Some("d:\\tools\\airsnip\\airsnip_it.exe"),
        );
        let report = TerminateReport {
            pid: t.pid,
            stage: TerminateStage::ForcedImmediate,
            mode: TerminateMode::Immediate,
            scope: TerminateScope::Single,
            posted_windows: 0,
            waited_ms: 0,
            ended: vec![31337],
            forced: vec![31337],
            skipped: Vec::new(),
            survivors: Vec::new(),
            descendants: vec![DescendantProc {
                pid: 31338,
                depth: 1,
                name: "ping.exe".to_string(),
            }],
            failures: Vec::new(),
        };
        let ok = audit_record(
            &t,
            "ui:external-instance-card",
            TerminateMode::Immediate,
            TerminateScope::Single,
            &Ok(report),
        );
        assert_eq!(ok.outcome, "forced");
        assert!(ok.skipped_grace, "Immediate 档必须把跳过宽限写进审计");
        assert_eq!(ok.actor, "ui:external-instance-card");
        assert_eq!(ok.ended, vec![31337]);
        assert_eq!(ok.policy, "immediate_force");

        let denied = audit_record(
            &t,
            "ui",
            TerminateMode::Immediate,
            TerminateScope::Single,
            &Err(TerminateError::Protected {
                pid: 31337,
                reason: DenyReason::CriticalSystem {
                    name: "lsass.exe".into(),
                    why: "本地安全授权进程(杀掉触发系统保护性关机)",
                },
            }),
        );
        assert_eq!(denied.outcome, "denied");
        let line = denied.line();
        assert!(
            line.contains("pid=31337") && line.contains("outcome=denied") && line.contains("lsass"),
            "审计行要能自证是谁/为什么没杀:{line}"
        );

        let need_elev = audit_record(
            &t,
            "ui",
            TerminateMode::GracefulThenForce { grace_ms: 2000 },
            TerminateScope::Tree,
            &Err(TerminateError::AccessDenied {
                pid: 31337,
                code: 5,
            }),
        );
        assert_eq!(need_elev.outcome, "need_elevation");
        assert_eq!(need_elev.scope, "tree");
        assert!(!need_elev.skipped_grace, "优雅档没跳过宽限");

        let blind = audit_record(
            &t,
            "ui",
            TerminateMode::Immediate,
            TerminateScope::Single,
            &Err(TerminateError::IdentityUnavailable {
                pid: 31337,
                missing: "完整可执行路径",
            }),
        );
        assert_eq!(blind.outcome, "identity_refused");
        assert_eq!(
            blind.error.as_deref().unwrap(),
            "pid 31337 身份无法确认(完整可执行路径),拒绝盲杀"
        );
    }

    /// `killable` 判据:名单命中 / 路径缺失 / 已退出三种都不许可点,普通在场目标可点。
    #[test]
    fn killable_requires_identity_and_clear_gate() {
        let mut t = token(31337, "airsnip_it.exe", Some("d:\\a\\airsnip_it.exe"));
        assert!(t.killable());
        t.denied = Some(DenyReason::SelfProcess);
        assert!(!t.killable(), "名单命中不可点");
        let mut t = token(31338, "x.exe", None);
        t.denied = None;
        assert!(!t.killable(), "身份不足不可点");
        let mut t = token(31339, "x.exe", Some("d:\\a\\x.exe"));
        t.presence = Presence::Gone;
        assert!(!t.killable(), "已退出的目标不该再提供结束动作");
    }

    /// UI/RPC 契约:回显与回执的形状必须**真能序列化**(界面拿的是 JSON,不是 Rust 值)。
    #[test]
    fn contract_types_serialize() {
        let t = token(
            31337,
            "airsnip_it.exe",
            Some("d:\\tools\\airsnip\\airsnip_it.exe"),
        );
        let json = serde_json::to_string(&t).expect("TargetInfo 可序列化");
        assert!(
            json.contains("\"pid\":31337") && json.contains("\"siblings_with_same_name\":[]"),
            "{json}"
        );
        let audit = audit_record(
            &t,
            "ui",
            TerminateMode::Immediate,
            TerminateScope::Tree,
            &Err(TerminateError::NotFound {
                pid: 31337,
                code: None,
            }),
        );
        let json = serde_json::to_string(&audit).expect("AuditRecord 可序列化");
        assert!(
            json.contains("\"outcome\":\"already_gone\"") && json.contains("\"scope\":\"tree\""),
            "{json}"
        );
    }

    /// 非 Windows 一律 `Unsupported`(本 crate 的跨平台口径,函数声明成对)。
    #[cfg(not(windows))]
    #[test]
    fn off_windows_is_unsupported() {
        let t = token(1, "x", None);
        assert!(matches!(probe_target(1), Err(TerminateError::Unsupported)));
        assert!(matches!(
            terminate_target(&t, TerminateMode::Immediate, "test"),
            Err(TerminateError::Unsupported)
        ));
        assert!(matches!(
            terminate_tree(&t, TerminateMode::Immediate, "test"),
            Err(TerminateError::Unsupported)
        ));
    }
}
