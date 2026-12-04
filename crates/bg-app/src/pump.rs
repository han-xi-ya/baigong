//! Slint ↔ core 泵:命令发出、事件取回、OnceTimer(RAII 定时器,drop 即停)。
//!
//! 状态归属(U1 偿债):路由与共享目录数据在根;托管页状态写 `HostedState` global,
//! 设置页状态写 `SettingsState` global。新增页面只加自己的 global,不再堆根属性。

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use bg_rpc::{Command, Event, HostedCommand, Router, Subscriber, ThemeMode};
use slint::{ComponentHandle, Model, ModelRc, VecModel, Weak};
use ui_lib::{
    AppWindow, HostedState, ModuleCard as UiModuleCard, NavItem, Page, SearchHit, SettingsState,
    Theme, ThemeChoice,
};

use crate::Core;

/// KeepAlive/composables 教训的封装:**drop 即停**(ARCHITECTURE §2 OnceTimer)。
pub struct OnceTimer(slint::Timer);

impl OnceTimer {
    pub fn every(interval_ms: u32, handler: impl FnMut() + 'static) -> Self {
        let t = slint::Timer::default();
        t.start(
            slint::TimerMode::Repeated,
            Duration::from_millis(interval_ms as u64),
            handler,
        );
        Self(t)
    }
}

impl Drop for OnceTimer {
    fn drop(&mut self) {
        self.0.stop();
    }
}

/// 托管页的按模块分仓(N2):切页不丢数据,后台事件写进各页自己的仓,
/// 只有当前页才回绑 HostedState;"失活 ≠ 停止托管" —— 进行中操作照常在后台推进。
struct HostedPage {
    versions: Rc<VecModel<ui_lib::VersionRow>>,
    logs: Rc<VecModel<ui_lib::LogLine>>,
    status: slint::SharedString,
    installed: slint::SharedString,
    busy: bool,
    progress: f32,
    progress_desc: slint::SharedString,
    operation_message: slint::SharedString,
    operation_failed: bool,
    // ── §2.2 HostedState 追加面(总览下发的实例/能力信息,页仓持久化供回绑)──
    status_tone: i32,
    pid_text: slint::SharedString,
    uptime_text: slint::SharedString,
    installed_error: slint::SharedString,
    remote_error: slint::SharedString,
    config_dir: slint::SharedString,
    repo_url: slint::SharedString,
    has_main_window: bool,
    has_stdout_log: bool,
    actions: Rc<VecModel<ui_lib::ActionItem>>,
    // ── 存储可观测性(TASKS-STORAGE §2 B;字段名与默认值逐字照 state.slint 的 HostedState,
    //    不造第二个同值键:数据目录路径单源仍是上面的 config_dir)──
    // 数值缺档 = -1.0(`install_files`),文本缺档 = 空串,布尔缺档 = false:
    // UI 用「size_text != ""」判"扫到过",所以"没扫出来"必须是空串而不是「—」
    // (「—」是 human_size 对 0 字节的既呈现档 = 真扫到空目录,两者必须分得开)。
    install_dir: slint::SharedString,
    install_files: f32,
    install_partial: bool,
    install_size_text: slint::SharedString,
    data_partial: bool,
    data_size_text: slint::SharedString,
    // 四态恒有值(缺字段回落 HostedState 的出厂值 "absent");reason 仅 failed、
    // target 仅 stale,其余档一律空串(不填猜测值)
    shortcut_state: slint::SharedString,
    shortcut_reason: slint::SharedString,
    shortcut_target: slint::SharedString,
    data_dir_shared: bool,
    data_dir_note: slint::SharedString,
    /// spec 声明动作的送达判据话术(id → phrase;§2.1 `actions[].phrase`,单源
    /// bg-artifact spec.rs::ProofClass::phrase——「判据未回读之前,百工没有资格宣布
    /// 成功」,hanxi airsnip/instance/prober.go:22-27「不自证成功」)。回执上屏用它。
    action_phrases: Vec<(String, String)>,
    /// 本页最近一次代发的动作 id:`module:` 回执只带通道不带方法名,不记就无从把
    /// 回执对到动作的判据话术(装填点见 "action" 分支,消费即清账)。
    pending_action: Option<String>,
    /// 最近一次安装失败的版本(§2.2 state=3 红行;成功/追平后清账)。
    /// **hanxi 未实现,百工新增**:失败只有页级 toast(`ManagedVersionPanel`),
    /// 红点四档里"失败"没有落到行——机主点名要分通道与逐行状态(§1-6)。
    failed_version: Option<String>,
    /// 是否已拉过 Overview:再进页面不自动重拉(hanxi onActivated 双刷去重教训)
    seen: bool,
}

impl HostedPage {
    fn new() -> Self {
        Self {
            versions: Rc::new(VecModel::default()),
            logs: Rc::new(VecModel::default()),
            status: "unknown".into(),
            installed: "".into(),
            busy: false,
            progress: 0.0,
            progress_desc: "".into(),
            operation_message: "".into(),
            operation_failed: false,
            status_tone: 0,
            pid_text: "".into(),
            uptime_text: "".into(),
            installed_error: "".into(),
            remote_error: "".into(),
            config_dir: "".into(),
            repo_url: "".into(),
            has_main_window: false,
            has_stdout_log: false,
            actions: Rc::new(VecModel::default()),
            // 一律取 HostedState 的出厂默认(空串 / -1.0 / false / "absent"):
            // 首帧还没拿到总览时,UI 按"整组缺席"渲染,不许看见编出来的数
            install_dir: "".into(),
            install_files: -1.0,
            install_partial: false,
            install_size_text: "".into(),
            data_partial: false,
            data_size_text: "".into(),
            shortcut_state: "absent".into(),
            shortcut_reason: "".into(),
            shortcut_target: "".into(),
            data_dir_shared: false,
            data_dir_note: "".into(),
            action_phrases: Vec::new(),
            pending_action: None,
            failed_version: None,
            seen: false,
        }
    }
}

/// 泵直写的模型与 UI 线程请求账本;切页不取消后台任务。
#[derive(Clone)]
pub struct UiModels {
    pages: Rc<RefCell<HashMap<String, Rc<RefCell<HostedPage>>>>>,
    pub hits: Rc<VecModel<SearchHit>>,
    requests: Rc<RefCell<Requests>>,
    tx: tokio::sync::mpsc::Sender<Command>,
}

