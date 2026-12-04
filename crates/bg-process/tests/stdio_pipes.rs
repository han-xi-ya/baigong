//! stdin 写端通道执行面取证(TASKS-PIIK.md §2 #1/#4/#9 的管道时序与句柄取舍)。
//! 靶子 = 改名 cmd 副本(见 common/mod.rs);**零真起 piik、零真监听、零真 GUI**。

mod common;

use bg_artifact::spec::ProcessRule;
use bg_process::{ChannelSink, Guard};
use common::*;

/// 规则骨架:exe 指向靶副本(在 temp 目录),其余字段全默认(= 未声明)。
fn rule_for(exe_name: &str, args: Vec<String>) -> ProcessRule {
    ProcessRule {
        exe: exe_name.into(),
        args,
        ..Default::default()
    }
}

/// **全链形状**:stdin 写入 → 子进程消费 → stdout 行泵 → sink 收行;
/// **EOF 传播**双向验证:
/// ① 子进程在父侧 close stdin 后才收口(证明父持的写端是它 stdin 的最后一个引用);
/// ② 泵在子进程退出后随即见 EOF 收线(证明**父侧子端原句柄在 CreateProcessW 后
///    立即关了** —— 不关则写端引用永不归零,读泵永等不到 EOF,
///    取证 StdinPipeFacts §1「不关的后果」的运行时反证)。
#[tokio::test]
async fn stdin_line_roundtrip_and_eof_propagation() {
    let dst = cmd_copy("stdio");
    let name = dst.file_name().unwrap().to_string_lossy().into_owned();
    let dir = dst.parent().unwrap().to_path_buf();
    // 两段 set /p:第一段吃我们写的行,第二段只有 EOF 能放行
    let rule = rule_for(
        &name,
        vec![
            "/v:on".into(),
            "/c".into(),
            "set /p A=&echo L1:!A!&set /p B=&echo L2:tail".into(),
        ],
    );
    let (sink, rx) = ChannelSink::new(256);
    let mut g = Guard::new("stdio-e2e".into(), dir, rule).with_log_sink(sink);
    let pid = g.start().await.expect("spawn 靶子");
    let t = Target(dst);
    assert!(g.stdin_open(), "sink 在场即有三管道(with_stdio 需求位)");
    // 取证:父保留端(跨代持有的 stdin 写端)**不得带继承位**
    // (bg-win32 make_stdio 的百工新增防御;GetHandleInformation 只查本进程自有句柄)
    let raw = g.stdin_raw().expect("写端在位");
    assert_eq!(
        bg_win32::spawn::handle_inheritable(raw),
        Some(false),
        "父用 stdin 写端仍是可继承句柄"
    );

    g.write_stdin(b"hello\n").expect("同步写一行");
    let (hit, seen) = recv_until(&rx, "L1:hello", 5000);
    assert!(hit, "stdin→子→stdout→泵→sink 断链,途中所见: {seen:?}");

    // 此刻进程必须还活着(第二只 set /p 在等):信令没投,自然不该退
    assert!(
        bg_win32::process::is_alive(pid),
        "只投了一行,靶子不该提前收场"
    );

    // close stdin → 写端引用归零 → 子进程见 EOF → set /p B= 放行 → cmd 自然退出(码 0)
    g.close_stdin();
    assert!(!g.stdin_open());
    assert!(wait_dead(pid, 5000), "close stdin 后靶子没走 EOF 收口道");

    // L2 行必须泵得着(子进程退出前写出;父侧写端副本已关,读端见尾即 EOF)
    let (hit2, seen2) = recv_until(&rx, "L2:tail", 3000);
    assert!(hit2, "EOF 前的尾行丢了: {seen2:?}");
    let leftover = drain_now(&rx);
    assert!(
        leftover.iter().all(|l| !l.contains("读取中断")),
        "正常收口不该报断流: {leftover:?}"
    );
    drop(t);
}

