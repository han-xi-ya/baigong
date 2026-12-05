//! A3 全局热键 —— `RegisterHotKey` + `WM_HOTKEY` 分发,自带**独占消息窗线程**与 RAII 释放。
//!
//! # 线程形态(二选一,选的是「新建隐藏消息窗线程」)
//! 理由三条,前两条是文档硬约束:
//! 1. `RegisterHotKey` **"fails if you try to associate a hot key with a window created by
//!    another thread"**;`UnregisterHotKey` 的原文是 "Frees a hot key previously registered by
//!    **the calling thread**" —— 注册 / 收消息 / 注销必须绑在**同一个线程**上。上层(bg-app)
//!    的泵跑在 UI 线程,把热键挂到调用方线程就等于要求每个调用方都替我们泵消息。
//! 2. 复用托盘消息窗(`tray::TRAY_CLASS`)会把热键生命周期焊在托盘上:托盘降级或 `tray::stop`
//!    之后窗口就没了,热键跟着失效 yet 上层毫不知情;并且那要改 [`crate::tray`] 的 WndProc
//!    与事件枚举(本轮 ownership 不含 tray.rs)。
//! 3. 形状与本 crate 已有的 [`crate::tray`] 同构(独立线程 + `HWND_MESSAGE` 属主 + 事件折成
//!    mpsc 给 bg-app 16ms 泵 + `Drop`/`stop` 收线程)—— **不新造第二套约定**。
//! 代价:多一个线程 + 一个 message-only 窗(不上屏、不进任务切换),与托盘同一量级。
//!
//! # 不谎报(本仓红线)
//! - `Ok` 只在 `RegisterHotKey` 真成功时给出;失败带**原始 win32 码**(1409 =
//!   `ERROR_HOTKEY_ALREADY_REGISTERED` 被占,87 = 参数非法,5 = 被更高完整性级别占了),
//!   上层用 [`reason`] 折成可显示的档位,不必自己认 winerror.h;
//! - 命令是**同步往返**的:调用方等 pump 线程真跑完 API 才拿结果。泵线程不在场/没人回执一律
//!   `Err` —— "投了消息就当注册成功"正是档案 #17/#18 那一族(收下摘要不校验);
//! - 参数非法(裸键、F12、非字母数字的 `Char`)在**送 API 之前**就 `Err`,用 `code: 0` +
//!   自解释 api 串:这些没有系统错误码可给,拿伪码冒充同样是谎报(口径同 `tray::IconRgba::check`)。
//!
//! # 实测(本轮,2026-12-05,Win11 22631)
//! - 注册成功 → 合成按键后 0.4s 内从信道收到 `HotkeyEvent`(`WM_HOTKEY` 真进泵):
//!   `tests/win32_surface.rs::hotkey_press_delivers_event`(`#[ignore]`);
//! - 同一组合第二次注册 → `ERROR_HOTKEY_ALREADY_REGISTERED(1409)` → [`Reason::Occupied`] ✓
//!   且失败的登记**不留在快照里**;
//! - 注销一个没注册过的 id → `ERROR_HOTKEY_NOT_REGISTERED(1419)` → 折成 `Ok(None)`
//!   (**"没有"不是失败**,也不是"又摘掉一次");
//! - `Drop` 之后再注册同一组合成功 ✓ 键真还给系统(线程/窗/类一并归还);
//! - 同一个类名的第二个泵 → `RegisterClassExW` 报 1410(`ERROR_CLASS_ALREADY_EXISTS`)→ `Err`,
//!   不会静默共用别人的消息窗。
//!
//! # 边界纪律
//! `MOD_*` / `VK_*` 一个都不出本模块:上层拿到的是 [`Mods`] + [`Key`]。字面量与 SDK 常量的
//! 一致性由 `#[cfg(windows)]` 的对照测试钉住(见 `sdk_table_agrees_with_windows_crate`),
//! 所以这里的数字不会悄悄烂掉。

use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use crate::Error;

/// 修饰键档位。`no_repeat` = `MOD_NOREPEAT`(按住不放不再连发事件,Vista+)。
///
/// 用五个 bool 而不是位掩码:**位掩码就是 Win32 的形状**,漏给上层等于把
/// `MOD_ALT|MOD_CONTROL` 这套数字变成公共契约。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Mods {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    /// `Win` = `MOD_WIN`。**注意**:微软文档把"带 Windows 键的快捷方式"划给系统自用
    /// ("Keyboard shortcuts that involve the WINDOWS key are reserved for use by the operating
    /// system"),注册可能直接被系统抢走或行为随版本变 —— 允许调用方这么配,但上层要准备好
    /// [`Reason::Occupied`] 的回落话术,别把它当"我们的键没生效"。
    pub win: bool,
    pub no_repeat: bool,
}

impl Mods {
    pub const NONE: Self = Self {
        ctrl: false,
        alt: false,
        shift: false,
        win: false,
        no_repeat: false,
    };

    pub const fn ctrl(mut self) -> Self {
        self.ctrl = true;
        self
    }
    pub const fn alt(mut self) -> Self {
        self.alt = true;
        self
    }
    pub const fn shift(mut self) -> Self {
        self.shift = true;
        self
    }
    pub const fn win(mut self) -> Self {
        self.win = true;
        self
    }
    pub const fn no_repeat(mut self) -> Self {
        self.no_repeat = true;
        self
    }

    /// 是否含**真**修饰键(`no_repeat` 不算:它改的是自动重复行为,不改变按键归属)。
    pub const fn has_modifier(self) -> bool {
        self.ctrl || self.alt || self.shift || self.win
    }

    /// 送 `RegisterHotKey` 的 `fsModifiers`(数值即 `MOD_*`,只在本 crate 内出现)。
    pub(crate) const fn flags(self) -> u32 {
        let mut f = 0u32;
        if self.alt {
            f |= 0x0001; // MOD_ALT
        }
        if self.ctrl {
            f |= 0x0002; // MOD_CONTROL
        }
        if self.shift {
            f |= 0x0004; // MOD_SHIFT
        }
        if self.win {
            f |= 0x0008; // MOD_WIN
        }
        if self.no_repeat {
            f |= 0x4000; // MOD_NOREPEAT
        }
        f
    }
}

/// 主键档位。`Char` 只接 ASCII 字母/数字(它们的 VK 值与大写 ASCII 同值且连续);
/// 其它键位各有具名档位。要加新键就在这里加一档并补映射表 + 对照测试,
/// **不要**开一个 `Raw(u32)` 出口 —— 那是把 `VK_*` 常量从后门漏给上层。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// A–Z / 0–9(大小写无关)
    Char(char),
    /// F1–F24
    F(u8),
    Enter,
    Tab,
    Space,
    Escape,
    Backspace,
    Delete,
    Insert,
    Home,
    End,
    PageUp,
    PageDown,
    Up,
    Down,
    Left,
    Right,
    /// 主键盘 `-`(`VK_OEM_MINUS`)
    Minus,
    /// `=`(`VK_OEM_PLUS`)
    Equal,
    /// `[`
    OpenBracket,
    /// `]`
    CloseBracket,
    /// `\`
    Backslash,
    /// `/`
    Slash,
    /// `;`
    Semicolon,
    /// `'`
    Quote,
    /// `,`
    Comma,
    /// `.`
    Period,
    /// `` ` ``
    Backquote,
    /// 小键盘 0–9
    Numpad(u8),
    PrintScreen,
    CapsLock,
    NumLock,
    ScrollLock,
    Sleep,
    VolumeMute,
    VolumeDown,
    VolumeUp,
    MediaPlayPause,
    MediaNextTrack,
    MediaPrevTrack,
    MediaStop,
    LaunchMail,
}

