//! quicklook spec/方言的**离线判据闸** —— 零网络、零下载、零进程、默认零磁盘(档案 #32)。
//!
//! 上游 fixture 全部来自 **2026-12-06 05:21-05:25 的现场取证**(按任务书**没有下载任何包文件**):
//! - `api.github.com/repos/QL-Win/QuickLook/releases?per_page=100` → HTTP 200、**57 条 release**
//!   (page 2 空;prerelease 5 条 = latest/4.1.0/0.3.1/0.3.0/0.2.3;零资产 1 条 = 0.2.3),
//!   逐条 `.assets[].name` / `.digest` / `.size` 已在 `facts` 冻结;
//! - **逐版 HTTP Range 只读 zip 中央目录**(末尾 256 KiB 取 EOCD → 按 cd_offset/cd_size 取 CD):
//!   4.6.0/4.5.0/4.4.0/4.3.0/4.2.2/4.2.1/4.2.0/4.1.1/4.1.0 九条过闸档 +
//!   4.0.2/3.7.3/0.3.6.1 等出局档;凡有同名 zip 资产的 release **全部核过(55 个包)**——
//!   根形制、目录条目分隔符、三锚点在场、最长条目名逐版记录;
//! - 一手代码:`../hanxi/internal/modules/quicklook/` 全目录逐文件。
//!
//! 取证脚本与 JSON 中间物全部落在 OS 临时目录,仓库内零残留。
//!
//! # 本闸钉什么(逐条对任务书验收项)
//! 1. **资产形制**:实测名谱上"该放行的只有便携 zip 那一条",并钉住
//!    "hanxi 两遍筛 ≡ 百工一遍 glob"这条等价性(兜底档单独命中 0 条);
//! 2. **摘要档**:官方 sha256 自 4.1.0 起在场(复核 hanxi `remote.go:190` 原注成立),
//!    三重闸的实测淘汰链 57 → 47 → 9,并钉死"**不许拿 `min_version` 冒充摘要闸**";
//! 3. **信使未接线时能力位与话术一致**:`reload` 的 `served` ≡ 方言 `pipe.contract.wired`,
//!    话术不许出现"已投递/已优雅退出/已重载配置",`quit_signal` 不许演一条不存在的优雅通道;
//!    同时**与信使无关的四颗钮必须 `Wired`**(反向谎报 = bcu 今晚返工的那条);
//! 4. **不冒充成功**:预览/唤窗/命运三条冒充词表扫全动作面 + terminate 的谎报词表;
//! 5. **包内形制与解包可行性**:`layout.required` 三件套、平铺根、以及反斜杠目录条目与
//!    深路径两个靶(`#[ignore]` 真机段:自造 zip 落 OS 临时目录、解完即删,**不碰任何上游资产**)。
//!
//! **为什么不依赖注册**:`pub mod quicklook;` 由主会话代加(lib.rs 归他人),本闸用 `#[path]`
//! 把方言 `mod.rs` 直接编进测试 crate(facts/spec 由它自己 `pub mod` 带进来,同一份声明不编两遍),
//! 并配 `registry`/`trait_` 两个别名模块与一枚同形 `register_module!` 宏解路径引用。
//! 注册行落地后可以把这几行换成 `use bg_modules::quicklook::{self, facts, spec};`,**判据一字不改**。
#![allow(dead_code)] // facts.rs 里若干常量是给装配根/后续波用的,今天没消费点不等于死码

use bg_artifact::fetch::{Asset, DiskBudget};
use bg_artifact::spec::{
    ActionScope, ActionSupport, AssetRule, IdlePolicy, InstalledProof, Layout, Messenger,
    ProofClass, Quirks, QuitSignal, RadarPolicy, Residue, ToolAction,
};
use bg_modules::trait_::Module;
use registry::{CatalogEntry, KindTag};
use serde_json::{json, Value};

mod registry {
    // spec.rs 里的 `crate::registry::CatalogEntry` 在测试 crate 里落到这里
    pub use bg_modules::registry::{CatalogEntry, KindTag};
}

mod trait_ {
    // mod.rs 里的 `crate::trait_::{Module, ModuleKind}` 同样落到这里:注册行归主会话,
    // 但方言的 rpc 面必须在**本波**就被判据咬住(能力位与话术一致性全靠它)。
    pub use bg_modules::trait_::{Module, ModuleKind};
}

// 与 `bg_modules::register_module!` 同形的替身:测试 crate 里也要能编 mod.rs
// (路径式宏调用 `crate::register_module!` 要求宏在 crate 根可见,故 macro_export)。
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

#[path = "../src/quicklook/mod.rs"]
mod quicklook;

use quicklook::facts;

fn spec() -> &'static bg_artifact::spec::Spec {
    &quicklook::spec::SPEC
}

/// 方言 rpc 调用器(零 IO:每个方法只投影判据字面量,不碰进程/磁盘/网络)。
async fn dialect(method: &str) -> Value {
    quicklook::QuickLook::default()
        .rpc(method, json!({}))
        .await
        .unwrap_or_else(|e| panic!("方言方法 {method:?} 不该报错: {e}"))
}

fn action(id: &str) -> ToolAction {
    spec()
        .actions
        .iter()
        .find(|a| a.id == id)
        .unwrap_or_else(|| panic!("spec 动作表里应有 {id}"))
        .clone()
}

/// 资产行构造器(字段形照 `bg_artifact::fetch::Asset`;digest 传 GitHub API 原样串)。
fn asset(name: &str, digest: Option<&str>) -> Asset {
    Asset {
        name: name.into(),
        url: format!("https://api.github.com/repos/QL-Win/QuickLook/releases/assets/{name}"),
        browser: Some(format!(
            "https://github.com/QL-Win/QuickLook/releases/download/x/{name}"
        )),
        size: Some(122_534_056),
        digest: digest.map(str::to_string),
    }
}

