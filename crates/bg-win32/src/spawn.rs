//! 服务型执行面(TASKS-PIIK.md §2 #1/#4/#5/#12):匿名 stdio 三管道、继承面收紧、
//! stdin 信令写口、追加式 env 块。CreateProcessW 接线本体在 [`crate::process::spawn`]。
//!
//! **为什么这一切必须手写**:hanxi 全程走 Go `os/exec`,这些动作由 Go syscall 层
//! 兜住(`syscall/exec_windows.go`:管道两端 `bInheritHandle=TRUE` 建、子端
//! `DuplicateHandle(bInheritHandle=TRUE)` 后进 STARTUPINFO、
//! `_PROC_THREAD_ATTRIBUTE_HANDLE_LIST` 白名单把继承面收紧到恰好三个 dup、
//! `Cmd.Start` 的 defer 立即关父侧子端原句柄 `closeDescriptors(c.childIOFiles)`;
//! `syscall_windows.go` 的 `Pipe()` = `CreatePipe(&r,&w,makeInheritSa(),0)`)。
//! hanxi 全仓 `CREATE_SUSPENDED` 零命中(取证 `agent://StdinPipeFacts`),它拿不到
//! suspend 窗口也不需要;百工是裸 CreateProcessW(CREATE_SUSPENDED→assign→resume),
//! **管道必须在 CreateProcessW 之前建好并接完** —— 标准句柄在进程对象创建瞬间接线,
//! suspend 只冻结主线程、不影响句柄表;错过 CreateProcessW 就再也接不上
//! (hanxi 侧的等价纪律是「StdinPipe 等须在 Start 前调用」`piik/instance/instance.go:164`)。

use crate::{Error, OwnedHandle, Result};

/// 父侧保留的 stdio 三端(跨代持有:spawn 建、Quit/Stop/收口时关)。
/// 子端句柄**不在这里** —— CreateProcessW 成功后立即在父进程关闭
/// (Go 同构动作 `exec.go:649-656` closeDescriptors;stdout/stderr 的写端副本
/// 不关,本进程的读泵**永远等不到 EOF**;stdin 读端不关则父侧多留一个
/// 「能读子进程输入」的旁路句柄,取证 `agent://StdinPipeFacts` §1「不关的后果」)。
#[derive(Debug)]
pub struct StdioChannel {
    stdin_w: Option<OwnedHandle>,
    stdout_r: Option<OwnedHandle>,
    stderr_r: Option<OwnedHandle>,
}

impl StdioChannel {
    /// stdin 写端是否还在(信令/EOF 通道可用)。
    pub fn stdin_open(&self) -> bool {
        self.stdin_w.is_some()
    }

    /// stdin 写端裸句柄(仅取证/诊断用;写入一律走 [`Self::write_newline`] 等封装)。
    pub fn stdin_raw(&self) -> Option<isize> {
        self.stdin_w.as_ref().map(|h| h.raw())
    }

    /// stdout 读端裸句柄(仅取证用)。
    pub fn stdout_raw(&self) -> Option<isize> {
        self.stdout_r.as_ref().map(|h| h.raw())
    }

    /// stderr 读端裸句柄(仅取证用)。
    pub fn stderr_raw(&self) -> Option<isize> {
        self.stderr_r.as_ref().map(|h| h.raw())
    }

    /// 向子进程 stdin **同步**写一个 `'\n'`(1 字节、无缓冲)。
    /// 形状逐字对齐 hanxi `piik/instance/instance.go:440` `w.Write([]byte{'\n'})`
    /// (Go `os.File.Write` = 一次 WriteFile(h,1)):不写 `\r`、不带缓冲层。
    /// 写失败(进程已亡/管道半断,典型 ERROR_BROKEN_PIPE=109)**不致命**——
    /// 调用方按 hanxi `instance.go:439` 注释落强杀兜底,这里只如实返回错误。
    #[cfg(windows)]
    pub fn write_newline(&self) -> Result<()> {
        self.write_stdin(b"\n")
    }

    #[cfg(not(windows))]
    pub fn write_newline(&self) -> Result<()> {
        Err(Error::NotWired {
            api: "WriteFile(stdin)",
        })
    }

