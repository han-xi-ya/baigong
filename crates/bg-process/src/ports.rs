//! 端口试绑分配器 + 回环拨测(TASKS-PIIK.md §2 #1/#2 的数据面)。
//!
//! 三条硬纪律(出处 hanxi piik,逐字对应):
//! - **有界红线**:候选自默认口起 +1 扫描,上限 **10 个**(hanxi `piik/service.go:84-88`
//!   `portScanLimit = 10`,消费点 `service.go:543-568` allocatePort)—— 绝不无限扫;
//! - **通配 bind 即绑即放**:`bind(0.0.0.0:p)` 成功即 Close
//!   (hanxi `service.go:518-529` `portBindable`:「与上游真实监听面一致才可信」);
//!   **不开 SO_REUSEADDR 豁免** —— Windows 下 Go 监听器默认就不设
//!   (`net/sockopt_windows.go:26-34` `setDefaultListenerSockopts` 是 no-op),
//!   Rust `std::net` 同样不设,**任何"复用"开关都不许加**(加了就是替活的端口放行);
//! - **分配结果不得落盘**:hanxi `piik/store.go:9-16` 原话「落盘反而制造假账」——
//!   端口是现场事实,持久化 = 下次启动拿假账当真。本模块零文件 IO,
//!   `bg_process::guard` 侧只在内存字段记账(钉法见 `tests/port_allocator.rs`)。
//!
//! **TOCTOU 窗口如实声明(hanxi `service.go:543-552` 同口径)**:试绑成功到上游
//! 真 bind 之间可被第三者抢走;本分配器**不做重试循环假装解决** —— 抢口成立时
//! 上游 bind 失败、引擎落 failed、文案点名端口,这比"扫到赢"的假确定性诚实。

use std::net::{Ipv4Addr, SocketAddrV4, TcpListener, TcpStream};
use std::time::Duration;

/// 候选扫描上限(hanxi `piik/service.go:84-88` portScanLimit=10 同值;
/// **红线,不可被调用方抬高** —— 无限扫会把"端口即互斥"变成端口扫雷)。
pub const SCAN_LIMIT: u16 = 10;

/// 通配试绑(即绑即放):`bind(0.0.0.0:p)` 成功 = 该口此刻可被上游监听。
/// 返回的 listener 立即 drop = close(hanxi `service.go:518-529`:成功即 `ln.Close()`)。
/// 不开任何 SO_REUSEADDR/独占豁免(std::net 默认就不开;开了是错的,见模块头注)。
pub fn port_bindable(port: u16) -> bool {
    TcpListener::bind(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, port)).is_ok()
}

/// 回环拨测:`connect(127.0.0.1:port)` TCP 握手成功即算 LISTEN,不发应用数据。
/// 逐字对齐 hanxi `piik/instance/probe.go:22-30`(DialTimeout 语义,无 ctx 取消面,
/// 超时硬顶;`probe.go:13-15` 原注「正常握手毫秒级,慢仅出现在半开/防火墙丢弃场景」)。
pub fn port_connectable(port: u16, timeout: Duration) -> bool {
    TcpStream::connect_timeout(
        &SocketAddrV4::new(Ipv4Addr::LOCALHOST, port).into(),
        timeout,
    )
    .is_ok()
}

/// 真分配:自 `base` 起逐个试绑,首个可绑即答;`SCAN_LIMIT` 个候选全占则报
/// [`AllPortsBusy`](hanxi `service.go:543-568` allocatePort 同款,**不重试**,
/// 见模块头注的 TOCTOU 声明)。
pub fn allocate(base: u16) -> std::result::Result<u16, AllPortsBusy> {
    allocate_with(base, SCAN_LIMIT, &mut port_bindable).ok_or(AllPortsBusy {
        base,
        limit: SCAN_LIMIT,
    })
}

/// 纯分配核(注入试绑判据,单测数得清扫描次数):候选 = `base..base+min(limit,SCAN_LIMIT)`,
/// 首个判真者胜;越过 u16 尾的候选直接截断(有界,不绕回不深扫)。
pub fn allocate_with(base: u16, limit: u16, bindable: &mut dyn FnMut(u16) -> bool) -> Option<u16> {
    let limit = limit.min(SCAN_LIMIT); // 红线收口:调用方给多大都不越过 10
    for i in 0..limit {
        let p = base.checked_add(i)?; // 越界即止(65535 附近不绕回)
        if bindable(p) {
            return Some(p);
        }
    }
    None
}

/// `SCAN_LIMIT` 口全占的失败分类。**文案点名「端口查杀」页**
/// (hanxi `piik/service.go:563-565` 同纪律:报占用人去向,不空喊"端口被占")。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllPortsBusy {
    pub base: u16,
    pub limit: u16,
}

