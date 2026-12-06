//! Registry:catalog.go 对应物 —— doc_facts 单源(ARCHITECTURE §2)。
//! `REGISTRY_PLANNED` 是 xtask facts 闸门的代码侧(docs/FACTS.md 对表)。

use std::collections::BTreeMap;

use serde::Serialize;

use crate::trait_::Module;

/// 规划模块总数锚点(55 = 35 托管 + 20 自建;MODULES.md 实测)。
pub const REGISTRY_PLANNED: u64 = 55;

/// 目录条目(首页列表 + 搜索 + 导航元数据的单源)。
/// 只序列化(UI 数据源);反序列化不存在——注册在编译期。
#[derive(Debug, Clone)]
pub struct CatalogEntry {
    pub id: &'static str,
    pub name_cn: &'static str,
    pub kind: KindTag,
    /// MODULES.md 波次(M1/M2 过线计数)
    pub wave: u8,
    /// 搜索别名(拼音/英文/缩写)
    pub aliases: &'static [&'static str],
    /// 默认隐藏但搜索可达(D6 heukms)
    pub hidden: bool,
    /// 模块中心分类(efficiency/desktop/network/developer/system/media)
    pub category: &'static str,
    /// 一句话功能说明(D32 原文:悬停文案的单源;泵 → NavItem.description → NavTip)。
    /// **裁剪口径(唯一成文处,UI 与泵一律不再截第二次)**:取材 hanxi
    /// `internal/app/catalog.go` 的长 `Description`,取到最先出现的「。」/「；」/「：」
    /// 为止(三字皆无则整句);**尾部**括号附注((）与全/半角)整段丢弃,句中属于
    /// 身份构成的括号保留。登记时按此式预裁,值即成品。
    /// 逐条取证(hanxi catalog.go 行号):airsnip :21 → "托管 1 MB 原生截图标注工具
    /// AirSnip";flclash :165 → "收纳 Clash 系代理客户端 FlClash";frpc :177 →
    /// 全句无分隔符直录;nanazip :321 → 全句直录;openidea :333 →
    /// "收纳 OpenIDEA(Rust 内核、IntelliJ 风格 IDE)"(括号是身份,留);
    /// rufus :477 → "托管 USB 启动盘制作工具 Rufus"(「：」后是子功能列举,按口径丢弃);
    /// bcu :33 → "收纳批量卸载工具 Bulk Crap Uninstaller"(同口径,「：」后丢弃);
    /// ccswitch :57 → "收纳 Claude Code / Codex 多供应商切换工具 CC Switch"(同口径;
    /// 斜杠是原句里的并列,不是分隔符,保留);
    /// mangodisk :273 → "MangoDisk 原版 GUI"(同口径,「：」后是子功能列举,丢弃 ——
    /// 裁完只剩六字,短不是错:判据是"逐字取自原句首段",不是"字数下限");
    /// termora :573 / windterm :633 → "托管 Termora SSH/Sftp 终端" /
    /// "托管 WindTerm SSH/Sftp/Shell/Telnet/Serial 终端"(「：」后丢弃;协议并列是身份,留);
    /// quicklook :429 → "开源空格秒预览工具 QuickLook"(「：」后是子功能列举,丢弃);
    /// piik :381 → "托管 headless 屏幕分享服务器 Piik"(「：」后丢弃;
    /// 注意原句里**有两个「：」**,口径取**最先出现的那一个**,括号内那个不参与);
    /// translucenttb :585 → "收纳任务栏透明工具 TranslucentTB"(「：」后丢弃);
    /// papertodo :345 → "托管桌面便签 PaperTodo"(「：」后是子功能列举,丢弃;
    /// 分组取 catalog.go:346 `efficiency` —— 这是该组**首家**,此前空组);
    /// sysinfo :549 → "本机软硬件静态档案一览"(「：」后丢弃,**尾部括号整段丢弃** ——
    /// 那句"（纯只读采集）"是括号附注;裁完是 11 个汉字的纯中文串,天生没有 ASCII 空格,
    /// 所以下面那条形态闸放宽成"含空格 **或** ≥8 字"取或,见该处注释)。
    pub description: &'static str,
}

