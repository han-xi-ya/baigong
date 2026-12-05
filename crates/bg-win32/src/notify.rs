//! B12 系统通知 —— 走 `Shell_NotifyIconW` 的 **`NIF_INFO` 气泡**,**复用托盘已挂的那个图标**。
//!
//! # 为什么是 NIF_INFO,不是 WinRT Toast(选型就是这条记录的正文)
//! 1. **零新依赖**(D18 发布物体积预算 ≤15 MiB):`Shell_NotifyIconW` 与托盘同源,符号已经在
//!    现在这条链上(`Win32_UI_Shell` + 已 link 的 shell32),本模块**一个字节的新依赖都不加**。
//!    WinRT Toast 要 `Microsoft.Windows.UI.Notifications` + `Windows.Data.Xml.Dom`,连带
//!    RoInitialize/COM 初始化与元数据,是"为一条回执把整个 WinRT 投影拉进 exe"。
//! 2. **Toast 对未打包应用有 AUMID 前置**(微软文档口径,本仓未实测):没注册过的
//!    AppUserModelID,`CreateToastNotifier` 发出去的通知会被外壳**静默丢弃** ——
//!    那正是本仓最恨的"收下摘要不校验"(档案 #17/#18)。
//!    要走 toast 必须先有安装态注册的 AUMID(本 crate 的 [`crate::shortcut`] 已能建带图标的 .lnk,
//!    将来正式安装时再上这一档,不是现在)。
//! 3. **与 D29 同一条链**:机主认的是托盘上那一个真图标。气泡挂在这个图标上,归属一眼可辨;
//!    另起一套 toast 通道就要另供一份图标,反而开出"哪里来的默认图"的口子。
//! 4. 现成资产就位:`tray::start` 已经把 (窗口, uID) 这一对挂进通知区,这里只补"说话"的动作。
//!
//! # 实测(本轮,2026-12-05,Win11 22631)
//! - 窗在场但**没挂图标**:`Shell_NotifyIconW(NIM_MODIFY, NIF_INFO)` 返回 FALSE → 本模块 `Err`
//!   (判据:`tests/win32_surface.rs::notify_without_attached_icon_is_err`,默认跑);
//! - 自挂图标之后同一条链返回 TRUE → `Ok(())`
//!   (判据:`notify_balloon_on_attached_tray`,`#[ignore]`,需要人眼确认气泡/toast 真出现);
//! - 呈现形态(老式气泡 vs shell 折成 toast)由系统决定,本层不假设也不依赖它:**只要
//!   `Ok` 说的是"外壳接下了这条通知",不等于"人看见了"** —— 上层要留页内回执这条腿。
//!
//! # 前置与红线(D29:没挂图标就如实报错)
//! 微软文档明说:**"To display a notification, you must have an icon in the notification area."**
//! 所以本模块**只在托盘图标在场时说话**:
//! - 绝不自己 `NIM_ADD` 一个图标,绝不塞 `NIF_ICON`/`hIcon`,绝不退回 `IDI_APPLICATION` 糊弄 ——
//!   找不到本进程的托盘窗就返回 `Err`,由上层决定怎么显式回执(页内 NoteBar 是另一条腿);
//! - `Ok(())` 只在 `Shell_NotifyIconW(NIM_MODIFY, NIF_INFO)` 真返回 TRUE 时给出。
//! 长度与内容**拒而不截**:超长的标题/正文会被宽字符字段静默切掉尾巴(用户看到半句话),
//! 而 `Err` 是可观察的失败,上层能改文案或落日志。
//!
//! # 版本一致性(别在这一格挖坑)
//! 托盘 `NIM_ADD` 用的是 v0 的 `uVersion`(没调 `NIM_SETVERSION`),同 (hWnd, uID) 的
//! `NIM_MODIFY` 必须**照抄同一份 cbSize/不带 uVersion**,否则 shell 按另一种布局解读结构体,
//! 折出来的是错位数据而不是报错。要升到 `NOTIFYICON_VERSION_4` 得**托盘侧一起改**(归主会话裁决)。

use crate::Error;

