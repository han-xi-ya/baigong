//! 按 PID 收敛的窗口三件套离线用例(枚举 / 唤窗 / 投 WM_CLOSE)。
//! 运行:`cargo test -p bg-win32 --test pid_window`
//!
//! 纪律:**全程只动本测试进程自己的窗口** —— 窗口建在屏外(-32000, 1×1),
//! 机主桌面零可见变化;绝不给别的 pid 投任何消息、绝不结束任何进程
//! (hanxi docs/TROUBLESHOOTING.md:1925 #148 的病灶正是"拿别人的窗当自己的")。
//! 真机判据(会抢机主焦点)的单用例标 `#[ignore]`,须机主点头才跑。
//!
//! 判据出处:
//! - 枚举(hanxi internal/platform/windows/winfocus_windows.go:79-88 `focusableTopWindow`
//!   = 可见 + 标题非空,含最小化;:150-163 `HasFocusableTopWindowForPIDs` 同口径)
//! - 投递(hanxi internal/modules/flclash/instance/close_windows.go:23-30
//!   `postCloseByPID`:唯一判据 `wpid == pid`,**不过滤可见性**)

#![cfg(windows)]

use std::sync::mpsc;
use std::time::{Duration, Instant};

use bg_win32::window::{
    enum_top_windows, graceful_close_by_pid, is_visible, window_pid, windows_for_pid, TopWindow,
};

/// 窗口枚举/投递是系统全局态:同一二进制的用例互斥串行(前任 panic 不连锁,
/// 同 bg-process/tests/airsnip_real.rs 的口径)。否则 A 用例的"按自有 pid 广播"
/// 会把 B 用例刚建的窗一起关掉,断言随调度漂移。
static WIN_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
fn serialize() -> std::sync::MutexGuard<'static, ()> {
    WIN_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// 本进程 pid(所有投递目标都收敛到它)。
fn own_pid() -> u32 {
    std::process::id()
}

/// 必不存在的 pid:Windows 进程 ID 恒为 4 的倍数,奇数大值永不落地。
const NO_SUCH_PID: u32 = 999_999_999;

// ────────────────────────────── 建窗脚手架(仅本进程) ──────────────────────────────

/// 屏外坐标:窗口"可见"但不占机主任何一像素。
const OFFSCREEN: i32 = -32000;

unsafe extern "system" fn inert_wndproc(
    hwnd: windows::Win32::Foundation::HWND,
    msg: u32,
    wparam: windows::Win32::Foundation::WPARAM,
    lparam: windows::Win32::Foundation::LPARAM,
) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::UI::WindowsAndMessaging::DefWindowProcW;
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// 会收 WM_CLOSE 的窗过程:关窗 → 退出消息泵(用例 4 用它验真投递)。
unsafe extern "system" fn closing_wndproc(
    hwnd: windows::Win32::Foundation::HWND,
    msg: u32,
    wparam: windows::Win32::Foundation::WPARAM,
    lparam: windows::Win32::Foundation::LPARAM,
) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::UI::WindowsAndMessaging::{
        DefWindowProcW, DestroyWindow, PostQuitMessage, WM_CLOSE,
    };
    if msg == WM_CLOSE {
        let _ = unsafe { DestroyWindow(hwnd) };
        unsafe { PostQuitMessage(0) };
        windows::Win32::Foundation::LRESULT(0)
    } else {
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }
}

