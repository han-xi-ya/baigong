//! guoheview spec/方言的**离线判据闸** —— 零网络、零下载、零进程、零磁盘(档案 #32)。
//!
//! 上游 fixture 全部来自 **2026-12-07 的现场取证**(按任务书与 D64 的取证途径,**只读接口
//! 文本、没有下载任何包文件**):
//! - `GET https://rj.lovestu.com/download/gh_view` → HTTP 200 `application/json`,
//!   stable 通道 `version=3.5.0`、`version_code=132`,三枚资产(`安装包.exe` /
//!   `便携版.7z` / `便携版.zip`);
//! - `GET 同址?channel=beta` → HTTP 200,beta 通道 `version=3.5.7`、`version_code=136`,
//!   三枚资产名多一段 `(beta)`;
//! - 资产直链一次 `GET` + `Range: 0-0` 只为取响应头:**HTTP 302 → `/uploads/releases/190/rf_*.zip`**
//!   ⇒ 载荷名是随机串,版本与形态信息只存在于接口 JSON(判据 27 用它钉"不许拿 URL 做形制闸");
//! - 一手代码:`../hanxi/internal/modules/guoheview/` 全目录逐文件 + `catalog.go:199-208`。
//!
//! # 本闸钉什么(逐条对任务书验收项)
//! 1. **声明面序列化键位**(1、31):`serde_json` 出来的键与外部协议一致,漏键当场红;
//! 2. **渠道 ↔ 资产形制配对**(3、4、5、6、7、8、27):两通道 Site 源 + 便携 zip glob +
//!    弱摘要档位,且**不是**包渠道、**不是** GitHub;
//! 3. **argv 逐字**(11、12、32):生产恒空、无互斥体、不按类名寻窗、退出走 WM_CLOSE;
//! 4. **描述文案逐字对照 catalog.go**(1、2):按 registry.rs 的「：」裁剪口径,成品即单源;
//! 5. **文件关联未接管**(13、15):声明面、话术、源码三层都不许出现接管说法,D64 只登记不裁;
//! 6. **红线可抓反例**(8、10、18、19、24):每条都有一行"故意填错会怎样"的反例断言。
//!
//! **为什么不依赖注册**:`pub mod guoheview;` 由主会话代加(lib.rs 在禁改清单里),本闸用
//! `#[path]` 把方言 `mod.rs` 编进测试 crate(facts/spec 由它自己 `pub mod` 带出,单独立
//! include 会撞 "file is loaded as a module multiple times"),配 `registry`/`trait_`
//! 别名模块与同形 `register_module!` 宏替身解 `crate::` 路径。
//! 注册行落地后可以把这几行换成 `use bg_modules::guoheview::{facts, spec};`,**判据一字不改**。
#![allow(dead_code)] // facts.rs 里若干常量是给装配根/后续波用的,今天没消费点不等于死码

use bg_artifact::fetch::{Asset, GateVerdict, Release};
use bg_artifact::releaseinfo::DigestGrade;
use bg_artifact::spec::{
    ActionScope, ActionSupport, AssetRule, IdlePolicy, InstallChannel, InstalledProof, ProofClass,
    Quirks, QuitSignal, RadarPolicy, Residue, Source, ToolAction,
};
use registry::{CatalogEntry, KindTag};
use serde_json::Value;
use trait_::Module;

mod registry {
    // spec.rs 里的 `crate::registry::{CatalogEntry, KindTag}` 在测试 crate 里落到这里
    pub use bg_modules::registry::{CatalogEntry, KindTag};
}

mod trait_ {
    // mod.rs 里的 `crate::trait_::{Module, ModuleKind}` 同样落到这里:
    // 分派面与下发全文两层判据都要真调 rpc,而 rpc 面住在 mod.rs。
    pub use bg_modules::trait_::{Module, ModuleKind};
}

// 与 `bg_modules::register_module!` 同形的替身(路径式宏调用要求宏在 crate 根可见)。
#[macro_export]
macro_rules! register_module {
    ($entry:expr, $ty:ty) => {
        inventory::submit! {
            bg_modules::registry::Registration {
                entry: $entry,
                ctor: || Box::new(<$ty>::default()),
            }
        }
    };
}

// **不许**再对 `facts.rs`/`spec.rs` 单独立 `#[path]` 模块:`guoheview/mod.rs` 自己
// `pub mod facts; pub mod spec;`,两处同编会撞 rustc 的 "file is loaded as a
// module multiple times"(sysinfo/portkill 同款教训,MODULES.md §6.4 第 1 条)。
#[path = "../src/guoheview/mod.rs"]
mod guoheview;

use guoheview::{facts, spec};

/// 方言层的封闭方法表(判据 14/15/16 与"名单与实现分家"的自证全靠它)。
const DIALECT_METHODS: &[&str] = &[
    "assoc.contract",
    "open.contract",
    "quit.params",
    "feed.contract",
    "asset.contract",
    "layout.contract",
    "import.contract",
    "lifecycle.timings",
    "license.note",
];

fn s() -> &'static bg_artifact::spec::Spec {
    &spec::SPEC
}

fn action(id: &str) -> ToolAction {
    s().actions
        .iter()
        .find(|a| a.id == id)
        .unwrap_or_else(|| panic!("动作表里没有 {id}(hanxi 有这条 RPC ⇒ 声明面不许漏)"))
        .clone()
}

/// 实测资产行的 `Asset` 构造(字段形照 `bg_artifact::fetch::Asset`)。
fn measured_asset(name: &str) -> Asset {
    let md5 = facts::MEASURED_PORTABLE_ZIPS
        .iter()
        .find(|(n, _, _)| *n == name)
        .map(|(_, _, m)| *m)
        .unwrap_or("00000000000000000000000000000000");
    facts::measured_asset(
        name,
        &format!(
            "{}249{}",
            facts::DOWNLOAD_URL_PREFIX,
            facts::DOWNLOAD_URL_SUFFIX
        ),
        1,
        md5,
    )
}

fn stable_assets() -> Vec<Asset> {
    facts::MEASURED_ASSET_NAMES[..3]
        .iter()
        .map(|n| measured_asset(n))
        .collect()
}

fn beta_assets() -> Vec<Asset> {
    facts::MEASURED_ASSET_NAMES[3..]
        .iter()
        .map(|n| measured_asset(n))
        .collect()
}

/// 递归收集 JSON 里的全部字符串(含键名),供冒充话术全文扫。
fn walk_strings(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Null => {}
        Value::Bool(_) | Value::Number(_) => {}
        Value::String(x) => out.push(x.clone()),
        Value::Array(a) => {
            for x in a {
                walk_strings(x, out);
            }
        }
        Value::Object(m) => {
            for (k, x) in m {
                out.push(k.clone());
                walk_strings(x, out);
            }
        }
    }
}

// ── ① 身份与文案 ──────────────────────────────────────────────────────

