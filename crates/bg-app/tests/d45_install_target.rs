//! D45 判据：**取消必须能在任何安装入口上按下去**。
//!
//! 缺口长这样：`Install { version: None }`（"装最新"档）提交时，界面手里没有版本号，
//! 而真正要装的那一版是引擎在远端列表闸之后才算出来的。于是 `paint_install_rows` 比不中
//! 任何行 —— 版本行不显「下载中」，而那颗取消钮只在 `state == 2` 的行上画出来
//! （`version-table.slint:490`），所以**屏上按不到取消**（RPC 面 `Command::CancelInstall`
//! 一直是通的，缺的只是入口）。
//!
//! 修法：引擎把定出来的版本号经 `Event::InstallTarget` 回灌，泵记进页仓去标行。
//!
//! 为什么整份只有一个 `#[test]`：Slint 窗口要跑在进程主线程上（同 `ui_navigation.rs`，
//! 那个文件干脆用 `harness = false`），多个测试各起一个窗口会撞原生事件循环。
#![cfg(windows)]

use std::sync::{Arc, Mutex};

use bg_app::{pump, Core};
use bg_rpc::{Command, Event, HostedCommand, Reply, Router};
use slint::{ComponentHandle, Model};
use ui_lib::{AppWindow, HostedState};

/// 两版并立的总览档：1.1.1 可装、1.1.0 已装（开页与动作后重拉共用同一份，别抄两遍）。
fn overview_two_versions() -> serde_json::Value {
    serde_json::json!({
        "status": "stopped",
        "installed": ["1.1.0"],
        "releases": [
            {"version": "1.1.1", "installed": false, "has_asset": true},
            {"version": "1.1.0", "installed": true, "has_asset": true}
        ]
    })
}

struct Ui {
    win: AppWindow,
    core: Core,
    models: pump::UiModels,
    commands: tokio::sync::mpsc::Receiver<Command>,
    subscriber: bg_rpc::Subscriber,
}

impl Ui {
    fn new() -> Self {
        let tmp = std::env::temp_dir().join(format!("baigong-d45-{}", std::process::id()));
        let (router, commands) = Router::new(64);
        let core = Core {
            runtime: tokio::runtime::Builder::new_current_thread()
                .build()
                .unwrap(),
            router: router.clone(),
            registry: Arc::new(bg_modules::Registry::from_inventory()),
            versions_root: tmp.join("versions"),
            data_root: tmp.clone(),
            state_root: tmp.join("state"),
            guards: Arc::new(Mutex::new(Default::default())),
            hosted_inflight: Mutex::new(Default::default()),
            kill_tokens: Mutex::new(Default::default()),
            radar_stop: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        };
        let win = AppWindow::new().unwrap();
        let models = pump::seed_catalog(&win, &core);
        pump::wire_commands(&win, &core, &models);
        Self {
            win,
            core,
            models,
            commands,
            subscriber: router.subscribe(),
        }
    }

    fn invoke(&self, name: &str, module: &str, arg: &str) {
        self.win
            .invoke_command(name.into(), module.into(), arg.into(), "".into());
    }

    fn pump(&mut self) {
        pump::pump_once(
            &self.win.as_weak(),
            &self.core.router,
            &mut self.subscriber,
            &self.models,
        );
    }

    /// 取一条托管命令，返回 (请求号, 模块, 动词)。`who` 是调用点名字 ——
    /// 这条链上有四处取命令，报错只说"第几行"没用，说"哪一单"才有用。
    fn take_hosted(&mut self, who: &str) -> (u64, String, HostedCommand) {
        let Command::Hosted {
            request_id,
            module,
            call,
        } = self.commands.try_recv().unwrap_or_else(|e| {
            panic!(
                "期望一条托管命令(调用点 {who}):{e:?}；当前页={:?} 模块={:?}",
                self.win.get_page(),
                self.win.get_current_module()
            )
        })
        else {
            panic!("投递的不是托管命令");
        };
        (request_id, module, call)
    }

