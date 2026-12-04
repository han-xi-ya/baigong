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

    /// **Detached 变体(TASKS-PIIK.md §2 #11 的真执行面)**:同一
    /// `CreateJobObjectW` + `SetInformationJobObject(JobObjectExtendedLimitInformation)`,
    /// 但 `LimitFlags` **不置** `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` —— 宿主关句柄/退出
    /// 不再带走进程树。出处 hanxi `platform/windows/job.go:24-48`(变体 A)与
    /// `piik/instance/instance.go:369-374` + `job.go:107-135`(变体 B:hanxi 在 Assign 后
    /// `SetAllowKillOnClose(false)` 用 `LimitFlags=0` 重写;`job.go:106` 注释确认
    /// **对已 Assign 进程随时可改**,两法等效,百工在**创建时**直接不置位,
    /// 不留「创建→改写」之间的半开窗口)。
    /// 语义边界(hanxi `instance.go:370` 原注):只摘 KILL_ON_JOB_CLOSE 位,
    /// Quit/Stop 的 [`Job::terminate`] 整树兜底**仍在** —— detached ≠ 管不了。
    /// **授权闸**:是否允许构造本变体由 spec 位 `ProcessRule::detached_ok` 决定,
    /// 消费点在 `bg_process::guard::Guard::start`(该位为 false 时一律走
    /// [`Job::create_kill_on_close`],本构造器不配被服务型之外的路径调用)。
    #[cfg(windows)]
    pub fn create_detached() -> Result<Self> {
        use windows::core::PCWSTR;
        use windows::Win32::System::JobObjects::{
            CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject,
            JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        };

        unsafe {
            let h = CreateJobObjectW(None, PCWSTR::null()).map_err(|e| Error::Win32 {
                api: "CreateJobObjectW",
                code: e.code().0 as u32,
            })?;
            // LimitFlags=0:显式写「不置任何限额位」,与变体 A 只差 KILL_ON_JOB_CLOSE
            let info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            if let Err(e) = SetInformationJobObject(
                h,
                JobObjectExtendedLimitInformation,
                &info as *const _ as *const core::ffi::c_void,
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            ) {
                // SetInfo 失败即关句柄不泄漏(hanxi job.go:42-45 同款收口)
                let _ = windows::Win32::Foundation::CloseHandle(h);
                return Err(Error::Win32 {
                    api: "SetInformationJobObject(detached)",
                    code: e.code().0 as u32,
                });
            }
            Ok(Self {
                handle: OwnedHandle::from_raw(h.0 as isize),
            })
        }
    }

    #[cfg(not(windows))]
    pub fn create_detached() -> Result<Self> {
        Err(Error::NotWired {
            api: "CreateJobObjectW",
        })
    }

    /// 运行时改写 kill-on-close 位(hanxi `job.go:107-135` `SetAllowKillOnClose` 的
    /// 逐字对应:同一 `SetInformationJobObject` 重写 ExtendedLimitInformation,
    /// `job.go:106` 原注「对已 Assign 进程随时可改」)。给「随宿主退出」开关的
    /// 运行期翻转留口(方言/装配层消费;本轮无生产调用点,如实记账)。
    #[cfg(windows)]
    pub fn set_kill_on_close(&self, on: bool) -> Result<()> {
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::System::JobObjects::{
            JobObjectExtendedLimitInformation, SetInformationJobObject,
            JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        };

        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        if on {
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        }
        unsafe {
            SetInformationJobObject(
                HANDLE(self.handle.raw() as *mut core::ffi::c_void),
                JobObjectExtendedLimitInformation,
                &info as *const _ as *const core::ffi::c_void,
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
            .map_err(|e| Error::Win32 {
                api: "SetInformationJobObject(kill_on_close)",
                code: e.code().0 as u32,
            })
        }
    }

    #[cfg(not(windows))]
    pub fn set_kill_on_close(&self, _on: bool) -> Result<()> {
        Err(Error::NotWired {
            api: "SetInformationJobObject",
        })
    }

    /// 整树强杀(hanxi `job.go:100` `Terminate(handle, 1)`;消费点
    /// `piik/instance/instance.go:461-479` killSequence:`job.Terminate(1)` **优先**,
    /// 失败/无 Job 才按自有句柄 `h.Kill()` 兜底,**绝不按端口/名字杀**)。
    /// Detached 作业没有 close 引爆机制,强杀通道只有这条 —— 变体 A 下它与
    /// 关句柄等效,用于「关句柄前先把树钉死」的确定性收口。exit_code=1 同 hanxi。
    #[cfg(windows)]
    pub fn terminate(&self, exit_code: u32) -> Result<()> {
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::System::JobObjects::TerminateJobObject;

        unsafe {
            TerminateJobObject(
                HANDLE(self.handle.raw() as *mut core::ffi::c_void),
                exit_code,
            )
            .map_err(|e| Error::Win32 {
                api: "TerminateJobObject",
                code: e.code().0 as u32,
            })
        }
    }

    #[cfg(not(windows))]
    pub fn terminate(&self, _exit_code: u32) -> Result<()> {
        Err(Error::NotWired {
            api: "TerminateJobObject",
        })
    }
}

/// 限额位按需开(优先级/内存顶;骨架只保证 API 形状)。
#[derive(Debug, Default, Clone, Copy)]
pub struct JobLimits {
    pub kill_on_close: bool,
    pub limit_ui: bool,
    pub memory_limit_mb: Option<u64>,
}
