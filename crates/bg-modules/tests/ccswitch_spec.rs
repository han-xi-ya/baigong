//! ccswitch spec/方言的**离线判据闸** —— 零网络、零下载、零进程、零磁盘(档案 #32)。
//!
//! 资产名与 digest 全部来自 **2026-12-06 的 GitHub API 全量拉取**:
//! `api.github.com/repos/farion1231/cc-switch/releases?per_page=100` → 100 条 + 第二页 4 条
//! = **104 条 release**,逐条资产名 / `digest` / `size`(按任务书**没有下载任何包文件**);
//! 上游一手形制走 Contents API @ tag v4.0.48:`.github/workflows/release.yml`(便携 zip 的
//! 打包步骤 :241-272)、`src-tauri/tauri.conf.json`(identifier 与主窗配置)、
//! `src-tauri/Cargo.toml`(single-instance 插件档位)、`src-tauri/src/app_update.rs`
//! (portable.ini 禁内置 Updater)、`src-tauri/wix/per-user-main.wxs`(MSI 删标记 + WebView2
//! 引导件)、`docs/user-manual/zh/2-providers/2.2-switch.md`、
//! `docs/user-manual/zh/5-faq/5.1-config-files.md`、`docs/…/1-getting-started/1.2-installation.md`;
//! 单实例三名另取 `tauri-apps/plugins-workspace@v2` 的 `plugins/single-instance/src/platform_impl/windows.rs:88-93`。
//!
//! 已收编的实测形制(逐条来自上表):
//! - `CC-Switch-v4.0.48-Windows-Portable.zip`(x64 便携,**放行**)
//! - `CC-Switch-v4.0.48-Windows-arm64-Portable.zip`(**同 release 并挂的 arm64,拒**)
//! - `CC-Switch-v4.0.48-Windows.msi` / `.msi.sig` / `latest.json`(安装器/签名/更新器清单,拒)
//! - `CC-Switch-v4.0.48-macOS.zip` / `-macOS.tar.gz` / `-Linux-x86_64.AppImage`(别平台,拒)
//! - `CC-Switch-Windows-Portable.zip`(v3.4.0 的**无版本段**旧形,拒)
//! - `CC.Switch.2.0.3.exe` / `CC.Switch.Setup.2.0.3.exe`(v2.x Electron 时代裸 exe,拒)
//! - `CC-Switch-v3.9.0-3-Windows-Portable.zip`(tag 形状不合规,由 tag 闸出局)
//!
//! **为什么不依赖注册**:ccswitch 的 `pub mod ccswitch;` 注册行由主会话代加(lib.rs 归他人),
//! 本闸用 `#[path]` 把 `spec.rs`/`facts.rs` 直接编进测试 crate,并配一个 `registry` 别名模块
//! 解 `crate::registry::CatalogEntry`。注册行落地后可以把这两行 include 换成
//! `use bg_modules::ccswitch::{facts, spec};`,**判据一字不改**。
#![allow(dead_code)] // facts.rs 里若干常量是给装配根/后续波用的,今天没消费点不等于死码

use bg_artifact::fetch::Asset;
use bg_artifact::releaseinfo::{architectures, digest_grade, form_of, Arch, DigestGrade};
use bg_artifact::spec::{
    ActionScope, ActionSupport, AssetRule, IdlePolicy, InstallChannel, InstalledProof, Messenger,
    ProofClass, Quirks, RadarPolicy, Residue, ToolAction,
};

mod registry {
    // spec.rs 里的 `crate::registry::CatalogEntry` 在测试 crate 里落到这里
    pub use bg_modules::registry::{CatalogEntry, KindTag};
}

#[path = "../src/ccswitch/facts.rs"]
mod facts;
#[path = "../src/ccswitch/spec.rs"]
mod spec;

fn spec() -> &'static bg_artifact::spec::Spec {
    &spec::SPEC
}

/// 资产行构造器(字段形照 `bg_artifact::fetch::Asset`;digest 传 GitHub API 原样串)。
fn asset(name: &str, digest: Option<&str>, size: Option<u64>) -> Asset {
    Asset {
        name: name.into(),
        url: format!("https://api.github.com/repos/farion1231/cc-switch/releases/assets/{name}"),
        browser: Some(format!(
            "https://github.com/farion1231/cc-switch/releases/download/v4.0.48/{name}"
        )),
        size,
        digest: digest.map(str::to_string),
    }
}

fn action(id: &str) -> ToolAction {
    spec()
        .actions
        .iter()
        .find(|a| a.id == id)
        .unwrap_or_else(|| panic!("声明面缺动作 {id}:实际 {:?}", action_ids()))
        .clone()
}

fn action_ids() -> Vec<&'static str> {
    spec().actions.iter().map(|a| a.id.as_str()).collect()
}