/// 本家声明的挑选规则(单源取 spec 里那一枚,不在测试里另抄 glob)。
fn rule() -> AssetRule {
    spec().asset.clone()
}

// ─────────────────────────────────────────────────────────────────────────
// 1. 资产形制(表驱动:实测名谱,该放行的只有便携 zip 那一条)
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn only_the_portable_zip_asset_is_picked() {
    let cases: &[(&str, &str, bool)] = &[
        // (版本, 资产名, 期望被 pick)——名字全部逐字抄自 2026-12-06 的 API 响应
        ("4.6.0", "QuickLook-4.6.0.zip", true),
        ("4.6.0", "QuickLook-4.6.0.7z", false),
        ("4.6.0", "QuickLook-4.6.0.appx", false),
        ("4.6.0", "QuickLook-4.6.0.exe", false),
        ("4.6.0", "QuickLook-4.6.0.msi", false),
        ("4.6.0", "QuickLook.Common.4.6.0.nupkg", false),
        ("4.6.0", "QuickLook.Common.4.6.0.snupkg", false),
        ("4.5.0", "QUICKLOOK-4.5.0.ZIP", true), // glob 大小写不敏感(hanxi 也是 ToLower 比)
        ("4.1.0", "QuickLook-4.1.0.zip", true), // 预发布但形制合规:列表收它,雷达跳过它
        ("latest", "QuickLook-4.6.0-2-g688478dc.zip", false), // 滚动档:版本词不在名里
        ("0.2.3", "QuickLook-0.2.3.msi", false), // 该 release 实测零资产(空集档见下)
        ("4.6.0", "latest.json", false),
    ];
    for (ver, name, want) in cases {
        let row = vec![asset(name, None)];
        let hit = rule().pick(&row, ver).is_some_and(|a| a.name == *name);
        assert_eq!(hit, *want, "pick({ver:?}, {name:?}) 与期望不符");
    }
    // 零资产 release:`pick` 必须给 None,不许凭空造一个下载目标
    assert!(rule().pick(&[], "0.2.3").is_none(), "无资产就该挑不出目标");
}

/// 实测等价性:hanxi 的两遍筛(`remote.go:117-135` 全等 → 宽松)与百工的一遍 glob +
/// "版本号必须在名字里"在 QuickLook 的实测资产名上结果相同(兜底档单独命中 0 条)。
#[test]
fn hanxi_two_pass_pick_and_engine_glob_agree() {
    let names: &[&str] = &[
        "QuickLook-4.6.0.zip",
        "QuickLook-4.6.0.7z",
        "QuickLook-4.6.0.msi",
        "QuickLook.Common.4.6.0.nupkg",
        "QuickLook-4.5.0.zip",
        "QuickLook-4.0.2.zip",
        "QuickLook-3.7.3.zip",
        "QuickLook-0.3.6.1.zip",
        "QuickLook-v0.1.5.zip", // 带 v 的旧标签:出局理由是 tag 形状闸,不是这里
        "QuickLook-4.6.0-2-g688478dc.zip",
        "latest.json",
    ];
    for ver in ["4.6.0", "4.5.0", "4.0.2", "3.7.3", "0.3.6.1", "latest"] {
        let row: Vec<Asset> = names.iter().map(|n| asset(n, None)).collect();
        let engine = rule().pick(&row, ver).map(|a| a.name.clone());
        let exact = names.iter().find(|n| facts::asset_exact(ver, n));
        let loose = names.iter().find(|n| facts::asset_loose(ver, n));
        let hanxi = exact.or(loose).map(|n| (*n).to_string());
        assert_eq!(
            engine.as_deref(),
            hanxi.as_deref(),
            "{ver}:两遍筛与一遍 glob 结果分叉"
        );
    }
    // 带 v 的旧标签(`QuickLook-v0.1.5.zip`):两侧**都挑得到包**——百工的版本段 `0.1.5`
    // 仍是资产名的子串,hanxi 用含 v 的原 tag 拼名也命中。区别只在**列表层**:
    // hanxi 用形状闸整行剔掉(`remote.go:46-49`),百工的列表只过 draft ⇒ 这一行会出现在版本表里。
    // 兜住它的是落位闸(0.1.14 实测既无 portable.lock 也无 Native64)与摘要闸的缺口登记。
    let row: Vec<Asset> = names.iter().map(|n| asset(n, None)).collect();
    assert_eq!(
        rule().pick(&row, "0.1.5").map(|a| a.name.as_str()),
        Some("QuickLook-v0.1.5.zip"),
        "百工的 pick 靠版本段子串命中带 v 的旧包(说明形状闸必须由列表层补,不是这里)"
    );
    assert!(
        facts::asset_exact("v0.1.5", "QuickLook-v0.1.5.zip") && !facts::tag_is_hosted("v0.1.5"),
        "hanxi 侧:名字命中但形状闸出局 —— 两侧判据不同,已记 spec.rs::asset 与 min_version 注"
    );
}

