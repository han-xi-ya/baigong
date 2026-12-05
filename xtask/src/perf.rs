//! 资源闸（**手动跑**）：`cargo xtask perf`
//!
//! 为什么单独一个子命令而不并进 `check`：它要**真起一个 GUI 进程**并采样十几秒，
//! 还会与机主自己开着的实例撞单实例互斥体（release 档没有调试旁路）。把这些放进
//! 每次 `check` 都会跑的闸群里，就是拿别人的机器当测试台。
//!
//! 它验的是 README/D18 那条常驻预算：`空闲工作集 ≤ 120 MiB`。
//! 口径写死在这里，免得每次口头争论"哪个内存数"：
//! - 取 Windows 的 **WorkingSet**（任务管理器"工作集(内存)"那一列，含共享页），
//!   这是"进程实际占着多少物理内存"的答案；
//! - 顺带报 **Private**（专用工作集，任务管理器默认列那个）——机主平时看到的 19.9 MB
//!   就是这一档，两个数都对，口径不同；
//! - 采样窗口 = 启动后静置到稳态，之后每 2 秒一次共 6 次；**取最大值**判预算，
//!   并给出首末差值（漂移）。差值只报告不判红：短窗口测不出慢性泄漏，
//!   拿它当闸会把"启动期正常涨落"误判成泄漏。
//!
//! 副作用纪律：`APPDATA` 指到临时目录（零机主数据根）；进程是**本命令自己起的**，
//! 结束一定收掉；机主在跑的实例只读不碰。

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Instant;

/// 空闲常驻工作集预算（MiB）。**单源就在这儿**，文档侧由 `facts` 闸对表（键 `mem-budget-mib`）。
/// 出处：README「首版 ≤15 MB / 常驻 ≤120 MB」与 DECISIONS D18 的正式候选档。
/// 实测参照：2026-12-06 夜间批 10 时，普通窗口空闲工作集 47.7 MiB（专用 22.3 MiB，
/// 峰值 70.6 MiB，连续 4 分钟零漂移）—— 预算很宽，但"宽"不等于没人会把它用掉。
pub const MEM_BUDGET_MIB: u64 = 120;

/// 采样次数与间隔（秒）。6×2s 足够把启动期的分配抖完，又不至于让一次闸门跑到分钟级。
const SAMPLES: usize = 6;
const INTERVAL_MS: u64 = 2000;

/// 长窗口档（`cargo xtask perf --soak [分钟]`，默认 30）：每 60 秒采一次。
/// 为什么要这一档：短窗口只回答"现在占多少"，回答不了机主问的那句
/// **“后续会继续增长吗”** —— 慢性泄漏只有把时间轴拉长才现形。
/// 判据口径不变：**预算仍按工作集最大值判**，漂移只报告；
/// 但漂移在这里有了意义：`末 - 首` 与逐次序列一起给，涨不涨、什么时候停，看图说话。
const SOAK_INTERVAL_MS: u64 = 60_000;
const SOAK_DEFAULT_MINUTES: u64 = 30;
/// 启动后先静置这么久再采（首帧渲染、总览装配、雷达第一轮都在里面）。
const SETTLE_MS: u64 = 8000;

struct Sample {
    working_set_mib: f64,
    private_mib: f64,
    threads: usize,
}

pub fn run(argv: &[String]) -> i32 {
    // `--soak [分钟]`：长窗口漂移档；`--with-perf` 是老调用方的兼容位（无参数即短采）
    let mut soak: Option<u64> = None;
    // 索引游标而不是 peekable：peek 与 next 同时借 `it` 会被借用检查拒掉
    let mut i = 0usize;
    while i < argv.len() {
        if argv[i] == "--soak" {
            let next = argv.get(i + 1).and_then(|v| v.parse::<u64>().ok());
            soak = Some(next.unwrap_or(SOAK_DEFAULT_MINUTES).max(1));
            i += if next.is_some() { 2 } else { 1 };
            continue;
        }
        i += 1;
    }
    run_impl(soak)
}

