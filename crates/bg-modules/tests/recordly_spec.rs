//! recordly 的 spec/方言**离线判据闸** —— 零网络、零进程、零写盘(除 OS 临时区外,
//! 本文件连临时区都不碰:资产矩阵是 2026-12-07 API 读取的冻结读数,住在 `facts.rs`)。
//!
//! **为什么不依赖注册表**:`pub mod recordly;` 由主会话代加(lib.rs 在禁改清单),
//! 本闸用 `#[path]` 把 `spec.rs`/`facts.rs` 直接编进测试 crate,并配 `registry`
//! 别名模块解 `crate::registry::CatalogEntry`(piik_spec.rs 同法)。注册行落地后
//! 可以换成 `use bg_modules::recordly::{facts, spec};`,判据一字不改。
//!
//! **红线自查(任务书第 4 条)**:每条判据都钉一个可观察事实且能抓反例——
//! 改坏 `silent_args`/通道取值/env 键/动作表/话术必含件,对应测试当场变红;
//! 拦路石(裸名 pick、Channels 未接线)按**今天的引擎行为**钉死,引擎补上
//! NSIS 裸名档那天这些判据会变红,逼着 spec 与汇报同步更新(不是永久绿)。
#![allow(dead_code)] // facts.rs 若干常量是给装配根/后续波用的,今天没消费点不等于死码

use bg_artifact::fetch::{self, Asset, Release};
use bg_artifact::spec::{
    ActionScope, ActionSupport, AssetRule, IdlePolicy, InstallChannel, InstalledProof, Messenger,
    NsisUninstall, ProcessRule, ProofClass, Quirks, RadarPolicy, Residue, Source, SpawnFlags, Spec,
    ToolAction,
};

mod registry {
    // spec.rs 里的 `crate::registry::CatalogEntry` 在测试 crate 里落到这里
    pub use bg_modules::registry::{group_key, group_title, CatalogEntry, KindTag};
}
use registry::{group_key, group_title, CatalogEntry, KindTag};

#[path = "../src/recordly/facts.rs"]
mod facts;
#[path = "../src/recordly/spec.rs"]
mod spec;

fn s() -> &'static Spec {
    &spec::SPEC
}

fn action(id: &str) -> &'static ToolAction {
    s().actions
        .iter()
        .find(|a| a.id == id)
        .unwrap_or_else(|| panic!("recordly 的声明面缺动作 {id}"))
}

/// v2.0.0-beta.3 的**真实资产矩阵**(facts 冻结的 18 枚名字;exe 行带 API 原样
/// sha256,其余行带同形制的合成强摘要 —— 2026-12-07 实测全部资产 digest 在场,
/// 这里只在摘要**存在性**上取真,值本身除 exe 行外不进入任何判据)。
fn matrix_assets() -> Vec<Asset> {
    facts::MEASURED_ASSET_MATRIX
        .iter()
        .map(|n| {
            let syn = "f".repeat(64);
            let sha = if *n == facts::INSTALLER_ASSET_MEASURED {
                Some(facts::MEASURED_EXE_SHA256_V2BETA3)
            } else {
                Some(syn.as_str())
            };
            facts::measured_asset(n, sha)
        })
        .collect()
}

fn release_row(tag: &str, pre: bool, assets: Vec<Asset>) -> Release {
    Release {
        version: tag.trim_start_matches('v').to_string(),
        tag: tag.to_string(),
        pre_release: pre,
        published_at: Some("2026-12-01T06:33:49Z".into()),
        assets,
        notes: None,
    }
}

// ─────────────────────────────────────────────────────────────────────────
// 1. 目录册身份:描述逐字对照 catalog.go:465,裁剪口径可复算
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn catalog_identity_follows_registry_trim_rule() {
    let e: &CatalogEntry = &spec::ENTRY;
    assert_eq!(e.id, "recordly");
    // 展示名两证同值:catalog.go:464 Name / module.go:42 Info().Name(Nav Title
    // 「Recordly 录屏」module.go:60 是导航面另一档,不参与裁决)。
    assert_eq!(e.name_cn, "Recordly");
    assert_eq!(e.category, "media"); // catalog.go:467
    assert!(!e.hidden); // catalog.go:463-475 无 D6 隐藏裁决
    assert_eq!(e.kind, KindTag::Hosted);
    // **按「：」裁剪口径,裁**:catalog.go:465 原句取到最先出现的「：」为止,
    // 其后的子功能列举整段丢弃(registry.rs:29-32 唯一成文口径;句内无括号,
    // 不存在「尾部括号附注丢不丢」的第二问)。
    assert_eq!(e.description, "托管开源录屏工具 Recordly");
    let cut = facts::CATALOG_DESCRIPTION_RAW
        .find(['。', '；', '：'])
        .expect("原句含裁剪位");
    assert_eq!(&facts::CATALOG_DESCRIPTION_RAW[..cut], e.description);
    // media 组落点在 registry GROUP_META 六组之内(加一家不用改组表)。
    assert_eq!(group_key("media"), "media");
    assert_eq!(group_title("media"), "媒体影音");
}

