//! 托盘(Shell_NotifyIcon)——消息专属窗 + 独立消息泵线程。
//! 线程模型:本线程建窗、收 WM_TRAY、弹菜单(TrackPopupMenu 必须阻塞属主线程);
//! 事件折成 TrayEvent 走 std mpsc 给 bg-app 16ms 泵;stop = PostThreadMessage(WM_QUIT) + join。
//! 图标:托盘要的是 **HICON**,不是 PNG。装配根把**已解码**的 32bpp RGBA([`IconRgba`])灌进
//! [`TraySpec::icon`],本模块只负责 RGBA→HICON([`create_icon`])与句柄归还
//! (泵退出时 DestroyIcon,见 [`release_tray_icon`])。**bg-win32 不知道 UI 资产布局**:
//! 谁去解码 logo.png 是装配根的事,本 crate 只吃像素(零入库红线不变:像素不落地、不写文件)。
//! 没给图标才用 IDI_APPLICATION,那是调用方的**显式档**(无资产),不是失败兜底 ——
//! 造图标失败一律如实上抛([`start`] 返 Err;2026-12-04 机主原话「托盘没图标」)。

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
    /// **第二实例要求唤窗**(跨进程,见 [`wake`]):语义是"显示并置前",
    /// 不是左键那种**显隐切换** —— 主窗本来在场时,切换会把用户正在看的窗口藏掉。
    Wake,
    /// **要求本实例退出**(跨进程,见 [`quit`];`baigong.exe --quit` 的落点)。
    /// 收到就交给装配根的 `on_quit`(= `quit_event_loop`),真杀由退出编排做。
    QuitRequest,
}

pub struct TraySpec {
    pub tooltip: String,
    /// 菜单项按序;选中回传 Command(index)
    pub menu: Vec<String>,
    /// 托盘图标像素(已解码)。`None` = 系统占位图 IDI_APPLICATION ——
    /// 那正是机主看到的「没图标」;真图标必须由装配根灌进来。
    pub icon: Option<IconRgba>,
}

/// 图标注入形状:**已解码**的 32bpp RGBA 像素,行主序、自顶向下、非预乘 alpha。
///
/// 为什么不是 PNG 字节:托盘要 HICON,而 PNG 解码要么引一个解码器(bg-win32 现在
/// 零 PNG 依赖),要么在 unsafe 居所里塞 GDI+/WinRT 初始化 —— 两条都把"资产格式"
/// 焊进 unsafe 层。像素是唯一必要的事实;谁解码(装配根用 `png`/`image` crate,
/// 以后换成 .ico 资源也一样)与本模块无关。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconRgba {
    pub width: u32,
    pub height: u32,
    /// 长度必须恰为 `width * height * 4`([`IconRgba::new`] 把关)。
    pub rgba: Vec<u8>,
}

impl IconRgba {
    /// 建图标像素。零尺寸或长度不符(宽×高×4)一律拒 —— 不裁像素、不猜尺寸、
    /// 不静默退回占位图(档案 #32:回落 = 假成功)。
    pub fn new(width: u32, height: u32, rgba: Vec<u8>) -> crate::Result<Self> {
        Self::check(width, height, &rgba)?;
        Ok(Self {
            width,
            height,
            rgba,
        })
    }

    fn check(width: u32, height: u32, rgba: &[u8]) -> crate::Result<()> {
        let want = (width as usize)
            .checked_mul(height as usize)
            .and_then(|n| n.checked_mul(4));
        match want {
            Some(n) if n == rgba.len() && width > 0 && height > 0 => Ok(()),
            // 长度不符是**调用方的资产问题**,不是 Win32 失败。本 crate 只有
            // NotWired/Win32/Encoding 三档(error.rs 不在本轮改动面上),借 Win32 档
            // 报错、api 串自解释;`code: 0` 明说"没有系统错误码可给",不是伪码。
            _ => Err(crate::Error::Win32 {
                api: "IconRgba 长度与宽高不符(应为 宽×高×4)",
                code: 0,
            }),
        }
    }
}