impl Key {
    /// 虚拟键码(纯函数,全平台可比对)。
    ///
    /// `Char` 里非字母数字的取值在这里**不报错**而是照 ASCII 落位:拒它是
    /// [`HotkeySpec::validate`] 的事(那种字符不该成为一档),这样映射表是**全覆盖**的纯函数,
    /// [`conflicts`](HotkeySpec::conflicts) 不必处理"算不出来"这种状态。
    pub(crate) const fn vk_of(self) -> u32 {
        match self {
            // 'a'..='z' 归一到 ASCII 大写即 VK_A..VK_Z(65..90);'0'..='9' = 48..57。
            Key::Char(c) => {
                let u = c as u32;
                if u >= 97 && u <= 122 {
                    u - 32
                } else {
                    u
                }
            }
            // F1 = 112,连续到 F24 = 135。
            Key::F(n) => 111 + n as u32,
            Key::Enter => 13,                // VK_RETURN
            Key::Tab => 9,                   // VK_TAB
            Key::Space => 32,                // VK_SPACE
            Key::Escape => 27,               // VK_ESCAPE
            Key::Backspace => 8,             // VK_BACK
            Key::Delete => 46,               // VK_DELETE
            Key::Insert => 45,               // VK_INSERT
            Key::Home => 36,                 // VK_HOME
            Key::End => 35,                  // VK_END
            Key::PageUp => 33,               // VK_PRIOR
            Key::PageDown => 34,             // VK_NEXT
            Key::Left => 37,                 // VK_LEFT
            Key::Right => 39,                // VK_RIGHT
            Key::Up => 38,                   // VK_UP
            Key::Down => 40,                 // VK_DOWN
            Key::Minus => 189,               // VK_OEM_MINUS
            Key::Equal => 187,               // VK_OEM_PLUS
            Key::OpenBracket => 219,         // VK_OEM_4
            Key::CloseBracket => 221,        // VK_OEM_6
            Key::Backslash => 220,           // VK_OEM_5
            Key::Slash => 191,               // VK_OEM_2
            Key::Semicolon => 186,           // VK_OEM_1
            Key::Quote => 222,               // VK_OEM_7
            Key::Comma => 188,               // VK_OEM_COMMA
            Key::Period => 190,              // VK_OEM_PERIOD
            Key::Backquote => 192,           // VK_OEM_3
            Key::Numpad(n) => 96 + n as u32, // VK_NUMPAD0 + n
            Key::PrintScreen => 44,          // VK_SNAPSHOT
            Key::CapsLock => 20,             // VK_CAPITAL
            Key::NumLock => 144,             // VK_NUMLOCK
            Key::ScrollLock => 145,          // VK_SCROLL
            Key::Sleep => 95,                // VK_SLEEP
            Key::VolumeMute => 173,          // VK_VOLUME_MUTE
            Key::VolumeDown => 174,          // VK_VOLUME_DOWN
            Key::VolumeUp => 175,            // VK_VOLUME_UP
            Key::MediaPlayPause => 179,      // VK_MEDIA_PLAY_PAUSE
            Key::MediaNextTrack => 176,      // VK_MEDIA_NEXT_TRACK
            Key::MediaPrevTrack => 177,      // VK_MEDIA_PREV_TRACK
            Key::MediaStop => 178,           // VK_MEDIA_STOP
            Key::LaunchMail => 180,          // VK_LAUNCH_MAIL
        }
    }
}

/// 一个按键组合(修饰键 + 主键)。送 API 之前必须过 [`validate`](Self::validate)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HotkeySpec {
    pub mods: Mods,
    pub key: Key,
}

impl HotkeySpec {
    pub fn new(mods: Mods, key: Key) -> crate::Result<Self> {
        let spec = Self { mods, key };
        spec.validate()?;
        Ok(spec)
    }

    /// 参数闸门(字段公开 → 手搓的 spec 也逃不掉):
    /// - **裸键拒**:`RegisterHotKey` 接受无修饰组合,但那会把全机这个键吞掉,用户在别的
    ///   软件里连字都打不出来 —— 托管台没有这个权力;
    /// - `Char` 非字母数字拒(映射表里没有它,送下去就是一个凭空的 VK 数);
    /// - `F(0)` / `F(>24)` 拒;`F12` 拒 —— 文档原话 "The F12 key is reserved for use by the
    ///   debugger at all times, so it should not be registered as a hot key";
    /// - `Numpad(>9)` 拒。
    pub fn validate(self) -> crate::Result<()> {
        const fn reject(api: &'static str) -> Error {
            Error::Win32 { api, code: 0 }
        }
        if !self.mods.has_modifier() {
            return Err(reject(
                "热键至少要一个修饰键(ctrl/alt/shift/win):裸键会抢走全机打字",
            ));
        }
        match self.key {
            Key::Char(c) if !c.is_ascii_alphanumeric() => {
                return Err(reject(
                    "热键主键 Char 只接 ASCII 字母/数字(其它键位请用具名档位)",
                ))
            }
            Key::F(n) if n == 0 || n > 24 => return Err(reject("功能键档位是 F1–F24")),
            Key::F(12) => return Err(reject("F12 保留给调试器(文档明说),不当热键")),
            Key::Numpad(n) if n > 9 => return Err(reject("小键盘档位是 Numpad(0..=9)")),
            _ => {}
        }
        Ok(())
    }

    /// 两个组合是否**抢同一组按键**(纯函数,零系统调用)。
    ///
    /// 口径 = 真修饰键位相同 **且** 主键 VK 相同。`MOD_NOREPEAT` 刻意不参与:它只改
    /// "按住连发要不要重复上报",不改变按键归属 —— 把它算进去会把 `Ctrl+Alt+C(带 NOREPEAT)`
    /// 与 `Ctrl+Alt+C(不带)`判成"不冲突",而系统在那一步直接报 1409(占用档必须撞得出来)。
    /// 设置面板用它先撞一遍,不必真的注册两次去试探。
    pub fn conflicts(self, other: Self) -> bool {
        const REAL_MODS: u32 = 0x0001 | 0x0002 | 0x0004 | 0x0008; // ALT|CONTROL|SHIFT|WIN
        (self.mods.flags() & REAL_MODS) == (other.mods.flags() & REAL_MODS)
            && self.key.vk_of() == other.key.vk_of()
    }
}

/// 已注册热键的把手。数值是**本模块自己分配的**标识(不是 Win32 常量),按文档限在应用档
/// `0x0000..=0xBFFF`(`RegisterHotKey` Remarks:只有共享 DLL 才用 0xC000..0xFFFF)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct HotkeyId(u32);

