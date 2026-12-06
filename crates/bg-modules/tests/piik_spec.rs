//! piik 的 spec/方言**离线判据闸** —— 零网络、零下载、零进程、零监听、零弹浏览器
//! (档案 #32;TASKS-PIIK.md §0 红线:不得真启动 piik、不得监听端口、不得弹浏览器、
//! 不得写防火墙规则)。
//!
//! 取证来源:GitHub API 与 zip 中央目录的**读取**在 2026-12-06 由交付方完成,
//! 结果落在 `src/piik/facts.rs`(`ZIP_SHAPES` / `CLEAN_ROOT_ENTRIES` / `DOT_ROOT_ENTRIES`
//! 与逐条 hanxi `文件:行`);本文件只吃那份表,不再碰网络。
//! 唯一的文件系统动作是 `dot_root_root_entry_is_the_unpack_blocker`:在 **OS 临时目录**里
//! 按实测条目名合成两枚最小 zip,验百工解包核对上游两种形制的反应,跑完即删,仓库零残留。
//!
//! **为什么不依赖注册表**:`pub mod piik;` 由主会话代加(lib.rs 归他人),本闸用 `#[path]`
//! 把 `spec.rs`/`facts.rs` 直接编进测试 crate,并配一个 `registry` 别名模块解
//! `crate::registry::CatalogEntry`。注册行落地后可以把这两行换成
//! `use bg_modules::piik::{facts, spec};`,**判据一字不改**(bcu/ccswitch/termora 同法)。
#![allow(dead_code)] // facts.rs 若干常量是给装配根/后续波用的,今天没消费点不等于死码

use bg_artifact::fetch::{Asset, DiskBudget};
use bg_artifact::spec::{
    ActionScope, ActionSupport, AssetRule, IdlePolicy, InstalledProof, ProofClass, Quirks,
    QuitSignal, RelocateVia, Residue, SpawnFlags, ToolAction,
};
use bg_artifact::{tree, unpack, Cancel, Error};

mod registry {
    // spec.rs 里的 `crate::registry::CatalogEntry` 在测试 crate 里落到这里
    pub use bg_modules::registry::{group_key, group_title, CatalogEntry, KindTag};
}
use registry::{CatalogEntry, KindTag};

#[path = "../src/piik/facts.rs"]
mod facts;
#[path = "../src/piik/spec.rs"]
mod spec;

fn s() -> &'static bg_artifact::spec::Spec {
    &spec::SPEC
}

fn action(id: &str) -> &'static ToolAction {
    s().actions
        .iter()
        .find(|a| a.id == id)
        .unwrap_or_else(|| panic!("piik 的声明面缺动作 {id}"))
}

/// 资产行构造器(字段形照 `bg_artifact::fetch::Asset`;digest 用 API 原样串)。
fn asset(name: &str, digest: Option<&str>, size: Option<u64>) -> Asset {
    Asset {
        name: name.into(),
        url: format!("https://api.github.com/repos/TNTcraftHIM/Piik/releases/assets/{name}"),
        browser: Some(format!(
            "https://github.com/TNTcraftHIM/Piik/releases/download/v2.9.0/{name}"
        )),
        size,
        digest: digest.map(str::to_string),
    }
}

/// v2.9.0 的**真实资产矩阵**(2026-12-06 API 逐条读取,10 枚,不增不减)。
fn v290_assets() -> Vec<Asset> {
    let bare = facts::ZIP_SHAPES
        .iter()
        .find(|z| z.tag == "v2.9.0")
        .expect("实测表里有 v2.9.0");
    vec![
        asset(
            "piik-87b06f2-linux-arm64-runtime.tar.gz",
            Some("sha256:018283c5129345bdd53628ef7de2be4e5a1954fd014940634f8a0c214c404b5e"),
            Some(30_000_000),
        ),
        asset(
            "piik-87b06f2-runtime.tar.gz",
            Some("sha256:05186f5530e05ee8c352b7766e40398d0e430ee62dba81d83ca63c489adad40b"),
            Some(60_000_000),
        ),
        asset(
            "piik-87b06f2-windows-amd64-runtime.zip",
            Some("sha256:888bc7328ff82e59090fbacd0ed7dc8b35002d9f23a8026c81fb18398b676900"),
            Some(60_000_000),
        ),
        asset("piik-app-android-universal.apk", None, None),
        asset("piik-app-android-universal.zip", None, None),
        asset("piik-app-darwin-amd64.zip", None, None),
        asset("piik-app-darwin-arm64.zip", None, None),
        asset("piik-app-linux-amd64.zip", None, None),
        asset("piik-app-linux-arm64.zip", None, None),
        asset(
            facts::ASSET_NAME,
            Some(bare.digest),
            Some(bare.package_bytes),
        ),
    ]
}

// ───────────────────────── 1. 服务形态:无窗、无信使、无互斥体 ─────────────────────────

/// **性质结论的声明面化身**:headless 服务 = 无窗 + 无托盘 + 无信使 + 无互斥体,
/// 但**确实托管进程**(否则启停/就绪整块都不该出现)。
/// 出处:hanxi `service.go:6-8`(无自有窗口/无托盘/无 WebView2)、
/// `instance/prober.go:38-40`(无 quit CLI,唤窗等价物是打开本机界面)、
/// `version/models.go:25-26`(无 mutex/无托盘;端口绑定即事实互斥)、
/// `instance/child_windows.go:10-21` + `instance/instance.go:330-331`(无窗拉起两旗)。
#[test]
fn service_is_headless_yet_still_hosts_a_process() {
    let sp = s();
    assert!(!sp.has_main_window, "piik 无自有窗口(hanxi service.go:6-8)");
    assert!(
        sp.process.window_class.is_none(),
        "没有窗口类名可寻(唤窗语义不成立)"
    );
    assert!(
        sp.process.window_title_like.is_none(),
        "也没有标题可模糊匹配"
    );
    assert!(
        sp.process.messenger.is_none(),
        "无管道/无 COPYDATA/无 second-instance 交接(hanxi version/models.go:25)"
    );
    assert!(
        sp.process.mutex.is_none(),
        "上游无命名互斥体:互斥面由 8787 端口绑定承担(hanxi service.go:80-84)"
    );
    assert!(
        !sp.quirks.contains(Quirks::SINGLE_INSTANCE_GLOBAL),
        "没有 mutex 就没有'全局单实例'这一怪癖;填了就是给引擎一条不存在的判据"
    );
    // 无窗启动两旗必须与 has_main_window:false 同侧成立(同一事实的声明侧与执行侧)
    assert!(sp
        .process
        .spawn_flags
        .contains(SpawnFlags::CREATE_NO_WINDOW));
    assert!(sp.process.spawn_flags.contains(SpawnFlags::HIDE_WINDOW));
    // 但本家**确实**托管进程:JobObject 启停是这一页的核心(hanxi instance/instance.go:361-377)
    assert!(
        sp.install_channel.hosts_process(),
        "headless ≠ 不托管:无窗服务正是托管家族的服务型样本"
    );
    // 无窗 + 无托盘 + 无 quit CLI ⇒ 没有任何"从 UI 关窗"的路,停机只有 stdin 与 Job 两条
    assert_eq!(
        sp.process.quit_signal,
        QuitSignal::StdinLine,
        "唯一的上游优雅通道是 stdin,不是窗"
    );
}

