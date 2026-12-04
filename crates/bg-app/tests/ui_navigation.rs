//! Native regression: routing, correlated replies, operation state, uninstall confirmation.
//! Runs on the process main thread because winit owns a native event loop.
//!
//! 状态归属随 U1 偿债更新:托管页读 `HostedState`,设置页读 `SettingsState`,
//! 路由读根 `page`。断言的是用户可见行为,不是内部字段位置。
use std::sync::{Arc, Mutex};

use bg_app::{pump, Core};
use bg_rpc::{Command, Event, HostedCommand, Reply, Router, ThemeMode};
use slint::{ComponentHandle, Model};
use ui_lib::{AppWindow, HostedState, Page, SettingsState, Theme, ThemeChoice};

#[derive(Clone)]
struct Request {
    id: u64,
    module: String,
    call: HostedCommand,
}

struct Ui {
    win: AppWindow,
    core: Core,
    models: pump::UiModels,
    commands: tokio::sync::mpsc::Receiver<Command>,
    subscriber: bg_rpc::Subscriber,
}

impl Ui {
    fn new(capacity: usize) -> Self {
        let tmp = std::env::temp_dir().join(format!("baigong-ui-{}", std::process::id()));
        let (router, commands) = Router::new(capacity);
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

    fn command(&self, name: &str, module: &str, arg: &str) {
        self.win
            .invoke_command(name.into(), module.into(), arg.into());
    }

    fn take(&mut self, call: HostedCommand) -> Request {
        let Command::Hosted {
            request_id,
            module,
            call: actual,
        } = self.commands.try_recv().unwrap()
        else {
            panic!("expected a hosted command")
        };
        assert_eq!(actual, call);
        Request {
            id: request_id,
            module,
            call: actual,
        }
    }

    fn take_platform(&mut self) -> Command {
        self.commands
            .try_recv()
            .expect("expected a platform command")
    }

    fn pump(&mut self) {
        pump::pump_once(
            &self.win.as_weak(),
            &self.core.router,
            &mut self.subscriber,
            &self.models,
        );
    }

    fn reply(&mut self, request: &Request, value: serde_json::Value) {
        self.core.router.emit(Event::HostedReply {
            request_id: request.id,
            module: request.module.clone(),
            call: request.call.clone(),
            reply: Reply(value),
        });
        self.pump();
    }

    fn platform_reply(&mut self, channel: &str, value: serde_json::Value) {
        self.core.router.emit(Event::Reply {
            channel: channel.into(),
            json: value.to_string(),
        });
        self.pump();
    }

    fn overview(&mut self, request: &Request, version: &str, status: &str) {
        self.reply(
            request,
            serde_json::json!({
                "status": status, "installed": [version],
                "releases": [{"version": version, "installed": true, "has_asset": true}]
            }),
        );
    }

    fn open_airsnip(&mut self) -> Request {
        self.command("open", "airsnip", "");
        let request = self.take(HostedCommand::Overview);
        self.overview(&request, "1.1.1", "stopped");
        request
    }

    fn assert_version(&self, version: &str) {
        // N2 后版本表住在各模块页仓;可见性经 HostedState 绑定断言
        let v = self.win.global::<HostedState>().get_versions();
        assert_eq!(v.row_count(), 1);
        assert_eq!(v.row_data(0).unwrap().version, version);
        assert_eq!(self.installed(), version);
    }

    // 托管页可见状态(HostedState global)
    fn busy(&self) -> bool {
        self.win.global::<HostedState>().get_busy()
    }
    fn status(&self) -> String {
        self.win.global::<HostedState>().get_status().to_string()
    }
    fn installed(&self) -> String {
        self.win.global::<HostedState>().get_installed().to_string()
    }
    fn message(&self) -> String {
        self.win
            .global::<HostedState>()
            .get_operation_message()
            .to_string()
    }
    fn failed(&self) -> bool {
        self.win.global::<HostedState>().get_operation_failed()
    }
    fn progress(&self) -> f32 {
        self.win.global::<HostedState>().get_progress()
    }

    // 设置页可见状态(SettingsState + Theme global)
    fn settings_busy(&self) -> bool {
        self.win.global::<SettingsState>().get_busy()
    }
    fn settings_message(&self) -> String {
        self.win.global::<SettingsState>().get_message().to_string()
    }
    fn settings_failed(&self) -> bool {
        self.win.global::<SettingsState>().get_message_failed()
    }
    fn theme_choice(&self) -> ThemeChoice {
        self.win.global::<SettingsState>().get_theme()
    }
    fn is_dark(&self) -> bool {
        self.win.global::<Theme>().get_is_dark()
    }

    fn page(&self) -> Page {
        self.win.get_page()
    }

    fn nav_update(&self, id: &str) -> bool {
        let navs = self.win.get_nav_items();
        (0..navs.row_count())
            .find(|&i| navs.row_data(i).is_some_and(|n| n.id == id))
            .and_then(|i| navs.row_data(i))
            .is_some_and(|n| n.has_update)
    }

    fn card_latest(&self, id: &str) -> String {
        let cards = self.win.get_cards();
        (0..cards.row_count())
            .find(|&i| cards.row_data(i).is_some_and(|c| c.id == id))
            .and_then(|i| cards.row_data(i))
            .map(|c| c.latest.to_string())
            .unwrap_or_default()
    }
}

fn main() {
    // ── 路由:三页互斥,设置页可回原模块 ──
    let mut ui = Ui::new(16);
    assert_eq!(ui.page(), Page::Home);
    let first = ui.open_airsnip();
    assert_eq!(ui.page(), Page::Hosted);
    assert_eq!(ui.win.get_selected_nav(), 0);

    ui.command("settings", "", "");
    assert_eq!(ui.page(), Page::Settings);
    assert_eq!(ui.win.get_selected_nav(), -1, "settings owns no module row");
    assert!(
        ui.commands.try_recv().is_err(),
        "routing is UI-side, not a backend command"
    );
    ui.command("close-settings", "", "");
    assert_eq!(
        ui.page(),
        Page::Hosted,
        "returning lands on the module we came from"
    );
    assert_eq!(ui.win.get_selected_nav(), 0);

    // ── N1(单向门修复):进模块后必须一步回工作台,且回再进不丢数据 ──
    ui.command("home", "", "");
    assert_eq!(
        ui.page(),
        Page::Home,
        "home must be reachable from a module page"
    );
    assert_eq!(
        ui.win.get_selected_nav(),
        -1,
        "no module row stays highlighted on home"
    );
    assert!(
        ui.commands.try_recv().is_err(),
        "home routing is UI-side, not a backend command"
    );
    ui.command("open", "airsnip", "");
    assert_eq!(ui.page(), Page::Hosted);
    assert_eq!(ui.win.get_selected_nav(), 0);
    assert!(
        ui.commands.try_recv().is_err(),
        "N2: re-entry must not refetch the overview"
    );
    ui.assert_version("1.1.1");

    // ── 主题:乐观应用 + 异步落盘 ──
    ui.command("theme", "", "dark");
    assert!(ui.is_dark(), "theme must apply before the save reply");
    assert_eq!(ui.theme_choice(), ThemeChoice::Dark);
    assert!(ui.settings_busy());
    assert!(matches!(
        ui.take_platform(),
        Command::SetTheme {
            mode: ThemeMode::Dark
        }
    ));
    ui.platform_reply(
        "theme",
        serde_json::json!({"theme": "dark", "is_dark": true}),
    );
    assert!(!ui.settings_busy());
    assert!(!ui.settings_failed());
    assert!(ui.settings_message().contains("已保存"));
    assert!(ui.is_dark(), "a successful save keeps the applied theme");

    ui.command("theme", "", "light");
    assert!(!ui.is_dark());
    assert!(matches!(
        ui.take_platform(),
        Command::SetTheme {
            mode: ThemeMode::Light
        }
    ));
    ui.platform_reply("theme", serde_json::json!({"error": "disk full"}));
    assert!(ui.settings_failed(), "a failed save must be visible");
    assert!(ui.settings_message().contains("disk full"));
    assert!(
        !ui.is_dark(),
        "hanxi semantics: save failure does not roll back the UI"
    );

    // 未知档位字符串按出厂回落,不给错话
    ui.command("theme", "", "neon");
    assert_eq!(ui.theme_choice(), ThemeChoice::System);
    assert!(matches!(
        ui.take_platform(),
        Command::SetTheme {
            mode: ThemeMode::System
        }
    ));

    // ── 搜索:结果回填面板并打开 ──
    ui.command("search", "", "snip");
    assert!(matches!(ui.take_platform(), Command::Search { .. }));
    ui.platform_reply(
        "search",
        serde_json::json!([
            {"id": "airsnip", "name": "AirSnip 截图", "kind": "Hosted", "desc": "desktop"}
        ]),
    );
    assert_eq!(ui.models.hits.row_count(), 1);
    assert_eq!(ui.models.hits.row_data(0).unwrap().desc, "desktop");
    assert!(ui.win.get_palette_open());

    // ── 打开数据目录:成功/失败都要上屏 ──
    ui.command("open-data-dir", "", "");
    assert!(matches!(ui.take_platform(), Command::OpenDataDir));
    assert!(ui.settings_busy());
    ui.platform_reply("data-dir", serde_json::json!({"opened": "C:/x"}));
    assert!(!ui.settings_busy());
    assert!(ui.settings_message().contains("C:/x"));
    ui.command("open-data-dir", "", "");
    ui.take_platform();
    ui.platform_reply("data-dir", serde_json::json!({"error": "no viewer"}));
    assert!(ui.settings_failed());
    assert!(ui.settings_message().contains("no viewer"));

    // ── 日志行复制:必须有反馈,且不发后端命令 ──
    ui.command("copy", "", "some line");
    assert!(
        !ui.message().is_empty(),
        "copy must report outcome, not stay silent"
    );
    assert!(
        ui.commands.try_recv().is_err(),
        "clipboard is UI-side, no backend command"
    );

    // ── 阶段 1 行为保持:动作回执不清表、冲突拦截、失败可重试 ──
    ui.command("start", "airsnip", "");
    let start = ui.take(HostedCommand::Start);
    assert!(ui.busy());
    ui.command("start", "airsnip", "");
    ui.command("refresh", "airsnip", "");
    assert!(
        ui.commands.try_recv().is_err(),
        "conflicting clicks must not enqueue commands"
    );
    ui.overview(&first, "obsolete", "absent");
    ui.assert_version("1.1.1");
    assert!(
        ui.busy(),
        "a stale overview must not unlock an active operation"
    );
    ui.reply(&start, serde_json::json!({"pid": 1234}));
    ui.assert_version("1.1.1");
    let refresh = ui.take(HostedCommand::Overview);
    assert!(refresh.id > start.id);
    ui.overview(&refresh, "1.1.1", "running");
    assert_eq!(ui.status(), "running");
    assert!(!ui.busy());
    assert!(ui.message().starts_with("启动成功"));

    ui.command("stop", "airsnip", "");
    let failed_stop = ui.take(HostedCommand::Stop);
    ui.reply(&failed_stop, serde_json::json!({"error": "cannot stop"}));
    ui.assert_version("1.1.1");
    assert!(!ui.busy());
    assert!(ui.failed());
    assert!(ui.message().contains("cannot stop"));
    ui.command("stop", "airsnip", "");
    let stop = ui.take(HostedCommand::Stop);
    ui.reply(&stop, serde_json::json!({"stopped": true}));
    let refresh = ui.take(HostedCommand::Overview);
    ui.overview(&refresh, "1.1.1", "stopped");
    assert_eq!(ui.status(), "stopped");
    assert!(!ui.failed());

    // ── 卸载确认:绑定模块与版本,取消零副作用,绝不落到 Quit ──
    ui.command("uninstall", "airsnip", "1.1.1");
    assert!(ui.win.get_confirm_open());
    assert!(ui.win.get_confirm_body().contains("1.1.1"));
    assert!(
        ui.commands.try_recv().is_err(),
        "opening confirmation must not uninstall"
    );
    ui.command("open", "frpc", "");
    assert_eq!(
        ui.win.get_current_module(),
        "airsnip",
        "modal blocks background navigation"
    );
    ui.command("confirm-cancel", "", "");
    assert!(!ui.win.get_confirm_open());
    assert!(
        ui.commands.try_recv().is_err(),
        "cancel must not emit uninstall or quit"
    );
    ui.command("confirm-ok", "", "");
    assert!(
        ui.commands.try_recv().is_err(),
        "a stale confirm cannot reuse a cancelled target"
    );
    ui.command("uninstall", "airsnip", "1.1.1");
    ui.command("confirm-ok", "frpc", "wrong-version");
    let uninstall = ui.take(HostedCommand::Uninstall {
        version: "1.1.1".into(),
    });
    assert_eq!(uninstall.module, "airsnip");
    ui.command("confirm-ok", "", "");
    assert!(
        ui.commands.try_recv().is_err(),
        "confirmation is consumed exactly once"
    );
    ui.reply(&uninstall, serde_json::json!({"error": "running instance"}));
    ui.assert_version("1.1.1");
    assert!(!ui.busy());

    // ── 安装进度与终结回执同批到达时,完成优先 ──
    ui.command("install", "airsnip", "1.1.0");
    let install = ui.take(HostedCommand::Install {
        version: Some("1.1.0".into()),
    });
    ui.core.router.emit_buffered(Event::Progress {
        request_id: install.id,
        task: "install".into(),
        module: "airsnip".into(),
        done: 50,
        total: 100,
        desc: "download".into(),
    });
    ui.reply(&install, serde_json::json!({"installed": "1.1.0"}));
    let refresh = ui.take(HostedCommand::Overview);
    assert_eq!(
        ui.progress(),
        0.0,
        "old progress must not attach to the refresh request"
    );
    ui.overview(&refresh, "1.1.1", "stopped");
    assert!(!ui.busy());

    // ── 切页期间后台完成:不污染当前页,回来仍能看到 ──
    ui.command("start", "airsnip", "");
    let start = ui.take(HostedCommand::Start);
    ui.command("open", "frpc", "");
    let frpc = ui.take(HostedCommand::Overview);
    ui.overview(&frpc, "0.61.0", "stopped");
    ui.reply(&start, serde_json::json!({"pid": 2345}));
    let background_refresh = ui.take(HostedCommand::Overview);
    ui.assert_version("0.61.0");
    assert!(!ui.busy());
    ui.command("open", "airsnip", "");
    assert!(ui.busy());
    assert!(
        ui.commands.try_recv().is_err(),
        "returning must not duplicate an in-flight refresh"
    );
    ui.overview(&background_refresh, "1.1.1", "running");
    ui.assert_version("1.1.1");
    assert!(!ui.busy());

    // ── N2:后台日志进页仓,不污染当前页,回来仍看得见 ──
    ui.command("open", "frpc", "");
    assert!(
        ui.commands.try_recv().is_err(),
        "N2: re-entry to frpc must not refetch"
    );
    let frpc_logs = ui.models.logs_of("frpc").row_count();
    let air_logs = ui.models.logs_of("airsnip").row_count();
    ui.core.router.emit(Event::LogLine {
        module: "airsnip".into(),
        level: 2,
        line: "background error".into(),
    });
    ui.pump();
    assert_eq!(
        ui.models.logs_of("frpc").row_count(),
        frpc_logs,
        "background module log must not leak into the frpc page"
    );
    assert_eq!(ui.models.logs_of("airsnip").row_count(), air_logs + 1);
    ui.command("open", "airsnip", "");
    let bound = ui.win.global::<HostedState>().get_log_lines();
    assert_eq!(
        bound.row_count(),
        air_logs + 1,
        "returning shows accumulated logs"
    );
    assert!(bound
        .row_data(bound.row_count() - 1)
        .unwrap()
        .line
        .contains("background error"));

    // ── 坏回执:保留版本表并报错 ──
    ui.command("refresh", "airsnip", "");
    let malformed = ui.take(HostedCommand::Overview);
    ui.reply(&malformed, serde_json::json!({"status": "stopped"}));
    ui.assert_version("1.1.1");
    assert!(ui.failed());
    assert!(!ui.busy());

    // ── 卸载成功:清安装态但保留版本行 ──
    ui.command("uninstall", "airsnip", "1.1.1");
    ui.command("confirm-ok", "", "");
    let uninstall = ui.take(HostedCommand::Uninstall {
        version: "1.1.1".into(),
    });
    ui.reply(&uninstall, serde_json::json!({"uninstalled": "1.1.1"}));
    ui.assert_version("1.1.1");
    let refresh = ui.take(HostedCommand::Overview);
    ui.reply(
        &refresh,
        serde_json::json!({
            "status": "absent", "installed": [],
            "releases": [{"version": "1.1.1", "installed": false, "has_asset": true}]
        }),
    );
    assert_eq!(ui.installed(), "");
    assert_eq!(ui.status(), "absent");
    assert!(ui.message().starts_with("卸载成功"));
    assert!(
        !ui.win
            .global::<HostedState>()
            .get_versions()
            .row_data(0)
            .unwrap()
            .installed
    );
    assert!(!ui.busy());

    // ── 更新雷达:红点随总览亮/灭,手动查更走真命令并有反馈 ──
    let mut radar = Ui::new(8);
    radar.open_airsnip();
    assert!(!radar.nav_update("airsnip"), "追平状态不该亮");
    radar.command("refresh", "airsnip", "");
    let with_update = radar.take(HostedCommand::Overview);
    radar.reply(
        &with_update,
        serde_json::json!({
            "status": "stopped", "installed": ["1.1.1"],
            "releases": [{"version": "1.1.1", "installed": true, "has_asset": true}],
            "update": {"from": "1.1.1", "to": "1.2.0", "pre": false}
        }),
    );
    assert!(radar.nav_update("airsnip"), "总览判定有新版必须亮红点");
    assert_eq!(radar.card_latest("airsnip"), "1.2.0");

    // 装上后重算:追平即灭灯(hanxi #149 红点永不灭的同类坑)
    radar.command("refresh", "airsnip", "");
    let after = radar.take(HostedCommand::Overview);
    radar.reply(
        &after,
        serde_json::json!({
            "status": "stopped", "installed": ["1.2.0"],
            "releases": [{"version": "1.2.0", "installed": true, "has_asset": true}],
            "update": null
        }),
    );
    assert!(!radar.nav_update("airsnip"), "追平后红点必须灭");
    assert_eq!(radar.card_latest("airsnip"), "");

    // 扫描事件直达也能点亮(启动回灌走同一条路)
    radar.core.router.emit(Event::UpdateFound {
        module: "frpc".into(),
        from: "0.60.0".into(),
        to: "0.61.0".into(),
        pre: false,
    });
    radar.pump();
    assert!(radar.nav_update("frpc"));

    // 手动查更:命令真投递 → 收口只报判定数;失败项保持原状态并显式说明
    radar.command("check-updates", "", "");
    assert!(matches!(radar.take_platform(), Command::CheckAllUpdates));
    assert!(radar.settings_message().contains("正在检查更新"));
    radar.platform_reply(
        "radar",
        serde_json::json!({"checked": 3, "hits": [{"module": "frpc"}], "errors": [], "skipped": 2}),
    );
    assert!(radar.settings_message().contains("3 个模块"));
    assert!(radar.settings_message().contains("1 个有可用更新"));
    assert!(!radar.settings_failed());

    radar.command("check-updates", "", "");
    radar.take_platform();
    // 先让 airsnip 亮着(上一轮判定),本轮它判定失败 → 必须保持原状;
    // frpc 本轮判定成功且无新版 → 必须灭灯(扫描结果才是红点的权威)
    radar.core.router.emit(Event::UpdateFound {
        module: "airsnip".into(),
        from: "1.1.1".into(),
        to: "1.3.0".into(),
        pre: false,
    });
    radar.pump();
    assert!(radar.nav_update("airsnip"));
    radar.platform_reply(
        "radar",
        serde_json::json!({
            "checked": 3, "hits": [],
            "errors": [{"module": "airsnip", "error": "远端不可达"}], "skipped": 2
        }),
    );
    assert!(radar.settings_failed(), "判定失败必须可见");
    assert!(radar.settings_message().contains("保持原状态"));
    assert!(radar.nav_update("airsnip"), "判定失败的模块不得被清账");
    assert!(
        !radar.nav_update("frpc"),
        "本轮判定成功且无新版的模块必须灭灯"
    );

    // ── 命令通道满/关闭:必须可见且可恢复 ──
    let mut full = Ui::new(1);
    full.win.set_current_module("airsnip".into());
    full.core
        .router
        .command_sender()
        .try_send(Command::Catalog)
        .unwrap();
    full.command("start", "airsnip", "");
    assert!(full.failed());
    assert!(!full.busy());
    assert!(matches!(
        full.commands.try_recv().unwrap(),
        Command::Catalog
    ));
    full.command("start", "airsnip", "");
    let retry = full.take(HostedCommand::Start);
    full.reply(&retry, serde_json::json!({"error": "not installed"}));
    full.commands.close();
    full.command("refresh", "airsnip", "");
    assert!(full.failed());
    assert!(!full.busy());

    println!(
        "ui_navigation: routing, theme persistence, search, clipboard feedback, \
         correlated actions, duplicate suppression, failures, confirmation, \
         home reachability and per-module state survival OK"
    );
}