impl HotkeyId {
    /// 应用可用档的上限(含)。
    pub const APP_MAX: u32 = 0xBFFF;

    pub const fn get(self) -> u32 {
        self.0
    }

    /// 还原一个先前由本模块分配的标识(判据与"配置里存着 id"这类持久化用)。
    /// 不做范围校验:送一个不存在的 id 给 [`Hotkeys::unregister`] 会得到 `Ok(false)`
    /// (我们手里没这条),那是真话,不是谎报。
    pub const fn from_raw(v: u32) -> Self {
        Self(v)
    }
}

/// 热键按下事件(bg-app 泵消费;形状同 [`crate::tray::TrayEvent`])。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HotkeyEvent {
    pub id: HotkeyId,
    /// 带上当时注册的组合:上层不必再查一次,日志也能自证"确实是这个键"。
    pub spec: HotkeySpec,
}

/// 一次成功注册的回执 = 把手 + 实际注册的组合。
///
/// 为什么不分开返回:装配根要把"哪个模块占了哪个键"记进自己的表,拿 `(id, spec)` 一对回来
/// 就等于让**注册那一刻的真值**流入表里,而不是事后凭 `id` 去反查(反查在热键已被替换后
/// 会拿到新的那条,档案 #26 同一族:回执与真值分两处存必然对不上)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Binding {
    pub id: HotkeyId,
    pub spec: HotkeySpec,
}

/// 失败档位:上层显示/决策用,不需要也不许再去看 winerror.h。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// 被别的窗口/进程占了(1409 = `ERROR_HOTKEY_ALREADY_REGISTERED`)。
    Occupied,
    /// 参数非法(87 = `ERROR_INVALID_PARAMETER`)。
    InvalidParameter,
    /// 权限/完整性级别不够(5 = `ERROR_ACCESS_DENIED`)。
    DeniedBySystem,
    /// 系统说这条热键根本没注册过(1419 = `ERROR_HOTKEY_NOT_REGISTERED`)。
    /// 注销路径把它折成 `Ok(None)` 而不是 `Err`(见 [`Hotkeys::unregister`]),这里留着给
    /// 别的调用点/日志辨认真因。
    NotRegistered,
    /// 本模块判掉的(参数闸门):**没有系统错误码可给**,api 串是真因。
    LocalRejection,
    /// 泵线程不在场:命令没人收,或**收走却没回执**(半路死,可能已占住组合)——
    /// 两档的 api 串不同,但处置相同(别去改文案,该去重启/换组合)。
    PumpGone,
    /// 这条路在本平台没实现(`NotWired`)。
    Unsupported,
    /// 其它系统码(原样带出,便于日志)。
    Other(u32),
}

/// 把 [`crate::Error`] 折成 [`Reason`]。
pub fn reason(err: &crate::Error) -> Reason {
    match err {
        Error::Win32 { code, api } => match crate::unwrap_hresult(*code) {
            0 => match *api {
                // 同一格 code: 0 有两个真因,靠 api 串分开(两条的处置不同,不能并档)
                c if c.starts_with("热键命令被收走") => Reason::PumpGone,
                c if c.starts_with("热键泵线程不在场") => Reason::PumpGone,
                _ => Reason::LocalRejection,
            },
            1409 => Reason::Occupied,
            87 => Reason::InvalidParameter,
            5 => Reason::DeniedBySystem,
            1419 => Reason::NotRegistered,
            other => Reason::Other(other),
        },
        Error::NotWired { .. } => Reason::Unsupported,
        Error::Encoding(_) => Reason::LocalRejection,
    }
}

/// 纯系统码 → 分类(判据用;`code: 0` 在这里只能落到 [`Reason::LocalRejection`],
/// 泵不在场那一档要看 [`reason`] 整条错误 —— 因为它是本地判定,本来就没有系统码)。
pub fn classify(code: u32) -> Reason {
    match crate::unwrap_hresult(code) {
        1409 => Reason::Occupied,
        87 => Reason::InvalidParameter,
        5 => Reason::DeniedBySystem,
        1419 => Reason::NotRegistered,
        0 => Reason::LocalRejection,
        other => Reason::Other(other),
    }
}

/// 热键持有者:一个隐藏消息窗线程 + 命令往返通道。
///
/// `Drop` 即 [`stop`](stop):**在 pump 线程里**把每条在场注册 `UnregisterHotKey`、拆窗、摘类,
/// 然后 join 返回(RAII 释放)。调用方不用记着收尾,也不会留下"热键还占着、收消息的人没了"
/// 的孤儿 —— 那正是"红点只加不灭"那一族(档案 #18)。
pub struct Hotkeys {
    inner: Arc<Inner>,
    thread: Option<JoinHandle<()>>,
    next_id: AtomicU32,
}

impl std::fmt::Debug for Hotkeys {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // 泵线程在不在、窗句柄给了谁、排了几条 id —— 出问题时最先看的三样。
        f.debug_struct("Hotkeys")
            .field(
                "pump_alive",
                &self.thread.as_ref().is_some_and(|t| !t.is_finished()),
            )
            .field("hwnd", &self.inner.hwnd.load(Ordering::Relaxed))
            .field("next_id", &self.next_id.load(Ordering::Relaxed))
            .finish()
    }
}

#[derive(Debug)]
struct Inner {
    /// `Sender` 本身 `!Sync`,包 Mutex 让 `Hotkeys` 保持 `Send`(装配根能把它放进结构体)。
    cmd_tx: Mutex<Sender<Cmd>>,
    /// pump 线程建好的窗句柄(isize;0 = 还没建好)。只用来唤醒泵。
    hwnd: AtomicIsize,
}

/// pump 线程与调用方之间的命令。每条带回执通道:调用方**等真结果**。
enum Cmd {
    Register {
        spec: HotkeySpec,
        id: u32,
        reply: Sender<crate::Result<HotkeySpec>>,
    },
    Unregister {
        id: u32,
        reply: Sender<crate::Result<Option<HotkeySpec>>>,
    },
    Query {
        reply: Sender<Vec<(u32, HotkeySpec)>>,
    },
    Shutdown,
}

/// 泵唤醒消息(命令走 mpsc,消息只负责把阻塞在 `GetMessage` 的线程叫醒)。
const WM_CMD: u32 = crate::WM_APP_BASE + 4;
/// 本模块专属的 message-only 窗类**前缀**(与 `tray::TRAY_CLASS` 分开:两个线程两套类,
/// 谁退场都不影响对方)。完整名 = `前缀-pid[后缀]`:
/// - 带 pid:同一台机器上多个百工实例(便携版可以多开)不共享一个类,`RegisterClassExW`
///   不会撞 1410(`ERROR_CLASS_ALREADY_EXISTS`);
/// - 后缀注入档给判据用(形状同 [`crate::tray::wake_in`]):每条测试用自己的后缀,
///   既不互相撞,也**绝不去碰机主在跑的实例**(红线 #32);
/// - **同一个类名只许有一个泵**:第二次 `spawn_in` 同后缀必然 `Err` —— 这不是限制,
///   而是"谁占着这个类"的可观察证据;`Drop` 之后同后缀再起得来,才证明类/窗/线程真归还了。
const HOTKEY_CLASS_PREFIX: &str = "BaigongHotkeyWnd";

