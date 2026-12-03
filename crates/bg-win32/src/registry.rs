//! 注册表(translucenttb 任务栏状态、开机自启 Run 键;主题探测 system_uses_light_theme 已实装)。

use std::path::PathBuf;

use crate::{Error, Result};

#[derive(Debug, Clone, Copy)]
pub enum Hive {
    Hkcu,
    Hklm,
}

pub fn set_string(_hive: Hive, _subkey: &str, _value: &str, _data: &str) -> Result<()> {
    Err(Error::NotWired {
        api: "RegSetValueExW",
    })
}

pub fn get_string(_hive: Hive, _subkey: &str, _value: &str) -> Result<Option<String>> {
    Err(Error::NotWired {
        api: "RegGetValueW",
    })
}

pub fn delete_value(_hive: Hive, _subkey: &str, _value: &str) -> Result<()> {
    Err(Error::NotWired {
        api: "RegDeleteValueW",
    })
}

/// 系统应用主题探测:HKCU `Software\Microsoft\Windows\CurrentVersion\Themes\Personalize`
/// 的 DWORD 值 `AppsUseLightTheme`。`Some(true)`=浅色,`Some(false)`=深色,
/// `Ok(None)`=键或值不存在/路径不存在(调用方降级为浅色);非 Windows 恒 `Ok(None)`。
#[cfg(windows)]
pub fn system_uses_light_theme() -> Result<Option<bool>> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND};
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};

    let subkey = crate::utf16(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let value = crate::utf16("AppsUseLightTheme");
    let mut data: u32 = 0;
    let mut size = std::mem::size_of::<u32>() as u32;
    let err = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            PCWSTR(value.as_ptr()),
            RRF_RT_REG_DWORD,
            None,
            Some(std::ptr::addr_of_mut!(data) as *mut core::ffi::c_void),
            Some(std::ptr::addr_of_mut!(size)),
        )
    };
    // 键/路径/值不存在 = 语义上的"没配过",不是故障:#5 教训——返回值语义按实测不按 MSDN 直觉。
    if err == ERROR_FILE_NOT_FOUND || err == ERROR_PATH_NOT_FOUND {
        return Ok(None);
    }
    if err.is_err() {
        return Err(Error::Win32 {
            api: "RegGetValueW",
            code: err.0,
        });
    }
    Ok(Some(data != 0))
}

#[cfg(not(windows))]
pub fn system_uses_light_theme() -> Result<Option<bool>> {
    Ok(None)
}

/// 开机自启(Run 键)统一入口 —— bg-app 设置页的唯一触点。
pub fn set_autostart(_enabled: bool, _exe: &PathBuf) -> Result<()> {
    Err(Error::NotWired {
        api: "RegSetValueExW(Run)",
    })
}