/// 2026-12-06 API 冻结:v4.0.48 一条 release 的**全量 23 枚资产**(顺序照 API 原序),
/// digest 与 size 逐条照抄。上游改形制时要重跑取证命令更新这张表。
fn v4048_assets() -> Vec<Asset> {
    vec![
        asset(
            "CC-Switch-v4.0.48-Linux-arm64.AppImage",
            Some("sha256:5ca4d9042d59c207e908d1e2d147a00a366cc6b40ec5ed31a05ee1bd333ac6e9"),
            Some(98_056_712),
        ),
        asset(
            "CC-Switch-v4.0.48-Linux-arm64.AppImage.sig",
            Some("sha256:590c7716537cc6b784e09ac81326e26ef88eccb8749c9c27906aaeeff0ce29df"),
            Some(444),
        ),
        asset(
            "CC-Switch-v4.0.48-Linux-arm64.deb",
            Some("sha256:4582ddc45e9d28275e00f5ea3e30d483e8d983b540f3268a5fa41ca4e230a6de"),
            Some(21_725_644),
        ),
        asset(
            "CC-Switch-v4.0.48-Linux-arm64.deb.sig",
            Some("sha256:9905e68db60dea339cdd20a9324b0c3a25541b6a9ffd24ec62384b8c23844f6e"),
            Some(436),
        ),
        asset(
            "CC-Switch-v4.0.48-Linux-arm64.rpm",
            Some("sha256:74c80595ff65e8c1040ec3cbc1134a9747034a7661e4c46ccd46c1ae09bd345c"),
            Some(21_730_910),
        ),
        asset(
            "CC-Switch-v4.0.48-Linux-arm64.rpm.sig",
            Some("sha256:6f39c7dfd4e3a1dd54e0b0fbb84f7c2a207a97d73cda3e328043757c667a246e"),
            Some(440),
        ),
        asset(
            "CC-Switch-v4.0.48-Linux-x86_64.AppImage",
            Some("sha256:aa783444bac9a461c7a10ca89bbd911f20c120d22c6bd48299741d616ca68224"),
            Some(100_985_336),
        ),
        asset(
            "CC-Switch-v4.0.48-Linux-x86_64.AppImage.sig",
            Some("sha256:b5faee526d029b122b17bd3ac31c2340ce94e378ee3a681e8702cb5ac78162a9"),
            Some(444),
        ),
        asset(
            "CC-Switch-v4.0.48-Linux-x86_64.deb",
            Some("sha256:16a3b5bcaf83c2536cacb25311f5956622f26c822f7a925ce2ea37ee76d7042b"),
            Some(22_689_448),
        ),
        asset(
            "CC-Switch-v4.0.48-Linux-x86_64.deb.sig",
            Some("sha256:f4d832484074cf353248e4a0500e93ba35b272474c735a9559e90008f9954e54"),
            Some(436),
        ),
        asset(
            "CC-Switch-v4.0.48-Linux-x86_64.rpm",
            Some("sha256:4a3a888b19ce820518642603b2705f01d3dc139375ece4ebf96f7abaf4afbbcb"),
            Some(22_694_287),
        ),
        asset(
            "CC-Switch-v4.0.48-Linux-x86_64.rpm.sig",
            Some("sha256:03fd0f9684d6ae53506078b19d678501ae6213712e2a24005165be71f4bb3a52"),
            Some(440),
        ),
        asset(
            "CC-Switch-v4.0.48-macOS.dmg",
            Some("sha256:1c8df104b1918e04bb36a7b62a983ddfbc4d876e67c535bda67b2aa20339f9e7"),
            Some(45_267_095),
        ),
        asset(
            "CC-Switch-v4.0.48-macOS.tar.gz",
            Some("sha256:1792e03e99fcccea0aa932b3d78186a48586ccd303d64bdcae22409b1d1a3cb8"),
            Some(46_549_622),
        ),
        asset(
            "CC-Switch-v4.0.48-macOS.tar.gz.sig",
            Some("sha256:80c48a5841a7936456e7bfb5ac789fc18f25181d19ad1bbf1dbd9e88397a5387"),
            Some(428),
        ),
        asset(
            "CC-Switch-v4.0.48-macOS.zip",
            Some("sha256:05ef527b4abdcc9005ea305f99480b5e9f3d7c32e240f818db3a56ebf62e6442"),
            Some(45_353_927),
        ),
        asset(
            "CC-Switch-v4.0.48-Windows-arm64-Portable.zip",
            Some("sha256:5874d93df1ab76a5ef276b08d3b71ff490eaef09f4b3ab0b5eaf47de43cef320"),
            Some(21_431_752),
        ),
        asset(
            "CC-Switch-v4.0.48-Windows-arm64.msi",
            Some("sha256:ba3a64901747f34d88c2c94bf2fd01d81f41a9dbf4b5c402faa432ed081104cb"),
            Some(21_487_616),
        ),
        asset(
            "CC-Switch-v4.0.48-Windows-arm64.msi.sig",
            Some("sha256:a1d4552ea5a6d8bea5f8279443bb225542c89e225c7a9f10db5e27c2f33c9eb1"),
            Some(444),
        ),
        asset(
            "CC-Switch-v4.0.48-Windows-Portable.zip",
            Some("sha256:7cb6635d4848ec77907bbda79da0c9dab789818362cd08c20ecebbd4d628aa1c"),
            Some(22_525_500),
        ),
        asset(
            "CC-Switch-v4.0.48-Windows.msi",
            Some("sha256:ef7508376ca02b6bb0e36a3aaaf0a7b852b0c822f5ecd18eae9c2108a70d8be0"),
            Some(22_417_408),
        ),
        asset(
            "CC-Switch-v4.0.48-Windows.msi.sig",
            Some("sha256:25146b0edea8ff3e81260ea4c2015783ce6451c5727e465f968a177a5db798ff"),
            Some(440),
        ),
        asset(
            "latest.json",
            Some("sha256:86384492ffaa13d8e9d8021f63845c6bcd3e793defa52a69122eaef7b6aea65e"),
            Some(6_026),
        ),
    ]
}

/// 2026-12-06 冻结:早期 release 的真实资产谱(每条都是**单资产族**测试用的最小集)。
/// v3.4.0 = 无版本段便携 zip + Setup.msi 的时代;v2.0.3 = Electron 时代裸 exe。
fn v3040_assets() -> Vec<Asset> {
    vec![
        asset(
            "CC-Switch-macOS.zip",
            Some("sha256:d9331646ce81bdeacddef6c267e7e9522494cbdc25784c93ee7ce738c7305b75"),
            Some(7_520_239),
        ),
        asset(
            "CC-Switch-Setup.msi",
            Some("sha256:2560432ab97dee31efc103ca28bf0fca320203a6d7bf3533773164757d3c224c"),
            Some(3_174_400),
        ),
        asset(
            "CC-Switch-Setup.msi.sig",
            Some("sha256:2025a97254d381e686e1441ecad7f6aa4f12976643617dd7ab08c1f693da78c2"),
            Some(420),
        ),
        asset(
            "CC-Switch-Windows-Portable.zip",
            Some("sha256:953ef8d6945bb5ed186c079b012d393755fa5d98485f3bf1a90ef1616dd364ed"),
            Some(2_829_329),
        ),
        asset(
            "CC.Switch.app.tar.gz",
            Some("sha256:3c88699ade1291ba9d7d824a33f6cd71316ae46e43bd6c2694ad7fa1e99572c3"),
            Some(7_648_133),
        ),
        asset(
            "CC.Switch_3.4.0_amd64.deb",
            Some("sha256:1023f17f0b717c5a7b293b055bfaa6f9ed693a1f457e5584b6da6f039e9db38c"),
            Some(3_678_160),
        ),
        asset(
            "latest.json",
            Some("sha256:d1ac355f8259145398dd1cd36418e942b8240263409e2af8cd8fa5a745acbd01"),
            Some(2_326),
        ),
    ]
}

