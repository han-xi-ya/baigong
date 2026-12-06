//! piclite spec/方言的**离线判据闸** —— 零网络、零下载、零进程、零磁盘(档案 #32)。
//!
//! 资产名 fixture 全部来自 **2026-12-07 的 GitHub API 全量拉取**
//! (`api.github.com/repos/amiaoapp/PicLite/releases?per_page=100` → 83 条即全量、
//! 916 枚资产、逐条 `digest` 字段;按任务书**没有下载任何包文件**),上游一手取证走
//! Contents API(`src-tauri/tauri.conf.json` / `src-tauri/Cargo.toml` / `docs/MCP.md`)。
//! 已收编的实测形制(逐字):
//! - `PicLite_2.2.7_x64_en-US.msi`(托管线,83/83 在场且带 digest)
//! - `PicLite_2.2.7_arm64_en-US.msi` + `.sig`(同 release 的兄弟形制,一律不放行)
//! - `PicLite_2.2.7_x64-setup.exe`(NSIS perMachine,`tauri.conf.json` 的
//!   `bundle.windows.nsis.installMode="perMachine"` 一手实证"需提权",hanxi 双否)
//! - `PicLite-Windows-x64-portable.zip`(便携线 35/83,**恒定名不带版本** ⇒ 引擎选不出)
//! - `latest.json` + 8 枚 `*.sig` + dmg/deb/AppImage/app.tar.gz(非 Windows 载荷或清单)
//!
//! **本文件钉的第一件事不是"能不能装",而是"红线在不在"**:PicLite 是**批处理改文件**的
//! 工具,上游自带一条机器可驱动的批量面(`piclite.exe --mcp`,`docs/MCP.md:7、:16-17`)。
//! 百工侧的裁决是**零个此类动词、零句此类话术、零个这类启动参数**(证据链见
//! `spec.rs` 头注),对应的三条闸是
//! [`no_image_operation_verb_anywhere`]、[`no_image_operation_phrase_in_any_state`]、
//! [`args_stay_empty_so_no_machine_drivable_surface`]。
//!
//! **为什么不依赖注册表**:piclite 的 `pub mod piclite;` 由主会话代加(lib.rs 归他人),
//! 本闸用 `#[path]` 把方言 `mod.rs` 编进测试 crate(`facts.rs`/`spec.rs` 由它自己
//! `pub mod` 带出,单独立 include 会撞 "file is loaded as a module multiple times"),
//! 配 `registry`/`trait_` 别名模块与 `register_module!` 宏替身解 `crate::` 路径。
//! 注册行落地后可以把 include 换成 `use bg_modules::piclite::{facts, spec};`,**判据一字不改**。
#![allow(dead_code)] // facts.rs 里若干常量是给装配根/后续波用的,今天没消费点不等于死码

use bg_artifact::fetch::Asset;
use bg_artifact::spec::{
    ActionScope, ActionSupport, AssetRule, InstallChannel, InstalledProof, Messenger, Msi, MsiFlow,
    ProofClass, Quirks, RadarPolicy, Residue,
};
use serde_json::Value;
use trait_::Module;

mod registry {
    // spec.rs 里的 `crate::registry::{CatalogEntry, KindTag}` 在测试 crate 里落到这里
    pub use bg_modules::registry::{CatalogEntry, KindTag};
}

mod trait_ {
    // mod.rs 里的 `crate::trait_::{Module, ModuleKind}` 同样落到这里:
    // 红线第二、三层(分派面拒语 + 下发全文扫描)靠 rpc 面被咬住,而 rpc 面住在 mod.rs。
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

// **不许**再对 `facts.rs`/`spec.rs` 单独立 `#[path]` 模块:`piclite/mod.rs` 自己
// `pub mod facts; pub mod spec;`,两处同编会撞 rustc 的 "file is loaded as a
// module multiple times"(sysinfo/portkill 同款教训,MODULES.md §6.4 第 1 条)。
#[path = "../src/piclite/mod.rs"]
mod piclite;

use piclite::{facts, spec};

fn s() -> &'static bg_artifact::spec::Spec {
    &spec::SPEC
}

/// 资产行构造器(字段形照 `bg_artifact::fetch::Asset`;digest 传 GitHub API 原样串)。
fn asset(name: &str, digest: Option<&str>) -> Asset {
    Asset {
        name: name.into(),
        url: format!("https://api.github.com/repos/amiaoapp/PicLite/releases/assets/{name}"),
        browser: None,
        size: Some(facts::MEASURED_LATEST_MSI_BYTES),
        digest: digest.map(str::to_string),
    }
}

fn action(id: &str) -> bg_artifact::spec::ToolAction {
    s().actions
        .iter()
        .find(|a| a.id == id)
        .unwrap_or_else(|| panic!("动作表里没有 {id}(hanxi 有这条 RPC ⇒ 声明面不许漏)"))
        .clone()
}

/// 一条动作面向用户的**全部**文本(钮名 + 每一档状态话术)。
fn action_texts(a: &bg_artifact::spec::ToolAction) -> Vec<String> {
    let mut out = vec![a.id.clone(), a.label.clone()];
    out.extend(a.title_for.iter().map(|(_, t)| t.clone()));
    out
}

/// 把 [`facts::MEASURED_ROWS`] 的一行造成 Asset 表,但摘要按实测口径逐枚给
/// (实测 916/916 全带,所以一律 `sha256:`;需要坏摘要的用例自己覆盖)。
fn measured_assets(version: &str) -> Vec<Asset> {
    facts::assets_of(version)
}

// ── ① 资产形制:该放行的只有一枚 ──────────────────────────────────────

/// 三档代表性 release(v0.5.0 无 arm64/无便携线、v1.6.0 便携线首版、v2.2.7 最新 23 枚)
/// 的实测资产表里,引擎选出的必须**恰好**是那条 x64 MSI。
#[test]
fn picks_the_x64_msi_out_of_the_full_real_asset_set() {
    for (tag, names) in facts::MEASURED_ROWS {
        let assets = measured_assets(tag);
        assert_eq!(
            assets.len(),
            names.len(),
            "{tag}:夹具与实测条数不符(实测 {} 枚,夹具 {} 枚)",
            names.len(),
            assets.len()
        );
        let picked = s()
            .asset
            .pick(&assets, tag.trim_start_matches('v'))
            .unwrap_or_else(|| {
                panic!(
                    "{tag}: 实测在场的 x64 MSI 竟然选不出(pattern={:?})",
                    s().asset.pattern()
                )
            });
        let want = format!("PicLite_{}_x64_en-US.msi", tag.trim_start_matches('v'));
        assert_eq!(picked.name, want, "{tag}: 选错了资产就是装错了东西");
        assert!(
            picked.name.to_lowercase().ends_with(".msi"),
            "{tag}: 托管线的容器必须是 MSI(管理提取的入口),得 {want}"
        );
    }
}

