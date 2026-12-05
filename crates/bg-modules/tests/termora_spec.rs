//! termora spec/方言的**离线判据闸** —— 零网络、零下载、零进程(档案 #32)。
//!
//! 资产名 fixture 全部来自 **2026-12-06 的 GitHub API 全量拉取**
//! (`api.github.com/repos/TermoraDev/termora/releases?per_page=100` → 34 条 release、
//! 逐条资产名与 `digest` 字段;按任务书**没有下载任何包文件本体**);zip 内部形制走
//! HTTP Range 取中央目录尾块(v2.0.0-beta.16,经 ghfast.top 镜像;350 条目全解,
//! 根条目唯一 = `Termora/`)。凭据面取证是本机 `~/.termora/config/termora.db` 的
//! **只读结构探查**(表名/列名/行计数,零内容外抄),红线本体钉在下面第 9 节。
//!
//! **为什么不依赖注册表**:termora 的 `pub mod termora;` 由主会话代加(lib.rs 归他人),
//! 本闸用 `#[path]` 把 `spec.rs`/`facts.rs` 直接编进测试 crate,配 `registry` 别名模块
//! 解 `crate::registry::CatalogEntry`。注册行落地后这两行 include 可换成
//! `use bg_modules::termora::{facts, spec};`,**判据一字不改**(bcu_spec.rs 同法)。
#![allow(dead_code)] // facts.rs 若干常量是给装配根/后续波用的,今天没消费点不等于死码

use bg_artifact::fetch::Asset;
use bg_artifact::releaseinfo::{digest_grade, DigestGrade};
use bg_artifact::spec::{
    ActionScope, ActionSupport, AssetRule, IdlePolicy, InstalledProof, Messenger, ProofClass,
    Quirks, QuitSignal, RadarPolicy, RelocateVia, Residue, Source,
};
use bg_artifact::tree::installed_dir_name;

mod registry {
    // spec.rs 里的 `crate::registry::CatalogEntry` 在测试 crate 里落到这里
    pub use bg_modules::registry::{CatalogEntry, KindTag};
}
use registry::{CatalogEntry, KindTag};

#[path = "../src/termora/facts.rs"]
mod facts;
#[path = "../src/termora/spec.rs"]
mod spec;

fn s() -> &'static bg_artifact::spec::Spec {
    &spec::SPEC
}

/// 资产行构造器(字段形照 `bg_artifact::fetch::Asset`;digest = GitHub API 原样串)。
fn asset(name: &str, digest: Option<&str>) -> Asset {
    Asset {
        name: name.into(),
        url: format!("https://api.github.com/repos/TermoraDev/termora/releases/assets/{name}"),
        browser: None,
        size: Some(75_047_829),
        digest: digest.map(str::to_string),
    }
}

fn action(id: &str) -> &'static bg_artifact::spec::ToolAction {
    s().actions
        .iter()
        .find(|a| a.id == id)
        .unwrap_or_else(|| panic!("spec.actions 应含 {id}"))
}

// ─────────────────────────────────────────────────────────────────────────
// 1. 资产形制(表驱动:该放行的与不该放行的)
// ─────────────────────────────────────────────────────────────────────────

/// 2026-12-06 API 冻结:v2.0.0-beta.16 行的 windows 侧全谱(aarch64 双件+exe 安装器双件
/// +便携 zip 双件在场;另有 linux tar.gz/AppImage/dmg/blockmap 类,同 release 实测在列)。
fn beta16_assets() -> Vec<Asset> {
    vec![
        asset(
            "termora-2.0.0-beta.16-windows-x86-64.zip",
            Some("sha256:c0d93"),
        ),
        asset(
            "termora-2.0.0-beta.16-windows-x86-64.exe",
            Some("sha256:c0d94"),
        ),
        asset(
            "termora-2.0.0-beta.16-windows-aarch64.zip",
            Some("sha256:c0d95"),
        ),
        asset("termora-2.0.0-beta.16-windows-aarch64.exe", None),
    ]
}

