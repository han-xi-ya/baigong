//! 命名管道信使的**客户端**一侧(A4 取证后的第一块落地)。
//!
//! 协议事实(2026-12-05 逐行读 hanxi,勿凭印象改):
//! - quicklook 是**服务端**(上游 app 自己 `WaitForConnection`),百工是客户端:
//!   管道全名 = `\\.\pipe\QuickLook.App.Pipe.` + **当前用户令牌 SID**
//!   (hanxi `quicklook/instance/pipes_windows.go:15,21-38`,与 .NET
//!   `WindowsIdentity.GetCurrent().User.Value` 同值才命中);
//!   载荷是**一行**控制词 `Quit` / `Reload`(`instance.go:28-34`,原注「与上游
//!   PipeMessages 行首字段逐字对齐」),服务端用 `ReadLine()` 收;
//!   开管道会**阻塞到服务端接受连接**,所以必须带拨号超时,超时即放弃优雅路径转强杀
//!   (`pipes_windows.go:18-20` `dialTimeout = 800ms` + `instance_test.go:264` 的冒烟)。
//! - papertodo / openidea **不走这里**:它们是"第二实例信使"(见 `bg_artifact::spec::Messenger::SecondInstance`)。
//!
//! 红线:
//! 1. 投递失败必须分档上抛(没服务端 / 忙 / 超时 / io),**不许 `Ok(())` 蒙**——
//!    上层要据此决定走强杀兜底,谎报"已投递"会让假死实例既没优雅退出也没被收掉。
//! 2. 载荷含 NUL 一律拒(行协议靠换行分帧,NUL 会让上游 `ReadLine` 读到截断的尾巴)。
//! 3. `PipeServer`(服务端)仍未接线:目前没有任何模块需要百工当服务端,
//!    不为不存在的调用方造通用层(ARCHITECTURE §2.1)。

use std::time::Duration;

use crate::{Error, Result};

/// quicklook 服务端管道名前缀(逐字对 hanxi `pipes_windows.go:15`)。
pub const QUICKLOOK_PIPE_PREFIX: &str = r"\\.\pipe\QuickLook.App.Pipe.";

/// 服务端未接受连接时的默认等待上限(hanxi 同值 800ms;再长就把 UI 卡住了)。
pub const DEFAULT_DIAL_TIMEOUT: Duration = Duration::from_millis(800);

/// 投递结果的分档(上层据此决定兜底路径)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fail {
    /// 管道名不存在 = 上游实例没在跑(或 SID 拼错)。**不是故障**,是"没有可投递的对象"。
    NoServer,
    /// 服务端在,但实例忙(所有管道实例都在被用)——典型是上游正卡在别的事务里。
    Busy,
    /// 到点没人接受连接:**实例假死**的主要信号,hanxi 就是靠这一档转强杀。
    Timeout,
    /// 其余 io 失败(写坏、句柄失效…),原号留在 [`Error::Win32`]。
    Other,
}

/// 系统错误码 → 档位(表可离线穷举)。
pub fn classify(code: u32) -> Fail {
    match code {
        2 | 3 => Fail::NoServer,
        231 => Fail::Busy,
        121 | 1460 => Fail::Timeout,
        _ => Fail::Other,
    }
}

/// 把 [`Error`] 折成档位;非 win32 错误一律 [`Fail::Other`](不猜)。
pub fn fail_of(err: &Error) -> Fail {
    match err {
        Error::Win32 { code, .. } => classify(*code),
        _ => Fail::Other,
    }
}

/// 管道全名校验:`\\.\pipe\` 开头、不含 NUL、长度受 Windows 上限约束。
/// 纯函数,离线可钉 —— 名字交给系统前必须先在这里拒掉脏值。
pub fn check_pipe_name(name: &str) -> Result<()> {
    if name.is_empty() {
        return Err(Error::Encoding("管道名为空".into()));
    }
    if name.contains('\0') {
        return Err(Error::Encoding("管道名含内嵌 NUL".into()));
    }
    if !name.starts_with(r"\\.\pipe\") {
        return Err(Error::Encoding(format!(
            "管道名必须以 \\\\.\\pipe\\ 开头,收到 {name}"
        )));
    }
    // 命名管道全名上限 256 字符(含前缀);超了 CreateFileW 只会失败,不如先说清
    if name.chars().count() > 256 {
        return Err(Error::Encoding(format!(
            "管道名过长({} 字符)",
            name.chars().count()
        )));
    }
    Ok(())
}

