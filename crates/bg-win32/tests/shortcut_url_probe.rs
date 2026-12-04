//! 探针:shell::open_url 输入校验;shortcut 的创建(临时目录注入)、回读、失败分类。
//! 运行:`cargo test -q -p bg-win32 --test shortcut_url_probe`
//!
//! 判据边界(TROUBLESHOOTING #10 口径):
//! - open_url 只断言非法输入必须 Err(且此时根本不触碰外壳)。**不测成功拉起**——
//!   纪律"不碰机主浏览器";ShellExecuteW 返回值语义(≤32=SE_ERR_*=Err)与 open_path
//!   同通道,已由 shell_registry_probe 覆盖。
//! - 快捷方式**成功路径写注入目录**(bg_win32::shortcut::create_shortcut_in),默认测试
//!   对机主桌面零副作用(档案 #32);真桌面只留一条 `#[ignore]` 冒烟(见其文档的跑法)。
//!   成功判据 = `.lnk` 真落盘 + `read_shortcut` 回读的 target/work_dir/description
//!   与写入值一致 —— 回执说"建好了"必须有文件里的证据,不是 COM 没报错就算数。

#![cfg(windows)]

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use bg_win32::shell::open_url;
use bg_win32::shortcut::{create_desktop_shortcut, create_shortcut_in, desktop_dir, read_shortcut};
use bg_win32::Error;

/// pid+纳秒,防并行测试互踩同名。
fn probe_tag() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("系统时钟应晚于纪元")
        .as_nanos();
    format!("{}-{}", std::process::id(), nanos)
}

/// 临时根目录(自带清理责任),与机主桌面无关。
fn tmp_root(kind: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("bg-win32-{kind}-{}", probe_tag()));
    fs::create_dir_all(&p).expect("建临时目录");
    p
}

/// 造一个"目标 exe":快捷方式不要求目标真是有效 PE,存在即可。
fn fake_exe(dir: &Path, name: &str) -> PathBuf {
    fs::create_dir_all(dir).expect("建版本目录");
    let p = dir.join(name);
    fs::write(&p, b"MZ baigong probe").expect("写探针目标文件");
    p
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
    // 名字是文件名主干:空/NUL/分隔符/盘符冒号一律拒,防借名越出目录边界。
    // 名校验先于 target 检查,故传不存在 target 也能专测名字通道,零文件副作用。
    let ghost = std::env::temp_dir().join(format!("bg-win32-probe-name-{}.exe", probe_tag()));
    for bad in ["", "a\\b", "a/b", "a:b", "evil\0tail"] {
        let err = create_shortcut_in(&std::env::temp_dir(), bad, &ghost, &std::env::temp_dir())
            .expect_err("非法快捷方式名必须报错");
        println!("create_shortcut_in({bad:?}) -> {err}");
        assert!(
            matches!(err, Error::Encoding(_)),
            "非法名 {bad:?} 期望 Encoding 错误,got {err:?}"
        );
    }
    assert!(!ghost.exists(), "名字校验路径不得产生任何文件");
}

#[test]
fn shortcut_missing_target_errors_and_leaves_no_lnk() {
    let root = tmp_root("ghost");
    let name = format!("BgWin32ProbeGhost-{}", probe_tag());
    let ghost = root.join("no-such.exe");
    assert!(!ghost.exists(), "前置:此目标必须不存在");

    let err = create_shortcut_in(&root, &name, &ghost, &root)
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
    assert!(
        fs::read_dir(&root).expect("读临时目录").count() == 0,
        "失败路径不得留下任何文件"
    );
    fs::remove_dir_all(&root).expect("清理临时目录");
}