// ─────────────────────────────────────────────────────────────────────────
// 2. 渠道 × 资产形制配对:首家 NSIS 的双字面量必须同时成立
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn nsis_asset_rule_and_nsis_channel_are_paired() {
    // 引擎字段注立过的配对(`AssetRule::Nsis 配 InstallChannel::Nsis(recordly)`),
    // 本家必须字面兑现:变体配对漂一头,通道臂/解包臂就会拿错执行语义。
    // 2026-12-07 起资产位换同族的**裸名档** `NsisBareName`(通道位仍是 Nsis,配对关系不变:
    // 两档都是"NSIS 安装器",差的是挑包纪律,不是执行语义)。
    assert!(matches!(s().asset, AssetRule::NsisBareName { .. }));
    let ch = match &s().install_channel {
        InstallChannel::Nsis(ch) => ch,
        other => panic!("recordly 的通道必须是 Nsis,得 {other:?}"),
    };
    assert_eq!(ch.silent_args, facts::SILENT_ARGS_SHAPE);
    assert_eq!(ch.proof, InstalledProof::DirAnchor); // 已装真相从不读注册表
    assert_eq!(ch.guard_display_name, "Recordly"); // 卫兵红线必须做
    assert!(ch.single_version_dir); // oneClick ⇒ 覆盖式单目录(hanxi manager.go:30-33)
    assert_eq!(ch.uninstall, NsisUninstall::DirOnly); // 不跑 Uninstall.exe
    assert!(ch.strip_shortcuts); // 装后清理防绕过启停
    assert!(!ch.requires_elevation); // HKCU per-user;装配根对 true 直接拒装
    assert!(ch.hosts_process); // JobObject 启停是本页核心
    assert_eq!(ch.residue, Residue::DirKeepsRegistry); // 与 DirOnly 配套的原配档
}

#[test]
fn silent_argv_is_the_engine_verified_shape_not_a_common_guess() {
    // 逐字对 hanxi `nsis_windows.go:52` 拼出的命令行与 bg-win32 的两枚常量
    // (SILENT_FLAG "/S" nsis.rs:31 + DIR_PREFIX "/D=" nsis.rs:33):
    // 装配根 install_nsis 拿「"/S" + 空格 + "/D="」比对 spec 声明,不符即拒装。
    assert_eq!(s().install_channel.label(), "NSIS 安装器");
    let declared = match &s().install_channel {
        InstallChannel::Nsis(c) => c.silent_args.clone(),
        _ => unreachable!(),
    };
    let engine_shape = format!("/S {dir}", dir = "/D=");
    assert_eq!(declared.trim(), engine_shape);
    // hanxi 原始命令行形制:安装器路径带引号、`/D=` 值**不带**引号、且恒末位
    // (nsis_windows.go:35-37 两条反直觉硬约束;用"常见写法"给目录加引号即红)。
    assert_eq!(
        facts::HANXI_RAW_CMDLINE_FORM,
        "\"<installer>\" /S /D=<targetDir>"
    );
    assert!(
        !facts::HANXI_RAW_CMDLINE_FORM.contains("<targetDir>\""),
        "/D= 的值一旦带尾引号,NSIS 会把引号算进目录名"
    );
}

