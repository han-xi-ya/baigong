//! 窗口工具:枚举/标题、唤窗(activate)、分层窗样式(轮盘)、命中域、截图、WM_COPYDATA;
//! 按 PID 收敛的三件套(`windows_for_pid` 枚举 / `focus_for_pid` 唤窗 /
//! `graceful_close_by_pid` 投 WM_CLOSE)是类名不可预测程序(Flutter/Tauri/Electron)的唯一优雅通道。

use crate::{Error, Result};

pub const WM_COPYDATA: u32 = 0x004A;

/// 顶层窗口快照(枚举结果;isize 化 HWND 不出边界)。
#[derive(Debug, Clone)]
pub struct TopWindow {
    pub hwnd: isize,
    pub title: String,
    pub pid: u32,
}

/// 枚举全部顶层可见窗口(外部实例分档的数据源)。排除本进程。
/// 唤窗/按窗收敛**不用**本函数:它按 pid 反查会漏掉自有窗与隐藏消息窗,
/// 走 [`windows_for_pid`](同 hanxi 判据)与 [`graceful_close_by_pid`]。
#[cfg(windows)]
pub fn enum_top_windows() -> Result<Vec<TopWindow>> {
    use std::cell::RefCell;
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::System::Threading::GetCurrentProcessId;
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetAncestor, GetWindowLongW, GetWindowTextLengthW, GetWindowTextW,
        GetWindowThreadProcessId, IsWindowVisible, GA_ROOT, GWL_STYLE, WS_CHILD,
    };

    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> windows::core::BOOL {
        let out = unsafe { &*(lparam.0 as *const RefCell<Vec<TopWindow>>) };
        unsafe {
            if GetWindowLongW(hwnd, GWL_STYLE) & WS_CHILD.0 as i32 != 0 {
                return true.into();
            }
            if !IsWindowVisible(hwnd).as_bool() {
                return true.into();
            }
            // 只留根窗口(去 owner/子窗重复)
            if GetAncestor(hwnd, GA_ROOT).0 != hwnd.0 {
                return true.into();
            }
            let len = GetWindowTextLengthW(hwnd);
            if len <= 0 {
                return true.into();
            }
            let mut buf = vec![0u16; (len + 1) as usize];
            let n = GetWindowTextW(hwnd, &mut buf);
            let title = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            out.borrow_mut().push(TopWindow {
                hwnd: hwnd.0 as isize,
                title,
                pid,
            });
        }
        true.into()
    }

    let out: RefCell<Vec<TopWindow>> = RefCell::new(Vec::new());
    unsafe {
        EnumWindows(
            Some(cb),
            LPARAM(&out as *const RefCell<Vec<TopWindow>> as isize),
        )
        .map_err(|e| Error::Win32 {
            api: "EnumWindows",
            code: e.code().0 as u32,
        })?;
    }
    let mine = unsafe { GetCurrentProcessId() };
    Ok(out
        .into_inner()
        .into_iter()
        .filter(|w| w.pid != mine)
        .collect())
}

#[cfg(not(windows))]
pub fn enum_top_windows() -> Result<Vec<TopWindow>> {
    Err(Error::NotWired { api: "EnumWindows" })
}

/// 按标题模糊匹配顶层窗(不区分大小写;spec.window_title_like 的执行面)。
pub fn find_by_title_like(needle: &str) -> Result<Option<isize>> {
    let n = needle.to_lowercase();
    Ok(enum_top_windows()?
        .into_iter()
        .find(|w| w.title.to_lowercase().contains(&n))
        .map(|w| w.hwnd))
}

/// ShowWindow(SW_RESTORE)+SetForegroundWindow 组合。
#[cfg(windows)]
pub fn activate(hwnd: isize) -> Result<()> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{SetForegroundWindow, ShowWindow, SW_RESTORE};

    let h = HWND(hwnd as *mut core::ffi::c_void);
    unsafe {
        let _ = ShowWindow(h, SW_RESTORE);
        // 前台锁(Windows 限制):失败不致命,唤窗仍走 restore;真机闪窗兜底波0验
        let _ = SetForegroundWindow(h);
        Ok(())
    }
}

#[cfg(not(windows))]
pub fn activate(_hwnd: isize) -> Result<()> {
    Err(Error::NotWired {
        api: "SetForegroundWindow",
    })
}