impl std::fmt::Display for AllPortsBusy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let last = self.base.saturating_add(self.limit - 1);
        write!(
            f,
            "端口 {base}..{last} 共 {n} 个全部被占,本轮不继续外扩(有界红线):请到「端口查杀」页找出占用者,释放后重试",
            base = self.base,
            last = last,
            n = self.limit,
        )
    }
}

impl std::error::Error for AllPortsBusy {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        None
    }
}

/// 拨测超时的便捷壳(ReadyProbe::dial_ms → Duration)。
pub fn dial_timeout(ms: u64) -> Duration {
    Duration::from_millis(ms.max(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 注入判据的分配核:首个可绑即答,不越有界红线。
    #[test]
    fn scan_stops_at_first_free() {
        let mut tried = Vec::new();
        let got = allocate_with(8787, SCAN_LIMIT, &mut |p| {
            tried.push(p);
            p == 8790
        });
        assert_eq!(got, Some(8790));
        assert_eq!(
            tried,
            vec![8787, 8788, 8789, 8790],
            "扫描序必须自基准口 +1 递增"
        );
    }

    /// **有界红线**:limit 参数被调用方抬高也不越过 SCAN_LIMIT=10(hanxi
    /// service.go:84-88 portScanLimit;「绝不无限扫」的代码形态)。
    #[test]
    fn scan_is_hard_bounded_to_ten_candidates() {
        let mut count = 0u16;
        let got = allocate_with(1000, 9999, &mut |_| {
            count += 1;
            false
        });
        assert_eq!(got, None);
        assert_eq!(count, SCAN_LIMIT, "试绑次数越线: {count} > {SCAN_LIMIT}");
    }

    /// 全占失败分类的文案必须点名「端口查杀」页(hanxi service.go:563-565 同纪律)。
    #[test]
    fn all_busy_message_names_portkill_page() {
        let e = AllPortsBusy {
            base: 8787,
            limit: SCAN_LIMIT,
        };
        let msg = e.to_string();
        assert!(msg.contains("端口查杀"), "文案未点名端口查杀页: {msg}");
        assert!(
            msg.contains("8787") && msg.contains("8796"),
            "候选区间未列出: {msg}"
        );
    }

    /// u16 尾部边界:基准口贴近 65535 时不绕回、不 panic(checked_add 截断)。
    #[test]
    fn scan_does_not_wrap_past_u16_max() {
        let mut tried = Vec::new();
        let got = allocate_with(65534, SCAN_LIMIT, &mut |p| {
            tried.push(p);
            false
        });
        assert_eq!(got, None);
        assert_eq!(tried, vec![65534, 65535], "越过 65535 即止(不绕回 0)");
    }

    /// 真实试绑的三条自洽(全用自持 listener,不占固定口、不留监听):
    /// ① **通配口被占必判不可绑**(hanxi `service.go:518-529` 的试绑面本身就是
    ///    0.0.0.0 bind,这条直接钉它的主判据);
    /// ② 通配被占时**具体地址的 bind 反而能成**(Windows 实测方向:`bind(0.0.0.0)`
    ///    独占后 `bind(127.0.0.1:同口)` 仍成功 —— 这条是如实记账,说明试绑口径
    ///    **不会把"只占回环的占用者"误报成空闲**:若占用者占的是回环口,上游真
    ///    以 0.0.0.0 监听时会 bind 失败,失败面由 ready/上游 bind 兜出,不是我们的
    ///    试绑撒谎;要"回环占用也拦下"得加一路 `127.0.0.1` 补测——**hanxi 未做,
    ///    百工新增位在此声明,不做的原因同上:与上游真实监听面保持一致才可信**);
    /// ③ 对冷门空口连做两次 port_bindable 都成功 —— 若「即绑即放」漏放,
    ///    第二次必被自己泄漏的 socket 挡下(失败面确定,不受机器脸色)。
    #[test]
    fn bindable_detects_held_and_releases_immediately() {
        let held = TcpListener::bind("0.0.0.0:0").expect("OS 分配临时口(通配)");
        let port = held.local_addr().unwrap().port();
        assert!(
            !port_bindable(port),
            "通配 listener 在场却被判可绑(主判据失守)"
        );
        // 方向实证(见注释②):同口的回环 bind 在 Windows 仍可得
        let loopback = TcpListener::bind(("127.0.0.1", port));
        if let Ok(l) = loopback {
            drop(l);
        }
        drop(held);
        let free = TcpListener::bind("127.0.0.1:0").expect("OS 分配临时口");
        let port2 = free.local_addr().unwrap().port();
        drop(free);
        let first = port_bindable(port2);
        let second = port_bindable(port2);
        assert!(
            first && second,
            "试绑口未即绑即放: first={first} second={second}"
        );
    }
}