// ─────────────────────────────────────────────────────────────────────────
// 2. 摘要档(实测三重闸 + 不许拿 min_version 冒充)
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn digest_gate_is_the_measured_nine_and_is_pinned_in_facts() {
    // 冻结的实测计数(逐条对 2026-12-06 的 API 响应算得)
    assert_eq!(facts::MEASURED_RELEASES_TOTAL, 57);
    assert_eq!(facts::MEASURED_PRERELEASE_TAGS.len(), 5);
    assert_eq!(facts::MEASURED_ZERO_ASSET_TAGS, &["0.2.3"]);
    assert_eq!(facts::MEASURED_SHAPE_OK, 47);
    assert_eq!(facts::MEASURED_EXACT_ASSET, 55);
    assert_eq!(facts::GATE_PASSING_VERSIONS.len(), 9);
    // 4.1.0 同时是"摘要链下边界"与"prerelease=true"——所以列表收它、稳定档跳过它
    assert_eq!(facts::PRERELEASE_IN_LIST, &["4.1.0"]);
    assert!(facts::GATE_PASSING_VERSIONS.contains(&facts::MEASURED_LATEST_STABLE));
    assert_eq!(
        facts::MEASURED_LATEST_STABLE,
        "4.6.0",
        "草案的 4.5.0 读数已过期"
    );

    // 逐条闸(digest 原值取自 API `digest` 字段)
    let real = asset(
        "QuickLook-4.6.0.zip",
        Some("sha256:a0f6cf0bb06252ae6dd499dedd0939e68751b9ff9e38399d78b08a530cd6f975"),
    );
    assert!(facts::hanxi_list_gate("4.6.0", std::slice::from_ref(&real)));
    assert!(
        !facts::hanxi_list_gate("4.6.0", &[asset("QuickLook-4.6.0.zip", None)]),
        "同名但无摘要 ⇒ 出局:摘要不靠文件名推断"
    );
    // 4.0.2 实测 digest = null ⇒ hanxi 剔它(百工列表今天还收它 —— 已登记引擎缺口)
    assert!(
        !facts::hanxi_list_gate("4.0.2", &[asset("QuickLook-4.0.2.zip", None)]),
        "无官方摘要的 release 在 hanxi 侧不入列表,判据不许反过来写"
    );
    // `latest` 滚动预发布档:形状先死
    let rolling = asset(
        "QuickLook-4.6.0-2-g688478dc.zip",
        Some("sha256:c343661830060e655426c889d53ed132d4de6944324d12c3e5816ce5adffbc33"),
    );
    assert!(
        !facts::hanxi_list_gate("latest", &[rolling]),
        "名为 latest 的滚动档必须被 tag 形状闸挡掉(hanxi remote.go:46-49 同判据)"
    );
    // 摘要档与引擎侧同源:`release_digest_grade` 对本家实测九条全判 Official
    assert_eq!(
        bg_artifact::releaseinfo::release_digest_grade(std::slice::from_ref(&real)),
        bg_artifact::releaseinfo::DigestGrade::Official
    );
}

/// 本家的下限闸刻意留空:摘要缺口要的是**列表层摘要闸**,不是拿版本下限盖住它。
/// 这条断言防的失败模式:"哪天有人为了凑出 9 条把 `min_version` 填成 4.1.0",
/// 那是拿时间快照冒充信任根判据(rufus `spec.rs:346` / flclash `:294` / windterm `:432` 同口径)。
#[test]
fn min_version_does_not_masquerade_as_the_digest_gate() {
    assert_eq!(
        spec().min_version,
        None,
        "本家的出局理由是「上游没提供官方摘要」,不是「旧版装了起不来」"
    );
    // 老形制另有**落位闸**兜住:必含件里的两枚标记在 0.x 包里实测缺位
    assert!(
        spec()
            .layout
            .required
            .iter()
            .any(|r| r == facts::PORTABLE_MARK),
        "portable.lock 必须是拒装条件之一(0.x 实测缺它)"
    );
    let mut refused = 0usize;
    for (tag, has_lock, has_native) in facts::MEASURED_LEGACY_SHAPES {
        if !has_lock || !has_native {
            refused += 1;
        } else {
            // 锚点齐但摘要缺(3.7.3 那一档)⇒ 落位闸放它过、摘要闸没接住:正是缺口所在
            assert_eq!(
                *tag, "3.7.3",
                "除 3.7.3 外的锚点齐全旧档不在实测样本里:{tag}"
            );
        }
    }
    assert!(
        refused >= 2,
        "落位闸的淘汰对象至少两条(实测 0.3.6.1 / 0.1.14)"
    );
}

// ─────────────────────────────────────────────────────────────────────────
// 3. 落位形制(实测中央目录 → 声明面)
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn layout_declares_the_measured_root_trio_and_no_unwrapping() {
    let l: &Layout = &spec().layout;
    assert_eq!(
        l.tree_prefix, "quicklook_",
        r#"hanxi dirPrefix = treeEntryName + "_""#
    );
    assert_eq!(l.anchor, facts::EXE_NAME);
    assert_eq!(
        l.required,
        vec![
            facts::EXE_NAME.to_string(),
            facts::PORTABLE_MARK.to_string(),
            facts::NATIVE_MARK.to_string()
        ],
        "三锚点逐字对 hanxi manager.go:23-25 与实测中央目录"
    );
    assert!(l.anchor_at_root, "实测 zip 根平铺无包装层");
    assert_eq!(l.fallback, None, "无包装层就没有合法的剥壳回退");

    // 实测九条过闸包:深树条目一律反斜杠分隔,最长条目名住在插件目录里
    assert_eq!(facts::MEASURED_PACKAGES.len(), 9);
    for (ver, entries, backslash_dirs, longest_len, longest) in facts::MEASURED_PACKAGES {
        assert!(
            *entries > 800,
            "{ver} 的实测条目数异常({entries}),fixture 可能取错包"
        );
        assert!(
            *backslash_dirs > 0,
            "{ver} 的 zip 里必有反斜杠结尾的目录条目"
        );
        assert_eq!(
            *longest_len,
            longest.chars().count(),
            "{ver} 最长条目名长度自相矛盾"
        );
        assert!(
            longest.contains('\\') && !longest.contains('/'),
            "{ver} 的条目名应用反斜杠分隔(本家形制的核心事实):{longest}"
        );
        assert!(
            longest.starts_with("QuickLook.Plugin\\"),
            "{ver} 的深树住在插件目录里,不在根上:{longest}"
        );
    }
    // MAX_PATH 的算术(别照抄 hanxi 的"极易越过"):根 + 103 字符条目才撞 260
    assert_eq!(facts::MAX_PATH_SLACK, 157);
    assert!(
        facts::root_risks_max_path(160, 103) && !facts::root_risks_max_path(84, 103),
        "落位根 84 字符不该判危险,160 字符才该"
    );
}