/// AND mask 每行字节数:1bpp 打包(每像素 1 位)后按 **DWORD(4 字节)对齐**,
/// 即 `4·⌈w/32⌉` —— 这是 `CreateIcon` 交接口按 DIB 扫描行的规矩(`BITMAPINFOHEADER` 同源)。
///
/// 真机测得的两条(判据:`tests/tray_icon.rs` 的
/// `mask_rows_are_bit_packed_and_dword_aligned`):
/// - 系统**存**下来的蒙版位图行宽是 WORD 对齐(`bmWidthBytes = 2·⌈w/16⌉`,w=5 得 2);
/// - 我们按 DWORD 对齐供缓冲,`4·⌈w/32⌉ ≥ 2·⌈w/16⌉` 恒成立,再加上内容全 0,
///   **两种解读法拿到的都是同一串 0** —— 这就是"全 0 蒙版"的第二重好处:
///   它让"交接口按 DWORD、存储按 WORD"这处歧义变成无害。
///
/// 反面教材(winit-0.30.13 `platform_impl/windows/icon.rs:33-49`):它按
/// **每像素 1 字节**填 mask(`and_mask.push(pixel.a.wrapping_sub(u8::MAX))`,长度 = 像素数),
/// 而 CreateIcon 把这串字节当**打包位流**读:第 i 个字节的 8 个位会被解释成第
/// `i` 到 `i+7` 号像素的蒙版。于是"透明/不透明"整个错位 —— 圆角处 alpha=0 的像素
/// 被读成"不透明",而它的存储 RGB 是 0 → **黑角**;反过来不透明像素可能被抠出洞。
/// 同一文件的光标路径 :223 用 `(((w + 15) >> 4) << 1) * h` 算行宽(= `2·⌈w/16⌉`),
/// 那只是**存储**行的规矩,不是交接口行的规矩,拿它当交接口尺寸同样会错。
pub const fn mask_row_bytes(width: u32) -> usize {
    // 每像素 1 位 → 行内 ⌈w/32⌉ 个 DWORD
    (width as usize).div_ceil(32) * 4
}

/// 本模块造的图标句柄:Drop → DestroyIcon。
///
/// 边界纪律同 [`crate::handle::OwnedHandle`]:`windows` 的 HICON 不出 crate,
/// 对外只给 `isize`。**故意不实现 Send**:句柄由托盘线程造、由托盘线程销
/// (见 [`release_tray_icon`]),不给调用方第二个所有权。
#[derive(Debug)]
pub struct TrayIcon {
    raw: isize,
}

impl TrayIcon {
    /// 裸句柄(isize;喂 `NOTIFYICONDATAW.hIcon` 或诊断用)。
    pub fn raw(&self) -> isize {
        self.raw
    }
}

#[cfg(windows)]
impl Drop for TrayIcon {
    fn drop(&mut self) {
        if self.raw != 0 {
            use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, HICON};
            // 归还失败只可能是句柄已无效(系统早替我们收过),没有可恢复动作;
            // 漏还才是逻辑错,所以归还点只写在这里一处。
            let _ = unsafe { DestroyIcon(HICON(self.raw as *mut core::ffi::c_void)) };
        }
    }
}

