//! A3/B12/卷余量三块平台原语的**离线可复跑**取证 + 两条真机冒烟(`#[ignore]`)。
//!
//! 分级口径(与 `tests/tray_wake.rs`、`tests/pid_window.rs` 同一族):
//! - **默认跑**:只动本进程自己造的窗/自己的类名,**绝不碰机主正在跑的实例**(红线 #32),
//!   不往通知区挂任何东西,不抢全局按键;
//! - **`#[ignore]`**:需要真机眼睛/真按键的三段(气泡真弹出、WM_HOTKEY 真收到、真托盘在场时
//!   发通知)—— 留给主会话 `cargo test -p bg-win32 -- --ignored` 人工签收。
#![cfg(windows)]

use std::path::Path;

use bg_win32::{hotkey, notify, tray, volume};

/// 探针 message-only 窗(屏幕上不存在任何东西)。故意**不** `NIM_ADD`:
/// 用来钉"窗在场 ≠ 图标在场",而通知必须认后者。Drop 负责拆窗 + 摘类。
struct Probe {
    class: String,
    cls: Vec<u16>,
    hwnd: windows::Win32::Foundation::HWND,
    inst: windows::Win32::Foundation::HINSTANCE,
}

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe extern "system" fn probe_wndproc(
    hwnd: windows::Win32::Foundation::HWND,
    msg: u32,
    wp: windows::Win32::Foundation::WPARAM,
    lp: windows::Win32::Foundation::LPARAM,
) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::UI::WindowsAndMessaging::DefWindowProcW;
    DefWindowProcW(hwnd, msg, wp, lp)
}

impl Probe {
    fn new(tag: &str) -> Self {
        use windows::core::PCWSTR;
        use windows::Win32::Foundation::HINSTANCE;
        use windows::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, RegisterClassExW, HWND_MESSAGE, WNDCLASSEXW,
        };

        let class = format!("BgSurfaceProbe-{tag}-{}", std::process::id());
        let cls = utf16(&class);
        let hinst = unsafe { GetModuleHandleW(None) }.expect("取模块句柄");
        let inst = HINSTANCE(hinst.0);
        let hwnd = unsafe {
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(probe_wndproc),
                hInstance: inst,
                lpszClassName: PCWSTR(cls.as_ptr()),
                ..Default::default()
            };
            assert_ne!(RegisterClassExW(&wc), 0, "注册探针类失败");
            CreateWindowExW(
                Default::default(),
                PCWSTR(cls.as_ptr()),
                PCWSTR::null(),
                Default::default(),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                Some(inst),
                None,
            )
            .expect("建探针窗失败")
        };
        Self {
            class,
            cls,
            hwnd,
            inst,
        }
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        use windows::core::PCWSTR;
        use windows::Win32::UI::WindowsAndMessaging::{DestroyWindow, UnregisterClassW};
        unsafe {
            let _ = DestroyWindow(self.hwnd);
            let _ = UnregisterClassW(PCWSTR(self.cls.as_ptr()), Some(self.inst));
        }
    }
}

// ─────────────────────────── B12 系统通知 ───────────────────────────

/// **判据②(本机档)**:窗在场但**图标没挂** —— 必须 `Err`,不许 `Ok`。
/// 这是 D29「没挂图标就如实报错」的端到端形态:光靠 `FindWindow` 找到了窗就放行,
/// 就是把"用户根本看不见回执"谎报成"已通知"。
///
/// 通过时零副作用(没有任何东西被加进通知区);若这条转红,说明系统真的接受了
/// 无图标的 `NIM_MODIFY|NIF_INFO`,那气泡会闪一下 —— 那也是证据,不是我们要的行为。
#[test]
fn notify_without_attached_icon_is_err() {
    let probe = Probe::new("balloon");
    let req = notify::Notification::new("下载完成", "clipper 3.2 MB 已就位", notify::Level::Info)
        .expect("文案合法");
    let e = notify::show_in(&probe.class, 99, &req)
        .expect_err("没挂托盘图标却返回 Ok = 谎报成功(档案 #17/#18 那一族)");
    // 必须是**外壳**回绝的(过了"窗在场"闸、倒在"图标没挂"上),不是我们自己提前退的那条:
    // 否则这条测试什么都没钉住。
    assert!(
        e.to_string().contains("Shell_NotifyIconW"),
        "失败应当出自 Shell_NotifyIconW(窗在场但图标没挂),实际: {e}"
    );
}