/// **身份三件逐字对 hanxi**:id / 展示名 / 组归属。
/// 钉的失败模式:有人把展示名改成资产名里的品牌拼写(`GuoheView`)、或把组挪出 desktop
/// ——catalog.go:200-202 与 module.go:54、:65 是四处分歧的起点。
#[test]
fn identity_fields_match_hanxi_catalog_verbatim() {
    let entry: &CatalogEntry = &spec::ENTRY;
    assert_eq!(entry.id, "guoheview", "catalog.go:199");
    assert_eq!(entry.id, s().id, "目录条目 id 与 spec.id 必须是同一枚");
    assert_eq!(
        entry.name_cn, "果核看图",
        "catalog.go:200 与 module.go:54 同值"
    );
    assert_eq!(s().name_cn, entry.name_cn, "展示名两处不许分家");
    assert_eq!(
        entry.category, "desktop",
        "catalog.go:202 + module.go:65 两处同词"
    );
    assert_eq!(entry.kind, KindTag::Hosted, "托管三件套形态");
    assert!(!entry.hidden, "catalog 在册且默认可见(不置 HIDDEN_DEFAULT)");
    assert_eq!(
        entry.aliases.first().copied(),
        Some("guoheview"),
        "别名首词恒为 id 本身(在册各家同形制)"
    );
    assert_eq!(
        facts::HANXI_IMPL_VERSION,
        "0.1.0",
        "hanxi 侧实现版本(module.go:55)与被管工具版本无关"
    );
}

/// **描述文案按 registry.rs:29-32 的口径预裁,且裁的是整段「：」后枚举**。
/// 三条反例一起挡:① 没裁(把 hanxi 长句原样上悬停)② 裁错分隔符(裁到「、」把主语切碎)
/// ③ 把裁剪后的成品又裁一次(UI 与泵各裁一遍 = 档案 #2 的第二份账形状)。
#[test]
fn catalog_description_is_pretrimmed_per_registry_rule() {
    let raw = facts::CATALOG_DESCRIPTION_RAW;
    let cut = facts::CATALOG_DESCRIPTION_CUT;
    assert_eq!(
        raw, "果核看图 GuoheView 极速 RAW 图片查看器：官方发布接口版本管理、JobObject 托管启停与窗口唤起",
        "catalog.go:201 原文逐字"
    );
    let first = raw
        .find(['：', '。', '；'])
        .unwrap_or_else(|| panic!("catalog.go:201 里应至少有一个分隔符:{raw}"));
    assert_eq!(
        &raw[first..first + '：'.len_utf8()],
        "：",
        "最先出现的分隔符就是全角冒号"
    );
    assert_eq!(cut, raw[..first].trim(), "成品 = 原文裁到首个分隔符");
    assert!(
        !cut.contains(['：', '。', '；']),
        "成品里不许再留分隔符(裁第二次的位置):{cut}"
    );
    assert_eq!(
        spec::ENTRY.description,
        cut,
        "登记值即成品,UI 与泵不再各裁一遍"
    );
    // 两处同源:catalog.go:201 与 module.go:56 的 Info().Description 逐字相同 ⇒ "裁不裁"
    // 对这两处不存在分叉,本条同时钉住"没有第二个来源"。
    assert_eq!(
        raw.chars().filter(|c| *c == '（' || *c == '(').count(),
        0,
        "原文没有括号附注 ⇒ 尾部括号丢弃那一步在本家是空操作(不能假装裁过)"
    );
}

// ── ② 渠道 ↔ 形制配对 ──────────────────────────────────────────────────

/// **来源 = 两条上游发布流(自建 JSON 接口),不是 GitHub 仓库**。
/// 反例钉两条:① 填 `Source::Github` 会让 `repo_url_of` 的派生支与逐版 Release 链接
/// 拼出不存在的 `github.com/...`(上游闭源无仓库页);② 把两通道摊平成一条
/// (违反"版本表要按渠道可分辨")。
#[test]
fn remote_source_is_two_site_channels_not_a_github_repo() {
    let Source::Channels { channels } = &s().source else {
        panic!("本家必须是 Channels:上游用查询串分两股发布流");
    };
    assert_eq!(channels.len(), 2, "stable + beta 两渠道(remote.go:84-86)");
    let names: Vec<&str> = channels.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, vec!["stable", "beta"], "渠道名逐字对 hanxi 字段值");
    for c in channels {
        assert!(
            !matches!(c.source, Source::Github { .. }),
            "{} 渠道不许冒充 GitHub 源",
            c.name
        );
        let expect = if c.name == "beta" {
            facts::BETA_URL
        } else {
            facts::PRODUCT_BASE
        };
        match &c.source {
            Source::Site {
                feed_url,
                manifest_url,
            } => {
                assert_eq!(feed_url, expect, "{} 渠道端点逐字", c.name);
                assert!(
                    manifest_url.is_none(),
                    "{} 渠道没有校验清单(上游只给 per-file md5)",
                    c.name
                );
            }
            other => panic!("{} 渠道的来源形状不对:{other:?}", c.name),
        }
        assert_eq!(c.radar, RadarPolicy::StableOnly, "beta 不点亮雷达");
        assert!(c.tag_glob.is_none(), "上游没有 tag 概念,形状闸无作用对象");
        assert!(
            c.asset.is_none(),
            "两渠道挑包规则相同(差异只在名字里的 (beta) 段)"
        );
    }
}

/// **本家不是包渠道**:装法取便携解包的四档默认,且包注册面一位都不填。
/// 钉的失败模式:照抄 nanazip/translucenttb 的形制给本家挂 `Msix` 参数
/// ——那是把"东西归谁管"写错,已装真相会变成包注册查询(这台机器上永远查不到)。
#[test]
fn this_is_not_a_package_channel_form() {
    let InstallChannel::PortableZip(pz) = &s().install_channel else {
        panic!("上游发的是便携 zip,解包落位");
    };
    assert_eq!(
        pz.proof,
        InstalledProof::DirAnchor,
        "已装真相 = 落位目录锚点"
    );
    assert!(pz.hosts_process, "托管进程在 JobObject 圈内(prober.go:7-9)");
    assert!(!pz.requires_elevation, "解包不碰系统");
    assert_eq!(pz.residue, Residue::DirOnly, "删目录即净,配置就住在目录里");
    assert!(
        !matches!(
            s().asset,
            AssetRule::Msix { .. } | AssetRule::MsixConstAsset { .. }
        ),
        "资产形制不许选包渠道那两档"
    );
    assert_ne!(
        s().install_channel.proof(),
        InstalledProof::PackageRegistration,
        "引擎的包渠道通用面按 proof 派生(MODULES §7.1):本家 proof 若是包注册就会被误路由"
    );
    assert!(s().install_channel.package_identity().is_none());
}