// ─────────────────────────────────────────────────────────────────────────
// 3. 裸名拦路石:按今天引擎行为钉死(引擎变 = 判据变红逼更新,不是假绿)
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn bare_asset_name_defeats_pick_but_not_the_glob() {
    let a = &s().asset;
    let assets = matrix_assets();
    // ① glob 层:无星号 = 大小写不敏感全等,只命中 exe 本体;同名 blockmap、
    //    windows/mac zip、dmg、AppImage、yml、清单 17 枚全部选不中。
    assert!(bg_artifact::spec::glob_match(
        a.pattern(),
        "recordly-windows-x64.exe"
    ));
    for other in facts::MEASURED_ASSET_MATRIX {
        let hit = bg_artifact::spec::glob_match(a.pattern(), other);
        assert_eq!(
            hit,
            *other == facts::INSTALLER_ASSET_MEASURED,
            "glob 选错 {other}"
        );
    }
    // ② **已办结(2026-12-07 主会话)**:本家从 `Nsis` 换到同族的裸名档 `NsisBareName`,
    //    远程链不再恒回 None。这条断言原来是拦路石的证明(恒 `is_none()`),现在按新事实翻档:
    //    兜底必须命中裸名安装器,而**命中的那枚名字里确实没有版本段**(靠兜底不是靠巧合)。
    let hit = a
        .pick(&assets, "2.0.0")
        .expect("裸名档的第二遍该按纯 glob 兜中安装器本体");
    assert_eq!(hit.name, facts::INSTALLER_ASSET_MEASURED);
    assert!(
        !hit.name.contains("2.0.0"),
        "挑中的名字里没有版本段:这一条就是「为什么需要第二遍」的实证"
    );
    assert_eq!(
        a.pick(&assets, "v2.0.0-beta.3").map(|x| x.name.as_str()),
        Some(facts::INSTALLER_ASSET_MEASURED),
        "beta 行的安装器同样裸名 ⇒ 两通道都靠第二遍"
    );
    // ③ 对偶(反向):把本家 pattern 塞回**默认档** `Nsis`,同一矩阵必须仍然挑不中 ⇒
    //    证明放宽只发生在新档上,默认档零差(挡住的从来是"版本必须在名里"那道门)。
    let strict = AssetRule::Nsis {
        pattern: facts::INSTALLER_ASSET_MEASURED.into(),
    };
    assert!(
        strict.pick(&assets, "2.0.0").is_none(),
        "默认档不许被连带放宽"
    );
    // ④ 边界:pattern 里带通配符就不许兜底(否则 beta/异架构安装器会被选成稳定版)
    let loose = AssetRule::NsisBareName {
        pattern: "Recordly-*.exe".to_string(),
    };
    assert!(
        loose.pick(&assets, "9.9.9").is_none(),
        "带 `*` 的 NSIS pattern 走了兜底第二遍:这一档会把预发布名选成稳定版"
    );
}

// ─────────────────────────────────────────────────────────────────────────
// 4. 列表闸:dual-channel 存活 + 无摘要出局(hanxi 口径)
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn beta_rows_stay_in_list_and_digestless_rows_drop() {
    let assets = matrix_assets();
    let stable = release_row("v1.4.0", false, assets.clone());
    let beta = release_row("v2.0.0-beta.3", true, assets.clone());
    // tag_glob **必须留 None**:填了它,列表层只留非预发布行
    // (bg-artifact/src/spec.rs tag_glob 注 + fetch::list_verdict:flag 行先出局),
    // 目录册「双通道版本管理」当场死掉一半 —— 这一条钉的就是这个取值不许翻。
    assert!(s().tag_glob.is_none(), "填 tag_glob 会杀光 beta 通道");
    assert_eq!(
        fetch::list_verdict(s(), &stable),
        fetch::GateVerdict::Listed
    );
    assert_eq!(fetch::list_verdict(s(), &beta), fetch::GateVerdict::Listed);
    // require_official_digest=true(hanxi「无摘要不入列表」档):
    let bare_row = release_row(
        "v9.9.9",
        false,
        vec![facts::measured_asset("Recordly-windows-x64.exe", None)],
    );
    assert_eq!(
        fetch::list_verdict(s(), &bare_row),
        fetch::GateVerdict::Digest
    );
    // 反例自查:若有人把 tag_glob 填成任何值,稳定行之外的 beta 立刻出局——
    // 证明上面 beta Listed 不是引擎漏闸,是本家取值正确。
    let mut tightened = s().clone();
    tightened.tag_glob = Some("v*".into());
    assert_eq!(
        fetch::list_verdict(&tightened, &beta),
        fetch::GateVerdict::Prerelease
    );
}

