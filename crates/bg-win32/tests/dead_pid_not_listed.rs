//! 钉住 `bg_win32::process::pids_by_name` 的名单口径:**不在场的进程不得出现在名单里**。
//! 运行:`cargo test -p bg-win32 --test dead_pid_not_listed -- --nocapture`
//!
//! 背景(2026-12-04 真机回归):`crates/bg-process/tests/airsnip_real.rs` 的
//! `airsnip_owned_lifecycle` 在"残留"断言上假红 —— 自有实例已被优雅停(`is_alive` 已为 false),
//! 按名枚举仍非空。洞在 `pids_by_name` 原先把 CreateToolhelp32Snapshot 的命中直接当名单吐出去:
//! **快照是候选生成器,不是在场判据**。本机实测把这个窗口的位置钉在两处(详见函数文档):
//! 1. 快照"取到即定格",全表枚举要花几毫秒 → 返回的名单天然是"几毫秒前的世界"
//!    (PowerShell P/Invoke 采样抓到过一轮"裸快照列出该 pid,随后 `OpenProcess` 已给出
//!    真实退出码");
//! 2. 反向的"死后长期挂在表上"**不存在**:自然退出 / 挂起态 `TerminateProcess` / 16 进程同批
//!    被作业带走,三种形状合计约 400 轮 µs~5ms 粒度采样,`is_alive` 翻否后的下一张快照都不再
//!    列出该 pid —— 残影只活在**终结过程中**(`OpenProcess` 已报 87 而表项未摘),进程越厚越宽
//!    (airsnip 是 GUI 多线程,正好是最宽那一档)。
//!
//! 所以三条路径各钉一件事(靶子 = 系统 `cmd.exe` 的**改名副本**:名字唯一 → 枚举结果只可能是它,
//! 不撞机主进程;全程不依赖 airsnip、不碰机主桌面):
//! 1. 自然退出 → 在场阶段名单必含它(复核不许误杀活进程),再跨过退出边界逐轮判不变式;
//! 2. 挂起态强杀(`CREATE_SUSPENDED` + `TerminateProcess`)→ 无作业兜底杀的形状;
//! 3. 16 个同镜像靶子挂进一个 KILL_ON_JOB_CLOSE 作业后关作业 → 复刻 `Guard::kill_tree` 那一刻,
//!    并复钉 S4(全树终结、孤儿 = 0)。
//!
//! 测试侧判据走**自带的快照枚举**(独立见证,形制照 `tests/spike_s4.rs` 自带 `is_running`):
//! 若拿生产函数当见证,洞被堵住的同时也就看不见洞了。

#![cfg(windows)]

use std::path::PathBuf;
use std::time::{Duration, Instant};

use bg_win32::jobobject::Job;
use bg_win32::process::{
    is_alive, pids_by_name, resume, spawn, terminate, wait_exit, SpawnOptions,
};

/// 独立见证:自行 CreateToolhelp32Snapshot,返回命中 `exe_name`(小写比较)的
/// `(pid, 父 pid)` 列表 —— **不做任何存活复核、也不开进程句柄**(开句柄会给被观察对象
/// 添引用,污染要量的那个窗口),形制照 `tests/spike_s4.rs` 自带 `is_running` 的做法:
/// 测试侧判据不借生产函数,否则洞被堵住的同时也就看不见洞了。
fn raw_snapshot(exe_name: &str) -> Vec<(u32, u32)> {
    use std::ffi::c_void;
    #[repr(C)]
    struct ProcessEntry32W {
        dw_size: u32,
        cnt_usage: u32,
        th32_process_id: u32,
        th32_default_heap_id: usize,
        th32_module_id: u32,
        cnt_threads: u32,
        th32_parent_process_id: u32,
        pc_pri_class_base: i32,
        dw_flags: u32,
        sz_exe_file: [u16; 260],
    }
    unsafe extern "system" {
        fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> *mut c_void;
        fn Process32FirstW(snap: *mut c_void, entry: *mut ProcessEntry32W) -> i32;
        fn Process32NextW(snap: *mut c_void, entry: *mut ProcessEntry32W) -> i32;
        fn CloseHandle(h: *mut c_void) -> i32;
    }
    let want = exe_name.to_lowercase();
    let mut out = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(0x0000_0002 /* TH32CS_SNAPPROCESS */, 0);
        if snap.is_null() || snap as isize == -1 {
            return out;
        }
        let mut entry = std::mem::zeroed::<ProcessEntry32W>();
        entry.dw_size = std::mem::size_of::<ProcessEntry32W>() as u32;
        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                let end = entry.sz_exe_file.iter().position(|&c| c == 0).unwrap_or(0);
                let n = String::from_utf16_lossy(&entry.sz_exe_file[..end]);
                if n.to_lowercase() == want {
                    out.push((entry.th32_process_id, entry.th32_parent_process_id));
                }
                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
    }
    out
}