fn pump_class(suffix: &str) -> String {
    format!("{HOTKEY_CLASS_PREFIX}-{}{suffix}", std::process::id())
}

/// 命令通道没人接(泵线程已退、或建窗失败后自行收摊)。
const GONE: &str = "热键泵线程不在场(已退出或建窗失败)";
/// 命令被收走了,但没有回执(pump 线程在跑到 `RegisterHotKey` 之前就死了)。
/// **单列一档**:把它并进 [`GONE`] 就等于把"半路死"说成"还没起"——
/// 后果不一样:前者可能已经占住组合(要人工/重启清),后者什么都没占。
const GONE_REPLY: &str = "热键命令被收走但没有回执(泵线程半路退出,可能已占住组合)";

// pump 线程独占的两样:事件出口(WndProc 用)与在场注册表(退场逐条归还 + 事件回查)。
#[cfg(windows)]
thread_local! {
    static HOTKEY_TX: std::cell::RefCell<Option<Sender<HotkeyEvent>>> =
        const { std::cell::RefCell::new(None) };
    static LIVE: std::cell::RefCell<std::collections::BTreeMap<u32, HotkeySpec>> =
        const { std::cell::RefCell::new(std::collections::BTreeMap::new()) };
}

/// 起热键线程并把事件接进 `events`(信道由调用方建 —— 形状同 [`crate::tray::start`],
/// bg-app 那边就是同一个 16ms 泵同时吃托盘和热键)。
///
/// 失败带真码(取模块句柄 / 注册类 / 建窗任一步);失败时**不留半个线程、半个窗、半个类**:
/// `spawn` 在建窗失败时把错误原样上抛,线程自己收摊,调用方拿不到 `Hotkeys`。
#[cfg(windows)]
pub fn spawn(events: Sender<HotkeyEvent>) -> crate::Result<Hotkeys> {
    spawn_in("", events)
}

/// 类名后缀注入档(判据用):见 [`HOTKEY_CLASS_PREFIX`] 的说明。生产路径走 [`spawn`]。
#[cfg(windows)]
pub fn spawn_in(suffix: &str, events: Sender<HotkeyEvent>) -> crate::Result<Hotkeys> {
    let (cmd_tx, cmd_rx) = channel::<Cmd>();
    let (ready_tx, ready_rx) = channel::<crate::Result<()>>();
    let inner = Arc::new(Inner {
        cmd_tx: Mutex::new(cmd_tx),
        hwnd: AtomicIsize::new(0),
    });
    let pump_inner = Arc::clone(&inner);
    let class = pump_class(suffix);
    let thread = std::thread::Builder::new()
        .name(format!("bg-hotkey-{class}"))
        .spawn(move || run_pump(pump_inner, cmd_rx, ready_tx, events, class))
        .map_err(|_| Error::Win32 {
            api: "hotkey thread spawn",
            code: 0,
        })?;
    // 等建窗结果(与 tray::start 同法):没建好就没有 Hotkeys 可漏。
    let ready = match ready_rx.recv() {
        Ok(r) => r,
        Err(_) => Err(Error::Win32 {
            api: "hotkey ready(线程在回报结果之前就退了)",
            code: 0,
        }),
    };
    if let Err(e) = ready {
        // 建窗失败那一路线程自己已经收摊,join 只是不留僵尸。
        let _ = thread.join();
        return Err(e);
    }
    Ok(Hotkeys {
        inner,
        thread: Some(thread),
        next_id: AtomicU32::new(1),
    })
}

#[cfg(not(windows))]
pub fn spawn(_events: Sender<HotkeyEvent>) -> crate::Result<Hotkeys> {
    Err(Error::NotWired {
        api: "RegisterHotKey",
    })
}

#[cfg(not(windows))]
pub fn spawn_in(_suffix: &str, _events: Sender<HotkeyEvent>) -> crate::Result<Hotkeys> {
    Err(Error::NotWired {
        api: "RegisterHotKey",
    })
}

impl Hotkeys {
    /// 注册一条全局热键:成功返回**把手 + 实际注册的组合**(装配根拿这一对回填自己的表,
    /// 不再另存一份可能漂移的 spec —— 档案 #26:回执与真值分两处存必然对不上)。
    ///
    /// 同步往返:pump 线程真跑完 `RegisterHotKey` 才有结果。同组合重复注册(包括本进程
    /// 自己占的那条)由系统报 1409 → [`Reason::Occupied`];本模块**不预先代劳去猜占用**,
    /// 免得把系统的答复换成自己的猜测。
    pub fn register(&self, spec: HotkeySpec) -> crate::Result<Binding> {
        spec.validate()?;
        let id = self.alloc_id()?;
        let (tx, rx) = channel();
        self.dispatch(Cmd::Register {
            spec,
            id: id.0,
            reply: tx,
        })?;
        // 没回执 = 泵半路死了(与"泵不在场"分档,见 GONE_REPLY)
        let got = rx.recv().map_err(|_| Error::Win32 {
            api: GONE_REPLY,
            code: 0,
        })??;
        Ok(Binding { id, spec: got })
    }

    /// 注销一条。`Ok(None)` = **系统确认这条没注册过**(1419,或登记与系统都说没有):
    /// "没有"不等于"成功注销了",与 [`crate::tray::wake`] 的 `Ok(false)` 同一口径。
    /// `Ok(Some(spec))` = 真摘掉了那条,并把摘掉的组合交回给调用方记账。
    pub fn unregister(&self, id: HotkeyId) -> crate::Result<Option<HotkeySpec>> {
        let (tx, rx) = channel();
        self.dispatch(Cmd::Unregister {
            id: id.0,
            reply: tx,
        })?;
        rx.recv().map_err(|_| Error::Win32 {
            api: GONE_REPLY,
            code: 0,
        })?
    }

    /// 在场注册的快照(设置面板显示"哪个键占了哪条"用)。
    /// 查不到就是 `Err`,**不给"空表"冒充"一条都没注册"**(谎报成功的新变种)。
    pub fn bindings(&self) -> crate::Result<Vec<Binding>> {
        let (tx, rx) = channel();
        self.dispatch(Cmd::Query { reply: tx })?;
        let snap = rx.recv().map_err(|_| Error::Win32 {
            api: GONE_REPLY,
            code: 0,
        })?;
        Ok(snap
            .into_iter()
            .map(|(id, spec)| Binding {
                id: HotkeyId(id),
                spec,
            })
            .collect())
    }

    /// 分配热键标识:只用应用档,用尽报错,**绝不绕回复用**(绕回会把还活着的键顶掉)。
    fn alloc_id(&self) -> crate::Result<HotkeyId> {
        let raw = self.next_id.fetch_add(1, Ordering::Relaxed);
        if raw > HotkeyId::APP_MAX {
            self.next_id.fetch_sub(1, Ordering::Relaxed);
            return Err(Error::Win32 {
                api: "热键标识用尽(应用档 0x0–0xBFFF)",
                code: 0,
            });
        }
        Ok(HotkeyId(raw))
    }