/// 类名根本不存在(比"有窗没图标"更前置的一档):同样 `Err`,且**不许自己去造图标糊过去**。
#[test]
fn notify_without_any_window_is_err() {
    let req = notify::Notification::new("标题", "正文", notify::Level::Warning).unwrap();
    let e = notify::show_in("BgNoSuchClass-00000000", 1, &req).expect_err("没窗没图标必须 Err");
    assert!(
        e.to_string().contains("托盘图标"),
        "错误要指名『没挂托盘图标』,不是含糊的 Win32 失败: {e}"
    );
}

// ─────────────────────────── A3 全局热键 ───────────────────────────

/// 泵线程的**生命周期 + RAII** 档:起泵、查快照、注销不存在的键、Drop 之后归还类名。
/// 全程不碰 `RegisterHotKey`(不抢机主的按键组合),所以可以默认跑。
/// 用 `spawn_in` 自带后缀:既不与其他测试撞,也**绝不碰机主在跑的实例**(红线 #32)。
#[test]
fn hotkey_pump_lifecycle_is_honest() {
    let (tx, _rx) = std::sync::mpsc::channel::<hotkey::HotkeyEvent>();
    let hk = hotkey::spawn_in("-life", tx).expect("隐藏消息窗线程必须起得来");
    // 空快照 = 真的一条都没注册(查不到会 Err,不会冒充空表)
    assert!(hk.bindings().expect("快照查得到").is_empty());
    // 没注册过的 id:Ok(None) = "本来没这条",既不是 Err 也不是 Some
    assert_eq!(
        hk.unregister(hotkey::HotkeyId::from_raw(4242))
            .expect("注销不存在的键该给 None 而不是 Err"),
        None
    );
    // 非法参数在**送 API 之前**就被判掉(裸键会抢走全机打字)
    let bare = hotkey::HotkeySpec {
        mods: hotkey::Mods::NONE,
        key: hotkey::Key::Char('q'),
    };
    assert_eq!(
        hotkey::reason(&hk.register(bare).expect_err("裸键不该注册成功")),
        hotkey::Reason::LocalRejection
    );

    // 同一个类名只许一个泵:第二个同后缀的泵必须**被拒**,而不是悄悄共用别人的消息窗
    let (tx2, _rx2) = std::sync::mpsc::channel();
    let e = hotkey::spawn_in("-life", tx2).expect_err("同后缀第二个泵该被拒");
    match &e {
        bg_win32::Error::Win32 { api, code } => {
            assert!(
                api.contains("RegisterClassExW"),
                "失败点应落在建类那一步(类名已占),实际: {api} code={code:#010X}"
            );
            // 1410 = ERROR_CLASS_ALREADY_EXISTS(类名被占,不是随机失败)
            assert_eq!(*code, 1410, "应当是类名已存在,拿到的是别的码");
        }
        other => panic!("同后缀第二个泵的失败档位不对: {other}"),
    }

    // Drop 之后同一个后缀必须能再起一个泵:证明**类/窗/线程真归还了**(RAII 破了这里就红)
    drop(hk);
    let (tx3, _rx3) = std::sync::mpsc::channel();
    let hk3 = hotkey::spawn_in("-life", tx3).expect("Drop 没摘类/没收线程:退场归还漏了");
    assert!(hk3.bindings().expect("新泵该能用").is_empty());
}

