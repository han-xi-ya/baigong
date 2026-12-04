//! 更新账本回归(离线,无网络):回灌只留"真有待装新版"的条目。
//! 判据来自 hanxi #93 幽灵态:卸载后/已追平的账目必须剔掉,否则红点永不灭。
use std::sync::{Arc, Mutex};

use bg_app::{radar, Core};
use bg_rpc::{Event, Router};

#[test]
fn restore_keeps_only_live_update_entries() {
    let tmp = std::env::temp_dir().join(format!("bgradar_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let versions = tmp.join("versions");
    let state = tmp.join("state");
    std::fs::create_dir_all(&state).unwrap();

    // airsnip 已装 1.1.1(账目指向 1.2.0 → 该亮);frpc 已装 0.61.0(账目同版 → 剔);
    // openidea 完全没装(无红点可回灌 → 剔)
    std::fs::create_dir_all(versions.join("airsnip").join("1.1.1")).unwrap();
    std::fs::create_dir_all(versions.join("frpc").join("0.61.0")).unwrap();
    std::fs::write(
        state.join("updates.json"),
        serde_json::json!({
            "checked_at": 1u64,
            "available": {
                "airsnip": { "from": "1.1.1", "to": "1.2.0", "pre": false },
                "frpc": { "from": "0.60.0", "to": "0.61.0", "pre": false },
                "openidea": { "from": "", "to": "1.9.0", "pre": false },
                "ghost-not-in-registry": { "from": "1", "to": "2", "pre": false }
            }
        })
        .to_string(),
    )
    .unwrap();

    let (router, _rx) = Router::new(8);
    let core = Arc::new(Core {
        runtime: tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap(),
        router: router.clone(),
        registry: Arc::new(bg_modules::Registry::from_inventory()),
        versions_root: versions.clone(),
        data_root: tmp.clone(),
        state_root: state.clone(),
        guards: Arc::new(Mutex::new(Default::default())),
        hosted_inflight: Mutex::new(Default::default()),
        kill_tokens: Mutex::new(Default::default()),
        radar_stop: Arc::new(std::sync::atomic::AtomicBool::new(false)),
    });
    let mut sub = router.subscribe();

    assert_eq!(radar::restore(&core), 1, "只该回灌一条真待装");
    let event = sub.try_recv().expect("应发出一条 UpdateFound");
    let Event::UpdateFound { module, to, .. } = event else {
        panic!("期望 UpdateFound,得 {event:?}")
    };
    assert_eq!(module, "airsnip");
    assert_eq!(to, "1.2.0");
    assert!(sub.try_recv().is_none(), "不该有多余回灌");

    // 剔账必须回写,否则下次启动还是幽灵
    let ledger = bg_kernel::jsonstore::load_json::<radar::Ledger>(&state.join("updates.json"))
        .expect("账本应可读");
    assert_eq!(ledger.available.len(), 1);
    assert!(ledger.available.contains_key("airsnip"));

    // 落盘一轮扫描结果:hits 数组 → 账本条目(手动与启动同路)
    let summary = serde_json::json!({
        "checked": 3,
        "hits": [{"module": "airsnip", "from": "1.1.1", "to": "1.3.0", "pre": false}],
        "errors": [],
        "skipped": 2
    });
    radar::persist(&core, &summary);
    let after = bg_kernel::jsonstore::load_json::<radar::Ledger>(&state.join("updates.json"))
        .expect("落账后可读");
    assert_eq!(after.available["airsnip"].to, "1.3.0");
    assert!(after.checked_at > 0, "收口时间必须记账");

    let _ = std::fs::remove_dir_all(&tmp);
}
