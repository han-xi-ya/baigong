//! 真靶端到端(**默认不跑**):`cargo test -p bg-app --test terminate_real -- --ignored --nocapture`
//!
//! 为什么要 `#[ignore]`:这条会真的 `TerminateProcess` 一个进程,并依赖本机的
//! `bg-win32::terminate` 内核路径。副作用红线(档案 #32)要求**绝不碰机主在用的程序**,
//! 所以靶子是**自己复制、自己拉起、自己收掉**的 `cmd.exe` 改名副本
//! (形制照 `crates/bg-win32/src/terminate.rs:1463-1520` 的 `test_support`,那份是
//! `pub(crate)` + `cfg(test)`,本 crate 引不到,故在此自带同款脚手架)。
//!
//! 界面那一侧的确认框/回执分流**不在这里验** —— 那部分已经由
//! `tests/ui_navigation.rs::terminate_scenarios` 用合成 `TargetInfo` 钉住,零真杀。

#![cfg(windows)]

use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

/// 自 spawn 自清的靶子:`%TEMP%\bg_real_ui_<pid>.exe` 跑 60 次 ping(无自有顶层窗 →
/// 引擎会走 `ForcedNoWindow` 那一档,正是"优雅通道没处可投"的真实形状)。
struct Target {
    child: Child,
    path: PathBuf,
}

impl Target {
    fn spawn(tag: &str) -> Self {
        let windir = std::env::var("WINDIR").expect("WINDIR");
        let src = PathBuf::from(windir).join("System32\\cmd.exe");
        // 名字带 tag + 本进程 pid:同一次 cargo 跑里多个用例并发 spawn 才不撞同一个
        // 副本(上一版两个用例共用一个文件名,第二个 copy 直接吃到共享违反 code=32)。
        let name = format!("bg_real_{tag}_{}.exe", std::process::id());
        let dst = std::env::temp_dir().join(&name);
        std::fs::copy(&src, &dst).expect("复制 cmd.exe 改名靶子");
        // CREATE_NO_WINDOW(0x08000000):不闪黑框,机主桌面零可见变化
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let child = Command::new(&dst)
            .args(["/c", "ping", "-n", "60", "127.0.0.1"])
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("拉起靶子");
        Self { child, path: dst }
    }

    fn pid(&self) -> u32 {
        self.child.id()
    }
}

impl Drop for Target {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        for _ in 0..50 {
            if std::fs::remove_file(&self.path).is_ok() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }
}

use std::os::windows::process::CommandExt;

/// 引擎层两步协议在**真进程**上的形状:probe 出身份 → 立即强杀 → 靶子确实不在了。
/// 断言的都是回执字段,不看"应该成功"的乐观推断。
#[test]
#[ignore = "真杀进程(自 spawn 的 cmd 副本):cargo test -p bg-app --test terminate_real -- --ignored --nocapture"]
fn probe_then_kill_real_target() {
    let target = Target::spawn("probe");
    let pid = target.pid();
    let info = bg_process::terminate::probe(pid).expect("自己的靶子该探得出身份");
    assert_eq!(info.pid, pid);
    assert!(
        info.image_path
            .as_deref()
            .is_some_and(|p| p.eq_ignore_ascii_case(&target.path.to_string_lossy())),
        "身份回显必须是靶子自己的路径:{info:?}"
    );
    assert!(info.denied.is_none(), "改名副本不该命中拒杀名单");
    assert!(info.killable(), "在场 + 有路径 + 不在名单 = 可杀");

    let report = bg_process::terminate::terminate_external(
        &info,
        bg_win32::terminate::TerminateMode::Immediate,
        bg_app::host_view::TERMINATE_ACTOR,
    )
    .expect("Err = 根本没动手,这里必须动手了");
    assert!(
        report.stage.forced(),
        "Immediate 档必走强杀:{}",
        report.stage.label()
    );
    assert!(report.ended.contains(&pid), "回执要念出实际结束的 pid");
    assert!(report.forced.contains(&pid));
    // 口径(任务书 §1-4):默认**只结束点名的那一个**。cmd 副本拉起来的 ping 是子孙,
    // 它只该进 `survivors` 报告,不会被顺手杀掉 —— 上一版把这条断成"该杀干净",
    // 那才是与引擎立场相反的期望(2026-12-04 真靶跑出来才暴露)。
    assert!(
        report.survivors.iter().all(|s| s.pid != pid),
        "目标自己不许留在 survivors 里:{:?}",
        report.survivors
    );
    assert!(
        report.failures.is_empty(),
        "强杀不该有失败项:{:?}",
        report.failures
    );

    // 回执话术在真数据上也成立(任务书 §3):说清结束了哪一个、走了强杀分支;
    // 有剩(子孙在场)→ 色档必须降成危险档,不许是绿色成功
    let (text, tone) = bg_app::host_view::terminate_receipt(&info, &report);
    assert!(
        text.contains(&format!("pid {pid}")) && text.contains("强杀"),
        "{text}"
    );
    assert_eq!(
        tone,
        if report.survivors.is_empty() { 3 } else { 1 },
        "有剩就不许落在绿色档:{text}"
    );
    assert!(
        !bg_win32::process::is_alive(pid),
        "回执说结束了,进程就该不在场"
    );
}

/// 没有先探测就没有执行资格:**结构上**做不到(引擎入参是 `TargetInfo`,不是 pid)。
/// 这一条钉的是"泵/别的调用方绕不过身份回显"。
#[test]
#[ignore = "同上:需要真进程;跑法见文件头"]
fn stale_token_reports_mismatch_not_silent_kill() {
    let target = Target::spawn("stale");
    let mut info = bg_process::terminate::probe(target.pid()).expect("探测自己的靶子");
    // 伪造身份:换个路径再说它是同一个 pid(引擎的二次复核必须拦下)
    info.image_path = Some("d:\\evil\\copy.exe".to_string());
    let err = bg_process::terminate::terminate_external(
        &info,
        bg_win32::terminate::TerminateMode::Immediate,
        "test",
    )
    .expect_err("身份不符就该拒手");
    assert!(
        bg_win32::process::is_alive(target.pid()),
        "拒手 = 靶子还活着,没被偷杀"
    );
    let text = bg_app::host_view::terminate_error_text(&err);
    assert!(
        text.contains("重新扫描") || text.contains("看不清它是谁"),
        "{text}"
    );
}