fn v2003_assets() -> Vec<Asset> {
    vec![
        asset(
            "CC.Switch-2.0.3-mac.zip",
            Some("sha256:bca2bec99babd15f2990d020b9bd19464809ca4665078d91bf813f8fd64ea83c"),
            Some(100_305_320),
        ),
        asset(
            "CC.Switch-2.0.3.AppImage",
            Some("sha256:71efd4fd37dd2810cb0219bde604ddade01825f0e1d53c6847db0830da63f187"),
            Some(85_196_008),
        ),
        asset(
            "CC.Switch.2.0.3.exe",
            Some("sha256:552ed6118da2f1e8051d21a8a2e735952f7b5f16e2a518861ee6c6a39199fa77"),
            Some(80_699_848),
        ),
        asset(
            "CC.Switch.Setup.2.0.3.exe",
            Some("sha256:f2a3420078c009981c008459cbd04d21326672bb80357687115c01945935f6d7"),
            Some(80_991_342),
        ),
    ]
}

/// v3.9.0-3(tag 形状不合规的预发布补号,资产本身齐全)。
fn v3903_assets() -> Vec<Asset> {
    vec![
        asset(
            "CC-Switch-v3.9.0-3-Windows-Portable.zip",
            Some("sha256:db6f94a3ce8ce4377e7d62349636eb368a1f0e8a3f32072db70e0b48d86397e3"),
            Some(6_269_638),
        ),
        asset(
            "CC-Switch-v3.9.0-3-Windows.msi",
            Some("sha256:512bd50715fdf281a55daab666b861716d07093eb544b72e0a5321b26e74c090"),
            Some(6_594_560),
        ),
        asset(
            "latest.json",
            Some("sha256:1550926ef758712bcf6657effc3bd352f2bf8257a61db624b05d0f20aa518b6d"),
            Some(2_382),
        ),
    ]
}

// ─────────────────────────────────────────────────────────────────────────
// 1. 资产名形制(该放行的与不该放行的)
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn picks_the_x64_portable_zip_out_of_the_full_real_asset_set() {
    let assets = v4048_assets();
    let got = spec()
        .asset
        .pick(&assets, "v4.0.48")
        .expect("v4.0.48 的 x64 便携 zip 必须被挑中");
    assert_eq!(
        got.name, "CC-Switch-v4.0.48-Windows-Portable.zip",
        "挑包必须落在 x64 便携 zip 上"
    );
    // 反证:同一 release 里排在前面的 arm64 变体绝不能被选中
    // (API 原序里 `-Windows-arm64-Portable.zip` 排在 x64 之前,选错就是架构错装)。
    assert_ne!(got.name, "CC-Switch-v4.0.48-Windows-arm64-Portable.zip");
    // 版本串剥 v 后必须逐字出现在名字里(引擎 pick 的第二道闸,单源在 AssetRule::pick)。
    assert!(got.name.contains("4.0.48"));
}

/// 表驱动:**不该放行**的变体逐个点名(全部是上游真实产出过的名字,或按上游命名法
/// 最可能出现的改名),每一行都配"为什么必须拒"。
#[test]
fn rejects_every_other_asset_shape() {
    let cases: &[(&str, &str, &str)] = &[
        // (版本, 资产名, 必须拒的理由)
        (
            "4.0.48",
            "CC-Switch-v4.0.48-Windows-arm64-Portable.zip",
            "arm64 变体:尾缀是 -arm64-portable.zip,不是本托管架构",
        ),
        (
            "4.0.48",
            "CC-Switch-v4.0.48-Windows.msi",
            "安装器:要写系统(且百工不代跑提权安装)",
        ),
        (
            "4.0.48",
            "CC-Switch-v4.0.48-Windows.msi.sig",
            "GPG 签名附属件,不是载荷",
        ),
        (
            "4.0.48",
            "latest.json",
            "内置更新器的清单(6KB JSON),把它当包装上去就是装了一页 JSON",
        ),
        ("4.0.48", "CC-Switch-v4.0.48-macOS.zip", "别的平台"),
        (
            "4.0.48",
            "CC-Switch-v4.0.48-macOS.tar.gz",
            "别的平台 + 非 zip 容器",
        ),
        (
            "4.0.48",
            "CC-Switch-v4.0.48-Linux-x86_64.AppImage",
            "别的平台",
        ),
        ("4.0.48", "CC-Switch-v4.0.48-Linux-arm64.deb", "别的平台"),
        // 上游真实发过的无版本段旧形(v3.4.0 及更早,实测 8 条):名字里没有版本号,
        // 装上等于装一份"版本未知的包",与账本/雷达的口径直接冲突。
        (
            "3.4.0",
            "CC-Switch-Windows-Portable.zip",
            "无版本段旧形:引擎 pick 的版本号闸必须挡掉",
        ),
        (
            "3.4.0",
            "CC-Switch-Setup.msi",
            "无版本段的安装器,双闸都不过",
        ),
        // Electron 时代的裸 exe(v2.x,实测存在):不是容器,没有 zip 布局可自检。
        (
            "2.0.3",
            "CC.Switch.2.0.3.exe",
            "裸 exe 交付形态,与百工为这家声明的 PortableZip 通道不符",
        ),
        ("2.0.3", "CC.Switch.Setup.2.0.3.exe", "安装器"),
        // 假设性改名(上游**从未**产出,列在这里是为了钉住"改名即出局"的取向):
        // 若哪天改成带架构段的 `-Windows-x64-Portable.zip`,本闸会把这一版挡在表外,
        // 而不是放过一个"名字像但形状变了"的包 —— 与 hanxi 的后缀兜底同判据,
        // 真要收就在取证当天同时翻 PORTABLE_PATTERN 与这张表(不许单侧改)。
        (
            "4.0.49",
            "CC-Switch-v4.0.49-Windows-x64-Portable.zip",
            "假想改名形制:现闸按宁拒不猜出局",
        ),
    ];
    for (version, name, why) in cases {
        let assets = vec![asset(
            name,
            Some("sha256:1111111111111111111111111111111111111111111111111111111111111111"),
            Some(1),
        )];
        assert!(
            spec().asset.pick(&assets, version).is_none(),
            "{name} 不该被放行({why})"
        );
    }
}

