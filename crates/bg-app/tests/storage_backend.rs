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

/// §2 C:hanxi 服务面的入口里属于"存储/生命周期"的必须都在动作表上,
/// 且每条带判据档与分态话术。
/// **2026-12-04:CreateDesktopShortcut 从本模块的动作表撤下**(机主原话「airsnip 截图工具
/// 不需要创建桌面快捷图标」),它从"必须有"改成"必须没有" —— 引擎能力(`bg-app::shortcut`)
/// 原样保留,别的模块声明即可用。
#[test]
fn airsnip_actions_declare_the_hanzi_storage_surface() {
    let spec = bg_modules::airsnip::spec();
    let ids: Vec<&str> = spec.actions.iter().map(|a| a.id.as_str()).collect();
    for want in [
        "shot",
        "settings",
        "open_dir",
        "open_config_dir",
        "open_repo",
        "import_local",
        "set_active",
        "uninstall",
    ] {
        assert!(ids.contains(&want), "动作表必须有 {want},实得 {ids:?}");
    }
    // **2026-12-04 机主原话「不要贴图按钮」**:贴图从声明面撤下(方言台账
    // `commands.table` 的 40002 原样保留)。"表里还有"的钉子只在方言层那一条
    // (`bg-modules/src/airsnip/mod.rs::pin_is_dialect_ledger_only_not_a_declared_button`),
    // 这里**不**再钉第二份(档案 #2:同一事实两处表达必然漂移)。
    assert!(
        !ids.contains(&"pin"),
        "airsnip 不该再声明贴图钮,实得 {ids:?}"
    );
    assert!(
        !ids.contains(&"create_shortcut"),
        "airsnip 不该再有 create_shortcut,实得 {ids:?}"
    );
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
            // 家族状态词表 + 百工侧总览独有的 absent/unconfirmed,不认的词一律拒。
            // 词表两处各有出处:`stopping`/`quitting` 属过渡态(`pump::status_tone` 把
            // starting/quitting 一起判成蓝档,`pump::apply_overview` 的 None 分支也认 quitting;
            // hanxi `airsnip/instance/prober.go:31-32` 的家族词是 stopping,百工侧
            // 强杀那颗钮的收口态用 quitting —— 见 `bg-modules/src/{airsnip,openidea,frpc,flclash}/spec.rs`
            // 的 terminate_external),两者都算在册词,不许在这一份白名单里被漏掉。
            assert!(
                matches!(
                    state.as_str(),
                    "absent"
                        | "quitting"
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

/// 快捷方式这一位的三段事实钉在一起(2026-12-04 机主撤下 airsnip 的钮之后):
/// ① **airsnip 不再声明 `create_shortcut`** → 下发列表里没有 → 字段带「快捷」整组缺席,
///    不再出现机主看到的「未创建 [创建]」;
/// ② 引擎能力**没被删**:`spec.shortcut_name` 仍是 hanxi `service.go:682` 那个字面量的唯一副本
///    (留着是因为"有没有快捷方式"由动作表回答,不由名字字段回答;见 airsnip/spec.rs 的批注),
///    且 `shortcut::plan` 对未声明名字的模块照样拒(frpc 型),对声明了的模块仍指名「请先下载」
///    (hanxi service_test.go:409 的口径) —— 这一段用**合成 spec**,不碰机主桌面(档案 #32);
/// ③ 装配根不会再替 airsnip 执行 create_shortcut(能力位闸门),直接调用也拿中文拒语。
#[test]
fn shortcut_group_is_capability_gated_and_engine_stays_alive() {
    let spec = bg_modules::airsnip::spec();
    assert!(
        !spec.actions.iter().any(|a| a.id == "create_shortcut"),
        "airsnip 不该声明 create_shortcut(机主 2026-12-04:airsnip 不需要桌面快捷图标)"
    );
    assert!(
        !bg_app::host_view::serviceable(spec, "create_shortcut"),
        "能力位必须判它不可服务(下发与执行两条路都由此出局)"
    );
    let cap = bg_app::host_view::capabilities(spec, &PathBuf::from("D:\\d"));
    let rows = cap["actions"].as_array().expect("actions 必须是数组");
    assert!(
        !rows.iter().any(|r| r["id"] == "create_shortcut"),
        "下发列表里不许出现快捷方式钮:{:?}",
        rows.iter()
            .filter_map(|r| r["id"].as_str())
            .collect::<Vec<_>>()
    );
    // 字段带的「快捷」槽位因此是空串(UI 按 `band_shortcut != ""` 条件实例化)
    assert!(
        !rows
            .iter()
            .any(|r| r["slot"] == "band_shortcut" && r["id"] != serde_json::Value::Null),
        "没有 create_shortcut 就不该有 band_shortcut 槽位"
    );
    // ② 引擎面仍在:名字单源 + 未装指名「请先下载」(合成 spec,零桌面副作用)
    assert_eq!(
        spec.shortcut_name, "AirSnip 轻截",
        "hanxi 字面量的唯一副本仍留在 spec"
    );
    let mut with_shortcut = spec.clone();
    with_shortcut.id = "synth";
    with_shortcut.actions.push(ToolAction {
        id: "create_shortcut".into(),
        label: "创建桌面快捷方式".into(),
        proof_class: ProofClass::SyncReceipt,
        ..Default::default()
    });
    assert!(
        bg_app::host_view::serviceable(&with_shortcut, "create_shortcut"),
        "声明了就该能被服务(能力位不是 airsnip 专用的黑名单)"
    );
    let planned = bg_app::shortcut::plan(&with_shortcut, None);
    let err = planned.expect_err("未装必须拒");
    assert!(
        err.reason().contains("下载"),
        "引擎拒绝话术必须含「下载」:{}",
        err.reason()
    );
    assert!(
        !err.reason().contains("已创建") && !err.reason().contains("成功"),
        "未装不许静默成功:{}",
        err.reason()
    );
}

/// 引擎面会改磁盘/落账的动作按 SyncReceipt;`import_local` 声明了但引擎未接线(能力位
/// Unwired),回执必须来自方言层的**中文**拒语,不是假装成功(与 flclash 同档,见 spec_wiring.rs)。
#[test]
fn engine_side_actions_are_sync_receipts() {
    let spec = bg_modules::airsnip::spec();
    for id in ["import_local", "set_active", "uninstall"] {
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
    // **条数 = 能力位为 Wired 的条数**(2026-12-04 改):旧断言 `== spec.actions.len()`
    // 把"声明面"与"下发面"当成同一件事,而本轮正是把它们分开 —— import_local 仍在声明面
    // (hanxi 有这条服务面,是台账),但被能力位挡在下发面之外。
    let wired = bg_modules::airsnip::spec()
        .actions
        .iter()
        .filter(|a| a.served == bg_artifact::spec::ActionSupport::Wired)
        .count();
    assert_eq!(
        rows.len(),
        wired,
        "下发条数必须等于可服务条数(多一条 = 假入口,少一条 = 闸太狠)"
    );
    assert!(
        rows.iter().any(|r| r["id"] == "import_local"),
        "import_local 已接线(2026-12-06 批 B:装配根 importctl)⇒ 必须下发;能力位与实现面同源,不许分家"
    );
    let cs = rows
        .iter()
        .find(|r| r["id"] == "open_repo")
        .expect("下发里必须有 open_repo(仓库组那颗「打开」)");
    assert_eq!(cs["proof_class"], "Unprovable");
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
    // 每个用例一套独立临时根:只用 pid 会让同一二进制里的并发用例撞进同一个
    // versions/state 目录(2026-12-04 加行级动作用例时踩到:一个用例造好的假装树
    // 被另一个"什么都没装"的用例看见,拒绝路径变成真去开资源管理器)。
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let stamp = std::process::id();
    let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    Arc::new(Core {
        runtime: tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap(),
        router,
        registry: Arc::new(bg_modules::Registry::from_inventory()),
        versions_root: std::env::temp_dir().join(format!("bgstor_versions_{stamp}_{seq}")),
        data_root: std::env::temp_dir().join(format!("bgstor_data_{stamp}_{seq}")),
        // state_root 单独一份:快捷方式账本文件写在这里,不碰机主的真 state 目录
        state_root: std::env::temp_dir().join(format!("bgstor_state_{stamp}_{seq}")),
        guards: Arc::new(Mutex::new(Default::default())),
        hosted_inflight: Mutex::new(Default::default()),
        kill_tokens: Mutex::new(Default::default()),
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
        // 未装打开安装目录 → 指名要先下载(hanxi service.go:364-367 同口径)
        ("open_dir", serde_json::json!({}), "下载"),
        // 未装设使用版本 → 同样指名先下载
        ("set_active", serde_json::json!({}), "下载"),
        // 没指名版本的卸载 → 拒,且要说清缺什么(scope=Version 的闸)
        ("uninstall", serde_json::json!({}), "必须指名版本"),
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

        // import_local:**2026-12-06 批 B 起由装配根接管**(引擎件 importctl)。
        // 这条闸的原意不变 —— 拒语必须是给人看的中文、不许裸抛英文、失败话术不许含"成功"
        // (旧回执是 `unknow airsnip dialect method: import_local`,半英文 + 拼写错误,
        // 2026-12-04 机主截图)—— 只是来源从方言层换成装配根:这里 `args` 是 Null,
        // 没给 `path` 就不许猜一个目录去复制,拒语要**点名缺哪一位宾语**。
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
        let err = v["error"]
            .as_str()
            .unwrap_or_else(|| panic!("import_local 缺宾语必须拒手(不假装成功),实得 {v}"));
        assert!(
            err.contains("args.path"),
            "拒语要保留可诊断的技术信息(缺的是哪一位参数):{err}"
        );
        assert!(
            !err.contains("还没有接上实现") && !err.contains("dialect method"),
            "已接线的动词不许再落回方言层'没接线'那句拒语(旧读数冒充现状,档案 #41):{err}"
        );
        assert!(
            err.chars()
                .any(|c| c as u32 >= 0x4e00 && c as u32 <= 0x9fff),
            "拒语必须是给人看的中文:{err}"
        );
        for bad in ["unknow", "unknown", "dialect method", "not implemented"] {
            assert!(!err.contains(bad), "拒语不许裸抛英文话术({bad}):{err}");
        }
        assert!(!err.contains("成功"), "失败话术不许含成功:{err}");
        // create_shortcut 同理:动作表已撤下 → 引擎不接管(hosted_action 的能力位闸门),
        // 任何调用方(哪怕绕过 UI)都拿同一条中文拒语,不会真去写机主桌面(档案 #32)
        bootstrap::dispatch(
            &core,
            Command::Module {
                module: "airsnip".into(),
                method: "create_shortcut".into(),
                args: serde_json::Value::Null,
            },
        )
        .await;
        let ev = recv(&mut sub).await;
        let Event::Reply { json, .. } = ev else {
            panic!("应回 Reply");
        };
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert!(
            v["error"]
                .as_str()
                .is_some_and(|e| e.contains("create_shortcut") && e.contains('（')),
            "撤下声明后的 create_shortcut 必须被拒且回执是中文,实得 {v}"
        );
        assert!(
            !bg_app::shortcut::store_path(&core.state_root).exists(),
            "被能力位挡下的调用不许落任何账"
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
        shortcut: Some(("stale", None, Some("D:\\old.exe"))),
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
        assert!(
            v.get(key).is_some(),
            "storage 没发 {key},HostedState 对应字段会停在默认值"
        );
    }
    assert_eq!(v["install_files"], 7);
    assert_eq!(v["install_partial"], true);
    assert_eq!(v["shortcut_state"], "stale");
    assert_eq!(v["shortcut_target"], "D:\\old.exe");
    // 共享附注两位走 capabilities(§3.6),与 storage 一起凑满那 11 位
    let cap = bg_app::host_view::capabilities(bg_modules::airsnip::spec(), &PathBuf::from("D:\\d"));
    assert!(cap.get("data_dir_shared").is_some() && cap.get("data_dir_note").is_some());
    // 2026-12-04 追加:仓库地址的显示分段(同一个 repo_url 派生)与每条动作的摆位键
    // 都必须发得出来 —— 泵读不到 `slot` 就退回按 scope 猜,字段带四组会整组消失
    assert!(cap.get("repo_host").is_some() && cap.get("repo_slug").is_some());
    assert!(
        cap["actions"]
            .as_array()
            .is_some_and(|rows| !rows.is_empty() && rows.iter().all(|r| r.get("slot").is_some())),
        "每条下发的动作都必须带 slot 键"
    );
    // 字段带槽位与仓库分段 = 泵写 HostedState 的字符串位(空串 = 该组不渲染)。
    // 这里**直接读 state.slint 源码**比对名字(不是手抄名单):泵与 UI 的字段名一漂,
    // UI 就静默停在默认值 —— 那正是"看起来没数据"的假象(本测试头注的同一条纪律)。
    let slint = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../ui/ui_lib/slint/state.slint"),
    )
    .expect("state.slint 必须读得到(契约闸的前提)");
    for key in [
        "band_install",
        "band_data",
        "band_shortcut",
        "band_repo",
        "repo_host",
        "repo_slug",
    ] {
        assert!(
            slint.contains(&format!("in property <string> {key}:")),
            "HostedState 缺字段 {key}(泵 set_{key} 会编译失败,或更糟:UI 根本不消费)"
        );
    }
    // 后端侧的键名必须与 UI 字段名逐字同名(泵只做 text("键") → set_字段)
    assert!(cap.get("repo_host").is_some() && cap.get("repo_slug").is_some());
}

/// 重拉名单与动作声明面的交叉闸(**判据方向 2026-12-04 改,不是放宽**)。
///
/// 旧写法钉"每条 MUTATING_ACTIONS 都在 airsnip 动作表上":airsnip 已按机主要求撤下
/// `create_shortcut`,而且这条名单本来就是**引擎面**(所有模块共用)的,钉在单个模块身上
/// 是错的耦合。真正会咬人的方向是反的:**模块声明了一条会改磁盘事实、且能力位已接线的动作,
/// 却没进重拉名单** → 回执落屏后界面停在动作前的旧值(体积还是上个版本的、active 指针还是旧的)。
/// 判据用 `proof_class == SyncReceipt`(= spec.rs 头注的「回执可回读」档,引擎自己同步做完
/// 并留下可核对的事实)—— 目录揭示/命令投递(Unprovable)不改磁盘,不参与这条闸。
#[test]
fn mutating_actions_cover_every_sync_receipt_action() {
    let registry = bg_modules::Registry::from_inventory();
    let mut checked = 0usize;
    for entry in registry.catalog() {
        let Some(spec) = registry.get(entry.id).and_then(|m| m.spec()) else {
            continue;
        };
        for a in &spec.actions {
            if a.proof_class != bg_artifact::spec::ProofClass::SyncReceipt {
                continue;
            }
            checked += 1;
            assert!(
                bg_app::bootstrap::MUTATING_ACTIONS.contains(&a.id.as_str()),
                "{} 的 {} 是 SyncReceipt(会改磁盘事实)却没进 MUTATING_ACTIONS:动作后不会重拉总览",
                spec.id,
                a.id
            );
        }
    }
    assert!(
        checked > 0,
        "一条 SyncReceipt 都没扫到 = 判据或 spec 读空了,这条闸形同虚设"
    );
    // 名单里允许留"引擎已实现、暂无模块声明"的动词:`create_shortcut` 就是(快捷方式能力
    // 保留给 flclash 等后续模块,引擎面由 `crates/bg-app/src/shortcut.rs` 的测试钉住)。
    assert!(
        bg_app::bootstrap::MUTATING_ACTIONS.contains(&"create_shortcut"),
        "create_shortcut 仍是引擎面的改盘动作,摘掉它 = 接线后不会重拉"
    );
    // airsnip 侧的事实(机主 2026-12-04):快捷方式已从本模块撤下,不再出现在动作表
    assert!(
        !bg_modules::airsnip::spec()
            .actions
            .iter()
            .any(|a| a.id == "create_shortcut"),
        "airsnip 不得再声明 create_shortcut"
    );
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

// ── requirement 1/2/3:作用面判据进 spec、行级动作缺版本必须拒(不再回落当前版本) ──

/// 判据单源检查:airsnip 的三条行级动作必须在 **spec 声明面** 上写 `scope = Version`,
/// 其余动作与其余模块一律默认 `Module`(装配根与 UI 都不再挂自己的 id 名单 ——
/// 这条断言就是"没有第二份名单"的证明:名单改动只会在这里失败,不会静默漂移)。
#[test]
fn row_scoped_actions_are_declared_on_the_spec_surface() {
    use bg_artifact::spec::ActionScope;
    let spec = bg_modules::airsnip::spec();
    for id in ["set_active", "uninstall"] {
        assert_eq!(
            action(id, &spec.actions).scope,
            ActionScope::Version,
            "{id} 的宾语是某一个版本,必须在 spec 上声明成 Version"
        );
    }
    // **import_local 反过来**(2026-12-06 批 B 接线时改口,理由留档在 airsnip spec):
    // 版本是导入的**产出**不是宾语;挂 Version 时钮只落在版本行上,而"本机装了、百工什么都没装"
    // 这一档(导入的唯一用处)根本没有行可点。所以它必须留在 Module 作用面。
    assert_eq!(
        action("import_local", &spec.actions).scope,
        ActionScope::Module,
        "import_local 的宾语是源目录,作用面必须是 Module(否则这条动作锁死在最该用它的场景之外)"
    );
    // 全局动作不许被顺手标成 Version(标了就是"给它塞一个没意义的版本参数")
    // `pin` 不在名单里:它 2026-12-04 起不在声明面(机主「不要贴图按钮」),
    // 动作不在声明面上,"作用面"就没有宾语可问。贴图若被加回声明面,
    // 先红的是方言层那条钉子,轮不到这里。
    for id in [
        "shot",
        "settings",
        "open_dir",
        "open_config_dir",
        "open_repo",
    ] {
        assert_eq!(
            action(id, &spec.actions).scope,
            ActionScope::Module,
            "{id} 作用于模块,不带版本"
        );
    }
    // 其余模块本轮不编判据:默认档必须原样是 Module(漏标 = 行为不变,不会假成功)
    for id in ["openidea", "flclash", "frpc"] {
        let s = bg_modules::Registry::from_inventory()
            .get(id)
            .and_then(|m| m.spec())
            .expect("托管模块");
        assert!(
            s.actions.iter().all(|a| a.scope == ActionScope::Module),
            "{id} 本轮没有行级动作"
        );
    }
}

/// 作用面必须能穿过装配根流到线上(UI 唯一的读取面就是这一键)。
#[test]
fn capabilities_publish_the_scope_key() {
    let cap = bg_app::host_view::capabilities(bg_modules::airsnip::spec(), &PathBuf::from("D:\\d"));
    let rows = cap["actions"].as_array().expect("actions 必须是数组");
    let need = |id: &str| -> String {
        rows.iter()
            .find(|r| r["id"] == id)
            .unwrap_or_else(|| panic!("下发里缺 {id}"))
            .get("scope")
            .and_then(|v| v.as_str())
            .unwrap_or_else(|| panic!("{id} 没下发 scope(UI 就只能靠 id 名单猜作用面)"))
            .to_string()
    };
    assert_eq!(need("set_active"), "version");
    assert_eq!(need("uninstall"), "version");
    assert_eq!(need("open_repo"), "module");
    assert_eq!(need("open_dir"), "module");
    // import_local 接线后走 Module 作用面(源目录不是版本),下发必须带这一位 ——
    // UI 靠它决定这颗钮摆工具条还是摆版本行,不靠 id 名单猜(判据单源在 spec)
    assert_eq!(need("import_local"), "module");
    // `create_shortcut` 已撤下声明,连 scope 键都不该有(下发面没有这一行 = UI 无从渲染)
    assert!(
        !rows.iter().any(|r| r["id"] == "create_shortcut"),
        "撤下声明的动作不得出现在下发面:{:?}",
        rows.iter()
            .filter_map(|r| r["id"].as_str())
            .collect::<Vec<_>>()
    );
    // 摆位键与 scope 同在(pump 唯一读取的分流键;缺了它就退回按 scope 猜,字段带会消失)
    assert!(rows
        .iter()
        .all(|r| r.get("slot").and_then(|v| v.as_str()).is_some()));
    assert_eq!(
        rows.iter()
            .find(|r| r["id"] == "open_dir")
            .and_then(|r| r["slot"].as_str()),
        Some("band_install"),
        "字段带槽位必须由装配根算好下发,不由 UI 认 id"
    );
}

/// 造一棵真装着版本的临时树:目录 = `<versions_root>/airsnip/<ver>/<anchor>`,
/// `active.txt` 指向 `active`。**只在临时目录里动文件**,不碰机主的落位根。
fn fake_install(versions_root: &std::path::Path, versions: &[&str], active: &str) {
    let module = versions_root.join("airsnip");
    for v in versions {
        let dir = module.join(v);
        std::fs::create_dir_all(&dir).unwrap();
        // 锚点必须是非零普通文件(tree::has_anchor 的判据),内容随便
        std::fs::write(dir.join("airsnip.exe"), b"MZ fake exe").unwrap();
    }
    std::fs::write(module.join("active.txt"), active).unwrap();
}

fn active_pointer(versions_root: &std::path::Path) -> String {
    std::fs::read_to_string(versions_root.join("airsnip/active.txt"))
        .unwrap_or_default()
        .trim()
        .to_string()
}

/// **缺陷本体(requirement 3)**:树里装着 1.1.1(= 当前使用版本)和 1.0.0,
/// 调用方不带 version 就来 `set_active` —— 旧实现回落到当前版本,把 1.1.1 又设一遍
/// 并报「已将 1.1.1 设为使用版本」(界面毫无变化 = 假成功)。现在必须明确拒绝,
/// 且**指针一个字都不许动**。
#[test]
fn set_active_without_version_refuses_instead_of_falling_back() {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let (router, _keep) = Router::new(64);
    let core = test_core(router.clone());
    fake_install(&core.versions_root, &["1.1.1", "1.0.0"], "1.1.1");
    let mut sub = router.subscribe();
    rt.block_on(async {
        bootstrap::dispatch(
            &core,
            Command::Module {
                module: "airsnip".into(),
                method: "set_active".into(),
                args: serde_json::json!({}),
            },
        )
        .await;
        let Event::Reply { json, .. } = recv(&mut sub).await else {
            panic!("缺版本必须回 Reply,不许静默");
        };
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        let err = v["error"]
            .as_str()
            .unwrap_or_else(|| panic!("缺版本必须报错,实得 {v}(静默/假成功都不许)"));
        assert!(err.contains("必须指名版本"), "拒语要说清缺什么:{err}");
        assert!(!err.contains("已将"), "拒语不许夹带成功话术:{err}");
        // 指针未动 = 没有偷偷"把当前版本再设一遍"
        assert_eq!(active_pointer(&core.versions_root), "1.1.1");
    });
    let _ = std::fs::remove_dir_all(&core.versions_root);
    let _ = std::fs::remove_dir_all(&core.state_root);
}

/// 行级动作带上版本就真做事(拒绝不是"永远拒绝"的挡箭牌),回执逐字照 hanxi
/// `managedCommon.ts:63`,并且指针真的换了人。
#[test]
fn set_active_with_explicit_version_switches_the_pointer() {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let (router, _keep) = Router::new(64);
    let core = test_core(router.clone());
    fake_install(&core.versions_root, &["1.1.1", "1.0.0"], "1.1.1");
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
        let Event::Reply { json, .. } = recv(&mut sub).await else {
            panic!("应回 Reply");
        };
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["ok"], true, "带版本的行级动作必须执行,实得 {v}");
        assert_eq!(v["active"], "1.0.0");
        assert_eq!(v["message"], "已将 1.0.0 设为使用版本");
    });
    assert_eq!(
        active_pointer(&core.versions_root),
        "1.0.0",
        "回执说换了人,磁盘上就必须真换"
    );
    let _ = std::fs::remove_dir_all(&core.versions_root);
    let _ = std::fs::remove_dir_all(&core.state_root);
}

/// 卸载同一条闸:没指名版本就不许删任何东西(旧实现回落到当前版本 = 无确认删目录)。
/// 行内的卸载入口走 `HostedCommand::Uninstall{version}`(带二段确认),这条动作通道
/// 只接受调用方自己指名的版本。
#[test]
fn uninstall_action_without_version_deletes_nothing() {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let (router, _keep) = Router::new(64);
    let core = test_core(router.clone());
    fake_install(&core.versions_root, &["1.1.1"], "1.1.1");
    let mut sub = router.subscribe();
    rt.block_on(async {
        bootstrap::dispatch(
            &core,
            Command::Module {
                module: "airsnip".into(),
                method: "uninstall".into(),
                args: serde_json::json!({}),
            },
        )
        .await;
        let Event::Reply { json, .. } = recv(&mut sub).await else {
            panic!("应回 Reply");
        };
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert!(
            v["error"]
                .as_str()
                .is_some_and(|e| e.contains("必须指名版本")),
            "无版本卸载必须拒,实得 {v}"
        );
    });
    assert!(
        core.versions_root
            .join("airsnip/1.1.1/airsnip.exe")
            .is_file(),
        "拒绝路径不许删掉任何文件"
    );
    let _ = std::fs::remove_dir_all(&core.versions_root);
    let _ = std::fs::remove_dir_all(&core.state_root);
}

/// **定因取证(只读,零副作用)**:本机桌面是重定向到非系统盘的 `E:\System\桌面`,
/// 而 `bg_win32::shortcut::desktop_dir()` 走 SHGetFolderPathW(CSIDL_DESKTOPDIRECTORY) ——
/// 这条路径必须真验,不能靠"应该能拿到"。本用例不写任何东西。
#[test]
fn desktop_dir_resolves_the_redirected_folder_read_only() {
    let dir = bg_win32::shortcut::desktop_dir()
        .expect("SHGetFolderPathW 必须能给出桌面目录,否则 create_shortcut 的失败档就是桌面");
    assert!(dir.is_dir(), "桌面路径必须是真目录:{dir:?}");
    // 与 shell 自己的口径对照(SHGetFolderPathW 与 HKCU\User Shell Folders\Desktop 同源)
    let naive = std::env::var("USERPROFILE")
        .map(|p| PathBuf::from(p).join("Desktop"))
        .unwrap_or_default();
    println!(
        "desktop_dir = {}（重定向生效 = {}）",
        dir.display(),
        dir != naive
    );
}

/// 端到端建快捷方式:**默认 ignore —— 它会往机主真桌面写 .lnk**(档案 #32 的可见状态,
/// 任务书明令不许偷偷写真桌面)。`create_desktop_shortcut` 不支持目标目录注入
/// (桌面路径在 bg-win32 内部取,本轮禁改它),所以只能人工显式跑:
/// `cargo test -p bg-app --test storage_backend -- --ignored`。
/// 需要真机验的证据是:COM 那一段(CoInitializeEx / CoCreateInstance / IPersistFile::Save)
/// 在重定向桌面 + 含空格与非 ASCII 的名字「AirSnip 轻截」上到底成不成。
#[test]
#[ignore = "会往机主真桌面写 .lnk(档案 #32);要验成功路径时显式跑 --ignored 并手工清理"]
fn create_shortcut_real_desktop_endpoint() {
    let spec = bg_modules::airsnip::spec();
    let root = PathBuf::from(std::env::var("APPDATA").unwrap()).join("baigongdata");
    let exe_dir = bg_artifact::tree::Tree::open(root.join("versions"), spec)
        .current_exe_dir()
        .expect("落位目录判读")
        .expect("本机装有 airsnip");
    let (lnk, recorded) = bg_app::shortcut::create(&root.join("state"), spec, Some(&exe_dir))
        .expect("创建失败就把 Win32 原因贴出来");
    println!("lnk = {} recorded = {recorded}", lnk.display());
}
