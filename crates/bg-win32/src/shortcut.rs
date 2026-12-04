//! 桌面快捷方式创建/回读(.lnk)——托管工具「一键放到桌面」的通道,无安装器补装机心智。
//!
//! 与 hanxi 同口径(参考 `hanxi/internal/platform/windows/shortcut.go`,只读):
//! 桌面目录经系统 API 解析(OneDrive 重定向桌面同样命中,绝不硬编码
//! `%USERPROFILE%\Desktop`);同名已存在则覆盖;目标不存在直接报错,不造指空气的快捷方式。
//! 实现差异:hanxi 走 WScript.Shell IDispatch(hanxi `shortcut.go:77` `oleutil.CreateObject
//! ("WScript.Shell")`)是为了绕开手写 vtable,本 crate 用 windows 0.62 的
//! IShellLinkW/IPersistFile 强类型接口,无脚本宿主依赖 —— 代价是 CLSID 得自己拿对。
//!
//! # CLSID_ShellLink 的取法(0x80040154 定因,2026-12-04)
//! 旧版 `create_link` 曾就地手写 `GUID::from_u128(0x0002_13F0_...)` 当 ShellLink 的 CLSID,结果
//! `CoCreateInstance` 恒报 `REGDB_E_CLASSNOTREG(0x80040154)`。取证(本机实测,只读注册表):
//! - `HKLM\SOFTWARE\Classes\CLSID\{00021401-0000-0000-C000-000000000046}` 默认值
//!   `Shortcut`,`InprocServer32 = C:\Windows\System32\windows.storage.dll`,
//!   `ThreadingModel=Both` —— 这才是 ShellLink 类工厂;
//! - `HKLM\SOFTWARE\Classes\CLSID\{000213F0-...}` 与 `HKLM\SOFTWARE\Classes\Interface\
//!   {000213F0-...}` **两 hive 皆无此键** —— 抄来的值在本机根本不是任何已注册类;
//! - windows 0.62 元数据**有**这个 coclass 常量:
//!   `windows::Win32::UI::Shell::ShellLink = 0x00021401_0000_0000_c000_000000000046`
//!   (`windows-0.62.2 src/Windows/Win32/UI/Shell/mod.rs:56159`)。0.62 起 coclass 常量
//!   不带 `CLSID_` 前缀(旧注释「未导出该 coclass 常量」据此误判,才去手抄)。
//!
//! 故:**一律用 crate 导出的 `ShellLink` 常量,不许再写 GUID 字面量**。
//! CoCreateInstance 按 rclsid 查 `HKCR\{rclsid}\CLSID`,查不到就返回 CLASSNOTREG ——
//! 与"系统缺 ShellLink"无关,桌面那些活的 .lnk(hanxi 建的)就是系统能力在场的证据。
//!
//! 提权提示(如实记,同 hanxi):若目标 exe 清单声明 requireAdministrator,双击快捷方式
//! 照常弹 UAC——快捷方式本身不携带也无法绕过该策略。

use std::path::{Path, PathBuf};

use crate::{Error, Result};

/// 当前用户桌面目录(SHGetFolderPathW CSIDL_DESKTOPDIRECTORY)。
/// 走系统解析而非环境变量拼接:OneDrive「已知文件夹重定向」后桌面在
/// `%USERPROFILE%\OneDrive\Desktop`,硬编码会造出没落点的快捷方式。
/// 非 Windows 返回 [`Error::NotWired`]。
#[cfg(windows)]
pub fn desktop_dir() -> Result<PathBuf> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use windows::Win32::UI::Shell::{SHGetFolderPathW, CSIDL_DESKTOPDIRECTORY, SHGFP_TYPE_CURRENT};

    // SHGetFolderPathW 约定缓冲区 ≥ MAX_PATH(260)个 wchar。
    let mut buf = [0u16; 260];
    unsafe {
        SHGetFolderPathW(
            None,
            CSIDL_DESKTOPDIRECTORY as i32,
            None,
            SHGFP_TYPE_CURRENT.0 as u32,
            &mut buf,
        )
    }
    .map_err(|e| Error::Win32 {
        api: "SHGetFolderPathW",
        code: e.code().0 as u32,
    })?;
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    if end == 0 {
        // S_OK 但空串:桌面文件夹被策略清空/未配置,按环境故障如实上抛。
        return Err(Error::Encoding("SHGetFolderPathW 返回空桌面路径".into()));
    }
    Ok(PathBuf::from(OsString::from_wide(&buf[..end])))
}

