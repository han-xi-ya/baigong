//! rufus spec 纯逻辑闸:资产名形制/摘要档/架构与便携形态/提权档话术/第二实例话术。
//! fixture = 2026-12-06 冻结的上游事实(`api.github.com/repos/pbatard/rufus/
//! releases?per_page=100`,91 release 全量单页实测,取证命令与结论见
//! `crates/bg-modules/src/rufus/spec.rs` 头注)。**上游改形制时要重跑该命令更新
//! 本表**,零网络、不下载包文件、不起进程。

use bg_artifact::fetch::Asset;
use bg_artifact::releaseinfo::{digest_grade, release_digest_grade, DigestGrade};
use bg_artifact::spec::{
    ActionScope, ActionSupport, AssetRule, IdlePolicy, InstallChannel, InstalledProof, ProofClass,
    QuitSignal, RadarPolicy, Residue, SpawnFlags,
};
use bg_modules::rufus::spec;

/// 资产行构造器(字段形照 bg-artifact fetch::Asset;digest = GitHub API 原样串)。
fn asset(name: &str, digest: Option<&str>) -> Asset {
    Asset {
        name: name.into(),
        url: format!("https://api.github.com/.../{name}"),
        browser: Some(format!(
            "https://github.com/pbatard/rufus/releases/download/x/{name}"
        )),
        size: Some(1_985_016),
        digest: digest.map(str::to_string),
    }
}

// ─────────────────────────────────────────────────────────────────────────
// 1. 资产名形制(表驱动:该放行的与不该放行的)
// ─────────────────────────────────────────────────────────────────────────

/// 2026-12-06 API 冻结:同 release 资产族的现行形制(v4.16 行,七枚全量;
/// v4.7 及更早另含 `rufus-X.Y_arm.exe(+.sig)` 旧 arm 形,同样必须被拒)。
/// 上游**没有任何 .zip**(91 个 release 全扫零命中)——历史坑"exe+zip 双形制"
/// 在现行发布里不存在,若将来重现,本表必须随取证更新。
fn v416_assets() -> Vec<Asset> {
    vec![
        asset(
            "rufus-4.16.exe",
            Some("sha256:8351a56c134aa6dd26a930d702cc3fd57f11ef90b17e55a8de960d5a73d46cfc"),
        ),
        asset(
            "rufus-4.16.exe.sig",
            Some("sha256:8f501b74bf57c2af48841beea949f8ba6b5f6c38e1ffee4b94550a97b8ec9371"),
        ),
        asset(
            "rufus-4.16p.exe",
            Some("sha256:8351a56c134aa6dd26a930d702cc3fd57f11ef90b17e55a8de960d5a73d46cfc"),
        ),
        asset(
            "rufus-4.16_arm64.exe",
            Some("sha256:301e7bfe41d7fa15bf75da189302eb797986a77629ea4e41b172431beef2744c"),
        ),
        asset(
            "rufus-4.16_arm64.exe.sig",
            Some("sha256:2de308d0cc9f0df7d794a3dd4b1cc635bb7364b2a614dd571325361927ff7de4"),
        ),
        asset(
            "rufus-4.16_x86.exe",
            Some("sha256:bf7375002ba867327d86c32839cff8dd7dd798853ac750a918312ccdcc3bd86a"),
        ),
        asset(
            "rufus-4.16_x86.exe.sig",
            Some("sha256:7b96855f4a894925cfab1f205361739b585e38a97c4f40f9faf97ac8622985e4"),
        ),
    ]
}

#[test]
fn pick_selects_only_portable_single_exe() {
    // 唯一该放行的形态 = rufus-<X.Y>p.exe(hanxi version/remote.go:122-138
    // findPortableAsset 第一档;交付形态即 MODULES.md:60「便携单 EXE 版本」)。
    let assets = v416_assets();
    let a = spec()
        .asset
        .pick(&assets, "4.16")
        .expect("实证主资产必须可选中");
    assert_eq!(a.name, "rufus-4.16p.exe");
}

