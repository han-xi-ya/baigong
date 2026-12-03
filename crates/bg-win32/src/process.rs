//! CreateProcess 封装 —— 一切托管进程的统一入口。

use std::path::{Path, PathBuf};

use crate::{Error, OwnedHandle, Result};

#[derive(Debug)]
pub struct Spawned {
    pub pid: u32,
    pub process: OwnedHandle,
    /// 主线程句柄(suspend_for_job 流程需要 Resume;非挂起路径也保留,语义一致)
    pub thread: OwnedHandle,
}

#[derive(Debug, Default, Clone)]
pub struct SpawnOptions {
    pub working_dir: Option<PathBuf>,
    pub args: Vec<String>,
    /// CREATE_SUSPENDED → Job::assign → resume(S4 流程)
    pub suspend_for_job: bool,
    /// CREATE_NEW_PROCESS_GROUP(信使/日志场景隔离 Ctrl+C 广播)
    pub new_group: bool,
}

pub fn resume(thread: &OwnedHandle) -> Result<()> {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::System::Threading::ResumeThread;
        let n = unsafe { ResumeThread(HANDLE(thread.raw() as *mut core::ffi::c_void)) };
        if n == u32::MAX {
            return Err(Error::Win32 {
                api: "ResumeThread",
                code: crate::last_error(),
            });
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = thread;
        Err(Error::NotWired {
            api: "ResumeThread",
        })
    }
}

pub fn wait_exit(process: &OwnedHandle, timeout_ms: u32) -> Result<Option<u32>> {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
        use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
        let h = HANDLE(process.raw() as *mut core::ffi::c_void);
        let wait = unsafe { WaitForSingleObject(h, timeout_ms) };
        if wait != WAIT_OBJECT_0 {
            return Ok(None); // 超时未退
        }
        let mut code = 0u32;
        unsafe {
            GetExitCodeProcess(h, &mut code).map_err(|e| Error::Win32 {
                api: "GetExitCodeProcess",
                code: e.code().0 as u32,
            })?;
        }
        Ok(Some(code))
    }
    #[cfg(not(windows))]
    {
        let _ = (process, timeout_ms);
        Err(Error::NotWired {
            api: "WaitForSingleObject",
        })
    }
}

/// 兜底杀(JobObject kill-on-close 是主路径;这里覆盖无作业场景)。
pub fn terminate(process: &OwnedHandle, code: u32) -> Result<()> {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::System::Threading::TerminateProcess;
        unsafe {
            TerminateProcess(HANDLE(process.raw() as *mut core::ffi::c_void), code).map_err(|e| {
                Error::Win32 {
                    api: "TerminateProcess",
                    code: e.code().0 as u32,
                }
            })
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (process, code);
        Err(Error::NotWired {
            api: "TerminateProcess",
        })
    }
}

/// CREATE_NO_WINDOW 恒定(托管工具不闪黑框);宽字符组装命令行。
#[cfg(windows)]
pub fn spawn(exe: &Path, opts: &SpawnOptions) -> Result<Spawned> {
    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::System::Threading::{
        CreateProcessW, PROCESS_CREATION_FLAGS, PROCESS_INFORMATION, STARTUPINFOW,
    };

    let mut cmd = String::new();
    quote_arg(&mut cmd, &exe.to_string_lossy());
    for a in &opts.args {
        cmd.push(' ');
        quote_arg(&mut cmd, a);
    }
    let mut cmd_w = crate::utf16(&cmd);
    let dir_w = opts
        .working_dir
        .as_ref()
        .map(|d| crate::utf16(&d.to_string_lossy()));

    let si = STARTUPINFOW {
        cb: std::mem::size_of::<STARTUPINFOW>() as u32,
        ..Default::default()
    };
    let mut pi = PROCESS_INFORMATION::default();
    // 0x0800_0000 CREATE_NO_WINDOW;0x4 CREATE_SUSPENDED;0x200 NEW_PROCESS_GROUP
    let mut flags = 0x0800_0000u32;
    if opts.suspend_for_job {
        flags |= 0x0000_0004;
    }
    if opts.new_group {
        flags |= 0x0000_0200;
    }

    unsafe {
        CreateProcessW(
            PCWSTR::null(),
            Some(PWSTR(cmd_w.as_mut_ptr())),
            None,
            None,
            false,
            PROCESS_CREATION_FLAGS(flags),
            None,
            PCWSTR(dir_w.as_ref().map_or(std::ptr::null(), |w| w.as_ptr())),
            &si,
            &mut pi,
        )
        .map_err(|e| Error::Win32 {
            api: "CreateProcessW",
            code: e.code().0 as u32,
        })?;
    }
    Ok(Spawned {
        pid: pi.dwProcessId,
        process: OwnedHandle::from_raw(pi.hProcess.0 as isize),
        thread: OwnedHandle::from_raw(pi.hThread.0 as isize),
    })
}

