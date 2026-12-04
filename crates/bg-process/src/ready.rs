//! 就绪双因子轮询(TASKS-PIIK.md §2 #2)。
//!
//! 判据核 = hanxi `piik/instance/prober.go:70-73` 的 `readyFact` 纯函数合取
//! `port > 0 && probe.ProcessRunning() && probe.PortListening(port)`:
//! **进程名在场 ∧ 分配端口回环可连** —— 「进程活着」单独一律不判成功
//! (hanxi `service.go:76,750-758` 的 readyTimeout 语义;spec 核见
//! [`bg_artifact::spec::ReadyProbe::satisfied`],本模块只加轮询循环与真判据接线)。
//! 轮询形状对齐 hanxi `instance.go:695-711` WaitReady:check → 查 deadline → sleep,
//! 间隔 150ms(`prober.go:65-68` probePollInterval,内核同值 `supervisor/engine.go:19-20`),
//! 总超时 20s(`service.go:76` readyTimeout,spec 位 `ReadyProbe::timeout_ms`)。
//!
//! **孙进程不作存在性判据**(hanxi `piik/instance/probe.go:8-12` 原文):
//! runtime 双 exe(piik-capture/cloudflared)是可选载荷,仅 LAN 邀请/公网隧道开启时在场;
//! 因子一只认 `ReadyProbe::process_name`(= 主 exe 名,piik 为 `piik-app.exe`)。
//! 百工消费面天然满足:`bg_win32::process::pids_by_name` 按**全名**大小写不敏感比较,
//! 异名孙进程根本进不了名单 —— 但**方言不许把孙进程名填进 process_name**,
//! 这条纪律的钉法见 `tests/ready_dual_factor.rs` 的合取矩阵。

use std::time::Duration;

use bg_artifact::spec::ReadyProbe;

use crate::ports;

/// 纯轮询核(时钟与睡眠注入,超时路径零真 sleep —— 与 `guard::quit_step` 同纪律)。
/// `live` = 进程名在场判据;`listen` = 端口回环可连判据。
/// 返回:双因子在 timeout 内成立 = true;到点仍缺一角 = false(**不猜、不降级**)。
pub fn wait_ready(
    probe: &ReadyProbe,
    port: u16,
    live: &mut dyn FnMut() -> bool,
    listen: &mut dyn FnMut(u16) -> bool,
    now_ms: &dyn Fn() -> u64,
    sleep: &dyn Fn(Duration),
) -> bool {
    let started = now_ms();
    loop {
        let running = live();
        // require_port=false 的降级档(airsnip/flclash 单因子型,spec 注释要求给出理由):
        // 端口因子不参与合取
        let listening = if probe.require_port {
            listen(port)
        } else {
            true
        };
        if probe.satisfied(running, listening) {
            return true;
        }
        if now_ms().saturating_sub(started) >= probe.timeout_ms {
            return false;
        }
        sleep(Duration::from_millis(probe.poll_ms));
    }
}

/// 真时钟/真睡眠/真判据接线(供 `Guard::wait_ready` 与集成测试复用)。
/// - 进程因子:`bg_win32::process::pids_by_name` 在场口径(非裸快照,见其文档);
/// - 端口因子:[`ports::port_connectable`] 回环拨测,超时 = `probe.dial_ms`
///   (hanxi `probe.go:13-15` 400ms 硬顶,无取消面 —— 循环侧按 poll 节奏等它跑完)。
pub fn wait_ready_real(probe: &ReadyProbe, port: u16) -> bool {
    let name = probe.process_name.clone();
    let timeout = ports::dial_timeout(probe.dial_ms);
    wait_ready(
        probe,
        port,
        &mut || !bg_win32::process::pids_by_name(&name).is_empty(),
        &mut |p| ports::port_connectable(p, timeout),
        &crate::guard::now_ms,
        &|d| std::thread::sleep(d),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use bg_artifact::spec::ReadyProbe;

    /// 假时钟步进的轮询核:check → deadline → sleep(hanxi `instance.go:695-711`
    /// WaitReady 的循环形状;零真 sleep,超时路径用假数据钉住 —— 同 guard::quit_step 纪律)。
    fn probe() -> ReadyProbe {
        ReadyProbe {
            process_name: "piik-app.exe".into(),
            require_port: true,
            poll_ms: 150,
            timeout_ms: 2_000,
            dial_ms: 400,
        }
    }

    /// **进程活着 + 端口不通 = not ready**(任务书验收判据 3 的纯函数形态;
    /// hanxi prober.go:70-73 readyFact 合取 —— 「进程活着」单独永不判成功)。
    /// 假时钟用 Cell(now 与 sleep 两条 &dyn Fn 共享同一可变状态,Cell 让两者都只
    /// 拿不可变借用 —— E0502 的无聊规避,不影响判据)。
    #[test]
    fn process_alive_but_port_dead_is_not_ready() {
        let clock = std::cell::Cell::new(0u64);
        let sleeps = std::cell::Cell::new(0u32);
        let now = || clock.get();
        let sleep = |_: std::time::Duration| {
            clock.set(clock.get() + 150);
            sleeps.set(sleeps.get() + 1);
        };
        let ok = wait_ready(
            &probe(),
            8787,
            &mut || true,   // 进程因子恒真(「进程在场」是最容易被误当成功的半边)
            &mut |_| false, // 端口因子恒假
            &now,
            &sleep,
        );
        assert!(!ok, "进程活着就把双因子判成就绪 = 假状态回归");
        // 轮询节奏 = timeout/poll(2000/150 → 第 14 拍 check 时已越 deadline)
        assert!(
            sleeps.get() >= 13,
            "轮询未到超时线就返回: {:?}",
            sleeps.get()
        );
        assert!(clock.get() >= 2_000);
    }

    /// 双角齐了才算:迟到的端口(第 N 拍起可连)必须被等到。
    #[test]
    fn ready_requires_both_factors_true() {
        let clock = std::cell::Cell::new(0u64);
        let mut beats = 0u32;
        let ok = wait_ready(
            &probe(),
            8787,
            &mut || true,
            &mut |_| {
                beats += 1;
                beats >= 3 // 前两拍端口还没起来
            },
            &|| clock.get(),
            &|_: std::time::Duration| clock.set(clock.get() + 150),
        );
        assert!(ok, "双因子达成后仍报未就绪");
    }

    /// 进程缺席同样不判成功(合取的另一半不许被端口单角顶掉);
    /// require_port=false 的降级档(airsnip 型)只看进程 —— 两档互不越界。
    #[test]
    fn factor_matrix() {
        let mut p = probe();
        // 只有端口,没有进程 → 不 ready(假时钟必须步进,否则超时线永不抵达)
        let clock = std::cell::Cell::new(0u64);
        let ok = wait_ready(
            &p,
            8787,
            &mut || false,
            &mut |_| true,
            &|| clock.get(),
            &|_: std::time::Duration| clock.set(clock.get() + 150),
        );
        assert!(!ok);
        // 降级档:进程单因子(第一拍即成立,时钟不参战)
        p.require_port = false;
        let ok = wait_ready(
            &p,
            0,
            &mut || true,
            &mut |_| false,
            &|| 0,
            &|_: std::time::Duration| {},
        );
        assert!(ok, "require_port=false 时端口不该拦路");
    }
}