/// 两个泵(各自后缀)可以并存、各自记账 —— 一条链的注册不会串到另一条上。
#[test]
fn two_pumps_are_independent() {
    let (txa, _ra) = std::sync::mpsc::channel();
    let (txb, _rb) = std::sync::mpsc::channel();
    let a = hotkey::spawn_in("-indA", txa).expect("泵 A");
    let b = hotkey::spawn_in("-indB", txb).expect("泵 B(与 A 互不相干)");
    assert!(a.bindings().unwrap().is_empty());
    assert!(b.bindings().unwrap().is_empty());
    // 各自独立的标识序列:两个泵都从 1 开始排,谁也不会把对方的登记顶掉
    assert_eq!(
        a.unregister(hotkey::HotkeyId::from_raw(1)).unwrap(),
        None,
        "A 手里没有 1 号"
    );
    assert_eq!(b.unregister(hotkey::HotkeyId::from_raw(1)).unwrap(), None);
    // 参数闸门在两条链上口径一致(不会有一条放水)
    let bad = hotkey::HotkeySpec {
        mods: hotkey::Mods::NONE,
        key: hotkey::Key::F(0),
    };
    assert_eq!(
        hotkey::reason(&a.register(bad).expect_err("F0 不存在")),
        hotkey::Reason::LocalRejection
    );
    assert_eq!(
        hotkey::reason(&b.register(bad).expect_err("同上")),
        hotkey::Reason::LocalRejection
    );
}

// ─────────────────────────── 卷剩余空间 ───────────────────────────

/// **判据③**:临时目录(真实卷)→ 可用字节**非零**且总容量非零;
/// 不存在的路径 → `Err`,**绝不返回 0**(0 是"盘真满了"的合法读数,混用就是谎报)。
#[test]
fn volume_reads_temp_volume_and_errs_on_missing_path() {
    let tmp = std::env::temp_dir();
    // 临时目录极少数情况下不存在(被清理/重定向到没挂的盘),退化到当前目录:两处都是真实卷
    let dir = if tmp.is_dir() {
        tmp.as_path()
    } else {
        Path::new(".")
    };
    let s = volume::space(dir).expect("真实目录必须读得到余量");
    assert!(
        s.free_bytes > 0,
        "{dir:?} 可用余量报 0:探测没真跑还是盘真满了?"
    );
    assert!(s.total_bytes > 0, "卷容量不该是 0");
    assert_eq!(volume::free_bytes(dir).expect("同上"), s.free_bytes);
    // 预检接缝:need 取 1 字节必然放得下;取 u64::MAX 必然报差额
    assert!(matches!(
        volume::for_target(&dir.join("asset.zip"), 1, 0).expect("预检该有答复"),
        volume::Room::Fits { .. }
    ));
    let big = volume::for_target(&dir.join("asset.zip"), u64::MAX, 0).expect("同上");
    match big {
        volume::Room::Short {
            missing_bytes,
            need_bytes,
            ..
        } => {
            assert_eq!(need_bytes, u64::MAX);
            assert!(
                missing_bytes > s.free_bytes,
                "差额({missing_bytes})必须比盘的余量({})大,否则是绕回了",
                s.free_bytes
            );
        }
        volume::Room::Fits { .. } => panic!("u64::MAX 的请求不可能放得下"),
    }

    let missing = dir.join("bg-win32-缺这个目录-6f2a91c4");
    let e = volume::space(&missing).expect_err("不存在的路径不许返回 Ok");
    // 非 Windows 档是 NotWired(Reason::Unsupported);这里在 Windows 上必须见到真系统码
    assert_ne!(volume::reason(&e), volume::Reason::Unsupported);
    assert!(
        matches!(
            volume::reason(&e),
            volume::Reason::PathNotFound | volume::Reason::BadPath
        ),
        "路径不存在应折成 PathNotFound,实际 {:?}",
        volume::reason(&e)
    );
}

