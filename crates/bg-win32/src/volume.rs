//! 卷剩余空间探针(`GetDiskFreeSpaceExW`)—— 下载/解包**动手之前**问一句「这个盘放得下吗」,
//! 而不是等 `WriteFile` 写到一半报磁盘满(记账 B8 / 决策 D33:断点续传与预检是同一族缺口)。
//!
//! 为什么在本层:`bg-win32` 是层方向闸门的底(`gate(layers)` 里 `("bg-win32", &[])`),
//! `bg-artifact` 与 `bg-app` 都在允许边表内直指本 crate,所以**这一个探针只写一次**,
//! 上层不要再包一层"读盘量"的私有 syscall 通道。本模块**只读**,不建目录、不清理、不改动任何文件。
//!
//! 口径(与本 crate 其它模块一致):
//! - 签名与错误类型不随平台变形:非 Windows 走 [`crate::error::Error::NotWired`];
//! - 失败一律 `Err`,**绝不折成 `Ok(0)`** —— 0 字节既可能是"盘真满了"也是合法读数,
//!   把"读不到"混进 0 就是谎报(档案 #17/#18 同一族:摘要收下不校验 = 假成功);
//! - 上层要 human-readable 的原因用 [`reason`] 折档,不需要自己认 winerror.h 的号。

use std::path::Path;

/// 一次探测的字节数(三档一起给,上层不必二次调用,也不会拿错档)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Space {
    /// **当前调用方可用**的字节(受磁盘配额影响)。预检必须看这一档,
    /// 看 [`Space::total_free_bytes`] 会把"别人配额占着的空间"算成自己的余量。
    pub free_bytes: u64,
    /// 卷总容量(字节)。
    pub total_bytes: u64,
    /// 卷上全部空闲字节(不受配额影响)。仅用于展示,不参与够不够的判定。
    pub total_free_bytes: u64,
}

impl Space {
    /// 装得下 `need`,并且扣掉之后仍留 `reserve` 余量?纯算术,不碰系统。
    ///
    /// 用 saturating 而不是 `+`:`need + reserve` 在 u64 上会溢出(上层把"未知大小"
    /// 传 `u64::MAX` 是合法的),溢出绕回小数 = **把装不下说成装得下**,这是红线。
    /// 两步顺序有讲究:**先扣余量**(得到可用额度),再比 `need`。
    pub const fn fits(&self, need: u64, reserve: u64) -> bool {
        self.free_bytes.saturating_sub(reserve) >= need
    }

    /// 还差多少字节(够则 0)。与 [`fits`](Self::fits) **同源**:都从"可用额度 =
    /// `free - reserve`(saturating)"出发,所以 `fits() == true` 与 `short_by() == 0`
    /// 恒等 —— 不会出现"判它不够,却说只差 0 字节"这种自相矛盾(实测错过一次:
    /// 先算 `need + reserve` 饱和成 `u64::MAX`,再减 `free` 就把差额抹平了)。
    pub const fn short_by(&self, need: u64, reserve: u64) -> u64 {
        need.saturating_sub(self.free_bytes.saturating_sub(reserve))
    }
}

/// 预检结论。**"读不到余量"不是一种结论,是 `Err`** —— 折叠成 `Short` 会让上层
/// 报"磁盘不够",而真因可能是路径不存在/网络盘断开(那是完全不同的处置)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Room {
    /// 够(带上读到的余量,供回执显示)。
    Fits { space: Space },
    /// 不够:`missing_bytes` = 还需腾出多少。
    Short {
        space: Space,
        need_bytes: u64,
        missing_bytes: u64,
    },
}

