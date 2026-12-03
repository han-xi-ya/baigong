//! 全局核心(库面入口:集成测试与 main 共用)。

use std::sync::{Arc, Mutex};

/// 全局核心:tokio 运行时(命令 dispatch 协程宿主)+ 路由 + 注册表 + 落位根 + Guard 表。
pub struct Core {
    pub runtime: tokio::runtime::Runtime,
    pub router: Arc<bg_rpc::Router>,
    pub registry: Arc<bg_modules::Registry>,
    /// versions/ 根(bg-artifact::Tree 的 root)
    pub versions_root: std::path::PathBuf,
    /// 每模块至多一个自有实例(Guard);frpc 多实例波 1 按项目分键
    pub guards: Arc<Mutex<std::collections::HashMap<String, bg_process::Guard>>>,
}

pub mod bootstrap;
pub mod pump;
pub mod shutdown;
pub mod traylink;