#[test]
fn pick_rejects_every_nonportable_variant() {
    // 表驱动:安装版/架构变体/GPG 签名/自造命名一律不得选中。
    // 安装版 rufus-4.16.exe 虽然**字节级同哈希**(见 digest_profile 表)也不走它——
    // hanxi 取 p.exe 是"形态语义明确"(remote.go:120-121 原注),不是拿不到 installer。
    for bad in [
        "rufus-4.16.exe",           // 安装版(同二进制,形制不明)
        "rufus-4.16_x86.exe",       // 32 位变体
        "rufus-4.16_arm64.exe",     // ARM64 变体
        "rufus-4.6_arm.exe",        // 旧 arm 变体(v4.7 止)
        "rufus-4.16.exe.sig",       // GPG 签名
        "rufus-4.16p.exe.sig",      // 便携版的签名同样不是交付件
        "rufus-setup.exe",          // 自造命名(hanxi importCandidate 同拒,manager.go:54-56)
        "rufus-4.16-win64.zip",     // 假想 zip(现行上游零命中,重现即翻表)
        "RUFUS-4.16-installer.exe", // 假想大写安装器
    ] {
        let one = vec![asset(
            bad,
            Some("sha256:550e4f420e4f420e4f420e4f420e4f420e4f420e4f420e4f420e4f420e4f420"),
        )];
        assert!(
            spec().asset.pick(&one, "4.16").is_none(),
            "不该放行的变体被选中: {bad}"
        );
    }
}

#[test]
fn pick_enforces_tag_version_in_asset_name() {
    // 版本闸(与 flclash 同族判据):列表版本来自 tag,资产名不含该版本 = 不选。
    let a = vec![asset(
        "rufus-4.16p.exe",
        Some("sha256:8351a56c134aa6dd26a930d702cc3fd57f11ef90b17e55a8de960d5a73d46cfc"),
    )];
    assert!(spec().asset.pick(&a, "4.16").is_some());
    assert!(
        spec().asset.pick(&a, "4.17").is_none(),
        "tag=4.17 而资产只有 4.16:错通道不下包"
    );
}

#[test]
fn pick_boundary_noise_gap_is_pinned() {
    // 已知表达缺口(与 flclash_spec::pick_boundary_noise_gap_is_pinned 同族):
    // hanxi 是精确名全等 `rufus-<ver>p.exe`(remote.go:125-128),百工 glob+contains
    // 对假想名 `rufus-4.160p.exe`(请求 4.16)会**放行**。实测上游 59 个两段式
    // tag 从未产出此类资产名,误放行为零;引擎补 anchored 形制闸后此断言翻转。
    let a = vec![asset("rufus-4.160p.exe", None)];
    assert!(
        spec().asset.pick(&a, "4.16").is_some(),
        "现状:contains 判据放行边界噪声名(TODO 翻转点)"
    );
}

#[test]
fn pattern_glob_is_case_insensitive_shape() {
    // 引擎 glob 大小写不敏感(bg-artifact spec.rs::glob_match);上游全小写,
    // 假想大写行也得认(hanxi findPortableAsset 同样 ToLower,remote.go:125-133)。
    assert!(matches!(
        &spec().asset,
        AssetRule::InstallerOnly { pattern } if pattern == "rufus-*p.exe"
    ));
    let a = vec![asset("RUFUS-4.16P.EXE", None)];
    assert!(spec().asset.pick(&a, "4.16").is_some());
}

// ─────────────────────────────────────────────────────────────────────────
// 2. 摘要档(digest 覆盖与两形态同哈希的冻结表)
// ─────────────────────────────────────────────────────────────────────────

