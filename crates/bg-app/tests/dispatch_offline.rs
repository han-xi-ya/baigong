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
        // Catalog:已注册骨架模块全量,JSON 数组非空。
        // 下面钉的 **6** 从哪儿来:单源 = `crates/bg-modules/src/lib.rs` 的方言注册行
        // (`pub mod <name>;` 六条,每目录内一次 `register_module!`),与 xtask dialect 闸同一口径;
        // 本测试不抄第二份模块名单。2026-12-04 nanazip 进编译(D39 只读半步)把这个数 4 → 5,
        // 2026-12-06 rufus 进编译(裸 EXE 交付形态)再 5 → 6 ——
        // 此后注册表增减条目必须同步改这里:钉死总数才能当场发现"某模块掉了注册"。
        bootstrap::dispatch(&core, Command::Catalog).await;
        let ev = recv(&mut sub).await;
        let Event::Reply { channel, json } = ev else {
            panic!("应回 Reply,得 {ev:?}")
        };
        assert_eq!(channel, "catalog");
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            v.as_array().unwrap().len(),
            26,
            "已注册模块数(含包渠道 nanazip、裸 EXE rufus/mangodisk、双层锚点 bcu、便携 zip + 阈值空闲档 ccswitch)"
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
        // 拒语必须是给人看的中文(机主 2026-12-04 就为"半英文 + 拼写错误"的拒语截过图)。
        // 原文案 `unknown module: nope` 是英文,2026-12-06 起改中文 ⇒ 断言跟着改,
        // 并且要钉住"点名为什么不投递"这一位,不许退化成只报一个名字。
        let err = reply.0["error"].as_str().unwrap().to_string();
        assert!(err.contains("未知模块"), "拒语必须是中文:{err}");
        assert!(err.contains("nope"), "拒语必须点名是哪个模块:{err}");
        assert!(
            err.chars().any(|c| c as u32 >= 0x4e00 && c as u32 <= 0x9fff),
            "拒语必须含中文:{err}"
        );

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

