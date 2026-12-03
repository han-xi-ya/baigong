//! CreateProcess 封装 —— 一切托管进程的统一入口。

use std::path::{Path, PathBuf};

use crate::{Error, OwnedHandle, Result};

#[derive(Debug)]
pub struct Spawned {
    pub pid: u32,
    pub process: OwnedHandle,
    pub thread: OwnedHandle,
}

#[derive(Debug, Default, Clone)]
pub struct SpawnOptions {
    pub working_dir: Option<PathBuf>,
    pub args: Vec<String>,
    /// CREATE_SUSPENDED → assign 进 JobObject → Resume(防逃逸窗口)
    pub suspend_for_job: bool,
    pub detached: bool,
}

/// CREATE_NO_WINDOW 系语义由 flags 表达;宽字符转换在实现内。
pub fn spawn(_exe: &Path, _opts: &SpawnOptions) -> Result<Spawned> {
    Err(Error::NotWired {
        api: "CreateProcessW",
    })
}

pub fn wait_exit(_process: isize, _timeout_ms: u32) -> Result<Option<u32>> {
    Err(Error::NotWired {
        api: "WaitForSingleObject",
    })
}

pub fn kill_tree(_process: isize, _code: u32) -> Result<()> {
    // JobObject kill-on-close 是主路径;这里是无作业场景兜底
    Err(Error::NotWired {
        api: "TerminateProcess",
    })
}
