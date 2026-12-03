//! JobObject —— 托管引擎的进程树兜底(SPIKE S4 落点)。
//! 语义目标 1:1 对齐 hanxi instance.Engine:杀父杀全树、退出清孤儿。

use crate::{Error, OwnedHandle, Result};

/// KILL_ON_JOB_CLOSE 作业;子进程一律 assign,句柄关闭即全树终结。
pub struct Job {
    handle: OwnedHandle,
}

// Job 句柄可跨线程(限额在用法上约束)。
unsafe impl Send for Job {}
unsafe impl Sync for Job {}

impl Job {
    /// 匿名作业(跨进程协调不需要名字;UI 限制位关闭,后台进程可弹窗)。
    #[cfg(windows)]
    pub fn create_kill_on_close() -> Result<Self> {
        use windows::core::PCWSTR;
        use windows::Win32::System::JobObjects::{
            CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject,
            JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        };

        unsafe {
            let h = CreateJobObjectW(None, PCWSTR::null()).map_err(|e| Error::Win32 {
                api: "CreateJobObjectW",
                code: e.code().0 as u32,
            })?;
            let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(
                h,
                JobObjectExtendedLimitInformation,
                &info as *const _ as *const core::ffi::c_void,
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
            .map_err(|e| {
                let _ = windows::Win32::Foundation::CloseHandle(h);
                Error::Win32 {
                    api: "SetInformationJobObject",
                    code: e.code().0 as u32,
                }
            })?;
            Ok(Self {
                handle: OwnedHandle::from_raw(h.0 as isize),
            })
        }
    }

    #[cfg(not(windows))]
    pub fn create_kill_on_close() -> Result<Self> {
        Err(Error::NotWired {
            api: "CreateJobObjectW",
        })
    }

    /// 把进程挂进作业(CreateProcess 后、ResumeThread 前,防逃逸窗口)。
    #[cfg(windows)]
    pub fn assign(&self, process: isize) -> Result<()> {
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::System::JobObjects::AssignProcessToJobObject;

        unsafe {
            AssignProcessToJobObject(
                HANDLE(self.handle.raw() as *mut core::ffi::c_void),
                HANDLE(process as *mut core::ffi::c_void),
            )
            .map_err(|e| Error::Win32 {
                api: "AssignProcessToJobObject",
                code: e.code().0 as u32,
            })
        }
    }

    #[cfg(not(windows))]
    pub fn assign(&self, _process: isize) -> Result<()> {
        Err(Error::NotWired {
            api: "AssignProcessToJobObject",
        })
    }

    /// 作业内活跃进程数(S4 验证 + Guard 探活参考)。
    #[cfg(windows)]
    pub fn active_processes(&self) -> u32 {
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::System::JobObjects::{
            JobObjectBasicAccountingInformation, QueryInformationJobObject,
            JOBOBJECT_BASIC_ACCOUNTING_INFORMATION,
        };

        unsafe {
            let mut info = JOBOBJECT_BASIC_ACCOUNTING_INFORMATION::default();
            let ok = QueryInformationJobObject(
                Some(HANDLE(self.handle.raw() as *mut core::ffi::c_void)),
                JobObjectBasicAccountingInformation,
                &mut info as *mut _ as *mut core::ffi::c_void,
                std::mem::size_of_val(&info) as u32,
                None,
            );
            if ok.is_ok() {
                info.ActiveProcesses
            } else {
                0
            }
        }
    }

    #[cfg(not(windows))]
    pub fn active_processes(&self) -> u32 {
        0
    }
}

/// 限额位按需开(优先级/内存顶;骨架只保证 API 形状)。
#[derive(Debug, Default, Clone, Copy)]
pub struct JobLimits {
    pub kill_on_close: bool,
    pub limit_ui: bool,
    pub memory_limit_mb: Option<u64>,
}