#[cfg(not(windows))]
pub fn spawn(_exe: &Path, _opts: &SpawnOptions) -> Result<Spawned> {
    Err(Error::NotWired {
        api: "CreateProcessW",
    })
}

/// MSVCRT argv 引号规则:含空格/引号/制表才包引号;内部 `"` 前反斜杠翻倍再转义,
/// 结尾反斜杠翻倍(防止 `"...\\"` 把闭合引号吃掉)。
fn quote_arg(out: &mut String, s: &str) {
    if !s.is_empty() && !s.chars().any(|c| matches!(c, ' ' | '"' | '\t')) {
        out.push_str(s);
        return;
    }
    out.push('"');
    let mut backslashes = 0usize;
    for c in s.chars() {
        match c {
            '\\' => {
                backslashes += 1;
                out.push(c);
            }
            '"' => {
                out.push_str(&"\\".repeat(backslashes + 1));
                out.push(c);
                backslashes = 0;
            }
            _ => {
                out.push_str(&"\\".repeat(backslashes));
                backslashes = 0;
                out.push(c);
            }
        }
    }
    out.push_str(&"\\".repeat(backslashes * 2));
    out.push('"');
}

/// 按进程名(小写比较)枚举存活 PID —— 探活/外部实例分档的唯一口径
/// (hanxi airsnip/litemonitor/snipaste 同策略:OpenMutex 放行与否无实证,弃)。
#[cfg(windows)]
pub fn pids_by_name(exe_name: &str) -> Vec<u32> {
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };

    let want = exe_name.to_lowercase();
    let mut out = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return out;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snap, &mut entry).is_ok() {
            loop {
                let end = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(0);
                let n = String::from_utf16_lossy(&entry.szExeFile[..end]);
                if n.to_lowercase() == want {
                    out.push(entry.th32ProcessID);
                }
                if Process32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = windows::Win32::Foundation::CloseHandle(snap);
    }
    out
}

#[cfg(not(windows))]
pub fn pids_by_name(_exe_name: &str) -> Vec<u32> {
    Vec::new()
}

/// 进程是否存活(自身 Job 内退出码查询的通用版)。
#[cfg(windows)]
pub fn is_alive(pid: u32) -> bool {
    use std::ffi::c_void;
    const SYNCHRONIZE: u32 = 0x0010_0000;
    const PROCESS_QUERY_LIMITED: u32 = 0x1000;
    unsafe extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
        fn GetExitCodeProcess(h: *mut c_void, code: *mut u32) -> i32;
        fn CloseHandle(h: *mut c_void) -> i32;
    }
    const STILL_ACTIVE: u32 = 259;
    unsafe {
        let h = OpenProcess(SYNCHRONIZE | PROCESS_QUERY_LIMITED, 0, pid);
        if h.is_null() {
            return false;
        }
        let mut code = 0u32;
        let ok = GetExitCodeProcess(h, &mut code) != 0 && code == STILL_ACTIVE;
        CloseHandle(h);
        ok
    }
}

#[cfg(not(windows))]
pub fn is_alive(_pid: u32) -> bool {
    false
}