fn probe_path(tag: &str) -> PathBuf {
    let windir = std::env::var("WINDIR").expect("WINDIR");
    // cmd.exe 的改名副本:名字带测试进程 pid,全局唯一,枚举结果无歧义
    let src = PathBuf::from(windir).join("System32\\cmd.exe");
    let name = format!("bg_{tag}_{}.exe", std::process::id());
    let dst = std::env::temp_dir().join(&name);
    std::fs::copy(&src, &dst).expect("复制 cmd.exe 改名靶子");
    dst
}

/// 密集自旋跨过**退出边界**,每轮都断言不变式:**`is_alive` 已判不在场的 pid 不得进名单**。
///
/// 轮内顺序刻意是"真值 → 名单":先 `is_alive(pid)`,**再**调 `pids_by_name`。
/// "不在场"是单调事实(进程不会复活),真值读在前,之后的名单若还认它,只能是名单口径错。
/// 这条时序与 `airsnip_real.rs` 的失败形状逐字同构:那里是 `is_alive(自有 pid)` 已 false,
/// 紧接着 `pids_by_name` 非空。
/// **为什么判据不能用"我方句柄拿到了真实退出码"**:实测本机,进程被终结后表项随最后一个
/// 线程死透即摘(自然退出/挂起态 TerminateProcess/16 进程同批被作业带走,三种形状自旋数百轮
/// 均未观测到"已拿到退出码仍被列出"),但**终结过程中** `OpenProcess` 会先失败
/// (实测 err=87)而表项仍在 —— `is_alive` 走的就是 `OpenProcess`,于是"说已退、快照仍列着"
/// 这一档真能撞上:那正是快照(候选生成器)被当成在场判据时的假阳性。
/// 返回撞上的"已判不在场仍被裸快照列出"次数。
fn spin_across_exit(name: &str, pid: u32, cap: Duration) -> usize {
    let start = Instant::now();
    let mut ghosts = 0usize;
    let mut samples = 0usize;
    loop {
        let gone = !is_alive(pid);
        let raw = raw_snapshot(name);
        let list = pids_by_name(name);
        samples += 1;
        let listed = raw.iter().any(|&(p, _)| p == pid);
        if gone {
            assert!(
                !list.contains(&pid),
                "is_alive 已判不在场的 pid {pid}({name})出现在 pids_by_name 名单里:\
                 快照被当成在场判据的洞复发 → {list:?}"
            );
            if let Some(&(ghost, ppid)) = raw.iter().find(|&&(p, _)| p == pid) {
                ghosts += 1;
                println!("残影: pid={ghost} 父={ppid} is_alive=false 名单={list:?}");
            }
        }
        if (gone && !listed) || start.elapsed() > cap {
            println!("自旋 {samples} 轮:撞上残影 {ghosts} 次(is_alive 说没、裸快照仍列出)");
            return ghosts;
        }
    }
}

