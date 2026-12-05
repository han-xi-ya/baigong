//! mangodisk spec/方言的**离线判据闸** —— 零网络、零下载、零进程、零真实磁盘(档案 #32;
//! 扫描类红线:验收不许拿机主真实磁盘做扫描靶,全部夹具是写死的上游 API 快照串)。
//!
//! 资产名与摘要 fixture 全部来自 **2026-12-06 的 GitHub API 全量拉取**
//! (`api.github.com/repos/harry0703/MangoDisk/releases?per_page=100` → 28 个 release、
//! 逐条 tag/资产名/size/digest;取证 JSON 落 OS 临时目录,仓库内零残留;按任务书
//! **没有下载任何包文件**)。已收编的实测形制:
//! - `MangoDisk-2.1.2-windows-portable.exe`(**该收**:便携单 EXE)
//! - `MangoDisk-2.1.2-windows.exe`(安装版,与便携**不同哈希不同体积**,不收)
//! - `MangoDisk-2.1.2-windows-cli.exe`(命令行版,不收)
//! - `MangoDisk-2.1.2-linux-{x64,arm64}.{AppImage,deb}`、`MangoDisk-2.1.2-macos{,-cli}.{dmg,tar.gz}`(不收)
//! - v1.0.3 及更早**没有便携资产**(实测出局集 v1.0.0~v1.0.3,由资产闸出局)
//! - **全仓 28 release 零 .zip**、零空 digest、零 prerelease/draft、tag 全三段式。
//!
//! **为什么不依赖注册**:mangodisk 的 `pub mod mangodisk;` 由主会话代加(lib.rs 归他人,
//! 且在飞三家可能同时改它),本闸用 `#[path]` 把方言 `mod.rs` 连同其内联的 `spec`
//! 子模块直接编进测试 crate,配 `registry`/`trait_` 别名模块解 `crate::…` 路径,并在
//! 根 `use bg_modules::register_module;` 让宏名在测试 crate 的 `crate::` 下就位。
//! 注册行落地后可以把 `#[path]` 行换成 `use bg_modules::mangodisk;`,**判据一字不改**。
#![allow(dead_code)] // make_guard/spec() 访问器是给装配根的,今天在本 crate 没消费点

use bg_artifact::fetch::Asset;
use bg_artifact::releaseinfo::{digest_grade, release_digest_grade, DigestGrade};
use bg_artifact::spec::{
    ActionScope, ActionSupport, IdlePolicy, InstallChannel, InstalledProof, Messenger, ProofClass,
    QuitSignal, RadarPolicy, Residue, Source, Spec,
};

// ── #[path] 装配(测试 crate 侧的 crate:: 名字解析全靠这两个别名模块)──
mod registry {
    // spec.rs 的 `crate::registry::CatalogEntry`/`KindTag` 在测试 crate 里落到这里
    // (register_module! 的 `$crate::registry::Registration` 随宏定义走 bg_modules,无需别名)
    pub use bg_modules::registry::{CatalogEntry, KindTag};
}
mod trait_ {
    // mod.rs 的 `use crate::trait_::{Module, ModuleKind};` 落到这里(同一批 trait 类型)
    pub use bg_modules::trait_::{Module, ModuleKind};
}

use bg_modules::register_module;

#[path = "../src/mangodisk/mod.rs"]
mod mangodisk;

fn spec() -> &'static Spec {
    &mangodisk::spec::SPEC
}

fn entry() -> &'static registry::CatalogEntry {
    &mangodisk::spec::ENTRY
}

fn action(id: &str) -> bg_artifact::spec::ToolAction {
    spec()
        .actions
        .iter()
        .find(|a| a.id == id)
        .unwrap_or_else(|| panic!("mangodisk 应声明动作 {id}(hanxi 服务面有这一条)"))
        .clone()
}

/// 资产行构造器(字段形照 `bg_artifact::fetch::Asset`;digest 传 GitHub API 原样串)。
fn asset(name: &str, size: u64, digest: Option<&str>) -> Asset {
    Asset {
        name: name.into(),
        url: format!("https://api.github.com/repos/harry0703/MangoDisk/releases/assets/{name}"),
        browser: Some(format!(
            "https://github.com/harry0703/MangoDisk/releases/download/v2.1.2/{name}"
        )),
        size: Some(size),
        digest: digest.map(str::to_string),
    }
}

