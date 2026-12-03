//! 托盘(Shell_NotifyIcon)——消息专属窗 + 独立消息泵线程。
//! 线程模型:本线程建窗、收 WM_TRAY、弹菜单(TrackPopupMenu 必须阻塞属主线程);
//! 事件折成 TrayEvent 走 std mpsc 给 bg-app 16ms 泵;stop = PostThreadMessage(WM_QUIT) + join。
//! 图标:骨架期 IDI_APPLICATION;波 1 接运行时图标提取链(零入库红线)。

use std::sync::mpsc::Sender;

/// 托盘事件(bg-app 泵消费)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayEvent {
    /// 左键抬起(显隐主窗语义在 bg-app)
    LeftUp,
    /// 右键抬起但菜单未选中(点了外面/按 Esc)
    RightUp,
    /// 菜单项选中(index = TraySpec.menu 下标)
    Command(usize),
}

pub struct TraySpec {
    pub tooltip: String,
    /// 菜单项按序;选中回传 Command(index)
    pub menu: Vec<String>,
}

pub(crate) const TRAY_CLASS: &str = "BaigongTrayWnd";
pub(crate) const TRAY_MSG: u32 = crate::WM_APP_BASE + 1;
pub(crate) const MENU_BASE: usize = 1000;
const WM_QUIT: u32 = 0x0012;

thread_local! {
    static TRAY_SENDER: std::cell::RefCell<Option<Sender<TrayEvent>>> = const { std::cell::RefCell::new(None) };
    static TRAY_TIP: std::cell::RefCell<Vec<u16>> = const { std::cell::RefCell::new(Vec::new()) };
    static TRAY_MENU: std::cell::RefCell<Vec<Vec<u16>>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// 托盘持有者:Drop 即收线程(幂等)。
pub struct Tray {
    thread: Option<std::thread::JoinHandle<()>>,
    tid: u32,
}

impl Drop for Tray {
    fn drop(&mut self) {
        stop_inner(self);
    }
}

/// 启动托盘线程并挂图标。失败带 API 码(注册/建窗/NIM_ADD 任一环节)。
#[cfg(windows)]
pub fn start(spec: TraySpec, tx: Sender<TrayEvent>) -> crate::Result<Tray> {
    let tip = crate::utf16(&spec.tooltip);
    let menu: Vec<Vec<u16>> = spec.menu.iter().map(|m| crate::utf16(m)).collect();

    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<crate::Result<u32>>();
    let thread = std::thread::Builder::new()
        .name("bg-tray".into())
        .spawn(move || {
            TRAY_SENDER.with(|s| *s.borrow_mut() = Some(tx));
            TRAY_TIP.with(|t| *t.borrow_mut() = tip);
            TRAY_MENU.with(|m| *m.borrow_mut() = menu);
            run_pump(ready_tx)
        })
        .map_err(|_| crate::Error::Win32 {
            api: "tray spawn",
            code: 0,
        })?;
    let tid = ready_rx.recv().map_err(|_| crate::Error::Win32 {
        api: "tray ready",
        code: 0,
    })??;
    Ok(Tray {
        thread: Some(thread),
        tid,
    })
}

/// 线程体:建类/建窗/挂图标 → 回报 tid → 消息泵 → 退场清理。
#[cfg(windows)]
fn run_pump(ready_tx: std::sync::mpsc::Sender<crate::Result<u32>>) {
    if let Err(e) = run_pump_inner(ready_tx) {
        eprintln!("bg-tray: {e}");
    }
}

#[cfg(windows)]
fn run_pump_inner(ready_tx: std::sync::mpsc::Sender<crate::Result<u32>>) -> crate::Result<()> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{HINSTANCE, HWND};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::Shell::{
        Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DispatchMessageW, GetMessageW, LoadIconW, RegisterClassExW,
        UnregisterClassW, HWND_MESSAGE, IDI_APPLICATION, MSG, WNDCLASSEXW,
    };

    let build: crate::Result<HWND> = unsafe {
        let hinst = GetModuleHandleW(None).map_err(|e| crate::Error::Win32 {
            api: "GetModuleHandleW",
            code: e.code().0 as u32,
        })?;
        let cls = crate::utf16(TRAY_CLASS);
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(tray_wndproc),
            hInstance: HINSTANCE(hinst.0),
            lpszClassName: PCWSTR(cls.as_ptr()),
            ..Default::default()
        };
        if RegisterClassExW(&wc) == 0 {
            return Err(crate::Error::Win32 {
                api: "RegisterClassExW",
                code: crate::last_error(),
            });
        }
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
            Some(HINSTANCE(hinst.0)),
            None,
        )
        .map_err(|e| crate::Error::Win32 {
            api: "CreateWindowExW",
            code: e.code().0 as u32,
        })?;

        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: TRAY_MSG,
            hIcon: LoadIconW(None, IDI_APPLICATION).unwrap_or_default(),
            ..Default::default()
        };
        TRAY_TIP.with(|t| {
            let tip = t.borrow();
            let n = tip.len().min(127);
            nid.szTip[..n].copy_from_slice(&tip[..n]);
        });
        if !Shell_NotifyIconW(NIM_ADD, &nid).as_bool() {
            return Err(crate::Error::Win32 {
                api: "Shell_NotifyIconW(add)",
                code: crate::last_error(),
            });
        }
        Ok(hwnd)
    };

    let tid = unsafe { GetCurrentThreadId() };
    let hwnd = match build {
        Ok(h) => {
            let _ = ready_tx.send(Ok(tid));
            h
        }
        Err(e) => {
            let _ = ready_tx.send(Err(e));
            return Ok(());
        }
    };

    // 消息泵:DispatchMessage 必须(WM_TRAY/WM_DESTROY 经它进 WndProc;
    // GetMessage 收 PostThreadMessage(WM_QUIT)——不绑定特定窗口)
    unsafe {
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = DispatchMessageW(&msg);
        }
        // 退场删图标(孤儿残影 = 托盘界的"孤儿=0"纪律)
        let nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            ..Default::default()
        };
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
        let cls = crate::utf16(TRAY_CLASS);
        if let Ok(hinst) = GetModuleHandleW(None) {
            let _ = UnregisterClassW(PCWSTR(cls.as_ptr()), Some(HINSTANCE(hinst.0)));
        }
    }
    Ok(())
}