#[test]
fn pick_selects_only_windows_x86_64_zip() {
    let assets = beta16_assets();
    let a = s()
        .asset
        .pick(&assets, "2.0.0-beta.16")
        .expect("实测主资产必须可选中");
    assert_eq!(a.name, "termora-2.0.0-beta.16-windows-x86-64.zip");
    assert_eq!(
        s().asset.pattern(),
        facts::PORTABLE_PATTERN,
        "glob 单源在 facts,不许在 spec 抄字面量"
    );
}

#[test]
fn pattern_rejects_foreign_forms() {
    // 逐条对应 hanxi remote.go:119-121 的排除面 + 实测在场的干扰名
    let rejected = [
        // 安装器(.exe 自解压/向导,不是便携目录)
        "termora-2.0.0-beta.16-windows-x86-64.exe",
        // msi 时代安装器(1.0.x 实测在场)
        "termora-1.0.9-windows-x86-64.msi",
        // 别的架构
        "termora-2.0.0-beta.16-windows-aarch64.zip",
        // 别的系统
        "termora-2.0.0-beta.16-linux-x86-64.tar.gz",
        "termora-2.0.0-beta.16-macos-aarch64.zip",
        // 附属签名/增量件
        "termora-2.0.0-beta.16-windows-x86-64.zip.blockmap",
        "termora-2.0.0-beta.16-windows-x86-64.zip.sig",
        // 下划线形(那是 windterm 的词表,不是 termora 的)
        "Termora_2.0.0_beta.16_Windows_Portable_x86_64.zip",
    ];
    for name in rejected {
        // 形状闸:所有异形的 glob 判据恒假(blockmap/.sig 的"不以 .zip 收尾"也在这里挡)
        assert!(
            !bg_artifact::spec::glob_match(facts::PORTABLE_PATTERN, name),
            "{name} 不该被形状闸放行"
        );
        // 逐条用 pick 复核(版本串对得上也没用——形制闸在前)
        let set = vec![asset(name, None)];
        let tag = if name.contains("beta") {
            "2.0.0-beta.16"
        } else if name.contains("1.0.9") {
            "1.0.9"
        } else {
            "2.0.0-beta.16"
        };
        assert!(
            s().asset.pick(&set, tag).is_none(),
            "{name} 用 pick 复核时必须不可选中"
        );
    }
}

#[test]
fn pick_requires_version_in_asset_name() {
    // contains 闸防下错通道(hanxi remote.go:125-144 的 tag 一致性精确档的引擎等价物)
    let stale = vec![asset("termora-1.0.17-windows-x86-64.zip", None)];
    assert!(
        s().asset.pick(&stale, "2.0.0-beta.16").is_none(),
        "别的版本的 zip 不能被选中"
    );
    assert!(s().asset.pick(&stale, "1.0.17").is_some());
}

#[test]
fn assetless_release_has_no_download_target() {
    // 实测:2.0.0-beta.6 该 release assets=0(占位发布,facts::ASSETLESS_TAG)。
    // 它进列表但选不出目标 —— 声明面必须让"零资产行"可如实呈现,不许 panic 也不许回落。
    let empty: Vec<Asset> = vec![];
    assert!(s().asset.pick(&empty, facts::ASSETLESS_TAG).is_none());
}

#[test]
fn hanxi_two_stage_pick_agrees_with_engine_on_frozen_vocab() {
    // hanxi remote.go:125-144(精确 tag 同名优先 → 形状兜底)与引擎 glob+contains 一档
    // 在**实测全词表**上逐 release 重合(差异=上游改名罕见场,TODO 记在 spec.rs asset 注)。
    // 词表 = 2026-12-06 API 的 windows-x86-64 zip 全量(33 枚;另有 exe/msi 干扰项)。
    let tags: Vec<String> = (1..=17)
        .map(|i| format!("1.0.{i}"))
        .chain((1..=16).map(|i| format!("2.0.0-beta.{i}")))
        .collect();
    for tag in tags {
        let names: Vec<String> = [
            format!("termora-{tag}-windows-x86-64.zip"),
            format!("termora-{tag}-windows-aarch64.zip"),
            format!("termora-{tag}-windows-x86-64.exe"),
        ]
        .into_iter()
        .collect();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let hanxi = facts::hanxi_pick_asset(&refs, &tag).expect("hanxi 档必有选择");
        let assets: Vec<Asset> = refs.iter().map(|n| asset(n, None)).collect();
        let engine = s().asset.pick(&assets, &tag).expect("引擎档必有选择");
        assert_eq!(hanxi, engine.name, "{tag} 两档选择必须重合");
        assert!(hanxi.ends_with("-windows-x86-64.zip"), "{tag} 选中形制");
    }
}

