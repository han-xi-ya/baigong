//! B9 崩溃兜底 + B10 日志轮转/脱敏 的回归闸(全离线:临时目录 + 假时钟,无网络无真机)。
//!
//! 每条判据钉的是**谎报成功**这一类 bug(档案 #17/#18 同口径):
//! - `secrets_never_reach_disk` —— 读回文件断言明文不在里面,而不是只断言纯函数返回了打码串;
//! - `size_ceiling_bounds_growth_and_counts_drops` —— 盘上行数 + dropped 计数必须等于投入行数,
//!   "丢了但没人知道"直接红;
//! - `panic_hook_lands_one_error_line_in_host_log` —— 真装钩子真 panic,断言那一行落在档里。
//!
//! 红线:测试里的"密钥"全是假值(`…PLACEHOLDER`),断言方向是**它不出现在产物里**。

use std::any::Any;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use bg_kernel::logging::{
    archive_name, host_log, install_panic_hook, local_datetime, log_date, panic_payload_text,
    panic_report, parse_archive, prune_plan, redact_line, sanitize_line, set_host_log, stamp_text,
    HostLog, KEEP_FILES, MAX_LINE_BYTES, REPORT_FRAMES,
};

// ── 假时钟(每个测试自己的静态槽:fn 指针带不了状态) ──────────────

static CLOCK_DAY: AtomicI64 = AtomicI64::new(0);
static CLOCK_SIZE: AtomicI64 = AtomicI64::new(0);
static CLOCK_BUSY: AtomicI64 = AtomicI64::new(0);
static CLOCK_REDACT: AtomicI64 = AtomicI64::new(0);

fn clock_day() -> i64 {
    CLOCK_DAY.load(Ordering::Relaxed)
}
fn clock_size() -> i64 {
    CLOCK_SIZE.load(Ordering::Relaxed)
}
fn clock_busy() -> i64 {
    CLOCK_BUSY.load(Ordering::Relaxed)
}
fn clock_redact() -> i64 {
    CLOCK_REDACT.load(Ordering::Relaxed)
}

/// 2026-12-01T00:00:00Z 起算的日界秒(纯手算常量,不依赖本机时钟)。
const DAY0: i64 = 1_796_083_200;
const DAY_SEC: i64 = 86_400;
/// 2026-12-05T12:34:56Z
const TS_2026_12_05_1234: i64 = 1_796_474_096;
/// 截断标记的字面量(与 `bg-rpc/src/flow.rs` 的 TRUNCATED_MARK 同口径,这里**故意**再写一份:
/// 两处不一致这条闸就该红,单源收口前它是跨 crate 的对照尺)。
const TRUNCATED_MARK_ON_DISK: &str = "…[截断]";
const TRUNC_MARK_LEN: usize = TRUNCATED_MARK_ON_DISK.len();