// ─────────────────────── 真机冒烟(留给主会话人工签收) ───────────────────────

/// **本地时区偏置与原语必须说同一天**(事故本体:凌晨写出前一天的档名)。
///
/// 判据分两层,全部离线可跑、零副作用:
/// 1. `GetLocalTime − GetSystemTime`(OS 自己的两把钟)与 `local_offset()` 的分钟数必须一致;
/// 2. 用原语给的偏置把 `SystemTime::now()`(UTC 毫秒)折成"机主的今天",
///    其 年/月/日 必须与 `GetLocalTime()` 完全相同 —— 这就是日志档名的取法。
///    符号翻两次(或生效档选错)会当场差 60/480/960 分钟,第 2 层在换日那一刻直接红。
#[test]
fn local_offset_matches_the_os_local_clock() {
    use std::time::{SystemTime, UNIX_EPOCH};
    use windows::Win32::System::SystemInformation::{GetLocalTime, GetSystemTime};

    let utc = unsafe { GetSystemTime() };
    let local = unsafe { GetLocalTime() };
    let off = bg_win32::time::local_offset().expect("本机必须查得到时区偏置");

    let diff = minutes_of(&local) - minutes_of(&utc);
    assert!(
        (diff - off as i64).abs() <= 1,
        "OS 的两把钟说差 {diff} 分钟,本地偏置原语说 {off} 分钟:符号或生效档错了,档名会错一天"
    );

    let unix_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("系统钟早于 1970?")
        .as_millis() as i64;
    let (y, m, d) = civil_from_local(unix_ms, off);
    assert_eq!(
        (y, m, d),
        (local.wYear as i64, local.wMonth as i64, local.wDay as i64),
        "用原语偏置折出的“今天”与 OS 本地钟不是同一天:日志会写到 app-{y:04}-{m:02}-{d:02}.log"
    );
    // 顺带钉住"0 不是失败值":查询失败时 `local_offset_min()` 回落 0(UTC 档),
    // 这里能拿到非 0 就说明本机走的是真值路径(UTC 机器上 0 也是真值,故不强断言)。
    assert_eq!(bg_win32::time::local_offset_min(), off);

    // **日历换算自己先对上表**(否则第 2 层判据是拿错的尺去量对的钟):
    // 已知样本(UTC 档)与跨闰日/跨月边界的日子。
    let epoch_ms = 0;
    assert_eq!(civil_from_local(epoch_ms, 0), (1970, 1, 1));
    assert_eq!(civil_from_local(1_735_689_600_000, 0), (2025, 1, 1));
    assert_eq!(civil_from_local(1_735_689_600_000, 480), (2025, 1, 1)); // 08:00 → 16:00 同日
    assert_eq!(
        civil_from_local(1_735_603_200_000 + 86_399_000, 480),
        (2025, 1, 1)
    ); // UTC 前一天 23:59 → 本地已是 1/1
    assert_eq!(civil_from_local(1_735_689_600_000, -300), (2024, 12, 31)); // UTC-5 还在前一天
    assert_eq!(civil_from_local(1_709_596_800_000, 0), (2024, 3, 5)); // 闰年样本
                                                                      // 反向尺也要自洽:days_from_civil(1970,1,1) 必须是 0(整套差值的原点)
    assert_eq!(days_from_civil(1970, 1, 1), 0);
    assert_eq!(days_from_civil(2024, 3, 5) - days_from_civil(2024, 3, 1), 4);
}

/// 公历日 → 自 1970-01-01 的天数(Howard Hinnant 的 `days_from_civil`,公历全覆盖)。
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400; // [0, 399]
    let mp = (m + 9) % 12; // 3 月起算
    let doy = (153 * mp + 2) / 5 + d - 1; // [0, 365]
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// SYSTEMTIME → 分钟数(只用差值,不关心绝对纪元)。
fn minutes_of(st: &windows::Win32::Foundation::SYSTEMTIME) -> i64 {
    days_from_civil(st.wYear as i64, st.wMonth as i64, st.wDay as i64) * 1440
        + st.wHour as i64 * 60
        + st.wMinute as i64
}

