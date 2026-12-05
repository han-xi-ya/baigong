//! translucenttb 方言判据链的闸(D36/D52,第二家包渠道形态)。
//!
//! **本文件的定位**:①钉本家自己的判据(资产形制/入列闸/摘要档/框架包/孤儿数据/
//! 零托管形态);②钉"通用面对第二家是否真的通用"——`engine_generalization_gaps_are_pinned_until_fixed`
//! 那三条今天**为真**是因为引擎还按第一家形制硬编(逐条 `文件:行` 见 `spec.rs` 头注第二节),
//! 引擎改好那天这三条必须**改口成正向断言**,不许删了了事。
//!
//! **为什么不依赖注册**:`pub mod translucenttb;` 由主会话代加(lib.rs 归他人),
//! 这里用 `#[path]` 把整个方言目录(spec.rs/facts.rs/mod.rs)编进测试 crate,并配
//! `registry`/`nanazip`/`trait_` 三个别名模块解 `crate::…` 路径(照 bcu/ccswitch 的先例,
//! 差别只在连 `mod.rs` 一起吃进来,好让本家方言函数也能被闸)。注册行落地后这段可以
//! 整段换成 `use bg_modules::translucenttb::{self as ttb, facts};`,**判据一字不改**。
//!
//! 零 IO、零网络、零 PowerShell、**零真机装卸**:本机那份 TranslucentTB 是商店版
//! (`facts::LOCAL_INSTALLED_SIGNATURE` 只读实测),一律不作动作靶;装/卸/激活的执行侧闸在
//! `bg-app/tests/msix_orchestration.rs`,系统查询侧在 `bg-app/tests/pkgchan_readonly.rs`。
#![allow(dead_code)] // facts.rs 里若干常量是给装配根/后续波用的,今天没消费点不等于死码

use bg_artifact::fetch::{Asset, Release};
use bg_artifact::spec::glob_match;
use bg_artifact::spec::{
    ActionScope, ActionSupport, AssetRule, IdlePolicy, InstallChannel, InstalledProof,
    PackageIdentity, ProofClass, Quirks, RadarPolicy, Residue, Source,
};

// ── 别名层(让被 include 的方言里的 `crate::…` 路径在测试 crate 里落地)──────
mod registry {
    pub use bg_modules::registry::{CatalogEntry, KindTag};
}
mod nanazip {
    pub use bg_modules::nanazip::*;
}
mod trait_ {
    pub use bg_modules::trait_::{Module, ModuleKind, UpdateInfo};
}
#[allow(unused_imports)] // 宏由被 include 的 mod.rs 以 `crate::register_module!` 调用
use bg_modules::register_module;

#[path = "../src/translucenttb/mod.rs"]
mod translucenttb;

use crate::translucenttb as ttb;
use crate::translucenttb::facts;
// 走**本家的 re-export** 面(不是直接抓第一家):这条本身就是判据 ——
// 第二家不另造三态类型,装配根只有一份"已装"的说法。
use crate::translucenttb::{Candidate, Gap, PackageStatus, Registration, TriState};

// ── 夹具(全部由 2026-12-06 上游 API/中央目录实测表生成,不手抄第二个事实)──────

const SHA_A: &str = "3d89c83636f5d8ac127b7dd754686957bf86dbf3dbd5d12cb3021d7d7d768d41";
const SHA_B: &str = "7c0007cc1a1a1f6a3124fee3551fc3653a301d3162aeba78ed9ecf4cdd16aea3";

fn asset(name: &str, digest: Option<&str>, size: Option<u64>) -> Asset {
    Asset {
        name: name.into(),
        url: format!("https://api.example/assets/{name}"),
        browser: Some(format!(
            "https://github.com/{}/TranslucentTB/releases/download/x/{name}",
            facts::REPO_OWNER
        )),
        size,
        digest: digest.map(|d| format!("sha256:{d}")),
    }
}

fn release(tag: &str, pre: bool, assets: Vec<Asset>) -> Release {
    Release {
        version: tag.into(),
        tag: tag.into(),
        pre_release: pre,
        published_at: Some("2026-11-25T22:28:37Z".into()),
        assets,
        notes: None,
    }
}

/// 用实测形制表造整张上游列表(digest 行给合规摘要,其余一律缺位;便携 x64/arm64、
/// appinstaller、winui/vclibs 的 .appx 按表并列挂上,复现"同 release 多形制"的真实筛选面)。
fn measured_upstream() -> Vec<Release> {
    facts::MEASURED_RELEASES
        .iter()
        .map(|r| {
            let mut assets = Vec::new();
            if r.msixbundle {
                assets.push(asset(
                    facts::MSIX_ASSET_NAME,
                    r.digest.then_some(SHA_A),
                    Some(4_271_517),
                ));
            }
            if r.portable_x64 {
                assets.push(asset(
                    &format!("TranslucentTB{}", facts::PORTABLE_ASSET_SUFFIX),
                    r.digest.then_some(SHA_B),
                    Some(1_814_061),
                ));
                assets.push(asset(
                    &format!("TranslucentTB{}", facts::PORTABLE_ARM64_SUFFIX),
                    r.digest.then_some(SHA_B),
                    Some(1_769_770),
                ));
            }
            assets.push(asset(
                "TranslucentTB.appinstaller",
                r.digest.then_some(SHA_A),
                Some(2_563),
            ));
            assets.push(asset("winui-x64.appx", None, Some(4_932_370)));
            assets.push(asset("vclibs-desktop-x64.appx", None, Some(6_757_465)));
            release(r.tag, r.prerelease, assets)
        })
        .collect()
}

fn made(name: &str, version: &str, arch: &str, framework: bool) -> facts::InstalledPackage {
    facts::InstalledPackage {
        name: name.to_string(),
        version: version.to_string(),
        architecture: arch.to_string(),
        is_framework: framework,
    }
}

fn reg(version: &str) -> Registration {
    Registration {
        name: facts::PACKAGE_NAME.into(),
        family: facts::PACKAGE_FAMILY.into(),
        publisher: facts::PUBLISHER.into(),
        version: version.into(),
        package_full_name: format!("{}_{version}_x64__v826wp6bftszj", facts::PACKAGE_NAME),
    }
}

// ── ① 资产形制与入列闸 ──────────────────────────────────────────────────────

/// 实测形制表本身要钉住:上游 21 条里两条形态线各在场多少、可校验集是几条。
/// (这张表是形态取舍的证据本体;改表就必须同时过一遍 `spec.rs` 第一节的对照表。)
#[test]
fn measured_upstream_shape_table_is_pinned() {
    let rows = facts::MEASURED_RELEASES;
    assert_eq!(
        rows.len(),
        21,
        "上游 release 总数变了(2026-12-06 实测 21 条)"
    );
    let portable = rows.iter().filter(|r| r.portable_x64).count();
    let bundled = rows.iter().filter(|r| r.msixbundle).count();
    let digest = rows.iter().filter(|r| r.digest).count();
    assert_eq!(portable, 9, "便携件在场条数");
    assert_eq!(bundled, 11, "bundle.msixbundle 在场条数");
    assert_eq!(
        digest, 3,
        "GitHub 原生 digest 只在 2026.1/2026.2/2026.4 在场"
    );
    // 两条线**不等集**:2024.4 有便携无包,2021.x/2024.3 有包无便携
    assert!(
        rows.iter()
            .any(|r| r.tag == "2024.4" && r.portable_x64 && !r.msixbundle),
        "2024.4 只交付便携形态,打包线必须判它无包"
    );
    assert!(
        rows.iter()
            .any(|r| r.tag == "2021.4" && r.msixbundle && !r.portable_x64),
        "2021.4 只交付打包形态"
    );
    // 2017 线三条全是 prerelease(稳定-only 闸的输入)
    assert!(
        rows.iter()
            .filter(|r| r.tag.starts_with("2017"))
            .all(|r| r.prerelease),
        "2017.x 三条带 prerelease 标志"
    );
    // 便携档登记项:主 exe 与伴生件、以及"包里根本没有 settings.json"的实测事实
    assert_eq!(facts::PORTABLE_EXE, "TranslucentTB.exe");
    assert_eq!(
        facts::PORTABLE_COMPANIONS.len(),
        5,
        "hanxi companionNames 五件"
    );
    assert!(
        facts::MEASURED_PORTABLE_LAYOUT
            .iter()
            .all(|n| !n.contains("settings.json")),
        "别把运行期生成的配置钉成必含件(事故 #146 同族)"
    );
    assert_eq!(
        facts::MEASURED_PORTABLE_LAYOUT.len(),
        8,
        "中央目录实测 8 条目"
    );
}