/// 探测目录所在卷的余量。
///
/// **参数必须是已存在的目录**(或卷根):`GetDiskFreeSpaceExW` 对不存在的路径直接失败,
/// 我们如实上抛。目标文件还没落盘时请传它的父目录,或直接用 [`for_target`]。
#[cfg(windows)]
pub fn space(path: &Path) -> crate::Result<Space> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

    // 空路径先本地拒:API 会把 "" 当**当前工作目录**去问,返回的是另一个卷的数 ——
    // 那种"成功"比报错危险得多(预检过了,下载盘还是满的)。
    if path.as_os_str().is_empty() {
        return Err(crate::Error::Win32 {
            api: "volume::space(空路径:不能按当前目录猜卷)",
            code: 0,
        });
    }
    // 路径原生就是 UTF-16:encode_wide 直通,不走 &str 有损转换(口径同 shell::open_path)。
    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    let mut free = 0u64;
    let mut total = 0u64;
    let mut total_free = 0u64;
    unsafe {
        GetDiskFreeSpaceExW(
            PCWSTR(wide.as_ptr()),
            Some(&mut free),
            Some(&mut total),
            Some(&mut total_free),
        )
        .map_err(|e| crate::Error::Win32 {
            api: "GetDiskFreeSpaceExW",
            code: crate::win32_code(&e.code()),
        })?;
    }
    Ok(Space {
        free_bytes: free,
        total_bytes: total,
        total_free_bytes: total_free,
    })
}

#[cfg(not(windows))]
pub fn space(_path: &Path) -> crate::Result<Space> {
    Err(crate::Error::NotWired {
        api: "GetDiskFreeSpaceExW",
    })
}

/// 只要可用字节数(下载预检最常用的那一档)。失败口径同 [`space`]。
pub fn free_bytes(path: &Path) -> crate::Result<u64> {
    space(path).map(|s| s.free_bytes)
}

/// 「把 `target` 这个文件放进去,够吗」—— 一次性"够不够"的话术口(体积页、导入前提示)。
///
/// **下载/解包前的预检不走这一条**:那边要的是字节数本身(自己按"包 + 展开"算够不够),
/// 把判定同时写在本层与 `bg_artifact::fetch::DiskBudget` 两处必然漂(2026-12-05 与 ArtifactCancel
/// 对齐的分工:BG 侧 `fetch::probe_dir` 归一路径后直取 [`free_bytes`],本函数只服务话术)。
///
/// 与 [`space`] 的差别只在路径归一:`target` 通常**还不存在**(下载的目标文件路径),
/// 而 `GetDiskFreeSpaceExW` 要的是已存在的目录,所以这里取它的父目录去问。
/// 没有父目录(裸文件名)→ `Err`,不去猜当前目录(同 [`space`] 的空路径红线)。
///
/// 与 BG 侧 `bg_artifact::fetch::probe_dir` 的**一处口径差**(2026-12-05 对齐,别再猜):
/// 那边要求"父目录也得存在",深路径(`D:\newdir\a.zip`,目录还没建)折成 `None` = 不查;
/// 本函数**不替调用方预检存在性**,直接让 API 说话 → `Err(Reason::PathNotFound)`,
/// 失败可见但含义更粗(没建目录 vs 路径坏了 混在一档)。
///
/// `reserve_bytes` 是调用方的安全余量(留多少给临时/解压/系统),不是本模块的隐式常量 ——
/// 写死一个数会把"谁的盘谁做主"这件事从上层偷到最底层。
pub fn for_target(target: &Path, need_bytes: u64, reserve_bytes: u64) -> crate::Result<Room> {
    let dir = dir_of(target)?;
    let s = space(dir)?;
    Ok(room(s, need_bytes, reserve_bytes))
}

/// 从目标路径推出**该问哪个目录**:已存在的目录问它自己(卷挂载点/junction 的余量在
/// 它自己的卷上,退到父目录会问错盘),否则退一层问父目录。
/// 拆出来的目的:判据能钉住"裸文件名不猜当前目录"与"根路径不报没父目录"两档。
///
/// `parent()` 的实测语义(`std::path`,Windows 路径):`"D:\\"` → `None`、
/// `"D:"` → `None`、`"\\\\nas\\share"` → `None`、`"a.bin"` → `Some("")`。
/// 所以 `None` 与 `Some("")` 是**两回事**:前者已经是根,后者才是真没目录。
fn dir_of(target: &Path) -> crate::Result<&Path> {
    if target.as_os_str().is_empty() {
        return Err(crate::Error::Win32 {
            api: "volume::for_target(空路径:不能按当前目录猜卷)",
            code: 0,
        });
    }
    if target.is_dir() {
        return Ok(target);
    }
    match target.parent() {
        None => Ok(target),
        Some(p) if !p.as_os_str().is_empty() => Ok(p),
        Some(_) => Err(crate::Error::Win32 {
            api: "volume::for_target(目标路径没有父目录:不按当前目录猜卷)",
            code: 0,
        }),
    }
}

