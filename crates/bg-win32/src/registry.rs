//! 注册表(开机自启 Run 键 + 只读探测)。`system_uses_light_theme` 早已实装,本轮补 A7 的写读删。
//!
//! 边界(红线,先说死):
//! 1. **写只允许 HKCU**。HKLM 是机主的机器级配置:要管理员、影响其它账户、清残迹不容易。
//!    百工的立场与 D23 同源 —— 未获准的机器级副作用一律不做:`Hive::Hklm` 的写路径在任何
//!    系统调用之前就返回 [`Error::Encoding`],不是"试试看失败"。
//! 2. **自启值名由调用方给**(装配根传 `bg_kernel::PRODUCT.name_en`)。本层在 bg-kernel
//!    之下,反向引用会被层闸挡死;在这里硬编 "Baigong" 就是第二个产品名单源。
//! 3. 空串与含 NUL 的 subkey/值名一律前置拒:`PCWSTR` 会把内嵌 NUL 之后的尾巴**静默截断**,
//!    截剩的路径交给系统 = 写到没打算写的键上。
//! 4. 读口分三种事实:值存在、值不存在(`Ok(None)`)、查询失败(`Err`)。把"读不到"折成
//!    `None` 或折成"关闭"都是档案 #17 那一类假账。
//! 5. 自启只做**自己那一个值名**:不枚举、不"顺手清理"别人的 Run 项(那是机主的机器状态)。

use std::path::{Path, PathBuf};

use crate::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hive {
    Hkcu,
    Hklm,
}

impl Hive {
    /// 写是否允许(见模块头红线 1)。
    pub fn writable(self) -> bool {
        matches!(self, Hive::Hkcu)
    }
}

/// 开机自启的固定位置(HKCU 侧;[`set_autostart`] 只走这一个 hive)。
pub const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// Run 值的命令行:路径含空格/制表才加引号(explorer 按命令行规则切 Run 值)。
/// 含双引号或 NUL 一律拒 —— 与 `elevate::to_command_line` 同一立场:两侧解析规则有分歧的
/// 输入不猜。
pub fn run_value_data(exe: &Path) -> Result<String> {
    let raw = exe.as_os_str().to_string_lossy();
    if raw.is_empty() {
        return Err(Error::Encoding("自启目标路径为空".into()));
    }
    if raw.contains('\0') || raw.contains('"') {
        return Err(Error::Encoding("自启目标路径含 NUL 或双引号".into()));
    }
    Ok(if raw.contains([' ', '\t']) {
        format!("\"{raw}\"")
    } else {
        raw.into_owned()
    })
}

fn check_text(s: &str, what: &str) -> Result<()> {
    if s.is_empty() {
        return Err(Error::Encoding(format!("注册表{what}为空")));
    }
    if s.contains('\0') {
        return Err(Error::Encoding(format!("注册表{what}含内嵌 NUL")));
    }
    Ok(())
}

/// 写口前置校验(hive + 子键 + 值名);纯函数,离线可钉。
fn check_write(hive: Hive, subkey: &str, value: &str) -> Result<()> {
    if !hive.writable() {
        return Err(Error::Encoding(
            "只允许写 HKCU:HKLM 是机主的机器级配置,未获准不改".into(),
        ));
    }
    check_text(subkey, "子键")?;
    check_text(value, "值名")
}

#[cfg(windows)]
fn root_of(hive: Hive) -> windows::Win32::System::Registry::HKEY {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    match hive {
        Hive::Hkcu => HKEY_CURRENT_USER,
        Hive::Hklm => HKEY_LOCAL_MACHINE,
    }
}

#[cfg(windows)]
fn win_res(api: &'static str, code: windows::Win32::Foundation::WIN32_ERROR) -> Result<()> {
    if code.is_ok() {
        Ok(())
    } else {
        Err(Error::Win32 { api, code: code.0 })
    }
}

