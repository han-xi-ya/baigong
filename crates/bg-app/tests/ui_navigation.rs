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
    /// 设置落盘根(= 泵读「不再问」名单的那个目录;测试要能直接写它)
    state_root: std::path::PathBuf,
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
            state_root: tmp.join("state"),
        }
    }

    fn command(&self, name: &str, module: &str, arg: &str) {
        self.command_ctx(name, module, arg, "");
    }

    /// 带**行上下文**的命令入口(ctx = 版本表某一行的版本号;无行上下文传 "")。
    fn command_ctx(&self, name: &str, module: &str, arg: &str, ctx: &str) {
        self.win
            .invoke_command(name.into(), module.into(), arg.into(), ctx.into());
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

    /// 工具条动作 id(= 作用面 module 的那批;分流判据见 pump 的 apply_overview)。
    fn toolbar_ids(&self) -> Vec<String> {
        let m = self.win.global::<HostedState>().get_actions();
        (0..m.row_count())
            .filter_map(|i| m.row_data(i))
            .map(|a| a.id.to_string())
            .collect()
    }
    /// 版本行内动作 id(= 作用面 version 且未被类型化命令面接管的那批)。
    fn row_action_ids(&self) -> Vec<String> {
        let m = self.win.global::<HostedState>().get_row_actions();
        (0..m.row_count())
            .filter_map(|i| m.row_data(i))
            .map(|a| a.id.to_string())
            .collect()
    }
    /// 快捷方式那一位的可见状态(状态键, 失败原因)。
    fn shortcut_view(&self) -> (String, String) {
        let h = self.win.global::<HostedState>();
        (
            h.get_shortcut_state().to_string(),
            h.get_shortcut_reason().to_string(),
        )
    }
    /// 字段带四组的能力位(= 该槽位那条动作的 id;空串 = 整组/整颗钮不实例化)。
    fn band_view(&self) -> (String, String, String, String) {
        let h = self.win.global::<HostedState>();
        (
            h.get_band_install().to_string(),
            h.get_band_data().to_string(),
            h.get_band_shortcut().to_string(),
            h.get_band_repo().to_string(),
        )
    }
    /// 仓库那一组的可见内容(完整地址, 显示前段, 显示尾段)。
    /// 断言的是"复制钮拿到的那个值",不是屏上省略后的截段。
    fn repo_view(&self) -> (String, String, String) {
        let h = self.win.global::<HostedState>();
        (
            h.get_repo_url().to_string(),
            h.get_repo_host().to_string(),
            h.get_repo_slug().to_string(),
        )
    }

    /// 模态确认的种类(0 = 没有弹层,1 = 卸载二段确认,2 = 强杀身份确认)。
    fn confirm_kind(&self) -> i32 {
        self.win.get_confirm_kind()
    }
    /// 「结束外部实例」那颗钮的能力位(空串 = 钮整件不实例化)。
    fn terminate_cap(&self) -> String {
        self.win.global::<HostedState>().get_terminate().to_string()
    }
    /// 身份确认框当前回显的内容(进程名, 完整路径, 启动时间, PID, 同名数, 子孙数)。
    fn kill_view(&self) -> (String, String, String, String, i32, usize) {
        let h = self.win.global::<HostedState>();
        (
            h.get_kill_name().to_string(),
            h.get_kill_image_path().to_string(),
            h.get_kill_started_at().to_string(),
            h.get_kill_pid().to_string(),
            h.get_kill_siblings(),
            h.get_kill_descendants().row_count(),
        )
    }
    /// 回执条(文案, 色档, 是否失败)。色档 -1 = 沿用红/绿两档映射。
    fn receipt(&self) -> (String, i32, bool) {
        let h = self.win.global::<HostedState>();
        (
            h.get_operation_message().to_string(),
            h.get_operation_tone(),
            h.get_operation_failed(),
        )
    }
    /// 取一条 `Command::Module`(强杀走方言通道),并核对方法名。
    fn take_module_cmd(&mut self, method: &str) -> serde_json::Value {
        let cmd = self.take_platform();
        match cmd {
            Command::Module {
                module,
                method: m,
                args,
            } => {
                assert_eq!(m, method, "动作 id 单源 = host_view::TERMINATE_ACTION");
                assert_eq!(module, "airsnip");
                args
            }
            other => panic!("期望 Command::Module,得 {other:?}"),
        }
    }
    /// 把一条 probe 回执灌进泵(通道 = `module:<id>`,装配根的 `channel_of` 定)。
    fn terminate_reply(&mut self, value: serde_json::Value) {
        self.platform_reply("module:airsnip", value);
    }

    /// N8 之后导航是**两层结构**(组 → 行):测试侧只留一个摊平口,
    /// 断言语义与旧的单表遍历**逐字等价**(判据不许随结构调整而改弱)。
    fn nav_rows(&self) -> Vec<ui_lib::NavItem> {
        let groups = self.win.get_nav_groups();
        (0..groups.row_count())
            .filter_map(|i| groups.row_data(i))
            .flat_map(|g| {
                g.items
                    .as_any()
                    .downcast_ref::<slint::VecModel<ui_lib::NavItem>>()
                    .map(|rows| rows.iter().collect::<Vec<_>>())
                    .unwrap_or_default()
            })
            .collect()
    }

    fn nav_update(&self, id: &str) -> bool {
        self.nav_rows()
            .into_iter()
            .find(|n| n.id == id)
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

    /// 实例那一组可见位(状态档, 色档, PID 文案, 运行时长文案)—— 轮询只该动这些。
    fn instance_view(&self) -> (String, i32, String, String) {
        let h = self.win.global::<HostedState>();
        (
            h.get_status().to_string(),
            h.get_status_tone(),
            h.get_pid_text().to_string(),
            h.get_uptime_text().to_string(),
        )
    }
    /// 存储那一组(安装目录体积文案, 数据目录体积文案):轮询必须一个字都不改。
    fn size_view(&self) -> (String, String) {
        let h = self.win.global::<HostedState>();
        (
            h.get_install_size_text().to_string(),
            h.get_data_size_text().to_string(),
        )
    }
    /// 导航行 / 首页卡片的状态徽标(目录侧与页仓必须同源)。
    fn badge_status(&self, id: &str) -> (String, String) {
        let cards = self.win.get_cards();
        let nav = self
            .nav_rows()
            .into_iter()
            .find(|n| n.id == id)
            .map(|n| n.status.to_string())
            .unwrap_or_default();
        let card = (0..cards.row_count())
            .find(|&i| cards.row_data(i).is_some_and(|c| c.id == id))
            .and_then(|i| cards.row_data(i))
            .map(|c| c.status.to_string())
            .unwrap_or_default();
        (nav, card)
    }

    /// 发一条常驻轮询的实例状态事件(等价 `pump::status_events` 产出物的形状)。
    fn instance_event(&mut self, module: &str, state: serde_json::Value) {
        self.core.router.emit(Event::Instance {
            module: module.into(),
            state,
        });
        self.pump();
    }
}

/// **缺陷 2 的绘制闸**(2026-12-04 机主实测「我启动后,直接在外部退出截图功能,百工还是运行」):
/// 常驻轮询广播的 `Event::Instance` 落屏时必须满足五件事 ——
/// ① 一个事件之内页仓徽标、PID、时长、目录侧(导航行/卡片)全部改口,不等手动刷新;
/// ② **一条新命令都不许投**:重拉总览 = 版本树 + 远端 + 体积 walk,5s 一遍就是白烧
///    (判据见 `pump::observe_round` 与 `pump::status_events` 的 hanxi 对照注);
/// ③ 存储那一组原封不动:这是"轮询不触发磁盘扫描"在界面上的可见证据(缓存里的旧数
///    必须还在原位;真要扫就必然被覆写或被失效清掉);
/// ④ 强杀那颗钮能只凭状态事件长回来/收回去(靠页仓记下的**声明位** `terminate_slot`,
///    不必为此重拉总览);
/// ⑤ 用户正在看的身份框数据一个字都不碰(框里的身份是弹层私有位)。
fn instance_status_poll_scenarios() {
    use bg_app::host_view;
    use bg_win32::terminate::{Presence, TargetInfo};

    let cap = host_view::capabilities(
        bg_modules::airsnip::spec(),
        &std::path::PathBuf::from("D:\\d"),
    );
    let overview = |status: &str, pid: serde_json::Value| {
        serde_json::json!({
            "status": status, "installed": ["1.1.1"], "releases": [],
            "actions": cap["actions"], "pid": pid,
            "install_size_text": "1.2 GB", "data_size_text": "3 MB",
            "install_files": 812, "uptime_secs": 120,
        })
    };
    let mut ui = Ui::new(8);
    ui.command("open", "airsnip", "");
    let opened = ui.take(HostedCommand::Overview);
    ui.reply(&opened, overview("running", serde_json::json!(4242)));
    assert_eq!(ui.status(), "running", "前置:总览说在跑");
    assert_eq!(
        ui.size_view(),
        ("1.2 GB".into(), "3 MB".into()),
        "前置:体积已上屏"
    );
    assert_eq!(
        ui.badge_status("airsnip"),
        ("running".into(), "running".into()),
        "目录侧与页仓同源"
    );

    // ① 机主在 airsnip 自己的界面里退出截图 → 下一拍轮询读到 stopped
    ui.instance_event(
        "airsnip",
        serde_json::json!({ "status": "stopped", "pid": null }),
    );
    assert_eq!(
        ui.status(),
        "stopped",
        "外部退出必须在一个轮询周期内改口,不许等机主手动刷新"
    );
    let (status, tone, pid_text, uptime) = ui.instance_view();
    assert_eq!((status.as_str(), tone), ("stopped", 0), "stopped = 中性档");
    assert_eq!(
        (pid_text.as_str(), uptime.as_str()),
        ("", ""),
        "实例没了就没有 PID 与运行时长可说,陈账必须清"
    );
    assert_eq!(
        ui.badge_status("airsnip"),
        ("stopped".into(), "stopped".into()),
        "导航行与卡片跟着页仓一起改口"
    );
    // ② 没有重拉:状态事件之后不许有任何命令
    assert!(
        ui.commands.try_recv().is_err(),
        "状态事件不得顺手重拉总览(那是每 5s 一趟版本树+远端+体积 walk)"
    );
    // ③ 存储那一组原封不动
    assert_eq!(
        ui.size_view(),
        ("1.2 GB".into(), "3 MB".into()),
        "轮询不扫磁盘:已上屏的体积文案必须留在原处"
    );
    // 等值事件不再改屏(与 `status_events` 的广播去重同为"只在真变了才动")
    ui.instance_event(
        "airsnip",
        serde_json::json!({ "status": "stopped", "pid": null }),
    );
    assert_eq!(ui.status(), "stopped");
    assert!(
        ui.commands.try_recv().is_err(),
        "等值事件连一次重拉都不该引发"
    );

    // ④ 机主自己又开了一个实例 → external + pid:那颗强杀钮只凭状态事件就该长回来
    ui.instance_event(
        "airsnip",
        serde_json::json!({ "status": "external", "pid": 4321 }),
    );
    assert_eq!(ui.status(), "external");
    assert_eq!(
        ui.instance_view().2,
        "PID 4321",
        "轮询带的 pid 要直接上屏(不重拉总览)"
    );
    assert_eq!(
        ui.terminate_cap(),
        host_view::TERMINATE_ACTION,
        "强杀钮靠页仓记下的声明位复原,不必重拉总览"
    );

    // ⑤ 框开着的时候外部实例被退出:徽标照改,身份一个字都不动
    ui.command("terminate", "airsnip", &ui.terminate_cap());
    let args = ui.take_module_cmd(host_view::TERMINATE_ACTION);
    assert_eq!(args["stage"], "probe", "点钮只发探测");
    let info = TargetInfo {
        pid: 4321,
        name: "airsnip_it.exe".into(),
        image_path: Some("d:\\bg\\versions\\airsnip\\1.1.1\\airsnip_it.exe".into()),
        started_at: Some(
            std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1700000000),
        ),
        parent_pid: Some(9999),
        siblings_with_same_name: vec![4400],
        descendants: Vec::new(),
        presence: Presence::Alive,
        top_windows: 1,
        denied: None,
        identity_notes: Vec::new(),
    };
    let mut probe = host_view::terminate_probe(&info);
    probe["ok"] = serde_json::json!(true);
    ui.terminate_reply(probe);
    assert_eq!(ui.confirm_kind(), 2, "身份框已开");
    let before = ui.kill_view();
    ui.instance_event(
        "airsnip",
        serde_json::json!({ "status": "absent", "pid": null }),
    );
    assert_eq!(
        ui.kill_view(),
        before,
        "轮询不许冲掉用户正在看的确认框数据(确认时由身份令牌复核,不靠屏)"
    );
    assert_eq!(ui.confirm_kind(), 2, "框不因状态翻转而收");
    assert_eq!(ui.status(), "absent", "但徽标要说实话");
    assert_eq!(ui.terminate_cap(), "", "目标不在场 → 那颗钮收掉");
    assert!(
        ui.commands.try_recv().is_err(),
        "整段场景一条命令都不该多投"
    );
}