    /// 打开 airsnip 并把总览灌回去：版本表里从此有 1.1.1（可安装）与 1.1.0（已安装）。
    ///
    /// 注意要**连追一发静默重拉一起回**：总览回执后泵会自己再排一次 Overview（判据在
    /// `submit_hosted_quiet`），那一发不回干净，模块上就还挂着在途请求 —— 后续 install
    /// 会被 `submit_hosted_with` 的互斥挡掉（这是既有行为，不是缺陷）。
    fn open_airsnip_with_two_versions(&mut self) {
        let overview = overview_two_versions();
        self.invoke("open", "airsnip", "");
        let (id, module, call) = self.take_hosted("开页总览");
        assert!(matches!(call, HostedCommand::Overview), "开页先拉总览");
        self.reply_hosted(id, &module, &call, overview);
        // 开页这一发不回追重拉（重拉只在**改过磁盘/进程状态**的动作后发，判据见
        // `submit_hosted_quiet`）；这里断言通道干净 = 没有在途请求留给下一单。
        assert!(
            self.commands.try_recv().is_err(),
            "开页链收尾后不该有残留命令（残留 = 在途请求没回干净）"
        );
    }

    /// 把一单收尾（回执 + 泵一轮）。取消档的话术由装配根决定，这里只关心界面回到可操作。
    fn reply_hosted(
        &mut self,
        id: u64,
        module: &str,
        call: &HostedCommand,
        value: serde_json::Value,
    ) {
        self.core.router.emit(Event::HostedReply {
            request_id: id,
            module: module.into(),
            call: call.clone(),
            reply: Reply(value),
        });
        self.pump();
    }

    /// 页仓里的版本行实况：(版本号, 状态档, 文案, 进度)。
    fn rows(&self, module: &str) -> Vec<(String, i32, String, i32)> {
        let m = self.models.versions_of(module);
        (0..m.row_count())
            .map(|i| {
                let r = m.row_data(i).unwrap();
                (
                    r.version.to_string(),
                    r.state,
                    r.state_text.to_string(),
                    r.progress,
                )
            })
            .collect()
    }

    fn emit_target(&mut self, id: u64, module: &str, version: &str) {
        self.core.router.emit(Event::InstallTarget {
            request_id: id,
            module: module.into(),
            version: version.into(),
        });
        self.pump();
    }

    fn emit_progress(&mut self, id: u64, module: &str, done: u64, total: u64) {
        self.core.router.emit(Event::Progress {
            request_id: id,
            task: "install".into(),
            module: module.into(),
            done,
            total,
            desc: "下载".into(),
        });
        self.pump();
    }

    /// 屏上（当前页绑定面）正在"下载中"的那一行的版本号。
    fn visible_downloading(&self) -> Vec<String> {
        let v = self.win.global::<HostedState>().get_versions();
        (0..v.row_count())
            .filter_map(|i| v.row_data(i))
            .filter(|r| r.state == 2)
            .map(|r| r.version.to_string())
            .collect()
    }
}