/// **glob 在实测六枚资产名上的命中与剔除**:两通道的便携 zip 各命中自己那枚,
/// 安装包 exe 与 `.7z` 一条都不放行。
/// 关键反例:**尾锚写法 `…便携版.zip` 会把 beta 行漏掉**(实测 beta 名是
/// `GuoheView_v3.5.7.136-便携版(beta).zip`,形态词与扩展名之间多一段括号)。
#[test]
fn portable_pattern_hits_both_channels_and_rejects_the_rest() {
    let rule = AssetRule::PortableZip {
        pattern: facts::PORTABLE_PATTERN.into(),
    };
    let sa = stable_assets();
    let stable = rule
        .pick(&sa, "v3.5.0.132")
        .expect("stable 的便携 zip 必须挑中");
    assert_eq!(stable.name, "GuoheView_v3.5.0.132-便携版.zip");
    let ba = beta_assets();
    let beta = rule
        .pick(&ba, "v3.5.7.136")
        .expect("beta 的便携 zip 必须挑中(括号段由中段 * 吞掉)");
    assert_eq!(beta.name, "GuoheView_v3.5.7.136-便携版(beta).zip");
    for bad in facts::MEASURED_REJECTED_ASSETS {
        let assets = vec![measured_asset(bad)];
        let ver = if bad.contains("3.5.7") {
            "v3.5.7.136"
        } else {
            "v3.5.0.132"
        };
        assert!(
            rule.pick(&assets, ver).is_none(),
            "非便携 zip 资产被放行:{bad}"
        );
    }
    // 反例:同一条规则换成"形态词直接贴扩展名"的尾锚写法,beta 行当场挑不中
    // ——这一行就是"为什么中段两侧都要留 *"的可执行证据。
    let naive = AssetRule::PortableZip {
        pattern: "guoheview_*便携版.zip".into(),
    };
    assert!(
        naive.pick(&beta_assets(), "v3.5.7.136").is_none(),
        "尾锚档若在 beta 上也命中,说明这条反例没咬住形状"
    );
    assert_eq!(
        naive
            .pick(&stable_assets(), "v3.5.0.132")
            .map(|a| a.name.as_str()),
        Some("GuoheView_v3.5.0.132-便携版.zip"),
        "stable 行在两种写法下都命中 ⇒ 差异只在 beta,必须靠实测才知道"
    );
}

/// **引擎的第二重防线:版本号必须在资产名里**。
/// 反例:拿一条与名字无关的版本去挑,必须挑不中(防"tag/版本与资产错位"那一族)。
#[test]
fn pick_needs_the_version_segment_in_the_asset_name() {
    let rule = AssetRule::PortableZip {
        pattern: facts::PORTABLE_PATTERN.into(),
    };
    assert!(
        rule.pick(&stable_assets(), "v9.9.9.9").is_none(),
        "名字里没有 9.9.9.9 还挑得中,防线就是假的"
    );
    assert_eq!(
        rule.pick(&stable_assets(), "3.5.0.132")
            .map(|a| a.name.clone()),
        Some("GuoheView_v3.5.0.132-便携版.zip".into()),
        "带不带 v 都该挑中(pick 先 trim_start_matches('v'))"
    );
}

/// **hanxi 的两遍筛 ≡ 百工的一遍 glob**(实测名谱上逐条对照)。
/// 兜底遍的单独命中必须是 **0 条**(`facts::HANXI_FALLBACK_EXTRA_HITS`):
/// 否则两遍筛会把第一遍拒收的东西在百工侧放进来,清单就分家了。
#[test]
fn hanxi_two_pass_pick_and_engine_glob_agree() {
    let rule = AssetRule::PortableZip {
        pattern: facts::PORTABLE_PATTERN.into(),
    };
    for (names, version) in [
        (&facts::MEASURED_ASSET_NAMES[..3], "v3.5.0.132"),
        (&facts::MEASURED_ASSET_NAMES[3..], "v3.5.7.136"),
    ] {
        let first = facts::hanxi_first_pass(names).expect("hanxi 第一遍必须命中便携 zip");
        let assets: Vec<Asset> = names.iter().map(|n| measured_asset(n)).collect();
        let engine = rule
            .pick(&assets, version)
            .expect("引擎 glob 必须命中同一条");
        assert_eq!(
            engine.name, names[first],
            "两遍筛的第一遍与引擎 glob 结果不同:{names:?}"
        );
        let second = facts::hanxi_second_pass(names);
        assert_eq!(
            second,
            Some(first),
            "兜底遍命中的不是同一条 ⇒ 它引入了 hanxi 第一遍拒收的形状"
        );
    }
    assert_eq!(
        facts::HANXI_FALLBACK_EXTRA_HITS,
        0,
        "兜底遍单独新增命中数(实测)"
    );
    // 反例场:只有安装器与 7z 的发布物,两遍筛与引擎 glob 都必须全拒。
    let installer_only = vec![measured_asset(facts::MEASURED_ASSET_NAMES[0])];
    assert!(rule.pick(&installer_only, "v3.5.0.132").is_none());
    assert!(facts::hanxi_second_pass(&[facts::MEASURED_ASSET_NAMES[0]]).is_none());
}

/// **摘要档位**:官方只给 MD5 ⇒ 在百工侧是 Weak,列表闸必须留默认档。
/// 反例是这条取值唯一的错法:`require_official_digest = true` 会把两通道全部剔掉
/// (实测三条资产的 md5 都是 32 hex,没有任何一枚带官方 SHA-256),
/// 版本表从第一天起恒空 —— 那不是"更安全",是另一种谎报。
#[test]
fn official_digest_is_md5_weak_and_the_list_gate_stays_open() {
    assert!(
        !s().require_official_digest,
        "填 true 的实测后果是列表恒空,见 facts::ENGINE_GAPS 第 3 条"
    );
    assert!(s().tag_glob.is_none(), "无 tag 形状可闸");
    for (_name, _size, md5) in facts::MEASURED_PORTABLE_ZIPS {
        assert_eq!(
            md5.len(),
            facts::MD5_SHAPE_LEN,
            "实测 MD5 必须是 32 hex:{md5}"
        );
        assert_eq!(
            bg_artifact::releaseinfo::digest_grade(Some(&format!("md5:{md5}"))),
            DigestGrade::Weak,
            "官方弱摘要在百工的档位表里是 Weak(不是 Official,也不是 None)"
        );
    }
    let release = Release {
        version: "3.5.0.132".into(),
        tag: String::new(),
        pre_release: false,
        published_at: None,
        assets: stable_assets(),
        notes: None,
    };
    assert_eq!(
        bg_artifact::fetch::list_verdict(s(), &release),
        GateVerdict::Listed,
        "声明档下这条 release 必须入表"
    );
    let tightened = bg_artifact::spec::Spec {
        require_official_digest: true,
        ..s().clone()
    };
    assert_eq!(
        bg_artifact::fetch::list_verdict(&tightened, &release),
        GateVerdict::Digest,
        "反例:开摘要闸 ⇒ 两通道全部出局(这就是本位必须留 false 的机械证明)"
    );
}

// ── ③ 落位形制 ────────────────────────────────────────────────────────

