//! 存储可观测性的后端接线闸(TASKS-STORAGE §2 C/D 的验收面)。
//! **离线、不起进程、不写机主桌面、不开资源管理器**:
//! - 动作表逐条断言 `proof_class` 与 `title_for` 话术(数据面,零副作用);
//! - 装配根只喂"什么都没装"的空版本树 → 每条动作都必须**在触到外壳/COM 之前**给出明确错话;
//! - `open_config_dir` 与 `open_repo` 刻意**不**在这里 dispatch:它们的目标目录/URL 在机主
//!   机器上是真实存在的,走通成功分支就是真开窗口(任务书 §0 明令不许)。它们的拒绝路径
//!   由 `bootstrap.rs` 内的 `reveal_dir_refuses_before_explorer` 纯函数闸钉住。

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bg_app::bootstrap;
use bg_app::Core;
use bg_artifact::spec::{ProofClass, ToolAction};
use bg_rpc::{Command, Event, Router};

fn action<'a>(id: &str, list: &'a [ToolAction]) -> &'a ToolAction {
    list.iter()
        .find(|a| a.id == id)
        .unwrap_or_else(|| panic!("airsnip 动作表缺 {id}(任务书 §2 C 要求补齐)"))
}

/// §2 C:hanxi 服务面的 8 个入口里属于"存储/生命周期"的 7 个必须都在动作表上,
/// 且每条带判据档与分态话术。
#[test]
fn airsnip_actions_declare_the_hanzi_storage_surface() {
    let spec = bg_modules::airsnip::spec();
    let ids: Vec<&str> = spec.actions.iter().map(|a| a.id.as_str()).collect();
    for want in [
        "shot",
        "pin",
        "settings",
        "open_dir",
        "open_config_dir",
        "create_shortcut",
        "open_repo",
        "import_local",
        "set_active",
        "uninstall",
    ] {
        assert!(ids.contains(&want), "动作表必须有 {want},实得 {ids:?}");
    }
    // 每条都必须有分态话术(空表 = 钮上只会落通用 phrase,等于没做分态)
    for a in &spec.actions {
        assert!(
            !a.title_for.is_empty(),
            "{} 的 title_for 不许空(机主点名的就是钮上那行字)",
            a.id
        );
        for (state, text) in &a.title_for {
            assert!(
                !state.trim().is_empty() && !text.trim().is_empty(),
                "{} 有空话术",
                a.id
            );
            // 家族状态词表(stopped/starting/running/stopping/external/failed)+ 百工侧
            // 总览独有的 absent/unconfirmed(hosted_overview 的 status 键),不认的词一律拒
            assert!(
                matches!(
                    state.as_str(),
                    "absent"
                        | "stopped"
                        | "starting"
                        | "running"
                        | "stopping"
                        | "external"
                        | "failed"
                        | "unconfirmed"
                ),
                "{} 的话术状态键 {state} 不在词表内",
                a.id
            );
        }
    }
}