/// 载荷校验:非空、不含 NUL(行协议分帧靠换行,NUL 会截断上游的 `ReadLine`)。
pub fn check_payload(payload: &str) -> Result<()> {
    if payload.is_empty() {
        return Err(Error::Encoding("管道载荷为空(一行控制词不许空串)".into()));
    }
    if payload.contains('\0') {
        return Err(Error::Encoding("管道载荷含内嵌 NUL".into()));
    }
    Ok(())
}

/// 当前用户令牌 SID 字符串(形如 `S-1-5-21-…`)。
///
/// 为什么要它:上游把服务端管道名拼成 `QuickLook.App.Pipe.<SID>`,SID 取自
/// .NET `WindowsIdentity.GetCurrent().User.Value`;百工必须用**同一个身份口径**
/// 才能命中(hanxi `pipes_windows.go:30-38` 走 `OpenProcessToken`+`GetTokenUser`)。
/// 拿错 SID 的后果不是报错而是"投给一条不存在的管道" → 永远 `NoServer`,
/// 所以这条口单独可测、失败必须上抛不回落。
#[cfg(windows)]
pub fn current_user_sid() -> Result<String> {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::{CloseHandle, LocalFree, HANDLE, HLOCAL};
    use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
    use windows::Win32::Security::{GetTokenInformation, TokenUser, TOKEN_QUERY, TOKEN_USER};
    use windows::Win32::System::Threading::OpenProcessToken;

    // 伪句柄 -1 = 当前进程(与 elevate.rs 同一口径:不引 Win32_System_Services 特性,
    // 为一颗钮把 advapi32 服务模块编进发布物不值,D18)。
    let self_process = HANDLE(-1isize as *mut core::ffi::c_void);
    let mut token = HANDLE::default();
    if unsafe { OpenProcessToken(self_process, TOKEN_QUERY, &mut token) }.is_err() {
        return Err(Error::Win32 {
            api: "OpenProcessToken",
            code: crate::last_error(),
        });
    }
    // 先问长度再取数据:TOKEN_USER 后面挂着变长 SID,一次给不够就只拿到半截
    let mut size = 0u32;
    let probe = unsafe { GetTokenInformation(token, TokenUser, None, 0, &mut size) };
    if size == 0 {
        unsafe {
            let _ = CloseHandle(token);
        }
        // 长度都问不出来 = 令牌里没有 TokenUser 这一项(不是"SID 是空串"那种可继续的情形)
        let code = match probe {
            Ok(()) => crate::last_error(),
            Err(e) => crate::win32_code(&e.code()),
        };
        return Err(Error::Win32 {
            api: "GetTokenInformation",
            code,
        });
    }
    let mut buf = vec![0u8; size as usize];
    let mut got = 0u32;
    let ok = unsafe {
        GetTokenInformation(
            token,
            TokenUser,
            Some(buf.as_mut_ptr() as *mut core::ffi::c_void),
            size,
            &mut got,
        )
    };
    unsafe {
        let _ = CloseHandle(token);
    }
    if ok.is_err() || (got as usize) < std::mem::size_of::<TOKEN_USER>() {
        return Err(Error::Win32 {
            api: "GetTokenInformation",
            code: crate::last_error(),
        });
    }
    let tu = unsafe { &*(buf.as_ptr() as *const TOKEN_USER) };
    let mut str_sid = PWSTR::null();
    if unsafe { ConvertSidToStringSidW(tu.User.Sid, &mut str_sid) }.is_err() {
        return Err(Error::Win32 {
            api: "ConvertSidToStringSidW",
            code: crate::last_error(),
        });
    }
    let out = unsafe { str_sid.to_string() }.unwrap_or_default();
    // 系统分配的串必须还(不还是泄漏,但更糟的是"名字来路不明"没法核对)
    unsafe {
        let _ = LocalFree(Some(HLOCAL(str_sid.0 as *mut core::ffi::c_void)));
    }
    if out.is_empty() {
        return Err(Error::Encoding("SID 串为空".into()));
    }
    Ok(out)
}

#[cfg(not(windows))]
pub fn current_user_sid() -> Result<String> {
    Err(Error::NotWired {
        api: "GetTokenInformation",
    })
}

/// quicklook 服务端管道全名(前缀 + 当前用户 SID)。
pub fn quicklook_pipe_name() -> Result<String> {
    Ok(format!("{}{}", QUICKLOOK_PIPE_PREFIX, current_user_sid()?))
}