    fn dispatch(&self, cmd: Cmd) -> crate::Result<()> {
        let guard = self
            .inner
            .cmd_tx
            .lock()
            .map_err(|_| Error::Win32 { api: GONE, code: 0 })?;
        guard
            .send(cmd)
            .map_err(|_| Error::Win32 { api: GONE, code: 0 })?;
        drop(guard);
        wake_pump(&self.inner.hwnd);
        Ok(())
    }
}

/// 停热键线程:Shutdown → pump 线程逐条 `UnregisterHotKey` → 拆窗 → 摘类 → join。
/// 幂等;`Drop` 走的就是这里(与 [`crate::tray::stop`] 同形)。
pub fn stop(hotkeys: &mut Hotkeys) {
    if let Some(t) = hotkeys.thread.take() {
        // 投不出去(线程已经自己退了)也要 join:join 才是"确认收尾过"的依据。
        let _ = hotkeys.dispatch(Cmd::Shutdown);
        if t.join().is_err() {
            eprintln!("bg-hotkey: 泵线程异常退出,热键可能仍占着组合(见上一条日志)");
        }
    }
}

impl Drop for Hotkeys {
    fn drop(&mut self) {
        stop(self);
    }
}

#[cfg(windows)]
fn wake_pump(hwnd: &AtomicIsize) {
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

    let raw = hwnd.load(Ordering::Acquire);
    if raw == 0 {
        // 窗还没建好:`spawn` 只在建窗成功后返回,正常路径到不了这里。
        // 走到这里就是并发退场,命令仍在队列里,由泵的首次抽干处理 —— 不谎报"已唤醒"。
        return;
    }
    unsafe {
        let _ = PostMessageW(
            Some(HWND(raw as *mut core::ffi::c_void)),
            WM_CMD,
            WPARAM(0),
            LPARAM(0),
        );
    }
}

#[cfg(not(windows))]
fn wake_pump(_hwnd: &AtomicIsize) {}

/// 线程体:建窗 → 回报就绪 → 泵 → 退场归还。
#[cfg(windows)]
fn run_pump(
    inner: Arc<Inner>,
    cmd_rx: Receiver<Cmd>,
    ready_tx: Sender<crate::Result<()>>,
    ev_tx: Sender<HotkeyEvent>,
    class: String,
) {
    if let Err(e) = run_pump_inner(inner, cmd_rx, ready_tx, ev_tx, &class) {
        eprintln!("bg-hotkey: {e}");
    }
}

#[cfg(windows)]
fn run_pump_inner(
    inner: Arc<Inner>,
    cmd_rx: Receiver<Cmd>,
    ready_tx: Sender<crate::Result<()>>,
    ev_tx: Sender<HotkeyEvent>,
    class: &str,
) -> crate::Result<()> {
    use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, GetMessageW, MSG};

    HOTKEY_TX.with(|t| *t.borrow_mut() = Some(ev_tx));

    let hwnd = match build_window(class) {
        Ok(h) => h,
        Err(e) => {
            // 建窗失败:没有窗就没法泵,把错误原样送回调用方(它会 Err 上抛),并收掉本线程的账。
            let _ = ready_tx.send(Err(e));
            HOTKEY_TX.with(|t| drop(t.borrow_mut().take()));
            return Ok(());
        }
    };

    // 顺序要紧:先公布句柄(从此调用方能唤醒我们)→ 再报就绪 → 再进泵。
    // `spawn` 在收到就绪后才把 `Hotkeys` 交出去,所以不存在"命令早于句柄公布"的窗口期。
    inner.hwnd.store(hwnd.0 as isize, Ordering::Release);
    let _ = ready_tx.send(Ok(()));
    // 就绪与首条命令可能前后脚到:进泵前先把队列抽干一次。
    if drain(&cmd_rx, hwnd) {
        teardown(hwnd, class);
        return Ok(());
    }

    loop {
        let mut msg = MSG::default();
        let got = unsafe { GetMessageW(&mut msg, None, 0, 0) };
        // 0 = WM_QUIT;-1 = 出错(再转就是空转烧 CPU)。两档都走退场归还。
        if got.0 <= 0 {
            break;
        }
        if msg.message == WM_CMD {
            if drain(&cmd_rx, hwnd) {
                break;
            }
        } else {
            // WM_HOTKEY 经 DispatchMessage 进 WndProc(和托盘同一套泵纪律)。
            let _ = unsafe { DispatchMessageW(&msg) };
        }
    }
    teardown(hwnd, class);
    Ok(())
}

/// 建 message-only 窗 + 专属类。失败路径把已经拿到手的东西还回去(类不许悬着),
/// 与 `tray::run_pump_inner` 同一纪律。
#[cfg(windows)]
fn build_window(class: &str) -> crate::Result<windows::Win32::Foundation::HWND> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::HINSTANCE;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, RegisterClassExW, UnregisterClassW, HWND_MESSAGE, WNDCLASSEXW,
    };

    unsafe {
        let hinst = GetModuleHandleW(None).map_err(|e| Error::Win32 {
            api: "GetModuleHandleW",
            code: crate::win32_code(&e.code()),
        })?;
        let cls = crate::utf16(class);
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(hotkey_wndproc),
            hInstance: HINSTANCE(hinst.0),
            lpszClassName: PCWSTR(cls.as_ptr()),
            ..Default::default()
        };
        if RegisterClassExW(&wc) == 0 {
            return Err(Error::Win32 {
                api: "RegisterClassExW(hotkey)",
                code: crate::last_error(),
            });
        }
        match CreateWindowExW(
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
            Ok(h) => Ok(h),
            Err(e) => {
                let _ = UnregisterClassW(PCWSTR(cls.as_ptr()), Some(HINSTANCE(hinst.0)));
                Err(Error::Win32 {
                    api: "CreateWindowExW(hotkey)",
                    code: crate::win32_code(&e.code()),
                })
            }
        }
    }
}

/// 取走并处理队列里的命令;返回 `true` = 收到 Shutdown(让泵退出做归还)。
#[cfg(windows)]
fn drain(cmd_rx: &Receiver<Cmd>, hwnd: windows::Win32::Foundation::HWND) -> bool {
    let mut shutdown = false;
    while let Ok(cmd) = cmd_rx.try_recv() {
        match cmd {
            Cmd::Register { spec, id, reply } => {
                let _ = reply.send(register_on_pump(hwnd, spec, id));
            }
            Cmd::Unregister { id, reply } => {
                let _ = reply.send(unregister_on_pump(hwnd, id));
            }
            Cmd::Query { reply } => {
                let snap = LIVE.with(|l| l.borrow().iter().map(|(k, v)| (*k, *v)).collect());
                let _ = reply.send(snap);
            }
            Cmd::Shutdown => shutdown = true,
        }
    }
    shutdown
}

