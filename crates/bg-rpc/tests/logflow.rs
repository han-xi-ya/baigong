//! S5 判据钉死测试(ARCHITECTURE §8:10 万行/秒不 OOM 不掉帧)。
//! 原则:flush 时序全部走**注入的假时钟**(u64 单调毫秒),零真 sleep;
//! `Instant` 只用于吞吐下限断言(注入 100k 行/秒必须跑进 1 秒墙钟,超了 = 有隐性阻塞/拷贝)。
//! 运行口径与 bg-app `spike_s5.rs` 一致:`cargo test -p bg-rpc --release --test logflow`
//! (debug 下 format! 洪峰可能压不满速率线,那测的是编译器不是流控)。

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bg_rpc::flow::{FlowConfig, FlowStats, LineMask, LogFlow, Pushed, TRUNCATED_MARK};
use bg_rpc::{Event, Router};

fn line_text(ev: &Event) -> &str {
    match ev {
        Event::LogLine { line, .. } => line,
        other => panic!("expected LogLine, got {other:?}"),
    }
}

/// S5 主案:100 万行 = 10 万行/秒 × 10 秒的单次突发,假时钟每 16ms 成批取走。
/// 断言:驻留行数/字节恒有界;计数守恒(投递 + 驻留 + 折叠 + 拒写 + 空行 == 注入);
/// 注入速率 ≥ 100k 行/秒(墙钟下限,证"不阻塞");批次大小被阈值钉住(帧预算)。
#[test]
fn s5_burst_is_bounded_counts_exact_and_never_blocks() {
    const TOTAL: u64 = 1_000_000; // 10 万行/秒 × 10s
                                  // 假时钟:100k 行/秒 ⇒ 第 i 行到达于 i/100 毫秒。
    let mut f = LogFlow::default();
    let mut delivered: u64 = 0;
    let mut batches: u64 = 0;
    let mut max_hold = 0usize;
    let mut max_hold_bytes = 0usize;
    let mut max_batch = 0usize;

    let wall = Instant::now();
    for i in 0..TOTAL {
        let now_ms = i / 100; // 10000 行/毫秒 ⇒ 恰好 100k 行/秒的注入节拍(账面上)
        assert_eq!(
            f.push_line(
                1,
                now_ms,
                "frpc",
                0,
                format!("log line seq={i} pad=xxxxxxxx")
            ),
            Pushed::Accepted
        );
        if let Some((batch, _dropped)) = f.drain_if_due(now_ms) {
            delivered += batch.len() as u64;
            batches += 1;
            max_batch = max_batch.max(batch.len());
        }
        max_hold = max_hold.max(f.hold());
        max_hold_bytes = max_hold_bytes.max(f.hold_bytes());
    }
    let (tail, _) = f.drain();
    delivered += tail.len() as u64;
    let secs = wall.elapsed().as_secs_f64();
    let rate = TOTAL as f64 / secs;

    let st = f.stats();
    // 有界:永不过容量;驻留字节 ≤ 容量 × 单行上限(硬顶,见 DEFAULT_CAPACITY ④)
    assert!(
        max_hold <= FlowConfig::default().capacity,
        "驻留 {max_hold} 超容量"
    );
    assert!(
        max_hold_bytes
            <= FlowConfig::default().capacity * (bg_rpc::MAX_LINE_BYTES + TRUNCATED_MARK.len()),
        "驻留字节破硬顶: {max_hold_bytes}"
    );
    // 常规行长(本测 ~55B)下实际驻留内存应为 KB 级而非 MB 级
    assert!(
        max_hold_bytes < 1 << 20,
        "常规行长下驻留超 1MB: {max_hold_bytes}"
    );
    // 计数守恒,一条不多不少
    assert_eq!(
        delivered + st.hold as u64 + st.dropped + st.stale + st.ignored,
        TOTAL,
        "守恒破坏: delivered={delivered} dropped={} stale={} ignored={}",
        st.dropped,
        st.stale,
        st.ignored
    );
    // 消费者全程跟得上(每轮推进假时钟并按双触发取批)⇒ **必须零折叠**:环被持续抽干,
    // 驻留永不超过阈值,到不了容量就不该丢一行。此断言能抓出"drain 不消费环"
    // (环越堆越满、dropped 冒烟)这类真 bug;有折叠的路径由
    // storm_without_consumer_...(裸灌)与 stuttering_consumer_...(间歇停顿)钉住。
    assert_eq!(
        st.dropped, 0,
        "消费者跟得上的路径必须零丢失;有丢失说明批投递没把行从环里抽走"
    );
    assert!(
        max_hold <= FlowConfig::default().flush_threshold,
        "跟得上时驻留不该越过阈值: 峰驻留={max_hold}"
    );
    // 批大小被阈值钉住(帧预算),窗口兜底:批数 ≈ 每 16ms + 每 256 行
    assert!(max_batch <= FlowConfig::default().capacity);
    assert!(batches >= TOTAL / (FlowConfig::default().capacity as u64 * 2));
    // 吞吐下限:S5 判据
    assert!(
        rate >= 100_000.0,
        "注入速率 {rate:.0} 行/秒 < 10 万/秒(存在隐性阻塞或重拷贝)"
    );
    println!("S5(bg-rpc 层): {TOTAL} 行 {secs:.3}s = {rate:.0} 行/秒, 批={batches}, 峰批={max_batch}, 峰驻留={max_hold}/{max_hold_bytes}B, 折叠={}", st.dropped);
}

