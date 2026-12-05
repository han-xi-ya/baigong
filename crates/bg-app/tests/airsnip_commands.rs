//! airsnip 命令钮(截图 / 贴图 / 打开设置面板)的接线测试(D25)。
//!
//! 分两层:
//! - **离线层**(默认跑):装配根派发链 + 声明面判据。全程**零副作用**——
//!   versions 根是临时空目录,`Tree::current_exe_dir()` 恒 None,流程在"未装"这一档就早退,
//!   既不 EnumWindows 也不做进程名快照(早退点见 `bootstrap::win_command_flow`),
//!   所以不会真起 airsnip、不会弹全屏框选、不会抢机主热键、不会开资源管理器
//!   (任务书副作用红线 #32)。
//! - **真机层**(`#[ignore]`):同一条 `dispatch → Guard::send_command` 链,送达判据取
//!   外部事实 —— 设置等 `airsnip.settings` 在场、截图等 `airsnip.overlay` 在场
//!   (判据出处 hanxi `airsnip/instance/prober.go:24-27`;贴图无独立窗可对账,真机层不投)。
//!   **跑法**(需机主点头,先清掉在场实例;截图那件会真弹全屏框选层并抢上游 F1,
//!   单独跑:`cargo test -p bg-app --test airsnip_commands -- shot_command_delivers_for_real --ignored --nocapture`):
//!   `cargo test -p bg-app --test airsnip_commands -- --ignored --nocapture`
//!
//! 动词与命令 ID 一律从方言层的 `commands.table` 现读:本文件不写命令钮的字面量名单
//! —— 名单会漂移(档案 #2/#27),而"哪些动词走消息窗"这本账只在方言层记一次。

#![cfg(windows)]

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use bg_app::bootstrap;
use bg_app::Core;
use bg_artifact::spec::Spec;
use bg_rpc::{Command, Event, HostedCommand, Router, Subscriber};