/// 逐闸可分辨:六重闸每挡一重都落在自己的档位上,不许混成一个"不合格"。
#[test]
fn asset_gate_rejects_each_axis_separately() {
    // Prerelease 闸
    let pre = release(
        "2026.5",
        true,
        vec![asset(facts::MSIX_ASSET_NAME, Some(SHA_A), Some(4_271_517))],
    );
    assert_eq!(ttb::candidate(&pre), Err(ttb::Rejection::Prerelease));

    // tag 形状闸:本家是**两段年份号**,四段号(第一家形制)在这里必须出局
    for tag in [
        "2026",
        "2026.4.0.0",
        "7.0.1882.0",
        "v2026.4",
        "preview",
        "",
        "2026.4-rc1",
        "26.4",
    ] {
        let r = release(
            tag,
            false,
            vec![asset(facts::MSIX_ASSET_NAME, Some(SHA_A), Some(4_271_517))],
        );
        assert_eq!(
            ttb::candidate(&r),
            Err(ttb::Rejection::TagShape),
            "tag {tag:?} 不是 YYYY.N,不许入列"
        );
    }

    // 精确名闸:同 release 并列挂着的其它形制一律不算
    for name in [
        &format!("TranslucentTB{}", facts::PORTABLE_ASSET_SUFFIX),
        &format!("TranslucentTB{}", facts::PORTABLE_ARM64_SUFFIX),
        "TranslucentTB.appinstaller",
        "winui-x64.appx",
        "vclibs-uwp-x64.appx",
        // 2020.2 的历史散装形态(hanxi version/msix.go:66 原注点名不认)
        "TranslucentTB-package.msix",
        "vclibs.msix",
        "TranslucentTB-setup.exe",
        "x64.appxsym",
    ] {
        let r = release(
            "2026.4",
            false,
            vec![asset(name, Some(SHA_A), Some(1_000_000))],
        );
        assert_eq!(
            ttb::candidate(&r),
            Err(ttb::Rejection::MissingAsset),
            "资产 {name:?} 不是 bundle.msixbundle,不许当打包形态入列"
        );
    }

    // 尺寸闸(hanxi version/msix.go:92 `arch.Size <= 0` ⇒ 不入列)
    for size in [None, Some(0)] {
        let r = release(
            "2026.4",
            false,
            vec![asset(facts::MSIX_ASSET_NAME, Some(SHA_A), size)],
        );
        assert_eq!(ttb::candidate(&r), Err(ttb::Rejection::ZeroSize));
    }

    // 摘要硬闸:无摘要 / 空串 / 长度不对 / 大写 hex 一律不入列(宁缺毋假)
    for digest in [None, Some(""), Some("sha256:short"), Some(&"A".repeat(64))] {
        let r = release(
            "2026.4",
            false,
            vec![asset(facts::MSIX_ASSET_NAME, digest, Some(4_271_517))],
        );
        assert_eq!(
            ttb::candidate(&r),
            Err(ttb::Rejection::Digest),
            "摘要 {digest:?} 不合规就不入列,不许降级成无校验下载"
        );
    }

    // 合格档:资产名**大小写不敏感**全等(hanxi EqualFold),版本存上游 tag 原值
    let r = release(
        "2026.4",
        false,
        vec![asset("BUNDLE.MSIXBUNDLE", Some(SHA_A), Some(4_271_517))],
    );
    let c = ttb::candidate(&r).expect("大写形制的同名资产仍算打包形态");
    let want: Candidate = Candidate {
        version: "2026.4".into(),
        asset: "BUNDLE.MSIXBUNDLE".into(),
        browser: c.browser.clone(),
        size: Some(4_271_517),
        sha256: SHA_A.into(),
    };
    assert_eq!(c, want);
}

/// 整表过闸:今天可校验安装的只有三条,且只过滤不改序(降序归引擎)。
#[test]
fn only_digest_bearing_bundles_survive_the_gate() {
    let list = measured_upstream();
    let got: Vec<String> = ttb::gate_releases(&list)
        .iter()
        .map(|c| c.version.clone())
        .collect();
    assert_eq!(
        got,
        ["2026.4", "2026.2", "2026.1"],
        "无摘要的老 bundle 一条都不进"
    );
    assert!(!got.iter().any(|v| v == "2025.1" || v == "2024.4"));
}

/// 摘要档:本家**不另造** hex 闸,复用第一家的实现(通用面复用的一次实证)。
#[test]
fn digest_hard_gate_is_the_shared_implementation() {
    assert_eq!(
        nanazip::hard_sha256(Some(&format!("sha256:{SHA_A}"))).as_deref(),
        Some(SHA_A)
    );
    // 不带前缀的裸 hex 同样吃(fetch 层 digest 双格式同源)
    assert_eq!(nanazip::hard_sha256(Some(SHA_A)).as_deref(), Some(SHA_A));
    assert!(nanazip::hard_sha256(None).is_none());
    assert!(nanazip::hard_sha256(Some("")).is_none());
    assert!(nanazip::hard_sha256(Some(&"0".repeat(63))).is_none());
    assert!(nanazip::hard_sha256(Some(&"A".repeat(64))).is_none());
    // 摘要覆盖面(实测)决定入列集大小,不是展示档:21 条里只有 3 条有
    assert_eq!(
        facts::MEASURED_RELEASES.iter().filter(|r| r.digest).count(),
        3
    );
}

// ── ② tag↔包注册版本的归一(通用面缺口 3 的本家单源)─────────────────────────

#[test]
fn registry_version_mapping_is_pinned_to_three_channels() {
    // 三渠道互证:hanxi ExpectedVersion、bundle 中央目录条目名、appinstaller、本机回查
    assert_eq!(
        ttb::registry_version("2026.4").as_deref(),
        Some("2026.4.0.0")
    );
    assert_eq!(
        ttb::registry_version("2021.4").as_deref(),
        Some("2021.4.0.0")
    );
    for bad in ["2026", "v2026.4", "", "   ", "2026.4.0.0", "2026.4.1"] {
        assert_eq!(
            ttb::registry_version(bad),
            None,
            "tag {bad:?} 不该拼出包版本"
        );
    }
    assert_eq!(facts::normalize_release_version("2026.4.0.0"), "2026.4");
    assert_eq!(facts::normalize_release_version("2026.4"), "2026.4");
    assert_eq!(
        facts::normalize_release_version("x.y.z"),
        "x.y.z",
        "非数字段不洗成看着对的数"
    );
}

