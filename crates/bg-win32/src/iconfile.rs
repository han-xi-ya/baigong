//! 运行期提取轨(`rt:` 前段)—— 从**已装机的 PE** 里把厂商图标取成像素,只进内存。
//!
//! 为什么必须有这条轨(DECISIONS D31/D42):红线三家的厂商 `.ico`/`.png` 有版权,
//! **永不入库、不随发布物分发**;而"缺图就空白"同样是红线。两全的办法只有一个:
//! 宿主在装机现场从对方 exe/dll 里取像素,不落盘、不进 `ui/**` 资产、不进缓存目录;
//! 提不到就按 `bg-modules::registry::icon_track()` 在 `|` 之后声明的矢量回落档画。
//!
//! 路线(全是只读 API,不建临时件、不写目标文件):
//! `LoadLibraryExW(LOAD_LIBRARY_AS_DATAFILE)` 数据映射(不跑 DllMain;mtime/长度实测不变,
//! atime 会动 —— 那与任何一次 `std::fs::read` 同账,不是写入)
//! → 枚举 `RT_GROUP_ICON` 挑**最贴合请求档**的一组 → 组内再挑一条(同尺寸先比色深,
//! 32bpp 的软边不能被 8bpp 的硬边顶掉)→ `CreateIconFromResourceEx` 用那条 `RT_ICON`
//! 数据造 HICON(实测直接把组目录喂给它会报 `code=6`,所以只能这么两段式)
//! → `DrawIconEx(DI_NORMAL)` 显式按请求尺寸画进 32bpp DIB section
//! → `GetDIBits` 取自顶向下 BGRA → 本模块**显式**换通道成非预乘 RGBA([`IconRgba`] 的约定)。
//!
//! 透明度两条来路,谁在场用谁:
//! 1. 颜色档自带 alpha(Vista 起的 32bpp / PNG 条目)→ 直接用,软边不糊;
//! 2. 颜色档 alpha 不含信息(全 0 或全 255 —— 老式 1/4/8/24bpp 图标,或 GDI 把 32bpp
//!    目标的高字节一律清零)→ 问 `GetIconInfo` 的 **AND 蒙版**:位=1 是透明
//!    (与 [`crate::tray::mask_row_bytes`] 那一侧交接口同一约定,两处只能有一个说法)。
//!
//! 失败一律出声(档位见 [`ExtractError`]),**绝不交空白图** —— 空白 = 假成功 = D31 红线。
//!
//! 句柄账:模块映射、HICON、`GetIconInfo` 借出的位图、DIB section、DC 全部 RAII 归还
//! (判据:`tests/iconfile_gdi_handles.rs` 数进程 GDI 对象,连抓不许漂移)。

use crate::tray::IconRgba;
use std::path::{Path, PathBuf};

/// 图标网格的上边:`RT_GROUP_ICON` 目录里 `bWidth = 0` 约定为 256,再大就不是图标档能表达的。
pub const MAX_ICON_SIDE: u32 = 256;

/// 提取失败档:一档一个成因,调用方据此决定"按声明回落矢量"还是"如实报错"。
///
/// 分档原则:**能不能靠换尺寸/换文件救**必须能从错误里读出来,所以"没这个文件"、
/// "这文件不是 PE"、"这 PE 里没图标"、"这尺寸没有"、"取到了但是空白"绝不塞进同一个
/// `Win32{code}` 哑谜里。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ExtractError {
    /// 档 1:路径不存在或不是文件(目录、设备名也算)。
    #[error("目标不存在或不是文件: {path}")]
    FileNotFound { path: PathBuf },
    /// 档 2:文件在场但加载器认不下它(不是 PE、16 位、异架构、头损坏)。
    /// `code` 是加载器给的原始 win32 码(`193 = ERROR_BAD_EXE_FORMAT` 最常见)。
    #[error("{path} 不是本机可加载的 PE 映像(win32 code={code:#010X})")]
    NotPe { path: PathBuf, code: u32 },
    /// 档 3:PE 里没有图标资源(`RT_GROUP_ICON` 一个都没有,或组目录全是畸形条目)。
    #[error("{path} 没有可用的图标资源(RT_GROUP_ICON 缺席或组目录为空)")]
    NoIconResource { path: PathBuf },
    /// 档 4:请求尺寸造不出图标。两种成因同一档,靠 `code` 分:
    /// `0` = 请求本身不在图标语义内(`0` 或 `> MAX_ICON_SIDE`,探文件之前就拒,
    /// 所以 `available` 必为空);非 0 = 文件里有图标、也点出了最贴合的档,
    /// 但加载器造不出来(`available` 就是它真实存在的网格,调用方据此换档重试)。
    #[error("请求 {requested}px 无可用档位(文件内网格: {available:?},win32 code={code:#010X})")]
    UnsupportedSize {
        requested: u32,
        available: Vec<u32>,
        code: u32,
    },
    /// 档 5:像素取到了却一个可见的都没有(全透明)。**这是失败,不是空图**。
    #[error("取到的像素全透明({width}×{height}):按缺图处理,不交空白图")]
    EmptyPixels { width: u32, height: u32 },
    /// 其余环节的 win32 失败(GDI 造不出来、蒙版读不出等),带 API 名与原始码。
    #[error("win32 {api} 失败: code={code:#010X}")]
    Win32 { api: &'static str, code: u32 },
    /// 非 Windows 编译面:签名与档位留着,运行时不可能成功。
    #[error("bg-win32::iconfile::{api} 未接线(非 Windows 平台)")]
    NotWired { api: &'static str },
}

/// 从已装机的 PE 文件取 `size × size` 图标像素(**只读**)。
///
/// 输出的 [`IconRgba`] 行主序、自顶向下、非预乘 alpha —— 与托盘那条轨完全同一形状,
/// 所以调用方可以把它直接喂 [`crate::tray::create_icon`],也可以自己塞进 UI 缓冲。
///
/// 尺寸:返回的宽高等于请求值(文件里没有这一档时按最贴合的网格缩放,
/// 优先"取更大的再缩小",因为缩小只是略糊、放大是马赛克)。
/// 想要"文件里有哪些档",看档 4 的 `available`。
///
/// 纪律:本函数**不写任何文件、不建临时件、不改 PE 的修改时间**(数据映射只读;
/// atime 与任何一次读文件同账);失败不返回部分像素,不静默换占位图。
///
/// 给装配根的缓存用:
/// - **确定性**:同一 (路径, 尺寸) 两次调用逐字节相同(判据 `same_target_yields_identical_pixels`),
///   所以缓存键用 `(模块路径, 边长)` 就够,不需要校验和;
/// - **线程无关**:GDI 句柄只在函数内部生灭,返回的是纯拥有数据(`Vec<u8>`),
///   可以在泵线程取、在 UI 线程用,也不受托盘线程亲和的影响;
/// - **成本**(本机 debug 档实测,20 次平均):16/32/48 各约 0.3 ms、256 约 2.5 ms;
///   托盘/侧栏那种每帧要画的路径必须缓存,别逐帧调这里。
pub fn from_pe_file(path: &Path, size: u32) -> Result<IconRgba, ExtractError> {
    let side = checked_side(size)?;
    from_pe_file_at(path, side)
}

/// 请求尺寸闸:探文件之前就拒(0 尺寸建不出位图,>256 超出图标语义)。
fn checked_side(size: u32) -> Result<u32, ExtractError> {
    if size == 0 || size > MAX_ICON_SIDE {
        return Err(ExtractError::UnsupportedSize {
            requested: size,
            available: Vec::new(),
            code: 0,
        });
    }
    Ok(size)
}

#[cfg(windows)]
fn from_pe_file_at(path: &Path, side: u32) -> Result<IconRgba, ExtractError> {
    imp::extract(path, side)
}

#[cfg(not(windows))]
fn from_pe_file_at(_path: &Path, _side: u32) -> Result<IconRgba, ExtractError> {
    Err(ExtractError::NotWired {
        api: "LoadLibraryExW",
    })
}

/// `RT_GROUP_ICON` 目录里的一条图档:网格边长、色深、它在 `RT_ICON` 里的资源 id。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Grid {
    side: u32,
    bit_count: u16,
    id: u16,
}