/// **追加式 env 注入**(§2 #4;hanxi `proc.go:45`/`instance.go:170`
/// `append(os.Environ(), spec.Env...)`):注入项在场 **且** 继承项(SystemRoot)也在场
/// —— 拿「整份替换」实现的注入会剥掉现环境,这条从两头夹死。
#[tokio::test]
async fn env_injection_is_appended_not_replacing() {
    let dst = cmd_copy("env");
    let name = dst.file_name().unwrap().to_string_lossy().into_owned();
    let dir = dst.parent().unwrap().to_path_buf();
    let mut rule = rule_for(&name, vec!["/c".into(), "set".into()]);
    rule.env = vec![("BGTESTVAR".to_string(), "hello-env".to_string())];
    let (sink, rx) = ChannelSink::new(4096);
    let mut g = Guard::new("env-e2e".into(), dir, rule).with_log_sink(sink);
    let pid = g.start().await.expect("spawn 靶子");
    let t = Target(dst);

    let (hit, seen) = recv_until(&rx, "BGTESTVAR=hello-env", 8000);
    assert!(hit, "注入项缺席: {seen:?}");
    // 注入断言必须在子进程收口(= 泵见 EOF,所有行都已进通道)之后一次收齐,
    // 否则 SystemRoot 这类排在 dump 尾部的行会输给付费竞态
    assert!(wait_dead(pid, 8000), "cmd /c set 没跑完");
    let all = seen
        .into_iter()
        .chain(rx.try_iter().map(|p| p.line))
        .collect::<Vec<_>>();
    assert!(
        all.iter()
            .any(|l| l.to_lowercase().starts_with("systemroot=")),
        "继承环境被剥(替换式注入回归): 共 {} 行",
        all.len()
    );
    drop(t);
}

/// **无 sink 也要 drain**:三管道照建、泵照跑(只不发布)。
/// 断言形状 = 靶子正常收口(若没有 drain,`cmd /c type bigfile` 这种输出体量的靶子
/// 会把 4-8KB 管道写满然后吊死)。
#[tokio::test]
async fn pump_drains_even_without_sink() {
    let dst = cmd_copy("drain");
    let name = dst.file_name().unwrap().to_string_lossy().into_owned();
    let dir = dst.parent().unwrap().to_path_buf();
    // 造一个 ~100KB 的行文件(远超匿名管道默认缓冲):type 它,不 drain 必卡死
    let big = std::env::temp_dir().join(format!("bg-drain-{}.txt", std::process::id()));
    std::fs::write(&big, vec![b'x'; 100 * 1024]).expect("写大文件");
    let rule = rule_for(&name, vec!["/c".into(), format!("type {}", big.display())]);
    // quit_signal=StdinLine 逼出 with_stdio(无 log_sink)
    let mut rule = rule;
    rule.quit_signal = bg_artifact::spec::QuitSignal::StdinLine;
    let mut g = Guard::new("drain-e2e".into(), dir, rule);
    let pid = g.start().await.expect("spawn");
    let _t = Target(dst);
    // type 瞬间吐完 100KB:要么被 drain 吃掉、要么管道满把 cmd 吊死。
    // 我们主动关 stdin 无济于事(cmd 不看 stdin)—— 判据就是「自己退没退」。
    let gone = wait_dead(pid, 8000);
    let _ = std::fs::remove_file(&big);
    let _ = g.stop().await; // 没退也收尸(强杀),不泄到测试外
    assert!(gone, "cmd 被自己 100KB 输出吊死 = 无 sink 时泵没有 drain");
}

/// **代际不续旧管**:stop 收口即释放 stdin 通道;二代 start 拿到的是**新的一代**
/// (代际号 +1、通道重建)。hanxi 用「上一代 Wait 收口才许新代」保证
/// (`instance.go:307-309` errBusy),百工同款纪律在 [`Guard::start`] 换代入口执行
/// (release_generation_handles)。句柄值本身不可比(Windows 会复用句柄数值),
/// 所以钉的是**账目序**:一代收口 = 通道清 + 二代起步 = 通道新 + 代=2。
#[tokio::test]
async fn generation_change_rebuilds_pipes() {
    let dst = cmd_copy("regen");
    let name = dst.file_name().unwrap().to_string_lossy().into_owned();
    let dir = dst.parent().unwrap().to_path_buf();
    let mut rule = rule_for(&name, vec!["/c".into(), "ping -n 60 127.0.0.1 >nul".into()]);
    rule.quit_signal = bg_artifact::spec::QuitSignal::StdinLine;
    let mut g = Guard::new("regen".into(), dir, rule);
    let pid1 = g.start().await.expect("一代");
    assert!(g.stdin_open(), "StdinLine 一代必有通道");
    assert_eq!(g.generation(), 1);
    g.stop().await.unwrap();
    assert!(wait_dead(pid1, 8000), "一代未收口");
    assert!(
        !g.stdin_open(),
        "stop 后 stdin 通道必须已关(旧管不许活到下一代)"
    );

    // 二代:新通道、代际 2(若续用旧管道,写端早随一代 drop 关了,这里必是 Err)
    let pid2 = g.start().await.expect("二代");
    assert!(g.stdin_open());
    assert_eq!(g.generation(), 2, "代际计数没抬");
    g.write_stdin(b"x\n")
        .expect("二代写端必须可用(不是已关的旧管)");
    g.stop().await.unwrap();
    assert!(wait_dead(pid2, 8000));
    let _t = Target(dst);
}