/// **不该放行的变体逐条钉死**(表驱动)。每一行都是实测在场或与之同形的形状,
/// 放行任一条都是"装了一份跑不起来/需要提权/根本不是 Windows 载荷的东西"。
#[test]
fn rejects_every_other_asset_shape() {
    let version = "2.2.7";
    let cases: &[(&str, &str)] = &[
        // 同 release 的兄弟形制
        (
            "PicLite_2.2.7_arm64_en-US.msi",
            "arm64 的 MSI:本机是 x64 线,装成 arm64 起不来",
        ),
        (
            "PicLite_2.2.7_x64_en-US.msi.sig",
            "上游更新器的 Ed25519 签名,不是安装包",
        ),
        (
            "PicLite_2.2.7_x64-setup.exe",
            "NSIS perMachine 安装器:需提权+写卸载注册表(hanxi module.go:9 双否)",
        ),
        ("PicLite_2.2.7_x64-setup.exe.sig", "安装器签名"),
        ("PicLite_2.2.7_arm64-setup.exe", "arm64 安装器"),
        (
            "PicLite-Windows-x64-portable.zip",
            "便携线恒定名(见 portable_zip_line 那条闸)",
        ),
        ("PicLite-Windows-arm64-portable.zip", "便携线 arm64"),
        (
            "latest.json",
            "内置更新器的清单,把它当包装上去就是装了一页 JSON",
        ),
        ("PicLite_2.2.7_x64.dmg", "macOS"),
        ("PicLite_2.2.7_aarch64.dmg", "macOS arm64"),
        ("PicLite_2.2.7_amd64.deb", "Linux deb"),
        ("PicLite_2.2.7_amd64.AppImage", "Linux AppImage"),
        (
            "PicLite_2.2.7_x64.app.tar.gz",
            "macOS 更新包(tauri updater 载荷)",
        ),
        // 与托管线只差扩展名的形状:容器冒充 MSI 一律出局
        (
            "PicLite_2.2.7_x64_en-US.zip",
            "假想形制:同名 zip 不是本家声明的容器",
        ),
        ("PicLite_2.2.7_x64_en-US.msi.json", "假想形制:清单冒充包"),
        (
            "Piclite_2.2.7_x64_en-US.MSI",
            "大小写混排的同名包 —— 这条**该**放行(见下)",
        ),
    ];
    for &(name, why) in cases {
        let assets = vec![asset(
            name,
            Some("sha256:0000000000000000000000000000000000000000000000000000000000000000"),
        )];
        let picked = s().asset.pick(&assets, version).map(|a| a.name.clone());
        let expect_hit = name.eq_ignore_ascii_case("Piclite_2.2.7_x64_en-US.MSI");
        if expect_hit {
            assert!(
                picked.is_some(),
                "glob 是大小写不敏感的(引擎 spec.rs:240-242),上游改大小写不该全线拒装"
            );
            continue;
        }
        assert!(
            picked.is_none(),
            "{name} 不该被放行 —— {why};实得 {picked:?}"
        );
    }
}

/// hanxi 的两遍筛(精确全等 → 后缀兜底,`remote.go:122-138`)与引擎的一遍 glob+版本闸
/// 在**全部实测行**上同解。不同解就意味着"百工装的东西与 hanxi 装的东西不是一份"。
#[test]
fn hanxi_two_pass_rule_and_engine_glob_agree_on_measured_rows() {
    for (tag, names) in facts::MEASURED_ROWS {
        let assets = measured_assets(tag);
        let hanxi = facts::hanxi_find_msi(names, tag);
        let engine = s()
            .asset
            .pick(&assets, tag.trim_start_matches('v'))
            .map(|a| a.name.as_str());
        assert_eq!(
            hanxi, engine,
            "{tag}: hanxi 判据 {:?} 与引擎判据 {:?} 分叉",
            hanxi, engine
        );
    }
    // 兜底档今天没有独立命中对象:hanxi 的精确名档在实测 83 条上**全部命中**
    // (原注「资产名恒为 PicLite_<ver>_x64_en-US.msi」当场复验)。
    let mut fallback_only = 0usize;
    for (tag, names) in facts::MEASURED_ROWS {
        let ver = tag.trim_start_matches('v');
        let exact = format!("piclite_{ver}_x64_en-us.msi");
        if names.iter().any(|n| n.to_lowercase() == exact) {
            continue;
        }
        if facts::hanxi_find_msi(names, tag).is_some() {
            fallback_only += 1;
        }
    }
    assert_eq!(
        fallback_only, 0,
        "实测形制应当全是精确名命中(兜底档单独命中数应为 0),否则本家的 glob 对账前提变了"
    );
}

/// **便携线在今天的引擎上选不出来** —— 这条闸钉的是"为什么本家不走 zip",
/// 免得下一个人把"换便携 zip"当成改一行 pattern 的小事。
#[test]
fn portable_zip_line_is_unpickable_by_the_engine_today() {
    let only_zip = vec![asset(
        facts::PORTABLE_ZIP_ASSET,
        Some("sha256:0000000000000000000000000000000000000000000000000000000000000000"),
    )];
    // 声明位照"换 zip"那一版的 pattern,版本串在名里找不到 ⇒ pick 必回 None。
    let zip_rule = AssetRule::PortableZip {
        pattern: "PicLite-Windows-*-portable.zip".into(),
    };
    assert_eq!(
        zip_rule.pick(&only_zip, "2.2.7").map(|a| a.name.clone()),
        None,
        "恒定名不带版本 ⇒ 引擎的版本名闸会全数拒掉(§6.6 给 piik 记过的同一失败形制)"
    );
    // 本家现行 Msi 规则同样不会误收它(尾段 .msi)。
    assert!(
        s().asset.pick(&only_zip, "2.2.7").is_none(),
        "现行 MSI 规则不该把 zip 当包"
    );
    // 实测条数与首现版本一手在册:便携线只覆盖 35/83 条 release。
    assert_eq!(
        facts::MEASURED_PORTABLE_ZIPS,
        35,
        "实测便携线条数变了 ⇒ 选包判据要重新对账"
    );
    assert_eq!(facts::MEASURED_PORTABLE_FIRST_TAG, "v1.6.0");
}

// ── ② 摘要档 ─────────────────────────────────────────────────────────

/// 实测**全部资产带官方 digest**(916/916),hanxi 的"缺摘要即出局"在本家淘汰 0 条;
/// 而百工列表层**没有**这一档(§6.7 待办第 8 条实测:无)⇒ 差异在本家今天无受害者,
/// 但必须留下判据,别让它变成"以为自己有闸"。
#[test]
fn official_digest_covers_every_measured_asset_and_the_engine_gap_is_recorded() {
    assert_eq!(
        facts::MEASURED_ASSETS_WITH_DIGEST,
        facts::MEASURED_ASSETS,
        "实测摘要覆盖率变了(现 {}/{}) ⇒ 本家的列表层缺件要重新评估",
        facts::MEASURED_ASSETS_WITH_DIGEST,
        facts::MEASURED_ASSETS
    );
    // hanxi 的闸:无摘要 → 该 release 不入列表(remote.go:188-195);百工的 pick 不管摘要。
    let no_digest = vec![Asset {
        name: "PicLite_2.2.7_x64_en-US.msi".into(),
        url: "https://x".into(),
        browser: None,
        size: Some(facts::MEASURED_LATEST_MSI_BYTES),
        digest: None,
    }];
    assert!(
        s().asset.pick(&no_digest, "2.2.7").is_some(),
        "引擎 pick 不看摘要(选包与完整性是两件事)——这条断言防的是有人往 pick 里塞摘要闸"
    );
    assert!(
        !facts::hanxi_lists(&no_digest, "v2.2.7", false),
        "hanxi 侧同一行必须出局,否则两家的列表就不是同一份事实"
    );
    // 装配根的摘要核算是"有则必核、无则不核"(bootstrap.rs:2422-2426 的 `if let Some(want)`),
    // 所以"缺摘要即出局"只能落在**列表层**,而那一档百工没有 —— 差异如实钉在这里。
    assert!(
        facts::hanxi_lists(&measured_assets("v2.2.7"), "v2.2.7", false),
        "实测行应当全部通过 hanxi 的列表闸"
    );
    // 另外两道闸的淘汰对象今天也都是 0,但反例要能被抓出来(否则闸是假的):
    assert!(
        !facts::hanxi_lists(&measured_assets("v2.2.7"), "v2.2.7-beta.1", false),
        "非纯语义 tag 必须出局(hanxi remote.go:47 的形状闸)"
    );
    assert!(
        !facts::hanxi_lists(&measured_assets("v2.2.7"), "v2.2.7", true),
        "draft 必须出局(hanxi remote.go:174)"
    );
    let no_msi = vec![asset(
        "PicLite_2.2.7_x64.dmg",
        Some("sha256:0000000000000000000000000000000000000000000000000000000000000000"),
    )];
    assert!(
        !facts::hanxi_lists(&no_msi, "v2.2.7", false),
        "没有 x64 MSI 资产的 release 必须出局(hanxi remote.go:177-180)"
    );
    // 百工侧这三条例外**一条都不挡**(§6.7 待办第 8/9 条的实况),差异登记 ≠ 谎报:
    // 本家实测 83 条全部合规,所以今天在百工的列表里也不会出现脏行。
    assert_eq!(facts::MEASURED_RELEASES, facts::MEASURED_MSI_ASSETS);
}

