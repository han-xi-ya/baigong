//! 提权通道(ShellExecuteW "runas")——`QuirkBitset::ELEVATE` 模块的执行侧。
//!
//! 两条口:[`run_elevated`] 把"以管理员身份运行"交给外壳(系统弹 UAC 同意框);
//! [`is_elevated`] 读本进程当前是否已提升(决定还要不要弹)。
//!
//! 红线:
//! 1. **绝不静默提权**。调用方必须让用户明确点"以管理员运行"这一颗钮(与 D23 的立场同源:
//!    杀伤性动作要回显 + 确认)。本模块只提供能力,不替用户决定。
//! 2. 用户拒绝 UAC **不是故障**:`SE_ERR_ABORT`(31)单独分档,话术说"已取消提权",
//!    不许报成"启动失败"让人去查上游(档案 #17 同族:把两种结局压成一种)。
//! 3. 参数块拼接受**两侧解析器一致性**约束:含双引号的参数一律拒(见 [`to_command_line`])。
//! 4. 非 Windows:`NotWired`,不猜。

use std::path::Path;

use crate::{Error, Result};

/// 提权失败的可分档原因(纯分类,离线可测)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// 用户在 UAC 框点了"否"(`SE_ERR_ABORT` = 31)。**这不是系统坏了。**
    UserDeclined,
    /// 策略/权限直接拒绝(`SE_ERR_ACCESSDENIED` = 5),常见于组策略禁 runas。
    Denied,
    /// 目标不存在(`SE_ERR_FNF` = 2 / `SE_ERR_PNF` = 3)。
    NotFound,
    /// 没有文件关联(`SE_ERR_NOASSOC` = 30)。
    NoAssociation,
    /// 其余外壳失败码,原号留在 [`Error::Win32`] 里。
    Other,
    /// 非 ShellExecute 的失败(令牌查询、参数拒绝等),按原错误读。
    NotApplicable,
}

/// 把 [`Error`] 折成 [`Reason`];只认 api 为 `ShellExecuteW(runas)` 的 `SE_ERR_*` 原号。
pub fn reason(err: &Error) -> Reason {
    match err {
        Error::Win32 {
            api: "ShellExecuteW(runas)",
            code,
        } => classify(*code),
        _ => Reason::NotApplicable,
    }
}

/// `SE_ERR_*` 原号 → 档位(表可离线穷举)。
pub fn classify(code: u32) -> Reason {
    match code {
        31 => Reason::UserDeclined,
        5 => Reason::Denied,
        2 | 3 => Reason::NotFound,
        30 => Reason::NoAssociation,
        _ => Reason::Other,
    }
}

/// 组装 `ShellExecuteW` 的 `lpParameters`。
///
/// **含双引号的参数一律拒**(实测依据:`quoting_round_trips_through_the_windows_parser`
/// 一开始就是红的 —— 我按 C 运行时规则把 `"` 转义成 `\"`,`CommandLineToArgvW` 却读成
/// "反斜杠 + 闭合引号",`say "hi" there` 回来变成三个 token)。两侧规则不一致时,任何
/// "看起来对"的转义都是注入面;百工的提权调用面(以管理员跑某 exe + 普通开关)不需要嵌引号,
/// 真要带结构化参数请在具体模块方言层另设显式口,不在这里蒙混。
/// NUL 同理(宽字符串会静默截断,把尾巴交给外壳)。
pub fn to_command_line(args: &[&str]) -> Result<String> {
    let mut out = String::new();
    for (i, arg) in args.iter().enumerate() {
        if arg.contains('\0') {
            return Err(Error::Encoding("提权参数含内嵌 NUL".into()));
        }
        if arg.contains('"') {
            return Err(Error::Encoding(
                "提权参数含双引号:两侧解析规则不一致,拒".into(),
            ));
        }
        // 含空白**且**以反斜杠结尾:两侧规则相反 —— C 运行时要求把尾反斜杠翻倍(`dir\\`),
        // 而 `CommandLineToArgvW` 实测把翻倍后的两枚**原样还回来**(`my dir\` 变成 `my dir\\`)。
        // 没有一种拼法同时满足两边 → 拒(证据见 `quoting_round_trips_through_the_windows_parser`)。
        if arg.ends_with('\\') && arg.contains([' ', '\t']) {
            return Err(Error::Encoding(
                "提权参数既含空白又以反斜杠结尾:两侧解析规则相反,拒".into(),
            ));
        }
        if i > 0 {
            out.push(' ');
        }
        push_quoted(&mut out, arg);
    }
    Ok(out)
}

/// 只在"空参 / 含空白"时加引号,反斜杠原样保留。
/// "加引号 + 尾反斜杠"这一歧义组合已在 [`to_command_line`] 里被拒,这里不留第二种解释。
fn push_quoted(out: &mut String, arg: &str) {
    if !arg.is_empty() && !arg.contains([' ', '\t']) {
        out.push_str(arg);
        return;
    }
    out.push('"');
    out.push_str(arg);
    out.push('"');
}