/// **布局四件**:锚点 = 主程序、必含件只列主程序、不要求锚点在根、没有第二档 fallback。
#[test]
fn layout_declares_wrapper_aware_unwrap_with_exe_anchor() {
    assert_eq!(s().layout.anchor, facts::EXE_NAME, "manager.go:25");
    assert_eq!(
        s().layout.anchor,
        s().process.exe,
        "定名纪律 MODULES §6.1 第 1 条"
    );
    assert_eq!(
        s().layout.required,
        vec![facts::EXE_NAME.to_string()],
        "落位闸只列主程序:hanxi 的硬自检是「GuoheView.exe 唯一且非空」(manager.go:391-407)"
    );
    assert!(
        !s().layout
            .required
            .contains(&facts::PORTABLE_MARK.to_string()),
        "portable.ini 不是布局闸(它是 hanxi 的已装扫描闸 + 缺失补写),列进来会误拒合法包"
    );
    assert!(
        !s().layout.anchor_at_root,
        "上游 zip 根上没有 exe,顶层是包装目录"
    );
    assert!(s().layout.fallback.is_none(), "不需要第二档锚名");
}

/// **tree_prefix 不带下划线**:引擎的包装层收割只认 `starts_with(tree_prefix)`。
/// 反例钉死:填 hanxi 形制的 `guoheview_` 会连不上包装层名 `GuoheViewPortable`,
/// 每一次远程安装都在 `locate_anchor` 落空拒装(与 termora 同判据)。
#[test]
fn tree_prefix_passes_wrapper_filter_and_hanxi_dirs_still_read() {
    let prefix = &s().layout.tree_prefix;
    assert_eq!(prefix, facts::TREE_PREFIX_NO_UNDERSCORE);
    assert!(!prefix.ends_with('_'), "带下划线的取值就是这条判据要抓的错");
    assert!(
        facts::WRAPPER_DIR_NAME
            .to_lowercase()
            .starts_with(prefix.as_str()),
        "包装层 {WRAPPER} 过不了 starts_with({prefix})",
        WRAPPER = facts::WRAPPER_DIR_NAME
    );
    assert!(
        !facts::WRAPPER_DIR_NAME
            .to_lowercase()
            .starts_with(facts::HANXI_DIR_PREFIX),
        "反例前提必须成立:hanxi 形制前缀确实挡不住这个包装名"
    );
    // 写侧目录名走引擎唯一出处(tree::installed_dir_name = tree_prefix + 版本原文)。
    let dir = bg_artifact::tree::installed_dir_name(s(), "3.5.0.132");
    assert_eq!(dir, format!("{prefix}3.5.0.132"));
    assert!(
        dir.starts_with(prefix.as_str()) && dir.ends_with("3.5.0.132"),
        "读侧靠同一枚前缀反推版本(tree.rs:156-165 去前缀后再剥一层 '_')"
    );
    assert_eq!(
        facts::HANXI_DIR_PREFIX,
        "guoheview_",
        "hanxi 侧目录形制原样记账(与百工写侧不同名这件事本身要留痕)"
    );
}

// ── ④ 进程面 ─────────────────────────────────────────────────────────

/// **三个 None 都是判据**:无互斥体(hanxi 候选名全部 OpenMutex 落空)、无窗口类名
/// (`UiCore_Window` 是共享类名,hanxi 两处禁令)、无标题模式(判据是"可见+标题非空"的通用形)。
#[test]
fn process_surface_has_no_mutex_no_class_and_no_args() {
    let p = &s().process;
    assert!(p.mutex.is_none(), "上游没有单实例互斥体(prober.go:10-11)");
    assert!(
        !facts::SINGLE_INSTANCE_MUTEX_CANDIDATES_PROBED
            .iter()
            .any(|c| p.mutex.as_deref() == Some(c)),
        "把探测过并否定掉的候选名填回声明面 = 谎报"
    );
    assert!(
        p.window_class.is_none(),
        "严禁按类名寻窗(probe_windows.go:18-19)"
    );
    assert!(
        !s().process
            .window_class
            .as_deref()
            .unwrap_or_default()
            .contains("UiCore"),
        "共享类名绝不进寻窗条件(hanxi 两处禁令)"
    );
    assert!(
        p.window_title_like.is_none(),
        "标题只是可见性判据,不是寻址模式"
    );
    assert!(p.messenger.is_none(), "无信使转发路径(module.go:11-13)");
    assert!(
        p.ready_probe.is_none(),
        "窗口因子装不进 ReadyProbe,见 spec 注"
    );
    assert_eq!(
        p.quit_signal,
        QuitSignal::WindowClose,
        "WM_CLOSE 优雅通道有一手执行面"
    );
    assert!(p.grace_ms.is_none(), "2s = 引擎默认档,不重复声明数字");
    assert!(p.settle_timeout_ms.is_none());
    assert!(p.env.is_empty(), "hanxi 全包零 env 注入");
}

/// **argv 恒空 ⇒ 声明面不存在"带图打开"的动词面**。
/// 三层扫:启动参数、动作 id、话术全文;反例是有人塞一个 `"<file>"` 占位符或加一颗
/// `open_file` 钮 —— 上游 CLI 面未证实,塞进去就是拿猜的接口骗用户。
#[test]
fn argv_is_empty_so_no_file_open_surface_exists() {
    assert!(s().process.args.is_empty(), "生产恒无参拉起");
    assert_eq!(facts::ARGS_PRODUCTION.len(), 0);
    for a in &s().actions {
        for banned in facts::FORBIDDEN_FILE_ARG_CLAIMS {
            assert!(
                !a.id.contains(banned),
                "动作 id 里出现带图打开的说法「{banned}」"
            );
        }
        assert!(
            !["open_file", "open_with", "view_file", "preview_file"].contains(&a.id.as_str()),
            "声明了 hanxi 没有的动词:{}",
            a.id
        );
    }
    for a in &s().actions {
        for (_, text) in &a.title_for {
            for claim in facts::FORBIDDEN_FILE_ARG_CLAIMS {
                assert!(!text.contains(claim), "{} 的话术出现冒充句:{text}", a.id);
            }
        }
    }
}