/// 摘要**形制**反例:hanxi 的判据是「先 ToLower,剥 `sha256:` 前缀,长度必须恰为 64」
/// (`version/remote.go:188-195`:sha 不合即 `continue`,该 release 不入列表)。
/// 这里把六条形状逐个钉住,并对照实测最新版的真值 —— 目的是让"摘要档"这条判据
/// 有可执行的定义,而不是留一句"我们要求摘要"。
#[test]
fn digest_shapes_that_must_not_be_trusted_as_official() {
    let hex64 = "81bf2a3e0c88839e5ec19582181b6cdf0fd5704eb1cf768e13fd055aec2ac4a9";
    // 判据镜像 = hanxi 的原式(`remote.go:190-195`:ToLower → TrimPrefix("sha256:") → len==64),
    // **逐字复现它的宽容处**:前缀不是必须(剥不到就整串量长度),十六进制字符也不校验。
    // 这不是抄错,而是如实登记:列表闸只挡"没有摘要",真正的字节核对在下载链
    // (`artifact.Fetch` 的双核 / 百工侧 `bootstrap.rs:2422-2426` 的 `if let Some(want)` 必核)。
    let cases: Vec<(String, bool, &str)> =
        vec![
        (format!("sha256:{hex64}"), true, "实测真值(API 原样串)"),
        (
            hex64.to_string(),
            true,
            "无前缀的 64 位:hanxi 的 TrimPrefix 剥不到就原样量长度 ⇒ 列表闸放行,字节核对留给下载链",
        ),
        (format!("sha256:{hex64}0"), false, "65 位出局"),
        (hex64[..63].to_string(), false, "63 位出局"),
        ("sha256:".to_string(), false, "有前缀无值出局"),
        (format!("sha512:{hex64}"), false, "错算法:剥不到前缀,整串 71 位出局"),
        (
            format!("sha256:{}", "z".repeat(64)),
            true,
            "非十六进制的 64 位:列表闸同样放行 —— 这是 hanxi 闸的真实边界,不许在判据里偷偷加严",
        ),
    ];
    for (shape, want, why) in &cases {
        assert_eq!(
            facts::hanxi_accepts_digest(shape),
            *want,
            "摘要形制判据分叉:{shape} —— {why}"
        );
        // 引擎 pick 与摘要无关(选包不背书完整性),这一条边界不许被"顺手加固"。
        let assets = vec![asset("PicLite_2.2.7_x64_en-US.msi", Some(shape.as_str()))];
        assert!(
            s().asset.pick(&assets, "2.2.7").is_some(),
            "pick 不该因摘要形状出局:{shape}"
        );
    }
    // 实测最新版的真值必须自证通过(夹具与上游不能两头都错)。
    assert!(
        facts::hanxi_accepts_digest(facts::MEASURED_LATEST_MSI_DIGEST),
        "实测摘要本身不合形制 ⇒ 取证读数有误"
    );
    // hanxi 的**列表闸**在缺摘要时让该 release 整体出局;百工列表层没有这一档
    // (§6.7 待办第 8 条),所以差异必须写在这里,而不是假装 spec 里有 digest_policy。
    assert!(!facts::hanxi_accepts_digest(""), "全空一律出局");
}

// ── ②b 列表层两道闸:默认档的"零差异账"要与 hanxi 漏斗对得上 ─────────────

/// 本家两枚闸字段走**默认档**(与在册 15 家同形,`spec_gates_default::TIGHTENED` 当前为空)。
/// 这条测试钉的不是"闸挡了什么",而是**"不挡也零差异"这件事本身有账**:
/// 引擎判据核(`fetch::list_verdict`)对实测行全放行、对话术噪音行也放行(现状如实),
/// hanxi 镜像对同一批行判"今天全过、将来有噪音行时先红"——两侧同解才许挂默认档。
#[test]
fn list_layer_default_tier_keeps_the_hanxi_funnel_at_zero_diff() {
    use bg_artifact::fetch::{gate_releases, list_verdict, GateVerdict, Release};
    // ① 本家是默认档:两枚位都不填,快路径直通。
    assert!(
        s().tag_glob.is_none(),
        "tag_glob 偏离默认档 ⇒ spec_gates_default 会红,重读裁决"
    );
    assert!(
        !s().require_official_digest,
        "require_official_digest 偏离默认档 ⇒ 同上"
    );
    assert!(!s().has_list_gate(), "默认档 = 无闸(快路径直通)");
    let row = |tag: &str, pre: bool, assets: Vec<Asset>| Release {
        version: tag.trim_start_matches('v').into(),
        tag: tag.into(),
        pre_release: pre,
        published_at: None,
        assets,
        notes: None,
    };
    // ② 实测三行:引擎判入列,hanxi 镜像也判入列 —— 两侧同解。
    for (tag, _) in facts::MEASURED_ROWS {
        let r = row(tag, false, measured_assets(tag));
        assert_eq!(
            list_verdict(s(), &r),
            GateVerdict::Listed,
            "{tag}: 实测合规行被挡 ⇒ 列表会比 hanxi 少版本"
        );
        assert!(
            facts::hanxi_lists(&r.assets, tag, false),
            "{tag}: hanxi 镜像判出局,与引擎不同解(取证读数有误)"
        );
    }
    // ③ 默认档的**如实边界**:hanxi 会剔的噪音行,百工列表层今天照单全收 ——
    //    这不是本家的问题(§6.7 第 8/9 条是引擎待办),但差集必须钉成零:
    //    实测 83 条里 draft=0、非纯语义 tag=0、无摘要=0(`facts::MEASURED_*`),
    //    所以上面 ② 的"同解"在真账本上没有漏网对象。合成反例只证镜像函数有效。
    let mut no_digest = measured_assets("v2.2.7");
    for a in &mut no_digest {
        a.digest = None;
    }
    let r = row("v2.2.7", false, no_digest.clone());
    assert_eq!(
        list_verdict(s(), &r),
        GateVerdict::Listed,
        "默认档不剔无摘要行 —— 这条断言钉的是档位,不是立场(剔它属引擎批)"
    );
    assert!(
        !facts::hanxi_lists(&no_digest, "v2.2.7", false),
        "hanxi 镜像必须剔无摘要行(remote.go:190-195),否则差异算不出来"
    );
    for bad in ["2.2.7", "v2.2", "latest", "PicLite-2.2.7", "v2.2.7-beta.1"] {
        let r = row(bad, false, no_digest.clone());
        assert_eq!(
            list_verdict(s(), &r),
            GateVerdict::Listed,
            "{bad}: 默认档放行异形 tag(现状如实;将来收紧走 TIGHTENED 登记)"
        );
        assert!(
            !facts::plain_semver_tag(bad),
            "方言核若也放行 {bad},两家的漏斗就真的分叉了"
        );
    }
    // ④ 预发布:hanxi 保留 IsPre 入列只作展示(remote.go:199),默认档同样不剔 ⇒ 同解。
    let assets = measured_assets("v2.2.7");
    assert_eq!(
        list_verdict(s(), &row("v2.3.0-beta.1", true, assets.clone())),
        GateVerdict::Listed
    );
    // ⑤ 快路径对照:两枚闸全不填就是"原样直通"(gate_releases 不改列表一字)。
    let junk = vec![
        row("latest", false, assets.clone()),
        row("v0.5.0", false, measured_assets("v0.5.0")),
    ];
    let kept = gate_releases(s(), junk.clone());
    assert_eq!(kept.len(), junk.len(), "默认档 gate_releases 必须原样直通");
}