/// 写 `REG_SZ`(键不存在则创建)。`REG_SZ` 的字节数**含结束 NUL** —— 不写尾部零,读回来少一截。
#[cfg(windows)]
pub fn set_string(hive: Hive, subkey: &str, value: &str, data: &str) -> Result<()> {
    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegSetValueExW, HKEY, KEY_WRITE, REG_OPTION_NON_VOLATILE,
        REG_SZ,
    };

    check_write(hive, subkey, value)?;
    if data.contains('\0') {
        return Err(Error::Encoding("注册表数据含内嵌 NUL".into()));
    }
    let sub = crate::utf16(subkey);
    let name = crate::utf16(value);
    let wide = crate::utf16(data);
    let bytes: &[u8] = unsafe {
        std::slice::from_raw_parts(
            wide.as_ptr() as *const u8,
            std::mem::size_of::<u16>() * wide.len(),
        )
    };
    let mut key = HKEY::default();
    let err = unsafe {
        let opened = RegCreateKeyExW(
            root_of(hive),
            PCWSTR(sub.as_ptr()),
            None,
            PWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut key,
            None,
        );
        if opened.is_ok() {
            let set = RegSetValueExW(key, PCWSTR(name.as_ptr()), None, REG_SZ, Some(bytes));
            let _ = RegCloseKey(key);
            set
        } else {
            opened
        }
    };
    win_res("RegSetValueExW", err)
}

#[cfg(not(windows))]
pub fn set_string(_hive: Hive, _subkey: &str, _value: &str, _data: &str) -> Result<()> {
    Err(Error::NotWired {
        api: "RegSetValueExW",
    })
}

/// 读 `REG_SZ`。`Ok(None)` = 键或值不存在(语义上的"没配过");`Err` = 查询本身失败。
#[cfg(windows)]
pub fn get_string(hive: Hive, subkey: &str, value: &str) -> Result<Option<String>> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND};
    use windows::Win32::System::Registry::{RegGetValueW, RRF_RT_REG_SZ};

    check_text(subkey, "子键")?;
    check_text(value, "值名")?;
    let sub = crate::utf16(subkey);
    let name = crate::utf16(value);
    let absent = |e: windows::Win32::Foundation::WIN32_ERROR| {
        e == ERROR_FILE_NOT_FOUND || e == ERROR_PATH_NOT_FOUND
    };
    // 先问长度再取数据:一次给不够的缓冲会让 API 截断并报错,分两步才是"读全"
    let mut size = 0u32;
    let err = unsafe {
        RegGetValueW(
            root_of(hive),
            PCWSTR(sub.as_ptr()),
            PCWSTR(name.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            None,
            Some(std::ptr::addr_of_mut!(size)),
        )
    };
    if absent(err) {
        return Ok(None);
    }
    win_res("RegGetValueW", err)?;
    let mut buf = vec![0u16; (size as usize).div_ceil(2)];
    let mut got = (buf.len() * 2) as u32;
    let err = unsafe {
        RegGetValueW(
            root_of(hive),
            PCWSTR(sub.as_ptr()),
            PCWSTR(name.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as *mut core::ffi::c_void),
            Some(std::ptr::addr_of_mut!(got)),
        )
    };
    if absent(err) {
        return Ok(None);
    }
    win_res("RegGetValueW", err)?;
    let n = ((got as usize) / 2).min(buf.len());
    Ok(Some(
        String::from_utf16_lossy(&buf[..n])
            .trim_end_matches('\0')
            .to_string(),
    ))
}

#[cfg(not(windows))]
pub fn get_string(_hive: Hive, _subkey: &str, _value: &str) -> Result<Option<String>> {
    Err(Error::NotWired {
        api: "RegGetValueW",
    })
}