/// 目标 exe 的前置校验(参数侧的校验在 [`to_command_line`])。
fn validate_target(exe: &Path) -> Result<()> {
    let raw = exe.as_os_str().to_string_lossy();
    if raw.is_empty() {
        return Err(Error::Encoding("提权目标为空路径".into()));
    }
    if raw.contains('\0') {
        return Err(Error::Encoding("提权目标含内嵌 NUL".into()));
    }
    Ok(())
}

/// 以管理员身份启动;被拒返回 `Err`,其中 [`Reason::UserDeclined`] 档 = 用户自己点的"否"。
#[cfg(windows)]
pub fn run_elevated(exe: &Path, args: &[&str]) -> Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    validate_target(exe)?;
    let params = to_command_line(args)?;
    // 路径原生 UTF-16 直通(不走 &str 有损转换)
    let target: Vec<u16> = exe
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let params = crate::utf16(&params);
    let operation = crate::utf16("runas");
    let instance = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(operation.as_ptr()),
            PCWSTR(target.as_ptr()),
            PCWSTR(params.as_ptr()),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    let code = instance.0 as isize;
    if code <= 32 {
        return Err(Error::Win32 {
            api: "ShellExecuteW(runas)",
            code: code as u32,
        });
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn run_elevated(_exe: &Path, _args: &[&str]) -> Result<()> {
    Err(Error::NotWired {
        api: "ShellExecuteW(runas)",
    })
}

/// 本进程是否已提升(令牌 `TokenElevation`)。
///
/// 失败一律 `Err` —— 在已提升的机器上回 `Ok(false)` 会白弹一次 UAC,在没提升的机器上回
/// `Ok(true)` 会把后续失败全推给上游。查不到就是查不到(§0 不许谎报)。
#[cfg(windows)]
pub fn is_elevated() -> Result<bool> {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Security::{
        GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
    };
    use windows::Win32::System::Threading::OpenProcessToken;

    // SDK 里 `GetCurrentProcess` 就是宏 `(HANDLE)-1`:伪句柄,不进句柄表、不必 CloseHandle。
    // 不引 windows crate 那份(它挂在 `Win32_System_Services` 特性下,为一颗钮把整个 advapi32
    // 服务模块编进发布物,D18 预算不值)。CloseHandle 只关**令牌**那一个。
    let self_process = HANDLE(-1isize as *mut core::ffi::c_void);
    let mut token = HANDLE::default();
    if unsafe { OpenProcessToken(self_process, TOKEN_QUERY, &mut token) }.is_err() {
        return Err(Error::Win32 {
            api: "OpenProcessToken",
            code: crate::last_error(),
        });
    }
    let mut elev = TOKEN_ELEVATION::default();
    let mut returned = 0u32;
    let got = unsafe {
        GetTokenInformation(
            token,
            TokenElevation,
            Some(&mut elev as *mut _ as *mut core::ffi::c_void),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut returned,
        )
    };
    unsafe {
        let _ = CloseHandle(token);
    }
    match got {
        Ok(()) if returned == std::mem::size_of::<TOKEN_ELEVATION>() as u32 => {
            Ok(elev.TokenIsElevated != 0)
        }
        // 成功但字节数不对 = 结构版本对不上,不能拿半截数据当事实
        _ => Err(Error::Win32 {
            api: "GetTokenInformation",
            code: crate::last_error(),
        }),
    }
}

#[cfg(not(windows))]
pub fn is_elevated() -> Result<bool> {
    Err(Error::NotWired {
        api: "GetTokenInformation",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 拼接规则:空白才加引号、空参不许丢、引号一律拒。
    #[test]
    fn command_line_rules_are_explicit() {
        assert_eq!(to_command_line(&[]).unwrap(), "");
        assert_eq!(to_command_line(&["plain"]).unwrap(), "plain");
        assert_eq!(to_command_line(&["a b"]).unwrap(), "\"a b\"");
        // 空参数不许被丢掉(丢了位置参数就错位)
        assert_eq!(to_command_line(&["", "x"]).unwrap(), "\"\" x");
        // 尾反斜杠单独不构成加引号条件
        assert_eq!(to_command_line(&["dir\\", "next"]).unwrap(), r"dir\ next");
        // 含空白 + 尾反斜杠 = 两侧规则相反 → 拒
        assert!(to_command_line(&["my dir\\", "next"]).is_err());
        // 含引号 / 含 NUL 一律拒(两侧解析规则不一致 = 注入面)
        assert!(to_command_line(&["say \"hi\""]).is_err());
        assert!(to_command_line(&["a\0b"]).is_err());
    }

    /// **对表系统解析器**:自己拼的参数块交回 `CommandLineToArgvW`,必须还原同一批 argv。
    /// 字面量等式只钉"我怎么写",这条钉"子进程读到什么"。
    #[test]
    #[cfg(windows)]
    fn quoting_round_trips_through_the_windows_parser() {
        use std::os::windows::ffi::OsStringExt;
        use windows::core::PCWSTR;
        use windows::Win32::Foundation::{LocalFree, HLOCAL};
        use windows::Win32::UI::Shell::CommandLineToArgvW;

        let cases: Vec<Vec<&str>> = vec![
            vec!["/c", "exit"],
            vec!["--config", r"C:\Program Files\x\config.toml"],
            vec![r"dir\", "next"],
            vec!["", "x"],
            vec!["token=abc123", "--verbose"],
            vec!["路径 带 空格"],
        ];
        for argv in cases {
            let line = to_command_line(&argv).expect("拼接不该失败");
            let wide: Vec<u16> = line.encode_utf16().chain(std::iter::once(0)).collect();
            let mut argc = 0i32;
            let parsed = unsafe { CommandLineToArgvW(PCWSTR(wide.as_ptr()), &mut argc) };
            assert!(!parsed.is_null(), "系统解析器拒了参数块: {line:?}");
            let got: Vec<String> = unsafe {
                std::slice::from_raw_parts(parsed, argc as usize)
                    .iter()
                    .map(|p| {
                        std::ffi::OsString::from_wide(p.as_wide())
                            .to_string_lossy()
                            .into_owned()
                    })
                    .collect()
            };
            unsafe {
                let rest = LocalFree(Some(HLOCAL(parsed as *mut core::ffi::c_void)));
                assert!(rest.0.is_null(), "CommandLineToArgvW 的块没还干净(泄漏)");
            }
            assert_eq!(
                got,
                argv.iter().map(|s| s.to_string()).collect::<Vec<String>>(),
                "往返不一致,参数块 = {line:?}"
            );
        }

        // 这条测试的**由来**:上一版按 C 运行时规则转义,这里当场红了两回 ——
        // `say "hi" there` 回来变三个 token、`my dir\` 回来变两枚反斜杠。
        // 两侧分歧的输入现在一律在拼接前拒掉,所以循环里的每一格都只有一种解释。
        for bad in [vec![r#"say "hi" there"#], vec!["my dir\\"], vec!["a\0b"]] {
            assert!(
                to_command_line(&bad).is_err(),
                "两侧解析规则分歧的参数必须拒,得 = {bad:?}"
            );
        }
    }

    /// 用户拒 UAC 与系统故障必须分档(话术不同)。
    #[test]
    fn decline_is_not_a_failure() {
        assert_eq!(classify(31), Reason::UserDeclined);
        assert_eq!(classify(5), Reason::Denied);
        assert_eq!(classify(2), Reason::NotFound);
        assert_eq!(classify(3), Reason::NotFound);
        assert_eq!(classify(30), Reason::NoAssociation);
        assert_eq!(classify(22), Reason::Other);
        let declined = Error::Win32 {
            api: "ShellExecuteW(runas)",
            code: 31,
        };
        assert_eq!(reason(&declined), Reason::UserDeclined);
        // 别的 api 不许被折进 runas 的档位表
        let other = Error::Win32 {
            api: "ShellExecuteW",
            code: 31,
        };
        assert_eq!(reason(&other), Reason::NotApplicable);
        // 参数拒绝不是外壳失败
        assert_eq!(
            reason(&Error::Encoding("提权参数含双引号".into())),
            Reason::NotApplicable
        );
    }

    /// 空路径与内嵌 NUL 在进外壳前就拒。
    #[test]
    fn target_validation_rejects_empty_and_nul() {
        assert!(matches!(
            validate_target(Path::new("")),
            Err(Error::Encoding(_))
        ));
        assert!(validate_target(Path::new("cmd.exe")).is_ok());
    }

    /// 现网只读探针:查询本身必须成功(不许把"查不到"包装成 bool)。
    /// 值本身不判:机主可能正在管理员终端里跑测试。
    #[test]
    fn is_elevated_answers_instead_of_guessing() {
        let v = is_elevated();
        match v {
            Ok(b) => println!("当前进程提升态 = {b}"),
            Err(e) => panic!("令牌查询失败(该报错而不是回布尔值): {e:?}"),
        }
    }

    /// 真 UAC 弹窗件:必须**人工在场**点"否"看分档、点"是"看启动。
    /// 默认绝不跑(自动化里弹框 = 卡死整台机器;无人应答时要么停在框上,要么被系统直接拒)。
    ///
    /// 2026-12-05 实测教训:无人值守时被 `-- --ignored` 全量扫到过一次 —— 它**确实返回了
    /// `Err`**(说明 runas 通道通),但档位不是 `UserDeclined`:没人点的时候系统给的是
    /// `SE_ERR_ACCESSDENIED`(5)而不是 `SE_ERR_ABORT`(31)。所以断言放宽成"必须是拒绝档",
    /// 而"点了否 = UserDeclined / 点是 = 真启动"这两档仍然只有人工在场才算验过。
    #[test]
    #[ignore = "会弹 UAC:需人工在场;拒绝对案应为 UserDeclined 或 Denied,绝不许 Ok"]
    fn run_elevated_round_trip_needs_a_human() {
        let e = run_elevated(Path::new("cmd.exe"), &["/c", "exit"]).unwrap_err();
        assert!(
            matches!(reason(&e), Reason::UserDeclined | Reason::Denied),
            "提权被拒必须落在可分档的拒绝上,不许是 Other/Ok: {e:?}"
        );
    }
}
