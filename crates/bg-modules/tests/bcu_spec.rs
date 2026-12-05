//! bcu spec/方言的**离线判据闸** —— 零网络、零下载、零进程、零磁盘(档案 #32)。
//!
//! 资产名 fixture 全部来自 **2026-12-06 的 GitHub API 全量拉取**
//! (`api.github.com/repos/BCUninstaller/Bulk-Crap-Uninstaller/releases?per_page=100` →
//! 72 条 release、逐条资产名与 `digest` 字段;按任务书**没有下载任何包文件**),
//! 上游源码行号取证走 Contents API(`EntryPoint.cs`/`app.manifest`/`BCU-launcher/main.cpp`/
//! `PortableSettingsProvider.cs`/`publish.bat` @ v6.2)。已收编的实测形制:
//! - `BCUninstaller_6.2.0_portable.zip`(v6.2,digest 在案)
//! - `BCUninstaller_6.1.0.1_portable.zip`(四段版本)
//! - `BCUninstaller_6.0.0_portable-x64.zip`(**唯一带 -x64 的实测形态**)
//! - `BCUninstaller_6.3.0_portable.7z`(**最新发布换成了 7z**)
//! - `BCUninstaller_5.9.0_net6.0-windows10.0.18362.0.zip`(旧框架目标)
//! - `BCUninstaller_5.8_portable.zip`(**两段版本名,被形状闸挡掉**)
//! - `BCUninstaller_5.5.0_archive.zip`、`Localisation_Pack_6.2.0.zip`、`BCU_Localisation_Pack_5.8.1.zip`、
//!   `BCU.Localisation.Pack.5.8.zip`、`BCUninstaller_6.2.0_setup.exe`(实测在场,一律不放行)
//!
//! **为什么不依赖注册表**:bcu 的 `pub mod bcu;` 由主会话代加(lib.rs 归他人),本闸用
//! `#[path]` 把 `spec.rs`/`facts.rs` 直接编进测试 crate,配一个 `registry` 别名模块解
//! `crate::registry::CatalogEntry`。注册行落地后可以把这两行 include 换成
//! `use bg_modules::bcu::{facts, spec};`,**判据一字不改**。
#![allow(dead_code)] // facts.rs 里若干常量是给装配根/后续波用的,今天没消费点不等于死码

use bg_artifact::fetch::Asset;
use bg_artifact::spec::{
    ActionScope, ActionSupport, IdlePolicy, InstalledProof, Messenger, ProofClass, Quirks,
    QuitSignal, RadarPolicy, Residue, ToolAction,
};

mod registry {
    // spec.rs 里的 `crate::registry::CatalogEntry` 在测试 crate 里落到这里
    pub use bg_modules::registry::{CatalogEntry, KindTag};
}

#[path = "../src/bcu/facts.rs"]
mod facts;
#[path = "../src/bcu/spec.rs"]
mod spec;

use facts::Variant;

fn spec() -> &'static bg_artifact::spec::Spec {
    &spec::SPEC
}

/// 资产行构造器(字段形照 `bg_artifact::fetch::Asset`;digest 传 GitHub API 原样串)。
fn asset(name: &str, digest: Option<&str>) -> Asset {
    Asset {
        name: name.into(),
        url: format!("https://api.github.com/repos/BCUninstaller/Bulk-Crap-Uninstaller/releases/assets/{name}"),
        browser: None,
        size: Some(79_654_760),
        digest: digest.map(str::to_string),
    }
}

fn action(id: &str) -> ToolAction {
    spec()
        .actions
        .iter()
        .find(|a| a.id == id)
        .unwrap_or_else(|| panic!("bcu 应声明动作 {id}(hanxi 服务面有这一条)"))
        .clone()
}

/// 实测:一条合格 release 的完整资产集(v6.2,GitHub API 原样)。
fn v62_assets() -> Vec<Asset> {
    vec![
        asset(
            "BCUninstaller_6.2.0_net8.0-windows10.0.18362.0.zip",
            Some("sha256:71dba14774e855db69eecc6c65b0939d28647d6883593c86115d1e96480b11b6"),
        ),
        asset(
            "BCUninstaller_6.2.0_portable.zip",
            Some("sha256:93f6c3543fdffa02159967decfb887e035b3904a7d9087f3e5d806bbf06c7b78"),
        ),
        asset(
            "BCUninstaller_6.2.0_setup.exe",
            Some("sha256:f0a28736925efb89146a1259ecdd08904a92d2d8ee42a3aed1f9b3ccbf0cd28a"),
        ),
        asset(
            "Localisation_Pack_6.2.0.zip",
            Some("sha256:eb30f292adffb416185876c5f16e4eb542c5603647d86e099b5e2323b7e08263"),
        ),
    ]
}