/// 定名落位纪律(`MODULES.md §6.1` 第 1 条):anchor 与 `process.exe` 同名且扩展名同族。
#[test]
fn exe_name_anchor_and_process_agree() {
    assert_eq!(spec().layout.anchor, spec().process.exe);
    let ext = |s: &str| s.rsplit('.').next().map(str::to_ascii_lowercase);
    assert_eq!(
        ext(&spec().layout.anchor),
        ext(&spec().process.exe),
        "扩展名必须同族"
    );
    assert_eq!(ext(&spec().process.exe).as_deref(), Some("exe"));
}

#[test]
fn install_channel_carries_the_portable_semantics() {
    let ch = &spec().install_channel;
    assert_eq!(ch.proof(), InstalledProof::DirAnchor);
    assert!(ch.hosts_process(), "JobObject 托管启停是本家的第一能力");
    assert!(
        !ch.requires_elevation(),
        "安装期不碰系统;运行期也不需要管理员(两条轴各归各的位,同 rufus)"
    );
    assert_eq!(
        ch.residue(),
        Residue::DirOnly,
        "删版本目录即净:插件树与配置都在目录内,不写注册表"
    );
    assert_eq!(ch.label(), "解包便携");
    assert_eq!(ch.package_identity(), None, "非包注册通道不该有包身份");
}

// ─────────────────────────────────────────────────────────────────────────
// 4. 信使未接线:能力位与话术一致(本家的真拦路石)
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn messenger_is_the_named_pipe_not_a_second_instance() {
    assert!(
        matches!(spec().process.messenger, Some(Messenger::NamedPipe { .. })),
        "本家是唯一的真命名管道客户(hanxi pipes_windows.go:13-15),与第二实例信使不同族"
    );
    if let Some(Messenger::NamedPipe { name }) = &spec().process.messenger {
        assert!(
            name.starts_with(facts::PIPE_PREFIX),
            "声明值必须以实测前缀开头:{name}"
        );
        assert!(
            name.contains("SID"),
            "name 是形制模板(SID 段运行时取),不是可直接 connect 的字面量:{name}"
        );
        assert_ne!(
            name.as_str(),
            facts::PIPE_PREFIX,
            "不许只写前缀就把 SID 段丢掉"
        );
    }
    // 管道词表只有两个词,且逐字大写(hanxi instance.go:31-32「与上游 PipeMessages 行首字段逐字对齐」)
    assert_eq!(facts::PIPE_MESSAGES, &["Quit", "Reload"]);
    assert_eq!(facts::PIPE_DIAL_TIMEOUT_MS, 800, "hanxi dialTimeout 同值");
}

/// **核心一致性闸**:`reload` 的能力位、方言投影、退出信令三者必须同真同假。
/// 挡的三种失败模式:
/// - 钮标 Wired 而管道没接线 ⇒ 点了必败的假入口(档案 #32);
/// - 管道接上了钮还标 Unwired ⇒ 反向谎报(bcu 今晚为这条返工);
/// - 信令道没接线却把 `quit_signal` 写成 WindowClose ⇒ 引擎白等 3s 宽限演"有通道但没退成"。
#[tokio::test]
async fn unwired_messenger_keeps_the_button_off_and_the_phrases_honest() {
    let reload = action("reload");
    let contract = dialect("pipe.contract").await;
    let wired = contract["wired"].as_bool().expect("wired 必须是布尔");
    assert_eq!(
        reload.served == ActionSupport::Wired,
        wired,
        "能力位与方言投影分叉:served={:?} pipe.contract.wired={wired}",
        reload.served
    );
    assert_eq!(
        contract["action_support"].as_str(),
        Some("Unwired"),
        "信使未接线时投影必须说 Unwired"
    );
    assert_eq!(reload.served, ActionSupport::Unwired, "本家今天就是没接线");
    assert_eq!(
        spec().process.quit_signal,
        QuitSignal::Immediate,
        "QuitSignal 只有三档(WindowClose/StdinLine/Immediate),管道档还不存在 ⇒ 填别的档就是演"
    );
    assert_eq!(
        spec().process.grace_ms,
        Some(facts::CLOSE_GRACE_MS),
        "宽度照 hanxi 的 3s 记,今天不消耗(接线后由管道档吃它)"
    );
    // 判据单源在 `ToolAction::served`:全表只该有这一颗未接线的钮
    let unwired: Vec<&str> = spec()
        .actions
        .iter()
        .filter(|a| a.served == ActionSupport::Unwired)
        .map(|a| a.id.as_str())
        .collect();
    assert_eq!(
        unwired,
        vec!["reload"],
        "未接线名单多一颗是下架,少一颗是假入口"
    );
    // 接线缺口与"翻哪一行"必须一起说清楚(否则下一个人只能重新推一遍)
    let flips = contract["flip_lines"]
        .as_array()
        .expect("flip_lines 是数组");
    assert_eq!(flips.len(), facts::WIRING_FLIP_LINES.len());
    assert!(
        flips
            .iter()
            .any(|v| v.as_str().is_some_and(|s| s.contains("reload"))),
        "翻转清单必须点名 reload:{flips:?}"
    );
    assert_eq!(
        contract["missing_consumer"].as_str(),
        Some(facts::MISSING_PIPE_CONSUMER),
        "缺口话术单源在 facts,方言层不许另写一套"
    );
    // 未接线 ⇒ 话术里不许出现"已投递/已优雅退出/已重载配置"
    for (state, text) in &reload.title_for {
        for forbidden in facts::FORBIDDEN_PIPE_CLAIMS {
            assert!(
                !text.contains(forbidden),
                "reload 的「{state}」档出现未接线冒充词「{forbidden}」:{text}"
            );
        }
    }
    // 方言层刻意不提供 reload 动词:调用它只能拿到明确拒语(不是静默成功)
    let e = quicklook::QuickLook::default()
        .rpc("reload", json!({}))
        .await
        .expect_err("方言层不该有 reload 这个动词");
    assert!(
        e.to_string().contains("unknown quicklook dialect method"),
        "拒语必须点名是「未知方法」:{e}"
    );
}