/// 气泡图标档位(`dwInfoFlags` 的低 4 位,即 `NIIF_ICON_MASK`)。
/// 这是**系统画的那个小图标**(信息/警告/错误),不是我们的托盘图标,与 D29 无冲突。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// 无图标(`NIIF_NONE`)
    None,
    /// 信息(`NIIF_INFO`)
    Info,
    /// 警告(`NIIF_WARNING`)
    Warning,
    /// 错误(`NIIF_ERROR`)
    Error,
    /// 用调用方自定义图标(`NIIF_USER`);本轮不供 `hBalloonIcon`,档位留着,
    /// 真要用时由上层显式给图标句柄 —— 没有它 shell 画的是默认那个,不是我们要的。
    User,
}

/// 一条待发的系统通知。字段公开(同 [`crate::tray::TraySpec`] 的做法),但**长度与内容
/// 的闸门在 [`Notification::new`] 与 [`preflight`]**,直接手搓字段也要过同一道闸。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notification {
    /// 标题(上限 [`TITLE_MAX_CHARS`];微软 UX 指南建议 ≤48 字符,超长只是显示不全,不拦)。
    pub title: String,
    /// 正文(上限 [`BODY_MAX_CHARS`;建议 ≤200])。
    pub body: String,
    pub level: Level,
    /// `false` → 加 `NIIF_NOSOUND`(连续回执不轰炸耳朵)。
    pub sound: bool,
    /// `true` → 加 `NIIF_RESPECT_QUIET_TIME`(新登录后一小时的静默期内**由系统丢弃**)。
    pub respect_quiet_time: bool,
}

/// `NOTIFYICONDATAW.szInfoTitle` 是 `[u16; 64]`,末位留给 NUL。
pub const TITLE_MAX_CHARS: usize = 63;
/// `NOTIFYICONDATAW.szInfo` 是 `[u16; 256]`,末位留给 NUL。
pub const BODY_MAX_CHARS: usize = 255;

impl Notification {
    /// 建一条通知:**文案在这里就验掉**(空、内嵌 NUL、超长一律 Err),
    /// 免得把"会被静默截断的字符串"送进宽字符字段。
    pub fn new(
        title: impl Into<String>,
        body: impl Into<String>,
        level: Level,
    ) -> crate::Result<Self> {
        let req = Self {
            title: title.into(),
            body: body.into(),
            level,
            sound: true,
            respect_quiet_time: false,
        };
        validate_text(&req)?;
        Ok(req)
    }
}

/// 托盘图标的在场档 —— [`preflight`] 的纯输入。
///
/// 为什么不让 `preflight` 自己去查窗:那样"无图标"这条判据就得依赖真机托盘,离线打不了表。
/// 查窗留给 [`show_in`],判定留给 [`preflight`],两边都能单独钉。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconPresence {
    /// 本进程已 `NIM_ADD` 成功(托盘窗在场 = 图标已挂,见 [`crate::tray`] 的失败即拆窗)。
    Attached,
    /// 托盘图标不在场(托盘没起、起失败了、或正在退场)。
    Absent,
}

/// 托盘挂图标时用的 uID —— **单源在 [`crate::tray::TRAY_UID`]**,这里只是转发名。
/// 通知按 (hWnd, uID) 找那条已挂的图标:号不一致 shell 手里就没有对应条目 → 气泡失败,
/// 而两份各自单测都还绿。所以不复制数值,只引用。
pub use crate::tray::TRAY_UID;

/// 纯前置闸门(离线判据):在场与否 + 文案合法性。
///
/// 钉住的失败模式:**没挂托盘图标却返回 `Ok`**(D29 的"静默退回占位图"就是这一类)。
pub fn preflight(req: &Notification, presence: IconPresence) -> crate::Result<()> {
    validate_text(req)?;
    match presence {
        IconPresence::Attached => Ok(()),
        IconPresence::Absent => Err(Error::Win32 {
            api: "系统通知前置:本进程没有已挂的托盘图标(托盘未启动或已退场;不代挂、不用占位图)",
            code: 0,
        }),
    }
}