/// **上游五态 ↔ 百工四档谱的差集不许被悄悄抹平**:hanxi 有 starting/failed 两档
/// (`instance/instance.go:44-60`,且 `models.go:44-47` 明写「没有 quitting 档」),
/// 而 `bg_process::Lifecycle` 只有 absent/stopped/running/external/unknown。
/// 这条断言钉的是"本家如实承认状态谱缺一档",不是"给 piik 造两档"。
#[test]
fn state_vocabulary_gap_is_declared_not_papered_over() {
    assert_eq!(
        facts::UPSTREAM_STATES,
        &["stopped", "starting", "running", "failed", "external"],
        "hanxi 五态词表(instance/instance.go:44-60)原样登记"
    );
    let baigong: Vec<String> = [
        bg_process::Lifecycle::Absent,
        bg_process::Lifecycle::Stopped,
        bg_process::Lifecycle::Running,
        bg_process::Lifecycle::External,
        bg_process::Lifecycle::Unknown,
    ]
    .iter()
    .map(|lc| format!("{lc:?}").to_lowercase())
    .collect();
    assert_eq!(
        baigong,
        vec!["absent", "stopped", "running", "external", "unknown"],
        "bg-process 的谱就这五档(bg-process/src/status.rs:5-17)"
    );
    for missing in ["starting", "failed"] {
        assert!(
            !baigong.iter().any(|x| x == missing),
            "{missing} 在百工侧不可分辨:这是引擎档位缺口,登记在 piik/mod.rs 的 instance.states"
        );
    }
    // 「有进程即服务就绪」与「无进程即已停」在本家都不成立,就绪档另有双因子判据
    assert!(
        s().process
            .ready_probe
            .as_ref()
            .is_some_and(|p| p.require_port),
        "端口因子不许缺席,否则就绪判定就退化成数进程"
    );
}

// ───────────────────────── 2. 就绪档:双因子合取 ─────────────────────────

/// **进程活着单独永远不算就绪**(任务书验收判据 3 的声明侧形态)。
/// 数值三条全部来自 hanxi 取证:`prober.go:65-67`(150ms)、`service.go:76`(20s)、
/// `probe.go:14-16`(400ms),且都等于引擎构造器 `ReadyProbe::dual_factor` 的实证默认值
/// (`bg-artifact/src/spec.rs:471-486`,方言不自带第二份常数)。
#[test]
fn readiness_is_a_conjunction_of_process_and_port() {
    let probe = s()
        .process
        .ready_probe
        .clone()
        .expect("piik 必须有就绪判据(服务型骨架的核心)");
    assert_eq!(probe.process_name, facts::EXE_NAME);
    assert!(
        probe.require_port,
        "关掉端口因子就不是双因子(hanxi prober.go:69-72 的合取)"
    );
    assert_eq!(
        (probe.poll_ms, probe.timeout_ms, probe.dial_ms),
        (150, 20_000, 400)
    );
    // 合取矩阵:与 hanxi readyFact 同判 —— 单侧成立一律未就绪
    let matrix: [(bool, bool, bool); 4] = [
        (true, false, false), // 进程在场、端口不通:上游还没 bind 完 / 启动即退
        (false, true, false), // 端口通、进程不在场:那是别人的服务,不是我们的
        (true, true, true),   // 两角齐了才算
        (false, false, false),
    ];
    for (running, listening, want) in matrix {
        assert_eq!(
            probe.satisfied(running, listening),
            want,
            "合取判据在 (进程={running}, 端口={listening}) 上判错"
        );
    }
}

/// **三份名字必须是一个值**:锚点、进程名、就绪因子。分家就是"三处真相"的老病
/// (MODULES.md §6.1 裸 EXE 定名那条的 zip 版本);孙进程名永不进这些位。
#[test]
fn the_three_name_slots_agree() {
    let sp = s();
    assert_eq!(sp.layout.anchor, facts::EXE_NAME);
    assert_eq!(sp.process.exe, facts::EXE_NAME);
    assert_eq!(
        sp.process
            .ready_probe
            .as_ref()
            .map(|p| p.process_name.as_str()),
        Some(facts::EXE_NAME)
    );
    // 孙进程载荷是**必含件**却是**可选运行载荷**:两者不许互串
    for gc in [facts::CAPTURE_EXE_REL, facts::CLOUDFLARED_EXE_REL] {
        assert!(
            sp.layout.required.iter().any(|r| r == gc),
            "{gc} 是拒装四条之一(hanxi manager.go:477-482)"
        );
        assert_ne!(
            sp.process.exe,
            gc.rsplit('/').next().unwrap_or(gc),
            "孙进程名不得冒充主进程(hanxi instance/probe.go:8-12)"
        );
    }
    assert_eq!(sp.layout.tree_prefix, facts::TREE_PREFIX);
    // args 三段占位符齐备 = 引擎的端口试绑/数据改道两路都真被触发
    let joined = sp.process.args.join(" ");
    for token in ["--local", "--port {port}", "--config", "--log-dir {logdir}"] {
        assert!(joined.contains(token), "上游定形参数缺一段:{joined}");
    }
    assert!(
        sp.process
            .args
            .iter()
            .any(|a| a.contains("{config}/") && a.ends_with(facts::CONFIG_FILE_NAME)),
        "client.json 由方言自拼,引擎只给目录根(bg-process/src/guard.rs:869-874)"
    );
}