/// **反向谎报闸**:与信使无关的四颗钮,引擎 handler 实测在场 ⇒ 必须 `Wired`。
#[test]
fn pipe_independent_actions_are_declared_servable() {
    for id in facts::PIPE_INDEPENDENT_ACTIONS {
        let a = action(id);
        assert_eq!(
            a.served,
            ActionSupport::Wired,
            "{id} 的引擎 handler 实测在场(行号见 facts::PIPE_INDEPENDENT_ACTIONS 注),标 Unwired 是反向谎报"
        );
        assert_eq!(
            a.scope,
            ActionScope::Module,
            "{id} 的宾语不是某个版本,不许标 Version(标了会掉进版本行且要一个没人传的 version)"
        );
    }
    // 导入链的引擎事实(`MODULES.md §6.1` 第 2 条):served=Wired 且 scope=Module
    let imp = action("import_local");
    assert_eq!(
        imp.proof_class,
        ProofClass::SyncReceipt,
        "复制与落账是同步可回读的事实,不许写「无法确认送达」"
    );
    assert_eq!(
        facts::IMPORTED_TOKEN_NOTE,
        "imported-<sha256 前 12 hex>",
        "导入兜底名的口径单源(tree.rs:363-387 已认这一档)"
    );
    // 百工"只闸不补"这条差异必须落在话术上(否则用户以为残缺包也能收)
    let stopped = imp.phrase_for("stopped");
    assert!(
        stopped.contains(facts::PORTABLE_MARK) && stopped.contains("不收"),
        "导入钮要把拒收缺标记这件事说出口:{stopped}"
    );
}

/// 无窗模块的 terminate 话术(本地复刻 `terminate_action.rs` 的判据表:注册行归主会话,
/// 那条闸今天扫不到本家,所以本波就得钉住,不能等注册后才发现话术不合格)。
#[test]
fn terminate_button_meets_the_declared_surface_rules() {
    let a = action("terminate_external");
    let has_window = spec().has_main_window
        || spec().process.window_class.is_some()
        || spec().process.window_title_like.is_some();
    assert!(!has_window, "本家是托盘程序:三个寻窗信号必须全空");
    assert_eq!(a.id, "terminate_external");
    assert_eq!(a.label, "结束外部实例", "钮名与在册各家同词");
    assert_eq!(a.proof_class, ProofClass::SyncReceipt);
    assert_eq!(a.proof_class.phrase(), "已执行(后端同步回执)");
    assert_eq!(
        a.title_for.iter().filter(|(k, _)| k == "external").count(),
        1,
        "同一档写两遍必然漂移"
    );
    let ext = a.phrase_for("external");
    for must in [
        "先弹确认框",
        "完整路径",
        "本次只结束你选中的那一个",
        "同名实例不止一个时确认框会列出其余 pid",
        "子孙只报告、不结束",
        "永久拒杀名单",
        "不给强行继续",
        "以回执为准",
        // 无窗档必说的两句(承诺优雅退出就是假话)
        "没有窗口可投",
        "当场强杀",
    ] {
        assert!(
            ext.contains(must),
            "terminate 的 external 档缺必含句「{must}」:{ext}"
        );
    }
    for forbidden in [
        "默认先请它自行退出",
        "默认先优雅",
        "成功",
        "已杀掉",
        "杀掉了",
        "已全部结束",
        "都结束了",
        "保证结束",
        "一定能",
    ] {
        assert!(
            !ext.contains(forbidden),
            "terminate 的 external 档命中禁止词「{forbidden}」:{ext}"
        );
    }
    // 状态覆盖:漏一档就会回落到兜底句"已执行(后端同步回执)"= 什么都没做却像做了
    for state in [
        "external",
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
            "terminate 缺「{state}」档话术"
        );
    }
    // 非 external 档不许假装有目标,也不许许诺只有在场才成立的确认流程
    for (state, text) in &a.title_for {
        if state == "external" {
            continue;
        }
        assert!(
            !text.contains("先弹确认框"),
            "{state} 档许诺了只有在场才走得通的流程:{text}"
        );
        assert!(
            ["这颗钮只针对", "按「刷新」", "没有可结束的目标"]
                .iter()
                .any(|m| text.contains(m)),
            "{state} 档既没说清宾语也没指向刷新:{text}"
        );
    }
}

