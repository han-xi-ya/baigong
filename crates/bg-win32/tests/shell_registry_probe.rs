//! 阶段 2 探针:registry::system_uses_light_theme 对照 reg query;shell::open_path 错误/成功路径。
//! 运行:`cargo test -p bg-win32 --release --test shell_registry_probe -- --nocapture`
//!
//! 判据边界(TROUBLESHOOTING #10):本机无物理显示会话,图形侧取证不可用——
//! open_path 只判 ShellExecuteW 返回值语义(≤32 = SE_ERR_* = Err),不断言资源管理器
//! 窗口真实弹出。注册表探针只读 HKCU 主题键,零写入、零残留、不依赖网络、不杀进程。

#![cfg(windows)]

use std::process::Command;

use bg_win32::registry::system_uses_light_theme;
use bg_win32::shell::open_path;
use bg_win32::Error;

/// 外部基准:`reg query` 直读同一值。返回 None = 键/值不存在(reg 非零退出)。
fn reg_query_dword() -> Option<u32> {
    let out = Command::new("reg")
        .args([
            "query",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
            "/v",
            "AppsUseLightTheme",
        ])
        .output()
        .expect("reg.exe 应可用");
    if !out.status.success() {
        return None;
    }
    // 行形如 "    AppsUseLightTheme    REG_DWORD    0x1"。中文表头的 GBK 字节不影响本行:
    // 行界是 ASCII \r\n,值名/类型名/十六进制列全 ASCII,lossy 解码只糊中文不糊关键列。
    let hex = String::from_utf8_lossy(&out.stdout)
        .lines()
        .find(|line| line.contains("AppsUseLightTheme"))?
        .split_whitespace()
        .last()?
        .to_string();
    u32::from_str_radix(hex.trim_start_matches("0x").trim_start_matches("0X"), 16).ok()
}

#[test]
fn light_theme_probe_matches_reg_query() {
    let got = system_uses_light_theme().expect("只读探测注册表不应报错");
    let want = reg_query_dword();
    println!("system_uses_light_theme = {got:?},reg query = {want:?}");
    match (got, want) {
        // 本机配了值:Some(bool),且与外部基准一致。
        (Some(light), Some(dw)) => assert_eq!(light, dw != 0, "探测与 reg query 不一致"),
        // 键/值不存在:Ok(None) 降级判据成立(不 panic、不谎报存在)。
        (None, None) => println!("AppsUseLightTheme 不存在:两侧一致返回 None"),
        (probe, external) => {
            panic!("探测与 reg query 不一致: probe={probe:?} external={external:?}")
        }
    }
}

#[test]
fn open_path_rejects_missing_dir() {
    // 错误路径:不存在的目录必须 Err(SE_ERR_FNF/PNF ≤32),绝不谎报 Ok。
    // 只取名、不创建,故无残留可清 —— 这条**零可见副作用**,留在常规闸里。
    let ghost = std::env::temp_dir().join(format!("baigong_probe_missing_{}", std::process::id()));
    assert!(!ghost.exists(), "前置:此路径必须不存在");
    let err = open_path(&ghost).expect_err("不存在的目录必须报错");
    println!("缺失路径 -> {err}");
    match err {
        Error::Win32 { api, code } => {
            assert_eq!(api, "ShellExecuteW");
            assert!(code <= 32, "ShellExecuteW 失败码应 ≤32,got {code}");
        }
        other => panic!("期望 Win32{{api:ShellExecuteW}} 映射,got {other:?}"),
    }
}

/// 成功路径会**真的在机主桌面弹出一个资源管理器窗口**(`ShellExecuteW "open" %TEMP%`)。
///
/// 原先它与错误路径合在一个 `#[test]` 里、无门控 ⇒ 每次 `cargo test -p bg-win32`
/// 都自动开一个窗口,机主看到的就是这个(档案 #32)。返回值语义(`≤32 = 失败`)
/// 已被上面那条覆盖,这条只补"真实路径返回 Ok"。
///
/// 跑法(需机主点头,窗口会出现在桌面):
/// `cargo test -p bg-win32 --test shell_registry_probe -- --ignored`
#[test]
#[ignore = "会真开资源管理器窗口,需机主点头后单跑"]
fn open_path_accepts_real_temp_dir() {
    open_path(&std::env::temp_dir()).expect("打开真实 %TEMP% 应 Ok");
}

/// **会覆盖机主剪贴板内容**且不还原(写入 `百工剪贴板探针 🚀` 后不回滚)——
/// 资源管理器窗口只是烦人,这条是**静默丢数据**,故门控(档案 #32)。
///
/// 想把它放回常规闸,正确做法不是加 `#[allow]`,而是**先快照再还原**:
/// 裸 `EnumClipboardFormats` 找出自有 CF_UNICODETEXT/CF_HDROP 内容存下,
/// 断言完成后 `EmptyClipboard` + 写回原值;拿不到原值时保持空并如实说明。
/// 那是独立的一块工作,排进队列,不在本轮。
///
/// 跑法(需机主点头,且**建议先自己复制一份不要的东西再跑**):
/// `cargo test -p bg-win32 --test shell_registry_probe -- --ignored`
#[test]
#[ignore = "会覆盖机主剪贴板内容且不还原,需机主点头后单跑"]
fn clipboard_set_text_roundtrip_or_env_denied() {
    use bg_win32::clipboard::set_text;
    use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
    use windows::Win32::System::Ole::CF_UNICODETEXT;

    let payload = "百工剪贴板探针 \u{1F680}";
    // 判据需要窗口站剪贴板。本机若无物理显示会话(TROUBLESHOOTING #10 同源限制),
    // OpenClipboard 直接被环境拒绝 —— set_text 必须如实报 Err(≤32 段/HRESULT 均可),
    // 不得谎报 Ok,也不得 panic。先裸探一次区分「环境拒绝」与「代码缺陷」。
    let env_ok = unsafe { OpenClipboard(None) }.is_ok();
    if env_ok {
        unsafe {
            let _ = CloseClipboard();
        }
        set_text(payload).expect("有窗口站环境:set_text 应成功");
        // 纯 Win32 回读(不开 powershell 进程,避免残留)。
        // GetClipboardData 返回的内存归系统所有:只 GlobalLock 只读解码,不写不释放。
        unsafe {
            OpenClipboard(None).expect("回读打开剪贴板");
            let h = GetClipboardData(CF_UNICODETEXT.0 as u32).expect("回读 CF_UNICODETEXT");
            let hgmem = windows::Win32::Foundation::HGLOBAL(h.0);
            let ptr = windows::Win32::System::Memory::GlobalLock(hgmem) as *const u16;
            assert!(!ptr.is_null(), "GlobalLock 回读失败");
            let mut len = 0usize;
            while *ptr.add(len) != 0 {
                len += 1;
            }
            let got = String::from_utf16(std::slice::from_raw_parts(ptr, len))
                .expect("剪贴板内容应为合法 UTF-16");
            let _ = windows::Win32::System::Memory::GlobalUnlock(hgmem);
            assert_eq!(got, payload, "写入与回读不一致");
        }
    } else {
        println!("OpenClipboard 被环境拒绝(无窗口站):按 TROUBLESHOOTING #10 降级判据");
        let err = match set_text(payload) {
            Err(e) => e,
            Ok(()) => panic!("环境明明拒绝 OpenClipboard,set_text 却谎报 Ok"),
        };
        println!("set_text 如实报错: {err}");
        assert!(matches!(err, Error::Win32 { api, .. } if api == "OpenClipboard"));
    }
}
