//! 窗口工具:唤窗(activate)、WM_COPYDATA 信使发送端。

use crate::{Error, Result};

pub const WM_COPYDATA: u32 = 0x004A;

/// 按类名找顶层窗口(唤窗第一跳;标题模糊匹配留给 bg-process)。
pub fn find_by_class(_class: &str) -> Result<Option<isize>> {
    Err(Error::NotWired {
        api: "FindWindowExW",
    })
}

/// ShowWindow(SW_RESTORE)+SetForegroundWindow+FlashWindow 组合。
pub fn activate(_hwnd: isize) -> Result<()> {
    Err(Error::NotWired {
        api: "SetForegroundWindow",
    })
}

/// WM_COPYDATA 发送(lpCopyData 为 UTF-16 载荷;协议结构见 bg-process::msghost)。
pub fn send_copydata(_hwnd: isize, _msg_id: usize, _payload_utf16: &str) -> Result<bool> {
    Err(Error::NotWired {
        api: "SendMessageW(WM_COPYDATA)",
    })
}
