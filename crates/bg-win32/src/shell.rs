//! ShellExecuteW 通道 ——「打开数据目录/查看上游仓库」类按钮:把路径或 URL 交给外壳
//! (资源管理器/文件关联/默认浏览器)。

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

/// 用系统默认方式(通常是默认浏览器)打开 URL——「查看上游仓库」类按钮的通道。
/// 空串与内嵌 NUL 在进宽字符转换前就拒(内嵌 NUL 会被 PCWSTR 静默截断,
/// 把截剩的尾巴交给外壳是安全缺陷),映射为 [`Error::Encoding`];
/// 其余失败与 [`open_path`] 同口径:ShellExecuteW 返回 ≤32 = SE_ERR_*,
/// 映射 [`Error::Win32`],绝不谎报 Ok。非 Windows 返回 [`Error::NotWired`]。
#[cfg(windows)]
pub fn open_url(url: &str) -> Result<()> {
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    if url.is_empty() {
        return Err(Error::Encoding("open_url:URL 为空,未交给外壳".into()));
    }
    if url.contains('\0') {
        return Err(Error::Encoding(
            "open_url:URL 含内嵌 NUL,宽字符转换会静默截断".into(),
        ));
    }

    let operation = crate::utf16("open");
    // &str 走 utf16 辅助(代理对完整);上面已排除内嵌 NUL,截断风险不存在。
    let target = crate::utf16(url);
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
pub fn open_url(_url: &str) -> Result<()> {
    Err(Error::NotWired {
        api: "ShellExecuteW",
    })
}