fn main() {
    // ── 路由:三页互斥,设置页可回原模块 ──
    let mut ui = Ui::new(16);
    assert_eq!(ui.page(), Page::Home);
    let first = ui.open_airsnip();
    assert_eq!(ui.page(), Page::Hosted);
    assert_eq!(ui.win.get_selected_module().as_str(), "airsnip");

    ui.command("settings", "", "");
    assert_eq!(ui.page(), Page::Settings);
    assert_eq!(
        ui.win.get_selected_module().as_str(),
        "",
        "settings owns no module row"
    );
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
    assert_eq!(ui.win.get_selected_module().as_str(), "airsnip");

    // ── N1(单向门修复):进模块后必须一步回工作台,且回再进不丢数据 ──
    ui.command("home", "", "");
    assert_eq!(
        ui.page(),
        Page::Home,
        "home must be reachable from a module page"
    );
    assert_eq!(
        ui.win.get_selected_module().as_str(),
        "",
        "no module row stays highlighted on home"
    );
    assert!(
        ui.commands.try_recv().is_err(),
        "home routing is UI-side, not a backend command"
    );
    ui.command("open", "airsnip", "");
    assert_eq!(ui.page(), Page::Hosted);
    assert_eq!(ui.win.get_selected_module().as_str(), "airsnip");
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
    assert_eq!(ui.confirm_kind(), 1, "卸载二段确认在场");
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
    assert_eq!(ui.confirm_kind(), 0);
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

    // ── 行级动作必须把版本送到底(requirement 1)+ 全局动作不带 version(requirement 2)
    // + 任何 module: 回执都要上屏且不被动作后的重拉冲掉(requirement 4)──
    // 缺陷现场(机主实测):动作链路只带 id → 引擎拿不到参数就回落到"当前使用版本",
    // 于是在 v1.0.0 行点「设为使用版本」却把 1.1.1 又设一遍,回执还说真话;而
    // create_shortcut 这类"字段条原位钮"在未声明该动作的模块上被 pump 静默丢弃,
    // 屏幕最终停在上一条绿色「刷新成功」。以下逐条钉住。
    let mut acts = Ui::new(16);
    acts.command("open", "airsnip", "");
    let opened = acts.take(HostedCommand::Overview);
    acts.reply(
        &opened,
        serde_json::json!({
            "status": "stopped",
            "installed": ["1.1.1", "1.0.0"],
            "releases": [
                {"version": "1.1.1", "installed": true, "has_asset": true},
                {"version": "1.0.0", "installed": true, "has_asset": true}
            ],
            // 逐字照 capabilities 的新下发形状:**每条都带 slot**(判据单源
            // `host_view::action_slot`),且**只有能力位为 Wired 的动作才会出现在这里**
            // —— import_local/未撤下的假入口根本不在这个列表(见下面 ④ 的断言)。
            "actions": [
                {"id": "set_active", "label": "设为使用版本", "scope": "version",
                 "slot": "row", "phrase": "已执行(后端同步回执)"},
                {"id": "uninstall", "label": "卸载当前版本", "scope": "version",
                 "slot": "row", "phrase": "已执行(后端同步回执)"},
                {"id": "shot", "label": "截图", "scope": "module",
                 "slot": "toolbar", "phrase": "已投递(等待目标窗出现确认)"},
                {"id": "open_dir", "label": "打开安装目录", "scope": "module",
                 "slot": "band_install", "phrase": "已投递(无法确认送达)"},
                {"id": "open_repo", "label": "打开上游仓库", "scope": "module",
                 "slot": "band_repo", "phrase": "已投递(无法确认送达)"},
                {"id": "create_shortcut", "label": "创建桌面快捷方式", "scope": "module",
                 "slot": "band_shortcut", "phrase": "已执行(后端同步回执)"}
            ],
            // 仓库地址 + 显示分段(装配根从同一个 repo_url 切出来)
            "repo_url": "https://github.com/bd-dxg/airsnip",
            "repo_host": "https://github.com/",
            "repo_slug": "bd-dxg/airsnip"
        }),
    );
    assert_eq!(acts.message(), "刷新成功");
    // 摆位分流(2026-12-04):工具条只拿 slot=toolbar 的;行内只拿 slot=row 且未被
    // 类型化命令面接管的(uninstall 虽有 Version 作用面,行内原生钮带二段确认,故出局);
    // 字段带那三条**不进任何列表**,改成记 id 的能力位 —— UI 一个动作 id 都不认。
    assert_eq!(
        acts.toolbar_ids(),
        vec!["shot".to_string()],
        "只有 toolbar 槽的动作上工具条"
    );
    assert_eq!(
        acts.row_action_ids(),
        vec!["set_active".to_string()],
        "row 槽进行内;uninstall 已被类型化入口接管,不重复出钮"
    );
    assert_eq!(
        acts.band_view(),
        (
            "open_dir".to_string(),
            String::new(),
            "create_shortcut".to_string(),
            "open_repo".to_string()
        ),
        "字段带四组的能力位 = 该槽位那条动作的 id(空串 = 整组不渲染)"
    );
    // ④ 能力位的 UI 面:未接线/已撤下的动作连"槽位"都没有 —— 这条载荷里没发 import_local,
    //    所以三个列表与四个槽位都寻不到它(后端不下发 = 界面不可能渲染)
    {
        let all = [acts.toolbar_ids(), acts.row_action_ids()].concat();
        assert!(
            !all.iter().any(|i| i == "import_local") && acts.band_view().2 != "import_local",
            "未接线的动作不许以任何形态出现在页仓:{all:?} {:?}",
            acts.band_view()
        );
        acts.command_ctx("action", "airsnip", "import_local", "1.0.0");
        assert!(acts.failed());
        assert!(
            acts.message().contains("未声明动作"),
            "绕过界面直接投import_local 必须被拒,实得 {:?}",
            acts.message()
        );
        assert!(
            acts.commands.try_recv().is_err(),
            "未声明/未接线的动作不许投命令"
        );
    }
    // 仓库那一组:复制钮读的是**完整 repo_url**(不是屏上那截);分段只用于显示
    assert_eq!(
        acts.repo_view(),
        (
            "https://github.com/bd-dxg/airsnip".to_string(),
            "https://github.com/".to_string(),
            "bd-dxg/airsnip".to_string()
        ),
        "泵必须原样带下完整地址,显示段另走两键"
    );

    // 行级动作:被点那一行的版本号必须原样进 args(旧链路在这里丢掉版本)
    acts.command_ctx("action", "airsnip", "set_active", "1.0.0");
    match acts.take_platform() {
        Command::Module {
            module,
            method,
            args,
        } => {
            assert_eq!(module, "airsnip");
            assert_eq!(method, "set_active");
            assert_eq!(
                args["version"], "1.0.0",
                "行级动作的 version 必须来自被点的行,不许由泵补"
            );
        }
        other => panic!("期望 Command::Module,得 {other:?}"),
    }
    // 点击当帧就要有可见反馈(不许停在上一条"刷新成功"上)
    assert!(
        acts.message().contains("已执行"),
        "投递当帧必须落判据话术,实得 {:?}",
        acts.message()
    );
    // 引擎拒绝(缺版本/设定失败)必须换成红色那条
    acts.platform_reply(
        "module:airsnip",
        serde_json::json!({"error": "set_active 必须指名版本（已装：1.1.1、1.0.0）"}),
    );
    assert!(acts.failed(), "拒绝必须上屏成失败档");
    assert!(
        acts.message().contains("必须指名版本"),
        "拒语要原样上屏,实得 {:?}",
        acts.message()
    );

    // 全局动作:不带 version 键(空串也不算"没带",但更不许编一个当前版本)
    acts.command_ctx("action", "airsnip", "create_shortcut", "");
    match acts.take_platform() {
        Command::Module { method, args, .. } => {
            assert_eq!(method, "create_shortcut");
            assert!(
                args.get("version").is_none(),
                "全局动作不许被塞 version(哪怕是空串):{args}"
            );
        }
        other => panic!("期望 Command::Module,得 {other:?}"),
    }
    // requirement 5:建快捷方式失败 → 原因既要上回执条,也要把「快捷」那一位翻成
    // failed 档(引擎随错误下发 shortcut_state/shortcut_reason,泵按键在场并入页仓)。
    acts.platform_reply(
        "module:airsnip",
        serde_json::json!({
            "error": "写快捷方式失败：IPersistFile::Save code=0x80070005",
            "shortcut_state": "failed",
            "shortcut_reason": "写快捷方式失败：IPersistFile::Save code=0x80070005"
        }),
    );
    assert!(acts.failed(), "创建失败必须是失败档");
    assert!(
        acts.message().contains("IPersistFile::Save"),
        "回执条要带上 Win32 原因,实得 {:?}",
        acts.message()
    );
    assert_eq!(acts.shortcut_view().0, "failed");
    assert!(
        !acts.shortcut_view().1.is_empty(),
        "failed 档必须带得上屏的原因"
    );
    // 成功的改磁盘动作:回执落屏 → 泵重拉总览刷新事实,但**回执条保留动作那句**
    acts.command_ctx("action", "airsnip", "create_shortcut", "");
    acts.take_platform();
    acts.platform_reply(
        "module:airsnip",
        serde_json::json!({"ok": true, "message": "已创建桌面快捷方式「AirSnip 轻截」"}),
    );
    assert_eq!(acts.message(), "已创建桌面快捷方式「AirSnip 轻截」");
    let refresh = acts.take(HostedCommand::Overview);
    acts.reply(
        &refresh,
        serde_json::json!({"status": "stopped", "installed": ["1.1.1"], "releases": []}),
    );
    assert_eq!(
        acts.message(),
        "已创建桌面快捷方式「AirSnip 轻截」",
        "动作后的状态重拉不许把回执改写成「刷新成功」"
    );
    assert!(!acts.busy(), "重拉完成后忙态必须清");

    // 未声明的动作:拒绝必须可见(旧代码在这里静默 return,就是"点了没反应"的那条),
    // 而且不许有任何命令被投出去。用一条 spec 与载荷都没有的动词(`open_repo` 现在已经在
    // 下发面上了,不再是"未声明"的例子)。
    acts.command_ctx("action", "airsnip", "purge_cache", "");
    assert!(acts.failed());
    assert!(
        acts.message().contains("未声明动作"),
        "要指名是\"这个模块没声明该动作\",实得 {:?}",
        acts.message()
    );
    assert!(
        acts.commands.try_recv().is_err(),
        "未声明动作不许投命令(否则就是在偷偷跑一个 spec 没答应的动词)"
    );

    // ── 能力位闸门 + 仓库组(2026-12-04 两条需求):后端不下发 = 界面不可能渲染 ──
    capability_gate_scenarios();

    // ── 外部实例强杀:钮的出场条件 → 身份框 → 两档确认 → 三色回执 → 「不再问」──
    terminate_scenarios();

    // ── D23 铺面后的下发闸:新三家声明的 terminate 钮真的长到界面上(见函数头注)──
    terminate_button_reaches_all_declaring_modules();

    // ── 缺陷 2 的绘制闸:常驻实例状态轮询的事件只改实例位、不重拉、不冲框 ──
    instance_status_poll_scenarios();

    // ── N8 尾巴:组头六枚矢量图柄收编闸(单源对账 + 不空白链,见函数头注)──
    group_glyph_scenarios();

    // ── C15 只读预检的界面链（按钮 → 命令 → 回执一行话）──
    migration_preflight_scenarios();

    // ── N9 尾：运行期图标刷新只改该改的两格 ──
    runtime_icon_paint_scenarios();

    // ── D69 行内动作钮 + 刷新参数键名(2026-12-07 主会话)──
    native_row_action_scenarios();

    // ── D67 续:不可逆动作的确认闸(2026-12-07 主会话)──
    native_row_action_confirm_scenarios();

    println!(
        "ui_navigation: routing, theme persistence, search, clipboard feedback, \
         correlated actions, duplicate suppression, failures, confirmation, \
         home reachability, per-module state survival, instance-status polling \
         and group-header glyph pool OK"
    );
}

