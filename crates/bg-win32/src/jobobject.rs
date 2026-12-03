//! JobObject —— 托管引擎的进程树兜底(SPIKE S4 落点)。
//! 语义目标 1:1 对齐 hanxi instance.Engine:杀父杀全树、退出清孤儿。

use crate::{Error, OwnedHandle, Result};

/// KILL_ON_JOB_CLOSE 作业;子进程一律 assign,退出即全树终结。
pub struct Job {
    _handle: OwnedHandle,
}

impl Job {
    pub fn create_kill_on_close() -> Result<Self> {
        Err(Error::NotWired {
            api: "CreateJobObjectW",
        })
    }

    /// 把进程句柄挂进作业(CreateProcess 后、ResumeThread 前最稳,
    /// 或直接用 CREATE_SUSPENDED 流程,见 process::spawn)。
    pub fn assign(&self, _process: isize) -> Result<()> {
        Err(Error::NotWired {
            api: "AssignProcessToJobObject",
        })
    }

    /// 限额位(UI 限制/优先级)按需开。
    pub fn set_limits(&self, _bits: JobLimits) -> Result<()> {
        Err(Error::NotWired {
            api: "SetInformationJobObject",
        })
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub struct JobLimits {
    pub kill_on_close: bool,
    pub limit_ui: bool,
}
