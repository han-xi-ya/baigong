//! CreateProcess 封装 —— 一切托管进程的统一入口。

use std::path::{Path, PathBuf};

use crate::{Error, OwnedHandle, Result};

#[derive(Debug)]
pub struct Spawned {
    pub pid: u32,
    pub process: OwnedHandle,
    /// 主线程句柄(suspend_for_job 流程需要 Resume;非挂起路径也保留,语义一致)
    pub thread: OwnedHandle,
    /// `SpawnOptions::with_stdio` 时的父用三端(跨代持有:spawn 建、
    /// Quit/Stop/收口时关;新代必须用新管道,不得续用旧管 —— TASKS-PIIK §2 #1,
    /// hanxi 靠「上一代 Wait 收口才许新代」保证 `instance.go:307-309`,百工在
    /// `bg_process::guard::Guard::start` 的换代收口处执行同款)
    pub stdio: Option<crate::spawn::StdioChannel>,
}

#[derive(Debug, Default, Clone)]
pub struct SpawnOptions {
    pub working_dir: Option<PathBuf>,
    pub args: Vec<String>,
    /// CREATE_SUSPENDED → Job::assign → resume(S4 流程)
    pub suspend_for_job: bool,
    /// CREATE_NEW_PROCESS_GROUP(信使/日志场景隔离 Ctrl+C 广播)
    pub new_group: bool,
    /// **追加式**环境变量:继承现环境,本表逐项叠后(同名键后值赢)。
    /// 逐字对齐 hanxi `packages/go/supervisor/proc.go:45` 的
    /// `cmd.Env = append(os.Environ(), spec.Env...)`;空 = 不建块、原样继承(现状)。
    /// 消费点 = [`crate::spawn::env_block`];spec 侧声明位 `ProcessRule::env`。
    pub env: Vec<(String, String)>,
    /// `STARTF_USESHOWWINDOW` + `wShowWindow=SW_HIDE`(Go `HideWindow:true` 的翻译,
    /// `exec_windows.go:466-469`)。**必须与 CREATE_NO_WINDOW 双设**:单设一个仍闪黑框
    /// (hanxi `piik/instance/child_windows.go:17-21` 双设 + TROUBLESHOOTING #131
    /// 引用 elevate_windows.go:42 实测)。CREATE_NO_WINDOW 侧是本函数恒定旗,
    /// spec 对应位见 `ProcessRule::spawn_flags`(bg-process 负责映射 HIDE_WINDOW)。
    pub hide_window: bool,
    /// 建匿名 stdio 三管道并接线 STARTUPINFO(继承面用
    /// `_PROC_THREAD_ATTRIBUTE_HANDLE_LIST` 白名单收紧到恰好三个子端 dup;
    /// 时序 = CreateProcessW **之前**建好接完,见 [`crate::spawn`] 头注)。
    /// 父用端随 [`Spawned::stdio`] 返回,跨代持有。
    pub with_stdio: bool,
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
/// 服务型扩展(TASKS-PIIK §2 #1/#4/#5/#12):`with_stdio` 走 STARTUPINFOEXW +
/// 句柄白名单、`env` 追加式环境块、`hide_window` 双旗之 STARTF 侧。
/// 时序结论:**管道在 CreateProcessW 之前建好并接完**(标准句柄在进程对象创建
/// 瞬间接线,suspend 只冻结主线程不影响句柄表);CREATE_SUSPENDED 的既有
/// S4 流程(assign→resume)语义不变。
#[cfg(windows)]
pub fn spawn(exe: &Path, opts: &SpawnOptions) -> Result<Spawned> {
    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::Threading::{
        CreateProcessW, EXTENDED_STARTUPINFO_PRESENT, LPPROC_THREAD_ATTRIBUTE_LIST,
        PROCESS_CREATION_FLAGS, PROCESS_INFORMATION, STARTF_USESHOWWINDOW, STARTF_USESTDHANDLES,
        STARTUPINFOEXW, STARTUPINFOW,
    };
    use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;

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
    // 空 env = 不建块、原样继承(现状零开销);非空 = 追加式(见 spawn::env_block)
    let env_w = if opts.env.is_empty() {
        None
    } else {
        Some(crate::spawn::env_block(&opts.env))
    };

    // ── 管道必须先于 CreateProcessW 建好并接完(spawn.rs 头注的时序结论)──
    let (mut child_ends, parent_stdio) = if opts.with_stdio {
        let (ends, ch) = crate::spawn::make_stdio()?;
        (Some(ends), Some(ch))
    } else {
        (None, None)
    };

    let mut sei = STARTUPINFOEXW {
        StartupInfo: STARTUPINFOW {
            // cb 的口径(本轮 0x80070057/ERROR_INVALID_PARAMETER 的定因,真靶实测):
            // 挂 EXTENDED_STARTUPINFO_PRESENT 时,内层 STARTUPINFO.cb **必须报
            // STARTUPINFOEXW 的大小**(MSDN CreateProcessW);不挂时仍是
            // sizeof(STARTUPINFOW)。下面在定完 flags 后按同一判据一次性写死,
            // 两处不许各说各话。Go 手设 STARTUPINFOEXW 时同样按 EXW 填 cb。
            cb: 0,
            ..Default::default()
        },
        lpAttributeList: LPPROC_THREAD_ATTRIBUTE_LIST(std::ptr::null_mut()),
    };
    if opts.hide_window {
        // STARTF_USESHOWWINDOW+SW_HIDE 来自 Go `HideWindow:true` 的翻译
        // (exec_windows.go:466-469);与恒定 CREATE_NO_WINDOW 双设,理由见
        // SpawnOptions::hide_window 注释(hanxi child_windows.go:17-21)。
        sei.StartupInfo.dwFlags |= STARTF_USESHOWWINDOW;
        sei.StartupInfo.wShowWindow = SW_HIDE.0 as u16;
    }

    // 继承白名单属性列表(句柄数 = 恰好三个子端 dup):**生命周期钉在 Drop 上**
    // (AttrList 文档:Go exec_windows.go:482-499 自动建/自动删的 Rust 手写等价,
    // 早退路径不再需要布尔账;Delete 必在 CreateProcessW 返回后 → attrs 在函数尾 drop)
    let mut attrs: Option<crate::spawn::AttrList> = None;
    if let Some(ends) = &child_ends {
        sei.StartupInfo.hStdInput = HANDLE(ends.stdin.raw() as *mut core::ffi::c_void);
        sei.StartupInfo.hStdOutput = HANDLE(ends.stdout.raw() as *mut core::ffi::c_void);
        sei.StartupInfo.hStdError = HANDLE(ends.stderr.raw() as *mut core::ffi::c_void);
        // STARTF_USESTDHANDLES:Go 恒置(exec_windows.go:465-466),百工接线 stdio 时恒置
        sei.StartupInfo.dwFlags |= STARTF_USESTDHANDLES;

        let mut a = crate::spawn::AttrList::init(1)?;
        // 不带白名单的 bInheritHandles=TRUE 会把父进程全部可继承句柄泄给托管进程
        let handles = [
            HANDLE(ends.stdin.raw() as *mut core::ffi::c_void),
            HANDLE(ends.stdout.raw() as *mut core::ffi::c_void),
            HANDLE(ends.stderr.raw() as *mut core::ffi::c_void),
        ];
        a.update_handle_list(&handles)?; // Err 时 a drop→Delete,管道随 child_ends drop
        sei.lpAttributeList = a.list();
        attrs = Some(a);
    }

    // 0x0800_0000 CREATE_NO_WINDOW;0x4 CREATE_SUSPENDED;0x200 NEW_PROCESS_GROUP
    let mut flags = 0x0800_0000u32;
    if opts.suspend_for_job {
        flags |= 0x0000_0004;
    }
    if opts.new_group {
        flags |= 0x0000_0200;
    }
    if env_w.is_some() {
        // **CREATE_UNICODE_ENVIRONMENT(0x400)是环境块 legibility 的门票**(真靶定因,
        // 本轮 ERROR_INVALID_PARAMETER 的正主):不置此位时内核把 lpEnvironment 按
        // **ANSI** 解释 —— UTF-16 块被读成「B\0G\0P\0…」的碎条目,直接 87。
        // Go 同款:`syscall/exec_windows.go` 在 attr.Env 非空时恒 OR CREATE_UNICODE_ENVIRONMENT;
        // std::process::Command 亦然(对照实验:同形块 std 成、缺位 raw 败)。
        flags |= 0x0000_0400;
    }
    if child_ends.is_some() {
        // 使用 STARTUPINFOEXW(lpAttributeList)的门票
        flags |= EXTENDED_STARTUPINFO_PRESENT.0;
        // cb 与门票同一判据:挂 EXTENDED 时必须报 STARTUPINFOEXW 的大小(本轮
        // 0x80070057 定因);不挂时维持 sizeof(STARTUPINFOW) —— 一处判据两处消费,
        // 都从 child_ends.is_some() 派生,不存在各说各话的机会
        sei.StartupInfo.cb = std::mem::size_of::<STARTUPINFOEXW>() as u32;
    } else {
        sei.StartupInfo.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
    }

    let mut pi = PROCESS_INFORMATION::default();
    let spawn_result = unsafe {
        CreateProcessW(
            PCWSTR::null(),
            Some(PWSTR(cmd_w.as_mut_ptr())),
            None,
            None,
            // 有 stdio:TRUE 但继承面被白名单收紧到三个子端 dup;
            // 无 stdio:维持现状 FALSE(不继承任何父句柄)
            child_ends.is_some(),
            PROCESS_CREATION_FLAGS(flags),
            env_w
                .as_ref()
                .map(|b| b.as_ptr() as *const core::ffi::c_void),
            PCWSTR(dir_w.as_ref().map_or(std::ptr::null(), |w| w.as_ptr())),
            &sei.StartupInfo,
            &mut pi,
        )
    };
    // CreateProcessW 已同步消费属性列表(子进程侧拷贝完成)→ 此处为 attrs 唯一真实
    // 释放点;管道等父侧句柄随后统一收
    drop(attrs);
    // **父侧子端原句柄立即关**(成败皆关;Go:StartProcess defer 关 dup、
    // Cmd.Start defer closeDescriptors 关原件)。不关的后果见 spawn.rs 头注:
    // 读泵永等不到 EOF、stdin 读端旁路泄漏。
    if let Some(ends) = child_ends.as_mut() {
        ends.close_all();
    }
    spawn_result.map_err(|e| Error::Win32 {
        api: "CreateProcessW",
        code: e.code().0 as u32,
    })?;

    Ok(Spawned {
        pid: pi.dwProcessId,
        process: OwnedHandle::from_raw(pi.hProcess.0 as isize),
        thread: OwnedHandle::from_raw(pi.hThread.0 as isize),
        stdio: parent_stdio,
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

/// 按进程名(小写比较)枚举**在场** PID —— 探活/外部实例分档的唯一口径
/// (hanxi airsnip/litemonitor/snipaste 同策略:OpenMutex 放行与否无实证,弃;
/// 外部实例感知基准 hanxi flclash instance/instance.go:16-26、275-292,
/// 即用 CreateToolhelp32Snapshot 按名枚举)。
/// **纪律(hanxi TROUBLESHOOTING.md:1925 #148)**:本函数的结果只用于"感知外部在场",
/// 绝不拿去做终止/关窗的目标集 —— 名字相同的用户自启实例不是百工的孩子;
/// 强杀只走 Job 里的自有 pid(bg-process::Guard::kill_tree),WM_CLOSE 只投 `wpid == 自有 pid`
/// (bg-win32::window::graceful_close_by_pid),external 态 Quit 不越权(hanxi instance.go:163-179)。
///
/// **名单是存活复核后的(百工新增,2026-12-04 真机回归逼出来的)**:
/// "快照命中"不等于"进程在场",两条独立理由(本机实测,`crates/bg-win32/tests/dead_pid_not_listed.rs`):
/// 1. 快照是**取到即定格的副本**,全表枚举要几毫秒 —— 函数返回的名单天然是"几毫秒前的世界";
///    PowerShell P/Invoke 采样就抓到过一轮"裸快照列出该 pid,而紧接着 `OpenProcess`
///    读到的已是真实退出码"(枚举期间它退完了)。
/// 2. **终结过程中** `OpenProcess` 先失败(实测 err=87)而进程表项未必已摘 ——
///    `is_alive` 走的正是 `OpenProcess`,于是同一毫秒内可以说"已不在场",而名单还说"在"。
///    反向也量过:薄进程(自然退出 / 挂起态 `TerminateProcess` / 16 进程同批被作业带走,
///    合计约 400 轮 µs~5ms 粒度采样)在 `is_alive` 翻否后的下一张快照里就不再列出,
///    即本机**没有**"死后长期挂在表上"的残影;窗口只活在终结过程中,进程越厚越宽
///    (airsnip 是 GUI 多线程,正好是最宽那一档)。
///
/// 故逐个候选过 [`liveness`] 复核:确定已退 → 剔除;确定在场 → 保留;
/// **判不了(ERROR_ACCESS_DENIED,受保护/更高完整性级别进程)→ 保守保留**,理由是
/// 漏报外部实例的代价(重复 spawn、UI 把在跑的实例报成 stopped、卸载卫兵放行)
/// 远大于多留一条名单条目 —— 而假报"有外部实例在场"同样有害,所以"已退"必须剔干净。
/// hanxi 侧未做这层复核(`flclash/instance/probe_windows.go:23-40` FindPIDs 直接吐快照命中),
/// 它靠 100ms 轮询节奏 + "判外部接管前先等 500ms 让 Chromium helper 残影收敛"
/// (hanxi TROUBLESHOOTING.md #12 Recordly 条)用时间窗兜,赌的是没人拿刚退的自有 pid 当外部实例;
/// 百工这条判据必须当场成立:`Guard::probe` 在自有 pid 刚消失的那一刻就要查外部
/// (先清 `own_pid` 再 `find_external`),残影会直接被当成外部实例。**hanxi 未实现,百工新增:逐个存活复核。**
#[cfg(windows)]
pub fn pids_by_name(exe_name: &str) -> Vec<u32> {
    keep_present(&snapshot_pids_by_name(exe_name), liveness)
}

/// 按进程名(小写比较)吐**裸快照候选**,**不做存活复核** —— 只用于取证/归因。
/// 生产判据一律走 [`pids_by_name`]:裸候选里可能躺着"正在被终结"的 pid
/// (`OpenProcess` 已失败而进程表项还没摘),拿它当"在场"就是假状态。
/// 存在的理由:停实例后要把"快照列出但已不在场"与"真有一个活着的同名进程"分干净
/// (见 `crates/bg-process/tests/airsnip_real.rs` 打印的候选/名单对照 + [`parent_pid`] 归因)。
#[cfg(windows)]
pub fn snapshot_pids_by_name(exe_name: &str) -> Vec<u32> {
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };

    let want = exe_name.to_lowercase();
    let mut hits = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return Vec::new();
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
                    hits.push(entry.th32ProcessID);
                }
                if Process32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = windows::Win32::Foundation::CloseHandle(snap);
    }
    // 快照先取齐再逐个复核:复核要 OpenProcess,不能夹在枚举里(边遍历边开句柄只会拉长
    // 快照窗口,且 Process32Next 依赖同一 entry 缓冲)。
    keep_present(&hits, liveness)
}

/// 名单口径的**纯函数面**:候选 → 在场子集。剔除判据只有 [`Liveness::Gone`] 一档
/// (确定已退/已注销);[`Liveness::Unknown`](无权限,判不了)与
/// [`Liveness::Alive`] 一律保留 —— 见 [`pids_by_name`] 文档的理由。
/// 拆出来的理由:真机"已退出仍被快照列出"是毫秒级竞态(本机实测:薄进程在最后一个线程
/// 死亡时表项即摘,残影只在终结中的瞬间可见),拿它当断言前提会让用例看机器脸色;
/// 决策表用注入探针钉死(见 `tests::keep_present_drops_only_confirmed_exited`),
/// 端到端连通性由 `crates/bg-win32/tests/dead_pid_not_listed.rs` 覆盖。
#[cfg(windows)]
fn keep_present(candidates: &[u32], probe: impl Fn(u32) -> Liveness) -> Vec<u32> {
    candidates
        .iter()
        .copied()
        .filter(|&pid| !matches!(probe(pid), Liveness::Gone))
        .collect()
}

#[cfg(not(windows))]
pub fn pids_by_name(_exe_name: &str) -> Vec<u32> {
    Vec::new()
}

#[cfg(not(windows))]
pub fn snapshot_pids_by_name(_exe_name: &str) -> Vec<u32> {
    Vec::new()
}

/// 进程的直接父 pid(`PROCESSENTRY32W.th32ParentProcessID`)—— **残留归因面**:
/// 名单命中一个不在本 Job 里的同名 pid 时,靠它分清"我方实例的子孙(Job 该带走没带走)"
/// 与"机主自己开的实例(只感知、绝不动手)"。
/// **hanxi 未实现,百工新增**:hanxi 只在杀进程前比 pid+可执行路径+启动时间三指纹
/// (`cmd/hanxi/main.go:140-160` 一族),没有父链归因;百工要把"孤儿是谁家的"钉成证据,
/// 光有 pid 不够(见 `crates/bg-process/tests/airsnip_real.rs` 的残留判据)。
/// 返回 `None` = 快照里没有这个 pid(已注销/从没存在),**不等于"没有父"**
/// (pid 0 = System Idle Process 是在表上的,它的 ppid 才是真 0);
/// 父进程已退时 Win32 仍报原始 ppid(不重指向)—— 调用方按"归因线索"用,别当存在性判据。
#[cfg(windows)]
pub fn parent_pid(pid: u32) -> Option<u32> {
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return None;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut found = None;
        if Process32FirstW(snap, &mut entry).is_ok() {
            loop {
                if entry.th32ProcessID == pid {
                    found = Some(entry.th32ParentProcessID);
                    break;
                }
                if Process32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = windows::Win32::Foundation::CloseHandle(snap);
        found
    }
}

#[cfg(not(windows))]
pub fn parent_pid(_pid: u32) -> Option<u32> {
    None
}

/// 存活复核的三档结论:[`is_alive`] 与 [`pids_by_name`] 共用这一条判据源
/// (两处口径必须一致,否则"名单说在场、探活说已退"这种自相矛盾状态会直接进 UI)。
#[cfg(windows)]
pub(crate) enum Liveness {
    /// 在场:句柄打得开,退出码仍是 STILL_ACTIVE(259)
    Alive,
    /// 确定不在场:拿到真实退出码(已 ExitProcess),或 pid 已从内核进程表注销
    Gone,
    /// 判不了:`OpenProcess` 报 ERROR_ACCESS_DENIED(受保护进程/更高完整性级别),
    /// 或句柄有效但 `GetExitCodeProcess` 失败
    Unknown,
}

/// 判据 = `OpenProcess(SYNCHRONIZE|PROCESS_QUERY_LIMITED_INFORMATION)` +
/// `GetExitCodeProcess`(hanxi 未实现,百工新增:hanxi 只查一次句柄能不能开
/// `internal/platform/windows/process.go:68-70`、`elevate_windows.go:70` 的 SYNCHRONIZE,
/// 没有退出码档,故"能打开"与"已退出未注销"在它那儿同一档)。
/// 实测本机(2026-12-04):已退残影仍可 OpenProcess 成功并给出真实退出码 → [`Liveness::Gone`];
/// 对象注销后 OpenProcess 报 87(ERROR_INVALID_PARAMETER)→ 同样 [`Liveness::Gone`];
/// 无权限报 5 → [`Liveness::Unknown`]。
/// 已知误差:真实退出码恰为 259 的已退进程会落 [`Liveness::Alive`](与改造前
/// [`is_alive`] 同口径,不是新引入的洞;更准的"退出时刻非 0"判据见 [`start_time`] 的
/// [`StartTimeError::Exited`],但它要 PROCESS_QUERY_LIMITED 且对已注销 pid 无从区分权限档)。
#[cfg(windows)]
pub(crate) fn liveness(pid: u32) -> Liveness {
    use std::ffi::c_void;
    const SYNCHRONIZE: u32 = 0x0010_0000;
    const PROCESS_QUERY_LIMITED: u32 = 0x1000;
    const ERROR_ACCESS_DENIED: u32 = 5;
    const STILL_ACTIVE: u32 = 259;
    unsafe extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
        fn GetExitCodeProcess(h: *mut c_void, code: *mut u32) -> i32;
        fn CloseHandle(h: *mut c_void) -> i32;
    }
    unsafe {
        let h = OpenProcess(SYNCHRONIZE | PROCESS_QUERY_LIMITED, 0, pid);
        if h.is_null() {
            return if crate::last_error() == ERROR_ACCESS_DENIED {
                Liveness::Unknown
            } else {
                Liveness::Gone
            };
        }
        let mut code = 0u32;
        let out = if GetExitCodeProcess(h, &mut code) == 0 {
            Liveness::Unknown
        } else if code == STILL_ACTIVE {
            Liveness::Alive
        } else {
            Liveness::Gone
        };
        CloseHandle(h);
        out
    }
}

/// 进程是否存活(自身 Job 内退出码查询的通用版)。
/// 判不了(无权限)按"不算存活"处理 —— 这是本函数既有语义,原样保留:
/// 探活/优雅停都拿它当"我方能不能等到它退"的判据,保守报活会白耗宽限;
/// 名单口径要的是"别漏外部实例",故 [`pids_by_name`] 单独吃 [`Liveness`] 三档。
#[cfg(windows)]
pub fn is_alive(pid: u32) -> bool {
    matches!(liveness(pid), Liveness::Alive)
}

#[cfg(not(windows))]
pub fn is_alive(_pid: u32) -> bool {
    false
}

/// 取不到启动时刻的分类。**每一类都代表"没有数据"**,调用方(uptime 列)必须发 null,
/// 不得把任何一档当 0 处理。
#[derive(Debug, thiserror::Error)]
pub enum StartTimeError {
    /// 进程对象打不开:pid 不存在/已回收(hanxi 把它与"无权限"混成一档上抛,
    /// `internal/platform/windows/process.go:52-54` "调用方以 err!=nil 判已消失";
    /// **百工新增分档理由**:版本表要把"这个实例已经没了"与"权限不够看不见"分开报,
    /// 前者该收行、后者只是该列空着)
    #[error("pid {pid} 打不开(不存在或对象已回收): code={code:#010X}")]
    Open { pid: u32, code: u32 },
    /// 无权限(受保护进程/更高完整性级别):last error 5
    #[error("pid {pid} 无权限打开查询句柄: code={code:#010X}")]
    Denied { pid: u32, code: u32 },
    /// API 本身失败(句柄有效但 GetProcessTimes 等返回 FALSE)
    #[error("win32 {api} 失败: code={code:#010X}")]
    Api { api: &'static str, code: u32 },
    /// 进程已退:同一句柄的 ExitTime FILETIME 非 0(`cmd/hanxi/main.go:145-146` 取的
    /// 四值之一,hanxi 只读 creation 不读 exit;**百工新增**:拿它当"已退"判据,
    /// 比 `is_alive` 的 STILL_ACTIVE=259 猜退出码口径准(进程真退出码 259 时会误判在场))
    #[error("pid {pid} 已退出(退出时刻非 0)")]
    Exited { pid: u32 },
    /// 创建时刻不可折算(为 0,或早于 UNIX 纪元 —— 系统时钟异常)
    #[error("pid {pid} 的创建时刻不可用(FILETIME={raw:#018X})")]
    Clock { pid: u32, raw: u64 },
    /// 非 Windows 无此数据源
    #[error("bg-win32::start_time 仅 Windows 有数据源")]
    Unsupported,
}

/// 1601-01-01 → 1970-01-01 的 100ns 刻度差(hanxi 同值同注:
/// `cmd/hanxi/main.go:150` `const winEpochDiff = 116444736000000000`)。
#[cfg(windows)]
const WIN_EPOCH_DIFF_100NS: u64 = 116_444_736_000_000_000;

/// 进程启动时刻(§2.1 `uptime_secs` 的唯一系统数据源)。
///
/// 口径照 hanxi `internal/platform/windows/process.go:68-77`:
/// `OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION)` → `GetProcessTimes` 取 creation。
/// 只开查询句柄(不要 SYNCHRONIZE/VM_READ 等),故对普通用户态进程一律可用;
/// 受保护进程(防病毒/系统关键进程)按 [`StartTimeError::Denied`] 如实失败。
/// 额外读 exit 时刻判"已退"(hanxi 未用该出参,见 [`StartTimeError::Exited`])。
/// 句柄必收口:`process.go:72` 靠 defer,本仓无 defer 语义,手工 CloseHandle。
#[cfg(windows)]
pub fn start_time(pid: u32) -> std::result::Result<std::time::SystemTime, StartTimeError> {
    use std::ffi::c_void;
    use std::time::UNIX_EPOCH;
    const PROCESS_QUERY_LIMITED: u32 = 0x1000;
    const ERROR_ACCESS_DENIED: u32 = 5;
    unsafe extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
        /// FILETIME = 两个 u32 = 一个 100ns 刻度整数(`cmd/hanxi/main.go:151` 的 High<<32|Low)
        fn GetProcessTimes(
            h: *mut c_void,
            creation: *mut u64,
            exit: *mut u64,
            kernel: *mut u64,
            user: *mut u64,
        ) -> i32;
        fn CloseHandle(h: *mut c_void) -> i32;
    }
    let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED, 0, pid) };
    if h.is_null() {
        let code = crate::last_error();
        return Err(if code == ERROR_ACCESS_DENIED {
            StartTimeError::Denied { pid, code }
        } else {
            StartTimeError::Open { pid, code }
        });
    }
    // FILETIME 出参:creation/exit/kernel/user,前两个本函数要用,后两个按 API 要求给
    // 合法指针(传 null 会整调用失败)。
    let mut creation = 0u64;
    let mut exit = 0u64;
    let mut kernel = 0u64;
    let mut user = 0u64;
    let out = unsafe {
        let ok = GetProcessTimes(h, &mut creation, &mut exit, &mut kernel, &mut user);
        if ok == 0 {
            Err(StartTimeError::Api {
                api: "GetProcessTimes",
                code: crate::last_error(),
            })
        } else if exit != 0 {
            Err(StartTimeError::Exited { pid })
        } else if creation < WIN_EPOCH_DIFF_100NS {
            // 0 或早于 1970:不折算成"负运行时长",如实失败
            Err(StartTimeError::Clock { pid, raw: creation })
        } else {
            // 100ns 刻度 → UNIX 时刻;先取模再缩放:
            //   秒位 = delta / 1e7(u64),纳秒位 = (delta % 1e7) * 100 ∈ [0, 999_999_900)
            // 余数恒 < 1e7 ⇒ `as u32` 不可能截断(1e7 < u32::MAX),×100 后仍 < 1e9
            // = Duration 要求的 nanos 上界,故这里没有可失败路径,绝不 unwrap。
            // 时刻落在 SystemTime 域外(异常 FILETIME/公元 2106 后)走 Clock 档报
            // "不可折算",而不是 panic —— uptime 列拿不到就该 null。
            let delta = creation - WIN_EPOCH_DIFF_100NS;
            UNIX_EPOCH
                .checked_add(std::time::Duration::new(
                    delta / 10_000_000,
                    (delta % 10_000_000) as u32 * 100,
                ))
                .ok_or(StartTimeError::Clock { pid, raw: creation })
        }
    };
    unsafe {
        CloseHandle(h);
    }
    out
}