/// **打开目录类的送达判据 = 无法确认**:档必须是 Unprovable,话术必须出现"无法确认",
/// 且任何一档都不许说"已打开/成功"(任务书 §2 C 的硬要求)。
#[test]
fn reveal_actions_never_claim_the_window_opened() {
    let spec = bg_modules::airsnip::spec();
    for id in ["open_dir", "open_config_dir", "open_repo"] {
        let a = action(id, &spec.actions);
        assert_eq!(
            a.proof_class,
            ProofClass::Unprovable,
            "{id} 没有可回读的送达事实,必须落 Unprovable"
        );
        for (state, text) in &a.title_for {
            // 谎报检查对**所有**档生效
            assert!(
                !text.contains("已打开") && !text.contains("成功"),
                "{id}/{state} 不许谎报:{text}"
            );
            // 真会去打开的那些档必须自己承认无法确认送达(absent 档是"没东西可开/与安装无关",
            // 谈不上送达判据,由下面的专项断言管它的措辞)
            if state != "absent" {
                assert!(
                    text.contains("无法确认"),
                    "{id}/{state} 必须承认无法确认:{text}"
                );
            }
        }
        // 未声明判据时的兜底档(ToolAction::phrase_for 的回落)同样不许谎报
        let fallback = a.phrase_for("unconfirmed");
        assert!(
            !fallback.contains("成功") && !fallback.contains("已打开"),
            "{id} 的兜底话术 {fallback:?} 不许谎报"
        );
    }
    // open_dir 的 absent 档:没装就没目录可开,必须说"请先下载"而不是给个能点的空动作
    let od = action("open_dir", &bg_modules::airsnip::spec().actions);
    let absent = od
        .title_for
        .iter()
        .find(|(s, _)| s == "absent")
        .expect("open_dir 必须有 absent 档")
        .1
        .clone();
    assert!(
        absent.contains("请先下载") && !absent.contains("已打开"),
        "open_dir 未装话术必须指名先下载:{absent}"
    );
    // open_config_dir 的目录与安装无关(hanxi airsnip/instance/config.go:19-20「不随 exe 目录走」),
    // 所以 absent 档说的是"可能尚不存在",不许写成"请先下载"那种把配置目录绑到安装上的假话
    let ocd = action("open_config_dir", &bg_modules::airsnip::spec().actions);
    let ocd_absent = ocd
        .title_for
        .iter()
        .find(|(s, _)| s == "absent")
        .expect("open_config_dir 必须有 absent 档")
        .1
        .clone();
    assert!(
        ocd_absent.contains("尚不存在"),
        "数据目录未装档要说清目录可能还没生成:{ocd_absent}"
    );
}

/// `create_shortcut` 的未装档必须**指名「请先下载」**(hanxi service_test.go:409 的口径),
/// 名字走 spec.shortcut_name,引擎里不许有产品名字面量。
#[test]
fn shortcut_action_names_download_and_spec_carries_the_name() {
    let spec = bg_modules::airsnip::spec();
    let a = action("create_shortcut", &spec.actions);
    // 同步做完的 COM 写盘,回执可回读 → SyncReceipt(不许写"无法确认送达")
    assert_eq!(a.proof_class, ProofClass::SyncReceipt);
    let absent = a
        .title_for
        .iter()
        .find(|(s, _)| s == "absent")
        .expect("create_shortcut 必须有 absent 档")
        .1
        .clone();
    assert!(
        absent.contains("请先下载"),
        "未装话术必须指名先下载:{absent}"
    );
    assert!(
        !absent.contains("已创建") && !absent.contains("成功"),
        "未装不许静默成功:{absent}"
    );
    // 快捷方式名的唯一副本在 spec 字段里(hanxi airsnip/service.go:682 字面量)
    assert_eq!(spec.shortcut_name, "AirSnip 轻截");
    // 引擎侧拿参数的纯函数闸(见 bg-app::shortcut 的测试):名字非空即取自 spec
    let planned = bg_app::shortcut::plan(spec, None);
    let err = planned.expect_err("未装必须拒");
    assert!(
        err.reason().contains("下载"),
        "引擎拒绝话术必须含「下载」:{}",
        err.reason()
    );
}

/// 引擎面会改磁盘/落账的动作按 SyncReceipt;`import_local` 声明了但引擎未接线,
/// 回执必须来自方言层的"未知方法",不是假装成功(与 flclash 同档,见 spec_wiring.rs)。
#[test]
fn engine_side_actions_are_sync_receipts() {
    let spec = bg_modules::airsnip::spec();
    for id in ["create_shortcut", "import_local", "set_active", "uninstall"] {
        assert_eq!(
            action(id, &spec.actions).proof_class,
            ProofClass::SyncReceipt,
            "{id} 是百工自己同步做完、可回读的动作"
        );
    }
    let un = action("uninstall", &spec.actions);
    let running = un.phrase_for("running");
    assert!(
        running.contains("先退出") || running.contains("停止"),
        "卸载的运行中守卫话术必须在钮上:{running}"
    );
}