/// 够不够的判定(纯函数,零系统调用)—— 拆出来是为了判据能对着任意读数打表,
/// 不必先把盘写到只剩 12 字节。
pub const fn room(space: Space, need_bytes: u64, reserve_bytes: u64) -> Room {
    if space.fits(need_bytes, reserve_bytes) {
        Room::Fits { space }
    } else {
        Room::Short {
            space,
            need_bytes,
            missing_bytes: space.short_by(need_bytes, reserve_bytes),
        }
    }
}

/// 失败分类:上层显示/决策用的档位。**不需要**在本 crate 之外再 link 任何 Win32 符号。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// 路径不存在(含卷不存在)。
    PathNotFound,
    /// 路径存在但不是目录(含目标是文件时 API 报的 267)。
    NotADirectory,
    /// 名字本身不合法(语法/字符/长度)。
    BadPath,
    /// 权限不足。
    Denied,
    /// 网络路径不通(共享断开/目标离线)。
    NetworkUnavailable,
    /// 本模块自己判掉的(空路径、没父目录):**没有系统错误码可给**,不是伪码。
    LocalRejection,
    /// 本平台没实现(`NotWired`):签名在,动作不在 —— 上层必须显式处理,不能当"够"。
    Unsupported,
    /// 其它系统码(原样带出,便于日志)。
    Other(u32),
}

/// 把 [`crate::Error`] 折成 [`Reason`]。`NotWired` 单列一档:它意味着"这条盘根本没查",
/// 混进 `Other` 会被上层当成一个看不懂的错误码,而不是"平台不支持"。
pub fn reason(err: &crate::Error) -> Reason {
    match err {
        crate::Error::Win32 { code, .. } => classify(*code),
        crate::Error::NotWired { .. } => Reason::Unsupported,
        crate::Error::Encoding(_) => Reason::LocalRejection,
    }
}

/// 系统码 → 分类(纯函数)。同时吃**原始 win32 码**和 `HRESULT_FROM_WIN32` 折出来的
/// `0x8007xxxx` 两种写法:本模块上抛的是原始码(见 [`crate::win32_code`]),但调用方手里
/// 可能攥着别处转的 HRESULT,分类不能因此错位。
pub fn classify(code: u32) -> Reason {
    // 0x8007_xxxx 是 FACILITY_WIN32:低 16 位才是原号(折叠规则见 lib.rs)。
    match crate::unwrap_hresult(code) {
        // winerror.h 实测号:2 = ERROR_FILE_NOT_FOUND,3 = ERROR_PATH_NOT_FOUND
        2 | 3 => Reason::PathNotFound,
        // 267 = ERROR_DIRECTORY(把存在的文件当成目录问)
        267 => Reason::NotADirectory,
        // 123 = ERROR_INVALID_NAME,161 = ERROR_BAD_PATHNAME
        123 | 161 => Reason::BadPath,
        // 5 = ERROR_ACCESS_DENIED
        5 => Reason::Denied,
        // 53 = ERROR_BAD_NETPATH,67 = ERROR_BAD_NET_NAME
        53 | 67 => Reason::NetworkUnavailable,
        // 0 = 本模块的本地拒判(见 error 的 api 串),不是"系统说成功"
        0 => Reason::LocalRejection,
        other => Reason::Other(other),
    }
}

// ── 逻辑卷清单(主会话任务书十件之 ⑨`enumerate`) ──────────────────────────
//
// 与 [`space`] 的分工:`space` 是"给我一个路径,我问这块盘还剩多少"(下载/解包预检),
// `enumerate` 是"这台有哪些盘符、各是什么类型/卷标/文件系统"(系统档案面)。
// 容量那一格**复用 [`space`]**,不另开第二条 `GetDiskFreeSpaceExW` 码路(任务书 `REUSED_PRIMITIVES`
// 的同一口径),所以一台卷上的"读不到余量"与"读不到卷身份"是**两个各自出声**的字段。
//
// 三件 syscall 全走手写 `extern "system"` + `#[link(name = "kernel32")]`(任务书硬形制:
// 零 Cargo.toml 改动;`space` 那件沿用 `windows` crate 现成绑定,原样不动),
// 全部只读:`GetLogicalDrives` / `GetDriveTypeW` / `GetVolumeInformationW` 都不写任何东西。

