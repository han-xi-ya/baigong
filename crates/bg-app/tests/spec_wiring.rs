//! Spec 能力字段 → 执行面的接线集成测试(离线:不联网、不起进程)。
//! 覆盖 AppWiring 接线轮的四项:
//! - 下限闸:列表层出局(fetch::gate_releases)+ 出局原因的 note 可见性;
//! - 雷达退订:check_one 不回源、不点亮,而版本面不被剥夺(两轴正交);
//! - grace 档位:spec.process.grace_ms → Guard 的实际宽限(Guard::new 吃 spec 数值位);
//! - flclash 方言面:装配根 Command::Module 路由到五个方言键。
//!
//! 判据出处逐条注在断言旁(hanxi 文件:行 / spec.rs 注释位)。

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bg_app::bootstrap;
use bg_app::Core;
use bg_artifact::fetch::{self, Release};
use bg_artifact::spec::{AssetRule, Source, Spec};
use bg_rpc::{Command, Event, Router};

fn release(version: &str) -> Release {
    Release {
        version: version.into(),
        ..Default::default()
    }
}

/// 带下限闸的合成 spec(不落任何真模块账,纯列表判据)。
/// 下限取 piik 实证值 v1.1.0(hanxi `piik/version/remote.go:44-47`「以下一律不入列表:
/// 更早版本无本机读模式……装了也起不来——宁拒不猜」)。
fn gated_spec() -> Spec {
    Spec {
        id: "wiring-gated",
        name_cn: "接线合成",
        source: Source::Github {
            owner: "o".into(),
            name: "n".into(),
        },
        asset: AssetRule::PortableZip {
            pattern: "x".into(),
        },
        min_version: Some("1.1.0".into()),
        ..Default::default()
    }
}

#[test]
fn min_gate_drops_below_floor_at_list_layer() {
    let spec = gated_spec();
    let list = vec![
        release("1.2.0"),
        release("1.1.0"),
        release("1.0.9"),
        release("0.9.9"),
        release("1.10.0"),
        release("nightly-20261201"), // 解析不了 → 宁拒不猜,同样出局
    ];
    let kept: Vec<String> = fetch::gate_releases(&spec, list)
        .into_iter()
        .map(|r| r.version)
        .collect();
    assert_eq!(
        kept,
        vec!["1.2.0", "1.1.0", "1.10.0"],
        "列表层整体出局:1.0.9/0.9.9 在闸下,异形串按宁拒不猜出局;1.10.0 是数值分段\
         比较的钉桩(字典序会把它排到 1.9 下——hanxi remote.go:44-47 点名的陷阱)"
    );
    // 不设下限 = 直通(现有五份 spec 全为 None,行为零变化)
    let open = Spec {
        min_version: None,
        ..spec.clone()
    };
    assert_eq!(
        fetch::gate_releases(&open, vec![release("0.0.1"), release("0.10.0")]).len(),
        2,
        "min_version=None 恒不出局"
    );
}

#[test]
fn below_floor_note_is_visible_and_gate_is_single_source() {
    let spec = gated_spec();
    // note 面:低于下限的本地兜底行注因(§2.1 note,不许静默吞)
    let row = bg_app::host_view::local_row(&spec, "1.0.9", false, false);
    assert_eq!(
        row["note"].as_str().unwrap(),
        "低于托管下限 1.1.0",
        "出局原因必须说得出: {row}"
    );
    assert!(row["note"].is_string());
    // 达标行与未设闸行不注(闸不冤枉好版本)
    assert!(bg_app::host_view::local_row(&spec, "1.1.0", false, false)["note"].is_null());
    let open = Spec {
        min_version: None,
        ..spec.clone()
    };
    assert!(bg_app::host_view::local_row(&open, "0.0.1", false, false)["note"].is_null());
    // 退订位与下限闸正交:frpc(opt_out=true,min=None)的列表一字不动
    // (frpc 的 SPEC 在 bg-modules 内是 pub(crate),经注册表取)
    let frpc = bg_modules::Registry::from_inventory()
        .get("frpc")
        .and_then(|m| m.spec())
        .expect("frpc 托管 spec");
    let probe = vec![release("0.0.1"), release("9.9.9")];
    assert_eq!(
        fetch::gate_releases(frpc, probe.clone())
            .into_iter()
            .map(|r| r.version)
            .collect::<Vec<_>>(),
        probe.iter().map(|r| r.version.clone()).collect::<Vec<_>>(),
        "闸只认 min_version;radar_opt_out 从不剥夺版本表(Spec::radar_eligible 文档)"
    );
}