// ── ③ 红线:批处理 / 覆盖原图 —— 零声明、零话术、零参数 ────────────────

/// **声明面零个图片操作动词**:任何 id 命中禁名单都不行,连 `Unwired` 也不行
/// (标了就是宣称"接上就能代跑",照 quicklook 预览钮的判据)。
#[test]
fn no_image_operation_verb_anywhere() {
    let ids: Vec<&str> = s().actions.iter().map(|a| a.id.as_str()).collect();
    for banned in facts::FORBIDDEN_IMAGE_ACTION_IDS {
        assert!(
            !ids.contains(banned),
            "动作表出现了图片操作动词「{banned}」—— 百工绝不代跑用户的图:{ids:?}"
        );
    }
    // 词表本身要覆盖上游真实存在的机器面(漏一个词,上面的扫描就是假的)。
    for must in [
        "compress",
        "convert",
        "create_cover",
        "monitor_folder",
        "start_mcp",
    ] {
        assert!(
            facts::FORBIDDEN_IMAGE_ACTION_IDS.contains(&must),
            "禁 id 表漏了上游真实工具面「{must}」,扫描会假绿"
        );
    }
    // 动作 id 全部指得到 hanxi 的 RPC 导出方法(`piclite/service.go` 的方法表),一条不多。
    let hanxi_verbs = [
        "list_releases",
        "list_installed",
        "download_version",
        "remove_version",
        "set_active",
        "get_active",
        "import_local",
        "open_dir",
        "open_config_dir",
        "get_status",
        "open_window",
        "quit",
        "shutdown",
        "get_follow_on_exit",
        "set_follow_on_exit",
        "create_shortcut",
        "repository_url",
        "open_repository",
        "open_repo", // 引擎面的动词名(bootstrap.rs:666 的 handler),对应 hanxi 的 OpenRepository
        "terminate_external", // 平台通用位(非 hanxi 动词,但装配根有 handler)
    ];
    for id in &ids {
        assert!(
            hanxi_verbs.contains(id),
            "动作 id「{id}」在 hanxi 的 RPC 面与百工的引擎面里都指不到实现(假入口)"
        );
    }
    // 同一颗钮不许有两份声明。
    let mut seen: Vec<&str> = ids.clone();
    seen.sort_unstable();
    let dup = seen.windows(2).filter(|w| w[0] == w[1]).count();
    assert_eq!(
        dup, 0,
        "动作 id 重复声明 = 同一事实两处表达必然漂移:{ids:?}"
    );
}

/// **每一档状态话术都不许出现图片操作词**,更不许出现"已压缩/覆盖原图"这类冒充句。
/// 覆盖面 = 全动作 × (label + 所有 title_for)。
#[test]
fn no_image_operation_phrase_in_any_state() {
    let mut scanned = 0usize;
    for a in &s().actions {
        for text in action_texts(a) {
            scanned += 1;
            for word in facts::FORBIDDEN_IMAGE_WORDS {
                assert!(
                    !text.contains(word),
                    "{} 档动作文本出现图片操作词「{word}」(动作面零此类宣称):{text}",
                    a.id
                );
            }
            for claim in facts::FORBIDDEN_COMPRESSION_CLAIMS {
                assert!(
                    !text.contains(claim),
                    "{} 档动作文本出现冒充句「{claim}」——百工从不回读用户图片:{text}",
                    a.id
                );
            }
        }
    }
    // 面向用户的两条告示同样在冒充句的覆盖面里(它们是上屏文案)。
    for (where_, text) in [
        ("quit_advisory", s().quit_advisory.as_str()),
        ("uninstall_advisory", s().uninstall_advisory.as_str()),
    ] {
        for claim in facts::FORBIDDEN_COMPRESSION_CLAIMS {
            assert!(
                !text.contains(claim),
                "{where_} 出现冒充句「{claim}」:{text}"
            );
        }
    }
    assert!(
        scanned >= s().actions.len() * 4,
        "话术扫描量异常小({scanned}) —— 动作表或 title_for 读空了,这条闸形同虚设"
    );
    // 词表不许是空的:空表让上面两条一起假绿。
    assert!(
        !facts::FORBIDDEN_IMAGE_WORDS.is_empty() && !facts::FORBIDDEN_COMPRESSION_CLAIMS.is_empty(),
        "禁词表被清空"
    );
    for must in ["已压缩", "覆盖原图", "已上传图床"] {
        assert!(
            facts::FORBIDDEN_COMPRESSION_CLAIMS.contains(&must),
            "冒充词表漏了典型谎报形「{must}」"
        );
    }
}

/// **`process.args` 恒空**:带 `--mcp` 启动 = 百工起的是一个批量改图的服务端,
/// 与"所有图片操作在 PicLite 自有窗口完成"(hanxi `module.go:6-7`)正面冲突。
#[test]
fn args_stay_empty_so_no_machine_drivable_surface() {
    assert!(
        s().process.args.is_empty(),
        "启动参数必须恒空(hanxi service.go:465「PicLite 唯一启动语义即开窗」+ messenger.go:22 无参),实得 {:?}",
        s().process.args
    );
    for arg in &s().process.args {
        assert!(
            !arg.contains("mcp") && !arg.contains('-'),
            "参数里出现了机器可驱动面:{arg}"
        );
    }
    assert!(
        !s().process
            .args
            .iter()
            .any(|a| a == facts::UPSTREAM_MCP_FLAG),
        "严禁注入上游的 MCP 旗"
    );
    assert!(
        s().process.env.is_empty(),
        "env 零注入(hanxi piclite 全包 cmd.Env 零命中;也没有'关自更新'的实证键):{:?}",
        s().process.env
    );
    assert!(
        !s().has_stdout_log,
        "没有 stdout 面可展示:`--mcp` 那条标准流不属于本家的日志面"
    );
    assert_eq!(
        s().process.quit_signal,
        bg_artifact::spec::QuitSignal::Immediate,
        "退出即强杀在册第三家(前两家 quicklook/papertodo,包渠道两家明写不选):见 spec 注"
    );
}