/// 轮盘窗属性(quickmenu,SPIKE S2):置顶 + 工具窗(无任务栏)。
#[cfg(windows)]
pub fn make_quickmenu_style(hwnd: isize) -> Result<()> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, WS_EX_TOOLWINDOW,
        WS_EX_TOPMOST,
    };

    let h = HWND(hwnd as *mut core::ffi::c_void);
    unsafe {
        crate::set_ex_style_force(h, WS_EX_TOPMOST | WS_EX_TOOLWINDOW)?;
        SetWindowPos(
            h,
            Some(HWND_TOPMOST),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        )
        .map_err(|e| Error::Win32 {
            api: "SetWindowPos(topmost)",
            code: e.code().0 as u32,
        })
    }
}

#[cfg(not(windows))]
pub fn make_quickmenu_style(_hwnd: isize) -> Result<()> {
    Err(Error::NotWired {
        api: "SetWindowPos(topmost)",
    })
}

/// 强开分层(LAYERED + alpha 255):软件渲染器窗口透明路径的兜底开关。
/// 判据作用:验证 Slint 软件渲染 + LAYERED + region 三者共存无残影(不靠 winit 默认)。
#[cfg(windows)]
pub fn enable_layered(hwnd: isize) -> Result<bool> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{SetLayeredWindowAttributes, WS_EX_LAYERED};

    let h = HWND(hwnd as *mut core::ffi::c_void);
    unsafe {
        crate::set_ex_style_force(h, WS_EX_LAYERED)?;
        // bAlpha=255:全不透明,形状交给 region;若软件渲染器写了真 alpha,此调用无副作用
        Ok(SetLayeredWindowAttributes(
            h,
            windows::Win32::Foundation::COLORREF(0),
            255,
            windows::Win32::UI::WindowsAndMessaging::LWA_ALPHA,
        )
        .is_ok())
    }
}

#[cfg(not(windows))]
pub fn enable_layered(_hwnd: isize) -> Result<bool> {
    Err(Error::NotWired {
        api: "SetLayeredWindowAttributes",
    })
}

/// 客户区圆形命中域(SetWindowRgn;窗外不可点、不画 —— S2 判据核心)。
#[cfg(windows)]
pub fn set_client_circle(hwnd: isize, diameter: i32) -> Result<()> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Gdi::{CreateEllipticRgn, SetWindowRgn};

    unsafe {
        let rgn = CreateEllipticRgn(0, 0, diameter, diameter);
        let ok = SetWindowRgn(HWND(hwnd as *mut core::ffi::c_void), Some(rgn), true);
        if ok == 0 {
            return Err(Error::Win32 {
                api: "SetWindowRgn",
                code: crate::last_error(),
            });
        }
        Ok(())
    }
}

#[cfg(not(windows))]
pub fn set_client_circle(_hwnd: isize, _diameter: i32) -> Result<()> {
    Err(Error::NotWired {
        api: "SetWindowRgn",
    })
}

/// 清命中域(恢复全窗)。
#[cfg(windows)]
pub fn clear_region(hwnd: isize) -> Result<()> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Gdi::SetWindowRgn;

    unsafe {
        SetWindowRgn(HWND(hwnd as *mut core::ffi::c_void), None, true);
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn clear_region(_hwnd: isize) -> Result<()> {
    Err(Error::NotWired {
        api: "SetWindowRgn",
    })
}

/// 读扩展样式位(S2 断言用:TOPMOST/TOOLWINDOW/LAYERED)。
#[cfg(windows)]
pub fn ex_style_bits(hwnd: isize) -> u32 {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowLongPtrW, GWL_EXSTYLE};

    unsafe { GetWindowLongPtrW(HWND(hwnd as *mut core::ffi::c_void), GWL_EXSTYLE) as u32 }
}

#[cfg(not(windows))]
pub fn ex_style_bits(_hwnd: isize) -> u32 {
    0
}

/// 窗口矩形(物理像素,left/top/right/bottom)。
#[cfg(windows)]
pub fn window_rect(hwnd: isize) -> Result<(i32, i32, i32, i32)> {
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;

    let mut rc = RECT::default();
    unsafe {
        GetWindowRect(HWND(hwnd as *mut core::ffi::c_void), &mut rc).map_err(|e| Error::Win32 {
            api: "GetWindowRect",
            code: e.code().0 as u32,
        })?;
    }
    Ok((rc.left, rc.top, rc.right, rc.bottom))
}

