//! flclash spec 纯逻辑闸:资产名匹配/版本闸/摘要降级/目录前缀与锚点/进程判据。
//! fixture 全部取自 T-D 取证报告实证资产名(hanxi version/remote.go:46-49 判据原文),
//! 不联网、不跑真下载、不起进程。

use bg_artifact::fetch::Asset;
use bg_artifact::releaseinfo::{digest_grade, release_digest_grade, DigestGrade};
use bg_artifact::spec::{
    AssetRule, IdlePolicy, InstalledProof, ProofClass, QuitSignal, RadarPolicy, Residue, SpawnFlags,
};
use bg_modules::flclash::spec;

/// 资产行构造器(字段形照 bg-artifact fetch::Asset;digest = GitHub API 原样串)。
fn asset(name: &str, digest: Option<&str>) -> Asset {
    Asset {
        name: name.into(),
        url: format!("https://api.github.com/.../{name}"),
        browser: Some(format!(
            "https://github.com/chen08209/FlClash/releases/download/x/{name}"
        )),
        size: Some(58_000_000),
        digest: digest.map(str::to_string),
    }
}

/// 引擎 `fetch::parse_releases_body` 的版本提取口径:tag 去前导 v(原 tag 另存
/// `Release::tag`,此处 fixture 复现归一化值,故符号引用不钉行号)。
fn version_of_tag(tag: &str) -> String {
    tag.trim_start_matches('v').to_string()
}

#[test]
fn pick_selects_only_windows_amd64_zip() {
    // 实证形态:同 Release 并挂 android/ios/linux/macos/arm64/setup.exe 等,
    // 后缀闸只认 windows-amd64.zip(报告 §1;v0.8.96 行)。
    let assets = vec![
        asset("FlClash-0.8.96-android-arm64.apk", None),
        asset("FlClash-0.8.96-windows-amd64.zip", Some("sha256:aaa1")),
        asset("FlClash-0.8.96-windows-arm64.zip", Some("sha256:bbb2")),
        asset("FlClash-0.8.96-linux-amd64.deb", None),
        asset("FlClash-0.8.96-setup.exe", Some("sha256:ccc3")),
        asset("SHA256SUMS", None),
    ];
    let got = spec()
        .asset
        .pick(&assets, &version_of_tag("v0.8.96"))
        .expect("实证主资产必须可选中");
    assert_eq!(got.name, "FlClash-0.8.96-windows-amd64.zip");
}

#[test]
fn pick_enforces_tag_version_in_asset_name() {
    // 「tag 去 v 后与资产版本全等」闸的包含向表达(hanxi remote.go:175-184):
    // 列表版本来自 tag,资产名不含该版本 = 不选 —— 通道错位/改名史不静默下错包。
    let assets = vec![asset("FlClash-0.8.96-windows-amd64.zip", None)];
    assert!(spec()
        .asset
        .pick(&assets, &version_of_tag("v0.8.96"))
        .is_some());
    assert!(
        spec()
            .asset
            .pick(&assets, &version_of_tag("v0.8.97"))
            .is_none(),
        "tag=0.8.97 而资产只有 0.8.96:全等闸剔除"
    );
    assert!(spec().asset.pick(&assets, "9.9.9").is_none());
}

#[test]
fn pick_boundary_noise_gap_is_pinned() {
    // 已知表达缺口(spec.rs TODO(引擎子任务),已转主会话排队;SpecCapabilities 回执 2026-12-04):
    // hanxi 锚定正则
    // `^flclash-([0-9]+(\.[0-9]+)+)-windows-amd64\.zip$` 会剔除 `0.8.96beta` 这类
    // 非纯数字版本段(hanxi remote.go:49 + plainVersionRe remote.go:51-52);
    // 现有 glob+contains 判据则会**放行**它。本测试钉住现状,引擎补 anchored_version
    // 后须翻转为 none —— 防止缺口被遗忘。
    let assets = vec![asset("FlClash-0.8.96beta-windows-amd64.zip", None)];
    let chosen = spec().asset.pick(&assets, "0.8.96");
    assert!(
        chosen.is_some(),
        "现状:contains 判据放行边界噪声名(TODO 翻转点)"
    );
    // 实测上游从未产出此类资产名(报告 §1 资产形态唯一性),误放行为零。
}

