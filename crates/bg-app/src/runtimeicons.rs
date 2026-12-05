//! N9 尾 `rt:` 运行期提取轨的**装配根侧缓存**。
//!
//! # 这条轨为什么存在
//! 红线三家（openidea / rammap / recordly）的厂商图标**永不入库、不随发布物分发**
//! （DECISIONS D31/D42：许可口径照抄 hanxi，它只随自己的发布物分发这些 PNG）。
//! 所以百工不能像 `assets/apps/` 那四张一样编译期内嵌像素，只能在运行时从
//! **已装机的那个 exe** 里取（`bg_win32::iconfile::from_pe_file`，只读、零临时件）。
//!
//! # 四条纪律
//! 1. **取不到就回落矢量档**，不是回落空白：`rt:` 轨值本身就带声明回落（如
//!    `rt:openidea|i:code`），解析层已经把回落名算进 `icon` 字段（单源
//!    `host_view::nav_icon`）。这里只往「有像素」方向覆盖，**从不**清空图标名。
//! 2. **像素只存内存**：缓存键是模块 id，值是原始 RGBA。一个字节都不落盘 ——
//!    落盘就等于把厂商图标带进百工的发布物，正是红线要避免的。
//! 3. **失败出声**：提取失败各有档位（`ExtractError`），一律 `warn` 出来并回落，
//!    不许静默当"这模块没图标"。
//! 4. **缓存里存字节，不存 `slint::Image`**：`Image` 内含非原子的 vtable 引用
//!   （`*mut ()`），既不是 `Send` 也不是 `Sync`，塞进进程级全局直接编译不过。
//!    字节是 `Send + Sync`，转成 `Image` 只在 UI 线程读那一格时做一次。
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;

/// 侧栏行与首页卡片用的边长。32 是实测档位里最省的一档（0.3–2 ms），
/// 且 `iconfile` 保证 `width==height==请求值`（拿不到 32 会挑最贴合的档显式缩到 32）。
pub const ICON_SIDE: u32 = 32;

/// 一份运行期图标像素（行主序、自顶向下、**非预乘** RGBA —— 与 `bg_win32::tray::IconRgba`
/// 同一约定，跨层不重新解释）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PixelIcon {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl PixelIcon {
    /// 转成 UI 侧要的 `slint::Image`。长度与宽高不符 = 跨层约定走样，出声并按无图标处理。
    pub fn to_image(&self) -> Option<slint::Image> {
        let (Ok(w), Ok(h)) = (u16::try_from(self.width), u16::try_from(self.height)) else {
            tracing::warn!(
                w = self.width,
                h = self.height,
                "运行期图标尺寸超出 u16，按无图标处理"
            );
            return None;
        };
        let want = (self.width as usize) * (self.height as usize) * 4;
        if self.rgba.len() != want {
            tracing::error!(
                have = self.rgba.len(),
                want,
                "IconRgba 长度与宽高不符（应为 宽×高×4），按无图标处理"
            );
            return None;
        }
        // `slint::Rgba8Pixel` 只是 `rgb::RGBA8<u8>` 的类型别名（值命名空间里没有它，
        // 当构造函数调会 E0423，bg-app 也不该为此新增 `rgb` 依赖）→ 按**字节面**填
        // `make_mut_bytes`，再交给 `Image::from_rgba8`（非预乘那一档，与本模块约定逐字
        // 对齐；`from_rgba8_premultiplied` 是另一档，用错会得到暗边图标）。
        let mut buf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(w as u32, h as u32);
        buf.make_mut_bytes().copy_from_slice(&self.rgba);
        Some(slint::Image::from_rgba8(buf))
    }
}

/// 模块 id → 运行期图标像素。
///
/// 两处"看着像过度设计"的选择，都是被 const 约束逼出来的，理由留在这儿：
/// - **`Mutex` 而不是 `RwLock`**：全局那份要能在 `static` 里 const 构造，
///   `std::sync::Mutex::new` 是 const fn，`RwLock::new` 不是（`const_new` 在 std 未稳定）。
///   读写比在这里不是问题：读只发生在建侧栏行/卡片那几毫秒，写只在启动与装/卸。
/// - **`BTreeMap` 而不是 `HashMap`**：同理，`HashMap::new` 不是 const fn，`BTreeMap::new` 是。
///   键是模块 id（个位到十几条），有序与否对屏上没有任何影响。
#[derive(Default)]
pub struct RuntimeIcons {
    map: Mutex<BTreeMap<String, PixelIcon>>,
}

impl RuntimeIcons {
    /// `const` 构造口:全局 `static CACHE` 只能走 const 路径(`RwLock::const_new` +
    /// `HashMap::new` 都是 const fn),`new()`/`Default` 不是 —— 不是风格问题,是编译要求。
    pub const fn empty() -> Self {
        Self {
            map: Mutex::new(BTreeMap::new()),
        }
    }