#[cfg(not(windows))]
pub fn window_rect(_hwnd: isize) -> Result<(i32, i32, i32, i32)> {
    Err(Error::NotWired {
        api: "GetWindowRect",
    })
}

/// 屏幕点命中的窗口(WindowFromPoint;圆形命中判据:角点不得命中本窗)。
#[cfg(windows)]
pub fn window_at_point(x: i32, y: i32) -> Option<isize> {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::WindowsAndMessaging::WindowFromPoint;

    let h = unsafe { WindowFromPoint(POINT { x, y }) };
    if h.0.is_null() {
        None
    } else {
        Some(h.0 as isize)
    }
}

#[cfg(not(windows))]
pub fn window_at_point(_x: i32, _y: i32) -> Option<isize> {
    None
}

/// 抓屏指定矩形(BGRA;残影判色用。屏坐标 BitBlt:区域外=桌面像素,正是可见面)。
#[cfg(windows)]
pub fn capture_rect_rgba(x: i32, y: i32, w: i32, h: i32) -> Result<(u32, u32, Vec<u8>)> {
    use windows::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
        GetDIBits, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
        HGDIOBJ, SRCCOPY,
    };

    if w <= 0 || h <= 0 {
        return Err(Error::Win32 {
            api: "capture_rect",
            code: 0,
        });
    }
    unsafe {
        let screen = GetDC(None);
        if screen.is_invalid() {
            return Err(Error::Win32 {
                api: "GetDC(screen)",
                code: crate::last_error(),
            });
        }
        let mem = CreateCompatibleDC(Some(screen));
        if mem.is_invalid() {
            ReleaseDC(None, screen);
            return Err(Error::Win32 {
                api: "CreateCompatibleDC",
                code: crate::last_error(),
            });
        }
        let bmp = CreateCompatibleBitmap(screen, w, h);
        if bmp.0.is_null() {
            let _ = DeleteDC(mem);
            ReleaseDC(None, screen);
            return Err(Error::Win32 {
                api: "CreateCompatibleBitmap",
                code: crate::last_error(),
            });
        }
        let old: HGDIOBJ = SelectObject(mem, bmp.into());
        // CAPTUREBLT(0x40000000):纳入 DWM 分层/缩略图层;裸 SRCCOPY 在本机虚拟显卡
        // 合成路径下会 invalid-handle(实测),混合标志走另一条 GDI 路径
        let rop = windows::Win32::Graphics::Gdi::ROP_CODE(SRCCOPY.0 | 0x4000_0000);
        BitBlt(mem, 0, 0, w, h, Some(screen), x, y, rop).map_err(|e| Error::Win32 {
            api: "BitBlt",
            code: e.code().0 as u32,
        })?;

        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut buf = vec![0u8; (w as usize) * (h as usize) * 4];
        let got = GetDIBits(
            mem,
            bmp,
            0,
            h as u32,
            Some(buf.as_mut_ptr() as *mut core::ffi::c_void),
            &mut info,
            DIB_RGB_COLORS,
        );
        SelectObject(mem, old);
        let _ = DeleteObject(HGDIOBJ(bmp.0));
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
        if got == 0 {
            return Err(Error::Win32 {
                api: "GetDIBits",
                code: 0,
            });
        }
        Ok((w as u32, h as u32, buf))
    }
}

#[cfg(not(windows))]
pub fn capture_rect_rgba(_x: i32, _y: i32, _w: i32, _h: i32) -> Result<(u32, u32, Vec<u8>)> {
    Err(Error::NotWired { api: "BitBlt" })
}