/// 向命名管道写一行(best-effort 投递,失败分档上抛)。
///
/// 顺序 = **等位 → 开 → 写**:命名管道的"开"在服务端 `Connect` 之前会阻塞,
/// 所以先用 `WaitNamedPipeW` 带超时探一次,超时直接回 [`Fail::Timeout`] 档,
/// 绝不把调用方(UI 线程或退出编排)挂死。
#[cfg(windows)]
pub fn send_line(name: &str, payload: &str, dial: Duration) -> Result<()> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{CloseHandle, GENERIC_WRITE};
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, WriteFile, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE,
        OPEN_EXISTING,
    };
    use windows::Win32::System::Pipes::WaitNamedPipeW;

    check_pipe_name(name)?;
    check_payload(payload)?;
    let wide = crate::utf16(name);
    let bytes = format!("{payload}\n");

    // 1. 等服务端接受连接。命名管道的"开"会一直阻塞到对方 Connect,所以这一步必须
    //    带超时(上限 u16::MAX ms,再长就把调用方挂死了);返回 FALSE 才看错误码。
    let ms = dial.as_millis().clamp(1, u16::MAX as u128) as u32;
    let waited = unsafe { WaitNamedPipeW(PCWSTR(wide.as_ptr()), ms) };
    if !waited.as_bool() {
        return Err(Error::Win32 {
            api: "WaitNamedPipeW",
            code: crate::last_error(),
        });
    }
    // 2. 开管道(只写;共享读写,与上游 .NET 服务端兼容)
    let h = unsafe {
        CreateFileW(
            PCWSTR(wide.as_ptr()),
            GENERIC_WRITE.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            None,
        )
    };
    let h = match h {
        Ok(h) => h,
        Err(e) => {
            return Err(Error::Win32 {
                api: "CreateFileW(pipe)",
                code: crate::win32_code(&e.code()),
            })
        }
    };
    // 3. 写一行;写满才算送达(短写 = 上游没接,必须报错而不是 Ok)
    let mut written = 0u32;
    let w = unsafe { WriteFile(h, Some(bytes.as_bytes()), Some(&mut written), None) };
    unsafe {
        let _ = CloseHandle(h);
    }
    match w {
        Ok(()) if written as usize == bytes.len() => Ok(()),
        Ok(_) => Err(Error::Win32 {
            api: "WriteFile(pipe)",
            code: crate::last_error(),
        }),
        Err(e) => Err(Error::Win32 {
            api: "WriteFile(pipe)",
            code: crate::win32_code(&e.code()),
        }),
    }
}

#[cfg(not(windows))]
pub fn send_line(_name: &str, _payload: &str, _dial: Duration) -> Result<()> {
    Err(Error::NotWired {
        api: "CallNamedPipe",
    })
}

/// 优雅退出 quicklook(= 投一行 `Quit`)。
pub fn quicklook_quit() -> Result<()> {
    send_line(&quicklook_pipe_name()?, "Quit", DEFAULT_DIAL_TIMEOUT)
}

/// 让 quicklook 重载配置(= 投一行 `Reload`)。
pub fn quicklook_reload() -> Result<()> {
    send_line(&quicklook_pipe_name()?, "Reload", DEFAULT_DIAL_TIMEOUT)
}

/// 服务端(独立线程 + mpsc 转发)。**仍未接线**:目前没有任何模块要求百工当服务端。
pub struct PipeServer {
    pub name: String,
}

impl PipeServer {
    pub fn start(_name: &str, _on_message: fn(&str)) -> Result<Self> {
        Err(Error::NotWired {
            api: "CreateNamedPipeW",
        })
    }
}