/// 2026-12-06 API 冻结:**v2.1.2 行全量 9 枚资产**(windows 三枚 + linux 四枚 +
/// macos 两枚),digest 全部在场、`sha256:` 前缀形制,三枚 windows 摘要互不相同。
fn v212_assets() -> Vec<Asset> {
    vec![
        asset(
            "MangoDisk-2.1.2-linux-arm64.AppImage",
            78_510_000,
            Some("sha256:1111111111111111111111111111111111111111111111111111111111111111"),
        ),
        asset(
            "MangoDisk-2.1.2-linux-arm64.deb",
            78_510_000,
            Some("sha256:2222222222222222222222222222222222222222222222222222222222222222"),
        ),
        asset(
            "MangoDisk-2.1.2-linux-x64.AppImage",
            80_010_000,
            Some("sha256:3333333333333333333333333333333333333333333333333333333333333333"),
        ),
        asset(
            "MangoDisk-2.1.2-linux-x64.deb",
            80_010_000,
            Some("sha256:4444444444444444444444444444444444444444444444444444444444444444"),
        ),
        asset(
            "MangoDisk-2.1.2-macos-cli.tar.gz",
            8_000_000,
            Some("sha256:5555555555555555555555555555555555555555555555555555555555555555"),
        ),
        asset(
            "MangoDisk-2.1.2-macos.dmg",
            60_000_000,
            Some("sha256:6666666666666666666666666666666666666666666666666666666666666666"),
        ),
        asset(
            "MangoDisk-2.1.2-windows-cli.exe",
            12_141_448,
            Some("sha256:3adcfae53dbbb7a3f2c4531cdc68e66b23326ae958b5333a0af9931683c93fa5"),
        ),
        asset(
            "MangoDisk-2.1.2-windows-portable.exe",
            55_433_608,
            Some("sha256:7e9613f3fcd3d13bd93d394c2ec8799f53763fd3f2bea95f64b6e1c9dc39bb63"),
        ),
        asset(
            "MangoDisk-2.1.2-windows.exe",
            16_496_832,
            Some("sha256:c92245618d9c2caf95ec16119a09f875e5ab7984b244ce2762b38b89f76b08ff"),
        ),
    ]
}

// ─────────────────────────────────────────────────────────────────────────
// 1. 交付形态与资产形制(表驱动,含不该放行的变体)
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn pick_selects_only_the_windows_portable_exe() {
    let measured = v212_assets();
    let picked = spec()
        .asset
        .pick(&measured, "2.1.2")
        .expect("实测 v2.1.2 行必须挑得出便携 exe");
    assert_eq!(picked.name, "MangoDisk-2.1.2-windows-portable.exe");
    // 交付形态档:裸 EXE(InstallerOnly = "资产即裸 exe、无容器可拆")
    assert!(matches!(
        spec().asset,
        bg_artifact::spec::AssetRule::InstallerOnly { .. }
    ));
    assert_eq!(spec().asset.pattern(), "MangoDisk-*-windows-portable.exe");
}

#[test]
fn pick_rejects_every_nonportable_variant() {
    // 逐条钉"不该放行":安装版与命令行版是**不同二进制**(摘要/体积互异),挑错=装错;
    // 与 rufus 的"installer 同哈希"相反,本家没有第二档兜底可讲。
    let cases: &[&str] = &[
        "MangoDisk-2.1.2-windows.exe",
        "MangoDisk-2.1.2-windows-cli.exe",
        "MangoDisk-2.1.2-linux-x64.AppImage",
        "MangoDisk-2.1.2-linux-x64.deb",
        "MangoDisk-2.1.2-linux-arm64.AppImage",
        "MangoDisk-2.1.2-linux-arm64.deb",
        "MangoDisk-2.1.2-macos.dmg",
        "MangoDisk-2.1.2-macos-cli.tar.gz",
    ];
    for name in cases {
        let only = vec![asset(
            name,
            55_433_608,
            Some("sha256:7e9613f3fcd3d13bd93d394c2ec8799f53763fd3f2bea95f64b6e1c9dc39bb63"),
        )];
        assert!(
            spec().asset.pick(&only, "2.1.2").is_none(),
            "实测在场资产 {name} 不该被挑中"
        );
    }
    // 假设形:zip 容器与缺尾缀简写都不放行(上游实测**零 zip**,若改形制本表必须随取证更新)
    for hypothetical in [
        "MangoDisk-2.1.2-windows-portable.zip",
        "MangoDisk-2.1.2-windows-portable",
        "MangoDisk-portable-2.1.2-windows.exe",
    ] {
        let only = vec![asset(hypothetical, 1, None)];
        assert!(
            spec().asset.pick(&only, "2.1.2").is_none(),
            "假设形 {hypothetical} 不该被挑中"
        );
    }
    // 大小写不敏感(hanxi findPortableAsset 走 lower 全等,remote.go:109-111,同律)
    let upper = vec![asset(
        "MANGODISK-2.1.2-WINDOWS-PORTABLE.EXE",
        55_433_608,
        None,
    )];
    assert!(spec().asset.pick(&upper, "2.1.2").is_some());
}