/// 移动系统光标(`SetCursorPos`,在 `UI::WindowsAndMessaging` 格里,不在 KeyboardAndMouse)。**只为取证服务**:悬停浮层(N10)这类档位的触发沿
/// 是真实鼠标 hover,没有光标移动就没法拍到它。产品代码不调这里。
/// 屏幕坐标(不是客户区):调用方自己用 [`window_rect`] 换算,别把客户端坐标直接喂进来
/// (档案 #15 的实证:截图坐标与客户区坐标差 (8,30),同一族坑)。
#[cfg(windows)]
pub fn set_cursor_pos(x: i32, y: i32) -> Result<()> {
    use windows::Win32::UI::WindowsAndMessaging::SetCursorPos;
    if unsafe { SetCursorPos(x, y) }.is_err() {
        return Err(Error::Win32 {
            api: "SetCursorPos",
            code: crate::last_error(),
        });
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn set_cursor_pos(_x: i32, _y: i32) -> Result<()> {
    Err(Error::NotWired {
        api: "SetCursorPos",
    })
}

/// 当前光标位置(`GetCursorPos`),与 [`set_cursor_pos`] 配对:移过去之前先记下,
/// 拍完还回去 —— 取证不该把机主的鼠标停在某个按钮上。
#[cfg(windows)]
pub fn cursor_pos() -> Result<(i32, i32)> {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
    let mut p = POINT::default();
    if unsafe { GetCursorPos(&mut p) }.is_err() {
        return Err(Error::Win32 {
            api: "GetCursorPos",
            code: crate::last_error(),
        });
    }
    Ok((p.x, p.y))
}

#[cfg(not(windows))]
pub fn cursor_pos() -> Result<(i32, i32)> {
    Err(Error::NotWired {
        api: "GetCursorPos",
    })
}

/// PrintWindow(PW_RENDERFULLCONTENT)抓窗口面 —— 对 DirectComposition 窗口也有效;
/// 与 capture_rect_rgba(屏面)互补:一个看"内容",一个看"合成后可见"。
#[cfg(windows)]
pub fn print_window_rgba(hwnd: isize) -> Result<(u32, u32, Vec<u8>)> {
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits,
        ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HGDIOBJ,
    };
    use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect, PW_RENDERFULLCONTENT};

    let h = HWND(hwnd as *mut core::ffi::c_void);
    unsafe {
        let mut rc = RECT::default();
        GetWindowRect(h, &mut rc).map_err(|e| Error::Win32 {
            api: "GetWindowRect",
            code: e.code().0 as u32,
        })?;
        let (w, hgt) = (rc.right - rc.left, rc.bottom - rc.top);
        if w <= 0 || hgt <= 0 {
            return Err(Error::Win32 {
                api: "print_window",
                code: 0,
            });
        }
        let screen = GetDC(None);
        let mem = CreateCompatibleDC(Some(screen));
        let bmp = CreateCompatibleBitmap(screen, w, hgt);
        if bmp.0.is_null() {
            let _ = DeleteDC(mem);
            ReleaseDC(None, screen);
            return Err(Error::Win32 {
                api: "CreateCompatibleBitmap",
                code: 0,
            });
        }
        let old: HGDIOBJ = SelectObject(mem, bmp.into());
        let ok = PrintWindow(h, mem, PRINT_WINDOW_FLAGS(PW_RENDERFULLCONTENT));
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -hgt,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut buf = vec![0u8; (w as usize) * (hgt as usize) * 4];
        let got = GetDIBits(
            mem,
            bmp,
            0,
            hgt as u32,
            Some(buf.as_mut_ptr() as *mut core::ffi::c_void),
            &mut info,
            DIB_RGB_COLORS,
        );
        SelectObject(mem, old);
        let _ = DeleteObject(HGDIOBJ(bmp.0));
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
        if !ok.as_bool() || got == 0 {
            return Err(Error::Win32 {
                api: "PrintWindow",
                code: last_error_marker(),
            });
        }
        Ok((w as u32, hgt as u32, buf))
    }
}

#[cfg(windows)]
fn last_error_marker() -> u32 {
    crate::last_error()
}

#[cfg(not(windows))]
pub fn print_window_rgba(_hwnd: isize) -> Result<(u32, u32, Vec<u8>)> {
    Err(Error::NotWired { api: "PrintWindow" })
}