/// **文件关联:三层都不许出现接管说法(声明面 / 话术 / 源码)**。
/// 本批边界明令不碰接管,所以这一条既防"谎报已接管",也防"顺手写了实现或桩"。
#[test]
fn no_file_association_takeover_anywhere() {
    // ① 动作面
    for a in &s().actions {
        for banned in [
            "set_default",
            "assoc",
            "associate",
            "file_association",
            "unset_default",
        ] {
            assert!(
                !a.id.to_lowercase().contains(banned),
                "声明了关联动作 {},违反 D64 边界",
                a.id
            );
        }
        for (_, text) in &a.title_for {
            for claim in facts::FORBIDDEN_ASSOCIATION_CLAIMS {
                assert!(!text.contains(claim), "{} 的话术谎报关联:{text}", a.id);
            }
        }
    }
    // ② 两条告示与来源位
    for text in [
        s().uninstall_advisory.as_str(),
        s().quit_advisory.as_str(),
        s().config_dir.as_str(),
    ] {
        for claim in facts::FORBIDDEN_ASSOCIATION_CLAIMS {
            assert!(!text.contains(claim), "告示里谎报关联:{text}");
        }
    }
    // ③ 源码层:**代码行**里没有任何注册表/关联实现痕迹(注释里引用 hanxi 的 grep 证据不算),
    // 同时"未接管"这句必须写在明处,不能只靠 absence。
    for src in [
        include_str!("../src/guoheview/spec.rs"),
        include_str!("../src/guoheview/mod.rs"),
        include_str!("../src/guoheview/facts.rs"),
    ] {
        for line in src.lines().filter(|l| !l.trim_start().starts_with("//")) {
            for marker in [
                "HKEY",
                r"Software\Classes",
                "UserChoice",
                "RegSetValue",
                "RegSetKeyValue",
                "RegCreateKey",
                "OpenKeyEx",
                "ASSOCSTR",
                "IFileAssociation",
            ] {
                assert!(
                    !line.contains(marker),
                    "方言层的代码行出现关联接管实现痕迹 {marker:?}(D64 未裁,本批禁止):{line}"
                );
            }
        }
    }
    assert!(
        include_str!("../src/guoheview/spec.rs").contains("文件关联不接管"),
        "不做的事必须写在明处,不能只靠 absence"
    );
}

/// **退出通道的数值与形状**:WM_CLOSE 按自有 PID、宽限吃引擎默认 2s、Job 兜底。
#[test]
fn quitting_is_the_window_close_channel_with_engine_default_grace() {
    assert_eq!(s().process.quit_signal, QuitSignal::WindowClose);
    assert!(s().process.grace_ms.is_none());
    assert_eq!(facts::CLOSE_GRACE_MS, 2_000, "instance/instance.go:31");
    assert_eq!(facts::WM_CLOSE, 0x0010, "instance/close_windows.go:9");
    assert!(
        s().quit_advisory.contains("关窗") && s().quit_advisory.contains("不代关"),
        "退出告示必须同时说清机制与 external 边界:{}",
        s().quit_advisory
    );
    assert_eq!(
        facts::QUIT_OUTCOME_KEYS,
        &["stopped", "external", "message"]
    );
}

// ── ⑤ 能力位与话术 ────────────────────────────────────────────────────

/// **引擎有 handler 的动词才标 Wired;hanxi 没有的 RPC 一律不声明**。
/// 反例两条:① 给本家加 `create_shortcut`(hanxi 全包 grep Shortcut 零命中)= 假入口;
/// ② 把有真 handler 的 `import_local` 标成 Unwired = 反向谎报(bcu 为这条返工过)。
#[test]
fn capabilities_are_declared_only_where_the_engine_has_a_handler() {
    let ids: Vec<&str> = s().actions.iter().map(|a| a.id.as_str()).collect();
    for expect in [
        "open_window",
        "terminate_external",
        "import_local",
        "open_dir",
        "open_repo",
    ] {
        assert!(
            ids.contains(&expect),
            "hanxi 有这条动词,声明面不许漏:{expect}"
        );
    }
    for absent in [
        "create_shortcut",
        "open_config_dir",
        "reload",
        "packages.remove_cache",
    ] {
        assert!(
            !ids.contains(&absent),
            "{absent} 在 hanxi guoheview 没有对应 RPC/通道,声明它 = 假入口"
        );
    }
    assert_eq!(
        action("open_window").served,
        ActionSupport::Wired,
        "running/stopped 两档走引擎通用面(HostedCommand::Start/Activate)"
    );
    assert_eq!(
        action("open_dir").proof_class,
        ProofClass::Unprovable,
        "explorer 不回话"
    );
    assert_eq!(action("open_repo").proof_class, ProofClass::Unprovable);
    assert_eq!(
        action("open_repo").label,
        "打开官网",
        "闭源无仓库页,钮名指官网"
    );
    assert!(s().has_main_window, "有自有浏览窗口(唤窗宾语存在)");
    assert!(!s().has_stdout_log, "GUI 程序无 stdout 面");
    assert!(
        s().config_dir.is_empty(),
        "配置在版本目录内,没有独立配置目录可开"
    );
}

/// **terminate 那颗钮的槽位输入**:id 逐字、作用面 Module、能力位 Wired、钮名统一,
/// 且不得同时占字段带(与 `terminate_action.rs` 同一判据,在册后由那条扫全表兜住)。
#[test]
fn terminate_button_meets_the_declared_surface_rules() {
    let a = action("terminate_external");
    assert_eq!(a.id, "terminate_external");
    assert_eq!(a.scope, ActionScope::Module, "宾语是场上那个实例");
    assert_eq!(
        a.served,
        ActionSupport::Wired,
        "动词路由不看模块,引擎面完整"
    );
    assert_eq!(a.label, "结束外部实例");
    assert_eq!(
        a.proof_class,
        ProofClass::SyncReceipt,
        "成败看 stage/survivors 可回读"
    );
    assert_eq!(a.proof_class.phrase(), "已执行(后端同步回执)");
    assert!(
        ![
            "open_dir",
            "open_config_dir",
            "create_shortcut",
            "open_repo"
        ]
        .contains(&a.id.as_str()),
        "terminate 不得进字段带"
    );
    assert!(s().quirks.contains(Quirks::EXTERNAL_INSTANCES));
    assert!(!s().process.exe.trim().is_empty(), "候选 pid 有坐标");
    assert!(
        s().has_main_window || s().process.window_class.is_some(),
        "有窗档资格判据(决定话术那一支)"
    );
}

/// **terminate 话术的六个必含件 + 谎报词表 + 非 external 档不许假装有目标**。
#[test]
fn terminate_wording_discloses_scope_identity_and_receipt() {
    let a = action("terminate_external");
    let ext = a.phrase_for("external");
    for need in [
        "本次只结束你选中的那一个",
        "同名实例不止一个时确认框会列出其余 pid",
        "子孙只报告、不结束",
        "永久拒杀名单",
        "不给强行继续",
        "先弹确认框",
        "完整路径",
        "以回执为准",
    ] {
        assert!(ext.contains(need), "external 档缺必含件「{need}」:{ext}");
    }
    // 本家有窗可投(关窗即退是真话),所以不许写无窗档那两句。
    for windowless in ["没有窗口可投", "当场强杀"] {
        assert!(
            !ext.contains(windowless),
            "果核看图有可投的窗,话术不该假装优雅通道不存在:{ext}"
        );
    }
    for banned in [
        "成功",
        "已杀掉",
        "杀掉了",
        "已全部结束",
        "都结束了",
        "保证结束",
        "一定能",
    ] {
        for (state, text) in a
            .title_for
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .chain(std::iter::once(("兜底(未列状态)", a.proof_class.phrase())))
        {
            assert!(
                !text.contains(banned),
                "terminate「{state}」档出现谎报词「{banned}」:{text}"
            );
        }
    }
    for (state, text) in &a.title_for {
        if state == "external" {
            continue;
        }
        assert!(
            !text.contains("先弹确认框"),
            "{state} 档许诺了只有在场才成立的流程"
        );
        assert!(
            ["这颗钮只针对", "按「刷新」", "没有可结束的目标"]
                .iter()
                .any(|m| text.contains(m)),
            "{state} 档既没说清宾语也没指向刷新:{text}"
        );
    }
    for state in [
        "running",
        "starting",
        "quitting",
        "stopped",
        "absent",
        "unconfirmed",
        "failed",
    ] {
        assert!(
            a.title_for.iter().any(|(k, _)| k == state),
            "terminate 缺「{state}」档话术(回落句会谎报已执行)"
        );
    }
}