/// 在**窗的属主线程**上注册(文档要求,见模块头第 1 条)。成功才登记进 `LIVE`,
/// 并把组合原样交回(调用方据此回填自己的表,不再另存一份可能漂移的副本)。
#[cfg(windows)]
fn register_on_pump(
    hwnd: windows::Win32::Foundation::HWND,
    spec: HotkeySpec,
    id: u32,
) -> crate::Result<HotkeySpec> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, HOT_KEY_MODIFIERS};

    // 字段公开 → 手搓的 spec 也要在这里再过一道闸(不靠调用方自觉)。
    spec.validate()?;
    unsafe {
        RegisterHotKey(
            Some(hwnd),
            id as i32,
            HOT_KEY_MODIFIERS(spec.mods.flags()),
            spec.key.vk_of(),
        )
        .map_err(|e| Error::Win32 {
            api: "RegisterHotKey",
            code: crate::win32_code(&e.code()),
        })?;
    }
    LIVE.with(|l| l.borrow_mut().insert(id, spec));
    Ok(spec)
}

/// 注销(同样必须在属主线程)。
///
/// **不查表就下结论**:登记表里没记录不代表系统里没有那条(反过来也一样),所以照实打一次
/// `UnregisterHotKey`,把系统的答复当准:
/// - 成功 → `Ok(登记里的组合)`(我们只在注册成功时登记,所以"成功"必然对得上一条记录);
/// - 1419 = `ERROR_HOTKEY_NOT_REGISTERED` → 系统确认没这条:陈账一并清掉,返回 `Ok(None)`;
///   **"没有"不是"摘掉了"**,也不是失败(口径同 [`crate::tray::wake`] 的 `Ok(false)`);
/// - 其它错误 → `Err` **且保留登记**,退场那一次还会再试(不谎称已归还)。
#[cfg(windows)]
fn unregister_on_pump(
    hwnd: windows::Win32::Foundation::HWND,
    id: u32,
) -> crate::Result<Option<HotkeySpec>> {
    use windows::Win32::UI::Input::KeyboardAndMouse::UnregisterHotKey;

    let known = LIVE.with(|l| l.borrow().get(&id).copied());
    match unsafe { UnregisterHotKey(Some(hwnd), id as i32) } {
        Ok(()) => {
            LIVE.with(|l| l.borrow_mut().remove(&id));
            Ok(known)
        }
        Err(e) => {
            let code = crate::win32_code(&e.code());
            if crate::unwrap_hresult(code) == 1419 {
                LIVE.with(|l| l.borrow_mut().remove(&id));
                Ok(None)
            } else {
                Err(Error::Win32 {
                    api: "UnregisterHotKey",
                    code,
                })
            }
        }
    }
}

/// 退场归还:逐条 `UnregisterHotKey`(失败只如实打印,**不谎称已归还**)→ 拆窗 → 摘类 →
/// 收事件出口。顺序有意义:先断引用再毁句柄(同 `tray::teardown_tray_window`)。
#[cfg(windows)]
fn teardown(hwnd: windows::Win32::Foundation::HWND, class: &str) {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::HINSTANCE;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Input::KeyboardAndMouse::UnregisterHotKey;
    use windows::Win32::UI::WindowsAndMessaging::{DestroyWindow, UnregisterClassW};

    let leftovers: Vec<u32> = LIVE.with(|l| l.borrow().keys().copied().collect());
    for id in leftovers {
        let r = unsafe { UnregisterHotKey(Some(hwnd), id as i32) };
        if r.is_err() {
            eprintln!("bg-hotkey: UnregisterHotKey(id={id}) 失败,该组合可能还占着");
        }
        LIVE.with(|l| l.borrow_mut().remove(&id));
    }
    unsafe {
        let _ = DestroyWindow(hwnd);
    }
    if let Ok(hinst) = unsafe { GetModuleHandleW(None) } {
        let cls = crate::utf16(class);
        unsafe {
            let _ = UnregisterClassW(PCWSTR(cls.as_ptr()), Some(HINSTANCE(hinst.0)));
        }
    }
    HOTKEY_TX.with(|t| drop(t.borrow_mut().take()));
}