/// 全动作面的冒充词扫描(预览/唤窗/命运三条红线,一张表扫干净)。
#[test]
fn no_button_promises_preview_or_a_settings_window() {
    let ids: Vec<&str> = spec().actions.iter().map(|a| a.id.as_str()).collect();
    for fake in [
        "preview",
        "toggle_preview",
        "invoke_preview",
        "open_window",
        "open_settings",
        "show_settings",
        "create_shortcut",
        "open_config_dir",
        "set_active",
        "uninstall",
    ] {
        assert!(
            !ids.contains(&fake),
            "声明面出现了上游没有/百工做不到/类型化入口已覆盖的动词「{fake}」:{ids:?}"
        );
    }
    for a in &spec().actions {
        for (state, text) in &a.title_for {
            for forbidden in facts::FORBIDDEN_PREVIEW_CLAIMS
                .iter()
                .chain(facts::FORBIDDEN_FATE_CLAIMS)
            {
                assert!(
                    !text.contains(forbidden),
                    "{} 的「{state}」档出现冒充词「{forbidden}」:{text}",
                    a.id
                );
            }
        }
    }
    // 无独立配置目录 ⇒ config_dir 必须空串,且没有 open_config_dir 钮(填假记号 = 拿半截路径撞 explorer)
    assert_eq!(
        spec().config_dir,
        "",
        "配置随 portable.lock 落在版本目录本体"
    );
    assert!(spec().shortcut_name.is_empty(), "hanxi 无建快捷方式 RPC");
    assert!(!spec().has_main_window, "托盘应用没有可唤主窗");
    assert!(!spec().has_stdout_log, "hanxi 全包 StdoutPipe 零命中");
    // 指引本身要有落脚处:退出口告示与方言契约都在
    let adv = &spec().quit_advisory;
    assert!(
        adv.contains("空格") && adv.contains("托盘"),
        "预览由谁发起这条事实必须上屏:{adv}"
    );
    assert!(
        !adv.contains("管道") && !adv.contains("优雅"),
        "退出告示不许承诺未接线的机制:{adv}"
    );
}

/// 驻留/提权/共享三条政策的声明位齐不齐(各归各的位,不许互相顶替)。
#[test]
fn residency_and_elevation_axes_are_separate() {
    let p = &spec().process;
    assert!(
        p.detached_ok,
        "hanxi 的默认政策是「独立常驻」(store.go:20 + service.go:441)"
    );
    assert!(
        !spec().quirks.contains(Quirks::NO_KILL_ON_EXIT),
        "本家进程在作业圈内,靠的是 AllowKillOnClose 开关,不是「杀不到」(纠正 spec-draft-a.md:64)"
    );
    assert!(
        !spec().quirks.contains(Quirks::ELEVATE),
        "运行期不需要管理员(hanxi quicklook 全包 elevat/管理员/runas/740 零命中)"
    );
    assert!(
        !spec().install_channel.requires_elevation(),
        "安装期不要管理员 —— 与上一条是**两条轴**,这里都成立才敢说不提权"
    );
    assert!(
        !spec().quirks.contains(Quirks::SINGLE_INSTANCE_GLOBAL),
        "互斥体是会话级裸名(probe_windows.go:11-14),置位就是宣称跨会话可见"
    );
    assert!(
        spec().quirks.contains(Quirks::EXTERNAL_INSTANCES),
        "外部实例分档是一等事实(instance.go:21、service.go:420-423/462-476)"
    );
    assert_eq!(
        spec().idle_policy,
        IdlePolicy::Never,
        "开机常驻本性:不因闲退出"
    );
    assert!(
        !spec().idle_requires_window_closed,
        "Never 档不巡检,本位无意义"
    );
    assert!(
        !spec().data_dir_shared_with_upstream,
        "配置随版本目录,不共享"
    );
    assert!(
        !spec().radar_opt_out,
        "hanxi 实现了 UpdateChecker(module.go:103-108)"
    );
    assert_eq!(spec().update.radar, RadarPolicy::StableOnly);
    assert!(
        p.args.is_empty() && p.env.is_empty(),
        "无参拉起 + 零 env 注入(instance.go:125)"
    );
    assert!(
        p.spawn_flags.is_empty(),
        "GUI 子系统程序,不做窗口干预(instance.go:124)"
    );
    assert_eq!(
        p.mutex.as_deref(),
        Some(facts::SINGLE_INSTANCE_MUTEX),
        "互斥体名同时是就绪判据与 external 分档的唯一信号"
    );
    assert!(
        p.ready_probe.is_none(),
        "句柄因子现形状装不下(同 openidea/bcu/ccswitch)"
    );
    assert!(p.data_relocate.is_none(), "便携语义天然不改道");
    assert!(
        p.window_class.is_none() && p.window_title_like.is_none(),
        "无窗可对账"
    );
    assert!(
        spec().uninstall_advisory.contains("设置一并删除"),
        "配置住在版本目录里,这句必须说:{}",
        spec().uninstall_advisory
    );
}

#[test]
fn stable_head_skips_the_prerelease_row() {
    let rows: Vec<facts::VersionRow> = facts::GATE_PASSING_VERSIONS
        .iter()
        .map(|v| facts::VersionRow {
            version: v,
            pre_release: facts::PRERELEASE_IN_LIST.contains(v),
        })
        .collect();
    assert_eq!(
        facts::stable_head(rows.iter()),
        Some("4.6.0"),
        "2026-12-06 实测的稳定档头"
    );
    // 只剩预发布一条时必须判"无法判定",不许把表头当稳定档
    let only_pre = [facts::VersionRow {
        version: "4.1.0",
        pre_release: true,
    }];
    assert_eq!(
        facts::stable_head(only_pre.iter()),
        None,
        "check_update.go:33-38 取的是首个非 IsPre,不是表头"
    );
}

