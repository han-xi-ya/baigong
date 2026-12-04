//! 端口试绑分配器取证(TASKS-PIIK.md §2 #1)。
//! 纪律:只用 `127.0.0.1:0` / `0.0.0.0:0` 自持 listener 占位,**不监听固定口、
//! 不启任何服务**;失败文案与有界红线是断言主体。

mod common;

use std::net::{SocketAddr, TcpListener};

use bg_process::ports::{self, AllPortsBusy, SCAN_LIMIT};

fn bind_wild_any() -> (TcpListener, u16) {
    let l = TcpListener::bind("0.0.0.0:0").expect("OS 分配临时口");
    let p = l.local_addr().expect("addr").port();
    (l, p)
}

/// **占满 10 口 → 有界报错、文案点名「端口查杀」页**。
/// 占位用 0.0.0.0 自持 listener(与试绑同面;`piik/service.go:518-529` 口径)。
/// 连号起占允许机器竞态:占不满(第三方抢位)时整体滑窗重试,仍不满则跳过并如实说。
#[test]
fn ten_busy_candidates_bail_with_portkill_pointer() {
    // anchor 只是个锚位起点(持有到函数尾自然释放,不占断言名额)
    let (_anchor, p0) = bind_wild_any();
    let mut held: Vec<TcpListener> = Vec::new();
    let mut base = p0;
    'attempt: for _ in 0..32 {
        held.clear();
        for k in 0..SCAN_LIMIT {
            let Some(port) = base.checked_add(k) else {
                base = 1024;
                continue 'attempt;
            };
            match TcpListener::bind(SocketAddr::from(([0, 0, 0, 0], port))) {
                Ok(l) => held.push(l),
                Err(_) => {
                    // 该位被第三方占了:滑一格重来(不是断言失败)
                    base = base.saturating_add(1);
                    continue 'attempt;
                }
            }
        }
        break; // held 里 10 个连号口全在我手
    }
    if held.len() != SCAN_LIMIT as usize {
        eprintln!("SKIP: 本机拿不到 10 个连号空闲口(竞态),有界性与文案改由注入核钉");
        let e = AllPortsBusy {
            base: 8787,
            limit: SCAN_LIMIT,
        };
        assert!(e.to_string().contains("端口查杀"));
        return;
    }
    let err = ports::allocate(base)
        .expect_err("10 口被自持 listener 占满,必须拒绝分配(且不越界扫第 11 个)");
    let msg = err.to_string();
    assert!(
        msg.contains("端口查杀"),
        "失败文案未点名「端口查杀」页: {msg}"
    );
    assert!(msg.contains(&base.to_string()), "文案未列基准口: {msg}");
    // (TOCTOU 如实声明:allocate 成功 ≠ 上游真 bind 得到;本轮不做重试循环假装解决,
    //  判据见 ports.rs 模块头注 —— 无自动化面能钉「不重试」,它是代码形状:核函数
    //  是单趟 for,测试 `scan_stops_at_first_free` 钉的就是这唯一一趟。)
}

/// **分配结果不得落盘**(hanxi `piik/store.go:9-16`「落盘反而制造假账」)的结构钉法:
/// 引擎对外的全部快照面 [`bg_process::InstanceState`] 的字段名里**不存在端口位** ——
/// 分配口只活在 Guard 内存字段,任何经 state 的持久化通道(UI 快照/journal/事件)
/// 都不可能把它带上盘。字段名集合钉死,加字段就红。
#[test]
fn allocated_port_has_no_persistence_surface() {
    let json = serde_json::to_value(bg_process::InstanceState::default()).expect("序列化");
    let keys: Vec<&String> = json.as_object().expect("对象").keys().collect();
    for forbidden in ["port", "addr", "listen", "endpoint"] {
        assert!(
            keys.iter().all(|k| !k.to_lowercase().contains(forbidden)),
            "InstanceState 出现端口类字段({forbidden})= 落盘通道被打开: {keys:?}"
        );
    }
    // Lifecycle 序列化同样不得藏端口
    let lc = serde_json::to_value(bg_process::Lifecycle::Running).unwrap();
    assert_eq!(lc, serde_json::json!("Running"));
}

/// 真分配器的有界返回:基准口被自持 listener 占 → 结果要么是窗口内的另一个可绑口,
/// 要么是明确的全占错误;无论哪边,都不许返回**被占的那个口**。
#[test]
fn allocate_skips_held_base() {
    let (held, p) = bind_wild_any();
    match ports::allocate(p) {
        Ok(got) => {
            assert_ne!(got, p, "把在占的口分了出去");
            assert!(got > p && got - p <= SCAN_LIMIT, "返回越过窗口: {got}");
        }
        Err(e) => {
            assert_eq!(e.base, p);
            assert_eq!(e.limit, SCAN_LIMIT);
        }
    }
    drop(held);
}