#[test]
fn install_target_marks_the_row_on_every_install_entry() {
    let mut ui = Ui::new();
    ui.open_airsnip_with_two_versions();

    // ══ 甲：不带版本号的安装（"装最新"档）══
    ui.invoke("install", "airsnip", "");
    let (id, module, call) = ui.take_hosted("装最新");
    assert_eq!(module, "airsnip");
    assert!(
        matches!(&call, HostedCommand::Install { version: None }),
        "空版本号必须走「装最新」档，实测 {call:?}"
    );

    // ① 只有进度、没有版本号 —— 一行都不许标成"下载中"。
    //   这条同时是"不许拿没定版当已定版"的底线：进度里只有字节数，编不出版本号。
    ui.emit_progress(id, "airsnip", 50, 100);
    let rows = ui.rows("airsnip");
    assert_eq!(rows.len(), 2, "总览灌回去应有两行");
    assert!(
        rows.iter().all(|(_, state, _, _)| *state != 2),
        "引擎还没定版，任何行都不许显「下载中」（实测 {rows:?}）"
    );

    // ② 迟到的旧请求号不得作数（请求号是这道闸的钥匙）。
    ui.emit_target(id - 1, "airsnip", "1.1.1");
    assert!(
        ui.rows("airsnip")
            .iter()
            .all(|(_, state, _, _)| *state != 2),
        "旧请求号的事件不得标行（实测 {:?}）",
        ui.rows("airsnip")
    );

    // ③ 引擎定出 1.1.1 → 那一行必须变"下载中"，另一行不受牵连。
    ui.emit_target(id, "airsnip", "1.1.1");
    let rows = ui.rows("airsnip");
    let hit = rows
        .iter()
        .find(|(v, ..)| v == "1.1.1")
        .expect("1.1.1 那行必须在表里");
    assert_eq!(hit.1, 2, "定版后那一行必须是「下载中」档（实测 {rows:?}）");
    assert_eq!(hit.2, "下载中", "文案要说「下载中」（实测 {rows:?}）");
    let other = rows.iter().find(|(v, ..)| v == "1.1.0").unwrap();
    assert_eq!(other.1, 1, "已安装的那行不该被动成下载中（实测 {rows:?}）");
    assert_eq!(
        ui.visible_downloading(),
        vec!["1.1.1".to_string()],
        "屏上必须是 1.1.1 那行在动 —— 机主看到的就是这张表"
    );

    // ④ 取消入口：按模块投递，不需要版本号。旧行为里这里"屏上按不到"，
    //   因为那颗钮只在 state==2 的行上画；现在行标上了，入口就通了。
    ui.invoke("cancel-install", "airsnip", "");
    match ui.commands.try_recv().expect("应投递一条平台命令") {
        Command::CancelInstall { module } => assert_eq!(module, "airsnip"),
        other => panic!("取消安装必须投 CancelInstall，实测 {other:?}"),
    }

    // ══ 乙：带版本号的入口不得被回灌面改坏（它本来就能标行）══
    // 先让甲这一单收尾（同模块只许一单在跑，判据在 submit_hosted_with 的互斥）。
    ui.reply_hosted(id, "airsnip", &call, serde_json::json!({"cancelled": true}));
    // 改过磁盘状态的动作收尾后，泵追一发静默重拉 —— 必须回干净，
    // 否则在途请求会把下一单挡在 `submit_hosted_with` 的互斥外（这是既有行为，不是缺陷）。
    let (rid, rmod, rcall) = ui.take_hosted("取消后的静默重拉");
    assert!(
        matches!(rcall, HostedCommand::Overview),
        "动作收尾后应追发总览重拉，实测 {rcall:?}"
    );
    ui.reply_hosted(rid, &rmod, &rcall, overview_two_versions());
    ui.invoke("install", "airsnip", "1.1.1");
    let (id2, _, call2) = ui.take_hosted("装指定版");
    assert!(
        matches!(&call2, HostedCommand::Install { version: Some(v) } if v == "1.1.1"),
        "带版本入口必须把版本号带上，实测 {call2:?}"
    );
    ui.emit_progress(id2, "airsnip", 30, 100);
    assert_eq!(
        ui.rows("airsnip")
            .iter()
            .find(|(v, ..)| v == "1.1.1")
            .unwrap()
            .1,
        2,
        "带版本入口的旧路径不得退化"
    );
    // 引擎随后回灌同一个版本号：不得多标一行
    ui.emit_target(id2, "airsnip", "1.1.1");
    assert_eq!(
        ui.rows("airsnip")
            .iter()
            .filter(|(_, state, _, _)| *state == 2)
            .count(),
        1,
        "同一时刻只许一行在下载（实测 {:?}）",
        ui.rows("airsnip")
    );
    assert_eq!(
        ui.visible_downloading(),
        vec!["1.1.1".to_string()],
        "回灌后屏上仍只有 1.1.1 在动"
    );
}