#[test]
fn digest_missing_downgrades_not_drops() {
    // 摘要覆盖缺口:v0.8.85 起 GitHub 才全量携带 digest,更早资产无
    // (hanxi remote.go:156-160;报告 §8.1 点名 hanxi 硬过滤是双刃剑)。
    // 百工判据:无摘要 release 仍以 digest_kind=none 进表可装(下载层 None=不核),
    // **不得**照抄 hanxi「进列表必有官方摘要」闸门把历史版本静默剔成空表。
    let old = vec![asset("FlClash-0.8.84-windows-amd64.zip", None)];
    let new = vec![asset(
        "FlClash-0.8.85-windows-amd64.zip",
        Some("sha256:abc"),
    )];
    assert_eq!(release_digest_grade(&old), DigestGrade::None);
    assert_eq!(release_digest_grade(&new), DigestGrade::Official);
    assert_eq!(digest_grade(Some("sha256:abc")), DigestGrade::Official);
    // 两档都可选中(列表可见性不被摘要闸剥夺)
    assert!(spec().asset.pick(&old, "0.8.84").is_some());
    assert!(spec().asset.pick(&new, "0.8.85").is_some());
}

#[test]
fn layout_prefix_and_anchor() {
    // 目录形状 flclash_<version> 与导入兜底 flclash_imported-<tag> 同前缀
    // (hanxi manager.go:26-30,372);前缀串照 openidea「含分隔符」约定(tree_prefix "openidea_")。
    assert_eq!(spec().layout.tree_prefix, "flclash_");
    assert!("flclash_0.8.96".starts_with(&spec().layout.tree_prefix));
    assert!("flclash_imported-3f2a1b9c8d7e".starts_with(&spec().layout.tree_prefix));
    // 锚点 exe 居版本目录根部,无包装目录回退(hanxi manager.go:23,301-313:遇包装直接拒装)
    assert_eq!(spec().layout.anchor, "FlClash.exe");
    assert_eq!(spec().layout.fallback, None);
    // 必居根位=true:hanxi checkLayout 只 stat 根、从不回看子目录(manager.go:304-313),
    // 包装目录里的合法 exe 也拒 —— anchor_at_root 位的实证出处即 flclash,且本位压制 fallback
    assert!(spec().layout.anchor_at_root);
    // 必含件清单留空:hanxi checkLayout 只 stat 根部 FlClash.exe(manager.go:301-313),
    // 对 dll/data/ 零拒装判据 —— 事故 #146 纪律:没实测过的项不钉(spec.rs Layout::required 注)
    assert!(spec().layout.required.is_empty());
}

#[test]
fn process_rules_forbid_messenger_and_args() {
    let p = &spec().process;
    assert_eq!(p.exe, "FlClash.exe");
    assert!(p.args.is_empty(), "生产恒无参(hanxi instance.go:127)");
    // 唤窗禁走信使/类名:三条歧路在 spec 层面全 None,执行面只剩 focus_for_pid 直唤
    assert!(
        p.messenger.is_none(),
        "信使路径刻意不接入(hanxi messenger.go:13-16)"
    );
    assert!(
        p.window_class.is_none(),
        "Flutter 类名不可预测(hanxi instance.go:99-101)"
    );
    assert!(
        p.window_title_like.is_none(),
        "不按标题寻窗(hanxi service.go:395-448 三分叉全按 PID)"
    );
    assert!(
        p.mutex.is_none(),
        "单实例是文件锁,无互斥体(hanxi messenger.go:5-12)"
    );
    assert!(
        p.data_relocate.is_none(),
        "数据与上游完全共享,不改道(hanxi service.go:33-42)"
    );
}