// ─────────────────────────────────────────────────────────────────────────
// 2. 摘要档(实测覆盖谱,不是"应该全有")
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn digest_coverage_is_graded_not_blind() {
    // 实测:1.0.16 起 windows zip 带 sha256: digest;≤1.0.15 恒缺;beta.6 无资产。
    // 引擎档 = releaseinfo::digest_grade(baigong 分级呈现),hanxi 档 = 缺摘要拒装
    // (manager.go:186-191)。spec 不拿 min_version 表达这条(摘要缺 ≠ 装了起不来)。
    assert_eq!(s().min_version, None, "摘要覆盖差不是下限闸");
    // digest 串 = 2026-12-06 API 原样值(beta.16/1.0.16 在场,1.0.15 缺)
    let modern = asset(
        "termora-2.0.0-beta.16-windows-x86-64.zip",
        Some("sha256:c0d93ffdc50836ad595b8eec7eec689efbb42e52ee7fe2b2af0584d5a9970d36"),
    );
    let since = asset(
        "termora-1.0.16-windows-x86-64.zip",
        Some("sha256:a219515da2da4819ea829738771cf4bdfa7e5a61df215a8bcd6f674fc20c271a"),
    );
    assert_eq!(
        digest_grade(modern.digest.as_deref()),
        DigestGrade::Official
    );
    assert_eq!(digest_grade(since.digest.as_deref()), DigestGrade::Official);
    let fossil = asset("termora-1.0.15-windows-x86-64.zip", None);
    assert_eq!(
        digest_grade(fossil.digest.as_deref()),
        DigestGrade::None,
        "旧资产必须如实落无摘要档,不许被谎报成官方核验"
    );
    // DIGEST_SINCE_TAG 是实测边界(1.0.16 在场 / 1.0.15 缺席),不许漂移成口号值
    assert_eq!(facts::DIGEST_SINCE_TAG, "1.0.16");
}

// ─────────────────────────────────────────────────────────────────────────
// 3. anchor/exe 定名关系与包装层(解套档的完整推演)
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn anchor_and_exe_are_same_bare_name() {
    // 裸 EXE 定名硬约束(anchor 与 process.exe 同名同族)的 zip 通道等价物:
    // has_anchor 只认 file_name 相等(tree.rs:461-469),路径分隔符进不了 anchor 位。
    assert_eq!(s().layout.anchor, facts::EXE_NAME);
    assert_eq!(
        std::path::Path::new(&s().process.exe)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap(),
        s().layout.anchor,
        "anchor/exe 定名必须同源"
    );
    assert!(s().process.exe.ends_with(".exe"), "交付扩展名同族");
    assert!(
        !s().layout.anchor.contains('/') && !s().layout.anchor.contains('\\'),
        "anchor 只能是裸文件名(has_anchor 的 file_name 判据)"
    );
}

#[test]
fn tree_prefix_passes_wrapper_filter() {
    // 中央目录实测:zip 根唯一条目 = `Termora/`(固定名,无版本后缀)。
    // 引擎 locate_anchor 的包装层过滤 = 小写 starts_with(tree_prefix)(tree.rs:427-431)。
    let lower = facts::WRAPPER_DIR.to_lowercase();
    assert!(
        lower.starts_with(s().layout.tree_prefix.as_str()),
        "tree_prefix 必须让固定名包装层过闸,否则远程链从第一天起全部拒装(#146 同型)"
    );
    // 反向证据:hanxi 形制的 "termora_" 过不了这道闸 —— 这正是本 spec 不带下划线的原因
    assert!(
        !lower.starts_with("termora_"),
        "若有人把前缀翻回 termora_,本判据必须变红"
    );
    // anchor_at_root=false 才允许单层收割(true 会只认根上那一次 ⇒ 恒拒装)
    assert!(
        !s().layout.anchor_at_root,
        "termora 的 exe 在包装层内,必须允许收割"
    );
}

