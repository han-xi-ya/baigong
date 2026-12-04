//! S5 spike(bg-rpc 流控;载体在 bg-app 层,便于取 win32 度量):10 万行/秒日志注入,判据 = 不 OOM、不掉帧。
//! 运行:`cargo test -p bg-app --release --test spike_s5 -- --nocapture`
//!
//! 复现生产路径:emit_buffered(环形缓冲) → 每 16ms pump()(环形→总线) → 订阅端 try_recv 取干。
//! 注入侧不限速,真实测出"生产 > 消费"时的行为(这正是 frpc 日志风暴场景)。

use std::time::{Duration, Instant};

use bg_rpc::{Event, Router};

const CAP: usize = 2048; // 展示用,非断言源;bg-rpc 实际容量 = 每 module 一路 × 1000 行(flow::DEFAULT_CAPACITY,旧全局 2048 环已废)
const TARGET_RATE: usize = 100_000; // 行/秒(判据下限)

fn log_line(i: usize) -> Event {
    Event::LogLine {
        module: "frpc".into(),
        level: (i % 8) as u8,
        line: format!("2026-12-03 12:00:{:02}.{:03} [INFO] proxy tcp 7000 -> tunnel established seq={i} pad=xxxxxxxxxxxxxxxx", i % 60, i % 1000),
    }
}

#[test]
fn s5_backpressure_100k_lines() {
    let total: usize = TARGET_RATE * 10; // 10 秒风暴,共 100 万行
    let (router, _rx) = Router::new(64);
    let mut sub = router.subscribe();
    let mut consumed: usize = 0;
    let mut pump_ticks: usize = 0;

    let start = Instant::now();
    let mut last_flush = start;
    let mut max_tick_ms = 0.0f64;

    for i in 0..total {
        router.emit_buffered(log_line(i));
        // 16ms 泵:模拟 Slint 事件泵(UI 消费侧)
        if last_flush.elapsed() >= Duration::from_millis(16) {
            let t0 = Instant::now();
            let dropped = router.pump();
            while sub.try_recv().is_some() {
                consumed += 1;
            }
            let tick = t0.elapsed().as_secs_f64() * 1000.0;
            max_tick_ms = max_tick_ms.max(tick);
            // dropped 计数在 LogStream 折叠注记里,不进消费数
            let _ = dropped;
            pump_ticks += 1;
            last_flush = t0;
        }
    }
    // 收尾泵干
    let mut tail_ms: f64 = 0.0;
    loop {
        let t0 = Instant::now();
        router.pump();
        let before = consumed;
        while sub.try_recv().is_some() {
            consumed += 1;
        }
        tail_ms = tail_ms.max(t0.elapsed().as_secs_f64() * 1000.0);
        if consumed == before {
            break;
        }
    }

    let secs = start.elapsed().as_secs_f64();
    let rate = total as f64 / secs;
    let rss = bg_win32::metrics::peak_working_set_mb();

    println!("S5 结果({secs:.2}s):");
    println!("  注入速率      = {rate:.0} 行/秒 (目标 >= {TARGET_RATE})");
    println!("  环形容量      = {CAP} (封顶,溢出折叠)");
    println!(
        "  pump 尖峰     = {max_tick_ms:.3} ms (帧预算 16ms 的 {:.1}%)",
        max_tick_ms / 16.0 * 100.0
    );
    println!("  尾批          = {tail_ms:.3} ms");
    println!("  泵次          = {pump_ticks}");
    println!("  进程峰值WS    = {rss:.1} MB");

    assert!(rate >= TARGET_RATE as f64, "注入速率不足: {rate}");
    assert!(max_tick_ms < 16.0, "pump 尖峰超帧预算: {max_tick_ms:.3}ms");
    if rss >= 0.0 {
        assert!(rss < 60.0, "峰值内存超 M1 预算: {rss:.1}MB");
    }
}