impl UiModels {
    fn page(&self, module: &str) -> Rc<RefCell<HostedPage>> {
        self.pages
            .borrow_mut()
            .entry(module.to_owned())
            .or_insert_with(|| Rc::new(RefCell::new(HostedPage::new())))
            .clone()
    }

    /// 回归/外部视角:指定模块页的版本仓(同一个 Rc,泵与断言共用一份)。
    pub fn versions_of(&self, module: &str) -> Rc<VecModel<ui_lib::VersionRow>> {
        self.page(module).borrow().versions.clone()
    }
    pub fn logs_of(&self, module: &str) -> Rc<VecModel<ui_lib::LogLine>> {
        self.page(module).borrow().logs.clone()
    }
}

/// 页面仓 → HostedState 的唯一回绑通道(可见状态只从这里出)。
fn bind_page(win: &AppWindow, page: &HostedPage) {
    let h = win.global::<HostedState>();
    h.set_versions(ModelRc::from(page.versions.clone()));
    h.set_log_lines(ModelRc::from(page.logs.clone()));
    h.set_status(page.status.clone());
    h.set_installed(page.installed.clone());
    h.set_busy(page.busy);
    h.set_progress(page.progress);
    h.set_progress_desc(page.progress_desc.clone());
    h.set_operation_message(page.operation_message.clone());
    h.set_operation_failed(page.operation_failed);
    // §2.2 追加面(字段名逐字照契约)
    h.set_status_tone(page.status_tone);
    h.set_pid_text(page.pid_text.clone());
    h.set_uptime_text(page.uptime_text.clone());
    h.set_installed_error(page.installed_error.clone());
    h.set_remote_error(page.remote_error.clone());
    h.set_config_dir(page.config_dir.clone());
    h.set_repo_url(page.repo_url.clone());
    h.set_has_main_window(page.has_main_window);
    h.set_has_stdout_log(page.has_stdout_log);
    h.set_actions(ModelRc::from(page.actions.clone()));
    // 存储可观测性 11 位(名字逐字照 state.slint;缺数据就是上面的默认值,不编)
    h.set_install_dir(page.install_dir.clone());
    h.set_install_files(page.install_files);
    h.set_install_partial(page.install_partial);
    h.set_install_size_text(page.install_size_text.clone());
    h.set_data_partial(page.data_partial);
    h.set_data_size_text(page.data_size_text.clone());
    h.set_shortcut_state(page.shortcut_state.clone());
    h.set_shortcut_reason(page.shortcut_reason.clone());
    h.set_shortcut_target(page.shortcut_target.clone());
    h.set_data_dir_shared(page.data_dir_shared);
    h.set_data_dir_note(page.data_dir_note.clone());
}

#[derive(Default)]
struct Requests {
    next_id: u64,
    pending: HashMap<String, PendingRequest>,
    confirmation: Option<(String, String)>,
}

struct PendingRequest {
    id: u64,
    call: HostedCommand,
    completion: Option<String>,
    progress: Option<(u64, u64, String)>,
}

/// 注入目录;返回模型集合(泵直写)。模型挂进各自 global,根只留共享数据。
pub fn seed_catalog(win: &AppWindow, core: &Core) -> UiModels {
    let entries = core.registry.catalog();
    let cards: Vec<UiModuleCard> = entries
        .iter()
        .filter(|e| !e.hidden) // 隐藏条目只经搜索穿透(D6)
        .map(|e| UiModuleCard {
            id: e.id.into(),
            name: e.name_cn.into(),
            category: e.category.into(),
            status: "absent".into(),
            installed: "".into(),
            latest: "".into(),
            pre: false,
            hidden: e.hidden,
        })
        .collect();
    let navs: Vec<NavItem> = cards
        .iter()
        .map(|c| NavItem {
            id: c.id.clone(),
            name: c.name.clone(),
            status: c.status.clone(),
            has_update: false,
        })
        .collect();

    let models = UiModels {
        pages: Rc::new(RefCell::new(HashMap::new())),
        hits: Rc::new(VecModel::<SearchHit>::default()),
        requests: Rc::new(RefCell::new(Requests::default())),
        tx: core.router.command_sender(),
    };
    win.set_cards(ModelRc::from(Rc::new(VecModel::from(cards))));
    win.set_nav_items(ModelRc::from(Rc::new(VecModel::from(navs))));
    win.set_search_hits(ModelRc::from(models.hits.clone()));
    let hosted = win.global::<HostedState>();
    hosted.set_versions(ModelRc::from(Rc::new(
        VecModel::<ui_lib::VersionRow>::default(),
    )));
    hosted.set_log_lines(ModelRc::from(Rc::new(
        VecModel::<ui_lib::LogLine>::default(),
    )));
    models
}

/// 主题档位 → 立即应用(乐观更新:先刷 UI,落盘失败不回滚)。
pub fn apply_theme(win: &AppWindow, mode: ThemeMode) {
    let dark = crate::settings::is_dark(mode);
    win.global::<Theme>().set_is_dark(dark);
    win.global::<SettingsState>().set_theme(match mode {
        ThemeMode::Light => ThemeChoice::Light,
        ThemeMode::Dark => ThemeChoice::Dark,
        ThemeMode::System => ThemeChoice::System,
    });
}

/// 启动时恢复持久化档位(main 在建窗后调一次)。
pub fn restore_theme(win: &AppWindow, state_root: &std::path::Path) {
    apply_theme(win, crate::settings::load(state_root).theme);
}