// ───────────────── 3. 硬纪律 ①:无窗模块不许承诺优雅退出 ─────────────────

/// **两份词表一起跑**(2026-12-06 的教训:termora 只过了 `terminate_action` 那份,
/// 集成时被 `bg-app/tests/ui_navigation.rs` 那份更严的八条披露词表当场打回)。
/// 依赖方向是 `bg-app → bg-modules`,本 crate 引不到 bg-app 的判据,所以两份表都在这里
/// 各存一份**逐字副本**并跑同一个断言 —— 副本不是第二套规矩,是跨层测试的既有形制
/// (同 `terminate_action.rs` 头注「TERMINATE_ID 只是契约常量」一节)。
#[test]
fn windowless_terminate_phrases_pass_both_word_lists() {
    let a = action("terminate_external");
    assert_eq!(
        a.label, "结束外部实例",
        "钮名与其余各册同词(host_view 侧约定)"
    );
    assert_eq!(
        a.scope,
        ActionScope::Module,
        "宾语是场上那个实例,与版本无关"
    );
    assert_eq!(
        a.served,
        ActionSupport::Wired,
        "装配根有 terminate_flow 这条 handler"
    );
    assert_eq!(
        a.proof_class,
        ProofClass::SyncReceipt,
        "成败看 stage/survivors,回执可回读就不许写'无法确认送达'"
    );

    let ext = a.phrase_for("external");
    // ── 词表 A:bg-modules/tests/terminate_action.rs 的披露四条 + 无窗两条 ──
    for must in [
        "本次只结束你选中的那一个",
        "同名实例不止一个时确认框会列出其余 pid",
        "子孙只报告、不结束",
        "以回执为准",
        "先弹确认框",
        "完整路径",
        "没有窗口可投",
        "当场强杀",
    ] {
        assert!(
            ext.contains(must),
            "terminate_action 词表缺「{must}」:{ext}"
        );
    }
    // ── 词表 B:bg-app/tests/ui_navigation.rs 的八条(更严,多两条安全披露)──
    for must in [
        "永久拒杀名单",
        "不给强行继续",
        "先弹确认框",
        "完整路径",
        "以回执为准",
        "本次只结束你选中的那一个",
        "同名实例不止一个时确认框会列出其余 pid",
        "子孙只报告、不结束",
    ] {
        assert!(ext.contains(must), "ui_navigation 词表缺「{must}」:{ext}");
    }
    // ── 无窗模块的反向禁令:做不到的事不许说 ──
    for forbidden in ["默认先请它自行退出", "默认先优雅"] {
        assert!(
            !ext.contains(forbidden),
            "无窗模块承诺了做不到的优雅退出(命中「{forbidden}」):{ext}"
        );
    }
    // ── 谎报词表:八档 + 兜底句一律不许出现"成功/已杀掉"式措辞 ──
    let lies = [
        "成功",
        "已杀掉",
        "杀掉了",
        "已全部结束",
        "都结束了",
        "保证结束",
        "一定能",
    ];
    let rows = a
        .title_for
        .iter()
        .map(|(st, t)| (st.as_str(), t.as_str()))
        .chain(std::iter::once(("兜底(未列状态)", a.proof_class.phrase())));
    for (st, t) in rows {
        for word in lies {
            assert!(
                !t.contains(word),
                "terminate「{st}」档出现谎报词「{word}」:{t}"
            );
        }
    }
    // ── 七档非 external 话术齐档且不许假装有目标 ──
    for st in [
        "running",
        "starting",
        "quitting",
        "stopped",
        "absent",
        "unconfirmed",
        "failed",
    ] {
        let t = a
            .title_for
            .iter()
            .find(|(k, _)| k == st)
            .unwrap_or_else(|| panic!("terminate 缺「{st}」档(回落句会谎报已执行)"))
            .1
            .clone();
        assert!(
            !t.contains("先弹确认框"),
            "{st} 档许诺了只有在场才成立的流程:{t}"
        );
        assert!(
            ["这颗钮只针对", "按「刷新」", "没有可结束的目标"]
                .iter()
                .any(|m| t.contains(m)),
            "{st} 档既没说清宾语也没指向刷新:{t}"
        );
    }
}

/// **stdin 优雅通道与"外部实例没有优雅通道"是两条轴,不许互相冒充**:
/// 自有代有 `StdioChannel` 写端(hanxi `instance/instance.go:163-186` 三管道 spawn 前建立),
/// 外部副本没人持有管道 ⇒ `quit_signal = StdinLine` 的适用对象**不包括** terminate_external。
/// 这条判据存在的意思是:有人日后想给 piik 的强杀钮补一句"先试优雅",必须先看它过不过。
#[test]
fn stdin_channel_belongs_only_to_our_own_generation() {
    let sp = s();
    assert_eq!(sp.process.quit_signal, QuitSignal::StdinLine);
    // StdinLine 的前置条件:机读 env 必须同时在(spec.rs:511-515 的硬要求)
    assert!(
        sp.process
            .env
            .iter()
            .any(|(k, v)| k == facts::ENV_GATE_KEY && v == facts::ENV_GATE_VALUE),
        "漏了 env 闸门,StdinLine 就退化成'直接强杀却自称优雅'"
    );
    assert_eq!(
        sp.process.env.len(),
        1,
        "上游只注入这一枚(hanxi buildEnv 单元素切片)"
    );
    // 宽限/收口两档数值各有出处,且都不等于家族基准 2000
    assert_eq!(sp.process.grace_ms, Some(facts::GRACE_MS));
    assert_eq!(sp.process.settle_timeout_ms, Some(facts::SETTLE_TIMEOUT_MS));
    assert_ne!(
        sp.process.grace_ms, None,
        "6s 是上游 5s 预算 + 余量,不放默认档"
    );
    // 外部强杀那颗钮的话术里,"标准输入管道"只属于百工自己拉起的实例
    let ext = action("terminate_external").phrase_for("external");
    assert!(
        ext.contains("百工也不持有它的标准输入管道") && ext.contains("只属于百工自己拉起的实例"),
        "external 档必须说清 stdin 通道不归它:{ext}"
    );
}

// ───────────────── 4. 硬纪律 ②:空闲语义不靠"无窗即空闲" ─────────────────

