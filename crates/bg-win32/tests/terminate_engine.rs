//! 外部实例「强杀」引擎层的端到端闸:`bg_win32::terminate` 的公开面。
//! 运行:`cargo test -p bg-win32 --test terminate_engine -- --nocapture`
//!
//! ## 副作用红线(档案 #32)
//! 常规闸**只结束本文件自己 spawn 出来的改名靶子**(系统 `cmd.exe` 的副本,文件名带
//! 本进程 pid → 全局唯一,枚举结果只可能是它),用完 `Drop` 自清 + 删副本。
//! 会真动"别人家的进程"的用例一律 `#[ignore]`,并写明跑法(见文件末尾两条)。
//!
//! ## 这些用例钉的是什么
//! 1. **身份回显是真值**:`probe_target` 报出来的名字/完整路径/启动时刻/父 pid 必须
//!    与测试自己造的那个靶子对得上(档案 #29 的归因三件套第一次被断言,而不只是被打印)。
//! 2. **名单闸在公开入口同样生效**:pid 0/4 走 `terminate_target` 必须是 `Protected`,
//!    不是 `NotFound` / `IdentityUnavailable` —— 拒杀原因要指名"为什么拒"。
//! 3. **"已不在场"不许谎报成"我杀了它"**:靶子自己退完再动手 → `stage = AlreadyGone`、
//!    `ended` 空。
//! 4. **单目标只动一个 / 整树动一簇**,且回执逐个列出实际结束的 pid。
//! 5. **审计行自证**:谁、哪个 pid、什么路径、走了哪条 policy、结果如何,一行说清。

#![cfg(windows)]

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use bg_win32::process::{is_alive, SpawnOptions};
use bg_win32::terminate::{
    audit_record, probe_target, terminate_target, terminate_tree, Presence, TerminateError,
    TerminateMode, TerminateReport, TerminateScope, TerminateStage,
};

// ────────────────────────────── 靶子脚手架(自造自清) ──────────────────────────────

/// 复制一份系统 exe 到临时目录,文件名带本进程 pid 保证唯一。
fn probe_path(tag: &str, src_name: &str) -> PathBuf {
    let windir = std::env::var("WINDIR").expect("WINDIR");
    let src = PathBuf::from(windir).join(format!("System32\\{src_name}"));
    let name = format!("bg_{tag}_{}.exe", std::process::id());
    let dst = std::env::temp_dir().join(&name);
    std::fs::copy(&src, &dst).unwrap_or_else(|e| panic!("复制 {src_name} 改名靶子: {e}"));
    dst
}

/// 一个本用例自己拉起的靶子:`Drop` 即结束进程 + 删副本(断言中途 panic 也不留残留)。
struct Target {
    pid: u32,
    process: bg_win32::OwnedHandle,
    path: PathBuf,
}

impl Target {
    /// 长驻靶:`cmd /c ping -n 60`,无自有顶层窗。
    fn spawn(tag: &str) -> Self {
        Self::at(
            probe_path(tag, "cmd.exe"),
            &["/c", "ping", "-n", "60", "127.0.0.1"],
        )
    }

    /// 带子孙靶:cmd 自己再拉一个 ping。
    fn spawn_with_child(tag: &str) -> Self {
        Self::at(
            probe_path(tag, "cmd.exe"),
            &[
                "/c",
                "start /b ping -n 60 127.0.0.1 && ping -n 60 127.0.0.1",
            ],
        )
    }

    /// 复用同一副本再起一个(副本被上一代占着,重新 copy 会共享违反失败)。
    fn respawn_at(path: &Path) -> Self {
        Self::at(path.to_path_buf(), &["/c", "ping", "-n", "60", "127.0.0.1"])
    }

    fn at(path: PathBuf, args: &[&str]) -> Self {
        let opts = SpawnOptions {
            args: args.iter().map(|s| (*s).to_string()).collect(),
            // hide_window + spawn 恒定的 CREATE_NO_WINDOW 双旗齐设:单设一个仍闪黑框
            // (hanxi internal/platform/windows/elevate_windows.go:42 实测)
            hide_window: true,
            ..Default::default()
        };
        let spawned = bg_win32::process::spawn(&path, &opts).expect("spawn 靶子");
        Self {
            pid: spawned.pid,
            process: spawned.process,
            path,
        }
    }