/// 2026-12-06 冻结:v4.8~v4.16 连续 9 版 p.exe 的官方 sha256(GitHub API
/// `digest` 字段,`sha256:` 前缀已剥)与字节数;每行同时是"installer 与 p.exe
/// 同 digest"的实测锚(9 版全部相等,v4.16 行见 v416_assets())。
/// 上游改形制时要重跑 spec.rs 头注的取证命令更新本表。
const DIGEST_TABLE: &[(&str, &str, u64)] = &[
    (
        "v4.8",
        "092b1c10c0240e4ae16f30989c3f06a8e784067a944e4aa3e8a11a75f803d71b",
        2_103_144,
    ),
    (
        "v4.9",
        "497f796e6d076d4855d697965c04626e6d3624658fce3eca82ab14f7414eede2",
        2_102_632,
    ),
    (
        "v4.10",
        "286912931e906857911ea7efff981bf804a42e569b49f94b9d52ad354e577775",
        1_936_744,
    ),
    (
        "v4.11",
        "abbf04d50a44a9612c027fc8072f6da67f5bcda2b826f1f852c9c24d7a1fcdff",
        1_936_744,
    ),
    (
        "v4.12",
        "c19e9aea0e944dcd36bcde3d5bebb60772de4afd844c6ae7cb7f5c5ad5742ae0",
        1_944_424,
    ),
    (
        "v4.13",
        "a314db019d608e3d9b2eda797ba5bbe4dfc91bcd621decd144a580080eb13b1b",
        1_946_984,
    ),
    (
        "v4.14",
        "9fcad316c82ba3d0c3130c9f43fb0fe147e9eb62e1bf830716a0bbb6c58d24ee",
        2_002_280,
    ),
    (
        "v4.15",
        "84c8a437f8af89257524478489e5c85f1edf25f761d299e2bcde46ac0afbe106",
        1_989_992,
    ),
    (
        "v4.16",
        "8351a56c134aa6dd26a930d702cc3fd57f11ef90b17e55a8de960d5a73d46cfc",
        1_985_016,
    ),
];

