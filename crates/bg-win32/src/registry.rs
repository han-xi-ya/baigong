//! 注册表(translucenttb 任务栏状态、开机自启 Run 键)。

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

/// 开机自启(Run 键)统一入口 —— bg-app 设置页的唯一触点。
pub fn set_autostart(_enabled: bool, _exe: &PathBuf) -> Result<()> {
    Err(Error::NotWired {
        api: "RegSetValueExW(Run)",
    })
}