/// 把**装配根真下发的载荷**(不是手抄的动作表)灌进泵,钉三件事:
/// ① 未接线/已撤下的动作 id 一个都进不了页仓(工具条、版本行、字段带槽位三处都查);
/// ② 字段带四个槽位的能力位与 `BAND_SLOTS` 表一致(槽位名字面量漂了,这一条就红);
/// ③ 没有仓库地址的模块(Source::Site/None)那一组无内容可显:repo_url 与两个显示段
///    全空 → UI 的 `has-repo` 判据为假,整组条件实例化缺席(不许空框/「—」)。
fn capability_gate_scenarios() {
    use bg_artifact::spec::Source;

    let mut ui = Ui::new(8);
    ui.command("open", "airsnip", "");
    let opened = ui.take(HostedCommand::Overview);
    // 真 spec 的能力区(与 hosted_overview 用的是同一个函数,零手抄)
    let cap = bg_app::host_view::capabilities(
        bg_modules::airsnip::spec(),
        &std::path::PathBuf::from("D:\\d"),
    );
    ui.reply(
        &opened,
        serde_json::json!({
            "status": "stopped", "installed": ["1.1.1"], "releases": [],
            "config_dir": cap["config_dir"],
            "repo_url": cap["repo_url"],
            "repo_host": cap["repo_host"],
            "repo_slug": cap["repo_slug"],
            "actions": cap["actions"],
        }),
    );
    // ① 假入口一处都不许有;真入口一处都不许少
    let all = [ui.toolbar_ids(), ui.row_action_ids()].concat();
    let band = ui.band_view();
    // `create_shortcut` 仍在"撤下声明"名单里:spec 不声明 ⇒ 任何形态都不许进页仓。
    // (2026-12-06 批 B 前这里还圈着 `import_local`,它已换到对面,见下面那条反向断言。)
    {
        let doomed = "create_shortcut";
        assert!(
            !all.iter().any(|i| i == doomed)
                && !band.0.eq_ignore_ascii_case(doomed)
                && band.1 != doomed
                && band.2 != doomed
                && band.3 != doomed,
            "{doomed} 不该以任何形态进页仓:{all:?} {band:?}"
        );
    }
    // `import_local` **2026-12-06 批 B 起换边站**:能力位进场(装配根 importctl 已落地)、
    // 下发面有这一行 ⇒ 页仓必须寻得到它。这里反过来钉,是因为本文件的历史教训就是
    // "数据层有、渲染层没有"(那颗孤零零的「唤窗」):接线只接一半比不接更坏。
    assert!(
        all.iter().any(|i| i == "import_local"),
        "已接线并下发的 import_local 必须进页仓(下发面有、渲染面没有 = 半截接线):{all:?} {band:?}"
    );
    // ② 槽位与真 spec 对得上:字段带三条各归其位,工具条只剩命令钮,行内只剩 set_active
    // **2026-12-04 机主撤下「贴图」钮**(`bg-modules/src/airsnip/spec.rs` 的 actions 里
    // pin 已删,台账 `commands.table` 的 40002 原样保留)→ 下发面天然只剩 shot/settings。
    // 这里按声明面读数断言,不写死"应该有几颗":撤钮不该要求测试同步改数字。
    assert_eq!(
        ui.toolbar_ids(),
        cap["actions"]
            .as_array()
            .expect("actions 是数组")
            .iter()
            .filter(|a| a["slot"].as_str() == Some("toolbar"))
            .filter_map(|a| a["id"].as_str())
            .map(str::to_string)
            .collect::<Vec<String>>(),
        "工具条 = slot toolbar 的那批"
    );
    // 2026-12-06 批 B:`import_local` 能力位进场且作用面 = Module ⇒ 它进工具条。
    // 这里按**排序后**比集合:成员名单要钉死,下发顺序不钉(顺序由 spec 声明面决定,
    // 上面那条派生断言已经管住一致性,再钉一遍就是把两个事实写进同一处)。
    {
        let mut tb = ui.toolbar_ids();
        tb.sort();
        assert_eq!(
            tb,
            vec![
                "import_local".to_string(),
                "settings".to_string(),
                "shot".to_string()
            ],
            "工具条当前就是这三颗(撤 pin 后 + 批 B 接线后的实况)"
        );
    }
    assert_eq!(
        ui.row_action_ids(),
        vec!["set_active".to_string()],
        "版本行 = slot row 且未被类型化入口接管的(uninstall 已在版本行原生钮里)"
    );
    assert_eq!(
        band,
        (
            "open_dir".to_string(),
            "open_config_dir".to_string(),
            // airsnip 已撤下 create_shortcut → 这一位空串 → 「快捷」整组不渲染
            String::new(),
            "open_repo".to_string()
        ),
        "字段带四组的能力位"
    );
    // ③ 有地址时:复制源 = 完整 URL,显示段另走两键
    assert_eq!(
        ui.repo_view(),
        (
            "https://github.com/bd-dxg/airsnip".to_string(),
            "https://github.com/".to_string(),
            "bd-dxg/airsnip".to_string()
        ),
        "仓库组的三个键"
    );

    // 无仓库地址的模块(Source::Site / None):整组无内容可显
    for source in [
        Source::Site {
            feed_url: "https://www.snipaste.com/download.html".into(),
            manifest_url: None,
        },
        Source::None,
    ] {
        let spec = bg_artifact::spec::Spec {
            source,
            // 两条都得清:repo_url_of 先看 spec.repo_url,再看 Github 源(判据 ①/②)
            repo_url: String::new(),
            ..bg_modules::airsnip::spec().clone()
        };
        let cap = bg_app::host_view::capabilities(&spec, &std::path::PathBuf::from("D:\\d"));
        assert!(
            cap["repo_url"].is_null() && cap["repo_host"].is_null() && cap["repo_slug"].is_null(),
            "没有地址就不该发任何一维:{}",
            cap["repo_url"]
        );
        let mut ui2 = Ui::new(8);
        ui2.command("open", "airsnip", "");
        let opened = ui2.take(HostedCommand::Overview);
        ui2.reply(
            &opened,
            serde_json::json!({
                "status": "stopped", "installed": [], "releases": [],
                "repo_url": cap["repo_url"], "repo_host": cap["repo_host"],
                "repo_slug": cap["repo_slug"], "actions": cap["actions"],
            }),
        );
        let (url, host, slug) = ui2.repo_view();
        assert!(
            url.is_empty() && host.is_empty() && slug.is_empty(),
            "repo_url 为空的模块,仓库组的三个键必须全空(UI 据此整组不渲染):{url:?} {host:?} {slug:?}"
        );
    }
}