#[cfg(windows)]
unsafe extern "system" fn hotkey_wndproc(
    hwnd: windows::Win32::Foundation::HWND,
    msg: u32,
    wparam: windows::Win32::Foundation::WPARAM,
    lparam: windows::Win32::Foundation::LPARAM,
) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::UI::WindowsAndMessaging::{DefWindowProcW, WM_HOTKEY};

    if msg == WM_HOTKEY {
        // 文档:WM_HOTKEY 的 wParam 就是注册时给的 id。
        let id = wparam.0 as u32;
        let spec = LIVE.with(|l| l.borrow().get(&id).copied());
        // 已注销却还在队列里的迟到事件:登记没了就丢掉 —— 报一条"我们已经不认的按下",
        // 与谎报按下是同一类毛病。
        if let Some(spec) = spec {
            HOTKEY_TX.with(|t| {
                if let Some(tx) = t.borrow().as_ref() {
                    let _ = tx.send(HotkeyEvent {
                        id: HotkeyId(id),
                        spec,
                    });
                }
            });
        }
        return windows::Win32::Foundation::LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 参数闸门表:非法组合必须在**送 API 之前**被判掉(不让系统替我们猜意图)。
    #[test]
    fn validate_rejects_bare_keys_and_reserved_slots() {
        assert!(HotkeySpec::new(Mods::NONE.ctrl().alt(), Key::Char('c')).is_ok());
        // 裸键(含只有 NOREPEAT 的)一律拒
        let e = HotkeySpec::new(Mods::NONE, Key::Char('c')).expect_err("裸键不该能构造");
        assert_eq!(reason(&e), Reason::LocalRejection);
        assert!(e.to_string().contains("裸键"), "错误要能自证真因: {e}");
        assert!(HotkeySpec::new(Mods::NONE.no_repeat(), Key::Char('c')).is_err());
        // 非字母数字的 Char / 越界的 F / F12 / 越界的小键盘
        assert!(HotkeySpec::new(Mods::NONE.ctrl(), Key::Char('!')).is_err());
        assert!(HotkeySpec::new(Mods::NONE.ctrl(), Key::Char('中')).is_err());
        assert!(HotkeySpec::new(Mods::NONE.ctrl(), Key::F(0)).is_err());
        assert!(HotkeySpec::new(Mods::NONE.ctrl(), Key::F(25)).is_err());
        assert!(HotkeySpec::new(Mods::NONE.ctrl(), Key::F(12)).is_err());
        assert!(HotkeySpec::new(Mods::NONE.ctrl(), Key::F(13)).is_ok());
        assert!(HotkeySpec::new(Mods::NONE.ctrl(), Key::Numpad(10)).is_err());
        assert!(HotkeySpec::new(Mods::NONE.ctrl(), Key::Numpad(9)).is_ok());
        // 手搓的 spec 也过同一道闸(register/送 API 前各验一次,不靠调用方)
        assert!(HotkeySpec {
            mods: Mods::NONE,
            key: Key::Char('q'),
        }
        .validate()
        .is_err());
    }

    /// 映射表(非 Windows 也能钉的那半):字母数字段连续、大小写同值、F 段与 numpad 段连续。
    #[test]
    fn vk_segments_are_contiguous() {
        assert_eq!(Key::Char('a').vk_of(), 65);
        assert_eq!(Key::Char('A').vk_of(), 65);
        assert_eq!(Key::Char('z').vk_of(), 90);
        assert_eq!(Key::Char('0').vk_of(), 48);
        assert_eq!(Key::Char('9').vk_of(), 57);
        assert_eq!(Key::F(1).vk_of(), 112);
        assert_eq!(Key::F(24).vk_of(), 135);
        assert_eq!(Key::Numpad(0).vk_of(), 96);
        assert_eq!(Key::Numpad(9).vk_of(), 105);
        // 修饰键位互不重叠(重叠 = 组合被系统读成同一个)
        let bits = [
            Mods::NONE.alt().flags(),
            Mods::NONE.ctrl().flags(),
            Mods::NONE.shift().flags(),
            Mods::NONE.win().flags(),
            Mods::NONE.no_repeat().flags(),
        ];
        for (i, a) in bits.iter().enumerate() {
            for (j, b) in bits.iter().enumerate() {
                if i != j {
                    assert_eq!(a & b, 0, "第 {i} 与第 {j} 个修饰键位重叠");
                }
            }
        }
    }

    /// 冲突档:`NOREPEAT` 不参与判定;shift 参与;大小写同键;不同键不冲突。
    #[test]
    fn conflict_table() {
        let a = HotkeySpec::new(Mods::NONE.ctrl().alt(), Key::Char('c')).unwrap();
        let b = HotkeySpec::new(Mods::NONE.ctrl().alt().no_repeat(), Key::Char('C')).unwrap();
        let c = HotkeySpec::new(Mods::NONE.ctrl().alt().shift(), Key::Char('c')).unwrap();
        let d = HotkeySpec::new(Mods::NONE.ctrl(), Key::Char('c')).unwrap();
        let e = HotkeySpec::new(Mods::NONE.win().ctrl().alt(), Key::F(9)).unwrap();
        assert!(
            a.conflicts(b),
            "同一组合只差 NOREPEAT 必须算冲突(系统报 1409)"
        );
        assert!(b.conflicts(a), "判定必须对称");
        assert!(!a.conflicts(c), "多按一个 shift 是另一个组合");
        assert!(!a.conflicts(d), "少一个 ctrl 是另一个组合");
        assert!(!a.conflicts(e), "不同键不冲突");
        assert!(e.conflicts(HotkeySpec::new(Mods::NONE.win().ctrl().alt(), Key::F(9)).unwrap()));
        // WIN 位必须参与判定(漏了就会把 Win+C 与 C 判成同一个 —— 那是灾难级误判)
        assert!(!a.conflicts(HotkeySpec::new(Mods::NONE.win(), Key::Char('c')).unwrap()));
        assert!(HotkeySpec::new(Mods::NONE.win(), Key::Char('c'))
            .unwrap()
            .conflicts(HotkeySpec::new(Mods::NONE.win().no_repeat(), Key::Char('c')).unwrap()));
    }

    #[test]
    fn reason_table() {
        assert_eq!(classify(1409), Reason::Occupied);
        // 真机拿到的常常是 `HRESULT_FROM_WIN32(1409)`:折叠规则(见 lib.rs)错了这档就散
        assert_eq!(classify(0x8007_0581), Reason::Occupied);
        assert_eq!(classify(0x8007_0057), Reason::InvalidParameter);
        assert_eq!(classify(87), Reason::InvalidParameter);
        assert_eq!(classify(5), Reason::DeniedBySystem);
        assert_eq!(classify(1419), Reason::NotRegistered);
        assert_eq!(classify(0), Reason::LocalRejection);
        assert_eq!(classify(1410), Reason::Other(1410));
        assert_eq!(reason(&Error::NotWired { api: "x" }), Reason::Unsupported);
        assert_eq!(reason(&Error::Encoding("x".into())), Reason::LocalRejection);
        // 同为 `code: 0` 的两个真因**必须分档**:参数非法要改文案,泵不在场要重启/换通道,
        // 并成一档上层就只会看到一句"参数不对"。
        assert_eq!(
            reason(&Error::Win32 { api: GONE, code: 0 }),
            Reason::PumpGone,
            "命令没人收该落 PumpGone"
        );
        assert_eq!(
            reason(&Error::Win32 {
                api: GONE_REPLY,
                code: 0
            }),
            Reason::PumpGone,
            "收走没回执该落 PumpGone"
        );
        assert_eq!(
            reason(&Error::Win32 {
                api: "热键至少要一个修饰键(ctrl/alt/shift/win):裸键会抢走全机打字",
                code: 0
            }),
            Reason::LocalRejection
        );
        assert_eq!(
            reason(&Error::Win32 {
                api: "RegisterHotKey",
                code: 1409
            }),
            Reason::Occupied
        );
    }

    /// 标识分配:只用应用档;用尽报错且**不绕回**(绕回会把还活着的键顶掉)。
    #[test]
    fn id_alloc_stays_in_app_range_and_never_wraps() {
        let h = sample(AtomicU32::new(HotkeyId::APP_MAX));
        assert_eq!(h.alloc_id().unwrap().get(), HotkeyId::APP_MAX);
        let e = h.alloc_id().expect_err("用尽必须报错,不能绕回 0");
        assert_eq!(reason(&e), Reason::LocalRejection);
        // 再叫一次仍然是错(计数器留在上限之外,不会悄悄复用低位 id)
        assert!(h.alloc_id().is_err());
        assert!(h
            .alloc_id()
            .expect_err("稳定失败,不是抖一下")
            .to_string()
            .contains("用尽"));
    }

    /// 泵不在场时的诚实性:命令发不出去 / 没人回执,一律 `Err`,绝不 `Ok`。
    #[test]
    fn no_pump_means_err_not_ok() {
        let (tx, rx) = channel::<Cmd>();
        drop(rx); // 模拟泵线程已退
        let h = Hotkeys {
            inner: Arc::new(Inner {
                cmd_tx: Mutex::new(tx),
                hwnd: AtomicIsize::new(0),
            }),
            thread: None,
            next_id: AtomicU32::new(1),
        };
        let spec = HotkeySpec::new(Mods::NONE.ctrl().alt(), Key::Char('k')).unwrap();
        assert_eq!(
            reason(&h.register(spec).expect_err("没人收命令却给 Ok = 谎报")),
            Reason::PumpGone
        );
        assert_eq!(
            reason(
                &h.unregister(HotkeyId::from_raw(7))
                    .expect_err("同上,不许回 Ok(None) 冒充「没这条」")
            ),
            Reason::PumpGone
        );
        assert_eq!(
            reason(&h.bindings().expect_err("查不到不许冒充空表")),
            Reason::PumpGone
        );
    }

    /// 泵活着但**收走命令后没回执**(半路死)时:同样不能报 Ok,且必须是 [`Reason::PumpGone`]
    /// 而不是参数非法 —— 这一档意味着"组合可能已被我们占住",上层的处置与"文案不对"完全不同。
    #[test]
    fn dropped_reply_is_pump_gone_not_ok() {
        let (cmd_tx, cmd_rx) = channel::<Cmd>();
        let h = Hotkeys {
            inner: Arc::new(Inner {
                cmd_tx: Mutex::new(cmd_tx),
                hwnd: AtomicIsize::new(0),
            }),
            thread: None,
            next_id: AtomicU32::new(1),
        };
        std::thread::spawn(move || {
            if let Ok(Cmd::Register { reply, .. }) = cmd_rx.recv() {
                drop(reply); // 收了命令却没回执 = 线程半路死掉
            }
        });
        let spec = HotkeySpec::new(Mods::NONE.ctrl().alt(), Key::Char('j')).unwrap();
        let e = h.register(spec).expect_err("没回执就不是成功");
        assert_eq!(reason(&e), Reason::PumpGone);
        assert!(
            e.to_string().contains("没有回执"),
            "错误要写明是「半路死」,不是「还没起」: {e}"
        );
    }

    fn sample(next_id: AtomicU32) -> Hotkeys {
        let (tx, rx) = channel::<Cmd>();
        drop(rx); // 这一条只打 alloc_id,不需要有人收命令
        Hotkeys {
            inner: Arc::new(Inner {
                cmd_tx: Mutex::new(tx),
                hwnd: AtomicIsize::new(0),
            }),
            thread: None,
            next_id,
        }
    }
}

