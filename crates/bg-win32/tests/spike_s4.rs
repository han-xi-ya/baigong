//! S4 spike(JobObject + kill-on-close):进程树终结、孤儿=0(dlv 级验证)。
//! 运行:`cargo test -p bg-win32 --release --test spike_s4 -- --nocapture`
//!
//! 流程(hanxi instance.Engine 语义 1:1):
//! 1. Job::create_kill_on_close
//! 2. powershell CREATE_SUSPENDED 起父 → job.assign → resume
//! 3. 父内 Start-Process 起孙(cmd ping 120 次)—— 未显式 assign,验证**作业继承**
//! 4. active_processes ≥ 2 证明孙在作业内
//! 5. drop(Job) → kill-on-close 全树终结
//! 6. 2s 后双 pid 复查:OpenProcess 失败或已退出 = 死;仍在跑 = 孤儿 FAIL

#![cfg(windows)]

use std::path::PathBuf;

use bg_win32::jobobject::Job;
use bg_win32::process::{resume, spawn, SpawnOptions};

#[test]
fn s4_kill_on_close_no_orphans() {
    let windir = std::env::var("WINDIR").expect("WINDIR");
    let tmp = std::env::temp_dir().join(format!("baigong_s4_{}.txt", std::process::id()));
    let _ = std::fs::remove_file(&tmp);

    // 1. 作业
    let job = Job::create_kill_on_close().expect("CreateJobObject");

    // 2-3. 父:powershell 写(自己 pid + 孙 cmd pid)到文件,然后长睡
    let script = format!(
        "$c = Start-Process cmd -WindowStyle Hidden -PassThru -ArgumentList '/c ping -n 120 127.0.0.1 >nul'; \
         ($PID.ToString() + ' ' + $c.Id) | Out-File -Encoding ascii '{}'; \
         Start-Sleep -Seconds 120",
        tmp.display()
    );
    let opts = SpawnOptions {
        working_dir: None,
        args: vec!["-NoProfile".into(), "-Command".into(), script],
        suspend_for_job: true, // S4 流程:挂起→入作业→唤醒,无逃逸窗口
        new_group: false,
        ..Default::default() // 新增字段取默认=行为不变
    };
    let parent = spawn(
        &PathBuf::from(windir).join("System32\\WindowsPowerShell\\v1.0\\powershell.exe"),
        &opts,
    )
    .expect("spawn powershell");
    job.assign(parent.process.raw()).expect("assign to job");
    resume(&parent.thread).expect("resume");
    println!("父 pid={} 孙=待读", parent.pid);

    // 等 pid 文件
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    let child_pid = loop {
        if let Ok(s) = std::fs::read_to_string(&tmp) {
            let mut it = s.split_whitespace().filter_map(|x| x.parse::<u32>().ok());
            if let (Some(self_pid), Some(child)) = (it.next(), it.next()) {
                if self_pid == parent.pid && child != 0 {
                    break child;
                }
            }
        }
        assert!(std::time::Instant::now() < deadline, "pid 文件超时未出现");
        std::thread::sleep(std::time::Duration::from_millis(100));
    };
    println!("孙 pid={child_pid}");

    // 4. 孙未显式 assign,但作业继承 → 活跃数 ≥ 2(父 powershell + 孙 cmd;Start-Process 中间态可能 3)
    let active = job.active_processes();
    println!("作业活跃进程数 = {active}");
    assert!(active >= 2, "孙未进作业(继承断裂): active={active}");
    assert!(is_running(child_pid), "孙本应活着");

    // 5. 终结:关父线程句柄无用 —— 必须关**作业句柄**才触发 kill-on-close;
    //    生产语义 = Guard 持 Job,退出编排 drop。这里模拟 drop。
    drop(job);
    std::thread::sleep(std::time::Duration::from_millis(1500));

    // 6. 孤儿=0 判定
    let p_alive = is_running(parent.pid);
    let c_alive = is_running(child_pid);
    println!("终结后:父 alive={p_alive} 孙 alive={c_alive}");
    let _ = std::fs::remove_file(&tmp);
    assert!(!p_alive, "父进程存活 = kill-on-close 失效");
    assert!(!c_alive, "孤儿进程存活 = 进程树终结失败(S4 判据不过)");
}

/// OpenProcess(查询) + WaitForSingleObject(0):true = 仍在跑。
fn is_running(pid: u32) -> bool {
    use std::ffi::c_void;
    const SYNCHRONIZE: u32 = 0x0010_0000;
    const PROCESS_QUERY_LIMITED: u32 = 0x1000;
    const WAIT_TIMEOUT: u32 = 0x0000_0102;
    unsafe extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
        fn WaitForSingleObject(h: *mut c_void, ms: u32) -> u32;
        fn CloseHandle(h: *mut c_void) -> i32;
    }
    unsafe {
        let h = OpenProcess(SYNCHRONIZE | PROCESS_QUERY_LIMITED, 0, pid);
        if h.is_null() {
            return false; // 打开失败 = pid 不存在(已死且句柄释放)或权限不足
        }
        let r = WaitForSingleObject(h, 0);
        CloseHandle(h);
        r == WAIT_TIMEOUT
    }
}