/// 解析 `RT_GROUP_ICON` 目录(头 6 字节 + 每条 14 字节)。
///
/// 只用来**判档与挑档**,不碰像素:像素交给 GDI,免得把 BMP/PNG 两种图档格式的解码
/// 焊进这个模块(同 `tray.rs` 头注"bg-win32 不知道资产格式"的口径)。
/// 返回 `None` = 目录畸形(保留位非 0、类型不是图标、条目数与实际长度不符)。
fn group_entries(dir: &[u8]) -> Option<Vec<Grid>> {
    const HEADER: usize = 6;
    const ENTRY: usize = 14;
    if dir.len() < HEADER {
        return None;
    }
    let reserved = u16::from_le_bytes(dir[0..2].try_into().ok()?);
    let kind = u16::from_le_bytes(dir[2..4].try_into().ok()?);
    let count = u16::from_le_bytes(dir[4..6].try_into().ok()?) as usize;
    // 保留位必须为 0;类型 1/2/3 = 图标组/光标组/带 PNG 条目的图标组(光标组挂在
    // RT_GROUP_ICON 类型下出现就当图标读,真装错位的文件自有下一道闸)。
    if reserved != 0 || !(1..=3).contains(&kind) || count == 0 {
        return None;
    }
    if dir.len() < HEADER + count * ENTRY {
        return None;
    }
    let mut grids = Vec::with_capacity(count);
    for chunk in dir[HEADER..].as_chunks::<ENTRY>().0.iter().take(count) {
        // 单字节宽高:0 是"256 及以上"的既成约定(ICO 从头数就放不下 256)。
        let side = match u32::from(chunk[0]).max(u32::from(chunk[1])) {
            0 => MAX_ICON_SIDE,
            n => n,
        };
        grids.push(Grid {
            side,
            // wBitCount:偏移 6(宽高 4 + planes 2);色深决定有没有 alpha 通道可用。
            bit_count: u16::from_le_bytes(chunk[6..8].try_into().ok()?),
            // nID:偏移 12(宽高 4 + planes 2 + bitCount 2 + bytesInRes 4)。
            id: u16::from_le_bytes(chunk[12..14].try_into().ok()?),
        });
    }
    (grids.len() == count).then_some(grids)
}

/// 组内网格边长列表(失败档 `available` 用,与 `group_entries` 同源)。
fn grid_sides(grids: &[Grid]) -> Vec<u32> {
    grids.iter().map(|g| g.side).collect()
}

/// 单个网格对请求档的代价:越近越好;**比请求大**只线性计(缩小只是略糊),
/// **比请求小**三倍计(放大是马赛克)。挑组与挑档共用这一条尺子。
fn fit_cost(requested: u32, side: u32) -> i64 {
    if side >= requested {
        i64::from(side - requested)
    } else {
        i64::from(requested - side) * 3
    }
}

/// 一组网格对请求档的最优代价(多组之间比较用)。
fn fit_score(requested: u32, grids: &[Grid]) -> i64 {
    grids
        .iter()
        .map(|g| fit_cost(requested, g.side))
        .min()
        .unwrap_or(i64::MAX)
}

/// 组内最贴合请求档的那一条:先看尺寸,同尺寸**先看色深**。
///
/// 色深这条不是洁癖:`cmd.exe` 的 32px 档在目录里出现三次(256 色 / 16 位 / 32 位),
/// 只挑第一个会拿到没有 alpha 的那份,透明度就整个退化成蒙版的硬边;挑色深最高的那份
/// 才留得住软边(实测同一条 32px:32 位档 alpha 有变化,8 位档全 0)。
fn best_grid(grids: &[Grid], requested: u32) -> Option<Grid> {
    grids
        .iter()
        .copied()
        .min_by_key(|g| (fit_cost(requested, g.side), std::cmp::Reverse(g.bit_count)))
}

/// 颜色档的 alpha 是否**不含信息**(所有像素同一个值)。
///
/// 同一个值意味着 alpha 这条路给不出形状:要么是 GDI 把 32bpp 目标高字节一律清零
/// (老式无 alpha 图标的典型下场),要么整张图标真的一个像素都不透明。
/// 两种情况都该去问 AND 蒙版;有变化(软边/圆角)时才相信颜色档。
fn uniform_alpha(bgra: &[u8]) -> Option<u8> {
    let mut alphas = bgra.as_chunks::<4>().0.iter().map(|px| px[3]);
    let first = alphas.next()?;
    alphas.all(|a| a == first).then_some(first)
}

