//! 托盘(Shell_NotifyIcon)——波 0 接线。事件经 mpsc 回 bg-app。

use crate::error::Result;

#[derive(Debug)]
pub struct TraySpec {
    /// 主窗消息基址回调 WM_APP_BASE + id
    pub id: u32,
    pub tooltip: String,
    /// .ico/资源 id 由 bg-app 图标提取链给出(零入库红线继承)
    pub icon: TrayIconSource,
}

#[derive(Debug)]
pub enum TrayIconSource {
    /// 从 exe/ico 文件提取(运行时图标链)
    FromFile(std::path::PathBuf),
    /// 内嵌资源(随包 icon,≤2 件)
    Embedded(&'static str),
}

/// 注册托盘图标。消息(单击/双击/右菜单)投递回 `hwnd`。
pub fn add(_hwnd: isize, _spec: &TraySpec) -> Result<()> {
    Err(crate::Error::NotWired {
        api: "Shell_NotifyIconW(add)",
    })
}

pub fn set_tooltip(_spec: &TraySpec, _tip: &str) -> Result<()> {
    Err(crate::Error::NotWired {
        api: "Shell_NotifyIconW(modify)",
    })
}

pub fn remove(_id: u32) -> Result<()> {
    Err(crate::Error::NotWired {
        api: "Shell_NotifyIconW(delete)",
    })
}

/// 托盘右键菜单(TPM_RETURNCMD)→ 选中项 id。
pub fn show_menu(_hwnd: isize, _items: &[&str]) -> Result<Option<usize>> {
    Err(crate::Error::NotWired {
        api: "TrackPopupMenu",
    })
}