/// 一件字段的两档事实:**读到**(带值,空串是合法值)与**读不到**(带 API 名与原始码)。
///
/// 为什么不是 `Option`:`None` 同时背负"这台没有"和"我没读到"两种意思,正是档案 #17 那一族
/// (静默少一栏)的形状起点;`Failed` 必须把 win32 码带到屏上/日志里去。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Probe<T> {
    /// 读到了。空串/0 都可能是**结论**(没设卷标、没分地址)。
    Ready(T),
    /// 系统调用失败:原码交出,不折成空值、不折成 `Ready::default()`。
    Failed { api: &'static str, code: u32 },
}

impl<T> Probe<T> {
    /// 取值(读不到 → `None`,只给"要个值"的调用方用;要说话请 match)。
    pub fn ready(self) -> Option<T> {
        match self {
            Probe::Ready(v) => Some(v),
            Probe::Failed { .. } => None,
        }
    }

    /// 读到的失败码(成功 → `None`)。
    pub fn failure(&self) -> Option<(u32, &'static str)> {
        match self {
            Probe::Failed { api, code } => Some((*code, *api)),
            Probe::Ready(_) => None,
        }
    }

    /// 这一格的失败分类(复用本模块 [`reason`] 的档位,不另立一套话术)。
    pub fn reason(&self) -> Option<Reason> {
        self.failure().map(|(code, _)| classify(code))
    }
}

/// `GetVolumeInformationW` 交回的卷身份(四件一次给齐,不让上层二次调用)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    /// 卷标。**空串 = 这台没设卷标**,是合法读数(hanxi `collect_windows.go:364-368` 同形制)。
    pub label: String,
    /// 文件系统名(`NTFS`/`exFAT`/…)。空串同上是合法读数(CD-ROM 未插盘时常见)。
    pub file_system: String,
    /// 卷序列号(本机实测 `C:=0xcce0b549`、`D:=0xae751721`、`E:=0x5e8a3f22`)。
    pub serial_number: u32,
    /// 路径分量最大长度(本机实测 255)。
    pub component_max: u32,
    /// `GetVolumeInformationW` 的卷能力位原码(本机实测 `0x03e72eff`,不解读、原样带)。
    pub flags: u32,
}

/// 一台逻辑卷。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Volume {
    /// 盘符大写字母(`C`)。
    pub letter: char,
    /// 根路径 `C:\`(`GetDriveTypeW`/`GetVolumeInformationW`/`GetDiskFreeSpaceExW` 都要带斜杠的根)。
    pub root: String,
    /// `GetDriveTypeW` 原码(取值见本文件的 `DRIVE_*` 常量;屏上的六档词表**单源在方言层**
    /// `bg_modules::sysinfo::facts::drive_type_label`)。本调用**不会失败**:读不出类型就报 0/1。
    pub drive_type: u32,
    /// 卷身份(读不到是 `Failed`,与"没卷标"分家)。
    pub identity: Probe<Identity>,
    /// 容量(读不到是 `Failed`,与"盘真满 `free=0`"分家)。
    pub space: Probe<Space>,
}

impl Volume {
    /// 路径形制的根(给 [`space`] / 别的按路径探测的口用)。
    pub fn root_path(&self) -> std::path::PathBuf {
        std::path::PathBuf::from(&self.root)
    }
}

/// `GetLogicalDrives` 的位掩码 → 盘符序(纯函数,判据靶子)。
/// bit0=`A`…bit25=`Z`,低位先出;掩码为 0 → 空表(这台一个盘符都没有,是读数不是失败)。
pub fn drive_letters(mask: u32) -> Vec<char> {
    (0..26u32)
        .filter(|i| mask & (1 << i) != 0)
        .map(|i| (b'A' + i as u8) as char)
        .collect()
}