// ── ③b 分派面与下发全文:三层机械钉的第二、三层(照 portkill_spec.rs 的形状)──

/// portkill_spec.rs:217-233 同形:递归收 Object 的**键与值串**(漏键会放过藏在键里的动作名)。
fn walk_strings(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(map) => {
            for (k, val) in map {
                out.push(k.clone());
                walk_strings(val, out);
            }
        }
        Value::Array(arr) => {
            for e in arr {
                walk_strings(e, out);
            }
        }
        Value::String(s) => out.push(s.clone()),
        _ => {}
    }
}

/// 本家方言下发面的**封闭方法表**:这张名单是唯一事实,增删方法必须同时过红线闸。
const DIALECT_METHODS: &[&str] = &[
    "image.scope",
    "delivery.forms",
    "list.gates",
    "install.channel",
    "lifecycle.timings",
    "idle.policy",
    "single_instance.identity",
    "quit.params",
    "runtime.contract",
    "updater.risk",
];

/// **第二层(分派面)**:禁表动词、上游工具名与编造动词一律吃 `unknown ... method` 拒 ——
/// 判据形状照 `portkill_spec.rs::execute_methods_are_refused_mechanically_and_replies_stay_clean`:
/// 拒语由 mod.rs 的 `other =>` 臂机械产生,不靠点名名单;名单内的方法必须**全部服务得到**,
/// 否则"封闭表"这句话就是空的。
#[tokio::test]
async fn dialect_dispatch_refuses_image_verbs_mechanically() {
    let m = piclite::PicLite::default();
    // ① 禁表逐词 + 上游工具全名 + 常见编造形:一律被拒。
    let mut refused = 0usize;
    for banned in facts::FORBIDDEN_IMAGE_ACTION_IDS {
        for name in [
            *banned,
            &format!("piclite_{banned}"),
            &format!("{banned}_images"),
            &format!("piclite_{banned}.exe"),
        ] {
            let err = m.rpc(name, Value::Null).await.unwrap_err().to_string();
            assert!(
                err.contains("unknown piclite dialect method"),
                "「{name}」没被分派面机械拒绝,拒语:{err}"
            );
            refused += 1;
        }
    }
    // ② `--mcp` 的任何拼法都不在名单上(启动面 args 恒空 + 分派面零通道,双保险)。
    for flag_shape in ["--mcp", "mcp", "serve_mcp", "start_mcp"] {
        let err = m
            .rpc(flag_shape, Value::Null)
            .await
            .unwrap_err()
            .to_string();
        assert!(
            err.contains("unknown piclite dialect method"),
            "MCP 形状「{flag_shape}」必须在分派面同样无路可走:{err}"
        );
        refused += 1;
    }
    assert!(
        refused >= facts::FORBIDDEN_IMAGE_ACTION_IDS.len() * 4 + 4,
        "拒语扫描量异常小({refused})——禁表被稀释"
    );
    // ③ 封闭表自证:名单内方法全部有回执,名单外零特权(与 ①② 合起来才叫"表是封闭的")。
    for meth in DIALECT_METHODS {
        assert!(
            m.rpc(meth, Value::Null).await.is_ok(),
            "下发面方法「{meth}」不在分派臂里 ⇒ DIALECT_METHODS 名单与实现分家"
        );
    }
}

/// **第三层(下发全文)**:十份方言 JSON 的每一个字符串(含键名)都不许出现
/// "已完成图片处理"式的冒充句(FORBIDDEN_COMPRESSION_CLAIMS),`image.scope` 还必须
/// 自证百工动作面为空数组 —— 这是"零动词"的对账,不是表演。
#[tokio::test]
async fn every_dialect_reply_sweeps_clean_of_compression_claims() {
    let m = piclite::PicLite::default();
    let mut scanned = 0usize;
    for meth in DIALECT_METHODS {
        let v = m.rpc(meth, Value::Null).await.expect("{meth} 必须有回执");
        let mut strings = Vec::new();
        walk_strings(&v, &mut strings);
        // 例外:image.scope 回显的三枚**词表本身**是扫描器的数据源,不是百工话术;
        // 空/在场由下面的专项断言管,全文扫描只跳过"逐字等于某表成员"的串。
        strings.retain(|s| {
            !facts::FORBIDDEN_IMAGE_ACTION_IDS.contains(&s.as_str())
                && !facts::FORBIDDEN_IMAGE_WORDS.contains(&s.as_str())
                && !facts::FORBIDDEN_COMPRESSION_CLAIMS.contains(&s.as_str())
        });
        scanned += strings.len();
        for text in &strings {
            for claim in facts::FORBIDDEN_COMPRESSION_CLAIMS {
                assert!(
                    !text.contains(claim),
                    "{meth} 的下发全文出现冒充句「{claim}」:{text}"
                );
            }
        }
    }
    assert!(
        scanned >= 60,
        "全文扫描量异常小({scanned})——下发面读空了,这条闸形同虚设"
    );
    // image.scope 的自证字段:百工动作面必须是空数组,词表三枚必须在场且非空。
    let scope = m.rpc("image.scope", Value::Null).await.unwrap();
    assert_eq!(
        scope["baigong_actions"].as_array().map(Vec::len),
        Some(0),
        "image.scope 宣称百工侧有动作面:{}",
        scope["baigong_actions"]
    );
    for key in ["forbidden_ids", "forbidden_words", "forbidden_claims"] {
        assert!(
            scope[key]
                .as_array()
                .map(|a| !a.is_empty())
                .unwrap_or(false),
            "image.scope 的 {key} 缺失或为空,下发面与词表分家"
        );
    }
    // 上游批量面的一句话事实与词表在 mod.rs/spec.rs 之外**只此一份**(单源在 facts):
    assert_eq!(
        scope["upstream_machine_surface"].as_str(),
        Some(facts::UPSTREAM_MCP_FLAG),
        "下发面抄了第二份 MCP 旗字面量"
    );
}

// ── ④ 落位/命名定形 ──────────────────────────────────────────────────

/// **anchor 与 process.exe 必须是同一枚与版本无关的定名**:引擎三条通路都只认这一份
/// (`tree::has_anchor` 判已装、`meta.json` 记 exe、`Tree::current_exe()` 拼启动路径)。
/// 本家不是裸 EXE 通路(容器是 MSI),所以钉的是"提取产物定名"这一关系。
#[test]
fn anchor_and_process_exe_are_the_same_stable_name() {
    assert!(
        !s().layout.anchor.trim().is_empty() && !s().process.exe.trim().is_empty(),
        "锚点与 exe 任意为空,落位后「已装真相/账本/启动路径」三处会分家"
    );
    assert_eq!(
        s().layout.anchor,
        s().process.exe,
        "layout.anchor 与 process.exe 必须同名(引擎定名落位规则,MODULES.md §6.1 第 1 条)"
    );
    assert_eq!(
        s().layout.anchor,
        facts::EXE_NAME,
        "定名取上游 Cargo 包名小写形(一手实证 src-tauri/Cargo.toml:2 且无 [[bin]] 段)"
    );
    // 扩展名同族:锚点是 exe,而**交付容器**是 MSI —— 两件事分属两条通路,不许混。
    assert!(
        s().asset.pattern().to_lowercase().ends_with(".msi"),
        "选包档必须是 MSI 容器"
    );
    assert!(
        matches!(s().install_channel, InstallChannel::Msi(_)),
        "只有 MSI 通道才允许'容器名与锚点扩展名不同'(裸 EXE 通路的同族闸会当场拒装)"
    );
    // 假想反证:若把本家改成裸 EXE 通道,`.msi` 交付件与 `.exe` 定名不同族 ⇒ 会被拒。
    // 那条闸在 `bootstrap.rs:2694-2716`(裸 EXE 定名同族),本家不落在它管辖内。
    let bare = InstallChannel::InstallerLaunch(bg_artifact::spec::InstallerLaunch {
        proof: InstalledProof::DirAnchor,
        hosts_process: false,
        requires_elevation: false,
        residue: Residue::DirOnly,
        launch_args: String::new(),
        require_pe_magic: true,
    });
    assert_ne!(
        std::mem::discriminant(&bare),
        std::mem::discriminant(&s().install_channel),
        "本家的通道判别式应当是 Msi,不是裸 EXE 交付"
    );
}