/// 目录条目与注册行的对外字段(主会话代改注册行时照这份原文,别现场再裁一遍)。
#[test]
fn catalog_entry_is_pretrimmed_per_registry_rule() {
    let e: &CatalogEntry = &quicklook::spec::ENTRY;
    assert_eq!(e.id, "quicklook");
    assert_eq!(e.name_cn, "QuickLook"); // catalog.go:428
    assert_eq!(e.category, "desktop"); // catalog.go:430 + navigation.ts:217 + module.go:64
    assert_eq!(e.kind, KindTag::Hosted);
    assert!(!e.hidden);
    // D32/D41' 口径:取到首个「：」为止,尾部附注整段丢弃
    assert_eq!(e.description, "开源空格秒预览工具 QuickLook");
    assert!(
        !e.description.contains('：') && !e.description.contains(':'),
        "裁剪后不许残留分隔符:{}",
        e.description
    );
    assert!(
        !e.description.contains("命名管道"),
        "「：」后那段恰好含未接线的机制名,按口径丢弃即天然不背书:{}",
        e.description
    );
    assert!(
        e.description.contains(' '),
        "悬停文案得是「是什么的一句话」,不是裸名称:{}",
        e.description
    );
    assert_ne!(
        e.description, e.name_cn,
        "registry 的形态闸只挡「复读名称」,这里得自己不相等"
    );
    assert!(
        e.aliases.first().is_some_and(|a| *a == "quicklook"),
        "别名首词恒为 id 本身"
    );
    assert!(e.aliases.contains(&"空格预览"), "机主的中文叫法要搜得到");
    assert_eq!(e.wave, 1);
}

/// 方言层已知方法零 IO 可达、每条都带出处;未知方法必须**明确失败**(不 panic、不假成功)。
#[tokio::test]
async fn dialect_methods_are_pure_and_unknown_ones_refuse() {
    for m in [
        "preview.contract",
        "pipe.contract",
        "quit.params",
        "feed.integrity",
        "layout.contract",
        "import.contract",
        "lifecycle.timings",
        "license.note",
    ] {
        let v = dialect(m).await;
        assert!(v.is_object(), "{m} 应投影一个对象");
        assert!(
            v.get("proof").and_then(Value::as_str).is_some(),
            "{m} 的每条投影都要带出处"
        );
    }
    let e = quicklook::QuickLook::default()
        .rpc("nonexistent.verb", json!({}))
        .await
        .expect_err("未知方言方法必须报错");
    assert!(
        e.to_string().contains("unknown quicklook dialect method"),
        "拒语口径:{e}"
    );
    // 性质结论对外可见:预览不由百工发起,且它与"没有唤窗钮"是同一份事实
    let pc = dialect("preview.contract").await;
    assert_eq!(pc["baigong_sends_preview"], json!(false));
    assert_eq!(pc["hanxi_pipe_words"], json!(["Quit", "Reload"]));
    assert_eq!(
        pc["no_open_window"].as_str().is_some(),
        !spec().has_main_window
    );
    let q = dialect("quit.params").await;
    assert_eq!(
        q["signal_today"],
        json!("Immediate"),
        "未接线时不许演优雅通道"
    );
    assert_eq!(q["grace_consumed"], json!(false), "Immediate 档不消耗宽限");
    // 解包可行性也得到处可见(与草案相反的那条结论)
    let lc = dialect("layout.contract").await;
    assert_eq!(lc["dir_entries_use_backslash"], json!(true));
    assert_eq!(lc["max_path_limit"], json!(facts::MAX_PATH_LIMIT));
    const { assert!(!facts::PACKAGES_UNPACKABLE, "本家走既有 PortableZip 通道") };
}

// ─────────────────────────────────────────────────────────────────────────
// 5. 真机解包靶(**默认不跑**,零触碰上游资产与机主文件)
// `cargo test -p bg-modules --test quicklook_spec -- --ignored --nocapture`
//
// 为什么需要它:`facts::PACKAGES_UNPACKABLE = false` 是与草案相反的结论(草案说这一家
// 走不了通用解包链),静态依据有两条(zip 2.6.1 的 is_dir 认反斜杠、canonicalize 出 `\\?\`),
// 但"结论相反"这种话必须有实测兜底。这里**自造两份 zip** 落在 OS 临时目录:
// A. 复刻实测形制:平铺根 + 三锚点 + **反斜杠结尾的目录条目**(Go archive/zip 翻车的那一档);
// B. 深路径:条目名本身超 260 ⇒ 验 `\\?\` 那条是否真在生产路径上生效。
// 解完即用 `layout.required`/`locate_anchor` 跑真闸,然后整目录删掉,仓库与临时区零残留。
// ─────────────────────────────────────────────────────────────────────────

