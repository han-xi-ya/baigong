//! 唤窗通道(第二实例 → 在场实例)的取证:**类名注入档** + 自建探针消息窗。
//!
//! 红线(档案 #32):**绝不调 `tray::wake()`** —— 那会找到机主正在跑的百工实例,
//! 并把它的主窗弹到前台。这里只喂自造的类名,窗口自产自销、用完即销。
//! 判据形状与 `tests/pid_window.rs` 同一族:只动本进程自己造的窗。
#![cfg(windows)]

use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use bg_win32::tray::{self, WAKE_MESSAGE};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HINSTANCE, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, PeekMessageW,
    RegisterClassExW, UnregisterClassW, HWND_MESSAGE, MSG, PM_REMOVE, WNDCLASSEXW,
};

/// 探针窗收到的消息号(0 = 什么都没收到)。
static GOT: AtomicU32 = AtomicU32::new(0);

unsafe extern "system" fn probe_wndproc(
    hwnd: windows::Win32::Foundation::HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
) -> LRESULT {
    if msg == WAKE_MESSAGE {
        GOT.store(msg, Ordering::SeqCst);
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// **命中路径**:`wake_in(类名)` 必须把 `WAKE_MESSAGE` 投到那个窗的 WndProc。
/// 断言的是消息号本身,不是"收到了点什么"——投错消息号的唤窗等于什么都没唤。
#[test]
fn wake_delivers_the_wake_message_to_the_named_window() {
    let class = format!("BgWakeProbe-{}", std::process::id());
    let cls = utf16(&class);
    let hinst = unsafe { GetModuleHandleW(None) }.expect("取模块句柄");
    let inst = HINSTANCE(hinst.0);

    unsafe {
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(probe_wndproc),
            hInstance: inst,
            lpszClassName: PCWSTR(cls.as_ptr()),
            ..Default::default()
        };
        assert_ne!(RegisterClassExW(&wc), 0, "注册探针类失败");
        // 消息-only 父窗 = 屏幕上不存在任何东西,不会闪一下(红线 #32)
        let hwnd = CreateWindowExW(
            Default::default(),
            PCWSTR(cls.as_ptr()),
            PCWSTR::null(),
            Default::default(),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            Some(inst),
            None,
        )
        .expect("建探针消息窗");

        // `Error` 没有 PartialEq(它带 api+code 的变体不该被拿来比字面量),
        // 所以这里按形状判,并把实得值打进 panic 消息(只求一次投递,不重复投)。
        let sent = tray::wake_in(&class);
        assert!(
            matches!(sent, Ok(true)),
            "在场窗找到就必须投递成功,实得 {sent:?}"
        );

        // 有界泵:1 秒内收不到就是没送到(不给"偶尔能收到"留活口)
        let deadline = Instant::now() + Duration::from_secs(1);
        while GOT.load(Ordering::SeqCst) != WAKE_MESSAGE && Instant::now() < deadline {
            let mut msg = MSG::default();
            if PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = DispatchMessageW(&msg);
            }
        }
        assert_eq!(
            GOT.load(Ordering::SeqCst),
            WAKE_MESSAGE,
            "探针窗没收到唤窗消息(通道断)"
        );
        GOT.store(0, Ordering::SeqCst);

        let _ = DestroyWindow(hwnd);
        let _ = UnregisterClassW(PCWSTR(cls.as_ptr()), Some(inst));
    }
}

/// **没找到路径**:不存在的类名必须 `Ok(false)`,调用方据此如实提示。
/// 把"没找到"报成成功 = 第二实例以为自己唤醒了窗口(机主看到的就是"双击没反应")。
#[test]
fn wake_reports_absent_window_as_false_not_success() {
    let missing = format!("BgNoSuchWakeClass-{}", std::process::id());
    let sent = tray::wake_in(&missing);
    assert!(
        matches!(sent, Ok(false)),
        "没有那个窗就必须报 false,实得 {sent:?}"
    );
    assert_eq!(GOT.load(Ordering::SeqCst), 0, "不该有任何窗收到消息");
}