/// hanxi 的"全等优先 + 后缀兜底"两遍筛(`remote.go:175-190`)与引擎的一遍 glob 在
/// **实测数据上选择结果恒等**;两条规则一起钉,防止将来只翻一侧。
#[test]
fn hanxi_two_pass_rule_and_engine_glob_agree_on_measured_rows() {
    for (version, assets) in [
        ("v4.0.48", v4048_assets()),
        ("v3.9.0-3", v3903_assets()),
        ("v3.4.0", v3040_assets()),
        ("v2.0.3", v2003_assets()),
    ] {
        let hanxi = facts::pick_portable(&assets, version).map(|a| a.name.clone());
        let engine = spec().asset.pick(&assets, version).map(|a| a.name.clone());
        assert_eq!(
            hanxi, engine,
            "{version}:hanxi 两遍筛与引擎 glob 一遍筛挑出了不同的包"
        );
    }
    // 早期两条按 hanxi 规则也应落空(无版本段 / 没有便携资产),实测与断言同向。
    assert!(facts::pick_portable(&v3040_assets(), "v3.4.0").is_none());
    assert!(facts::pick_portable(&v2003_assets(), "v2.0.3").is_none());
}

// ─────────────────────────────────────────────────────────────────────────
// 2. tag 形状闸(实测淘汰对象点名)与引擎现状差
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn tag_shape_gate_keeps_only_plain_vx_y_z() {
    // 实测 104 条里 101 条合规、3 条不合规(v3.9.0-1/2/3,均为 prerelease)。
    for ok in ["v4.0.48", "v3.20.0", "v3.5.0", "v2.0.3"] {
        assert!(facts::is_hosted_tag(ok), "{ok} 是上游现行形制,必须放行");
    }
    for bad in [
        "v3.9.0-3",  // 实测存在的预发布补号
        "3.20.0",    // 缺 v(hanxi 的闸要求带 v)
        "V4.0.48",   // 大写 V(插件/上游一律小写 v)
        "v4.0",      // 两段
        "v4.0.48.1", // 四段(与 rufus 的两段、bcu 的三~四段都不同:本家只收三段)
        "v4.0.48-beta.1",
        "",
    ] {
        assert!(!facts::is_hosted_tag(bad), "{bad:?} 不该过 tag 形状闸");
    }
    // **已知差异,如实钉住**:百工引擎 `fetch::parse_releases_body` 只过 draft,没有 tag
    // 形状闸,而这三条**自带**同名便携资产(实测 v3.9.0-3 的 zip 齐全)⇒ 百工的版本表会比
    // hanxi 多这三行。这里断言的是"引擎确实认得这个版本串"(差异存在的事实),不是认可它。
    assert!(
        bg_artifact::versioncmp::Version::parse("3.9.0-3").is_some(),
        "引擎无形状闸:3.9.0-3 会被解析成 3.9.0 pre=3 并进表(缺口已列汇报)"
    );
}

// ─────────────────────────────────────────────────────────────────────────
// 3. 摘要档
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn every_measured_portable_asset_carries_an_official_digest() {
    // 实测 95 枚 x64 便携 zip 全部带 `sha256:<64hex>`(0 缺失)⇒ 本家的摘要信任根不缺位,
    // 也就**不需要** min_version 去挡"早期版本没摘要"的洞(与 rufus 的 9/91 相反)。
    let mut checked = 0usize;
    for assets in [
        v4048_assets(),
        v3903_assets(),
        v3040_assets(),
        v2003_assets(),
    ] {
        for a in &assets {
            if !a.name.to_lowercase().ends_with("-windows-portable.zip") {
                continue;
            }
            checked += 1;
            assert!(
                facts::official_sha256(a.digest.as_deref()).is_some(),
                "{} 的官方摘要读不出来: {:?}",
                a.name,
                a.digest
            );
            assert_eq!(
                digest_grade(a.digest.as_deref()),
                DigestGrade::Official,
                "{} 的摘要必须判成官方强摘要档(可作安装信任根)",
                a.name
            );
        }
    }
    // 四条 release 里 v2.0.3 **没有**便携资产(Electron 时代只发裸 exe/installer),
    // 它正是"资产闸把它挡在表外"的那一档 ⇒ 便携资产枚数是 3 而不是 4,读空即闸形同虚设。
    assert_eq!(
        checked, 3,
        "fixture 里的便携资产枚数应与实测集合一致(v4.0.48/v3.9.0-3/v3.4.0 各一枚)"
    );
}

#[test]
fn digest_shapes_that_must_not_be_trusted_as_official() {
    let cases: &[(Option<&str>, bool, &str)] = &[
        (
            None,
            false,
            "无摘要:hanxi 在列表层剔除,百工引擎降级展示(差异已登记)",
        ),
        (Some(""), false, "空串"),
        (
            Some("sha1:1111111111111111111111111111111111111111"),
            false,
            "弱摘要不作信任根",
        ),
        (
            Some("md5:11111111111111111111111111111111"),
            false,
            "弱摘要",
        ),
        (Some("sha512:deadbeef"), false, "词表外算法"),
        (Some("sha256:tooshort"), false, "前缀像但长度不对"),
        (
            Some("sha256:7cb6635d4848ec77907bbda79da0c9dab789818362cd08c20ecebbd4d628aa1"),
            false,
            "63 位:少一个 hex 就不是可用摘要",
        ),
        (
            Some("7cb6635d4848ec77907bbda79da0c9dab789818362cd08c20ecebbd4d628aa1c"),
            true,
            "裸 64 hex(GitHub 之外的清单形制)",
        ),
        (
            Some("SHA256:7cb6635d4848ec77907bbda79da0c9dab789818362cd08c20ecebbd4d628aa1c"),
            true,
            "算法名大小写不敏感(hanxi remote.go:245 先整体 ToLower)",
        ),
    ];
    for (digest, want_official, why) in cases {
        assert_eq!(
            facts::official_sha256(*digest).is_some(),
            *want_official,
            "{digest:?} 判错(理由:{why})"
        );
    }
    // 引擎侧的分级与 hanxi 的硬闸不是一回事:弱摘要在引擎里是 Weak 档而不是"没有",
    // 所以本家不许拿 digest_grade 冒充 official_sha256(两处各有消费点)。
    assert_eq!(
        digest_grade(Some("sha1:1111111111111111111111111111111111111111")),
        DigestGrade::Weak
    );
    assert!(
        facts::official_sha256(Some("sha1:1111111111111111111111111111111111111111")).is_none()
    );
}