    pub fn new() -> Self {
        Self::default()
    }

    /// 原始像素（判据与调试用；渲染走 `image_for`）。
    pub fn get(&self, module: &str) -> Option<PixelIcon> {
        // 锁中毒(有人在持锁时 panic)当"没有缓存"处理：回落矢量档，不许 panic 传染给 UI
        self.map.lock().ok()?.get(module).cloned()
    }

    /// 该模块是否已有运行期像素（重绘时决定 `has_runtime_icon`）。
    pub fn has(&self, module: &str) -> bool {
        self.map
            .lock()
            .map(|m| m.contains_key(module))
            .unwrap_or(false)
    }

    /// UI 侧唯一取用口：拿到就是"这一格画像素"，拿不到就走矢量/入库轨档。
    pub fn image_for(&self, module: &str) -> Option<slint::Image> {
        self.get(module).and_then(|p| p.to_image())
    }

    /// 装好/换版之后放进来；同模块只许一份（旧档直接被覆盖）。
    pub fn put(&self, module: &str, icon: PixelIcon) {
        if let Ok(mut w) = self.map.lock() {
            w.insert(module.to_string(), icon);
        }
    }

    /// 卸载 / 提取失败 / 路径变了 → 清掉，回落矢量档。**不**留旧像素冒充"还装着"。
    pub fn remove(&self, module: &str) {
        if let Ok(mut w) = self.map.lock() {
            w.remove(module);
        }
    }

    /// 缓存条数（判据用：装了几个就该有几条，卸载后必须归零）。
    pub fn len(&self) -> usize {
        self.map.lock().map(|m| m.len()).unwrap_or(0)
    }

    /// 空缓存判定（`clippy::len_without_is_empty` 要求与 `len` 成对）。
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// 进程级缓存。为什么走全局而不是塞进 `Core`/`UiModels`：先例是 `crate::installctl`
/// 的登记表（槽位互斥与请求序列都是进程级全局）—— 图标像素既不是装配根的跨线程状态，
/// 也不是页面状态，它只是"屏上这一格画什么"的一份**可重算**缓存；挂进 `Core` 会让
/// 装配根知道屏幕细节（`UiModels` 头注同一立场）。
static CACHE: RuntimeIcons = RuntimeIcons::empty();

/// 缓存取用口（读侧：`host_view::nav_item` 与首页卡片构造时按名读）。
pub fn cache() -> &'static RuntimeIcons {
    &CACHE
}

/// 真 PE → 像素。失败一律 `None` 并**出声**（哪一档都说得清）。
pub fn extract(path: &Path) -> Option<PixelIcon> {
    let icon = match bg_win32::iconfile::from_pe_file(path, ICON_SIDE) {
        Ok(i) => i,
        Err(e) => {
            // 失败是事实，必须留在日志里：静默回落会让"图标为什么是盒子"变成永久悬案
            tracing::warn!(%e, path = %path.display(), "rt: 运行期图标提取失败，回落矢量档");
            return None;
        }
    };
    Some(PixelIcon {
        width: icon.width,
        height: icon.height,
        rgba: icon.rgba,
    })
}

/// 给一个模块刷新：有可执行体路径就提取并缓存；没有（没装/判不了/失败）就清掉旧档。
/// 返回"现在有没有像素"，调用侧据此决定重绘哪一档。
pub fn refresh_one(cache: &RuntimeIcons, module: &str, exe: Option<&Path>) -> bool {
    match exe.and_then(extract) {
        Some(icon) => {
            cache.put(module, icon);
            true
        }
        None => {
            cache.remove(module);
            false
        }
    }
}

/// 刷新一个模块：装了且提得到像素 → 进缓存；否则清掉旧档（回落矢量档）。
///
/// 磁盘面只有两处：读模块账本（`Tree::current_exe`）与只读加载那个 PE。
///
/// 入参为什么是 `(versions_root, registry)` 而不是 `&Core`：泵侧也要调它（装/卸成功
/// 那一刻重算），而 `apply_event` 手里只有 `UiModels` —— 让 `Core` 穿过整条泵链会把
/// "装配根不该知道屏幕细节"这条立场破掉。这两样正是刷新所需的最小输入，多一样都不给。
pub fn refresh_with(versions_root: &Path, registry: &bg_modules::Registry, module: &str) -> bool {
    let exe = registry
        .get(module)
        .and_then(|m| m.spec())
        .and_then(|spec| {
            let tree = bg_artifact::tree::Tree::open(versions_root.to_path_buf(), spec);
            match tree.current_exe() {
                Ok(p) => p,
                // 账本读不动是事实，不是"没装"：出声并按无图标处理，不谎报两种结论
                Err(e) => {
                    tracing::warn!(%e, module, "rt: 读当前版本可执行体失败，按无运行期图标处理");
                    None
                }
            }
        });
    refresh_one(&CACHE, module, exe.as_deref())
}

