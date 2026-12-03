//! 窗口工具:枚举/标题、唤窗(activate)、分层窗样式(轮盘)、命中域、截图、WM_COPYDATA。

use crate::{Error, Result};

pub const WM_COPYDATA: u32 = 0x004A;

/// 顶层窗口快照(枚举结果;isize 化 HWND 不出边界)。
#[derive(Debug, Clone)]
pub struct TopWindow {
    pub hwnd: isize,
    pub title: String,
    pub pid: u32,
}

/// 枚举全部顶层可见窗口(唤窗匹配与外部实例分档的数据源)。排除本进程。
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

/// 置前该 pid 的可聚焦顶层窗:找有标题可见窗 → IsIconic 恢复 → SwitchToThisWindow
/// (绕前台锁的借权路径,hanxi winfocus 同法)。
#[cfg(windows)]
pub fn focus_for_pid(pid: u32) -> bool {
    use std::cell::Cell;
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextLengthW, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
        ShowWindow, SwitchToThisWindow, SW_RESTORE,
    };

    thread_local! {
        static HIT: Cell<isize> = const { Cell::new(0) };
        static WANT_PID: Cell<u32> = const { Cell::new(0) };
    }

    unsafe extern "system" fn cb(hwnd: HWND, _lp: LPARAM) -> windows::core::BOOL {
        let want = WANT_PID.with(|w| w.get());
        unsafe {
            let mut wpid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut wpid));
            if wpid != want || !IsWindowVisible(hwnd).as_bool() || GetWindowTextLengthW(hwnd) <= 0 {
                return true.into();
            }
        }
        HIT.with(|h| h.set(hwnd.0 as isize));
        false.into() // 命中即停
    }

    HIT.with(|h| h.set(0));
    WANT_PID.with(|w| w.set(pid));
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(0));
        let h = HIT.with(|x| x.get());
        if h == 0 {
            return false;
        }
        let hw = HWND(h as *mut core::ffi::c_void);
        if IsIconic(hw).as_bool() {
            let _ = ShowWindow(hw, SW_RESTORE);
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