#[test]
fn process_stop_slots_honest() {
    // ProcessRule 契约轮七位:flclash 逐位按 hanxi 实证表态(纠正早期稿"无就绪面/恒随宿主"
    // 两处误判 —— 两者源码都在,见下方各自出处)
    let p = &spec().process;
    // 家族基准档的原始出处即 flclash(instance.go:95、160-179 按 PID 投 WM_CLOSE)
    assert_eq!(p.quit_signal, QuitSignal::WindowClose);
    // 宽限 None = 吃引擎默认 2s(bg_process::guard::GRACEFUL_QUIT_MS,档位出处
    // instance.go:27-29);方言侧无双常数 —— 基准源本人不重复自己
    assert_eq!(p.grace_ms, None);
    assert!(
        p.env.is_empty(),
        "flclash 包内 Env 零命中(grep 实测;全仓注入实证在 piik/recordly/ddnsgo/dbx)"
    );
    // **有就绪面,单因子=进程在场**:`flclash/service.go:434` WaitReady(readyTimeout)
    // (:30 = 20s),`instance/instance.go:206-208` 原注「就绪(进程出现)」——
    // 没有端口因子(FlClash 监听 7890 但 hanxi 从不拨测),所以 require_port 必须是 false
    let probe = p.ready_probe.clone().expect("flclash 有 WaitReady 面");
    assert_eq!(probe.process_name, "FlClash.exe");
    assert!(
        !probe.require_port,
        "单因子档:谎称双因子=给 GUI 工具编一个端口判据"
    );
    assert_eq!((probe.poll_ms, probe.timeout_ms), (150, 20_000));
    // 「进程活着」在双因子型里不算就绪(piik 纪律),但 flclash 本就以进程在场为就绪:
    // require_port=false 时 satisfied 只认进程因子,这条差异必须由数据说话
    assert!(probe.satisfied(true, false) && !probe.satisfied(false, true));
    assert_eq!(p.settle_timeout_ms, None, "无监督协程收口需求(piik 专属面)");
    // **detached_ok = true**:flclash 有完整的"随 Hanxi 退出"开关链
    // (service.go:431 Detached:!GetFollowOnExit、:489 联动、:521-538 读写口、
    // instance.go:50-51、:128 SetAllowKillOnClose)—— false 会抹掉机主可见的产品事实
    assert!(
        p.detached_ok,
        "上游有 FollowOnExit 开关,必须授权 Detached 档"
    );
    assert_eq!(
        p.spawn_flags,
        SpawnFlags::default(),
        "不设窗口旗(零 fork 承诺)"
    );
}

#[test]
fn capability_fields_are_honest() {
    let s = spec();
    // 有自有主窗口(订阅配置在窗内,module.go:15-16);无 stdout 日志面(hanxi 未实现,GUI 子系统)
    assert!(s.has_main_window);
    assert!(!s.has_stdout_log);
    // 配置目录实证 = PE 拼接 com.follow\clash,**不是** %APPDATA%\FlClash(hanxi service.go:33-35)
    assert_eq!(s.config_dir, "%APPDATA%\\com.follow\\clash");
    assert_eq!(s.repo_url, "https://github.com/chen08209/FlClash");
    assert_eq!(s.shortcut_name, "FlClash");
    // 通道语义走标签枚举访问器(InstallChannel 契约轮 2026-12-04):解包便携、管得住进程、
    // 装不提权、残留只删目录(hanxi manager.go:23,264-270;UAC 零命中,报告 §4)
    assert_eq!(s.install_channel.label(), "解包便携");
    assert_eq!(s.install_channel.proof(), InstalledProof::DirAnchor);
    assert!(s.install_channel.hosts_process());
    assert!(!s.install_channel.requires_elevation());
    assert_eq!(s.install_channel.residue(), Residue::DirOnly);
    assert!(s.install_channel.package_identity().is_none());
    // idle 契约位显式 Never(hanxi service.go:116-119 恒不退,不吃默认值赌运气)
    assert_eq!(s.idle_policy, IdlePolicy::Never);
    assert!(!s.idle_requires_window_closed);
    // v0.8.85 digest 覆盖缺口是"降级展示"不是"下限出局"(spec.rs min_version 注)
    assert_eq!(s.min_version, None);
    // 实现了 extapi.UpdateChecker(module.go:95-100 → check_update.go:25-52)→ 必须进雷达;
    // 两条轴同时成立才算数:有版本面(非 Source::None)**且**未退订 ⇒ radar_eligible。
    // 下限闸未设(min_version None)⇒ below_min_version 恒 false(任何版都能进表)
    assert!(!s.radar_opt_out);
    assert_eq!(s.update.radar, RadarPolicy::StableOnly);
    assert!(s.radar_eligible() && s.has_version_list());
    assert!(!s.below_min_version("0.0.1"));
    // 数据与上游**完全共享**=%APPDATA%\com.follow\clash 同一份 + 同一把文件锁
    // (service.go:33-35、39-40),谎报 false 会同时骗过接管告示与 EXTERNAL_INSTANCES 甄别
    assert!(s.data_dir_shared_with_upstream);
    // 卸载附注逐字取前端 flclash.ts:44-45 的工具侧半句(配置不受影响、后续版本继续共用)
    assert!(
        s.uninstall_advisory.contains("代理配置不受影响"),
        "卸载话术丢了实证半边: {:?}",
        s.uninstall_advisory
    );
    // 退出告示留空:hanxi flclash 未实现 QuitAdvisory(实现者只有 piik/dbx/gonavi 三家),
    // 停代理断流量这条事实由 status 面的既有文案承载,不在 spec 里替 hanxi 编话
    assert!(s.quit_advisory.is_empty());
    // 动作表只留命令动词,与顶层能力字段(open_config_dir 类重复钮)不再双份入口
    // (SpecCapabilities 回执 2026-12-04;T-A 按能力渲染判据)。
    // 2026-12-04 D23 追加的 `terminate_external` 不在这条纪律的射程内:它不是"hanxi 有过的
    // 动词入口",而是"本模块允许挂引擎级强杀钮"的声明面(判据见 spec.rs 那条注),
    // 它的摆位也不在通用工具条(单源 `bg_app::host_view::action_slot` → `SLOT_TERMINATE`)。
    let mut ids: Vec<&str> = s.actions.iter().map(|a| a.id.as_str()).collect();
    ids.sort_unstable();
    let n = ids.len();
    ids.dedup();
    assert_eq!(ids.len(), n, "action id 重复");
    assert!(s.actions.iter().all(|a| !a.label.is_empty()));
    assert_eq!(ids, vec!["import_local", "terminate_external"]);
    assert!(
        !ids.contains(&"open_config_dir"),
        "能力字段重复表达 = 双份入口事故"
    );
    // 送达判据:导入由百工同步执行并落账(service.go:336-344 返回 (info,error)、
    // manager.go:369-427 版本条目即回执),**不许**退化到默认的"无法确认送达"
    let import = s.actions.iter().find(|a| a.id == "import_local").unwrap();
    assert_eq!(import.proof_class, ProofClass::SyncReceipt);
    assert!(
        !import.phrase_for("running").contains("无法确认"),
        "有回执却自称无判据"
    );
    // 无判据的默认方向仍然必须是"如实承认",否则新模块漏填就等于谎报
    assert_eq!(
        ProofClass::default().phrase(),
        "已投递(无法确认送达)",
        "漏填的钮必须落在保守一侧(UI-AIRSNIP.md:76 同口径)"
    );
}