// ───────────────────────── 1. 资产名形制(表驱动,含不该放行的变体)─────────────────────────

#[test]
fn asset_name_shapes_are_classified_from_measured_upstream_names() {
    let cases: &[(&str, Variant)] = &[
        // 实测在场:65 枚 zip 便携 + 1 枚 -x64 + 4 枚 7z + 10 枚 fdd + 73 枚 setup.exe
        ("BCUninstaller_6.2.0_portable.zip", Variant::Portable),
        ("BCUninstaller_6.1.0.1_portable.zip", Variant::Portable),
        ("BCUninstaller_6.0.0_portable-x64.zip", Variant::Portable),
        ("BCUninstaller_5.9.0_portable.zip", Variant::Portable),
        ("BCUninstaller_6.3.0_portable.7z", Variant::Portable7z),
        ("BCUninstaller_5.2_portable.7z", Variant::Portable7z),
        (
            "BCUninstaller_6.2.0_net8.0-windows10.0.18362.0.zip",
            Variant::Fdd,
        ),
        (
            "BCUninstaller_5.9.0_net6.0-windows10.0.18362.0.zip",
            Variant::Fdd,
        ),
        ("BCUninstaller_6.2.0_setup.exe", Variant::Installer),
        ("Localisation_Pack_6.2.0.zip", Variant::Localisation),
        ("BCU_Localisation_Pack_5.8.1.zip", Variant::Localisation),
        ("BCU.Localisation.Pack.5.8.zip", Variant::Localisation),
        // 实测在场的两种噪声:整包归档与无扩展名清单
        ("BCUninstaller_5.5.0_archive.zip", Variant::Other),
        ("SHA256SUMS", Variant::Other),
    ];
    for (name, want) in cases {
        assert_eq!(
            facts::variant_of(name),
            *want,
            "实测资产名 {name} 的形态判定漂了(判据 = hanxi remote.go:50、:55 两条锚定正则)"
        );
    }
}

#[test]
fn engine_pattern_selects_only_the_self_contained_portable_zip() {
    // 版本键取引擎口径:tag 去 v(hanxi 的 tag 两段,所以键是 "6.2" 而资产名是 6.2.0)
    let measured = v62_assets();
    let picked = spec()
        .asset
        .pick(&measured, "6.2")
        .expect("实测主资产必须被选中");
    assert_eq!(picked.name, "BCUninstaller_6.2.0_portable.zip");

    // 不该放行的变体,逐个点名
    for bad in [
        "BCUninstaller_6.2.0_setup.exe",
        "BCUninstaller_6.2.0_net8.0-windows10.0.18362.0.zip",
        "Localisation_Pack_6.2.0.zip",
        "BCUninstaller_5.5.0_archive.zip",
        "SHA256SUMS",
    ] {
        let only = vec![asset(bad, None)];
        assert!(
            spec().asset.pick(&only, "6.2").is_none(),
            "{bad} 不该被 bcu 的资产规则选中"
        );
    }
}

#[test]
fn newest_upstream_release_is_dropped_by_the_7z_form_and_that_is_recorded() {
    // **实况 vs 草案**:上游最新 v6.3(2026-09-07)的便携包是 `.7z`,不是草案写的 zip;
    // 百工今天解不了 7z(bg-artifact/src/tree.rs:250 `Portable7z => Err("7z 链待波3")`),
    // 所以它**必须选不出来** —— 这条断言钉的是"宁可少一版,不下解不了的包"。
    let v63 = vec![
        asset(
            "BCUninstaller_6.3.0_net8.0-windows10.0.18362.0.zip",
            Some("sha256:4bfa602517b0cd4e81519ae12f4fdb087625aa93f2fed5c99f5c049117ce5c17"),
        ),
        asset(
            "BCUninstaller_6.3.0_portable.7z",
            Some("sha256:1ab75c8fdb88cfc8c05012ef21136f35e7c477bb58b7f69d7d3b4495179c5dc3"),
        ),
        asset(
            "BCUninstaller_6.3.0_setup.exe",
            Some("sha256:d89c81f4dd029b4862fc6261262a4a9851a6948827af3e55d54e9a8c53b13d88"),
        ),
        asset(
            "Localisation_Pack_6.3.0.zip",
            Some("sha256:8ebcf7adcc0a24dcfb24b33713c660a75dbdfaad2fb7982df6c98518b18b97a9"),
        ),
    ];
    assert!(
        spec().asset.pick(&v63, "6.3").is_none(),
        "7z 形态不得被 zip 规则放行"
    );
    assert!(
        facts::pick_portable(&v63, "v6.3").is_none(),
        "方言主资产闸同样要挡下 6.3"
    );
    // 而形态判得出来(7z 链落地时靠它翻位,不是重新取证)
    assert_eq!(
        facts::variant_of("BCUninstaller_6.3.0_portable.7z"),
        Variant::Portable7z
    );
}