/// 写 24 位 BMP(判据回证零依赖;托盘/浮层截图同用)。
pub fn write_bmp(path: &std::path::Path, w: u32, h: u32, rgba: &[u8]) -> Result<()> {
    let row = (w as usize * 3).div_ceil(4) * 4;
    let size = (54 + row * h as usize) as u32;
    let mut out = Vec::with_capacity(size as usize);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&size.to_le_bytes());
    out.extend_from_slice(&[0u8; 4]);
    out.extend_from_slice(&54u32.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(w as i32).to_le_bytes());
    out.extend_from_slice(&(h as i32).to_le_bytes()); // 正高 = 自底向上
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&((row * h as usize) as u32).to_le_bytes());
    out.extend_from_slice(&[0u8; 16]);
    for y in (0..h as usize).rev() {
        for x in 0..w as usize {
            let i = (y * w as usize + x) * 4;
            out.extend_from_slice(&[rgba[i], rgba[i + 1], rgba[i + 2]]); // BGR 原序
        }
        let pad = row - w as usize * 3;
        out.resize(out.len() + pad, 0);
    }
    std::fs::write(path, out).map_err(|e| Error::Win32 {
        api: "write_bmp",
        code: e.raw_os_error().unwrap_or(0) as u32,
    })
}

/// 按窗口类名找顶层窗(EnumWindows+GetClassNameW;可选 pid 过滤)。
/// airsnip 事实:类名 "airsnip.overlay"/"airsnip.settings";snipaste 系同机制。
#[cfg(windows)]
pub fn windows_by_class(class: &str, pid: Option<u32>) -> Vec<isize> {
    use std::cell::RefCell;
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClassNameW, GetWindowThreadProcessId,
    };

    thread_local! {
        static OUT: RefCell<Vec<isize>> = const { RefCell::new(Vec::new()) };
        static WANT: RefCell<(String, u32)> = const { RefCell::new((String::new(), 0)) };
    }

    unsafe extern "system" fn cb(hwnd: HWND, _lp: LPARAM) -> windows::core::BOOL {
        let (want_class, want_pid) = WANT.with(|w| {
            let g = w.borrow();
            (g.0.clone(), g.1)
        });
        unsafe {
            let mut buf = [0u16; 256];
            let n = GetClassNameW(hwnd, &mut buf).max(0) as usize;
            let got = String::from_utf16_lossy(&buf[..n.min(255)]);
            if got == want_class {
                if want_pid != 0 {
                    let mut wpid = 0u32;
                    GetWindowThreadProcessId(hwnd, Some(&mut wpid));
                    if wpid != want_pid {
                        return true.into();
                    }
                }
                OUT.with(|o| o.borrow_mut().push(hwnd.0 as isize));
            }
        }
        true.into()
    }

    OUT.with(|o| o.borrow_mut().clear());
    WANT.with(|w| *w.borrow_mut() = (class.to_string(), pid.unwrap_or(0)));
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(0));
    }
    OUT.with(|o| o.borrow().clone())
}

#[cfg(not(windows))]
pub fn windows_by_class(_class: &str, _pid: Option<u32>) -> Vec<isize> {
    Vec::new()
}

/// 窗口属主 pid(枚举结果反查用;失败 0)。
#[cfg(windows)]
pub fn window_pid(hwnd: isize) -> u32 {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(HWND(hwnd as *mut core::ffi::c_void), Some(&mut pid));
    }
    pid
}

#[cfg(not(windows))]
pub fn window_pid(_hwnd: isize) -> u32 {
    0
}

/// 轮询等待某类名窗口出现(pid 限定;超时毫秒)。ready 判定(overlay 出现=可唤)。
#[cfg(windows)]
pub fn wait_for_class(class: &str, pid: u32, timeout_ms: u32) -> Option<isize> {
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(timeout_ms as u64);
    loop {
        if let Some(h) = windows_by_class(class, Some(pid)).into_iter().next() {
            return Some(h);
        }
        if std::time::Instant::now() >= deadline {
            return None;
        }
        std::thread::sleep(std::time::Duration::from_millis(80));
    }
}

#[cfg(not(windows))]
pub fn wait_for_class(_class: &str, _pid: u32, _timeout_ms: u32) -> Option<isize> {
    None
}

/// 优雅关闭:PostMessage(WM_CLOSE)。airsnip 上游托盘「退出」逐字同招。
#[cfg(windows)]
pub fn post_close(hwnd: isize) -> Result<()> {
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};

    unsafe {
        PostMessageW(
            Some(HWND(hwnd as *mut core::ffi::c_void)),
            WM_CLOSE,
            WPARAM(0),
            LPARAM(0),
        )
        .map_err(|e| Error::Win32 {
            api: "PostMessageW(WM_CLOSE)",
            code: e.code().0 as u32,
        })
    }
}