#[test]
fn registered_equality_survives_the_two_segment_gap() {
    // 装配根的回查是**区分大小写字符串全等**(apppackage.rs:550、:1113),账上是两段
    assert!(ttb::registered_equals_release("2026.4.0.0", "2026.4"));
    assert!(ttb::registered_equals_release("2026.4", "2026.4"));
    assert!(ttb::registered_equals_release(" 2026.4.0.0 ", "2026.4"));
    // 但不同版必须不认:回查 2026.2 不能说成"装上了 2026.4"
    assert!(!ttb::registered_equals_release("2026.2.0.0", "2026.4"));
    assert!(!ttb::registered_equals_release("2026.40.0.0", "2026.4"));
    assert!(!ttb::registered_equals_release("", "2026.4"));
    assert!(!ttb::registered_equals_release("2026.4.0.0", ""));
}

#[test]
fn radar_lit_only_when_a_newer_digest_bearing_release_exists() {
    let list = measured_upstream();
    // 未安装 ⇒ 不点亮(安装入口在版本表;"查询失败"由装配根回 Err,方言不猜)
    assert_eq!(ttb::radar_hit(None, &list), None);
    assert_eq!(ttb::radar_hit(Some("  "), &list), None);
    // 已装 2026.4.0.0(= 本机商店版那一版)⇒ 追平,不亮
    assert_eq!(ttb::radar_hit(Some("2026.4.0.0"), &list), None);
    // 已装 2026.2.0.0 ⇒ 亮,目标说**发布号**两段(不是包注册四段)
    assert_eq!(
        ttb::radar_hit(Some("2026.2.0.0"), &list),
        Some(("2026.2.0.0".to_string(), "2026.4".to_string()))
    );
    // 更高 ⇒ 降级不算更新
    assert_eq!(ttb::radar_hit(Some("2026.4.1.0"), &list), None);
    // 全被闸掉的列表 ⇒ 无从追,不亮
    let no_digest: Vec<Release> = measured_upstream()
        .into_iter()
        .map(|mut r| {
            r.assets.iter_mut().for_each(|a| a.digest = None);
            r
        })
        .collect();
    assert_eq!(ttb::radar_hit(Some("2026.2"), &no_digest), None);
}

// ── ③ 渠道安全闸对本家成立 ──────────────────────────────────────────────────

/// 三档语义穷举:**只有 Developer 放行**;Store 两档动机都拒且话术点名走商店;
/// 其余值(含空/只留空白/`Pseudo`/`Microsoft`)一律"渠道未知"拒。
#[test]
fn channel_gate_whitelist_has_exactly_one_pass_through() {
    for intent in [
        facts::ChannelIntent::Unregister,
        facts::ChannelIntent::Overwrite,
    ] {
        let store =
            facts::channel_refusal(facts::SIGNATURE_STORE, intent).expect("商店版必须拒(本机红线)");
        assert!(store.contains("商店"), "Store 档话术要点名商店:{store}");
        for must in facts::FORBIDDEN_UNWIRED_CLAIMS {
            assert!(
                !store.contains(must),
                "拒手档不许出现结果词「{must}」:{store}"
            );
        }
        // 非 Developer 的具体值:一律拒,**不许**因为"它不是 Store"就当放行
        for other in ["", "   ", "Pseudo", "Microsoft", "Ad Hoc", "development"] {
            let refused = facts::channel_refusal(other, intent)
                .unwrap_or_else(|| panic!("签名 {other:?} 不是 Developer,必须拒手"));
            assert!(
                refused.contains("渠道未知") || refused.contains("商店"),
                "拒因要说得出口: {refused}"
            );
        }
        // 唯一放行档(大小写不敏感,与真闸同谱)
        assert_eq!(
            facts::channel_refusal(facts::SIGNATURE_SIDELOAD, intent),
            None
        );
        assert_eq!(facts::channel_refusal("developer", intent), None);
    }
    // 空值归"unknown-empty",不许被读成"不是商店版"
    assert_eq!(facts::channel_label(""), "unknown-empty");
    assert_eq!(facts::channel_label(facts::SIGNATURE_STORE), "store");
    assert_eq!(facts::channel_label("  "), "unknown-empty");
    assert_eq!(facts::channel_label("Pseudo"), "unknown-other");
}

/// **本机红线的可执行形态**:本家要装的包族/发布者与机主那份商店包逐字同一,
/// 且"装最新一版"的目标版本正是商店装的那一版 ⇒ 渠道闸必须排在"已在册"短路之前。
#[test]
fn store_redline_hits_this_module_by_identity_and_version() {
    let id = ttb::spec::identity();
    assert_eq!(
        (id.package_name.as_str(), id.package_family.as_str()),
        (facts::PACKAGE_NAME, facts::PACKAGE_FAMILY)
    );
    // 实测:本机在册 = 商店签名 + 2026.4.0.0
    assert_eq!(facts::LOCAL_INSTALLED_SIGNATURE, "Store");
    assert_eq!(
        ttb::registry_version("2026.4").as_deref(),
        Some(facts::LOCAL_INSTALLED_VERSION),
        "本家最新可装档的包版本 == 本机商店版 ⇒ 没有渠道闸就会拿商店那份回『已装』"
    );
    for intent in [
        facts::ChannelIntent::Unregister,
        facts::ChannelIntent::Overwrite,
    ] {
        assert!(
            facts::channel_refusal(facts::LOCAL_INSTALLED_SIGNATURE, intent).is_some(),
            "本机现值必须落在拒手档({intent:?})"
        );
    }
    // 已装态判据链也承认这一份是"已注册"(但百工不动它)
    let s = PackageStatus {
        registered: Some(reg(facts::LOCAL_INSTALLED_VERSION)),
        cached: vec![],
    };
    assert_eq!(s.state(), TriState::Registered);
    assert!(
        s.phrase().contains("不可知"),
        "零托管形态必须承认运行态不可知"
    );
}

/// 包渠道的结构性接线条件:装配根**按 proof 分叉**(不写 id 名单)。
#[test]
fn spec_routes_to_the_package_channel() {
    let s = ttb::spec();
    assert_eq!(
        s.install_channel.proof(),
        InstalledProof::PackageRegistration,
        "已装真相必须是包注册查询(缓存目录在 ≠ 已装,台账点名的反例)"
    );
    assert_eq!(
        s.install_channel.residue(),
        Residue::PackageUnregisterKeepCache,
        "卸载 ≠ 删缓存:残留档必须保留原包缓存"
    );
    let InstallChannel::Msix(c) = &s.install_channel else {
        panic!("本家按 MSIX 实施(形态取舍见 spec.rs 第一节)");
    };
    assert!(c.version_equal_gate, "装后回查版本全等才算成功");
    assert!(!c.hosts_process, "零进程托管");
    assert!(
        !c.requires_elevation,
        "当前用户级 Add-AppxPackage 免提权(hanxi service.go InstallMsix 原注)"
    );
    assert!(
        !s.quirks.contains(Quirks::ELEVATE),
        "提权是另一条轴(`MODULES.md §6.5`):本家两条通道都不依赖提权,不许把无关动作误伤成 Unwired"
    );
    assert!(!s.data_dir_shared_with_upstream);
}

// ── ④ 框架包依赖:只查不装 ─────────────────────────────────────────────────

#[test]
fn framework_deps_come_from_the_official_appinstaller() {
    // 上游 appinstaller@2026.4 声明三族(六条 <Package> 按 Name+MinVersion 归并)
    let names: Vec<&str> = facts::FRAMEWORK_DEPS.iter().map(|d| d.name).collect();
    assert_eq!(
        names,
        [
            "Microsoft.VCLibs.140.00.UWPDesktop",
            "Microsoft.VCLibs.140.00",
            "Microsoft.UI.Xaml.2.8"
        ]
    );
    // 本机只读实测三族全部在册 ⇒ 判定应全绿(话术仍须说"只查不装")
    let installed = facts::local_measured_packages();
    let status = facts::check_framework_deps(&installed);
    assert_eq!(status.len(), 3);
    for (dep, st) in &status {
        assert!(
            matches!(st, facts::DepStatus::Satisfied { .. }),
            "{} 本机实测达标: {st:?}",
            dep.name
        );
    }
    let copy = facts::framework_copy(&status);
    assert!(copy.contains("只查不装"), "齐备档也要说清宾语: {copy}");
    assert!(
        !copy.contains("百工已安装") && !copy.contains("已补装"),
        "谎报: {copy}"
    );
}

