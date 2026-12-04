//! 探针:shell::open_url 输入校验;shortcut::create_desktop_shortcut 错误/成功路径与自清。
//! 运行:`cargo test -p bg-win32 --release --test shortcut_url_probe -- --nocapture`
//!
//! 判据边界(TROUBLESHOOTING #10 口径):
//! - open_url 只断言非法输入必须 Err(且此时根本不触碰外壳)。**不测成功拉起**——
//!   纪律"不碰机主浏览器";ShellExecuteW 返回值语义(≤32=SE_ERR_*=Err)与 open_path
//!   同通道,已由 shell_registry_probe 覆盖。
//! - 快捷方式成功路径先裸调 desktop_dir 分辨「无桌面环境」与「代码缺陷」:环境拒绝则
//!   降级为"如实 Err + 无残留"断言;环境可用则完整断言创建/同名覆盖,并删除自建 .lnk
//!   与临时目录,桌面零残留。

#![cfg(windows)]

use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use bg_win32::shell::open_url;
use bg_win32::shortcut::{create_desktop_shortcut, desktop_dir};
use bg_win32::Error;

/// pid+纳秒,防并行测试互踩同名。
fn probe_tag() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("系统时钟应晚于纪元")
        .as_nanos();
    format!("{}-{}", std::process::id(), nanos)
}

#[test]
fn open_url_rejects_empty_and_embedded_nul() {
    // 空串:必须 Err,不得把空参数交给外壳。
    let err = open_url("").expect_err("空 URL 必须报错");
    println!("open_url(\"\") -> {err}");
    assert!(
        matches!(err, Error::Encoding(_)),
        "期望输入校验类 Encoding 错误,got {err:?}"
    );

    // 内嵌 NUL:宽字符转换会截断成 "https://example.com" 并把尾巴交给外壳,必须拒。
    let err = open_url("https://example.com\0evil").expect_err("内嵌 NUL 必须报错");
    println!("open_url(nul) -> {err}");
    assert!(
        matches!(err, Error::Encoding(_)),
        "期望输入校验类 Encoding 错误,got {err:?}"
    );
}

#[test]
fn shortcut_rejects_invalid_names_before_any_io() {
    // 名字是文件名主干:空/NUL/分隔符/盘符冒号一律拒,防借名越出桌面目录。
    // 名校验先于 target 检查,故传不存在 target 也能专测名字通道,零文件副作用。
    let ghost = std::env::temp_dir().join(format!("bg-win32-probe-name-{}.exe", probe_tag()));
    for bad in ["", "a\\b", "a/b", "a:b", "evil\0tail"] {
        let err = create_desktop_shortcut(bad, &ghost, &std::env::temp_dir())
            .expect_err("非法快捷方式名必须报错");
        println!("create_desktop_shortcut({bad:?}) -> {err}");
        assert!(
            matches!(err, Error::Encoding(_)),
            "非法名 {bad:?} 期望 Encoding 错误,got {err:?}"
        );
    }
    assert!(!ghost.exists(), "名字校验路径不得产生任何文件");
}

#[test]
fn shortcut_missing_target_errors_and_leaves_no_lnk() {
    let tag = probe_tag();
    let name = format!("BgWin32ProbeGhost-{tag}");
    let ghost = std::env::temp_dir().join(format!("bg-win32-probe-ghost-{tag}.exe"));
    assert!(!ghost.exists(), "前置:此目标必须不存在");

    let err = create_desktop_shortcut(&name, &ghost, &std::env::temp_dir())
        .expect_err("目标不存在必须报错,不造指向空气的快捷方式");
    println!("缺失目标 -> {err}");
    match err {
        Error::Win32 { api, code } => {
            assert!(
                api.starts_with("CreateDesktopShortcut"),
                "api 名应标明前置检查,got {api}"
            );
            assert_eq!(code, 2, "语义应为 ERROR_FILE_NOT_FOUND(2)");
        }
        other => panic!("期望 Win32 前置校验映射,got {other:?}"),
    }
    // 残留检查:桌面可解析时,失败路径不得留下 .lnk;桌面不可解析则本就无处可留。
    if let Ok(desktop) = desktop_dir() {
        assert!(
            !desktop.join(format!("{name}.lnk")).exists(),
            "失败路径不得在桌面留下 .lnk"
        );
    }
}