// ─────────────────────────────────────────────────────────────────────────
// 4. 交付形态判定(引擎吃不吃得下 + 运行前置不硬凑)
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn delivery_form_is_a_portable_zip_the_engine_can_unpack() {
    let assets = v4048_assets();
    // 引擎自己的形态/架构分类器读出来的事实:同一条 release 里既有 zip 也有 msi/exe 族,
    // 而本家挑的是 **zip 容器** ⇒ 走 PortableZip 通道,不占 rufus 那条裸 EXE 通路。
    let forms = form_of(&assets);
    assert!(
        forms.contains("zip"),
        "上游确实发 zip,形态列却读不出:{forms}"
    );
    let arches = architectures(&assets);
    assert!(
        arches.contains(&Arch::X64) && arches.contains(&Arch::Arm64),
        "实测一条 release 并挂 x64 与 arm64 两档,架构闸必须有牙:{arches:?}"
    );

    // 通道档位与四条语义(真相/进程面/提权/残留)逐条对 hanxi 实证。
    let ch = &spec().install_channel;
    assert!(
        matches!(ch, InstallChannel::PortableZip(_)),
        "本家是解包便携形态,不该借用裸 EXE 的 InstallerLaunch 档:得 {ch:?}"
    );
    assert!(
        matches!(spec().asset, AssetRule::PortableZip { .. }),
        "取包档与落位通道必须同族(资产是 zip)"
    );
    assert_eq!(ch.proof(), InstalledProof::DirAnchor);
    assert!(
        ch.hosts_process(),
        "JobObject 托管启停是本家的核心事实(hanxi instance.go:18-20)"
    );
    assert!(
        !ch.requires_elevation(),
        "安装期不碰系统;运行期也不需要管理员(见 quirks 注)"
    );
    assert_eq!(
        ch.residue(),
        Residue::DirOnly,
        "删版本目录即净,供应商数据在 ~/.cc-switch 不动"
    );

    // **上游打包事实**(release.yml:252-270,一手):zip 里只有 exe + 便携标记,且平铺无包装目录
    // ⇒ layout 的三条非常规取值(必含件两项 + anchor_at_root)都是这条事实的直接投影。
    assert_eq!(
        facts::DELIVERY_FORM,
        "portable-zip",
        "交付形态判据的读数漂了(取证见文件头注)"
    );
    assert_eq!(
        spec().layout.required,
        vec![String::from("cc-switch.exe"), String::from("portable.ini")],
        "必含件必须与上游 zip 成员逐项一致"
    );
    assert!(
        spec().layout.anchor_at_root,
        "zip 是平铺根,允许剥壳就是给假布局开门"
    );
    assert_eq!(
        spec().layout.anchor,
        spec().process.exe,
        "锚点与定名同名(裸 EXE 通路的新硬约束,本家同形)"
    );
    assert!(spec().layout.fallback.is_none());
}

/// **需要运行时的地方与装配根现状一致**:本家要的是 WebView2(系统组件),
/// **不是** node/npm 型脚本运行时;引擎今天既没有运行前置探测位,也就没有"新通道"可凑。
#[test]
fn runtime_dependency_is_webview2_not_a_script_package() {
    // 一手实证:上游文档原文「CC Switch 本身不需要 Node.js 或其他运行环境」
    // (docs/user-manual/zh/1-getting-started/1.2-installation.md:20)。
    // 反证之二:发布资产里没有任何 npm 载体(tarball/`package.json` 之类),
    // 实测四条 release 的资产全谱里 npm 形制的名字一个都不在。
    for assets in [
        v4048_assets(),
        v3903_assets(),
        v3040_assets(),
        v2003_assets(),
    ] {
        for a in &assets {
            let lower = a.name.to_lowercase();
            assert!(
                !(lower.ends_with(".tgz") || lower.contains("npm") || lower == "package.json"),
                "上游若真出现 npm 载体,本判据就该重写:{name}",
                name = a.name
            );
        }
    }
    // 便携 zip 不含 WebView2 引导件(引导件在 MSI 里,wxs:394/:405),而引擎没有运行前置档
    // ⇒ 只许把话术指向真前置,不许谎报成"下载失败",也不许新增一个装不出东西的通道。
    assert!(
        !spec().actions.iter().any(|a| a.id.contains("runtime")),
        "装配根没有运行时探测/安装档,声明面不许提前挂 runtime 动作:实际 {ids:?}",
        ids = action_ids()
    );
    let open = action("open_window");
    let stopped = open.phrase_for("stopped");
    assert!(
        stopped.contains("WebView2"),
        "冷启动档必须把运行前置说出口(hanxi service.go:522 同款话术):{stopped}"
    );
}

// ─────────────────────────────────────────────────────────────────────────
// 5. 切换动作:话术不许冒充成功(本模块的第一红线)
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn switch_claims_are_absent_everywhere() {
    // ① 声明面根本没有"切换供应商"这类动词:hanxi 不做,机主裁决也不做
    //   (docs/refactor/MODULES.md:36「保留原版 GUI，百工只管生命周期」)。
    for a in &spec().actions {
        for forbidden_id in [
            "switch",
            "provider",
            "apply_config",
            "write_config",
            "rollback",
        ] {
            assert!(
                !a.id.contains(forbidden_id),
                "动作 id {} 越过了切换红线(百工从不写用户的工具配置)",
                a.id
            );
        }
    }
    // ② 任何一档话术、任何一条告示都不许出现"做成了"的字样。
    let mut texts: Vec<(&str, &str)> = Vec::new();
    for a in &spec().actions {
        texts.push((a.id.as_str(), a.label.as_str()));
        texts.push((a.id.as_str(), a.proof_class.phrase()));
        for (state, phrase) in &a.title_for {
            texts.push((state.as_str(), phrase.as_str()));
        }
    }
    texts.push(("uninstall_advisory", spec().uninstall_advisory.as_str()));
    texts.push(("quit_advisory", spec().quit_advisory.as_str()));
    texts.push(("description", spec().name_cn));
    for (where_, text) in &texts {
        for word in facts::FORBIDDEN_SWITCH_CLAIMS {
            assert!(
                !text.contains(word),
                "{where_} 档出现切换冒充词「{word}」:{text}"
            );
        }
    }
    // ③ 词表本身要包含档案 #28 那一族的两个典型谎报形(漏一个词,上面的扫描就是空的)。
    for word in ["已切换", "切换成功", "已生效"] {
        assert!(
            facts::FORBIDDEN_SWITCH_CLAIMS.contains(&word),
            "冒充词表漏了「{word}」,扫描会假绿"
        );
    }
    // ④ 共享数据目录这一位必须为真:否则"我改的只是我那份"就是谎报
    //   (hanxi service.go:35-36 与上游 5.1 文档:配置/备份恒在 ~/.cc-switch,跨版本共享)。
    assert!(
        spec().data_dir_shared_with_upstream,
        "CC Switch 的数据是上游全局单份,谎报 false = 隐瞒连带效果"
    );
}

