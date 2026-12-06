//! 局域网扫描的**编排核心**:有界并发 + 可取消 + 单账进度。零网络——真探测件经
//! [`LanProbe`] 接缝从装配根进来(形制照 `portkill::PortProbe`、`wifi::WifiProbe`),
//! 这里发生的一切都可离线表驱动测(判据喂假探针,任务书红线"判据不许真探测网络")。
//!
//! # 四条硬口径在本文件的落点
//! 1. **有界并发**:worker 池大小 = `min(MAX_CONCURRENCY, targets.len())`(`facts::MAX_CONCURRENCY`
//!    = 64,hanxi `service.go:309`);线程各自从一个原子索引领活,**并发探测数天然 ≤ 池大小**,
//!    假探针测高水位坐实"在途 ≤ 上限"——判据 `inflight_never_exceeds_declared_cap`。
//! 2. **取消真生效零残留**:每个 worker 在**领下一个目标之前**查 `Cancel::is_cancelled()`
//!    (D33/B8 引擎唯一取消原语,`bg_artifact::Cancel`),命中即不再派发新探测、已发的收拢;
//!    终态标 `cancelled` + 回执说"不完整",**绝不**说"完成"——判据 `cancelled_report_never_says_complete`。
//! 3. **进度同一份账**:`total` = 解析后主机数、`scanned` = 实际返回探测结果的地址数、
//!    `found` = 在线行数,全部出自同一次扫描的原子计数与结果表;`found == devices.len()`
//!    恒成立,"0% 却有结果 / 100% 报了未计入的行"这种**账不自洽**编不出来——
//!    判据 `progress_two_numbers_share_one_ledger`、`zero_progress_never_has_results`。
//! 4. 范围红线 / 能力闸不在这里(前者 `subnet::check_redline`,后者 `mod.rs::reply`),
//!    本层只在"已过闸、已定段"后跑。
//!
//! 整轮墙钟预算(hanxi `service.go:263-267`:≤512 → 10s、>512 → 25s)在这里**只是停止派发
//! 的闸门**,不掐单探测的 1200ms(那在装配根 `IcmpSendEcho`);到点标 `timeout` 而非 `complete`。

use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use bg_artifact::Cancel;

use super::facts;

/// 单地址探测的结果档位(装配根从 `IcmpSendEcho`/ARP 投影;`Err`-族不折进空档,
/// 各自是独立事实,同 portkill "查不到 ≠ 没人占"的纪律)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProbeOutcome {
    /// 有反应(收到 echo 回包 / ARP 命中)。
    Alive { rtt_ms: u64, mac: Option<String> },
    /// 发了探测、无回包(主机不在或防火墙吞包)——这是"扫过了、没反应",不是失败。
    NoResponse,
    /// 单探测超时(1200ms 到点仍无回包)。与 `NoResponse` 分家:话术与计数各自算。
    Timeout,
    /// 探测发不出去(权限/套接字/本机网卡问题)。如实上报,**不**冒充成"无反应"。
    Refused,
}

impl ProbeOutcome {
    pub fn is_alive(&self) -> bool {
        matches!(self, Self::Alive { .. })
    }
}

/// 取数缝。**装配根实现,方言层永不直接发包**(unsafe/网络收口在 bg-win32,gate 边表禁
/// bg-modules→bg-win32)。`probe` 必须尊重传入的 `cancel`(卡住时最坏等一个空闲档即撤,
/// 口径同引擎既有 15s,不自定第二个数)。`self_ips` 供 `isSelf` 判定(hanxi `service.go:284-291`)。
pub trait LanProbe: Send + Sync {
    /// 探测一个地址;实现侧对 `cancel.is_cancelled()` 应尽快返回(不必等满超时)。
    fn probe(&self, ip: Ipv4Addr, cancel: &Cancel) -> ProbeOutcome;
    /// 本机 IP 集合(命中的目标标 `isSelf`)。默认空 = 不产出 isSelf(未接线网卡查询)。
    fn self_ips(&self) -> Vec<Ipv4Addr> {
        Vec::new()
    }
}

/// 一条发现(对外字段表 = `facts::DEVICE_FIELDS`;`hostname`/`isGateway` 是保留位,
/// 当前引擎链路不产出,投影恒 `null`/`false`,如实声明见 facts)。
#[derive(Debug, Clone)]
pub struct DeviceView {
    pub ip: Ipv4Addr,
    pub mac: Option<String>,
    /// 往返毫秒(hanxi `:350-352` 0 钳成 1;仅 Alive 行入表,故恒 ≥1)。
    pub rtt_ms: u64,
    pub is_self: bool,
}

/// 一次扫描的终态(进度两数 + 结果同账;status ∈ `facts::STATUS_KEYS` 的三档结果态)。
#[derive(Debug, Clone)]
pub struct ScanReport {
    /// `complete` / `cancelled` / `timeout`。取消与超时都**不是**"完成"。
    pub status: &'static str,
    pub total: usize,
    pub scanned: usize,
    pub found: usize,
    pub devices: Vec<DeviceView>,
}