#[test]
fn glob_is_wider_than_the_hanxi_regex_and_the_dialect_gate_closes_it() {
    // 已知边界缺口(flclash/spec.rs 同款"钉住现状,不许当已收口"):
    // glob `BCUninstaller_*_portable*.zip` 会放行上游从未产出的 `_portable-any.zip`,
    // hanxi 的锚定正则 `remote.go:50` 不会 ⇒ 收紧靠方言的四闸(pick_portable)。
    let odd = vec![asset(
        "BCUninstaller_6.2.0_portable-any.zip",
        Some(&"a".repeat(64)),
    )];
    assert!(
        spec().asset.pick(&odd, "6.2").is_some(),
        "现状:引擎 glob 判据比 hanxi 正则宽(翻转点=引擎补 anchored_version)"
    );
    assert!(
        facts::pick_portable(&odd, "v6.2").is_none(),
        "方言侧必须挡下这个形制外名字(实测上游零产出)"
    );
}

// ───────────────────────── 2. 摘要档(官方 sha256 硬闸)─────────────────────────

#[test]
fn digest_gate_keeps_only_official_sha256() {
    let long64 = "9".repeat(64);
    let cases: &[(&str, Option<&str>, bool)] = &[
        ("GitHub 原样串", Some(&format!("sha256:{long64}")), true),
        ("大写算法名", Some(&format!("SHA256:{long64}")), true),
        ("裸 64 hex", Some(&long64), true),
        ("大写 hex 也可", Some(&long64.to_uppercase()), true),
        ("无摘要(实测 62 枚便携资产如此)", None, false),
        ("空串", Some(""), false),
        ("弱摘要 sha1", Some("sha1:aaa1"), false),
        ("短 sha256", Some("sha256:abc123"), false),
        ("表外算法", Some("sha512:bbb"), false),
    ];
    for (why, digest, want) in cases {
        assert_eq!(
            facts::official_sha256(*digest).is_some(),
            *want,
            "摘要档判据异常({why})——hanxi remote.go:31-33、:218-221 + manager.go:222-227「缺失一律拒装」"
        );
    }
}

#[test]
fn missing_digest_drops_the_whole_release_not_just_the_variant() {
    // hanxi remote.go:174-179:主资产选不出 ⇒ 整条 release 不入列表(「首选形态的完整性不能降级」);
    // 实测 72 条里只有 4 条(6.2/6.1/6.0/5.9)带 digest,版本表短的直接原因就在这条闸。
    let no_digest = vec![asset("BCUninstaller_6.2.0_portable.zip", None)];
    assert!(facts::pick_portable(&no_digest, "v6.2").is_none());
    // 反过来:精简版缺 digest 只让**变体**不可用,主资产照常入列(remote.go:191-197)
    let mut mixed = v62_assets();
    if let Some(fdd) = mixed.iter_mut().find(|a| a.name.contains("_net8.0")) {
        fdd.digest = None;
    }
    assert!(
        facts::pick_portable(&mixed, "v6.2").is_some(),
        "主资产不受变体缺摘要影响"
    );
    assert!(
        facts::pick_fdd(&mixed, "v6.2").is_none(),
        "缺摘要的精简版不提供(FddName 空)"
    );
}

// ───────────────────────── 3. portable / fdd 两变体判定 ─────────────────────────