#[test]
fn pattern_glob_is_case_insensitive_shape() {
    // 上游资产名首字母大写,引擎 glob 大小写不敏感(bg-artifact spec.rs glob_match)
    assert!(matches!(
        spec().asset,
        AssetRule::PortableZip { ref pattern } if pattern == "flclash-*-windows-amd64.zip"
    ));
    let assets = vec![asset("FlClash-0.8.96-Windows-AMD64.ZIP", None)];
    assert!(spec().asset.pick(&assets, "0.8.96").is_some());
}

#[test]
fn registered_in_catalog() {
    let reg = bg_modules::registry::Registry::from_inventory();
    assert!(reg.get("flclash").is_some(), "flclash 未进注册表");
    let entry = reg
        .catalog()
        .into_iter()
        .find(|e| e.id == "flclash")
        .expect("catalog 条目");
    assert_eq!(entry.name_cn, "FlClash 代理");
    assert!(!entry.hidden);
    assert_eq!(entry.category, "network");
}

#[test]
fn dialect_rpc_projects_spec_contract_not_hardcode() {
    // 方言的 idle/uninstall 判据必须来自 spec 契约位(SpecCapabilities 契约轮落地后,
    // 双份来源=事故);同时钉住未知方法拒绝,防止装配根把动词打错时静默成功。
    use bg_modules::flclash::FlClash;
    use bg_modules::trait_::Module;
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        let m = FlClash::default();
        let idle = m.rpc("idle.policy", serde_json::json!({})).await.unwrap();
        assert_eq!(idle["idle_policy"], "Never");
        assert_eq!(idle["idle_quit"], "forbidden");
        let un = m
            .rpc("uninstall.policy", serde_json::json!({}))
            .await
            .unwrap();
        assert_eq!(un["residue"], "DirOnly");
        assert_eq!(un["purge_scope"], "version_dir_only");
        assert_eq!(un["channel_label"], "解包便携");
        assert_eq!(un["config_dir"], spec().config_dir.as_str());
        let quit = m.rpc("quit.params", serde_json::json!({})).await.unwrap();
        // grace_ms 投影 spec 的 None(引擎默认档,单源在 bg_process::guard::GRACEFUL_QUIT_MS)
        assert!(quit["grace_ms"].is_null());
        assert_eq!(quit["engine_default_grace_ms"], 2000);
        assert_eq!(quit["quit_signal"], "WindowClose");
        assert!(m
            .rpc("open_config_dir", serde_json::json!({}))
            .await
            .is_err());
    });
}