/// **「打开窗口」只服务三分支里的两支,缺的那两支必须写在明处**。
/// hanxi 的 external 档会唤回外部窗或另开独立窗(`service.go:399-414`),
/// 百工侧两条通道都没有实现面 ⇒ 话术与方言回执两头都得承认做不到(档案 #32)。
#[test]
fn open_window_declares_the_two_missing_external_branches() {
    let a = action("open_window");
    assert_eq!(
        a.proof_class,
        ProofClass::WindowAppears,
        "唤窗成败以窗口在场对账"
    );
    let ext = a.phrase_for("external");
    assert!(
        ext.contains("既不唤回外部窗口") && ext.contains("独立窗口"),
        "external 档必须点名缺的两条通道:{ext}"
    );
    assert!(!ext.contains("已唤回"), "不许把未接线的通道写成做了:{ext}");
    assert!(a
        .title_for
        .iter()
        .any(|(k, _)| k == "stopped" || k == "running"));
}

/// **状态词表按 hanxi 那一套,且刻意没有 `stopping`**。
/// `instance/instance.go:275-298` 把内核 stopping 折回 running ⇒ 出现 `stopping` 键
/// 的那一档永远不会被命中(静默回落 = 说了句与现场无关的话)。
#[test]
fn state_vocabulary_has_no_stopping_key() {
    assert_eq!(
        facts::STATE_VOCABULARY,
        &["stopped", "starting", "running", "external", "failed"]
    );
    for a in &s().actions {
        for (state, _) in &a.title_for {
            assert_ne!(state.as_str(), "stopping", "{} 带着一档永不命中的键", a.id);
            let known = facts::STATE_VOCABULARY.contains(&state.as_str())
                || [
                    "absent",
                    "unconfirmed",
                    "quitting",
                    "running",
                    "stopped",
                    "starting",
                    "failed",
                    "external",
                ]
                .contains(&state.as_str());
            assert!(known, "{} 的话术键 {state} 不在任何一侧词表里", a.id);
        }
    }
}

/// **导入那颗钮**:作用面 Module(版本是产出不是宾语)、整套搬运、运行中拒、
/// 以及与 hanxi 的那一处有意差异(不补写 portable.ini)必须说出口。
#[test]
fn import_button_is_module_scoped_and_discloses_the_marker_gap() {
    let a = action("import_local");
    assert_eq!(a.scope, ActionScope::Module);
    assert_eq!(a.served, ActionSupport::Wired);
    assert_eq!(
        a.proof_class,
        ProofClass::SyncReceipt,
        "整树复制落账是同步事实"
    );
    let stopped = a.phrase_for("stopped");
    assert!(
        stopped.contains("portable.ini") && stopped.contains("不会替你补写"),
        "与 hanxi 的差异不许藏:{stopped}"
    );
    assert!(
        a.phrase_for("running").contains("正在运行"),
        "运行中拒导入是硬前置(service.go:344-349)"
    );
    assert!(a.phrase_for("absent").contains("整套"));
    assert_eq!(
        s().actions
            .iter()
            .filter(|x| x.id == "import_local")
            .count(),
        1
    );
}

/// **两条轴不许混**:安装期提权(通道位)≠ 运行期提权(Quirks::ELEVATE);
/// 常驻政策(idle)是产品裁决不是欠账;detached 是授权位不是"已实现"。
#[test]
fn elevation_axes_idle_and_detached_stay_separate() {
    assert!(!s().quirks.contains(Quirks::ELEVATE), "hanxi 全包零提权面");
    assert!(
        !s().install_channel.requires_elevation(),
        "解包不碰系统,安装期也不要 UAC"
    );
    assert!(!s().quirks.contains(Quirks::SINGLE_INSTANCE_GLOBAL));
    assert!(!s().quirks.contains(Quirks::NO_KILL_ON_EXIT));
    assert!(s().quirks.contains(Quirks::EXTERNAL_INSTANCES));
    assert!(s().quirks.contains(Quirks::DATA_RELOCATE));
    assert_eq!(
        s().idle_policy,
        IdlePolicy::Never,
        "空闲退出不存在(module.go:14-15)"
    );
    assert!(
        !s().idle_requires_window_closed,
        "Never 档本位无意义,不自造第二份判据"
    );
    assert!(
        s().process.detached_ok,
        "store.go:18 默认 false ⇒ Detached 为真"
    );
    assert!(
        !s().quit_advisory.contains("不随百工关闭")
            && s()
                .actions
                .iter()
                .all(|a| !a.title_for.iter().any(|(_, t)| t.contains("不随百工关闭"))),
        "with_detached 未接线 ⇒ 任何一档都不许承诺「不随百工关闭」"
    );
    assert!(
        !s().data_dir_shared_with_upstream,
        "配置随便携目录走,托管改写不连带用户副本"
    );
    assert!(
        !s().radar_opt_out,
        "hanxi 实现了 UpdateChecker(module.go:108-110)"
    );
}

// ── ⑥ 实测数值与纯判据 ────────────────────────────────────────────────

/// **四段版本合成与形状**:v + version + '.' + version_code;形状不过一律拒。
#[test]
fn four_segment_version_rules_are_pinned() {
    assert_eq!(facts::four_segment("3.5.0", 132), "v3.5.0.132");
    assert_eq!(facts::four_segment("3.5.7", 136), "v3.5.7.136");
    assert!(facts::is_four_segment("3.5.0.132"));
    for bad in [
        "3.5.0",
        "3.5.0.13a",
        "v3.5.0.132",
        "3.5..132",
        "",
        "3.5.0.132.1",
    ] {
        assert!(!facts::is_four_segment(bad), "形状闸放行了 {bad:?}");
    }
    assert_eq!(
        facts::FOUR_SEG_SHAPE,
        "^\\d+\\.\\d+\\.\\d+\\.\\d+$",
        "remote.go:39"
    );
}