// Serialize 手写而非 derive:C13/N9 要在下发 JSON 里多带一枚计算键
// `icon = icon_track(id)`(三轨口径,见下),而 **不许**把字段补进各模块
// spec.rs 的 ENTRY 字面量(装配根文件由主会话收口,在册每家 +1 行会撞车:
// 现为二十三处 —— airsnip/bcu/ccswitch/flclash/frpc/mangodisk/nanazip/openidea/quicklook/rufus/termora/windterm/piik/translucenttb/papertodo/sysinfo/portkill。
// 表住在 registry = 单源仍在目录侧;新增结构字段时 Wire 必须同步补键
// (漏键 = 目录消费方拿到没有 icon 的旧形制,回归闸 catalog-serializes-icon 钉住)。
impl serde::Serialize for CatalogEntry {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        #[derive(serde::Serialize)]
        struct Wire<'a> {
            id: &'a str,
            name_cn: &'a str,
            kind: &'a KindTag,
            wave: u8,
            aliases: &'a [&'a str],
            hidden: bool,
            category: &'a str,
            /// D32 悬停文案单源(与结构字段同值直发,不二次加工)
            description: &'a str,
            icon: &'static str,
        }
        Wire {
            id: self.id,
            name_cn: self.name_cn,
            kind: &self.kind,
            wave: self.wave,
            aliases: self.aliases,
            hidden: self.hidden,
            category: self.category,
            description: self.description,
            icon: icon_track(self.id),
        }
        .serialize(s)
    }
}

// ── N8 分组单源(D30'):六组键/中文题/顺序逐字对齐 hanxi
//    `frontend/src/constants/navigation.ts:15-21`(GROUP_META;键集与
//    `category` 词表本就同文,UI-NAV §8.2-1 实测)。落点选 registry.rs 而非
//    新文件:组表是目录侧呈现元数据的同一族(ARCHITECTURE §2 doc_facts 单源),
//    开第二个模块侧文件会让「模块归哪组」出现两处登记。 ──
/// 一个导航分组(侧栏组头)的呈现档。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GroupMeta {
    pub key: &'static str,
    pub title: &'static str,
    /// 一句话范畴(hanxi GROUP_META.desc;hover 组头时可选消费)
    pub desc: &'static str,
    /// hanxi 矢量图柄名(i: 轨裸名;「名 → path」表已收编六枚,现住在
    /// `button.slint::GroupGlyphs` —— 2026-12-06 从 navrail 搬过去,因为查找规则
    /// 只该有一份而消费方有两个:侧栏 RailRow 与首页 module-card,合看
    /// `button.slint::IconLookup`)。装配根放行名单 `host_view::ICON_ATLAS`
    /// **已登记这六个名**(globe/cpu/layout/check-square/film/code),所以组头出真图;
    /// 逐名判据在 `host_view::icon_tracks_resolve_and_never_blank` 与
    /// `ui_navigation::group_glyph_scenarios`。
    pub icon: &'static str,
    pub order: u8,
}

/// 六组固定表,**顺序即侧栏组序**(hanxi GROUP_META.order 1..6 原序)。
pub const GROUP_META: &[GroupMeta] = &[
    GroupMeta {
        key: "network",
        title: "网络与传输",
        desc: "隧道 · 扫描 · 代理 · 远控",
        icon: "globe",
        order: 1,
    },
    GroupMeta {
        key: "system",
        title: "系统管理",
        desc: "端口 · 清理 · 监控 · 系统盘",
        icon: "cpu",
        order: 2,
    },
    GroupMeta {
        key: "desktop",
        title: "桌面增强",
        desc: "标注 · 解压 · 音量 · 快捷工具",
        icon: "layout",
        order: 3,
    },
    GroupMeta {
        key: "efficiency",
        title: "效率办公",
        desc: "备忘 · 搜索 · 截图 · 待办",
        icon: "check-square",
        order: 4,
    },
    GroupMeta {
        key: "media",
        title: "媒体影音",
        desc: "录屏 · 压图 · 下载",
        icon: "film",
        order: 5,
    },
    GroupMeta {
        key: "developer",
        title: "开发者工具",
        desc: "编辑器 · 模型切换 · Agent · WSL",
        icon: "code",
        order: 6,
    },
];