/// 版本目录名与 hanxi 布局逐字同形,并且**导入兜底令牌档**在同一份 tree_prefix 下也成立
/// (`imported-<sha256 前 12 hex>`,hanxi `manager.go:47` 现行形制 = 百工
/// `tree::is_imported_token` 认的那一档,实现侧 `importctl.rs:531`)。
#[test]
fn tree_prefix_matches_hanxi_layout_and_does_not_gate_the_msi_path() {
    assert_eq!(
        bg_artifact::tree::installed_dir_name(s(), "2.2.7"),
        "piclite_2.2.7",
        "目录名必须与 hanxi 的历史布局一致(manager.go:28-30 原注 piclite_1.4.1)"
    );
    assert_eq!(
        bg_artifact::tree::installed_dir_name(s(), "imported-ba7816bf8f01"),
        "piclite_imported-ba7816bf8f01",
        "导入兜底档同样要与 hanxi 的 piclite_imported-<兜底 tag> 同形"
    );
    // MSI 链的锚点定位发生在平铺之后(bootstrap.rs:2523-2526),包装层过滤不参与:
    // 所以本家的 tree_prefix 带下划线是安全的(与 termora 那条"不许带下划线"正相反,
    // 差异理由见 facts::TREE_PREFIX 注)。
    assert!(s().layout.tree_prefix.ends_with('_'));
    assert!(
        s().layout.anchor_at_root,
        "平铺之后根上就有 exe,允许剥壳等于开第二扇门"
    );
    assert!(s().layout.fallback.is_none(), "无第二档锚名");
    assert_eq!(
        s().layout.required,
        vec![facts::EXE_NAME.to_string()],
        "必含件只钉已实证的那枚 exe(上游 main 的 tauri.conf.json 无 externalBin/resources 节点)"
    );
}

// ── ⑤ 提权轴与装配根现状 ─────────────────────────────────────────────

/// **两条轴分开钉**:安装期 `requires_elevation`(装配根 true 即整条拒装,
/// bootstrap.rs:2428-2436「百工不代跑提权安装」)与运行期 `Quirks::ELEVATE`。
/// 本家两轴都是 false,而**不依赖提权的动作不许被这条误伤**。
#[test]
fn elevation_axes_stay_separate_and_nothing_promises_privilege() {
    assert!(
        !s().install_channel.requires_elevation(),
        "msiexec /a 管理提取免管理员(hanxi module.go:9),填 true 会让装配根在落盘前整条拒装"
    );
    assert!(
        !s().quirks.contains(Quirks::ELEVATE),
        "运行期无提权实证(hanxi piclite 全包 elevate/管理员/runas/740 只命中否决 perMachine 那一处)"
    );
    // 通道档必须是免提权那一支:SilentInstall 是本仓**没接线**的档(要提权+ProductCode+/x 卸载面)。
    match &s().install_channel {
        InstallChannel::Msi(ch) => {
            assert_eq!(
                ch.flow,
                MsiFlow::AdminExtract,
                "本家是管理提取,不是系统静默安装"
            );
            assert_eq!(
                ch.proof,
                InstalledProof::DirAnchor,
                "已装真相=目录锚点(装配根复核后拒装不符的声明)"
            );
            assert!(
                ch.hosts_process,
                "提取产物由 JobObject 托管(module.go:1 包注)"
            );
            assert_eq!(ch.residue, Residue::DirOnly, "删目录即净:从不写卸载注册表");
            assert!(
                ch.product_code.is_none(),
                "ProductCode 烧在 MSI 内、逐版可变,宁缺不编"
            );
        }
        other => panic!("本家的落位通道应当是 Msi,实得 {other:?}"),
    }
    // 与提权无关的动作不许被误伤:唯一 Unwired 的那颗是因为**信使没有消费点**,
    // 不是因为提权(判据见 capability_bits_match_the_assembly_root_today)。
    let unwired: Vec<&str> = s()
        .actions
        .iter()
        .filter(|a| a.served != ActionSupport::Wired)
        .map(|a| a.id.as_str())
        .collect();
    assert_eq!(
        unwired,
        ["open_window"],
        "非唤窗的动作没有一条该被挂成未接线:{unwired:?}"
    );
    // 在册各家的现状对照(不写死家数,按注册表派生;加一家就跟着扫)。
    let registry = bg_modules::Registry::from_inventory();
    let mut swept = 0usize;
    for entry in registry.catalog() {
        if let Some(sp) = registry.get(entry.id).and_then(|m| m.spec()) {
            swept += 1;
            assert!(
                !sp.install_channel.requires_elevation(),
                "在册模块 {} 的安装期提权位翻成了 true:装配根会整条拒装,本闸要重读",
                sp.id
            );
        }
    }
    assert!(swept >= 15, "注册表只扫到 {swept} 份 spec,这条对照形同虚设");
}

// ── ⑥ 能力位与装配根现状 ─────────────────────────────────────────────