fn run_impl(soak: Option<u64>) -> i32 {
    let exe = PathBuf::from("target/release/baigong.exe");
    if !exe.is_file() {
        eprintln!(
            "perf: SKIP —— {} 不在。这条闸测的是**发布产物**，先跑 `cargo build --release --workspace`。",
            exe.display()
        );
        return 1;
    }
    let root = std::env::temp_dir().join(format!("bgperf_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    if let Err(e) = std::fs::create_dir_all(&root) {
        eprintln!("perf: 临时数据根建不起来：{e}");
        return 1;
    }

    println!(
        "perf: 起发布产物（临时数据根 {}），静置 {SETTLE_MS} ms…",
        root.display()
    );
    let mut child = match Command::new(&exe)
        .env("APPDATA", &root)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            eprintln!("perf: 拉不起来：{e}");
            let _ = std::fs::remove_dir_all(&root);
            return 1;
        }
    };
    let pid = child.id();

    // 单实例互斥体：机主自己开着百工时，我这个会立刻退出（release 档没有调试旁路，
    // 这是**故意的** —— 不许有第二个实例偷偷改机主的账）。这里如实报，不假装测过了。
    std::thread::sleep(std::time::Duration::from_millis(1500));
    if let Some(st) = child.try_wait().expect("try_wait 不该失败") {
        eprintln!(
            "perf: SKIP —— 进程 {pid} 起来 1.5 秒就退了（退出码 {:?}）。绝大多数原因是**机主自己开着百工**：\n\
             release 档共用同一个互斥体，第二个实例必须退出。要么请机主先退出旧实例，要么这条闸今天就别跑。",
            st.code()
        );
        let _ = std::fs::remove_dir_all(&root);
        return 1;
    }

    std::thread::sleep(std::time::Duration::from_millis(
        SETTLE_MS.saturating_sub(1500),
    ));

    let mut samples: Vec<Sample> = Vec::new();
    let started = Instant::now();
    let (rounds, interval) = match soak {
        Some(mins) => {
            println!(
                "perf: 长窗口档 —— 每 {} 秒采一次，共 {} 次（约 {} 分钟）。窗口会一直在桌面上，这是本档的代价。",
                SOAK_INTERVAL_MS / 1000,
                mins,
                mins
            );
            (mins as usize, SOAK_INTERVAL_MS)
        }
        None => (SAMPLES, INTERVAL_MS),
    };
    for i in 0..rounds {
        if i > 0 {
            std::thread::sleep(std::time::Duration::from_millis(interval));
        }
        match sample(pid) {
            Some(s) => samples.push(s),
            None => {
                // 出声要出到底：退码 + 它自己那份日志的最后几行。
                // "读不到进程"这种半截话正是档案 #25 那一族 —— 只说现象不说事实。
                let code = child.try_wait().ok().flatten().map(|s| s.code());
                let log = std::fs::read_dir(root.join("baigongdata").join("logs"))
                    .ok()
                    .and_then(|rd| rd.flatten().next())
                    .map(|e| {
                        let text = std::fs::read_to_string(e.path()).unwrap_or_default();
                        let all: Vec<&str> = text.lines().collect();
                        let from = all.len().saturating_sub(4);
                        all[from..].join(" ⏎ ")
                    })
                    .unwrap_or_default();
                let who = list_by_name();
                let why = sample_verbose(pid);
                eprintln!(
                    "perf: 第 {} 次采样读不到进程 {pid}；退出码={code:?}；同名进程实况=[{who}]；采样器实况={why}；它那份日志尾部：{log}",
                    i + 1
                );
                break;
            }
        }
    }

    // 收尸：本命令自己起的孩子，必须自己收干净
    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_dir_all(&root);

    if samples.len() < 3 {
        eprintln!("perf: 有效采样不足 3 次，判不了 —— 不算通过");
        return 1;
    }
    let max_ws = samples.iter().fold(0.0f64, |a, s| a.max(s.working_set_mib));
    let first = samples.first().unwrap().working_set_mib;
    let last = samples.last().unwrap().working_set_mib;
    let priv_max = samples.iter().fold(0.0f64, |a, s| a.max(s.private_mib));
    let threads = samples.last().unwrap().threads;
    let drift = last - first;
    let n = samples.len();
    let secs = started.elapsed().as_secs_f32();
    println!(
        "perf: {n} 次采样（{secs:.1}s 窗口）工作集 max={max_ws:.1} MiB 首={first:.1} 末={last:.1} \
         漂移={drift:+.1} MiB；专用 max={priv_max:.1} MiB；线程={threads}"
    );
    if soak.is_some() {
        // 逐次序列直接摊开：机主要的是"到底涨不涨、什么时候停"，一个汇总数答不了
        let seq = samples
            .iter()
            .map(|s| format!("{:.1}", s.working_set_mib))
            .collect::<Vec<_>>()
            .join(" → ");
        println!("perf: 逐次工作集(MiB)：{seq}");
        let tail = samples.len().saturating_sub(1);
        if tail >= 2 {
            let quiet = &samples[tail / 2..];
            let qmax = quiet.iter().fold(0.0f64, |a, s| a.max(s.working_set_mib));
            let qmin = quiet.iter().fold(1e9f64, |a, s| a.min(s.working_set_mib));
            println!(
                "perf: 后半程（抖完启动期之后）区间 {qmin:.1}–{qmax:.1} MiB，跨度 {:.1} MiB \
                 —— 跨度小就是涨到头了，不是还在涨",
                qmax - qmin
            );
        }
    }
    if max_ws > MEM_BUDGET_MIB as f64 {
        println!(
            "perf: 违规 —— 空闲工作集 {max_ws:.1} MiB 超预算 {MEM_BUDGET_MIB} MiB（README/D18 常驻档）"
        );
        return 1;
    }
    println!(
        "perf: OK —— 空闲工作集 {max_ws:.1} MiB ≤ 预算 {MEM_BUDGET_MIB} MiB（余量 {:.1} MiB）。\
         漂移只报告不判红：6×2s 的窗口测不出慢性泄漏，别拿它当闸。",
        MEM_BUDGET_MIB as f64 - max_ws
    );
    0
}