fn temp_dir(tag: &str) -> PathBuf {
    static SEQ: AtomicUsize = AtomicUsize::new(0);
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let sub = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    let p = std::env::temp_dir().join(format!(
        "bgk-stability-{tag}-{}-{n}-{sub}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).expect("临时目录建得起来");
    p
}

/// 目录里符合归档口径的文件名,按**生产同款排序键**(日期, 分片号)升序。
/// 不能用字典序:`app-2026-12-01.1.log` 字典序排在 `app-2026-12-01.log` 前面,
/// 与保留闸的真实判据不一致 —— 测试若按字典序断言,等于在断言另一条规则。
fn archives(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .expect("目录读得回来")
        .flatten()
        .filter_map(|e| e.file_name().to_str().map(str::to_string))
        .filter(|n| parse_archive(n).is_some())
        .collect();
    v.sort_by_key(|n| parse_archive(n).expect("上面已过滤"));
    v
}

/// 把目录里所有档拼成一个串(判据要覆盖"落点跑到了哪一片",不能只读第 0 片)。
fn read_all(dir: &Path) -> String {
    let mut s = String::new();
    for n in archives(dir) {
        match std::fs::read_to_string(dir.join(&n)) {
            Ok(t) => {
                s.push_str(&t);
                if !t.ends_with('\n') {
                    s.push('\n');
                }
            }
            Err(_) => s.push_str(&format!("<读不到 {n}>\n")),
        }
    }
    s
}

// ── B9-① panic 文本(纯函数:三类载荷 + 单行 + 回溯可得性) ────────

#[test]
fn panic_text_handles_three_payload_kinds() {
    // 1) panic!("字面量") → &'static str
    let lit: &'static str = "状态机走到不可能分支";
    let d: &(dyn Any + Send) = &lit;
    assert_eq!(panic_payload_text(d), "状态机走到不可能分支");

    // 2) panic!(format!(…)) → String
    let owned = String::from("下载失败: 404 未找到 asset=frp.zip");
    let d: &(dyn Any + Send) = &owned;
    assert_eq!(panic_payload_text(d), owned);

    // 3) 非字符串载荷:不许 panic、不许返回空串冒充"已取到载荷"
    let num = 42u32;
    let d: &(dyn Any + Send) = &num;
    assert_eq!(panic_payload_text(d), "<非字符串 panic 载荷>");

    // 4) panic_any 套一层 Box 的演化形制:解开再认一次
    let boxed: Box<dyn Any + Send> = Box::new(String::from("套一层的载荷"));
    let d: &(dyn Any + Send) = &boxed;
    assert_eq!(panic_payload_text(d), "套一层的载荷");
}

#[test]
fn panic_report_is_one_line_with_full_context() {
    // 无回溯档:必须留"回溯=不可得"的证据,而不是静默省略(release 的常态)
    let s = panic_report(
        "io-thread",
        "boom\n第二行\t带制表符",
        Some(("crates/bg-app/src/pump.rs", 12, 34)),
        None,
    );
    assert!(s.contains("PANIC"), "少标记: {s}");
    assert!(s.contains("线程=io-thread"), "少线程名: {s}");
    assert!(
        s.contains("位置=crates/bg-app/src/pump.rs:12:34"),
        "少位置: {s}"
    );
    assert!(
        s.contains(r"载荷=boom\n第二行\t带制表符"),
        "换行没折起来: {s}"
    );
    assert!(s.contains("回溯=不可得"), "少回溯可得性: {s}");
    assert!(!s.contains('\n'), "钩子文本必须单行,实际多行: {s}");

    // 有回溯档:帧数 + 折叠 + 超出部分显式说"省略了多少"
    let bt = (0..12)
        .map(|i| format!("#{i}: bg_app::fake::frame_{i} at src/fake.rs:{i}"))
        .collect::<Vec<_>>()
        .join("\n");
    let s = panic_report("main", "x", Some(("a.rs", 1, 2)), Some(&bt));
    assert_eq!(s.matches('\n').count(), 0, "折叠后仍多行: {s}");
    assert!(s.contains("回溯=12 帧["), "帧数不对: {s}");
    assert!(s.contains("bg_app::fake::frame_0"), "首帧丢了: {s}");
    assert!(
        !s.contains("bg_app::fake::frame_11"),
        "超出 REPORT_FRAMES 的帧没折叠掉: {s}"
    );
    assert!(
        s.contains(&format!(
            "…(+{} 帧省略)",
            12_usize.saturating_sub(REPORT_FRAMES)
        )),
        "省略数量必须显式可见: {s}"
    );

    // 位置缺失(优化内联/无 debuginfo)也要留下证据,不许伪造 "未知:0:0"
    let s = panic_report("worker", "y", None, None);
    assert!(s.contains("位置=<未知"), "少未知位置档: {s}");
}

// ── B9-④ 钩子真的把 panic 现场写进了宿主日志 ─────────────────────

/// 全局宿主日志(HOST)是进程级单例:碰它的测试必须串行,否则互相覆盖对方的落点。
static GLOBAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn global_guard() -> std::sync::MutexGuard<'static, ()> {
    GLOBAL.lock().unwrap_or_else(|p| p.into_inner())
}

/// 本机 epoch 秒(判据要和"当前是哪一天"对表,不能用固定常量)。
fn now_epoch() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// 只在发布档跑(`cargo test -p bg-kernel --release`):`init` 的**文件分支**是
/// `cfg(not(debug_assertions))`,调试档里它根本不参与编译,接错线没人知道。这条钉两点:
/// ① `init` 把宿主日志装进了全局口(panic 钩子取的就是它,装不上 = 崩溃现场只能去 stderr);
/// ② 一条 `tracing::error!` 经行缓冲写器落到**当日日期档**且已脱敏。
#[cfg(not(debug_assertions))]
#[test]
fn init_wires_dated_file_and_redaction() {
    let _g = global_guard();
    let dir = temp_dir("init");
    bg_kernel::logging::init(&dir);
    let host = host_log().expect("init 必须把宿主日志装到全局口");
    let path = host.current_path();
    assert_eq!(
        path.parent(),
        Some(dir.as_path()),
        "落点不在 logs/ 里: {path:?}"
    );
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_string();
    assert_eq!(
        name,
        archive_name(
            &log_date(now_epoch(), bg_kernel::logging::local_offset_min()),
            0
        ),
        "档名不是 app-YYYY-MM-DD.log 的第 0 片"
    );

    tracing::error!(target: "gate", "订阅者事件 token=abc123PLACEHOLDER");
    let body = std::fs::read_to_string(&path).expect("事件应落在当日档");
    assert!(
        body.contains("ERROR") && body.contains("订阅者事件 token=***"),
        "事件没按 error 级落档或没打码:\n{body}"
    );
    assert!(
        !body.contains("abc123PLACEHOLDER"),
        "subscriber 路径漏了脱敏闸(明文进档)"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// 调试档下上面那条判据无从谈起(init 走 stderr),留一条会打印的占位,别静默缺测。
#[cfg(debug_assertions)]
#[test]
fn init_file_branch_is_release_only() {
    eprintln!("提示:发布档专属判据 init_wires_dated_file_and_redaction 需 `cargo test -p bg-kernel --release`");
}

#[test]
fn panic_hook_lands_one_error_line_in_host_log() {
    let _g = global_guard();
    let dir = temp_dir("hook");
    let host = Arc::new(HostLog::open(&dir).expect("宿主日志档开起来"));
    let prev = set_host_log(Some(Arc::clone(&host)));
    // 钩子取的是这个全局口:没接上就等于 panic 只打到 stderr
    assert_eq!(host_log().map(|h| h.dir().to_path_buf()), Some(dir.clone()));
    install_panic_hook();
    // 二次调用必须是 no-op(Once):若重复串钩子,一次 panic 会打多行 PANIC
    install_panic_hook();

    let r = std::panic::catch_unwind(|| panic!("模拟崩溃 token=abc123PLACEHOLDER"));
    assert!(r.is_err(), "catch_unwind 没抓到 panic —— 测试自身失效");
    // 还原全局(钩子留着不动,但它此后写的行不该落到别人的目录)
    let _ = set_host_log(prev);

    let body = read_all(&dir);
    assert!(body.contains("ERROR"), "没按 error 级落盘:\n{body}");
    assert_eq!(
        body.lines().filter(|l| l.contains("PANIC")).count(),
        1,
        "panic 报告必须恰好一行:\n{body}"
    );
    let line = body
        .lines()
        .find(|l| l.contains("PANIC"))
        .unwrap_or_default()
        .to_string();
    assert!(
        line.contains("载荷=模拟崩溃 token=***"),
        "现场文本不完整: {line}"
    );
    assert!(
        !body.contains("abc123PLACEHOLDER"),
        "panic 载荷里的假密钥明文进了档:\n{body}"
    );
    assert!(
        line.contains("stability_floor.rs"),
        "位置没指向本测试文件: {line}"
    );
    assert!(line.contains("回溯="), "少回溯可得性证据: {line}");
    // 行首时间戳必须**与档名同域**(本机偏置 +480 时不该写 Z,写 UTC 就是给人埋坑):
    // 判据 = 行首日期串等于按当前偏置算出的档名日期,且带时区标记
    let off = bg_kernel::logging::local_offset_min();
    let today = log_date(now_epoch(), off);
    assert!(
        (-(840)..=900).contains(&off),
        "偏置不像真时区值(应在 ±14h 内): {off}"
    );
    assert_eq!(
        archives(&dir),
        vec![archive_name(&today, 0)],
        "档名没按 local_offset_min() 的本地日出(写死 UTC 就会挂,跨零点的钟差见注释)"
    );
    assert!(
        line.starts_with(&today) && line.contains('T'),
        "行首日期与档名不同日(偏置不一致): {line}"
    );
    assert!(
        line.contains('Z') || line.contains('+') || line.contains(&format!("{today}T-")),
        "行首缺时区标记: {line}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn panic_hook_never_waits_on_a_busy_sink() {
    // 档案 #16 的形态:另一个线程正占着日志状态锁。钩子必须"绝不等待" —— 抢不到锁就
    // 自己开句柄把这一行塞进当日档,而不是跟着一起挂死。判据 = 20 行全在 + 不死等。
    let dir = temp_dir("busy");
    CLOCK_BUSY.store(DAY0 + 3 * DAY_SEC, Ordering::Relaxed);
    let host =
        Arc::new(HostLog::with_policy(&dir, KEEP_FILES, 64 * 1024, 0, clock_busy).expect("开档"));
    let busy = Arc::clone(&host);
    let handle = std::thread::Builder::new()
        .name("busy-writer".into())
        .spawn(move || {
            for i in 0..400 {
                let _ = busy.write_line(&format!("忙碌写手第 {i} 行"));
            }
        })
        .expect("起线程");
    for i in 0..20 {
        host.record_error(&format!("PANIC 模拟崩溃 {i} token=abc123PLACEHOLDER"));
    }
    handle.join().expect("写手线程");
    let body = read_all(&dir);
    for i in 0..20 {
        assert!(
            body.contains(&format!("PANIC 模拟崩溃 {i}")),
            "第 {i} 行兜底记录没落盘(钩子等锁或被丢行):\n{}",
            &body[..body.len().min(400)]
        );
    }
    assert!(!body.contains("abc123PLACEHOLDER"), "兜底路径漏了脱敏闸");
    let _ = std::fs::remove_dir_all(&dir);
}

// ── B10 轮转/保留 ────────────────────────────────────────────────

#[test]
fn date_naming_and_prune_plan_are_pure() {
    // 日历:epoch 界/闰日/年界/负秒 + 本地偏置
    assert_eq!(local_datetime(0, 0), (1970, 1, 1, 0, 0, 0));
    assert_eq!(
        local_datetime(1_709_164_800, 0),
        (2024, 2, 29, 0, 0, 0),
        "闰日算错"
    );
    assert_eq!(local_datetime(1_709_251_200, 0), (2024, 3, 1, 0, 0, 0));
    assert_eq!(
        local_datetime(TS_2026_12_05_1234, 0),
        (2026, 12, 5, 12, 34, 56)
    );
    assert_eq!(
        local_datetime(TS_2026_12_05_1234, 480),
        (2026, 12, 5, 20, 34, 56),
        "东八区偏置没生效"
    );
    assert_eq!(
        local_datetime(TS_2026_12_05_1234, -600),
        (2026, 12, 5, 2, 34, 56),
        "西十区偏置没生效"
    );
    // 日界:12-04 23:59:59(UTC)在 +08:00 已跨到 12-05,在西十区仍是 12-04
    assert_eq!(log_date(DAY0 + 4 * DAY_SEC - 1, 0), "2026-12-04");
    assert_eq!(log_date(DAY0 + 4 * DAY_SEC - 1, 480), "2026-12-05");
    assert_eq!(log_date(DAY0 + 4 * DAY_SEC - 1, -600), "2026-12-04");
    assert_eq!(log_date(0, 0), "1970-01-01");
    assert_eq!(log_date(-1, 0), "1969-12-31", "负秒(1970 前)要落在前一天");

    // 档名口径:第 0 片 = 机主 tail 的那条
    assert_eq!(archive_name("2026-12-05", 0), "app-2026-12-05.log");
    assert_eq!(archive_name("2026-12-05", 3), "app-2026-12-05.3.log");
    for part in [0u32, 1, 7] {
        let n = archive_name("2026-12-05", part);
        assert_eq!(parse_archive(&n), Some(("2026-12-05".to_string(), part)));
    }
    // 不符合口径的一律不认(保留闸绝不碰别人的文件)
    for bad in [
        "baigong.log",
        "app-2026-12-05.log.bak",
        "app-2026-13-95x.log",
        "app-2026-12-05.abc.log",
        "app-2026-12-05",
    ] {
        assert_eq!(parse_archive(bad), None, "误认非归档名: {bad}");
    }

    // 保留闸:造 N+1 个档,点名最旧的该删、最新的该留
    let names: Vec<String> = (0..6)
        .map(|i| archive_name(&log_date(DAY0 + i * DAY_SEC, 0), 0))
        .collect();
    let gone = prune_plan(&names, 3);
    assert_eq!(
        gone,
        vec![names[0].clone(), names[1].clone(), names[2].clone()],
        "删除集必须是 3 个最旧"
    );
    assert!(
        !gone.contains(&names[5]),
        "最新档被删了(会删掉正在写的那条)"
    );
    // 跨日 + 同日分片的全序:(日期, 分片号) —— 不是字典序
    let mixed = vec![
        "app-2026-12-02.log".to_string(),
        "app-2026-12-01.1.log".to_string(),
        "app-2026-12-01.log".to_string(),
    ];
    assert_eq!(
        prune_plan(&mixed, 1),
        vec![
            "app-2026-12-01.log".to_string(),
            "app-2026-12-01.1.log".to_string()
        ],
        "跨日+分片的全序不对"
    );
    // 非归档名不参与计数(不能因为它们存在就多删/少删)
    let with_junk = vec![
        "notes.txt".to_string(),
        "app-2026-12-01.log".to_string(),
        "app-2026-12-02.log".to_string(),
    ];
    assert_eq!(prune_plan(&with_junk, 1), vec!["app-2026-12-01.log"]);
    // 没超上限 → 一个都不删
    assert!(prune_plan(&names[..2], 3).is_empty());

    // 时间戳与档名同域(offset 0 → Z)
    assert_eq!(
        stamp_text(TS_2026_12_05_1234, 7, 0),
        "2026-12-05T12:34:56.007Z"
    );
    assert_eq!(
        stamp_text(TS_2026_12_05_1234, 0, 480),
        "2026-12-05T20:34:56.000+08:00"
    );
    assert_eq!(
        stamp_text(TS_2026_12_05_1234, 500, -600),
        "2026-12-05T02:34:56.500-10:00"
    );
}

#[test]
fn rotation_deletes_oldest_across_days() {
    let dir = temp_dir("rotate");
    let keep = 3usize;
    CLOCK_DAY.store(DAY0, Ordering::Relaxed);
    let host = HostLog::with_policy(&dir, keep, u64::MAX, 0, clock_day).expect("开档(测试策略)");

    // 连写 keep + 2 天,每天两行
    for day in 0..(keep + 2) {
        CLOCK_DAY.store(DAY0 + day as i64 * DAY_SEC + 60, Ordering::Relaxed);
        host.write_line(&format!("第 {day} 天 早"))
            .expect("写进去不报错");
        host.write_line(&format!("第 {day} 天 晚"))
            .expect("写进去不报错");
    }

    let names = archives(&dir);
    assert_eq!(names.len(), keep, "档数没被保留闸钳住: {names:?}");
    // 命名口径 = app-YYYY-MM-DD.log,且留下的是**最后 keep 天**
    let expect: Vec<String> = (2..(keep + 2))
        .map(|d| archive_name(&log_date(DAY0 + d as i64 * DAY_SEC, 0), 0))
        .collect();
    assert_eq!(names, expect, "留下的档名/顺序不符口径");
    assert_eq!(
        parse_archive(&names[0]).unwrap().0,
        log_date(DAY0 + 2 * DAY_SEC, 0),
        "最旧的不是该留窗口的第一天"
    );
    assert_eq!(
        host.current_path().file_name().and_then(|s| s.to_str()),
        Some(expect.last().unwrap().as_str()),
        "current_path 指向的档不是正在写的最新档"
    );
    assert_eq!(
        host.pruned_archives(),
        (keep + 2) - keep,
        "删除计数与实际删除数不符"
    );
    // 留下的档确实是那天的两行(不是空壳文件冒充"已归档")
    let body = std::fs::read_to_string(dir.join(&names[1])).expect("读回");
    assert!(
        body.contains("早") && body.contains("晚") && body.matches('\n').count() == 2,
        "档内容不对:\n{body}"
    );
    assert!(!read_all(&dir).contains("第 0 天"), "被删的档还在");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn size_ceiling_bounds_growth_and_counts_drops() {
    let dir = temp_dir("size");
    // 单档 64 B、同日最多 MAX_PARTS+1 = 8 片;每行 34 B → 每片稳落 2 行
    CLOCK_SIZE.store(DAY0, Ordering::Relaxed);
    let host = HostLog::with_policy(&dir, KEEP_FILES, 64, 0, clock_size).expect("开档");
    let lines: Vec<String> = (0..20)
        .map(|i| format!("{i:02} {}", "x".repeat(30)))
        .collect();
    assert_eq!(lines[0].len(), 33, "行长假设变了,下面的账要重算");
    for l in &lines {
        host.write_line(l).expect("写不报错");
    }
    let names = archives(&dir);
    assert_eq!(names.len(), 8, "分片数没被单档上限钳住: {names:?}");
    assert_eq!(
        names[0],
        archive_name("2026-12-01", 0),
        "第 0 片必须是无后缀名"
    );
    assert_eq!(names.last().unwrap(), &archive_name("2026-12-01", 7));
    for n in &names {
        let len = std::fs::metadata(dir.join(n)).expect("档在").len();
        assert!(
            len <= 64 + 34 + 1,
            "单档远超上限(轮转没触发): {n} = {len} B"
        );
    }
    let body = read_all(&dir);
    let landed = body.lines().filter(|l| !l.is_empty()).count();
    assert_eq!(
        landed + host.dropped_lines(),
        lines.len(),
        "落盘行数 + 丢弃计数 ≠ 投入行数(谎报成功的形态)"
    );
    assert!(host.dropped_lines() > 0, "已到上限却没记账");
    // 换日重新起算:旧日的满片不吃新日额度
    CLOCK_SIZE.store(DAY0 + DAY_SEC, Ordering::Relaxed);
    host.write_line("新的一天").expect("换日写得进");
    assert_eq!(archives(&dir).len(), 9, "换日必须新增一个档");
    assert!(read_all(&dir).contains("新的一天"));
    let _ = std::fs::remove_dir_all(&dir);
}

// ── B10 脱敏(纯函数 + 落盘回读) ────────────────────────────────

#[test]
fn redact_masks_values_and_keeps_the_line_readable() {
    // 键名与分隔符保留,只掩值(行仍可 grep "哪条日志带了 token")
    assert_eq!(
        redact_line("fetch token=abc123PLACEHOLDER done"),
        "fetch token=*** done"
    );
    assert_eq!(
        redact_line(r#"{"password": "hunter2 PLACEHOLDER", "user":"bob"}"#),
        r#"{"password": "***", "user":"bob"}"#
    );
    assert_eq!(
        redact_line("GET https://api.test/v1?access_token=XYZ789PLACEHOLDER&x=1"),
        "GET https://api.test/v1?access_token=***&x=1"
    );
    // 认证方案:`Bearer <token>` 两段一起掩(只掩第一段等于没掩)
    let out = redact_line("Authorization: Bearer eyJhbGciPLACEHOLDER.abc");
    assert!(!out.contains("eyJhbGciPLACEHOLDER"), "没掩到真密钥: {out}");
    assert!(out.contains("Authorization: ***"), "键名/分隔符丢了: {out}");
    // 大小写、空格/制表都得认
    assert_eq!(
        redact_line("API_KEY :  AbC123PLACEHOLDER"),
        "API_KEY :  ***"
    );
    // 幂等:第二次调用不许再改(同一行会重复过闸)
    assert_eq!(redact_line(&out), out);
    // 误伤面:行文里提到 token / 名字里含 key 的普通词不许打码
    for keep in [
        "keyboard layout changed",
        "the token is missing from config",
        "monkey=3",
        "keyring unlocked",
        r"registry path HKCU\Software\Baigong",
    ] {
        assert_eq!(redact_line(keep), keep, "误伤正常行文: {keep}");
    }
    // 空值没什么可泄露
    assert_eq!(redact_line("token="), "token=");
}

#[test]
fn secrets_never_reach_disk() {
    // ① 顺序判据(**先脱敏后截断**,flow.rs:208 同纪律):把假密钥顶在 64 KiB 线附近,
    //    让"锚 + 值"跨越截断点 —— 顺序反了会把值切成残段留在行上(明文漏出)。
    let filler = "z".repeat(MAX_LINE_BYTES - 30);
    let leaky = format!("{filler} token=abcdefghijklmnop0123456789");
    let out = sanitize_line(&leaky);
    assert!(
        out.contains("token=***"),
        "没打码: {}",
        &out[..72.min(out.len())]
    );
    assert!(
        !out.contains("abcdefghijklmnop"),
        "先截断后脱敏:锚被切断,明文残段漏出"
    );
    assert!(!out.contains("0123456789"), "值的另一段明文漏出");
    assert!(
        out.len() <= MAX_LINE_BYTES + TRUNC_MARK_LEN,
        "超长没截住: {}",
        out.len()
    );

    // ② 真超长行:必须留下**可见**截断标记(静默吞尾巴 = 谎报"整行都在盘上")
    let huge = format!(
        "{} secret=abcdefPLACEHOLDER",
        "y".repeat(MAX_LINE_BYTES * 2)
    );
    let out2 = sanitize_line(&huge);
    assert!(
        out2.ends_with(TRUNCATED_MARK_ON_DISK),
        "巨型行没打截断标记: {}",
        &out2[out2.len().saturating_sub(48)..]
    );
    assert!(
        out2.len() <= MAX_LINE_BYTES + TRUNC_MARK_LEN,
        "截断后仍超长"
    );
    assert!(!out2.contains("abcdefPLACEHOLDER"), "巨型行的明文没打码");

    // 落盘回读:文件里不许有明文 —— 只断言纯函数返回打码串,钉不住"落盘没走这道闸"
    let dir = temp_dir("redact");
    CLOCK_REDACT.store(DAY0 + 5 * DAY_SEC, Ordering::Relaxed);
    let host = HostLog::with_policy(&dir, KEEP_FILES, u64::MAX, 0, clock_redact).expect("开档");
    host.write_line("config dump secret=abc123PLACEHOLDER 收尾")
        .expect("写进去");
    host.write_line(&leaky).expect("跨界行写得进");
    host.write_line(&huge).expect("巨型行写得进");
    let path = host.current_path();
    let body = std::fs::read_to_string(&path).expect("读回自己写的档");
    assert!(!body.contains("abc123PLACEHOLDER"), "假密钥明文进了档");
    assert!(!body.contains("abcdefghijklmnop"), "跨界行的明文残段进了档");
    assert!(!body.contains("abcdefPLACEHOLDER"), "巨型行的明文进了档");
    assert!(body.contains("secret=***"), "档里没有打码后的行");
    assert!(
        body.ends_with(&format!("{TRUNCATED_MARK_ON_DISK}\n")),
        "档尾没有截断标记:\n{}",
        &body[body.len().saturating_sub(80)..]
    );
    // 当前档名必须是当日日期档(落点没错)
    assert_eq!(
        path.file_name().and_then(|s| s.to_str()),
        Some("app-2026-12-06.log")
    );
    let _ = std::fs::remove_dir_all(&dir);
}