fn utf16z(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// 注册一个唯一类名的窗并建出来(不泵消息,故 WM_CLOSE 只入队不生效)。
fn spawn_window(tag: &str, title: Option<&str>, visible: bool) -> isize {
    let closing = tag == "closing";
    let class = utf16z(&format!("BaigongPidTest_{tag}_{}", own_pid()));
    let name = title.map(utf16z);

    unsafe {
        use windows::Win32::Foundation::HINSTANCE;
        use windows::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, RegisterClassExW, WNDCLASSEXW, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
        };

        let hinst = GetModuleHandleW(None).expect("GetModuleHandleW");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: if closing {
                Some(closing_wndproc)
            } else {
                Some(inert_wndproc)
            },
            hInstance: HINSTANCE(hinst.0),
            lpszClassName: windows::core::PCWSTR(class.as_ptr()),
            ..Default::default()
        };
        assert_ne!(RegisterClassExW(&wc), 0, "类名注册失败 {tag}");

        let style = if visible {
            WS_OVERLAPPEDWINDOW | WS_VISIBLE
        } else {
            WS_OVERLAPPEDWINDOW
        };
        let hwnd = CreateWindowExW(
            Default::default(),
            windows::core::PCWSTR(class.as_ptr()),
            match &name {
                Some(n) => windows::core::PCWSTR(n.as_ptr()),
                None => windows::core::PCWSTR::null(),
            },
            style,
            OFFSCREEN,
            OFFSCREEN,
            1,
            1,
            None,
            None,
            Some(HINSTANCE(hinst.0)),
            None,
        )
        .expect("CreateWindowExW");
        hwnd.0 as isize
    }
}

fn destroy_window(hwnd: isize) {
    use windows::Win32::Foundation::HWND;
    unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::DestroyWindow(HWND(
            hwnd as *mut core::ffi::c_void,
        ));
    }
}