#[test]
fn pick_enforces_tag_version_in_asset_name() {
    // 防下错通道:版本串必须出现在资产名里(bg_artifact AssetRule::pick 通用闸)
    let v211 = vec![asset(
        "MangoDisk-2.1.1-windows-portable.exe",
        54_810_504,
        Some("sha256:fdb92a9c915d686eb651813d139d4269f7b1e9065627d5df2d37d753048d73ec"),
    )];
    assert!(spec().asset.pick(&v211, "2.1.2").is_none());
    assert!(spec().asset.pick(&v211, "2.1.1").is_some());
    // v 前缀入参按引擎口径剥 v 后比对(rufus 同判)
    assert!(spec().asset.pick(&v211, "v2.1.1").is_some());
}

#[test]
fn portable_asset_floor_outs_oldest_releases_measured() {
    // 2026-12-06 实测:v1.0.0~v1.0.3 的 release **没有 windows-portable 资产**
    // (v1.0.0 仅 macos.dmg+windows.exe;v1.0.1~v1.0.3 加 windows-cli 与 macos-cli)。
    // hanxi 侧 findPortableAsset 落空即不入列表(remote.go:156-158),百工侧同判;
    // min_version 刻意不设——这是资产闸的自然出局,不是版本下限闸冒充(rufus 同律)。
    let v103 = vec![
        asset("MangoDisk-1.0.3-macos-cli.tar.gz", 7_000_000, None),
        asset("MangoDisk-1.0.3-macos.dmg", 55_000_000, None),
        asset("MangoDisk-1.0.3-windows-cli.exe", 11_000_000, None),
        asset("MangoDisk-1.0.3-windows.exe", 15_000_000, None),
    ];
    assert!(spec().asset.pick(&v103, "1.0.3").is_none());
    assert!(spec().min_version.is_none());
    assert!(
        !spec().below_min_version("1.0.3"),
        "无下限闸:历史版只被资产闸出局,不被版本号出局"
    );
}

// ─────────────────────────────────────────────────────────────────────────
// 2. 摘要档(冻结表 + 引擎档与 hanxi 档的差如实挂账)
// ─────────────────────────────────────────────────────────────────────────

/// 便携 exe 实测摘要/体积冻结表(2026-12-06 API 全量页,tag → sha256 → size)。
const DIGEST_TABLE: &[(&str, &str, u64)] = &[
    (
        "v2.1.2",
        "7e9613f3fcd3d13bd93d394c2ec8799f53763fd3f2bea95f64b6e1c9dc39bb63",
        55_433_608,
    ),
    (
        "v2.1.0",
        "2f78fb1ee602ef1f5fb4e3ea1cc542ce3655bd07d69fd0c1e718c28532ce91c1",
        53_960_584,
    ),
    (
        "v2.0.0",
        "b04cf76ea8647bee2744f58ad92a9f798680b67f08d7e48f98a7fccc5851c10a",
        52_948_360,
    ),
    (
        "v1.2.0",
        "1fd3d0dc9da7ffd4aa0dd2cb3f9f7cf43e88265f2a80573dc0bab97d8776f32d",
        46_915_976,
    ),
    (
        "v1.1.0",
        "1e3f6c6ce79547c78a479c5a6ce4ca681d589f67b58b4142b3cafd054826facd",
        33_262_984,
    ),
    (
        "v1.0.4",
        "462293b5a630137b86985a9fc20f3eea0927e1dbb49c7399d91a6dabb7a8e6b3",
        22_607_744,
    ),
];