/// 「其它」伪组键:未登记 category 的兜底 + hidden 模块的收口
/// (D30 更正:hidden 不再只靠搜索穿透;hanxi navGrouping.ts:23,57-60 同族判据)。
pub const GROUP_OTHER: &str = "other";
pub const GROUP_OTHER_TITLE: &str = "其它";

/// category → 规范组键。六词表外的任何值(含空)→ `other` 兜底,
/// **只进二级、不占六个栏位**(hanxi navGrouping.ts 判据,百工同款防漂)。
pub fn group_key(category: &str) -> &'static str {
    GROUP_META
        .iter()
        .find(|g| g.key == category)
        .map(|g| g.key)
        .unwrap_or(GROUP_OTHER)
}

/// 组键 → 中文题(other 有固定题;未知键回 other 档,与 group_key 同一判据链)。
pub fn group_title(key: &str) -> &'static str {
    GROUP_META
        .iter()
        .find(|g| g.key == key)
        .map(|g| g.title)
        .unwrap_or(GROUP_OTHER_TITLE)
}

// ── N9 图标三轨口径(D31 原文:DECISIONS.md §9;hanxi navigation.ts:256 注释口径逐字继承) ──
//   `app:<id>`       入库 PNG 轨:像素编译期内嵌、随发布物分发。
//   `i:<name>`       矢量在册轨:随 UI 编译的 path 表。
//   `rt:<id>|<fb>`   运行期本机提取轨:只读机主已装官方 exe,结果仅存进程内存、不落盘。
// **必须继承的许可红线(D31 原文)**:
//   · rammap / recordly / openidea 三家的厂商图标**永不入库、不随发布物分发**
//     (hanxi docs/THIRD_PARTY_NOTICES.md「运行期本机提取」节 +
//      runtimeicon_service.go:6-9 原注);百工此轮**不实现** rt: 提取轨,
//     按其声明的 `|<fb>` 回落档出货(接口形状已在:值带 rt: 前缀,解析留位)。
//   · heukms 上游无 LICENSE 且主程序名带商标 → **刻意没有 app: 轨**(hanxi
//     navigation.ts:296-298 原注),接入时同样回落 generic 徽标,绝不伪造「像」的图。
//   · 入库四张(frpc/airsnip/flclash/nanazip)= hanxi 已随其发布物分发的官方图标
//     同轨取材(许可口径照抄 hanxi;源文件 `internal/app/appicons/*.png`,
//     48–64px,`file` 实测 frpc 48×48 / airsnip 64×64 / flclash 64×64 / nanazip 64×64)。
/// 已登记模块的三轨值;未登记 id 回 `i:box`(= hanxi FALLBACK_MODULE_ICON 同档)。
pub fn icon_track(id: &str) -> &'static str {
    // 值对表:hanxi frontend/src/constants/navigation.ts MODULE_PRESENTATION
    // (frpc :258 / airsnip :271 / nanazip :272 / flclash :275 / openidea :269)。
    // app: 的 <id> 即入库 PNG 档名(ui_lib/slint/assets/apps/<id>.png,
    // 编译期内嵌见该目录的 app-icons 表);红线三家与 heukms 永不进 app: 臂。
    match id {
        "frpc" => "app:frpc",
        "airsnip" => "app:airsnip",
        "flclash" => "app:flclash",
        "nanazip" => "app:nanazip",
        // 红线三族之一:rt: 轨,**永不入库**;`|` 后是提取不可用时的声明回落矢量
        "openidea" => "rt:openidea|i:code",
        // recordly 同走运行期提取轨(hanxi `module.go:60` Nav Icon 逐字):厂商图标按 D31
        // **永不入库**,本机装了就从 PE 取像素;`video` 不在矢量池与放行名单 ⇒ 提取不可用
        // 时解析落 generic box(与 openidea 的 `i:code` 不同,那一枚在册,这一枚今天不骗人)
        "recordly" => "rt:recordly|i:video",
        // 自建轨道首家:两证同词(hanxi module.go:48 与 navigation.ts:310 都是 `i:cpu`),
        // `cpu` 已在矢量在册名单内 ⇒ 零 UI 改动就能出真图(不是"缺图回 box"那种静默兜底)。
        "sysinfo" => "i:cpu",
        // 自建轨道第六家:两证同词(hanxi `wsl/module.go:43` 与 `navigation.ts:313` 都是
        // `i:terminal`);矢量名 2026-12-07 收编进 BtnGlyph/ICON_ATLAS ⇒ 出真图而不是回落 box
        "wsl" => "i:terminal",
        // 自建轨道第七家:hanxi `portscan/module.go:67` 的 Nav Icon = `i:search`,
        // `search` 既在矢量池(button.slint)也在装配根放行名单(ICON_ATLAS)⇒ **无字形缺口**
        "portscan" => "i:search",
        _ => "i:box",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum KindTag {
    /// 托管三件套引擎
    Hosted,
    /// 自建模块
    Native,
    /// 服务型骨架(piik/douzy)
    Service,
}

/// inventory 注册单元:由各模块 `register_module!` 编译期投送。
pub struct Registration {
    pub entry: CatalogEntry,
    pub ctor: fn() -> Box<dyn Module>,
}

inventory::collect!(Registration);

/// 编译期收集的模块注册表(55 份手写注册表塌缩成一次迭代)。
#[derive(Default)]
pub struct Registry {
    by_id: BTreeMap<&'static str, &'static Registration>,
}

impl Registry {
    pub fn from_inventory() -> Self {
        let mut by_id = BTreeMap::new();
        for reg in inventory::iter::<Registration> {
            by_id.insert(reg.entry.id, reg);
        }
        Self { by_id }
    }

    pub fn get(&self, id: &str) -> Option<Box<dyn Module>> {
        self.by_id.get(id).map(|r| (r.ctor)())
    }

    /// 全目录(UI Catalog 命令数据源;hidden 过滤在 UI 层做,搜索可穿透)。
    pub fn catalog(&self) -> Vec<&'static CatalogEntry> {
        self.by_id.values().map(|r| &r.entry).collect()
    }

    pub fn len(&self) -> usize {
        self.by_id.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_id.is_empty()
    }
}