/// RGBA → HICON(`CreateIcon`:32bpp 颜色位 + 1bpp AND mask)。
///
/// **为什么这样填 mask 不会出黑角**:
/// 1. AND mask = **全 0**,长度严格按 [`mask_row_bytes`] 打包(每像素 1 位、每行 4 字节
///    对齐)。GDI 的 AND/XOR 模型里 mask 位=1 才"抠掉"像素,全 0 = 蒙版这一层
///    **一个像素都不抠**,透明度完全交给 alpha 通道 —— 圆角处 alpha=0 的像素在支持
///    逐像素 alpha 的路径上(托盘/Explorer/DrawIconEx 到 32bpp 目标)本来就透明,
///    蒙版不参与,自然也没有"蒙版写歪 → 圆角变黑底"的机会。
/// 2. 缓冲尺寸按交接口的规矩给足(见 [`mask_row_bytes`] 里的 winit 账:它的"每像素 1 字节"
///    会被当打包位流读,透明与不透明整个错位);全 0 还让"行是自上而下还是自下而上"
///    这类方向歧义对本层**无影响**(全 0 翻转仍是全 0)。
/// 3. 颜色位按 DIB 规矩**自底向上 BGRA**,所以这里逐行翻转 + 换 R/B。winit 同一处
///    (:49)传的是自顶向下的 RGBA,图标上下颠倒 —— 不复制那个错。
///
/// 残余风险(不装假):若某渲染路径只看蒙版不看 alpha(24bpp 目标上的老式 DrawIcon),
/// 全 0 蒙版会把 alpha=0 角落按存储 RGB 画出来。真要覆盖那一路,改法是把 mask 按
/// `alpha < 128` 置位(一行),代价是重新引入蒙版方向歧义。托盘不走那条路,本轮按
/// "alpha 负责透明"口径写;目测归真机。判据:tests/tray_icon.rs 的
/// `mask_rows_are_bit_packed_and_dword_aligned`(蒙版全 0 + 打包宽度实测)与
/// `color_bits_are_bottom_up_bgra_with_alpha_intact`(行序与 alpha 保真实测)。
#[cfg(windows)]
pub fn create_icon(icon: &IconRgba) -> crate::Result<TrayIcon> {
    use windows::Win32::UI::WindowsAndMessaging::CreateIcon;

    IconRgba::check(icon.width, icon.height, &icon.rgba)?;
    let w = icon.width as usize;
    let h = icon.height as usize;

    // AND mask:全 0,长度 = DWORD 对齐行宽 × 高(函数头注第 1、2 条)
    let and_mask = vec![0u8; mask_row_bytes(icon.width) * h];
    // 颜色位:自底向上的 BGRA
    let mut xor_bits: Vec<u8> = Vec::with_capacity(w * h * 4);
    for y in (0..h).rev() {
        for x in 0..w {
            let i = (y * w + x) * 4;
            let (r, g, b, a) = (
                icon.rgba[i],
                icon.rgba[i + 1],
                icon.rgba[i + 2],
                icon.rgba[i + 3],
            );
            xor_bits.extend_from_slice(&[b, g, r, a]);
        }
    }

    let hicon = unsafe {
        CreateIcon(
            None,
            icon.width as i32,
            icon.height as i32,
            1,  // cPlanes
            32, // cBitsPixel
            and_mask.as_ptr(),
            xor_bits.as_ptr(),
        )
    }
    .map_err(|e| crate::Error::Win32 {
        api: "CreateIcon",
        code: e.code().0 as u32,
    })?;
    Ok(TrayIcon {
        raw: hicon.0 as isize,
    })
}

/// 非 Windows 档:签名与错误口径留着(本 crate 的编译面不随平台变形)。
#[cfg(not(windows))]
pub fn create_icon(_icon: &IconRgba) -> crate::Result<TrayIcon> {
    Err(crate::Error::NotWired { api: "CreateIcon" })
}

#[cfg(not(windows))]
#[derive(Debug)]
pub struct TrayIcon {
    raw: isize,
}

#[cfg(not(windows))]
impl TrayIcon {
    pub fn raw(&self) -> isize {
        self.raw
    }
}

/// 唤回**在场实例**的主界面(第二实例启动时调用;`bg_app::bootstrap::run` 的单实例分支)。
///
/// 通道:在场实例的托盘专属消息窗([`TRAY_CLASS`],类名即身份)收一条 [`WAKE_MESSAGE`],
/// 属主线程的泵折成 [`TrayEvent::Wake`] → 显示 + 置前。选托盘专属窗而不是主窗:
/// 主窗可能被藏在托盘里(类名还是 Slint/winit 的通用类,全机不止我们一家),
/// 而这个消息-only 窗的类名是本 crate 独占的、且**必然在场**(托盘起不来就没有唤窗通道)。
///
/// `Ok(false)` = 没有那个窗(在场实例托盘降级了、或正在退出)。调用方必须如实提示,
/// 不许把"没找到"当成"唤醒了"(档案 #32 同一口径)。
pub fn wake() -> crate::Result<bool> {
    wake_in(TRAY_CLASS)
}

/// 类名注入档(判据用):测试拿自己的探针类名打同一条链,**绝不碰机主在跑的实例**
/// (红线 #32;形状同 `shortcut::create_shortcut_in`)。
#[cfg(windows)]
pub fn wake_in(class: &str) -> crate::Result<bool> {
    post_to_class(class, WAKE_MESSAGE, "PostMessageW(wake)")
}

#[cfg(not(windows))]
pub fn wake_in(_class: &str) -> crate::Result<bool> {
    Err(crate::Error::NotWired {
        api: "FindWindowW/PostMessageW(wake)",
    })
}

/// 命令**在场实例**走完整退出编排(`baigong.exe --quit` 的执行面)。
///
/// 为什么需要它:发布版是 GUI 子系统(无控制台)、常规退出入口只有托盘菜单「退出」,
/// 而通知区图标自动化点不到 —— 没有这条,脚本与发版冒烟只能 `taskkill`,
/// 那会**跳过退出编排并在通知区留一个幽灵图标**。这里投一条消息,收手的是
/// 在场实例自己(泵 → `quit_event_loop` → `shutdown::orchestrate`),
/// 与本进程直接杀进程是两回事。
///
/// `Ok(false)` = 没有在场实例(找不到托盘专属窗),调用方如实报错。
pub fn quit() -> crate::Result<bool> {
    quit_in(TRAY_CLASS)
}