/// 仅这三类 api 视为环境限制(无 COM/无桌面文件夹),其余 Err 都是代码缺陷。
fn env_limited_api(api: &str) -> bool {
    matches!(
        api,
        "SHGetFolderPathW" | "CoInitializeEx" | "CoCreateInstance(CLSID_ShellLink)"
    )
}

/// **会在机主真桌面创建 `BgWin32Probe-<tag>.lnk` 图标**(用完自删)。
/// 正常路径无残留,但**断言中途 panic 就会留一个死图标**,且前置条件要求桌面
/// 无同名文件 —— 一旦残留,下次必红(自我毒化的闸)。故门控(档案 #32)。
///
/// 跑法(需机主点头):`cargo test -p bg-win32 --test shortcut_url_probe -- --ignored`
/// 长期正解:让 `create_desktop_shortcut` 接受显式目标目录注入,测试改写到临时目录,
/// 真桌面路径只留一条 `#[ignore]` 冒烟 —— 排进队列。
#[test]
#[ignore = "会在机主真桌面建 .lnk 图标,中断即留残留,需机主点头后单跑"]
fn shortcut_success_creates_overwrites_and_cleans_up() {
    let tag = probe_tag();
    let name = format!("BgWin32Probe-{tag}");
    let lnk_name = format!("{name}.lnk");

    // 目标:临时目录里的探针文件(快捷方式不要求目标真是有效 PE,存在即可)。
    let tmp = std::env::temp_dir().join(format!("bg-win32-probe-{tag}"));
    fs::create_dir_all(&tmp).expect("建临时目录");
    let target = tmp.join("probe-target.exe");
    fs::write(&target, b"MZ baigong probe").expect("写探针目标文件");

    let desktop = match desktop_dir() {
        Ok(d) => d,
        Err(e) => {
            // 环境降级(TROUBLESHOOTING #10):本机解析不了桌面目录——
            // 只断言 create 同样如实 Err、不谎报 Ok,不硬造成功判据。
            println!("桌面目录不可用,按 #10 降级: {e}");
            let err =
                create_desktop_shortcut(&name, &target, &tmp).expect_err("桌面不可用时不得谎报 Ok");
            println!("create_desktop_shortcut 如实报错: {err}");
            let _ = fs::remove_dir_all(&tmp);
            return;
        }
    };
    let lnk_expected = desktop.join(&lnk_name);
    assert!(
        !lnk_expected.exists(),
        "前置:桌面不应已有同名快捷方式({lnk_expected:?})"
    );

    let outcome = create_desktop_shortcut(&name, &target, &tmp);
    match outcome {
        Ok(lnk) => {
            let landed = lnk.is_file();
            let right_path = lnk == lnk_expected;
            // 同名覆盖(hanxi 同口径):第二次创建必须仍 Ok 且指向同一路径。
            let again = create_desktop_shortcut(&name, &target, &tmp);
            let overwritten = matches!(&again, Ok(p) if *p == lnk_expected) && lnk.is_file();
            // 自清:先删再断言,断言炸了也不留残。
            let removed = fs::remove_file(&lnk).is_ok();
            let _ = fs::remove_dir_all(&tmp);
            assert!(landed, "返回的 .lnk 必须真实落盘: {lnk:?}");
            assert!(right_path, "返回路径应为 {lnk_expected:?},got {lnk:?}");
            assert!(overwritten, "同名再创建应覆盖成功,got {again:?}");
            assert!(removed, "测试自清失败,.lnk 删除不掉: {lnk:?}");
            assert!(!lnk.exists(), "清理后桌面不得残留 .lnk");
        }
        Err(Error::Win32 { api, code }) if env_limited_api(api) => {
            // 环境降级:COM 未装配/桌面文件夹被策略拒绝——如实记录,不放宽代码缺陷判据。
            println!("环境拒绝({api} code={code:#010X}),按 #10 降级为失败路径断言");
            assert!(!lnk_expected.exists(), "环境失败也不得在桌面留下 .lnk");
            let _ = fs::remove_dir_all(&tmp);
        }
        Err(e) => {
            let _ = fs::remove_dir_all(&tmp);
            panic!("目标存在且名合法时的非环境类失败,疑似代码缺陷: {e:?}");
        }
    }
}