/// UTC 毫秒 + 东为正偏置 → (年, 月, 日)。日志按日期轮转就是这么取"今天"的。
fn civil_from_local(unix_ms: i64, offset_min: i32) -> (i64, i64, i64) {
    // `days_from_civil` 把 1970-01-01 归零,而 civil_from_days(Hinnant)的内部原点是
    // 公元前 4801-03-01 → **必须加回 719468**,少这一笔就折出公元 57 年(实测错过)。
    let day_index = (unix_ms + offset_min as i64 * 60_000).div_euclid(86_400_000);
    let z = day_index + 719_468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365; // [0, 399]
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = doy - (153 * mp + 2) / 5 + 1; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 }; // [1, 12]
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// 真机 A3 核心:`RegisterHotKey` 走通 + 回执带真组合 + 反注册后登记清空 + Drop 真归还。
///
/// 候选档取 **Ctrl+Alt+Shift+F15…F24**(不打字、不与常见软件撞);逐档试到注册成功为止 ——
/// **不许"全被占就静默 return"**(那会把这条判据变成一次空跑,正是"红点只加不灭"的反面)。
/// 它仍是全机独占的按键,所以默认不跑(红线:测试不长期抢机主的键),跑完立刻释放。
/// `cargo test -p bg-win32 --test win32_surface -- --ignored hotkey_register_roundtrip`
#[test]
#[ignore = "真机:会临时独占一个全局组合,默认套件不跑"]
fn hotkey_register_roundtrip() {
    let (tx, _rx) = std::sync::mpsc::channel::<hotkey::HotkeyEvent>();
    let hk = hotkey::spawn_in("-rt", tx).expect("起泵");
    let mods = hotkey::Mods::NONE.ctrl().alt().shift().no_repeat();

    let mut got = None;
    for n in 15..=24u8 {
        let spec = hotkey::HotkeySpec::new(mods, hotkey::Key::F(n)).unwrap();
        match hk.register(spec) {
            Ok(b) => {
                got = Some(b);
                break;
            }
            // 占用必须是可观察的失败档,不许 Ok —— 逐档退让是**显式**的,不是吞错
            Err(e) => assert_eq!(hotkey::reason(&e), hotkey::Reason::Occupied, "F{n}: {e}"),
        }
    }
    let b = got.expect("F15–F24 十个组合全被占:这条判据跑不了,请机主放行一档");
    let spec = b.spec;
    // 回执必须把**注册那一刻的组合**原样带回来(不是事后反查,也不是丢掉的空壳)
    assert_eq!(spec.mods, mods);
    assert!(
        matches!(spec.key, hotkey::Key::F(n) if (15..=24).contains(&n)),
        "回执里的键位不对: {:?}",
        spec.key
    );
    assert_eq!(hk.bindings().unwrap(), vec![b]);
    // 同一组合再来一次:系统必须说不(两个 Ok 会让上层以为有两条活热键)
    let e = hk.register(spec).expect_err("重复注册同一组合不该给 Ok");
    assert_eq!(hotkey::reason(&e), hotkey::Reason::Occupied, "{e}");
    assert_eq!(hk.bindings().unwrap(), vec![b], "失败那次不该留下登记");
    // 反注册:交回摘掉的组合;快照随之清空
    assert_eq!(hk.unregister(b.id).expect("注销该成功"), Some(spec));
    assert!(hk.bindings().unwrap().is_empty());
    assert_eq!(hk.unregister(b.id).expect("重复注销不该 Err"), None);
    // **RAII 的真机档**:整条链 Drop 之后再注册同一组合必须成功 ——
    // 键真还给系统了才算归还(只把句柄丢掉、把线程留着,机主的键就永远被我们占着)。
    drop(hk);
    let (tx2, _rx2) = std::sync::mpsc::channel::<hotkey::HotkeyEvent>();
    let hk2 = hotkey::spawn_in("-rt2", tx2).expect("第二个泵");
    let again = hk2
        .register(spec)
        .expect("上一个实例的 Drop 没把组合还给系统");
    assert_eq!(again.spec, spec);
    assert_eq!(hk2.unregister(again.id).unwrap(), Some(spec));
}

