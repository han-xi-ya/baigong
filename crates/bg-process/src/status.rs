//! 实例状态机(对外只暴露这几档,UI 徽标据此渲染)。

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lifecycle {
    /// 未安装
    Absent,
    /// 已安装未运行
    Stopped,
    /// 百工启动的,运行中
    Running,
    /// 用户自己启动的(external 分档):只唤不杀
    External,
    /// 探活中/状态未知(保守显示,不误判 Running)
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstanceState {
    pub lifecycle: Lifecycle,
    pub pid: Option<u32>,
    /// 探活时间戳(ms),UI 节流用
    pub checked_at_ms: u64,
    /// 窗口句柄缓存(0 = 无窗;isize 以跨平台骨架期兼容,win32 层转换)
    pub hwnd: Option<isize>,
}

impl Default for InstanceState {
    fn default() -> Self {
        Self {
            lifecycle: Lifecycle::Unknown,
            pid: None,
            checked_at_ms: 0,
            hwnd: None,
        }
    }
}