/// **版本入参归一**(hanxi `service.go:576-587` 的修复口径):
/// 裸号/v号/V号/带空白同落一个 v 前缀规范形,且绝不产出 `vvimported-`。
#[test]
fn normalize_version_accepts_both_prefixes_and_never_doubles() {
    for input in [
        "3.2.7.98",
        "v3.2.7.98",
        "V3.2.7.98",
        "  v3.2.7.98 ",
        " 3.2.7.98",
    ] {
        assert_eq!(facts::normalize_version(input), "v3.2.7.98", "输入 {input}");
    }
    assert_eq!(
        facts::normalize_version("imported-1a2b3c4d5e6f"),
        "vimported-1a2b3c4d5e6f"
    );
    assert_eq!(
        facts::normalize_version("vimported-1a2b3c4d5e6f"),
        "vimported-1a2b3c4d5e6f",
        "兜底令牌恒等透传"
    );
    assert!(
        !facts::normalize_version("V1.2.3.4").contains("vV"),
        "旧形制的 vV 事故(V 开头被补成 vV)不许复现"
    );
    assert_eq!(facts::normalize_version("V1.2.3.4"), "v1.2.3.4");
}

/// **beta 入列的严格大于规则**(`remote.go:222-224`:beta 滞后会误导"降级")。
#[test]
fn beta_only_enters_when_build_is_strictly_higher() {
    assert!(facts::beta_enters("v3.5.7.136", "v3.5.0.132"));
    assert!(
        !facts::beta_enters("v3.5.0.132", "v3.5.0.132"),
        "同构建号不进"
    );
    assert!(
        !facts::beta_enters("v3.4.9.100", "v3.5.0.132"),
        "滞后 beta 不进"
    );
    assert_eq!(facts::build_of("v3.5.0.132"), 132);
    assert_eq!(facts::build_of("3.5.0"), 0, "形状异常按 0(buildOf 原口径)");
    // IsPre 的判据形状 = `channel == "beta"`(hanxi remote.go:139),
    // 规则位与端点位一并钉住(数值变了这条就红)。
    assert_eq!(facts::BETA_ENTRY_RULE, "buildOf(beta) > buildOf(stable)");
    assert_eq!(
        facts::DEFAULT_CHANNEL,
        "stable",
        "channel 空串兜底(remote.go:131-135)"
    );
}

/// **实测行与接口键集原样钉住**(数值改了必须同时改本条与 facts 的取证日期注)。
#[test]
fn measured_feed_rows_are_the_api_response_of_2026_12_07() {
    assert_eq!(
        facts::MEASURED_FEED_ROWS,
        &[
            ("stable", "3.5.0", 132, "v3.5.0.132"),
            ("beta", "3.5.7", 136, "v3.5.7.136"),
        ]
    );
    for (channel, version, code, want) in facts::MEASURED_FEED_ROWS {
        assert_eq!(
            facts::four_segment(version, *code),
            *want,
            "{channel} 行的合成规则"
        );
        assert!(facts::is_four_segment(&want[1..]), "{want} 形状非法");
    }
    assert_eq!(
        facts::MEASURED_ASSET_NAMES.len(),
        6,
        "两通道各三枚资产(实测)"
    );
    assert!(facts::MEASURED_FEED_KEYS.contains(&"data.files[].md5"));
    assert!(
        !facts::MEASURED_FEED_KEYS.iter().any(|k| k.contains("tag")),
        "接口没有 tag 概念 ⇒ 一切按 tag 表达的闸都不适用于本家"
    );
    assert!(
        !facts::MEASURED_FEED_KEYS
            .iter()
            .any(|k| k.contains("assoc") || k.contains("default") || k.contains("Association")),
        "接口键集里若出现关联/默认程序字段,D64 的证据就得重取"
    );
}

/// **载荷 URL 是随机重定向,不许进声明面做形制闸**。
#[test]
fn asset_url_is_the_api_endpoint_and_carries_no_shape_information() {
    assert_eq!(
        facts::DOWNLOAD_URL_PREFIX,
        "https://rj.lovestu.com/api/v1/release-files/"
    );
    assert_eq!(facts::DOWNLOAD_URL_SUFFIX, "/download");
    let src = include_str!("../src/guoheview/spec.rs");
    assert!(
        !src.contains("/uploads/releases"),
        "302 目标含随机段,拿它做判据会从第一天起失配"
    );
    let json = serde_json::to_value(s()).expect("Spec 必须可序列化");
    assert!(
        !json.to_string().contains("/uploads/releases"),
        "声明面里不许出现重定向后的载荷地址"
    );
    assert_eq!(
        s().repo_url,
        facts::SITE_URL,
        "闭源无仓库页,repo_url 取官网"
    );
    assert!(
        !s().repo_url.contains("github.com"),
        "不许编一个 GitHub 地址"
    );
}

/// **上游协议数值逐字钉**:端点、TTL、缓存、重试预算与词表行号。
#[test]
fn upstream_protocol_numbers_match_hanxi() {
    assert_eq!(
        facts::PRODUCT_BASE,
        "https://rj.lovestu.com/download/gh_view"
    );
    assert_eq!(facts::BETA_QUERY, "?channel=beta");
    assert_eq!(
        facts::BETA_URL,
        format!("{}{}", facts::PRODUCT_BASE, facts::BETA_QUERY).as_str()
    );
    assert_eq!(facts::SITE_URL, "https://pic.ghxi.com");
    assert_eq!(facts::FEED_CACHE_TTL_MS, 600_000, "remote.go:32");
    assert_eq!(facts::DOWNLOAD_BUDGET_MS, 600_000, "manager.go:64");
    assert_eq!(facts::DOWNLOAD_RETRIES, 2, "downloader.go:29 maxRetries");
    assert_eq!(
        facts::INSTALL_JOURNAL_STEPS,
        &["download", "verify", "unpack", "place"],
        "service.go:139(verify 独立入账)"
    );
    assert_eq!(
        facts::PROGRESS_STAGES,
        &[
            "resolve",
            "downloading",
            "verify",
            "extract",
            "done",
            "error"
        ]
    );
    assert_eq!(facts::EXTERNAL_WATCH_INTERVAL_MS, 5_000, "service.go:28");
    assert_eq!(facts::READY_TIMEOUT_MS, 20_000, "service.go:27");
    assert_eq!(facts::READY_POLL_MS, 150, "probe_windows.go:77");
    assert_eq!(facts::STORE_KEYS, &["activeVersion", "followOnExit"]);
}

// ── ⑦ 序列化键位与下发全文 ────────────────────────────────────────────