/// UI 语义事件 → bg_rpc::Command(枚举折叠,无字符串反射出 UI)。
pub fn wire_commands(win: &AppWindow, _core: &Core, models: &UiModels) {
    let weak = win.as_weak();
    let models = models.clone();
    win.on_command(move |name, module, arg| {
        let Some(win) = weak.upgrade() else { return };
        match name.as_str() {
            // ── 弹层:确认目标只由 Rust 保存,取消零副作用 ──
            "confirm-cancel" => {
                models.requests.borrow_mut().confirmation = None;
                win.set_confirm_open(false);
                return;
            }
            "confirm-ok" => {
                let target = models.requests.borrow_mut().confirmation.take();
                win.set_confirm_open(false);
                if let Some((module, version)) = target {
                    submit_hosted(
                        &win,
                        &models,
                        &module,
                        HostedCommand::Uninstall { version },
                        None,
                    );
                }
                return;
            }
            _ if win.get_confirm_open() => return,

            // ── 纯 UI 动作:剪贴板(不经后端,无命令可谎报) ──
            "copy" => {
                let text = arg.to_string();
                let module = win.get_current_module();
                match bg_win32::clipboard::set_text(&text) {
                    Ok(()) => message(&win, &models, module.as_str(), "已复制到剪贴板", false),
                    Err(e) => message(
                        &win,
                        &models,
                        module.as_str(),
                        &format!("复制失败：{e}"),
                        true,
                    ),
                }
                return;
            }

            // ── 外链:逐版 Release 页「↗」与辅助区「仓库」钮(§2.2 release_url/repo_url)。
            // 系统 API 只在 bg-win32::shell::open_url(UI 不碰);scheme 白名单 http(s)——
            // 本地路径喂 ShellExecute 是执行语义,与 bootstrap::Command::OpenDataDir 的
            // "绝不传文件路径"同源纪律(hanxi 未实现,百工新增:hanxi 无逐版链接,超越点 3)。
            "open-url" => {
                let url = arg.to_string();
                if !(url.starts_with("https://") || url.starts_with("http://")) {
                    tracing::warn!(%url, "open-url 拒绝:仅接受 http(s) 外链");
                    return;
                }
                if let Err(e) = bg_win32::shell::open_url(&url) {
                    let module = win.get_current_module();
                    message(
                        &win,
                        &models,
                        module.as_str(),
                        &format!("打开链接失败：{e}"),
                        true,
                    );
                }
                return;
            }

            // ── spec 声明的自定义动作(如 AirSnip「截图」):arg = ActionItem.id。
            // 只放行本模块动作集合里声明过的 id(spec 单源,挡 UI 侧任意方言注入);
            // 回执走 Event::Reply channel="module:<id>",在下面分流上屏。
            "action" => {
                if win.get_current_module() != module {
                    return;
                }
                let id = arg.to_string();
                let declared = models
                    .page(module.as_str())
                    .borrow()
                    .actions
                    .iter()
                    .any(|a| a.id == arg);
                if !declared {
                    tracing::warn!(%module, %id, "action 拒绝:id 不在 spec 动作表");
                    return;
                }
                let cmd = Command::Module {
                    module: module.to_string(),
                    method: id.clone(),
                    args: serde_json::json!({}),
                };
                match models.tx.try_send(cmd) {
                    Ok(()) => {
                        // 发送成功才记待回执动作:`module:` 回执不带方法名,判据话术
                        // 只能由这条记录反查(消费在 apply_event 的 module: 分支)。
                        models.page(module.as_str()).borrow_mut().pending_action = Some(id);
                    }
                    Err(e) => message(
                        &win,
                        &models,
                        module.as_str(),
                        &format!("操作：命令提交失败，{e}"),
                        true,
                    ),
                }
                return;
            }

            // ── 路由:页面归属由 Rust 决定,UI 只报意图 ──
            "settings" => {
                win.set_selected_nav(-1);
                win.set_page(Page::Settings);
                return;
            }
            "close-settings" => {
                goto_module_or_home(&win, &models);
                return;
            }
            "home" => {
                // N1:任何页面一步回工作台;模块上下文保留,重进不丢高亮依据
                win.set_selected_nav(-1);
                win.set_page(Page::Home);
                return;
            }
            "open" => {
                let navs = win.get_nav_items();
                let Some(i) = (0..navs.row_count())
                    .find(|&i| navs.row_data(i).is_some_and(|n| n.id == module))
                else {
                    return;
                };
                win.set_selected_nav(i as i32);
                win.set_current_module(module.clone());
                win.set_current_module_name(navs.row_data(i).map(|n| n.name).unwrap_or_default());
                win.set_page(Page::Hosted);
                // N2:回绑该页仓,不清空不重拉;在途操作恢复忙态,首进才拉 Overview
                let page = models.page(&module);
                bind_page(&win, &page.borrow());
                if models
                    .requests
                    .borrow()
                    .pending
                    .contains_key(module.as_str())
                {
                    show_pending(&win, &models, module.as_str());
                } else if !page.borrow().seen {
                    page.borrow_mut().seen = true;
                    submit_hosted(
                        &win,
                        &models,
                        module.as_str(),
                        HostedCommand::Overview,
                        None,
                    );
                }
                return;
            }

            // ── 设置页:乐观应用 + 异步落盘 ──
            "theme" => {
                let mode = crate::settings::parse_mode(arg.as_str());
                apply_theme(&win, mode);
                let settings = win.global::<SettingsState>();
                settings.set_busy(true);
                settings.set_message("".into());
                settings.set_message_failed(false);
                send_platform(&win, &models, Command::SetTheme { mode }, "主题");
                return;
            }
            "open-data-dir" => {
                let settings = win.global::<SettingsState>();
                settings.set_busy(true);
                settings.set_message("".into());
                settings.set_message_failed(false);
                send_platform(&win, &models, Command::OpenDataDir, "打开数据目录");
                return;
            }
            // 手动查更:一轮扫描(启动一轮 + 手动,无常驻 ticker)
            "check-updates" => {
                let settings = win.global::<SettingsState>();
                settings.set_busy(true);
                settings.set_message("正在检查更新…".into());
                settings.set_message_failed(false);
                send_platform(&win, &models, Command::CheckAllUpdates, "检查更新");
                return;
            }
            _ => {}
        }

        let call = match name.as_str() {
            "install" => Some(HostedCommand::Install {
                version: (!arg.is_empty()).then(|| arg.to_string()),
            }),
            "uninstall" => {
                if win.get_current_module() != module || arg.is_empty() {
                    return;
                }
                if show_pending(&win, &models, module.as_str()) {
                    return;
                }
                models.requests.borrow_mut().confirmation =
                    Some((module.to_string(), arg.to_string()));
                win.set_confirm_title(format!("卸载 {}", win.get_current_module_name()).into());
                win.set_confirm_body(
                    format!("确认卸载版本 {arg}？将删除该版本的安装文件。").into(),
                );
                win.set_confirm_open(true);
                return;
            }
            "start" => Some(HostedCommand::Start),
            "stop" => Some(HostedCommand::Stop),
            "activate" => Some(HostedCommand::Activate),
            "refresh" => Some(HostedCommand::Overview),
            _ => None,
        };
        if let Some(call) = call {
            if win.get_current_module() == module {
                submit_hosted(&win, &models, module.as_str(), call, None);
            }
            return;
        }
        match name.as_str() {
            "search" => send_platform(
                &win,
                &models,
                Command::Search {
                    query: arg.to_string(),
                    limit: 20,
                },
                "搜索",
            ),
            other => tracing::warn!(other, "未识别的 UI 命令"),
        }
    });
}