#[test]
fn version_authority_is_the_asset_name_not_the_tag() {
    // hanxi version/models.go:5-6 原文:「tag 只有两段（v6.2），真实版本号在资产名
    //（6.2.0 / 6.1.0.1 三段或四段），本包以资产名版本号为准、tag 只做一致性校验」
    assert_eq!(
        facts::asset_version("BCUninstaller_6.1.0.1_portable.zip"),
        Some("6.1.0.1")
    );
    assert_eq!(
        facts::asset_version("BCUninstaller_6.2.0_portable.zip"),
        Some("6.2.0")
    );
    assert_eq!(
        facts::asset_version("BCUninstaller_6.2.0_net8.0-windows10.0.18362.0.zip"),
        Some("6.2.0")
    );
    // 实测:tag 去 v = "6.2" ≠ 资产版本 "6.2.0",两者靠按段前缀对位而不是相等
    assert_ne!("6.2", "6.2.0");

    // 版本形状闸:3~4 段(hanxi remote.go:57-58 plainVersionRe)
    for ok in ["6.2.0", "6.1.0.1", "5.9.0", "10.11.12.13"] {
        assert!(facts::is_plain_version(ok), "{ok} 该过形状闸");
    }
    // 实测在场的两段版本名(v5.8 及更早)与各种噪声:一律出局
    for bad in [
        "5.8",
        "6",
        "6.2.0-beta",
        "v6.2.0",
        "6.2.0.1.2",
        "",
        "6..2.0",
    ] {
        assert!(!facts::is_plain_version(bad), "{bad} 不该过形状闸");
    }
    assert_eq!(
        facts::asset_version("BCUninstaller_5.8_portable.zip"),
        None,
        "两段版本名出局"
    );
    assert_eq!(
        facts::asset_version("BCUninstaller_6.3.0_portable.7z"),
        None,
        "7z 不属可安装形态"
    );
}

#[test]
fn tag_prefix_gate_blocks_version_drift_but_accepts_both_tag_shapes() {
    // hanxi remote.go:116-124 matchTagPrefix(原注「防未来串版」)
    let pass = [
        ("v6.2", "6.2.0"),   // 实测:两段 tag + 三段资产
        ("v6.1", "6.1.0.1"), // 实测:两段 tag + 四段资产
        ("v5.8.3", "5.8.3"), // 实测:22 条三段 tag 里的一条,与资产全等
        ("6.0", "6.0.0"),    // 无 v 前缀形(rustdesk 家族同款 tag,闸不该只认带 v)
        ("v6.2", "6.2"),     // 全等档
    ];
    for (tag, ver) in pass {
        assert!(
            facts::tag_matches_asset(tag, ver),
            "{tag} 与 {ver} 该判一致"
        );
    }
    for (tag, ver) in [
        ("v6.2", "6.20.0"), // contains 会误放行,按段前缀不会
        ("v6.3", "6.2.0"),
        ("", "6.2.0"),
        ("v", "6.2.0"),
    ] {
        assert!(
            !facts::tag_matches_asset(tag, ver),
            "串版防线漏了:tag={tag:?} 资产={ver}"
        );
    }
}

#[test]
fn fdd_recommendation_is_bounded_by_what_hanxi_actually_probes() {
    // bcu.ts:68-70 + models.go:19-21:有 .NET 8 桌面运行时 → 精简版,没有 → 自包含便携
    assert_eq!(facts::recommended_variant(true), Variant::Fdd);
    assert_eq!(facts::recommended_variant(false), Variant::Portable);
    assert_eq!(facts::VARIANT_FDD_LABEL, "精简版");
    assert_eq!(facts::VARIANT_PORTABLE_LABEL, "便携版");
    // **实测缺口**:v5.9 的精简版目标框架是 net6.0,而 hanxi 只报 HasNet8 一个布尔
    // → 按版本推荐必须逐资产核框架,不许拿全局布尔冒充逐版本事实
    assert_eq!(
        facts::target_framework("BCUninstaller_5.9.0_net6.0-windows10.0.18362.0.zip").as_deref(),
        Some("net6.0")
    );
    assert_eq!(
        facts::target_framework("BCUninstaller_6.2.0_net8.0-windows10.0.18362.0.zip").as_deref(),
        Some("net8.0")
    );
    assert_eq!(
        facts::target_framework("BCUninstaller_6.2.0_portable.zip"),
        None
    );
}

#[test]
fn dialect_asset_gates_agree_with_the_declared_pattern() {
    // 声明面(spec.asset.pattern)与方言面(facts::variant_of)必须指同一枚资产:
    // 漂了就是"引擎下一个包、方言校验另一个包"的摘要错配(事故 #146 同族)
    assert_eq!(spec().asset.pattern(), facts::PORTABLE_PATTERN);
    let measured = v62_assets();
    let picked = facts::pick_portable(&measured, "v6.2").expect("实测合格主资产");
    let by_engine = spec().asset.pick(&measured, "6.2").expect("同上");
    assert_eq!(picked.name, by_engine.name);
    assert_eq!(
        facts::asset_version(&picked.name),
        Some("6.2.0"),
        "方言从资产名取出的版本号要与实测逐字一致(权威来源是名字而不是 tag 的 6.2)"
    );
}

// ───────────────────────── 4. 布局锚点:双层锚定(反锚定谱)─────────────────────────

