//! 显示器面(`EnumDisplayDevicesW` + `EnumDisplaySettingsW`,主会话任务书十件之 ⑧`monitors`)
//! ——**只读枚举,一次 `ChangeDisplaySettings` 都不做**(本模块不存在改分辨率的路径)。
//!
//! # 形制
//! 手写 `extern "system"` + `#[link(name = "user32")]`(hanxi `collect_windows.go:21-24` 也是
//! 从 `user32.dll` 取这两个符号),`Cargo.toml` 零改动、`windows` crate 零新增 feature(D18)。
//! 记录按**原始字节**交 [`decode_display_device`] / [`decode_devmode`],偏移全部是 `wingdi.h`
//! 的常量,判据在 `tests/display.rs` 吃手搓字节,零系统调用。
//!
//! # 两处实测分歧(都是当场字节对出来的,不是照抄旧仓)
//! 1. **`PRIMARY` 位是 `0x4`,不是 hanxi 用的 `0x2`**:hanxi `collect_windows.go:34-35` 写
//!    `EDDS_PRIMARY = 0x00000002 // DISPLAY_DEVICE_PRIMARY_DEVICE`,而 `wingdi.h` 里
//!    `DISPLAY_DEVICE_MULTI_DRIVER = 0x2`、`DISPLAY_DEVICE_PRIMARY_DEVICE = 0x4`
//!    (windows-rs 0.62.2 `Graphics/Gdi/mod.rs:3073-3074` 同值)。本机 2026-12-07 实测
//!    活动设备 `\\.\DISPLAY1` 的 `StateFlags = 0x5`(`ACTIVE|PRIMARY_DEVICE`)⇒ hanxi 那一判
//!    在这台机器上恒 `primary=false`。本口按 `0x4` 判,并把 `state_flags` 原码一起交出去。
//! 2. **`DEVMODEW` 的显示字段偏移**:hanxi `collect_windows.go:235-249` 把 `BitsPerPel`
//!    放在 @80、`PelsWidth/Height` @84/@88、`DisplayFrequency` @96(它漏了 `dmSpecVersion`
//!    与 `dmDriverExtra` 是 WORD、也漏了 `dmFormName[32]` 之前那一串 WORD),真机字节实测
//!    这些位置落在 `dmInput/dmPosition` 区,读出来恒 0——它那一屏的分辨率/刷新率/色深
//!    就是这么静默变空的(档案 #17 族)。本机实测的正确偏移:
//!    `dmSize@68 dmDriverExtra@70 dmFields@72 dmLogPixels@166 dmBitsPerPel@168
//!    dmPelsWidth@172 dmPelsHeight@176 dmDisplayFlags@180 dmDisplayFrequency@184`
//!    (实测回值 32 位 / 1920×1080 / 59Hz,与 `GetSystemMetrics` 的 1536×864 是**两回事**:
//!    后者是 DPI 虚拟化后的逻辑值)。
//! 3. **缓冲按 `DEVMODE_BYTES + DEVMODE_SLACK` 给**:`EnumDisplaySettingsW` **不知道**调用方
//!    给了多大缓冲,驱动可按 `dmSize + dmDriverExtra` 写;hanxi 与本机旧实现都只给 220 字节。
//!    本机实测 `dmSize = 188`、`dmDriverExtra = 0`(220 之外全零),多给的余量是白赚的保险。