#[cfg(not(windows))]
pub fn desktop_dir() -> Result<PathBuf> {
    Err(Error::NotWired {
        api: "SHGetFolderPathW",
    })
}

/// COM 公寓守卫:进入时 `CoInitializeEx(APARTMENTTHREADED)`,离开时按**是否真的拿到了
/// 初始化计数**决定要不要 `CoUninitialize`。hanxi 同口径(hanxi
/// `internal/platform/windows/shortcut.go:63-75`:`runtime.LockOSThread` + STA + 只在
/// `CoInitializeEx` 未报错时 `defer ole.CoUninitialize()`,RPC_E_CHANGED_MODE 则借用现状)。
///
/// 四种返回值命运:
/// - `S_OK`:本调用完成初始化 → 必须配对 Uninitialize;
/// - `S_FALSE`:本线程此前已 CoInitialize(计数 +1)→ 同样必须配对 Uninitialize
///   (`HRESULT::is_ok` 把 ≥0 都记成功,正合此语义);
/// - `RPC_E_CHANGED_MODE(0x80010106)`:线程已被别的模式(如 MTA)初始化 → 借用现有公寓继续,
///   本调用没拿到计数,**绝不能** CoUninitialize(会把别人的初始化拆掉);
/// - 其余 HRESULT:真失败,直接上抛,同样不 Uninitialize。
///
/// 守卫与 COM 调用同函数、无跨线程 handoff,故不需要 hanxi 那句 `runtime.LockOSThread`
/// (Go 的 goroutine 会在系统调用间跳线程,Rust 这里天然线程绑定)。
#[cfg(windows)]
struct ComApartment {
    /// 本守卫是否真的取得了一次初始化计数(Drop 时才配 CoUninitialize)
    owned: bool,
}

#[cfg(windows)]
impl ComApartment {
    fn init() -> Result<Self> {
        use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
        use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};

        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        if hr.is_ok() {
            Ok(Self { owned: true })
        } else if hr == RPC_E_CHANGED_MODE {
            Ok(Self { owned: false })
        } else {
            Err(Error::Win32 {
                api: "CoInitializeEx",
                code: hr.0 as u32,
            })
        }
    }
}

#[cfg(windows)]
impl Drop for ComApartment {
    fn drop(&mut self) {
        if self.owned {
            unsafe { windows::Win32::System::Com::CoUninitialize() };
        }
    }
}

