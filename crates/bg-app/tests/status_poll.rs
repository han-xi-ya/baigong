//! 常驻实例状态轮询的观测面闸(缺陷 2:2026-12-04 机主实测「我启动后,直接在外部
//! 退出截图功能,百工还是运行」)。
//!
//! **离线、零真进程、零真扫描**:合成 spec + 临时目录 + 假体积槽位。
//! 判据链走的是生产的 `pump::observe_round`(现算落位目录 → `bootstrap::instance_probe`
//! 的进程名/消息窗探活),但目标 exe 叫 `bg-synthetic-tool.exe` —— 这台机器上不存在,
//! 任何路径都不会碰到真进程(档案 #32)。
//!
//! 广播去重(`pump::status_events`)与周期(`pump::PollClock`)的纯函数闸在
//! `crates/bg-app/src/pump.rs` 的 `#[cfg(test)] mod tests`;绘制侧的闸在
//! `tests/ui_navigation.rs::instance_status_poll_scenarios`。本文件只管**观测侧**:
//! 轮询到底读了什么、没读什么。

use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Instant;

use bg_app::{pump, sizes, Core};
use bg_artifact::spec::{AssetRule, Layout, ProcessRule, RadarPolicy, Source, Spec, UpdateRule};
use bg_kernel::dirstats::DirStat;
use bg_rpc::Router;

/// 合成工具 exe 名:本机必不存在,探活只会得到"不在场"。
const TOOL: &str = "bg-synthetic-tool.exe";

/// 合成 spec(一份够用:每个用例各拿自己的 `Core` 与临时根,`id` 只当表键用)。
/// `instance_probe` 与 `Guard` 要 `&'static Spec`,故走 `LazyLock` 单例而非现场泄漏。
/// 落位面只需要"版本目录 + 根上锚点";`Source::None` = 永不联网。
fn poll_spec() -> &'static Spec {
    static SPEC: LazyLock<Spec> = LazyLock::new(|| Spec {
        id: "status-poll",
        name_cn: "轮询靶",
        source: Source::None,
        asset: AssetRule::PortableZip {
            pattern: "x".into(),
        },
        layout: Layout {
            tree_prefix: "status-poll_".into(),
            anchor: TOOL.into(),
            fallback: None,
            ..Default::default()
        },
        process: ProcessRule {
            exe: TOOL.into(),
            ..Default::default()
        },
        update: UpdateRule {
            radar: RadarPolicy::StableOnly,
            strip_suffixes: Vec::new(),
        },
        quirks: Default::default(),
        ..Default::default()
    });
    &SPEC
}

/// 每个用例一套独立临时根(pid + tag):并发用例不共享版本树,也不碰机主的数据目录。
fn core_with(tag: &str) -> Arc<Core> {
    let base = std::env::temp_dir().join(format!("bgpoll_{tag}_{}", std::process::id()));
    let (router, _rx) = Router::new(8);
    Arc::new(Core {
        runtime: tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap(),
        router,
        registry: Arc::new(bg_modules::Registry::from_inventory()),
        versions_root: base.join("versions"),
        data_root: base.clone(),
        state_root: base.join("state"),
        guards: Arc::new(Mutex::new(Default::default())),
        hosted_inflight: Mutex::new(Default::default()),
        kill_tokens: Mutex::new(Default::default()),
        radar_stop: Arc::new(std::sync::atomic::AtomicBool::new(false)),
    })
}

/// 造一个"已落位"的版本目录(根上放非空锚点),返回该目录。
fn install(root: &Path, spec: &Spec, version: &str) -> PathBuf {
    let dir = root
        .join(spec.id)
        .join(format!("{}{}", spec.layout.tree_prefix, version));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(TOOL), b"MZ synthetic").unwrap();
    dir
}