#[test]
fn digest_profile_frozen_from_upstream() {
    // 冻结表自证:每行 64-hex sha256;且按 hanxi 口径(len==64 才算有摘要,
    // remote.go:194-196)九行全部"有官方摘要"⇒ 按 hanxi 规则全数入列。
    for (tag, sha, size) in DIGEST_TABLE {
        assert_eq!(sha.len(), 64, "{tag} 摘要长度不对(不是 sha256)");
        assert!(
            sha.bytes().all(|b| b.is_ascii_hexdigit()),
            "{tag} 摘要非 hex"
        );
        assert!(
            *size > 1_500_000 && *size < 2_500_000,
            "{tag} 单文件 exe 体积量级异常: {size}"
        );
        // v 前缀 tag = 两段式(plainSemverTag `^v\d+\.\d+$`,remote.go:49)
        let t = tag.trim_start_matches('v');
        assert!(t.matches('.').count() == 1, "{tag} 不是两段式版本");
        // 资产名形制与 pick 判据对齐(去 v + "p.exe")
        let a = vec![asset(
            format!("rufus-{t}p.exe").as_str(),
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
    // v4.16 行与 v416_assets() 的实测串同源(installer == p.exe 同哈希,9 版皆然)
    assert_eq!(DIGEST_TABLE[DIGEST_TABLE.len() - 1].0, "v4.16");
}

#[test]
fn digest_missing_downgrades_not_drops_and_is_gap_recorded() {
    // 无 digest 的历史 release(v4.7 及更早,2026-12-06 实测 50 个两段式 tag 无
    // digest 字段):百工引擎现状 = DigestGrade::None 降级展示、仍可点名下载
    // (先例判据 flclash_spec::digest_missing_downgrades_not_drops);
    // hanxi 则是列表层硬剔(remote.go:192-196「完整性校验第一层不能缺位」+
    // manager.go:210-213「拒绝无校验安装」)。两档差异不许静默:方言
    // install.integrity 投影 gap 标记,spec 刻意不拿 min_version 冒充摘要闸
    // (spec.rs min_version 注的三条理由)。
    let old = vec![asset("rufus-4.7p.exe", None)];
    assert_eq!(release_digest_grade(&old), DigestGrade::None);
    assert!(
        spec().asset.pick(&old, "4.7").is_some(),
        "列表可见性不被摘要闸剥夺(引擎现状)"
    );
    assert!(spec().min_version.is_none());
    assert!(
        !spec().below_min_version("4.7"),
        "无下限闸:任何版本都不因版本出局"
    );
}

// ─────────────────────────────────────────────────────────────────────────
// 3. 布局锚点 / 通道四语义 / 进程规则
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn layout_prefix_and_anchor() {
    // 目录 rufus_<X.Y>(hanxi version/manager.go:22-24 treeEntryName;bg 侧
    // installed_dir_name = tree_prefix + version,tree.rs:364-366)与
    // imported 兜底同前缀(manager.go:49)。锚点 = 落盘定名 rufus.exe
    // (manager.go:21「与版本无关」)——**已知引擎缺口**:装配根 install_bare_exe
    // 现要求资产名==锚点全等(bootstrap.rs:2509-2517),而 rufus 资产名逐版变
    // (rufus-4.16p.exe),稳定落盘名要等引擎补"按 spec.process.exe 定名落位";
    // spec 侧仍钉 rufus.exe(hanxi 真相),缺口由汇报单走装配根,不将错就错。
    assert_eq!(spec().layout.tree_prefix, "rufus_");
    assert!("rufus_4.16".starts_with(&spec().layout.tree_prefix));
    assert_eq!(spec().layout.anchor, "rufus.exe");
    assert!(spec().layout.fallback.is_none(), "单文件无包装目录可剥");
    assert!(
        spec().layout.required.is_empty(),
        "rufus.ini 是播种件非拒装件(#146 纪律)"
    );
}

#[test]
fn channel_semantics_are_the_bare_exe_truth() {
    let s = spec();
    // 通道档:InstallerLaunch = 装配根裸 EXE 通路的唯一挂载点(bootstrap.rs:2299-2303);
    // 四条语义取本家实情,不是 douzy 默认档。
    assert!(matches!(
        s.install_channel,
        InstallChannel::InstallerLaunch(_)
    ));
    assert_eq!(s.install_channel.proof(), InstalledProof::DirAnchor);
    assert!(
        s.install_channel.hosts_process(),
        "JobObject 托管启停(prober.go:14-16)"
    );
    assert!(
        !s.install_channel.requires_elevation(),
        "安装期不碰 UAC;若标 true,装配根 install_by_channel 会整条通路拒装(bootstrap.rs:2279-2284)"
    );
    assert_eq!(
        s.install_channel.residue(),
        Residue::DirOnly,
        "设置随 ini 落目录、删目录即净(config.go:19)"
    );
    assert!(s.install_channel.package_identity().is_none());
    let ch = match &s.install_channel {
        InstallChannel::InstallerLaunch(c) => c,
        _ => panic!("通道档变了"),
    };
    assert!(
        ch.require_pe_magic,
        "MZ 魔数断言是裸 exe 的最低防线(downloader.go:44-52)"
    );
    assert!(ch.launch_args.is_empty(), "无安装向导形态");
}

#[test]
fn process_rules_forbid_messenger_and_window_matching() {
    let p = &spec().process;
    assert_eq!(p.exe, "rufus.exe");
    assert!(
        p.args.is_empty(),
        "唯一启动语义=无参拉起(instance.go:106、130)"
    );
    assert!(
        p.messenger.is_none(),
        "信使禁用:二次拉起弹系统模态错误框而非唤窗(instance.go:146-153),歧路必须封死"
    );
    assert!(
        p.window_class.is_none(),
        "#32770 是通用对话框类,不按类名寻窗(probe_windows.go:72-73)"
    );
    assert!(
        p.window_title_like.is_none(),
        "唤窗判据=按 PID 可见+标题非空,无标题模式实证"
    );
    assert_eq!(
        p.mutex.as_deref(),
        Some("Global\\Rufus"),
        "单实例权威=固定名互斥体(probe_windows.go:16-19)"
    );
    assert!(
        p.data_relocate.is_none(),
        "便携自锚,无重定向形态(config.go:8-11)"
    );
    assert_eq!(
        p.grace_ms, None,
        "2s 宽限=家族基准档(instance.go:30 恰同值,不抄第二常数)"
    );
    assert_eq!(
        p.quit_signal,
        QuitSignal::WindowClose,
        "WM_CLOSE 是唯一优雅通道(close_windows.go:26-35)"
    );
    assert_eq!(p.settle_timeout_ms, None);
    assert!(p.env.is_empty(), "hanxi rufus 无 env 注入面(grep 零命中)");
    assert!(
        p.detached_ok,
        "FollowOnExit 开关实证齐备(service.go:411、474;store.go:19-20 默认独立运行)"
    );
    assert_eq!(
        p.spawn_flags,
        SpawnFlags::empty(),
        "刻意不干预窗口,保留原版行为(instance.go:125-126)"
    );
    assert!(
        p.ready_probe.is_none(),
        "就绪=互斥体在场因子,现形状装不下(判据自 process.mutex 推导)"
    );
}

#[test]
fn capability_fields_are_honest() {
    let s = spec();
    assert!(
        s.has_main_window,
        "主对话框是唯一交互面(module.go:9-11 纯托管决策)"
    );
    assert!(
        !s.has_stdout_log,
        "GUI 子系统,stdout 无消费面(hanxi StdoutPipe 仅 frpc/piik)"
    );
    assert!(
        s.config_dir.is_empty(),
        "设置在版本目录 ini 内,无 %APPDATA% 型第二入口"
    );
    assert_eq!(s.repo_url, "https://github.com/pbatard/rufus");
    assert!(
        s.shortcut_name.is_empty(),
        "hanxi 无 CreateDesktopShortcut(rufus.ts:7 明注缺席)"
    );
    assert_eq!(
        s.idle_policy,
        IdlePolicy::Never,
        "空闲退出语义不成立(service.go:39-40)"
    );
    assert!(!s.idle_requires_window_closed);
    assert!(
        !s.radar_opt_out,
        "hanxi 实现 extapi.UpdateChecker(module.go:101-106)"
    );
    assert_eq!(s.update.radar, RadarPolicy::StableOnly);
    assert!(s.update.strip_suffixes.is_empty());
    assert!(s.radar_eligible() && s.has_version_list());
    assert!(
        !s.data_dir_shared_with_upstream,
        "托管实例自锚目录;外部副本配置从不触碰(config.go:34)"
    );
    assert!(
        s.uninstall_advisory.contains("rufus.ini"),
        "卸载附注逐字取 rufus.ts:48-49"
    );
    assert!(
        s.quit_advisory.contains("半成品"),
        "写盘风险必须先说(instance.go:172-174、rufus.ts:100-101)"
    );
    // quirks 三位齐、三伪位空
    use bg_artifact::spec::Quirks;
    assert!(s.quirks.contains(Quirks::ELEVATE));
    assert!(s.quirks.contains(Quirks::SINGLE_INSTANCE_GLOBAL));
    assert!(s.quirks.contains(Quirks::EXTERNAL_INSTANCES));
    assert!(!s.quirks.contains(Quirks::DATA_RELOCATE));
    assert!(!s.quirks.contains(Quirks::HIDDEN_DEFAULT));
    assert!(!s.quirks.contains(Quirks::NO_KILL_ON_EXIT));
}

// ─────────────────────────────────────────────────────────────────────────
// 4. 提权档:声明运行期事实,能力位不冒充已接线
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn elevation_is_runtime_quirk_and_never_promised() {
    let s = spec();
    // 运行期 ELEVATE 已置(上一条测试)+ 安装期 requires_elevation=false(通道测试),
    // 这里钉的是**话术**:任何动作的任何一档都不许承诺"百工替你提权"。
    // 判据:装配根今天对 bg_win32::elevate 零消费(2026-12-06 grep run_elevated/
    // is_elevated 产品侧零命中)⇒ 承诺即假入口(档案 #32),只许"指引"。
    let forbidden = ["已为你提权", "自动重启为管理员", "将替你提权", "一键提权"];
    for a in &s.actions {
        for (state, text) in &a.title_for {
            for word in forbidden {
                assert!(
                    !text.contains(word),
                    "动作 {} 的 {state} 档出现提权承诺词「{word}」: {text}",
                    a.id
                );
            }
            assert!(
                !a.id.contains("elevat") && !a.id.contains("restart_as"),
                "在册动作面出现了提权类动作 id {},而装配根还没有消费点——不许提前挂",
                a.id
            );
        }
    }
    // stopped 档必须把管理员前置说出口(hanxi service.go:422 超时话术、
    // close_windows.go:58 的 740 话术同词根「管理员」)。
    let ow = s.actions.iter().find(|a| a.id == "open_window").unwrap();
    assert!(
        ow.phrase_for("stopped").contains("管理员"),
        "启动档丢了提权指引"
    );
    // 方言契约投影逐字复核:wired=false + guide_only + 指引话术含「管理员」。
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        let m = bg_modules::rufus::Rufus::default();
        use bg_modules::trait_::Module;
        let v = m
            .rpc("elevate.contract", serde_json::json!({}))
            .await
            .unwrap();
        assert_eq!(v["wired"], false, "装配根零消费点,不许标已接线");
        assert_eq!(v["user_path"], "guide_only");
        assert!(v["guidance"].as_str().unwrap().contains("管理员"));
        assert_eq!(v["manifest"], "requireAdministrator");
    });
}

// ─────────────────────────────────────────────────────────────────────────
// 5. 第二实例话术不冒充成功
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn second_instance_never_masquerades_as_success() {
    let s = spec();
    let ow = s.actions.iter().find(|a| a.id == "open_window").unwrap();
    // starting 档:上游正在启动时再拉会撞单实例锁弹错误框(service.go:396-397),
    // 这一档只许"稍候",不许出现"已启动/已唤起/成功"任何完成态字样。
    let starting = ow.phrase_for("starting");
    assert_eq!(starting, "启动中…", "starting 档逐字取 rufus.ts:76");
    for lie in ["已启动", "已唤起", "成功", "已打开"] {
        assert!(!starting.contains(lie), "starting 档冒充完成: {starting}");
    }
    // 兜底档(未列状态命中不了 title_for)必须回落到"不自证成功"的判据句:
    // WindowAppears 的 phrase = 「已投递(等待目标窗出现确认)」——窗没出现就不是成功。
    assert_eq!(
        ow.phrase_for("whatever_unlisted"),
        "已投递(等待目标窗出现确认)",
        "漏列状态回落到判据兜底句,不许空串也不许说成已唤起"
    );
    // running/external 两档只说"唤起",不许出现"重新启动/再拉一次"的暗示——
    // 那条路在 rufus 上弹的是错误框(instance.go:148-153 明文禁改判据)。
    for state in ["running", "external"] {
        let t = ow.phrase_for(state);
        assert!(
            !t.contains("重新") && !t.contains("再拉"),
            "唤窗档暗示二次拉起: {t}"
        );
    }
    // 方言判据表把根因说死:messenger forbidden + 第二实例弹模态错误框。
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        use bg_modules::trait_::Module;
        let m = bg_modules::rufus::Rufus::default();
        let v = m
            .rpc("window.focus.policy", serde_json::json!({}))
            .await
            .unwrap();
        assert_eq!(v["mode"], "pid_direct");
        assert_eq!(v["messenger"], "forbidden");
        let beh = v["second_instance_behavior"].as_str().unwrap();
        // 判据看它怎么**定性**:必须说"弹错误框后退出"(instance.go:150 rufus.c 实证)。
        // "静默"只许出现在否定式("不是静默…")里——把静默当行为定性就是 openidea 型
        // 的说法,在 rufus 上是谎报(它弹 MB_SYSTEMMODAL,要用户手点)。
        assert!(
            beh.contains("弹") && beh.contains("错误框"),
            "第二实例行为没把错误框说出口: {beh}"
        );
        let stripped = beh.replace("不是静默", "");
        assert!(!stripped.contains("静默"), "把静默当行为定性即谎报: {beh}");
    });
}