#[test]
fn launch_anchor_is_the_inner_body_while_the_layout_gate_watches_the_launcher() {
    let s = spec();
    // 两枚路径**刻意不同**:锚点闸看外层(checkLayout 只 stat 根),托管启动指内层真身
    assert_eq!(s.layout.anchor, facts::EXE_OUTER);
    assert_eq!(s.process.exe, facts::EXE_INNER_REL);
    assert_ne!(
        s.layout.anchor, s.process.exe,
        "外层是接力启动器(实测 publish.bat:39 + BCU-launcher/main.cpp:95),当生命周期锚点必被误判 external"
    );
    // 上游只 stat 根,从不回看包装目录 ⇒ 禁剥壳;版本目录前缀照 hanxi manager.go:24-28
    assert!(
        s.layout.anchor_at_root,
        "bcu 的便携包 exe 恒在根(实测),不许剥壳找"
    );
    assert_eq!(s.layout.tree_prefix, "bcu_");
    assert!(
        s.layout.required.is_empty(),
        "必含件只信真实包中央目录实测;本轮禁下载包文件,宁可少拒不照实现反推夹具(#146)"
    );
    assert_eq!(s.layout.fallback, None);

    // resolve_exe 的三档优先级(hanxi manager.go:319-333 ResolveExe:真身优先,老布局回退外层)
    assert_eq!(facts::resolve_exe(true, true), Some(facts::EXE_INNER_REL));
    assert_eq!(facts::resolve_exe(false, true), Some(facts::EXE_OUTER));
    assert_eq!(facts::resolve_exe(true, false), Some(facts::EXE_INNER_REL));
    assert_eq!(
        facts::resolve_exe(false, false),
        None,
        "两者皆缺就是损坏安装"
    );
}

#[test]
fn identity_and_upstream_facts_match_first_party_sources() {
    let s = spec();
    // 互斥体名 = 上游源码常量原文(实测 EntryPoint.cs:29),含 Global 前缀
    assert_eq!(
        s.process.mutex.as_deref(),
        Some("Global\\BCU-singleinstance")
    );
    assert_eq!(
        s.process.mutex.as_deref(),
        Some(facts::SINGLE_INSTANCE_MUTEX)
    );
    // 设置与卸载历史随套件(实测 PortableSettingsProvider.cs:89-101)⇒ 没有独立配置目录
    assert_eq!(facts::SETTINGS_NAME, "BCUninstaller.settings");
    assert!(
        s.config_dir.is_empty(),
        "config_dir 非空就是替上游编一个不存在的门"
    );
    assert!(
        !s.data_dir_shared_with_upstream,
        "数据随版本目录走,不连带用户自装副本"
    );
    // 仓库身份(实测 owner/name;hanxi remote.go:24-25 记的是改名后的最终归属)
    assert_eq!(s.repo_url, facts::REPO_URL);
    match &s.source {
        bg_artifact::spec::Source::Github { owner, name } => {
            assert_eq!(
                (owner.as_str(), name.as_str()),
                ("BCUninstaller", "Bulk-Crap-Uninstaller")
            );
        }
        other => panic!("bcu 的来源必须是 GitHub Releases,实得 {other:?}"),
    }
    // 快捷方式名取 hanxi 调用点字面量(service.go:583)
    assert_eq!(s.shortcut_name, "BC 卸载工具");
}

#[test]
fn process_rules_carry_no_fork_of_upstream_behaviour() {
    let s = spec();
    // 无参启动(BCU 唯一启动语义 = 无参开窗,service.go:409-413)、无环境注入、无窗口旗
    assert!(
        s.process.args.is_empty(),
        "BCU 没有后台启动 CLI,带参就是自创启动形态"
    );
    assert!(s.process.env.is_empty());
    assert!(
        s.process.spawn_flags.is_empty(),
        "hanxi instance.go:127-128 刻意不干预窗口(零 fork 承诺)"
    );
    // 唤窗走"第二实例即信使",不是伪造 COPYDATA 帧
    assert!(matches!(
        s.process.messenger,
        Some(Messenger::SecondInstance)
    ));
    // 优雅停 = 按 PID 投 WM_CLOSE + 家族 2s 宽限(hanxi instance.go:26-28、80-90)
    assert_eq!(s.process.quit_signal, QuitSignal::WindowClose);
    assert_eq!(
        s.process.grace_ms, None,
        "2s 就是引擎默认档,填数值等于抄第二份"
    );
    assert_eq!(s.process.settle_timeout_ms, None);
    assert_eq!(
        s.process.ready_probe, None,
        "就绪因子是互斥体在场,ReadyProbe 装不下(openidea 同档)"
    );
    assert_eq!(
        facts::READY_TIMEOUT_MS,
        25_000,
        "hanxi service.go:29(自包含 .NET 首启慢,放宽)"
    );
    // "不随宿主关"默认成立(store.go:15-17 + service.go:450):这条**上游默认值**
    // (`facts::FOLLOW_ON_EXIT_DEFAULT = false`)不在这里断言 —— 拿常量做断言恒真,
    // 不钉任何事实(clippy `assertions_on_constants` 当场报)。要钉的是它对百工声明面的
    // **后果**,即上面那条 `detached_ok`(托管实例默认活过宿主);默认值本身取证在 facts.rs 的注释里。
    assert!(s.process.detached_ok);
    // 无固定类名/标题:WinForms 类名不可预测(hanxi prober.go:21-22)
    assert!(s.process.window_class.is_none() && s.process.window_title_like.is_none());
    assert!(s.has_main_window);
    assert!(!s.has_stdout_log, "GUI 子系统程序,hanxi 未接 stdout 管道");
}

