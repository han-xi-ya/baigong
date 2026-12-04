//! bg-win32 —— unsafe 只准出现在本 crate(REFACTOR §2 硬性纪律 1)。
//! 对外一律纯 Rust 类型(isize 句柄/String/PathBuf),`windows` 类型不得泄漏出边界。
//!
//! 已接通:S4 primitives(process::spawn/jobobject、single_instance、dpapi、metrics);
//! 服务型执行面 spawn.rs(stdio 三管道 + 继承白名单 + 追加式 env + SW_HIDE 双旗);
//! registry::system_uses_light_theme(主题探测)、shell::open_path 与 shell::open_url(ShellExecuteW 打开通道)、
//! shortcut::create_desktop_shortcut/create_shortcut_in(COM IShellLinkW 建链 + read_shortcut 回读)、
//! clipboard::set_text、window(枚举/置前/layered/区域裁剪)、terminate(单目标强杀 + 拒杀名单)、
//! msiexec/nsis/apppackage(安装通道参数与执行)、
//! **tray(Shell_NotifyIcon 真图标:RGBA→HICON、菜单、退场 NIM_DELETE+DestroyIcon)**。
//! 仍待接线(签名即边界,返回 [`error::Error::NotWired`]):
//! pipes 三条命名管道信使(CreateNamedPipeW/CallNamedPipe/hidden spawn)、
//! elevate(ShellExecuteW runas + GetTokenInformation)、
//! registry 其余读写(set_string/get_string/delete_value/set_autostart)。

pub mod apppackage;
pub mod clipboard;
pub mod dpapi;
pub mod elevate;
pub mod error;
pub mod handle;
pub mod jobobject;
pub mod metrics;
/// MSI 管理映像提取通道（`/a … TARGETDIR=`，非系统安装）：参数构造口与执行口分离，测试零执行。
pub mod msiexec;
/// NSIS 静默安装通道（`/S /D=` 原始命令行）+ HKCU 卸载表外部安装卫兵（只读）+ 卸载版本防呆。
pub mod nsis;
pub mod pipes;
pub mod process;
pub mod registry;
pub mod shell;
pub mod shortcut;
pub mod single_instance;
/// 服务型执行面(stdio 管道/env 块/句柄继承取证);CreateProcessW 本体仍在 [`process::spawn`]。
pub mod spawn;
/// 显式、单目标的进程结束面(拒杀名单 + 身份回显 + 优雅→宽限→强杀 + 审计记录):
/// 与 `bg_process::guard::Guard::stop` 是**两个不同的入口**,外部实例的强杀只走这里。
pub mod terminate;
pub mod tray;
pub mod window;

pub use error::{Error, Result};
pub use handle::OwnedHandle;
pub use jobobject::Job;
pub use process::{SpawnOptions, Spawned};
pub use spawn::StdioChannel;

/// 各模块信使/托盘统一用的自定义消息基址(hanxi WM_APP 系列平移)。
pub const WM_APP_BASE: u32 = 0x8000;

/// 追加扩展样式(只 OR 不清;轮盘 TOOLWINDOW|TOPMOST 用)。
#[cfg(windows)]
pub(crate) fn set_ex_style_force(
    hwnd: windows::Win32::Foundation::HWND,
    add: windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE,
) -> crate::Result<()> {
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, GWL_EXSTYLE,
    };
    unsafe {
        let cur = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, cur | add.0 as isize);
    }
    Ok(())
}

/// UTF-16 + NUL(本 crate 内部公用;宽字符转换不出边界)。
pub(crate) fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// 最近 Win32 错误码(SetInformation 系部分函数只设 last error 不返 HRESULT)。
#[cfg(windows)]
pub(crate) fn last_error() -> u32 {
    unsafe { windows::Win32::Foundation::GetLastError().0 }
}