/// 真机①:注册一条热键 → 系统真发 `WM_HOTKEY` → 事件从信道出来 → Drop 后不再收到。
///
/// 需要交互桌面会话,且会**临时占用那个组合**,所以默认不跑:
/// `cargo test -p bg-win32 --test win32_surface -- --ignored hotkey_press`
#[test]
#[ignore = "真机:注册全局热键 + 合成按键,会临时占组合,需人工在场"]
fn hotkey_press_delivers_event() {
    use std::time::{Duration, Instant};

    let (tx, rx) = std::sync::mpsc::channel::<hotkey::HotkeyEvent>();
    let hk = hotkey::spawn_in("-press", tx).expect("起泵");
    let spec = hotkey::HotkeySpec::new(
        hotkey::Mods::NONE.ctrl().alt().no_repeat(),
        hotkey::Key::Char('j'),
    )
    .unwrap();
    let b = match hk.register(spec) {
        Ok(b) => b,
        Err(e) => {
            // 占用必须是可观察的失败档(不许 Ok);但这条冒烟**不接受静默通过**:
            // 组合被占就说明不了"消息真进来了",要人换个组合再跑。
            assert_eq!(hotkey::reason(&e), hotkey::Reason::Occupied, "{e}");
            panic!("Ctrl+Alt+J 已被别的程序占用:改本件里的 spec 与 synthesize 的键码再跑");
        }
    };
    // 回执带的是**注册那一刻的组合**(不是事后反查)
    assert_eq!(b.spec, spec);
    assert_eq!(hk.bindings().unwrap(), vec![b]);

    // **冲突档(真机档)**:同一组合再注册一次必须失败,且分类是 Occupied(1409),
    // 绝不是第二个 Ok —— 两个 Ok 意味着我们自己心里有两条"活着"的热键,而系统只认一条。
    let e = hk
        .register(spec)
        .expect_err("同一组合注册两次不该给 Ok(系统会报 1409)");
    assert_eq!(hotkey::reason(&e), hotkey::Reason::Occupied, "{e}");
    assert_eq!(hk.bindings().unwrap(), vec![b], "失败的那次不该留下登记");

    // 合成按键:VK_CONTROL + VK_MENU + VK_J 按下再放开(SendInput 需要真会话)
    synthesize(spec);

    let deadline = Instant::now() + Duration::from_secs(5);
    let got = loop {
        match rx.try_recv() {
            Ok(ev) => break Some(ev),
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                if Instant::now() > deadline {
                    break None;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(_) => break None,
        }
    };
    let ev = got.expect("按了没收到 WM_HOTKEY:消息窗/线程属主关系不对");
    assert_eq!(ev.id, b.id);
    assert_eq!(ev.spec, spec);

    // 真摘掉:回 Some(那条组合),快照随之变空;再摘一次给 None(系统已不认)
    assert_eq!(hk.unregister(b.id).expect("注销该成功"), Some(spec));
    assert!(hk.bindings().unwrap().is_empty(), "注销后快照必须空");
    assert_eq!(
        hk.unregister(b.id).expect("重复注销不该 Err"),
        None,
        "已注销的键再注销给 None,不是 Some(谎称又摘掉一次)"
    );
    // 注销之后不再有事件:这里**不再合成按键**(那会把 Ctrl+Alt+J 打进修着别的窗口的应用),
    // 只验"迟到消息不谎报" —— WndProc 认登记表,登记已清的 id 一律丢掉。
    while rx.try_recv().is_ok() {} // 先抽干注销之前可能就排在队里的按下
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert!(
        rx.try_recv().is_err(),
        "注销后还从信道冒出事件 = 迟到消息被当成新按下(登记表没起作用)"
    );
    drop(hk);
}

/// 用 SendInput 打出一组组合键(仅供上面的真机冒烟用)。
fn synthesize(_spec: hotkey::HotkeySpec) {
    // 冒烟件里只用到 Ctrl+Alt+J 这一组,键码写死在这里,免得把 SendInput 引成公共面。
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VIRTUAL_KEY,
        VK_CONTROL, VK_J, VK_MENU,
    };

    let key = |vk: VIRTUAL_KEY, up: bool| INPUT {
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: if up {
                    KEYEVENTF_KEYUP
                } else {
                    Default::default()
                },
                time: 0,
                dwExtraInfo: 0,
            },
        },
        r#type: INPUT_KEYBOARD,
    };
    let seq = [
        key(VK_CONTROL, false),
        key(VK_MENU, false), // ALT = VK_MENU
        key(VK_J, false),
        key(VK_J, true),
        key(VK_MENU, true),
        key(VK_CONTROL, true),
    ];
    let sent = unsafe { SendInput(&seq, std::mem::size_of::<INPUT>() as i32) };
    assert_eq!(sent as usize, seq.len(), "SendInput 没把按键全打出去");
}