/// `DISPLAY_DEVICEW` 的总长(`cb@0 + DeviceName[32]@4 + DeviceString[128]@68 + StateFlags@324
/// + DeviceID[128]@328 + DeviceKey[128]@584` = 840)。hanxi `collect_windows.go:228-234` 同形。
pub const DISPLAY_DEVICE_BYTES: usize = 840;
/// `DEVMODEW` 的官方长度(x64 = 220;驱动可再写 `dmDriverExtra` 字节,所以取数缓冲给 [`DEVMODE_BYTES`]
/// + [`DEVMODE_SLACK`])。hanxi `collect_windows.go:237-249` 同尺寸注释。
pub const DEVMODE_BYTES: usize = 220;
/// 驱动私有扩展的预留余量(见模块头第 3 条)。
pub const DEVMODE_SLACK: usize = 1024;
/// 枚举上限的**保险丝**:到顶说明这台机器的设备数超出常识(hanxi 写死 16 且**静默截断**,
/// 多挂的屏会无声消失;本口触顶报 [`DisplayError::Malformed`],不装"就这么几台")。
pub const MAX_DISPLAY_DEVICES: usize = 64;
/// `ENUM_CURRENT_SETTINGS`(0xFFFFFFFF):要当前模式,不要枚举全部模式档案。
pub const ENUM_CURRENT_SETTINGS: u32 = 0xFFFF_FFFF;
/// `DISPLAY_DEVICE_ATTACHED_TO_DESKTOP` / `DISPLAY_DEVICE_ACTIVE`(同一个位,1)。
pub const DISPLAY_DEVICE_ACTIVE: u32 = 0x0000_0001;
/// `DISPLAY_DEVICE_MULTI_DRIVER`(2)——hanxi 把它当成主屏位用了(见模块头分歧 1)。
pub const DISPLAY_DEVICE_MULTI_DRIVER: u32 = 0x0000_0002;
/// `DISPLAY_DEVICE_PRIMARY_DEVICE`(4):真主屏位。
pub const DISPLAY_DEVICE_PRIMARY_DEVICE: u32 = 0x0000_0004;
/// `DISPLAY_DEVICE_MIRRORING_DRIVER`(8):镜像驱动,不是接在桌上的屏。
pub const DISPLAY_DEVICE_MIRRORING_DRIVER: u32 = 0x0000_0008;
/// `DISPLAY_DEVICE_MODESPRUNED`(0x08000000):驱动裁掉了部分模式。
/// 本机实测 `\\.\DISPLAY2`/`\\.\DISPLAY3` 就是这一档(`flags=0x08000000`,未接桌面)——
/// 不列进话术就会被读成"这台多了两台坏屏"。
pub const DISPLAY_DEVICE_MODESPRUNED: u32 = 0x0800_0000;
/// `DISPLAY_DEVICE_REMOTE`(0x04000000):远程会话里的虚拟设备(RDP 断开后的那一类)。
pub const DISPLAY_DEVICE_REMOTE: u32 = 0x0400_0000;

/// 失败档:`Err` 只留给"采集件坏了/这台不是 Windows";
/// "有设备但没当前模式"是 [`Mode::Unreadable`] / [`Mode::Virtual`] 这样的**事实**,不是错误。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DisplayError {
    /// 系统调用失败,带原始 win32 码。
    ///
    /// 注意:`EnumDisplayDevicesW` 返回 FALSE 且 `GetLastError() == 0` 是**枚举到头**的正常形状
    /// (本机实测索引 10 处 `ret=0 err=6`,索引越界时 err 可能是 0),那一档在取数层短路,
    /// 不走这里报错。
    #[error("win32 {api} 失败: code={code}")]
    Api { api: &'static str, code: u32 },
    /// 回包不是它声称的形状(长度不足、字段落在缓冲外、枚举触顶)。
    #[error("回包畸形:{0}")]
    Malformed(String),
    /// 非 Windows 没有 GDI 显示器面。
    #[error("bg_win32::display 仅 Windows 有数据源")]
    Unsupported,
}

/// 本模块返回型。
pub type Result<T, E = DisplayError> = std::result::Result<T, E>;

fn u32_at(bytes: &[u8], off: usize) -> Option<u32> {
    let raw: [u8; 4] = bytes.get(off..off + 4)?.try_into().ok()?;
    Some(u32::from_le_bytes(raw))
}

fn u16_at(bytes: &[u8], off: usize) -> Option<u16> {
    let raw: [u8; 2] = bytes.get(off..off + 2)?.try_into().ok()?;
    Some(u16::from_le_bytes(raw))
}

/// UTF-16 定长区 → 串(截到第一个 NUL,越界即截尾)。纯函数:判据吃固定字节样本。
/// 区上限用 `max`(如 `DeviceName` 的 32 个 WCHAR),不靠 NUL 一定在场。
pub fn utf16_field(bytes: &[u8], from: usize, to: usize) -> String {
    let hi = to.min(bytes.len());
    let mut units = Vec::new();
    let mut i = from;
    while i + 1 < hi {
        let unit = u16_at(bytes, i).unwrap_or(0);
        if unit == 0 {
            break;
        }
        units.push(unit);
        i += 2;
    }
    String::from_utf16_lossy(&units)
}