/// 共享数据目录的判据位必须为真(§3.6 那句话的开关);
/// airsnip/openidea/flclash 三家在 hanxi 侧都有实证。
#[test]
fn shared_data_dir_flag_is_true_for_the_three_hanzi_tools() {
    for id in ["airsnip", "openidea", "flclash"] {
        let spec = bg_modules::Registry::from_inventory()
            .get(id)
            .and_then(|m| m.spec())
            .unwrap_or_else(|| panic!("{id} 必须是托管模块"));
        assert!(
            spec.data_dir_shared_with_upstream,
            "{id} 的数据目录与上游共享(hanxi 实证),谎报 false = 让用户以为百工只动自己那份"
        );
    }
    // frpc 的 config_dir 是百工侧产物目录(%DATA_ROOT%\runtime\frpc),不共享
    let frpc = bg_modules::Registry::from_inventory()
        .get("frpc")
        .and_then(|m| m.spec())
        .expect("frpc spec");
    assert!(!frpc.data_dir_shared_with_upstream);
}

/// 动作声明要能穿过装配根流到线上:capabilities 的每行带 proof_class/phrase/title_for。
#[test]
fn capabilities_carry_the_new_action_rows() {
    let root = PathBuf::from("D:\\bg-data");
    let cap = bg_app::host_view::capabilities(bg_modules::airsnip::spec(), &root);
    let rows = cap["actions"].as_array().expect("actions 必须是数组");
    assert_eq!(rows.len(), bg_modules::airsnip::spec().actions.len());
    let cs = rows
        .iter()
        .find(|r| r["id"] == "create_shortcut")
        .expect("下发里必须有 create_shortcut");
    assert_eq!(cs["proof_class"], "SyncReceipt");
    assert_eq!(cs["phrase"], "已执行(后端同步回执)");
    assert!(cs["title_for"].as_array().is_some_and(|v| !v.is_empty()));
    // §3.6:那句话随能力区一起下去
    assert_eq!(cap["data_dir_shared"], true);
    assert_eq!(
        cap["data_dir_note"].as_str(),
        Some(bg_app::host_view::SHARED_DATA_NOTE)
    );
    // 未装模块的 install 侧字段无从可给:null 的整组性由 host_view 的单测钉
    let od = rows
        .iter()
        .find(|r| r["id"] == "open_dir")
        .expect("open_dir");
    assert_eq!(od["proof_class"], "Unprovable");
    assert!(
        od["title_for"][0].is_array(),
        "title_for 是 [状态, 话术] 对"
    );
}

fn test_core(router: Arc<Router>) -> Arc<Core> {
    let stamp = std::process::id();
    Arc::new(Core {
        runtime: tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap(),
        router,
        registry: Arc::new(bg_modules::Registry::from_inventory()),
        versions_root: std::env::temp_dir().join(format!("bgstor_versions_{stamp}")),
        data_root: std::env::temp_dir().join(format!("bgstor_data_{stamp}")),
        // state_root 单独一份:快捷方式账本文件写在这里,不碰机主的真 state 目录
        state_root: std::env::temp_dir().join(format!("bgstor_state_{stamp}")),
        guards: Arc::new(Mutex::new(Default::default())),
        hosted_inflight: Mutex::new(Default::default()),
        radar_stop: Arc::new(std::sync::atomic::AtomicBool::new(false)),
    })
}