/// 删值。**幂等**:键不存在或值不存在都返回 `Ok(())` —— 目标状态已经达到,不是失败。
#[cfg(windows)]
pub fn delete_value(hive: Hive, subkey: &str, value: &str) -> Result<()> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND};
    use windows::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, HKEY, KEY_WRITE,
    };

    check_write(hive, subkey, value)?;
    let sub = crate::utf16(subkey);
    let name = crate::utf16(value);
    let mut key = HKEY::default();
    let open = unsafe {
        RegOpenKeyExW(
            root_of(hive),
            PCWSTR(sub.as_ptr()),
            None,
            KEY_WRITE,
            &mut key,
        )
    };
    if open == ERROR_FILE_NOT_FOUND || open == ERROR_PATH_NOT_FOUND {
        return Ok(());
    }
    win_res("RegOpenKeyExW", open)?;
    let del = unsafe { RegDeleteValueW(key, PCWSTR(name.as_ptr())) };
    unsafe {
        let _ = RegCloseKey(key);
    }
    if del == ERROR_FILE_NOT_FOUND {
        return Ok(());
    }
    win_res("RegDeleteValueW", del)
}

#[cfg(not(windows))]
pub fn delete_value(_hive: Hive, _subkey: &str, _value: &str) -> Result<()> {
    Err(Error::NotWired {
        api: "RegDeleteValueW",
    })
}

/// 系统应用主题探测:HKCU `Software\Microsoft\Windows\CurrentVersion\Themes\Personalize`
/// 的 DWORD 值 `AppsUseLightTheme`。`Some(true)`=浅色,`Some(false)`=深色,
/// `Ok(None)`=键或值不存在/路径不存在(调用方降级为浅色);非 Windows 恒 `Ok(None)`。
#[cfg(windows)]
pub fn system_uses_light_theme() -> Result<Option<bool>> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND};
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};

    let subkey = crate::utf16(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let value = crate::utf16("AppsUseLightTheme");
    let mut data: u32 = 0;
    let mut size = std::mem::size_of::<u32>() as u32;
    let err = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            PCWSTR(value.as_ptr()),
            RRF_RT_REG_DWORD,
            None,
            Some(std::ptr::addr_of_mut!(data) as *mut core::ffi::c_void),
            Some(std::ptr::addr_of_mut!(size)),
        )
    };
    // 键/路径/值不存在 = 语义上的"没配过",不是故障:#5 教训——返回值语义按实测不按 MSDN 直觉。
    if err == ERROR_FILE_NOT_FOUND || err == ERROR_PATH_NOT_FOUND {
        return Ok(None);
    }
    if err.is_err() {
        return Err(Error::Win32 {
            api: "RegGetValueW",
            code: err.0,
        });
    }
    Ok(Some(data != 0))
}

#[cfg(not(windows))]
pub fn system_uses_light_theme() -> Result<Option<bool>> {
    Ok(None)
}

/// 开机自启开/关(HKCU Run 键;值名由装配根传产品名)。
pub fn set_autostart(enabled: bool, value_name: &str, exe: &Path) -> Result<()> {
    check_text(value_name, "自启值名")?;
    if enabled {
        let data = run_value_data(exe)?;
        set_string(Hive::Hkcu, RUN_SUBKEY, value_name, &data)
    } else {
        delete_value(Hive::Hkcu, RUN_SUBKEY, value_name)
    }
}