/// **BGRA(自顶向下)→ 非预乘 RGBA** 的显式换通道,并在 `mask` 给定时整层覆盖 alpha。
///
/// 为什么不"就地 reinterpret":GDI 交出的是 B/G/R/A,而 [`IconRgba`] 的约定是 R/G/B/A。
/// 红蓝互换肉眼看得见、闸门看不见(像素数与尺寸都对得上),所以这一步必须写在明面上,
/// 并由单测用不对称样本钉住(`bgra_to_rgba_swaps_only_red_and_blue`)。
/// 非预乘也是同一条理由:GDI 不做(也不告诉你)预乘,约定只能由我们自己落实。
fn to_rgba(
    bgra: &[u8],
    width: u32,
    height: u32,
    mask: Option<&[bool]>,
) -> Result<IconRgba, ExtractError> {
    let px = width as usize * height as usize;
    if bgra.len() != px * 4 {
        return Err(ExtractError::Win32 {
            api: "GetDIBits(长度)",
            code: bgra.len() as u32,
        });
    }
    if mask.is_some_and(|m| m.len() != px) {
        return Err(ExtractError::Win32 {
            api: "AND 蒙版(长度)",
            code: mask.map_or(0, <[bool]>::len) as u32,
        });
    }
    let mut rgba = vec![0u8; px * 4];
    let mut visible = false;
    for i in 0..px {
        let s = &bgra[i * 4..i * 4 + 4];
        // 蒙版档:`true = 透明`(位=1 抠像素),否则原样带出颜色档的 alpha。
        let a = match mask {
            Some(m) => u8::from(!m[i]) * u8::MAX,
            None => s[3],
        };
        visible |= a != 0;
        let d = &mut rgba[i * 4..i * 4 + 4];
        // 透明像素**连颜色一起清掉**:非预乘约定下 alpha=0 的 RGB 不携带信息,
        // 而把它留着,任何按预乘读这份缓冲的消费方都会把 (R,G,B,0) 当成"不透明的 RGB"
        // 画出来 —— 圆角处那块杂色就是 `tray.rs` 里黑角同一族的坑。
        let opaque = a != 0;
        d[0] = if opaque { s[2] } else { 0 }; // R ← BGRA 末位在前
        d[1] = if opaque { s[1] } else { 0 }; // G
        d[2] = if opaque { s[0] } else { 0 }; // B ← BGRA 首位
        d[3] = a;
    }
    if !visible {
        return Err(ExtractError::EmptyPixels { width, height });
    }
    IconRgba::new(width, height, rgba).map_err(|_| ExtractError::Win32 {
        api: "IconRgba::new",
        code: 0,
    })
}