/// 路径 → UTF-16 加 NUL(Windows 路径原生宽字符,encode_wide 直通,同 shell.rs open_path 纪律)。
#[cfg(windows)]
fn encode_wide_z(p: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    p.as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

/// 在桌面创建指向 `target` 的快捷方式 `<name>.lnk`(同名覆盖),返回 .lnk 真实落盘路径。
///
/// 桌面目录在函数内取;要验成功路径又不碰真桌面(档案 #32),用
/// [`create_shortcut_in`] 显式注入目录 —— 本函数就是它的薄封装。
/// 语义与落盘细节见 [`create_shortcut_in`]。
#[cfg(windows)]
pub fn create_desktop_shortcut(name: &str, target: &Path, work_dir: &Path) -> Result<PathBuf> {
    create_shortcut_in(&desktop_dir()?, name, target, work_dir)
}

#[cfg(not(windows))]
pub fn create_desktop_shortcut(_name: &str, _target: &Path, _work_dir: &Path) -> Result<PathBuf> {
    Err(Error::NotWired {
        api: "CoCreateInstance(CLSID_ShellLink)",
    })
}

/// 在**指定目录** `dir` 创建 `<name>.lnk` 指向 `target`(同名覆盖),返回 .lnk 路径。
/// `work_dir` 为快捷方式启动工作目录(托管工具传版本隔离目录);图标取 target 本体。
///
/// `dir` 由调用方给:测试因此能把成功判据落在临时目录,写真桌面只在封装入口发生。
/// `target` 必须已存在——宁可不建,不造指向空气的快捷方式。
/// 每步失败都映射为带 api 名的 [`Error::Win32`] / [`Error::Encoding`],不谎报 Ok。
#[cfg(windows)]
pub fn create_shortcut_in(
    dir: &Path,
    name: &str,
    target: &Path,
    work_dir: &Path,
) -> Result<PathBuf> {
    validate_shortcut_name(name)?;
    if !target.exists() {
        // 前置校验,不是 API 返回码:ERROR_FILE_NOT_FOUND(2) 表「目标不存在」语义。
        // api 字面量保留 CreateDesktopShortcut:bg-app::shortcut::classify 按
        // 「target 不存在」子串归到「请先下载」档,不许随意改名。
        return Err(Error::Win32 {
            api: "CreateDesktopShortcut(target 不存在)",
            code: 2,
        });
    }
    let lnk_path = dir.join(format!("{name}.lnk"));
    let _com = ComApartment::init()?;
    create_link(&lnk_path, name, target, work_dir).map(|()| lnk_path)
}

#[cfg(not(windows))]
pub fn create_shortcut_in(
    _dir: &Path,
    _name: &str,
    _target: &Path,
    _work_dir: &Path,
) -> Result<PathBuf> {
    Err(Error::NotWired {
        api: "CoCreateInstance(CLSID_ShellLink)",
    })
}

/// 快捷名 = 文件名主干,先于任何系统调用校验:空串、内嵌 NUL(宽字符截断)、
/// 路径分隔符/盘符冒号(借名越权写到桌面之外,如 `..\..\x`)一律拒绝。
#[cfg(windows)]
fn validate_shortcut_name(name: &str) -> Result<()> {
    if name.is_empty() {
        return Err(Error::Encoding("快捷方式名为空".into()));
    }
    if name.contains('\0') {
        return Err(Error::Encoding(
            "快捷方式名含内嵌 NUL,宽字符转换会静默截断".into(),
        ));
    }
    if name.contains(['/', '\\', ':']) {
        return Err(Error::Encoding(
            "快捷方式名含路径分隔符或冒号,拒绝写出目录边界".into(),
        ));
    }
    Ok(())
}

/// COM 已就绪的公寓上完成:CoCreateInstance(`ShellLink` 类工厂)→
/// SetPath/WorkingDirectory/Description/IconLocation → QI IPersistFile → Save
/// (同名覆盖由文件系统写入天然保证)。
#[cfg(windows)]
fn create_link(lnk_path: &Path, name: &str, target: &Path, work_dir: &Path) -> Result<()> {
    use windows::core::Error as WinError;
    use windows::core::Interface;
    use windows::Win32::System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER};
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};

    let werr = |api: &'static str, e: WinError| Error::Win32 {
        api,
        code: e.code().0 as u32,
    };

    let target_w = encode_wide_z(target);
    let work_w = encode_wide_z(work_dir);
    let lnk_w = encode_wide_z(lnk_path);
    let desc_w = crate::utf16(name);

    // rclsid = crate 导出的 coclass 常量 `ShellLink`({00021401-…},= HKCR 里的 "Shortcut");
    // riid 由返回类型 IShellLinkW 推({000214F9-…},windows-0.62.2 Shell/mod.rs:39947)。
    // 见模块头:绝不再手写 GUID 字面量。api 字面量沿用 CoCreateInstance(CLSID_ShellLink)
    // 这个名字,便于测试按同一串分辨环境类失败。
    let link: IShellLinkW = unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) }
        .map_err(|e| werr("CoCreateInstance(CLSID_ShellLink)", e))?;

    unsafe {
        link.SetPath(windows::core::PCWSTR(target_w.as_ptr()))
            .map_err(|e| werr("IShellLinkW::SetPath", e))?;
        link.SetWorkingDirectory(windows::core::PCWSTR(work_w.as_ptr()))
            .map_err(|e| werr("IShellLinkW::SetWorkingDirectory", e))?;
        link.SetDescription(windows::core::PCWSTR(desc_w.as_ptr()))
            .map_err(|e| werr("IShellLinkW::SetDescription", e))?;
        // 图标取目标 exe 首帧(hanxi 同口径:shortcut.go:107 IconLocation = "target, 0")。
        link.SetIconLocation(windows::core::PCWSTR(target_w.as_ptr()), 0)
            .map_err(|e| werr("IShellLinkW::SetIconLocation", e))?;
        let persist: IPersistFile = link
            .cast()
            .map_err(|e| werr("QueryInterface(IPersistFile)", e))?;
        // Save 的第二参 fRemember=true:让 shell 记录此文件(CSIDL 语义下的 MRU),
        // 落盘本身按 lnk_w 全路径覆盖写,同名旧 .lnk 直接被替换。
        persist
            .Save(windows::core::PCWSTR(lnk_w.as_ptr()), true)
            .map_err(|e| werr("IPersistFile::Save", e))?;
    }
    Ok(())
}

