//! windterm spec/方言的**离线判据闸** —— 零网络、零下载、零进程、零磁盘(档案 #32)。
//!
//! 上游 fixture 全部来自 **2026-12-06 的 GitHub API 全量拉取**(按任务书**没有下载任何包文件**):
//! `api.github.com/repos/kingToolbox/WindTerm/releases?per_page=100` → HTTP 200、
//! **32 条 release**(draft 0、prerelease 9)、`[.[]|.assets[]|select(.digest!=null)]|length` → **0**;
//! `contents/` 根 = README.md/benchmark/images/src(**无 LICENSE 文件**);
//! 官方 release notes 与 README 提供数据目录/凭据面的一手措辞(见 `spec.rs` 头注)。
//! 冻结的实测形制:
//! - `WindTerm_<ver>_Windows_Portable_x86_64.zip`(唯一纳管形态,2.3.0 起才有)
//! - `WindTerm_<ver>_Windows_Portable_x86_32.zip`、`..._Mac_Portable_x86_64.dmg`、
//!   `..._Linux_Portable_x86_64.tar.gz`(同 release 在场,一律不放行)
//! - `WindTerm_2.7.0_Prerelease_3_Windows_Portable_x86_64.zip`(预发布资产名,glob 会吞)
//! - `WindTerm_2.2.2_Windows_Portable.zip`(2.2 止的无架构段旧形)、`WindTerm.1.8.zip`、
//!   `WindTerm.1.1.7z`、`WindTerm.0.8.zip`(点分旧形与 7z,天然不中)
//! - tag↔资产版本错位:**5 条稳定三段 tag 里 3 条错位**(2.3.0→2.3.1、2.4.0→2.4.1、2.6.0→2.6.1)
//!
//! **为什么不依赖注册**:`pub mod windterm;` 由主会话代加(lib.rs 归他人),本闸用
//! `#[path]` 把 `spec.rs`/`facts.rs` 直接编进测试 crate,并配一个 `registry` 别名模块解
//! `crate::registry::CatalogEntry`。注册落地后可把这两行换成
//! `use bg_modules::windterm::{facts, spec};`,**判据一字不改**。
#![allow(dead_code)] // facts.rs 里若干常量是给方言 RPC/后续波用的,今天没消费点不等于死码

use bg_artifact::fetch::Asset;
use bg_artifact::releaseinfo::{digest_grade, release_digest_grade, DigestGrade};
use bg_artifact::spec::{
    ActionScope, ActionSupport, AssetRule, IdlePolicy, InstallChannel, InstalledProof, ProofClass,
    Quirks, QuitSignal, RadarPolicy, Residue, Source, SpawnFlags, ToolAction,
};
use bg_artifact::tree::Meta;
use registry::{CatalogEntry, KindTag};
use serde_json::{json, Value};

mod registry {
    // spec.rs 里的 `crate::registry::CatalogEntry` 在测试 crate 里落到这里
    pub use bg_modules::registry::{CatalogEntry, KindTag};
}

mod trait_ {
    // mod.rs 里的 `crate::trait_::{Module, ModuleKind}` 同样落到这里(注册行归主会话,
    // 但方言的 rpc 面必须在**本波**就被判据咬住,不能等注册后再看)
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

// 只编 `mod.rs` 一份:facts.rs/spec.rs 由它自己 `pub mod` 带进来,同一份声明不编两遍
// (bcu/ccswitch 的两行 `#[path]` 式在没有方言可测时才够用,本家有 rpc 面要咬)。
#[path = "../src/windterm/mod.rs"]
mod windterm;

use bg_modules::trait_::Module;
use windterm::facts;

fn spec() -> &'static bg_artifact::spec::Spec {
    &windterm::spec::SPEC
}

/// 方言 rpc 调用器(零 IO:每个方法只投影判据字面量,不碰进程/磁盘/网络)。
async fn dialect(method: &str) -> Value {
    windterm::WindTerm
        .rpc(method, json!({}))
        .await
        .unwrap_or_else(|e| panic!("方言方法 {method:?} 不该报错: {e}"))
}

/// 资产行构造器(字段形照 `bg_artifact::fetch::Asset`;digest 传 GitHub API 原样串)。
fn asset(name: &str, digest: Option<&str>) -> Asset {
    Asset {
        name: name.into(),
        url: format!("https://api.github.com/repos/kingToolbox/WindTerm/releases/assets/{name}"),
        browser: Some(format!(
            "https://github.com/kingToolbox/WindTerm/releases/download/x/{name}"
        )),
        size: Some(34_875_133),
        digest: digest.map(str::to_string),
    }
}

fn action(id: &str) -> ToolAction {
    spec()
        .actions
        .iter()
        .find(|a| a.id == id)
        .unwrap_or_else(|| panic!("spec 动作表里应有 {id}"))
        .clone()
}

// ─────────────────────────────────────────────────────────────────────────
// 1. 资产形制(表驱动:实测名谱,该放行的只有一条)
// ─────────────────────────────────────────────────────────────────────────

/// 2026-12-06 API 冻结:tag 2.7.0 一行的全量资产集(四条,逐字抄自 API)。
fn v270_assets() -> Vec<Asset> {
    vec![
        asset("WindTerm_2.7.0_Linux_Portable_x86_64.zip", None),
        asset("WindTerm_2.7.0_Mac_Portable_x86_64.dmg", None),
        asset("WindTerm_2.7.0_Windows_Portable_x86_32.zip", None),
        asset("WindTerm_2.7.0_Windows_Portable_x86_64.zip", None),
    ]
}

#[test]
fn pick_admits_only_the_windows_x64_portable_zip() {
    // 唯一纳管形态(hanxi `version/remote.go:128-129` 的锚定 regex +
    // `version/models.go:17-20` 的 FormPortable 裁决)。
    let assets = v270_assets();
    let a = spec()
        .asset
        .pick(&assets, "2.7.0")
        .expect("实测主资产必须可选中");
    assert_eq!(a.name, "WindTerm_2.7.0_Windows_Portable_x86_64.zip");
    // 声明面与方言常量同一枚 pattern(两处字面量分叉 = 档案 #2)
    assert_eq!(spec().asset.pattern(), facts::PORTABLE_PATTERN);
}