#[test]
fn quit_and_uninstall_advisories_state_the_real_consequences() {
    // 退出:路由/聚合模式当场回直连(上游 2.2-switch.md:102-110 的原文口径)。
    let quit = spec().quit_advisory.clone();
    assert!(
        quit.contains("直连") && quit.contains("路由"),
        "退出告示丢了'退了就回直连'这条用户当场可感的后果:{quit}"
    );
    assert!(
        quit.contains("不会退回原样"),
        "退出告示不许让人以为百工会把配置回滚:{quit}"
    );
    // 卸载:删的是版本目录,供应商配置不受影响且跨版本共用(ccswitch.ts:44-48 的原话术)。
    let un = spec().uninstall_advisory.clone();
    assert!(
        un.contains("~/.cc-switch") && un.contains("不受影响"),
        "卸载附注必须点名共享数据不动:{un}"
    );
    assert!(
        un.contains("不可恢复"),
        "删目录是破坏性动作,确认框要先说不可恢复:{un}"
    );
}

// ─────────────────────────────────────────────────────────────────────────
// 6. 能力位与装配根现状一致(该 Unwired 的不许提前标 Wired)
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn capability_bits_match_the_assembly_root_today() {
    // 唤窗:引擎只有"按 PID 找可见窗"一条,而本家主窗 visible:false + 标题恒空,
    // 真通道 SecondInstance 在装配根零消费点 ⇒ Unwired(点了只能拿一句拒语 = 假入口)。
    assert_eq!(
        action("open_window").served,
        ActionSupport::Unwired,
        "唤窗通道没接上就标 Wired,是把没做成说成做成(档案 #32)"
    );
    assert_eq!(
        action("open_window").proof_class,
        ProofClass::WindowAppears,
        "接上之后判据仍是'窗在场',不许降到自证成功"
    );
    // 数据目录:事实存在(~/.cc-switch)。本家写的是 `%USERPROFILE%` 记号 ——
    // **2026-12-06 装配根补了 `%USERPROFILE%`/`%LOCALAPPDATA%` 两档**(`host_view::expand_config_dir`
    // 的判据 `config_dir_expansion_is_all_or_nothing` 已把两枚正反两头都钉住)⇒ 拦路石消失,
    // 钮必须下发;继续留 Unwired 就是"指得到实现却不标可用"的反向谎报。
    // 另一头仍然成立:`config_dir` 不许留空串谎报"没有独立配置目录"。
    assert_eq!(
        action("open_config_dir").served,
        ActionSupport::Wired,
        "记号已能展开 ⇒ 上游有这条服务面(service.go:437)就不许继续藏着这颗钮"
    );
    assert!(
        spec().config_dir.contains(facts::DATA_DIR_NAME)
            && !spec().config_dir.contains("%APPDATA%"),
        "数据目录在用户主目录不是漫游目录,拼 %APPDATA% 是路径造假:{}",
        spec().config_dir
    );
    // 导入:引擎件 bg_app::importctl 已落地并有 handler ⇒ Wired(旧读数"grep 不到 handler"已过期)。
    let import = action("import_local");
    assert_eq!(
        import.served,
        ActionSupport::Wired,
        "importctl 已接,再标 Unwired 是反向谎报"
    );
    assert_eq!(
        import.scope,
        ActionScope::Module,
        "版本是导入的产出不是宾语,挂 Version 就没法在'百工什么都没装'那一档点它"
    );
    assert_eq!(
        import.proof_class,
        ProofClass::SyncReceipt,
        "复制+落账可回读,不许写无法确认"
    );
    // 强杀外部实例:引擎面完整(单目标 + 身份回显 + 拒杀名单 + survivors)⇒ Wired。
    let term = action("terminate_external");
    assert_eq!(term.served, ActionSupport::Wired);
    assert_eq!(term.proof_class, ProofClass::SyncReceipt);
    // 提权:本家不需要管理员,所以声明面一个提权类动词都不许有
    // (与 rufus 那条 `elevation_is_runtime_quirk_and_never_promised` 同判据)。
    for a in &spec().actions {
        assert!(
            !a.id.contains("elevat") && !a.id.contains("restart_as"),
            "在册动作面出现提权类动作 {},本家运行期根本不要管理员",
            a.id
        );
        for (state, text) in &a.title_for {
            for word in ["已为你提权", "将自动提权", "已重启为管理员"] {
                assert!(
                    !text.contains(word),
                    "{} 的 {state} 档出现提权承诺词「{word}」:{text}",
                    a.id
                );
            }
        }
    }
    assert!(
        !spec().quirks.contains(Quirks::ELEVATE),
        "hanxi ccswitch 全包 elevat/管理员/runas/740 零命中,MSI 是 per-user ⇒ 不置 ELEVATE"
    );
    // 无功能下限、进雷达(与字段注的三条实测理由一致)。
    assert_eq!(
        spec().min_version,
        None,
        "摘要 95/95 齐全,拿下限冒充摘要洞是误伤"
    );
    assert!(
        !spec().below_min_version("4.0.48"),
        "不设下限就不能误杀任何一版"
    );
    assert!(
        spec().radar_eligible(),
        "hanxi 实现了 UpdateChecker(module.go:100-108)"
    );
}

