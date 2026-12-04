//! 派发回路集成测试(离线,CI 安全):Router 通道 → dispatch → 类型化回执。
//! 判据:类型化命令面端到端可用;Hosted 动作在未安装时给**明确错话**而非 panic/静默。
//! 真引擎链(网络/落位/Guard 起停)另有:airsnip_net.rs(联网)、airsnip_real.rs(真机)。

use bg_app::bootstrap;
use bg_app::Core;
use bg_rpc::{Command, Event, HostedCommand, Router, ThemeMode};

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
        data_root: std::env::temp_dir().join(format!("bgdisp_data_{}", std::process::id())),
        state_root: std::env::temp_dir().join(format!("bgdisp_state_{}", std::process::id())),
        guards: std::sync::Arc::new(std::sync::Mutex::new(Default::default())),
        hosted_inflight: std::sync::Mutex::new(Default::default()),
        kill_tokens: std::sync::Mutex::new(Default::default()),
        radar_stop: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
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
        assert_eq!(
            v.as_array().unwrap().len(),
            5,
            "已注册模块数(含包渠道形态 nanazip)"
        );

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
                request_id: 101,
                module: "airsnip".into(),
                call: HostedCommand::Start,
            },
        )
        .await;
        let reply = recv_hosted(&mut sub, 101, "airsnip", HostedCommand::Start).await;
        let v = reply.0;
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
                request_id: 102,
                module: "nope".into(),
                call: HostedCommand::Overview,
            },
        )
        .await;
        let reply = recv_hosted(&mut sub, 102, "nope", HostedCommand::Overview).await;
        assert!(reply.0["error"]
            .as_str()
            .unwrap()
            .contains("unknown module"));

        // Overview 也受模块互斥；显式占用避免依赖网络/调度时序。
        core.hosted_inflight
            .lock()
            .unwrap()
            .insert("airsnip".into());
        for (request_id, call) in [(103, HostedCommand::Overview), (104, HostedCommand::Start)] {
            bootstrap::dispatch(
                &core,
                Command::Hosted {
                    request_id,
                    module: "airsnip".into(),
                    call: call.clone(),
                },
            )
            .await;
            let reply = recv_hosted(&mut sub, request_id, "airsnip", call).await;
            assert!(reply.0["error"]
                .as_str()
                .unwrap()
                .contains("正在处理其他操作"));
        }
        core.hosted_inflight.lock().unwrap().remove("airsnip");

        // 占用释放后可重试；操作失败后立即再发请求也不能残留 busy。
        for (request_id, call) in [(105, HostedCommand::Start), (106, HostedCommand::Stop)] {
            bootstrap::dispatch(
                &core,
                Command::Hosted {
                    request_id,
                    module: "airsnip".into(),
                    call: call.clone(),
                },
            )
            .await;
            let reply = recv_hosted(&mut sub, request_id, "airsnip", call).await;
            assert!(
                reply.0["error"].as_str().unwrap().contains("未安装"),
                "{reply:?}"
            );
        }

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
        // 主题:真落盘 + 回执带解析档位(不再只打日志就报成功)
        bootstrap::dispatch(
            &core,
            Command::SetTheme {
                mode: ThemeMode::Dark,
            },
        )
        .await;
        let Event::Reply { channel, json } = recv(&mut sub).await else {
            panic!()
        };
        assert_eq!(channel, "theme");
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["theme"], "dark", "{v}");
        assert!(v["is_dark"].is_boolean(), "回执必须带解析结果: {v}");
        assert_eq!(
            bg_app::settings::load(&core.state_root).theme,
            ThemeMode::Dark,
            "app.json 未落盘"
        );

        // 搜索:命中带分类列(前端不再猜 kind)
        bootstrap::dispatch(
            &core,
            Command::Search {
                query: "截图".into(),
                limit: 5,
            },
        )
        .await;
        let Event::Reply { json, .. } = recv(&mut sub).await else {
            panic!()
        };
        let hits: Vec<serde_json::Value> = serde_json::from_str(&json).unwrap();
        assert_eq!(hits[0]["id"], "airsnip");
        assert_eq!(hits[0]["desc"], "desktop", "搜索行缺分类列: {hits:?}");

        // 打开数据目录会真起资源管理器,不适合在无头 CI 里断言;
        // 其失败面由 bg-win32/tests/shell_registry_probe.rs 覆盖。

        // Quit:命令必须**真的**把退出交给 UI 线程(Event::Quit),回执只说"正在退"。
        // 旧写法发一条 Notice 就回 ok —— 那是把未实现的能力当成功(PLAN §2 仍待清第 2 条)。
        bootstrap::dispatch(&core, Command::Quit { force: true }).await;
        let ev = recv(&mut sub).await;
        let Event::Quit { force } = ev else {
            panic!("Quit 必须先发 Event::Quit 交 UI 线程收循环,得 {ev:?}")
        };
        assert!(force, "force 位要原样带过去(优雅/直接两档的判据)");
        let Event::Reply { channel, json } = recv(&mut sub).await else {
            panic!("Quit 还该有一条回执")
        };
        assert_eq!(channel, "quit");
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["quitting"], true, "回执要说清'正在退出': {v}");

        // force=false:先过优雅停面(表里没有守卫 = 无事发生),**仍然必须**发 Event::Quit。
        // 为什么单独钉这一条:漏发的表现是"点了退出但进程不结束",而回执照样是绿的
        // —— 只有事件面能证伪,回执面证不了。
        bootstrap::dispatch(&core, Command::Quit { force: false }).await;
        let ev = recv(&mut sub).await;
        assert!(
            matches!(ev, Event::Quit { force: false }),
            "优雅档也必须收事件循环,得 {ev:?}"
        );
    });

    let _ = std::fs::remove_dir_all(&core.versions_root);
    let _ = std::fs::remove_dir_all(&core.data_root);
    let _ = std::fs::remove_dir_all(&core.state_root);
}

async fn recv_hosted(
    sub: &mut bg_rpc::Subscriber,
    expected_id: u64,
    expected_module: &str,
    expected_call: HostedCommand,
) -> bg_rpc::Reply {
    let event = recv(sub).await;
    let Event::HostedReply {
        request_id,
        module,
        call,
        reply,
    } = event
    else {
        panic!("应回 HostedReply，得 {event:?}");
    };
    assert_eq!(request_id, expected_id);
    assert_eq!(module, expected_module);
    assert_eq!(call, expected_call);
    reply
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