    /// 同步写 stdin 任意字节块(信令面只有 `'\n'` 一档;此口留给方言自定义信令)。
    #[cfg(windows)]
    pub fn write_stdin(&self, bytes: &[u8]) -> Result<()> {
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::Storage::FileSystem::WriteFile;

        let Some(h) = &self.stdin_w else {
            return Err(Error::Win32 {
                api: "WriteFile(stdin)",
                code: 6, // ERROR_INVALID_HANDLE(句柄已关:代际收口后的迟到写)
            });
        };
        let mut written = 0u32;
        // windows 0.62 形状:WriteFile(HANDLE, Option<&[u8]>, Option<*mut u32>, Option<*mut OVERLAPPED>)
        let r = unsafe {
            WriteFile(
                HANDLE(h.raw() as *mut core::ffi::c_void),
                Some(bytes),
                Some(&mut written),
                None,
            )
        };
        match r {
            Ok(()) if written == bytes.len() as u32 => Ok(()),
            Ok(_) => Err(Error::Win32 {
                api: "WriteFile(stdin)",
                code: crate::last_error(),
            }),
            Err(e) => Err(Error::Win32 {
                api: "WriteFile(stdin)",
                code: e.code().0 as u32,
            }),
        }
    }

    #[cfg(not(windows))]
    pub fn write_stdin(&self, _bytes: &[u8]) -> Result<()> {
        Err(Error::NotWired {
            api: "WriteFile(stdin)",
        })
    }

    /// 关 stdin 写端(幂等)。语义 = hanxi `instance.go:441/:446-447`:
    /// 优雅路径进程已退 → 收尾记账;强杀路径 → **先关 stdin 给上游最后一个 EOF 机会,
    /// 再整树终止**。写端引用归零后子进程读端见 EOF,靠 EOF 收口的上游
    /// (piik 收任意字节 + EOF)还有最后一次自然退出的机会。
    pub fn close_stdin(&mut self) {
        self.stdin_w = None; // Drop(OwnedHandle) = CloseHandle
    }

    /// 取走 stdout 读端(交给行泵线程;取走即由泵侧管生命周期)。
    pub fn take_stdout(&mut self) -> Option<OwnedHandle> {
        self.stdout_r.take()
    }

    /// 取走 stderr 读端(同上)。
    pub fn take_stderr(&mut self) -> Option<OwnedHandle> {
        self.stderr_r.take()
    }
}

/// CreateProcessW 成功后立即关闭的父侧子端副本(CreatePipe 原件与 dup 都不留)。
#[cfg(windows)]
pub(crate) struct ChildEnds {
    pub stdin: OwnedHandle,
    pub stdout: OwnedHandle,
    pub stderr: OwnedHandle,
}

#[cfg(windows)]
impl ChildEnds {
    /// 三个子端句柄全部交还系统:换成无效句柄占位,真句柄随旧值 Drop→CloseHandle。
    pub(crate) fn close_all(&mut self) {
        *self = Self {
            stdin: OwnedHandle::from_raw(0),
            stdout: OwnedHandle::from_raw(0),
            stderr: OwnedHandle::from_raw(0),
        };
    }
}

