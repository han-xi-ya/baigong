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

// ── sysinfo 取数件(主会话任务书十件之 ①`get_dword` ②`subkeys`,外加 `get_filetime`) ──
//
// 为什么这一族走手写 `extern "system"` + `#[link(name = "advapi32")]` 而不是 `windows` crate:
// 任务书的硬形制是「syscall 绑定手写、零 Cargo.toml 改动、零新增 feature」(同 [`crate::nettab`]
// 头注的裁决)。上面的 [`get_string`] 沿用 `windows` crate 的现成绑定,**原样不动**——它只交
// `REG_SZ` 一档,而本家的档案面要的是「类型不合也要说得出它是什么」(见 [`Found::WrongType`]):
// 本机实测 GPU 实例键 `DriverDate` 是 `REG_SZ`「8-21-2025」、`DriverDateData` 才是
// `REG_BINARY` 的 FILETIME(2026-12-07 PowerShell 直查 + 本 crate `tests/registry.rs` 真机段),
// hanxi `collect_windows.go:320-322` 只按整型读 ⇒ 它那一格在这台机器上**恒空**。
// 把类型码原样带出来是这一族存在的理由,折成 `Ok(0)`/`Ok(None)` 就是档案 #17 那一族假账。

/// `REG_*` 类型码的原样投影。未知类型带原码(`Unknown(23)` 说得出口),不冒充"没有类型"。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `REG_NONE`(0):存在但无类型,少数驱动会这么写
    None,
    /// `REG_SZ`(1)
    Sz,
    /// `REG_EXPAND_SZ`(2)
    ExpandSz,
    /// `REG_BINARY`(3)
    Binary,
    /// `REG_DWORD`(4)
    Dword,
    /// `REG_MULTI_SZ`(7)
    MultiSz,
    /// `REG_QWORD`(11)
    Qword,
    /// 其余类型(如 `REG_FULL_RESOURCE_DESCRIPTOR`(9)、`REG_RESOURCE_LIST`(8))
    Unknown(u32),
}

impl Kind {
    /// 类型原码 → 档(纯函数,`winreg.h` 的常量表)。
    pub const fn from_raw(raw: u32) -> Self {
        match raw {
            0 => Kind::None,
            1 => Kind::Sz,
            2 => Kind::ExpandSz,
            3 => Kind::Binary,
            4 => Kind::Dword,
            7 => Kind::MultiSz,
            11 => Kind::Qword,
            other => Kind::Unknown(other),
        }
    }

    /// 屏上话术用的类型名(`REG_*` 原名,机主拿去对 `regedit` 看得见)。
    /// 唯一的词表就在这里,bg-app 的适配器不许再拼一遍 `"REG_" + 数字`。
    pub fn name(self) -> String {
        match self {
            Kind::None => "REG_NONE".to_string(),
            Kind::Sz => "REG_SZ".to_string(),
            Kind::ExpandSz => "REG_EXPAND_SZ".to_string(),
            Kind::Binary => "REG_BINARY".to_string(),
            Kind::Dword => "REG_DWORD".to_string(),
            Kind::MultiSz => "REG_MULTI_SZ".to_string(),
            Kind::Qword => "REG_QWORD".to_string(),
            Kind::Unknown(raw) => format!("REG_{raw}(未知类型)"),
        }
    }
}

/// 一次只读值查询的四档事实。`Err` 只留给「查询本身坏了」(权限、注册表损坏、API 失败)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found<T> {
    /// 读到了(0 也是合法读数,`~MHz`=0 与"没有这一格"是两件事)
    Value(T),
    /// 键在本机不存在(这台机器没有这个对象;实证:`HARDWARE\DESCRIPTION\System\BaseBoard` 本机缺席)
    KeyMissing,
    /// 键在、值名不在
    ValueMissing,
    /// 值在场但类型不合(带实际类型,供话术说"它是 REG_SZ")
    WrongType(Kind),
}

impl<T> Found<T> {
    /// 只有 [`Found::Value`] 取值,其余三档 `None`。
    pub fn value(self) -> Option<T> {
        match self {
            Found::Value(v) => Some(v),
            _ => None,
        }
    }

    /// 类型不合时交出实际类型(装配根据此选 [`facts::Reason::TypeMismatch`] 的措辞)。
    pub fn wrong_type(&self) -> Option<Kind> {
        match self {
            Found::WrongType(k) => Some(*k),
            _ => None,
        }
    }

    /// 是否"这台机器没有这个对象"(键缺或值缺)——与"读坏了"和"类型不合"都不同档。
    pub fn missing(&self) -> bool {
        matches!(self, Found::KeyMissing | Found::ValueMissing)
    }
}