#[test]
fn every_other_measured_shape_is_refused() {
    // 表驱动:同 release 的其它平台/架构 + 历史形制,即便版本串对得上也不许选中。
    for bad in [
        "WindTerm_2.7.0_Windows_Portable_x86_32.zip",
        "WindTerm_2.7.0_Linux_Portable_x86_64.zip",
        "WindTerm_2.7.0_Mac_Portable_x86_64.dmg",
        "WindTerm_2.6.1_Linux_Portable_x86_64.tar.gz",
        "WindTerm_2.5.0_Linux_Portable_x86_64.tar.gz",
        "WindTerm_2.2.2_Windows_Portable.zip", // 2.2 止的无架构段旧形(hanxi regex 不中)
        "WindTerm_1.9_Windows_Portable.zip",
        "WindTerm.1.8.zip", // 点分旧形(1.x 时代)
        "WindTerm.1.1.7z",
        "WindTerm.0.8.zip",
        "WindTerm_2.7.0_Windows_Portable_x86_64.7z", // 假想换容器(实测全平台皆 zip/dmg/tar.gz)
        "latest.json",
    ] {
        let one = vec![asset(bad, None)];
        let version = if bad.contains("1.8") {
            "1.8"
        } else if bad.contains("1.1") {
            "1.1"
        } else if bad.contains("0.8") {
            "0.8"
        } else if bad.contains("1.9") {
            "1.9"
        } else if bad.contains("2.2.2") {
            "2.2.2"
        } else {
            "2.7.0"
        };
        assert!(
            spec().asset.pick(&one, version).is_none(),
            "不该放行的实测/历史形制被选中: {bad}"
        );
    }
}

#[test]
fn dialect_regex_gate_is_tighter_than_the_engine_glob() {
    // 引擎只有 glob(`bg-artifact/src/spec.rs::AssetRule::pick` + `glob_match`),
    // `*` 会吞掉 `_Prerelease_3` 这类中段;hanxi 那条 regex 不吃(`remote.go:128-129`)。
    let pre = "WindTerm_2.7.0_Prerelease_3_Windows_Portable_x86_64.zip";
    let one = vec![asset(pre, None)];
    assert!(
        matches!(spec().asset, AssetRule::PortableZip { .. }),
        "本家是便携 zip 通道,形态位不许漂到 7z/installer"
    );
    assert!(
        bg_artifact::spec::glob_match(facts::PORTABLE_PATTERN, pre),
        "已知事实:glob 比 hanxi regex 宽(这条若翻绿说明 glob 语义变了,判据要重写)"
    );
    assert!(
        !facts::matches_hanxi_portable_regex(pre),
        "方言侧的收紧档必须认得预发布资产名"
    );
    // 实测:预发布 tag 走版本闸就出局(名字里没有 "2.7-prerelease-3")
    assert!(
        spec().asset.pick(&one, "2.7-prerelease-3").is_none(),
        "预发布 tag 不得挑到资产"
    );
}

#[test]
fn mixed_prerelease_asset_under_a_stable_tag_is_the_hole_to_watch() {
    // **假想件**(2026-12-06 实测的 2.6.0 行里没有这个名字):若上游哪天在同一稳定
    // release 里混挂"稳定版本号 + _Prerelease_N"的资产,百工的 glob+contains 会**选中它**,
    // 于是稳定版装成了预发布二进制。hanxi 侧靠 regex 的 `[\d.]+` 段天然挡掉
    // (`remote.go:128-129`),百工侧今天的挡刀处是方言判据而不是 spec 位。
    let planted = "WindTerm_2.6.0_Prerelease_11_Windows_Portable_x86_64.zip";
    let one = vec![asset(planted, None)];
    let got = spec().asset.pick(&one, "2.6.0");
    assert!(
        got.is_some(),
        "这条钉的是**已知缺口**:glob+版本包含放行了预发布名(缺口修复前不许改成 is_none 蒙过去)"
    );
    assert!(
        !facts::matches_hanxi_portable_regex(&got.unwrap().name),
        "方言收紧档必须认得出它:引擎扩位(version_gate/形状闸)落地的判据就在这里"
    );
}

// ─────────────────────────────────────────────────────────────────────────
// 2. tag↔资产版本错位(实测常态,不是孤例)+ 稳定通道形状闸
// ─────────────────────────────────────────────────────────────────────────

/// 实测稳定 tag → 该 release 的 Windows x64 资产名(2026-12-06 API 原样)。
fn stable_rows() -> Vec<(&'static str, Vec<Asset>)> {
    vec![
        (
            "2.7.0",
            vec![asset("WindTerm_2.7.0_Windows_Portable_x86_64.zip", None)],
        ),
        (
            "2.6.0",
            vec![asset("WindTerm_2.6.1_Windows_Portable_x86_64.zip", None)],
        ),
        (
            "2.5.0",
            vec![asset("WindTerm_2.5.0_Windows_Portable_x86_64.zip", None)],
        ),
        (
            "2.4.0",
            vec![asset("WindTerm_2.4.1_Windows_Portable_x86_64.zip", None)],
        ),
        (
            "2.3.0",
            vec![asset("WindTerm_2.3.1_Windows_Portable_x86_64.zip", None)],
        ),
    ]
}

#[test]
fn tag_asset_version_drift_blocks_three_of_five_stable_tags() {
    // hanxi 的两遍挑包(先"名字含 tag 版本"、再按形状兜底,`remote.go:131-146`)在百工侧
    // 没有对应物 ⇒ 三条错位稳定版今天**下不了**。这条测试钉的是**现状**,不是愿望:
    // 引擎补上 `version_gate: Preferred` 之类的位置后,本表必须随取证翻。
    let mut blocked = 0usize;
    let mut installable = 0usize;
    for (tag, assets) in stable_rows() {
        match spec().asset.pick(&assets, tag) {
            Some(a) => {
                installable += 1;
                assert!(
                    a.name.to_lowercase().contains(tag),
                    "{tag}:可选中却不含版本号,判据自相矛盾"
                );
            }
            None => blocked += 1,
        }
    }
    assert_eq!(
        (blocked, installable),
        (3, 2),
        "实测错位 = 2.3.0/2.4.0/2.6.0 三条出局,2.5.0/2.7.0 可装"
    );
    // 同一事实的方言侧读法(与 pick 结论互校,防两处判据分叉)
    let mismatch = stable_rows()
        .iter()
        .filter(|(tag, assets)| !facts::tag_matches_asset(tag, &assets[0].name))
        .count();
    assert_eq!(
        mismatch, blocked,
        "tag↔资产错位的条数必须与 pick 出局条数同值"
    );
}

