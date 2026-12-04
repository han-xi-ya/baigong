//! 集成测试共用的「改名 cmd 副本」靶子(纪律:零真起 piik、零真监听、零真 GUI)。
//! 为什么用 cmd 副本:hanxi 侧取证靠 Go os/exec 的靶子进程(StdinPipeFacts §1),
//! 百工必须拿一个**进程名可控、行为确定、无需构建新 exe**的靶子 —— 改名的 cmd.exe
//! 正合适:名字唯一(带 tag+pid),`set /p` 阻塞读 stdin 行、EOF 自然收口,
//! 且 ping 类常驻参数给了探活/就绪/强杀的时间窗。**只对本进程自拉的孩子动手**,
//! 收尾统一 reap(taskkill 仅限自有 pid)。

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// 把 cmd.exe 复制成带唯一 tag 的靶 exe,返回路径(测试进程退出前请 remove)。
pub fn cmd_copy(tag: &str) -> PathBuf {
    let windir = std::env::var("Windir").unwrap_or_else(|_| String::from("C:\\Windows"));
    let src = Path::new(&windir).join("System32").join("cmd.exe");
    let dst = std::env::temp_dir().join(format!("bg-{tag}-{}.exe", std::process::id()));
    std::fs::copy(&src, &dst).expect("复制 cmd.exe 作靶子");
    dst
}

/// 收掉靶子进程树(仅限本测试自拉的 pid;红线:不碰任何非自有进程)。
pub fn reap(pid: u32) {
    if pid == 0 {
        return;
    }
    let _ = std::process::Command::new("taskkill")
        .args(["/PID", &pid.to_string(), "/T", "/F"])
        .output();
}

/// 有界等待进程消失。
pub fn wait_dead(pid: u32, ms: u64) -> bool {
    let deadline = Instant::now() + Duration::from_millis(ms);
    while Instant::now() < deadline {
        if !bg_win32::process::is_alive(pid) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    !bg_win32::process::is_alive(pid)
}

/// 有界等待进程在场(冷启动 spawn≠已跑稳,靶子用)。
pub fn wait_alive(pid: u32, ms: u64) -> bool {
    let deadline = Instant::now() + Duration::from_millis(ms);
    while Instant::now() < deadline {
        if bg_win32::process::is_alive(pid) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

/// 从 ChannelSink 的接收端有界轮询一条包含 needle 的行(收集途中所见,便于失败诊断)。
pub fn recv_until(
    rx: &std::sync::mpsc::Receiver<bg_process::PumpLine>,
    needle: &str,
    ms: u64,
) -> (bool, Vec<String>) {
    let mut seen = Vec::new();
    let deadline = Instant::now() + Duration::from_millis(ms);
    while Instant::now() < deadline {
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(pl) => {
                if pl.line.contains(needle) {
                    seen.push(pl.line);
                    return (true, seen);
                }
                seen.push(pl.line);
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    (false, seen)
}

/// 清空接收端并返回全部残留行(断言「之后不再有任何行」用)。
pub fn drain_now(rx: &std::sync::mpsc::Receiver<bg_process::PumpLine>) -> Vec<String> {
    let mut out = Vec::new();
    while let Ok(pl) = rx.try_recv() {
        out.push(pl.line);
    }
    out
}

/// Drop 时删靶 exe 的小管家(靶进程先 reap 再删;删不动就作罢 —— temp 目录可容忍)。
pub struct Target(pub PathBuf);
impl Drop for Target {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