/// 外部实例强杀的界面回路(任务书 §2 全表 + §4-3 的三条 UI 判据)。
/// **全程合成载荷**:确认框的数据来自 `host_view::terminate_probe(&合成 TargetInfo)`,
/// 泵与装配根之间只走事件总线 —— 这一条不结束任何进程(副作用红线,档案 #32)。
fn terminate_scenarios() {
    use bg_app::host_view;
    use bg_win32::terminate::{DenyReason, Presence, TargetInfo};

    let cap = bg_app::host_view::capabilities(
        bg_modules::airsnip::spec(),
        &std::path::PathBuf::from("D:\\d"),
    );
    let fake = |deny: Option<DenyReason>| TargetInfo {
        pid: 4321,
        name: "airsnip_it.exe".into(),
        image_path: Some("d:\\bg\\versions\\airsnip\\1.1.1\\airsnip_it.exe".into()),
        started_at: Some(
            std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1700000000),
        ),
        parent_pid: Some(9999),
        siblings_with_same_name: vec![4400],
        descendants: Vec::new(),
        presence: Presence::Alive,
        top_windows: 1,
        denied: deny,
        identity_notes: Vec::new(),
    };
    let payload = |info: &TargetInfo| {
        let mut v = host_view::terminate_probe(info);
        v["ok"] = serde_json::json!(true);
        v
    };

    // ── ① 出场条件:动作已声明(slot=terminate),但状态/ pid 缺一不可 ──
    let mut ui = Ui::new(8);
    ui.command("open", "airsnip", "");
    let opened = ui.take(HostedCommand::Overview);
    ui.reply(
        &opened,
        serde_json::json!({"status":"stopped","installed":["1.1.1"],"releases":[],"actions":cap["actions"],"pid":null}),
    );
    assert_eq!(ui.terminate_cap(), "", "非 external 场不许出这颗钮");
    // 同一份 actions,换成 external + pid → 能力位就是那条动作的 id
    ui.command("refresh", "airsnip", "");
    let again = ui.take(HostedCommand::Overview);
    ui.reply(
        &again,
        serde_json::json!({"status":"external","installed":["1.1.1"],"releases":[],"actions":cap["actions"],"pid":4321}),
    );
    assert_eq!(
        ui.terminate_cap(),
        host_view::TERMINATE_ACTION,
        "外部实例在场才出钮"
    );

    // ── ② 点钮只发 probe:确认框之前一刻都不该动手 ──
    ui.command("terminate", "airsnip", &ui.terminate_cap());
    let args = ui.take_module_cmd(host_view::TERMINATE_ACTION);
    assert_eq!(args["stage"], "probe");
    assert!(args.get("pid").is_none(), "泵不发 pid:目标由装配根现算");

    // ── ③ 命中拒杀名单:不弹框,红字带拒因原文 ──
    ui.terminate_reply(payload(&fake(Some(DenyReason::CriticalSystem {
        name: "lsass.exe".into(),
        why: "安全子系统进程",
    }))));
    assert_eq!(
        ui.confirm_kind(),
        0,
        "名单命中不给确认框(任务书 §2 最后一行)"
    );
    let (msg, tone, failed) = ui.receipt();
    assert!(
        failed && tone == 1 && msg.contains("安全子系统进程"),
        "{msg}"
    );
    assert!(
        ui.commands.try_recv().is_err(),
        "拒杀那一趟不许有任何后续命令"
    );

    // ── ④ 默认档:身份框回显四件套,两个主按钮各走一档 ──
    ui.command("terminate", "airsnip", &ui.terminate_cap());
    ui.take_module_cmd(host_view::TERMINATE_ACTION);
    ui.terminate_reply(payload(&fake(None)));
    assert_eq!(ui.confirm_kind(), 2, "默认必问");
    let (name, path, started, pid, siblings, desc) = ui.kill_view();
    assert_eq!((name.as_str(), pid.as_str()), ("airsnip_it.exe", "4321"));
    assert!(
        path.contains("airsnip_it.exe") && started.contains("UTC"),
        "{path} {started}"
    );
    assert_eq!((siblings, desc), (1, 0), "另有 1 个同名实例");
    // 「立即强杀」是第二颗显式钮;勾了「不再问」要随命令送出去
    ui.win.global::<HostedState>().set_kill_remember(true);
    ui.command("kill-immediate", "", "");
    assert_eq!(ui.confirm_kind(), 0, "确认即收框");
    let args = ui.take_module_cmd(host_view::TERMINATE_ACTION);
    assert_eq!(
        (
            args["stage"].as_str(),
            args["mode"].as_str(),
            args["remember"].as_bool()
        ),
        (Some("confirm"), Some("immediate"), Some(true))
    );
    assert!(
        !ui.win.global::<HostedState>().get_kill_remember(),
        "勾位随框清回默认"
    );
    let (name2, _, _, _, _, _) = ui.kill_view();
    assert!(name2.is_empty(), "收框清身份字段,屏上不留陈旧身份");

    // ── ⑤ 回执三色 + 「改过事实就重拉总览」(survivors 非空 = 不许是绿色) ──
    ui.terminate_reply(serde_json::json!({
        "ok": true, "stage": "terminate", "tone": 1,
        "message": "pid 4321（airsnip_it.exe）仍在场：pid 9001（ping.exe）— 句柄仍存活",
    }));
    let (msg, tone, failed) = ui.receipt();
    assert!(tone == 1 && failed && msg.contains("仍在场"), "{msg}");
    assert!(
        matches!(ui.take(HostedCommand::Overview), r if r.module == "airsnip"),
        "结束后必须重拉总览,否则界面还挂着那个 pid"
    );

    // ── ⑥ 「不再问」:写过的模块直接执行,不弹框(存读往返 = settings 那条单测) ──
    bg_app::settings::set_terminate_no_ask(&ui.state_root, Some("airsnip"), true).unwrap();
    ui.command("terminate", "airsnip", &ui.terminate_cap());
    ui.take_module_cmd(host_view::TERMINATE_ACTION);
    ui.terminate_reply(payload(&fake(None)));
    assert_eq!(ui.confirm_kind(), 0, "已勾过的模块不再弹框");
    let args = ui.take_module_cmd(host_view::TERMINATE_ACTION);
    assert_eq!(
        (args["stage"].as_str(), args["mode"].as_str()),
        (Some("confirm"), Some("graceful")),
        "直接执行走默认档(先礼后兵),不是绕过宽限"
    );
    // 设置页那一组读得到名单(显示名来自目录条目),清空后整组缺席
    ui.command("settings", "", "");
    assert_eq!(
        ui.win.global::<SettingsState>().get_terminate_no_ask(),
        "AirSnip 截图"
    );
    ui.command("terminate-reset", "", "");
    assert_eq!(ui.win.global::<SettingsState>().get_terminate_no_ask(), "");
    assert!(
        !bg_app::settings::terminate_no_ask(&ui.state_root, "airsnip"),
        "「恢复询问」要真的落盘"
    );
    // 取消 = 令牌作废(装配根那一侧 remove):泵必须发这一条
    let mut ui2 = Ui::new(8);
    ui2.command("open", "airsnip", "");
    let o2 = ui2.take(HostedCommand::Overview);
    ui2.reply(
        &o2,
        serde_json::json!({"status":"external","installed":[],"releases":[],"actions":cap["actions"],"pid":4321}),
    );
    ui2.command("terminate", "airsnip", &ui2.terminate_cap());
    ui2.take_module_cmd(host_view::TERMINATE_ACTION);
    ui2.terminate_reply(payload(&fake(None)));
    assert_eq!(ui2.confirm_kind(), 2);
    ui2.command("kill-cancel", "", "");
    assert_eq!(ui2.confirm_kind(), 0);
    let args = ui2.take_module_cmd(host_view::TERMINATE_ACTION);
    assert_eq!(args["stage"], "cancel", "取消必须销毁身份令牌");
}