#[test]
fn stable_channel_tag_shape_mirrors_the_hanxi_gate() {
    // hanxi `remote.go:58-60`:`^\d+\.\d+\.\d+$`(无 v);v0.8 与 2.7-prerelease-3 一律拒。
    for (tag, want) in [
        ("2.7.0", true),
        ("2.6.0", true),
        ("2.5.0", true),
        ("2.2", false), // 两段式历史 tag
        ("1.9", false),
        ("v0.8", false),             // 带 v 的早期 tag
        ("2.7-prerelease-3", false), // 预发布(上游 prerelease=true)
        ("2.7.0.1", false),          // 四段
        ("", false),
    ] {
        assert_eq!(
            facts::is_stable_tag_shape(tag),
            want,
            "tag 形状闸与 hanxi regex 不符: {tag:?}"
        );
    }
}

// ─────────────────────────────────────────────────────────────────────────
// 3. 摘要档(实测恒缺 = 本家的降级完整性根事实)
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn measured_upstream_has_no_official_digest_at_all() {
    let mut all: Vec<Asset> = Vec::new();
    for (_, assets) in stable_rows() {
        all.extend(assets);
    }
    all.extend(v270_assets());
    assert!(
        all.iter().all(|a| a.digest.is_none()),
        "fixture 必须是实测原样(全缺 digest)"
    );
    assert_eq!(
        release_digest_grade(&all),
        DigestGrade::None,
        "整行徽章必须落在『无摘要』档(hanxi remote.go:6-7 同款实测)"
    );
    assert_eq!(
        bg_artifact::releaseinfo::digest_label(DigestGrade::None),
        "无摘要"
    );
    // 摘要档与方言常量互校:实测全缺 digest ⇒ 声明侧也不许承诺官方校验
    let measured_official = all
        .iter()
        .any(|a| digest_grade(a.digest.as_deref()) == DigestGrade::Official);
    assert_eq!(
        measured_official,
        facts::OFFICIAL_DIGEST_PRESENT,
        "上游回填 digest 那天这条要连 verified_hash 一起翻(升格链见 hanxi remote.go:148-153)"
    );
    let ledger_shape = serde_json::to_value(ledger_sample()).unwrap();
    assert!(
        ledger_shape["digest"].is_null()
            && ledger_shape["origin"]
                .as_str()
                .unwrap_or_default()
                .is_empty(),
        "无官方信任根 ⇒ 账本摘要位必须留空(verifiedHash 的账本形状,不只是 UI 话术)"
    );
    // 反向牙齿:同一枚资产一旦回填 sha256,判档立刻升格(升格链不是空话)
    let upgraded = vec![asset(
        "WindTerm_2.7.0_Windows_Portable_x86_64.zip",
        Some("sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"),
    )];
    assert_eq!(release_digest_grade(&upgraded), DigestGrade::Official);
    assert_eq!(
        digest_grade(Some(
            "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
        )),
        DigestGrade::Official,
        "hanxi `remote.go:216-227` 只认 sha256+64hex,百工侧同档"
    );
}

// ─────────────────────────────────────────────────────────────────────────
// 4. anchor / process.exe / 包根目录 的定名关系
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn anchor_exe_and_process_name_are_one_version_free_string() {
    // 裸 EXE 的"逐版改名按 spec.process.exe 定名"规则(MODULES.md §6.1 第一条)在
    // 本家**不需要**:包内主程序名与版本无关(hanxi manager.go:42、probe_windows.go:22)。
    assert_eq!(spec().layout.anchor, facts::EXE_NAME);
    assert_eq!(spec().process.exe, facts::EXE_NAME);
    assert_eq!(spec().layout.anchor, spec().process.exe);
    assert!(
        !spec().process.exe.chars().any(|c| c.is_ascii_digit()),
        "process.exe 不许带版本号:逐版字面量在 tag↔资产错位的版本上必然落空"
    );
    assert!(
        !spec().process.exe.contains('/') && !spec().process.exe.contains('\\'),
        "process.exe 是相对落位根的单文件名,不是包根路径"
    );
    // 官方包恒带一层 `WindTerm_<ver>/` ⇒ 不许 anchor_at_root,也不许留第二枚回退锚点
    assert!(!spec().layout.anchor_at_root);
    assert!(spec().layout.fallback.is_none());
    // 包内中央目录本轮未实测 ⇒ 必含件留空(事故 #146)
    assert!(spec().layout.required.is_empty());
}

#[test]
fn wrapper_dir_harvest_agrees_with_the_declared_prefix() {
    // 百工 `locate_anchor` 的单层包装过滤是「目录名小写以 layout.tree_prefix 开头」
    // (`bg-artifact/src/tree.rs:421-447`);上游包根名取的是**资产版本**而非 tag。
    for asset_ver in ["2.7.0", "2.6.1", "2.4.1", "2.3.1"] {
        let dir = facts::wrapper_dir_name(asset_ver);
        assert_eq!(dir, format!("WindTerm_{asset_ver}"));
        assert!(
            dir.to_lowercase()
                .starts_with(&spec().layout.tree_prefix.to_lowercase()),
            "包根 {dir} 必须落在 tree_prefix {:?} 的收割范围内",
            spec().layout.tree_prefix
        );
    }
    // 反向牙齿:别的工具目录不该被当成本家的壳
    assert!(
        !"FlClash"
            .to_lowercase()
            .starts_with(&spec().layout.tree_prefix.to_lowercase()),
        "非本家的包装目录名不该进收割范围"
    );
}