#[test]
fn source_is_github_single_not_channels_and_radar_is_stable_only() {
    // Source::Channels 在 fetch 层明写「未接线(暂无模块使用)」(fetch.rs:298-305),
    // 填它版本表当场取不到列表;openidea 同形先例也是单源 + 列表全量。
    assert!(matches!(
        &s().source,
        Source::Github { owner, name }
            if owner == facts::REPO_OWNER && name == facts::REPO_NAME
    ));
    assert!(!s().radar_opt_out); // hanxi 实现了 UpdateChecker(module.go:103-108)
    assert_eq!(s().update.radar, RadarPolicy::StableOnly); // check_update.go:20-21
    assert!(s().min_version.is_none()); // 全模块无下限闸(实测 grep 零命中)
                                        // 列表闸只剩摘要这一道在启(has_list_gate=true 且 tag_glob/min_version 都空)。
    assert!(s().has_list_gate() && s().require_official_digest);
    // 实测账与雷达头的耦合:稳定头 v1.4.0 必须过本家 tag 形状闸。
    assert!(facts::tag_is_hosted_shape(facts::MEASURED_STABLE_HEAD));
    assert!(facts::tag_is_hosted_shape(facts::MEASURED_LATEST_ANY));
}

// ─────────────────────────────────────────────────────────────────────────
// 5. 进程面:注入、窗、宽限、detached、spawn 旗,一格不许漂
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn managed_launch_injects_the_upstream_official_switch_and_only_that() {
    let p: &ProcessRule = &s().process;
    assert_eq!(
        p.env,
        vec![("RECORDLY_DISABLE_AUTO_UPDATES".to_string(), "1".to_string())],
        "托管启动只注入这一枚;漏键=版本升级走回上游自更,多键=替上游发明开关"
    );
    assert!(
        p.args.is_empty(),
        "无参拉起是唯一启动语义(instance.go:127-129)"
    );
    assert_eq!(p.exe, facts::EXE_NAME);
}

#[test]
fn window_surface_uses_process_not_chromium_class_or_mutex() {
    let p = &s().process;
    assert!(p.window_class.is_none() && p.window_title_like.is_none());
    assert!(p.mutex.is_none()); // Electron 锁按 userData 派生,无固定命名 mutex
    assert!(matches!(p.messenger, Some(Messenger::SecondInstance)));
    // 序列化面上不得出现 Chromium 通用类名(按它寻窗=误伤用户浏览器窗,#148)。
    let wire = serde_json::to_string(s()).expect("spec 必须可序列化");
    assert!(!wire.contains("Chrome_WidgetWin_1"), "类名字面量漏进声明面");
    assert!(wire.contains("SecondInstance"), "信使档必须显式在场");
}

#[test]
fn quit_grace_and_detachment_are_recordly_values_not_family_defaults() {
    let p = &s().process;
    assert_eq!(p.grace_ms, Some(3_000), "3000 是实证档,默认 2000 即漂");
    assert_eq!(p.quit_signal, bg_artifact::spec::QuitSignal::WindowClose);
    assert!(
        p.detached_ok,
        "followOnExit 默认 false=独立运行(hanxi store.go:22)"
    );
    assert_eq!(p.settle_timeout_ms, None, "无 stdin 面,收口位不属于本家");
    assert_eq!(
        p.spawn_flags,
        SpawnFlags::empty(),
        "GUI 子系统零窗口干预(零 fork 承诺)"
    );
    assert!(
        p.ready_probe.is_none(),
        "就绪因子是窗,ReadyProbe 装不下(不许假填双因子)"
    );
    assert!(s().has_main_window && !s().has_stdout_log);
}

#[test]
fn idle_is_threshold_with_window_exemption_and_external_untouched() {
    assert_eq!(
        s().idle_policy,
        IdlePolicy::After(300),
        "hanxi service.go:36 是 5 分钟,字面值钉死"
    );
    assert!(
        s().idle_requires_window_closed,
        "HUD/主窗在场=可能在录,绝不闲退"
    );
    assert!(s().quirks.contains(Quirks::EXTERNAL_INSTANCES));
    assert!(
        !s().quirks.contains(Quirks::SINGLE_INSTANCE_GLOBAL),
        "无互斥体可探测"
    );
    assert!(
        !s().quirks.contains(Quirks::ELEVATE),
        "HKCU 安装,无运行期提权面"
    );
    assert!(!s().quirks.contains(Quirks::DATA_RELOCATE), "数据不改道");
}