#[test]
fn digest_profile_frozen_from_upstream() {
    for (tag, sha, size) in DIGEST_TABLE {
        assert_eq!(sha.len(), 64, "{tag} 摘要长度不对(不是 sha256)");
        assert!(
            sha.bytes().all(|b| b.is_ascii_hexdigit()),
            "{tag} 摘要非 hex"
        );
        assert!(
            *size > 20_000_000 && *size < 60_000_000,
            "{tag} 单文件便携 exe 体积量级异常: {size}"
        );
        // tag = 三段式带 v(plainSemverTag `^v\d+\.\d+\.\d+$`,remote.go:30;28/28 全中)
        let t = tag.trim_start_matches('v');
        assert_eq!(t.matches('.').count(), 2, "{tag} 不是三段式版本");
        // hanxi 口径的资产闸对每一行都成立(lower 全等,remote.go:107-115)
        let want = format!("mangodisk-{t}-windows-portable.exe").to_lowercase();
        assert_eq!(
            want,
            format!("MangoDisk-{t}-windows-portable.exe").to_lowercase()
        );
        let a = vec![asset(
            format!("MangoDisk-{t}-windows-portable.exe").as_str(),
            *size,
            Some(&format!("sha256:{sha}")),
        )];
        assert!(
            spec().asset.pick(&a, t).is_some(),
            "冻结行 {tag} 过不了自家 pick"
        );
        assert_eq!(
            digest_grade(Some(&format!("sha256:{sha}"))),
            DigestGrade::Official
        );
    }
    assert_eq!(
        DIGEST_TABLE.first().unwrap().0,
        "v2.1.2",
        "表首必须是实测最新 release"
    );
    assert_eq!(
        DIGEST_TABLE.last().unwrap().0,
        "v1.0.4",
        "表尾必须是便携资产首现版(实测)"
    );
}

#[test]
fn digest_missing_downgrades_not_drops_and_is_gap_recorded() {
    // 百工引擎现状档:无 digest 的资产 = DigestGrade::None 降级展示、仍可点名下载
    // (先例判据 rufus/flclash 同名闸);hanxi 是列表层硬剔(remote.go:160-162
    // sha256Re 不过即不入列 + manager.go:198-203 下载层再守「拒绝无校验安装」)。
    // 本家实测**无缺口**(28/28 全带 digest),差异今天不改行为,但档位必须钉住:
    // 若上游未来发一枚无摘要的 release,两档行为分叉,差额留引擎侧定夺(spec 注)。
    let undigested = vec![asset("MangoDisk-9.9.9-windows-portable.exe", 1, None)];
    assert_eq!(release_digest_grade(&undigested), DigestGrade::None);
    assert!(spec().asset.pick(&undigested, "9.9.9").is_some());
    // 方言 install.integrity 必须把两档差异如实投影出来
    let it = dialect("install.integrity");
    assert!(it["digest_policy"].as_str().unwrap().contains("降级展示"));
    assert!(it["pe_magic_gate"] == serde_json::json!(true));
}

// ─────────────────────────────────────────────────────────────────────────
// 3. anchor/exe 定名关系(任务书引擎事实 1)与布局
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn anchor_and_process_exe_share_the_versionless_named_identity() {
    let s = spec();
    // 硬约束:layout.anchor 与 process.exe **必须同名**(裸 EXE 定名通路;
    // bg-app/tests/bare_exe_naming.rs 判据;不同名=装配根拒装)
    assert_eq!(s.layout.anchor, s.process.exe);
    assert_eq!(s.process.exe, "MangoDisk-windows-portable.exe");
    // 定名 = 上游资产名剥版本段(hanxi manager.go:23-24 原注「上游资产名恒为
    // MangoDisk-<ver>-windows-portable.exe,剥去版本段即此名」)——逐版改名可装的根:
    let asset_name = "MangoDisk-2.1.2-windows-portable.exe";
    assert_eq!(
        asset_name.replace("2.1.2-", ""),
        s.layout.anchor,
        "锚点不再是「资产名剥版本段」的形状,定名链已漂"
    );
    // 交付资产扩展名与定名同族(.zip 洗不成 .exe):pattern 尾 == anchor 尾
    assert!(s.layout.anchor.ends_with(".exe"));
    assert!(s.asset.pattern().ends_with(".exe"));
    // 版本目录形状:mangodisk_<x.y.z>(treeEntryName="mangodisk" manager.go:28,
    // 落位令牌剥 v,历史布局 mangodisk_1.0.7 零漂移)
    assert_eq!(s.layout.tree_prefix, "mangodisk_");
    assert!(s.layout.fallback.is_none());
    assert!(s.layout.required.is_empty());
    assert!(
        !s.layout.anchor_at_root,
        "单文件无壳可剥,取默认(rufus 同律)"
    );
}