/// 文案合法性(标题/正文过同一道闸,api 串自带是哪一格)。
fn validate_text(req: &Notification) -> crate::Result<()> {
    let gates = [
        (
            req.title.as_str(),
            TITLE_MAX_CHARS,
            "通知标题为空(空串送进气泡 = 没有落点的回执)",
            "通知标题超出 szInfoTitle 容量(拒而不截,请改短文案)",
        ),
        (
            req.body.as_str(),
            BODY_MAX_CHARS,
            "通知正文为空(空的回执不如不发)",
            "通知正文超出 szInfo 容量(拒而不截,请改短文案)",
        ),
    ];
    for (text, cap, empty_api, long_api) in gates {
        if text.is_empty() {
            return Err(Error::Win32 {
                api: empty_api,
                code: 0,
            });
        }
        // 内嵌 NUL 会被 PCWSTR/宽字符字段**静默截断**,尾巴上的内容凭空消失(口径同 shell::open_url)。
        if text.contains('\0') {
            return Err(Error::Encoding(
                "通知文案含内嵌 NUL,宽字符字段会静默截断".into(),
            ));
        }
        let n = text.chars().count();
        if n > cap {
            return Err(Error::Win32 {
                api: long_api,
                code: 0,
            });
        }
    }
    Ok(())
}

/// `dwInfoFlags` 组装(纯函数;数值即 `NIIF_*`,列在判据表里,不外泄给上层)。
pub fn info_flags(level: Level, sound: bool, respect_quiet_time: bool) -> u32 {
    let mut f = match level {
        Level::None => 0x0000,    // NIIF_NONE
        Level::Info => 0x0001,    // NIIF_INFO
        Level::Warning => 0x0002, // NIIF_WARNING
        Level::Error => 0x0003,   // NIIF_ERROR
        Level::User => 0x0004,    // NIIF_USER
    };
    if !sound {
        f |= 0x0010; // NIIF_NOSOUND
    }
    if respect_quiet_time {
        f |= 0x0080; // NIIF_RESPECT_QUIET_TIME
    }
    f
}

/// 把文案抄进定长宽字符字段:**装不下就 Err,绝不截一半写进去**。
/// 缓冲区先整片清零,不依赖结构体 `Default` 是否零填充(那是 windows crate 的实现细节)。
fn wide_field(text: &str, buf: &mut [u16]) -> crate::Result<()> {
    buf.iter_mut().for_each(|c| *c = 0);
    let units: Vec<u16> = text.encode_utf16().collect();
    if units.len() + 1 > buf.len() {
        return Err(Error::Win32 {
            api: "通知字段容量不足(拒而不截)",
            code: 0,
        });
    }
    buf[..units.len()].copy_from_slice(&units);
    Ok(())
}

/// 托盘图标是否在场(本进程内查窗,零副作用)。
///
/// `Ok(false)` = 没挂图标。**不是错误**:上层可以据此只走页内回执,而不是被一条 `Err`
/// 逼着去显示"通知失败"。`Err` 只留给查不到/不该猜的情况(非 Windows 的 [`Error::NotWired`])。
#[cfg(windows)]
pub fn tray_attached() -> crate::Result<bool> {
    Ok(tray_hwnd(crate::tray::TRAY_CLASS).is_some())
}

#[cfg(not(windows))]
pub fn tray_attached() -> crate::Result<bool> {
    Err(Error::NotWired {
        api: "FindWindowW(tray)",
    })
}

/// 发一条系统通知(复用本进程托盘图标)。前置不满足一律 `Err`,见模块头红线。
#[cfg(windows)]
pub fn show(req: &Notification) -> crate::Result<()> {
    show_in(crate::tray::TRAY_CLASS, TRAY_UID, req)
}

#[cfg(not(windows))]
pub fn show(_req: &Notification) -> crate::Result<()> {
    Err(Error::NotWired {
        api: "Shell_NotifyIconW(balloon)",
    })
}