/// 轮询直到本 pid 的可聚焦窗集合含 `hwnd`(建窗与枚举跨线程,给足 2s)。
fn wait_enumerable(hwnd: isize, want: bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        let hit = windows_for_pid(own_pid())
            .into_iter()
            .any(|w| w.hwnd == hwnd);
        if hit == want {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

// ────────────────────────────── 用例 ──────────────────────────────

/// 参数校验拒绝面:pid==0 一律不枚举、不投递、不唤 —— 外部实例纪律的底线
/// (hanxi ownPID() 非受管即交回 0,投递点 instance.go:99-101 静默跳过)。
#[test]
fn pid_zero_is_refused_by_every_primitive() {
    assert!(windows_for_pid(0).is_empty(), "pid 0 不得枚举出窗");
    assert_eq!(graceful_close_by_pid(0), 0, "pid 0 绝不投 WM_CLOSE");
    assert!(!bg_win32::window::focus_for_pid(0), "pid 0 不得唤窗");
}

/// 无窗 pid → 空集;同时钉住"归属判断":不存在任何窗的属主等于该 pid,
/// 故返回 0 投递 —— 若实现按进程名/类名广播,这里必然投出非零数。
#[test]
fn windowless_pid_enumerates_empty_and_posts_nothing() {
    let _serial = serialize();
    assert!(
        windows_for_pid(NO_SUCH_PID).is_empty(),
        "不存在的 pid 却枚举到窗:归属判据被绕过"
    );
    assert_eq!(
        graceful_close_by_pid(NO_SUCH_PID),
        0,
        "不存在的 pid 却投出了 WM_CLOSE(按名广播 = #148 病灶)"
    );
}

/// 枚举判据 + 归属边界(只动自家窗):
/// - 可见+有标题 → 在列(含最小化:此处用屏外可见窗代表,WS_VISIBLE 恒真);
/// - 隐藏窗、无标题窗 → 不在列;
/// - 别家 pid 的枚举结果绝不含自家窗,自家枚举也不含别家窗。
#[test]
fn windows_for_pid_applies_focusable_filter_and_ownership() {
    let _serial = serialize();
    let pid = own_pid();
    let titled = spawn_window("titled", Some("百工离线用例·屏外窗"), true);
    let hidden = spawn_window("hidden", Some("百工离线用例·隐藏窗"), false);
    let untitled = spawn_window("untitled", None, true);

    let got: Vec<TopWindow> = windows_for_pid(pid);
    let has = |want: isize| got.iter().any(|w| w.hwnd == want);
    assert!(has(titled), "可见+有标题窗未入列(判据 = winfocus :79-88)");
    assert!(
        !has(hidden),
        "隐藏窗被算作可聚焦窗(hanxi 判据须滤 IsWindowVisible)"
    );
    assert!(
        !has(untitled),
        "空标题窗被算作可聚焦窗(hanxi 判据须滤标题非空)"
    );
    assert!(
        got.iter().all(|w| w.pid == pid),
        "枚举结果混进别家 pid 的窗:wpid == pid 归属判断失效"
    );
    // 投递面不过滤可见性(hanxi postCloseByPID 同形制:消息窗/隐藏窗一起收)
    assert!(
        graceful_close_by_pid(pid) >= 3,
        "自有 pid 的隐藏/无标题窗未被投递:优雅通道被可见性判据误伤"
    );

    // 归属拒掉别家:取一条**只读**观察到的别家可见窗,断言两家的集合互不相交
    match enum_top_windows().unwrap_or_default().into_iter().next() {
        Some(foreign) => {
            assert_ne!(foreign.pid, pid, "enum_top_windows 应已排除本进程");
            let foreign_set = windows_for_pid(foreign.pid);
            assert!(
                !foreign_set.iter().any(|w| w.hwnd == titled),
                "别家 pid 的枚举里出现了自家窗(归属收敛破防)"
            );
            assert!(
                foreign_set.iter().all(|w| w.pid == foreign.pid),
                "别家枚举结果里出现第三方窗"
            );
            println!(
                "FOREIGN(只读): pid={} 窗数={} 自家窗零命中 ✓",
                foreign.pid,
                foreign_set.len()
            );
        }
        None => println!("SKIP: 环境无别家可见窗(会话 0/无人值守),外部边界断言未跑"),
    }

    assert!(is_visible(titled), "建窗本身不可见,用例前提不成立");
    for h in [titled, hidden, untitled] {
        destroy_window(h);
    }
}

/// 真投递闭环:本进程另一线程建窗并泵消息,`graceful_close_by_pid` 投出 WM_CLOSE
/// → 该窗自己关窗退出消息泵 → 句柄失效。全程只关自己建的屏外窗。
#[test]
fn graceful_close_by_pid_reaches_own_pumped_window() {
    let _serial = serialize();
    let (tx, rx) = mpsc::channel::<isize>();
    let pump = std::thread::spawn(move || {
        let hwnd = spawn_window("closing", Some("百工离线用例·待关窗"), true);
        tx.send(hwnd).expect("回报句柄");
        use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, GetMessageW, MSG};
        let mut msg = MSG::default();
        while unsafe { GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
            let _ = unsafe { DispatchMessageW(&msg) };
        }
    });

    let hwnd = rx
        .recv_timeout(Duration::from_secs(5))
        .expect("泵线程未建起窗");
    assert!(
        wait_enumerable(hwnd, true),
        "可见有标题窗 2s 内未进 windows_for_pid"
    );
    let posted = graceful_close_by_pid(own_pid());
    assert!(
        posted >= 1,
        "自有窗在场却一封未投:graceful_close_by_pid 失效"
    );
    pump.join().expect("泵线程未随 WM_CLOSE 收口");
    assert_eq!(
        window_pid(hwnd),
        0,
        "WM_CLOSE 到不了窗过程(返回 0 才证明已销毁)"
    );
    assert!(
        !windows_for_pid(own_pid()).iter().any(|w| w.hwnd == hwnd),
        "窗已销毁却仍在枚举结果里"
    );
}

/// 真机用例(默认不跑):**需机主点头** —— `focus_for_pid` 会 AttachThreadInput
/// 借前台特权抢焦点,运行时正在敲的键盘输入会被打断(hanxi foreground.go:19-27
/// 记录的正是这条手法的效果)。判据:屏外可见窗被置为前台窗。
/// 跑法:`cargo test -p bg-win32 --test pid_window -- --ignored --nocapture`
#[test]
#[ignore = "会抢机主前台焦点,需机主点头后单跑"]
fn focus_for_pid_brings_own_window_foreground() {
    let _serial = serialize();
    let hwnd = spawn_window("focus", Some("百工真机用例·唤窗"), true);
    assert!(wait_enumerable(hwnd, true), "窗未进可聚焦集合,唤窗无从命中");
    assert!(
        bg_win32::window::focus_for_pid(own_pid()),
        "focus_for_pid 未命中自有可见窗"
    );
    let fg = unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() };
    println!(
        "FOCUS: 目标窗 {hwnd:#x} 前台窗 {:?} 命中={}",
        fg.0 as isize,
        fg.0 as isize == hwnd
    );
    destroy_window(hwnd);
}