/// 最小 stored(不压缩)zip 写入器:只需产出"名字带反斜杠的条目"这一件事,
/// 所以手拼本地头 + 中央目录 + EOCD,零第三方依赖(全仓无 zip 写侧依赖)。
fn stored_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data) in entries {
        let off = out.len() as u32;
        let crc = crc32(data);
        let nb = name.as_bytes();
        out.extend_from_slice(&[0x50, 0x4b, 0x03, 0x04]);
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed
        out.extend_from_slice(&0u16.to_le_bytes()); // flags
        out.extend_from_slice(&0u16.to_le_bytes()); // method = store
        out.extend_from_slice(&0u16.to_le_bytes()); // time
        out.extend_from_slice(&0u16.to_le_bytes()); // date
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(nb.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra len
        out.extend_from_slice(nb);
        out.extend_from_slice(data);

        central.extend_from_slice(&[0x50, 0x4b, 0x01, 0x02]);
        central.extend_from_slice(&20u16.to_le_bytes()); // version made by
        central.extend_from_slice(&20u16.to_le_bytes()); // version needed
        central.extend_from_slice(&0u16.to_le_bytes()); // flags
        central.extend_from_slice(&0u16.to_le_bytes()); // method
        central.extend_from_slice(&0u16.to_le_bytes()); // time
        central.extend_from_slice(&0u16.to_le_bytes()); // date
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(nb.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // extra
        central.extend_from_slice(&0u16.to_le_bytes()); // comment
        central.extend_from_slice(&0u16.to_le_bytes()); // disk
        central.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
        let ext: u32 = if name.ends_with('\\') || name.ends_with('/') {
            0x10 // FILE_ATTRIBUTE_DIRECTORY
        } else {
            0
        };
        central.extend_from_slice(&ext.to_le_bytes());
        central.extend_from_slice(&off.to_le_bytes());
        central.extend_from_slice(nb);
    }
    let cd_off = out.len() as u32;
    out.extend_from_slice(&central);
    let cd_len = out.len() as u32 - cd_off;
    out.extend_from_slice(&[0x50, 0x4b, 0x05, 0x06]);
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&cd_len.to_le_bytes());
    out.extend_from_slice(&cd_off.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

/// CRC-32(IEEE,逐位无表:只在 `#[ignore]` 靶里跑几个小条目,不追吞吐)。
fn crc32(data: &[u8]) -> u32 {
    let mut crc = !0u32;
    for byte in data {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

#[test]
#[ignore = "会写盘(OS 临时目录里自造的 zip,解完即删;零触碰上游资产与机主文件)。跑法:cargo test -p bg-modules --test quicklook_spec -- --ignored --nocapture"]
#[cfg(windows)]
fn backslash_directory_entries_and_deep_paths_survive_unpack() {
    use std::path::Path;

    // 深条目:名字**本身**就超 MAX_PATH(260),复刻 QuickLook.Plugin 插件树的形状
    // (实测最长条目名 103 字符,见 facts::MEASURED_PACKAGES;这里故意造一根更长的,
    //  测的是"落位根 + 深条目"合起来撞线时,引擎的 canonicalize 那条 verbatim 道顶不顶得住)
    let seg = "QuickLook.Plugin.MarkdownViewer.runtimes.win-arm64.native";
    let mut deep = String::from("QuickLook.Plugin\\");
    while deep.chars().count() + seg.chars().count() + "\\WebView2Loader.dll".len() <= 300 {
        deep.push_str(seg);
        deep.push('\\');
    }
    deep.push_str("WebView2Loader.dll");
    assert!(
        deep.chars().count() > 260,
        "靶子得真够深才有意义:{}",
        deep.chars().count()
    );

    let entries: Vec<(String, Vec<u8>)> = vec![
        ("QuickLook.exe".to_string(), b"PE-MZ\x00\x01".to_vec()),
        ("portable.lock".to_string(), b"x".to_vec()),
        ("QuickLook.Native64.dll".to_string(), b"DLL!".to_vec()),
        // 反斜杠结尾的目录条目(hanxi 在 Go archive/zip 上翻车的那一档)
        (
            "QuickLook.Plugin\\QuickLook.Plugin.AppViewer\\".to_string(),
            Vec::new(),
        ),
        (
            "QuickLook.Plugin\\QuickLook.Plugin.AppViewer\\QuickLook.ApkReader.dll".to_string(),
            b"inner".to_vec(),
        ),
        (deep.clone(), b"deep".to_vec()),
    ];
    let refs: Vec<(&str, &[u8])> = entries
        .iter()
        .map(|(n, d)| (n.as_str(), d.as_slice()))
        .collect();

    let dir = std::env::temp_dir().join(format!("baigong-quicklook-spec-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("建临时目录");
    let pkg = dir.join("pkg.zip");
    std::fs::write(&pkg, stored_zip(&refs)).expect("写自造 zip");

    let result = (|| -> Result<(), String> {
        let dest = dir.join("staging");
        bg_artifact::unpack::unpack_zip(
            &pkg,
            &dest,
            &bg_artifact::Cancel::new(),
            DiskBudget::default(),
        )
        .map_err(|e| format!("unpack_zip 失败:{e}"))?;
        // 三锚点 + 反斜杠条目下的文件 + 深路径文件都该真落盘
        for rel in [
            "QuickLook.exe",
            "portable.lock",
            "QuickLook.Native64.dll",
            r"QuickLook.Plugin\QuickLook.Plugin.AppViewer\QuickLook.ApkReader.dll",
        ] {
            let p = dest.join(rel);
            std::fs::metadata(&p).map_err(|e| format!("{rel} 没落盘:{e}"))?;
        }
        let deep_path = Path::new(&dest).join(&deep);
        let md = std::fs::metadata(&deep_path)
            .map_err(|e| format!("深路径条目({} 字符)没落盘:{e}", deep.chars().count()))?;
        assert_eq!(md.len(), 4, "深路径文件内容长度不符");
        // 目录条目不该被当成 0 字节文件落(hanxi 的原始坑形制)
        let as_dir = Path::new(&dest).join(r"QuickLook.Plugin\QuickLook.Plugin.AppViewer");
        assert!(as_dir.is_dir(), "反斜杠结尾的条目应按目录落地");
        assert!(
            !Path::new(&dest)
                .join("QuickLook.Plugin\\QuickLook.Plugin.AppViewer\\")
                .is_file(),
            "不许出现「目录名当文件落」的 0 字节残留"
        );
        // 最后用本家 spec 的真实闸再跑一遍:锚点定位 + 必含件自检
        let layout = spec().layout.clone();
        bg_artifact::tree::locate_anchor(&dest, &layout)
            .map_err(|e| format!("locate_anchor 拒了本家 layout:{e}"))?;
        bg_artifact::tree::check_required(&dest, &layout)
            .map_err(|e| format!("check_required 拒了本家三锚点:{e}"))?;
        Ok(())
    })();

    std::fs::remove_dir_all(&dir).ok();
    match result {
        Ok(()) => println!("解包靶:反斜杠目录条目 + >260 深路径 + 三锚点全过 ⇒ PACKAGES_UNPACKABLE=false 成立"),
        Err(e) => panic!("解包靶失败(说明 facts::PACKAGES_UNPACKABLE 的结论要改写,且 PortableZip 通道对本家不成立):{e}"),
    }
}
