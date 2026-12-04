//! 桌面快捷方式创建(.lnk)——托管工具「一键放到桌面」的通道,无安装器补装机心智。
//!
//! 与 hanxi 同口径(参考 `hanxi/internal/platform/windows/shortcut.go`,只读):
//! 桌面目录经系统 API 解析(OneDrive 重定向桌面同样命中,绝不硬编码
//! `%USERPROFILE%\Desktop`);同名已存在则覆盖;目标不存在直接报错,不造指空气的快捷方式。
//! 实现差异:hanxi 走 WScript.Shell IDispatch 是为了绕开手写 vtable,本 crate 用
//! windows 0.62 的 IShellLinkW/IPersistFile 强类型接口,无脚本宿主依赖。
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

/// 在桌面创建指向 `target` 的快捷方式 `<name>.lnk`(同名覆盖),返回 .lnk 真实落盘路径。
/// `work_dir` 为快捷方式启动工作目录(托管工具传版本隔离目录);图标取 target 本体。
/// `target` 必须已存在——宁可不建,不造指向空气的快捷方式。
///
/// 每步失败都映射为带 api 名的 [`Error::Win32`]/[`Error::Encoding`],不谎报 Ok;
/// 非 Windows 返回 [`Error::NotWired`]。
#[cfg(windows)]
pub fn create_desktop_shortcut(name: &str, target: &Path, work_dir: &Path) -> Result<PathBuf> {
    use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};

    validate_shortcut_name(name)?;
    if !target.exists() {
        // 前置校验,不是 API 返回码:ERROR_FILE_NOT_FOUND(2) 表「目标不存在」语义。
        return Err(Error::Win32 {
            api: "CreateDesktopShortcut(target 不存在)",
            code: 2,
        });
    }
    let lnk_path = desktop_dir()?.join(format!("{name}.lnk"));

    // ShellLink 是 STA 进程内组件;返回值三种命运(与 hanxi 同款处理):
    // - S_OK:本调用完成初始化 → 结束时必须 CoUninitialize 配对;
    // - S_FALSE:本线程此前已 CoInitialize(计数 +1)→ 同样必须配对 Uninitialize;
    // - RPC_E_CHANGED_MODE:线程已被其他模式(如 MTA)初始化 → 借用现有状态继续,
    //   但本调用没拿到计数,绝不能调 CoUninitialize(会把别人的初始化拆了);
    // - 其余 HRESULT:真失败,直接上抛,同样不调 CoUninitialize。
    let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let owned = if hr.is_ok() {
        // windows_core::HRESULT::is_ok 把 S_FALSE 也计为成功(≥0),正是配对语义要的。
        true
    } else if hr == RPC_E_CHANGED_MODE {
        false
    } else {
        return Err(Error::Win32 {
            api: "CoInitializeEx",
            code: hr.0 as u32,
        });
    };

    let created = create_link(&lnk_path, name, target, work_dir);
    if owned {
        unsafe { CoUninitialize() };
    }
    created.map(|()| lnk_path)
}

#[cfg(not(windows))]
pub fn create_desktop_shortcut(_name: &str, _target: &Path, _work_dir: &Path) -> Result<PathBuf> {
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

/// COM 已就绪的线程上完成:CoCreateInstance → SetPath/WorkingDirectory/
/// Description/IconLocation → QI IPersistFile → Save(同名覆盖由文件系统写入天然保证)。
#[cfg(windows)]
fn create_link(lnk_path: &Path, name: &str, target: &Path, work_dir: &Path) -> Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::{Error as WinError, Interface, PCWSTR};
    use windows::Win32::System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER};
    use windows::Win32::UI::Shell::IShellLinkW;

    let werr = |api: &'static str, e: WinError| Error::Win32 {
        api,
        code: e.code().0 as u32,
    };

    // Windows 路径原生 UTF-16:encode_wide 直通(同 shell.rs open_path 纪律)。
    let wide = |p: &Path| -> Vec<u16> {
        p.as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    };
    let target_w = wide(target);
    let work_w = wide(work_dir);
    let lnk_w = wide(lnk_path);
    let desc_w = crate::utf16(name);

    // CLSID_ShellLink {000213F0-0000-0000-C000-000000000046}。windows 0.62 未导出
    // 该 coclass 常量(只导出接口 IID),按 MSDN 值就地定义。
    const CLSID_SHELL_LINK: windows::core::GUID =
        windows::core::GUID::from_u128(0x0002_13F0_0000_0000_C000_0000_0000_0046);

    let link: IShellLinkW =
        unsafe { CoCreateInstance(&CLSID_SHELL_LINK, None, CLSCTX_INPROC_SERVER) }
            .map_err(|e| werr("CoCreateInstance(CLSID_ShellLink)", e))?;

    unsafe {
        link.SetPath(PCWSTR(target_w.as_ptr()))
            .map_err(|e| werr("IShellLinkW::SetPath", e))?;
        link.SetWorkingDirectory(PCWSTR(work_w.as_ptr()))
            .map_err(|e| werr("IShellLinkW::SetWorkingDirectory", e))?;
        link.SetDescription(PCWSTR(desc_w.as_ptr()))
            .map_err(|e| werr("IShellLinkW::SetDescription", e))?;
        // 图标取目标 exe 首帧(hanxi 同口径:IconLocation = "target, 0")。
        link.SetIconLocation(PCWSTR(target_w.as_ptr()), 0)
            .map_err(|e| werr("IShellLinkW::SetIconLocation", e))?;
        let persist: IPersistFile = link
            .cast()
            .map_err(|e| werr("QueryInterface(IPersistFile)", e))?;
        // Save 的第二参 fRemember=true:让 shell 记录此文件(CSIDL 语义下的 MRU),
        // 落盘本身按 lnk_w 全路径覆盖写,同名旧 .lnk 直接被替换。
        persist
            .Save(PCWSTR(lnk_w.as_ptr()), true)
            .map_err(|e| werr("IPersistFile::Save", e))?;
    }
    Ok(())
}