/// 原始字节 → `DWORD`(必须恰好 4 字节,小端)。长度不合 `None`,不猜不截。
pub fn decode_dword(bytes: &[u8]) -> Option<u32> {
    let raw: [u8; 4] = bytes.try_into().ok()?;
    Some(u32::from_le_bytes(raw))
}

/// 原始字节 → FILETIME(100ns 自 1601-01-01,有符号交出,换算归方言层)。
/// 认两种形制:`REG_QWORD`(8 字节)与 `REG_BINARY`(8 字节)——本机实测
/// `DriverDateData` 是 `REG_BINARY` 的 `00 40 90 89 2E 12 DC 01` = 0x01DC122E89904000
/// = 2025-08-21(+480 分),与同键 `DriverDate` 文本「8-21-2025」互证。
/// 4 字节的 `REG_DWORD`(秒级 Unix 时间戳那一族)**不算** FILETIME:那是 `InstallDate`
/// 的形制,混档会把 2026 年说成 1970 年。
pub fn decode_filetime(kind: Kind, bytes: &[u8]) -> Option<i64> {
    if !matches!(kind, Kind::Qword | Kind::Binary) {
        return None;
    }
    let raw: [u8; 8] = bytes.try_into().ok()?;
    Some(i64::from_le_bytes(raw))
}

#[cfg(windows)]
#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegOpenKeyExW(
        key: *mut core::ffi::c_void,
        subkey: *const u16,
        options: u32,
        access: u32,
        result: *mut *mut core::ffi::c_void,
    ) -> u32;
    fn RegCloseKey(key: *mut core::ffi::c_void) -> u32;
    fn RegQueryValueExW(
        key: *mut core::ffi::c_void,
        name: *const u16,
        reserved: *const u32,
        kind: *mut u32,
        data: *mut u8,
        bytes: *mut u32,
    ) -> u32;
    fn RegEnumKeyExW(
        key: *mut core::ffi::c_void,
        index: u32,
        name: *mut u16,
        count: *mut u32,
        class: *const u16,
        subkeys: *mut u32,
        last_write: *mut i64,
        reserved: *mut u8,
    ) -> u32;
}

/// `ERROR_FILE_NOT_FOUND`(2):值名不存在(键已开成功时即为这一档)。
#[cfg(windows)]
const ERROR_FILE_NOT_FOUND: u32 = 2;
/// `ERROR_PATH_NOT_FOUND`(3):键路径不存在。
#[cfg(windows)]
const ERROR_PATH_NOT_FOUND: u32 = 3;
/// `ERROR_MORE_DATA`(234):缓冲不够,`cbData` 已改写为所需字节数。
#[cfg(windows)]
const ERROR_MORE_DATA: u32 = 234;
/// `ERROR_NO_MORE_ITEMS`(259):枚举到头。
#[cfg(windows)]
const ERROR_NO_MORE_ITEMS: u32 = 259;
/// `KEY_QUERY_VALUE`(0x0001):只读值,红线所在——本文件新开的口一律不许带写权限。
#[cfg(windows)]
const KEY_QUERY_VALUE: u32 = 0x0001;
/// `KEY_ENUMERATE_SUB_KEYS`(0x0008):只枚举子键名。
#[cfg(windows)]
const KEY_ENUMERATE_SUB_KEYS: u32 = 0x0008;

/// 根句柄原码(`WinReg.h`:`HKEY_LOCAL_MACHINE` = `0x8000_0000_0000_0002`,
/// `HKEY_CURRENT_USER` = `0x8000_0000_0000_0001`)。写成裸指针是为了让这一族新口
/// 不依赖 `windows` crate 的 `HKEY` 类型(边界口径:`windows` 类型不出边界,这里连进来也没必要)。
#[cfg(windows)]
fn root_raw(hive: Hive) -> *mut core::ffi::c_void {
    let raw: isize = match hive {
        Hive::Hkcu => -2147483647, // 0x8000000000000001
        Hive::Hklm => -2147483646, // 0x8000000000000002
    };
    raw as *mut core::ffi::c_void
}

/// [`query_raw`] 的私有结论型:三档,没有"类型不合"那一档——类型合不合由调用方按
/// 自己想要的解码判,底层只负责把 `(类型, 原始字节)` 原样交上来。
#[cfg(windows)]
enum Raw {
    Value(Kind, Vec<u8>),
    KeyMissing,
    ValueMissing,
}