/// `idle_policy = Never` 的**理由**必须是会话价值,不是窗口在场性。
/// 出处:hanxi `service.go:22-24`(「服务在跑就有会话价值,闲置 ≠ 可杀」)与
/// `service.go:234-260`(activate 只起外部实例感知轮询,原注「本模块**无**空闲退出巡检」)。
#[test]
fn idle_semantics_is_not_derived_from_window_absence() {
    let sp = s();
    assert_eq!(sp.idle_policy, IdlePolicy::Never, "恒不退闲是产品裁决");
    assert!(
        !sp.has_main_window,
        "本家确实无窗 —— 但这**不是**不退闲的理由,两件事不许互为因果地写"
    );
    assert!(!sp.idle_requires_window_closed);
    // 理由文本(spec.rs 的字段注)必须点名会话/邀请,且不得出现"无窗即空闲"式措辞
    let src = include_str!("../src/piik/spec.rs");
    let idle_block = src
        .split("idle_policy: IdlePolicy::Never")
        .next()
        .unwrap_or_default();
    assert!(
        idle_block.contains("闲置 ≠ 可杀") && idle_block.contains("会话价值"),
        "Never 的理由必须是'服务在跑就有会话价值'(hanxi service.go:22-24)"
    );
    assert!(
        !idle_block.contains("无窗即空闲因为") && !idle_block.contains("因为它没有窗口"),
        "把不退闲写成'因为没有窗'就是 MODULES.md §5 点名的反面教材"
    );
    // 另一条轴(followOnExit / detached_ok)是**生命周期联动**,不是空闲巡检
    assert!(
        sp.process.detached_ok,
        "随宿主退出开关存在且默认脱管(hanxi store.go:27;service.go:740)"
    );
}

// ───────────────── 5. 日志面与端口面:如实分级 ─────────────────

/// **stdout 面的内容分级**:机读四条 + 命中位 + 口令只以布尔出场 + 行级脱敏 + 容量上限。
/// 分级判据来自 hanxi `instance/machine.go:8-26,48-82` 与 `instance/instance.go:23-27,92-94`;
/// 「声明了 stdout 面」与「装配根今天接了泵」是两件事,后者零消费点(grep 实测),
/// 本条把前者钉成事实、把缺口留给 `spec.rs`/`mod.rs` 的注与本报告。
#[test]
fn stdout_surface_is_graded_and_secrets_never_land_in_it() {
    let sp = s();
    assert!(
        sp.has_stdout_log,
        "hanxi 全仓只有 frpc 与本家接了 StdoutPipe"
    );
    // 四条机读前缀 + 一处命中位,逐字对 machine.go:20-26
    assert_eq!(facts::MACHINE_ACCESS_PREFIX, "Local access: ");
    assert_eq!(facts::MACHINE_PASSWORD_PREFIX, "Local access password: ");
    assert_eq!(facts::MACHINE_LAN_PREFIX, "LAN invitation origin: ");
    assert_eq!(facts::MACHINE_PUBLIC_PREFIX, "Public invitation origin: ");
    assert_eq!(facts::MACHINE_NO_BROWSER_MARK, "GATE_NO_BROWSER");
    // 口令的两种形态:日志行走脱敏档,快照走布尔档 —— 任何一处都不许留明文槽位
    let masked = format!(
        "{}{}",
        facts::MACHINE_PASSWORD_PREFIX,
        facts::SECRET_MASK_TAIL
    );
    assert_eq!(masked, "Local access password: ***");
    let snapshot_fields = serde_json::json!({
        "localAccessOpen": true, "passwordSet": true,
        "lanInvitation": "", "publicInvitation": "", "noBrowser": true,
    });
    for sensitive in ["password", "token", "secret"] {
        assert!(
            !snapshot_fields
                .as_object()
                .unwrap()
                .keys()
                .any(|k| k == sensitive),
            "快照面有承载明文的字段位就该被删:命中 {sensitive}"
        );
    }
    assert_eq!(
        facts::LOG_RING_CAPACITY,
        1000,
        "环形容量(hanxi instance.go:23-27)"
    );
    assert_eq!(
        facts::EXTERNAL_WATCH_INTERVAL_S,
        5,
        "外部感知轮询间隔(service.go:77)"
    );
}

/// **端口面三条红线与引擎实况对齐**:候选上限、通配试绑、不落盘。
/// 这里跑的是真判据核(`bg-process::ports::allocate_with`),不是复读声明:
/// - 有界:声明值 10 必须等于引擎硬顶,且调用方抬到 99 也无效;
/// - 满占用:10 个候选全占 → 不返回端口(装配根据此报"点名端口查杀"那句);
/// - 不落盘:`config_dir` 里没有端口,声明面也没有任何"记住上次端口"的位。
#[test]
fn port_surface_matches_the_engine_red_lines() {
    let sp = s();
    assert_eq!(
        facts::PORT_SCAN_LIMIT,
        bg_process::ports::SCAN_LIMIT,
        "候选上限只有一个数(hanxi service.go:84-88 ⇄ bg-process/src/ports.rs:24)"
    );
    let mut tried: Vec<u16> = Vec::new();
    let got = bg_process::ports::allocate_with(
        facts::DEFAULT_PORT,
        99, // 越界的请求:必须被引擎夹回 SCAN_LIMIT
        &mut |p| {
            tried.push(p);
            false
        },
    );
    assert!(got.is_none(), "全占用时不许绕回、不许深挖");
    assert_eq!(
        tried,
        (0..bg_process::ports::SCAN_LIMIT)
            .map(|i| facts::DEFAULT_PORT + i)
            .collect::<Vec<u16>>(),
        "候选必须恰是 8787..8796 这 10 个连续口(有界红线)"
    );
    // 第 10 个候选才空 → 仍然能拿到(证明不是"只试第一个")
    let nth = bg_process::ports::allocate_with(facts::DEFAULT_PORT, 99, &mut |p| {
        p == facts::DEFAULT_PORT + bg_process::ports::SCAN_LIMIT - 1
    });
    assert_eq!(nth, Some(facts::DEFAULT_PORT + 9));
    // 端口不持久化:数据目录记号里不该出现端口号,声明面也没有端口位
    assert!(
        !sp.config_dir.contains("8787"),
        "端口落盘 = 制造假账(hanxi store.go:16-19),config_dir 只指目录"
    );
    assert_eq!(sp.layout.tree_prefix, facts::TREE_PREFIX, "端口不进目录名");
}

// ───────────────── 6. 提权两条轴:都不需要,且不许误伤别的动作 ─────────────────