/// 当前是否接在桌面上(`ACTIVE` 位)。hanxi `collect_windows.go:271` 同一判据(位也是 0x1)。
pub const fn is_active(state_flags: u32) -> bool {
    state_flags & DISPLAY_DEVICE_ACTIVE != 0
}

/// 是否主屏(`PRIMARY_DEVICE = 0x4`,不是 hanxi 用的 0x2)。
pub const fn is_primary(state_flags: u32) -> bool {
    state_flags & DISPLAY_DEVICE_PRIMARY_DEVICE != 0
}

/// 状态位话术(只列档案面看得懂的那几档;位在场就说,不在场不猜)。
pub fn state_flag_words(state_flags: u32) -> Vec<&'static str> {
    let mut out = Vec::new();
    if is_active(state_flags) {
        out.push("已接桌面");
    }
    if is_primary(state_flags) {
        out.push("主屏");
    }
    if state_flags & DISPLAY_DEVICE_MULTI_DRIVER != 0 {
        out.push("多驱动");
    }
    if state_flags & DISPLAY_DEVICE_MIRRORING_DRIVER != 0 {
        out.push("镜像驱动");
    }
    if state_flags & DISPLAY_DEVICE_MODESPRUNED != 0 {
        out.push("模式受限");
    }
    if state_flags & DISPLAY_DEVICE_REMOTE != 0 {
        out.push("远程会话");
    }
    out
}

/// 一台显示适配器(第一层 `EnumDisplayDevicesW` 的记录,已解码)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    /// `DeviceName`,本机实测形如 `\\.\DISPLAY1` —— hanxi 屏上「设备名」那一格用的就是它
    /// (`collect_windows.go:269`)。
    pub device_name: String,
    /// `DeviceString`:适配器名(本机实测 `NVIDIA Quadro P400` / `Todesk Virtual Display Adapter`)。
    pub device_string: String,
    /// `StateFlags` 原码(本机实测活动那台是 `0x5`)。
    pub state_flags: u32,
    /// `DeviceID`(PCI Hardware IDs 形制,本机 `PCI\VEN_10DE&DEV_1CB3&…`;虚拟设备是 `Root\tdIdd`)。
    pub device_id: String,
    /// `DeviceKey`(注册表 `\Registry\Machine\...\Control\Video\{GUID}\0000`)——
    /// 与显卡实例键对上号靠它,不改任何键。
    pub device_key: String,
}

impl Device {
    pub const fn active(&self) -> bool {
        is_active(self.state_flags)
    }
    pub const fn primary(&self) -> bool {
        is_primary(self.state_flags)
    }
}

/// 一条设备记录的字节解码(`cb@0 DeviceName@4..68 DeviceString@68..324 StateFlags@324
/// DeviceID@328..584 DeviceKey@584..840`)。
pub fn decode_display_device(bytes: &[u8]) -> Result<Device> {
    if bytes.len() < DISPLAY_DEVICE_BYTES {
        return Err(DisplayError::Malformed(format!(
            "DISPLAY_DEVICEW 缓冲 {} 字节,不足结构的 {DISPLAY_DEVICE_BYTES} 字节",
            bytes.len()
        )));
    }
    Ok(Device {
        device_name: utf16_field(bytes, 4, 68),
        device_string: utf16_field(bytes, 68, 324),
        state_flags: u32_at(bytes, 324).unwrap_or_default(),
        device_id: utf16_field(bytes, 328, 584),
        device_key: utf16_field(bytes, 584, DISPLAY_DEVICE_BYTES),
    })
}

/// `ENUM_CURRENT_SETTINGS` 读到的当前显示模式(`DEVMODEW` 的显示档字段)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CurrentMode {
    /// `dmSize`:驱动自报的结构长度(本机实测 **188**,不是 220 —— 别拿它当"版本对不对"的闸)。
    pub dm_size: u16,
    /// `dmDriverExtra`:驱动私有扩展字节数(本机实测 0;取数缓冲已留 [`DEVMODE_SLACK`])。
    pub dm_driver_extra: u16,
    /// `dmFields`:驱动声称填了哪些位(原码,不解读)。
    pub fields: u32,
    /// `dmLogPixels`(本机实测 120)。
    pub log_pixels: u16,
    /// `dmBitsPerPel`(本机实测 32)。
    pub color_bits: u32,
    /// `dmPelsWidth`:**物理**像素宽(本机实测 1920)。
    pub width: u32,
    /// `dmPelsHeight`:物理像素高(本机实测 1080)。
    pub height: u32,
    /// `dmDisplayFlags` / `dmNup` 共用位,原码交出。
    pub display_flags: u32,
    /// `dmDisplayFrequency`:当前刷新率(本机实测 59,即 59.94 取整——**当前模式快照**,
    /// 不是面板能力,口径同 hanxi `report.go:66-68` 原注)。
    pub refresh_hz: u32,
}