/// 单实例名不是全局域:互斥体/类名/窗名全部由 identifier 直接派生,**没有** `Global\` 前缀,
/// 所以 `Quirks::SINGLE_INSTANCE_GLOBAL` 必须留空(与 bcu/rufus 不同族)。
#[test]
fn mutex_is_session_scoped_so_global_bit_stays_clear() {
    let id = facts::UPSTREAM_IDENTIFIER;
    assert_eq!(facts::SINGLE_INSTANCE_MUTEX, format!("{id}-sim"));
    assert_eq!(facts::SINGLE_INSTANCE_CLASS, format!("{id}-sic"));
    assert_eq!(facts::SINGLE_INSTANCE_WINDOW, format!("{id}-siw"));
    for name in [
        facts::SINGLE_INSTANCE_MUTEX,
        facts::SINGLE_INSTANCE_CLASS,
        facts::SINGLE_INSTANCE_WINDOW,
    ] {
        assert!(
            !name.contains("Global") && !name.contains("global"),
            "插件用裸名建互斥体/窗(windows.rs:88-90),带上 Global 就是凭空加跨会话可见性:{name}"
        );
    }
    assert!(
        !spec().quirks.contains(Quirks::SINGLE_INSTANCE_GLOBAL),
        "会话内单实例却置 GLOBAL 位 = 声明一条没有依据的判据"
    );
    assert_eq!(
        spec().process.mutex.as_deref(),
        Some(facts::SINGLE_INSTANCE_MUTEX),
        "就绪/外部判据的句柄名必须与实测同值"
    );
    assert!(spec().quirks.contains(Quirks::EXTERNAL_INSTANCES));
}

// ─────────────────────────────────────────────────────────────────────────
// 7. 动作表形状 + terminate 话术(在册后即被 terminate_action.rs 扫到)
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn action_table_is_hanxi_service_surface_with_no_duplicates() {
    let ids = action_ids();
    // hanxi service.go 的 RPC 面里属于"钮"的部分,逐条对得上(出处见 spec.rs 各动作注)。
    for want in [
        "open_window",        // OpenWindow(service.go:477)
        "import_local",       // ImportLocal(service.go:402)
        "open_dir",           // OpenDir(service.go:427)
        "open_config_dir",    // OpenConfigDir(service.go:437)
        "open_repo",          // OpenRepository(service.go:668)
        "create_shortcut",    // CreateDesktopShortcut(service.go:644)
        "terminate_external", // 百工新增平台钮(D23)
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
    assert_eq!(sorted.len(), n, "动作 id 有重复(同一事实两处表达必然漂移)");
    for a in &spec().actions {
        assert!(!a.label.is_empty(), "{} 没有钮文字", a.id);
        // 字段带四颗不许同时占工具条槽位(BAND_SLOTS 先查表;这里只验 id 拼写口径)
        assert!(a.id == a.id.trim(), "{} id 带空白", a.id);
    }
    // 没有"卸载某软件 / 回滚配置"这类冒充上游业务的动词(本家版红线)。
    assert!(
        !ids.contains(&"uninstall") && !ids.contains(&"set_active"),
        "行级动词由类型化命令面承接,声明面不再挂第二份名单:{ids:?}"
    );
}

/// 与 `terminate_action.rs` 的四组断言同判据(那条闸按注册表扫,ccswitch 在册后就会扫到它);
/// 这里先自查一遍,免得注册那天才发现话术不合格。
#[test]
fn terminate_wording_satisfies_the_platform_gate() {
    let a = action("terminate_external");
    assert_eq!(a.label, "结束外部实例", "钮名与其余六家同词");
    assert_eq!(a.scope, ActionScope::Module);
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
        "默认先请它自行退出",
        "宽限耗尽才强杀",
    ] {
        assert!(ext.contains(need), "external 档缺必含件「{need}」:{ext}");
    }
    // 本家有可投的窗(主窗 + 消息窗)⇒ 不许假装"没有窗口可投/当场强杀"。
    assert!(
        !ext.contains("没有窗口可投") && !ext.contains("当场强杀"),
        "有窗模块假装优雅通道不存在:{ext}"
    );
    // 非 external 档不许假装有目标,也不许重复只有在场才成立的确认流程。
    for (state, text) in &a.title_for {
        if state == "external" {
            continue;
        }
        assert!(
            !text.contains("先弹确认框"),
            "{state} 档许诺了只有在场才成立的确认:{text}"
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
            "terminate 缺「{state}」档话术(兜底句会谎报已执行)"
        );
    }
    // 谎报词表:`Ok` 不等于成功。
    for word in [
        "成功",
        "已杀掉",
        "杀掉了",
        "已全部结束",
        "都结束了",
        "保证结束",
        "一定能",
    ] {
        assert!(
            !ext.contains(word),
            "terminate 话术出现谎报词「{word}」:{ext}"
        );
    }
}

// ─────────────────────────────────────────────────────────────────────────
// 8. 空闲退出的三因子判据(阈值档唯一在用本家的理由)
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn idle_quit_requires_owned_instance_and_no_visible_main_window() {
    assert_eq!(
        spec().idle_policy,
        IdlePolicy::After(facts::IDLE_QUIT_AFTER_SECS),
        "hanxi service.go:32 的 3 分钟阈值必须原样进声明面"
    );
    assert!(
        spec().idle_requires_window_closed,
        "主窗在场即豁免(service.go:169-171)"
    );
    let cases: &[(&str, bool, bool, bool, u64, bool)] = &[
        ("在跑+窗关+闲 179s", true, false, false, 179, false),
        ("在跑+窗关+闲 180s", true, false, false, 180, true),
        (
            "在跑+窗开+闲 600s(用户正在用)",
            true,
            false,
            true,
            600,
            false,
        ),
        (
            "外部实例+窗关+闲 600s(不越权)",
            true,
            true,
            false,
            600,
            false,
        ),
        ("没在跑+窗关+闲 600s", false, false, false, 600, false),
    ];
    for (name, running, external, window, idle, want) in cases {
        assert_eq!(
            facts::should_idle_quit(*running, *external, *window, *idle),
            *want,
            "{name} 判据不符"
        );
    }
}

#[test]
fn stable_only_radar_skips_the_measured_prereleases() {
    assert_eq!(spec().update.radar, RadarPolicy::StableOnly);
    // 实测:prerelease 段 v4.0.0~v4.0.3 夹在稳定档之间(上界 v4.0.4 起转稳定),
    // 所以"取表头"与"取首个稳定档"在这几天会给出不同答案 —— 闸不是装饰。
    let rows: Vec<(String, bool)> = [
        ("v4.0.4", false),
        ("v4.0.3", true),
        ("v4.0.2", true),
        ("v4.0.1", true),
        ("v4.0.0", true),
        ("v3.20.4", false),
    ]
    .into_iter()
    .map(|(v, p)| (v.to_string(), p))
    .collect();
    assert_eq!(facts::stable_head(&rows), Some("v4.0.4"));
    let all_pre: Vec<(String, bool)> = rows[1..5].iter().map(|(v, _)| (v.clone(), true)).collect();
    assert_eq!(
        facts::stable_head(&all_pre),
        None,
        "全预发布时按 hanxi 的口径是'无法判定',不许拿 beta 当更新点亮雷达"
    );
}