/// 建匿名三管道,返回(子端 dup 三句柄 = 进 STARTUPINFO + 白名单, 父用端 StdioChannel)。
/// 每路 `CreatePipe(sa.bInheritHandle=TRUE, size=0)`(Go `makeInheritSa()` 同参,
/// size=0=系统默认缓冲),子端再 `DuplicateHandle(..., bInheritHandle=TRUE,
/// DUPLICATE_SAME_ACCESS)`(Go `exec_windows.go:447-456` 同款)。
/// **hanxi 未实现(全藏在 Go stdlib),百工新增的两处**:
/// ① 父用端 `SetHandleInformation(HANDLE_FLAG_INHERIT, 0)` —— Go 只靠白名单收紧
/// (`exec_windows.go:490-499`),百工把保留跨代的父端本身做成不可继承,
/// 防后代其它 `bInheritHandles=TRUE` spawn 路径漏带白名单时把这些跨代句柄泄进别人家;
/// ② 任一步失败即整链回滚(已建句柄随作用域析构全关),不留半开管道。
#[cfg(windows)]
pub(crate) fn make_stdio() -> Result<(ChildEnds, StdioChannel)> {
    use windows::Win32::Foundation::{
        DuplicateHandle, SetHandleInformation, DUPLICATE_SAME_ACCESS, HANDLE, HANDLE_FLAG_INHERIT,
        INVALID_HANDLE_VALUE,
    };
    use windows::Win32::Security::SECURITY_ATTRIBUTES;
    use windows::Win32::System::Pipes::CreatePipe;
    use windows::Win32::System::Threading::GetCurrentProcess;

    let sa = SECURITY_ATTRIBUTES {
        nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: std::ptr::null_mut(),
        bInheritHandle: true.into(),
    };

    // 建一路匿名管道,返回(读端, 写端) —— 两端此刻都可继承(Go makeInheritSa 同形)
    let create_pair = || -> Result<(OwnedHandle, OwnedHandle)> {
        let mut r = INVALID_HANDLE_VALUE;
        let mut w = INVALID_HANDLE_VALUE;
        unsafe {
            CreatePipe(&mut r, &mut w, Some(&sa), 0).map_err(|e| Error::Win32 {
                api: "CreatePipe",
                code: e.code().0 as u32,
            })?;
        }
        Ok((
            OwnedHandle::from_raw(r.0 as isize),
            OwnedHandle::from_raw(w.0 as isize),
        ))
    };

    // 子端 dup(bInheritHandle=TRUE):进 STARTUPINFO + 白名单的是这份 dup,
    // CreatePipe 原件在函数返回/本作用域结束时于父侧关闭(= Go closeDescriptors 的前移)
    let dup_inheritable = |h: &OwnedHandle| -> Result<OwnedHandle> {
        let mut out = HANDLE::default();
        unsafe {
            DuplicateHandle(
                GetCurrentProcess(),
                HANDLE(h.raw() as *mut core::ffi::c_void),
                GetCurrentProcess(),
                &mut out,
                0, // DUPLICATE_SAME_ACCESS 下忽略期望权限
                true,
                DUPLICATE_SAME_ACCESS,
            )
            .map_err(|e| Error::Win32 {
                api: "DuplicateHandle(stdio)",
                code: e.code().0 as u32,
            })?;
        }
        Ok(OwnedHandle::from_raw(out.0 as isize))
    };

    // 父用端清继承位(百工新增,防御性,理由见函数头注)
    let uninherit = |h: &OwnedHandle| -> Result<()> {
        unsafe {
            SetHandleInformation(
                HANDLE(h.raw() as *mut core::ffi::c_void),
                HANDLE_FLAG_INHERIT.0,
                // 传值清零即"不可继承"(HANDLE_FLAG_INHERIT 是 HANDLE_FLAGS 型常量,
                // 不是构造函数 —— 这里必须用同型的零值)
                windows::Win32::Foundation::HANDLE_FLAGS(0),
            )
            .map_err(|e| Error::Win32 {
                api: "SetHandleInformation",
                code: e.code().0 as u32,
            })
        }
    };

    // stdin: 子拿读端、父留写端;stdout/stderr: 子拿写端、父留读端
    let (in_r, in_w) = create_pair()?;
    let (out_r, out_w) = create_pair()?;
    let (err_r, err_w) = create_pair()?;

    let child = ChildEnds {
        stdin: dup_inheritable(&in_r)?,
        stdout: dup_inheritable(&out_w)?,
        stderr: dup_inheritable(&err_w)?,
    };
    uninherit(&in_w)?;
    uninherit(&out_r)?;
    uninherit(&err_r)?;

    // 子端**原句柄**(in_r/out_w/err_w)此刻即关:进 STARTUPINFO 的是 dup,
    // 原件在父进程再无用途(Go 把原件塞 childIOFiles 等 Start 后关;百工不留到那一步,
    // 这三句柄在本函数尾部 drop)。
    Ok((
        child,
        StdioChannel {
            stdin_w: Some(in_w),
            stdout_r: Some(out_r),
            stderr_r: Some(err_r),
        },
    ))
}

/// CreateProcess 的 stdio 接线(句柄白名单 + STARTUPINFOEXW):被 [`crate::process::spawn`]
/// 调用,挂在「CreateProcessW 之前」的时序段里 —— 见本模块头注的时序结论。
/// 返回 (子端 dup 集, 父用端):调用方把子端 dup 填进 STARTUPINFO 与白名单,
/// CreateProcessW 返回后立刻 [`ChildEnds::close_all`]。
#[cfg(not(windows))]
pub(crate) fn make_stdio() -> Result<((), StdioChannel)> {
    Err(Error::NotWired { api: "CreatePipe" })
}