fn test_core(router: Arc<Router>) -> Arc<Core> {
    Arc::new(Core {
        runtime: tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap(),
        router,
        registry: Arc::new(bg_modules::Registry::from_inventory()),
        versions_root: PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join(format!("bgwiring_versions_{}", std::process::id())),
        data_root: PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join(format!("bgwiring_data_{}", std::process::id())),
        state_root: PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join(format!("bgwiring_state_{}", std::process::id())),
        guards: Arc::new(Mutex::new(Default::default())),
        hosted_inflight: Mutex::new(Default::default()),
        kill_tokens: Mutex::new(Default::default()),
        radar_stop: Arc::new(std::sync::atomic::AtomicBool::new(false)),
    })
}

#[test]
fn radar_optout_never_fetches_never_lights_list_survives() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let (router, _cmd_rx) = Router::new(64);
    let core = test_core(router.clone());
    let spec = core
        .registry
        .get("frpc")
        .and_then(|m| m.spec())
        .expect("frpc 托管 spec");

    // 两轴正交的声明面:有列表可查、但产品退订(hanxi 全仓无 frpc CheckUpdate 实现,
    // frpc/service.go:99 却有列表 —— 百工按现状置 true,spec.rs::radar_opt_out 注)
    assert!(spec.has_version_list(), "退订 ≠ 无版本面:列表必须照列");
    assert!(!spec.radar_eligible(), "退订位必须让雷达不合格");

    // check_one:早退发生在取数之前。不联网判据 = 耗时上限(联网最坏 4 镜像 × 12s;
    // 回源路径若被走满断网即 Err、联网也绝无可能 <300ms 返回)。
    let t0 = Instant::now();
    let out = rt
        .block_on(bg_app::radar::check_one(&core, "frpc"))
        .unwrap();
    let elapsed = t0.elapsed();
    assert_eq!(out, None, "退订模块不得进红点(不产出 UpdateFound 事件)");
    assert!(
        elapsed < Duration::from_millis(300),
        "check_one 耗时 {elapsed:?}:退订模块不该打网络(改前这里只认 Source::None,\
         frpc 每轮白烧一次 GitHub API 配额)"
    );

    // 判定面兜底钉:即使喂进一条"比已装更新"的列表,退订 spec 也不亮(pick 层同闸)
    assert_eq!(
        bg_app::radar::pick_update(spec, Some("0.1.0"), &[release("9.9.9")]),
        None
    );
}

/// grace 档位谱(hanxi 实证值,逐档出处见 bg-artifact/src/spec.rs::ProcessRule::grace_ms
/// 与 bg-process/src/guard.rs:20-33 的注释):
/// flclash 2000(hanxi `flclash/instance/instance.go:27-29`,经 None 落引擎默认)、
/// snipaste 2500(`snipaste/instance/instance.go:52`)、recordly 3000、termora 5000
/// (termora/windterm 同族)、piik 6000、paseo 8000(`paseo/instance/instance.go:30`)。
#[test]
fn grace_tiers_flow_from_spec_into_guard() {
    let tiers: [(Option<u64>, u64); 7] = [
        (None, 2000),
        (Some(2000), 2000),
        (Some(2500), 2500),
        (Some(3000), 3000),
        (Some(5000), 5000),
        (Some(6000), 6000),
        (Some(8000), 8000),
    ];
    for (declared, expected) in tiers {
        let rule = bg_artifact::spec::ProcessRule {
            grace_ms: declared,
            ..Default::default()
        };
        // Guard::new 零系统副作用(guard.rs 函数头注),可直接构造断言
        let g = bg_process::Guard::new("wiring".into(), PathBuf::from("."), rule);
        assert_eq!(
            g.grace_ms(),
            expected,
            "grace_ms={declared:?} 必须映射到宽限档 {expected}"
        );
    }
    // 真 flclash spec:grace_ms=None → 引擎默认 2000(档位单源纪律,方言不自带常数)
    let fl = bg_modules::flclash::spec();
    assert_eq!(fl.process.grace_ms, None, "flclash 声明吃引擎默认");
    let g = bg_process::Guard::new("flclash".into(), PathBuf::from("."), fl.process.clone());
    assert_eq!(g.grace_ms(), 2000, "flclash 实际宽限档必须 = 2000");
    // with_grace_ms 仍是测试/方言的覆盖口(装配根不再需要它注入 spec 值)
    let g = bg_process::Guard::new("flclash".into(), PathBuf::from("."), fl.process.clone())
        .with_grace_ms(8000);
    assert_eq!(g.grace_ms(), 8000);
}