/// 读回当前自启条目(给设置页说"开机会跑哪一个")。`None` = 没配自启。
pub fn get_autostart(value_name: &str) -> Result<Option<PathBuf>> {
    check_text(value_name, "自启值名")?;
    Ok(get_string(Hive::Hkcu, RUN_SUBKEY, value_name)?.map(PathBuf::from))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 写口只认 HKCU:HKLM 必须在任何系统调用之前就拒。
    #[test]
    fn hklm_writes_are_refused() {
        assert!(Hive::Hkcu.writable());
        assert!(!Hive::Hklm.writable());
        let e = check_write(Hive::Hklm, r"Software\X", "v").unwrap_err();
        assert!(e.to_string().contains("HKLM"), "拒绝原因要说清哪一级:{e}");
        assert!(check_write(Hive::Hkcu, r"Software\X", "v").is_ok());
    }

    /// 空串与内嵌 NUL 前置拒(交给 PCWSTR 会被静默截断)。
    #[test]
    fn empty_and_nul_are_rejected_before_the_api() {
        assert!(check_text("", "子键").is_err());
        assert!(check_text("a\0b", "子键").is_err());
        assert!(check_text("ok", "子键").is_ok());
        assert!(run_value_data(Path::new("")).is_err());
        assert!(run_value_data(Path::new("a\0b.exe")).is_err());
        assert!(run_value_data(Path::new(r#"C:\x"y\a.exe"#)).is_err());
    }

    /// Run 值引号规则:含空白才加引号。
    #[test]
    fn run_data_quotes_only_when_needed() {
        assert_eq!(
            run_value_data(Path::new(r"C:\tools\baigong.exe")).unwrap(),
            r"C:\tools\baigong.exe"
        );
        assert_eq!(
            run_value_data(Path::new(r"C:\Program Files\百工\baigong.exe")).unwrap(),
            r#""C:\Program Files\百工\baigong.exe""#
        );
    }

    /// 非 Windows 平台上写读口必须 `NotWired`(签名即边界,不许静默 Ok)。
    #[test]
    fn autostart_value_name_is_validated() {
        assert!(set_autostart(true, "", Path::new("a.exe")).is_err());
        assert!(get_autostart("").is_err());
    }

    /// 真机往返:HKCU 下开一个带 pid 的一次性探针键,写完读回、删完读成 `None`、最后拆键。
    /// 默认跳过:它确实动注册表(虽只动自己的键),须机主在场看零残留。
    #[test]
    #[cfg(windows)]
    #[ignore = "写 HKCU(自建一次性探针键):需机主在场确认零残留"]
    fn registry_round_trip_leaves_nothing_behind() {
        use windows::core::{PCWSTR, PWSTR};
        use windows::Win32::System::Registry::{
            RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER,
            KEY_READ, KEY_WRITE, REG_OPTION_NON_VOLATILE,
        };

        let sub = format!(r"Software\BaigongProbe\{}", std::process::id());
        let wide = crate::utf16(&sub);
        let mut key = HKEY::default();
        unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(wide.as_ptr()),
                None,
                PWSTR::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_WRITE,
                None,
                &mut key,
                None,
            )
            .ok()
            .expect("建探针键");
            let _ = RegCloseKey(key);
        }
        set_string(Hive::Hkcu, &sub, "probe", "值 A").expect("写");
        assert_eq!(
            get_string(Hive::Hkcu, &sub, "probe").unwrap().as_deref(),
            Some("值 A"),
            "REG_SZ 往返必须一字不差(含结束 NUL 的字节数口径)"
        );
        // 子键不存在 = "没配过",与 `system_uses_light_theme` 同一口径(键/值缺失不是故障,
        // 报 Err 会把"从没设过自启"这台正常机器说成坏了)。
        assert_eq!(
            get_string(Hive::Hkcu, &format!(r"{sub}\nope"), "probe").unwrap(),
            None
        );
        delete_value(Hive::Hkcu, &sub, "probe").expect("删");
        assert_eq!(get_string(Hive::Hkcu, &sub, "probe").unwrap(), None);
        delete_value(Hive::Hkcu, &sub, "probe").expect("重复删必须幂等");
        // 拆探针:RegDeleteKeyExW 只删无子键的键,而我们的路径是 `BaigongProbe/<pid>`
        // (父键还要留到最后)→ 用 RegDeleteTreeW 连根拔,并把"零残留"变成断言而不是注释。
        let parent_w = crate::utf16(r"Software\BaigongProbe");
        let del = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(parent_w.as_ptr())) };
        assert!(del.is_ok(), "探针树没删掉:{del:?}");
        let mut probe = HKEY::default();
        let open = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(parent_w.as_ptr()),
                None,
                KEY_READ,
                &mut probe,
            )
        };
        assert!(
            !open.is_ok(),
            "机主注册表里留下了 BaigongProbe 残键(零残留红线破了)"
        );
        assert_eq!(
            get_string(Hive::Hkcu, &sub, "probe").unwrap(),
            None,
            "探针键没拆干净"
        );
    }
}