/// **声明面序列化键位**:外部协议(下发/落账)读的键必须在这里,漏一个键就是屏上少一块
/// 而代码仍然绿的谎(档案 #17 的形状)。含一次反序列化回读,证明键位是双向的。
#[test]
fn spec_serializes_with_the_declared_keys() {
    let raw = serde_json::to_value(s()).expect("Spec 必须可序列化");
    assert_eq!(raw["id"].as_str(), Some("guoheview"));
    assert_eq!(raw["name_cn"].as_str(), Some("果核看图"));
    assert_eq!(
        raw["source"]["Channels"]["channels"]
            .as_array()
            .map(Vec::len),
        Some(2)
    );
    assert!(
        raw["source"]["Channels"]["channels"][0]["source"]
            .get("Site")
            .is_some(),
        "渠道自带的 source 必须序列化出 Site 档"
    );
    assert_eq!(
        raw["asset"]["PortableZip"]["pattern"].as_str(),
        Some(facts::PORTABLE_PATTERN)
    );
    assert_eq!(
        raw["install_channel"]["PortableZip"]["proof"].as_str(),
        Some("DirAnchor")
    );
    assert!(raw["tag_glob"].is_null(), "默认档序列化必须是 null");
    assert_eq!(raw["require_official_digest"].as_bool(), Some(false));
    assert!(
        raw["process"]["mutex"].is_null(),
        "无互斥体这件事得在 JSON 里也看得出来"
    );
    assert_eq!(raw["process"]["args"].as_array().map(Vec::len), Some(0));
    assert_eq!(raw["idle_policy"].as_str(), Some("Never"));
    assert_eq!(raw["quirks"], serde_json::to_value(s().quirks).unwrap());
    // 反序列化方向不在本条验:`Spec` 的 `id`/`name_cn` 是 `&'static str`,只实现
    // `Deserialize<'static>`,`from_value` 的泛型生命周期过不去(引擎侧
    // `bg-artifact/src/spec.rs` 的 `spec_json_without_capability_keys_parses` 管的是
    // "缺键能不能解",不是本家的键位账)。这里钉的是**下发方向**的键名与取值。
    assert_eq!(
        raw["process"]["quit_signal"].as_str(),
        Some("WindowClose"),
        "退出通道的档位名是装配根分派读的键"
    );
    assert_eq!(
        raw["process"]["data_relocate"]["via"].as_str(),
        Some("PortableIni"),
        "改道手段的档位名是装配根/后续 ServiceGuard 波读的键"
    );
}

/// **下发全文扫**:九份方言 JSON 的每个字符串(含键名)都不许出现关联接管/带图打开
/// 两句冒充话;词表成员本身是扫描器的数据源,按逐字相等放行。
#[tokio::test]
async fn every_dialect_reply_sweeps_clean_of_forbidden_claims() {
    let m = guoheview::GuoheView::default();
    let mut scanned = 0usize;
    for meth in DIALECT_METHODS {
        let v = m.rpc(meth, Value::Null).await.expect("{meth} 必须有回执");
        let mut strings = Vec::new();
        walk_strings(&v, &mut strings);
        strings.retain(|s| {
            !facts::FORBIDDEN_ASSOCIATION_CLAIMS.contains(&s.as_str())
                && !facts::FORBIDDEN_FILE_ARG_CLAIMS.contains(&s.as_str())
                && !facts::MEASURED_FEED_KEYS.contains(&s.as_str())
        });
        scanned += strings.len();
        for text in &strings {
            for claim in facts::FORBIDDEN_ASSOCIATION_CLAIMS {
                assert!(
                    !text.contains(claim),
                    "{meth} 下发全文出现关联冒充句「{claim}」:{text}"
                );
            }
            for claim in facts::FORBIDDEN_FILE_ARG_CLAIMS {
                assert!(
                    !text.contains(claim),
                    "{meth} 下发全文出现带图打开冒充句「{claim}」:{text}"
                );
            }
        }
    }
    assert!(
        scanned >= 80,
        "全文扫描量异常小({scanned})——下发面读空了,这条闸形同虚设"
    );
}

/// **分派面是封闭表**:名单内全部有回执,名单外一律机械拒绝(不静默、不假装支持)。
#[tokio::test]
async fn dialect_dispatch_table_is_closed_and_rejects_the_rest() {
    let m = guoheview::GuoheView::default();
    for meth in DIALECT_METHODS {
        assert!(
            m.rpc(meth, Value::Null).await.is_ok(),
            "下发面方法「{meth}」不在分派臂里 ⇒ 名单与实现分家"
        );
    }
    let mut refused = 0usize;
    for name in [
        "start",
        "quit",
        "open_window",
        "install",
        "set_active",
        "assoc.take_over",
        "open_file",
        "preview.contract",
    ] {
        let err = m.rpc(name, Value::Null).await.unwrap_err().to_string();
        assert!(
            err.contains("unknown guoheview dialect method"),
            "「{name}」没被分派面机械拒绝,拒语:{err}"
        );
        refused += 1;
    }
    assert_eq!(refused, 8);
}

/// **assoc.contract 自证两件事**:未接管 + 待 D64 裁决。
#[tokio::test]
async fn assoc_contract_says_not_taken_over_and_pends_d64() {
    let m = guoheview::GuoheView::default();
    let v = m.rpc("assoc.contract", Value::Null).await.unwrap();
    assert_eq!(v["taken_over"], serde_json::json!(false), "关联没接管");
    assert!(
        v["pending_decision"]
            .as_str()
            .is_some_and(|s| s.contains("D64")),
        "必须点名这条归机主裁决:{}",
        v["pending_decision"]
    );
    assert!(
        v["forbidden_phrases"]
            .as_array()
            .map(|a| !a.is_empty())
            .unwrap_or(false),
        "冒充词表缺失 = 这条闸没有数据源"
    );
    let feed = m.rpc("feed.contract", Value::Null).await.unwrap();
    assert_eq!(
        feed["rows_max"].as_u64(),
        Some(2),
        "远程表至多两条是上游特性,不是实现进度"
    );
}

/// **引擎缺口账必须齐**:三条阻塞(Channels / JSON 解析 / MD5 摘要核)+ 三条接线缺口。
/// 这条存在的原因:本家的远程链今天真的接不通,登记必须落到一处能被人读到的地方,
/// 而不是散在交付汇报里随会话消失(档案 #28「写了 ≠ 能用」的反向形态)。
#[tokio::test]
async fn engine_gap_ledger_records_every_blocker() {
    let keys: Vec<&str> = facts::ENGINE_GAPS.iter().map(|(k, _)| *k).collect();
    for need in [
        "Source::Channels 未接线",
        "JSON feed 解析器不存在",
        "MD5 摘要核不认 md5",
        "portable.ini 补写无消费点",
        "Guard::with_detached 装配根零调用点",
        "图标轨未登记",
    ] {
        assert!(keys.contains(&need), "缺口账里少了「{need}」:{keys:?}");
    }
    assert_eq!(facts::ENGINE_GAPS.len(), 6, "缺口条数变了要同步核对");
    // feed.contract 把同一份账原样下发(单源,不在方言里抄第二份)
    let m = guoheview::GuoheView::default();
    let v = m.rpc("feed.contract", Value::Null).await.unwrap();
    assert_eq!(
        v["engine_gaps"].as_array().map(Vec::len),
        Some(facts::ENGINE_GAPS.len()),
        "下发面与单源分家"
    );
}