/// **声明 → 下发 → 出钮的端到端闸**(机主 2026-12-04 追加第 2 条;D23 铺到
/// openidea/frpc/flclash 之后补的半边)。
///
/// 为什么必须有这一条:`bg-modules/tests/terminate_action.rs` 只能钉到**输入闸** ——
/// 摆位单源 `host_view::action_slot`、下发单源 `host_view::capabilities`、出钮条件单源
/// `pump::apply_overview` 三件都在 bg-app,而依赖方向闸门(`xtask gate` 的边表)不许
/// bg-modules 反向引 bg-app。于是那轮交付证明的是"声明面正确",没有证明
/// **"用户真能看到这颗钮"** —— 后者只有 bg-app 侧测得到。这条就是那把闸。
///
/// 模块集合取**注册表目录**(不写模块名名单,档案 #27),逐个字跑完整后半截:
/// 真 spec → `capabilities` 下发 → 载荷灌进泵 → `HostedState.terminate`。正反两面都钉:
/// - 声明了 `host_view::TERMINATE_ACTION` 的模块:槽位行在场(**没被 `served`/`scope` 滤掉**)、
///   `external` ∧ pid 在场 ⇒ 能力位非空(钮实例化)、`stopped` 场 ⇒ 能力位必须为空、
///   这颗钮**不进** toolbar/row 任何一份列表(摆位单源)、八档话术随下发面齐档、
///   external 档三条披露(只结束选中的那一个 / 子孙只报告 / 以回执为准)在场;
/// - 未声明的模块:同样灌 external+pid ⇒ 能力位仍为空(没声明就长不出钮,反方向的漏)。
///
/// 有窗/无窗的话术真伪**按 `Spec` 数据判**,不在测试里认模块名:判据是
/// `bg-win32::terminate::settle` 只对 `wpid == pid` 的窗投优雅信号,投出 0 个窗即落
/// `TerminateStage::ForcedNoWindow`(未消耗宽限)⇒ 无窗模块不许承诺"先请它自行退出",
/// 有窗模块反过来不许写"没有窗口可投/当场强杀"(那句在它们身上是假话)。
/// 这条判据形状与 `bg-modules/tests/terminate_action.rs::has_window_channel` 同源;
/// 两处各写一份是**依赖方向**逼的(共享它就得让 bg-modules 引 bg-app),不是第二套规矩。
fn terminate_button_reaches_all_declaring_modules() {
    use bg_app::host_view;
    let has_window_channel = |s: &bg_artifact::spec::Spec| -> bool {
        s.has_main_window
            || s.process.window_class.is_some()
            || s.process.window_title_like.is_some()
    };
    let registry = bg_modules::Registry::from_inventory();
    let (mut declaring, mut silent) = (0usize, 0usize);
    for entry in registry.catalog() {
        let Some(spec) = registry.get(entry.id).and_then(|m| m.spec()) else {
            continue; // 无 spec 的在册条目没有动作面,谈不上这颗钮
        };
        let cap = bg_app::host_view::capabilities(spec, &std::path::PathBuf::from("D:\\d"));
        let rows = cap["actions"].as_array().cloned().unwrap_or_default();
        let row = rows
            .iter()
            .find(|a| a["slot"] == host_view::SLOT_TERMINATE)
            .cloned();
        let mut ui = Ui::new(8);
        ui.command("open", spec.id, "");
        let opened = ui.take(HostedCommand::Overview);
        let feed = |ui: &mut Ui, req: &Request, status: &str, pid: serde_json::Value| {
            ui.reply(
                req,
                serde_json::json!({
                    "status": status, "installed": [], "releases": [],
                    "actions": rows, "pid": pid,
                }),
            );
        };
        let Some(row) = row else {
            // ① 没声明 ⇒ 下发面上不许有这一槽,泵也不许给出钮 id
            assert!(
                !spec
                    .actions
                    .iter()
                    .any(|a| a.id == host_view::TERMINATE_ACTION),
                "{} 声明了 terminate 却没下发:能力位与路由表分叉(served 被改成 Unwired?)",
                spec.id
            );
            feed(&mut ui, &opened, "external", serde_json::json!(4321));
            assert_eq!(
                ui.terminate_cap(),
                "",
                "{} 没声明这颗钮,界面不许长出它",
                spec.id
            );
            silent += 1;
            // `continue` 而不是 `return`:let-else 块里的 return 会**终止整个测试函数**,
            // 后面还没走的模块与末尾的覆盖面断言就静默没跑(那正是这条闸要防的形态)。
            continue;
        };
        declaring += 1;
        // ② 在场且没被过滤:id 对得上、作用面按模块(宾语是"场上那个实例",与版本无关)
        assert_eq!(row["id"], host_view::TERMINATE_ACTION, "{}", spec.id);
        assert_eq!(
            row["scope"], "module",
            "{} 的 terminate 若标成 Version 就会被摆进行内而丢掉出钮条件:{row}",
            spec.id
        );
        assert!(
            bg_app::host_view::serviceable(spec, host_view::TERMINATE_ACTION),
            "{} 的 terminate 必须 served=Wired(装配根有 terminate_flow 这条 handler)",
            spec.id
        );

        // ③ 出钮条件的两半:非 external 场必须空,external+pid 才非空
        feed(&mut ui, &opened, "stopped", serde_json::Value::Null);
        assert_eq!(
            ui.terminate_cap(),
            "",
            "{}:非 external 场不许出这颗钮(否则就成了没目标也能点的假钮)",
            spec.id
        );
        ui.command("refresh", spec.id, "");
        let again = ui.take(HostedCommand::Overview);
        feed(&mut ui, &again, "external", serde_json::json!(4321));
        assert_eq!(
            ui.terminate_cap(),
            host_view::TERMINATE_ACTION,
            "{}:外部实例在场却没长出钮 —— 声明面到界面这一截断了",
            spec.id
        );
        // ④ 摆位单源:它只走那一颗专用钮,不进通用列表(两处都出 = 两套入口)
        assert!(
            !ui.toolbar_ids()
                .iter()
                .any(|x| x == host_view::TERMINATE_ACTION),
            "{}:terminate 混进了工具条列表:{:?}",
            spec.id,
            ui.toolbar_ids()
        );
        assert!(
            !ui.row_action_ids()
                .iter()
                .any(|x| x == host_view::TERMINATE_ACTION),
            "{}:terminate 混进了版本行列表:{:?}",
            spec.id,
            ui.row_action_ids()
        );

        // ⑤ 话术随下发面齐档(缺档会回落到「已执行(后端同步回执)」= 什么都没做却像做了)
        let text_for = |state: &str| -> String {
            row["title_for"]
                .as_array()
                .unwrap_or_else(|| panic!("{} 的 terminate 没下发 title_for:{row}", spec.id))
                .iter()
                .find(|p| p[0].as_str() == Some(state))
                .and_then(|p| p[1].as_str())
                .unwrap_or_else(|| panic!("{} 的 terminate 缺「{state}」档话术:{row}", spec.id))
                .to_string()
        };
        let ext = text_for("external");
        for must in [
            "本次只结束你选中的那一个",
            "同名实例不止一个时确认框会列出其余 pid",
            "子孙只报告、不结束",
            "永久拒杀名单",
            "不给强行继续",
            "先弹确认框",
            "完整路径",
            "以回执为准",
        ] {
            assert!(
                ext.contains(must),
                "{} 的 external 档缺披露「{must}」(同一功能不许三种说法):{ext}",
                spec.id
            );
        }
        for state in [
            "running",
            "starting",
            "quitting",
            "stopped",
            "absent",
            "unconfirmed",
            "failed",
        ] {
            let t = text_for(state);
            assert!(
                !t.contains("先弹确认框"),
                "{} 的 {state} 档许诺了一条只有在场才成立的确认流程:{t}",
                spec.id
            );
            assert!(
                ["这颗钮只针对", "按「刷新」", "没有可结束的目标"]
                    .iter()
                    .any(|m| t.contains(m)),
                "{} 的 {state} 档既没说清宾语也没指向刷新:{t}",
                spec.id
            );
        }
        // ⑥ 有窗/无窗两面的真伪(判据 = spec 数据)
        if has_window_channel(spec) {
            assert!(
                ext.contains("默认先请它自行退出") && ext.contains("宽限耗尽才强杀"),
                "{} 有可投的窗却没把「先礼后兵」的顺序说清:{ext}",
                spec.id
            );
            assert!(
                !ext.contains("没有窗口可投") && !ext.contains("当场强杀"),
                "{} 有窗却说没有优雅通道,是把可退的说成必杀的:{ext}",
                spec.id
            );
        } else {
            assert!(
                !ext.contains("默认先请它自行退出"),
                "{} 是无窗模块,承诺了做不到的优雅退出:{ext}",
                spec.id
            );
            assert!(
                ext.contains("没有窗口可投") && ext.contains("当场强杀"),
                "{} 无窗模块必须把「默认档实为强杀、不消耗宽限」说出口:{ext}",
                spec.id
            );
        }
    }
    // 在册的二十二个托管模块里,二十个有托管进程形态
    // (airsnip/bcu/bili23/ccswitch/crossdesk/flclash/frpc/guoheview/heukms/mangodisk/markeron/
    //  openidea/papertodo/piik/piclite/quicklook/recordly/rufus/termora/windterm)
    // 都该走到"声明了"这一支;
    // 两家包渠道形态(nanazip/translucenttb)零托管进程、无外部实例分档,
    // 落在 silent 那一支 —— 数量变了说明模块表动了,这条闸的覆盖面要跟着人核对,不许静默缩水
    // (2026-12-06 批 B/C:rufus 5→6、bcu 6→7、ccswitch 7→8、mangodisk 8→9、termora/windterm 9→11、
    //  quicklook 11→12、piik 12→13、translucenttb 13→14、papertodo 14→15、
    //  piclite/crossdesk 15→17、recordly 17→18、guoheview 18→19、markeron 19→20、bili23 20→21、
    //  heukms 21→22)
    // **2026-12-07 主会话补注**:上面那段名单曾经落后于计数(写着"十九/十七"、名单缺 piclite/crossdesk)，
    // 而这条闸只核总数不核名单 ⇒ 名单漂了没人红。现值由本闸当场读出：**declaring=20、silent=2**
    // （把断言临时改成 999 让它把两个数打印出来，读完即还原；不是照抄旧注释）。
    assert_eq!(
        declaring + silent,
        22,
        "在册托管模块数变了(现判出 {declaring} 个有钮 + {silent} 个无钮):按边表核对新模块的分档"
    );
    assert!(
        declaring >= 3,
        "新三家的 terminate 声明有一个没进下发面(现 {declaring})"
    );

    // ── N8 自动展开(2026-12-05 补):open 一个模块 → 它所在组展开、其余组一律不动;
    // 无选中(首页/设置页)不自动展开任何组。判据在装配根 `group_key_of_module`,
    // 这里验的是"屏上开合档 + 落盘档"两件一起对得上(只看内存会漏掉重启回灌那条腿)。──
    {
        let fresh = Ui::new(16);
        let _ = std::fs::remove_file(fresh.state_root.join("app.json"));
        let ui = Ui::new(16);
        let open_flags = |u: &Ui| -> Vec<(String, bool)> {
            let g = u.win.get_nav_groups();
            (0..g.row_count())
                .filter_map(|i| g.row_data(i))
                .map(|x| (x.key.to_string(), x.open))
                .collect()
        };
        let before = open_flags(&ui);
        assert!(
            before.iter().all(|(_, o)| !*o),
            "无记忆时该全折叠(出厂态),实得 {before:?}"
        );
        ui.command("open", "airsnip", "");
        let after = open_flags(&ui);
        assert_eq!(
            after.iter().find(|(k, _)| k == "desktop").map(|(_, o)| *o),
            Some(true),
            "airsnip 所在的「桌面增强」必须自动展开: {after:?}"
        );
        assert!(
            after
                .iter()
                .filter(|(k, _)| k != "desktop")
                .all(|(_, o)| !*o),
            "其余组不许被一起展开: {after:?}"
        );
        let s = bg_app::settings::load(&ui.state_root);
        assert_eq!(
            s.nav_open_groups,
            vec!["desktop".to_string()],
            "自动展开必须落盘(否则重启后高亮又藏回折叠组里)"
        );
        ui.command("home", "", "");
        assert_eq!(open_flags(&ui), after, "回首页不该改折叠档");
        ui.command("settings", "", "");
        assert_eq!(open_flags(&ui), after, "进设置页不该改折叠档");
    }
}