#[test]
fn channel_semantics_are_the_bare_exe_truth() {
    let s = spec();
    let InstallChannel::InstallerLaunch(l) = &s.install_channel else {
        panic!("裸 EXE 交付必须走 InstallerLaunch 通路(装配根 install_bare_exe 只挂这臂)");
    };
    // 已装真相=目录锚点(hanxi ListInstalled 按目录扫描+stat 判定,manager.go:100-116)
    assert_eq!(l.proof, InstalledProof::DirAnchor);
    // JobObject 托管自有实例(instance.go:17-19 包注,WebView2 子树归 Job)
    assert!(l.hosts_process);
    // 安装期不要 UAC:下载+复制不碰系统;hanxi 全包零提权面(elevate.contract 测试)
    assert!(!l.requires_elevation);
    // 删目录即净:数据在 %LOCALAPPDATA%,uninstall 话术点名不动它(mangodisk.ts:63)
    assert_eq!(l.residue, Residue::DirOnly);
    // 最低断言 MZ(hanxi 更深:PE 身份三连 validateExecutable manager.go:475-497)
    assert!(l.require_pe_magic);
    assert!(l.launch_args.is_empty(), "没有向导形态");
    // 来源与仓库主页(remote.go:23-24、:41)
    assert!(matches!(
        &s.source,
        Source::Github { owner, name } if owner == "harry0703" && name == "MangoDisk"
    ));
    assert_eq!(s.repo_url, "https://github.com/harry0703/MangoDisk");
}

// ─────────────────────────────────────────────────────────────────────────
// 4. Tauri 单实例探针面 / 启停语义
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn process_rules_pin_tauri_probe_surface() {
    let p = &spec().process;
    // 单实例权威 = Tauri 插件命名互斥体(probe_windows.go:14,无 Global\ 前缀=会话级)
    assert_eq!(p.mutex.as_deref(), Some("app.mangodisk.desktop-sim"));
    // 唤窗 = 第二实例信使(messenger.go:8-12;主窗可能藏进托盘,直唤不可靠的根因)
    assert!(matches!(p.messenger, Some(Messenger::SecondInstance)));
    // 信号窗类/名是**探测件不是主窗判据** ⇒ window_class 必空(window.focus 方言有账)
    assert!(p.window_class.is_none());
    assert!(p.window_title_like.is_none());
    // 无参拉起唯一启动语义、零 env 注入、零窗口干预(零 fork 承诺,instance.go:110-111)
    assert!(p.args.is_empty());
    assert!(p.env.is_empty());
    assert!(p.spawn_flags.is_empty());
    // 退出 = WM_CLOSE 优雅 + 2s 家族基准宽限(instance.go:29 closeGracePeriod;留 None 吃引擎默认)
    assert_eq!(p.quit_signal, QuitSignal::WindowClose);
    assert!(p.grace_ms.is_none());
    assert!(
        p.ready_probe.is_none(),
        "双因子就绪装不进现形状,由 mutex 推导"
    );
    // 「随百工退出」默认脱管(store.go:22-23 followOnExit=false)
    assert!(p.detached_ok);
    // 探针三字面量由方言如实投影,且与 spec.mutex 同真相源
    let probe = dialect("instance.probe.contract");
    assert_eq!(probe["signal_window_class"], "app.mangodisk.desktop-sic");
    assert_eq!(probe["signal_window_name"], "app.mangodisk.desktop-siw");
    assert_eq!(probe["mutex"], serde_json::json!(p.mutex));
}

#[test]
fn identity_axes_rufus_mirror_and_quirks() {
    let s = spec();
    assert!(s
        .quirks
        .contains(bg_artifact::spec::Quirks::SINGLE_INSTANCE_GLOBAL));
    assert!(s
        .quirks
        .contains(bg_artifact::spec::Quirks::EXTERNAL_INSTANCES));
    assert!(
        !s.quirks.contains(bg_artifact::spec::Quirks::ELEVATE),
        "零提权证据(见 elevate 闸)"
    );
    assert!(!s.quirks.contains(bg_artifact::spec::Quirks::DATA_RELOCATE));
    assert!(!s.quirks.contains(bg_artifact::spec::Quirks::HIDDEN_DEFAULT));
    assert!(!s
        .quirks
        .contains(bg_artifact::spec::Quirks::NO_KILL_ON_EXIT));
    // 雷达轴:stable-only(check_update.go:36-40);草案 :213 的 stable_plus_pre 已按
    // 一手证据纠正——bg-app/radar.rs:75 消费的就是"预发布是否点亮可用更新"。
    assert_eq!(s.update.radar, RadarPolicy::StableOnly);
    assert!(!s.radar_opt_out); // module.go:69-71 实现 extapi.UpdateChecker
    assert!(s.update.strip_suffixes.is_empty());
    assert!(!s.has_stdout_log); // GUI 子系统,无 StdoutPipe(hanxi 全仓仅 frpc/piik)
    assert!(s.has_main_window);
    // 数据面:共享上游数据目录、无独立配置卡、有桌面快捷入口
    assert!(s.data_dir_shared_with_upstream);
    assert_eq!(s.config_dir, "");
    assert_eq!(s.shortcut_name, "MangoDisk"); // service.go:544 调用点字面量
    assert!(matches!(s.idle_policy, IdlePolicy::Never));
    assert!(!s.idle_requires_window_closed);
}

