//! airsnip 真机集成测试(Guard 全链,按上游真实行为建模)。
//!
//! 事实(2026-12-03 本机实证):
//!
//! - 全局单实例交接:第二实例(含改名副本)≤500ms 自灭,动作一律经"在场那个";
//! - 控制面 = airsnip.hidden 消息窗 WM_COMMAND(40003=设置);
//! - 送达判据 = airsnip.settings 窗出现(不看 PostMessage 返回值)。
//!
//! 外部实例纪律:只探只唤、绝不投退出 —— 有用户实例在场时全程不碰进程生死。
//! 无该件/无实例在场的环境自动跳过。

#![cfg(windows)]

use std::path::PathBuf;

use bg_artifact::spec::{Messenger, ProcessRule};
use bg_process::{Guard, Lifecycle};

const SRC: &str = r"E:\System\桌面\工具\hanxi\bin\hanxidata\versions\airsnip_0.14.0\airsnip.exe";
const CLASS_HIDDEN: &str = "airsnip.hidden";
const CLASS_SETTINGS: &str = "airsnip.settings";
const CMD_SETTINGS: u32 = 40003;

fn rule() -> ProcessRule {
    ProcessRule {
        exe: "airsnip.exe".into(),
        args: vec![],
        window_class: Some(CLASS_HIDDEN.into()),
        window_title_like: None,
        mutex: None,
        messenger: Some(Messenger::WinCommand),
        data_relocate: None,
    }
}

/// 用例 1:外部实例分档 + start 不重复 spawn(交接现实下必须短路)。
#[test]
fn airsnip_external_tier() {
    if PathBuf::from(SRC)
        .parent()
        .map(|p| !p.exists())
        .unwrap_or(true)
    {
        eprintln!("SKIP: hanxi airsnip 不在场");
        return;
    }
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        let dir = PathBuf::from(SRC).parent().unwrap().to_path_buf();
        let mut g = Guard::new("ext-probe".into(), dir, rule());
        let st = g.probe().await.unwrap();
        match st.lifecycle {
            Lifecycle::External => {
                println!("EXT: 用户实例 pid={:?} 分档 External ✓", st.pid);
                // start 必须短路成接管,不 spawn(全局单实例,起了也是白死)
                let pid = g.start().await.unwrap();
                assert_eq!(Some(pid), st.pid, "start 未接管外部实例");
                println!("EXT: start 接管 pid={pid} 零 spawn ✓");
            }
            Lifecycle::Stopped | Lifecycle::Absent => {
                println!("EXT: 无实例在场({:?}),交接验证交给用例 2", st.lifecycle);
            }
            other => panic!("外部探测分档异常: {other:?}"),
        }
    });
}

/// 用例 2:命令通道真机送达(有实例在场 → 对"在场那个"投 40003,
/// 以 settings 窗出现为判据;开完面板即关,零进程副作用)。
#[test]
fn airsnip_command_channel_real() {
    let hidden = bg_win32::window::windows_by_class(CLASS_HIDDEN, None);
    let Some(&hwnd) = hidden.first() else {
        eprintln!("SKIP: 无 airsnip 实例在场(命令通道留给自有实例场景)");
        return;
    };
    let pid = bg_win32::window::window_pid(hwnd);
    assert_ne!(pid, 0, "消息窗无属主?");
    println!("CMD: 在场实例 pid={pid}(hidden 窗定位,非进程名)");

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        let dir = PathBuf::from(SRC).parent().unwrap().to_path_buf();
        let g = Guard::new("cmd-probe".into(), dir, rule());
        // own_pid=None → send_command 经 find_external(类名通道)命中该实例
        let posted = g.send_command(CMD_SETTINGS);
        let panel = bg_win32::window::wait_for_class(CLASS_SETTINGS, pid, 5000);
        println!("CMD: posted={posted} settings窗={panel:?}");
        assert!(posted, "WM_COMMAND 未入队");
        assert!(
            panel.is_some(),
            "settings 窗未出现(送达判据失败:UIPI/权限/上游改版?)"
        );

        // 收口:关面板(不是关实例!)
        if let Some(ph) = panel {
            let _ = bg_win32::window::post_close(ph);
        }
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        let gone = bg_win32::window::windows_by_class(CLASS_SETTINGS, Some(pid)).is_empty();
        println!("CMD: 面板已关={gone}");
        assert!(
            bg_win32::process::is_alive(pid),
            "外部实例必须活着(只唤不杀)"
        );
    });
}