/// **N8 尾巴收编闸(组头六枚矢量图柄)**:
/// ① 单源对账:`registry::GROUP_META` 每个在册组的图柄名都必须在 UI 的
///    GroupGlyphs path 表里有**非空且互不相同**的 path —— 钉住的失败模式是
///    registry 改了名/加了组而 UI 表没跟上(屏上悄悄退回满排通用盒,正是本轮
///    要修的现状),以及六枚图标其实共用一枚 path 冒充「语义相符」;
/// ② 不空白链:未入池名(box / 空串 / 漏网的轨值)解析为空 path,消费方
///    (navrail.slint RailRow)据此回落 Glyphs 通用档 —— 落空即空白,红;
/// ③ 下发面:装配根给每个组头下发的 icon 永不为空(现值仍是解析层收口后的
///    generic box,ICON_ATLAS 补名后换成真名,这条断言两种阶段都成立)。
/// 组名/组题清单一个字都不在测试侧抄:名单读 registry,形状读 UI 表。
fn group_glyph_scenarios() {
    use ui_lib::GroupGlyphs;

    let ui = Ui::new(8);
    let gg = ui.win.global::<GroupGlyphs>();
    let mut seen: Vec<slint::SharedString> = Vec::new();
    for meta in bg_modules::registry::GROUP_META {
        let p = gg.invoke_commands(meta.icon.into());
        assert!(
            !p.is_empty(),
            "组 {} 的在册图柄名 {:?} 没进 GroupGlyphs path 表(组头渲染成空气)",
            meta.key,
            meta.icon
        );
        assert!(
            gg.invoke_has(meta.icon.into()),
            "has() 与 commands() 两臂漂了:{:?}",
            meta.icon
        );
        assert!(
            !seen.contains(&p),
            "组 {} 与前面某组共用同一枚 path —— 六枚必须语义各表",
            meta.key
        );
        seen.push(p);
    }
    assert_eq!(seen.len(), 6, "在册组数变了要连表一起过目");
    // ② 未入池一律空串(RailRow 据此回落 Glyphs;box 若蹭池 = 全栏被劫持)
    for doomed in ["box", "", "app:frpc", "i:globe", "globe "] {
        assert!(
            gg.invoke_commands(doomed.into()).is_empty(),
            "未在册名 {doomed:?} 在 GroupGlyphs 里蹭到了 path(回落链被劫)"
        );
        assert!(!gg.invoke_has(doomed.into()), "has() 对 {doomed:?} 撒谎");
    }
    // ③ 下发面的组头 icon 永不为空串(现 box / 收编后真名,两阶段同判据);
    // 六个栏位固定在场(host_view::build_nav_groups 判据),「其它」只在有
    // hidden/未知分类条目时追加 —— 数字不写死,在册模块面变了也不误伤。
    let groups = ui.win.get_nav_groups();
    assert!(
        groups.row_count() >= bg_modules::registry::GROUP_META.len(),
        "六个组栏位必须固定在场(现 {} 行)",
        groups.row_count()
    );
    for i in 0..groups.row_count() {
        let g = groups.row_data(i).expect("行必在");
        assert!(!g.icon.is_empty(), "组 {} 的 icon 空 = 缺图空白格", g.key);
    }
    // ④ 查找规则**只有一份**(2026-12-06 收口)。侧栏 RailRow 与首页 module-card 都调
    //   `IconLookup.commands(name)`;它内部分两级:池内名走 GroupGlyphs,其余走 Glyphs。
    //   为什么要单独钉:分派规则一旦在两处各写一遍,就会在"某个解析值新升进池子"那一刻
    //   分叉 —— 实测踩过:openidea 的 nav_icon 从 box 升到 code 之后,组头是尖括号、
    //   首页卡片还是通用盒(证据 target/navB-groups.png)。下面三条把规则本身钉死。
    let lk = ui.win.global::<ui_lib::IconLookup>();
    let gl = ui.win.global::<ui_lib::Glyphs>();
    for meta in bg_modules::registry::GROUP_META {
        assert_eq!(
            lk.invoke_commands(meta.icon.into()),
            gg.invoke_commands(meta.icon.into()),
            "池内名 {:?} 经 IconLookup 与直接查池结果不同 = 两级分派被改动过",
            meta.icon
        );
        assert!(
            !lk.invoke_commands(meta.icon.into()).is_empty(),
            "IconLookup 对在册名 {:?} 给出空 path(渲染即空气)",
            meta.icon
        );
    }
    // 非池名必须原样落到通用矢量档,且 box 回落永不为空
    assert_eq!(
        lk.invoke_commands("refresh".into()),
        gl.invoke_commands(gl.invoke_by_name("refresh".into())),
        "非池名没走 Glyphs 档"
    );
    assert_eq!(
        lk.invoke_commands("whoever".into()),
        gl.invoke_commands(ui_lib::BtnGlyph::Box),
        "陌生名必须落 generic box,不许空白"
    );
}