/// 类名注入档(同上,判据用)。
#[cfg(windows)]
pub fn quit_in(class: &str) -> crate::Result<bool> {
    post_to_class(class, QUIT_MESSAGE, "PostMessageW(quit)")
}

#[cfg(not(windows))]
pub fn quit_in(_class: &str) -> crate::Result<bool> {
    Err(crate::Error::NotWired {
        api: "FindWindowW/PostMessageW(quit)",
    })
}

/// 同一条投递链的两个动词共用:找窗 → 投消息。找到与否 = `Ok(true/false)`,
/// 只有 `PostMessageW` 真失败才是 `Err`。
#[cfg(windows)]
fn post_to_class(class: &str, msg: u32, api: &'static str) -> crate::Result<bool> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW};

    let cls = crate::utf16(class);
    // windows 0.62 把 FindWindowW 的 NULL 包成 Err(from_thread),而"没找到"时线程错误码
    // 未必被清 —— 那个 Err 唯一可信的读法就是"窗口不在场",不是系统故障。
    let Ok(hwnd) = (unsafe { FindWindowW(PCWSTR(cls.as_ptr()), PCWSTR::null()) }) else {
        return Ok(false);
    };
    unsafe {
        PostMessageW(Some(hwnd), msg, WPARAM(0), LPARAM(0)).map_err(|e| crate::Error::Win32 {
            api,
            code: e.code().0 as u32,
        })?;
    }
    Ok(true)
}

pub(crate) const TRAY_CLASS: &str = "BaigongTrayWnd";
pub(crate) const TRAY_MSG: u32 = crate::WM_APP_BASE + 1;
/// 本进程托盘图标的 uID。**必须单源**:`Shell_NotifyIconW` 按 `(hWnd, uID)` 找那条已挂的
/// 图标,`NIM_ADD`/`NIM_DELETE`/`notify` 的气泡三处用的是同一个号 —— 各写一份字面量就是
/// 档案 #2 那个病(托盘改了号,气泡全体静默失败,而两边单测都还绿)。
pub const TRAY_UID: u32 = 1;
/// 唤窗消息(第二实例 → 在场实例的托盘专属窗)。公开给判据用:
/// 测试自建探针窗要断言"收到的正是这一条",而不是"收到了点什么"。
pub const WAKE_MESSAGE: u32 = crate::WM_APP_BASE + 2;
/// 退出请求消息(`baigong.exe --quit` → 在场实例)。同上,判据要认消息号。
pub const QUIT_MESSAGE: u32 = crate::WM_APP_BASE + 3;
pub(crate) const MENU_BASE: usize = 1000;
const WM_QUIT: u32 = 0x0012;

thread_local! {
    static TRAY_SENDER: std::cell::RefCell<Option<Sender<TrayEvent>>> = const { std::cell::RefCell::new(None) };
    static TRAY_TIP: std::cell::RefCell<Vec<u16>> = const { std::cell::RefCell::new(Vec::new()) };
    static TRAY_MENU: std::cell::RefCell<Vec<Vec<u16>>> = const { std::cell::RefCell::new(Vec::new()) };
}

// 图标只在本线程活:源像素(建托盘时消费一次)+ 已造的句柄(退场时 DestroyIcon)。
// 系统占位图(IDI_APPLICATION)**不进 TRAY_ICON** —— 那是共享句柄,DestroyIcon 它等于销别人的账。
#[cfg(windows)]
thread_local! {
    static TRAY_ICON_SRC: std::cell::RefCell<Option<IconRgba>> = const { std::cell::RefCell::new(None) };
    static TRAY_ICON: std::cell::RefCell<Option<TrayIcon>> = const { std::cell::RefCell::new(None) };
}