#[cfg(not(windows))]
pub fn post_close(_hwnd: isize) -> Result<()> {
    Err(Error::NotWired {
        api: "PostMessageW(WM_CLOSE)",
    })
}

/// 强制显示+前台(SW_SHOW 变体;overlay 藏而未杀时用)。
#[cfg(windows)]
pub fn show_and_foreground(hwnd: isize) -> Result<()> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{SetForegroundWindow, ShowWindow, SW_SHOW};
    let h = HWND(hwnd as *mut core::ffi::c_void);
    unsafe {
        let _ = ShowWindow(h, SW_SHOW);
        let _ = SetForegroundWindow(h);
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn show_and_foreground(_hwnd: isize) -> Result<()> {
    Err(Error::NotWired {
        api: "SetForegroundWindow",
    })
}

/// 是否可见(IsWindowVisible;overlay 常态隐藏,唤=trigger 不是 show)。
#[cfg(windows)]
pub fn is_visible(hwnd: isize) -> bool {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::IsWindowVisible;
    unsafe { IsWindowVisible(HWND(hwnd as *mut core::ffi::c_void)).as_bool() }
}

#[cfg(not(windows))]
pub fn is_visible(_hwnd: isize) -> bool {
    false
}

/// 向目标 pid 的消息窗(类名 `class`)投 WM_COMMAND(id)——airsnip/snipaste 类
/// 托盘命令的同一入口。等窗在场最多 ready_wait_ms(冷启动 spawn≠窗已注册)。
/// 纪律:返回 true 只证明入队(UIPI 可丢),送达判据必须复探外部事实。
#[cfg(windows)]
pub fn post_command(class: &str, pid: u32, cmd_id: u32, ready_wait_ms: u32) -> bool {
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_COMMAND};

    let Some(hwnd) = wait_for_class(class, pid, ready_wait_ms) else {
        return false;
    };
    unsafe {
        PostMessageW(
            Some(HWND(hwnd as *mut core::ffi::c_void)),
            WM_COMMAND,
            WPARAM(cmd_id as usize),
            LPARAM(0),
        )
        .is_ok()
    }
}

#[cfg(not(windows))]
pub fn post_command(_class: &str, _pid: u32, _cmd_id: u32, _ready_wait_ms: u32) -> bool {
    false
}

/// 优雅关闭某 pid 的消息窗:等窗在场,投 WM_CLOSE(pid==0 绝不投——外部实例纪律)。
/// **仅适用于类名可预测的上游**(airsnip.hidden / snipaste 系);类名不可预测的
/// Flutter/Tauri/Electron 走 [`graceful_close_by_pid`] —— 只有按类名这一档时,
/// 类名缺失的上游会被引擎直接硬杀(本仓 TROUBLESHOOTING.md #23)。
#[cfg(windows)]
pub fn graceful_close_by_class(class: &str, pid: u32, ready_wait_ms: u32) -> bool {
    if pid == 0 {
        return false;
    }
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};

    let Some(hwnd) = wait_for_class(class, pid, ready_wait_ms) else {
        return false;
    };
    unsafe {
        PostMessageW(
            Some(HWND(hwnd as *mut core::ffi::c_void)),
            WM_CLOSE,
            WPARAM(0),
            LPARAM(0),
        )
        .is_ok()
    }
}

#[cfg(not(windows))]
pub fn graceful_close_by_class(_class: &str, _pid: u32, _ready_wait_ms: u32) -> bool {
    false
}