/// D33 命令面两条判据:
/// ① **没在跑的安装被取消必须如实失败** —— 代答成功就是让用户以为按钮有用(档案 #17/#18 同族);
/// ② 在跑时取消 → 回执 ok 且**翻的正是那一单的一位**(引擎靠它收手)。
/// 回执 channel 带模块名也在这里钉:泵要靠它把话落回**那一页**,不能落当前页。
#[test]
fn cancel_install_command_is_honest_about_inflight() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let (router, _rx) = Router::new(16);
    let tag = format!("bgcancel_{}", std::process::id());
    let core = std::sync::Arc::new(Core {
        runtime: tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap(),
        router: router.clone(),
        registry: std::sync::Arc::new(bg_modules::Registry::from_inventory()),
        versions_root: std::env::temp_dir().join(format!("{tag}_versions")),
        data_root: std::env::temp_dir().join(format!("{tag}_data")),
        state_root: std::env::temp_dir().join(format!("{tag}_state")),
        guards: std::sync::Arc::new(std::sync::Mutex::new(Default::default())),
        hosted_inflight: std::sync::Mutex::new(Default::default()),
        kill_tokens: std::sync::Mutex::new(Default::default()),
        radar_stop: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
    });
    let mut sub = router.subscribe();
    let module = "cancel-probe-mod";

    // ① 无在跑单:如实失败
    rt.block_on(async {
        bootstrap::dispatch(
            &core,
            Command::CancelInstall {
                module: module.into(),
            },
        )
        .await;
        let Event::Reply { channel, json } = recv(&mut sub).await else {
            panic!("应回 Reply")
        };
        assert_eq!(channel, format!("cancel:{module}"), "回执必须带模块路由键");
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert!(
            v.get("error").is_some(),
            "没有在跑的安装却回执成功 = 假账: {v}"
        );
    });

    // ② 在跑:命中并翻位
    let ticket = bg_app::installctl::begin(module);
    assert!(
        !ticket.cancel.is_cancelled(),
        "刚登记的单不该生下来就被取消"
    );
    rt.block_on(async {
        bootstrap::dispatch(
            &core,
            Command::CancelInstall {
                module: module.into(),
            },
        )
        .await;
        let Event::Reply { json, .. } = recv(&mut sub).await else {
            panic!("应回 Reply")
        };
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert!(v.get("error").is_none(), "在跑单必须命中: {v}");
        assert_eq!(v["cancelling"].as_str(), Some(module));
    });
    assert!(
        ticket.cancel.is_cancelled(),
        "命令翻的必须是这一单那一位(否则引擎永远等不到)"
    );

    // 收单后摘牌:再取消回到①那一档
    drop(ticket);
    assert!(!bg_app::installctl::has(module), "Ticket drop 必须摘牌");
    assert!(!bg_app::installctl::cancel(module));
}
/// B12 开关的命令面两条判据:① 落盘真的生效(读侧唯一入口看得见),② 回执 channel 与
/// 档位对得上。为什么不测 UI:屏上那两颗钮只是把这个布尔取反送进来,值不值得写由这里定。
#[test]
fn notify_terminal_roundtrip_is_persisted_and_reported() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let (router, _rx) = Router::new(16);
    let tag = format!("bgnotify_{}", std::process::id());
    let state = std::env::temp_dir().join(format!("{tag}_state"));
    let _ = std::fs::remove_dir_all(&state);
    let core = std::sync::Arc::new(Core {
        runtime: tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap(),
        router: router.clone(),
        registry: std::sync::Arc::new(bg_modules::Registry::from_inventory()),
        versions_root: std::env::temp_dir().join(format!("{tag}_versions")),
        data_root: std::env::temp_dir().join(format!("{tag}_data")),
        state_root: state.clone(),
        guards: std::sync::Arc::new(std::sync::Mutex::new(Default::default())),
        hosted_inflight: std::sync::Mutex::new(Default::default()),
        kill_tokens: std::sync::Mutex::new(Default::default()),
        radar_stop: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
    });
    let mut sub = router.subscribe();

    // 出厂档 = 开(长任务通知默认发)
    assert!(bg_app::settings::notify_terminal(&state));

    rt.block_on(async {
        bootstrap::dispatch(&core, Command::SetNotifyTerminal { on: false }).await;
        let Event::Reply { channel, json } = recv(&mut sub).await else {
            panic!("应回 Reply")
        };
        assert_eq!(channel, "notify");
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            v["notify_terminal"].as_bool(),
            Some(false),
            "回执要说真档: {v}"
        );
    });
    assert!(
        !bg_app::settings::notify_terminal(&state),
        "回执说关了,盘上必须真的关了"
    );

    // 与另两个写口共存:改通知不许抹掉折叠记忆/最近使用(同一份 app.json)
    bg_app::settings::set_nav_group_open(&state, "desktop", true).unwrap();
    bg_app::settings::push_recent(&state, "airsnip").unwrap();
    rt.block_on(async {
        bootstrap::dispatch(&core, Command::SetNotifyTerminal { on: true }).await;
        let Event::Reply { json, .. } = recv(&mut sub).await else {
            panic!()
        };
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["notify_terminal"].as_bool(), Some(true));
    });
    let s = bg_app::settings::load(&state);
    assert!(s.notify_terminal);
    assert_eq!(
        s.nav_open_groups,
        vec!["desktop".to_string()],
        "改通知抹了折叠记忆"
    );
    assert_eq!(
        s.recent_modules,
        vec!["airsnip".to_string()],
        "改通知抹了最近使用"
    );
    let _ = std::fs::remove_dir_all(&state);
}
/// 脱敏单源收口的**接线证明**(B10):`main.rs` 给每个在册模块装的是
/// `bg_kernel::logging::redact_line`,这条在同等构造下必须得到同一个结果。
/// 钉的失败模式:接缝装了但装的是恒等函数(或压根没装)→ 托管进程输出的 token
/// 明文进环形缓冲、进事件、进 UI,而 `bg-rpc` 自己的单测照样绿(它只测接缝本身)。
#[test]
fn module_log_lines_are_redacted_by_the_shared_rule() {
    let (router, _rx) = Router::new(16);
    // 与 main.rs 同一份规则、同一个装法
    let mask: bg_rpc::flow::LineMask = std::sync::Arc::new(bg_kernel::logging::redact_line);
    for entry in bg_modules::Registry::from_inventory().catalog() {
        router.set_mask(entry.id, mask.clone());
    }
    let mut sub = router.subscribe();

    let secret = "frpc --token=abc123PLACEHOLDER --server_addr=x:7000";
    router.emit_buffered(Event::LogLine {
        module: "frpc".into(),
        level: 0,
        line: secret.into(),
    });
    router.pump();

    let mut got: Vec<String> = Vec::new();
    while let Some(ev) = sub.try_recv() {
        // 只收 LogLine,其余事件(回执等)不参与这条判据
        got.extend(match ev {
            Event::LogLine { line, .. } => Some(line),
            _ => None,
        });
    }
    assert_eq!(got.len(), 1, "日志行应投递一条,实得 {got:?}");
    assert!(
        !got[0].contains("abc123PLACEHOLDER"),
        "明文密钥进了事件:{:?}",
        got[0]
    );
    assert!(
        got[0].contains("***"),
        "打码标记应留在原位(键名不许一起抹掉):{:?}",
        got[0]
    );
}

/// 没装钩子时必须**原样透传** —— 这条钉的是"默认恒等"那一档确实存在,
/// 否则上一条绿了也可能只是因为规则被硬编在 LogFlow 里、与装配根无关。
#[test]
fn unmasked_flow_passes_lines_through_unchanged() {
    let (router, _rx) = Router::new(16);
    let mut sub = router.subscribe();
    let line = "plain output token=notMaskedHere";
    router.emit_buffered(Event::LogLine {
        module: "frpc".into(),
        level: 0,
        line: line.into(),
    });
    router.pump();
    let got = loop {
        let Some(ev) = sub.try_recv() else { continue };
        match ev {
            Event::LogLine { line, .. } => break line,
            _ => continue,
        }
    };
    assert_eq!(got, line, "未装钩子的流不该动内容");
}