fn send_platform(win: &AppWindow, models: &UiModels, cmd: Command, label: &'static str) {
    if let Err(e) = models.tx.try_send(cmd) {
        settings_message(win, &format!("{label}：提交失败，{e}"), true);
    }
}

/// 回设置页之前的落点:有模块上下文回托管页(回绑仓,不重拉),否则回首页。
fn goto_module_or_home(win: &AppWindow, models: &UiModels) {
    let module = win.get_current_module();
    let navs = win.get_nav_items();
    let found = (!module.as_str().is_empty())
        .then(|| (0..navs.row_count()).find(|&i| navs.row_data(i).is_some_and(|n| n.id == module)))
        .flatten();
    match found {
        Some(i) => {
            win.set_selected_nav(i as i32);
            win.set_page(Page::Hosted);
            bind_page(win, &models.page(module.as_str()).borrow());
        }
        None => {
            win.set_selected_nav(-1);
            win.set_page(Page::Home);
        }
    }
}

fn action_name(call: &HostedCommand) -> &'static str {
    match call {
        HostedCommand::Overview => "刷新状态",
        HostedCommand::ListRemote => "拉取版本",
        HostedCommand::Install { .. } => "安装",
        HostedCommand::Uninstall { .. } => "卸载",
        HostedCommand::Start => "启动",
        HostedCommand::Stop => "停止",
        HostedCommand::Activate => "唤窗",
    }
}

/// 操作反馈写进对应模块页仓;仅当前页上屏(N2:后台完成不打扰,回来仍看得见)。
fn message(win: &AppWindow, models: &UiModels, module: &str, text: &str, failed: bool) {
    let page = models.page(module);
    {
        let mut p = page.borrow_mut();
        p.operation_message = text.into();
        p.operation_failed = failed;
        if failed {
            p.logs.push(ui_lib::LogLine {
                line: text.into(),
                level: 2,
                ts: "".into(),
            });
            while p.logs.row_count() > 500 {
                p.logs.remove(0);
            }
        }
    }
    if win.get_current_module().as_str() == module {
        bind_page(win, &page.borrow());
    }
}

fn settings_message(win: &AppWindow, text: &str, failed: bool) {
    let s = win.global::<SettingsState>();
    s.set_busy(false);
    s.set_message(text.into());
    s.set_message_failed(failed);
}

/// 把在途请求的忙态写进页仓;仅当前页回绑可见(N2)。
fn show_pending(win: &AppWindow, models: &UiModels, module: &str) -> bool {
    let requests = models.requests.borrow();
    let Some(pending) = requests.pending.get(module) else {
        return false;
    };
    let page = models.page(module);
    {
        let mut p = page.borrow_mut();
        p.busy = true;
        p.operation_failed = false;
        p.operation_message = match &pending.completion {
            Some(done) => format!("{done}，正在刷新状态…").into(),
            None => format!("{}中…", action_name(&pending.call)).into(),
        };
        match &pending.progress {
            Some((done, total, desc)) => {
                p.progress = if *total > 0 {
                    *done as f32 / *total as f32
                } else {
                    0.0
                };
                p.progress_desc = desc.clone().into();
            }
            None => {
                p.progress = 0.0;
                p.progress_desc = action_name(&pending.call).into();
            }
        }
    }
    drop(requests);
    // 忙态文案与在途下载的行级状态(state=2,封顶 99%)一起上屏
    paint_install_rows(win, models, module);
    true
}

fn submit_hosted(
    win: &AppWindow,
    models: &UiModels,
    module: &str,
    call: HostedCommand,
    completion: Option<String>,
) {
    let mut requests = models.requests.borrow_mut();
    if requests.pending.contains_key(module) {
        drop(requests);
        show_pending(win, models, module);
        return;
    }
    requests.next_id = requests.next_id.checked_add(1).expect("请求编号溢出");
    let request_id = requests.next_id;
    let cmd = Command::Hosted {
        request_id,
        module: module.to_owned(),
        call: call.clone(),
    };
    if let Err(e) = models.tx.try_send(cmd) {
        drop(requests);
        models.page(module).borrow_mut().busy = false;
        let prefix = completion.as_deref().unwrap_or(action_name(&call));
        message(
            win,
            models,
            module,
            &format!("{prefix}：命令提交失败，{e}"),
            true,
        );
        return;
    }
    requests.pending.insert(
        module.to_owned(),
        PendingRequest {
            id: request_id,
            call,
            completion,
            progress: None,
        },
    );
    drop(requests);
    show_pending(win, models, module);
}

/// 16ms 泵:flush 批 → 总线 → 订阅端取干写 UI(S5 的 UI 侧)。
pub fn pump_once(weak: &Weak<AppWindow>, router: &Router, sub: &mut Subscriber, models: &UiModels) {
    let Some(win) = weak.upgrade() else { return };
    let dropped = router.pump();
    while let Some(ev) = sub.try_recv() {
        apply_event(&win, ev, models);
    }
    if dropped > 0 {
        tracing::debug!(dropped, "backpressure 折叠(LogStream 计数注记在波0接线)");
    }
}

/// 红点与卡片"最新版"落位(导航条目 + 首页卡片同一判据,不分两套)。
/// `to` 为空 = 灭灯(已追平/未装/远端故障都不该亮)。
fn set_update_flag(win: &AppWindow, module: &str, to: &str, pre: bool) {
    let navs = win.get_nav_items();
    for i in 0..navs.row_count() {
        if let Some(mut item) = navs.row_data(i).filter(|n| n.id == module) {
            item.has_update = !to.is_empty();
            navs.set_row_data(i, item);
            break;
        }
    }
    let cards = win.get_cards();
    for i in 0..cards.row_count() {
        if let Some(mut item) = cards.row_data(i).filter(|c| c.id == module) {
            item.latest = to.into();
            item.pre = pre;
            cards.set_row_data(i, item);
            break;
        }
    }
}