/// 按 pid 收敛的顶层窗枚举内核(`focusable_only` 决定是否套"可见 + 标题非空"判据)。
/// 归属判断 `wpid == pid` 是唯一身份锚:按进程名/类名广播曾把机主自启实例一并关掉
/// (hanxi docs/TROUBLESHOOTING.md:1925 #148,穷举认定 18 处正确写法皆是此形制)。
/// 属主 pid 取不到的窗跳过(hanxi winfocus_windows.go:52-55 `r == 0` 同判据)。
#[cfg(windows)]
fn pid_windows(pid: u32, focusable_only: bool) -> Vec<TopWindow> {
    use std::cell::RefCell;
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId,
        IsWindowVisible,
    };

    struct Ctx {
        pid: u32,
        focusable_only: bool,
        out: RefCell<Vec<TopWindow>>,
    }

    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> windows::core::BOOL {
        let ctx = unsafe { &*(lparam.0 as *const Ctx) };
        unsafe {
            let mut wpid = 0u32;
            if GetWindowThreadProcessId(hwnd, Some(&mut wpid)) == 0 || wpid != ctx.pid {
                return true.into();
            }
            let len = GetWindowTextLengthW(hwnd);
            // 最小化窗 WS_VISIBLE 恒真,故"可见"判据天然**含最小化**
            // (hanxi winfocus_windows.go:79-88 focusableTopWindow 注释:这正是唤窗
            // 必须配 IsIconic 恢复的原因,旧"Visible==0 才恢复"判据永不触发)
            if ctx.focusable_only && (!IsWindowVisible(hwnd).as_bool() || len <= 0) {
                return true.into();
            }
            let mut title = String::new();
            if len > 0 {
                let mut buf = vec![0u16; (len + 1) as usize];
                let n = GetWindowTextW(hwnd, &mut buf).max(0) as usize;
                title = String::from_utf16_lossy(&buf[..n.min(buf.len())]);
            }
            ctx.out.borrow_mut().push(TopWindow {
                hwnd: hwnd.0 as isize,
                title,
                pid: wpid,
            });
        }
        true.into()
    }

    let ctx = Ctx {
        pid,
        focusable_only,
        out: RefCell::new(Vec::new()),
    };
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&ctx as *const Ctx as isize));
    }
    ctx.out.into_inner()
}

/// 某 pid 的可聚焦顶层窗(判据逐字对齐 hanxi:`focusableTopWindow` = 可见 + 标题非空,
/// **含最小化**;hanxi internal/platform/windows/winfocus_windows.go:79-88,
/// 在窗探测同口径见 :150-163 `HasFocusableTopWindowForPIDs` —— 唤窗与"有没有窗可唤"
/// 两问共用一判,不再各写一套)。返回序 = EnumWindows 的 z-order(首元素最靠前)。
///
/// 与 [`enum_top_windows`] 的分工:那条是全局分档数据源且**排除本进程**;本条按 pid
/// 收敛、不排除自己(hanxi postCloseByPID / 唤窗都不排除自有窗)。
/// `pid == 0` 恒返回空:0 不是可管辖归属(外部实例纪律的拒绝面)。
#[cfg(windows)]
pub fn windows_for_pid(pid: u32) -> Vec<TopWindow> {
    if pid == 0 {
        return Vec::new();
    }
    pid_windows(pid, true)
}

#[cfg(not(windows))]
pub fn windows_for_pid(_pid: u32) -> Vec<TopWindow> {
    Vec::new()
}

/// 优雅关闭某 pid 的**全部**顶层窗:逐个 PostMessage(WM_CLOSE),返回投出的窗数。
/// 判据出处 hanxi flclash internal/modules/flclash/instance/close_windows.go:23-30
/// (`postCloseByPID`:只有 `wpid == pid` 一条归属判断,**不过滤可见性/标题** ——
/// 消息窗、隐藏辅助窗也要收到退出信号;按名广播是 #148 认定过的错法)。
/// Flutter/Tauri/Electron 的窗口类名不可预测(hanxi 同文件 :21-22 注、
/// docs/refactor/spec-draft-c.md:28 对 Electron 通用类 `Chrome_WidgetWin_1` 的
/// 同一结论),故类名缺失时本条是唯一优雅通道。
///
/// 纪律:返回 >0 只证明入队(UIPI 下低权限投高权限会静默丢),送达判据必须是
/// "进程在宽限内真的退了"——宽限与 JobObject 强杀兜底在 bg-process::Guard::stop。
/// `pid == 0` 直接返回 0 绝不投(hanxi ownPID() 非受管即交回 0 → 静默无操作,
/// close_windows 调用点 instance.go:99-101)。
#[cfg(windows)]
pub fn graceful_close_by_pid(pid: u32) -> usize {
    if pid == 0 {
        return 0;
    }
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};

    // 先收齐窗列表再投递:不在 EnumWindows 回调里发消息(避免借道重入)
    let targets = pid_windows(pid, false);
    let mut posted = 0usize;
    for w in targets {
        let ok = unsafe {
            PostMessageW(
                Some(HWND(w.hwnd as *mut core::ffi::c_void)),
                WM_CLOSE,
                WPARAM(0),
                LPARAM(0),
            )
            .is_ok()
        };
        if ok {
            posted += 1;
        }
    }
    posted
}