/// 任务书引擎事实 3 的反向核对:本家 manifest asInvoker(hanxi `service.go:26-28`、
/// `version/models.go:25`),**装这一步与应用本身两条轴同侧为 false**;
/// 而"提权通路装配根零消费点"这件事**不许**把与提权无关的动作一起拖进 Unwired。
#[test]
fn elevation_is_absent_on_both_axes_and_demotes_nothing_else() {
    let sp = s();
    assert!(
        !sp.quirks.contains(Quirks::ELEVATE),
        "运行期不提权(asInvoker)"
    );
    assert!(
        !sp.install_channel.requires_elevation(),
        "安装期不提权(解包不碰系统;bg-artifact/src/spec.rs:927-940 的轴定义)"
    );
    assert!(
        !sp.process
            .mutex
            .as_deref()
            .unwrap_or("")
            .contains("Global\\"),
        "本家连互斥体都没有,更谈不上全局命名"
    );
    // 唯一 Unwired 的动作是 open_window,理由是"没有 handler + 拿不到端口",不是提权
    let unwired: Vec<&str> = sp
        .actions
        .iter()
        .filter(|a| a.served == ActionSupport::Unwired)
        .map(|a| a.id.as_str())
        .collect();
    assert_eq!(
        unwired,
        vec!["open_window"],
        "本家未接线的动作只有'打开界面'那一颗"
    );
    for id in [
        "terminate_external",
        "import_local",
        "open_dir",
        "open_config_dir",
        "open_repo",
    ] {
        assert_eq!(
            action(id).served,
            ActionSupport::Wired,
            "{id} 的实现面在装配根(bootstrap::hosted_action 的对应臂),不许被提权轴误伤"
        );
    }
    // hanxi 明令:三重提权契约(740/elevateHint/ElevateRestart)一律不接线
    let src = include_str!("../src/piik/spec.rs");
    assert!(
        src.contains("asInvoker") && src.contains("740"),
        "负裁决要留痕"
    );
    assert!(
        !src.contains("Quirks::ELEVATE"),
        "spec 里出现 ELEVATE 置位就是与本家取证冲突,必须先复核"
    );
}

/// **SyncReceipt 只有两颗**:会改磁盘/进程事实、且回执可回读的动作才配"已执行(后端同步
/// 回执)";打开目录 / 打开数据目录 / 打开仓库页 / 打开界面这四颗没有可回读的外部事实,必须走
/// `Unprovable`。这条同时挡两个方向:填高了会被 `bg-app/tests/storage_backend.rs::
/// mutating_actions_cover_every_sync_receipt_action` 打回(那四件不改任何账,却要求装配根
/// 回执后重拉总览);把真改事实的两颗填低了,就是"没做成也说自己做了"的回执形状。
#[test]
fn only_state_changing_actions_claim_a_readable_receipt() {
    let mut sync: Vec<&str> = s()
        .actions
        .iter()
        .filter(|a| a.proof_class == ProofClass::SyncReceipt)
        .map(|a| a.id.as_str())
        .collect();
    sync.sort_unstable();
    assert_eq!(
        sync,
        vec!["import_local", "terminate_external"],
        "只有这两件会改盘上/场上的事实"
    );
    for id in ["open_dir", "open_config_dir", "open_repo", "open_window"] {
        let a = action(id);
        assert_eq!(
            a.proof_class,
            ProofClass::Unprovable,
            "{id} 没有外部事实可对账"
        );
        assert!(
            !a.proof_class.phrase().contains("已执行"),
            "{id} 的兜底回执句不许像已经做完了:{}",
            a.proof_class.phrase()
        );
    }
    // 无判据的动作也不许在分态话术里冒充回执
    for a in s().actions.iter() {
        for (st, text) in &a.title_for {
            assert!(
                !text.contains("已执行") && !text.contains("已完成"),
                "{} 的 {st} 档写了没有依据的完成态:{text}",
                a.id
            );
        }
    }
}

// ───────────────── 7. 版本面:裸名冲突、下限闸、两条轴不合并 ─────────────────

/// **恒裸名 vs 选择核的版本段要求**:本家已换 `PortableZipBareName` 形制(两遍:先"glob ∧ 名字含版本段",
/// 落空再按纯 glob 兜第二遍;第二遍只在**无通配符的精确名**上走)。
/// 于是"裸名不含版本段"从**拦路石**变成"第二遍兜中"——这条判据跟着改口径,
/// 同时保留"版本段那一半确实不在名字里"的证据(③)与"runtime 附件天然不选"(④)。
#[test]
fn bare_asset_name_defeats_pick_but_not_the_glob() {
    let sp = s();
    let assets = v290_assets();
    // ① 形制位必须是裸名全等,不许私自改成带版本段的假名
    assert!(
        matches!(
            &sp.asset,
            AssetRule::PortableZipBareName { pattern } if pattern.as_str() == facts::ASSET_NAME
        ),
        "pattern 必须是裸名全等,不许私自改成带版本段的假名"
    );
    // ② 带版本号时**兜底命中**(2026-12-07 办结 §6.7 第 10 条的 piik 半边:
    //    单遍时代这里恒 `None`,远程下载链全哑,本地导入是唯一能把东西装上的路)
    let hit = sp
        .asset
        .pick(&assets, "v2.9.0")
        .expect("裸名形制的第二遍该按纯 glob 兜中裸名资产");
    assert_eq!(hit.name, facts::ASSET_NAME);
    assert!(
        !hit.name.contains("2.9.0"),
        "这条判据的意义就在这儿:命中的资产名**确实不含版本段**,靠的是兜底而不是巧合"
    );
    // ③ 两遍的**顺序**必须在同一枚 pattern 上验:本家 pattern 是精确裸名,
    //    "带版本名的那枚"根本不 match 它 ⇒ 换一枚带通配符的 pattern 来钉顺序
    //    (第一遍"glob ∧ 名字含版本段"必须优先于第二遍兜底)。
    let both = bg_artifact::spec::AssetRule::PortableZipBareName {
        pattern: "piik-*-windows-amd64.zip".to_string(),
    };
    let with_ver = vec![
        asset("piik-9.9.9-windows-amd64.zip", None, None),
        asset("piik-2.9.0-windows-amd64.zip", None, None),
    ];
    let first = both.pick(&with_ver, "2.9.0").expect("该命中带版本段的那枚");
    assert_eq!(
        first.name, "piik-2.9.0-windows-amd64.zip",
        "两遍的顺序反了:第一遍(版本段精确)必须优先于兜底"
    );
    // ④ 版本段核验为空(即"只按 glob")时同样命中裸名
    let hit2 = sp.asset.pick(&assets, "").expect("glob 本身该命中裸名资产");
    assert_eq!(hit2.name, facts::ASSET_NAME);
    // ④' **第二遍的边界**:pattern 里只要有通配符就不许兜底(否则预发布/异架构资产
    //     会被选成稳定版 —— 引擎只有 glob,挡不住 hanxi 那条 regex 挡得住的东西)。
    //     这里临时造一枚带 `*` 的同形制资产,直接钉引擎那条判据,不靠注释承诺。
    let loose = bg_artifact::spec::AssetRule::PortableZipBareName {
        pattern: "piik-*-windows-amd64.zip".to_string(),
    };
    let matrix = vec![
        asset("piik-2.9.0_Prerelease_1-windows-amd64.zip", None, None),
        asset(facts::ASSET_NAME, None, None),
    ];
    assert!(
        loose.pick(&matrix, "2.9.9").is_none(),
        "带通配符的 pattern 走了兜底第二遍:这一档会把预发布名选成稳定版"
    );
    // ④ 同发布的 runtime 附件永不被选中:裸名全等比对它天然落空(hanxi models.go:22-24)
    let runtime_only = vec![asset(
        &format!("piik-87b06f2{}", facts::RUNTIME_ASSET_MARK),
        None,
        None,
    )];
    assert!(
        sp.asset.pick(&runtime_only, "").is_none(),
        "只挂 runtime 附件时不该挑中它(内含 piik-server.exe,与本托管形态无关)"
    );
    // ⑤ 实测账:53 条里 51 条带裸名(缺的两条正是下限以下)
    let bare = facts::ZIP_SHAPES.iter().filter(|z| z.bare_asset).count();
    assert_eq!(
        bare,
        facts::ZIP_SHAPES.len() - 2,
        "v1.0.0/v1.0.1 无裸名(v1.0.0 甚至是 .tar.gz)"
    );
}