/// **数字位比较不是洁癖**:字典序会把达标的机器判成缺依赖,反之亦然。
#[test]
fn dependency_versions_compare_by_numeric_segments() {
    let dep = &facts::FRAMEWORK_DEPS[0]; // MinVersion 14.0.33728.0
                                         // 字典序陷阱:`14.0.9999.0` 按字符串比"大于" `14.0.33728.0`(第 7 字符 '9' > '3')
    assert!(
        "14.0.9999.0" > "14.0.33728.0",
        "先钉住字典序会判错这个事实(第 7 字符 '9' > '3')"
    );
    assert_eq!(
        facts::dep_status(dep, &[made(dep.name, "14.0.9999.0", "x64", true)]),
        facts::DepStatus::Outdated {
            found: "14.0.9999.0".into(),
            need: dep.min_version.into()
        },
        "按数字位:9999 < 33728 ⇒ 偏低,不许判达标"
    );
    // 反向:字典序会判小的实际达标
    assert_eq!(
        facts::dep_status(dep, &[made(dep.name, "14.0.33728.0", "x64", true)]),
        facts::DepStatus::Satisfied {
            found: "14.0.33728.0".into()
        }
    );
    // 段数不等也要按数值补齐(14.0.33728 与 14.0.33728.0 同版)
    assert_eq!(
        facts::dep_status(dep, &[made(dep.name, "14.0.33728", "x64", true)]),
        facts::DepStatus::Satisfied {
            found: "14.0.33728".into()
        }
    );
    // 解析不了的版本串 ⇒ 不猜序,按不达标落话术
    assert_eq!(
        facts::dep_status(dep, &[made(dep.name, "nightly", "x64", true)]),
        facts::DepStatus::Outdated {
            found: "nightly".into(),
            need: dep.min_version.into()
        }
    );
}

#[test]
fn dependency_missing_or_older_never_says_installed() {
    let dep = &facts::FRAMEWORK_DEPS[2]; // Microsoft.UI.Xaml.2.8 ≥ 8.2501.31001.0
                                         // 偏低(数字位:8.2305 < 8.2501)
    assert_eq!(
        facts::dep_status(dep, &[made(dep.name, "8.2305.16002.0", "x64", true)]),
        facts::DepStatus::Outdated {
            found: "8.2305.16002.0".into(),
            need: dep.min_version.into()
        }
    );
    // 同名不同包:前缀同族的 CBS **不算** WinUI 2.8(本机实测在册的陷阱档)
    assert_eq!(
        facts::dep_status(
            dep,
            &[made(
                "Microsoft.UI.Xaml.CBS",
                "8.9999.99999.0",
                "neutral",
                true
            )]
        ),
        facts::DepStatus::Missing
    );
    // 同名但不是框架包(应用件)也不算依赖
    assert_eq!(
        facts::dep_status(dep, &[made(dep.name, "9.0.0.0", "x64", false)]),
        facts::DepStatus::Missing
    );
    // 只有 arm64 件 ⇒ 本机(x64)用不上 ⇒ 缺失,不许说"已具备"
    assert_eq!(
        facts::dep_status(dep, &[made(dep.name, "9.0.0.0", "arm64", true)]),
        facts::DepStatus::Missing
    );
    // 多份取"任一份达标":本机 UI.Xaml.2.8 同时在册 x86/x64 两版
    assert_eq!(
        facts::dep_status(
            dep,
            &[
                made(dep.name, "8.2501.31001.0", "x86", true),
                made(dep.name, "8.2511.26001.0", "x64", true)
            ]
        ),
        facts::DepStatus::Satisfied {
            found: "8.2511.26001.0".into()
        }
    );
    // 缺失档话术:指路两条且都不由百工代做
    let copy = facts::framework_copy(&facts::check_framework_deps(&[]));
    for must in ["百工不代装", "appinstaller", "微软商店"] {
        assert!(copy.contains(must), "缺依赖档必须指路「{must}」: {copy}");
    }
    for forbidden in facts::FORBIDDEN_RUNTIME_CLAIMS {
        assert!(
            !copy.contains(forbidden),
            "缺依赖档出现冒充词「{forbidden}」: {copy}"
        );
    }
    // 没查过 ⇒ 明说没查过(空集不等于全绿)
    assert!(facts::framework_copy(&[]).contains("不知道"));
}

/// 只查不装的**声明面**证据:本家没有"装依赖"的动词,也没有依赖安装通道。
#[test]
fn no_dependency_install_surface_is_declared() {
    assert!(ttb::DEPENDENCY_INSTALL_CHANNEL.is_none());
    for a in &ttb::spec().actions {
        let id = a.id.to_lowercase();
        for forbidden in ["depend", "framework", "vclibs", "winui", "runtime"] {
            assert!(
                !id.contains(forbidden),
                "本家声明了依赖安装类动词 {:?}(hanxi 零安装路径,只陈述)",
                a.id
            );
        }
    }
    // hanxi 侧的实证形状:打包线只认 bundle.msixbundle,winui/vclibs 的 .appx 一概不下
    let with_appx = release(
        "2026.4",
        false,
        vec![
            asset("winui-x64.appx", Some(SHA_A), Some(4_932_370)),
            asset("vclibs-desktop-x64.appx", Some(SHA_A), Some(6_757_465)),
        ],
    );
    assert_eq!(
        ttb::candidate(&with_appx),
        Err(ttb::Rejection::MissingAsset)
    );
}

// ── ⑤ 孤儿数据:四种形态各有各的话术,互不顶掉 ───────────────────────────────

#[test]
fn orphan_path_is_derived_from_the_constant_family_only() {
    // hanxi msix_orphan.go:102-110:路径 = %LOCALAPPDATA%\Packages\<包族名常量>,零入参
    let dir = facts::package_data_dir(r"C:\Users\Administrator\AppData\Local").expect("有值");
    assert!(dir.ends_with(facts::PACKAGE_FAMILY), "{dir}");
    assert!(dir.contains("\\Packages\\"), "{dir}");
    assert_eq!(
        facts::package_data_dir("  "),
        None,
        "LOCALAPPDATA 缺失就回 None"
    );
    assert_eq!(facts::package_data_dir(""), None);
    // 实测本机:包族目录在场 + **2026-09-27 事故留下的隔离备份也在场**(未被清扫)
    assert!(facts::is_orphan_backup(&format!(
        "{}.orphan-20260927",
        facts::PACKAGE_FAMILY
    )));
    assert!(
        !facts::is_orphan_backup(facts::PACKAGE_FAMILY),
        "包族本体目录不是备份:备份是另一个名字,不在探测与处理射程内"
    );
    assert!(
        !facts::is_orphan_backup("Microsoft.UI.Xaml.2.8.orphan-20260927"),
        "别家包的同名中缀不许被本家认成自己的备份"
    );
}