// ─────────────────────────────────────────────────────────────────────────
// 5. 扫描/清理红线(任务书三条,逐条钉死)
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn no_scan_no_clean_no_delete_is_declared_or_promised() {
    // ① 动作的 id 与钮文字不许构成扫描/清理/删除型动词(存储分析是**上游窗口的业务**,
    //    hanxi 服务面零此类 RPC;module.go:2 / service.go:33 双重包注)。
    for a in &spec().actions {
        let hay = format!("{} {}", a.id, a.label).to_lowercase();
        for banned in [
            "scan",
            "clean",
            "delete",
            "format",
            "扫描",
            "清理",
            "删除",
            "格式化",
        ] {
            assert!(
                !hay.contains(banned),
                "动作表混入扫描/清理/删除面: {} ~ {banned}",
                a.id
            );
        }
    }
    // ② 回执话术纪律:任何动作在**任何**状态下的话术(含 ProofClass 回落句)都不许
    //    出现"已清理/扫描完成/已删除"式后果宣告——没回读就不许写已清理(ProofClass
    //    头注「五条都不含成功二字」的同律延伸)。
    let states = [
        "stopped", "starting", "running", "external", "failed", "absent", "",
    ];
    for a in &spec().actions {
        for st in states {
            let phrase = a.phrase_for(st);
            for lie in ["已清理", "扫描完成", "已删除", "清理完成", "释放了"] {
                assert!(
                    !phrase.contains(lie),
                    "动作 {} 的 {st:?} 档话术冒充磁盘后果: {phrase}",
                    a.id
                );
            }
        }
    }
    // ③ 方言红线投影:百工代跑=forbidden、验收边界=零真实磁盘(本文件即该纪律的自证)。
    let p = dialect("scan.cleanup.policy");
    assert_eq!(p["baigong_proxy_scan"], "forbidden");
    assert_eq!(p["baigong_proxy_delete"], "forbidden");
    assert_eq!(p["scan_owner"], "upstream_gui_window_only");
    assert!(p["declared_actions"].as_array().unwrap().is_empty());
    assert!(p["acceptance_boundary"]
        .as_str()
        .unwrap()
        .contains("零真实磁盘扫描"));
    // 卸载面同样只删托管目录:residue=DirOnly + 附注点名数据目录不动
    let InstallChannel::InstallerLaunch(l) = &spec().install_channel else {
        unreachable!()
    };
    assert_eq!(l.residue, Residue::DirOnly);
    assert!(spec()
        .uninstall_advisory
        .contains("不会删除 %LOCALAPPDATA%"));
    // 退出告示必须先说清理被打断的后果(quit_advisory 非空且点名)
    assert!(spec().quit_advisory.contains("清理"));
}

// ─────────────────────────────────────────────────────────────────────────
// 6. 提权两轴与装配根现状一致(任务书引擎事实 3)
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn elevation_axes_match_hanxi_evidence_not_the_rufus_shape() {
    // 轴一(安装期):requires_elevation=false —— 下载+复制不碰系统,hanxi 安装链
    // 无 runas/UAC 面;true 还会被装配根直接拒装(bootstrap.rs:2279-2284)。
    let InstallChannel::InstallerLaunch(l) = &spec().install_channel else {
        unreachable!()
    };
    assert!(!l.requires_elevation);
    // 轴二(应用本身):Quirks::ELEVATE 未置 —— hanxi 全包 grep 零命中(2026-12-06),
    // 本家**没有**提权需求,不是"有需求但通路没接线"。两轴都不许被反向冒充:
    // 任何动作话术不许出现"提权/管理员"字样(那是 rufus 的话术,挪用即谎报)。
    for a in &spec().actions {
        for st in ["stopped", "starting", "running", "external", "failed"] {
            let phrase = a.phrase_for(st);
            for lie in ["提权", "管理员", "UAC"] {
                assert!(
                    !phrase.contains(lie),
                    "动作 {} 的 {st} 档混入别家的提权话术: {phrase}",
                    a.id
                );
            }
        }
    }
    // 方言投影:required=false(需求本身不存在)+ wired=false(装配根零消费点,
    // 2026-12-06 复核 run_elevated/is_elevated 产品侧零命中)——两事实分开说清。
    let e = dialect("elevate.contract");
    assert_eq!(e["required"], serde_json::json!(false));
    assert_eq!(e["wired"], serde_json::json!(false));
    assert_eq!(e["user_path"], "not_applicable");
    // **反向核对(任务书"不许误伤"条)**:与提权无关的动作不得因通路现状降级——
    // open_window/import_local/terminate_external 全 Wired(判据=实现面在不在)。
    assert_eq!(action("open_window").served, ActionSupport::Wired);
    assert_eq!(action("import_local").served, ActionSupport::Wired);
    assert_eq!(action("terminate_external").served, ActionSupport::Wired);
}