/// **成功路径主判据(零桌面副作用)**:`create_shortcut_in` 写注入目录,再用
/// `read_shortcut`(IShellLinkW::GetPath 系)回读核对 target/工作目录/名称。
/// 这条也顺带证明 0x80040154 已修:CoCreateInstance 拿的是注册表里 "Shortcut"
/// 那个类工厂({00021401-…},windows::Win32::UI::Shell::ShellLink),不是手抄的假 CLSID。
/// 任何 Err 都是代码缺陷,不做"环境降级放行"——降级会把回归藏起来。
#[test]
fn shortcut_success_in_injected_dir_and_reads_back_every_field() {
    let root = tmp_root("ok");
    let desktop = root.join("Desktop"); // 注入的"桌面"替身
    fs::create_dir_all(&desktop).expect("建替身桌面");
    let v1dir = root.join("versions/1.0.0");
    let v1 = fake_exe(&v1dir, "probe.exe");
    // 名字含空格与非 ASCII:机主实测的「AirSnip 轻截」形状,宽字符通道必须走得通。
    let name = "BgWin32 轻截探针";

    let lnk = create_shortcut_in(&desktop, name, &v1, &v1dir)
        .unwrap_or_else(|e| panic!("临时目录建快捷方式应成功,got {e:?}"));
    assert_eq!(
        lnk,
        desktop.join(format!("{name}.lnk")),
        "返回路径即落盘路径"
    );
    assert!(lnk.is_file(), ".lnk 必须真实落盘: {lnk:?}");
    let size = fs::metadata(&lnk).expect("stat .lnk").len();
    assert!(size > 0, "落盘的 .lnk 不得是空文件(size={size})");

    let info = read_shortcut(&lnk).unwrap_or_else(|e| panic!("回读 .lnk 应成功,got {e:?}"));
    println!("回读 = {info:?}");
    assert_eq!(info.target, v1, "GetPath 必须回读出写入的目标");
    assert_eq!(
        info.work_dir, v1dir,
        "GetWorkingDirectory 必须回读出工作目录"
    );
    assert_eq!(
        info.description, name,
        "GetDescription 必须回读出名称(=显示名单源)"
    );

    // 同名覆盖(hanxi service.go:670「同名覆盖」同口径):指向 v2 再建一次,
    // 回读必须跟着变 —— 这正是 stale 判据能落地的证据。
    let v2dir = root.join("versions/2.0.0");
    let v2 = fake_exe(&v2dir, "probe.exe");
    let again = create_shortcut_in(&desktop, name, &v2, &v2dir)
        .unwrap_or_else(|e| panic!("同名覆盖应成功,got {e:?}"));
    assert_eq!(again, lnk, "同名覆盖不得改路径");
    let info2 = read_shortcut(&lnk).expect("覆盖后回读");
    assert_eq!(
        info2.target, v2,
        "覆盖后必须指向新版本,got {:?}",
        info2.target
    );
    assert_eq!(info2.work_dir, v2dir, "覆盖后工作目录也要跟上");

    fs::remove_file(&lnk).expect("删 .lnk");
    fs::remove_dir_all(&root).expect("清理临时目录");
    assert!(!root.exists(), "清理后不得残留");
}

/// **stale 盲区的正面判据**:.lnk 的指向是文件里记的,不靠目标在场、也不靠账本 ——
/// 目标 exe 被删/版本目录换了,回读照样给出真实指向,调用方就能报 stale 而不是 created。
#[test]
fn readback_reports_true_target_even_after_the_target_is_gone() {
    let root = tmp_root("stale");
    let desktop = root.join("Desktop");
    fs::create_dir_all(&desktop).expect("建替身桌面");
    let v1dir = root.join("versions/1.0.0");
    let v1 = fake_exe(&v1dir, "probe.exe");
    let name = format!("BgWin32ProbeStale-{}", probe_tag());

    let lnk = create_shortcut_in(&desktop, &name, &v1, &v1dir)
        .unwrap_or_else(|e| panic!("创建应成功,got {e:?}"));
    // 模拟"版本换掉/被删":目标 exe 与整个版本目录都不在了。
    fs::remove_dir_all(&v1dir).expect("删掉版本目录");
    assert!(!v1.exists(), "前置:目标必须已消失");

    let info = read_shortcut(&lnk).expect("目标不在也要能回读 .lnk 内容");
    assert_eq!(info.target, v1, "回读应给出文件里记的旧指向,而不是失败或空");
    assert!(
        !info.target.exists(),
        "判据自证:回读指向确实已失效 = stale 可判"
    );

    fs::remove_file(&lnk).expect("删 .lnk");
    fs::remove_dir_all(&root).expect("清理临时目录");
}