/// 离线 Core:三根目录全在临时区;模块注册表用真表(判据要读真 spec)。
fn offline_core(tag: &str) -> Arc<Core> {
    let stem = std::env::temp_dir().join(format!("bgcmd_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&stem);
    Arc::new(Core {
        runtime: tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap(),
        router: Router::new(64).0,
        registry: Arc::new(bg_modules::Registry::from_inventory()),
        versions_root: stem.join("versions"),
        data_root: stem.join("data"),
        state_root: stem.join("state"),
        guards: Arc::new(Mutex::new(Default::default())),
        hosted_inflight: Mutex::new(Default::default()),
        kill_tokens: Mutex::new(Default::default()),
        radar_stop: Arc::new(std::sync::atomic::AtomicBool::new(false)),
    })
}

/// 非阻塞泵到该模块的下一条 `module:<id>` 回执(5s 上限:超时就是回路线断,不许挂死)。
async fn recv_module(sub: &mut Subscriber, module: &str) -> serde_json::Value {
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        loop {
            if let Some(Event::Reply { channel, json }) = sub.try_recv() {
                if channel == format!("module:{module}") {
                    return serde_json::from_str(&json).expect("回执必须是 JSON");
                }
            }
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("module:{module} 回执超时"))
}

/// 发一条方言动作并取回回执。
async fn act(
    core: &Arc<Core>,
    sub: &mut Subscriber,
    module: &str,
    method: &str,
) -> serde_json::Value {
    bootstrap::dispatch(
        core,
        Command::Module {
            module: module.into(),
            method: method.into(),
            args: serde_json::json!({}),
        },
    )
    .await;
    recv_module(sub, module).await
}

/// 方言层的命令表动词(数据键,不是写死的名单)。
async fn dialect_verbs(core: &Arc<Core>, sub: &mut Subscriber) -> Vec<String> {
    let v = act(core, sub, "airsnip", "commands.table").await;
    let ids = v["ids"]
        .as_object()
        .unwrap_or_else(|| panic!("命令表读不出:{v}"));
    ids.keys().cloned().collect()
}

/// **接线判据(任务书第 1 条)**:命令钮的回执不再来自方言层的边界拒语。
/// 未安装这一档必须说"请先下载"、承认什么都没投递,且不许出现完成时。
#[test]
fn command_buttons_now_go_through_the_assembly_root() {
    let core = offline_core("wire");
    let mut sub = core.router.subscribe();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        let verbs = dialect_verbs(&core, &mut sub).await;
        assert!(!verbs.is_empty(), "方言层必须仍给出命令表");
        // **台账 ≠ 声明面**(2026-12-04 机主撤下贴图):命令表照旧给三个动词,
        // 但只有仍留在 spec 声明面上的那些才归装配根接管;撤了声明的必须原样落回
        // 方言层的拒语 —— 分法从两侧读数(spec.actions ∩ commands.table),不写死动词名。
        let spec = bg_modules::airsnip::spec();
        let declared: Vec<String> = verbs
            .iter()
            .filter(|v| spec.actions.iter().any(|a| a.id == **v))
            .cloned()
            .collect();
        let ledger_only: Vec<String> = verbs
            .iter()
            .filter(|v| !declared.contains(v))
            .cloned()
            .collect();
        assert!(
            !declared.is_empty(),
            "命令表里的动词一个都不在声明面上 = 钮又全成空壳:{verbs:?}"
        );
        for verb in declared {
            let v = act(&core, &mut sub, "airsnip", &verb).await;
            let text = v["reason"]
                .as_str()
                .or_else(|| v["error"].as_str())
                .or_else(|| v["message"].as_str())
                .unwrap_or_else(|| panic!("{verb} 回执没有可上屏的句子:{v}"));
            // ① 两条"没接线"话术都不许再出现:`还没有接上实现` = 装配根没接管,
            //    `命令投递通道还没接上` = D25 之前那句边界回执。出现任一都说明钮还必败。
            assert!(
                !text.contains("还没有接上实现") && !text.contains("命令投递通道还没接上"),
                "{verb} 仍拿边界回执:{text}"
            );
            // ② 空 versions 根 → 只能是"未装"这一档,且必须指名下一步
            assert_eq!(v["state"], "absent", "{verb} 状态档不对:{v}");
            assert!(text.contains("下载"), "{verb} 未装档必须指名下载:{text}");
            // ③ 诚实位:什么都没投、场上事实没动
            assert_eq!(v["ok"], serde_json::json!(false), "{verb}:{v}");
            assert_eq!(v["posted"], serde_json::json!(false), "{verb}:{v}");
            assert_eq!(v["state_changed"], serde_json::json!(false), "{verb}:{v}");
            // ④ 完成时一律不许出现(任务书第 2 条)
            for banned in ["已截图", "已贴图", "已确认送达", "成功"] {
                assert!(!text.contains(banned), "{verb} 不许说「{banned}」:{text}");
            }
        }
        // 撤了声明的动词:能力位闸门不放行 → 拿**方言层**那句"还没接上实现",
        // 且回执里不许出现装配根的状态位(连接管都没有,多一个 state 就是假接管)。
        assert_eq!(
            ledger_only,
            vec!["pin".to_string()],
            "只有撤了声明的动词该落回方言层,实得 {ledger_only:?}(命令表 {verbs:?})"
        );
        for verb in ledger_only {
            let v = act(&core, &mut sub, "airsnip", &verb).await;
            assert!(
                v["error"]
                    .as_str()
                    .unwrap_or_default()
                    .contains("还没有接上实现"),
                "{verb} 撤声明后必须拿方言层拒语:{v}"
            );
            assert!(v.get("state").is_none(), "{verb} 不该有装配根回执位:{v}");
        }
    });
    let _ = std::fs::remove_dir_all(core.versions_root.parent().unwrap());
}