// ─────────────────────────────────────────────────────────────────────────
// 6. 动作表结构与 terminate 声明合规(为 terminate_action.rs 的在册扫描闸预备)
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
        "hanxi 无该 RPC,声明即假入口"
    );
    assert!(
        !ids.contains(&"open_config_dir"),
        "config_dir 空,能力字段不许重复表达"
    );
    // 导入档:SyncReceipt 且 running/external 两档都给出"先退出"前置(service.go:328-331)
    let im = spec()
        .actions
        .iter()
        .find(|a| a.id == "import_local")
        .unwrap();
    assert_eq!(im.proof_class, ProofClass::SyncReceipt);
    // 作用面与能力位随装配根落地一起改口(2026-12-06,D52 批 B):
    // - scope = Module:版本是导入的**产出**不是宾语;挂 Version 时"百工什么都没装"这一档
    //   根本没有版本行可点,而那正是导入的唯一用处(airsnip 同日同判,理由留档在其 spec)。
    // - served = Wired:引擎件 `bg_app::importctl` + dispatch 臂 `bootstrap::hosted_action`
    //   的 `"import_local"` 已进 HEAD;判据 = 装配根有真 handler 才许标。
    // 运行中/外部实例仍要先退出 —— 那条守卫在 importctl 里,不靠作用面表达(下面两档话术仍钉)。
    assert_eq!(im.scope, ActionScope::Module);
    assert_eq!(
        im.served,
        ActionSupport::Wired,
        "装配根 import handler 已落地(bootstrap.rs \"import_local\" 臂)"
    );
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
}