// ─────────────────────────────────────────────────────────────────────────
// 6. 动作表:集合逐字、served/scope/proof 一格一格钉,话术过在册闸
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn action_table_is_the_declared_seven_no_more_no_less() {
    let mut ids: Vec<&str> = s().actions.iter().map(|a| a.id.as_str()).collect();
    ids.sort_unstable();
    assert_eq!(
        ids,
        [
            "create_shortcut",
            "import_local",
            "open_config_dir",
            "open_dir",
            "open_repo",
            "open_window",
            "terminate_external",
        ],
        "动作面增删必须同步汇报:每一条都有 hanxi RPC 出处与装配根臂(见 spec 注)"
    );
    for a in &s().actions {
        assert_eq!(a.served, ActionSupport::Wired, "{} 的接线事实变了吗", a.id);
        assert_eq!(a.scope, ActionScope::Module, "{} 宾语不是版本", a.id);
    }
    assert_eq!(action("open_window").proof_class, ProofClass::WindowAppears);
    assert_eq!(
        action("terminate_external").proof_class,
        ProofClass::SyncReceipt
    );
    assert_eq!(action("import_local").proof_class, ProofClass::SyncReceipt);
    assert_eq!(
        action("create_shortcut").proof_class,
        ProofClass::SyncReceipt
    );
    for id in ["open_dir", "open_config_dir", "open_repo"] {
        assert_eq!(
            action(id).proof_class,
            ProofClass::Unprovable,
            "{id} 无外部事实可对账"
        );
    }
}