#[cfg(not(windows))]
pub fn start_time(_pid: u32) -> std::result::Result<std::time::SystemTime, StartTimeError> {
    Err(StartTimeError::Unsupported)
}

/// 进程快照的一行(裸候选,口径同 [`snapshot_pids_by_name`]):pid / 父 pid / 映像名。
/// **映像名来自 `PROCESSENTRY32W.szExeFile`,不是可执行路径** —— 它只有基名,
/// 且受保护进程也能读到(快照走内核进程表,不需要进程句柄),所以拒杀名单能提前说话。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcRow {
    pub pid: u32,
    pub ppid: u32,
    /// 小写基名(比较一律用它;原样基名见 [`ProcRow::name_raw`])
    pub name: String,
    pub name_raw: String,
}

/// 全表快照(**不做存活复核** —— 与 [`snapshot_pids_by_name`] 同为"候选生成器",
/// 在场判据一律 [`liveness`]/[`is_alive`] 那一档,档案 #29 纪律)。
/// 快照取到即定格:调用方拿它算"子进程清单"时,新 fork 的子孙可能不在表上,
/// 因此子孙清单是**下限**(汇报口径要写"截至探测时刻")。
/// 失败(几乎不可能:`CreateToolhelp32Snapshot` 对全表无权限要求)吐空表,
/// 调用方按"没看到子孙"处理,绝不据此推断"没有子孙在场"。
#[cfg(windows)]
pub fn snapshot_rows() -> Vec<ProcRow> {
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };

    let mut out = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return Vec::new();
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snap, &mut entry).is_ok() {
            loop {
                let end = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(0);
                let raw = String::from_utf16_lossy(&entry.szExeFile[..end]);
                out.push(ProcRow {
                    pid: entry.th32ProcessID,
                    ppid: entry.th32ParentProcessID,
                    name_raw: raw.clone(),
                    name: raw.to_lowercase(),
                });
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
pub fn snapshot_rows() -> Vec<ProcRow> {
    Vec::new()
}

/// 纯函数面:从快照行里挑 `pid` 的**直属**子行(顺序 = 快照顺序)。
/// 拆出来的理由:子孙判据要能用假表钉死(真机"父带子"的形态受被观察程序支配,
/// 拿它当断言前提等于看机器脸色,口径同 [`keep_present`])。
#[cfg(windows)]
pub(crate) fn children_of(rows: &[ProcRow], pid: u32) -> Vec<ProcRow> {
    rows.iter().filter(|r| r.ppid == pid).cloned().collect()
}

#[cfg(not(windows))]
pub(crate) fn children_of(rows: &[ProcRow], pid: u32) -> Vec<ProcRow> {
    let _ = (rows, pid);
    Vec::new()
}

/// 纯函数面:`pid` 的**全部子孙**(广度序,自带深度),防环 + 限深。
/// - 防环:已访问集合 + "父链上出现过自己即跳过"(`th32ParentProcessID` 在进程被
///   复用后可能指向自己的子孙,不设防就会死循环);
/// - 限深 [`MAX_DESCENDANT_DEPTH`]:正常软件栈不会这么深,踩到即说明表数据异常,
///   停下来比无限展开安全(子孙清单只用于"报告 + 显式整树入口",不是判据源);
/// - 返回 `(深度, 行)`,深度 1 = 直属子:整树结束要**自底向上**杀,否则中间层
///   的看门狗会把刚杀的叶子再拉起来。
pub(crate) const MAX_DESCENDANT_DEPTH: usize = 16;

/// 见 [`MAX_DESCENDANT_DEPTH`]。输入是裸快照行,输出按深度升序。
pub(crate) fn descendants_of(rows: &[ProcRow], pid: u32) -> Vec<(usize, ProcRow)> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    seen.insert(pid);
    let mut frontier: Vec<ProcRow> = vec![ProcRow {
        pid,
        ppid: u32::MAX,
        name: String::new(),
        name_raw: String::new(),
    }];
    let mut depth = 0usize;
    while !frontier.is_empty() && depth < MAX_DESCENDANT_DEPTH {
        depth += 1;
        let mut next = Vec::new();
        for parent in &frontier {
            for child in rows.iter().filter(|r| r.ppid == parent.pid) {
                // 同一个 pid 只收一次(环/重指向的兜底);自己绝不出现在自己子孙里
                if seen.insert(child.pid) {
                    next.push(child.clone());
                }
            }
        }
        out.extend(next.iter().map(|r| (depth, r.clone())));
        frontier = next;
    }
    out
}

/// `pid` 的直属子进程(已过 [`liveness`] 存活复核,返回 `(pid, 小写映像名)`)。
/// 只给直属层;全树见 [`terminate`](crate::terminate) 的整树入口。
/// **默认只报告、不结束**(外部实例的子孙同样不是百工有权顺手处理的)。
#[cfg(windows)]
pub fn child_pids(pid: u32) -> Vec<(u32, String)> {
    children_of(&snapshot_rows(), pid)
        .into_iter()
        .filter(|r| !matches!(liveness(r.pid), Liveness::Gone))
        .map(|r| (r.pid, r.name))
        .collect()
}

#[cfg(not(windows))]
pub fn child_pids(_pid: u32) -> Vec<(u32, String)> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **名单决策表**(2026-12-04 修 CreateToolhelp32Snapshot 残影洞时钉死):
    /// 只有"确定已退/已注销"(`Gone`)才剔除;`Alive` 与"判不了"(`Unknown`,无权限)都保留。
    /// 用注入探针而不是真进程:真机"已退出仍被快照列出"是毫秒级竞态(本机实测薄进程在
    /// 最后一个线程死透时即摘表项,残影只活在终结过程中),拿它当断言前提会让用例看机器脸色。
    #[cfg(windows)]
    #[test]
    fn keep_present_drops_only_confirmed_exited() {
        let cands = [100u32, 200, 300];
        assert_eq!(
            keep_present(&cands, |p| if p == 200 {
                Liveness::Gone
            } else {
                Liveness::Alive
            }),
            vec![100, 300],
            "已退出进程出现在名单里 = 快照残影洞复发"
        );
        assert_eq!(
            keep_present(&cands, |p| match p {
                100 => Liveness::Gone,
                200 => Liveness::Unknown,
                _ => Liveness::Alive,
            }),
            vec![200, 300],
            "判不了(无权限)的候选被剔除 = 漏报外部实例,代价比多留一条更大"
        );
        assert!(
            keep_present(&cands, |_| Liveness::Gone).is_empty(),
            "全是已退残影时必须吐空名单"
        );
        assert!(keep_present(&[], |_| Liveness::Alive).is_empty());
    }

    /// 正对照(真系统数据,不靠竞态):正在跑本测试的进程**必须**出现在自己 exe 名的名单里 ——
    /// 复核不许把活进程筛掉,否则"名单恒空"这种假绿能把上面的决策表白吃掉。
    #[cfg(windows)]
    #[test]
    fn pids_by_name_lists_self() {
        let exe = std::env::current_exe().expect("current_exe");
        let name = exe
            .file_name()
            .and_then(|s| s.to_str())
            .expect("exe 文件名");
        let me = std::process::id();
        assert!(
            pids_by_name(name).contains(&me),
            "自身 pid {me} 不在 {name} 名单里:存活复核误杀在场进程"
        );
        assert!(is_alive(me), "自身 pid 必在场");
    }

    /// 必不存在的 pid 一律 `Gone`(OpenProcess 打不开且非无权限),且不进任何名单。
    #[cfg(windows)]
    #[test]
    fn liveness_of_missing_pid_is_gone() {
        for pid in [0u32, u32::MAX] {
            assert!(
                matches!(liveness(pid), Liveness::Gone),
                "pid {pid} 不可能在场,应判 Gone(实测:注销后 OpenProcess 报 87)"
            );
        }
        assert!(pids_by_name("bg_no_such_exe_ever_running.exe").is_empty());
    }

    /// 父链归因面:跑着测试的自己必有父(cargo / shell 拉起的),且父 pid 非 0;
    /// 不在进程表上的 pid 必须 `None`(≠"没有父")。**注意 pid 0 = System Idle Process
    /// 本身就在快照里**,所以"取不到"只能是"表上没这个 pid",不能读成"父未知"。
    #[cfg(windows)]
    #[test]
    fn parent_pid_of_self_exists_and_of_missing_is_none() {
        let me = std::process::id();
        let ppid =
            parent_pid(me).unwrap_or_else(|| panic!("自身 pid {me} 必在快照里,父 pid 该取到"));
        assert_ne!(ppid, 0, "自身父 pid 不该为 0(测试进程总有一个拉起者)");
        assert!(is_alive(me));
        // u32::MAX 不可能是 pid(Windows pid 为 4 的倍数且远小于此)
        assert!(parent_pid(u32::MAX).is_none(), "pid 不在进程表里应判 None");
    }

    /// 自身 pid 必能取到启动时刻,且落在"过去但不荒谬"的区间。
    /// 零真 GUI、不起任何托管程序:只查正在跑测试的自己(GetProcessTimes)。
    #[cfg(windows)]
    #[test]
    fn start_time_of_self_is_sane() {
        use std::time::{Duration, SystemTime};
        let pid = std::process::id();
        let started =
            start_time(pid).unwrap_or_else(|e| panic!("自身 pid {pid} 必有启动时刻: {e}"));
        let ago = started
            .elapsed()
            .unwrap_or_else(|_| panic!("自身启动时刻不该在未来: {started:?}"));
        assert!(
            ago < Duration::from_secs(60 * 60 * 24 * 366),
            "运行时长异常:{ago:?}"
        );
        // 余量吸收测试进程与本机时钟粒度
        assert!(started <= SystemTime::now() + Duration::from_secs(2));
    }

    /// 失败路径用必不存在的 pid:Windows pid 恒为 4 的倍数,0 也不可 OpenProcess。
    #[cfg(windows)]
    #[test]
    fn start_time_of_missing_pid_is_explicit_error() {
        for pid in [0u32, u32::MAX] {
            match start_time(pid) {
                Err(e) => assert!(
                    matches!(
                        e,
                        StartTimeError::Open { .. } | StartTimeError::Denied { .. }
                    ),
                    "pid {pid} 该判「打不开/无权限」,实得 {e}"
                ),
                Ok(t) => panic!("pid {pid} 不存在却有启动时刻 {t:?}"),
            }
        }
    }

    #[cfg(not(windows))]
    #[test]
    fn start_time_is_unsupported_off_windows() {
        assert!(matches!(
            start_time(std::process::id()),
            Err(StartTimeError::Unsupported)
        ));
    }

    /// 子孙枚举的**纯函数面**:用假进程表钉死三条判据(真机的"父带子"形态由被观察
    /// 程序决定,拿它当断言前提等于看机器脸色;真机连通性在 `tests/terminate_engine.rs`)。
    #[test]
    fn children_of_and_descendants_of_walk_the_fake_table() {
        fn row(pid: u32, ppid: u32, name: &str) -> ProcRow {
            ProcRow {
                pid,
                ppid,
                name: name.to_lowercase(),
                name_raw: name.to_string(),
            }
        }
        // 树:100(root) → 200 → 300;100 另有直属子 201;400 是别人家的
        let rows = vec![
            row(100, 1, "root.exe"),
            row(200, 100, "mid.exe"),
            row(300, 200, "leaf.exe"),
            row(201, 100, "mid2.exe"),
            row(400, 200_000, "other.exe"),
        ];
        let kids: Vec<u32> = children_of(&rows, 100).iter().map(|r| r.pid).collect();
        assert_eq!(kids, vec![200, 201], "直属层只吃 ppid == 自己的行");
        let desc = descendants_of(&rows, 100);
        assert_eq!(
            desc.iter().map(|(d, r)| (*d, r.pid)).collect::<Vec<_>>(),
            vec![(1, 200), (1, 201), (2, 300)],
            "广度序 + 深度标注:整树入口要靠它自底向上排"
        );
        // 叶子没有子孙
        assert!(descendants_of(&rows, 300).is_empty());
        // 空表(快照失败/非 Windows)→ 空清单,不 panic
        assert!(descendants_of(&[], 100).is_empty());
        assert!(children_of(&[], 100).is_empty());
    }

    /// 防环:`th32ParentProcessID` 在 PID 复用后可能指回自己的子孙,不设防就是死循环。
    /// 同时钉"根自己绝不进自己的子孙清单"与深度上限。
    #[test]
    fn descendants_of_survives_cycles_and_depth_cap() {
        fn row(pid: u32, ppid: u32) -> ProcRow {
            ProcRow {
                pid,
                ppid,
                name: String::new(),
                name_raw: String::new(),
            }
        }
        // 200 的父是 100,而 100 的父又写成 200(表数据自相矛盾)
        let cyclic = vec![row(100, 200), row(200, 100), row(300, 200)];
        let desc = descendants_of(&cyclic, 100);
        assert!(
            !desc.iter().any(|(_, r)| r.pid == 100),
            "根出现在自己的子孙里 = 环没防住: {:?}",
            desc.iter().map(|(_, r)| r.pid).collect::<Vec<_>>()
        );
        assert_eq!(
            desc.iter().map(|(_, r)| r.pid).collect::<Vec<_>>(),
            vec![200, 300],
            "环上的其它节点仍按一层展开(200 的父指向根不算环)"
        );

        // 一条 30 层的长链:只收到深度上限为止,且绝不无限展开
        let mut chain: Vec<ProcRow> = Vec::new();
        for d in 0..30u32 {
            chain.push(ProcRow {
                pid: 1000 + d,
                ppid: if d == 0 { 100 } else { 999 + d },
                name: String::new(),
                name_raw: String::new(),
            });
        }
        let got = descendants_of(&chain, 100);
        assert_eq!(
            got.len(),
            MAX_DESCENDANT_DEPTH,
            "深度上限之外的行不许再展开"
        );
        assert_eq!(got.last().map(|(d, _)| *d), Some(MAX_DESCENDANT_DEPTH));
    }

    /// 真机连通性(只读,零副作用):正在跑测试的自己必有父,且不在自己的子孙表里。
    /// 快照失败/非 Windows 时只断言"不 panic"这一档(判据源在上面的假表里已经钉死)。
    #[cfg(windows)]
    #[test]
    fn snapshot_rows_and_child_pids_are_self_consistent() {
        let me = std::process::id();
        let rows = snapshot_rows();
        if rows.is_empty() {
            return; // 快照失败:纯函数面已钉死判据,这里不假装验过
        }
        let mine = rows.iter().find(|r| r.pid == me).expect("自己在进程表上");
        assert_ne!(mine.ppid, 0, "测试进程的父 pid 不该是 0");
        // 在场判据一致性:child_pids 吐的 pid 必同时在快照里(名单 ⊆ 快照,档案 #29)
        for (pid, _) in child_pids(mine.ppid) {
            assert!(
                rows.iter().any(|r| r.pid == pid),
                "child_pids 报了不在快照表上的 {pid} = 候选与判据又混源了"
            );
        }
        assert!(
            !descendants_of(&rows, me).iter().any(|(_, r)| r.pid == me),
            "自己不能是自己的子孙"
        );
    }
}