#[cfg(windows)]
mod imp {
    use super::{
        best_grid, fit_score, grid_sides, group_entries, to_rgba, uniform_alpha, ExtractError,
        Grid, IconRgba,
    };
    use std::ffi::c_void;
    use std::path::Path;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{FreeLibrary, HMODULE, HRSRC};
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, GetDIBits, GetObjectW,
        ReleaseDC, SelectObject, BITMAP, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
        HBITMAP, HDC, HGDIOBJ,
    };
    use windows::Win32::System::LibraryLoader::{
        EnumResourceNamesW, FindResourceExW, LoadLibraryExW, LoadResource, LockResource,
        SizeofResource, LOAD_LIBRARY_AS_DATAFILE,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateIconFromResourceEx, DestroyIcon, DrawIconEx, GetIconInfo, DI_FLAGS, DI_NORMAL, HICON,
        ICONINFO, LR_DEFAULTCOLOR, RT_GROUP_ICON, RT_ICON,
    };

    /// `CreateIconFromResourceEx` 的版本参数:**v3 图标**(Vista 起带 PNG 条目那一版)。
    const ICON_VERSION_V3: u32 = 0x0003_0000;
    /// `ERROR_RESOURCE_TYPE_NOT_FOUND`(1812,映像里没有这个资源类型)与
    /// `ERROR_RESOURCE_NAME_NOT_FOUND`(1813,资源目录里没有图标名;实测 `kernel32.dll` 给这条)
    /// 都是"这文件没图标"的事实,不是 win32 故障。
    const CODES_NO_ICON: [u32; 2] = [1812, 1813];
    /// "文件找不到"一族的原始码(2/3/126/206)。存在性已经先判过,走到这里只剩
    /// 判完就被删的竞态,所以单独一档,不混进"不是 PE"。
    const CODES_NOT_FOUND: [u32; 4] = [2, 3, 126, 206];

    pub fn extract(path: &Path, side: u32) -> Result<IconRgba, ExtractError> {
        // 绝对化:带反斜杠的路径加载器不做 PATH 搜索,免得把同名系统 DLL 当成目标。
        let abs = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
        let meta = std::fs::metadata(&abs)
            .map_err(|_| ExtractError::FileNotFound { path: abs.clone() })?;
        if !meta.is_file() {
            // 目录/重解析点:加载器没参与,所以 code 给 0(不是 win32 失败,是形状不对)。
            return Err(ExtractError::NotPe { path: abs, code: 0 });
        }

        let module = MappedModule::map(&abs)?;
        let names = module.group_icon_names()?;
        if names.is_empty() {
            return Err(ExtractError::NoIconResource { path: abs });
        }
        // 一个 exe 常带好几套图标组(主图标/文档图标/卸载图标):取**最贴合请求档**的那组。
        let mut best: Option<(i64, Vec<Grid>)> = None;
        for name in names {
            let Ok(dir) = module.resource_bytes(RT_GROUP_ICON, name) else {
                continue; // 这组读不出,还有下一组
            };
            let Some(grids) = group_entries(&dir) else {
                continue; // 目录畸形(保留位/类型/条目数不对)
            };
            let score = fit_score(side, &grids);
            if best.as_ref().is_none_or(|(s, _)| score < *s) {
                best = Some((score, grids));
            }
        }
        let Some((_, grids)) = best else {
            return Err(ExtractError::NoIconResource { path: abs });
        };

        // 组挑定了,再按组内**单条 RT_ICON** 造图标:`CreateIconFromResourceEx` 吃的是图档
        // 数据(实测把组目录直接喂给它报 `code=6 ERROR_INVALID_HANDLE`),所以两段式。
        let grid = best_grid(&grids, side).ok_or(ExtractError::NoIconResource { path: abs })?;
        let icon = OwnedIcon::from_resource(&module, grid, side).map_err(|e| match e {
            // 组在场、档也点了名,却造不出图标:说清"这文件里有哪些档"比塞一个裸码有用,
            // 但码也得带着,否则换尺寸换不来时就无从查起。
            ExtractError::Win32 { code, .. } => ExtractError::UnsupportedSize {
                requested: side,
                available: grid_sides(&grids),
                code,
            },
            other => other,
        })?;
        let canvas = Canvas::new(side)?;
        canvas.draw(icon.0, DI_NORMAL)?;
        let bgra = canvas.pixels()?;

        // 颜色档的 alpha 不含信息时才问蒙版;问到了就整层覆盖(位=1 → alpha=0)。
        let derived = if uniform_alpha(&bgra).is_some() {
            icon.bitmaps()?
                .and_mask(canvas.mem)?
                .map(|m| m.resample(side, side))
        } else {
            None
        };
        to_rgba(&bgra, side, side, derived.as_deref())
    }

    /// 32bpp DIB section 的 `BITMAPINFO`(自顶向下:`biHeight` 取负)。
    ///
    /// 顶向下是**刻意的**:[`IconRgba`] 约定"行主序、自顶向下",而 DDB 的存储是底向上。
    /// 两头都用负高,`GetDIBits` 的方向换算就是恒等,少一次"翻转翻了一半"的机会。
    fn dib_info(side: i32, bit_count: u16) -> BITMAPINFO {
        BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: side,
                biHeight: -side,
                biPlanes: 1,
                biBitCount: bit_count,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    /// 只读映射的模块:Drop 必 `FreeLibrary`。
    ///
    /// `LOAD_LIBRARY_AS_DATAFILE` 只把映像映射进来供查资源,**不执行入口点/DllMain**,
    /// 也不写文件、不改时间戳 —— 宿主读的是别人装的软件,这条既是纪律也是防攻击面。
    struct MappedModule(HMODULE);

    impl MappedModule {
        fn map(path: &Path) -> Result<Self, ExtractError> {
            let wide = crate::utf16(&path.to_string_lossy());
            let hmod =
                unsafe { LoadLibraryExW(PCWSTR(wide.as_ptr()), None, LOAD_LIBRARY_AS_DATAFILE) }
                    .map_err(|e| {
                        let code = crate::win32_code(&e.code());
                        if CODES_NOT_FOUND.contains(&code) {
                            ExtractError::FileNotFound {
                                path: path.to_path_buf(),
                            }
                        } else {
                            ExtractError::NotPe {
                                path: path.to_path_buf(),
                                code,
                            }
                        }
                    })?;
            Ok(Self(hmod))
        }

        /// 枚举 `RT_GROUP_ICON` 的名字(整数 id 或字符串名,原样带出 `PCWSTR` 的值)。
        ///
        /// 映像里**根本没有图标**(`CODES_NO_ICON`,实测自有 exe 给 1812、`kernel32.dll` 给 1813)
        /// → 交空表,由调用方落 `NoIconResource` 档。
        fn group_icon_names(&self) -> Result<Vec<PCWSTR>, ExtractError> {
            let mut sink: Vec<usize> = Vec::new();
            unsafe extern "system" fn collect(
                _hmodule: HMODULE,
                _lptype: PCWSTR,
                lpname: PCWSTR,
                lparam: isize,
            ) -> windows::core::BOOL {
                // 枚举回调是**同步**跑的:这里借用的可变引用在本次调用栈内用完即弃,
                // 不跨线程、不留到模块卸载之后。
                unsafe { &mut *(lparam as *mut Vec<usize>) }.push(lpname.0 as usize);
                windows::core::BOOL(1)
            }
            let ok = unsafe {
                EnumResourceNamesW(
                    Some(self.0),
                    RT_GROUP_ICON,
                    Some(collect),
                    &mut sink as *mut Vec<usize> as isize,
                )
            };
            if !ok.as_bool() {
                let code = crate::last_error();
                if CODES_NO_ICON.contains(&code) {
                    return Ok(Vec::new());
                }
                return Err(ExtractError::Win32 {
                    api: "EnumResourceNamesW",
                    code,
                });
            }
            Ok(sink.into_iter().map(|v| PCWSTR(v as *const u16)).collect())
        }

        /// 读一条资源的原始字节(拷出来:锁住的资源指针只在映射在场期有效,
        /// 而"在场"由 `Drop` 说了算,不把裸指针带到调用之外)。
        fn resource_bytes(&self, kind: PCWSTR, name: PCWSTR) -> Result<Vec<u8>, ExtractError> {
            let hsrc: HRSRC = unsafe { FindResourceExW(Some(self.0), kind, name, 0) };
            if hsrc.is_invalid() {
                return Err(ExtractError::Win32 {
                    api: "FindResourceExW",
                    code: crate::last_error(),
                });
            }
            let hglobal =
                unsafe { LoadResource(Some(self.0), hsrc) }.map_err(|e| ExtractError::Win32 {
                    api: "LoadResource",
                    code: crate::win32_code(&e.code()),
                })?;
            let size = unsafe { SizeofResource(Some(self.0), hsrc) } as usize;
            let ptr = unsafe { LockResource(hglobal) };
            if ptr.is_null() || size == 0 {
                return Err(ExtractError::Win32 {
                    api: "LockResource",
                    code: crate::last_error(),
                });
            }
            Ok(unsafe { std::slice::from_raw_parts(ptr as *const u8, size) }.to_vec())
        }
    }

    impl Drop for MappedModule {
        fn drop(&mut self) {
            unsafe {
                let _ = FreeLibrary(self.0);
            }
        }
    }

    /// 本模块造的 HICON:Drop → `DestroyIcon`(账只在这一处还)。
    struct OwnedIcon(HICON);

    impl OwnedIcon {
        /// 从**组内单条 `RT_ICON`** 造图标。
        ///
        /// 为什么不直接把 `RT_GROUP_ICON` 目录喂给它(实测 `code=6 ERROR_INVALID_HANDLE`):
        /// `CreateIconFromResourceEx` 吃的是图档数据(BMP/DIB 或 Vista 起的 PNG 条目),
        /// 组目录只用来**挑档**;挑哪一档由 [`best_grid`] 说了算(与报错里报的网格同源)。
        /// `cx/cy` 给请求值:能等档就给等档,给不了就由 `DrawIconEx` 画进等尺寸画布。
        fn from_resource(
            module: &MappedModule,
            grid: Grid,
            side: u32,
        ) -> Result<Self, ExtractError> {
            let want = side as i32;
            let bytes =
                module.resource_bytes(RT_ICON, PCWSTR(usize::from(grid.id) as *const u16))?;
            let hicon = unsafe {
                CreateIconFromResourceEx(&bytes, true, ICON_VERSION_V3, want, want, LR_DEFAULTCOLOR)
            }
            .map_err(|e| ExtractError::Win32 {
                api: "CreateIconFromResourceEx",
                code: crate::win32_code(&e.code()),
            })?;
            Ok(Self(hicon))
        }

        fn bitmaps(&self) -> Result<IconBitmaps, ExtractError> {
            let mut info = unsafe { core::mem::zeroed::<ICONINFO>() };
            unsafe { GetIconInfo(self.0, &mut info) }.map_err(|e| ExtractError::Win32 {
                api: "GetIconInfo",
                code: crate::win32_code(&e.code()),
            })?;
            let color = (!info.hbmColor.is_invalid()).then_some(info.hbmColor);
            let mask = (!info.hbmMask.is_invalid()).then_some(info.hbmMask);
            let (mask_w, mask_h) = match mask {
                Some(m) => {
                    let bm = bitmap_of(m)?;
                    (bm.bmWidth.max(0), bm.bmHeight.max(0))
                }
                None => (0, 0),
            };
            Ok(IconBitmaps {
                color,
                mask,
                mask_w,
                mask_h,
            })
        }
    }

    impl Drop for OwnedIcon {
        fn drop(&mut self) {
            unsafe {
                let _ = DestroyIcon(self.0);
            }
        }
    }

    /// `GetIconInfo` 借出的两张位图:我们不拥有它们,但**必须**逐张 `DeleteObject`
    /// (实测每个图标借出 2 个 GDI 对象;`tests/tray_icon_gdi_handles.rs` 同一口径)。
    struct IconBitmaps {
        color: Option<HBITMAP>,
        mask: Option<HBITMAP>,
        mask_w: i32,
        mask_h: i32,
    }

    impl IconBitmaps {
        /// AND 蒙版 → 每像素 `true = 透明`。
        ///
        /// 读法是"把蒙版按 32bpp 取出来,非黑即透明":
        /// `GetDIBits` 会经 DC 调色板把位 0 画成黑、位 1 画成白,一次换算同时解决
        /// **位序**(MSB/LSB 之争)与**行对齐**(`crate::tray::mask_row_bytes` 的 DWORD 对齐
        /// 不用自己再数一遍);方向由负 `biHeight` 钉成自顶向下,与颜色档同序。
        /// 判据:`and_mask_read_matches_the_drawn_mask_pixel_for_pixel` —— 拿
        /// `DrawIconEx(DI_MASK)` 画进同尺寸画布的结果逐像素对表(那条是 DC 空间的事实,
        /// 与 `hbmMask` 自己的存储顺序无关),并额外断言整张翻转后**不等价**(方向判据不自证)。
        fn and_mask(&self, hdc: HDC) -> Result<Option<Mask>, ExtractError> {
            let Some(mask) = self.mask else {
                return Ok(None);
            };
            if self.mask_w <= 0 || self.mask_h <= 0 {
                return Ok(None);
            }
            // 单色图标(没有颜色位图)的蒙版位图高度是图标的**两倍**:上半 = AND、
            // 下半 = XOR(MSDN ICONINFO.hbmMask)。自顶向下取前一半就是 AND。
            let rows = if self.color.is_none() && self.mask_h % 2 == 0 {
                self.mask_h / 2
            } else {
                self.mask_h
            };
            let mut info = dib_info(rows, 32);
            // 蒙版位图的宽就是图标宽,但高度可能是图标的两倍(单色那条路),所以分开给。
            info.bmiHeader.biWidth = self.mask_w;
            let mut buf = vec![0u8; (self.mask_w as usize) * (rows as usize) * 4];
            let got = unsafe {
                GetDIBits(
                    hdc,
                    mask,
                    0,
                    rows as u32,
                    Some(buf.as_mut_ptr() as *mut c_void),
                    &mut info,
                    DIB_RGB_COLORS,
                )
            };
            if got == 0 {
                return Err(ExtractError::Win32 {
                    api: "GetDIBits(mask)",
                    code: crate::last_error(),
                });
            }
            Ok(Some(Mask {
                width: self.mask_w as usize,
                height: rows as usize,
                transparent: buf
                    .as_chunks::<4>()
                    .0
                    .iter()
                    // 黑(0,0,0) = 蒙版位 0 = 不透明;任何非零值都算被抠掉。
                    .map(|px| px[0] != 0 || px[1] != 0 || px[2] != 0)
                    .collect(),
            }))
        }
    }

    /// AND 蒙版的形状:尺寸 + 每像素 `true = 透明`(自顶向下)。
    struct Mask {
        width: usize,
        height: usize,
        transparent: Vec<bool>,
    }

    impl Mask {
        /// 蒙版网格与画布不等时按最近邻对齐(壳层给的图标原生尺寸 ≠ 请求档是常态)。
        ///
        /// 最近邻是**故意**的:蒙版是二值形状,盒式平均会造出"半个透明像素",
        /// 而 alpha 只有 0/255 两档可选,平均完还得再阈值一次 —— 不如一步到位。
        fn resample(&self, width: u32, height: u32) -> Vec<bool> {
            let (nw, nh) = (width as usize, height as usize);
            if self.width == nw && self.height == nh {
                return self.transparent.clone();
            }
            let mut out = vec![false; nw * nh];
            for y in 0..nh {
                let sy = (y * self.height / nh).min(self.height - 1);
                for x in 0..nw {
                    let sx = (x * self.width / nw).min(self.width - 1);
                    out[y * nw + x] = self.transparent[sy * self.width + sx];
                }
            }
            out
        }
    }

    impl Drop for IconBitmaps {
        fn drop(&mut self) {
            unsafe {
                for b in [self.color, self.mask].into_iter().flatten() {
                    let _ = DeleteObject(HGDIOBJ(b.0));
                }
            }
        }
    }

    /// 32bpp DIB section 画布(自顶向下):GDI 能往里存 alpha,读出来仍走 `GetDIBits`
    /// (口径同 `window.rs::capture_rect_rgba`;裸位图指针只交给创建调用本身,不外留)。
    struct Canvas {
        screen: HDC,
        mem: HDC,
        bmp: HBITMAP,
        old: HGDIOBJ,
        side: i32,
    }

    impl Canvas {
        fn new(side: u32) -> Result<Self, ExtractError> {
            let side = side as i32;
            unsafe {
                let screen = GetDC(None);
                if screen.is_invalid() {
                    return Err(ExtractError::Win32 {
                        api: "GetDC(screen)",
                        code: crate::last_error(),
                    });
                }
                let mem = CreateCompatibleDC(Some(screen));
                if mem.is_invalid() {
                    ReleaseDC(None, screen);
                    return Err(ExtractError::Win32 {
                        api: "CreateCompatibleDC",
                        code: crate::last_error(),
                    });
                }
                let info = dib_info(side, 32);
                let mut bits: *mut c_void = core::ptr::null_mut();
                let bmp =
                    match CreateDIBSection(Some(mem), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
                        Ok(b) if !bits.is_null() => b,
                        _ => {
                            let _ = DeleteDC(mem);
                            ReleaseDC(None, screen);
                            return Err(ExtractError::Win32 {
                                api: "CreateDIBSection",
                                code: crate::last_error(),
                            });
                        }
                    };
                let old: HGDIOBJ = SelectObject(mem, bmp.into());
                Ok(Self {
                    screen,
                    mem,
                    bmp,
                    old,
                    side,
                })
            }
        }

        /// 把图标画满画布(`cxwidth/cyheight` 显式给请求尺寸 → 输出尺寸恒等于请求值)。
        fn draw(&self, icon: HICON, flags: DI_FLAGS) -> Result<(), ExtractError> {
            unsafe { DrawIconEx(self.mem, 0, 0, icon, self.side, self.side, 0, None, flags) }
                .map_err(|e| ExtractError::Win32 {
                    api: "DrawIconEx",
                    code: crate::win32_code(&e.code()),
                })
        }

        /// 画布像素 → BGRA(自顶向下)。
        fn pixels(&self) -> Result<Vec<u8>, ExtractError> {
            let mut info = dib_info(self.side, 32);
            let mut buf = vec![0u8; (self.side as usize) * (self.side as usize) * 4];
            let got = unsafe {
                GetDIBits(
                    self.mem,
                    self.bmp,
                    0,
                    self.side as u32,
                    Some(buf.as_mut_ptr() as *mut c_void),
                    &mut info,
                    DIB_RGB_COLORS,
                )
            };
            if got == 0 {
                return Err(ExtractError::Win32 {
                    api: "GetDIBits",
                    code: crate::last_error(),
                });
            }
            Ok(buf)
        }
    }

    impl Drop for Canvas {
        fn drop(&mut self) {
            unsafe {
                // 顺序有意义:先把原对象选回去再删位图(删掉正被 DC 选中的对象是 GDI 的老坑),
                // 然后 DC → 屏幕 DC。漏一步就是"每次刷新涨一点"的那种病。
                let _ = SelectObject(self.mem, self.old);
                let _ = DeleteObject(HGDIOBJ(self.bmp.0));
                let _ = DeleteDC(self.mem);
                ReleaseDC(None, self.screen);
            }
        }
    }

    /// 位图对象的尺寸/位深(`GetObjectW` 读,不碰像素)。
    fn bitmap_of(bmp: HBITMAP) -> Result<BITMAP, ExtractError> {
        let mut bm = BITMAP::default();
        let got = unsafe {
            GetObjectW(
                HGDIOBJ(bmp.0),
                std::mem::size_of::<BITMAP>() as i32,
                Some(std::ptr::addr_of_mut!(bm).cast()),
            )
        };
        if got != std::mem::size_of::<BITMAP>() as i32 {
            return Err(ExtractError::Win32 {
                api: "GetObjectW",
                code: crate::last_error(),
            });
        }
        Ok(bm)
    }

    /// 只读提取链的取证(真 PE,不落地、不提权、不碰机主实例)。
    /// 这里只能测**私有环节**:蒙版读法与画出来的蒙版对不对得上,公开 API 的形状在
    /// `tests/iconfile.rs`,GDI 的账在 `tests/iconfile_gdi_handles.rs`。
    #[cfg(test)]
    mod calibration {
        use super::*;
        use windows::Win32::UI::WindowsAndMessaging::DI_MASK;

        fn sys(name: &str) -> std::path::PathBuf {
            std::path::PathBuf::from(
                std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into()),
            )
            .join("System32")
            .join(name)
        }

        /// 打开 `name` 里最贴合 `side` 的那条图档,连画布一起交给调用方。
        fn fixture(name: &str, side: u32) -> (MappedModule, OwnedIcon, Canvas, Vec<Grid>) {
            let path = sys(name);
            let module = MappedModule::map(&path).expect("系统文件必须映射得了");
            let names = module.group_icon_names().expect("枚举图标组");
            assert!(!names.is_empty(), "{name} 该有图标组");
            let dir = module.resource_bytes(RT_GROUP_ICON, names[0]).unwrap();
            let grids = group_entries(&dir).expect("组目录该读得通");
            let grid = best_grid(&grids, side).expect("该挑出一条档");
            let icon = OwnedIcon::from_resource(&module, grid, side).expect("造图标");
            let canvas = Canvas::new(side).expect("造画布");
            (module, icon, canvas, grids)
        }

        /// **AND 蒙版读法**的两条约定(位=1 是透明、自顶向下)钉在画出来的蒙版上:
        /// `DrawIconEx(DI_MASK)` 落进自顶向下的 32bpp 画布,方向与取值都是 DC 空间的事实,
        /// 与 `hbmMask` 自己的存储顺序无关 —— 两者必须逐像素相同,差一个像素就是读歪了一行。
        /// 实测(2026-12-06):`cmd.exe` 32/48、`notepad.exe` 32 全部逐像素相同。
        #[test]
        fn and_mask_read_matches_the_drawn_mask_pixel_for_pixel() {
            for (name, side) in [("cmd.exe", 32u32), ("cmd.exe", 48), ("notepad.exe", 32)] {
                let (_module, icon, canvas, _grids) = fixture(name, side);
                let drawn = {
                    let mc = Canvas::new(side).unwrap();
                    mc.draw(icon.0, DI_MASK).unwrap();
                    mc.pixels()
                        .unwrap()
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .map(|px| px[0] != 0 || px[1] != 0 || px[2] != 0)
                        .collect::<Vec<bool>>()
                };
                let read = icon
                    .bitmaps()
                    .unwrap()
                    .and_mask(canvas.mem)
                    .unwrap()
                    .expect("这两家的图标必有 AND 蒙版")
                    .resample(side, side);
                assert_eq!(
                    read, drawn,
                    "{name}@{side}:读出的蒙版必须与画出的逐像素一致"
                );
                // 方向判据不是自证:整张上下翻转后**必须**与画出来的不同
                // (这几家图标本身上下不对称;若哪天变成对称,这条会响,提醒判据失效)。
                let flipped = flip_rows(&read, side as usize);
                assert_ne!(
                    flipped, drawn,
                    "{name}@{side}:翻转后仍相同 → 这张图标的蒙版读不出方向,判据要换素材"
                );
            }
        }

        /// 整张上下翻转(只给判据用)。
        fn flip_rows(bits: &[bool], side: usize) -> Vec<bool> {
            let mut out = vec![false; bits.len()];
            for y in 0..side {
                out[y * side..(y + 1) * side]
                    .copy_from_slice(&bits[(side - 1 - y) * side..(side - y) * side]);
            }
            out
        }

        /// 老式无 alpha 的档(8 位色)也必须出图:颜色档 alpha 不含信息时,
        /// 透明度由 AND 蒙版补出来 —— 这条轨失灵的话,"缺图就空白"就犯了 D31。
        #[test]
        fn alpha_less_entry_still_yields_a_visible_silhouette() {
            let side = 32u32;
            let path = sys("cmd.exe");
            let module = MappedModule::map(&path).unwrap();
            let names = module.group_icon_names().unwrap();
            let dir = module.resource_bytes(RT_GROUP_ICON, names[0]).unwrap();
            let grids = group_entries(&dir).unwrap();
            let Some(entry) = grids
                .iter()
                .copied()
                .find(|g| g.side == side && g.bit_count <= 8)
            else {
                // 系统哪天把低位深档撤了,这条判据就没对象了:不算失败,但要说明原因。
                eprintln!("cmd.exe 的 {side}px 档没有 ≤8 位色的条目,跳过(实测网格 {grids:?})");
                return;
            };
            let icon = OwnedIcon::from_resource(&module, entry, side).unwrap();
            let canvas = Canvas::new(side).unwrap();
            canvas.draw(icon.0, DI_NORMAL).unwrap();
            let bgra = canvas.pixels().unwrap();
            assert!(
                uniform_alpha(&bgra).is_some(),
                "8 位档本就不该带 alpha(否则这条判据没覆盖到蒙版路)"
            );
            let mask = icon
                .bitmaps()
                .unwrap()
                .and_mask(canvas.mem)
                .unwrap()
                .expect("无 alpha 的档必有蒙版")
                .resample(side, side);
            let icon = to_rgba(&bgra, side, side, Some(&mask)).expect("蒙版档必须出图,不许多空白");
            let opaque = icon
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|px| px[3] != 0)
                .count();
            let clear = icon
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|px| px[3] == 0)
                .count();
            assert!(
                opaque > 0 && clear > 0,
                "蒙版既没抠出洞也没留下像素:{opaque}/{clear}"
            );
            assert!(
                icon.rgba
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .all(|px| px[3] != 0 || px[..3] == [0, 0, 0]),
                "透明像素必须连颜色一起清零(否则预乘消费方会把它们画成实心块)"
            );
        }

        /// 有 alpha 的档必须**保住** alpha(软边不被蒙版硬边顶掉)。
        #[test]
        fn alpha_bearing_entry_keeps_its_soft_edges() {
            for (name, side) in [("cmd.exe", 256u32), ("shell32.dll", 48)] {
                let (_module, icon, canvas, _grids) = fixture(name, side);
                canvas.draw(icon.0, DI_NORMAL).unwrap();
                let bgra = canvas.pixels().unwrap();
                assert!(
                    uniform_alpha(&bgra).is_none(),
                    "{name}@{side}:颜色档的 alpha 该有变化(否则这条档没覆盖到 alpha 路)"
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// 造一份 `RT_GROUP_ICON` 目录(头 6 字节 + 每条 14 字节)。
    fn group_dir(kind: u16, reserved: u16, entries: &[(u8, u8, u16)]) -> Vec<u8> {
        let mut v = Vec::new();
        v.extend_from_slice(&reserved.to_le_bytes());
        v.extend_from_slice(&kind.to_le_bytes());
        v.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        for (n, &(w, h, depth)) in entries.iter().enumerate() {
            v.extend_from_slice(&[w, h, 0, 0]); // 宽高、色指数、保留
            v.extend_from_slice(&1u16.to_le_bytes()); // planes
            v.extend_from_slice(&depth.to_le_bytes()); // bitCount
            v.extend_from_slice(&4096u32.to_le_bytes()); // bytesInRes
            v.extend_from_slice(&((n + 1) as u16).to_le_bytes()); // 组内条目 id
        }
        v
    }

    #[test]
    fn checked_side_rejects_sizes_outside_the_icon_grid() {
        for bad in [0, MAX_ICON_SIDE + 1, 512] {
            let err = from_pe_file(Path::new("anything.dll"), bad)
                .expect_err("{bad}px 不是图标档,必须拒");
            match err {
                ExtractError::UnsupportedSize { requested, .. } => {
                    assert_eq!(requested, bad, "报错要回显请求值");
                }
                other => panic!("{bad}px 应报 UnsupportedSize,实际 {other:?}"),
            }
        }
        assert_eq!(checked_side(1).unwrap(), 1);
        assert_eq!(checked_side(MAX_ICON_SIDE).unwrap(), MAX_ICON_SIDE);
    }

    #[test]
    fn group_entries_reads_grids_and_maps_zero_to_256() {
        let dir = group_dir(1, 0, &[(16, 16, 8), (32, 32, 4), (0, 0, 32)]);
        let grids = group_entries(&dir).unwrap();
        assert_eq!(grid_sides(&grids), vec![16, 32, MAX_ICON_SIDE]);
        // id 从条目偏移 12 读、色深从偏移 6 读(造图标时要拿 id 去 `RT_ICON` 里找图档数据)。
        assert_eq!(
            grids
                .iter()
                .map(|g| (g.id, g.bit_count))
                .collect::<Vec<_>>(),
            vec![(1, 8), (2, 4), (3, 32)]
        );
        // 非正方形网格取长边(挑档只看"够不够大",短边不构成更大的档)。
        let odd = group_entries(&group_dir(3, 0, &[(24, 16, 32)])).unwrap();
        assert_eq!(grid_sides(&odd), vec![24]);
    }

    /// 畸形目录一律 `None`:宁可就说不出来,也不把半截条目当一档。
    #[test]
    fn malformed_group_dirs_are_rejected() {
        assert!(group_entries(&[]).is_none(), "空缓冲");
        assert!(group_entries(&[0, 1, 0]).is_none(), "短于 6 字节头");
        assert!(group_entries(&group_dir(1, 0, &[])).is_none(), "条目数为 0");
        assert!(
            group_entries(&group_dir(0, 0, &[(32, 32, 32)])).is_none(),
            "类型 0 不是图标"
        );
        assert!(
            group_entries(&group_dir(4, 0, &[(32, 32, 32)])).is_none(),
            "类型 4 不认识"
        );
        assert!(
            group_entries(&group_dir(1, 7, &[(32, 32, 32)])).is_none(),
            "保留位必须为 0"
        );
        let mut truncated = group_dir(1, 0, &[(32, 32, 32), (48, 48, 32)]);
        truncated.truncate(6 + 14 + 5); // 声称两条,实际装不下第二条
        assert!(group_entries(&truncated).is_none(), "条目数与长度不符");
    }

    #[test]
    fn fit_prefers_exact_then_bigger_then_smaller() {
        let grids = [16u32, 32, 48, 256]
            .iter()
            .map(|&side| Grid {
                side,
                bit_count: 32,
                id: 1,
            })
            .collect::<Vec<_>>();
        assert_eq!(fit_score(48, &grids), 0, "有等档就该是最优");
        // 40 档:48 缩下来(代价 8)胜过 32 放上去(代价 24)。
        assert_eq!(
            best_grid(&grids, 40).unwrap().side,
            48,
            "缺等档时先取更大的"
        );
        // 只有更小的网格时才允许放大,且代价按三倍计。
        assert_eq!(best_grid(&grids, 44).unwrap().side, 48);
        assert_eq!(
            best_grid(
                &[Grid {
                    side: 16,
                    bit_count: 8,
                    id: 7
                }],
                64
            )
            .unwrap()
            .id,
            7
        );
        assert_eq!(fit_cost(64, 16), 144, "放大三倍计:48×3");
        assert_eq!(fit_cost(16, 256), 240, "缩小线性:256-16");
        assert_eq!(fit_score(16, &[]), i64::MAX, "空表不该被选中");
        assert!(best_grid(&[], 32).is_none());
    }

    /// 同尺寸多条(真 `cmd.exe` 的 32px 就有 8/16/32 位三份):必须挑**色深最高**的那份,
    /// 否则 alpha 通道整个丢成蒙版硬边。
    #[test]
    fn equal_size_entries_prefer_the_richest_bit_depth() {
        let grids = group_entries(&group_dir(
            1,
            0,
            &[(32, 32, 8), (48, 48, 32), (32, 32, 32), (32, 32, 16)],
        ))
        .unwrap();
        let picked = best_grid(&grids, 32).unwrap();
        assert_eq!((picked.side, picked.bit_count, picked.id), (32, 32, 3));
        // 尺寸优先于色深:没有等档时仍取更大的档,不在小档上比色深。
        let only_small = group_entries(&group_dir(1, 0, &[(16, 16, 8), (24, 24, 32)])).unwrap();
        assert_eq!(best_grid(&only_small, 32).unwrap().side, 24);
    }

    #[test]
    fn uniform_alpha_only_reports_flat_alpha_channels() {
        let flat0 = [0u8, 0, 0, 0, 9, 9, 9, 0];
        assert_eq!(uniform_alpha(&flat0), Some(0), "全 0 = 不含信息");
        let flat255 = [1u8, 2, 3, 255, 4, 5, 6, 255];
        assert_eq!(uniform_alpha(&flat255), Some(255));
        let varied = [1u8, 2, 3, 255, 4, 5, 6, 128];
        assert_eq!(uniform_alpha(&varied), None, "有变化就该相信颜色档");
        assert_eq!(uniform_alpha(&[]), None, "空输入不猜");
    }

    #[test]
    fn bgra_to_rgba_swaps_only_red_and_blue() {
        // 一像素 B=10 G=20 R=30 A=40 → 期望 R=30 G=20 B=10 A=40。
        let icon = to_rgba(&[10, 20, 30, 40], 1, 1, None).expect("单像素不透明档");
        assert_eq!(icon.width, 1);
        assert_eq!(icon.height, 1);
        assert_eq!(
            icon.rgba,
            vec![30, 20, 10, 40],
            "换通道只换 R/B,alpha 原样带出"
        );
    }

    #[test]
    fn mask_overrides_alpha_with_hard_edges() {
        // 两像素:BGR 都给了颜色,蒙版说第一个是透明洞。
        let bgra = [10, 20, 30, 255, 40, 50, 60, 255];
        let icon = to_rgba(&bgra, 2, 1, Some(&[true, false])).expect("蒙版档");
        assert_eq!(
            icon.rgba,
            vec![0, 0, 0, 0, 60, 50, 40, 255],
            "透明像素整像素清零(非预乘),不透明像素仍要换通道"
        );
    }

    /// D31 红线:**空白不是成功**。全透明(蒙版全抠掉)必须落在 EmptyPixels 档。
    #[test]
    fn fully_transparent_pixels_are_a_failure_not_an_empty_icon() {
        let err = to_rgba(&[0u8; 8], 2, 1, None).expect_err("alpha 全 0 必须报错");
        assert!(
            matches!(
                err,
                ExtractError::EmptyPixels {
                    width: 2,
                    height: 1
                }
            ),
            "应报 EmptyPixels(带尺寸),实际 {err:?}"
        );
        let err = to_rgba(&[9, 9, 9, 255, 9, 9, 9, 255], 2, 1, Some(&[true, true]))
            .expect_err("蒙版全抠掉同样是空白");
        assert!(matches!(err, ExtractError::EmptyPixels { .. }), "{err:?}");
    }

    /// 长度不符(拿一半像素冒充 2×1)不许被"裁一裁"糊过去。
    #[test]
    fn mismatched_buffers_are_refused_not_trimmed() {
        assert!(matches!(
            to_rgba(&[0u8; 4], 2, 1, None),
            Err(ExtractError::Win32 {
                api: "GetDIBits(长度)",
                ..
            })
        ));
        assert!(matches!(
            to_rgba(&[0u8; 8], 1, 2, Some(&[true])),
            Err(ExtractError::Win32 {
                api: "AND 蒙版(长度)",
                ..
            })
        ));
    }

    /// 档 1 在探文件之前就出:不存在的路径不许走到 GDI。
    #[test]
    fn missing_target_reports_file_not_found() {
        let ghost =
            std::env::temp_dir().join(format!("bg-win32-iconfile-{}.exe", std::process::id()));
        let err = from_pe_file(&ghost, 32).expect_err("不存在的路径必须报错");
        assert!(
            matches!(err, ExtractError::FileNotFound { .. }),
            "应报 FileNotFound,实际 {err:?}"
        );
    }
}