#[test]
fn terminate_external_phrases_pass_the_has_window_gates() {
    // 逐条对齐 bg-modules/tests/terminate_action.rs 与 bg-app ui_navigation 的闸
    // (本家有窗通道 ⇒ 先礼后兵是真话;"没有窗口可投/当场强杀"在它有窗场是谎话)。
    let a = action("terminate_external");
    assert_eq!(a.label, "结束外部实例");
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
        assert!(ext.contains(need), "external 档缺必含件「{need}」: {ext}");
    }
    for lie in [
        "没有窗口可投",
        "当场强杀",
        "成功",
        "已杀掉",
        "已全部结束",
        "保证结束",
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
            "{state} 档许诺只有在场才成立的确认流程"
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

#[test]
fn open_window_phrases_cover_the_engine_state_vocab() {
    // hanxi OpenWindow 是四档代码实值(starting/external/running/冷启动,
    // models.go:5 的三态注释漏了 starting——CONTROL_ACTIONS 登记了这一口径差)。
    let a = action("open_window");
    for state in ["starting", "running", "external", "stopped", "absent"] {
        assert!(
            a.title_for.iter().any(|(k, _)| k == state),
            "open_window 缺 {state} 档话术"
        );
    }
    let ext = a.phrase_for("external");
    for forbidden in ["已接管", "已终止", "已杀掉"] {
        assert!(!ext.contains(forbidden), "external 档越权话术: {ext}");
    }
    assert!(ext.contains("只唤窗"), "external 档必须说清不接管: {ext}");
    assert!(
        a.phrase_for("starting").contains("稍候"),
        "竞速保护话术缺席"
    );
}

// ─────────────────────────────────────────────────────────────────────────
// 7. 数据面:共享真相、告示、布局双锚
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn shared_user_data_is_declared_and_doors_point_at_it() {
    // 托管/外部副本读同一份 %APPDATA%\Recordly(hanxi manager.go:391-394):
    // 谎报 false = 隐瞒连带后果(与外部安装卫兵话术是同一事实的两侧)。
    assert!(s().data_dir_shared_with_upstream);
    assert_eq!(s().config_dir, "%APPDATA%\\Recordly");
    assert_eq!(s().repo_url, "https://github.com/webadderallorg/Recordly");
    assert_eq!(s().shortcut_name, "Recordly"); // service.go:599 调用点字面量
    let adv = &s().uninstall_advisory;
    assert!(
        adv.contains("配置与录像") && adv.contains("卸载表"),
        "残留告示必须点名两条真实残留"
    );
    assert!(
        adv.contains("不跑系统卸载器") || adv.contains("不跑"),
        "误伤论证的另一侧要说清"
    );
    // quit_advisory 留空 = hanxi 未实现该面(引擎字段注的合法档);哪天补文案必须先补
    // hanxi 侧实证,这条判据让"随手编一句"当场变红。
    assert!(s().quit_advisory.is_empty(), "无实证不编退出告示");
}

#[test]
fn layout_declares_the_two_verified_anchors_only() {
    let l = &s().layout;
    assert_eq!(l.tree_prefix, "recordly_");
    assert_eq!(l.anchor, facts::EXE_NAME);
    assert_eq!(l.fallback, None);
    // 拒装面只有双锚(hanxi layoutCheck:exe + resources/app.asar);
    // 快捷方式/账本文件**不是**闸——事故 #146 纪律:必含件只信上游真实包实测。
    assert_eq!(l.required, vec![facts::ASAR_REL_PATH.to_string()]);
    assert!(
        l.anchor_at_root,
        "NSIS 落位根平铺(layoutCheck 直接 stat 根,从不回看子层)"
    );
}

// ─────────────────────────────────────────────────────────────────────────
// 8. 上游实测账自洽(冻结读数的算术闭合;改表必须重新取证)
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn measured_upstream_rows_are_arithmetically_closed() {
    assert_eq!(
        facts::MEASURED_STABLE_COUNT + facts::MEASURED_PRERELEASE_COUNT,
        facts::MEASURED_RELEASES_TOTAL,
        "stable + beta 必须等于全量(hanxi 缓存恒存全量、通道层裁剪,remote.go:138)"
    );
    assert_eq!(
        facts::MEASURED_RELEASES_TOTAL - facts::MEASURED_EXE_COVERAGE,
        facts::MEASURED_MISSING_EXE.len(),
        "缺 exe 的两条残发布(v1.2.0 只剩 blockmap、v1.0.0 零资产)"
    );
    assert_eq!(
        facts::MEASURED_EXE_WITH_DIGEST,
        facts::MEASURED_EXE_COVERAGE,
        "实测 49 枚同名 exe 全带 sha256(hanxi「46/46 覆盖」口径今日复核成立)"
    );
    assert!(facts::MEASURED_ASSET_MATRIX.contains(&facts::INSTALLER_ASSET_MEASURED));
    assert!(facts::MEASURED_ASSET_MATRIX.contains(&facts::SUMS_ASSET));
    // hanxi 常量与实测名只差首字母大小写(匹配两侧都大小写不敏感)。
    assert_eq!(
        facts::INSTALLER_ASSET_HANXI.to_lowercase(),
        facts::INSTALLER_ASSET_MEASURED.to_lowercase()
    );
    // v2.0  beta 线新增的 windows 便携 zip 是**形制漂移**登记,不影响本链选型:
    for tag in facts::MEASURED_WINDOWS_ZIP_TAGS {
        assert!(tag.contains("-beta."), "windows zip 只在 beta 线:{tag}");
    }
    // 摘要样本值 = API 原样剥前缀形(64 位小写 hex)。
    let sha = facts::MEASURED_EXE_SHA256_V2BETA3;
    assert_eq!(sha.len(), 64);
    assert!(sha.bytes().all(|b| b.is_ascii_hexdigit()));
}

/// 许可口径必须把**上游文本**与**hanxi 的集成决策注**分开写（2026-12-07 二次取证）。
/// 一手：`raw.githubusercontent.com/webadderallorg/Recordly/main/LICENSE.md` = 34,020 B、
/// 逐字 GNU AGPL-3.0、全文 grep 不到一个 "Recordly" ⇒ 上游**没有**品牌/署名附加条款；
/// 「附加条款」一说只出现在 hanxi `module.go:5-7`/`:58` 的注释里。
/// 这条钉的是档案 #28 那一族（把旧仓的"模块描述"当"实现事实"）：改回旧口径 ⇒ 当场红。
#[test]
fn license_note_keeps_upstream_text_and_hanxi_claim_apart() {
    let note = facts::LICENSE_NOTE;
    assert!(note.contains("AGPL-3.0"), "许可档位必须点名：{note}");
    assert!(
        note.contains("无品牌/署名附加条款"),
        "上游实测结论必须在场（不许只留 hanxi 的说法）：{note}"
    );
    assert!(
        note.contains("hanxi") && note.contains("未在上游文本中找到"),
        "「附加条款」必须归到 hanxi 的注，并说明上游文本里没有：{note}"
    );
    // 反例形状：老口径把附加条款直接算在上游头上
    assert!(
        !note.contains("AGPL-3.0 + 品牌/署名附加条款"),
        "旧口径回潮（把 hanxi 的说法当上游事实）：{note}"
    );
    // 自我约束那半句不许漂（结论不变，只是理由归位）
    assert!(
        note.contains("不内嵌") && note.contains("图标永不入库"),
        "纯托管约束必须还在：{note}"
    );
}