async fn recv(sub: &mut bg_rpc::Subscriber) -> Event {
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            if let Some(ev) = sub.try_recv() {
                return ev;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("Reply 超时(动作路由断线)")
}

/// **空版本树 + 真装配根**:每条引擎面动作都必须在触到外壳/COM 之前给出明确错话。
/// (open_config_dir / open_repo 不在此列,理由见文件头注。)
#[test]
fn storage_actions_refuse_honestly_when_nothing_is_installed() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let (router, _keep) = Router::new(64);
    let core = test_core(router.clone());
    let mut sub = router.subscribe();

    // (动作 id, args, 回执必须含的子串)
    let cases: [(&str, serde_json::Value, &str); 4] = [
        // 未装建快捷方式 → 指名要先下载(hanxi service_test.go:409 口径)
        ("create_shortcut", serde_json::json!({}), "下载"),
        ("open_dir", serde_json::json!({}), "下载"),
        ("set_active", serde_json::json!({}), "下载"),
        // 显式给了未装版本 → 拒,且话术里要看得见那个版本号
        (
            "set_active",
            serde_json::json!({"version": "9.9.9"}),
            "9.9.9",
        ),
    ];
    rt.block_on(async {
        for (method, args, want) in cases {
            bootstrap::dispatch(
                &core,
                Command::Module {
                    module: "airsnip".into(),
                    method: method.into(),
                    args,
                },
            )
            .await;
            let Event::Reply { channel, json } = recv(&mut sub).await else {
                panic!("{method}: 应回 Reply");
            };
            assert_eq!(channel, "module:airsnip", "{method} 的路由通道");
            let v: serde_json::Value = serde_json::from_str(&json).unwrap();
            let err = v["error"].as_str().unwrap_or_else(|| {
                panic!("{method} 未装时必须给 error,实得 {v}(静默成功 = 假回执)")
            });
            assert!(err.contains(want), "{method} 的错话应含「{want}」:{err}");
            assert!(!err.contains("成功"), "{method} 失败话术不许含成功:{err}");
        }

        // uninstall:未装版本号必须被拒(不许删一个不存在的东西还说删了)
        bootstrap::dispatch(
            &core,
            Command::Module {
                module: "airsnip".into(),
                method: "uninstall".into(),
                args: serde_json::json!({"version": "9.9.9"}),
            },
        )
        .await;
        let ev = recv(&mut sub).await;
        let Event::Reply { json, .. } = ev else {
            panic!("应回 Reply,得 {ev:?}");
        };
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert!(
            v["error"]
                .as_str()
                .is_some_and(|e| e.contains("9.9.9") && e.contains("未装")),
            "卸载未装版本必须如实拒绝,实得 {v}"
        );

        // 快捷方式账本一条都不许留下:拒绝路径不得有任何写盘副作用(机主桌面零接触)
        assert!(
            !bg_app::shortcut::store_path(&core.state_root).exists(),
            "未装时的拒绝不许落账"
        );

        // import_local:引擎链未落地 → 原样落方言层,拿到"未知方法"错误(宁拒不假)
        bootstrap::dispatch(
            &core,
            Command::Module {
                module: "airsnip".into(),
                method: "import_local".into(),
                args: serde_json::Value::Null,
            },
        )
        .await;
        let ev = recv(&mut sub).await;
        let Event::Reply { json, .. } = ev else {
            panic!("应回 Reply,得 {ev:?}");
        };
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert!(
            v["error"]
                .as_str()
                .is_some_and(|e| e.contains("import_local")),
            "import_local 必须到达方言层回执面(不假装成功),实得 {v}"
        );
    });
    let _ = std::fs::remove_dir_all(&core.versions_root);
    let _ = std::fs::remove_dir_all(&core.data_root);
    let _ = std::fs::remove_dir_all(&core.state_root);
}