#[test]
fn orphan_verdicts_do_not_shadow_each_other() {
    let fam = facts::PACKAGE_FAMILY;
    let cases: Vec<(&str, facts::OrphanVerdict, Vec<&str>, Vec<&str>)> = vec![
        (
            "在册即活数据",
            facts::OrphanVerdict::LiveRegistration,
            vec!["仍在系统中注册", "请先卸载"],
            vec![
                "检测到上次安装的孤儿数据",
                "没有可隔离的残留",
                "只找到既有隔离备份",
            ],
        ),
        (
            "无册 + 目录在场 = 孤儿",
            facts::OrphanVerdict::Orphan {
                path: format!(r"C:\Users\x\AppData\Local\Packages\{fam}"),
            },
            vec!["检测到上次安装的孤儿数据阻碍注册", "改名隔离", ".orphan-"],
            vec!["仍在系统中注册", "没有可隔离的残留", "只找到既有隔离备份"],
        ),
        (
            "目录不在场 = 无事可做",
            facts::OrphanVerdict::Absent,
            vec!["未检测到孤儿数据目录", "没有可隔离的残留"],
            vec![
                "检测到上次安装的孤儿数据阻碍注册",
                "请先卸载",
                "只找到既有隔离备份",
            ],
        ),
        (
            "只剩隔离备份 = 已处理过",
            facts::OrphanVerdict::QuarantinedOnly {
                path: format!(r"C:\Users\x\AppData\Local\Packages\{fam}.orphan-20260927"),
            },
            vec!["只找到既有隔离备份", "自行删除该备份"],
            vec![
                "检测到上次安装的孤儿数据阻碍注册",
                "未检测到孤儿数据目录",
                "请先卸载",
            ],
        ),
        (
            "查不清 = 宁缺毋滥",
            facts::OrphanVerdict::Unproven,
            vec!["无法确证", "宁可不说有"],
            vec![
                "检测到上次安装的孤儿数据阻碍注册",
                "仍在系统中注册",
                "只找到既有隔离备份",
            ],
        ),
    ];
    assert_eq!(cases.len(), 5, "四条落点 + 一条盲区,一条都不能少");
    // 短标签两两不同(UI 分档靠它)—— 先收标签,免得下面 into_iter 把 cases 吃掉
    let mut labels: Vec<&str> = cases.iter().map(|(_, v, ..)| v.label()).collect();
    let total = labels.len();
    for (label, verdict, must_have, must_not) in cases {
        let copy = verdict.copy();
        for m in must_have {
            assert!(copy.contains(m), "{label} 档缺关键句「{m}」: {copy}");
        }
        for n in must_not {
            assert!(
                !copy.contains(n),
                "{label} 档顶掉了别档的话术「{n}」: {copy}"
            );
        }
        // 任何一档都不许谎报清理结果:策略是改名隔离,且执行面未接线
        for forbidden in ["已清理", "已删除", "已隔离完成"] {
            assert!(
                !copy.contains(forbidden),
                "{label} 档出现冒充词「{forbidden}」: {copy}"
            );
        }
    }
    labels.sort_unstable();
    labels.dedup();
    assert_eq!(labels.len(), total, "五档短标签必须两两不同: {labels:?}");
}

#[test]
fn orphan_probe_assembles_the_four_landing_points() {
    let fam = facts::PACKAGE_FAMILY;
    // ①在册(哪怕目录在场)⇒ 活数据;hanxi 只在查无注册时才进探测
    assert_eq!(
        facts::orphan_verdict(Some(true), Some(true), true, "x"),
        facts::OrphanVerdict::LiveRegistration
    );
    // ②无册 + 目录在场 ⇒ 孤儿
    assert_eq!(
        facts::orphan_verdict(Some(false), Some(true), false, fam),
        facts::OrphanVerdict::Orphan { path: fam.into() }
    );
    // ③无册 + 不在场 ⇒ 无事可做
    assert_eq!(
        facts::orphan_verdict(Some(false), Some(false), false, ""),
        facts::OrphanVerdict::Absent
    );
    // ④无册 + 只剩备份 ⇒ 不在射程
    assert_eq!(
        facts::orphan_verdict(Some(false), Some(false), true, fam),
        facts::OrphanVerdict::QuarantinedOnly { path: fam.into() }
    );
    // 盲区两档:注册查询失败 / 目录状态查不清 ⇒ Unproven
    assert_eq!(
        facts::orphan_verdict(None, Some(true), false, fam),
        facts::OrphanVerdict::Unproven
    );
    assert_eq!(
        facts::orphan_verdict(Some(false), None, false, fam),
        facts::OrphanVerdict::Unproven
    );
}

#[test]
fn isolate_gates_refuse_in_authority_order() {
    // 闸①:探测能力缺席/查询失败 ⇒ 拒(无法证明无注册不许动手)
    assert!(matches!(
        facts::isolate_gate(None, Some("不支持 -AllUsers 探测"), true, true),
        facts::IsolateGate::RefusedRegistration(_)
    ));
    // 闸①:仍在册 ⇒ 拒,并指路"先卸载"
    let facts::IsolateGate::RefusedRegistration(msg) =
        facts::isolate_gate(Some(true), None, true, true)
    else {
        panic!("在册包的数据是活数据,必须拒");
    };
    assert!(msg.contains("请先直接卸载"), "{msg}");
    // 闸②:不在场 ⇒ 拒空转
    let facts::IsolateGate::RefusedAbsent(msg) =
        facts::isolate_gate(Some(false), None, false, true)
    else {
        panic!("目录不在场必须拒空转");
    };
    assert!(msg.contains("没有可隔离的残留"), "{msg}");
    // 闸③:指纹清点失败 ⇒ 拒动(绝不带盲区动手)
    let facts::IsolateGate::RefusedInventory(msg) =
        facts::isolate_gate(Some(false), None, true, false)
    else {
        panic!("清点失败必须拒动");
    };
    assert!(msg.contains("拒绝隔离"), "{msg}");
    // 三闸全过才许动
    assert_eq!(
        facts::isolate_gate(Some(false), None, true, true),
        facts::IsolateGate::Proceed
    );
}

// ── ⑥ 打包部署失败归因:四档互不顶掉(case 序即分流序)───────────────────────

#[test]
fn failure_attribution_orders_orphan_before_infrastructure() {
    // 孤儿档:CF6/D05 **伴生**删数据现场指纹(hanxi service.go:1066-1092 三条任一)
    let orphan_cases = [
        ("0x80073CF6 0x800703FA", ""),
        ("0x80073D05", "删除程序包先前已有的应用程序数据时出错"),
        ("0x80073CF6", "注册 windows.stateExtension 失败"),
        ("0x80073CF6", "Register windows.StateExtension failed"),
    ];
    for (hr, detail) in orphan_cases {
        assert_eq!(
            facts::classify_failure("APP_PACKAGE_REGISTER_FAILED", hr, detail),
            facts::FailureClass::OrphanBlock,
            "孤儿指纹必须命中孤儿档: {hr} / {detail}"
        );
    }
    // 仅 CF6/D05 无伴生 ⇒ 基础设施档
    assert_eq!(
        facts::classify_failure("APP_PACKAGE_REGISTER_FAILED", "0x80073CF6", "其它明细"),
        facts::FailureClass::InfraMissing
    );
    // 依赖档:通道码或 CF3 指纹
    assert_eq!(
        facts::classify_failure("APP_PACKAGE_DEPENDENCY_MISSING", "", ""),
        facts::FailureClass::FrameworkMissing
    );
    assert_eq!(
        facts::classify_failure("", "0x80073CF3", ""),
        facts::FailureClass::FrameworkMissing
    );
    // 签名档
    assert_eq!(
        facts::classify_failure("APP_PACKAGE_SIGNATURE_INVALID", "0x80073CFD", ""),
        facts::FailureClass::SignatureUntrusted
    );
    // 其余一律 Other:不许套现成说法
    assert_eq!(
        facts::classify_failure("APP_PACKAGE_IN_USE", "0x80073D28", "包正在使用"),
        facts::FailureClass::Other
    );
}

