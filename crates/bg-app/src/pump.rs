//! Slint ↔ core 泵:命令发出、事件取回、OnceTimer(RAII 定时器,drop 即停)。

use std::rc::Rc;
use std::time::Duration;

use bg_rpc::{Command, Event, HostedCommand, Router, Subscriber, ThemeMode};
use slint::{Model, ModelRc, VecModel, Weak};
use ui_lib::{AppWindow, ModuleCard as UiModuleCard, NavItem};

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

/// 注入目录;返回日志模型(泵直写,避免 dyn Model 下转型)。
pub fn seed_catalog(win: &AppWindow, core: &Core) -> Rc<VecModel<ui_lib::LogLine>> {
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

    let log_model = Rc::new(VecModel::<ui_lib::LogLine>::default());
    win.set_cards(ModelRc::from(Rc::new(VecModel::from(cards))));
    win.set_nav_items(ModelRc::from(Rc::new(VecModel::from(navs))));
    win.set_installed_versions(ModelRc::from(Rc::new(
        VecModel::<ui_lib::VersionRow>::default(),
    )));
    win.set_available_versions(ModelRc::from(Rc::new(
        VecModel::<ui_lib::VersionRow>::default(),
    )));
    win.set_log_lines(ModelRc::from(log_model.clone()));
    win.set_search_hits(ModelRc::from(Rc::new(
        VecModel::<ui_lib::SearchHit>::default(),
    )));
    log_model
}

/// UI 语义事件 → bg_rpc::Command(枚举折叠,无字符串反射出 UI)。
pub fn wire_commands(win: &AppWindow, core: &Core) {
    let tx = core.router.command_sender();
    win.on_command(move |name, module, arg| {
        let cmd = match name.as_str() {
            "install" => Command::Hosted {
                module: module.to_string(),
                call: HostedCommand::Install {
                    version: (!arg.is_empty()).then(|| arg.to_string()),
                },
            },
            "uninstall" => Command::Hosted {
                module: module.to_string(),
                call: HostedCommand::Uninstall {
                    version: arg.to_string(),
                },
            },
            "start" => Command::Hosted {
                module: module.to_string(),
                call: HostedCommand::Start,
            },
            "stop" => Command::Hosted {
                module: module.to_string(),
                call: HostedCommand::Stop,
            },
            "activate" => Command::Hosted {
                module: module.to_string(),
                call: HostedCommand::Activate,
            },
            "refresh" => Command::Hosted {
                module: module.to_string(),
                call: HostedCommand::Overview,
            },
            "open" => Command::Catalog,
            "search" => Command::Search {
                query: arg.to_string(),
                limit: 20,
            },
            "settings" => Command::SetTheme {
                mode: ThemeMode::System,
            },
            "confirm-ok" => Command::Quit { force: false },
            other => {
                tracing::warn!(other, "未识别的 UI 命令");
                return;
            }
        };
        // UI 线程不 await:try_send 投递,dispatch 协程处理,结果经 Event::Reply 回流
        if let Err(e) = tx.try_send(cmd) {
            tracing::warn!(%e, "命令通道背压:丢弃");
        }
    });
}

/// 16ms 泵:flush 批 → 总线 → 订阅端取干写 UI(S5 的 UI 侧)。
pub fn pump_once(
    weak: &Weak<AppWindow>,
    router: &Router,
    sub: &mut Subscriber,
    log_model: &Rc<VecModel<ui_lib::LogLine>>,
) {
    let Some(win) = weak.upgrade() else { return };
    let dropped = router.pump();
    while let Some(ev) = sub.try_recv() {
        apply_event(&win, ev, log_model);
    }
    if dropped > 0 {
        tracing::debug!(dropped, "backpressure 折叠(LogStream 计数注记在波0接线)");
    }
}

fn apply_event(win: &AppWindow, ev: Event, log_model: &Rc<VecModel<ui_lib::LogLine>>) {
    match ev {
        Event::Reply { channel, json } => {
            tracing::debug!(%channel, len = json.len(), "reply");
        }
        Event::LogLine {
            module,
            level,
            line,
        } => {
            log_model.push(ui_lib::LogLine {
                line: format!("[{module}] {line}").into(),
                level: level as i32,
                ts: "".into(),
            });
            while log_model.row_count() > 500 {
                log_model.remove(0);
            }
        }
        Event::Progress {
            done, total, desc, ..
        } => {
            win.set_busy(true);
            win.set_progress(if total > 0 {
                done as f32 / total as f32
            } else {
                0.0
            });
            win.set_progress_desc(desc.into());
        }
        Event::Notice { level, text } => {
            tracing::info!(level, %text, "notice");
        }
        Event::UpdateFound {
            module, to, pre, ..
        } => {
            tracing::info!(%module, %to, pre, "radar hit");
        }
        Event::Instance { module, state } => {
            tracing::debug!(%module, %state, "instance state");
        }
        Event::Module { .. } => {}
    }
}