/// 诊断用：按进程名列出现场（PID + 启动时刻）。采样读不到 `child.id()` 时，
/// 这条能立刻分清"进程真没了"还是"我手里的号不对"。
fn list_by_name() -> String {
    let out = Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "Get-Process baigong -ErrorAction SilentlyContinue | ForEach-Object { \"$($_.Id)@$($_.StartTime.ToString('HH:mm:ss'))\" }",
        ])
        .stdin(Stdio::null())
        .output();
    match out {
        Ok(o) => String::from_utf8_lossy(&o.stdout)
            .trim()
            .replace('\n', "; "),
        Err(e) => format!("powershell 起不来:{e}"),
    }
}

/// 采样脚本单源（`sample` 与失败诊断 `sample_verbose` 必须跑同一段，否则诊断在骗人）。
///
/// 输出**一行一个值**，不靠分隔符转义：上一版想用 PowerShell 的 `` `t `` 制表符，
/// 但反引号转义在**单引号串里不生效**，实测拿回来的是字面量 `22.6`t9`t25` ——
/// 三个数挤成一行、按制表符切不开，采样就整条判不了。少一层转义 = 少一类静默错。
fn script_for(pid: u32) -> String {
    format!(
        "$p=Get-Process -Id {pid} -ErrorAction SilentlyContinue; if($p){{ \
         [math]::Round($p.WorkingSet64/1MB,1); \
         [math]::Round($p.PrivateMemorySize64/1MB,1); $p.Threads.Count }}"
    )
}