#[test]
fn failure_copy_points_each_class_at_a_different_action() {
    let orphan = facts::failure_copy(facts::FailureClass::OrphanBlock);
    let infra = facts::failure_copy(facts::FailureClass::InfraMissing);
    let dep = facts::failure_copy(facts::FailureClass::FrameworkMissing);
    let sig = facts::failure_copy(facts::FailureClass::SignatureUntrusted);
    let other = facts::failure_copy(facts::FailureClass::Other);
    assert!(orphan.contains("孤儿数据") && orphan.contains("改名隔离"));
    assert!(infra.contains("包注册基础设施") && infra.contains("便携版即正解"));
    assert!(dep.contains("框架包") && dep.contains("百工不代装"));
    assert!(sig.contains("签名") && sig.contains("官方发布渠道"));
    assert!(other.contains("无预设归因"));
    // 四档各指一件事:互相顶掉就等于把真凶说错
    assert!(!orphan.contains("框架包"));
    assert!(!infra.contains("孤儿数据"));
    assert!(!dep.contains("改名隔离"));
    assert!(!sig.contains("开发者模式"), "机主实证的冤枉路措辞不许复活");
    for c in [orphan, infra, dep, sig, other] {
        assert!(
            !c.contains("已安装成功") && !c.contains("已修复"),
            "归因档谎报结果: {c}"
        );
    }
}

// ── ⑦ 零托管进程 ⇒ 启停/唤窗不许出现可用钮 ─────────────────────────────────

#[test]
fn zero_hosted_process_declares_no_actionable_surface() {
    let s = ttb::spec();
    assert!(s.process.exe.is_empty(), "包渠道没有落位 exe");
    assert!(s.process.args.is_empty() && s.process.env.is_empty());
    assert!(!s.has_main_window);
    assert!(s.process.window_class.is_none() && s.process.window_title_like.is_none());
    assert!(s.process.mutex.is_none() && s.process.messenger.is_none());
    assert!(!s.has_stdout_log);
    assert!(s.config_dir.is_empty(), "不拿推导路径凑数");
    assert!(
        s.shortcut_name.is_empty(),
        "入口是包注册自带磁贴,不另造 .lnk"
    );
    assert_eq!(s.idle_policy, IdlePolicy::Never);
    assert!(s.quit_advisory.is_empty(), "没有退出动作就没有可预告的后果");
    // 三条通道常量:启停/唤窗/状态重设都无通道
    assert!(ttb::KILL_CHANNEL.is_none());
    assert!(ttb::WINDOW_CHANNEL.is_none());
    assert!(ttb::STATE_RESET_CHANNEL.is_none());
    // **零 terminate 声明**(照第一家做法钉死):零托管 ⇒ 加一颗就是永远点不到的死钮;
    // 判据单源在 bg-modules/tests/terminate_action.rs 的 should_have_terminate_button
    // (EXTERNAL_INSTANCES ∧ exe 非空),本家两条都不成立。
    assert!(!s.quirks.contains(Quirks::EXTERNAL_INSTANCES));
    for a in &s.actions {
        assert_ne!(a.id, "terminate_external", "包渠道形态不该声明结束外部实例");
    }
    // 通用启停/唤窗动词也不许出现在模块动作表里(那是 HostedCommand 面,由 hosts_process=false 拒)
    for forbidden in [
        "start",
        "stop",
        "quit",
        "activate",
        "show",
        "open_window",
        "reset_state",
    ] {
        assert!(
            s.actions.iter().all(|a| a.id != forbidden),
            "本家声明了通用启停类动词 {forbidden:?},与零托管矛盾"
        );
    }
    // 话术面(卸载确认框是唯一常驻文案)不许许诺百工做不到的事
    for forbidden in facts::FORBIDDEN_RUNTIME_CLAIMS {
        assert!(
            !s.uninstall_advisory.contains(forbidden),
            "卸载附注出现冒充词「{forbidden}」:{}",
            s.uninstall_advisory
        );
    }
    assert!(
        s.uninstall_advisory.contains("商店") && s.uninstall_advisory.contains("不会代卸"),
        "本家最重要的那条红线必须写进确认框:{}",
        s.uninstall_advisory
    );
}

/// **接线契约分叉闸**:动作表的 `served` 必须与 `facts::ACTION_WIRING` 同档,
/// 每行都要有点名 `文件:行` 的 blocker 与"接上后翻哪一行"的改口清单。
#[test]
fn action_served_matches_wiring_contract() {
    let s = ttb::spec();
    assert_eq!(
        s.actions.len(),
        facts::ACTION_WIRING.len(),
        "动作表与接线契约表行数不等(声明与接线状态分叉的起点)"
    );
    for a in &s.actions {
        let c = facts::wiring_for(&a.id).unwrap_or_else(|| panic!("{} 没有接线契约行", a.id));
        let want = if c.wired {
            ActionSupport::Wired
        } else {
            ActionSupport::Unwired
        };
        assert_eq!(a.served, want, "{}:served 与契约分叉", a.id);
        assert!(
            c.blocker.contains(':'),
            "{}:blocker 必须点到 文件:行 一级:{}",
            a.id,
            c.blocker
        );
        assert!(
            c.flip_lines
                .iter()
                .any(|l| l.contains("translucenttb/spec.rs") && l.contains(&a.id)),
            "{}:改口清单必须点名本家 spec.rs 的那一行:{:?}",
            a.id,
            c.flip_lines
        );
        // 未接线 ⇒ 钮不许上屏:能力面只发 Wired(bg-app/src/host_view.rs 的 capabilities 过滤),
        // 这里钉声明侧的对偶:两颗钮都必须明写 Unwired,且话术位留空(不编造分态文案)
        if !c.wired {
            assert_eq!(a.served, ActionSupport::Unwired);
            assert!(a.title_for.is_empty(), "{}:零托管形态无状态词可分档", a.id);
        }
    }
}

/// 两颗钮今天的实情与理由必须落在数据上,不许因"判据写好了"就冒充已接线。
#[test]
fn unwired_verdicts_are_recorded_not_marked_available() {
    let s = ttb::spec();
    let unwired: Vec<&str> = s
        .actions
        .iter()
        .filter(|a| a.served == ActionSupport::Unwired)
        .map(|a| a.id.as_str())
        .collect();
    assert_eq!(
        unwired,
        ["msix.clean_orphan"],
        "未接线名单多一颗是下架,少一颗是假入口(remove_cache 已于 2026-12-06 批 B 翻 Wired)"
    );
    for a in &s.actions {
        // 回执档仍是可回读档(接线状态 ≠ 判据档位,不许顺手降成 Unprovable)
        assert_eq!(a.proof_class, ProofClass::SyncReceipt, "{}", a.id);
        assert!(!a.label.is_empty());
        for forbidden in facts::FORBIDDEN_UNWIRED_CLAIMS {
            assert!(
                !a.label.contains(forbidden),
                "{} 钮名出现结果词「{forbidden}」",
                a.id
            );
        }
    }
    // 宾语形状:删缓存指名版本;孤儿隔离是模块级(hanxi 路径零入参)
    assert_eq!(
        s.actions
            .iter()
            .find(|a| a.id == "packages.remove_cache")
            .map(|a| a.scope),
        Some(ActionScope::Version)
    );
    assert_eq!(
        s.actions
            .iter()
            .find(|a| a.id == "msix.clean_orphan")
            .map(|a| a.scope),
        Some(ActionScope::Module)
    );
    // import_local **不声明**:打包形态没有"导入本地包再注册"的 hanxi 契约;
    // 声明了就要按 §6.3 的规矩标 Wired+Module,那是凭空开一条动词面。
    assert!(
        s.actions.iter().all(|a| a.id != "import_local"),
        "本家没有导入链的接线点,不许声明 import_local"
    );
}

