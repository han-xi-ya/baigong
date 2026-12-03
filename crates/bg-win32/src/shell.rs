//! ShellExecuteW 通道 ——「打开数据目录」类按钮:把路径交给外壳(资源管理器/文件关联)。

use std::path::Path;

use crate::{Error, Result};

/// 以默认动作打开文件/目录。
/// ShellExecuteW 返回 HINSTANCE,约定 ≤32 一律是失败码(SE_ERR_*),映射为
/// [`Error::Win32`]——绝不把失败谎报成 Ok。非 Windows 返回 [`Error::NotWired`]。
#[cfg(windows)]
pub fn open_path(path: &Path) -> Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let operation = crate::utf16("open");
    // Windows 路径原生就是 UTF-16:encode_wide 直通,不走 &str 有损转换。
    let target: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    let instance = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(operation.as_ptr()),
            PCWSTR(target.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    let code = instance.0 as isize;
    if code <= 32 {
        return Err(Error::Win32 {
            api: "ShellExecuteW",
            code: code as u32,
        });
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn open_path(_path: &Path) -> Result<()> {
    Err(Error::NotWired {
        api: "ShellExecuteW",
    })
}
