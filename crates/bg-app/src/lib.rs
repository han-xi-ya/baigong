//! 全局核心(库面入口:集成测试与 main 共用)。

use std::sync::{Arc, Mutex};

/// 全局核心:tokio 运行时(命令 dispatch 协程宿主)+ 路由 + 注册表 + 落位根 + Guard 表。
pub struct Core {
    pub runtime: tokio::runtime::Runtime,
    pub router: Arc<bg_rpc::Router>,
    pub registry: Arc<bg_modules::Registry>,
    /// versions/ 根(bg-artifact::Tree 的 root)
    pub versions_root: std::path::PathBuf,
    /// 数据根(设置落盘 = `<data>/state/app.json`;"打开数据目录"的目标)
    pub data_root: std::path::PathBuf,
    /// state/ 根(应用设置落盘)
    pub state_root: std::path::PathBuf,
    /// 每模块至多一个自有实例(Guard);frpc 多实例波 1 按项目分键
    pub guards: Arc<Mutex<std::collections::HashMap<String, bg_process::Guard>>>,
    /// 托管请求按模块互斥，包含只读总览；资格在回执发出前释放。
    pub hosted_inflight: Mutex<std::collections::HashSet<String>>,
    /// 雷达周期调度收手信号(退出编排置位;runtime drop 是兜底)
    pub radar_stop: Arc<std::sync::atomic::AtomicBool>,
}

pub mod bootstrap;
pub mod host_view;
pub mod pump;
pub mod radar;
pub mod settings;
pub mod shortcut;
pub mod shutdown;
pub mod sizes;
pub mod traylink;