/// `_PROC_THREAD_ATTRIBUTE_HANDLE_LIST` 属性列表守卫(Windows 内核堆垫 + 生命周期钉死)。
/// 形状取自取证档案 §8 表第 3 条(Go `exec_windows.go:482-499` 自动建列表、
/// 自动 Delete;百工手写):缓冲必须活到 CreateProcessW 返回,**所以 Delete 挂在
/// Drop 上而不是散在错误分支里** —— 早退路径不再需要 `list_owned` 这类布尔账
/// (那两处死写入警告的根因就是"先赋初值再补"与真实控制流不符)。
#[cfg(windows)]
pub(crate) struct AttrList {
    buf: Vec<usize>,
}

#[cfg(windows)]
impl AttrList {
    /// 探 size → 分配(指针对齐垫)→ Initialize。失败则未初始化,直接弃
    /// (Drop 不会对本没 Initialize 的垫调 Delete —— 只有 Ok 才成 Self)。
    pub fn init(count: u32) -> Result<Self> {
        use windows::Win32::System::Threading::{
            InitializeProcThreadAttributeList, LPPROC_THREAD_ATTRIBUTE_LIST,
        };
        let mut size = 0usize;
        unsafe {
            // 第一探必返 ERROR_INSUFFICIENT_BUFFER(忽略错误,只取 size)
            let _ = InitializeProcThreadAttributeList(None, count, None, &mut size);
            let buf = vec![0usize; size.div_ceil(std::mem::size_of::<usize>())];
            let mut s = Self { buf };
            let list = LPPROC_THREAD_ATTRIBUTE_LIST(s.buf.as_mut_ptr() as *mut _);
            if let Err(e) = InitializeProcThreadAttributeList(Some(list), count, None, &mut size) {
                // Initialize 失败:垫只是普通内存,无需 Delete
                return Err(Error::Win32 {
                    api: "InitializeProcThreadAttributeList",
                    code: e.code().0 as u32,
                });
            }
            Ok(s)
        }
    }

    pub fn list(&mut self) -> windows::Win32::System::Threading::LPPROC_THREAD_ATTRIBUTE_LIST {
        windows::Win32::System::Threading::LPPROC_THREAD_ATTRIBUTE_LIST(
            self.buf.as_mut_ptr() as *mut core::ffi::c_void
        )
    }

    /// 挂继承白名单(句柄数 = 恰好三个子端 dup;不带白名单的 bInheritHandles=TRUE
    /// 会把父进程全部可继承句柄泄给托管进程)。
    pub fn update_handle_list(
        &mut self,
        handles: &[windows::Win32::Foundation::HANDLE],
    ) -> Result<()> {
        use windows::Win32::System::Threading::{
            UpdateProcThreadAttribute, PROC_THREAD_ATTRIBUTE_HANDLE_LIST,
        };
        unsafe {
            UpdateProcThreadAttribute(
                self.list(),
                0,
                PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize,
                Some(handles.as_ptr() as *const core::ffi::c_void),
                std::mem::size_of_val(handles),
                None,
                None,
            )
            .map_err(|e| Error::Win32 {
                api: "UpdateProcThreadAttribute",
                code: e.code().0 as u32,
            })
        }
    }
}

#[cfg(windows)]
impl Drop for AttrList {
    fn drop(&mut self) {
        use windows::Win32::System::Threading::DeleteProcThreadAttributeList;
        unsafe { DeleteProcThreadAttributeList(self.list()) };
    }
}

/// 裸句柄 → `std::fs::File`(所有权移交:forget 掉 OwnedHandle 外壳,防双关)。
/// 行泵线程拿 File 走 std 读循环,bg-win32 不掺泵语义。
/// 仅 Windows:匿名管道是 Win32 内核对象,非 Windows 路径下 [`StdioChannel`]
/// 根本不会被构造(`make_stdio` 直接 NotWired),无需跨平台壳。
#[cfg(windows)]
pub fn into_file(h: OwnedHandle) -> std::fs::File {
    use std::os::windows::io::FromRawHandle;
    let f = unsafe { std::fs::File::from_raw_handle(h.raw() as *mut core::ffi::c_void) };
    std::mem::forget(h);
    f
}