#[test]
fn asset_variant_and_install_channel_stay_paired() {
    // 形态位与通道位是一套事实的两面(挑包 vs 装完归谁管):zip 形态必须配解包通道。
    assert!(matches!(spec().asset, AssetRule::PortableZip { .. }));
    let InstallChannel::PortableZip(channel) = &spec().install_channel else {
        panic!("windterm 走便携解包通道,漂到别的通道 = 装卸语义整体换掉");
    };
    assert_eq!(channel.proof, InstalledProof::DirAnchor);
    assert!(
        channel.hosts_process,
        "JobObject 托管启停(hanxi instance.go:198-240)"
    );
    assert!(
        !channel.requires_elevation,
        "解包不碰系统;运行期也无需提权(asInvoker)"
    );
    assert_eq!(channel.residue, Residue::DirOnly);
    // 访问器与变体字段同值(装配根读的是访问器,不是字面量)
    assert_eq!(spec().install_channel.proof(), InstalledProof::DirAnchor);
    assert!(!spec().install_channel.requires_elevation());
    // 落位名必须是 tree_prefix 派生的单源结果(`bg-artifact/src/tree.rs:393-395`)
    assert_eq!(
        bg_artifact::tree::installed_dir_name(spec(), "2.7.0"),
        format!("{}2.7.0", spec().layout.tree_prefix),
        "版本目录名只能由 tree_prefix 派生,别处不许抄第二份"
    );
    assert_eq!(
        bg_artifact::tree::installed_dir_name(spec(), "2.7.0"),
        "windterm_2.7.0",
        "落位形制逐字对齐 hanxi manager.go:44-45 的 <root>/windterm_<version>"
    );
}

// ─────────────────────────────────────────────────────────────────────────
// 5. 凭据红线(内容不进账本,连路径都不进声明面)
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn declared_surface_carries_no_credentials_and_no_data_path() {
    let value = serde_json::to_value(spec()).expect("Spec 必须可序列化(下发/落账通道)");
    let hits = facts::credential_hits(&value);
    assert!(hits.is_empty(), "声明面出现凭据字段/材料: {hits:?}");
    let leaked: Vec<String> = strings_of(&value)
        .into_iter()
        .filter(|s| facts::leaks_data_path(s))
        .collect();
    assert!(
        leaked.is_empty(),
        "声明面出现了指向数据目录内部的路径段: {leaked:?}"
    );
    // 反向牙齿:扫描器必须真能咬住(否则上面两条是空话)
    let planted = json!({
        "activeVersion": "v2.7.0",
        "password": "hunter2",
        "note": "-----BEGIN OPENSSH PRIVATE KEY-----\nb3BlbnNzaC1rZXktdjEA\n",
        "profiles": "C:\\Users\\me\\.wind\\profiles\\vdefault\\user.keys",
    });
    let caught = facts::credential_hits(&planted);
    assert!(
        caught.iter().any(|h| h.contains("password"))
            && caught
                .iter()
                .any(|h| h.contains("BEGIN OPENSSH PRIVATE KEY")),
        "凭据扫描器咬不住 planted 样例: {caught:?}"
    );
    assert!(
        facts::leaks_data_path(planted["profiles"].as_str().unwrap()),
        "路径泄漏判据咬不住 .wind/profiles 路径"
    );
}

#[test]
fn ledger_shape_is_paths_and_hashes_only() {
    // 百工侧 windterm 唯一会写的版本账本就是 `bg_artifact::tree::Meta`;
    // 它的键形必须与 hanxi 的两份账本同档(路径/摘要/开关,零内容)。
    let meta = Meta {
        module: "windterm".into(),
        version: "2.7.0".into(),
        origin: String::new(), // 实测上游无 digest ⇒ 如实留空(降级链的诚实呈现)
        installed_at: "2026-12-06T05:50:00Z".into(),
        exe: std::path::PathBuf::from(spec().process.exe.as_str()),
        digest: None,
        imported: false,
    };
    let value = serde_json::to_value(&meta).expect("账本必须可序列化");
    let hits = facts::credential_hits(&value);
    assert!(hits.is_empty(), "版本账本出现凭据字段: {hits:?}");
    // hanxi 侧账本键全集(实测 store.go:21-24 + manager.go:496-502)同样干净,
    // 且它是百工侧的**扩面上限**:要加键先证明它不携带内容。
    let hanxi = Value::Object(
        facts::HANXI_LEDGER_KEYS
            .iter()
            .map(|k| (k.to_string(), Value::Bool(true)))
            .collect(),
    );
    assert!(
        facts::credential_hits(&hanxi).is_empty(),
        "hanxi 账本键表本身含凭据键?与实测不符"
    );
    assert!(
        facts::HANXI_LEDGER_KEYS.iter().all(|k| !k.contains('.')),
        "键表混入了路径形条目,不是键名"
    );
    // 数据目录记号本身也不许进百工账本(只引用目录,不引用内容)
    assert!(!facts::leaks_data_path(&meta.exe.to_string_lossy()));
}

#[test]
fn there_is_no_config_dir_door_into_the_data() {
    // 上游会话/凭据随 profiles 目录自包含 ⇒ 本家**没有**独立配置目录可下发
    // (hanxi 也没有 ConfigDir 型 RPC,只有收版本目录的 OpenDir:service.go:507-520)。
    assert_eq!(spec().config_dir, "");
    assert_eq!(
        action("open_dir").label,
        "打开位置",
        "唯一的数据出口就是版本目录本身"
    );
    assert!(
        spec().actions.iter().all(|a| a.id != "open_config_dir"),
        "声明了 open_config_dir 就是给凭据目录再造一扇门,而它根本没有目标"
    );
    assert!(
        !spec().data_dir_shared_with_upstream,
        "不得宣称『托管与外部副本必然同源』:数据目录位置由用户在首启选定(上游 2.4.0 起)"
    );
}