// ───────────────────────── 5. 卸载动作:证明什么、不证明什么 ─────────────────────────

#[test]
fn uninstall_only_proves_the_managed_directory_is_gone() {
    let a = action("uninstall");
    // 判据档 = SyncReceipt:删目录是百工自己同步做完、可回读的事实(hanxi manager.go:308-316)
    assert_eq!(a.proof_class, ProofClass::SyncReceipt);
    // 宾语必须是版本:删的是"某一个版本目录",不指名就没有执行资格(不回落当前版本)
    assert_eq!(a.scope, ActionScope::Version);
    // 钮面词形点名宾语,免得与"卸载软件"混读
    assert!(
        a.label.contains("托管目录"),
        "卸载钮必须说清删的是托管目录:{}",
        a.label
    );
    // 运行中拒卸载的前置守卫话术(hanxi service.go:313 + bcu.ts:205)
    assert!(
        a.phrase_for("running")
            .contains(facts::UNINSTALL_RUNNING_GUARD_MARK),
        "running 档要说清先退出:{}",
        a.phrase_for("running")
    );
    assert_eq!(spec().install_channel.residue(), Residue::DirOnly);
    assert_eq!(spec().install_channel.proof(), InstalledProof::DirAnchor);
    // 附注逐字取自 hanxi 前端串(bcu.ts:113):设置与卸载历史随目录一起没,不可恢复
    assert!(spec().uninstall_advisory.contains("不可恢复"));
    assert!(spec().uninstall_advisory.contains("卸载历史"));
}

#[test]
fn no_action_claims_a_real_software_uninstall() {
    // **本模块的核心红线**:百工只调起 BCU 的窗口,不代跑卸载器,也不把"调起"写成"已卸载"。
    // 词表在 facts::FORBIDDEN_UNINSTALL_CLAIMS(hanxi module.go:7 / bcu.ts:177 / MODULES.md:58)。
    let verbs_forbidden = [
        "uninstall_app",
        "run_uninstaller",
        "clean_registry",
        "remove_leftovers",
        "uninstall_software",
    ];
    for a in &spec().actions {
        for f in verbs_forbidden {
            assert!(
                a.id != f,
                "bcu 声明了代跑卸载的动词 {f}:真实软件卸载不在百工执行面里"
            );
        }
        let rows = a
            .title_for
            .iter()
            .map(|(_, t)| t.as_str())
            .chain(std::iter::once(a.label.as_str()))
            .chain(std::iter::once(a.proof_class.phrase()));
        for text in rows {
            for word in facts::FORBIDDEN_UNINSTALL_CLAIMS {
                assert!(
                    !text.contains(word),
                    "{} 档出现冒充词「{word}」:{text}",
                    a.id
                );
            }
        }
    }
    // 卸载相关话术要说明"你在 BCU 里卸掉的软件不受本次删除影响"(方向反过来才不冒充)
    let uninstall = action("uninstall");
    let stopped = uninstall.phrase_for("stopped");
    assert!(
        stopped.contains("不受影响") || stopped.contains("由用户"),
        "卸载档要说清两件事的边界:{stopped}"
    );
    // 并且绝不承诺"已卸载"以外的成功
    for w in ["成功", "已卸载软件", "全部完成"] {
        assert!(!stopped.contains(w), "卸载话术出现谎报词「{w}」:{stopped}");
    }
}