// ── ⑧ 家族共享面(三态链/AUMID 闸)对本家成立,不抄第二份 ────────────────────

#[test]
fn shared_tri_state_chain_works_for_this_family() {
    // 本家 re-export 第一家的三态类型 ⇒ 装配根只有一份"已装"的说法
    let s = PackageStatus {
        registered: Some(reg("2026.4.0.0")),
        cached: vec![],
    };
    assert_eq!(s.state(), TriState::Registered);
    let phrase = s.phrase();
    assert!(
        phrase.contains("已注册") && phrase.contains("2026.4.0.0"),
        "{phrase}"
    );
    assert!(
        phrase.contains("不可知"),
        "零托管形态要说清运行态不可知: {phrase}"
    );
    // 只有缓存、无注册 ⇒ 明说"没装进系统"(台账点名反例的正面写法)
    let cached_only = PackageStatus {
        registered: None,
        cached: vec!["2026.4".into()],
    };
    assert_eq!(cached_only.state(), TriState::CachedOnly);
    assert!(cached_only.phrase().contains("尚未部署进系统"));
    assert_eq!(
        PackageStatus {
            registered: None,
            cached: vec![]
        }
        .state(),
        TriState::NotInstalled
    );
    // 升降级判定按数字位:在册四段 vs 目标两段 = 同一版
    assert_eq!(
        s.gap("2026.4"),
        Gap::Equal,
        "两段发布号与四段包版本必须判等"
    );
    assert_eq!(s.gap("2026.2"), Gap::Downgrade);
    assert_eq!(s.gap("2027.1"), Gap::Upgrade);
    assert_eq!(s.gap("不是版本"), Gap::Unknown);
    assert_eq!(cached_only.gap("2026.4"), Gap::NotRegistered);
}

#[test]
fn activation_uses_the_shared_aumid_gate() {
    // 单源在 crate::nanazip::activation(装配根对所有包渠道都调它);本家不再抄一份
    let a = nanazip::activation(&ttb::spec::identity()).expect("本家身份必须过注入闸");
    assert_eq!(
        a.aumid,
        format!("{}!{}", facts::PACKAGE_FAMILY, facts::MAIN_APP_ID)
    );
    assert_eq!(a.arg, format!("shell:AppsFolder\\{}", a.aumid));
    assert_eq!(a.exe, "explorer.exe");
    // 注入面:族名含 `!` ⇒ AUMID 分隔符不唯一,共享闸当场拒
    let hostile = PackageIdentity {
        package_family: format!("{}!", facts::PACKAGE_FAMILY),
        ..ttb::spec::identity()
    };
    assert!(nanazip::activation(&hostile).is_err());
    let blank = PackageIdentity {
        publisher: "   ".into(),
        ..ttb::spec::identity()
    };
    assert!(nanazip::activation(&blank).is_err());
    let wildcard = PackageIdentity {
        package_name: format!("{}*", facts::PACKAGE_NAME),
        ..ttb::spec::identity()
    };
    assert!(nanazip::activation(&wildcard).is_err());
}

// ── ⑨ 声明面取值与登记条目 ──────────────────────────────────────────────────

#[test]
fn spec_source_and_asset_pattern_are_the_measured_upstream() {
    let s = ttb::spec();
    match &s.source {
        Source::Github { owner, name } => {
            assert_eq!(
                (owner.as_str(), name.as_str()),
                (facts::REPO_OWNER, facts::REPO_NAME)
            )
        }
        other => panic!("本家是 GitHub Releases 形态,得 {other:?}"),
    }
    assert_eq!(s.repo_url, facts::REPO_URL);
    let AssetRule::MsixConstAsset {
        pattern,
        tag_segments,
    } = &s.asset
    else {
        panic!("资产形制必须是 Msix 第二形制(恒定名 + 年份 tag;取舍裁决见 spec.rs 第一节)");
    };
    assert_eq!(pattern, facts::MSIX_ASSET_NAME);
    assert_eq!(
        *tag_segments,
        facts::TAG_SEGMENTS,
        "形制声明位必须与本家 tag 判据同源(都是两段年份号)"
    );
    assert_eq!(*tag_segments, 2);
    assert!(
        !pattern.contains('*'),
        "恒定资产名用全等档,通配会把旁系件放进来"
    );
    assert!(glob_match(pattern, "bundle.msixbundle"));
    assert!(glob_match(pattern, "BUNDLE.MSIXBUNDLE"));
    for foreign in [
        &format!("TranslucentTB{}", facts::PORTABLE_ASSET_SUFFIX),
        "TranslucentTB.appinstaller",
        "winui-x64.appx",
        "vclibs.msix",
    ] {
        assert!(
            !glob_match(pattern, foreign),
            "旁系形制 {foreign:?} 不得命中"
        );
    }
    assert_eq!(s.update.radar, RadarPolicy::StableOnly);
    assert!(
        s.update.strip_suffixes.is_empty(),
        "上游 tag 无 v 前缀,无后缀可剥"
    );
    assert!(s.min_version.is_none(), "形状闸/摘要闸不是版本下限闸");
    assert!(
        !s.radar_opt_out,
        "百工新增雷达面(hanxi 打包线无 CheckUpdate)"
    );
    assert!(
        s.layout.required.is_empty() && s.layout.anchor.is_empty(),
        "包渠道无解包落位"
    );
}

/// **通用面四条缺口的收口证据**(2026-12-06 批 B:由"钉缺口仍在"改口成正向断言,
/// 这正是本测试原文写下的处置口径 —— 不许删了了事)。
/// 每一条同时钉**反向档**:第一家与所有解包形态的旧判据不许被顺手放宽。
#[test]
fn engine_generalization_gaps_are_closed() {
    let s = ttb::spec();
    let tag = "2026.4";
    let AssetRule::MsixConstAsset {
        pattern,
        tag_segments,
    } = &s.asset
    else {
        panic!("本家形制声明必须是 MsixConstAsset");
    };
    // 缺口 1:精确名改由 spec pattern 派生(无 `*` = 恒定名),第一家字面量零变化
    assert_eq!(
        bg_artifact::msix::expected_asset_name_from(pattern, tag).as_deref(),
        Some(facts::MSIX_ASSET_NAME),
        "本家缓存提交的精确名闸现在吃自己的名字"
    );
    assert_eq!(
        bg_artifact::msix::expected_asset_name(tag),
        format!("NanaZip_{tag}.msixbundle"),
        "第一家那条仍是 NanaZip_ 精确名(不许顺手放宽)"
    );
    // 缺口 2:段数按 spec 派生;旧的四段函数仍是四段(第一家零变化)
    assert!(bg_artifact::packagecache::check_version_shape_with(tag, *tag_segments).is_ok());
    assert!(bg_artifact::packagecache::check_version_shape_with(tag, 4).is_err());
    assert!(bg_artifact::packagecache::check_version_shape(tag).is_err());
    assert!(bg_artifact::packagecache::check_version_shape("2026.4.0.0").is_ok());
    for bad in ["2026", "2026.4.5", "../x", "2026.4-rc", ""] {
        assert!(
            bg_artifact::packagecache::check_version_shape_with(bad, 2).is_err(),
            "坏形状 {bad:?} 仍须拒(派生段数不等于放宽白名单)"
        );
    }
    // 缺口 4:恒定名形制下 pick 挑得中(展示层不再整表谎报)
    let assets = vec![asset(facts::MSIX_ASSET_NAME, Some(SHA_A), Some(4_271_517))];
    assert!(s.asset.pick(&assets, tag).is_some(), "本家行该标成可装");
    // 但别的形制(便携 zip / appinstaller / .appx)一条都不许命中:精确名全等就是新防线
    for foreign in [
        "TranslucentTB-portable-x64.zip",
        "TranslucentTB.appinstaller",
        "winui-x64.appx",
        "bundle.msix",
    ] {
        assert!(
            s.asset
                .pick(&[asset(foreign, Some(SHA_A), Some(1))], tag)
                .is_none(),
            "旁系形制 {foreign:?} 不得命中"
        );
    }
    // 而带版本位的形制仍要求版本在名里(反向档)
    let nn = vec![asset(&format!("NanaZip_{tag}.msixbundle"), None, None)];
    assert!(
        AssetRule::Msix {
            pattern: "NanaZip_*.msixbundle".into()
        }
        .pick(&nn, "3.1.1422.0")
        .is_none(),
        "第一家形制:名不含目标版本就不选"
    );
    assert!(
        ttb::candidate(&release(tag, false, assets)).is_ok(),
        "方言闸与引擎形制同判(同一条 release 两边都得收)"
    );
    // 缺口 3:回查期望值补齐成包注册形制;比较本身仍严格全等,归一只做补零
    assert_eq!(
        bg_artifact::msix::package_version(tag, *tag_segments),
        format!("{tag}{}", facts::REGISTRY_VERSION_SUFFIX),
        "补齐结果必须与本家单源 registry_version 同值"
    );
    assert!(bg_artifact::msix::same_package_version("2026.4.0.0", tag));
    assert!(
        !bg_artifact::msix::same_package_version("2026.5", tag),
        "相邻版本仍判不等"
    );
    assert!(!bg_artifact::msix::same_package_version(
        "2026.4.1.0",
        "2026.4"
    ));
    assert!(ttb::registered_equals_release("2026.4.0.0", tag));
}