/// 路径 1:自然退出的进程不得进名单(同时钉住"在场时必须在名单里",防复核把名单筛成空)。
#[test]
fn pids_by_name_excludes_naturally_exited_process() {
    let dst = probe_path("dead_pin_natural");
    let name = dst.file_name().unwrap().to_string_lossy().into_owned();
    let opts = SpawnOptions {
        working_dir: None,
        args: vec![
            "/c".into(),
            "ping".into(),
            "-n".into(),
            "3".into(),
            "127.0.0.1".into(),
        ],
        suspend_for_job: false,
        new_group: false,
        ..Default::default() // 新增字段取默认=行为不变
    };
    let spawned = spawn(&dst, &opts).expect("spawn 靶子");
    let pid = spawned.pid;

    // 在场阶段:裸快照与生产名单都必须命中它(复核没误杀活进程)
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let list = pids_by_name(&name);
        if list.contains(&pid) {
            assert!(is_alive(pid), "名单说有、is_alive 说没:同一判据源自相矛盾");
            assert!(
                raw_snapshot(&name).iter().any(|&(p, _)| p == pid),
                "名单命中却不在裸快照里(不可能:名单是快照的子集)"
            );
            println!("在场: pid={pid} 名单/快照双命中 ✓");
            break;
        }
        assert!(
            Instant::now() < deadline,
            "靶子 5s 未出现在名单里(spawn/枚举断了?)"
        );
        std::thread::sleep(Duration::from_millis(20));
    }

    // 跨过退出边界密集采样:不变式(is_alive 说没 → 名单不认)每轮都判
    spin_across_exit(&name, pid, Duration::from_secs(10));
    let code = wait_exit(&spawned.process, 20_000)
        .expect("wait_exit")
        .expect("靶子超时未退出");
    assert_ne!(
        code, 259,
        "靶子退出码恰为 259:命中已知歧义档,本用例无法判残影"
    );
    assert!(!is_alive(pid), "wait_exit 已回但 is_alive 仍报在场");
    println!("已退: pid={pid} 退出码={code} is_alive=false");

    // 收口:残影散尽后两条口径都该干净
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if raw_snapshot(&name).is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(
        pids_by_name(&name).is_empty(),
        "靶子已彻底注销,名单仍非空:{:?}",
        pids_by_name(&name)
    );
    drop(spawned);
    let _ = std::fs::remove_file(&dst);
}

/// 路径 2:主线程从未跑起来就被兜底杀的进程同样不得进名单。
/// 覆盖 `bg_win32::process::terminate`(无作业场景的兜底杀)与 `suspend_for_job` 的组合形状:
/// 这类 pid 的退出码由我方指定,最容易被"快照还在列它"骗成外部实例在场。
#[test]
fn pids_by_name_excludes_terminated_suspended_process() {
    let dst = probe_path("dead_pin_kill");
    let name = dst.file_name().unwrap().to_string_lossy().into_owned();
    let opts = SpawnOptions {
        working_dir: None,
        args: vec![
            "/c".into(),
            "ping".into(),
            "-n".into(),
            "60".into(),
            "127.0.0.1".into(),
        ],
        suspend_for_job: true, // CREATE_SUSPENDED:不 resume,直接兜底杀
        new_group: false,
        ..Default::default() // 新增字段取默认=行为不变
    };
    let spawned = spawn(&dst, &opts).expect("spawn 挂起靶子");
    let pid = spawned.pid;
    terminate(&spawned.process, 0xDEAD).expect("TerminateProcess");
    // 自旋跨过终结边界:名单在任何一轮都不许认它(残影能否撞上取决于本机终结速度,
    // 故这里不对 ghosts 计数下硬要求,硬要求由路径 1 承担)
    let ghosts = spin_across_exit(&name, pid, Duration::from_secs(3));
    let code = wait_exit(&spawned.process, 5_000)
        .expect("wait_exit")
        .expect("挂起靶子超时未终结");
    assert_eq!(code, 0xDEAD, "兜底杀退出码没落到我方指定值");
    assert!(!is_alive(pid), "TerminateProcess 已回但 is_alive 仍报在场");
    println!("挂起态强杀 pid={pid} 退出码={code:#X}:持句柄期间残影命中 {ghosts} 次,名单零命中 ✓");
    assert!(!pids_by_name(&name).contains(&pid));
    drop(spawned);
    let _ = std::fs::remove_file(&dst);
}