/// **渲染面与执行面同一个判据**(任务书第 3 条):能力位说"这颗钮能服务",装配根就必须
/// 真接得住;能力位 Unwired 的动词,执行面必须仍落回方言层拒语。挡的是两种分叉:
/// "为了出钮谎报 served"与"藏了钮但动词还能被调用"。
#[test]
fn served_bit_and_execution_agree_per_verb() {
    let core = offline_core("served");
    let mut sub = core.router.subscribe();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        let spec: &Spec = bg_modules::airsnip::spec();
        let cap = bg_app::host_view::capabilities(spec, &core.data_root);
        let verbs = dialect_verbs(&core, &mut sub).await;
        // 同上:分法读两侧数据(命令表 ∩ 声明面),不写死动词名
        let declared: Vec<String> = verbs
            .iter()
            .filter(|v| spec.actions.iter().any(|a| a.id == **v))
            .cloned()
            .collect();
        // ① 命令表里**仍在声明面上**的每个动词:能力位 Wired(下发得到)+ 装配根接管(回执带 state 键)
        for verb in declared.clone() {
            let row = cap["actions"]
                .as_array()
                .unwrap()
                .iter()
                .find(|a| a["id"] == verb)
                .unwrap_or_else(|| panic!("{verb} 未下发(能力位与接线不一致):{cap}"));
            assert_eq!(
                row["slot"], "toolbar",
                "{verb} 应进工具条(摆位判据 = host_view::action_slot)"
            );
            assert!(bg_app::host_view::serviceable(spec, &verb), "{verb}");
            // 可对账/不可对账在判据档上必须看得出来(与 bootstrap 的
            // `proof_gate_follows_spec_not_dialect_table` 同一件事,从下发面再看一次)
            let reconcilable = row["proof_class"] == "WindowAppears";
            assert_eq!(
                reconcilable,
                row["phrase"] == "已投递(等待目标窗出现确认)",
                "{verb} 判据档与话术不自洽:{row}"
            );
            let v = act(&core, &mut sub, "airsnip", &verb).await;
            assert!(
                v.get("state").is_some(),
                "{verb} 没走装配根的命令流程(回执缺 state 位):{v}"
            );
        }
        // ② `import_local` 从"未接线"翻成"已接线"(2026-12-06 批 B:引擎件 importctl +
        // bootstrap 的 `"import_local"` 臂)。这条闸的**用意不变** —— 能力位与执行面必须同一
        // 事实 —— 只是方向翻了:现在它不许再拿方言层那句"还没有接上实现"(那是"没接线"的
        // 事实,不是现状),而是必须走装配根、并在**没有宾语**时按装配根自己的判据拒手。
        let stale = act(&core, &mut sub, "airsnip", "import_local").await;
        assert!(
            bg_app::host_view::serviceable(spec, "import_local"),
            "import_local 的 handler 已落地,served 位必须跟着进场(判据单源 = ToolAction::served)"
        );
        let err = stale["error"].as_str().unwrap_or_default();
        assert!(
            !err.contains("还没有接上实现"),
            "已接线的动词不许再拿'没接线'当拒语(旧读数冒充现状,踩坑档案 #41):{stale}"
        );
        assert!(
            err.contains("必须指名本机原件目录"),
            "没给 args.path 就该由装配根拒手并点名缺哪一位:{stale}"
        );
        // ③ 名单没长出第三份:命令钮不进 MUTATING_ACTIONS(重拉由 state_changed 承载)
        for verb in &verbs {
            assert!(
                !bootstrap::MUTATING_ACTIONS.contains(&verb.as_str()),
                "{verb} 不该进 MUTATING_ACTIONS:它会改的只是实例状态,由回执的 state_changed 说"
            );
        }
        // ④ 状态词表齐档:执行面可能产出的每一档都得有 spec 句子(否则只能拿兜底拒语上屏)。
        // 只问**仍在声明面上**的动词:撤了声明的(如 2026-12-04 的 `pin`)根本没有
        // "执行面能产出哪几档"这件事可言,拿它去 unwrap 声明条目就是假命题。
        for verb in &declared {
            let a = spec.actions.iter().find(|x| x.id == *verb).unwrap();
            for state in bootstrap::COMMAND_STATES {
                assert!(
                    a.title_for.iter().any(|(k, _)| k == state),
                    "{verb} 缺 {state} 档话术:装配根会退回点名缺键的兜底句"
                );
            }
        }
    });
    let _ = std::fs::remove_dir_all(core.versions_root.parent().unwrap());
}