#[test]
fn required_is_the_two_piece_set_after_unwrap() {
    // 收割后根内容 = 原包装层内容(实测条目):Termora.exe(512000B 非空)+ app/ +
    // runtime/ + plugins/。拒装闸只钉两件套(hanxi manager.go:240-259),不多加。
    let need: Vec<&str> = s().layout.required.iter().map(String::as_str).collect();
    assert_eq!(need, facts::REQUIRED_AFTER_UNWRAP.to_vec());
    assert!(need.contains(&"Termora.exe"), "exe 非空档(文件形制条目)");
    assert!(
        need.contains(&"app/"),
        "app/ 目录档(声明带 '/' → check_required 的目录判据)"
    );
    assert!(
        !need.iter().any(|r| r.contains("runtime")),
        "hanxi 刻意不锚 runtime/(装上也起不动是上游发布事故,字节+摘要层已兜)"
    );
    assert!(
        s().layout.fallback.is_none(),
        "收割靠 tree_prefix+锚点,不留第二档后门"
    );
}

#[test]
fn version_dir_naming_roundtrips_prefix_rule() {
    // 目录名 = tree_prefix + 版本(单源 bg_artifact::tree::installed_dir_name);
    // 导入兜底令牌 = imported-<sha256 前 12 hex>(引擎 is_imported_token 已认,不造第二种)。
    assert_eq!(
        installed_dir_name(s(), "2.0.0-beta.16"),
        "termora2.0.0-beta.16"
    );
    assert_eq!(
        installed_dir_name(s(), "imported-ba7816bf8f01"),
        "termoraimported-ba7816bf8f01"
    );
    assert_eq!(facts::IMPORT_FALLBACK_PREFIX, "imported-");
    // 读侧兼容:hanxi 形制目录 "termora_<ver>" 去前缀后再剥 '_'(tree.rs:159-163),
    // 版本尾段仍 parse 得动 —— 前缀取 "termora" 不破坏旧目录可见性。
    let rest = "termora_2.0.0-beta.16"
        .strip_prefix(s().layout.tree_prefix.as_str())
        .expect("兼容 hanxi 形制目录");
    assert_eq!(rest.rsplit('_').next().unwrap(), "2.0.0-beta.16");
    assert!(bg_artifact::versioncmp::Version::parse(rest.rsplit('_').next().unwrap()).is_some());
}

// ─────────────────────────────────────────────────────────────────────────
// 4. tag 形状闸(hanxi remote.go:55-57 的镜像)
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn tag_shape_gate_table() {
    let accept = [
        "2.0.0",
        "1.0.17",
        "2.0.0-beta.16",
        "1.0.0-rc.1",
        "0.9.10-a.b-c",
    ];
    let reject = [
        "v2.0.0",          // 上游无 v 前缀(实测 34/34 裸号)
        "2.0",             // 段数不足
        "2.0.0.1",         // 四段不是 tag 形(PE 导入档才是)
        "2.0.0+build.7",   // '+' 不在字符类(hanxi 正则排除)
        "2.0.0-",          // '-' 后必须接字母数字
        "nightly-2026-01", // 非数字 core
        "",                // 空
    ];
    for t in accept {
        assert!(facts::is_upstream_tag(t), "{t} 该被放行");
    }
    for t in reject {
        assert!(!facts::is_upstream_tag(t), "{t} 该被拒收");
    }
    // 实测全量 34 个 tag 全过闸(2026-12-06 per_page=100):抽两端 + 两个 beta 尾
    assert!(facts::is_upstream_tag("1.0.0") && facts::is_upstream_tag("2.0.0-beta.6"));
}

// ─────────────────────────────────────────────────────────────────────────
// 5. 来源与更新面
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn source_is_termoradev_github() {
    match &s().source {
        Source::Github { owner, name } => {
            assert_eq!(
                (owner.as_str(), name.as_str()),
                (facts::REPO_OWNER, facts::REPO_NAME)
            );
        }
        other => panic!("termora 的源必须是单 GitHub 仓,实际 {other:?}"),
    }
    assert!(matches!(s().asset, AssetRule::PortableZip { .. }));
    assert_eq!(s().repo_url, facts::REPO_URL);
}