/// C15 只读预检的**界面链**：设置页那颗「只读预检」必须把命令投出去，回执必须把
/// 装配根算好的一行话落到设置页（空串时那一行整段不渲染，与 terminate-no-ask 同口径）。
///
/// 这里**不跑真预检**（那要探环境/注册表/目录，是非确定性的）：装配根侧的只读性、
/// 不扫盘、不谎报由 `crates/bg-kernel/tests/preflight.rs` 13 条钉住；本条只管投递与上屏。
fn migration_preflight_scenarios() {
    let mut ui = Ui::new(16);
    ui.command("open", "airsnip", "");
    let overview = ui.take(HostedCommand::Overview);
    ui.overview(&overview, "1.1.1", "stopped");
    ui.command("settings", "", "");

    // 出厂态：没跑过 = 空串（屏上那一行不出场）
    assert_eq!(
        ui.win.global::<SettingsState>().get_preflight_headline(),
        "",
        "没跑过预检时不许有残留话术"
    );

    // ① 点按钮 → 必须投出 MigrationPreflight（不是别的命令，也不多投）
    ui.command("migration-preflight", "", "");
    match ui.take_platform() {
        Command::MigrationPreflight => {}
        other => panic!("「只读预检」必须投 Command::MigrationPreflight，实测 {other:?}"),
    }
    assert!(
        ui.settings_busy(),
        "投递后设置页必须进忙态（不许点了没反应）"
    );
    assert!(ui.commands.try_recv().is_err(), "一次点击只许发一条命令");

    // ② 成功回执：一行话落 preflight-headline，回执条说清"全量清单在哪"
    ui.platform_reply(
        "migration-preflight",
        serde_json::json!({
            "headline": "发现 1 个源根 · 注意 2 条 · 预检 带注意放行",
            "lines": ["发现:探了 3 个约定位置,存在有效候选 1 个", "预检·磁盘余量:未知"],
            "saved": "C:\\bgtest\\state\\migration-preflight.json",
        }),
    );
    assert_eq!(
        ui.win.global::<SettingsState>().get_preflight_headline(),
        "发现 1 个源根 · 注意 2 条 · 预检 带注意放行",
        "一行话必须原样上屏（装配根算好的句子不许在 UI 侧再拼）"
    );
    let msg = ui.settings_message();
    assert!(
        msg.contains("只读预检完成") && msg.contains("migration-preflight.json"),
        "回执条要带「去哪儿看全的」，实测：{msg}"
    );
    assert!(!ui.settings_busy(), "回执后必须解除忙态");

    // ③ 失败回执：红字如实报，headline 清空（不许留上一次的结果冒充跑过）
    ui.platform_reply(
        "migration-preflight",
        serde_json::json!({ "error": "报告落盘失败: io 权限不足" }),
    );
    assert_eq!(
        ui.win.global::<SettingsState>().get_preflight_headline(),
        "",
        "失败后不许留着上次的成功话术"
    );
    let msg = ui.settings_message();
    assert!(
        msg.contains("只读预检没跑成") && msg.contains("权限不足"),
        "失败必须点名原因，实测：{msg}"
    );
    assert!(
        ui.commands.try_recv().is_err(),
        "预检链全程一条命令都不该多投"
    );
}

/// N9 尾 `rt:` 刷新面的判据：**只改图标那两格，别的一律不许动**。
///
/// 为什么单独钉这条：运行期像素档的优先级最高（有它就不画入库轨、不画矢量），
/// 而它写的是同一行模型 —— 手滑把状态/红点/说明一起覆盖，屏上就是"图标对了、
/// 状态假了"这种最难发现的错账（档案 #2 同族）。这里逐字段对撞前后值。
fn runtime_icon_paint_scenarios() {
    use slint::{Model, ModelRc, SharedPixelBuffer};

    let mut ui = Ui::new(16);
    ui.command("open", "airsnip", "");
    let overview = ui.take(HostedCommand::Overview);
    ui.overview(&overview, "1.1.1", "stopped");

    /// 侧栏里找到某模块那一行（组内行模型是嵌套的，逐组找）
    fn row_of(win: &AppWindow, module: &str) -> Option<ui_lib::NavItem> {
        let groups = win.get_nav_groups();
        for gi in 0..groups.row_count() {
            let Some(g) = groups.row_data(gi) else {
                continue;
            };
            let items: ModelRc<ui_lib::NavItem> = g.items;
            for i in 0..items.row_count() {
                let it = items.row_data(i)?;
                if it.id == module {
                    return Some(it);
                }
            }
        }
        None
    }

    let before = row_of(&ui.win, "airsnip").expect("开过页后侧栏必须有 airsnip 行");
    assert!(!before.has_runtime_icon, "出厂态不该有运行期像素");
    assert_eq!(
        before.icon,
        bg_app::host_view::nav_icon("airsnip"),
        "矢量/入库轨名不许被刷新改动"
    );

    // 造一份 2×2 的像素（不走真 PE：本条判据只管"刷新面写哪几格"，
    // 真提取由 bg-win32 的 iconfile 那 21 条与 runtimeicons 的 6 条钉）
    // 按字节面填（`slint::Rgba8Pixel` 是 `rgb::RGBA8<u8>` 的类型别名，值命名空间里
    // 没有构造函数，bg-app 也不为此新增 `rgb` 依赖 —— 同一口径见 runtimeicons.rs）
    let mut buf = SharedPixelBuffer::<slint::Rgba8Pixel>::new(2, 2);
    for c in buf.make_mut_bytes().as_chunks_mut::<4>().0 {
        c[0] = 10;
        c[1] = 20;
        c[2] = 30;
        c[3] = 255;
    }
    let img = slint::Image::from_rgba8(buf.clone());

    // ① 上像素：只有两格变，状态/红点/说明/图标名一字未动
    bg_app::host_view::nav_paint_runtime(&ui.win, "airsnip", Some(img.clone()));
    let after = row_of(&ui.win, "airsnip").unwrap();
    assert!(after.has_runtime_icon, "刷进像素必须让该行改走运行期档");
    assert_eq!(
        after.runtime_icon, img,
        "像素必须原样落到那一格（不重采样、不缩放）"
    );
    for (k, a, b) in [
        ("status", after.status.clone(), before.status.clone()),
        ("icon", after.icon.clone(), before.icon.clone()),
        (
            "description",
            after.description.clone(),
            before.description.clone(),
        ),
    ] {
        assert_eq!(a, b, "刷新图标不许动 {k} 格");
    }
    assert_eq!(after.has_update, before.has_update, "刷新图标不许动红点");

    // ② 撤像素（卸载/提取失败那一档）：回到矢量档，且**不空白**
    bg_app::host_view::nav_paint_runtime(&ui.win, "airsnip", None);
    let back = row_of(&ui.win, "airsnip").unwrap();
    assert!(!back.has_runtime_icon, "撤掉像素必须回落矢量档");
    assert_eq!(
        back.icon, before.icon,
        "回落时图标名必须还在（缺图空白是 D31 红线）"
    );

    // ③ 陌生 id：什么都不改（宁可什么都不发生，也不许拿"没找到"当"改成功"）
    let other = row_of(&ui.win, "frpc").expect("frpc 行必须在");
    bg_app::host_view::nav_paint_runtime(&ui.win, "ghost-module", Some(img.clone()));
    assert_eq!(
        row_of(&ui.win, "frpc").unwrap().has_runtime_icon,
        other.has_runtime_icon,
        "给不存在的模块刷像素不许波及别的行"
    );
}
/// D69(2026-12-07 主会话)三条:
/// ① 行内动作钮的三段原文 → `Command::Module{method, args:{key:value}}`,module 取当前页;
/// ② 三段里 method/argKey 任一为空 ⇒ **不投递**(宁可不发,也不发一颗不知道发什么的号);
/// ③ 刷新钮回填的**参数键名取装配根的形状位**:lan 是 `target`、portkill 是 `port`。
///    这一条是抓现行错误抓出来的 —— 泵原来在两个分支都把键名硬编成 `port`(那是
///    portkill 的形状),lan 的输入区按查询/刷新就发成缺参,屏上表现是"点了没反应"。
fn native_row_action_scenarios() {
    let mut ui = Ui::new(8);
    ui.win.set_current_module("wsl".into());
    ui.win
        .invoke_native_row_action("wsl.start".into(), "name".into(), "Debian".into());
    match ui
        .commands
        .try_recv()
        .expect("行内动作必须投递一条 Module 命令")
    {
        Command::Module {
            module,
            method,
            args,
        } => {
            assert_eq!(module, "wsl", "module 必须取当前页");
            assert_eq!(method, "wsl.start");
            assert_eq!(args["name"], "Debian", "参数三段原样折成 args 的一个键值对");
        }
        other => panic!("期望 Command::Module,得 {other:?}"),
    }

    // ② 畸形三段不投递(空方法名 / 空参数键)
    for (m, k) in [("", "name"), ("wsl.stop", "")] {
        ui.win
            .invoke_native_row_action(m.into(), k.into(), "Debian".into());
        assert!(
            ui.commands.try_recv().is_err(),
            "缺 method/argKey 的动作不该产生投递:{m:?} {k:?}"
        );
    }

    // ③ lan:输入区送出 + 刷新沿用,两条都必须回填 `target`(装配根形状位),
    //    并且**不再**多出 `port`。走的是真路(查询钮 → 刷新钮),不伸手进泵的私有页仓。
    ui.command("native-query", "lan", "192.168.1.0/24");
    match ui.commands.try_recv().expect("lan 的查询必须投递一条命令") {
        Command::Module {
            module,
            method,
            args,
        } => {
            assert_eq!((module.as_str(), method.as_str()), ("lan", "lan.scan"));
            assert_eq!(args["target"], "192.168.1.0/24", "查询钮送的那份输入");
            assert!(
                args.get("port").is_none(),
                "旧代码在这里硬编 `port`(portkill 的形状),这条钉住它不许回来:{args:?}"
            );
        }
        other => panic!("期望 Command::Module,得 {other:?}"),
    }
    ui.command("native-refresh", "lan", "");
    match ui.commands.try_recv().expect("lan 的刷新必须投递一条查询") {
        Command::Module {
            module,
            method,
            args,
        } => {
            assert_eq!((module.as_str(), method.as_str()), ("lan", "lan.scan"));
            assert_eq!(
                args["target"], "192.168.1.0/24",
                "参数键名必须取装配根的形状位,不许按别家的形状硬编"
            );
            assert!(
                args.get("port").is_none(),
                "旧代码在这里硬编 `port`(portkill 的形状),这条钉住它不许回来:{args:?}"
            );
        }
        other => panic!("期望 Command::Module,得 {other:?}"),
    }

    // ③' portkill 零差:它的形状位本来就是 `port`(先走一遍真输入,再按刷新)
    ui.command("native-query", "portkill", "443");
    let _ = ui.commands.try_recv().expect("portkill 的查询必须投递");
    ui.command("native-refresh", "portkill", "");
    match ui.commands.try_recv().expect("portkill 的刷新必须投递") {
        Command::Module { method, args, .. } => {
            assert_eq!(method, "port.query");
            assert_eq!(args["port"], "443");
        }
        other => panic!("期望 Command::Module,得 {other:?}"),
    }
}