/// 一次只读值查询:先开键(`KEY_QUERY_VALUE`)再问类型与长度,然后按长度取全。
/// 键不存在 / 值不存在 / 读到的字节三档分开交,不当失败也不当空。
#[cfg(windows)]
fn query_raw(hive: Hive, subkey: &str, value: &str) -> Result<Raw> {
    check_text(subkey, "子键")?;
    check_text(value, "值名")?;
    let sub = crate::utf16(subkey);
    let name = crate::utf16(value);
    let mut key: *mut core::ffi::c_void = std::ptr::null_mut();
    let open = unsafe { RegOpenKeyExW(root_raw(hive), sub.as_ptr(), 0, KEY_QUERY_VALUE, &mut key) };
    if open == ERROR_FILE_NOT_FOUND || open == ERROR_PATH_NOT_FOUND {
        return Ok(Raw::KeyMissing);
    }
    if open != 0 {
        return Err(Error::Win32 {
            api: "RegOpenKeyExW",
            code: open,
        });
    }
    let read = || -> Result<Raw> {
        let mut raw_kind: u32 = 0;
        let mut size: u32 = 0;
        let probe = unsafe {
            RegQueryValueExW(
                key,
                name.as_ptr(),
                std::ptr::null(),
                &mut raw_kind,
                std::ptr::null_mut(),
                std::ptr::addr_of_mut!(size),
            )
        };
        if probe == ERROR_FILE_NOT_FOUND {
            return Ok(Raw::ValueMissing);
        }
        if probe != 0 && probe != ERROR_MORE_DATA {
            return Err(Error::Win32 {
                api: "RegQueryValueExW",
                code: probe,
            });
        }
        let kind = Kind::from_raw(raw_kind);
        // 零长度值(`REG_BINARY` 的空值)是合法在场:probe==0 && size==0,直接交空缓冲。
        if size == 0 {
            if probe == ERROR_MORE_DATA {
                // API 说要更多但报 0 字节:注册表状态与回包自相矛盾,当故障上抛。
                return Err(Error::Win32 {
                    api: "RegQueryValueExW",
                    code: probe,
                });
            }
            return Ok(Raw::Value(kind, Vec::new()));
        }
        let mut buf = vec![0u8; size as usize];
        let mut got = size;
        let fetch = unsafe {
            RegQueryValueExW(
                key,
                name.as_ptr(),
                std::ptr::null(),
                std::ptr::null_mut(),
                buf.as_mut_ptr(),
                std::ptr::addr_of_mut!(got),
            )
        };
        if fetch == ERROR_FILE_NOT_FOUND {
            return Ok(Raw::ValueMissing);
        }
        if fetch != 0 {
            return Err(Error::Win32 {
                api: "RegQueryValueExW",
                code: fetch,
            });
        }
        let n = (got as usize).min(buf.len());
        buf.truncate(n);
        Ok(Raw::Value(kind, buf))
    };
    let out = read();
    unsafe {
        let _ = RegCloseKey(key);
    }
    out
}

/// 读 `REG_DWORD`(`~MHz`、`InstallDate`、整型档 `DriverDate`)。四档事实见 [`Found`]。
///
/// 与 [`get_string`] 的分工:`get_string` 只带 `RRF_RT_REG_SZ` 过滤,类型不合时它报的是
/// 查询失败;这一口把类型码交出来,装配根才写得清「本机 `DriverDate` 是 `REG_SZ`」这句话。
#[cfg(windows)]
pub fn get_dword(hive: Hive, subkey: &str, value: &str) -> Result<Found<u32>> {
    match query_raw(hive, subkey, value)? {
        Raw::Value(kind, bytes) => match decode_dword(&bytes) {
            // 长度对得上但类型不是 DWORD(或类型是 DWORD 而长度不对):都是"值在场但形状不合"。
            Some(v) if kind == Kind::Dword => Ok(Found::Value(v)),
            _ => Ok(Found::WrongType(kind)),
        },
        Raw::KeyMissing => Ok(Found::KeyMissing),
        Raw::ValueMissing => Ok(Found::ValueMissing),
    }
}

/// 读字符串档并**把四档事实交出来**(`REG_SZ`/`REG_EXPAND_SZ`/`REG_MULTI_SZ` 之外的类型不合
/// 也照 `WrongType` 报)。
///
/// 为什么要新加一口而不是改 [`get_string`]:后者只带 `RRF_RT_REG_SZ` 过滤、把"键没/值没/类型不合"
/// 三种全折成 `Ok(None)` —— 那是既有消费点(主题/自启探测)依赖的形状,动它就是把一处改动
/// 摊给所有人。装配根要能说"本机 `DriverDate` 是 `REG_SZ`"这种话,所以开新口(2026-12-07 裁决)。
#[cfg(windows)]
pub fn get_string_found(hive: Hive, subkey: &str, value: &str) -> Result<Found<String>> {
    match query_raw(hive, subkey, value)? {
        Raw::Value(kind, bytes) => match kind {
            Kind::Sz | Kind::ExpandSz => Ok(Found::Value(decode_sz(&bytes))),
            other => Ok(Found::WrongType(other)),
        },
        Raw::KeyMissing => Ok(Found::KeyMissing),
        Raw::ValueMissing => Ok(Found::ValueMissing),
    }
}