/// 无消费者裸突发:整 100k 行同刻灌入,无人取批 —— 环仍封顶、生产仍不堵、
/// 折叠计数精确(这正是"管道满不得卡被托管进程"的传输面等价判据)。
#[test]
fn storm_without_consumer_drops_oldest_and_keeps_latest() {
    const BURST: u64 = 100_000; // 10 万行/秒量级的单次突发
    let mut f = LogFlow::default();
    let wall = Instant::now();
    for i in 0..BURST {
        assert_eq!(
            f.push_line(1, 0, "frpc", 6, format!("L{i}")),
            Pushed::Accepted
        );
        assert!(f.hold() <= FlowConfig::default().capacity);
    }
    let inject = wall.elapsed();
    let (batch, dropped) = f.drain();
    let cap = FlowConfig::default().capacity as u64;
    assert_eq!(batch.len() as u64, cap);
    assert_eq!(dropped, BURST - cap);
    // 丢旧留新:批内最后一行必须是最新一条
    assert_eq!(line_text(batch.last().unwrap()), format!("L{}", BURST - 1));
    assert_eq!(line_text(&batch[0]), format!("L{}", BURST - cap));
    // 不阻塞:10 万行注入(含格式化)须远快于 1 秒
    assert!(
        inject < Duration::from_secs(1),
        "裸注入耗时 {inject:?} — 疑似隐性等待"
    );
}

/// 混合路径(真实形态:UI 掉帧/主线程忙 ⇒ 消费者间歇停顿):每周期前段停止取批,
/// 环被堆满后必须折叠旧行,但守恒精确、批尾仍是最新行、生产端全程不堵。
/// 假时钟,零真 sleep。与 s5_burst(跟得上 ⇒ 零丢)互为对偶,合起来钉死"折叠只在
/// 消费不上的窗口发生"。
#[test]
fn stuttering_consumer_folds_oldest_and_stays_conserved() {
    const TOTAL: u64 = 100_000; // 10 万行/秒量级 × 1s(假时钟 i/100)
    const CYCLE: u64 = 4_000; // 周期:前段消费,后段停顿
    const RESUME: u64 = 2_000; // 前 2000 行取批;后 2000 行停 —— TOTAL 恰为整周期,
                               // 循环收尾落在停段 ⇒ 末批可精确钉为"最新 cap 行"
    let mut f = LogFlow::default();
    let mut delivered = 0u64;
    let mut max_hold = 0usize;
    for i in 0..TOTAL {
        let now_ms = i / 100;
        // ④ 停顿期生产者恒 Accepted:折叠顶掉旧行,永不回头堵读线程(管道判据)
        assert_eq!(
            f.push_line(1, now_ms, "frpc", 0, format!("S{i}")),
            Pushed::Accepted
        );
        if i % CYCLE < RESUME {
            if let Some((batch, _)) = f.drain_if_due(now_ms) {
                delivered += batch.len() as u64;
            }
        }
        max_hold = max_hold.max(f.hold());
    }
    let (batch, _) = f.drain();
    let st = f.stats();
    let cap = FlowConfig::default().capacity as u64;
    // ① 停顿期必然发生折叠(环堆到容量)
    assert!(
        st.dropped > 0,
        "消费者停 20ms 就堆过容量,dropped 竟为 0 = 闸没开"
    );
    // ② 守恒精确:投递 + 末批 + 折叠 == 注入(一条不多不少)
    assert_eq!(
        delivered + batch.len() as u64 + st.dropped + st.stale + st.ignored,
        TOTAL,
        "停顿场景守恒破坏: delivered={delivered} 末批={} dropped={} stale={} ignored={}",
        batch.len(),
        st.dropped,
        st.stale,
        st.ignored
    );
    // ③ 末批 = 最新 cap 行(丢旧留新):首尾两端都钉死
    assert_eq!(batch.len() as u64, cap, "末轮停顿时环必须被堆满");
    assert_eq!(line_text(batch.last().unwrap()), format!("S{}", TOTAL - 1));
    assert_eq!(line_text(&batch[0]), format!("S{}", TOTAL - 1 - (cap - 1)));
    assert!(max_hold <= FlowConfig::default().capacity);
}