/// 模块侧宏:登记 spec + 构造器(模块目录唯一需要的"注册"仪式)。
#[macro_export]
macro_rules! register_module {
    ($entry:expr, $ty:ty) => {
        inventory::submit! {
            $crate::registry::Registration {
                entry: $entry,
                ctor: || Box::new(<$ty>::default()),
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **C13-N8 分组单源闸**:六组键集/中文题/顺序逐字钉住
    /// (hanxi `frontend/src/constants/navigation.ts:16-21` GROUP_META 实测值)。
    /// 钉住的失败模式:有人往表里塞第七组、改题、或把 order 排错 —— 组序是机主
    /// 肉眼可辨的呈现事实,漂了没有任何闸会响,只能靠这张断言。
    #[test]
    fn group_meta_pins_hanxi_six_groups() {
        let keys: Vec<&str> = GROUP_META.iter().map(|g| g.key).collect();
        assert_eq!(
            keys,
            vec![
                "network",
                "system",
                "desktop",
                "efficiency",
                "media",
                "developer"
            ]
        );
        let titles: Vec<&str> = GROUP_META.iter().map(|g| g.title).collect();
        assert_eq!(
            titles,
            vec![
                "网络与传输",
                "系统管理",
                "桌面增强",
                "效率办公",
                "媒体影音",
                "开发者工具"
            ]
        );
        for (i, g) in GROUP_META.iter().enumerate() {
            assert_eq!(g.order, (i + 1) as u8, "组序即栏序,不许重排");
            assert!(!g.desc.is_empty());
        }
        // category 词表六值必须全被认领(登记进侧栏的每个取值都有家)
        for c in keys.clone() {
            assert_eq!(group_key(c), c, "词表值 {c} 必须映射回自身");
        }
        // 未知/空 category → other 兜底:只进二级、不占六个栏位
        assert_eq!(group_key("bogus"), GROUP_OTHER);
        assert_eq!(group_key(""), GROUP_OTHER);
        assert_eq!(group_title(GROUP_OTHER), GROUP_OTHER_TITLE);
    }

    /// **C13-N9 图标三轨口径闸**(D31 许可红线的代码侧化身):
    /// ① 登记值逐字对 hanxi MODULE_PRESENTATION(frpc :258 / airsnip :271 /
    ///    nanazip :272 / flclash :275 / openidea :269);
    /// ② **红线三族永不出现 `app:` 入库轨**:openidea 必须登记为 `rt:` 且带
    ///    `|` 回落档(rammap/recordly 未注册百工,接入时同判据);
    /// ③ heukms 接入时也不许拿 app: 真图标(navigation.ts:296-298 原注:
    ///    上游无 LICENSE + 商标名,刻意回落 generic);
    /// ④ 任何 id 的取值非空且前缀 ∈ {app:, i:, rt:} —— 「缺图就空白」静默
    ///    不存在的口径起点。
    #[test]
    fn icon_track_three_rails_and_license_lines() {
        assert_eq!(icon_track("frpc"), "app:frpc");
        assert_eq!(icon_track("airsnip"), "app:airsnip");
        assert_eq!(icon_track("flclash"), "app:flclash");
        assert_eq!(icon_track("nanazip"), "app:nanazip");
        assert_eq!(icon_track("openidea"), "rt:openidea|i:code");
        // wsl 走矢量轨(两证:hanxi `wsl/module.go:43` + `navigation.ts:313` 同词)。
        // 这条钉住的失败模式:装配根 UI 侧把 `terminal` 名收编了又删了,或 registry 改了名
        // 而 UI 表没跟上 ⇒ 屏上悄悄回落成通用盒(档案 #17 的"看着没坏其实就是没接线")。
        assert_eq!(icon_track("wsl"), "i:terminal");
        assert_eq!(icon_track("heukms"), "i:box");
        assert_eq!(icon_track("nope"), "i:box");
        // ②③:红线名单逐家钉死(谁哪天手滑给它们登记 app: 轨,这条当场红)
        for redline in ["openidea", "rammap", "recordly", "heukms"] {
            assert!(
                !icon_track(redline).starts_with("app:"),
                "{redline} 的厂商图标按 D31 永不入库"
            );
        }
        assert!(
            icon_track("openidea").contains('|'),
            "rt: 轨必须带声明回落档"
        );
        // ④:取值域(未知 id 也必须在轨上,不给空串)
        for id in ["frpc", "openidea", "heukms", "nope", ""] {
            let t = icon_track(id);
            assert!(!t.is_empty());
            assert!(
                t.starts_with("app:") || t.starts_with("i:") || t.starts_with("rt:"),
                "{id} 的图标口径越轨: {t}"
            );
        }
    }

    /// **C13-N9 下发面闸**:目录 JSON 必须带 icon 键(= icon_track 同值)。
    /// 钉住的失败模式:Serialize 的 Wire 镜像表漏键 —— 消费方静默拿到旧形制,
    /// 屏幕上就是「没接线」的样子却没有一处报错(档案 #17 的谎报形状)。
    #[test]
    fn catalog_serializes_icon() {
        let reg = Registry::from_inventory();
        let json = serde_json::to_value(reg.catalog()).unwrap();
        let arr = json.as_array().unwrap();
        assert_eq!(arr.len(), 30);
        for e in arr {
            let id = e["id"].as_str().unwrap();
            assert_eq!(
                e["icon"].as_str(),
                Some(icon_track(id)),
                "目录下发必须带 icon 键且与单源同值"
            );
            // D32:悬停说明随目录同发(泵写 NavItem.description 的数据源;
            // 键在而值与单源不等 = Wire 表漂移,这条与 icon 键一起钉)
            let want = reg
                .catalog()
                .into_iter()
                .find(|c| c.id == id)
                .expect("目录 JSON 与 registry 条目对不上");
            assert_eq!(
                e["description"].as_str(),
                Some(want.description),
                "目录下发必须带 description 键且与单源同值"
            );
        }
    }

    /// **C13-N10/D32 闸③:description 单源非空 + 与 hanxi 一致抽样**。
    /// 在册五模块逐条钉到 hanxi `internal/app/catalog.go` 原句按 registry 注释
    /// 口径预裁的成品(取证行号写在字段 doc):airsnip :21 / flclash :165 /
    /// frpc :177 / nanazip :321 / openidea :333。断言的是**整句相等** ——
    /// 有人把口径挪去 UI 散截、或文案漂成组题/名称,这条当场红。
    #[test]
    fn description_single_source_sampled_against_hanxi() {
        let reg = Registry::from_inventory();
        let desc = |id: &str| -> &'static str {
            reg.catalog()
                .into_iter()
                .find(|e| e.id == id)
                .unwrap_or_else(|| panic!("{id} 不在目录"))
                .description
        };
        // 抽样三条带行号取证(hanxi catalog.go 行号见注释)+ 其余两条全等
        assert_eq!(desc("airsnip"), "托管 1 MB 原生截图标注工具 AirSnip"); // catalog.go:21
        assert_eq!(desc("flclash"), "收纳 Clash 系代理客户端 FlClash"); // catalog.go:165
        assert_eq!(
            desc("openidea"),
            "收纳 OpenIDEA（Rust 内核、IntelliJ 风格 IDE）"
        ); // catalog.go:333
        assert_eq!(desc("frpc"), "管理 frp 内网穿透项目、多实例进程与本地版本"); // catalog.go:177
        assert_eq!(
            desc("nanazip"),
            "安装、升级和卸载 NanaZip 官方 stable MSIX 完整版"
        ); // catalog.go:321
        assert_eq!(desc("rufus"), "托管 USB 启动盘制作工具 Rufus"); // catalog.go:477
        assert_eq!(desc("bcu"), "收纳批量卸载工具 Bulk Crap Uninstaller"); // catalog.go:33
        assert_eq!(
            desc("ccswitch"),
            "收纳 Claude Code / Codex 多供应商切换工具 CC Switch"
        ); // catalog.go:57
           // mangodisk 是"说明不许复读名称"这条闸的**活靶子**:上游原句裁到「：」只剩
           // "MangoDisk 原版 GUI",与 name_cn("MangoDisk")高度相似但不相等 ⇒ `!= name_cn`
           // 挡不住冒充。额外钉一条形态判据:说明必须含空格(至少说清"是什么的一行")。
           // 判据是**形态**不是字数 —— 短而完整合法,拿名称/组题充当不合法。
        assert_eq!(desc("mangodisk"), "MangoDisk 原版 GUI"); // catalog.go:273
                                                             // SSH 终端族两家:原句「：」后是子功能列举,按口径丢弃;`Sftp/Shell/Telnet/Serial` 是
                                                             // 身份构成(说清支持哪些协议),不是可裁的附注 ⇒ 整段保留。
        assert_eq!(desc("termora"), "托管 Termora SSH/Sftp 终端"); // catalog.go:573
        assert_eq!(
            desc("windterm"),
            "托管 WindTerm SSH/Sftp/Shell/Telnet/Serial 终端"
        ); // catalog.go:633
        assert_eq!(desc("quicklook"), "开源空格秒预览工具 QuickLook"); // catalog.go:429
        assert_eq!(desc("piik"), "托管 headless 屏幕分享服务器 Piik"); // catalog.go:381
        assert_eq!(desc("translucenttb"), "收纳任务栏透明工具 TranslucentTB"); // catalog.go:585
        assert_eq!(desc("papertodo"), "托管桌面便签 PaperTodo"); // catalog.go:345
        assert_eq!(desc("sysinfo"), "本机软硬件静态档案一览"); // catalog.go:549
                                                               // portkill 是**登记在案的裁剪偏离**:hanxi 原句「按端口定位占用进程，复核后安全结束」
                                                               // (catalog.go:393)没有「。/；/：」可裁,而「，」后那半句是**执行档**子句 —— 本批只交查询档,
                                                               // 照抄原句就等于宣称"能安全结束进程"。执行面零声明高于裁剪口径,故成品串自造、
                                                               // 原句保留在 `portkill/spec.rs:187 DECL.description_full`(偏离的成文处在该文件头注)。
        assert_eq!(desc("portkill"), "按端口定位占用进程 —— 查询档只读"); // catalog.go:393 的偏离,理由见上
                                                                          // piclite 按「：」裁剪口径取首句(原句「…PicLite 图轻：MSI 托管安装、JobObject 启停与窗口唤起」,
                                                                          // 冒号后是子功能列举 ⇒ 丢弃);斜杠是原句里的并列,不是分隔符 ⇒ 保留。
        assert_eq!(desc("piclite"), "本地优先图片/GIF 压缩工具 PicLite 图轻"); // catalog.go:369
                                                                               // **登记在案的取材口径偏离**(crossdesk 是第一家 hanxi 零命中的托管标的):
                                                                               // D32 的"逐字取自 hanxi catalog.go"在这里没有对象可取 ⇒ 改取上游 GitHub repo 的 `description`
                                                                               // 中文原句(取证:`curl -s https://api.github.com/repos/kunkundi/crossdesk | jq .description`)。
                                                                               // 这不是放宽"不许自造":句子仍是**别人写的原句**,只是来源从旧仓换成上游。
        assert_eq!(
            desc("crossdesk"),
            "一款支持 Web 客户端访问的轻量级跨平台远程桌面软件"
        );
        // wifi 按「：」口径裁完正好是 hanxi 原句的前半(`catalog.go` 的 Description 没有冒号后附注)
        assert_eq!(desc("wifi"), "查看本机已保存的 Wi-Fi 网络明文密码");
        // envcheck 是**登记在案的裁剪偏离**(同 portkill 先例):hanxi 原句把"装/升/卸"写进同一句,
        // 而机主只批了检测半边 ⇒ 整段写动作子句必须丢,照抄就等于宣称"这里能装能卸"。
        assert_eq!(
            desc("envcheck"),
            "检测本机开发工具链（含 git 全局配置脱敏查看），查询官网版本"
        );
        // lan 无「。/；/：」可裁 ⇒ **整句照录**(catalog.go:249),不是偏离,登记在此以免被误读成漏裁
        assert_eq!(desc("lan"), "扫描局域网在线设备、备注设备信息并快速复制 IP");
        // publicip 是登记在案的裁剪偏离:原句在 `publicip/spec.rs` 的 DECL.description_full,
        // 成品串取到首个分隔为止并保留"逐源报告不合并"这一句 —— 那一句是本家的红线,不许被裁掉
        assert_eq!(
            desc("publicip"),
            "查看公网 IPv4/IPv6 —— 多源出口诊断，逐源报告不合并"
        );
        // wsl 是**登记在案的裁剪偏离**(同 envcheck/portkill 先例):hanxi 原句(`catalog.go:645`)把
        // 就绪体检、GitHub 通道诊断、官方版本管理、发行版控制台（六操作+克隆/导入/取证/wsl.conf/
        // 瘦身）、端口转发与 USB 写进同一句,而机主只批了**首片 = 列表 + 启停** ⇒ 照抄就等于宣称
        // 这些都在;成品串取「：」前段 + 一条**范围注**,注本身必须留在句子里(判据在此)。
        assert_eq!(
            desc("wsl"),
            "Windows Subsystem for Linux —— 本家仅列表与启停(首片)"
        );
        // bili23 按「：」裁到首段(catalog.go:45):其后「版本管理、JobObject 托管启停与窗口唤起」
        // 是机制列举 ⇒ 整段丢弃(rufus/piik/recordly 同口径)。**这条裁剪还挡一件事**:
        // 百工不内嵌下载、不代做下载,照抄整句会被读成"这里能下视频"
        assert_eq!(desc("bili23"), "收纳开源 B 站视频下载器 Bili23 Downloader");
        // markeron 按「：」裁到首段(catalog.go:285 原句「收纳屏幕标注工具 MarkerOn：…」):
        // 其后是子功能列举 ⇒ 整段丢弃。**这条裁剪在这里还有一层作用**:原句后半带
        // "标注开关/快捷键"一类动作面,而本家那颗钮今天 Unwired ⇒ 照抄就等于宣称屏上能切
        assert_eq!(desc("markeron"), "收纳屏幕标注工具 MarkerOn");
        // heukms 按「：」裁到前段(catalog.go:213 原句「托管 HEU KMS 激活工具：从 GitHub Releases 下载
        // RAR5（官方摘要校验 + 纯 Go 解包）、…」):其后是机制列举 ⇒ 整段丢弃。
        // **这条裁剪在本家又多挡一件事**:被裁掉那半句含"纯 Go 解包",那是 hanxi 的实现事实——
        // 百工引擎今天没有 RAR5 解包器(D65 待裁),照抄整句就等于替一条不通的远程链背书。
        // 与 module.go:56 的 Info().Description 逐字相同(两处同源,不分叉)。
        assert_eq!(desc("heukms"), "托管 HEU KMS 激活工具");
        // guoheview 按「：」裁到前段(catalog.go:201 长句里只有**一个**分隔符 = 首个「：」,
        // 其后「官方发布接口版本管理、JobObject 托管启停与窗口唤起」是子功能列举 ⇒ 整段丢弃;
        // 与 module.go:56 的 Info().Description 逐字相同 ⇒ 两处同源不分叉。被裁掉那半句恰好含
        // "托管启停",而本家远程列表今天还接不通(ENGINE_GAPS 1/2)——口径又一次替未接线的功能挡了悬停谎报
        assert_eq!(desc("guoheview"), "果核看图 GuoheView 极速 RAW 图片查看器");
        // recordly 按「：」裁到前段(catalog.go:465):其后「双通道版本管理、NSIS 静默安装、
        // JobObject 启停与窗口唤起」是子功能列举,整段丢弃(rufus/piik 同口径)
        assert_eq!(desc("recordly"), "托管开源录屏工具 Recordly");
        // portscan **整句照录**(catalog.go:405):全句没有「。/；/：」可裁,句中括号是限定语
        // ("不含 Nmap")不是尾部附注 ⇒ 裁了就等于把"不含 Nmap"这条边界抹掉。裁剪口径逐条
        // 对过,登记**无偏离**(口径本体见本文件 :33-51)
        assert_eq!(
            desc("portscan"),
            "高并发多端口扫描与自研轻量 Banner / HTTP 服务指纹（不含 Nmap），另含代理连通性测试"
        );
        for e in reg.catalog() {
            // 形态闸(挡"拿名称/组题冒充一行"):mangodisk 那类裁完只剩六字,`!= name_cn` 挡不住,
            // 所以钉形态。**2026-12-07 取或放宽一次**:纯中文成品串按 D32 口径裁完没有 ASCII 空格
            // (sysinfo = 「本机软硬件静态档案一览」),而"≥8 字"同样说清了一件事 ⇒
            // 判据是"含空格 **或** ≥8 字",两种语言都能表达,不放松反冒充当子。
            assert!(
                e.description.contains(' ') || e.description.chars().count() >= 8,
                "{} 的说明既无空格也不满八字 = 拿名称/组题冒充一行的概率极高:{})",
                e.id,
                e.description
            );
        }
        // 在册即非空,且**不等于**名称或组题(拿合成句/名字冒充说明 = 这条钉死)
        for e in reg.catalog() {
            assert!(
                !e.description.is_empty(),
                "{} description 空 = 悬停空壳",
                e.id
            );
            assert_ne!(e.description, e.name_cn, "{} 说明不许复读名称", e.id);
            assert_ne!(
                e.description,
                group_title(group_key(e.category)),
                "{} 说明不许冒充组题",
                e.id
            );
        }
    }

    #[test]
    fn inventory_collects_skeleton_modules() {
        let reg = Registry::from_inventory();
        // 十七个已注册样例必须都在(nanazip = 包渠道形态首家,2026-12-04 只读半步进编译;
        // rufus = 裸 EXE 交付形态首家,D52 批 B 2026-12-06;bcu = 双层锚点首家,同日同批;
        // ccswitch = 便携 zip + 阈值空闲档首家,同日同批;mangodisk = 裸 EXE 逐版改名 + 三枚三哈希首家;
        // termora/windterm = SSH 终端族两家(凭据红线 + 包装层命名差异,同日同批);
        // sysinfo = **自建轨道第一家**(kind=Native、无 Spec、无进程面,D57a ①) ——
        // 它进册后目录条数与 lib.rs 的 `pub mod` 数必须同涨,两边不同数就是档案 #2。
        for id in [
            "openidea",
            "frpc",
            "airsnip",
            "flclash",
            "nanazip",
            "rufus",
            "bcu",
            "ccswitch",
            "mangodisk",
            "quicklook",
            "piik",
            "translucenttb",
            "papertodo",
            "termora",
            "windterm",
            "sysinfo",
            "portkill",
            "piclite",
            "crossdesk",
            "wifi",
            "envcheck",
            "lan",
            "publicip",
            "wsl",
            "portscan",
            "recordly",
            "guoheview",
            "markeron",
            "bili23",
            "heukms",
        ] {
            assert!(reg.get(id).is_some(), "module {id} 未注册");
        }
        assert_eq!(reg.len(), 30);
    }
}