#[test]
fn flclash_dialect_surface_routes_from_assembly_root() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let (router, _cmd_rx) = Router::new(64);
    let mut rx = router.subscribe();
    let core = test_core(router.clone());

    rt.block_on(async {
        // 五个方言键逐条可达(装配根 Command::Module → FlClash::rpc,零联网零起进程)
        let cases: [(&str, &str, serde_json::Value); 5] = [
            // 唤窗只许 PID 直唤,信使禁用(hanxi messenger.go:5-12,13-16)
            ("window.focus.policy", "mode", json("pid_direct")),
            // 空闲退 = 恒禁止的产品裁决(hanxi service.go:116-119),投影非硬编码
            ("idle.policy", "idle_quit", json("forbidden")),
            // 卸载只删版本目录,绝不清 %APPDATA% 用户数据(hanxi service.go:300-303)
            ("uninstall.policy", "purge_scope", json("version_dir_only")),
            // 单实例 = 文件锁、竞败 exit(0) 不交接(hanxi messenger.go:5-12)
            ("single_instance.info", "kind", json("file_lock")),
            // 退出参数:grace 走引擎单源(None → 2000),通道 wm_close_by_pid
            ("quit.params", "channel", json("wm_close_by_pid")),
        ];
        for (method, key, want) in cases {
            bootstrap::dispatch(
                &core,
                Command::Module {
                    module: "flclash".into(),
                    method: method.into(),
                    args: serde_json::Value::Null,
                },
            )
            .await;
            let Event::Reply { channel, json } = recv(&mut rx).await else {
                panic!("{method}: 应回 Reply")
            };
            assert_eq!(channel, "module:flclash", "{method} 路由通道");
            let v: serde_json::Value = serde_json::from_str(&json).unwrap();
            assert_eq!(v["error"], serde_json::Value::Null, "{method} 回执: {v}");
            assert_eq!(v[key], want, "{method} 判据投影");
        }
        // quit.params 的 grace 口径:spec None + 引擎默认 2000 必须原样可见
        bootstrap::dispatch(
            &core,
            Command::Module {
                module: "flclash".into(),
                method: "quit.params".into(),
                args: serde_json::Value::Null,
            },
        )
        .await;
        let Event::Reply { json, .. } = recv(&mut rx).await else {
            panic!()
        };
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert!(v["grace_ms"].is_null(), "flclash spec 档位 = None: {v}");
        assert_eq!(v["engine_default_grace_ms"], 2000);

        // 动作 id `import_local`:**2026-12-06 批 B 起由装配根接管**(引擎件
        // `bg_app::importctl`,臂在 `bootstrap::hosted_action`)。原来这段钉的是
        // "回执来自方言层 = 路由可达、但实现没接上";现在钉的是反面:
        // **不再落方言层**,而是由装配根按自己的判据拒手 —— 这里 `args` 是 Null,
        // 没给 `path` 就不许猜一个目录去复制(宁拒不假:钮拿不到假装成功的回执)。
        bootstrap::dispatch(
            &core,
            Command::Module {
                module: "flclash".into(),
                method: "import_local".into(),
                args: serde_json::Value::Null,
            },
        )
        .await;
        let Event::Reply { json, .. } = recv(&mut rx).await else {
            panic!()
        };
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        let err = v["error"].as_str().unwrap_or_default();
        assert!(
            err.contains("必须指名本机原件目录"),
            "import_local 必须由装配根点名缺哪一位宾语,不许再拿方言层'未知方法'搪塞: {v}"
        );
        assert!(
            !err.contains("unknown frpc dialect method") && !err.contains("还没有接上实现"),
            "已接线的动词不许落回方言层拒语(旧读数冒充现状,踩坑档案 #41): {v}"
        );
    });
}

async fn recv(sub: &mut bg_rpc::Subscriber) -> Event {
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            if let Some(ev) = sub.try_recv() {
                return ev;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("Reply 超时(方言路由断线)")
}

fn json(s: &str) -> serde_json::Value {
    serde_json::Value::String(s.into())
}