#[test]
fn terminate_declaration_passes_the_registry_scan_gates() {
    // 逐条对齐 crates/bg-modules/tests/terminate_action.rs 的闸,使主会话把 rufus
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
        "terminate_flow 引擎面已接线(bootstrap.rs:576-578)"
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
        // rufus has_window_channel=true(has_main_window),先礼后兵必须是真话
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
// 7. 注册面与方言投影
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn registered_in_catalog_with_hanxi_identity() {
    let reg = bg_modules::registry::Registry::from_inventory();
    assert!(reg.get("rufus").is_some(), "rufus 未进注册表");
    let entry = reg
        .catalog()
        .into_iter()
        .find(|e| e.id == "rufus")
        .expect("catalog 条目");
    assert_eq!(entry.name_cn, "Rufus 启动盘"); // hanxi module.go:59 Nav Title
    assert!(!entry.hidden); // catalog.go:474-487 无 D6 隐藏裁决
    assert_eq!(entry.category, "system"); // catalog.go:478 + navigation.ts:207 + module.go:59 三证
                                          // D32 口径:catalog.go:477 原句裁到首个「：」
    assert_eq!(entry.description, "托管 USB 启动盘制作工具 Rufus");
}

#[test]
fn dialect_rpc_projects_spec_contract_not_hardcode() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        use bg_modules::rufus::Rufus;
        use bg_modules::trait_::Module;
        let m = Rufus::default();
        // 空闲位必须从 spec 投影(方言再抄一份字面量=第二来源,flclash 同律)
        let idle = m.rpc("idle.policy", serde_json::json!({})).await.unwrap();
        assert_eq!(idle["idle_policy"], "Never");
        assert_eq!(idle["idle_quit"], "semantics_not_applicable");
        // 完整性投影:pe magic 闸开、族判据含原名版、缺口如实挂账
        let it = m
            .rpc("install.integrity", serde_json::json!({}))
            .await
            .unwrap();
        assert_eq!(it["pe_magic_gate"], true);
        let pf = m
            .rpc("process.family", serde_json::json!({}))
            .await
            .unwrap();
        assert_eq!(pf["managed_name"], "rufus.exe");
        assert!(
            pf["engine_gap"].as_str().unwrap().contains("单名"),
            "族匹配缺口不许藏"
        );
        // 受控 ini:幂等种子、已存在不改写、范围只限托管目录
        let ini = m
            .rpc("portable.ini.policy", serde_json::json!({}))
            .await
            .unwrap();
        assert_eq!(ini["write_when"], "only_if_absent");
        assert_eq!(ini["rewrite_if_exists"], false);
        assert_eq!(ini["scope"], "managed_version_dirs_only");
        assert!(ini["seed_content"]
            .as_str()
            .unwrap()
            .contains("UpdateCheckInterval = -1"));
        // 未知动词宁拒不假
        assert!(m
            .rpc("open_config_dir", serde_json::json!({}))
            .await
            .is_err());
        assert!(m.rpc("install_now", serde_json::json!({})).await.is_err());
    });
}