/// `DEVMODEW` 原始字节 → [`CurrentMode`]。至少要读到 `dmDisplayFrequency`(@184..188)才算成,
/// 短到这里以外的缓冲一律 `Malformed`(把半个模式交上屏 = 少一栏还说"读到了")。
pub fn decode_devmode(bytes: &[u8]) -> Result<CurrentMode> {
    const NEED: usize = 188;
    if bytes.len() < NEED {
        return Err(DisplayError::Malformed(format!(
            "DEVMODEW 缓冲 {} 字节,读不到 dmDisplayFrequency(需要 {NEED})",
            bytes.len()
        )));
    }
    Ok(CurrentMode {
        dm_size: u16_at(bytes, 68).unwrap_or_default(),
        dm_driver_extra: u16_at(bytes, 70).unwrap_or_default(),
        fields: u32_at(bytes, 72).unwrap_or_default(),
        log_pixels: u16_at(bytes, 166).unwrap_or_default(),
        color_bits: u32_at(bytes, 168).unwrap_or_default(),
        width: u32_at(bytes, 172).unwrap_or_default(),
        height: u32_at(bytes, 176).unwrap_or_default(),
        display_flags: u32_at(bytes, 180).unwrap_or_default(),
        refresh_hz: u32_at(bytes, 184).unwrap_or_default(),
    })
}

/// 一台屏的分辨率从哪一档来。**两档不是一个量**,不许混着写进同一格。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// `EnumDisplaySettingsW(ENUM_CURRENT_SETTINGS)`:物理像素、当前刷新率、当前色深。
    Current(CurrentMode),
    /// 当前模式读不到,退 `GetSystemMetrics(SM_CXSCREEN/SM_CYSCREEN)`:这是**按进程 DPI 感知档
    /// 虚拟化后的逻辑分辨率**(本机非感知进程实测 1536×864,而真模式是 1920×1080)。
    /// 只在主屏上退这一档(hanxi `collect_windows.go:283-288` 同判:非主屏没有"整屏"可言)。
    Virtual { width: u32, height: u32 },
    /// 两档都没读到:非活动设备(本机实测 `ret=0`、`GetLastError()=187` = `ERROR_INVALID_HANDLE`)或系统不配合。
    /// 这是"这台有这个设备但没当前模式",不是采集失败。
    Unreadable { code: u32 },
}

impl Mode {
    /// 当前屏幕尺寸(取不到就 `None`,不拿 0×0 冒充)。
    pub const fn size(&self) -> Option<(u32, u32)> {
        match self {
            Mode::Current(m) => Some((m.width, m.height)),
            Mode::Virtual { width, height } => Some((*width, *height)),
            Mode::Unreadable { .. } => None,
        }
    }

    /// 这一档是不是"逻辑像素"(话术要区分"物理/逻辑",否则 1536×864 会被读成显示器坏)。
    pub const fn is_virtual(&self) -> bool {
        matches!(self, Mode::Virtual { .. })
    }
}

/// 一台屏 = 设备记录 + 当前模式(或它的缺因)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Monitor {
    pub device: Device,
    pub mode: Mode,
}

impl Monitor {
    pub const fn primary(&self) -> bool {
        self.device.primary()
    }
    pub const fn active(&self) -> bool {
        self.device.active()
    }
}

#[cfg(windows)]
#[link(name = "user32")]
unsafe extern "system" {
    fn EnumDisplayDevicesW(device: *const u16, device_num: u32, buffer: *mut u8, flags: u32)
        -> i32;
    fn EnumDisplaySettingsW(device_name: *const u16, mode_num: u32, devmode: *mut u8) -> i32;
    fn GetSystemMetrics(index: i32) -> i32;
    fn GetLastError() -> u32;
}