impl ScanReport {
    /// 回执话术总闸:任何一档都不写无条件"扫描完成"。取消/超时明说"不完整"。
    pub fn says(&self) -> String {
        match self.status {
            "cancelled" => format!(
                "已取消:扫到 {} 条(不完整,已探 {}/{} 个地址)",
                self.found, self.scanned, self.total
            ),
            "timeout" => format!(
                "超时收手:扫到 {} 条(不完整,已探 {}/{} 个地址)",
                self.found, self.scanned, self.total
            ),
            _ => format!("扫描完成:{} 个地址,在线 {} 台", self.total, self.found),
        }
    }
}

/// 扫描预算(纯值,便于判据注入小预算而不改全局常数)。
#[derive(Debug, Clone, Copy)]
pub struct Budget {
    /// 整轮墙钟上限;`None` = 不掐表(单测里让假探针自决时长用)。
    pub round: Option<Duration>,
}

impl Budget {
    /// 按 hanxi `service.go:263-267` 动态取档(≤512→10s、>512→25s);生产路径用这个。
    pub fn from_target_count(n: usize) -> Budget {
        let ms = if n > facts::SCAN_BUDGET_STEP_TARGETS {
            facts::SCAN_BUDGET_GT_512_MS
        } else {
            facts::SCAN_BUDGET_LE_512_MS
        };
        Budget {
            round: Some(Duration::from_millis(ms)),
        }
    }
    /// 不掐整轮(真探测件自带 1200ms 单超时,整轮交给取消钮)。
    pub fn none() -> Budget {
        Budget { round: None }
    }
}

/// 跑一轮扫描(阻塞式;生产路径由装配根 `spawn_blocking` 裹,判据直调)。
///
/// `targets` 已由 `subnet` 过规模 + 范围红线;`mod.rs::reply` 已过能力闸。本函数只管
/// **并发 ≤ 上限、取消即停、进度同账**三件事。结果按 IPv4 数值升序(hanxi `:418-426`)。
pub fn run(
    probe: Arc<dyn LanProbe>,
    targets: Vec<Ipv4Addr>,
    cancel: &Cancel,
    budget: Budget,
) -> ScanReport {
    let total = targets.len();
    let workers = total.clamp(1, facts::MAX_CONCURRENCY);
    let self_set: Vec<Ipv4Addr> = probe.self_ips();
    let shared = Arc::new(Shared {
        probe,
        targets,
        next: AtomicUsize::new(0),
        scanned: AtomicUsize::new(0),
        rows: Mutex::new(Vec::new()),
        cancel: cancel.clone(),
        deadline: budget.round.map(|d| Instant::now() + d),
        timed_out: AtomicBool::new(false),
        self_set,
    });

    let mut handles = Vec::with_capacity(workers);
    for _ in 0..workers {
        let s = Arc::clone(&shared);
        handles.push(thread::spawn(move || worker(s)));
    }
    for h in handles {
        let _ = h.join();
    }

    let scanned = shared.scanned.load(Ordering::Relaxed);
    let mut devices = shared
        .rows
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    devices.sort_by_key(|d| u32::from(d.ip));
    // found 直接取结果表长度:每条在线行都是"探测返回且 Alive"时才 push 的,
    // 所以 found 与 devices 同源同账(单账纪律:不存在"计数说 N 行、表里却另一数")。
    let found = devices.len();
    let status = if cancel.is_cancelled() {
        "cancelled"
    } else if shared.timed_out.load(Ordering::Relaxed) {
        "timeout"
    } else {
        "complete"
    };
    ScanReport {
        status,
        total,
        scanned,
        found,
        devices,
    }
}

/// 一个 worker:领索引 → 探测 → 记账,直到取消 / 到点 / 无活可领。
fn worker(s: Arc<Shared>) {
    loop {
        // 领活之前先查取消/预算:命中即停,**不再派发新探测**(硬口径 2 的"不发新探测")。
        if s.cancel.is_cancelled() {
            return;
        }
        if let Some(dl) = s.deadline {
            if Instant::now() >= dl {
                s.timed_out.store(true, Ordering::Relaxed);
                return;
            }
        }
        let idx = s.next.fetch_add(1, Ordering::Relaxed);
        if idx >= s.targets.len() {
            return;
        }
        let ip = s.targets[idx];
        let outcome = s.probe.probe(ip, &s.cancel);
        // 探测已返回才计 scanned(进度分子只对"有结果的地址"增长 = 与分母同账)。
        s.scanned.fetch_add(1, Ordering::Relaxed);
        if let ProbeOutcome::Alive { rtt_ms, mac } = outcome {
            // hanxi `:350-352`:rtt 0 钳成 1(仅在线行入表)。
            let rtt = if rtt_ms == 0 { 1 } else { rtt_ms };
            let is_self = s.self_set.contains(&ip);
            let mut rows = s.rows.lock().unwrap_or_else(|e| e.into_inner());
            rows.push(DeviceView {
                ip,
                mac,
                rtt_ms: rtt,
                is_self,
            });
        }
    }
}

struct Shared {
    probe: Arc<dyn LanProbe>,
    targets: Vec<Ipv4Addr>,
    next: AtomicUsize,
    scanned: AtomicUsize,
    rows: Mutex<Vec<DeviceView>>,
    cancel: Cancel,
    deadline: Option<Instant>,
    timed_out: AtomicBool,
    self_set: Vec<Ipv4Addr>,
}