/// 用例 4:外部实例的 stop 绝不动进程 —— 只摘分档。
/// (自有实例的优雅停/兜底强杀由用例 3 覆盖;这里守"不误杀用户进程"这条红线)
#[test]
fn airsnip_external_stop_never_kills() {
    let hidden = bg_win32::window::windows_by_class(CLASS_HIDDEN, None);
    let Some(&hwnd) = hidden.first() else {
        eprintln!("SKIP: 无外部实例在场(外部停止语义留给在场环境)");
        return;
    };
    let pid = bg_win32::window::window_pid(hwnd);
    assert_ne!(pid, 0);
    let dir = PathBuf::from(SRC).parent().unwrap().to_path_buf();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        let mut g = Guard::new("ext-stop".into(), dir, rule());
        let st = g.probe().await.unwrap();
        assert_eq!(
            st.lifecycle,
            Lifecycle::External,
            "本用例只在外部实例在场时有意义,得 {:?}",
            st.lifecycle
        );
        // stop 必须短路(own_pid=None):不投 WM_CLOSE、不 kill_tree
        g.stop().await.unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        assert!(
            bg_win32::process::is_alive(pid),
            "外部实例被 stop 杀掉了(红线破防)"
        );
        println!("EXT-STOP: stop 后外部 pid={pid} 仍存活 ✓(只摘分档)");
    });
}

/// 用例 3:自有实例全链 —— 仅当**无任何 airsnip 在场**时才有意义
/// (有在场者,我方 spawn 必交接自灭,属上游语义而非缺陷)。跳过即如实记录。
#[test]
fn airsnip_owned_lifecycle() {
    let Some(src) = PathBuf::from(SRC).exists().then_some(PathBuf::from(SRC)) else {
        eprintln!("SKIP: hanxi airsnip 不在场");
        return;
    };
    if !bg_win32::window::windows_by_class(CLASS_HIDDEN, None).is_empty() {
        eprintln!("SKIP: 有用户实例在场 —— 自有链留待清场环境(不强杀外部)");
        return;
    }
    let dir = std::env::temp_dir().join(format!("baigong_airsnip_it_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(&src, dir.join("airsnip_it.exe")).unwrap();

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        let mut g = Guard::new("own-lifecycle".into(), dir.clone(), rule());
        let pid = g.start().await.expect("start");
        println!("OWN: spawn pid={pid}");
        let st = g.probe().await.unwrap();
        assert_eq!(st.lifecycle, Lifecycle::Running);
        let hidden = bg_win32::window::wait_for_class(CLASS_HIDDEN, pid, 5000);
        assert!(hidden.is_some(), "hidden 消息窗 5s 未出现");
        let posted = g.send_command(CMD_SETTINGS);
        let panel = bg_win32::window::wait_for_class(CLASS_SETTINGS, pid, 5000);
        assert!(posted && panel.is_some(), "settings 未送达");
        if let Some(h) = panel {
            let _ = bg_win32::window::post_close(h);
        }
        g.stop().await.unwrap();
        assert!(!bg_win32::process::is_alive(pid), "优雅停失效");
        assert!(
            bg_win32::process::pids_by_name("airsnip_it.exe").is_empty(),
            "残留"
        );
    });
    let _ = std::fs::remove_dir_all(&dir);
    println!("OWN: 全链绿");
}