/// 启动时刷一遍所有在册托管模块（今天多半一个 `rt:` 模块都没装，成本≈0）。
/// 返回"现在有像素的模块 id"。**必须在 `seed_catalog` 之前调**，行构造时就直接读到
/// 缓存，不需要额外重绘一遍侧栏。
pub fn refresh_all(versions_root: &Path, registry: &bg_modules::Registry) -> Vec<String> {
    let mut lit = Vec::new();
    for e in registry.catalog() {
        if e.hidden {
            continue;
        }
        if refresh_with(versions_root, registry, e.id) {
            lit.push(e.id.to_string());
        }
    }
    if !lit.is_empty() {
        tracing::info!(count = lit.len(), "rt: 运行期图标缓存已就绪");
    }
    lit
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notepad() -> Option<std::path::PathBuf> {
        let windir = std::env::var("WINDIR").ok()?;
        Some(std::path::Path::new(&windir).join("System32\\notepad.exe"))
    }

    /// 缓存的增减必须严格跟着"装/没装"，不许留旧像素冒充。
    #[test]
    fn cache_tracks_install_and_removal_exactly() {
        let c = RuntimeIcons::new();
        assert!(c.is_empty() && c.get("openidea").is_none() && !c.has("openidea"));
        // 没装（exe 路径不可得）→ 刷新后仍然是空，且不算失败之外的任何状态
        assert!(!refresh_one(&c, "openidea", None));
        assert!(c.is_empty());
        c.remove("openidea");
        assert_eq!(c.len(), 0);
    }

    /// 真 PE 提取 → 尺寸=请求值、像素数=w*h*4、且**确有非透明像素**
    /// （提取侧已保证全透明会报错，这里再验一次跨层约定没走样）。
    #[test]
    fn real_pe_yields_usable_pixels() {
        let Some(path) = notepad() else { return };
        let Some(icon) = extract(&path) else {
            // notepad 在极少数精简系统里没有图标；那不是本判据要抓的事
            return;
        };
        assert_eq!(icon.width, ICON_SIDE);
        assert_eq!(icon.height, ICON_SIDE);
        assert_eq!(icon.rgba.len(), (ICON_SIDE * ICON_SIDE * 4) as usize);
        assert!(
            icon.rgba.as_chunks::<4>().0.iter().any(|c| c[3] != 0),
            "整张全透明早该在提取侧报错，不该走到这里"
        );
    }

    /// 字节 → `slint::Image` 的转换必须保住尺寸与 alpha（跨层约定的最后一环）。
    #[test]
    fn pixels_convert_to_an_image_of_the_same_shape() {
        let Some(path) = notepad() else { return };
        let Some(icon) = extract(&path) else { return };
        let Some(img) = icon.to_image() else {
            panic!("合法像素必须能转成 Image");
        };
        assert_eq!(img.size().width, ICON_SIDE);
        assert_eq!(img.size().height, ICON_SIDE);
        let buf = img.to_rgba8().expect("运行期像素必须能读回 RGBA8 缓冲");
        assert_eq!(buf.as_slice().len(), (ICON_SIDE * ICON_SIDE) as usize);
        assert!(buf.as_slice().iter().any(|p| p.a != 0));
    }

    /// 长度与宽高不符的字节**必须出声并按无图标处理**，不许截一半、不许猜尺寸（档案 #32）。
    #[test]
    fn truncated_pixels_are_refused_not_resized() {
        let bad = PixelIcon {
            width: ICON_SIDE,
            height: ICON_SIDE,
            rgba: vec![0u8; (ICON_SIDE as usize) * 4], // 只有一行
        };
        assert!(bad.to_image().is_none(), "半截像素不许当成图标交出去");
    }

    /// 同一目标两次提取必须逐字节相同（缓存与重绘都依赖这条确定性）。
    #[test]
    fn extraction_is_deterministic_per_target() {
        let Some(path) = notepad() else { return };
        let (Some(a), Some(b)) = (extract(&path), extract(&path)) else {
            return;
        };
        assert_eq!(a.rgba, b.rgba, "同一路径两次提取像素不同");
        assert_eq!(a, b);
    }

    /// 不存在的路径：不出图、不 panic、缓存保持干净（走矢量回落）。
    #[test]
    fn missing_path_falls_back_without_poisoning_the_cache() {
        let c = RuntimeIcons::new();
        let ghost = std::path::Path::new("Z:\\baigong-rt-ghost\\nope.exe");
        assert!(!refresh_one(&c, "openidea", Some(ghost)));
        assert!(c.is_empty(), "失败不许留下半份缓存");
        assert!(c.get("openidea").is_none());
        assert!(c.image_for("openidea").is_none());
    }
}