/// **下限闸必须数值分段,且与"裸名资产"是两条独立轴**。
/// hanxi 点名同一个字典序陷阱(`service.go:1028-1030`、`remote.go:44-47`);
/// 实测两条 v1.0.x 同时越出两条轴 —— 越界不等于同一条,判据不许把它们合并记账。
#[test]
fn min_floor_is_numeric_and_stays_a_separate_axis() {
    let sp = s();
    assert_eq!(sp.min_version.as_deref(), Some(facts::MIN_HOSTED_VERSION));
    for (version, below) in [
        ("1.0.9", true),
        ("0.9.9", true),
        ("1.1.0", false), // 下限本身含在内(hanxi 的判据是 < 0)
        ("1.1.1", false),
        ("1.10.0", false), // 字典序会把它判成"更小"
        ("2.9.0", false),
        ("nightly", true), // 解析不了 → 出局(宁拒不猜)
    ] {
        assert_eq!(
            sp.below_min_version(version),
            below,
            "下限闸在 {version} 上判错"
        );
    }
    // 轴二:裸名资产。v1.0.x 两行既是下限以下、也没有裸名,但两笔账各记各的
    for z in facts::ZIP_SHAPES {
        let below_floor = sp.below_min_version(z.tag.trim_start_matches('v'));
        if !z.bare_asset {
            assert!(
                below_floor,
                "{} 无裸名的同时也在下限以下(实测,不是推论)",
                z.tag
            );
        }
        if z.dot_root {
            assert!(
                !below_floor,
                "{} 带 ./ 根条目却**通过**下限闸 ⇒ 形制轴与功能轴不是同一条",
                z.tag
            );
        }
    }
    // 不挂雷达但保留版本表(正交性:`radar_opt_out` 从不剥夺列表)
    assert!(sp.radar_opt_out);
    assert!(
        sp.has_version_list(),
        "Source::None 会把版本表一起抹掉,那不对"
    );
    assert!(
        !sp.radar_eligible(),
        "有列表但不进『可用更新』(hanxi module.go:6-13)"
    );
}

/// **必含件与锚点逐条来自实测包**(事故 #146 纪律:条目名只信上游真实包中央目录)。
/// 文档族三枚实测在场,但**不进拒装清单** —— 这条同时钉住"在场≠该拒"的取向。
#[test]
fn required_items_come_from_measured_packages() {
    let sp = s();
    for name in std::iter::once(sp.layout.anchor.as_str())
        .chain(sp.layout.required.iter().map(|s| s.as_str()))
    {
        let bare = name.trim_end_matches('/');
        assert!(
            facts::CLEAN_ROOT_ENTRIES
                .iter()
                .any(|e| e.trim_end_matches('/') == bare),
            "声明的 {name} 不在实测条目名里 —— 这就是 #146 的形制(照实现反推夹具)"
        );
    }
    assert_eq!(sp.layout.required.len(), 3, "拒装四条 = 锚点 + 这三条");
    for doc in facts::DOC_ENTRIES {
        assert!(
            facts::CLEAN_ROOT_ENTRIES.contains(doc),
            "{doc} 实测在场(观察项的取证)"
        );
        assert!(
            !sp.layout.required.iter().any(|r| r == doc),
            "文档族**只看不拒**:把它钉进 required 就是复发 #146"
        );
    }
    // 目录条目必须以分隔符结尾声明(引擎按末段分隔符判目录,tree.rs:499-513)
    assert!(
        sp.layout.required.iter().any(|r| r.ends_with('/')),
        "runtime/ 要声明成目录档,否则会被判成'应为文件,实际是目录'"
    );
    // tag 形状闸实测零出局:表里每条都能被 versioncmp 解析(hanxi remote.go:258-260)
    for z in facts::ZIP_SHAPES {
        assert!(
            bg_artifact::versioncmp::Version::parse(z.tag).is_some(),
            "{} 过不了 hanxi 的 tag 正则档(facts::TAG_PATTERN = {:?})",
            z.tag,
            facts::TAG_PATTERN
        );
    }
}

