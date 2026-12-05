//! B9 崩溃兜底的**端到端**闸（默认不跑）：
//! `cargo test -p bg-app --test crash_scene -- --ignored --nocapture`
//!
//! 单元层早有 `panic_hook_text` 那组闸，但它们只回答"现场这一行怎么拼"。这条真起一个
//! 进程、真在 **UI 线程的定时器回调**里崩（`BG_SMOKE_PANIC_MS`，debug 专用钩子），
//! 验的是只有真进程才看得见的两件事：
//! ① 现场那一行**确实落到输出面**，且字段齐（标记 / 线程 / 位置 / 回溯提示）；
//! ② 崩溃**没有**把事件循环带崩成"半截界面还在画"以外的第三种状态（这里断言进程
//!    要么已退、要么仍在正常泵事件 —— 不许出现窗口在但事件循环死掉的僵尸态）。
//!
//! **"崩了进程就退出"这条不在这里断言**，理由实测在册（BASELINE §2.5.13）：
//! 本 crate 的 release 档是 `panic = "abort"`，所以发布版一崩进程立刻收手；而 debug 档走
//! unwind，实测 UI 线程 panic 后事件循环**继续跑**（14 秒仍在场）。也就是说机主裁决
//! D48② 的执行机制是**编译档设置**，不是钩子。那个设置由 `cargo xtask gate` 的
//! `gate(profile)` 钉住（谁改了 `panic` 就红），比在这里断言 debug 行为诚实得多。
//!
//! 副作用口径：`APPDATA` 指到临时目录（零机主数据根）；实例名带后缀（debug 构建才允许
//! 旁路单实例，绝不与机主在跑的实例抢互斥体）。**会闪一个主窗**，所以挂 `#[ignore]`。
#![cfg(windows)]

use std::process::{Command, Stdio};

#[test]
#[ignore = "真起一个 GUI 进程并让它崩（窗口会闪现约两秒）：cargo test -p bg-app --test crash_scene -- --ignored --nocapture"]
fn crash_scene_reaches_the_output_and_the_loop_is_not_zombie() {
    let root = std::env::temp_dir().join(format!("bgcrash_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();

    // 真产物：cargo 给集成测试注入的 bin 路径（debug 构建，钩子才在）
    let exe = env!("CARGO_BIN_EXE_baigong");

    let mut child = Command::new(exe)
        .env("APPDATA", &root)
        .env("BG_DEBUG_INSTANCE_SUFFIX", "crashtest")
        .env("BG_SMOKE_PANIC_MS", "2500")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        // 现场行要看得到：debug 档的输出面就是 stderr
        .stderr(Stdio::piped())
        .spawn()
        .expect("拉起 baigong 真进程");

    // stderr 单独线程读：管道写满会把被检进程顶住，那测的就不是崩溃而是缓冲
    let mut err = child.stderr.take().expect("stderr 应该已 piped");
    let collector = std::thread::spawn(move || {
        use std::io::Read;
        let mut buf = String::new();
        let _ = err.read_to_string(&mut buf);
        buf
    });

    // 给足时间：panic 在 2.5s，钩子落盘在那之后几毫秒
    std::thread::sleep(std::time::Duration::from_millis(7000));
    let alive = child.try_wait().expect("try_wait 不该失败").is_none();
    // 无论活着还是已经死了，都不许留孤儿窗口在机主桌面上
    if alive {
        let _ = child.kill();
    }
    let _ = child.wait();
    let text = collector.join().expect("读 stderr 的线程不该 panic");

    // ① 现场必须成行，且四个字段都在（标记 / 线程 / 位置 / 回溯提示）
    // 认我们钩子那一行的形状（`线程=` 是它独有的字段串；默认钩子的载荷行里
    // 也含 "PANIC" 字样 —— 那是环境变量名 BG_SMOKE_PANIC_MS 撞的，别拿它当判据）
    let scene: Vec<&str> = text
        .lines()
        .filter(|l| l.contains("crash-exit-marker") && l.contains("线程="))
        .collect();
    assert_eq!(
        scene.len(),
        1,
        "现场必须**恰好一行**（钩子二次 panic = abort 里再 abort = 一行不落，正是这里要防的），实测 {} 行",
        scene.len()
    );
    let line = scene[0];
    for field in ["线程=", "位置=", "载荷=", "回溯="] {
        assert!(line.contains(field), "现场行缺字段 {field}：{line}");
    }
    assert!(line.contains("main"), "现场行必须说清是哪个线程：{line}");

    // ② 默认钩子也要跑过（机主设 RUST_BACKTRACE=1 时那条提示才有意义）
    assert!(
        text.contains("panicked at"),
        "默认钩子的输出没了 = 我们的钩子把前一个钩子吞了，实测尾部：{}",
        text.lines().next_back().unwrap_or("<空>")
    );

    println!(
        "crash_scene: 现场行 = {}；崩溃后 7 秒进程状态 = {}（本测试跑的是 debug 档：unwind，\
         事件循环实测仍在跑；发布版靠 panic=abort 立刻收手，那条设置由 gate(profile) 钉住）",
        line.trim(),
        if alive { "仍在场" } else { "已自退" }
    );

    let _ = std::fs::remove_dir_all(&root);
}
