//! 派发回路集成测试(离线,CI 安全):Router 通道 → dispatch → Event::Reply 回流。
//! 判据:类型化命令面端到端可用;Hosted 动作在未安装时给**明确错话**而非 panic/静默。
//! 真引擎链(网络/落位/Guard 起停)另有:airsnip_net.rs(联网)、airsnip_real.rs(真机)。

use bg_app::bootstrap;
use bg_app::Core;
use bg_rpc::{Command, Event, HostedCommand, Router};

#[test]
fn dispatch_roundtrip_offline() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let (router, _rx) = Router::new(64);
    let core = std::sync::Arc::new(Core {
        runtime: tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap(),
        router: router.clone(),
        registry: std::sync::Arc::new(bg_modules::Registry::from_inventory()),
        versions_root: std::env::temp_dir().join(format!("bgdisp_{}", std::process::id())),
        guards: std::sync::Arc::new(std::sync::Mutex::new(Default::default())),
    });
    let mut sub = router.subscribe();

    rt.block_on(async {
        // Catalog:四骨架模块全量,JSON 数组非空
        bootstrap::dispatch(&core, Command::Catalog).await;
        let ev = recv(&mut sub).await;
        let Event::Reply { channel, json } = ev else {
            panic!("应回 Reply,得 {ev:?}")
        };
        assert_eq!(channel, "catalog");
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v.as_array().unwrap().len(), 4, "骨架模块数");

        // Search:别名"内网穿透"命中 frpc(拼音/中文面)
        bootstrap::dispatch(
            &core,
            Command::Search {
                query: "内网穿透".into(),
                limit: 5,
            },
        )
        .await;
        let Event::Reply { json, .. } = recv(&mut sub).await else {
            panic!()
        };
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v.as_array().unwrap()[0]["id"], "frpc");

        // Hosted:未装模块 start → 错话明确(不 panic)
        bootstrap::dispatch(
            &core,
            Command::Hosted {
                module: "airsnip".into(),
                call: HostedCommand::Start,
            },
        )
        .await;
        let Event::Reply { json, .. } = recv(&mut sub).await else {
            panic!()
        };
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert!(
            v.get("error")
                .and_then(|e| e.as_str())
                .unwrap()
                .contains("未安装"),
            "{v}"
        );

        // Hosted:未知模块
        bootstrap::dispatch(
            &core,
            Command::Hosted {
                module: "nope".into(),
                call: HostedCommand::Overview,
            },
        )
        .await;
        let Event::Reply { json, .. } = recv(&mut sub).await else {
            panic!()
        };
        assert!(json.contains("unknown module"), "{json}");

        // 方言路由:frpc 未知方法 → 错;airsnip commands.table → 命令表
        bootstrap::dispatch(
            &core,
            Command::Module {
                module: "airsnip".into(),
                method: "commands.table".into(),
                args: serde_json::Value::Null,
            },
        )
        .await;
        let Event::Reply { json, .. } = recv(&mut sub).await else {
            panic!()
        };
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["ids"]["shot"], 40001, "airsnip 命令表路由");
    });

    let _ = std::fs::remove_dir_all(&core.versions_root);
}

async fn recv(sub: &mut bg_rpc::Subscriber) -> Event {
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        loop {
            if let Some(ev) = sub.try_recv() {
                return ev;
            }
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("Reply 超时(回路线断)")
}