/// 每一条动作的 `served`/`scope`/`proof_class` 都要对上**装配根今天的实况**。
#[test]
fn capability_bits_match_the_assembly_root_today() {
    // 唤窗:SecondInstance 在装配根/引擎零消费点(2026-12-07 实测 grep 只命中
    // bg-win32/src/pipes.rs:12 的一句注释)⇒ Unwired;§6.7 待办第 3 条。
    let open = action("open_window");
    assert_eq!(
        open.served,
        ActionSupport::Unwired,
        "接上就是必败的假钮(档案 #32)"
    );
    assert_eq!(
        open.proof_class,
        ProofClass::WindowAppears,
        "hanxi 冷启动等就绪才回执"
    );
    // 导入:引擎件 bg_app::importctl 已落地并有 handler ⇒ Wired + Module。
    let imp = action("import_local");
    assert_eq!(imp.served, ActionSupport::Wired);
    assert_eq!(imp.scope, ActionScope::Module, "版本是导入的产出不是宾语");
    assert_eq!(
        imp.proof_class,
        ProofClass::SyncReceipt,
        "复制+落账可回读,不写'无法确认'"
    );
    // 强杀:引擎面完整 ⇒ Wired + Module + SyncReceipt。
    let term = action("terminate_external");
    assert_eq!(term.served, ActionSupport::Wired);
    assert_eq!(term.scope, ActionScope::Module);
    assert_eq!(term.proof_class, ProofClass::SyncReceipt);
    // 揭示目录/打开仓库:拉起外部程序不回话 ⇒ Unprovable,且装配根有 handler。
    for id in ["open_dir", "open_config_dir", "open_repo"] {
        let a = action(id);
        assert_eq!(
            a.proof_class,
            ProofClass::Unprovable,
            "{id} 没有可回读的外部事实"
        );
        assert_eq!(
            a.served,
            ActionSupport::Wired,
            "{id} 在 bootstrap::hosted_action 有 handler"
        );
    }
    // 快捷方式:百工自己写盘 ⇒ SyncReceipt(必须已在 MUTATING_ACTIONS 里登记,
    // 名单由 bg-app 侧 storage_backend 的闸扫全模块钉住)。
    let sc = action("create_shortcut");
    assert_eq!(sc.proof_class, ProofClass::SyncReceipt);
    assert_eq!(sc.served, ActionSupport::Wired);
    // config_dir 用的记号装配根展得开(`expand_config_dir` 认 %APPDATA%)⇒ 不谎报也不半截拼。
    assert!(
        s().config_dir.starts_with("%APPDATA%\\") && s().config_dir.ends_with(facts::DATA_DIR_NAME),
        "数据目录记号异常:{}",
        s().config_dir
    );
    assert!(
        s().data_dir_shared_with_upstream,
        "配置恒在 %APPDATA%\\com.piclite.desktop(跨版本共享),谎报 false = 隐瞒连带效果"
    );
    // 托管三件套不在能力开关层闸下(D57a 口径):本家既不是自建,也不占能力键。
    assert_eq!(
        registry::KindTag::Hosted,
        spec::ENTRY.kind,
        "托管形态:不进自建执行面的键表"
    );
    assert!(
        bg_kernel::capswitch::Capability::from_key(spec::ENTRY.id).is_none(),
        "piclite 是托管模块,不该出现能力开关键(只管自建模块的出网/杀伤/改机器)"
    );
}

/// **terminate 话术要同时过两份词表闸**:`bg-modules/tests/terminate_action.rs`(松)
/// 与 `bg-app/tests/ui_navigation.rs`(严,含八条披露 + 逐档禁诺 + 有窗/无窗两面)。
/// 这里把两表的必含件一次钉齐 —— 今晚 termora 就是只过了前者被打回的。
#[test]
fn terminate_wording_satisfies_both_platform_gates() {
    let term = action("terminate_external");
    let ext = term.phrase_for("external");
    for must in [
        "本次只结束你选中的那一个",
        "同名实例不止一个时确认框会列出其余 pid",
        "子孙只报告、不结束",
        "永久拒杀名单",
        "不给强行继续",
        "先弹确认框",
        "完整路径",
        "以回执为准",
        // 有窗模块的"先礼后兵"顺序(ui_navigation.rs ⑥)
        "默认先请它自行退出",
        "宽限耗尽才强杀",
    ] {
        assert!(
            ext.contains(must),
            "terminate 的 external 档缺披露「{must}」:{ext}"
        );
    }
    for forbidden in ["没有窗口可投", "当场强杀", "已杀掉", "成功"] {
        assert!(
            !ext.contains(forbidden),
            "terminate 的 external 档出现谎报形「{forbidden}」:{ext}"
        );
    }
    // 非在场档不许许诺只有在场才成立的确认流程,且必须指向刷新(`ui_navigation.rs` ⑤)。
    for state in [
        "running",
        "starting",
        "quitting",
        "stopped",
        "absent",
        "unconfirmed",
        "failed",
    ] {
        let t = term.phrase_for(state);
        assert_ne!(
            t, ext,
            "缺「{state}」档时会回落到 external 话术,那是不实承诺"
        );
        assert!(
            !t.contains("先弹确认框"),
            "{state} 档许诺了只有在场才成立的确认流程:{t}"
        );
        assert!(
            ["这颗钮只针对", "按「刷新」", "没有可结束的目标"]
                .iter()
                .any(|m| t.contains(m)),
            "{state} 档既没说清宾语也没指向刷新:{t}"
        );
    }
    // 资格判据双向一致(terminate_action.rs:98-103 的同一条):quirks ∧ exe ⇒ 必须有这颗钮。
    assert!(
        s().quirks.contains(Quirks::EXTERNAL_INSTANCES) && !s().process.exe.trim().is_empty(),
        "本家该有这颗钮的判据成立"
    );
}

// ── ⑦ 生命周期判据(纯函数对账)─────────────────────────────────────

/// 空闲退出四因子表(hanxi `service.go:164-176` `shouldIdleQuit` + `:146-153` 豁免注)。
#[test]
fn idle_quit_rule_matches_hanxi_shouldidlequit() {
    let t = facts::IDLE_QUIT_AFTER_SECS;
    let table: &[(&str, bool, bool, u64, bool, &str)] = &[
        ("running", false, false, t, true, "唯一退出的组合"),
        (
            "running",
            false,
            true,
            t,
            false,
            "有可见窗 = 用户可能正在用(service.go:169-171)",
        ),
        (
            "running",
            true,
            false,
            t,
            false,
            "外部实例不是我们托管的,绝不代退",
        ),
        ("running", false, false, t - 1, false, "没到阈值不退"),
        ("starting", false, false, t + 60, false, "启动中不退"),
        ("external", false, false, t + 60, false, "external 态不退"),
        ("stopped", false, false, t + 60, false, "本就没在跑"),
        ("failed", false, false, t + 60, false, "失败态不巡检退出"),
    ];
    for (state, external, window, idle, want, why) in table {
        assert_eq!(
            facts::should_idle_quit(state, *external, *window, *idle),
            *want,
            "空闲判据分叉({state}, external={external}, window={window}, idle={idle}):{why}"
        );
    }
    // spec 侧的声明必须与纯函数同源:阈值档 + 窗口豁免。
    assert_eq!(
        s().idle_policy,
        bg_artifact::spec::IdlePolicy::After(facts::IDLE_QUIT_AFTER_SECS),
        "阈值档与 hanxi idleQuitAfter 同值(service.go:33)"
    );
    assert!(
        s().idle_requires_window_closed,
        "填 false 等于写进声明面'人正在用也照退'"
    );
}

/// 雷达的稳定档取头(hanxi `check_update.go:23-24、:34`)—— 实测本家 prerelease=0,
/// 所以这一位表达的是上游契约而不是今天的噪音。
#[test]
fn stable_only_radar_rule_is_recorded() {
    let rows = [("v2.2.7", false), ("v2.2.6", false)];
    assert_eq!(facts::stable_head(&rows), Some("v2.2.7"));
    let with_pre = [("v2.3.0-beta.1", true), ("v2.2.7", false)];
    assert_eq!(
        facts::stable_head(&with_pre),
        Some("v2.2.7"),
        "预发布不参与更新判定(hanxi check_update.go:23-24、:34)"
    );
    assert_eq!(s().update.radar, RadarPolicy::StableOnly);
    assert!(
        !s().radar_opt_out,
        "hanxi 实现了 extapi.UpdateChecker(module.go:100-104)"
    );
    // 实测 83 条里 draft/prerelease/异形 tag 全零 ⇒ 列表层缺件今天无受害者(如实记账)。
    assert_eq!(facts::MEASURED_DRAFTS, 0);
    assert_eq!(facts::MEASURED_PRERELEASES, 0);
    assert_eq!(facts::MEASURED_NON_SEMVER_TAGS, 0);
    assert!(s().min_version.is_none(), "三条实测理由都成立,不许自创下限");
}