#[test]
fn open_window_never_claims_the_window_actually_came_forward() {
    let a = action("open_window");
    // hanxi running/external 分支拉起信使就回「已唤起 BCU 窗口」,既不等待也不复探
    // (service.go:438-443;上游第二实例发完信号即 return,实测 EntryPoint.cs:53-58)
    assert_eq!(a.proof_class, ProofClass::Unprovable);
    assert_eq!(a.proof_class.phrase(), "已投递(无法确认送达)");
    assert_eq!(
        a.phrase_for("未列状态"),
        "已投递(无法确认送达)",
        "落空档不许空串上屏,也不许冒充已唤起"
    );
    assert!(
        a.phrase_for("running").contains("无法回读"),
        "唤起窗口的不确定性要说出口:{}",
        a.phrase_for("running")
    );
    // 跨层契约:提权指引文案必须含「管理员」关键词(hanxi close_windows.go:29-34 +
    // instance_test.go 的 ElevateRestart 匹配判据)
    assert!(
        a.phrase_for("stopped").contains("管理员"),
        "提权指引关键词丢了:{:?}",
        a.phrase_for("stopped")
    );
}

#[test]
fn elevation_dependent_capability_stays_unwired() {
    // 上游清单 requireAdministrator(实测 app.manifest:19;:11-13 在注释块内)⇒ 运行期轴置位
    assert!(spec().quirks.contains(Quirks::ELEVATE));
    // 但**安装轴**独立:解包落位不碰系统(hanxi manager.go:174-305 全链无系统 API)
    assert!(
        !spec().install_channel.requires_elevation(),
        "requires_elevation 说的是装这一步,与 Quirks::ELEVATE 两条轴(spec.rs PortableZip 注)"
    );
    // 装配根今天没有提权消费点 ⇒ 依赖提权的能力位一律 Unwired(不许提前标 Wired)
    assert_eq!(
        action("open_window").served,
        ActionSupport::Unwired,
        "bg_win32::elevate 零消费点,标 Wired 就是点了必败的假入口"
    );
    // 导入链**已接线**(2026-12-06 同批 importctl 落地):实现面在 `bootstrap` 的
    // `"import_local"` 臂,指得到就不许留 Unwired(反向谎报)。依赖提权的那条仍留 Unwired,
    // 两条方向不同源,所以分开钉 —— 见上面 `open_window` 与下面 `elevation_dependent_capability_stays_unwired`。
    assert_eq!(action("import_local").served, ActionSupport::Wired);
    assert_eq!(
        action("import_local").scope,
        ActionScope::Module,
        "版本是导入的产出不是宾语;留 Version 会被 requires_version 先拒掉,钮下发了也点不通"
    );
    // 不依赖提权通道的三条今天真能服务:强杀走平台引擎、开目录/仓库/快捷方式走装配根既有分支
    for id in [
        "terminate_external",
        "open_dir",
        "open_repo",
        "create_shortcut",
        "set_active",
        "uninstall",
    ] {
        assert_eq!(
            action(id).served,
            ActionSupport::Wired,
            "{id} 今天有真 handler,标 Unwired 是自我阉割"
        );
    }
}

#[test]
fn terminate_declaration_satisfies_the_platform_gate() {
    // 判据单源在 bg-modules/tests/terminate_action.rs;这里只钉 bcu 自己那份声明没写歪
    let a = action("terminate_external");
    assert_eq!(
        a.scope,
        ActionScope::Module,
        "宾语是场上那个外部实例,与版本无关"
    );
    assert_eq!(a.label, "结束外部实例", "钮名与同族一颗词");
    assert_eq!(a.proof_class, ProofClass::SyncReceipt);
    assert!(
        spec().quirks.contains(Quirks::EXTERNAL_INSTANCES),
        "没置该位就不该有这颗钮"
    );
    let ext = a.phrase_for("external");
    for must in [
        "本次只结束你选中的那一个",
        "同名实例不止一个时确认框会列出其余 pid",
        "子孙只报告、不结束",
        "永久拒杀名单",
        "不给强行继续",
        "先弹确认框",
        "完整路径",
        "以回执为准",
    ] {
        assert!(ext.contains(must), "external 档缺判据要点「{must}」:{ext}");
    }
    // bcu 有窗(has_main_window)⇒ 默认档是真话:先请自行退出、宽限耗尽才强杀
    assert!(
        ext.contains("默认先请它自行退出") && ext.contains("宽限耗尽才强杀"),
        "{ext}"
    );
    for forbidden in ["当场强杀", "没有窗口可投", "成功", "已杀掉", "保证结束"] {
        assert!(
            !ext.contains(forbidden),
            "external 档出现违禁词「{forbidden}」:{ext}"
        );
    }
    // 非 external 档不许假装有目标,也不许重复"先弹确认框"这条只有在场才走得通的流程
    for (state, text) in &a.title_for {
        if state == "external" {
            continue;
        }
        assert!(
            !text.contains("先弹确认框"),
            "{state} 档许诺了只有在场才成立的确认流程:{text}"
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
            "缺「{state}」档话术(回落句会谎报已执行)"
        );
    }
}