#[cfg(windows)]
unsafe extern "system" fn tray_wndproc(
    hwnd: windows::Win32::Foundation::HWND,
    msg: u32,
    wparam: windows::Win32::Foundation::WPARAM,
    lparam: windows::Win32::Foundation::LPARAM,
) -> windows::Win32::Foundation::LRESULT {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{LPARAM, POINT, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, DefWindowProcW, DestroyMenu, GetCursorPos,
        SetForegroundWindow, TrackPopupMenu, MF_STRING, TPM_BOTTOMALIGN, TPM_LEFTALIGN,
        TPM_RETURNCMD, WM_LBUTTONUP, WM_RBUTTONUP,
    };

    if msg != TRAY_MSG {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    let _ = (WPARAM(0), LPARAM(0));
    let ev = match (lparam.0 & 0xFFFF) as u32 {
        WM_LBUTTONUP => Some(TrayEvent::LeftUp),
        WM_RBUTTONUP => unsafe {
            // 菜单必须在属主线程弹(TrackPopupMenu 同步阻塞本线程)
            match CreatePopupMenu() {
                Ok(menu) => {
                    TRAY_MENU.with(|m| {
                        let items = m.borrow();
                        for (i, item) in items.iter().enumerate() {
                            let _ =
                                AppendMenuW(menu, MF_STRING, MENU_BASE + i, PCWSTR(item.as_ptr()));
                        }
                    });
                    let mut pt = POINT::default();
                    let _ = GetCursorPos(&mut pt);
                    // 经典坑:不置前台,菜单失焦不消失
                    let _ = SetForegroundWindow(hwnd);
                    let cmd = TrackPopupMenu(
                        menu,
                        TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD,
                        pt.x,
                        pt.y,
                        None,
                        hwnd,
                        None,
                    );
                    let _ = DestroyMenu(menu);
                    if cmd.0 > 0 {
                        Some(TrayEvent::Command((cmd.0 as usize) - MENU_BASE))
                    } else {
                        Some(TrayEvent::RightUp)
                    }
                }
                Err(_) => Some(TrayEvent::RightUp),
            }
        },
        _ => None,
    };
    if let Some(ev) = ev {
        TRAY_SENDER.with(|s| {
            if let Some(tx) = s.borrow().as_ref() {
                let _ = tx.send(ev);
            }
        });
    }
    windows::Win32::Foundation::LRESULT(0)
}

#[cfg(not(windows))]
fn run_pump(_ready_tx: std::sync::mpsc::Sender<crate::Result<u32>>) {}

#[cfg(not(windows))]
pub fn start(_spec: TraySpec, _tx: Sender<TrayEvent>) -> crate::Result<Tray> {
    Err(crate::Error::NotWired {
        api: "Shell_NotifyIconW",
    })
}

#[cfg(not(windows))]
pub struct Tray {
    thread: Option<std::thread::JoinHandle<()>>,
}

#[cfg(not(windows))]
impl Drop for Tray {
    fn drop(&mut self) {}
}

/// 停托盘线程(WM_QUIT → 泵退 → 删图标 → join)。幂等;Drop 自动走这里。
pub fn stop(tray: &mut Tray) {
    stop_inner(tray);
}

#[cfg(windows)]
fn stop_inner(tray: &mut Tray) {
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::PostThreadMessageW;

    if let Some(t) = tray.thread.take() {
        unsafe {
            let _ = PostThreadMessageW(tray.tid, WM_QUIT, WPARAM(0), LPARAM(0));
        }
        let _ = t.join();
    }
}

#[cfg(not(windows))]
fn stop_inner(tray: &mut Tray) {
    let _ = tray.thread.take();
}