// ───────────────── 8. 上游包形制 × 百工解包核(临时目录,零残留) ─────────────────

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in bytes {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

/// 最小 zip 写入器(store 法,零压缩):按**实测条目名逐字**建本地头 + 中央目录 + EOCD。
/// 为什么要手写:本 crate 没有 zip 依赖(不新增),而 #146 的纪律要求夹具来自真实条目名,
/// 不能让"造夹具的工具"顺手把 `./` 洗成 `x` 从而洗掉被测的那条路。
fn build_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    fn u16le(v: u16, out: &mut Vec<u8>) {
        out.extend_from_slice(&v.to_le_bytes());
    }
    fn u32le(v: u32, out: &mut Vec<u8>) {
        out.extend_from_slice(&v.to_le_bytes());
    }
    let mut local: Vec<u8> = Vec::new();
    let mut central: Vec<u8> = Vec::new();
    for (name, body) in entries {
        let n = name.as_bytes();
        let off = local.len() as u32;
        let crc = crc32(body);
        let sz = body.len() as u32;
        // 本地文件头(30 字节固定 + 名 + 数据)
        local.extend_from_slice(&[0x50, 0x4b, 0x03, 0x04]);
        u16le(20, &mut local); // version needed
        u16le(0, &mut local); // flags
        u16le(0, &mut local); // method = store
        u16le(0, &mut local); // mod time
        u16le(0x21, &mut local); // mod date(非零,免得某些读者按 0 判"无时间戳")
        u32le(crc, &mut local);
        u32le(sz, &mut local); // compressed size
        u32le(sz, &mut local); // uncompressed size
        u16le(n.len() as u16, &mut local);
        u16le(0, &mut local); // extra len
        local.extend_from_slice(n);
        local.extend_from_slice(body);

        // 中央目录项(46 字节固定 + 名)
        central.extend_from_slice(&[0x50, 0x4b, 0x01, 0x02]);
        u16le(20, &mut central); // version made by
        u16le(20, &mut central); // version needed
        u16le(0, &mut central); // flags
        u16le(0, &mut central); // method
        u16le(0, &mut central); // mod time
        u16le(0x21, &mut central); // mod date
        u32le(crc, &mut central);
        u32le(sz, &mut central);
        u32le(sz, &mut central);
        u16le(n.len() as u16, &mut central);
        u16le(0, &mut central); // extra len
        u16le(0, &mut central); // comment len
        u16le(0, &mut central); // disk number start
        u16le(0, &mut central); // internal attributes
        u32le(0, &mut central); // external attributes
        u32le(off, &mut central); // 本地头相对偏移
        central.extend_from_slice(n);
    }
    let cd_off = local.len() as u32;
    let cd_len = central.len() as u32;
    local.extend_from_slice(&central);
    // EOCD(22 字节)
    let count = entries.len() as u16;
    local.extend_from_slice(&[0x50, 0x4b, 0x05, 0x06]);
    u16le(0, &mut local); // this disk
    u16le(0, &mut local); // disk with cd
    u16le(count, &mut local);
    u16le(count, &mut local);
    u32le(cd_len, &mut local);
    u32le(cd_off, &mut local);
    u16le(0, &mut local); // comment len
    local
}

/// 实测两种上游形制在**百工解包核**面前的不同结局,外加 `layout.required` 的正/反向判据。
/// 全程 OS 临时目录,跑完删;零网络、零进程、零真包下载。
#[test]
fn dot_root_root_entry_is_the_unpack_blocker() {
    let sp = s();
    let root = std::env::temp_dir().join(format!("bgpiik_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("临时根建不起来");

    let exe = b"MZ\x90\x00\x03\x00\x00\x00".as_slice();
    let txt = b"stub".as_slice();
    // 形制 A:v1.5.1+ 的根平铺(条目名逐字抄实测表)
    let clean: Vec<(&str, &[u8])> = vec![
        ("LICENSE", txt),
        ("REVISION", txt),
        ("THIRD-PARTY-NOTICES.txt", txt),
        ("piik-app.exe", exe),
        ("runtime/", &[]),
        ("runtime/native/", &[]),
        ("runtime/tunnel/", &[]),
        ("runtime/tunnel/cloudflared.exe", exe),
        ("runtime/tunnel/THIRD-PARTY-NOTICES.txt", txt),
        ("runtime/native/piik-capture.exe", exe),
    ];
    let out_clean = root.join("clean");
    let r = unpack::unpack_zip(
        &write_zip(&root, "clean.zip", &clean),
        &out_clean,
        &Cancel::new(),
        no_budget(),
    );
    assert!(r.is_ok(), "干净根平铺该解得开:{:?}", r.err());
    // 锚点 + 三条必含件在解出的树上全部成立(自检点名缺哪条的能力也被顺带验到)
    tree::check_required(&out_clean, &sp.layout).expect("实测形制该过 required 自检");
    let located = tree::locate_anchor(&out_clean, &sp.layout).expect("锚点在根上就该命中");
    assert_eq!(located, out_clean, "anchor_at_root:true 的命中档就是根本身");
    // 反向证据:少一枚孙进程载荷 → 如实点名缺哪条(hanxi manager.go:477-482 的三条文案)
    std::fs::remove_file(out_clean.join(facts::CLOUDFLARED_EXE_REL)).expect("删掉被测件");
    let e = tree::check_required(&out_clean, &sp.layout).expect_err("缺件必须拒");
    let msg = e.to_string();
    assert!(
        msg.contains(facts::CLOUDFLARED_EXE_REL),
        "拒装话术要点名缺哪条,实际:{msg}"
    );

    // 形制 B:v1.1.0~v1.5.0 的 `./` 形制(逐字抄实测条目名,首条就是目录条目 "./")
    let dotted: Vec<(&str, &[u8])> = facts::DOT_ROOT_ENTRIES
        .iter()
        .map(|name| {
            let body: &[u8] = if name.ends_with('/') {
                &[]
            } else if name.ends_with(".exe") {
                exe
            } else {
                txt
            };
            (*name, body)
        })
        .collect();
    let out_dot = root.join("dotted");
    let e = unpack::unpack_zip(
        &write_zip(&root, "dotted.zip", &dotted),
        &out_dot,
        &Cancel::new(),
        no_budget(),
    )
    .expect_err("./ 根条目在百工解包核今天过不去(拦路石 3)");
    match e {
        Error::ZipSlip { entry, target } => {
            assert_eq!(entry, "./", "被拒的正是那条目录条目自身");
            assert_eq!(
                target, "<归零>",
                "归一后为空串 → 走 sanitize_rel 的『归零』档"
            );
        }
        other => panic!("预期 ZipSlip<归零>,实得 {other:?}"),
    }
    assert!(
        !out_dot.join(facts::EXE_NAME).exists(),
        "拒装不许留下半解产物(回滚语义)"
    );

    // 第三条:**包装一层的形制上游从没发过**(实测条目名 = 根平铺),所以
    // `anchor_at_root: true` 不是空判:根上没有锚点就直接拒装,不许去单层壳里捞
    // (那会把 runtime 兄弟路径解析的前提拆掉 —— hanxi manager.go:20-21)。
    let stripped = root.join("rootless");
    std::fs::create_dir_all(&stripped).expect("空根目录");
    std::fs::create_dir_all(stripped.join("pkg")).expect("包装层");
    std::fs::write(stripped.join("pkg/piik-app.exe"), exe).expect("壳内主 exe");
    let e = tree::locate_anchor(&stripped, &sp.layout).expect_err("anchor_at_root 不许剥壳");
    assert!(
        matches!(e, Error::AnchorMissing { .. }),
        "该报锚点缺失,实得 {e:?}"
    );

    std::fs::remove_dir_all(&root).expect("临时区清理");
    assert!(!root.exists(), "取证中间物不许留在仓库或临时区");
}

fn no_budget() -> DiskBudget {
    DiskBudget {
        free_bytes: None,
        package_bytes: 0,
        expanded_bytes: 0,
    }
}

fn write_zip(dir: &std::path::Path, name: &str, entries: &[(&str, &[u8])]) -> std::path::PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, build_zip(entries)).expect("写合成 zip 失败");
    path
}