/// **轮询不触发体积扫描**(缺陷 2 的硬约束:与体积缓存 TTL 300s 相容,
/// 5 秒一轮绝不能变成 5 秒一趟目录 walk)。
///
/// 证据形状是**覆写检测**,不是"数调用次数":先在缓存里放一条真机上不可能出现的假数
/// 占住这个版本目录的槽位 —— `sizes::observe` 只要扫过一次就会 `put` 覆写它,
/// 任何失效路径又会把它清掉。一轮观测后假数原样在场,就是"这一轮既没扫、
/// 也没把缓存当陈旧账清掉"的直接事实,且不依赖实现的私有结构。
#[test]
fn poll_round_observes_stopped_without_touching_sizes() {
    let core = core_with("stopped");
    let spec = poll_spec();
    let dir = install(&core.versions_root, spec, "1.1.0");

    let fake = DirStat {
        bytes: 999_999_999,
        files: 424_242,
        dirs: 7,
        skipped: 0,
        partial: false,
    };
    sizes::with_cache(|c| c.put(&dir, fake.clone(), Instant::now()));
    let slots_before = sizes::with_cache(|c| c.len());

    let round = core
        .runtime
        .block_on(pump::observe_round(&core, std::slice::from_ref(&spec)));
    assert_eq!(round.len(), 1, "挂了 spec 的模块必须被读到");
    assert_eq!(round[0].0, spec.id);
    assert_eq!(
        round[0].1.status, "stopped",
        "装了没跑 = stopped(不是 absent,也不是 external;词表单源见 bootstrap::COMMAND_STATES)"
    );
    assert_eq!(round[0].1.pid, None, "没探到进程就不许编 pid");

    assert_eq!(
        sizes::with_cache(|c| c.len()),
        slots_before,
        "轮询不得新增任何体积观测槽位"
    );
    let hit = sizes::with_cache(|c| c.fresh(&dir, Instant::now()));
    assert_eq!(
        hit.as_ref(),
        Some(&fake),
        "假槽位被覆写/被清掉 = 轮询真去扫(或失效)了目录"
    );
    let _ = std::fs::remove_dir_all(core.versions_root.parent().unwrap());
}

/// **在途让开**:模块正被用户操作(名字在 `Core::hosted_inflight` 里)时,
/// 轮询不进这一轮 —— 这是 hanxi「`RefreshExternal` 仅对静止态生效:running/starting/
/// stopping 时探测到的正是自己,会误导状态机」(`packages/go/supervisor/engine.go:330-332`)
/// 在百工的等价物:百工的这三档都由在途请求罩着。
#[test]
fn poll_round_skips_module_under_operation() {
    let core = core_with("inflight");
    let spec = poll_spec();
    install(&core.versions_root, spec, "1.1.0");
    core.hosted_inflight
        .lock()
        .unwrap()
        .insert(spec.id.to_string());

    let round = core
        .runtime
        .block_on(pump::observe_round(&core, std::slice::from_ref(&spec)));
    assert!(
        round.is_empty(),
        "用户正在操作这个模块,轮询不得插一脚(读出来的档也不该广播)"
    );
    let _ = std::fs::remove_dir_all(core.versions_root.parent().unwrap());
}

/// 未安装的模块也要有个说法:`absent` 是事实(不是"读不准"),且能进广播表。
#[test]
fn poll_round_reports_absent_for_uninstalled() {
    let core = core_with("absent");
    let spec = poll_spec();
    let round = core
        .runtime
        .block_on(pump::observe_round(&core, std::slice::from_ref(&spec)));
    assert_eq!(round.len(), 1);
    assert_eq!(
        round[0].1.status, "absent",
        "没有落位目录 = 未装,这是事实档"
    );
    let mut ledger: std::collections::HashMap<String, pump::Observed> = Default::default();
    let events = pump::status_events(&mut ledger, &round);
    assert_eq!(events.len(), 1, "屏上从没取过数,首帧读数是新事实,该落屏");
    let _ = std::fs::remove_dir_all(core.versions_root.parent().unwrap());
}

/// 轮询覆盖面 = 挂了落位 spec 的**非隐藏**模块(判据是数据,不是 id 名单)。
#[test]
fn hosted_targets_covers_every_spec_backed_visible_module() {
    let core = core_with("targets");
    let targets = pump::hosted_targets(&core);
    let ids: Vec<&str> = targets.iter().map(|s| s.id).collect();
    assert!(!ids.is_empty(), "在册托管模块一个都没进轮询面 = 闸形同虚设");
    for id in ["airsnip", "flclash", "frpc", "openidea"] {
        assert!(
            ids.contains(&id),
            "{id} 有落位面就必须被轮询(徽标要保真):{ids:?}"
        );
    }
    for entry in core.registry.catalog() {
        if entry.hidden {
            assert!(
                !ids.contains(&entry.id),
                "hidden 条目目录侧没有徽标可看,不许占一轮进程枚举:{}",
                entry.id
            );
        }
    }
    let _ = std::fs::remove_dir_all(core.versions_root.parent().unwrap());
}