// `GetDriveTypeW` 的六个取值(`winbase.h`)。**词表不在这里**:屏上"未知/可移动/本地/网络/光盘/
// 内存模拟盘"那一档的唯一成文处是 `bg_modules::sysinfo::facts::drive_type_label`(前端
// `SysInfoView.vue:128` 的 `unknown→未知` 兜底与它同文)。本层再抄一张就是 MODULES §6.5①
// 点名的"同名不同表"坑 —— 这里只给**常量名**,让装配根匹配得上号而不写魔法数。
/// `DRIVE_UNKNOWN`(0):路径不存在或读不出类型。
pub const DRIVE_UNKNOWN: u32 = 0;
/// `DRIVE_NO_ROOT_DIR`(1):路径存在但没有根目录(未挂载的卷)。
pub const DRIVE_NO_ROOT_DIR: u32 = 1;
/// `DRIVE_REMOVABLE`(2)。
pub const DRIVE_REMOVABLE: u32 = 2;
/// `DRIVE_FIXED`(3)。
pub const DRIVE_FIXED: u32 = 3;
/// `DRIVE_REMOTE`(4,网络盘符)。
pub const DRIVE_REMOTE: u32 = 4;
/// `DRIVE_CDROM`(5)。
pub const DRIVE_CDROM: u32 = 5;
/// `DRIVE_RAMDISK`(6)。
pub const DRIVE_RAMDISK: u32 = 6;

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetLogicalDrives() -> u32;
    fn GetDriveTypeW(root: *const u16) -> u32;
    fn GetVolumeInformationW(
        root: *const u16,
        volume_name: *mut u16,
        volume_name_size: u32,
        serial_number: *mut u32,
        component_max: *mut u32,
        flags: *mut u32,
        file_system: *mut u16,
        file_system_size: u32,
    ) -> u32;
    fn GetLastError() -> u32;
}

/// 本机盘符掩码。失败出声,不折成 0(0 掩码理论上是"一个盘都没有",与"查询坏了"是两件事)。
#[cfg(windows)]
pub fn logical_drives() -> crate::Result<u32> {
    let mask = unsafe { GetLogicalDrives() };
    if mask == 0 {
        // 该 API 的失败档就是返回 0 并设 last error;这里两个事实一起带出去,不猜是哪一种。
        return Err(crate::Error::Win32 {
            api: "GetLogicalDrives(返回 0 掩码)",
            code: unsafe { GetLastError() },
        });
    }
    Ok(mask)
}

#[cfg(not(windows))]
pub fn logical_drives() -> crate::Result<u32> {
    Err(crate::Error::NotWired {
        api: "GetLogicalDrives",
    })
}

/// 一个根路径的驱动器类型。**无失败档**(参数不合法时系统报 `DRIVE_UNKNOWN`/`NO_ROOT_DIR`),
/// 所以交原码而不交 `Result`——把 0 折成错误反而是假账。
#[cfg(windows)]
pub fn drive_type(root: &str) -> u32 {
    let wide = crate::utf16(root);
    unsafe { GetDriveTypeW(wide.as_ptr()) }
}

#[cfg(not(windows))]
pub fn drive_type(_root: &str) -> u32 {
    0
}

/// 卷身份(`GetVolumeInformationW`)。失败原码交出:未插盘的 `D:`、断开的网络盘、
/// 权限不足各是各的号,折成"没有卷标"就是谎报。
#[cfg(windows)]
pub fn identity(root: &str) -> crate::Result<Identity> {
    // `MAX_PATH + 1` 是 `GetVolumeInformationW` 文档给的缓冲口径(hanxi 用 261,同值)。
    const NAME_CAP: usize = 261;
    if root.is_empty() || root.contains('\0') {
        return Err(crate::Error::Encoding("卷根路径为空或含 NUL".into()));
    }
    let wide = crate::utf16(root);
    let mut name = vec![0u16; NAME_CAP];
    let mut fs = vec![0u16; NAME_CAP];
    let mut serial = 0u32;
    let mut component = 0u32;
    let mut flags = 0u32;
    let ok = unsafe {
        GetVolumeInformationW(
            wide.as_ptr(),
            name.as_mut_ptr(),
            NAME_CAP as u32,
            std::ptr::addr_of_mut!(serial),
            std::ptr::addr_of_mut!(component),
            std::ptr::addr_of_mut!(flags),
            fs.as_mut_ptr(),
            NAME_CAP as u32,
        )
    };
    if ok == 0 {
        return Err(crate::Error::Win32 {
            api: "GetVolumeInformationW",
            code: unsafe { GetLastError() },
        });
    }
    Ok(Identity {
        label: trim_nul(name),
        file_system: trim_nul(fs),
        serial_number: serial,
        component_max: component,
        flags,
    })
}