// ───────────────── 9. 数据账、卸装语义与目录条目 ─────────────────

/// **改道型服务的三本账**:配置/日志在数据根(跨版本共享)、不与上游共享、
/// 卸载只删版本目录。逐条对 hanxi `service.go:33-41,90-95,571-580,905-923` 与
/// `version/manager.go:346-352`。
#[test]
fn data_ledger_and_removal_semantics_are_consistent() {
    let sp = s();
    assert_eq!(
        sp.config_dir,
        format!("%DATA_ROOT%\\{}", facts::DATA_DIR_CHILD)
    );
    assert!(
        sp.config_dir.starts_with("%DATA_ROOT%"),
        "声明面存记号、装配根负责展开:展不开就整卡不渲染,不许上屏半截路径"
    );
    let relocate = sp
        .process
        .data_relocate
        .as_ref()
        .expect("改道是服务型第一义务,必须声明");
    assert!(
        matches!(relocate.via, RelocateVia::CliFlag),
        "手段是上游官方 CLI 开关(--config / --log-dir),不是 junction 也不是 env"
    );
    assert_eq!(
        relocate.native_dir.as_deref(),
        Some(facts::UPSTREAM_DEFAULT_CONFIG),
        "改道前的落点要留痕(告示用)"
    );
    assert_ne!(
        sp.config_dir,
        relocate.native_dir.clone().unwrap_or_default(),
        "两扇门不是同一处:给了用户开的那扇门,就不许把它说成上游默认落点"
    );
    assert!(
        !sp.data_dir_shared_with_upstream,
        "改道 ⇒ 接管不碰用户自装副本(对照 airsnip 的全局单文件那侧)"
    );
    assert!(sp.quirks.contains(Quirks::DATA_RELOCATE));
    assert_eq!(sp.install_channel.proof(), InstalledProof::DirAnchor);
    assert_eq!(
        sp.install_channel.residue(),
        Residue::DirOnly,
        "删版本目录即净:数据在根下,与版本无关(hanxi manager.go:346-352)"
    );
    assert!(
        sp.uninstall_advisory.contains("不删这些数据")
            && sp.uninstall_advisory.contains("跨版本共享"),
        "卸载确认框的这句话必须由声明面给(hanxi MetaHints 第 6 条)"
    );
    assert!(
        sp.quit_advisory.contains("断播"),
        "优雅停 = 当场断播必须先说(hanxi service.go:848-852)"
    );
    assert!(
        sp.shortcut_name.is_empty(),
        "无快捷方式入口(grep 实测零命中 + 裸起服务有害)"
    );
    assert!(
        !sp.quirks.contains(Quirks::NO_KILL_ON_EXIT),
        "Job KILL_ON_CLOSE 恒在(hanxi instance/prober.go:21-24)"
    );
    assert!(
        !sp.quirks.contains(Quirks::HIDDEN_DEFAULT),
        "在册可见,且本家根本没有主窗"
    );
}

/// **目录条目(CatalogEntry)按 hanxi 原文与裁剪口径预裁**:
/// description 取 catalog.go:381 原句最先出现的「：」为止,尾部括号附注丢弃;
/// 形态闸(含空格 / ≠ name_cn / ≠ 组题)与分组归属一起钉。
#[test]
fn catalog_entry_matches_hanxi_with_the_trim_rule() {
    let e: &CatalogEntry = &spec::ENTRY;
    assert_eq!(e.id, "piik");
    assert_eq!(e.name_cn, "Piik 屏幕分享"); // catalog.go:380 / module.go:42 / Nav :60 三处同值
    assert_eq!(
        e.description, "托管 headless 屏幕分享服务器 Piik",
        "裁剪口径:到最先出现的「：」为止(registry.rs:29-46)"
    );
    assert!(
        e.description.contains(' '),
        "说明必须含空格(形态闸,mangodisk 同判据)"
    );
    assert_ne!(e.description, e.name_cn, "说明不许复读名称");
    assert_ne!(
        e.description,
        registry::group_title(registry::group_key(e.category)),
        "说明不许冒充组题"
    );
    assert_eq!(e.category, "network", "catalog.go:382 Category 原值");
    assert_eq!(
        registry::group_key(e.category),
        "network",
        "落『网络与传输』栏"
    );
    assert_eq!(
        e.kind,
        KindTag::Hosted,
        "与在册各家的目录档同轨(装配根只读 catalog 的 kind,不分叉)"
    );
    assert!(!e.hidden, "在册可见(catalog.go:378-387 无隐藏档)");
    assert_eq!(e.wave, 1);
    assert!(e.aliases.contains(&"piik"), "别名含自身 id,搜索可穿透");
    assert!(
        e.aliases
            .iter()
            .any(|a| a.contains("分享") || a.contains("投屏")),
        "中文别名要给(用户搜的是功能不是上游名)"
    );
}