/// **姿势嫌疑的正面证据(线程已被 MTA 初始化)**:真机上 `create` 跑在 tokio worker 上,
/// 那条线程可能早就是 MTA 公寓 —— 我们的 `CoInitializeEx(APARTMENTTHREADED)` 会拿到
/// `RPC_E_CHANGED_MODE`,此时必须"借用现状继续、且不配对 CoUninitialize"。
/// 这条挂了就说明 0x80040154 之外还有第二种原因,不许蒙过去。
/// ShellLink 的 `ThreadingModel=Both`(注册表实测),MTA 内创建合法。
#[test]
fn shortcut_works_on_a_thread_preinitialized_as_mta() {
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

    let root = tmp_root("mta");
    let desktop = root.join("Desktop");
    fs::create_dir_all(&desktop).expect("建替身桌面");
    let vdir = root.join("versions/1.0.0");
    let target = fake_exe(&vdir, "probe.exe");

    let (desktop2, vdir2, target2) = (desktop.clone(), vdir.clone(), target.clone());
    let handle = std::thread::spawn(move || {
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        assert!(hr.is_ok(), "预置 MTA 应成功,got {:#010X}", hr.0 as u32);
        let body = (|| -> bg_win32::Result<(PathBuf, bg_win32::shortcut::ShortcutInfo)> {
            let lnk = create_shortcut_in(&desktop2, "BgWin32 MTA 探针", &target2, &vdir2)?;
            let info = read_shortcut(&lnk)?;
            Ok((lnk, info))
        })();
        // 外层这一次 uninit 与上面的 MTA init 配对;守卫自己**不许**再 uninit。
        unsafe { CoUninitialize() };
        body
    });
    let (lnk, info) = handle
        .join()
        .expect("线程内不得 panic")
        .expect("MTA 公寓上建/读快捷方式必须成功");
    assert!(lnk.is_file(), ".lnk 必须落盘: {lnk:?}");
    assert_eq!(info.target, target, "MTA 公寓上回读的指向");
    fs::remove_file(&lnk).expect("删 .lnk");
    fs::remove_dir_all(&root).expect("清理临时目录");
}

/// **公寓计数配平**:同一线程连跑 5 轮 create+read,每轮都进出一次 `ComApartment`。
/// 若 S_OK/S_FALSE 漏了 `CoUninitialize`(计数泄漏),或 `RPC_E_CHANGED_MODE` 分支多拆了
/// 别人的公寓,后续轮次会以 COM 侧错误炸出来 —— 这里要求**每轮都 Ok 且回读一致**。
#[test]
fn repeated_create_and_read_keep_the_apartment_balanced() {
    let root = tmp_root("balance");
    let desktop = root.join("Desktop");
    fs::create_dir_all(&desktop).expect("建替身桌面");
    let vdir = root.join("versions/1.0.0");
    let target = fake_exe(&vdir, "probe.exe");
    let name = "BgWin32 配平探针";
    for round in 0..5 {
        let lnk = create_shortcut_in(&desktop, name, &target, &vdir)
            .unwrap_or_else(|e| panic!("第 {round} 轮创建应成功,got {e:?}"));
        let info =
            read_shortcut(&lnk).unwrap_or_else(|e| panic!("第 {round} 轮回读应成功,got {e:?}"));
        assert_eq!(info.target, target, "第 {round} 轮回读指向");
        assert_eq!(info.description, name, "第 {round} 轮回读名称");
    }
    let lnk = desktop.join(format!("{name}.lnk"));
    fs::remove_file(&lnk).expect("删 .lnk");
    fs::remove_dir_all(&root).expect("清理临时目录");
}