// ─────────────────────────────────────────────────────────────────────────
// 6. 进程与监督面(零 fork 承诺:上游怎么做,声明就怎么写)
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn process_rules_carry_no_fork_of_upstream_behaviour() {
    let p = &spec().process;
    assert!(
        p.args.is_empty(),
        "生产恒无参拉起(hanxi sup.Spec 没有 Args 段)"
    );
    assert!(p.env.is_empty(), "windterm 全包无 Env 注入(实测零命中)");
    assert!(
        p.window_class.is_none(),
        "Qt 类名随版本漂移,prober.go:8-9 明令禁用"
    );
    assert!(p.window_title_like.is_none(), "标题只做非空过滤,不做匹配");
    assert!(p.mutex.is_none(), "多实例应用无单实例互斥体(prober.go:5-7)");
    assert!(
        !matches!(
            p.messenger,
            Some(bg_artifact::spec::Messenger::SecondInstance)
        ),
        "第二实例信使在本家是**有害**的:它只是又开一个共用数据目录的进程"
    );
    assert!(p.messenger.is_none());
    assert!(
        p.data_relocate.is_none(),
        "数据目录位置由上游首启自选,百工不代改道"
    );
    assert_eq!(p.quit_signal, QuitSignal::WindowClose);
    assert_eq!(
        p.grace_ms,
        Some(facts::GRACE_MS),
        "宽限必须显式声明 5s(hanxi closeGracePeriod),不能吃引擎默认 2s"
    );
    assert_ne!(
        p.grace_ms,
        Some(2_000),
        "2s 是家族基准档(flclash 出处),本家实测比它重"
    );
    assert!(
        p.ready_probe.is_none(),
        "就绪因子是窗口,ReadyProbe 装不下(留 None ≠ 无就绪面)"
    );
    assert!(
        p.settle_timeout_ms.is_none(),
        "无 stdin 信令面,settle 位不适用"
    );
    assert!(
        p.detached_ok,
        "followOnExit 默认 false = 独立运行(store.go:14-19)"
    );
    assert!(
        p.spawn_flags.is_empty(),
        "GUI 子系统零窗口干预(instance.go:225-226)"
    );
    assert_eq!(p.spawn_flags, SpawnFlags::empty());
}

#[test]
fn quirks_are_external_instances_only() {
    let q = spec().quirks;
    assert!(q.contains(Quirks::EXTERNAL_INSTANCES));
    for (bit, why) in [
        (Quirks::ELEVATE, "上游 manifest 是 asInvoker,没有提权契约"),
        (Quirks::SINGLE_INSTANCE_GLOBAL, "多实例应用,无全局单实例锁"),
        (Quirks::DATA_RELOCATE, "数据目录由上游自选,百工不改道"),
        (Quirks::HIDDEN_DEFAULT, "catalog.go:630-641 是在册可见模块"),
        (Quirks::NO_KILL_ON_EXIT, "JobObject 恒在,开关只切退出联动"),
    ] {
        assert!(!q.contains(bit), "windterm 不该置位 {bit:?}:{}", why);
    }
}

#[test]
fn idle_radar_and_floor_are_deliberate_negatives() {
    assert_eq!(spec().idle_policy, IdlePolicy::Never, "会话类工具不退闲");
    assert!(!spec().idle_requires_window_closed);
    assert_eq!(spec().update.radar, RadarPolicy::StableOnly);
    assert!(spec().update.strip_suffixes.is_empty());
    assert!(
        spec().has_version_list() && spec().radar_eligible(),
        "实现了 UpdateChecker(module.go:90-95)⇒ 进雷达"
    );
    assert!(!spec().radar_opt_out);
    assert_eq!(
        spec().min_version,
        None,
        "不设功能下限:hanxi 的过滤是 tag 形状闸,不是版本断层"
    );
    assert!(
        !spec().below_min_version("1.0.0"),
        "min_version=None 时旧版不得被冒充成出局(列表噪声是已知差,不是这里表达)"
    );
}

// ─────────────────────────────────────────────────────────────────────────
// 7. 动作面与平台闸对齐
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn open_window_is_the_primary_verb_with_the_hanxi_state_fork() {
    let a = action("open_window");
    assert_eq!(a.label, "打开窗口");
    assert!(
        !a.label.chars().any(|c| c == '🗔' || c == '✂'),
        "emoji 是表现层装饰,不进 spec(windterm.ts:114)"
    );
    assert_eq!(a.proof_class, ProofClass::WindowAppears);
    assert_eq!(a.served, ActionSupport::Wired);
    assert_eq!(a.scope, ActionScope::Module);
    // 四态逐字取 windterm.ts:117-124 的分支(external 档补一句本家红线)
    let want = [
        ("starting", "启动中…"),
        ("running", "唤起托管实例窗口"),
        ("external", "唤回已有 WindTerm 窗口"),
        ("stopped", "启动托管实例并打开会话窗口"),
    ];
    for (state, prefix) in want {
        let text = a.phrase_for(state);
        assert!(
            text.contains(prefix),
            "{state} 档话术丢了 hanxi 原文分支:{text}"
        );
    }
    assert!(
        a.phrase_for("external").contains("不会另起"),
        "external 档必须说清不代起第二实例(instance.go:17-19):{}",
        a.phrase_for("external")
    );
    // 未声明状态不许回落到"已执行"式假话
    assert_eq!(a.phrase_for("absent"), a.proof_class.phrase());
}

#[test]
fn terminate_declaration_satisfies_the_platform_gate() {
    // 镜像 `crates/bg-modules/tests/terminate_action.rs` 的判据,免得注册当天被平台闸打回。
    let a = action("terminate_external");
    let hits = spec()
        .actions
        .iter()
        .filter(|x| x.id == "terminate_external")
        .count();
    assert_eq!(hits, 1, "同一颗钮只该声明一次");
    assert_eq!(a.label, "结束外部实例");
    assert_eq!(a.scope, ActionScope::Module);
    assert_eq!(a.served, ActionSupport::Wired);
    assert_eq!(a.proof_class, ProofClass::SyncReceipt);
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
        assert!(ext.contains(need), "external 档缺必含件 {need:?}:{ext}");
    }
    assert!(
        !ext.contains("没有窗口可投") && !ext.contains("当场强杀"),
        "本家有可投的窗,话术不许假装优雅通道不存在:{ext}"
    );
    for word in [
        "成功",
        "已杀掉",
        "杀掉了",
        "已全部结束",
        "都结束了",
        "保证结束",
        "一定能",
    ] {
        for (_, text) in &a.title_for {
            assert!(
                !text.contains(word),
                "{word:?} 是谎报词,不许出现在 terminate 话术:{text}"
            );
        }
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
        let text = a.phrase_for(state);
        assert!(
            !text.contains("先弹确认框"),
            "{state} 档不该许诺只有在场才成立的确认流程:{text}"
        );
    }
}