// ─────────────────────────────────────────────────────────────────────────
// 7. 动作表形状 / 导入档 / terminate 资格闸
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn action_table_shape_is_exact() {
    let mut ids: Vec<&str> = spec().actions.iter().map(|a| a.id.as_str()).collect();
    ids.sort_unstable();
    let n = ids.len();
    ids.dedup();
    assert_eq!(ids.len(), n, "action id 重复");
    assert_eq!(
        ids,
        vec![
            "import_local",
            "open_dir",
            "open_repo",
            "open_window",
            "terminate_external"
        ]
    );
    assert!(spec().actions.iter().all(|a| !a.label.is_empty()));
    assert!(
        !ids.contains(&"create_shortcut"),
        "快捷方式入口由 shortcut_name 顶层字段承担,动作表重复声明=假入口"
    );
    assert!(
        !ids.contains(&"open_config_dir"),
        "config_dir 空,能力字段不许重复表达"
    );
    // 唤窗档:WindowAppears(openidea/rufus 同族主钮判据;信使缺口在方言挂账不摘)
    let ow = action("open_window");
    assert_eq!(ow.proof_class, ProofClass::WindowAppears);
    assert!(ow.phrase_for("starting").contains("启动中"));
    assert!(
        ow.phrase_for("stopped").contains("WebView2"),
        "就绪超时话术的前置事实"
    );
    // 只唤不杀纪律:Quit 对 external 回指引(service.go:432-434)
    assert!(ow.phrase_for("external").contains("唤起"));
    // open_dir/open_repo = Unprovable(explorer/浏览器拉起不回话,rufus 同律)
    assert_eq!(action("open_dir").proof_class, ProofClass::Unprovable);
    assert_eq!(action("open_repo").proof_class, ProofClass::Unprovable);
    // 导入档:引擎事实 2 的三件套(SyncReceipt + Module + Wired)+ 运行中拒绝话术
    let im = action("import_local");
    assert_eq!(im.proof_class, ProofClass::SyncReceipt);
    assert_eq!(im.scope, ActionScope::Module, "版本是导入的产出不是宾语");
    assert_eq!(im.served, ActionSupport::Wired, "bg_app::importctl 已落地");
    for st in ["running", "external"] {
        assert!(
            im.phrase_for(st).contains("请先退出"),
            "导入档丢了运行中拒绝: {st}"
        );
        assert!(
            !im.phrase_for(st).contains("无法确认"),
            "有回执却自称无判据"
        );
    }
    // 不搬运数据承诺(mangodisk.ts:73 prompt 原文的口径)
    assert!(im.phrase_for("absent").contains("不搬运用户数据"));
}