/// 多线程真并发:两个生产线程(模拟 stdout/stderr 双泵)+ 一个慢消费线程,
/// 零 sleep 纯抢占 —— 生产完成即证"消费跟不上时生产者不被堵"。守恒账全对。
#[test]
fn producers_never_block_behind_slow_consumer() {
    const PER_PRODUCER: u64 = 100_000;
    let flow = Arc::new(Mutex::new(LogFlow::default()));
    let clock = Arc::new(AtomicU64::new(0));
    let delivered = Arc::new(AtomicU64::new(0));

    let mut threads = Vec::new();
    for p in 0..2 {
        let flow = flow.clone();
        let clock = clock.clone();
        threads.push(std::thread::spawn(move || {
            for i in 0..PER_PRODUCER {
                // 假时钟由生产线程自己推进(100k 行/秒 ⇒ 每 10 行 +1ms)
                let now = clock.fetch_add(1, Ordering::Relaxed) / 100;
                let mut f = flow.lock().unwrap();
                let r = f.push_line(1, now, "frpc", p as u8, format!("p{p}-L{i}"));
                drop(f);
                assert_eq!(r, Pushed::Accepted); // 消费者再慢,新行也不得被拒 —— 只丢旧
            }
        }));
    }
    {
        // 慢消费:只在"到点"时取批;拿锁但拿不到批是常态(它才是可等的一方)。
        // 生产侧计数跑满后**无条件清尾** —— 假时钟不再推进,尾批可能永远等不到
        // 窗口到点,不主动收就会死转;漏收的行由 hold 计入守恒,不丢账。
        let flow = flow.clone();
        let delivered = delivered.clone();
        let clock = clock.clone();
        threads.push(std::thread::spawn(move || loop {
            let (batch, finished) = {
                let mut f = flow.lock().unwrap();
                let now = clock.load(Ordering::Relaxed) / 100;
                match f.drain_if_due(now) {
                    Some((b, _)) => (b, false),
                    None => {
                        if clock.load(Ordering::Relaxed) >= PER_PRODUCER * 2 {
                            (f.drain().0, true)
                        } else {
                            (Vec::new(), false)
                        }
                    }
                }
            };
            if !batch.is_empty() {
                delivered.fetch_add(batch.len() as u64, Ordering::Relaxed);
            }
            if finished {
                break;
            }
        }));
    }
    let wall = Instant::now();
    for t in threads {
        t.join().unwrap();
    }
    let st = flow.lock().unwrap().stats();
    let delivered = delivered.load(Ordering::Relaxed);
    let total = PER_PRODUCER * 2;
    assert_eq!(
        delivered + st.hold as u64 + st.dropped,
        total,
        "并发守恒破坏: delivered={delivered} hold={} dropped={}",
        st.hold,
        st.dropped
    );
    assert!(st.hold <= FlowConfig::default().capacity);
    assert!(
        total as f64 / wall.elapsed().as_secs_f64() >= 100_000.0,
        "并发注入速率跌破 10 万/秒"
    );
}