fn apply_event(win: &AppWindow, ev: Event, models: &UiModels) {
    match ev {
        Event::HostedReply {
            request_id,
            module,
            call,
            reply,
        } => {
            let pending = {
                let mut requests = models.requests.borrow_mut();
                if !requests
                    .pending
                    .get(&module)
                    .is_some_and(|p| p.id == request_id && p.call == call)
                {
                    return;
                }
                requests
                    .pending
                    .remove(&module)
                    .expect("matching pending request")
            };
            if let Some(error) = reply.0.get("error") {
                {
                    let page_ref = models.page(&module);
                    let mut page = page_ref.borrow_mut();
                    page.busy = false;
                    // 安装失败:该版本行标红(§2.2 state=3;红行驻留到重试成功或追平,
                    // hanxi 失败只有 toast(ManagedVersionPanel),行级红点为百工新增 §1-6)
                    if let HostedCommand::Install { version: Some(v) } = &call {
                        page.failed_version = Some(v.clone());
                    }
                }
                let error = error.as_str().unwrap_or("操作失败");
                let prefix = pending.completion.as_deref().unwrap_or(action_name(&call));
                message(win, models, &module, &format!("{prefix}：{error}"), true);
                paint_install_rows(win, models, &module);
                return;
            }
            if call == HostedCommand::Overview {
                models.page(&module).borrow_mut().busy = false;
                if let Err(error) = apply_overview(win, models, &module, &reply.0) {
                    message(win, models, &module, error, true);
                    return;
                }
                let done = pending.completion.as_deref().unwrap_or("刷新成功");
                // 分通道错误(§2.1):本地/远端各自报,互不遮蔽、互不拖累
                let local = reply
                    .0
                    .get("installed_error")
                    .and_then(|v| v.as_str())
                    .map(|e| format!("；本地账本读取失败：{e}"));
                let remote = reply
                    .0
                    .get("remote_error")
                    .and_then(|v| v.as_str())
                    .map(|e| format!("；远端版本获取失败：{e}"));
                let notes = format!(
                    "{}{}",
                    local.unwrap_or_default(),
                    remote.unwrap_or_default()
                );
                if notes.is_empty() {
                    message(win, models, &module, done, false);
                } else {
                    message(win, models, &module, &format!("{done}{notes}"), true);
                }
            } else {
                // 安装成功 = 该模块红行清账(旧失败不许挂在新事实上)
                if matches!(call, HostedCommand::Install { .. }) {
                    models.page(&module).borrow_mut().failed_version = None;
                }
                // 动作结果不能写版本模型；明确发新请求获取动作后的事实(后台照发,N2)。
                submit_hosted(
                    win,
                    models,
                    &module,
                    HostedCommand::Overview,
                    Some(format!("{}成功", action_name(&call))),
                );
            }
        }
        // ── 平台回执:按 channel 分流,绝不落进托管版本模型 ──
        Event::Reply { channel, json } => match channel.as_str() {
            "search" => fill_search_hits(win, models, &json),
            "theme" => {
                let value = serde_json::from_str::<serde_json::Value>(&json)
                    .unwrap_or(serde_json::Value::Null);
                if let Some(error) = value.get("error").and_then(|v| v.as_str()) {
                    // 乐观更新已生效:落盘失败只报,不回滚(hanxi 同口径)
                    settings_message(win, &format!("主题已应用，但保存失败：{error}"), true);
                } else {
                    settings_message(win, "主题已保存，重启后仍然有效", false);
                }
            }
            "data-dir" => {
                let value = serde_json::from_str::<serde_json::Value>(&json)
                    .unwrap_or(serde_json::Value::Null);
                match value.get("error").and_then(|v| v.as_str()) {
                    Some(error) => {
                        settings_message(win, &format!("打开数据目录失败：{error}"), true)
                    }
                    None => settings_message(
                        win,
                        &format!(
                            "已在资源管理器打开：{}",
                            value.get("opened").and_then(|v| v.as_str()).unwrap_or("")
                        ),
                        false,
                    ),
                }
            }
            // 雷达收口:只报"判定几台/几台有新版/几台失败",不推断有无(hanxi 同口径)
            "radar" => {
                let value = serde_json::from_str::<serde_json::Value>(&json)
                    .unwrap_or(serde_json::Value::Null);
                if let Some(error) = value.get("error").and_then(|v| v.as_str()) {
                    settings_message(win, &format!("检查更新失败：{error}"), true);
                    return;
                }
                let checked = value["checked"].as_u64().unwrap_or(0);
                let hits = value["hits"].as_array().cloned().unwrap_or_default();
                let errors = value["errors"].as_array().map_or(0, |v| v.len());
                // 扫描结果是红点的唯一权威:命中的亮,没命中的灭(旧账不得残留)
                // ——判定失败的模块保持原状(hanxi scheduler.go:229 "失败≠无更新")
                let failed: Vec<&str> = value["errors"]
                    .as_array()
                    .map(|list| {
                        list.iter()
                            .filter_map(|e| e.get("module").and_then(|v| v.as_str()))
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                let navs = win.get_nav_items();
                for i in 0..navs.row_count() {
                    let Some(item) = navs.row_data(i) else {
                        continue;
                    };
                    let id = item.id.to_string();
                    if failed.iter().any(|f| *f == id) {
                        continue; // 失败模块不清账,下次成功扫描再定
                    }
                    let hit = hits
                        .iter()
                        .find(|h| h["module"].as_str() == Some(id.as_str()));
                    set_update_flag(
                        win,
                        &id,
                        hit.and_then(|h| h["to"].as_str()).unwrap_or(""),
                        hit.and_then(|h| h["pre"].as_bool()).unwrap_or(false),
                    );
                }
                let mut text = format!("本轮判定 {checked} 个模块，{} 个有可用更新", hits.len());
                if errors > 0 {
                    let detail = value["errors"]
                        .as_array()
                        .map(|list| {
                            list.iter()
                                .filter_map(|e| e.get("error").and_then(|v| v.as_str()))
                                .collect::<Vec<_>>()
                                .join("；")
                        })
                        .unwrap_or_default();
                    text.push_str(&format!("；{errors} 个判定失败(保持原状态):{detail}"));
                }
                settings_message(win, &text, errors > 0);
            }
            // 方言动作回执(spec action 钮的通道,PagePolish 契约):结果落该模块页
            // 的操作反馈行,不再黑洞;方言自报的 {"ok":false,"reason":…} 边界回执
            // 按失败如实上屏,不粉饰成成功(§0 不许假回执)。
            chan if chan.starts_with("module:") => {
                let module = &chan["module:".len()..];
                // 先摘记录:这条回执无论成败都终结那次动作,留着会让下一条回执错挂话术
                let acted = models.page(module).borrow_mut().pending_action.take();
                let value = serde_json::from_str::<serde_json::Value>(&json)
                    .unwrap_or(serde_json::Value::Null);
                if let Some(error) = value.get("error").and_then(|v| v.as_str()) {
                    message(win, models, module, &format!("操作失败：{error}"), true);
                } else if value.get("ok").and_then(|v| v.as_bool()) == Some(false) {
                    let reason = value
                        .get("reason")
                        .and_then(|v| v.as_str())
                        .unwrap_or("模块未接受该操作");
                    message(win, models, module, reason, true);
                } else {
                    // **如实回执**:优先用回执自带的 `message`(引擎侧动作专属话术,如
                    // 「已请求打开安装目录（无法确认窗口出现）」、「已将 x 设为使用版本」),
                    // 因为 `ProofClass::phrase` 是按判据档给的**通用**话术,对"打开目录"
                    // 只会说「已投递(无法确认送达)」—— 投递是给消息类动作的词,目录揭示动作
                    // 没有"投递"这回事(TASKS-STORAGE §2 C「话术必须写『已请求打开
                    // （无法确认窗口出现）』」)。message 缺省(方言旧回执)仍回落判据档,
                    // 两档都不含"成功"二字:判据未回读之前百工没有资格宣布成功。
                    let direct = value
                        .get("message")
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.is_empty());
                    let phrase = direct.map(str::to_string).or_else(|| {
                        acted.as_deref().and_then(|act| {
                            models
                                .page(module)
                                .borrow()
                                .action_phrases
                                .iter()
                                .find(|(a, _)| *a == act)
                                .map(|(_, ph)| ph.clone())
                        })
                    });
                    match phrase.as_deref() {
                        Some(ph) => message(win, models, module, ph, false),
                        None => message(win, models, module, "操作已完成", false),
                    }
                    // **改过磁盘事实的动作:回执落屏后立即重拉总览**。不重拉的后果是
                    // 界面停在动作前的旧值(快捷方式仍"未创建"、体积仍是上一个版本的数),
                    // 而引擎侧已按事件把体积缓存作废 → 这一次重拉就是廉价的新数。
                    // 名单单源在 `crate::bootstrap::MUTATING_ACTIONS`(路由与重拉共用一份,
                    // 分叉写两次必然漂移);**hanxi 未实现,百工新增**:hanxi 的
                    // create_shortcut 由前端 `adapter.shortcut.create()` 之后自己 reload。
                    if acted
                        .as_deref()
                        .is_some_and(|a| crate::bootstrap::MUTATING_ACTIONS.contains(&a))
                    {
                        submit_hosted(win, models, module, HostedCommand::Overview, None);
                    }
                }
            }
            other => tracing::debug!(other, "平台回执暂无页面消费"),
        },
        Event::LogLine {
            module,
            level,
            line,
        } => {
            // N2:后台日志进该模块页仓(模型是同一个 Rc,当前页实时可见,
            // 非当前页回来仍看得见);不再"非当前页即丢"。
            let page = models.page(&module);
            let p = page.borrow_mut();
            p.logs.push(ui_lib::LogLine {
                line: format!("[{module}] {line}").into(),
                level: level as i32,
                ts: "".into(),
            });
            while p.logs.row_count() > 500 {
                p.logs.remove(0);
            }
        }
        Event::Progress {
            request_id,
            module,
            done,
            total,
            desc,
            ..
        } => {
            let mut requests = models.requests.borrow_mut();
            let Some(pending) = requests.pending.get_mut(&module) else {
                return;
            };
            if pending.id != request_id || !matches!(pending.call, HostedCommand::Install { .. }) {
                return;
            }
            pending.progress = Some((done, total, desc));
            drop(requests);
            // N2:进度写页仓,当前页才回绑可见
            show_pending(win, models, &module);
        }
        Event::Notice { level, text } => {
            tracing::info!(level, %text, "notice");
        }
        Event::UpdateFound {
            module, to, pre, ..
        } => {
            // 雷达命中:点导航红点 + 卡片"有可用更新 → x.y.z"(hanxi 同口径,无版本不编造)
            set_update_flag(win, module.as_str(), to.as_str(), pre);
            tracing::info!(%module, %to, pre, "radar hit");
        }
        Event::Instance { module, state } => {
            tracing::debug!(%module, %state, "instance state");
        }
        Event::Module { .. } => {}
    }
}

/// 搜索命中回填面板模型(原地换行,保持 ListView 稳定)。
fn fill_search_hits(win: &AppWindow, models: &UiModels, json: &str) {
    let Ok(serde_json::Value::Array(rows)) = serde_json::from_str::<serde_json::Value>(json) else {
        return;
    };
    let hits: Vec<SearchHit> = rows
        .iter()
        .map(|r| SearchHit {
            id: r.get("id").and_then(|v| v.as_str()).unwrap_or("").into(),
            name: r.get("name").and_then(|v| v.as_str()).unwrap_or("").into(),
            desc: r.get("desc").and_then(|v| v.as_str()).unwrap_or("").into(),
            kind: r.get("kind").and_then(|v| v.as_str()).unwrap_or("").into(),
        })
        .collect();
    let count = hits.len();
    models.hits.clear();
    models.hits.extend(hits);
    if count > 0 {
        win.set_palette_open(true);
    }
}

/// 总览写进"该模块"的页仓(N2):当前页回绑可见,后台页只存仓。
/// §2.1 全部字段在此落到 §2.2 的 UI 面:文本格式化一律走 `bg_artifact::releaseinfo`
/// (§2.3 锁定,禁自写格式规则);缺数据 → 对应 `—`/空串,由 T-A 按"空不渲染"处理。
fn apply_overview(
    win: &AppWindow,
    models: &UiModels,
    module: &str,
    value: &serde_json::Value,
) -> Result<(), &'static str> {
    let rows = value
        .get("releases")
        .and_then(|v| v.as_array())
        .ok_or("总览缺少版本列表")?;
    let installed = value
        .get("installed")
        .and_then(|v| v.as_array())
        .ok_or("总览缺少安装状态")?;
    let status = value
        .get("status")
        .and_then(|v| v.as_str())
        .ok_or("总览缺少实例状态")?;
    let text = |key: &str| -> slint::SharedString {
        value.get(key).and_then(|v| v.as_str()).unwrap_or("").into()
    };
    let versions: Vec<ui_lib::VersionRow> = rows
        .iter()
        .filter(|r| {
            r.get("installed")
                .and_then(|v| v.as_bool())
                .unwrap_or(false)
                || r.get("has_asset")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false)
        })
        .map(|r| {
            let version: slint::SharedString = r
                .get("version")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .into();
            let installed = r
                .get("installed")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            // tag 原值:远端行有(fetch 保留 `tag_name`),本地账本行/官网行为 null →
            // 回落直显 version。hanxi 口径本就是"版本号直显原 tag"
            // (ManagedVersionPanel.vue:268-270),缺原值时不造 "v" 前缀假账。
            let tag: slint::SharedString = r
                .get("tag")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or(version.as_str())
                .into();
            // 多架构以顿号成串(T-A 契约注:state.slint:31「Arch::label 顿号串」)
            let arch_text = match r.get("archs").and_then(|v| v.as_array()) {
                Some(list) if !list.is_empty() => list
                    .iter()
                    .filter_map(|a| a.as_str())
                    .collect::<Vec<_>>()
                    .join("、")
                    .into(),
                _ => bg_artifact::releaseinfo::NONE_TEXT.into(),
            };
            ui_lib::VersionRow {
                state: 0,
                state_text: "".into(),
                progress: -1,
                version,
                tag,
                installed,
                is_current: r
                    .get("is_current")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false),
                is_running: r
                    .get("is_running")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false),
                is_pre: r.get("is_pre").and_then(|v| v.as_bool()).unwrap_or(false),
                size_text: bg_artifact::releaseinfo::human_size(
                    r.get("size_bytes").and_then(|v| v.as_u64()),
                )
                .into(),
                date_text: bg_artifact::releaseinfo::human_date(
                    r.get("published").and_then(|v| v.as_str()),
                )
                .into(),
                arch_text,
                form_text: r
                    .get("form")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
                    .unwrap_or(bg_artifact::releaseinfo::NONE_TEXT)
                    .into(),
                digest_text: bg_artifact::releaseinfo::digest_label(digest_grade_of(
                    r.get("digest_kind").and_then(|v| v.as_str()),
                ))
                .into(),
                note: r.get("note").and_then(|v| v.as_str()).unwrap_or("").into(),
                release_url: r
                    .get("release_url")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .into(),
            }
        })
        .collect();
    let version = installed.first().and_then(|v| v.as_str()).unwrap_or("");
    let page = models.page(module);
    {
        let mut p = page.borrow_mut();
        // 红行清账判据:失败版本已在账本里(重试成功/旁路导入)= 事实追平,灭红。
        if p.failed_version
            .as_deref()
            .is_some_and(|f| installed.iter().any(|v| v.as_str() == Some(f)))
        {
            p.failed_version = None;
        }
        p.versions.clear();
        p.versions.extend(versions);
        p.installed = version.into();
        p.status = status.into();
        p.status_tone = status_tone(status);
        p.pid_text = match pid_of(value) {
            Some(pid) => format!("PID {pid}").into(),
            None => "".into(),
        };
        // 运行时长:后端数优先(§2.1 `uptime_secs`,装配根 = GetProcessTimes 起先、
        // Guard 自记时刻兜底);回包**缺该键或为 null**(异形回包)时,仅在"实例在场"的
        // 状态按 pid 现取启动时刻 —— 择路与 null 口径都在 `host_view::uptime_secs`,
        // 拿不到仍是空,不补 0。
        // absent/stopped/failed/unconfirmed 没有"这个实例跑了多久"的事实 → 空串,
        // 由 T-A 按"空不渲染"隐藏(pump 不猜状态话术)。
        let secs = match value.get("uptime_secs").and_then(|v| v.as_u64()) {
            Some(secs) => Some(secs),
            None if matches!(status, "running" | "external" | "starting" | "quitting") => {
                crate::host_view::uptime_secs(pid_of(value), None).as_u64()
            }
            None => None,
        };
        p.uptime_text = secs.map(|s| human_uptime(s).into()).unwrap_or_default();
        p.installed_error = text("installed_error");
        p.remote_error = text("remote_error");
        p.config_dir = text("config_dir");
        p.repo_url = text("repo_url");
        p.has_main_window = value
            .get("has_main_window")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        p.has_stdout_log = value
            .get("has_stdout_log")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        // ── 存储可观测性 11 位(TASKS-STORAGE §2 B;键名逐字照 `host_view::storage`,
        //    字段名逐字照 state.slint 的 HostedState)──
        // 后端 null → 这里的默认值(空串 / -1.0 / false),**不许填猜测值**;
        // `install_bytes`/`data_bytes`/`data_files` 后端有下发但 UI 无消费点,
        // 刻意不喂(加了就是泵白写的僵尸字段,StorageUi 的表里也没有)。
        p.install_dir = text("install_dir");
        p.install_files = value
            .get("install_files")
            .and_then(|v| v.as_f64())
            .map(|v| v as f32)
            .unwrap_or(-1.0);
        p.install_partial = value
            .get("install_partial")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        p.install_size_text = text("install_size_text");
        p.data_partial = value
            .get("data_partial")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        p.data_size_text = text("data_size_text");
        // shortcut_state 恒有值:缺键/空串一律回落 HostedState 的出厂值 "absent"
        // (把"后端没说"说成"没创建"是同一类谎报,但这里两端默认值同档,不会多出一档假状态)
        p.shortcut_state = value
            .get("shortcut_state")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("absent")
            .into();
        p.shortcut_reason = text("shortcut_reason");
        p.shortcut_target = text("shortcut_target");
        p.data_dir_shared = value
            .get("data_dir_shared")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        p.data_dir_note = text("data_dir_note");
        // §2.1 `actions[]` 判据三键(AppWiring 接线轮):id/label 上钮面(ActionItem
        // 形状,UI 侧唯一消费面),phrase 进回执账(异形/缺 phrase 的旧载荷不编造,
        // 回执回落原口径)。title_for 分态话术已随 JSON 下发,钮面消费需 .slint
        // ActionItem 加字段(本轮禁改,缺口已汇报)。
        let mut action_phrases: Vec<(String, String)> = Vec::new();
        let actions: Vec<ui_lib::ActionItem> = value
            .get("actions")
            .and_then(|v| v.as_array())
            .map(|list| {
                list.iter()
                    .filter_map(|a| {
                        let id = a.get("id").and_then(|v| v.as_str())?;
                        let label = a.get("label").and_then(|v| v.as_str())?;
                        if let Some(ph) = a.get("phrase").and_then(|v| v.as_str()) {
                            action_phrases.push((id.to_string(), ph.to_string()));
                        }
                        Some(ui_lib::ActionItem {
                            id: id.into(),
                            label: label.into(),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        p.actions.clear();
        p.actions.extend(actions);
        p.action_phrases = action_phrases;
    }
    // 目录侧状态(导航行/卡片)与可见页无关,按模块更新
    let navs = win.get_nav_items();
    for i in 0..navs.row_count() {
        if let Some(mut item) = navs.row_data(i).filter(|n| n.id == module) {
            item.status = status.into();
            navs.set_row_data(i, item);
            break;
        }
    }
    let cards = win.get_cards();
    for i in 0..cards.row_count() {
        if let Some(mut item) = cards.row_data(i).filter(|c| c.id == module) {
            item.status = status.into();
            item.installed = version.into();
            cards.set_row_data(i, item);
            break;
        }
    }
    // 红点随总览重算:有新版亮、追平灭(装完红点残留 = hanxi #149 的根因之一)
    match value.get("update") {
        Some(u) if u.is_object() => {
            let to = u.get("to").and_then(|v| v.as_str()).unwrap_or("");
            let pre = u.get("pre").and_then(|v| v.as_bool()).unwrap_or(false);
            set_update_flag(win, module, to, pre);
        }
        _ => set_update_flag(win, module, "", false),
    }
    // 行级 state(下载中/失败)在重建后统一上色,顺带回绑当前页
    paint_install_rows(win, models, module);
    Ok(())
}

/// §2.1 `pid`(数字)→ 数值;缺键/null/异形一律 None(不画 "PID 0" 假号)。
fn pid_of(value: &serde_json::Value) -> Option<u64> {
    value.get("pid").and_then(|v| v.as_u64())
}

/// `digest_kind` 线上键(§2.1 `official|weak|none`)→ releaseinfo 档位;缺键/异形
/// 按 None 档呈现"无摘要"(§0:没数据不许假装有)。
fn digest_grade_of(kind: Option<&str>) -> bg_artifact::releaseinfo::DigestGrade {
    use bg_artifact::releaseinfo::DigestGrade;
    match kind {
        Some("official") => DigestGrade::Official,
        Some("weak") => DigestGrade::Weak,
        _ => DigestGrade::None,
    }
}

/// 状态徽标档位(§2.2 status_tone:0 中性/1 绿/2 蓝/3 红/4 琥珀)。
/// 版本行四档圆点(hanxi `ManagedVersionDot.vue:28-33`)归 T-A 行渲染;
/// **实例徽标分档 hanxi 未实现,百工新增**——external/unconfirmed 给琥珀
/// (进程在场但处置权不在百工,禁绿色误导),starting/quitting 蓝=过渡态,
/// failed 红,其余(stopped/absent)中性。
fn status_tone(status: &str) -> i32 {
    match status {
        "running" => 1,
        "starting" | "quitting" => 2,
        "failed" => 3,
        "external" | "unconfirmed" => 4,
        _ => 0,
    }
}

/// uptime 文案。**hanxi 未实现,百工新增**(§2.1 uptime_secs 为百工新增字段,
/// 无既有词形可抄):分钟/小时粗粒度。数据源见 `host_view::uptime_secs`
/// (Guard 自记时刻或 GetProcessTimes);拿不到即空串,T-A 按"空不渲染"隐藏本行。
fn human_uptime(secs: u64) -> String {
    if secs < 60 {
        format!("{secs} 秒")
    } else if secs < 3600 {
        format!("{} 分", secs / 60)
    } else {
        format!("{} 小时 {} 分", secs / 3600, (secs % 3600) / 60)
    }
}

/// 版本行 state 2/3 上色 + 当前页回绑(幂等;数据模型是同一个 Rc,行内改即所见)。
/// 下载中:state=2,进度封顶 99%(照 hanxi `managedProgress.ts:24-29` 锁定规则);
/// 失败:state=3,红行驻留到该版本重试成功或追平(§1-6 百工新增,hanxi 失败只进 toast)。
fn paint_install_rows(win: &AppWindow, models: &UiModels, module: &str) {
    let (installing, pct) = {
        let requests = models.requests.borrow();
        match requests.pending.get(module) {
            Some(p) => match &p.call {
                HostedCommand::Install { version } => (
                    version.clone(),
                    p.progress.as_ref().map_or(0, |(done, total, _)| {
                        if *total > 0 {
                            (99.0f32).min(*done as f32 * 100.0 / *total as f32) as i32
                        } else {
                            0
                        }
                    }),
                ),
                _ => (None, 0),
            },
            None => (None, 0),
        }
    };
    let page = models.page(module);
    {
        let p = page.borrow();
        for i in 0..p.versions.row_count() {
            let Some(mut row) = p.versions.row_data(i) else {
                continue;
            };
            let downloading = installing.as_deref() == Some(row.version.as_str());
            let failed = !downloading
                && !row.installed
                && p.failed_version.as_deref() == Some(row.version.as_str());
            let (state, text) = if downloading {
                (2, "下载中")
            } else if failed {
                (3, "失败")
            } else if row.installed {
                (1, "已安装")
            } else {
                (0, "可安装")
            };
            let progress = if downloading { pct } else { -1 };
            if row.state != state || row.progress != progress || row.state_text.as_str() != text {
                row.state = state;
                row.state_text = text.into();
                row.progress = progress;
                p.versions.set_row_data(i, row);
            }
        }
    }
    if win.get_current_module().as_str() == module {
        bind_page(win, &page.borrow());
    }
}

/// 调试冒烟与实际点击共用命令入口，等订阅和事件循环就绪后才投递。
#[cfg(debug_assertions)]
pub fn smoke_open(win: &AppWindow, _core: &Core, module: &str) {
    let weak = win.as_weak();
    let module: slint::SharedString = module.into();
    slint::Timer::single_shot(Duration::ZERO, move || {
        if let Some(win) = weak.upgrade() {
            win.invoke_command("open".into(), module, "".into());
        }
    });
}