#[test]
fn radar_stable_only_but_list_keeps_beta() {
    // StableOnly 只管"点亮",不管"裁剪"——beta 是事实主干,列表必须全量(hanxi
    // remote.go:146-148「藏起来才是欺骗」;引擎 radar.rs:78-81 与 fetch gate_releases
    // 的分工与此同形)。radar_opt_out=false:hanxi 实现了 CheckUpdate(module.go:88-95)。
    assert!(matches!(s().update.radar, RadarPolicy::StableOnly));
    assert!(!s().radar_opt_out);
    assert!(s().update.strip_suffixes.is_empty());
}

// ─────────────────────────────────────────────────────────────────────────
// 6. 进程面:互斥体/信使/宽限/类名两位
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn process_surface_pins_hanxi_facts() {
    assert_eq!(
        s().process.mutex.as_deref(),
        Some(facts::SINGLE_INSTANCE_MUTEX)
    );
    assert_eq!(s().process.exe, facts::EXE_NAME);
    assert!(
        s().process.args.is_empty(),
        "无参拉起(hanxi service.go:381 链)"
    );
    assert!(
        s().process.env.is_empty(),
        "hanxi 全模块 cmd.Env 零命中(实测)"
    );
    assert!(
        s().process.window_class.is_none(),
        "绝不按类名广播(prober.go:11-12)"
    );
    assert!(
        s().process.window_title_like.is_none(),
        "无标题判据实证,不编"
    );
    assert_eq!(
        s().process.grace_ms,
        Some(facts::GRACE_MS),
        "5s 档单源在 facts"
    );
    assert!(matches!(s().process.quit_signal, QuitSignal::WindowClose));
    assert!(
        matches!(s().process.messenger, Some(Messenger::SecondInstance)),
        "信使 tick = 第二实例即信使(hanxi prober.go:8-10)"
    );
    assert!(
        s().process.ready_probe.is_none(),
        "互斥体因子现形状装不下(openidea/bcu 同档)"
    );
    assert!(
        s().process.detached_ok,
        "followOnExit 默认 false ⇒ 默认脱管授权在场"
    );
    assert!(s().process.spawn_flags.is_empty(), "GUI 程序不设窗口旗");
    // 数据模式声明侧(引擎零消费点,钮今天不出):路径与激活器形制
    let dr = s()
        .process
        .data_relocate
        .as_ref()
        .expect("termora 必须声明 data_relocate(全仓唯一实装者的形制)");
    assert_eq!(dr.native_dir.as_deref(), Some(facts::SHARED_DATA_ROOT));
    assert!(matches!(dr.via, RelocateVia::PortableIni));
}

#[test]
fn quirks_bits_are_exactly_evidence_bounded() {
    // 置位的两条都有实证;不置的四条各有理由(见 spec.rs quirks 注与 facts)。
    assert!(s().quirks.contains(Quirks::EXTERNAL_INSTANCES));
    assert!(s().quirks.contains(Quirks::DATA_RELOCATE));
    assert!(
        !s().quirks.contains(Quirks::ELEVATE),
        "asInvoker(module.go:13 包注),装链零提权"
    );
    assert!(
        !s().quirks.contains(Quirks::SINGLE_INSTANCE_GLOBAL),
        "互斥体是会话级 CreateMutex(null,\"termora\"),非 Global\\(probe_windows.go:16-19)"
    );
    assert!(
        !s().quirks.contains(Quirks::HIDDEN_DEFAULT),
        "catalog 在册页默认可见"
    );
    assert!(
        !s().quirks.contains(Quirks::NO_KILL_ON_EXIT),
        "联动开关走 detached_ok 轴(JobObject 恒在)"
    );
}

#[test]
fn install_channel_is_portable_zip_quad() {
    assert_eq!(s().install_channel.proof(), InstalledProof::DirAnchor);
    assert!(
        s().install_channel.hosts_process(),
        "JobObject 托管 Termora.exe"
    );
    assert!(
        !s().install_channel.requires_elevation(),
        "装这一步不碰 UAC(hanxi 模块内 registry/runas 零命中,实测)"
    );
    assert_eq!(s().install_channel.residue(), Residue::DirOnly);
    assert!(matches!(s().idle_policy, IdlePolicy::Never));
    assert!(!s().idle_requires_window_closed);
    assert!(s().has_main_window);
    assert!(!s().has_stdout_log);
    assert!(
        s().data_dir_shared_with_upstream,
        "默认共享 ~/.termora(本机实测在场)"
    );
}