/// 双触发(假时钟钉死):阈值到即发,不等窗;窗口到才发,不许提前。
#[test]
fn dual_trigger_window_and_threshold_fake_clock() {
    let mut f = LogFlow::default();
    // 255 行:未到阈值,未到窗口
    for i in 0..(bg_rpc::FLUSH_THRESHOLD as u64 - 1) {
        f.push_line(1, 100, "m", 0, format!("L{i}"));
    }
    assert!(!f.due(100));
    assert!(!f.due(115)); // 窗口 16ms:100+15 未到点
    assert!(f.due(116)); // 窗口触发
    assert_eq!(
        f.drain_if_due(116).unwrap().0.len(),
        bg_rpc::FLUSH_THRESHOLD - 1
    );
    // 第 256 行:同一毫秒立刻成批
    for i in 0..bg_rpc::FLUSH_THRESHOLD as u64 {
        f.push_line(1, 200, "m", 0, format!("B{i}"));
    }
    assert!(f.due(200), "阈值触发失效");
    assert_eq!(
        f.drain_if_due(200).unwrap().0.len(),
        bg_rpc::FLUSH_THRESHOLD
    );
    // 空环永不 due
    assert!(!f.due(u64::MAX));
}

/// 行长上限:截断 + 行内可见标记 + 计数;UTF-8 边界安全。
/// 代价声明(见 flow.rs push_line 注释):hanxi 超限整泵终止(instance.go:572,596-601),
/// 百工改截断续读 —— 本测试钉住"续读"行为:超限后下一行仍必须入账。
#[test]
fn oversize_line_truncates_counts_and_pump_survives() {
    let mut f = LogFlow::default();
    let huge = "A".repeat(bg_rpc::MAX_LINE_BYTES * 2);
    assert_eq!(f.push_line(1, 0, "m", 0, huge), Pushed::Accepted);
    assert_eq!(f.push_line(1, 0, "m", 0, "still alive"), Pushed::Accepted); // 续读,非终止
    let (batch, _) = f.drain();
    assert_eq!(batch.len(), 2);
    let first = line_text(&batch[0]);
    assert!(first.ends_with(TRUNCATED_MARK));
    assert_eq!(first.len(), bg_rpc::MAX_LINE_BYTES + TRUNCATED_MARK.len());
    assert_eq!(line_text(&batch[1]), "still alive");
    let st = f.stats();
    assert_eq!(st.truncated, 1);
    // 驻留字节上界:环满也破不了 capacity × (max_line + mark)
    assert!(
        st.hold_bytes <= bg_rpc::DEFAULT_CAPACITY * (bg_rpc::MAX_LINE_BYTES + TRUNCATED_MARK.len())
    );
    // UTF-8:多字节字符跨边界不得 panic、不得切半字
    let mut g = LogFlow::new(FlowConfig {
        max_line_bytes: 7,
        ..Default::default()
    });
    g.push_line(1, 0, "m", 0, "汉".repeat(5));
    let (batch, _) = g.drain();
    assert_eq!(line_text(&batch[0]), format!("汉汉{TRUNCATED_MARK}"));
}

/// 脱敏钩子:默认恒等;注册后**入环前**生效,事件载荷里永不得见明文。
/// 顺序判据:先脱敏后截断 —— 构造"密钥尾部恰好被截断线切开"的行,若先截断,
/// 匹配锚残段将带出明文。
#[test]
fn mask_hooks_fire_before_ring_not_after() {
    // 默认恒等
    let mut f = LogFlow::new(FlowConfig {
        max_line_bytes: 32,
        ..Default::default()
    });
    f.push_line(1, 0, "m", 0, "plain passthrough");
    assert_eq!(line_text(&f.drain().0[0]), "plain passthrough");

    let mut f = LogFlow::new(FlowConfig {
        max_line_bytes: 32,
        ..Default::default()
    });
    let seen = Arc::new(AtomicU64::new(0));
    let seen_c = seen.clone();
    let mask: LineMask = Arc::new(move |l| {
        seen_c.fetch_add(1, Ordering::Relaxed);
        l.replace("hunter2", "***")
    });
    f.set_mask(mask);
    // 密钥必须**骑跨截断线**(bytes 29..36,截断点 32):若先截后遮,残留明文 "hun"
    // 的匹配锚已被切断,hunter2 永远遮不掉;先遮后截则 "***" 完整落进截断前缀。
    let line = format!("{}hunter2{}", "x".repeat(29), "y".repeat(20));
    f.push_line(1, 0, "m", 0, line);
    let (batch, _) = f.drain();
    let out = line_text(&batch[0]);
    assert!(!out.contains("hun"), "残段明文进了事件: {out}");
    assert!(out.contains("***"), "脱敏未生效(顺序疑为截断在前): {out}");
    assert_eq!(seen.load(Ordering::Relaxed), 1);
    assert_eq!(f.stats().truncated, 1, "该行同时应触发截断");
}