/// 进程面形状对账:互斥体型就绪、无窗投递目标、无 stdin 面、信使是第二实例。
#[test]
fn process_shape_matches_hanxi_and_the_engine_rules() {
    assert_eq!(
        s().process.mutex.as_deref(),
        Some(facts::SINGLE_INSTANCE_MUTEX),
        "就绪与 external 的唯一权威信号(probe_windows.go:20、:44-51)"
    );
    assert!(
        !facts::SINGLE_INSTANCE_MUTEX.starts_with("Global\\"),
        "互斥体是会话内裸名(插件 format!(\"{{id}}-sim\"))⇒ SINGLE_INSTANCE_GLOBAL 不许置位"
    );
    assert!(
        !s().quirks.contains(Quirks::SINGLE_INSTANCE_GLOBAL),
        "置位就是把'跨会话可见'这条没有依据的判据写进声明面"
    );
    assert!(
        s().process.window_class.is_none(),
        "消息窗是单实例协议的载体,投 WM_CLOSE 是净损害(instance.go:42-45)"
    );
    assert!(
        s().process.window_title_like.is_none(),
        "标题可被 document.title 联动改动,上游实证不是稳定契约(probe_windows.go:83-84)"
    );
    assert!(
        s().process.ready_probe.is_none(),
        "互斥体单因子装不进 ReadyProbe ⇒ 由 process.mutex 推导(与 ccswitch/openidea 同档)"
    );
    assert!(
        matches!(s().process.messenger, Some(Messenger::SecondInstance)),
        "唤窗协议是无参二次拉起,不是伪造 WM_COPYDATA 帧:{:?}",
        s().process.messenger
    );
    assert!(
        s().process.grace_ms.is_none(),
        "Immediate 档不投不等,宽限位没有消费者"
    );
    assert!(s().process.settle_timeout_ms.is_none(), "无终态回写协程");
    assert!(
        s().process.data_relocate.is_none(),
        "配置恒在 %APPDATA%,不改道"
    );
    assert_eq!(s().quirks, Quirks::EXTERNAL_INSTANCES, "本家只该置这一位");
    // 通道四档语义已在 elevation 闸里逐条钉过,这里补一条"默认值没被抄错"的对照:
    // Msi 结构体**刻意不实现 Default**,所以每一项都是手填的。
    let filled = InstallChannel::Msi(Msi {
        flow: MsiFlow::AdminExtract,
        product_code: None,
        proof: InstalledProof::DirAnchor,
        requires_elevation: false,
        hosts_process: true,
        residue: Residue::DirOnly,
    });
    assert_eq!(filled, s().install_channel, "通道声明与本闸的对照不一致");
}

/// 目录身份三条(名称、分组、说明裁剪)对 hanxi 一手账。
#[test]
fn catalog_entry_matches_hanxi_identity_and_group() {
    let e = &spec::ENTRY;
    assert_eq!(e.id, "piclite");
    assert_eq!(
        e.name_cn, "PicLite 图轻",
        "上游产品名对儿(catalog.go:369 与仓库描述同文)"
    );
    assert_eq!(
        e.category, "media",
        "三证:catalog.go:370 + navigation.ts:229 + module.go:60 GroupMedia"
    );
    assert_eq!(e.description, "本地优先图片/GIF 压缩工具 PicLite 图轻");
    // registry.rs:26-49 的裁剪口径:取 catalog 长句首个「：」之前的部分。
    let hanxi_full =
        "本地优先图片/GIF 压缩工具 PicLite 图轻：MSI 托管安装、JobObject 启停与窗口唤起";
    let cut = hanxi_full
        .split(['：', '。', '；'])
        .next()
        .unwrap_or(hanxi_full);
    assert_eq!(
        e.description, cut,
        "description 必须是原句首段逐字,不许自造"
    );
    assert_ne!(e.description, e.name_cn, "说明不许复读名称");
    assert!(
        e.description.split_whitespace().count() > 1,
        "形态闸:说明必须含空格(拿名称冒充说明挡不住)"
    );
    assert_eq!(e.aliases[0], e.id, "别名首词恒为 id");
    assert!(
        !e.hidden,
        "catalog 在册且 navigation.ts:288 有入口,默认可见"
    );
    // 本家是百工 media 组的首家(此前空组)—— 这条是给主会话改 host_view 断言的提醒锚。
    assert_eq!(bg_modules::registry::group_key(e.category), "media");
}

/// 交付形制的三条一手实证:上游未归档、许可不触发再分发、运行前置是 WebView2 而不是脚本运行时。
#[test]
fn delivery_form_and_runtime_facts_are_pinned() {
    assert!(
        matches!(s().asset, AssetRule::Msi { .. }),
        "本家的取包档是 MSI"
    );
    assert_eq!(facts::UPSTREAM_LICENSE, "GPL-3.0", "实测 repo license");
    // 托管口径:现拉现装,发布物里没有上游任何字节 ⇒ 不触发 GPL 再分发义务。
    assert!(
        s().repo_url == facts::REPO_URL,
        "仓库地址单源在 facts,spec 不许抄第二份字面量"
    );
    // 上游一手:现行 main 的 tauri.conf.json 无 externalBin/resources 节点 ⇒ MSI 载荷除主程序外无第二件必含物。
    // (`Layout` 无 PartialEq,逐字段对照,不自造"整表相等"的假象)
    assert_eq!(s().layout.tree_prefix, facts::TREE_PREFIX);
    assert_eq!(s().layout.anchor, facts::EXE_NAME);
    assert!(s().layout.fallback.is_none());
    assert_eq!(
        s().layout.required,
        vec![facts::EXE_NAME.to_string()],
        "必含件清单只钉已实证的那一枚 exe(事故 #146 的纪律:每一项都要有上游真实包实证)"
    );
    assert!(s().layout.anchor_at_root);
    // 运行前置是 WebView2(hanxi service.go:511 的超时话术点名),不是 node/npm。
    // 百工侧今天没有"运行前置探测"位 ⇒ 只在 stopped 档话术里指对方向,不硬凑通道。
    assert!(
        action("open_window")
            .phrase_for("stopped")
            .contains("WebView2"),
        "冷启动话术必须指向真前置(WebView2),不许甩锅成下载失败"
    );
}

/// 上游批量面的事实本身也要钉住(它不是百工的能力,但它是本家红线的**理由**;
/// 漏了这条,后人会把"零动词"当成 hanxi 没做出来而不是裁决)。
#[test]
fn upstream_batch_surface_is_recorded_as_a_reason_not_a_capability() {
    let note = facts::UPSTREAM_BATCH_SURFACE;
    for must in ["批量入口", "默认另存不覆盖源图", "零动词"] {
        assert!(
            note.contains(must),
            "上游批量面的一句话事实缺关键项「{must}」:{note}"
        );
    }
    assert_eq!(
        facts::UPSTREAM_MCP_FLAG,
        "--mcp",
        "上游 MCP 旗实测值变了 ⇒ 重读 docs/MCP.md 并复核 args 闸"
    );
    // 内置更新器这条也在册:它决定"托管副本可能被自更新改写"的风险登记,
    // 而本家**没有**任何声明位去处理它(没有 ccswitch 那种 portable.ini 标记)。
    assert!(
        facts::UPSTREAM_BUILT_IN_UPDATER.contains("updater"),
        "上游自更新通道的事实必须留在账上"
    );
    assert!(
        s().actions
            .iter()
            .all(|a| !a.id.contains("update") && !a.id.contains("updater")),
        "百工不声明'替用户关自更新'的动词(没有实证入口),这条只许记账不许接线"
    );
}