/// netsh/wmic 等 CLI 代理(不属 unsafe,但 Win32 生态归口在此)。
pub fn run_hidden(_exe: &std::path::Path, _args: &[&str]) -> Result<String> {
    Err(Error::NotWired {
        api: "CreateProcessW(CREATE_NO_WINDOW)",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 名字与载荷的脏值必须在进 API 之前被拒(交给系统只会得到含糊的失败码)。
    #[test]
    fn names_and_payloads_are_validated_first() {
        assert!(check_pipe_name("").is_err());
        assert!(
            check_pipe_name("QuickLook.App.Pipe.S-1-5").is_err(),
            "少了 \\\\.\\pipe\\ 前缀"
        );
        assert!(check_pipe_name("\\\\.\\pipe\\a\0b").is_err());
        assert!(check_pipe_name(&format!(r"\\.\pipe\{}", "x".repeat(300))).is_err());
        assert!(check_pipe_name(QUICKLOOK_PIPE_PREFIX).is_ok());
        assert!(check_payload("").is_err(), "空行不是控制词");
        assert!(check_payload("Qu\0it").is_err());
        assert!(check_payload("Quit").is_ok());
    }

    /// 分档表:quicklook 那三条真实可达的码必须落到不同档,
    /// 因为上层"优雅失败 → 强杀兜底"的判据就靠它(hanxi instance_test.go:264 同族)。
    #[test]
    fn failure_tiers_are_distinct() {
        assert_eq!(classify(2), Fail::NoServer);
        assert_eq!(classify(3), Fail::NoServer);
        assert_eq!(classify(231), Fail::Busy);
        assert_eq!(classify(121), Fail::Timeout);
        assert_eq!(classify(1460), Fail::Timeout);
        assert_eq!(classify(5), Fail::Other);
        assert_eq!(
            fail_of(&Error::Encoding("x".into())),
            Fail::Other,
            "非 win32 错误不许猜档"
        );
    }

    /// SID 取名口必须真能取到(`S-1-…`),且 quicklook 全名 = 前缀 + SID。
    /// 取错 SID 的后果不是崩溃而是"永远 NoServer" —— 那种失败必须能在这里被区分出来。
    #[test]
    #[cfg(windows)]
    fn sid_and_quicklook_pipe_name_are_real() {
        let sid = current_user_sid().expect("令牌里读得到 TokenUser");
        assert!(sid.starts_with("S-1-"), "SID 形状不对:{sid}");
        let full = quicklook_pipe_name().expect("全名拼装");
        assert_eq!(full, format!("{QUICKLOOK_PIPE_PREFIX}{sid}"));
        assert!(
            check_pipe_name(&full).is_ok(),
            "拼出来的名字必须过校验:{full}"
        );
    }

    /// 没在服务端的情况下投递必须**如实失败**(不许 Ok),且档位是 NoServer/Timeout 之一。
    #[test]
    #[cfg(windows)]
    fn send_line_fails_honestly_when_no_server() {
        let name = format!(r"\\.\pipe\BaigongProbe.{}", std::process::id());
        let e = send_line(&name, "Quit", Duration::from_millis(120)).unwrap_err();
        let tier = fail_of(&e);
        assert!(
            matches!(tier, Fail::NoServer | Fail::Timeout | Fail::Busy),
            "无服务端时的档不对:{e:?} → {tier:?}"
        );
    }

    /// 真机自环:自己起一个服务端(测试内部,一次性命名),客户端投一行必须送达。
    /// 这条是"接线真的通"的唯一证据 —— 上面几条只证明失败路径诚实。
    #[test]
    #[cfg(windows)]
    #[ignore = "会建一个一次性命名管道服务端(带 pid 的私有名,不碰任何上游实例)"]
    fn send_line_delivers_to_a_real_pipe_server() {
        use std::sync::mpsc;
        use std::sync::{Arc, Mutex};
        // 服务端:CreateNamedPipeW + ConnectNamedPipe + ReadFile 一行
        let name = format!(r"\\.\pipe\BaigongRoundtrip.{}", std::process::id());
        let got: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
        let (tx, rx) = mpsc::channel::<()>();
        let g2 = got.clone();
        let name2 = name.clone();
        std::thread::spawn(move || {
            use windows::core::PCWSTR;
            use windows::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
            use windows::Win32::System::Pipes::{ConnectNamedPipe, CreateNamedPipeW};
            let w = crate::utf16(&name2);
            let server = unsafe {
                CreateNamedPipeW(
                    PCWSTR(w.as_ptr()),
                    windows::Win32::Storage::FileSystem::PIPE_ACCESS_INBOUND,
                    windows::Win32::System::Pipes::PIPE_TYPE_MESSAGE
                        | windows::Win32::System::Pipes::PIPE_READMODE_MESSAGE,
                    1,
                    0,
                    64,
                    1000,
                    None,
                )
            };
            if server == INVALID_HANDLE_VALUE {
                return;
            }
            let mut buf = [0u8; 64];
            let mut read = 0u32;
            // 等客户端连上(客户端会先 WaitNamedPipe 再开),然后收一行
            unsafe {
                let _ = ConnectNamedPipe(server, None);
                let _ = windows::Win32::Storage::FileSystem::ReadFile(
                    server,
                    Some(&mut buf),
                    Some(&mut read),
                    None,
                );
                let _ = CloseHandle(server);
            }
            if read > 0 {
                let s = String::from_utf8_lossy(&buf[..read as usize])
                    .trim()
                    .to_string();
                *g2.lock().unwrap() = Some(s);
            }
            let _ = tx.send(());
        });
        // 给服务端一点时间建管,再投
        std::thread::sleep(Duration::from_millis(150));
        let send = send_line(&name, "Quit", Duration::from_millis(2500));
        let _ = rx.recv_timeout(Duration::from_millis(3000));
        assert!(send.is_ok(), "投递失败:{send:?}");
        assert_eq!(
            got.lock().unwrap().as_deref(),
            Some("Quit"),
            "服务端收到的不是那一行"
        );
    }
}