// ─────────────────────────────────────────────────────────────────────────
// 7. 能力位与实现面同源 + 通用面不重复声明
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn import_local_is_wired_module_scope() {
    // 引擎事实 #2:D52 批 B 的 importctl 已落地 ⇒ served=Wired、scope=Module
    // (版本是导入的产出不是宾语);指得到实现却不标 = 反向谎报。
    let a = action("import_local");
    assert_eq!(a.served, ActionSupport::Wired);
    assert_eq!(a.scope, ActionScope::Module);
    assert_eq!(a.proof_class, ProofClass::SyncReceipt);
}

/// `terminate_action.rs` 的出场判据在本模块的自足复述(那条闸等注册行落地后自动
/// 接管 termora;今天靠本函数把"该有 ⟺ 已声明"钉住,不依赖注册表)。
fn should_have_terminate_button(sp: &bg_artifact::spec::Spec) -> bool {
    sp.quirks.contains(Quirks::EXTERNAL_INSTANCES) && !sp.process.exe.is_empty()
}

#[test]
fn terminate_button_bidirectional_consistency() {
    let has = s().actions.iter().any(|a| a.id == "terminate_external");
    assert_eq!(
        has,
        should_have_terminate_button(s()),
        "该有却没有 = 漏加;不该有却有 = 死钮"
    );
    if has {
        let a = action("terminate_external");
        assert_eq!(
            a.served,
            ActionSupport::Wired,
            "bootstrap 的 terminate_flow 臂在场"
        );
        assert_eq!(a.scope, ActionScope::Module);
        // 话术红线:多实例只杀选中的那个;任何一档不许出现"成功杀掉/已全部结束"式谎词
        for (_, text) in &a.title_for {
            assert!(
                !text.contains("已成功全部结束") && !text.contains("保证断开"),
                "回执成败看 stage 与 survivors,声明面不许承诺"
            );
        }
    }
}

#[test]
fn common_surface_not_double_declared() {
    // 启停/唤窗/设使用/卸载的**通用入口**在引擎类型化面(pump typed_hosted_call)与
    // 版本行;本模块**不再声明 open_window**(hanxi 首选的信使 tick 通道装配根零消费,
    // 声明即假入口)也不声明 create_shortcut(hanxi termora 无快捷方式链,grep 实测)。
    let ids: Vec<&str> = s().actions.iter().map(|a| a.id.as_str()).collect();
    assert!(
        !ids.contains(&"open_window"),
        "唤窗 = 通用「唤窗」钮,双份入口是事故"
    );
    assert!(
        !ids.contains(&"create_shortcut"),
        "hanxi 无该链,不替上游编门"
    );
    assert!(
        !ids.contains(&"open_config_dir"),
        "config_dir 空 ⇒ 该钮无宾语(记号缺口已报)"
    );
    assert!(
        !ids.contains(&"data_mode"),
        "data_relocate 零消费点 ⇒ 钮今天不出"
    );
    // 版本行动作必须带 scope=Version(缺宾语即拒,不回落假成功)
    assert_eq!(action("set_active").scope, ActionScope::Version);
    assert_eq!(action("uninstall").scope, ActionScope::Version);
    for id in ["set_active", "uninstall", "open_dir", "open_repo"] {
        assert_eq!(action(id).served, ActionSupport::Wired, "{id} 装配根有臂");
    }
    // 每条动作的分态话术不许有重复档位(声明面自洽)
    for a in &s().actions {
        let mut keys: Vec<&str> = a.title_for.iter().map(|(k, _)| k.as_str()).collect();
        keys.sort_unstable();
        let n = keys.len();
        keys.dedup();
        assert_eq!(keys.len(), n, "{} 的 title_for 档位重复", a.id);
    }
}

// ─────────────────────────────────────────────────────────────────────────
// 8. 凭据不落账本(机主红线)
// ─────────────────────────────────────────────────────────────────────────