/// 形制声明位与方言闸必须互证:`tag_segments`、`registry_version`、`is_year_tag` 三处
/// 说的是同一件上游事实(档案 #2:同一事实两处表达必然漂移,这里把它钉成一条等式)。
#[test]
fn shape_bits_agree_with_the_dialect_gate() {
    let s = ttb::spec();
    let AssetRule::MsixConstAsset {
        pattern,
        tag_segments,
    } = &s.asset
    else {
        panic!("本家形制声明必须是 MsixConstAsset");
    };
    assert_eq!(bg_artifact::msix::PACKAGE_VERSION_SEGMENTS, 4);
    assert_eq!(pattern, facts::MSIX_ASSET_NAME);
    for tag in ["2022.1", "2026.4", "2026.12"] {
        assert!(facts::is_year_tag(tag), "{tag} 该过本家 tag 判据");
        assert_eq!(
            bg_artifact::msix::package_version(tag, *tag_segments),
            ttb::registry_version(tag).expect("本家单源给得出包版本"),
            "引擎补齐与方言 registry_version 必须同值:{tag}"
        );
    }
    // 段数闸**过不了**的串:方言 tag 判据也拒,且引擎不洗成一个看着像的包版本
    for bad in ["2026", "2026.4.0.0", "v2026.4", ""] {
        assert!(!facts::is_year_tag(bad), "{bad:?} 不该被当成年份 tag");
        assert_eq!(
            bg_artifact::msix::package_version(bad, *tag_segments),
            bad,
            "不合段数的串不许被洗成包版本:{bad:?}"
        );
    }
    // 段数闸**过了**但年份形状不对的(`26.4` = 两段数字,年只有两位):
    // 形状闸管的是"能不能拼进目录名",入列资格归方言闸 —— 两层各管各的,都要拒得下
    assert_eq!(
        bg_artifact::msix::package_version("26.4", *tag_segments),
        "26.4.0.0",
        "两段纯数字就补零(形状闸的口径,不含年份语义)"
    );
    assert!(!facts::is_year_tag("26.4"), "但本家方言不认两位年份的 tag");
    assert!(
        ttb::candidate(&release(
            "26.4",
            false,
            vec![asset(facts::MSIX_ASSET_NAME, Some(SHA_A), Some(1))]
        ))
        .is_err(),
        "方言闸必须把 `26.4` 挡在候选外"
    );
}

/// 本家展示层口径(`registered_equals_release`,截两段)与装链口径
/// (`msix::same_package_version`,补零整四段)对**上游真实形制**必须同答;
/// 唯一分叉是"前两段相同、后两段非零"这种包,取严的一边是装链。
#[test]
fn registry_normalization_agrees_with_the_engine_gate() {
    for (reg, tag, want) in [
        ("2026.4.0.0", "2026.4", true),
        ("2026.12.0.0", "2026.12", true),
        ("2025.1.0.0", "2025.1", true),
        ("2026.5.0.0", "2026.4", false),
        ("2026.4.0.0", "2026.5", false),
    ] {
        assert_eq!(
            bg_artifact::msix::same_package_version(reg, tag),
            want,
            "引擎口径:{reg} vs {tag}"
        );
        assert_eq!(
            ttb::registered_equals_release(reg, tag),
            want,
            "方言口径:{reg} vs {tag}"
        );
    }
    // 故意分叉档:后两段非零 —— 引擎判不等(装链取严),方言判等(列表对账截两段)
    assert!(!bg_artifact::msix::same_package_version(
        "2026.4.1.0",
        "2026.4"
    ));
    assert!(ttb::registered_equals_release("2026.4.1.0", "2026.4"));
}

#[test]
fn catalog_entry_is_hanxi_sourced() {
    let entry = bg_modules::Registry::from_inventory()
        .catalog()
        .into_iter()
        .find(|e| e.id == "translucenttb")
        .expect("translucenttb 的 CatalogEntry 应随方言编译投送");
    // description 取 hanxi catalog.go:585 按「：」裁剪口径的首段(registry.rs:31-47 的口径)
    assert_eq!(entry.description, "收纳任务栏透明工具 TranslucentTB");
    for sep in ['：', '。', '；'] {
        assert!(
            !entry.description.contains(sep),
            "裁剪口径:分隔符及其后不进声明面"
        );
    }
    // 分组三证:catalog.go:587 + navigation.ts:214 + module.go:75(GroupDesktop)
    assert_eq!(entry.category, "desktop");
    assert_eq!(entry.kind, bg_modules::KindTag::Hosted);
    assert!(!entry.hidden, "P1 在册模块不该默认隐藏(MODULES.md:54)");
    assert_eq!(entry.name_cn, "TranslucentTB 透明栏");
    assert!(
        entry.aliases.contains(&"translucenttb") && entry.aliases.contains(&"任务栏"),
        "别名要覆盖机主的两种叫法: {:?}",
        entry.aliases
    );
    assert_eq!(entry.wave, 1);
    // 便携档"只登记不实施"的机械证据:登记项住在 facts,Spec 的落位面/进程面整体为空
    let s = ttb::spec();
    assert!(s.layout.anchor.is_empty() && s.layout.tree_prefix.is_empty());
    assert!(s.process.exe.is_empty(), "便携档的 exe 不许渗进本家 Spec");
    assert_eq!(
        facts::SINGLE_INSTANCE_MUTEX,
        "344635E9-9AE4-4E60-B128-D53E25AB70A7"
    );
    assert_eq!(facts::TRAY_WINDOW_CLASS, "TrayWindow");
}

#[test]
fn dialect_stays_under_the_gate_cap() {
    // gate 的 dialect 闸只数 mod.rs ≤300 行;本文件用 include 方式吃同一份源码,
    // 这里再钉一次,免得有人把判据注释删掉凑数
    let lines = include_str!("../src/translucenttb/mod.rs").lines().count();
    assert!(
        lines <= 300,
        "mod.rs 超方言预算({lines} 行):处置顺序是再拆子文件,不是删注释"
    );
}