/// 从 .lnk 回读到的事实。hanxi 未实现，百工新增：判「快捷方式还指不指向当前版本」
/// 的真判据必须是回读文件本身（见 [`read_shortcut`]），账本只是补充证据。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortcutInfo {
    /// 快捷方式记录的目标路径(绝对路径原样回读)
    pub target: PathBuf,
    /// 启动工作目录(可能为空——建快捷方式时没设就是空)
    pub work_dir: PathBuf,
    /// 注释(= 显示名,创建时写的是 spec.shortcut_name)
    pub description: String,
}

/// 回读 `lnk` 实际指向谁:`CoCreateInstance(ShellLink)` → QI IPersistFile →
/// `Load(STGM_READ)` → `GetPath/GetWorkingDirectory/GetDescription`。
///
/// 用途(修「快捷方式指向已变但报 created」的 stale 盲区):账本只能证明「我上次写过什么」,
/// 用户手工改指向、手工建的 .lnk、以及复制来的 .lnk 都在账外,只有回读文件能证伪。
/// 非 Windows / 文件不在 / COM 起不来 / .lnk 坏掉都如实 Err,调用方自己降级。
#[cfg(windows)]
pub fn read_shortcut(lnk: &Path) -> Result<ShortcutInfo> {
    if !lnk.is_file() {
        return Err(Error::Win32 {
            api: "ReadShortcut(.lnk 不存在)",
            code: 2,
        });
    }
    let _com = ComApartment::init()?;
    read_link(lnk)
}

#[cfg(not(windows))]
pub fn read_shortcut(_lnk: &Path) -> Result<ShortcutInfo> {
    Err(Error::NotWired {
        api: "CoCreateInstance(CLSID_ShellLink)",
    })
}

