//! 提权通道(ShellExecuteW "runas")——QuirkBitset::ELEVATE 模块的执行侧。

use std::path::Path;

use crate::{Error, Result};

/// 以管理员身份启动;返回是否走了 UAC(被拒则 Err)。
pub fn run_elevated(_exe: &Path, _args: &[&str]) -> Result<()> {
    Err(Error::NotWired {
        api: "ShellExecuteW(runas)",
    })
}

pub fn is_elevated() -> Result<bool> {
    Err(Error::NotWired {
        api: "GetTokenInformation",
    })
}