/// 与 windows crate 提供的 SDK 常量逐一对表:`Mods::flags` / `Key::vk_of` 里写的是字面量,
/// 这一条保证它们不会与 `MOD_*` / `VK_*` 漂移(漂了就是真机上"按了没反应"这种最难查的 bug)。
#[cfg(all(windows, test))]
mod sdk_table {
    use super::*;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, VK_0, VK_9, VK_A, VK_BACK,
        VK_CAPITAL, VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE, VK_F1, VK_F24, VK_HOME, VK_INSERT,
        VK_LAUNCH_MAIL, VK_LEFT, VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK,
        VK_MEDIA_STOP, VK_NEXT, VK_NUMLOCK, VK_NUMPAD0, VK_OEM_1, VK_OEM_2, VK_OEM_3, VK_OEM_4,
        VK_OEM_5, VK_OEM_6, VK_OEM_7, VK_OEM_COMMA, VK_OEM_MINUS, VK_OEM_PERIOD, VK_OEM_PLUS,
        VK_PRIOR, VK_RETURN, VK_RIGHT, VK_SCROLL, VK_SLEEP, VK_SNAPSHOT, VK_SPACE, VK_TAB, VK_UP,
        VK_VOLUME_DOWN, VK_VOLUME_MUTE, VK_VOLUME_UP, VK_Z,
    };

    const fn vk(v: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY) -> u32 {
        v.0 as u32
    }

    #[test]
    fn sdk_table_agrees_with_windows_crate() {
        assert_eq!(Mods::NONE.flags(), 0);
        assert_eq!(Mods::NONE.alt().flags(), MOD_ALT.0);
        assert_eq!(Mods::NONE.ctrl().flags(), MOD_CONTROL.0);
        assert_eq!(Mods::NONE.shift().flags(), MOD_SHIFT.0);
        assert_eq!(Mods::NONE.win().flags(), MOD_WIN.0);
        assert_eq!(Mods::NONE.no_repeat().flags(), MOD_NOREPEAT.0);
        assert_eq!(
            Mods::NONE.ctrl().alt().shift().win().no_repeat().flags(),
            MOD_ALT.0 | MOD_CONTROL.0 | MOD_SHIFT.0 | MOD_WIN.0 | MOD_NOREPEAT.0
        );

        let cases: Vec<(Key, u32)> = vec![
            (Key::Char('a'), vk(VK_A)),
            (Key::Char('A'), vk(VK_A)),
            (Key::Char('z'), vk(VK_Z)),
            (Key::Char('0'), vk(VK_0)),
            (Key::Char('9'), vk(VK_9)),
            (Key::F(1), vk(VK_F1)),
            (Key::F(24), vk(VK_F24)),
            (Key::Enter, vk(VK_RETURN)),
            (Key::Tab, vk(VK_TAB)),
            (Key::Space, vk(VK_SPACE)),
            (Key::Escape, vk(VK_ESCAPE)),
            (Key::Backspace, vk(VK_BACK)),
            (Key::Delete, vk(VK_DELETE)),
            (Key::Insert, vk(VK_INSERT)),
            (Key::Home, vk(VK_HOME)),
            (Key::End, vk(VK_END)),
            (Key::PageUp, vk(VK_PRIOR)),
            (Key::PageDown, vk(VK_NEXT)),
            (Key::Left, vk(VK_LEFT)),
            (Key::Right, vk(VK_RIGHT)),
            (Key::Up, vk(VK_UP)),
            (Key::Down, vk(VK_DOWN)),
            (Key::Minus, vk(VK_OEM_MINUS)),
            (Key::Equal, vk(VK_OEM_PLUS)),
            (Key::OpenBracket, vk(VK_OEM_4)),
            (Key::CloseBracket, vk(VK_OEM_6)),
            (Key::Backslash, vk(VK_OEM_5)),
            (Key::Slash, vk(VK_OEM_2)),
            (Key::Semicolon, vk(VK_OEM_1)),
            (Key::Quote, vk(VK_OEM_7)),
            (Key::Comma, vk(VK_OEM_COMMA)),
            (Key::Period, vk(VK_OEM_PERIOD)),
            (Key::Backquote, vk(VK_OEM_3)),
            (Key::Numpad(0), vk(VK_NUMPAD0)),
            (Key::Numpad(7), vk(VK_NUMPAD0) + 7),
            (Key::PrintScreen, vk(VK_SNAPSHOT)),
            (Key::CapsLock, vk(VK_CAPITAL)),
            (Key::NumLock, vk(VK_NUMLOCK)),
            (Key::ScrollLock, vk(VK_SCROLL)),
            (Key::Sleep, vk(VK_SLEEP)),
            (Key::VolumeMute, vk(VK_VOLUME_MUTE)),
            (Key::VolumeDown, vk(VK_VOLUME_DOWN)),
            (Key::VolumeUp, vk(VK_VOLUME_UP)),
            (Key::MediaPlayPause, vk(VK_MEDIA_PLAY_PAUSE)),
            (Key::MediaNextTrack, vk(VK_MEDIA_NEXT_TRACK)),
            (Key::MediaPrevTrack, vk(VK_MEDIA_PREV_TRACK)),
            (Key::MediaStop, vk(VK_MEDIA_STOP)),
            (Key::LaunchMail, vk(VK_LAUNCH_MAIL)),
        ];
        // 档位齐不齐也钉住:漏一档就等于该键在别处永远按不出来
        assert!(cases.len() >= 48, "对照表缩水了({} 条)", cases.len());
        for (key, want) in cases {
            assert_eq!(key.vk_of(), want, "{key:?} 的 VK 映射与 SDK 不符");
        }
    }
}