#[test]
fn import_local_is_wired_and_agrees_with_the_engine_refusal() {
    let a = action("import_local");
    assert_eq!(a.proof_class, ProofClass::SyncReceipt);
    assert_eq!(a.scope, ActionScope::Module, "版本是导入的产出,不是宾语");
    assert_eq!(
        a.served,
        ActionSupport::Wired,
        "importctl 链已落地(2026-12-06)"
    );
    // 引擎拒语是「{name} 正在运行，请先退出再导入」(`bg-app/src/importctl.rs:182-183`),
    // 钮上的话必须与它同调,否则"看着能做、点了被拒"。
    for state in ["running", "external"] {
        assert!(
            a.phrase_for(state).contains("请先退出再导入"),
            "{state} 档与引擎拒语分叉:{}",
            a.phrase_for(state)
        );
    }
    // 话术只说"随目录迁入 + 百工只复制不读取",不许承诺读/迁/导出会话数据
    for state in ["absent", "stopped"] {
        let text = a.phrase_for(state);
        assert!(text.contains("目录"), "{state} 档没点明宾语是目录:{text}");
        assert!(
            !text.contains("导出") && !text.contains("合并"),
            "{state} 档承诺了导入链没有的能力:{text}"
        );
    }
}

#[test]
fn action_table_is_the_hanxi_service_surface_with_no_duplicates() {
    let ids: Vec<&str> = spec().actions.iter().map(|a| a.id.as_str()).collect();
    let expected = [
        "open_window",
        "terminate_external",
        "import_local",
        "open_dir",
        "open_repo",
    ];
    assert_eq!(
        ids, expected,
        "动作表 = hanxi service.go 导出面 + 百工新增的引擎级强杀,不多不少"
    );
    // hanxi 侧没有的入口一律不声明(假入口红线)
    for absent in [
        "create_shortcut",
        "open_config_dir",
        "elevate_restart",
        "export_sessions",
    ] {
        assert!(
            !ids.contains(&absent),
            "{absent} 在 hanxi windterm 没有对应 RPC,声明它就是假钮"
        );
    }
    assert_eq!(
        spec().shortcut_name,
        "",
        "hanxi 无 CreateDesktopShortcut ⇒ 字段随之留空"
    );
    assert!(
        !spec().has_stdout_log,
        "GUI 子系统无 stdout 面(全仓只有 frpc/piik)"
    );
    assert!(spec().has_main_window);
    for a in &spec().actions {
        assert!(!a.label.is_empty(), "空标签上屏 = 一颗没名字的钮");
    }
}

#[test]
fn no_entry_promise_needs_the_unwired_elevation_path() {
    // 装配根现状:`bg_win32::elevate` 零消费点 ⇒ 任何"要提权"的声明都必须留在 Unwired,
    // 现状档(装配根对 `bg_win32::elevate` 零消费点,见 `facts::ELEVATE_WIRED` 注)
    // ⇒ 本家**不许**有任何以提权为前置的动词:这条测的是动作表的实测形状,
    // 不是把常量复读一遍(常量本身由 `dialect_numbers_are_the_same_ones…` 与方言对账)。
    let elevate_verbs: Vec<&str> = spec()
        .actions
        .iter()
        .filter(|a| a.id.to_ascii_lowercase().contains("elevat"))
        .map(|a| a.id.as_str())
        .collect();
    assert!(
        elevate_verbs.is_empty(),
        "提权通路没接线却声明了 elevate 类动词: {elevate_verbs:?}"
    );
    assert!(!spec().quirks.contains(Quirks::ELEVATE));
    assert!(!spec().install_channel.requires_elevation());
    let all_text: Vec<String> = spec()
        .actions
        .iter()
        .flat_map(|a| a.title_for.iter().map(|(_, t)| t.clone()))
        .chain([
            spec().quit_advisory.clone(),
            spec().uninstall_advisory.clone(),
        ])
        .collect();
    for forbidden in facts::FORBIDDEN_ELEVATE_CLAIMS {
        assert!(
            !all_text.iter().any(|t| t.contains(forbidden)),
            "声明面出现了『{forbidden}』——百工今天没有提权消费点"
        );
    }
    assert!(
        facts::EXTERNAL_ELEVATED_GUIDANCE.contains("百工无法代为终止"),
        "UIPI 拦截档必须回指引,不假装能杀"
    );
}

// ─────────────────────────────────────────────────────────────────────────
// 8. 卸载/退出告知与会话语义(数据随目录走的后果必须说出口)
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn residue_dir_only_forces_a_data_loss_disclosure() {
    // 本家的"删目录即净"恰好意味着**机主的数据也在里面**(hanxi windterm.ts:82 的
    // 卸载预告原文点名「内含 portable 会话与密钥索引数据」)。
    // 判据:residue=DirOnly 且数据随版本目录 ⇒ uninstall_advisory 必须非空、说清
    // 不可恢复、并给出迁出路径(那颗钮就是 spec 自己声明的 open_dir)。
    assert_eq!(spec().install_channel.residue(), Residue::DirOnly);
    let note = &spec().uninstall_advisory;
    assert!(!note.is_empty(), "数据在版本目录内却不说 = 谎报残留语义");
    assert!(note.contains("不可恢复"), "必须说不可逆:{note}");
    assert!(note.contains("会话"), "必须点名被删的是会话数据:{note}");
    assert!(
        note.contains("打开位置") && action("open_dir").label == "打开位置",
        "告知必须指向在场的出口钮:{note}"
    );
    let quit = &spec().quit_advisory;
    assert!(
        quit.contains("会话") && quit.contains("丢失"),
        "退出会断活动会话这句必须先说:{quit}"
    );
}

