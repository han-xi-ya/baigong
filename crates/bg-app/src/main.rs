//! 百工 · 装配根 —— 启动序列(ARCHITECTURE §1)。
//!
//! 序列(纪律:失败绝不静默,面板级报错,坑 #0):
//! 0. 数据根探测(便携优先)  1. product/dataroot 解析  2. tracing 初始化  3. 单实例锁
//! 4. journal.recover(清半包)  5. Registry 收集  6. Router + tokio dispatch
//! 7. Slint 主窗 + 事件泵(OnceTimer,drop 即停)  8. 退出编排(托盘接线在波 0 win32 实装后)
//!
//! 骨架期形态:全链跑通到"能看的窗口";引擎调用点是显式回执 not-wired。

mod bootstrap;
mod pump;
mod shutdown;

use std::rc::Rc;
use std::sync::Arc;

use anyhow::Result;
use bg_rpc::Router;
use slint::{ComponentHandle, Weak};
use ui_lib::AppWindow;

/// 全局核心:tokio 运行时(命令 dispatch 协程宿主)+ 路由 + 注册表。
pub struct Core {
    pub runtime: tokio::runtime::Runtime,
    pub router: Arc<Router>,
    pub registry: Arc<bg_modules::Registry>,
}

fn main() -> Result<()> {
    // 0. 便携模式:exe 旁有 baigongdata/ 即用它(否则 %APPDATA%)
    bootstrap::ensure_portable();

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
    bootstrap::spawn_dispatch(&runtime, router.clone(), registry.clone(), cmd_rx);

    // 7. UI:主窗 + 事件泵
    let core = Rc::new(Core {
        runtime,
        router: router.clone(),
        registry,
    });
    let win = AppWindow::new()?;
    let log_model = pump::seed_catalog(&win, &core);
    pump::wire_commands(&win, &core);

    let weak: Weak<AppWindow> = win.as_weak();
    let pump_router = core.router.clone();
    let mut sub = core.router.subscribe();
    let pump_log = log_model.clone();
    let _event_pump = pump::OnceTimer::every(16, move || {
        pump::pump_once(&weak, &pump_router, &mut sub, &pump_log);
    });

    win.run()?;

    // 8. 退出编排:kill_tree 全托管 → journal 收尾 → 托盘移除
    shutdown::orchestrate(&core, &boot.root);
    Ok(())
}