// ───────────────────────── 6. 空闲政策 / 雷达 / 目录条目 ─────────────────────────

#[test]
fn idle_quit_is_a_hard_negative_ruling() {
    // hanxi service.go:112-114 把"不因空闲自动退出"固化成恒 false 的纯函数
    assert_eq!(spec().idle_policy, IdlePolicy::Never);
    assert!(
        !spec().idle_requires_window_closed,
        "Never 档不巡检,该位无意义"
    );
    for (running, follow, idle) in [
        (true, false, 0u64),
        (true, true, 10 * 60 * 1000),
        (false, false, u64::MAX),
    ] {
        assert!(
            !facts::should_idle_quit(running, follow, idle),
            "空闲退出的恒假裁决被改动:running={running} follow={follow} idle={idle}"
        );
    }
}

#[test]
fn radar_is_subscribed_but_bounded_by_the_form_gap() {
    let s = spec();
    // hanxi module.go:96-98 实现 UpdateChecker(与 piik 的"刻意不挂"正相反)⇒ 不退订
    assert!(!s.radar_opt_out);
    assert!(s.radar_eligible());
    assert!(s.has_version_list());
    assert_eq!(
        s.update.radar,
        RadarPolicy::StableOnly,
        "check_update.go:22-38 只取首个非预发布"
    );
    assert!(
        s.update.strip_suffixes.is_empty(),
        "版本号取自资产名,无后缀噪声"
    );
    assert_eq!(
        s.min_version, None,
        "hanxi bcu 没有 minHostedVersion(实测零命中),三道闸才是它的宁拒不猜"
    );
    // 上游 72 条 release 实测全为 prerelease=false:stable_plus_pre 的存储今天没有淘汰对象,
    // 但闸要留着(bcu.ts:197 的对外口径就是"旧版本无官方哈希不入列表")
    assert!(!s.below_min_version("6.2.0"), "不设下限就不能误杀任何一版");
}

#[test]
fn catalog_entry_matches_hanxi_identity_and_group() {
    let e = &spec::ENTRY;
    assert_eq!(e.id, "bcu");
    assert_eq!(e.name_cn, "BC 卸载工具"); // hanxi catalog.go:32 / module.go:36
    assert_eq!(e.category, "system"); // hanxi catalog.go:34 + navigation.ts:204
    assert!(!e.hidden);
    assert_eq!(e.kind, crate::registry::KindTag::Hosted);
    // D32/D41' 裁剪式:catalog.go:33 取到第一个「：」为止,尾部括号附注整段丢弃
    assert_eq!(e.description, "收纳批量卸载工具 Bulk Crap Uninstaller");
    assert!(!e.description.contains('：') && !e.description.contains("JobObject"));
    assert!(e.aliases.contains(&"bcu") && e.aliases.contains(&"bcuninstaller"));
}

#[test]
fn action_table_is_hanxi_service_surface_with_no_duplicates() {
    let ids: Vec<&str> = spec().actions.iter().map(|a| a.id.as_str()).collect();
    // hanxi bcu 的 RPC 面(service.go 方法清单)里属于"钮"的部分,逐条对得上
    for want in [
        "open_window",        // OpenWindow(service.go:414)
        "terminate_external", // 百工新增平台钮(D23)
        "open_dir",           // OpenDir(service.go:379)
        "set_active",         // SetActiveVersion(service.go:326)
        "uninstall",          // RemoveVersion(service.go:304)
        "import_local",       // ImportLocal(service.go:354)
        "open_repo",          // OpenRepository(service.go:597)
        "create_shortcut",    // CreateDesktopShortcut(service.go:573)
    ] {
        assert!(
            ids.contains(&want),
            "hanxi 服务面有 {want},声明面却漏了:{ids:?}"
        );
    }
    let mut sorted = ids.clone();
    sorted.sort_unstable();
    let n = sorted.len();
    sorted.dedup();
    assert_eq!(sorted.len(), n, "同一颗钮不许有两个 id:{ids:?}");
    // hanxi 侧没有"打开数据目录"这一条(bcu 无 OpenConfigDir RPC)⇒ 不许凭空多一颗
    assert!(
        !ids.contains(&"open_config_dir"),
        "bcu 的设置随套件,没有独立数据目录入口"
    );
}