// ─────────────────────────────────────────────────────────────────────────
// 10. 上游实测读数的自洽性(取证算错的账必须在这里红,而不是留在注释里)
// ─────────────────────────────────────────────────────────────────────────

/// 四条实测读数必须互相收得拢:**总数 − tag 形状出局 − 无便携资产出局 = 入列数**。
/// 对不上就说明某一条是抄来的而不是数出来的(踩坑档案 #41 的"旧读数"形状)。
#[test]
fn measured_release_funnel_closes() {
    assert_eq!(
        facts::MEASURED_RELEASE_ROWS
            - facts::MEASURED_MALFORMED_TAG_ROWS
            - facts::MEASURED_ROWS_WITHOUT_PORTABLE,
        facts::MEASURED_LISTABLE_ROWS,
        "104 条 release 减去 3 条异形 tag 与 9 条无便携资产,应恰为入列的 92 条"
    );
    // 便携资产枚数 = 入列数 + 异形 tag 里带便携包的那几条(实测 v3.9.0-1/2/3 三条都有 zip)。
    assert_eq!(
        facts::MEASURED_PORTABLE_ASSETS,
        facts::MEASURED_LISTABLE_ROWS + facts::MEASURED_MALFORMED_TAG_ROWS,
        "95 枚 x64 便携 zip 应与「入列 92 + 异形 tag 3」同集合"
    );
    // 摘要信任根不缺位:把"实测 0 枚缺失"与 fixture 里的便携资产逐枚对账
    // (不拿常量自证:上面第 3 节已逐枚验过 digest 形状,这里验的是枚数)。
    let fixtures = [
        v4048_assets(),
        v3903_assets(),
        v3040_assets(),
        v2003_assets(),
    ];
    let portable: Vec<&Asset> = fixtures
        .iter()
        .flat_map(|a| a.iter())
        .filter(|a| a.name.to_lowercase().ends_with("-windows-portable.zip"))
        .collect();
    assert_eq!(
        portable
            .iter()
            .filter(|a| facts::official_sha256(a.digest.as_deref()).is_none())
            .count(),
        facts::MEASURED_PORTABLE_ASSETS_WITHOUT_DIGEST,
        "fixture 里缺官方摘要的便携资产枚数应与实测(0)一致"
    );
    // stable_only 有真实淘汰对象:冻结的 4 条预发布行必须少于入列总数,
    // 否则"只认稳定档"就等于关掉了整张更新面(判据本身在第 8 节验)。
    let prerelease_rows = ["v4.0.0", "v4.0.1", "v4.0.2", "v4.0.3"];
    assert_eq!(
        prerelease_rows.len(),
        facts::MEASURED_LISTABLE_PRERELEASES,
        "实测夹在稳定档之间的预发布行数漂了"
    );
}

// ─────────────────────────────────────────────────────────────────────────
// 9. 身份/落位形状与进程面
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn layout_and_process_shape_match_hanxi_and_the_engine_rules() {
    let s = spec();
    assert_eq!(s.id, "ccswitch");
    assert_eq!(
        s.layout.tree_prefix, "ccswitch_",
        "三层命名漂移:前缀无连字符"
    );
    assert_eq!(
        s.process.exe, "cc-switch.exe",
        "exe 名带连字符(release.yml:243/246)"
    );
    assert_eq!(s.name_cn, "CC Switch");
    assert!(
        s.process.args.is_empty(),
        "生产恒无参(instance.go:126 specArgs 恒 nil)"
    );
    assert!(
        s.process.env.is_empty(),
        "hanxi ccswitch 无 cmd.Env 注入(实测)"
    );
    assert!(
        matches!(s.process.messenger, Some(Messenger::SecondInstance)),
        "唤窗契约就是'第二实例即信使',不许伪造成 CopyData(上游未公开 dwData):{:?}",
        s.process.messenger
    );
    assert!(
        s.process.window_title_like.is_none(),
        "主窗 title 恒为空串,按标题寻窗永不命中"
    );
    assert_eq!(
        s.process.window_class.as_deref(),
        Some(facts::SINGLE_INSTANCE_CLASS),
        "类名进声明面的唯一理由 = 优雅退出的投递目标(hanxi close_windows.go:29-58)"
    );
    assert!(
        s.process.data_relocate.is_none(),
        "数据不改道,是上游约定的用户目录"
    );
    assert!(
        s.process.grace_ms.is_none(),
        "2s 即引擎默认档,不自钉第二常数"
    );
    assert!(
        s.process.ready_probe.is_none(),
        "互斥体单因子装不进 ReadyProbe"
    );
    assert!(
        s.process.detached_ok,
        "followOnExit 默认 false = 独立运行(store.go:17、:26)"
    );
    assert!(
        !s.has_stdout_log,
        "GUI 程序无 stdout 面(全仓 StdoutPipe 只有 frpc/piik)"
    );
    assert!(s.has_main_window, "唯一交互面就是它的自有窗口");
    assert_eq!(
        s.shortcut_name, "CC Switch",
        "hanxi service.go:655 的调用点字面量"
    );
    assert_eq!(s.repo_url, facts::REPO_URL);
}

#[test]
fn catalog_entry_matches_hanxi_identity_and_group() {
    let e = &spec::ENTRY;
    assert_eq!(e.id, "ccswitch");
    assert_eq!(e.name_cn, "CC Switch"); // hanxi catalog.go:56 / module.go:36
    assert_eq!(e.category, "developer"); // catalog.go:58 + navigation.ts:232 + module.go:45 Nav Group
    assert_eq!(e.kind, crate::registry::KindTag::Hosted);
    assert!(!e.hidden, "在册页默认可见");
    // D32 裁剪式:catalog.go:57 取到首个「：」为止,「：」后的子功能列举丢弃。
    assert_eq!(
        e.description,
        "收纳 Claude Code / Codex 多供应商切换工具 CC Switch"
    );
    assert!(!e.description.contains('：') && !e.description.contains("JobObject"));
    assert_ne!(e.description, e.name_cn, "说明不许复读名称");
    // 三层命名漂移 → 三种拼法都要能搜到。
    for alias in ["ccswitch", "cc-switch", "cc switch"] {
        assert!(
            e.aliases.contains(&alias),
            "别名缺「{alias}」:命名三层漂移必须都能搜到"
        );
    }
}