/// 三行 → 一个样本；行数不够或不是数都返回 `None`（判不了就出声，不猜）。
fn parse_sample(text: &str) -> Option<Sample> {
    let mut it = text.lines().map(str::trim).filter(|l| !l.is_empty());
    let working_set_mib = it.next()?.parse().ok()?;
    let private_mib = it.next()?.parse().ok()?;
    let threads = it.next()?.parse().ok()?;
    if it.next().is_some() {
        return None; // 多出来的行 = 输出面不是我们认的那个形状
    }
    Some(Sample {
        working_set_mib,
        private_mib,
        threads,
    })
}

/// 一次采样：PowerShell 拿 WorkingSet64 / PrivateMemorySize64 / 线程数。
/// 不引新依赖（这是 Windows-only 工程，`Get-Process` 就是最直白的口径）。
fn sample(pid: u32) -> Option<Sample> {
    let script = script_for(pid);
    let out = Command::new("powershell")
        .args(["-NoProfile", "-Command", &script])
        .stdin(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    parse_sample(&text)
}

/// 采样失败时把同一段脚本的原始 stdout/stderr/退码端出来 —— "读不到进程"这种半截话
/// 分不清是进程没了还是采样器坏了（档案 #25 同族：只报现象不报事实）。
fn sample_verbose(pid: u32) -> String {
    let script = script_for(pid);
    match Command::new("powershell")
        .args(["-NoProfile", "-Command", &script])
        .stdin(Stdio::null())
        .output()
    {
        Ok(o) => format!(
            "退码={:?} stdout={:?} stderr={:?}",
            o.status.code(),
            String::from_utf8_lossy(&o.stdout).trim(),
            String::from_utf8_lossy(&o.stderr).trim()
        ),
        Err(e) => format!("powershell 起不来:{e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 认的输出形状：三行、每行一个值。
    #[test]
    fn sample_parses_the_three_line_shape() {
        let s = parse_sample("22.6\r\n9.1\r\n25\r\n").expect("三行必须认得");
        assert_eq!(s.working_set_mib, 22.6);
        assert_eq!(s.private_mib, 9.1);
        assert_eq!(s.threads, 25);
    }

    /// 上一版踩的坑钉住：PowerShell 单引号串里 `` `t `` 不转义，三个数会挤成**一行**。
    /// 那种形状必须判"读不出"，不许把 `22.6`t9`t25` 当成工作集 22.6 后**静默**继续算。
    #[test]
    fn single_line_with_literal_backtick_t_is_not_a_sample() {
        assert!(
            parse_sample("22.6`t9`t25").is_none(),
            "挤成一行的旧形状必须失败，不许猜出数来"
        );
    }

    /// 行数不够 / 多了 / 不是数，一律 None —— 判不了就出声，不报一个像样的假数字。
    #[test]
    fn malformed_output_is_rejected_not_guessed() {
        assert!(parse_sample("").is_none(), "空输出");
        assert!(parse_sample("22.6\n9.1").is_none(), "少一行");
        assert!(parse_sample("22.6\n9.1\n25\n7").is_none(), "多一行");
        assert!(parse_sample("N/A\n9.1\n25").is_none(), "第一行不是数");
        assert!(parse_sample("22.6\n9.1\nabc").is_none(), "线程数不是数");
    }

    /// 脚本单源：采样与失败诊断必须跑同一段文本，否则诊断在骗人。
    #[test]
    fn script_carries_the_pid_and_no_delimiter_escape() {
        let s = script_for(4242);
        assert!(s.contains("-Id 4242"), "pid 要注进去：{s}");
        assert!(!s.contains("`t"), "不许再靠反引号转义分隔：{s}");
        // 三个分号 = `取进程` / `if 里第 1、2 个取值` 各处一个；第 3 个值靠 PowerShell 的
        // 尾表达式输出。分隔符只出现在语句边界，**不在输出面**（输出面是一行一个值）。
        assert_eq!(
            s.chars().filter(|c| *c == ';').count(),
            3,
            "语句分隔符数量变了，说明输出形状被改动过：{s}"
        );
    }
}