/// 代际守卫:restart 后旧代写入被拒且不占位;计数可见。Router 层同链路。
#[test]
fn generation_guard_rejects_old_pump() {
    let mut f = LogFlow::with_capacity(4);
    f.push_line(1, 0, "m", 0, "gen1-line");
    let g2 = f.restart();
    assert_eq!(g2, 2);
    for i in 0..10 {
        assert_eq!(
            f.push_line(1, 1, "m", 0, format!("ghost{i}")),
            Pushed::Stale
        );
    }
    assert_eq!(f.hold(), 1, "旧泵行不得占新账的位");
    assert_eq!(f.stats().stale, 10);
    assert_eq!(f.push_line(g2, 1, "m", 0, "gen2-line"), Pushed::Accepted);
    let (batch, dropped) = f.drain();
    assert_eq!(batch.len(), 2);
    assert_eq!(dropped, 0, "ghost 行是拒写,不是折叠,不得混进 dropped");
}

/// Router 兼容面:bg-app pump.rs 原样可用(emit_buffered → pump → try_recv),
/// pump_due 双触发经 Router 生效;跨模块互不折叠;订阅端 Lagged 可见。
#[test]
fn router_compat_surface_and_bus_lag_accounting() {
    let (router, _rx) = Router::new(4);
    router.subscribe(); // 占位订阅者,防 emit 无订阅报错路径差异

    // 兼容:非 LogLine(Progress)也照常成批
    router.emit_buffered(Event::Progress {
        request_id: 1,
        task: "install".into(),
        module: "frpc".into(),
        done: 3,
        total: 10,
        desc: String::new(),
    });
    let mut sub = router.subscribe();
    assert!(router.pump() == 0);
    match sub.try_recv() {
        Some(Event::Progress { done, .. }) => assert_eq!(done, 3),
        other => panic!("Progress 批路丢事件: {other:?}"),
    }

    // pump_due:刚入环未到点 → 不投递;假时钟推到窗尾 → 投递
    let g = router.generation("ddns");
    for i in 0..5 {
        assert_eq!(
            router.emit_log("ddns", g, 0, format!("D{i}"), 0),
            Pushed::Accepted
        );
    }
    let mut sub2 = router.subscribe();
    assert_eq!(router.pump_due(1), 0); // now=1 < 0+16,不足 256 → 未到点
    assert_eq!(sub2.try_recv().map(|_| ()), None, "未到点不得抢跑");
    assert_eq!(router.pump_due(16), 0);
    let got: Vec<Event> = std::iter::from_fn(|| sub2.try_recv()).collect();
    assert_eq!(got.len(), 5);

    // 跨模块隔离:a 路风暴不折叠 b 路(每 module 一环)
    let (router, _rx) = Router::new(4);
    router.subscribe();
    let ga = router.generation("a");
    for i in 0..5_000u64 {
        router.emit_log("a", ga, 0, format!("A{i}"), 0);
    }
    let gb = router.generation("b");
    router.emit_log("b", gb, 0, "B0", 0);
    let (sa, sb): (FlowStats, FlowStats) = (router.stats("a"), router.stats("b"));
    assert_eq!(sa.dropped, 5_000 - bg_rpc::DEFAULT_CAPACITY as u64);
    assert_eq!(sb.dropped, 0);
    assert_eq!(router.hold(), bg_rpc::DEFAULT_CAPACITY + 1);
    // 内存硬顶探针
    assert!(
        router.hold_bytes()
            <= bg_rpc::DEFAULT_CAPACITY * (bg_rpc::MAX_LINE_BYTES + TRUNCATED_MARK.len()) * 2
    );

    // Lagged 可见:直发洪峰打爆总线时,try_recv 不吞错、计数如实、余批继续
    let (router, _rx) = Router::new(4);
    let mut sub3 = router.subscribe();
    for i in 0..3_000u64 {
        router.emit(Event::LogLine {
            module: "f".into(),
            level: 0,
            line: format!("X{i}"),
        });
    }
    let mut got = 0;
    while sub3.try_recv().is_some() {
        got += 1;
    }
    let lag = sub3.take_lagged();
    assert!(
        got > 0 && lag > 0,
        "Lagged 应被计数且泵继续: got={got} lag={lag}"
    );
    assert_eq!(
        got + lag as usize,
        3_000,
        "总线侧守恒: 投递+滞后 == 直发总数"
    );
    assert_eq!(sub3.take_lagged(), 0, "取走后清零");
}