/// 句柄继承位取证(仅对本进程自有的、未关闭的句柄有意义;红线=不动机主状态,
/// 用法见 `crates/bg-process/tests/stdio_pipes.rs`)。`None` = 句柄已关/无效。
#[cfg(windows)]
pub fn handle_inheritable(raw: isize) -> Option<bool> {
    use windows::Win32::Foundation::{GetHandleInformation, HANDLE, HANDLE_FLAG_INHERIT};
    let mut flags = 0u32;
    unsafe {
        GetHandleInformation(HANDLE(raw as *mut core::ffi::c_void), &mut flags)
            .ok()
            .map(|()| flags & HANDLE_FLAG_INHERIT.0 != 0)
    }
}

#[cfg(not(windows))]
pub fn handle_inheritable(_raw: isize) -> Option<bool> {
    None
}

/// 组装 CreateProcessW 的 `lpEnvironment` 块:**追加式**(继承现环境 + spec 项,
/// 同名键后值覆盖)——逐字对齐 hanxi 内核 `packages/go/supervisor/proc.go:45` 与
/// `piik/instance/instance.go:170` 的 `cmd.Env = append(os.Environ(), spec.Env...)`。
/// 块形状本身(UTF-16 条目 `K=V\0`、整块双 `\0` 收口、只走 **W 版** CreateProcessW ——
/// A 版语义不同,不在此讨论)在 Go 侧由 `syscall/exec_windows.go` 的 StartProcess
/// 自动兜住,是取证档案「Go 便利在 Rust 侧必须手写」清单的隐含项,百工在此手写。
/// 两处与 Go 的对齐说明:
/// ① Go 在 os/exec 的 `dedupEnvCase(windows)` 里做「大小写不敏感、保留最后出现」,
/// 百工在这里做同款去重 —— 不去重则子进程读到哪份依赖块内扫描方向,
/// 判据不该押给未文档化行为;
/// ② `vars_os` 直传不降 UTF-8 —— 用 `vars()` 会**静默丢弃**非 UTF-8 值的环境项
/// (SystemRoot/PATH 一般无恙,但替换整块时丢一项就够上游翻脸)。
/// 返回 UTF-16 `K=V\0…\0` + 末尾双 `\0` 终止。空 extra 由调用侧短路(不建块=原样继承)。
#[cfg(windows)]
pub(crate) fn env_block(extra: &[(String, String)]) -> Vec<u16> {
    use std::collections::HashSet;
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStrExt;

    let mut entries: Vec<(OsString, OsString)> = std::env::vars_os().collect();
    entries.extend(
        extra
            .iter()
            .map(|(k, v)| (OsString::from(k), OsString::from(v))),
    );

    // 去重:同名键(大小写不敏感)保留**最后一次**出现 —— extra 恒在尾部,
    // 故 extra 恒赢过继承项,与 append 语义一致。
    let mut seen: HashSet<String> = HashSet::new();
    let mut kept: Vec<(OsString, OsString)> = Vec::with_capacity(entries.len());
    for (k, v) in entries.into_iter().rev() {
        let key = k.to_string_lossy().to_uppercase();
        if key.is_empty() || key.contains('=') {
            continue; // 非法键:丢(Windows 环境块本就不该有;不猜语义)
        }
        if seen.insert(key) {
            kept.push((k, v));
        }
    }
    kept.reverse();

    let mut block: Vec<u16> = Vec::new();
    for (k, v) in kept {
        // Windows 路径原生 UTF-16:`OsStrExt::encode_wide` 直通(OsString 经 Deref 到 OsStr)。
        // 注意 `encode_utf16` 只在 `str` 上有,`OsStr` 没有 —— 用它会丢非 UTF-8 项或直接编不过。
        // 每条目 `KEY=VALUE\0`,整块末尾再补一个 \0 = 双 NUL 收口。
        block.extend(k.encode_wide());
        block.push(b'=' as u16);
        block.extend(v.encode_wide());
        block.push(0);
    }
    block.push(0); // 双 NUL 收口(CreateProcessW lpEnvironment 约定)
    block
}