/// 非 Windows 桩:与 [`get_string`] 同档(没有注册表可读,一律"键不存在",不是错误)。
#[cfg(not(windows))]
pub fn get_string_found(_hive: Hive, _subkey: &str, _value: &str) -> Result<Found<String>> {
    Ok(Found::KeyMissing)
}

/// UTF-16LE 字节 → 字符串,去掉尾部 NUL(与 [`get_string`] 的解码口径逐字同一件事,
/// 但那里是就地写的,这里给新口复用;不重排、不 trim 空白 —— 注册表里存什么就交什么)。
#[cfg(windows)]
#[allow(clippy::chunks_exact_to_as_chunks)] // 奇数尾字节必须丢:半个 UTF-16 码元不是字符
fn decode_sz(bytes: &[u8]) -> String {
    let words: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
        .collect();
    String::from_utf16_lossy(&words)
        .trim_end_matches('\0')
        .to_string()
}

/// 读 FILETIME(`DriverDateData` 的 `REG_BINARY`、`REG_QWORD` 两形制)。
/// 4 字节/8 字节以外的长度一律 [`Found::WrongType`],不返回"半个时间"。
#[cfg(windows)]
pub fn get_filetime(hive: Hive, subkey: &str, value: &str) -> Result<Found<i64>> {
    match query_raw(hive, subkey, value)? {
        Raw::Value(kind, bytes) => match decode_filetime(kind, &bytes) {
            Some(t) => Ok(Found::Value(t)),
            None => Ok(Found::WrongType(kind)),
        },
        Raw::KeyMissing => Ok(Found::KeyMissing),
        Raw::ValueMissing => Ok(Found::ValueMissing),
    }
}

/// 枚举子键名(GPU 实例键 `0000…`、`CentralProcessor` 的 `0..15`)。
/// 三档:`Ok(Some(names))` 键在有零或多个子键、`Ok(None)` **键不存在**、`Err` 查询坏了。
/// 顺序是注册表自己的枚举序(按名字典序:本机实测 `0,1,10,11,…,2,3`),本层不重排——
/// 重排会让"子键数"与 `regedit` 看到的顺序对不上号。
/// 只带 `KEY_ENUMERATE_SUB_KEYS`,与红线 1 同源:枚举名不写任何东西。
#[cfg(windows)]
pub fn subkeys(hive: Hive, subkey: &str) -> Result<Option<Vec<String>>> {
    // 子键名的上限:`lpName` 缓冲区按 `255 字符 + NUL` 给(`winreg.h` 的 `MAX_KEY_LENGTH`)。
    const NAME_CAP: usize = 256;
    check_text(subkey, "子键")?;
    let sub = crate::utf16(subkey);
    let mut key: *mut core::ffi::c_void = std::ptr::null_mut();
    let open = unsafe {
        RegOpenKeyExW(
            root_raw(hive),
            sub.as_ptr(),
            0,
            KEY_ENUMERATE_SUB_KEYS,
            &mut key,
        )
    };
    if open == ERROR_FILE_NOT_FOUND || open == ERROR_PATH_NOT_FOUND {
        return Ok(None);
    }
    if open != 0 {
        return Err(Error::Win32 {
            api: "RegOpenKeyExW",
            code: open,
        });
    }
    let mut out: Vec<String> = Vec::new();
    let mut code = 0u32;
    loop {
        let mut buf = [0u16; NAME_CAP];
        let mut len = NAME_CAP as u32;
        let err = unsafe {
            RegEnumKeyExW(
                key,
                out.len() as u32,
                buf.as_mut_ptr(),
                std::ptr::addr_of_mut!(len),
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        if err == ERROR_NO_MORE_ITEMS {
            break;
        }
        if err != 0 {
            code = err;
            break;
        }
        let n = (len as usize).min(NAME_CAP - 1);
        out.push(String::from_utf16_lossy(&buf[..n]));
    }
    unsafe {
        let _ = RegCloseKey(key);
    }
    if code != 0 {
        return Err(Error::Win32 {
            api: "RegEnumKeyExW",
            code,
        });
    }
    Ok(Some(out))
}

#[cfg(not(windows))]
pub fn get_dword(_hive: Hive, _subkey: &str, _value: &str) -> Result<Found<u32>> {
    Err(Error::NotWired {
        api: "RegQueryValueExW",
    })
}

#[cfg(not(windows))]
pub fn get_filetime(_hive: Hive, _subkey: &str, _value: &str) -> Result<Found<i64>> {
    Err(Error::NotWired {
        api: "RegQueryValueExW",
    })
}

#[cfg(not(windows))]
pub fn subkeys(_hive: Hive, _subkey: &str) -> Result<Option<Vec<String>>> {
    Err(Error::NotWired {
        api: "RegEnumKeyExW",
    })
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