/// **失败路径必须继续如实上抛**(带 api 名 + 错误码,不许谎报 Ok):
/// ① 注入目录不存在 → `IPersistFile::Save` 真错误码;② 回读不存在的文件 → 前置码 2;
/// ③ 回读非 .lnk 的垃圾文件 → `IPersistFile::Load` 拒,或至少不得凭空读出一个目标。
#[test]
fn failure_paths_keep_api_names_and_codes() {
    let root = tmp_root("fail");

    // ① 目录不存在:COM 一路都能走,Save 才是撞墙处。
    let nowhere = root.join("no-such-dir");
    let target = fake_exe(&root, "probe.exe");
    let err = create_shortcut_in(&nowhere, "BgWin32ProbeNowhere", &target, &root)
        .expect_err("落点目录不存在必须 Err");
    println!("目录不存在 -> {err}");
    match err {
        Error::Win32 { api, code } => {
            assert_eq!(api, "IPersistFile::Save", "应停在 Save,got {api}");
            assert_ne!(code, 0, "错误码不得为 0");
            println!("  Save code = {code:#010X}");
        }
        other => panic!("期望 Save 的 Win32 映射,got {other:?}"),
    }
    assert!(!nowhere.exists(), "失败不得自建目录");

    // ② 回读不存在的文件。
    let ghost = root.join("ghost.lnk");
    let err = read_shortcut(&ghost).expect_err("回读不存在的 .lnk 必须 Err");
    println!("回读缺失 -> {err}");
    match err {
        Error::Win32 { api, code } => {
            assert!(api.contains(".lnk 不存在"), "api 应标明前置检查,got {api}");
            assert_eq!(code, 2, "语义 ERROR_FILE_NOT_FOUND(2)");
        }
        other => panic!("期望 Win32 前置校验映射,got {other:?}"),
    }

    // ③ 垃圾文件冒充 .lnk:COM 装载必须拒;万一装载成功,也不许凭空读出目标路径。
    let garbage = root.join("garbage.lnk");
    fs::write(&garbage, b"this is not a shell link").expect("写垃圾文件");
    match read_shortcut(&garbage) {
        Err(e) => println!("垃圾 .lnk 如实报错: {e}"),
        Ok(info) => assert!(
            info.target.as_os_str().is_empty(),
            "坏 .lnk 不得被读出一个像样的目标: {info:?}"
        ),
    }

    fs::remove_dir_all(&root).expect("清理临时目录");
}

/// 薄封装冒烟:真入口 `create_desktop_shortcut` 仍走系统桌面目录 + 同一条 COM 通道。
/// **会在机主真桌面创建 `BgWin32Probe-<tag>.lnk` 图标**(正常路径用完自删;断言中途
/// panic 会留死图标,且前置要求桌面无同名 —— 一旦残留下次必红,故门控,档案 #32)。
///
/// 跑法(需机主点头):
/// `cargo test -q -p bg-win32 --test shortcut_url_probe -- --ignored`
/// 跑完请核对桌面没有 `BgWin32Probe-*.lnk` 残留。
#[test]
#[ignore = "会在机主真桌面建 .lnk 图标,中断即留残留,需机主点头后单跑"]
fn shortcut_desktop_wrapper_smoke() {
    let root = tmp_root("wrapper");
    let target = fake_exe(&root, "probe.exe");
    let name = format!("BgWin32Probe-{}", probe_tag());

    let desktop = match desktop_dir() {
        Ok(d) => d,
        Err(e) => panic!("本机桌面目录必须解析得出(否则真机也建不了): {e}"),
    };
    let lnk_expected = desktop.join(format!("{name}.lnk"));
    assert!(
        !lnk_expected.exists(),
        "前置:桌面不应已有同名快捷方式({lnk_expected:?})"
    );

    let lnk = create_desktop_shortcut(&name, &target, &root)
        .unwrap_or_else(|e| panic!("真桌面封装入口应成功,got {e:?}"));
    let readback = read_shortcut(&lnk).expect("真桌面 .lnk 应可回读");
    let removed = fs::remove_file(&lnk).is_ok();
    let _ = fs::remove_dir_all(&root);
    assert_eq!(lnk, lnk_expected, "封装入口应落在桌面目录");
    assert_eq!(readback.target, target, "桌面 .lnk 回读指向");
    assert_eq!(readback.description, name, "桌面 .lnk 回读名称");
    assert!(removed, "自清失败,.lnk 删除不掉: {lnk:?}");
    assert!(!lnk_expected.exists(), "清理后桌面不得残留 .lnk");
}
