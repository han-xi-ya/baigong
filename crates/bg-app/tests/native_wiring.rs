//! 自建轨道取数通道接线集成测试(D57a,离线安全:只碰自己绑的端口)。
//!
//! 为什么单独立一个文件:`bg-modules/tests/portkill_spec.rs` 验的是**方言层的判据与形状**
//! (它拿的是假探针),本文件验的是**装配根那条真路** —— 真表能不能穿过投影件到达回执。
//! 两边不重复:一边挂了另一边不知道(档案 #12 那一族"接缝两侧各自绿")。
use std::sync::Arc;

use bg_app::bootstrap::{self, NettabProbe};
use bg_modules::portkill::{self, Engine};

/// 自己起的监听 = 唯一允许的靶子。**绝不**拿别人在用的端口当样本(那会读到机主的进程)。
fn self_bound_port() -> (u16, std::net::TcpListener) {
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("本机要能绑临时端口");
    let port = l.local_addr().expect("绑上了就该有地址").port();
    (port, l)
}

fn query(eng: &Engine, port: u16) -> serde_json::Value {
    portkill::reply(eng, "port.query", &serde_json::json!({ "port": port }))
        .expect("查询档的回执不该是错误(错误只留给\"四路全读不到\"那一档)")
}

#[test]
fn wired_probe_returns_real_table_not_the_unwired_receipt() {
    let (port, _keep) = self_bound_port();
    let eng = Engine::with(Arc::new(NettabProbe) as Arc<dyn portkill::PortProbe>);
    let v = query(&eng, port);
    assert_eq!(
        v["verdict"], "occupied",
        "自己正在监听 ⇒ 必须是 occupied;拿到 vacant 就是把读表失败演成\"没人占用\""
    );
    let rows = v["occupants"].as_array().expect("occupied 必须带行");
    let mine = std::process::id();
    assert!(
        rows.iter().any(|o| o["pid"] == mine),
        "本进程的 pid 必须在属主行里(实测行:{rows:?})"
    );
    assert!(
        v["says"].as_str().unwrap().contains("占用记录"),
        "话术必须来自 bg-win32 单源,不是适配层另写一句:{v}"
    );
    // 计划屏与敏感度屏不取数,但走同一个入口:接线态下也不许变成错误
    assert!(portkill::reply(&eng, "port.plan", &serde_json::json!({})).is_ok());
    assert!(portkill::reply(&eng, "port.sensitivity", &serde_json::json!({})).is_ok());
}

#[test]
fn unwired_receipt_is_still_reachable_after_wiring_exists() {
    // 接线态是**每条回执的字段**,不是全局开关的副作用:同一个方法,给 detached 引擎
    // 必须还是缺件回执(带施工单),给 wired 引擎才是真表。这条钉死"接上了就把没接的样子洗掉"。
    let (port, _keep) = self_bound_port();
    let v = query(&Engine::detached(), port);
    assert_eq!(v["verdict"], portkill::VERDICT_UNWIRED);
    assert!(
        v["missing"].is_array() && !v["missing"].as_array().unwrap().is_empty(),
        "缺件回执必须带缺什么,否则机主只知道没结果、不知道差哪一步"
    );
}

#[test]
fn assembly_root_injection_takes_effect_exactly_once() {
    // 启动路径上 `wire_native()` 的返回值是**可观测事实**(进启动日志 `native_wired`),
    // 所以它只能真说话:三枚接缝第一次全部生效,第二次全部回 0(OnceLock 不静默换引擎)。
    // 本文件是唯一调用者 ⇒ 无并发互踩。
    let root = std::env::temp_dir().join("baigong-native-wiring-test");
    let a = bootstrap::wire_native(&root);
    let b = bootstrap::wire_native(&root);
    assert_eq!(
        (a, b),
        (3, 0),
        "三枚接缝必须恰好各生效一次(查询 / 杀伤 / 闸目录),拿到 {a}/{b} —— \
         第二次还回非零就是静默换引擎,第一次回不满就是有接缝没接上"
    );
    assert!(
        portkill::has_probe(),
        "注入生效却没接线态 = set_probe 与 has_probe 读的不是同一位"
    );
    assert!(
        portkill::has_killer(),
        "杀伤接缝同理:set_killer 与 has_killer 必须读同一位(否则屏上'未接线'是假的)"
    );
}