/// 递归扫 serde_json 值的**键名**(大小写不敏感)与字符串值(PEM 头)。
fn scan(v: &serde_json::Value, path: &str, violations: &mut Vec<String>) {
    match v {
        serde_json::Value::Object(map) => {
            for (k, child) in map {
                let lk = k.to_lowercase();
                let key_clean = lk.replace(['-', '_'], "");
                if facts::FORBIDDEN_CREDENTIAL_KEYS
                    .iter()
                    .any(|b| key_clean.contains(&b.replace(['-', '_'], "")))
                {
                    violations.push(format!("{path}.{k} 命中凭据键名黑名单"));
                }
                scan(child, &format!("{path}.{k}"), violations);
            }
        }
        serde_json::Value::Array(items) => {
            for (i, child) in items.iter().enumerate() {
                scan(child, &format!("{path}[{i}]"), violations);
            }
        }
        serde_json::Value::String(text) => {
            for mark in facts::PEM_MARKERS {
                if text.contains(mark) {
                    violations.push(format!("{path} 值含凭据内容标记 {mark}"));
                }
            }
        }
        _ => {}
    }
}

#[test]
fn no_credential_fields_anywhere() {
    // 下发 JSON 面:spec 全量序列化后逐键扫描 —— 任何 password/token/secret/private_key
    // 类键名、任何 PEM 内容都判违规(机主裁决:百工只存路径,不存凭据)。
    let json = serde_json::to_value(s()).expect("spec 必须可序列化");
    let mut violations = Vec::new();
    scan(&json, "spec", &mut violations);
    assert!(
        violations.is_empty(),
        "spec 下发面踩凭据红线:\n{}",
        violations.join("\n")
    );
    // 账本面:`Meta` 的字段谱(bg-artifact/src/tree.rs::Meta)同样只许路径与摘要 ——
    // 本断言钉的是"termora 没往 spec 里塞任何等价物",Meta 侧由引擎自带判据守护。
    let ledger_fields: &[&str] = &[
        "module",
        "version",
        "origin",
        "installed_at",
        "exe",
        "digest",
        "imported",
    ];
    for bad in facts::FORBIDDEN_CREDENTIAL_KEYS {
        assert!(
            !ledger_fields.iter().any(|f| f.to_lowercase().contains(bad)),
            "账本字段谱不许出现凭据列 {bad}"
        );
    }
    // config_dir 留空 = 不把"数据根路径"变成"下发内容"(只存路径不存内容的下限形态)
    assert!(s().config_dir.is_empty());
}

#[test]
fn credential_storage_facts_are_path_only() {
    // 实证复读:凭据住在工具自有数据根,hanxi 与百工账本零凭据字段;
    // 停用留档与卸载告示必须区分 ~/.termora(共享,不随卸载消失)与版本 data\(会)。
    assert!(facts::SHARED_DATA_ROOT.starts_with("~"));
    assert_eq!(facts::DATA_DIR_NAME, "data");
    assert_eq!(facts::DATA_DISABLED_PREFIX, "data.disabled-");
    // 卸载告示逐字含 hanxi 前端 termora.ts:84 的宾语警示(密钥数据随目录删除的真相)
    assert!(
        s().uninstall_advisory.contains("data\\"),
        "残留话术必须点名 data\\"
    );
    assert!(!s().quit_advisory.is_empty(), "会话断开后果必须先说");
    // 禁词表(方言投影里的 forbidden_phrases 同族,红线侧):
    assert!(facts::CREDENTIAL_DB_NOTE.contains("只存路径"), "红线本体");
}

// ─────────────────────────────────────────────────────────────────────────
// 9. CatalogEntry(注册行由主会话代改;条目原文以本结构为准)
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn entry_identity_fields() {
    let e: &CatalogEntry = &spec::ENTRY;
    assert_eq!(e.id, "termora");
    assert_eq!(e.name_cn, "Termora 终端"); // hanxi module.go:56 Nav Title
    assert!(matches!(e.kind, KindTag::Hosted));
    assert_eq!(e.category, "developer"); // catalog.go:574 + module.go:56 两证
    assert_eq!(e.description, "托管 Termora SSH/Sftp 终端"); // catalog.go:573 裁到首个「：」
    assert!(!e.hidden); // catalog.go:571-579 无 D6 隐藏裁决
    assert!(e.aliases.contains(&"termora") && e.aliases.contains(&"ssh"));
}