#[cfg(not(windows))]
pub fn graceful_close_by_pid(_pid: u32) -> usize {
    0
}

/// 借前台特权置前(逐字同 hanxi internal/platform/windows/foreground.go:29-53):
/// AttachThreadInput 把本线程与当前前台窗线程的输入队列互绑 → SetForegroundWindow +
/// BringWindowToTop → **用完必解绑**(输入队列长期共享是副作用)。裸
/// SetForegroundWindow 在调用方处于后台(托盘常驻/用户刚在别处敲键盘)时会被
/// ForegroundLockTimeout 拒绝:窗画出来了但拿不到焦点,Esc 与失焦收起全失灵。
/// false = SetForegroundWindow 返回 FALSE(仅诊断信息,不当控制流,hanxi :46-52
/// 同一口径);调用方可用 SwitchToThisWindow 无权限要求兜底。
#[cfg(windows)]
pub fn set_foreground_force(hwnd: isize) -> bool {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows::Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, GetForegroundWindow, GetWindowThreadProcessId, SetForegroundWindow,
    };

    let h = HWND(hwnd as *mut core::ffi::c_void);
    unsafe {
        let fg = GetForegroundWindow();
        let mut fg_tid = 0u32;
        if !fg.is_invalid() {
            GetWindowThreadProcessId(fg, Some(&mut fg_tid));
        }
        let cur_tid = GetCurrentThreadId();
        let attached =
            fg_tid != 0 && fg_tid != cur_tid && AttachThreadInput(cur_tid, fg_tid, true).as_bool();

        let set = SetForegroundWindow(h).as_bool();
        let _ = BringWindowToTop(h);

        if attached {
            let _ = AttachThreadInput(cur_tid, fg_tid, false);
        }
        set
    }
}

#[cfg(not(windows))]
pub fn set_foreground_force(_hwnd: isize) -> bool {
    false
}

/// 置前该 pid 的可聚焦顶层窗(三要素收口,hanxi winfocus_windows.go:11-21 病灶档案;
/// FlClash 先例后来成家族模板 TROUBLESHOOTING.md:589 LiteMonitor 整体改走、
/// :644 ddns-go 沿用):可见+标题过滤([`windows_for_pid`]) → IsIconic 才 SW_RESTORE
/// (不误伤最大化布局)→ [`set_foreground_force`] 借权置前,借权失败仍
/// SwitchToThisWindow 兜底并视同唤回(hanxi :107-110 同处理)。
/// 只动第一个命中窗即停:多窗应用唤"哪个"由上游 z-order 决定,不自作主张
/// (hanxi :90-92 注;逐个置前的 FocusAllTopWindowsForPIDs 是 rustdesk 类多会话窗
/// 专用口,hanxi 明确"单主窗应用勿用",本仓暂无需求,不另开口)。
#[cfg(windows)]
pub fn focus_for_pid(pid: u32) -> bool {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        IsIconic, ShowWindow, SwitchToThisWindow, SW_RESTORE,
    };

    let Some(hit) = windows_for_pid(pid).into_iter().next() else {
        return false;
    };
    let hw = HWND(hit.hwnd as *mut core::ffi::c_void);
    unsafe {
        if IsIconic(hw).as_bool() {
            let _ = ShowWindow(hw, SW_RESTORE);
        }
        if set_foreground_force(hit.hwnd) {
            return true;
        }
        SwitchToThisWindow(hw, true);
    }
    true
}

#[cfg(not(windows))]
pub fn focus_for_pid(_pid: u32) -> bool {
    false
}

/// WM_COPYDATA 发送(lpCopyData 为 UTF-16 载荷;协议结构见 bg-process::msghost)。
pub fn send_copydata(_hwnd: isize, _msg_id: usize, _payload_utf16: &str) -> Result<bool> {
    Err(Error::NotWired {
        api: "SendMessageW(WM_COPYDATA)",
    })
}