/// 收掉本线程持有的图标句柄(DestroyIcon)。幂等:第二次 take 到 None,什么都不做。
/// 调用点两处,都在**句柄不再被引用之后**:NIM_DELETE 之后(正常退场)、
/// NIM_ADD 失败之后(不留半成品)。
#[cfg(windows)]
fn release_tray_icon() {
    TRAY_ICON.with(|t| drop(t.borrow_mut().take()));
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

/// 启动托盘线程并挂图标。失败带 API 码(注册/建窗/**造图标**/NIM_ADD 任一环节);
/// 图标失败**不会**退回占位图 —— 要么用 [`TraySpec::icon`] 给的真图标,要么整条托盘报错。
#[cfg(windows)]
pub fn start(spec: TraySpec, tx: Sender<TrayEvent>) -> crate::Result<Tray> {
    let tip = crate::utf16(&spec.tooltip);
    let menu: Vec<Vec<u16>> = spec.menu.iter().map(|m| crate::utf16(m)).collect();
    let icon = spec.icon;

    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<crate::Result<u32>>();
    let thread = std::thread::Builder::new()
        .name("bg-tray".into())
        .spawn(move || {
            TRAY_SENDER.with(|s| *s.borrow_mut() = Some(tx));
            TRAY_TIP.with(|t| *t.borrow_mut() = tip);
            TRAY_MENU.with(|m| *m.borrow_mut() = menu);
            TRAY_ICON_SRC.with(|i| *i.borrow_mut() = icon);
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
        CreateWindowExW, DispatchMessageW, GetMessageW, RegisterClassExW, HWND_MESSAGE, MSG,
        WNDCLASSEXW,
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
        // 往下任何一步失败都得把**已经拿到手的东西**还回去(类 / 窗 / 图标句柄):
        // 线程随后就退,系统不会替失败路径收拾这些,留下的是无人认领的 GDI/USER 对象。
        let hwnd = match CreateWindowExW(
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
        ) {
            Ok(h) => h,
            Err(e) => {
                unregister_tray_class();
                return Err(crate::Error::Win32 {
                    api: "CreateWindowExW",
                    code: e.code().0 as u32,
                });
            }
        };

        let hicon = match make_tray_hicon() {
            Ok(h) => h,
            Err(e) => {
                teardown_tray_window(hwnd);
                return Err(e);
            }
        };

        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: TRAY_UID,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: TRAY_MSG,
            hIcon: hicon,
            ..Default::default()
        };
        TRAY_TIP.with(|t| {
            let tip = t.borrow();
            let n = tip.len().min(127);
            nid.szTip[..n].copy_from_slice(&tip[..n]);
        });
        if !Shell_NotifyIconW(NIM_ADD, &nid).as_bool() {
            let code = crate::last_error();
            teardown_tray_window(hwnd);
            return Err(crate::Error::Win32 {
                api: "Shell_NotifyIconW(add)",
                code,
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
            uID: TRAY_UID,
            ..Default::default()
        };
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
    }
    // NIM_DELETE 之后 shell 不再引用我们的 HICON:图标 → 窗 → 类 依次归还(正常退场)
    unsafe { teardown_tray_window(hwnd) };
    Ok(())
}

/// 取托盘要挂的 HICON。
/// 注入了 RGBA → [`create_icon`] 自己造,句柄登记进 `TRAY_ICON` 由本线程退场时 DestroyIcon;
/// 没注入 → 系统共享占位图(**不登记**,它不是我们的句柄,DestroyIcon 等于销别人的账)。
/// 造失败一律上抛:托盘起不来就明说,不静默换回占位图(那正是机主抱怨的样子)。
#[cfg(windows)]
unsafe fn make_tray_hicon() -> crate::Result<windows::Win32::UI::WindowsAndMessaging::HICON> {
    use windows::Win32::UI::WindowsAndMessaging::{LoadIconW, HICON, IDI_APPLICATION};

    let src = TRAY_ICON_SRC.with(|s| s.borrow_mut().take());
    let Some(src) = src else {
        return Ok(LoadIconW(None, IDI_APPLICATION).unwrap_or_default());
    };
    let icon = create_icon(&src)?;
    let raw = icon.raw();
    TRAY_ICON.with(|t| *t.borrow_mut() = Some(icon));
    Ok(HICON(raw as *mut core::ffi::c_void))
}

/// 摘掉窗口类注册(失败路径与正常退场共用)。
#[cfg(windows)]
unsafe fn unregister_tray_class() {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::HINSTANCE;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::UnregisterClassW;

    let cls = crate::utf16(TRAY_CLASS);
    if let Ok(hinst) = GetModuleHandleW(None) {
        let _ = UnregisterClassW(PCWSTR(cls.as_ptr()), Some(HINSTANCE(hinst.0)));
    }
}

/// 退场归还:图标(DestroyIcon)→ 窗(DestroyWindow)→ 类(UnregisterClass)。
/// 顺序有意义:先断掉引用再毁句柄;每一步都幂等(占位图那一路 `TRAY_ICON` 本是 None)。
#[cfg(windows)]
unsafe fn teardown_tray_window(hwnd: windows::Win32::Foundation::HWND) {
    use windows::Win32::UI::WindowsAndMessaging::DestroyWindow;

    release_tray_icon();
    let _ = DestroyWindow(hwnd);
    unregister_tray_class();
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

    if msg == WAKE_MESSAGE || msg == QUIT_MESSAGE {
        // 第二实例的唤窗/退出请求:只折成事件交给属主线程的泵 —— WndProc 跑在托盘线程,
        // 主窗不是它的窗口,跨线程 ShowWindow 就是把 UI 状态写到别人手里。
        let ev = if msg == WAKE_MESSAGE {
            TrayEvent::Wake
        } else {
            TrayEvent::QuitRequest
        };
        TRAY_SENDER.with(|s| {
            if let Some(tx) = s.borrow().as_ref() {
                let _ = tx.send(ev);
            }
        });
        return windows::Win32::Foundation::LRESULT(0);
    }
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

#[cfg(all(windows, test))]
mod tests {
    use super::*;
    use windows::Win32::System::Threading::{GetCurrentProcess, GetGuiResources, GR_GDIOBJECTS};

    fn gdi_objects() -> u32 {
        unsafe { GetGuiResources(GetCurrentProcess(), GR_GDIOBJECTS) }
    }

    /// 退场归还(正常泵退与建托盘失败两条路都调它):**必须真的 DestroyIcon**,
    /// 且重复调用不炸。这里不打真托盘 —— `tray::start` 会往机主通知区挂图标
    /// (副作用红线 #32),而归还动作与 `Shell_NotifyIconW` 无关,对着线程本地的槽打即可。
    #[test]
    fn release_tray_icon_destroys_the_handle_and_is_idempotent() {
        let base = gdi_objects();
        let icon = create_icon(&IconRgba::new(16, 16, vec![0u8; 16 * 16 * 4]).unwrap())
            .expect("CreateIcon 必须成功");
        let raw = icon.raw();
        assert_ne!(raw, 0, "造出来的句柄不该是 NULL");
        TRAY_ICON.with(|t| *t.borrow_mut() = Some(icon));
        let held = gdi_objects();
        assert!(
            held > base,
            "挂进 TRAY_ICON 后 GDI 对象数没涨({base}→{held}):计数读不到图标"
        );
        release_tray_icon();
        assert_eq!(gdi_objects(), base, "release_tray_icon 没把句柄还掉");
        TRAY_ICON.with(|t| {
            assert!(
                t.borrow().is_none(),
                "release 之后槽必须空(否则 teardown 二次销毁)"
            )
        });
        // 占位图那一路(调用方没给资产)槽本来是 None:再 release 是纯 no-op,不动账也不炸
        release_tray_icon();
        assert_eq!(gdi_objects(), base, "空槽的 release 不该改动账");
    }

    #[test]
    fn mask_row_bytes_is_dword_aligned() {
        // 正解 = 4·⌈w/32⌉(先把位打包成行,再补到 4 字节);逐条与 GDI 自己算的
        // bmWidthBytes 对齐,判据见 tests/tray_icon.rs 的 mask_rows_are_bit_packed_and_dword_aligned
        assert_eq!(mask_row_bytes(1), 4);
        assert_eq!(mask_row_bytes(5), 4);
        assert_eq!(mask_row_bytes(16), 4); // winit 的 2·⌈w/16⌉ 在这给 2
        assert_eq!(mask_row_bytes(17), 4); // 17 位 = 3 字节,补齐到 4
        assert_eq!(mask_row_bytes(25), 4); // 25 位 = 4 字节,无需补
        assert_eq!(mask_row_bytes(32), 4);
        assert_eq!(mask_row_bytes(33), 8); // winit 给 6
        assert_eq!(mask_row_bytes(128), 16);
    }

    #[test]
    fn icon_rgba_rejects_mismatched_buffers() {
        assert!(IconRgba::new(2, 2, vec![0u8; 15]).is_err());
        assert!(IconRgba::new(0, 4, Vec::new()).is_err());
        assert!(IconRgba::new(4, 0, Vec::new()).is_err());
        let ok = IconRgba::new(2, 2, vec![1u8; 16]).expect("正好 宽×高×4 该通过");
        assert_eq!((ok.width, ok.height, ok.rgba.len()), (2, 2, 16));
    }
}