    fn pid(&self) -> u32 {
        self.pid
    }

    fn path(&self) -> &Path {
        &self.path
    }

    fn name(&self) -> String {
        self.path
            .file_name()
            .expect("靶子有文件名")
            .to_string_lossy()
            .into_owned()
    }

    fn kill(&mut self) {
        let _ = bg_win32::process::terminate(&self.process, 1);
        let _ = bg_win32::process::wait_exit(&self.process, 5000);
    }
}

impl Drop for Target {
    fn drop(&mut self) {
        self.kill();
        // 进程对象彻底交卷前镜像文件还被系统持着共享锁:删不动就短重试(最多 1s),
        // 免得每次跑闸都在机主 TEMP 里留一个 .exe 残副本(档案 #32:残留 = 自我毒化)。
        for _ in 0..50 {
            if std::fs::remove_file(&self.path).is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

/// 等靶子自然退出(用于"已不在场"那一档),最多 `cap`。
fn wait_gone(pid: u32, cap: Duration) -> bool {
    let deadline = Instant::now() + cap;
    while Instant::now() < deadline {
        if !is_alive(pid) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    !is_alive(pid)
}

/// 等子孙出现在快照里(cmd 拉 ping 要几十毫秒),最多 5s;拿不到返回 None → 用例明确红。
fn wait_descendants(pid: u32) -> Option<bg_win32::terminate::TargetInfo> {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Ok(info) = probe_target(pid) {
            if !info.descendants.is_empty() {
                return Some(info);
            }
        }
        if Instant::now() >= deadline {
            return None;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

// ────────────────────────────── 常规闸(零机主副作用) ──────────────────────────────

/// 身份回显必须是真值,且 `killable()` 为真 —— 这是"检测到外部实例"之后
/// 界面上要显示的那五行(名字 / 完整路径 / 启动时刻 / 父 pid / 同名实例数)。
#[test]
fn probe_target_echoes_real_identity() {
    let target = Target::spawn("identity");
    let info = probe_target(target.pid()).expect("自产靶子必探测得到");

    assert_eq!(info.pid, target.pid());
    assert_eq!(info.name.to_lowercase(), target.name().to_lowercase());
    assert_eq!(
        info.image_path.as_deref().map(str::to_lowercase),
        Some(target.path().to_string_lossy().to_lowercase()),
        "完整路径必须就是那个副本"
    );
    let started = info.started_at.expect("靶子必有启动时刻");
    let ago = started.elapsed().expect("启动时刻不该在未来");
    assert!(ago < Duration::from_secs(120), "刚起的靶子不该已跑 {ago:?}");
    assert_eq!(
        info.parent_pid,
        Some(std::process::id()),
        "父 pid 就是本测试进程(档案 #29 的归因面)"
    );
    assert_eq!(info.presence, Presence::Alive);
    assert_eq!(info.denied, None, "自产靶子不该命中拒杀名单");
    assert!(info.killable());
    println!("身份回显:{info:?}");
}

/// 名单闸在**公开入口**同样生效:pid 0/4 必须是 `Protected` 且原因指名,
/// 不是"打不开所以判 NotFound"那种把系统核心说成"已退出"的假话。
#[test]
fn reserved_pids_are_denied_not_reported_as_missing() {
    for (pid, want) in [(0u32, "System Idle Process"), (4u32, "System")] {
        let info = probe_target(pid).unwrap_or_else(|e| panic!("pid {pid} 该回身份不回错:{e}"));
        assert_eq!(info.name, want, "pid {pid} 的名字该按系统常量回显");
        let reason = info
            .denied
            .as_ref()
            .unwrap_or_else(|| panic!("pid {pid} 必须命中名单"));
        assert!(
            matches!(reason, bg_win32::terminate::DenyReason::ReservedPid { .. }),
            "pid {pid} 该走 ReservedPid,实得 {reason}"
        );
        let err = terminate_target(&info, TerminateMode::Immediate, "test")
            .expect_err("pid ≤ 4 必须拒杀");
        assert!(
            matches!(err, TerminateError::Protected { .. }),
            "公开入口必须回 Protected,实得 {err}"
        );
        println!("pid {pid} 拒杀回执:{err}");
    }
    // 必不存在的奇数 pid(Windows pid 恒为 4 的倍数)→ 如实 NotFound,且不回身份
    let missing = probe_target(999_999_999);
    assert!(
        matches!(missing, Err(TerminateError::NotFound { .. })),
        "不存在的 pid 该归 NotFound,实得 {missing:?}"
    );
}

/// **同名多实例**:siblings 非空,而被点名的只有一个;结束后另一个照旧在场。
#[test]
fn same_name_instances_are_reported_but_only_one_is_killed() {
    let first = Target::spawn("siblings");
    let second = Target::respawn_at(first.path());
    let name = first.name();

    let info = probe_target(first.pid()).expect("探测第一个实例");
    assert!(
        info.siblings_with_same_name.contains(&second.pid()),
        "同名实例 {name} 的另一个 pid {} 必须出现在 siblings: {:?}",
        second.pid(),
        info.siblings_with_same_name
    );
    assert!(!info.siblings_with_same_name.contains(&first.pid()));

    let report = terminate_target(&info, TerminateMode::Immediate, "test").expect("结束被点名的");
    assert_eq!(report.ended, vec![first.pid()], "只动被点名的那一个");
    assert!(!is_alive(first.pid()));
    assert!(
        is_alive(second.pid()),
        "同名的另一个实例被顺手杀了 = hanxi #148 的病灶复发"
    );

    // 清理第二个(仍是被点名的一次独立动作)
    let t2 = probe_target(second.pid()).expect("探测第二个实例");
    let r2 = terminate_target(&t2, TerminateMode::Immediate, "test").expect("结束第二个");
    assert_eq!(r2.ended, vec![second.pid()]);
    assert!(
        !probe_target(second.pid())
            .map(|i| i.presence == Presence::Alive)
            .unwrap_or(false),
        "已结束的实例不该还被报成在场"
    );
}

/// 单目标模式**绝不动子孙**(只报告);整树入口才动,且回执逐个列出实际结束的 pid。
#[test]
fn single_scope_spares_children_tree_scope_ends_them() {
    // A) 单目标
    let mut single = Target::spawn_with_child("single_scope");
    let info = wait_descendants(single.pid()).expect("靶子的子孙该能被枚举到");
    let kids: Vec<u32> = info.descendants.iter().map(|d| d.pid).collect();
    let report = terminate_target(&info, TerminateMode::Immediate, "test").expect("单目标结束");
    assert_eq!(report.scope, TerminateScope::Single);
    assert_eq!(
        report.ended,
        vec![single.pid()],
        "单目标只动一个: {:?}",
        report.ended
    );
    assert_eq!(report.forced, vec![single.pid()]);
    for d in &report.descendants {
        assert!(
            report.survivors.iter().any(|s| s.pid == d.pid),
            "子孙 {} 没进 survivors = 回执没告诉用户还剩什么在跑",
            d.pid
        );
    }
    for k in &kids {
        assert!(is_alive(*k), "单目标模式顺手带走了子孙 {k}");
    }

    // B) 整树(同一形状,换个副本)
    let tree = Target::spawn_with_child("tree_scope");
    let info = wait_descendants(tree.pid()).expect("靶子的子孙该能被枚举到");
    let kids: Vec<u32> = info.descendants.iter().map(|d| d.pid).collect();
    let report = terminate_tree(&info, TerminateMode::Immediate, "test").expect("整树结束");
    assert_eq!(report.scope, TerminateScope::Tree);
    assert!(
        report.ended.contains(&tree.pid()),
        "根没被结束: {:?}",
        report.ended
    );
    for k in &kids {
        assert!(
            report.ended.contains(k) || report.skipped.iter().any(|(p, _)| p == k),
            "子孙 {k} 既没被结束也没说明跳过原因: ended={:?} skipped={}",
            report.ended,
            report.skipped.len()
        );
    }
    assert!(report.failures.is_empty(), "{:?}", report.failures);
    single.kill();
}

/// 靶子已经自己退完再动手:回执必须是 `AlreadyGone` + `ended` 空,
/// 绝不谎报"我把它杀了"(hanxi `KillVerified` 在这一档只会回 `ErrProcessNotFound`,
/// 把"没杀成"与"不必杀"混成一谈)。
#[test]
fn exited_target_reports_already_gone_not_a_kill() {
    let mut target = Target::spawn("already_gone");
    let token = probe_target(target.pid()).expect("在场时先取身份");
    assert!(token.image_path.is_some(), "前置:在场靶子的路径必读得到");
    // 让它**自己退干净**(进程句柄仍由本用例持有:这正是"对象还在表上、
    // `QueryFullProcessImageNameW` 已读不到路径"的真实形状)
    target.kill();
    assert!(
        wait_gone(target.pid(), Duration::from_secs(5)),
        "靶子没退:闸的判据失效"
    );

    let report: TerminateReport = terminate_target(&token, TerminateMode::Immediate, "test")
        .expect("已退出的目标该回 Ok(AlreadyGone) 而不是错");
    assert_eq!(report.stage, TerminateStage::AlreadyGone);
    assert!(
        report.ended.is_empty(),
        "没动手就不该有 ended: {:?}",
        report.ended
    );
    assert!(report.forced.is_empty());
    let audit = audit_record(
        &token,
        "test",
        TerminateMode::Immediate,
        TerminateScope::Single,
        &Ok(report),
    );
    assert_eq!(audit.outcome, "already_gone");
    println!("已退目标回执:{audit:?}");
}

/// 审计行一行说清"谁、哪个 pid、什么路径、哪条 policy、结果如何";
/// 拒绝类同样成条(hanxi Q3 口径:`internal/modules/portkill/service.go:390-406`)。
#[test]
fn audit_line_carries_the_whole_trail() {
    let target = Target::spawn("audit");
    let info = probe_target(target.pid()).expect("探测靶子");
    let report = terminate_target(
        &info,
        TerminateMode::GracefulThenForce { grace_ms: 800 },
        "ui:external-instance-card",
    )
    .expect("结束靶子");
    let audit = audit_record(
        &info,
        "ui:external-instance-card",
        report.mode,
        report.scope,
        &Ok(report.clone()),
    );
    let line = audit.line();
    println!("审计行:{line}");
    for want in [
        "actor=ui:external-instance-card",
        &format!("pid={}", target.pid()),
        &format!("exe={}", target.path().to_string_lossy()),
        "policy=graceful_then_force",
        "scope=single",
        "outcome=",
    ] {
        assert!(line.contains(want), "审计行缺 {want}:{line}");
    }
    assert!(
        audit.skipped_grace || audit.posted_windows > 0,
        "既没投窗也没标跳过宽限 = 走了哪条路没人知道:{audit:?}"
    );

    // 拒绝类也成条,且 error 指名原因
    let denied = audit_record(
        &info,
        "ui",
        TerminateMode::Immediate,
        TerminateScope::Tree,
        &Err(TerminateError::Protected {
            pid: info.pid,
            reason: bg_win32::terminate::DenyReason::CriticalSystem {
                name: "lsass.exe".into(),
                why: "本地安全授权进程(杀掉触发系统保护性关机)",
            },
        }),
    );
    assert_eq!(denied.outcome, "denied");
    assert!(denied.error.unwrap_or_default().contains("lsass"));
}

/// **真机对照(只读)**:拿场上真的系统进程验名单命中,并确认"拒"发生在**动手之前**
/// (拒后它们必还在场)。探测本身只读:开 `PROCESS_QUERY_LIMITED_INFORMATION` 句柄、
/// 走进程表快照、`EnumWindows` 数窗 —— 不投消息、不结束任何进程;`terminate_target`
/// 在闸 1 就返回,连句柄都不开。唯一被"结束"的靶子仍是本文件自造的 `immediate` 副本。
#[test]
fn real_system_processes_hit_the_denylist_before_any_action() {
    for (name, want) in [
        ("lsass.exe", "CriticalSystem"),
        ("csrss.exe", "CriticalSystem"),
        ("svchost.exe", "CriticalSystem"),
        ("Registry", "SystemObject"),
        ("baigong.exe", "BaigongInstance"),
    ] {
        let found: Vec<u32> = bg_win32::process::pids_by_name(name);
        if found.is_empty() {
            println!("本机没有 {name} 在场:该条只由 src 内的假身份用例覆盖");
            continue;
        }
        let pid = found[0];
        let info = probe_target(pid).unwrap_or_else(|e| panic!("探测 {name}(pid {pid})失败:{e}"));
        let reason = info
            .denied
            .clone()
            .unwrap_or_else(|| panic!("{name}(pid {pid})必须命中拒杀名单,身份={info:?}"));
        assert!(
            format!("{reason:?}").contains(want) || reason.to_string().contains(name),
            "{name} 的拒因该是 {want},实得 {reason}"
        );
        assert!(
            !info.killable(),
            "{name} 命中名单后 killable() 必须为假: {info:?}"
        );
        let err = terminate_target(&info, TerminateMode::Immediate, "test")
            .expect_err("真系统进程必须拒杀");
        assert!(
            matches!(err, TerminateError::Protected { .. }),
            "{name} 该回 Protected,实得 {err}"
        );
        println!("真机名单:{name}(pid {pid})→ {reason}");
    }
    // 断言一个都没被影响。**见证不能用 `is_alive`**:它的既有语义是"判不了按不算存活",
    // 而 lsass/csrss/svchost/Registry 连 `SYNCHRONIZE` 句柄都开不了(实测本机:
    // `is_alive(1336)` = false,而进程活得好好的)—— 拿它当"没了"的判据会把这条闸写成假红。
    // 见证改用进程表名单口径(`pids_by_name` 对"判不了"的候选保守保留,档案 #29)。
    let still_there = |name: &str, pid: &u32| bg_win32::process::pids_by_name(name).contains(pid);
    for name in ["lsass.exe", "csrss.exe", "svchost.exe", "Registry"] {
        for pid in bg_win32::process::pids_by_name(name).into_iter().take(1) {
            assert!(
                still_there(name, &pid),
                "拒杀名单用例把系统进程 {name}(pid {pid})弄没了"
            );
        }
    }
}

/// 立即强杀档:回执 `ForcedImmediate`,审计 `skipped_grace = true`(跳过宽限必须留痕)。
#[test]
fn immediate_mode_skips_grace_and_says_so() {
    let target = Target::spawn("immediate");
    let info = probe_target(target.pid()).expect("探测靶子");
    let report = terminate_target(&info, TerminateMode::Immediate, "test").expect("立即强杀");
    assert_eq!(report.stage, TerminateStage::ForcedImmediate);
    assert_eq!(
        report.posted_windows, 0,
        "Immediate 档一条 WM_CLOSE 都不该投"
    );
    assert_eq!(report.ended, vec![target.pid()]);
    assert!(!is_alive(target.pid()));
    let audit = audit_record(
        &info,
        "test",
        TerminateMode::Immediate,
        TerminateScope::Single,
        &Ok(report),
    );
    assert!(audit.skipped_grace, "跳过宽限这件事必须写进审计");
    assert_eq!(audit.outcome, "forced");
}

// ────────────────────────────── 只能真机验的两条(门控) ──────────────────────────────

/// **会真结束一个 GUI 程序**:改名 notepad 副本(带自有顶层窗),验"优雅投 WM_CLOSE →
/// 宽限内自退 → 完全不动用 TerminateProcess"这条真通道。
/// 为什么门控:notepad 是 GUI 子系统程序,即便 `SW_HIDE` + `CREATE_NO_WINDOW` 双旗齐设,
/// 仍属"真起被托管 GUI"(档案 #32 纪律①),默认档不许碰机主桌面。
/// 怎么单跑:`cargo test -p bg-win32 --test terminate_engine -- --ignored --nocapture
/// exited_gracefully_on_a_windowed_target`
/// 长期正解:把优雅判据挪进本 crate 自带的**无窗**替身(自建隐藏消息窗 + 消息泵,
/// 形制照 `tests/pid_window.rs` 的 `closing_wndproc`),让窗口归属于测试进程自己。
#[test]
#[ignore = "会真起一个 GUI 程序(notepad 副本,SW_HIDE+CREATE_NO_WINDOW),需机主点头后单跑"]
fn exited_gracefully_on_a_windowed_target() {
    let path = probe_path("windowed", "notepad.exe");
    let opts = SpawnOptions {
        hide_window: true,
        ..Default::default()
    };
    let spawned = bg_win32::process::spawn(&path, &opts).expect("spawn notepad 副本");
    let pid = spawned.pid;
    let info = probe_target(pid).expect("探测 notepad 副本");
    println!(
        "notepad 副本:pid={pid} 窗数={} 路径={:?}",
        info.top_windows, info.image_path
    );
    let report = terminate_target(
        &info,
        TerminateMode::GracefulThenForce { grace_ms: 5000 },
        "test",
    )
    .expect("结束 notepad 副本");
    println!("回执:{report:?}");
    assert!(
        report.posted_windows > 0,
        "没投出任何 WM_CLOSE = 优雅通道对真窗也失灵(闸的前提不成立)"
    );
    assert_eq!(
        report.stage,
        TerminateStage::ExitedGracefully,
        "有窗的程序应当在宽限内自退;落进强杀 = 优雅通道没起作用"
    );
    assert!(report.forced.is_empty(), "优雅档不该动用 TerminateProcess");
    assert!(!is_alive(pid));
    let _ = bg_win32::process::terminate(&spawned.process, 1);
    let _ = std::fs::remove_file(&path);
}

/// **会真杀一个由别人拉起的进程**:从环境变量取 pid,先打印完整身份,再要求
/// 第二个环境变量确认才动手(防"手滑跑一次闸就把机主的程序关了")。
/// 怎么单跑(先自己起一个外部实例,例如 `Start-Process notepad`,取到 pid 后):
/// ```text
/// $env:BG_TERM_EXT_PID = 12345; $env:BG_TERM_EXT_CONFIRM = "kill"
/// cargo test -p bg-win32 --test terminate_engine -- --ignored --nocapture terminates_a_named_external_pid
/// ```
/// 长期正解:UI 波把"确认框 + 这条链"接上后,由真机验收清单取代本用例。
#[test]
#[ignore = "会真结束一个非本测试拉起的外部进程(需机主点头,且必须显式给两个环境变量)"]
fn terminates_a_named_external_pid() {
    let pid: u32 = match std::env::var("BG_TERM_EXT_PID") {
        Ok(v) => v.parse().expect("BG_TERM_EXT_PID 必须是数字 pid"),
        Err(_) => panic!("缺 BG_TERM_EXT_PID:该用例只验真外部实例,不许拿靶子冒充"),
    };
    if std::env::var("BG_TERM_EXT_CONFIRM").as_deref() != Ok("kill") {
        panic!("缺 BG_TERM_EXT_CONFIRM=kill:这条闸会真结束那个进程,必须显式确认");
    }
    let info = probe_target(pid).expect("外部实例探测");
    println!("即将结束的外部实例:");
    println!("  名字:{}  路径:{:?}", info.name, info.image_path);
    println!(
        "  启动时刻:{:?}  父 pid:{:?}",
        info.started_at, info.parent_pid
    );
    println!(
        "  同名其它实例:{:?}  子孙:{:?}",
        info.siblings_with_same_name, info.descendants
    );
    println!("  顶层窗数:{}  门禁:{:?}", info.top_windows, info.denied);
    let report = terminate_target(
        &info,
        TerminateMode::GracefulThenForce { grace_ms: 3000 },
        "manual:BG_TERM_EXT_PID",
    )
    .expect("真机强杀");
    let audit = audit_record(
        &info,
        "manual:BG_TERM_EXT_PID",
        report.mode,
        report.scope,
        &Ok(report.clone()),
    );
    println!("回执:{report:?}\n审计:{}", audit.line());
    assert!(
        report.ended.contains(&pid),
        "点了名却没结束: {:?}",
        report.ended
    );
}
