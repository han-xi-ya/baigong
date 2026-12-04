//! 百工 · 装配根入口 —— 启动序列见 lib.rs/bootstrap(ARCHITECTURE §1)。
// 发布版 = GUI 子系统(无控制台窗;日志进 logs/baigong.log)。
// 调试版保留控制台(tail 方便)。spike 判据件不关控制台(要读它的断言打印)。
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Arc;

use anyhow::Result;
use bg_app::{bootstrap, pump, radar, shutdown, traylink, Core};
use bg_rpc::Router;
use slint::{CloseRequestResponse, ComponentHandle, Weak};
use ui_lib::AppWindow;

fn main() -> Result<()> {
    // 1-4. 启动前置:数据根/日志/单实例/journal
    let boot = bootstrap::run()?;

    // 5. 模块注册表(inventory 编译期收集)
    let registry = Arc::new(bg_modules::Registry::from_inventory());
    tracing::info!(
        modules = registry.len(),
        planned = bg_modules::REGISTRY_PLANNED,
        "registry collected"
    );

    // 6. RPC:命令通道 + 事件总线;dispatch 循环挂到 tokio
    let (router, cmd_rx) = Router::new(256);
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    let core = Arc::new(Core {
        runtime,
        router: router.clone(),
        registry,
        versions_root: boot.root.versions(),
        data_root: boot.root.path.clone(),
        state_root: boot.root.state(),
        guards: Arc::new(std::sync::Mutex::new(Default::default())),
        hosted_inflight: std::sync::Mutex::new(Default::default()),
        kill_tokens: std::sync::Mutex::new(Default::default()),
        radar_stop: Arc::new(std::sync::atomic::AtomicBool::new(false)),
    });
    bootstrap::spawn_dispatch(&core, cmd_rx);
    // 雷达:启动一次性一轮(hanxi 口径无常驻 ticker),20s 后跑,不与首屏取数抢带宽
    radar::spawn_startup(&core, std::time::Duration::from_secs(20));

    // 7. UI:主窗 + 事件泵
    let win = AppWindow::new()?;
    let pump_models = pump::seed_catalog(&win, &core);
    pump::wire_commands(&win, &core, &pump_models);
    // 主题先恢复再进事件循环:避免深色档启动闪浅色(hanxi 防闪三保险的最低配)
    pump::restore_theme(&win, &core.state_root);

    // 7b. 托盘(失败不致命:降级为普通关窗退出,日志记错)
    let tray = match traylink::attach(&win) {
        Ok(t) => Some(t),
        Err(e) => {
            tracing::error!(%e, "托盘启动失败 —— 降级:无托盘,关窗即退出");
            // 降级必须显式改回"关窗=退出":循环用 until_quit 不会自己结束,
            // 没有托盘就没有恢复/退出入口,否则程序会永久隐身。
            let weak = win.as_weak();
            win.window().on_close_requested(move || {
                if weak.upgrade().is_some() {
                    let _ = slint::quit_event_loop();
                }
                CloseRequestResponse::KeepWindowShown
            });
            None
        }
    };

    // 冒烟钩子(仅调试构建 + 显式环境变量):模拟点开某模块页,验证版本回填链
    #[cfg(debug_assertions)]
    if let Ok(m) = std::env::var("BG_SMOKE_OPEN") {
        pump::smoke_open(&win, &core, &m);
    }

    let weak: Weak<AppWindow> = win.as_weak();
    let pump_router = core.router.clone();
    let mut sub = core.router.subscribe();
    // 上一轮判定回灌首帧红点(订阅之后发,事件才有人收);回灌前已对账剔账
    let lit = radar::restore(&core);
    if lit > 0 {
        tracing::info!(lit, "radar ledger restored (首帧红点回灌)");
    }
    let (mut tray, mut tray_rx) = match tray {
        Some((t, rx)) => (Some(t), Some(rx)),
        None => (None, None),
    };
    let _event_pump = pump::OnceTimer::every(16, move || {
        pump::pump_once(&weak, &pump_router, &mut sub, &pump_models);
        if let Some(rx) = tray_rx.as_mut() {
            let weak2 = weak.clone();
            traylink::pump(&weak2, rx, &|| {
                let _ = slint::quit_event_loop();
            });
        }
    });

    // 事件循环:托盘由 bg-win32 的 Shell_NotifyIcon 挂(不是 Slint SystemTrayIcon),
    // 因此窗口隐藏后没有任何东西保活 —— 必须用 until_quit 变体,
    // 否则"关窗=藏进托盘"会变成"关窗=进程退出"(阶段 4 真机 WM_CLOSE 验出)。
    // 真退出只有两条路:托盘菜单「退出」→ quit_event_loop,或退出编排。
    // 注:原 `win.run()` 自带显示;换成裸循环后必须自己 show。
    win.show()?;
    slint::run_event_loop_until_quit()?;

    // 8. 退出编排:kill_tree 全托管 → journal 收尾 → 托盘收线程(_tray drop)
    //    runtime 随 core drop 关停;单实例锁随 boot drop 释放
    shutdown::orchestrate(&core);
    if let Some(mut t) = tray.take() {
        bg_win32::tray::stop(&mut t);
    }
    drop(core);
    let _ = boot;
    Ok(())
}