/// 路径 3(**生产形状的钉**):一批同镜像靶子(16 个,各自再拉一个 ping 子进程)全挂进
/// 一个 KILL_ON_JOB_CLOSE 作业,然后关作业句柄 —— 逐字复刻 `Guard::kill_tree` 的那一刻:
/// 挂起→assign→resume 同序,孙进程靠继承进作业(在场阶段 `active_processes` 远大于 16 即证)。
/// 每轮顺序 = 真值(`is_alive`)在前、名单在后 → 已判不在场的 pid 一次都不许出现在名单里;
/// 顺带复钉 S4:关作业后 16 个全部终结、裸快照最终归零(孤儿 = 0)。
/// **实测(2026-12-04)**:`is_alive` 翻否与表项摘除落在同一轮采样粒度内,薄进程这里
/// 撞不到残影 —— 本用例的硬判据是"名单 ⊆ 快照 ∩ 在场"这条不变式与 S4 收口,
/// 残影计数只作观测打印。
#[test]
fn job_close_residue_never_in_name_list() {
    const N: usize = 16;
    let dst = probe_path("dead_pin_job");
    let name = dst.file_name().unwrap().to_string_lossy().into_owned();
    let job = Job::create_kill_on_close().expect("CreateJobObject");
    let opts = SpawnOptions {
        working_dir: None,
        args: vec![
            "/c".into(),
            "ping".into(),
            "-n".into(),
            "600".into(),
            "127.0.0.1".into(),
        ],
        suspend_for_job: true, // 挂起→入作业→唤醒:与 Guard::start 同序,无逃逸窗口
        new_group: false,
        ..Default::default() // 新增字段取默认=行为不变
    };
    let mut kids = Vec::new();
    for _ in 0..N {
        let s = spawn(&dst, &opts).expect("spawn 靶子");
        job.assign(s.process.raw()).expect("assign 进作业");
        resume(&s.thread).expect("resume");
        kids.push(s);
    }
    let pids: Vec<u32> = kids.iter().map(|k| k.pid).collect();

    // 在场阶段:名单必须一次吐齐 N 个(复核不许漏活进程)
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        let list = pids_by_name(&name);
        if pids.iter().all(|p| list.contains(p)) {
            println!(
                "在场:{N} 个靶子全在名单里(作业活跃进程数={})",
                job.active_processes()
            );
            break;
        }
        assert!(
            Instant::now() < deadline,
            "靶子 15s 未全部现身名单:{list:?}"
        );
        std::thread::sleep(Duration::from_millis(50));
    }

    // 关作业 = kill_tree 的那一刻
    drop(job);
    let start = Instant::now();
    let mut ghosts = 0usize;
    let mut samples = 0usize;
    loop {
        // 真值先行:`is_alive` 已判不在场的 pid 集合单调增长(进程不会复活),
        // 之后的名单若还认它,就是"快照当在场判据"的假阳性
        let gone: Vec<u32> = pids.iter().copied().filter(|p| !is_alive(*p)).collect();
        let raw = raw_snapshot(&name);
        let list = pids_by_name(&name);
        samples += 1;
        let gone_count = gone.len();
        for &pid in &gone {
            assert!(
                !list.contains(&pid),
                "作业带走途中 pid {pid}({name})的 is_alive 已判否,名单却仍认它在场 → \
                 名单={list:?} 已判不在场={gone:?}"
            );
            if let Some(&(ghost, ppid)) = raw.iter().find(|&&(p, _)| p == pid) {
                ghosts += 1;
                println!("残影: pid={ghost} 父={ppid} is_alive=false 名单={list:?}");
            }
        }
        if gone_count == N && raw.is_empty() {
            break;
        }
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "关作业 20s 后仍有靶子未散:不在场={gone_count}/{N} 快照={:?}",
            raw.iter().map(|&(p, _)| p).collect::<Vec<_>>()
        );
    }
    println!(
        "关作业后 {samples} 轮采样:撞上残影 {ghosts} 次(is_alive 说没、裸快照仍列出),终态快照归零 ✓"
    );
    // 本机实测(2026-12-04 两轮 × 16 进程同批被作业带走):`is_alive` 翻否与表项摘除
    // 落在同一轮采样粒度内,**从未**撞上残影 → 这里不把 `ghosts > 0` 设成硬前提
    // (那会让用例看机器脸色)。真正的钉是上面每轮的不变式:真值读在前,名单认它就是洞。
    // 决策表(Alive/Unknown/Gone 三档如何映射到名单)由 `src/process.rs` 的
    // `tests::keep_present_drops_only_confirmed_exited` 用注入探针确定性钉死。
    if ghosts == 0 {
        println!(
            "提示:本轮没撞上残影窗口 —— 本机 `is_alive` 翻否与表项摘除同粒度;去掉存活复核后,\
             这一形状未必会变红,语义由 process.rs 的决策表单测兜住"
        );
    }
    for k in &kids {
        assert!(!is_alive(k.pid), "pid {} 随作业没死 = S4 判据破了", k.pid);
    }
    drop(kids);
    let _ = std::fs::remove_file(&dst);
}

/// 不存在的 pid 不该被任何档放行(名单口径 + is_alive 口径)。
#[test]
fn pids_by_name_of_absent_name_is_empty() {
    assert!(pids_by_name("bg_no_such_proc_ever.exe").is_empty());
    assert!(!is_alive(0));
    assert!(!is_alive(u32::MAX));
}