#[cfg(not(windows))]
pub fn identity(_root: &str) -> crate::Result<Identity> {
    Err(crate::Error::NotWired {
        api: "GetVolumeInformationW",
    })
}

/// 宽字符缓冲 → 串(截到第一个 NUL;尾部零不留进文本,否则屏上会多一段看不见的空格)。
pub fn trim_nul(units: Vec<u16>) -> String {
    let end = units.iter().position(|u| *u == 0).unwrap_or(units.len());
    String::from_utf16_lossy(&units[..end])
}

/// 全盘符清单:掩码 → 每台问类型/身份/容量。
///
/// 一台卷的**单项读不到不影响整表**(该字段 `Failed`,别台照常),这与档案面的段级降级同形;
/// 只有"连盘符都枚举不出来"( [`logical_drives`] 失败)才整表 `Err`。
/// 零台卷是 `Ok(vec![])` —— 段级"未发现逻辑卷"的判定归方言层
/// (`bg_modules::sysinfo::collect::Section::empty_failure_text`,原文照 hanxi `:372-374`)。
pub fn enumerate() -> crate::Result<Vec<Volume>> {
    let mask = logical_drives()?;
    let mut out = Vec::new();
    for letter in drive_letters(mask) {
        let root = format!("{letter}:\\");
        let kind = drive_type(&root);
        let identity = match identity(&root) {
            Ok(v) => Probe::Ready(v),
            Err(e) => Probe::Failed {
                api: "GetVolumeInformationW",
                code: match e {
                    crate::Error::Win32 { code, .. } => code,
                    _ => 0,
                },
            },
        };
        // 容量直接复用 space()(见文件头那条分工),失败分类同一套 reason。
        let space = match space(std::path::Path::new(&root)) {
            Ok(v) => Probe::Ready(v),
            Err(e) => Probe::Failed {
                api: "GetDiskFreeSpaceExW",
                code: match e {
                    crate::Error::Win32 { code, .. } => code,
                    _ => 0,
                },
            },
        };
        out.push(Volume {
            letter,
            root,
            drive_type: kind,
            identity,
            space,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn s(free: u64, total: u64) -> Space {
        Space {
            free_bytes: free,
            total_bytes: total,
            total_free_bytes: free,
        }
    }

    /// 够不够的判定表:含**边界等号**与**溢出档**。
    /// 钉住的失败模式:`need + reserve` 用 `+` 会绕回小值 → 把 10 字节的盘说成装得下 1EB。
    #[test]
    fn room_decision_table_covers_edges_and_overflow() {
        // 正好用完:free = need + reserve → 算够(等号边界,少算一字节就会误报"磁盘满")
        assert!(
            room(s(100, 1000), 100, 0)
                == Room::Fits {
                    space: s(100, 1000)
                }
        );
        assert!(
            room(s(100, 1000), 60, 40)
                == Room::Fits {
                    space: s(100, 1000)
                }
        );
        // 差一字节:不够,且差额必须是 1(不是 0,也不是绕回的巨值)
        assert!(matches!(
            room(s(100, 1000), 101, 0),
            Room::Short {
                missing_bytes: 1,
                ..
            }
        ));
        // 留了余量就不算够:free 64 > need 32,但 reserve 40 → 短 8
        assert!(matches!(
            room(s(64, 1000), 32, 40),
            Room::Short {
                missing_bytes: 8,
                ..
            }
        ));
        // 溢出档:need 取 u64::MAX(上层"大小未知"的合法表示)→ 差额必须是**真实的差**,
        // 不能因为 `need + reserve` 先饱和成 MAX 而被抹成 0(那正是"判不够却说差 0"的自相矛盾)
        let big = room(s(u64::MAX, u64::MAX), u64::MAX, 1);
        assert!(
            matches!(
                big,
                Room::Short {
                    missing_bytes: 1,
                    ..
                }
            ),
            "{big:?}"
        );
        assert!(matches!(
            room(s(0, 1000), u64::MAX, u64::MAX),
            Room::Short {
                missing_bytes: u64::MAX,
                ..
            }
        ));
        // **穷举一致性**:小网格上 `fits` 与 `short_by == 0` 必须逐点同向
        // (两档一旦分家,上层就会拿到"够/不够"与"还差多少"互相打脸的回执)
        for free in 0..12u64 {
            for need in 0..12u64 {
                for reserve in 0..12u64 {
                    let sp = s(free, 100);
                    assert_eq!(
                        sp.fits(need, reserve),
                        sp.short_by(need, reserve) == 0,
                        "free={free} need={need} reserve={reserve} 两档打架"
                    );
                }
            }
        }
    }

    /// 分类表:钉住"把 HRESULT 整块当原号"这个错位(0x80070003 必须归 PathNotFound)。
    #[test]
    fn classify_maps_system_codes_from_both_forms() {
        assert_eq!(classify(3), Reason::PathNotFound);
        assert_eq!(classify(0x8007_0003), Reason::PathNotFound);
        assert_eq!(classify(0x8007_0002), Reason::PathNotFound);
        assert_eq!(classify(267), Reason::NotADirectory);
        assert_eq!(classify(123), Reason::BadPath);
        assert_eq!(classify(161), Reason::BadPath);
        assert_eq!(classify(5), Reason::Denied);
        assert_eq!(classify(53), Reason::NetworkUnavailable);
        assert_eq!(classify(67), Reason::NetworkUnavailable);
        assert_eq!(classify(0), Reason::LocalRejection);
        assert_eq!(classify(42), Reason::Other(42));
        // 非 FACILITY_WIN32 的 HRESULT 不许被折成低 16 位(那是两回事)
        assert_eq!(classify(0x8000_4005), Reason::Other(0x8000_4005));
    }

    /// 空路径必须**本地拒判**,不许退化成"问当前目录"。
    #[test]
    fn empty_path_is_rejected_not_guessed() {
        let e = space(Path::new("")).expect_err("空路径不是合法的探测目标");
        assert_eq!(reason(&e), Reason::LocalRejection);
        // 裸文件名(没有父目录)同理:不能猜当前目录
        let e2 = dir_of(Path::new("baigong-setup.bin")).expect_err("没有父目录就该报错");
        assert_eq!(reason(&e2), Reason::LocalRejection);
        // 已带目录的目标取父目录,且不改写路径内容
        assert_eq!(
            dir_of(Path::new("D:/dl/a.zip")).unwrap(),
            Path::new("D:/dl")
        );
    }

    /// 拿一个**必然不存在**的目录去问:必须 `Err`,且不许折成本地拒判(那是真系统码)。
    /// 这条钉的失败模式正是"探测失败 → 上层看见 0 字节 → 报磁盘满/或反过来放行"。
    #[test]
    fn missing_path_is_err_never_zero_free() {
        let p = std::env::temp_dir().join("bg-win32-缺这个目录-6f2a91c4");
        let e = space(&p).expect_err("不存在的路径不许返回 Ok");
        // 实测:临时目录下一个不存在的子目录 → `ERROR_PATH_NOT_FOUND(3)`(不是 2,不是 267),
        // 所以这里钉死到 PathNotFound 一档 —— 折成别的档就是分类错了。
        assert_eq!(
            reason(&e),
            Reason::PathNotFound,
            "路径不存在的分类不对: {e}(code 应为 3)"
        );
        // 同一个错也必须从消费口 for_target 透出来(它比 space 多一层父目录推导)
        let e2 = for_target(&p.join("asset.zip"), 1, 0).expect_err("同上:不许谎报够");
        assert_eq!(reason(&e), reason(&e2), "两个口的分类必须一致");
    }

    /// 平台档(非 Windows)与真系统码必须分得开:NotWired 不许被当成"盘满了"或"路径不存在"。
    #[test]
    fn not_wired_has_its_own_reason() {
        assert_eq!(
            reason(&crate::Error::NotWired {
                api: "GetDiskFreeSpaceExW"
            }),
            Reason::Unsupported
        );
        assert_eq!(classify(0x8007_0003), Reason::PathNotFound);
        assert_eq!(classify(3), Reason::PathNotFound);
    }
}