/// `SM_CXSCREEN`(0)/`SM_CYSCREEN`(1):`GetSystemMetrics` 的两个索引,与 hanxi
/// `collect_windows.go:36-37` 同值同义(它是虚拟化后的逻辑值,见 [`Mode::Virtual`])。
#[cfg(windows)]
const SM_CXSCREEN: i32 = 0;
#[cfg(windows)]
const SM_CYSCREEN: i32 = 1;

/// 枚举显示器。`only_active = true` 只交接在桌面上的设备(hanxi `collect_windows.go:271` 的
/// `EDDS_ACTIVE` 过滤即此档);`false` 把所有适配器都交出来(本机实测 10 台,其中 9 台非活动,
/// 含 `Todesk Virtual Display Adapter` 那一族虚拟卡 —— 本家只列"这台有什么",不筛不猜)。
///
/// 零条**不是错误**:段级"零条目算失败"的判定归方言层
/// (`bg_modules::sysinfo::collect::Section::empty_is_failure`,原文「未发现活动显示器」),
/// 这里不替它下结论。
#[cfg(windows)]
pub fn enumerate(only_active: bool) -> Result<Vec<Monitor>> {
    let mut out = Vec::new();
    for index in 0..MAX_DISPLAY_DEVICES {
        let mut raw = vec![0u8; DISPLAY_DEVICE_BYTES];
        raw[0..4].copy_from_slice(&(DISPLAY_DEVICE_BYTES as u32).to_le_bytes());
        // FALSE = 没有这一号设备(枚举到头)。`GetLastError()` 在这一路径上可能是 0,不看它。
        if unsafe { EnumDisplayDevicesW(std::ptr::null(), index as u32, raw.as_mut_ptr(), 0) } == 0
        {
            break;
        }
        let device = decode_display_device(&raw)?;
        if only_active && !device.active() {
            continue;
        }
        out.push(Monitor {
            mode: mode_of(&device)?,
            device,
        });
    }
    if out.len() == MAX_DISPLAY_DEVICES {
        return Err(DisplayError::Malformed(format!(
            "显示设备数触到保险丝 {MAX_DISPLAY_DEVICES},后面的设备没被枚举(不静默截断)"
        )));
    }
    Ok(out)
}

/// 一台设备的当前模式:先问 `ENUM_CURRENT_SETTINGS`,拿不到且是主屏才退 `GetSystemMetrics`。
#[cfg(windows)]
fn mode_of(device: &Device) -> Result<Mode> {
    let name = crate::utf16(&device.device_name);
    let mut raw = vec![0u8; DEVMODE_BYTES + DEVMODE_SLACK];
    // dmSize 交给驱动去填;这里预置官方长度,免得有的驱动拿 0 当"缓冲不够"。
    raw[68..70].copy_from_slice(&(DEVMODE_BYTES as u16).to_le_bytes());
    if unsafe { EnumDisplaySettingsW(name.as_ptr(), ENUM_CURRENT_SETTINGS, raw.as_mut_ptr()) } != 0
    {
        return Ok(Mode::Current(decode_devmode(&raw)?));
    }
    let code = unsafe { GetLastError() };
    if device.primary() {
        let width = unsafe { GetSystemMetrics(SM_CXSCREEN) };
        let height = unsafe { GetSystemMetrics(SM_CYSCREEN) };
        if width > 0 && height > 0 {
            return Ok(Mode::Virtual {
                width: width as u32,
                height: height as u32,
            });
        }
    }
    Ok(Mode::Unreadable { code })
}

/// 任务书那一件的名字:`monitors()` = 只要接在桌面上的那些(与 hanxi `collectDisplays` 同档)。
/// 零条在方言层是失败(「未发现活动显示器」),在这一层是事实:`Ok(vec![])`。
#[cfg(windows)]
pub fn monitors() -> Result<Vec<Monitor>> {
    enumerate(true)
}

#[cfg(not(windows))]
pub fn monitors() -> Result<Vec<Monitor>> {
    Err(DisplayError::Unsupported)
}

#[cfg(not(windows))]
pub fn enumerate(_only_active: bool) -> Result<Vec<Monitor>> {
    Err(DisplayError::Unsupported)
}
