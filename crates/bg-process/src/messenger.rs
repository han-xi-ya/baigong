//! 信使件：**不受治理的一次性拉起**（`spawn_untracked`）。
//!
//! # 为什么单开一枚，而不是复用 `Guard::start`
//!
//! `Guard::start` 的语义是"托管一个常驻实例"：恒建 JobObject、绑 `KILL_ON_JOB_CLOSE`、
//! 换代时收口（`guard.rs:361-372`）。信使要的恰恰是**反面**：
//!
//! · hanxi `markeron/instance/messenger.go:12-18` 原注三条纪律 ——
//!   **不 Wait**（避免阻塞 RPC 最长 8s）、**不进 Job**（不属于托管生命周期）、
//!   **Start 后立即 Release**（句柄交回操作系统）；并且原注明确警告
//!   「此决策理由请勿在后续维护中"好心"改成 Wait，否则冷启动链路将被拖慢」；
//! · `recordly/instance/messenger.go:7-27` 同款（不 Wait、不进 Job、不注入 env）。
//!
//! 所以这一枚**故意不返回任何可等待的东西**：只回 pid（给日志与"发没发出去"这一格事实），
//! 进程句柄与线程句柄在函数内 drop。句柄关闭不等于进程结束 —— Job 没建，
//! 宿主退出时也不会被 `KILL_ON_JOB_CLOSE` 连带杀掉（那正是信使要的：它 5s 内自退，
//! 挂死的主实例才会被它接管，见 hanxi 原注的生命周期描述）。
//!
//! # 与"托管"的分界（不许混用）
//!
//! 想常驻、想随宿主关、想被状态机看见 ⇒ 用 `Guard`；只想"再拉起一次让它的单实例协议
//! 把请求转给已在场的主实例" ⇒ 用这一枚。误用 `Guard` 的后果是具体的：信使会被绑进 Job，
//! 宿主一退出它就被终止，二次拉起等于什么都没发生（屏上表现是"点了没反应"）。

use std::path::{Path, PathBuf};

/// 不受治理的一次性拉起：`CreateProcessW`（不挂起）→ 立即丢弃进程/线程句柄 → 只回 pid。
///
/// `working_dir` 取 exe 所在目录（hanxi `exec.Command(exe)` + `cmd.Dir = filepath.Dir(exe)`
/// 同形制，`messenger.go:20-21`）；不传参数、不注入环境、不建 stdio 管道、不设窗口干预
/// （MarkerOn/Recordly 都是 GUI 子系统程序，hanxi 侧原注同样写明"既不产生控制台窗口，
/// 且需保留其原版行为（零 fork 承诺）"）。
///
/// 失败只有一种：进程起不来（路径不存在、权限、二进制形态不合），
/// 原因原文带回，**不猜**"也许它已经在跑了"。
pub fn spawn_untracked(exe: &Path) -> crate::Result<u32> {
    spawn_untracked_in(exe, None)
}

/// 同一枚的显式工作目录版（测试与特殊落位用；`None` = 取 exe 所在目录）。
pub fn spawn_untracked_in(exe: &Path, working_dir: Option<PathBuf>) -> crate::Result<u32> {
    let dir = working_dir.or_else(|| {
        exe.parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(|p| p.to_path_buf())
    });
    let opts = bg_win32::SpawnOptions {
        working_dir: dir,
        args: Vec::new(),
        // 关键位 1:不挂起 ⇒ 不走 `Job::assign → resume` 那条 S4 流程(建 Job 的入口就在挂起档里)
        suspend_for_job: false,
        // 关键位 2:新进程组(信使与宿主 Ctrl+C 广播隔离;hanxi 侧同族场景用 `new_group`)
        new_group: true,
        // 关键位 3-5:零环境增量、不藏窗(保留原版行为)、不建 stdio 管道
        env: Vec::new(),
        hide_window: false,
        with_stdio: false,
    };
    let spawned = bg_win32::process::spawn(exe, &opts)?;
    let pid = spawned.pid;
    // 关键位 6:句柄立即交回(hanxi `cmd.Process.Release()`)。
    // `Spawned` 里的 `OwnedHandle` 一 drop 就 CloseHandle,进程本身不受影响 ——
    // 这一行就是"不托管"的全部含义,别加 `wait`、别存句柄。
    drop(spawned);
    Ok(pid)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 起不来的路径:如实 `Err`,原因非空(不猜"也许它已经在跑了"、不 panic、不返回 Ok(0))。
    #[test]
    fn spawn_untracked_refuses_a_missing_exe_with_a_nonempty_cause() {
        let e = spawn_untracked(Path::new("C:\\no-such-dir\\no-such-exe.exe"))
            .expect_err("不存在的路径必须拒,不许演成成功");
        assert!(!e.to_string().is_empty(), "拒语为空 = 没人能知道出了什么事");
    }

    /// **接口形状闸**(编译期成立,跑一次只是把它挂进测试面):返回值只有 pid。
    /// 钉住的失败模式很具体 —— hanxi `messenger.go:12-18` 的原注写着
    /// 「请勿在后续维护中"好心"改成 Wait，否则冷启动链路将被拖慢」；
    /// 一旦有人把签名改成回句柄/回可等待对象,这个 `fn` 指针的赋值当场编译不过。
    #[test]
    fn the_signature_hands_out_only_a_pid() {
        let shape: fn(&Path) -> crate::Result<u32> = spawn_untracked;
        let shape_in: fn(&Path, Option<PathBuf>) -> crate::Result<u32> = spawn_untracked_in;
        // 两个入口都在,且都只回 pid —— 没有句柄、没有 wait、没有 Job
        let _ = (shape, shape_in);
    }

    /// 工作目录缺省档:取 exe 所在目录（hanxi `cmd.Dir = filepath.Dir(exe)` 同形制）。
    /// 这里只验"目录推导本身"，不真起进程（真起进程属于 `bg-win32` 的 spawn 判据面）。
    #[test]
    fn default_working_dir_is_the_exe_directory() {
        let exe = Path::new("C:\\tools\\markeron\\MarkerOn.exe");
        let got = exe.parent().map(|p| p.to_path_buf());
        assert_eq!(
            got.as_deref(),
            Some(std::path::Path::new("C:\\tools\\markeron")),
            "缺省工作目录必须是 exe 同级目录"
        );
        // 根路径没有父目录 ⇒ None（不拿 "." 或空串冒充一个工作目录）
        assert!(Path::new("C:\\")
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .is_none());
    }
}