/// **契约对齐闸**:pump 喂 HostedState 的 11 个字段名必须与后端下发键**逐字同名**。
/// 名单抄自 `ui/ui_lib/slint/state.slint` 的 `global HostedState`(StorageUi 定的表,
/// 名字不许改、不许加);这里断言 `host_view::storage` 每个名字都发得出来 ——
/// 名字漂了 UI 就静默停在默认值(空串/-1/false),那正是"看起来没数据"的假象。
#[test]
fn hosted_state_field_names_match_backend_keys() {
    use bg_app::host_view::{storage, StorageObs};
    let dir = std::path::Path::new("D:\\versions\\airsnip\\0.14.0");
    let st = bg_kernel::dirstats::DirStat {
        bytes: 1234,
        files: 7,
        dirs: 2,
        skipped: 0,
        partial: true,
    };
    let v = storage(&StorageObs {
        install_dir: Some(dir),
        install: Some(&st),
        data: Some(&st),
        shortcut: ("stale", None, Some("D:\\old.exe")),
    });
    // 逐字照 state.slint 的字段名(不在此表的键 UI 不消费:install_bytes/data_bytes/data_files)
    for key in [
        "install_dir",
        "install_files",
        "install_partial",
        "install_size_text",
        "data_partial",
        "data_size_text",
        "shortcut_state",
        "shortcut_reason",
        "shortcut_target",
    ] {
        assert!(v.get(key).is_some(), "storage 没发 {key},HostedState 对应字段会停在默认值");
    }
    assert_eq!(v["install_files"], 7);
    assert_eq!(v["install_partial"], true);
    assert_eq!(v["shortcut_state"], "stale");
    assert_eq!(v["shortcut_target"], "D:\\old.exe");
    // 共享附注两位走 capabilities(§3.6),与 storage 一起凑满那 11 位
    let cap = bg_app::host_view::capabilities(bg_modules::airsnip::spec(), &PathBuf::from("D:\\d"));
    assert!(cap.get("data_dir_shared").is_some() && cap.get("data_dir_note").is_some());
}

/// 重拉名单必须真指得到动作表里的 id:改了名不列进来 = 界面停在动作前的旧值。
#[test]
fn mutating_actions_are_all_declared_in_the_table() {
    let spec = bg_modules::airsnip::spec();
    for id in bg_app::bootstrap::MUTATING_ACTIONS {
        assert!(
            spec.actions.iter().any(|a| a.id == *id),
            "{id} 在 MUTATING_ACTIONS 里却不在 airsnip 动作表上(名单与路由已分叉)"
        );
    }
}

/// 复制钮链路闸。**默认 ignore:它会替换机主剪贴板内容**(档案 #32 的可见状态),
/// 只在明确要验这条链时跑 `cargo test -p bg-app --test storage_backend -- --ignored`。
///
/// 前四段是静态接线(逐处读源码确认,不需要真写剪贴板):
/// `hosted-console.slint` 的复制钮 `clicked => root.copy-line(root.install_dir)` →
/// `hosted-view.slint:90` 逐层上抛 → `main.slint:148` `copy-line(l) => command("copy","",l)` →
/// `pump::on_command` 的 "copy" 分支调 [`bg_win32::clipboard::set_text`] 并上屏「已复制到剪贴板」。
/// 这里钉的是**末端 API 真能成**(StorageUi 说"今天就能用",末端若不通过那句话就是假的)。
#[test]
#[ignore = "会替换机主剪贴板内容(档案 #32);验此链时显式跑 --ignored"]
fn copy_chain_endpoint_really_writes_clipboard() {
    bg_win32::clipboard::set_text("百工 AirSnip 复制链自检")
        .expect("剪贴板写入必须成功,否则给出带 api 名的 Win32 错误");
}

/// 互斥闸:动作占住模块时,同模块的 Hosted 请求必须被明确挡回(不并发改磁盘)。
#[test]
fn module_action_and_hosted_share_the_permit() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let (router, _keep) = Router::new(64);
    let core = test_core(router.clone());
    // 先把 airsnip 的额度占住(与 dispatch_hosted 同一把闸)
    assert!(core
        .hosted_inflight
        .lock()
        .unwrap()
        .insert("airsnip".into()));
    let mut sub = router.subscribe();
    rt.block_on(async {
        bootstrap::dispatch(
            &core,
            Command::Module {
                module: "airsnip".into(),
                method: "set_active".into(),
                args: serde_json::json!({"version": "1.0.0"}),
            },
        )
        .await;
        let ev = recv(&mut sub).await;
        let Event::Reply { json, .. } = ev else {
            panic!("应回 Reply,得 {ev:?}");
        };
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert!(
            v["error"]
                .as_str()
                .is_some_and(|e| e.contains("正在处理其他操作")),
            "在途操作期间必须拒,实得 {v}"
        );
    });
    core.hosted_inflight.lock().unwrap().remove("airsnip");
    let _ = std::fs::remove_dir_all(&core.versions_root);
    let _ = std::fs::remove_dir_all(&core.state_root);
}
