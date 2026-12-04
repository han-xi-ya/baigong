//! 跨进程控制通道(第二实例唤窗 / `baigong --quit` 退出请求)的取证:**类名注入档** +
//! 自建探针消息窗。
//!
//! 红线(档案 #32):**绝不调 `tray::wake()` / `tray::quit()`** —— 那会找到机主正在跑的
//! 百工实例,并把它的窗口弹到前台或直接把它退出。这里只喂自造的类名,窗口自产自销。
//! 判据形状与 `tests/pid_window.rs` 同一族:只动本进程自己造的窗。
#![cfg(windows)]

use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use bg_win32::tray::{self, QUIT_MESSAGE, WAKE_MESSAGE};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, PeekMessageW,
    RegisterClassExW, UnregisterClassW, HWND_MESSAGE, MSG, PM_REMOVE, WNDCLASSEXW,
};

/// 探针窗收到的消息号(0 = 什么都没收到)。
static GOT: AtomicU32 = AtomicU32::new(0);

unsafe extern "system" fn probe_wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WAKE_MESSAGE || msg == QUIT_MESSAGE {
        GOT.store(msg, Ordering::SeqCst);
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// 一个自造的探针消息窗(消息-only = 屏幕上不存在任何东西,不会闪一下)。
/// Drop 负责 DestroyWindow + UnregisterClass,不留注册表垃圾给下一次跑。
struct Probe {
    class: String,
    cls: Vec<u16>,
    hwnd: HWND,
    inst: HINSTANCE,
}

impl Probe {
    fn new(tag: &str) -> Self {
        let class = format!("BgTrayProbe-{tag}-{}", std::process::id());
        let cls = utf16(&class);
        let hinst = unsafe { GetModuleHandleW(None) }.expect("取模块句柄");
        let inst = HINSTANCE(hinst.0);
        let hwnd = unsafe {
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(probe_wndproc),
                hInstance: inst,
                lpszClassName: PCWSTR(cls.as_ptr()),
                ..Default::default()
            };
            assert_ne!(RegisterClassExW(&wc), 0, "注册探针类失败");
            CreateWindowExW(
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
            .expect("建探针消息窗")
        };
        GOT.store(0, Ordering::SeqCst);
        Self {
            class,
            cls,
            hwnd,
            inst,
        }
    }

    /// 泵到 `want` 消息号被 WndProc 记下来为止(有界:1 秒内收不到就是没送到,
    /// 不给"偶尔能收到"留活口)。
    fn pump_until(&self, want: u32) {
        let deadline = Instant::now() + Duration::from_secs(1);
        while GOT.load(Ordering::SeqCst) != want && Instant::now() < deadline {
            let mut msg = MSG::default();
            unsafe {
                if PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    let _ = DispatchMessageW(&msg);
                }
            }
        }
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
            let _ = UnregisterClassW(PCWSTR(self.cls.as_ptr()), Some(self.inst));
        }
    }
}

/// **唤窗命中路径**:`wake_in(类名)` 必须把 `WAKE_MESSAGE` 投到那个窗的 WndProc。
/// 断言的是消息号本身,不是"收到了点什么"——投错消息号的唤窗等于什么都没唤。
#[test]
fn wake_delivers_the_wake_message_to_the_named_window() {
    let probe = Probe::new("wake");
    let sent = tray::wake_in(&probe.class);
    assert!(
        matches!(sent, Ok(true)),
        "在场窗找到就必须投递成功,实得 {sent:?}"
    );
    probe.pump_until(WAKE_MESSAGE);
    assert_eq!(
        GOT.load(Ordering::SeqCst),
        WAKE_MESSAGE,
        "探针窗没收到唤窗消息(通道断)"
    );
}

/// **退出命中路径**:`quit_in(类名)` 投的是 `QUIT_MESSAGE`,**不是**唤窗那条。
/// 两条消息号若混用,表现就是"`--quit` 只把窗口弹出来,进程永远退不掉"。
#[test]
fn quit_delivers_the_quit_message_not_the_wake_one() {
    let probe = Probe::new("quit");
    let sent = tray::quit_in(&probe.class);
    assert!(
        matches!(sent, Ok(true)),
        "在场窗找到就必须投递成功,实得 {sent:?}"
    );
    probe.pump_until(QUIT_MESSAGE);
    assert_eq!(
        GOT.load(Ordering::SeqCst),
        QUIT_MESSAGE,
        "探针窗收到的不是退出请求消息号"
    );
    assert_ne!(WAKE_MESSAGE, QUIT_MESSAGE, "两条消息号必须不同档");
}

/// **没找到路径**:不存在的类名必须 `Ok(false)`,调用方据此如实提示。
/// 把"没找到"报成成功 = 第二实例以为自己唤醒了窗口 / `--quit` 以为自己退出了进程。
#[test]
fn control_channel_reports_absent_window_as_false_not_success() {
    let missing = format!("BgNoSuchTrayProbeClass-{}", std::process::id());
    let w = tray::wake_in(&missing);
    assert!(
        matches!(w, Ok(false)),
        "唤窗:没有那个窗就必须报 false,实得 {w:?}"
    );
    let q = tray::quit_in(&missing);
    assert!(
        matches!(q, Ok(false)),
        "退出:没有那个窗就必须报 false,实得 {q:?}"
    );
    assert_eq!(GOT.load(Ordering::SeqCst), 0, "不该有任何窗收到消息");
}