// ────────────────────────── 真机层(默认不跑) ──────────────────────────

/// 靶子 exe:与 `crates/bg-process/tests/airsnip_real.rs` 的 `SRC` 同一件
/// (那份验引擎层闭环,这份验装配根链路;换机器时两处一起改)。
const SRC: &str = r"E:\System\桌面\工具\hanxi\bin\hanxidata\versions\airsnip_0.14.0\airsnip.exe";
const CLASS_HIDDEN: &str = "airsnip.hidden";
const CLASS_SETTINGS: &str = "airsnip.settings";
/// 落位目录的版本号:只为让 `Tree::installed_dirs` 认这个目录,不参与任何网络面。
const FAKE_VERSION: &str = "9.9.9";

/// 靶子目录的 RAII 收口(断言红时也要删,不在 %TEMP% 留 1.6MB 副本 — 坑见 airsnip_real)。
struct TempRoot(PathBuf);
impl Drop for TempRoot {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// 真机层的 Core:与 `offline_core` 同形,只把落位根指向临时区里的副本目录
/// (settings 与 shot 两条 `#[ignore]` 件共用,不在测试里抄两份装配骨架)。
fn real_core(root: &std::path::Path) -> Arc<Core> {
    Arc::new(Core {
        runtime: tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap(),
        router: Router::new(64).0,
        registry: Arc::new(bg_modules::Registry::from_inventory()),
        versions_root: root.join("versions"),
        data_root: root.join("data"),
        state_root: root.join("state"),
        guards: Arc::new(Mutex::new(Default::default())),
        hosted_inflight: Mutex::new(Default::default()),
        kill_tokens: Mutex::new(Default::default()),
        radar_stop: Arc::new(std::sync::atomic::AtomicBool::new(false)),
    })
}

/// 副本落位 + 伪装版本号 `9.9.9`(只为让 `Tree::installed_dirs` 认这个目录,
/// 不参与任何网络面),返回 RAII 临时根与 airsnip.exe 所在目录。
fn staged_copy(src: &str, tag: &str) -> TempRoot {
    let stem = TempRoot(std::env::temp_dir().join(format!("bgcmd_{tag}_{}", std::process::id())));
    let dir = stem.0.join("versions").join("airsnip").join(FAKE_VERSION);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(PathBuf::from(src), dir.join("airsnip.exe")).unwrap();
    stem
}

/// 已有实例在场的判定:自有链必须清场跑,绝不与用户实例抢全局单实例交接。
fn instance_already_running() -> bool {
    !bg_win32::window::windows_by_class(CLASS_HIDDEN, None).is_empty()
}

/// 关窗收口(关的是窗,不是实例)。
fn close_class(class: &str) {
    for hwnd in bg_win32::window::windows_by_class(class, None) {
        let _ = bg_win32::window::post_close(hwnd);
    }
}

/// 装配根的派发是 spawn 出去的(与 main 的派发循环同形),测试这边按订阅收回执。
fn send(host: &Arc<Core>, cmd: Command) {
    let inner = Arc::clone(host);
    let handle = inner.runtime.handle().clone();
    handle.spawn(async move {
        bootstrap::dispatch(&inner, cmd).await;
    });
}

/// **真机端到端(设置档)**:空跑一次「dispatch → 冷启动 airsnip → Guard 投 40003 → 复探
/// `airsnip.settings` → 优雅停 → 进程零残留」,全程走装配根(与界面点同一条形制)。
///
/// 跑法:`cargo test -p bg-app --test airsnip_commands -- --ignored --nocapture`
///
/// 安全边界(逐条照 `airsnip_real.rs` 的实证口径):
/// - 已有 airsnip 实例在场 → **直接跳过**:不与用户实例抢单实例交接、不代关用户的窗;
/// - 这一颗只投**设置**(弹的是面板窗,不抢屏幕、不抢热键);截图那颗另有
///   `shot_command_delivers_for_real_through_the_assembly_root`,副作用高一档、单独批准;
/// - 副本落在临时目录、版本号伪装成 `9.9.9`,不碰机主的 `versions/airsnip` 账本;
/// - 收口:关掉弹出来的设置面板 → `HostedCommand::Stop` 优雅停 → 断言零残留 → 删临时目录。
#[ignore = "真起 airsnip 实例(冷启动 + 弹设置面板):cargo test -p bg-app --test airsnip_commands -- --ignored --nocapture"]
#[test]
fn settings_command_delivers_for_real_through_the_assembly_root() {
    let src = PathBuf::from(SRC);
    if !src.is_file() {
        eprintln!("SKIP: airsnip 源件不在场({SRC})");
        return;
    }
    if instance_already_running() {
        eprintln!("SKIP: 已有 airsnip 实例在场 —— 自有链留待清场环境(绝不碰用户实例)");
        return;
    }
    let stem = staged_copy(SRC, "real");

    let core = real_core(&stem.0);
    let mut sub = core.router.subscribe();

    core.runtime.block_on(async {
        // 一次点击走完「拉起 + 打开设置面板」:回执必须自己说"这一趟启动过实例"
        send(
            &core,
            Command::Module {
                module: "airsnip".into(),
                method: "settings".into(),
                args: serde_json::json!({}),
            },
        );
        let v = recv_module(&mut sub, "airsnip").await;
        println!("REAL settings 回执:{v}");
        let text = v["message"].as_str().unwrap_or_else(|| panic!("{v}"));
        assert!(
            v["state_changed"].as_bool() == Some(true),
            "冷启动位没落地:{v}"
        );
        assert!(
            v["confirmed"].as_bool() == Some(true),
            "设置面板没等到(送达判据未回读):{text}"
        );
        assert!(text.contains(CLASS_SETTINGS), "回执要念得出判据窗:{text}");
        assert!(!text.contains("成功"), "只报事实,不宣布成功:{text}");

        // 收口 1:关掉弹出来的设置面板(关的是面板,不是实例)
        close_class(CLASS_SETTINGS);
        // 收口 2:优雅停自有实例(走 Hosted 通道,与界面那颗「停止」同一条路)
        send(
            &core,
            Command::Hosted {
                request_id: 9001,
                module: "airsnip".into(),
                call: HostedCommand::Stop,
            },
        );
        tokio::time::timeout(std::time::Duration::from_secs(15), async {
            loop {
                if let Some(Event::HostedReply { reply, .. }) = sub.try_recv() {
                    println!("REAL stop 回执:{}", reply.0);
                    return;
                }
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("停实例回执超时");
        tokio::time::sleep(std::time::Duration::from_millis(600)).await;
    });

    // 收口 3:残留判据取"在场口径"(与 airsnip_real 同一条:快照已逐个复核存活)
    let residue = bg_win32::process::pids_by_name("airsnip.exe");
    println!("REAL 残留名单={residue:?}");
    assert!(residue.is_empty(), "airsnip 实例没退干净:{residue:?}");
}

/// **真机层的截图档**(D25 判据回正 2026-12-04):投 40001 后等 `airsnip.overlay` 顶层窗
/// 在场 —— 判据逐字出处 hanxi `instance/prober.go:24-27`(「截图等 airsnip.overlay 顶层窗
/// 在场……不自证成功」)与 `instance/instance.go:205-211`(`Shot()` 的 `waitWin`)。
/// 百工侧走的是与 settings **同一段复探代码**(`bootstrap::win_command_flow`),类名取自
/// 方言表,等待时长同一位 `COMMAND_PROOF_WAIT_MS = 3000ms`(`UI-AIRSNIP.md:87/:102`)。
///
/// **副作用比 settings 高一档,必须单独批准**:这一颗会真冻结屏幕、弹全屏框选层,
/// 并与上游热键 F1 抢同一条通道。跑法(先清场:关掉在场实例、手头没有要截的图)——
/// `cargo test -p bg-app --test airsnip_commands -- shot_command_delivers_for_real --ignored --nocapture`
///
/// 断言只看回执说了什么,不猜屏幕内容:
/// - `confirmed` 为真 ⇔ 投后 overlay 窗**新出现**(投递前不在场,归因闸 `present_before`);
/// - 回执念得出 `airsnip.overlay` 类名,且**永不说"已截图/成功"**(只报窗在场这一件外部事实);
/// - 回执**不提任务栏/置前**:方言表 `focus_windows.shot = null`(hanxi `service.go:509`
///   「focused 仅对 settings 有意义:截图/贴图本就没有"可聚焦主窗"概念」)。
///
/// 收口:框选层是瞬态窗,测试不等它自己消失,直接按类名 `post_close` 掉再优雅停实例。
#[ignore = "真起 airsnip 实例并弹全屏框选层(抢上游 F1):cargo test -p bg-app --test airsnip_commands -- shot_command_delivers_for_real --ignored --nocapture"]
#[test]
fn shot_command_delivers_for_real_through_the_assembly_root() {
    let src = PathBuf::from(SRC);
    if !src.is_file() {
        eprintln!("SKIP: airsnip 源件不在场({SRC})");
        return;
    }
    if instance_already_running() {
        eprintln!("SKIP: 已有 airsnip 实例在场 —— 不与用户实例抢单实例交接、不代关用户的窗");
        return;
    }
    // 归因闸的前提:投之前 overlay 必须不在场(在场就说明有别的东西唤起了它)
    assert!(
        bg_win32::window::windows_by_class(bg_modules::airsnip::CLASS_OVERLAY, None).is_empty(),
        "开跑前就有 airsnip.overlay 在场,这一趟的证据不成立"
    );
    let stem = staged_copy(SRC, "shot");

    let core = real_core(&stem.0);
    let mut sub = core.router.subscribe();

    core.runtime.block_on(async {
        send(
            &core,
            Command::Module {
                module: "airsnip".into(),
                method: "shot".into(),
                args: serde_json::json!({}),
            },
        );
        let v = recv_module(&mut sub, "airsnip").await;
        println!("REAL shot 回执:{v}");
        let text = v["message"]
            .as_str()
            .or_else(|| v["reason"].as_str())
            .unwrap_or_else(|| panic!("shot 回执没有可上屏的句子:{v}"));
        assert_eq!(
            v["state_changed"].as_bool(),
            Some(true),
            "冷启动位没落地:{v}"
        );
        assert!(
            v["confirmed"].as_bool() == Some(true),
            "3s 内没等到 overlay 窗 = 未响应,必须如实报无法确认:{text}"
        );
        assert!(
            text.contains(bg_modules::airsnip::CLASS_OVERLAY),
            "回执要念得出复探的窗类名:{text}"
        );
        for banned in ["已截图", "已贴图", "成功"] {
            assert!(!text.contains(banned), "确认的是窗在场,不是动作完成:{text}");
        }
        assert!(
            !text.contains("任务栏") && !text.contains("置前"),
            "overlay 没有可聚焦主窗,回执不许编置前叙事:{text}"
        );

        // 收口:关掉还没自行消失的框选层 → 优雅停实例 → 断言零残留
        close_class(bg_modules::airsnip::CLASS_OVERLAY);
        send(
            &core,
            Command::Hosted {
                request_id: 9002,
                module: "airsnip".into(),
                call: HostedCommand::Stop,
            },
        );
        tokio::time::timeout(std::time::Duration::from_secs(15), async {
            loop {
                if let Some(Event::HostedReply { reply, .. }) = sub.try_recv() {
                    println!("REAL stop 回执:{}", reply.0);
                    return;
                }
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("停实例回执超时");
        tokio::time::sleep(std::time::Duration::from_millis(600)).await;
    });

    let residue = bg_win32::process::pids_by_name("airsnip.exe");
    println!("REAL 残留名单={residue:?}");
    assert!(residue.is_empty(), "airsnip 实例没退干净:{residue:?}");
}
