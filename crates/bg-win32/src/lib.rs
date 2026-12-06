//! bg-win32 —— unsafe 只准出现在本 crate(REFACTOR §2 硬性纪律 1)。
//! 对外一律纯 Rust 类型(isize 句柄/String/PathBuf),`windows` 类型不得泄漏出边界。
//!
//! 已接通:S4 primitives(process::spawn/jobobject、single_instance、dpapi、metrics);
//! 服务型执行面 spawn.rs(stdio 三管道 + 继承白名单 + 追加式 env + SW_HIDE 双旗);
//! registry::system_uses_light_theme(主题探测)、shell::open_path 与 shell::open_url(ShellExecuteW 打开通道)、
//! shortcut::create_desktop_shortcut/create_shortcut_in(COM IShellLinkW 建链 + read_shortcut 回读)、
//! clipboard::set_text、window(枚举/置前/layered/区域裁剪)、terminate(单目标强杀 + 拒杀名单)、
//! msiexec/nsis/apppackage(安装通道参数与执行)、
//! **tray(Shell_NotifyIcon 真图标:RGBA→HICON、菜单、退场 NIM_DELETE+DestroyIcon)**、
//! **hotkey(A3 全局热键:RegisterHotKey + 专属消息窗线程 + Drop 逐条注销)**、
//! **notify(B12 系统通知:NIF_INFO 气泡,复用托盘已挂图标;无图标如实 Err)**、
//! **volume(卷剩余空间:GetDiskFreeSpaceExW → 可用/总字节 + 失败分类)**、
//! **time(本地时区偏置:GetDynamicTimeZoneInformation → 分钟,喂日志档名)**、
//! **elevate(A2 提权:ShellExecuteW runas + 令牌 `TokenElevation`;参数块两侧分歧即拒)**、
//! **registry(A7 读写:HKCU `REG_SZ` 写读删 + 开机自启 Run 键;HKLM 写一律前置拒)**、
//! **iconfile(N9 运行期提取轨:从已装机的 PE 只读取图标像素,五档失败口径;像素只进内存)**。
//! 仍待接线(签名即边界,返回 [`error::Error::NotWired`]):
//! pipes 三条命名管道信使(CreateNamedPipeW/CallNamedPipe/hidden spawn)。

pub mod apppackage;
pub mod clipboard;
/// 显示器面(`EnumDisplayDevicesW` + `EnumDisplaySettingsW`,只读):档案面的设备名/分辨率/刷新率/色深/主屏。
pub mod display;
pub mod dpapi;
pub mod elevate;
pub mod error;
pub mod handle;
/// A3 全局热键(`RegisterHotKey` + 专属消息窗线程 + RAII 注销)。
pub mod hotkey;
/// 运行期提取轨(`rt:`):从已装机的 PE 取图标像素,只读、只进内存、失败分档出声。
pub mod iconfile;
pub mod jobobject;
// 局域网取数件(D57a ⑥ 的装配根半边):GetIpNetTable2 邻居表 + IcmpSendEcho2 探测,
// 四态(存活/无回音/超时/发不出去)分家不互折;判据在 bg-win32/tests/lanprobe.rs。
pub mod lanprobe;
pub mod metrics;
/// MSI 管理映像提取通道（`/a … TARGETDIR=`，非系统安装）：参数构造口与执行口分离，测试零执行。
pub mod msiexec;
/// 网卡面(`GetAdaptersAddresses`,只读配置表):接口名/描述/MAC/MTU/状态/单播地址。
pub mod netif;
pub mod nettab;
/// B12 系统通知(`Shell_NotifyIconW` 的 `NIF_INFO` 气泡,复用托盘已挂的图标)。
pub mod notify;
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
/// 系统档案取数件(`GetComputerNameExW`/`GlobalMemoryStatusEx`/`GetTickCount64`/
/// `GetLogicalProcessorInformationEx`/`GetNativeSystemInfo`):全部只读,解析层与 syscall 层分开。
pub mod sysinfo;
/// 显式、单目标的进程结束面(拒杀名单 + 身份回显 + 优雅→宽限→强杀 + 审计记录):
/// 与 `bg_process::guard::Guard::stop` 是**两个不同的入口**,外部实例的强杀只走这里。
pub mod terminate;
/// 本地时区偏置(`GetDynamicTimeZoneInformation`):日志按日期轮转的档名要与机主的"今天"对齐。
pub mod time;
pub mod tray;
/// 卷剩余空间探针(`GetDiskFreeSpaceExW`):下载/解包动手前的预检接缝。
pub mod volume;
// wifi = 已保存 WiFi 配置的只读取数件(D57a ③):netsh wlan 输出的纯函数解析层 + 子进程层。
pub mod wifi;
pub mod window;
// wsl = WSL 发行版列表与启停的取数件(D57a ⑪ 首片):五式固定 argv、UTF-16LE 无 BOM 判别、
// 三路取数归一与 issued/confirmed 两位分立回执;判据在 bg-win32/tests/wsl.rs。
pub mod wsl;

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

/// `HRESULT` → **原始 win32 错误码**。
///
/// windows-0.62 把返回 BOOL 的那批函数包成 `Result<()>`,失败时的 `HRESULT` 是
/// `HRESULT_FROM_WIN32(GetLastError())`,即 `0x8007xxxx`。直接把整块上抛,上层拿到的是
/// `0x80070003` 这种**在 winerror.h 里查不到的数**;折回低 16 位(3 = `ERROR_PATH_NOT_FOUND`)
/// 才对得上文档,也才分得清类。不是 FACILITY_WIN32 的 HRESULT 原样带出(没得折)。
#[cfg(windows)]
pub(crate) fn win32_code(status: &windows::core::HRESULT) -> u32 {
    unwrap_hresult(status.0 as u32)
}

/// 已折成 `u32` 的码做同一件事(纯函数,非 Windows 的分类表也走这里)。
/// 判据是**高 16 位** = `0x8007`(`SEVERITY_ERROR` + `FACILITY_WIN32`),低 16 位才是原号:
/// `0x8007_0581` → 1409(`ERROR_HOTKEY_ALREADY_REGISTERED`)。写成 `0xFFFF_FF00` 会把
/// 原号 ≥0x100 的码全部漏折,那是查不到源的哑谜。
pub(crate) const fn unwrap_hresult(code: u32) -> u32 {
    if code & 0xFFFF_0000 == 0x8007_0000 {
        code & 0x0000_FFFF
    } else {
        code
    }
}