// ─────────────────────────────────────────────────────────────────────────
// 9. 身份与下发形制
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn identity_and_upstream_facts_match_first_party_sources() {
    let Source::Github { owner, name } = &spec().source else {
        panic!("windterm 的来源是 GitHub Releases(hanxi remote.go:32-34)");
    };
    assert_eq!((owner.as_str(), name.as_str()), ("kingToolbox", "WindTerm"));
    assert_eq!(
        spec().repo_url,
        format!("https://github.com/{owner}/{name}"),
        "repo_url 与 source 必须是同一条仓库(两套地址必有一处是假的)"
    );
    assert_eq!(spec().id, "windterm", "module.go:25 ID");
    assert_eq!(spec().name_cn, "WindTerm 终端", "module.go:56 Nav Title");
    // 许可备忘(README:9-10 + 仓库根无 LICENSE,2026-12-06 contents/ 实测)
    assert_eq!(facts::MANIFEST, "asInvoker");
}

#[test]
fn catalog_entry_matches_hanxi_identity_and_group() {
    let entry: &CatalogEntry = &windterm::spec::ENTRY;
    assert_eq!(entry.id, spec().id);
    assert_eq!(entry.name_cn, spec().name_cn);
    assert_eq!(entry.category, "developer"); // catalog.go:634 + module.go:56 GroupDeveloper
    assert_eq!(entry.kind, KindTag::Hosted);
    assert!(!entry.hidden);
    // D32 裁剪口径(registry.rs:28-37):catalog.go:633 取到首个「：」为止
    let full = "托管 WindTerm SSH/Sftp/Shell/Telnet/Serial 终端：版本管理、JobObject 启停与外部实例分档治理";
    assert_eq!(entry.description, full.split('：').next().unwrap());
    assert_ne!(entry.description, entry.name_cn, "说明不许复读名称");
    assert_ne!(
        entry.description,
        bg_modules::registry::group_title(bg_modules::registry::group_key(entry.category)),
        "说明不许冒充组题"
    );
    assert_eq!(entry.aliases[0], entry.id, "别名首词恒为 id");
    let mut seen: Vec<&str> = Vec::new();
    for a in entry.aliases {
        assert!(!seen.contains(a), "别名重复: {a}");
        seen.push(a);
    }
}

#[test]
fn display_version_rule_mirrors_hanxi_normalization() {
    // hanxi `version/manager.go:396-413`:大小写 v 一律认、含点段统一补小写 v,
    // 无点段(imported-* 兜底令牌)保持裸形,绝不产出 vvimported-。
    for (token, want) in [
        ("2.7.0", "v2.7.0"),
        ("v2.7.0", "v2.7.0"),
        ("V2.7.0", "v2.7.0"),
        (" 2.6.1 ", "v2.6.1"),
        ("imported-1a2b3c4d5e6f", "imported-1a2b3c4d5e6f"),
        ("", ""),
    ] {
        assert_eq!(
            facts::display_version(token),
            want,
            "归一口径不符: {token:?}"
        );
    }
    // 引擎侧喂给 pick 的是**去 v** 的归一值(fetch.rs:281),两种写法都得挑到同一枚资产
    let assets = v270_assets();
    assert!(spec().asset.pick(&assets, "v2.7.0").is_some());
    assert!(spec().asset.pick(&assets, "2.7.0").is_some());
}

#[test]
fn declared_surface_serializes_with_the_keys_the_host_reads() {
    // 声明面要能整张过账(装配根/UI 拿的是字段;序列化漏键 = 屏幕上静默少一块能力)。
    let raw = serde_json::to_value(spec()).unwrap();
    assert_eq!(raw["id"].as_str(), Some("windterm"));
    assert_eq!(raw["name_cn"].as_str(), Some("WindTerm 终端"));
    assert_eq!(
        raw["asset"]["PortableZip"]["pattern"].as_str(),
        Some(facts::PORTABLE_PATTERN),
        "形态变体的载荷键必须原样下发"
    );
    assert_eq!(raw["layout"]["tree_prefix"].as_str(), Some("windterm_"));
    assert_eq!(raw["layout"]["anchor"].as_str(), Some("WindTerm.exe"));
    assert_eq!(raw["layout"]["anchor_at_root"].as_bool(), Some(false));
    assert_eq!(
        raw["process"]["grace_ms"].as_u64(),
        Some(facts::GRACE_MS),
        "Option 数值位有值就必须发得出去(漏发 = 引擎回落默认 2s)"
    );
    assert_eq!(raw["process"]["detached_ok"].as_bool(), Some(true));
    assert!(
        raw["process"]["ready_probe"].is_null(),
        "None 位发 null,不发假对象"
    );
    assert_eq!(raw["actions"].as_array().map(Vec::len), Some(5));
    assert_eq!(
        raw["actions"][1]["title_for"].as_array().map(Vec::len),
        Some(8),
        "terminate 的八档话术必须整张过账(缺一档就回落到假句)"
    );
    assert!(!raw["uninstall_advisory"].as_str().unwrap().is_empty());
    assert!(!raw["quit_advisory"].as_str().unwrap().is_empty());
}

/// 递归取出 JSON 里所有字符串值(含键名之外的内容),供凭据路径扫描。
fn strings_of(value: &Value) -> Vec<String> {
    let mut out = Vec::new();
    match value {
        Value::Object(map) => {
            for child in map.values() {
                out.extend(strings_of(child));
            }
        }
        Value::Array(items) => {
            for child in items {
                out.extend(strings_of(child));
            }
        }
        Value::String(text) => out.push(text.clone()),
        _ => {}
    }
    out
}

// ─────────────────────────────────────────────────────────────────────────
// 10. 方言 rpc 面(注册前就要咬住:它今天是编不进 lib 的活代码)
// ─────────────────────────────────────────────────────────────────────────