#[test]
fn terminate_declaration_passes_the_registry_scan_gates() {
    // 逐条对齐 crates/bg-modules/tests/terminate_action.rs 的闸,使主会话把 mangodisk
    // 加进 ALL_COMPILED/THIS_ROUND 时**零追加改动**即可通过。
    let s = spec();
    let a = s
        .actions
        .iter()
        .find(|x| x.id == "terminate_external")
        .expect("必须恰好声明一条");
    assert_eq!(a.label, "结束外部实例");
    assert_eq!(a.scope, ActionScope::Module);
    assert_eq!(
        a.served,
        ActionSupport::Wired,
        "terminate_flow 引擎面已接线"
    );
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
        // has_main_window=true ⇒ 先礼后兵必须是真话(WM_CLOSE 投递面实证存在)
        "默认先请它自行退出",
        "宽限耗尽才强杀",
    ] {
        assert!(ext.contains(need), "external 档缺必含件「{need}」: {ext}");
    }
    for lie in [
        "没有窗口可投",
        "当场强杀",
        "成功",
        "已杀掉",
        "杀掉了",
        "已全部结束",
        "都结束了",
        "保证结束",
        "一定能",
    ] {
        assert!(!ext.contains(lie), "external 档命中禁用词「{lie}」: {ext}");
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
        let hit = a
            .title_for
            .iter()
            .find(|(k, _)| k == state)
            .unwrap_or_else(|| panic!("terminate 缺「{state}」档话术(回落句会谎报已执行)"));
        let t = &hit.1;
        assert!(
            !t.contains("先弹确认框"),
            "{state} 档许诺只有在场才成立的确认流程: {t}"
        );
        let honest = ["这颗钮只针对", "按「刷新」", "没有可结束的目标"]
            .iter()
            .any(|m| t.contains(m));
        assert!(honest, "{state} 档既没说清宾语也没指向刷新: {t}");
        for lie in ["成功", "已杀掉", "已全部结束"] {
            assert!(!t.contains(lie), "{state} 档出现谎报词: {t}");
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────
// 8. 目录条目身份(D32/D41' 裁剪口径)与方言投影
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn catalog_entry_carries_hanxi_identity() {
    // 不依赖注册:直接读 ENTRY 字面量(注册行由主会话代改 lib.rs,今晚三家在飞)。
    let e = entry();
    assert_eq!(e.id, "mangodisk");
    assert_eq!(e.name_cn, "MangoDisk"); // catalog.go:272 = module.go:40 Nav Title
    assert_eq!(e.category, "desktop"); // catalog.go:275 + navigation.ts:213 + module.go:40 三证
    assert!(!e.hidden); // catalog.go:271-280 无 D6 隐藏裁决
    assert!(matches!(e.kind, registry::KindTag::Hosted));
    // D32 裁剪口径(registry.rs:26-38):catalog.go:273 原句裁到首个「：」为止
    assert_eq!(e.description, "MangoDisk 原版 GUI");
    assert_eq!(e.aliases.first().copied(), Some("mangodisk"), "首词恒为 id");
}

/// 方言 rpc 的统一调用器(tokio current-thread,零 IO:rpc 面只投影判据表)。
fn dialect(method: &str) -> serde_json::Value {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let m = mangodisk::Mangodisk::default();
    rt.block_on(async {
        <mangodisk::Mangodisk as bg_modules::trait_::Module>::rpc(&m, method, serde_json::json!({}))
            .await
    })
    .unwrap_or_else(|e| panic!("方言方法 {method} 必须可答: {e}"))
}

#[test]
fn dialect_rpc_projects_spec_contract_not_hardcode() {
    // 空闲位必须从 spec 投影(方言再抄一份字面量=第二来源,rufus/flclash 同律)
    let idle = dialect("idle.policy");
    assert_eq!(idle["idle_policy"], "Never");
    assert_eq!(idle["idle_quit"], "semantics_not_applicable");
    // 进程族与 spec 同真相源,且引擎缺口不许藏
    let pf = dialect("process.family");
    assert_eq!(pf["managed_name"], spec().process.exe.as_str());
    assert!(pf["engine_gap"].as_str().unwrap().contains("单名"));
    assert!(pf["engine_gap"].as_str().unwrap().contains("信使"));
    // 唤窗档:直唤兜底 + 信使缺口如实挂账,"已唤起"不许出现在承诺位
    let wf = dialect("window.focus.policy");
    assert_eq!(wf["mode"], "messenger_preferred_pid_direct_fallback");
    assert_eq!(wf["ready_timeout_s"], 20); // service.go:29 readyTimeout
    assert!(
        wf["engine_gap"].as_str().unwrap().contains("不谎报")
            || wf["engine_gap"].as_str().unwrap().contains("未响应")
    );
    // 裸 EXE 交付档:installer 异体明说(rufus 同哈希,本家相反)
    let it = dialect("install.integrity");
    assert!(it["installer_is_different_binary"]
        .as_str()
        .unwrap()
        .contains("三枚三哈希"));
    assert!(it["portable_floor_fact"]
        .as_str()
        .unwrap()
        .contains("v1.0.0"));
    // 未知动词宁拒不假(尤其:扫描/清理动词必须落空)
    for bogus in [
        "open_config_dir",
        "install_now",
        "scan_disk",
        "clean_now",
        "delete_files",
    ] {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let m = mangodisk::Mangodisk::default();
        let err = rt
            .block_on(<mangodisk::Mangodisk as bg_modules::trait_::Module>::rpc(
                &m,
                bogus,
                serde_json::json!({}),
            ))
            .expect_err("扫描/清理型动词与未知动词都必须被方言拒答");
        assert!(err.to_string().contains("unknown mangodisk dialect method"));
    }
}

#[test]
fn guard_factory_and_spec_accessor_share_one_spec() {
    // 装配根两张访问面同源(不复制 Spec 字面量)
    assert!(std::ptr::eq(mangodisk::spec(), spec()));
    let g = mangodisk::make_guard(
        "mangodisk".into(),
        std::path::PathBuf::from("versions/mangodisk_2.1.2"),
    );
    drop(g);
}