/// 窗口类名 + uID 注入档(判据用,形状同 [`crate::tray::wake_in`]):
/// 测试喂**自造的类名**,那条链必须在"窗不在场/图标没挂"上如实报 `Err`,
/// 且**绝不碰机主正在跑的实例**(红线 #32)。
///
/// **可以在调用方线程(UI 线程)直接调**,不必像 [`crate::hotkey`] 那样回属主线程:
/// `Shell_NotifyIconW` 只按 `(hWnd, uID)` 找那条已挂的图标,不做窗口线程亲和检查
/// (要线程亲和的是 `RegisterHotKey`,文档明说"窗口由别的线程建的就不行",两回事)。
/// 副作用去向:气泡的回调(`NIN_BALLOONSHOW` / `NIN_BALLOONUSERCLICK` …)会以 v0 形态投进
/// 托盘窗的消息队列,`tray_wndproc` 只认 `WM_LBUTTONUP`/`WM_RBUTTONUP`,其余落 `_ => None`
/// 被吞掉 —— 不会冒充托盘点击,也不会漏事件给 bg-app 的泵。
#[cfg(windows)]
pub fn show_in(class: &str, uid: u32, req: &Notification) -> crate::Result<()> {
    use windows::Win32::UI::Shell::{
        Shell_NotifyIconW, NIF_INFO, NIM_MODIFY, NOTIFYICONDATAW, NOTIFY_ICON_INFOTIP_FLAGS,
    };

    let hwnd = tray_hwnd(class);
    let presence = match hwnd {
        Some(_) => IconPresence::Attached,
        None => IconPresence::Absent,
    };
    // 前置不满足就停在这里:无图标 → Err;文案不合法 → Err。
    preflight(req, presence)?;
    let hwnd = hwnd.expect("preflight 已确认托盘窗在场");

    // 只开 NIF_INFO 这一格:**不带 NIF_ICON / NIF_TIP / NIF_GUID**,
    // 免得一次回执把托盘的图标或提示语顺手改掉(那是托盘的账,不是通知的账)。
    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: uid,
        uFlags: NIF_INFO,
        dwInfoFlags: NOTIFY_ICON_INFOTIP_FLAGS(info_flags(
            req.level,
            req.sound,
            req.respect_quiet_time,
        )),
        ..Default::default()
    };
    // szInfoTitle = [u16; 64],szInfo = [u16; 256](windows-0.62 实测字段尺寸)。
    wide_field(&req.title, &mut nid.szInfoTitle)?;
    wide_field(&req.body, &mut nid.szInfo)?;

    if !unsafe { Shell_NotifyIconW(NIM_MODIFY, &nid) }.as_bool() {
        return Err(Error::Win32 {
            api: "Shell_NotifyIconW(balloon)",
            code: crate::last_error(),
        });
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn show_in(_class: &str, _uid: u32, _req: &Notification) -> crate::Result<()> {
    Err(Error::NotWired {
        api: "Shell_NotifyIconW(balloon)",
    })
}

/// 按类名找本进程的托盘消息窗。
///
/// windows-0.62 把 `FindWindowW` 的 NULL 包成 `Err`,而"没找到"时线程错误码未必被清 ——
/// 那个 `Err` 唯一可信的读法就是"窗不在场"(口径同 `tray::post_to_class`,不重复实现投递)。
#[cfg(windows)]
fn tray_hwnd(class: &str) -> Option<windows::Win32::Foundation::HWND> {
    use windows::core::PCWSTR;
    use windows::Win32::UI::WindowsAndMessaging::FindWindowW;

    let cls = crate::utf16(class);
    (unsafe { FindWindowW(PCWSTR(cls.as_ptr()), PCWSTR::null()) }).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(title: &str, body: &str) -> Notification {
        Notification {
            title: title.into(),
            body: body.into(),
            level: Level::Info,
            sound: true,
            respect_quiet_time: false,
        }
    }

    /// 判据②:**无图标/无托盘**这一前置必须落在 `Err`,而且是因为"没图标"这一条而 `Err`
    /// (不是文案问题) —— 同一条文案在 Attached 档要过。这条钉死"气泡没挂还报 Ok"。
    #[test]
    fn absent_icon_is_err_same_text_is_ok_when_attached() {
        let good = req("下载完成", "clipper 3.2 MB 已就位");
        let e = preflight(&good, IconPresence::Absent).expect_err("没挂图标不许 Ok");
        assert!(
            e.to_string().contains("托盘图标"),
            "错误必须点名『没挂托盘图标』这条真因,不能是含糊的 Win32 失败: {e}"
        );
        // 同一条文案在图标在场档必须过 —— 证明闸门拒的是前置,不是内容
        assert!(preflight(&good, IconPresence::Attached).is_ok());
    }

    /// 空标题/空正文/内嵌 NUL/超长一律拒;`Notification::new` 同闸(手搓字段也过 preflight)。
    #[test]
    fn text_gates_reject_not_truncate() {
        assert!(preflight(&req("", "正文"), IconPresence::Attached).is_err());
        assert!(preflight(&req("标题", ""), IconPresence::Attached).is_err());
        assert!(preflight(&req("标\0题", "正文"), IconPresence::Attached).is_err());
        assert!(preflight(&req("标题", "正文\0尾巴"), IconPresence::Attached).is_err());
        // 边界:恰好到容量上限放过,多一个字符拒(判据同时钉住"边界不误杀")
        let t_ok = "标".repeat(TITLE_MAX_CHARS);
        let t_over = "标".repeat(TITLE_MAX_CHARS + 1);
        let b_ok = "内".repeat(BODY_MAX_CHARS);
        let b_over = "内".repeat(BODY_MAX_CHARS + 1);
        assert!(preflight(&req(&t_ok, "正文"), IconPresence::Attached).is_ok());
        assert!(preflight(&req(&t_over, "正文"), IconPresence::Attached).is_err());
        assert!(preflight(&req("标题", &b_ok), IconPresence::Attached).is_ok());
        assert!(preflight(&req("标题", &b_over), IconPresence::Attached).is_err());
        // 两格字段各有各的容量:标题超长不能靠"正文还放得下"混过去
        assert!(Notification::new(&t_over, "正文", Level::Info).is_err());
        assert!(Notification::new("标题", &b_over, Level::Info).is_err());
        assert!(Notification::new("", "正文", Level::Info).is_err());
        assert!(Notification::new("标题", "正文\0", Level::Info).is_err());
        assert!(Notification::new(&t_ok, &b_ok, Level::Warning).is_ok());
    }

    /// `dwInfoFlags` 组装表(含 NOSOUND / RESPECT_QUIET_TIME 的组合档)。
    #[test]
    fn info_flags_table() {
        assert_eq!(info_flags(Level::None, true, false), 0x0000);
        assert_eq!(info_flags(Level::Info, true, false), 0x0001);
        assert_eq!(info_flags(Level::Warning, true, false), 0x0002);
        assert_eq!(info_flags(Level::Error, true, false), 0x0003);
        assert_eq!(info_flags(Level::User, true, false), 0x0004);
        assert_eq!(info_flags(Level::Info, false, false), 0x0011);
        assert_eq!(info_flags(Level::Error, true, true), 0x0083);
        assert_eq!(info_flags(Level::None, false, true), 0x0090);
    }

    /// 字段抄写:带代理对的中文/emoji 必须原样落地并以 NUL 收尾;装不下要 Err。
    #[test]
    fn wide_field_copies_terminates_and_rejects_overflow() {
        let mut buf = [0xABu16; 8];
        wide_field("ab", &mut buf).expect("2 字符进 8 槽");
        assert_eq!(&buf[..3], &[b'a' as u16, b'b' as u16, 0]);
        assert!(buf[3..].iter().all(|&c| c == 0), "没写到的槽必须被清 0");

        // 代理对算 2 个宽字符单位:6 个单位 + NUL = 7 ≤ 8 放过
        let mut b2 = [0u16; 8];
        wide_field("😀😀😀", &mut b2).unwrap();
        let units: Vec<u16> = "😀😀😀".encode_utf16().collect();
        assert_eq!(units.len(), 6, "3 个 emoji 应是 6 个 UTF-16 单位");
        assert_eq!(&b2[..6], &units[..]);
        assert_eq!(b2[6], 0);

        // 5 个 emoji = 10 个单位,进 8 槽必须拒(而不是截成 3 个半)
        let mut b3 = [0u16; 8];
        assert!(wide_field("😀😀😀😀😀", &mut b3).is_err());
        assert!(b3.iter().all(|&c| c == 0), "拒掉的缓冲不许留半截内容");
    }
}