/// D67 续(2026-12-07 主会话):**方言层说"这颗要确认",泵就必须先拦一道**。
/// 四条钉死:
/// ① `confirm: true` 的动作**不投递**,只开确认框(kind=3 + 正文来自 `confirmBody`);
/// ② 点「取消」⇒ 待确认位清空,之后**没有任何命令**发出去(取消就是什么都没做);
/// ③ 点「确认」⇒ 走的还是同一个投递函数,命令形状与非确认路**逐字相同**;
/// ④ 方言层只写 `confirm: true` 却没给 `confirmBody` ⇒ **拒到底**:不开假框、不投递,
///    告警条把缺件说清(tone=2)。这一条防的是"框开出来一句人话都没有"。
/// 走的是真投递路(回执经 `module:wsl` 通道进泵、缓存进页仓、再投影),不伸手进私有字段。
fn native_row_action_confirm_scenarios() {
    let mut ui = Ui::new(8);
    // 先真开一次页:回执要落进"这一页的缓存",前提是页仓知道 wsl 是自建轨
    // (`native.is_native` 由 `open_native` 按注册表 kind 置位 —— 不开庭就直接发回执,
    //  泵走的是通用分支,不会缓存成结果表)
    ui.command("open", "wsl", "");
    ui.win.set_current_module("wsl".into());
    while ui.commands.try_recv().is_ok() {}
    ui.platform_reply(
        "module:wsl",
        serde_json::json!({
            "verdict": "installed",
            "runningFromList": true,
            "says": "枚举成功",
            "rows": [{
                "name": "Debian",
                "stateText": "Running",
                "version": "2",
                "running": true,
                "default": true,
                "actions": [
                    {"label": "启动", "method": "wsl.start", "argKey": "name", "argValue": "Debian"},
                    {"label": "停止", "method": "wsl.stop", "argKey": "name", "argValue": "Debian",
                     "confirm": true, "confirmBody": "将终止 Debian:未保存的工作会丢。"}
                ]
            }]
        }),
    );

    // ① 确认闸:不发,只开框
    ui.win
        .invoke_native_row_action("wsl.stop".into(), "name".into(), "Debian".into());
    assert!(
        ui.commands.try_recv().is_err(),
        "confirm=true 的动作竟然直接投递了 —— 不可逆动作必须先过确认框"
    );
    assert_eq!(ui.win.get_confirm_kind(), 3, "确认框没开(kind 应为 3)");
    assert!(
        ui.win
            .get_confirm_body()
            .as_str()
            .contains("未保存的工作会丢"),
        "框正文没带方言层给的那句:{}",
        ui.win.get_confirm_body()
    );

    // ② 取消 = 什么都没发,而且待确认位必须清空
    ui.command("confirm-cancel", "", "");
    assert_eq!(ui.win.get_confirm_kind(), 0, "取消后框没收");
    assert!(
        ui.commands.try_recv().is_err(),
        "取消后不该有任何命令;更不许留着一个待确认请求等下次误点"
    );

    // ③ 重新点钮 → 确认 → 命令形状与非确认路逐字相同
    ui.win
        .invoke_native_row_action("wsl.stop".into(), "name".into(), "Debian".into());
    assert_eq!(ui.win.get_confirm_kind(), 3, "重开框失败");
    ui.command("confirm-ok", "", "");
    assert_eq!(ui.win.get_confirm_kind(), 0, "确认后框必须收");
    match ui.commands.try_recv().expect("确认后应投递一条命令") {
        Command::Module {
            module,
            method,
            args,
        } => {
            assert_eq!((module.as_str(), method.as_str()), ("wsl", "wsl.stop"));
            assert_eq!(args["name"], "Debian");
        }
        other => panic!("期望 Command::Module,得 {other:?}"),
    }

    // 可逆那颗不拦:直接投递,不开框
    ui.win
        .invoke_native_row_action("wsl.start".into(), "name".into(), "Debian".into());
    assert_eq!(ui.win.get_confirm_kind(), 0, "启动这颗不该开确认框");
    match ui.commands.try_recv().expect("启动必须直接投递") {
        Command::Module { method, .. } => assert_eq!(method, "wsl.start"),
        other => panic!("期望 Command::Module,得 {other:?}"),
    }

    // ④ confirm=true 却没有正文 ⇒ 拒到底(不开空框、不投递),并在告警条说清
    ui.platform_reply(
        "module:wsl",
        serde_json::json!({
            "verdict": "installed",
            "runningFromList": true,
            "says": "枚举成功",
            "rows": [{
                "name": "Ubuntu",
                "stateText": "Stopped",
                "version": "1",
                "running": false,
                "default": false,
                "actions": [
                    {"label": "停止", "method": "wsl.stop", "argKey": "name", "argValue": "Ubuntu",
                     "confirm": true}
                ]
            }]
        }),
    );
    ui.win
        .invoke_native_row_action("wsl.stop".into(), "name".into(), "Ubuntu".into());
    assert!(
        ui.commands.try_recv().is_err(),
        "缺 confirmBody 竟然还是投递了(等于没确认就干不可逆的事)"
    );
    assert_eq!(
        ui.win.get_confirm_kind(),
        0,
        "缺正文不许开一个一句人话都没有的假框"
    );
}