#[cfg(windows)]
fn read_link(lnk: &Path) -> Result<ShortcutInfo> {
    use windows::core::{Error as WinError, Interface, PCWSTR};
    use windows::Win32::System::Com::{
        CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER, STGM_READ,
    };
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};

    let werr = |api: &'static str, e: WinError| Error::Win32 {
        api,
        code: e.code().0 as u32,
    };
    let lnk_w = encode_wide_z(lnk);

    let link: IShellLinkW = unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) }
        .map_err(|e| werr("CoCreateInstance(CLSID_ShellLink)", e))?;
    let persist: IPersistFile = link
        .cast()
        .map_err(|e| werr("QueryInterface(IPersistFile)", e))?;
    // STGM_READ=0:只读装载,坏 .lnk / 不是 .lnk 的文件在这里就 Err,不猜内容。
    unsafe { persist.Load(PCWSTR(lnk_w.as_ptr()), STGM_READ) }
        .map_err(|e| werr("IPersistFile::Load", e))?;

    // 缓冲区宽度取 MSDN 约定:路径 MAX_PATH(260),注释 INFOTIPSIZE(1024)。
    let mut path = [0u16; 260];
    let mut dir = [0u16; 260];
    let mut desc = [0u16; 1024];
    unsafe {
        // flags=0(SLGP_NORMALNONE):按存下的绝对路径原样解,不做 8.3 短名/相对优先转换,
        // 与创建侧 SetPath 的口径对称 —— 判 stale 要的是「它记的是哪条路径」。
        link.GetPath(&mut path, std::ptr::null_mut(), 0)
            .map_err(|e| werr("IShellLinkW::GetPath", e))?;
        link.GetWorkingDirectory(&mut dir)
            .map_err(|e| werr("IShellLinkW::GetWorkingDirectory", e))?;
        link.GetDescription(&mut desc)
            .map_err(|e| werr("IShellLinkW::GetDescription", e))?;
    }
    Ok(ShortcutInfo {
        target: decode_wide_z(&path, "IShellLinkW::GetPath")?,
        work_dir: decode_wide_z(&dir, "IShellLinkW::GetWorkingDirectory")?,
        description: wide_to_string(&desc, "IShellLinkW::GetDescription")?,
    })
}

/// NUL 结尾的宽缓冲区 → PathBuf。整窗无 NUL 说明被截断:宁可报 Err 也不交出半条路径
/// (半条路径会把「指向旧版本」误判成「指向当前」)。
#[cfg(windows)]
fn decode_wide_z(buf: &[u16], api: &str) -> Result<PathBuf> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    let Some(end) = buf.iter().position(|&c| c == 0) else {
        return Err(Error::Encoding(format!(
            "{api} 结果超出 {} 个 wchar,已截断,拒绝采信",
            buf.len()
        )));
    };
    Ok(PathBuf::from(OsString::from_wide(&buf[..end])))
}

/// NUL 结尾的宽缓冲区 → String(同上截断纪律;孤代理项不是合法 UTF-16,也拒)。
#[cfg(windows)]
fn wide_to_string(buf: &[u16], api: &str) -> Result<String> {
    let Some(end) = buf.iter().position(|&c| c == 0) else {
        return Err(Error::Encoding(format!(
            "{api} 结果超出 {} 个 wchar,已截断,拒绝采信",
            buf.len()
        )));
    };
    String::from_utf16(&buf[..end]).map_err(|_| Error::Encoding(format!("{api} 返回非法 UTF-16")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn clsid_comes_from_the_crate_not_a_hand_copied_literal() {
        // 回归闸:写快捷方式的 rclsid 必须是 windows 元数据里的 ShellLink coclass,
        // 且值等于本机注册表里 "Shortcut" 那个类工厂({00021401-…})。
        // 0x80040154 事故就是把 0x000213F0 当 CLSID 用——它既不是 CLSID 也不是本机注册过的 IID。
        use windows::Win32::UI::Shell::ShellLink;
        assert_eq!(
            ShellLink,
            windows::core::GUID::from_u128(0x0002_1401_0000_0000_C000_0000_0000_0046),
            "ShellLink coclass 常量若与注册表值不符,说明链接的元数据变了,必须重查"
        );
    }

    #[cfg(windows)]
    #[test]
    fn name_validation_rejects_path_escapes_before_any_io() {
        for bad in ["", "a\\b", "a/b", "a:b", "evil\0tail"] {
            assert!(
                validate_shortcut_name(bad).is_err(),
                "非法名 {bad:?} 必须拒"
            );
        }
        assert!(validate_shortcut_name("AirSnip 轻截").is_ok());
    }

    #[cfg(windows)]
    #[test]
    fn encode_wide_z_appends_single_nul() {
        let v = encode_wide_z(Path::new("C:\\x\\y.exe"));
        assert_eq!(v.last(), Some(&0u16));
        assert_eq!(v.iter().filter(|&&c| c == 0).count(), 1);
    }
}
