//! 本地 CI 闸门:`cargo xtask check` = gate(方向+unsafe+方言+体积+release档) + facts + fmt --check + clippy -D + test。
//! (cargo-deny 接入为波 1 事项,骨架期用本 crate 的依赖方向闸门顶位。)
//!
//! 两条**不进 `check`** 的手动命令:`cargo xtask perf`(要真起 release 产物)与
//! `cargo xtask release --check`(要读 GitHub/git,且只看发布链;它一个发布动作都不做)。

mod gate;
mod perf;
mod release;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("check");
    let code = match cmd {
        "check" => run(&["gate", "facts", "fmt", "clippy", "test"]),
        "gate" => {
            let mut bad = gate::layers();
            bad = bad.max(gate::unsafe_gate());
            bad = bad.max(gate::dialect());
            bad = bad.max(gate::size());
            bad = bad.max(gate::profile());
            if bad == 0 {
                println!("gate: ALL OK");
            }
            bad
        }
        "facts" => gate::facts(),
        "perf" => perf::run(&args[1..]),
        "release" => release::run(&args[1..]),
        "fmt" => cargo(&["fmt", "--all", "--check"]),
        "clippy" => cargo(&[
            "clippy",
            "--workspace",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ]),
        "test" => cargo(&["test", "--workspace"]),
        other => {
            eprintln!(
                "usage: cargo xtask [check|gate|facts|perf|release --check|fmt|clippy|test]  (got {other})"
            );
            2
        }
    };
    std::process::exit(code);
}

fn run(cmds: &[&str]) -> i32 {
    for c in cmds {
        let code = dispatch(c);
        if code != 0 {
            return code;
        }
    }
    0
}

fn dispatch(c: &str) -> i32 {
    match c {
        "gate" => {
            let mut bad = gate::layers();
            bad = bad.max(gate::unsafe_gate());
            bad = bad.max(gate::dialect());
            bad = bad.max(gate::size());
            bad = bad.max(gate::profile());
            bad
        }
        "facts" => gate::facts(),
        "perf" => perf::run(&[]),
        "fmt" => cargo(&["fmt", "--all", "--check"]),
        "clippy" => cargo(&[
            "clippy",
            "--workspace",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ]),
        "test" => cargo(&["test", "--workspace"]),
        _ => 2,
    }
}

fn cargo(args: &[&str]) -> i32 {
    println!("$ cargo {}", args.join(" "));
    match std::process::Command::new("cargo").args(args).status() {
        Ok(s) => s.code().unwrap_or(1),
        Err(e) => {
            eprintln!("spawn cargo failed: {e}");
            1
        }
    }
}