/// 真机②:**自己挂一个托盘图标**再发气泡 —— 走通"图标在场 → NIM_MODIFY|NIF_INFO → Ok"这一路。
///
/// 不用 `tray::start`:那会往机主的通知区挂百工的正式图标并起托盘线程(红线 #32)。
/// 这里自造窗口 + 自挂图标(uid 用自己那一个),发完就 `NIM_DELETE` 摘掉,全程不碰实例的账。
/// 跑的时候**必须有人在场目测气泡真弹出来**:这条只断言 API 说成功,成功而没画面是另一回事。
#[test]
#[ignore = "真机:会往通知区挂一个临时图标并弹气泡,必须人工在场目测"]
fn notify_balloon_on_attached_tray() {
    use windows::Win32::UI::Shell::{
        Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{HICON, WM_USER};

    let probe = Probe::new("trayicon");
    // 32×32 不透明像素(自造,**不是**系统占位图:D29 要的就是"有真图标才说话")
    let rgba = vec![0x30u8; 32 * 32 * 4]
        .into_iter()
        .enumerate()
        .map(|(i, v)| {
            if i % 4 == 3 {
                255 // alpha 拉满
            } else {
                v
            }
        })
        .collect::<Vec<u8>>();
    let icon = tray::IconRgba::new(32, 32, rgba).expect("像素合法");
    let held = tray::create_icon(&icon).expect("造图标");

    let uid = 7;
    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: probe.hwnd,
        uID: uid,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: WM_USER + 0x40,
        hIcon: HICON(held.raw() as *mut core::ffi::c_void),
        ..Default::default()
    };
    let tip = utf16("bg-win32 通知判据(临时)");
    let n = tip.len().min(127);
    nid.szTip[..n].copy_from_slice(&tip[..n]);
    assert!(
        unsafe { Shell_NotifyIconW(NIM_ADD, &nid) }.as_bool(),
        "NIM_ADD 都没挂上,后面的气泡判据无从谈起"
    );

    let req = notify::Notification::new("百工", "系统通知通道可用(NIF_INFO)", notify::Level::Info)
        .unwrap();
    let shown = notify::show_in(&probe.class, uid, &req);

    // 无论气泡成不成,图标必须摘掉(不留孤儿残影)
    let del = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: probe.hwnd,
        uID: uid,
        ..Default::default()
    };
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &del);
    }
    drop(held);
    shown.expect("图标在场时气泡必须发得出去(发不出去就别声称有通知面)");
}
