//! 托盘 ↔ 主窗接线(装配根专属:这里知道 UI,也知道 Core)。
//! 行为:左键=显隐切换;菜单[0]打开主界面(显+置前);菜单[1]退出(走完整退出编排);
//! `TrayEvent::Wake`=第二实例唤窗;`TrayEvent::QuitRequest`=`baigong --quit` 的落点。
//! 关窗(X)= 藏进托盘不退出(Slint close-requested → hide + KeepWindowShown)。

use std::sync::mpsc::Receiver;

use bg_win32::tray::{self, Tray, TrayEvent, TraySpec};
use slint::{CloseRequestResponse, ComponentHandle, Weak};
use ui_lib::AppWindow;

/// 起托盘线程;返回(句柄=持有即活, 事件接收端=泵取)。
pub fn attach(win: &AppWindow) -> anyhow::Result<(Tray, Receiver<TrayEvent>)> {
    let (tx, rx) = std::sync::mpsc::channel();
    let h = tray::start(
        TraySpec {
            tooltip: format!(
                "{} · {}",
                bg_kernel::PRODUCT.name_cn,
                bg_kernel::PRODUCT.name_en
            ),
            menu: vec!["打开主界面".into(), "退出".into()],
            // 真图标:UI 资产 → 像素(解码/缩放在 trayicon,单源 = ui_lib::LOGO_PNG)。
            // 失败上抛:托盘起不来就明说,不静默换回系统占位图(机主抱怨的正是「没图标」)。
            icon: Some(crate::trayicon::tray_icon().map_err(|e| anyhow::anyhow!("托盘图标: {e}"))?),
        },
        tx,
    )
    .map_err(|e| anyhow::anyhow!("托盘: {e}"))?;
    tracing::info!("tray attached (message-only 窗 + Shell_NotifyIcon)");

    // X 关窗 → 藏进托盘(事件循环继续;真退出走菜单「退出」)。
    // 用 Slint 官方语义 `HideWindow`:它负责"隐藏 + 循环继续"。
    // 旧写法在回调里手动 hide() 再返回 KeepWindowShown,实测关窗仍把进程带走
    // 且跳过退出编排(阶段 4 真机 WM_CLOSE 验出)。
    let weak: Weak<AppWindow> = win.as_weak();
    win.window().on_close_requested(move || {
        if weak.upgrade().is_none() {
            return CloseRequestResponse::KeepWindowShown;
        }
        CloseRequestResponse::HideWindow
    });
    Ok((h, rx))
}

/// 16ms 泵取干:托盘事件 → 窗口动作。
pub fn pump(weak: &Weak<AppWindow>, rx: &mut Receiver<TrayEvent>, on_quit: &dyn Fn()) {
    while let Ok(ev) = rx.try_recv() {
        match ev {
            TrayEvent::LeftUp => match weak.upgrade() {
                Some(w) if w.window().is_visible() => hide(&w),
                Some(w) => show_front(&w),
                None => {}
            },
            TrayEvent::Command(i) => match i {
                0 => {
                    if let Some(w) = weak.upgrade() {
                        show_front(&w);
                    }
                }
                1 => on_quit(),
                other => tracing::debug!(other, "未知托盘菜单项"),
            },
            // 第二实例启动 → 唤回本实例主窗。**不是** LeftUp 的显隐切换:
            // 用户正看着主窗时又双击了一次 exe,切换会把它正在看的窗口藏掉。
            TrayEvent::Wake => {
                tracing::info!("收到第二实例的唤窗请求 —— 显示并置前主窗");
                if let Some(w) = weak.upgrade() {
                    show_front(&w);
                }
            }
            // `baigong --quit` 的落点:交回装配根的 quit 闭包(= quit_event_loop),
            // 真退出(kill_tree/journal/托盘收线程)在 main 的退出编排里。
            TrayEvent::QuitRequest => {
                tracing::info!("收到退出请求(baigong --quit)—— 走完整退出编排");
                on_quit();
            }
            TrayEvent::RightUp => {}
        }
    }
}

fn hide(w: &AppWindow) {
    let _ = w.window().hide();
}

fn show_front(w: &AppWindow) {
    let _ = w.window().show();
    // 置前:raw HWND → activate(SW_RESTORE+SetForegroundWindow);句柄拿不到不致命
    if let Some(hwnd) = hwnd_of(w) {
        let _ = bg_win32::window::activate(hwnd);
    }
}

fn hwnd_of(w: &AppWindow) -> Option<isize> {
    use raw_window_handle::{HasWindowHandle as _, RawWindowHandle};
    let handle = w.window().window_handle();
    let guarded = handle.window_handle().ok()?;
    match guarded.as_raw() {
        RawWindowHandle::Win32(w32) => Some(w32.hwnd.get()),
        _ => None,
    }
}