/// 方言暴露的判据方法名(与 mod.rs 的 match 臂一一对应;新增一档就要在这里加一条断言,
/// 免得出现"有方法没判据"的空壳)。
const DIALECT_METHODS: &[&str] = &[
    "data.credential.contract",
    "window.focus.policy",
    "instance.quit.policy",
    "elevate.contract",
    "install.integrity",
    "layout.naming",
    "ready.policy",
];

#[tokio::test]
async fn dialect_methods_all_answer_and_unknown_ones_are_refused() {
    for method in DIALECT_METHODS {
        let got = dialect(method).await;
        assert!(got.is_object(), "{method} 必须回一个判据对象");
        assert!(
            got["proof"].as_str().unwrap_or_default().contains("hanxi"),
            "{method} 少了 hanxi 出处账目(判据不许没有来源)"
        );
    }
    let refused = windterm::WindTerm.rpc("uninstall.run", json!({})).await;
    assert!(refused.is_err(), "本家没有代跑卸载/未知动词一律拒,不假成功");
}

#[tokio::test]
async fn credential_contract_itself_carries_no_credentials() {
    let got = dialect("data.credential.contract").await;
    // 这张契约本身也在凭据闸的射程内:它说"只存路径",自己就不许带键名或材料。
    let hits = facts::credential_hits(&got);
    assert!(hits.is_empty(), "凭据契约话术自身出现凭据字段: {hits:?}");
    assert_eq!(got["reads_credentials"].as_bool(), Some(false));
    assert_eq!(got["stored_by"].as_str(), Some("upstream"));
    assert_eq!(
        got["config_dir_declared"].as_str(),
        Some(spec().config_dir.as_str()),
        "契约里的 config_dir 必须与声明面同值(两处两份 = 档案 #2)"
    );
    let declared = got["baigong_ledger"].as_str().unwrap_or_default();
    // 契约串形如「仅路径与摘要(…/meta.json 的 a/b/c)」⇒ 取最后一段"的 …"再拆键名
    let tail = declared
        .rsplit('的')
        .next()
        .unwrap_or_default()
        .trim_end_matches('）')
        .trim_end_matches(')')
        .trim();
    let mut declared_keys: Vec<String> = tail.split('/').map(str::to_string).collect();
    declared_keys.sort();
    assert_eq!(
        declared_keys,
        meta_ledger_keys(),
        "契约里的账本键清单与 `Meta` 的真实形状不符:{declared}"
    );
}

/// `bg_artifact::tree::Meta` 的**真实键集**(排序后),供契约串对账。
/// 注意 serde_json 的 Map 默认按键名字典序,取出来的顺序不是结构体声明序 ⇒ 两边都排序。
fn meta_ledger_keys() -> Vec<String> {
    let value = serde_json::to_value(ledger_sample()).unwrap();
    let mut keys: Vec<String> = value
        .as_object()
        .unwrap()
        .keys()
        .map(|k| k.to_string())
        .collect();
    keys.sort();
    keys
}

fn ledger_sample() -> Meta {
    Meta {
        module: "windterm".into(),
        version: "2.7.0".into(),
        origin: String::new(),
        installed_at: "2026-12-06T05:50:00Z".into(),
        exe: std::path::PathBuf::from(spec().process.exe.as_str()),
        digest: None,
        imported: false,
    }
}

#[tokio::test]
async fn dialect_numbers_are_the_same_ones_the_spec_declares() {
    // 方言不许自带第二份常数(bg-artifact spec.rs 头注的单源纪律):逐键与 spec 对账。
    let quit = dialect("instance.quit.policy").await;
    assert_eq!(
        quit["grace_ms"],
        serde_json::to_value(spec().process.grace_ms).unwrap(),
        "退出宽限在方言与声明面必须是同一个值"
    );
    assert_eq!(
        quit["external_tier"].as_str(),
        Some("confirm-force(N3 终裁;强杀前必须取得用户明确同意)")
    );
    assert_eq!(
        quit["external_risk"].as_str(),
        Some(facts::EXTERNAL_QUIT_RISK),
        "风险文案单源在 facts.rs,方言不得抄第二份"
    );
    let naming = dialect("layout.naming").await;
    assert_eq!(
        naming["anchor"].as_str(),
        Some(spec().layout.anchor.as_str())
    );
    assert_eq!(
        naming["process_exe"].as_str(),
        Some(spec().process.exe.as_str())
    );
    assert_eq!(
        naming["asset_pattern"].as_str(),
        Some(spec().asset.pattern())
    );
    assert_eq!(naming["bare_exe_rename_needed"].as_bool(), Some(false));
    let ready = dialect("ready.policy").await;
    assert_eq!(ready["timeout_ms"].as_u64(), Some(facts::READY_TIMEOUT_MS));
    assert_eq!(ready["poll_ms"].as_u64(), Some(facts::READY_POLL_MS));
    assert!(
        ready["spec_ready_probe"].is_null(),
        "声明侧留 None,方言侧也不许发假对象"
    );
    let elevate = dialect("elevate.contract").await;
    assert_eq!(elevate["manifest"].as_str(), Some(facts::MANIFEST));
    assert_eq!(elevate["needs_elevation"].as_bool(), Some(false));
    assert_eq!(elevate["wired"].as_bool(), Some(facts::ELEVATE_WIRED));
    assert_eq!(
        elevate["install_channel_requires_elevation"].as_bool(),
        Some(spec().install_channel.requires_elevation())
    );
    let integrity = dialect("install.integrity").await;
    assert_eq!(integrity["official_digest"].as_bool(), Some(false));
    assert_eq!(integrity["verified_hash"].as_bool(), Some(false));
    assert_eq!(
        integrity["layers"].as_array().map(Vec::len),
        Some(facts::INTEGRITY_LAYERS.len())
    );
    let focus = dialect("window.focus.policy").await;
    assert_eq!(focus["mode"].as_str(), Some("pid_direct"));
    assert_eq!(
        focus["messenger"].as_str(),
        Some("forbidden(多实例:二次拉起得到独立新进程并与已跑实例共用同一数据目录)")
    );
    assert!(
        facts::credential_hits(&serde_json::to_value(spec()).unwrap()).is_empty(),
        "声明面在方言对账后仍须干净"
    );
}
