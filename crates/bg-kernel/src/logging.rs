//! 日志初始化 + 崩溃兜底(B9)+ 轮转/脱敏(B10)。
//! 落点纪律见 ARCHITECTURE §1;发布版 = 文件,调试版 = stderr(控制台在,便于 tail)。
//!
//! **形态(2026-12-05 收口 B10,替掉原先的"骨架期单文件 baigong.log")**
//! - 档名 `logs/app-YYYY-MM-DD.log`(**日期档**);
//! - 增长三重上界:保留 `KEEP_FILES` 个档(超了删最旧)+ 单档 `MAX_FILE_BYTES`
//!   + 同日最多 `MAX_PARTS + 1` 个分片;分片耗尽后**丢行并计数**(`dropped_lines()`),
//!     任何一条路径都不会让 `logs/` 无限长;
//! - 落盘前一行一道闸:**先脱敏后截断**(与 `crates/bg-rpc/src/flow.rs` 的行级语义同源,
//!   理由见 [`sanitize_line`]);
//! - panic 钩子([`install_panic_hook`])把现场拼成**一行** error 级文本,经
//!   [`HostLog::record_error`] 的"绝不等待"通道落盘 —— 档案 #16 实证过"事件循环回调内
//!   panic 挂死进程",钩子若去抢一把被别人长期持有的锁,结果是"日志一行没落 + 进程僵死",
//!   比崩掉更难查 —— 所以这条口写成"绝不等待"。
//!
//! 轮转选型(日期档 vs 大小档,二选一)—— 选**日期档**:机主排障动线是"昨晚 frpc 怎么断的"
//! (按日期取档 tail),hanxi 自身日志已是 `app-YYYY-MM-DD.log` 同形,大小档的
//! `baigong.log.1/.2` 与日期无关,人和自动化都得多一步映射。代价 = 单日爆量时档名不唯一,
//! 用"同日分片 + 单档字节上限 + 超限丢行计数"补齐,仍可按日期 tail 第 0 片。

use std::any::Any;
use std::fmt::Write as _;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

// ── 常量(改动须同步 tests/stability_floor.rs) ────────────────────

/// 归档前缀/后缀(与机主已习惯的 hanxi `app-YYYY-MM-DD.log` 同形)。
pub const LOG_PREFIX: &str = "app-";
pub const LOG_SUFFIX: &str = ".log";

/// 保留档数上限(跨日 + 分片一起算)。14 天 = 两周排障窗口,与 hanxi 侧习惯同量级。
pub const KEEP_FILES: usize = 14;

/// 单档字节上限。推导:宿主日志常规 ~200 B/行,32 MiB ≈ 17 万行/日,远超日用产出;
/// 而 logs/ 总量硬顶 = KEEP_FILES × MAX_FILE_BYTES = 448 MiB(且分片再多就丢行),
/// 落在便携包 `baigongdata/` 可接受的量级。
pub const MAX_FILE_BYTES: u64 = 32 * 1024 * 1024;

/// 同日分片号上限(第 0 片用无后缀名,故最多 `MAX_PARTS + 1` 片/日)。
/// 与 `MAX_FILE_BYTES` 合起来把"单日无限长"这条路堵死;再满就丢行计数。
pub const MAX_PARTS: u32 = 7;

/// 单行上限(字节)。**与 `bg-rpc::flow::MAX_LINE_BYTES` 同口径** —— 两处数字必须一致,
/// 否则同一条密钥行在模块面和宿主面被切在不同位置(单源收口见回执:宿主侧是下限,
/// bg-rpc 的 `LineMask` 接缝应由 bg-app 指到本模块的 [`redact_line`])。
pub const MAX_LINE_BYTES: usize = 64 * 1024;

/// 截断行的行内可见标记(同 flow.rs 口径:丢的内容必须在行上看得出来,不许静默吞尾巴)。
pub const TRUNCATED_MARK: &str = "…[截断]";

/// 密钥值的替换文本。保留键名与分隔符,只掩值 —— 行仍可 grep("哪条日志带了 token")。
pub const MASKED: &str = "***";

/// panic 报告里最多折叠多少帧(再多会把一行撑到接近 [`MAX_LINE_BYTES`] 而被截掉,
/// 后面的帧反而一行都看不见;8 帧足够定位到调用方)。
pub const REPORT_FRAMES: usize = 8;

// ── B10-a 脱敏(纯函数,离线可钉) ────────────────────────────────

/// 密钥类字段名(小写;匹配时忽略大小写,且前后不得是字母数字 —— 所以 `keyboard`、
/// `monkey` 不会被误伤)。宁可多打码不可漏:误伤面 = 字段名恰好叫 `key`/`token` 的配置行,
/// 代价是少几个字符的排障线索,换"任何密钥都不进磁盘"这条硬保证。
/// 名单来源:hanxi 侧「脱敏是强制项」+ 本机日志实际会经过的字段
/// (frpc token、GitHub API token、下载 URL 里的 `?token=`、spec/配置 dump 里的 password)。
const SECRET_KEYS: &[&str] = &[
    "access_key",
    "access_key_id",
    "access_token",
    "accesstoken",
    "api_key",
    "api_secret",
    "apikey",
    "auth",
    "auth_token",
    "authorization",
    "authtoken",
    "bearer",
    "client_secret",
    "credential",
    "credentials",
    "key",
    "passwd",
    "password",
    "private_key",
    "privatekey",
    "pwd",
    "secret",
    "secret_key",
    "secretkey",
    "session_id",
    "sessionid",
    "set_cookie",
    "signature",
    "token",
    "x_amz_credential",
];

/// 值结束符(空白/引号/常见分隔)。不含 `/`:URL 里 `?token=abc/def` 的尾巴也是密钥。
const VALUE_STOP: &[u8] = b" \t\r\n\"',;&|}])><\\?#";

/// 认证方案前缀:`Authorization: Bearer <token>` 里真正敏感的是第二段。
const AUTH_SCHEMES: &[&str] = &["bearer", "basic", "digest"];

/// 行级脱敏:把 `密钥名 = 值` 的**值**替换为 [`MASKED`],键名与分隔符原样保留。
///
/// 语义必须与 `crates/bg-rpc/src/flow.rs` 的行级闸一致:
/// - **脱敏先于截断**(flow.rs:208 的理由照搬:先截断会把行内密钥的匹配锚切掉,
///   残段明文反而漏出去);本函数只负责脱敏,顺序由 [`sanitize_line`] 钉死并单测;
/// - 不改动行的其它字节,幂等(二次调用对 `key=***` 无副作用)。
pub fn redact_line(line: &str) -> String {
    let b = line.as_bytes();
    let mut out = String::with_capacity(line.len());
    let mut i = 0usize;
    while i < b.len() {
        // 只对 ASCII 字母起头的位置试着匹配键名(UTF-8 续字节 >= 0x80,不会撞车)
        let hit = if b[i].is_ascii_alphabetic() {
            secret_span(b, i)
        } else {
            None
        };
        match hit {
            Some((vs, ve)) => {
                // 键名 + 分隔符原样抄,值换成 MASKED
                out.push_str(&line[i..vs]);
                out.push_str(MASKED);
                i = ve;
            }
            None => {
                let n = char_len(b[i]);
                out.push_str(&line[i..i + n]);
                i += n;
            }
        }
    }
    out
}

/// UTF-8 首字节 → 该字符字节数(续字节按 1 处理,调用点不会停在续字节上)。
fn char_len(first: u8) -> usize {
    if first < 0x80 {
        1
    } else if first >= 0xf0 {
        4
    } else if first >= 0xe0 {
        3
    } else if first >= 0xc0 {
        2
    } else {
        1
    }
}

/// 落盘前的一行闸:**脱敏 → 截断**(顺序即判据,回归闸 `secrets_never_reach_disk`
/// 专门钉这条先序)。返回不含换行的整行文本。
pub fn sanitize_line(line: &str) -> String {
    let mut out = redact_line(line);
    if out.len() > MAX_LINE_BYTES {
        let mut cut = MAX_LINE_BYTES;
        while !out.is_char_boundary(cut) {
            cut -= 1;
        }
        out.truncate(cut);
        out.push_str(TRUNCATED_MARK);
    }
    out
}

/// 从 `i` 起匹配一个密钥字段;命中则返回(值起点, 值终点)绝对下标。
fn secret_span(b: &[u8], i: usize) -> Option<(usize, usize)> {
    let keylen = SECRET_KEYS
        .iter()
        .find(|k| matches_key(b, i, k.as_bytes()))?
        .len();
    let mut j = i + keylen;
    // 键名与分隔符之间允许空格/引号(JSON 的 `"token": "x"` 要在第一个 `:` 处对上)
    while j < b.len() && matches!(b[j], b' ' | b'\t' | b'"' | b'\'') {
        j += 1;
    }
    if j >= b.len() || (b[j] != b'=' && b[j] != b':') {
        return None; // 没有赋值分隔符 = 只是行文里提到 token,不掩
    }
    while j < b.len() && matches!(b[j], b'=' | b':' | b' ' | b'\t') {
        j += 1;
    }
    let quote = if j < b.len() && matches!(b[j], b'"' | b'\'') {
        let q = b[j];
        j += 1;
        Some(q)
    } else {
        None
    };
    let vs = j;
    let mut ve = match quote {
        // 引号包值:整段掩掉,收尾引号保留(调用点从 ve 继续抄)
        Some(q) => {
            while j < b.len() && b[j] != q {
                j += 1;
            }
            j
        }
        None => {
            while j < b.len() && !VALUE_STOP.contains(&b[j]) {
                j += 1;
            }
            j
        }
    };
    if quote.is_none() && ve > vs && ve < b.len() && is_auth_scheme(&b[vs..ve]) {
        // `Authorization: Bearer <token>`:方案名后面那段才是密钥
        let mut k = ve;
        while k < b.len() && b[k] == b' ' {
            k += 1;
        }
        let mut e2 = k;
        while e2 < b.len() && !VALUE_STOP.contains(&b[e2]) {
            e2 += 1;
        }
        if e2 > k {
            ve = e2;
        }
    }
    if ve == vs {
        return None; // 空值(如 `token=`)没有可泄露的东西
    }
    Some((vs, ve))
}

/// 键名边界匹配:大小写无关 + 前后不得是字母数字(`key` 不撞 `keyboard`/`monkey`)。
fn matches_key(b: &[u8], i: usize, key: &[u8]) -> bool {
    if i + key.len() > b.len() {
        return false;
    }
    if !b[i..i + key.len()].eq_ignore_ascii_case(key) {
        return false;
    }
    let prev_ok = i == 0 || !b[i - 1].is_ascii_alphanumeric();
    let next_ok = i + key.len() == b.len() || !b[i + key.len()].is_ascii_alphanumeric();
    prev_ok && next_ok
}

fn is_auth_scheme(seg: &[u8]) -> bool {
    AUTH_SCHEMES
        .iter()
        .any(|s| seg.eq_ignore_ascii_case(s.as_bytes()))
}

// ── B10-b 日期/档名/保留(纯函数) ────────────────────────────────

/// epoch 秒 + 本地偏置(分钟,东正西负)→ (年, 月, 日, 时, 分, 秒)。纯函数。
///
/// 日历算法 = Howard Hinnant `civil_from_days`(public domain),零依赖、支持负秒(1970 前)。
/// **为什么不用现成时区库**:std 只有 UTC 域(`SystemTime` 不给本地日历),取本机偏置要么读
/// 注册表(`bg-win32::registry` 的 DWORD 读口尚未接通)要么加 chrono/tz 依赖(违 D18 体积
/// 预算),而**红线是 unsafe 只准出现在 bg-win32** —— 本 crate 不自行调 GetTimeZoneInformation。
/// 所以偏置做成参数:默认 0(UTC),可由环境变量 `BAIGONG_LOG_TZ_OFFSET_MIN` 或
/// [`set_local_offset_min`] 显式钉成本地分钟数;将来 bg-win32 暴露只读 tz 口,装配根喂
/// 进来即可,本算法一行不动。
pub fn local_datetime(unix_secs: i64, offset_min: i32) -> (i32, u32, u32, u32, u32, u32) {
    let total = unix_secs + i64::from(offset_min) * 60;
    let days = total.div_euclid(86_400);
    let secs_of_day = total.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    (
        y,
        m,
        d,
        (secs_of_day / 3_600) as u32,
        ((secs_of_day % 3_600) / 60) as u32,
        (secs_of_day % 60) as u32,
    )
}

fn civil_from_days(days: i64) -> (i32, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097; // [0, 146096]
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = doy - (153 * mp + 2) / 5 + 1; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 }; // [1, 12]
    (if m <= 2 { y + 1 } else { y } as i32, m as u32, d as u32)
}

/// 归档日期串 `YYYY-MM-DD`。
pub fn log_date(unix_secs: i64, offset_min: i32) -> String {
    let (y, m, d, _, _, _) = local_datetime(unix_secs, offset_min);
    format!("{y:04}-{m:02}-{d:02}")
}

/// 档名:`part == 0` → `app-YYYY-MM-DD.log`(机主 tail 的那条);其余 `app-YYYY-MM-DD.N.log`。
pub fn archive_name(date: &str, part: u32) -> String {
    if part == 0 {
        format!("{LOG_PREFIX}{date}{LOG_SUFFIX}")
    } else {
        format!("{LOG_PREFIX}{date}.{part}{LOG_SUFFIX}")
    }
}

/// 档名反解 → (日期, 分片号);不符合口径的名字一律 `None`(保留闸绝不碰别人的文件)。
pub fn parse_archive(name: &str) -> Option<(String, u32)> {
    let rest = name.strip_prefix(LOG_PREFIX)?.strip_suffix(LOG_SUFFIX)?;
    let (date, part) = match rest.find('.') {
        Some(k) => (&rest[..k], rest[k + 1..].parse::<u32>().ok()?),
        None => (rest, 0u32),
    };
    let bytes = date.as_bytes();
    let ok = bytes.len() == 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes.iter().enumerate().all(|(i, c)| match i {
            4 | 7 => *c == b'-',
            _ => c.is_ascii_digit(),
        });
    if ok {
        Some((date.to_string(), part))
    } else {
        None
    }
}

/// 保留闸:给定目录里的文件名集合与保留上限,返回**应当删除**的名字(最旧优先)。
///
/// 排序键 = (日期, 分片号),不读 mtime —— 拷贝归档/改系统时钟都不该骗过保留闸
/// (档案 #18 同一口径:判据要能钉住"看起来没超限"的谎报)。非归档名一律忽略。
pub fn prune_plan(names: &[String], keep: usize) -> Vec<String> {
    let mut dated: Vec<((String, u32), String)> = names
        .iter()
        .filter_map(|n| parse_archive(n).map(|k| (k, n.clone())))
        .collect();
    if dated.len() <= keep {
        return Vec::new();
    }
    dated.sort();
    // 删 total − keep 个最旧的,留 keep 个(当日正在写的那条是最新,永不在删除集里)
    let to_delete = dated.len() - keep;
    dated.into_iter().take(to_delete).map(|(_, n)| n).collect()
}

/// 时间戳文本(纯函数):`YYYY-MM-DDThh:mm:ss.mmm` + 时区标记(offset 0 → `Z`,否则 `±hh:mm`)。
/// 落盘路径与测试共用这一份格式化,不存在"测试钉的是另一条捷径"。
pub fn stamp_text(unix_secs: i64, millis: u32, offset_min: i32) -> String {
    let (y, m, d, hh, mm, ss) = local_datetime(unix_secs, offset_min);
    let zone = zone_text(offset_min);
    format!("{y:04}-{m:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}.{millis:03}{zone}")
}

/// 当前时刻的文本(系统时钟倒走时按倒走的绝对值取,绝不 panic)。
fn stamp_now_ms(offset_min: i32) -> String {
    let d = SystemTime::now().duration_since(UNIX_EPOCH);
    let (secs, ms) = match d {
        Ok(d) => (d.as_secs() as i64, d.subsec_millis()),
        // 时钟被改到 1970 前:拿倒走的绝对值,时间戳仍可比,日志仍要落
        Err(e) => {
            let d = e.duration();
            (-(d.as_secs() as i64), d.subsec_millis())
        }
    };
    stamp_text(secs, ms, offset_min)
}

fn zone_text(offset_min: i32) -> String {
    if offset_min == 0 {
        "Z".to_string()
    } else {
        let sign = if offset_min < 0 { '-' } else { '+' };
        let a = offset_min.abs();
        let (h, m) = (a / 60, a % 60);
        format!("{sign}{h:02}:{m:02}")
    }
}

/// tracing 的时间器接缝(替换内置 UTC 档):让**文件里的时间戳与档名同域**,
/// 否则"档名按本地日、行首按 UTC"会让人对不上时刻。
fn write_stamp(w: &mut tracing_subscriber::fmt::format::Writer<'_>) -> std::fmt::Result {
    let _ = write!(w, "{}", stamp_now_ms(local_offset_min()));
    Ok(())
}

/// 本机日志时区偏置(分钟,东正西负)。槽用 `AtomicI32` 而不是 `OnceLock`/`LazyLock`:
/// 值来自**运行时**的 bg-win32 时区面,且装配根收到 `WM_TIMECHANGE` 后可以重新钉一次
/// (改时区/夏令时切换不必重启进程)。`i32::MIN` = 未解析。
static TZ_OFFSET_MIN: AtomicI32 = AtomicI32::new(i32::MIN);

/// 现取一次(只在槽未填时被走到):环境变量 `BAIGONG_LOG_TZ_OFFSET_MIN`(机主显式钉)→
/// 否则 `bg_win32::time::local_offset_min()`(GetDynamicTimeZoneInformation,含夏令时;
/// 非 Windows 或取失败时那位自己回落 0 = UTC)。
/// **优先序要说清**:装配根若先调了 [`set_local_offset_min`](主路径就这么做),槽已填,
/// 本函数根本不跑,注入值赢过环境变量 —— 这是有意的:代码里的真值比机器上的环境变量更可查。
fn probe_offset() -> i32 {
    std::env::var("BAIGONG_LOG_TZ_OFFSET_MIN")
        .ok()
        .and_then(|v| v.trim().parse::<i32>().ok())
        .unwrap_or_else(bg_win32::time::local_offset_min)
}

/// 本机日志时区偏置(分钟):首次调用解析并缓存,之后走槽值。
/// 档名与行首时间戳共用它,保证"档名按哪一天"与"行上写几点"同域。
pub fn local_offset_min() -> i32 {
    let v = TZ_OFFSET_MIN.load(Ordering::Relaxed);
    if v != i32::MIN {
        return v;
    }
    let fresh = probe_offset();
    // 竞争时以先到者为准(两个线程各算各的也只会算出同一个本机偏置)
    let _ = TZ_OFFSET_MIN.compare_exchange(i32::MIN, fresh, Ordering::Relaxed, Ordering::Relaxed);
    TZ_OFFSET_MIN.load(Ordering::Relaxed)
}

/// 覆盖日志时区偏置(分钟,东正西负)。可重复调用:装配根在 `WM_TIMECHANGE` 后重钉即可。
/// 注意 `HostLog` 在构造时读过一次,已开的档不会自动改口径 —— 要么在 [`init`] **之前**调,
/// 要么重开档。默认不需要碰:默认已经走 bg-win32 的真时区面。
pub fn set_local_offset_min(mins: i32) {
    TZ_OFFSET_MIN.store(mins, Ordering::Relaxed);
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

// ── B10-c 宿主日志落点 ───────────────────────────────────────────

struct SinkState {
    date: String,
    part: u32,
    file: Option<std::fs::File>,
    bytes: u64,
}

/// 宿主日志档(日期档 + 分片 + 保留 + 每行脱敏)。克隆代价 = `Arc`。
pub struct HostLog {
    dir: PathBuf,
    keep: usize,
    max_file_bytes: u64,
    max_parts: u32,
    offset_min: i32,
    /// 时钟接缝:测试注入假时刻,离线钉住跨日轮转(默认 = SystemTime)。
    clock: fn() -> i64,
    state: Mutex<SinkState>,
    /// 因分片耗尽/档打不开而丢弃的行数 —— "没落盘"必须可见(档案 #17 口径)。
    dropped: AtomicUsize,
    /// 被保留闸删掉的旧档数。
    pruned: AtomicUsize,
}

impl HostLog {
    /// 生产口径(上限取本模块常量,时区取 [`local_offset_min`])。
    pub fn open(dir: &Path) -> std::io::Result<Self> {
        let me = Self::with_policy(
            dir,
            KEEP_FILES,
            MAX_FILE_BYTES,
            local_offset_min(),
            now_secs,
        )?;
        me.prune(); // 首开清一次:上次运行留下的超期档不该活到第一次轮转
        Ok(me)
    }

    /// 可调上限/时钟的构造(测试与后续调参入口;不做目录存在性假设)。
    pub fn with_policy(
        dir: &Path,
        keep: usize,
        max_file_bytes: u64,
        offset_min: i32,
        clock: fn() -> i64,
    ) -> std::io::Result<Self> {
        std::fs::create_dir_all(dir)?;
        let date = log_date(clock(), offset_min);
        Ok(Self {
            dir: dir.to_path_buf(),
            keep: keep.max(1), // 0 会让每行刚写就被自己删掉,钳到 1
            max_file_bytes: max_file_bytes.max(1),
            max_parts: MAX_PARTS,
            offset_min,
            clock,
            state: Mutex::new(SinkState {
                date,
                part: 0,
                file: None,
                bytes: 0,
            }),
            dropped: AtomicUsize::new(0),
            pruned: AtomicUsize::new(0),
        })
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// 当前正在写入的档路径(UI/排障可读,也是"日志到底落在哪"的唯一口径)。
    pub fn current_path(&self) -> PathBuf {
        let st = self.state.lock();
        let st = st.unwrap_or_else(|p| p.into_inner());
        self.dir.join(archive_name(&st.date, st.part))
    }

    pub fn dropped_lines(&self) -> usize {
        self.dropped.load(Ordering::Relaxed)
    }

    pub fn pruned_archives(&self) -> usize {
        self.pruned.load(Ordering::Relaxed)
    }

    /// 常规落盘口:脱敏 → 截断 → (跨日/满档则轮转) → 写一行 → flush。
    pub fn write_line(&self, raw: &str) -> std::io::Result<()> {
        let line = sanitize_line(raw);
        let date = log_date((self.clock)(), self.offset_min);
        let mut st = self.lock_state();
        match self.append_locked(&mut st, &date, &line) {
            Ok(true) => Ok(()),
            // 到上限/开不了档 = 丢行,计数可见,不是错误(Err 只留给真 IO 故障)
            Ok(false) => {
                self.dropped.fetch_add(1, Ordering::Relaxed);
                Ok(())
            }
            Err(e) => {
                self.dropped.fetch_add(1, Ordering::Relaxed);
                Err(e)
            }
        }
    }

    /// 落一行的公共段(常规口与钩子口共用):跨日切档 → 开档 → 满档切片的顺序,以及
    /// 保留清理的**时机**。返回 = 这一行是否真的写进了档(`false` = 分片耗尽或档打不开,
    /// 调用点必须计入 `dropped`,不许"返回成功但其实没落盘")。
    ///
    /// 为什么保留清理放在**新档建好之后**:先删后建会让稳态档数变成 `keep + 1`
    /// (切档瞬间目录里少一个,建完又超回去)—— 回归闸 `rotation_deletes_oldest_across_days`
    /// 钉的就是这个差一。
    fn append_locked(&self, st: &mut SinkState, date: &str, line: &str) -> std::io::Result<bool> {
        let rotated = self.rotate_to(st, date);
        if !self.ensure_open(st) {
            return Ok(false); // 开不了档:调用点计数,绝不在写日志的路上 panic
        }
        let split = if st.bytes >= self.max_file_bytes {
            if !self.next_part(st) {
                return Ok(false); // 分片耗尽 → 上限生效,这一行按丢弃处理
            }
            true
        } else {
            rotated
        };
        self.write_now(st, line)?;
        if split {
            self.prune();
        }
        Ok(true)
    }

    /// panic 钩子专用:**绝不等待**的 error 级落盘口。
    ///
    /// 为什么要单独一条(而不是复用 [`HostLog::write_line`]):档案 #16 实证"事件循环回调内
    /// panic 会挂死进程"。常规口要抢状态锁,若该锁被另一个已卡死的线程长期持有(或 panic
    /// 正发生在持锁线程里),钩子就跟着一起挂住 —— 结果不是"崩了"而是"进程僵死且日志一行
    /// 没有",更难查。这里 `try_lock` 抢不到就自己开一条 append 句柄把这一行塞进当日第 0 片
    /// (纯追加,不撕行),全程无 unwrap,任何失败只丢这一行。
    pub fn record_error(&self, msg: &str) {
        let line = sanitize_line(&format!("{} ERROR {msg}", stamp_now_ms(self.offset_min)));
        let date = log_date((self.clock)(), self.offset_min);
        // 第一选择仍是常规口(带轮转与保留),但**只 try_lock,不等待**
        if let Ok(mut st) = self.state.try_lock() {
            if self.append_locked(&mut st, &date, &line).unwrap_or(false) {
                return;
            }
        }
        // 抢不到锁/当前档开不了 → 独立句柄兜底,只追加,不动轮转状态。
        // 这里**允许越过单档字节上限**(最多溢出一行的量级):丢掉崩溃现场比多一行日志贵得多。
        let path = self.dir.join(archive_name(&date, 0));
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
        {
            let _ = f.write_all(line.as_bytes());
            let _ = f.write_all(b"\n");
            let _ = f.flush();
        } else {
            self.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// 锁中毒不致命:临界区只有 `File` + 两个整数,持锁线程 panic 后状态仍自洽。
    /// 用 `into_inner` 而不是 `expect` —— 记日志的钩子绝不能因为"日志锁中毒"而二次 panic。
    fn lock_state(&self) -> std::sync::MutexGuard<'_, SinkState> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// 跨日切档(同日内不动),返回**是否真的切了**。清理由调用点在新档建好后做,
    /// 这里只负责放手旧句柄 + 选新片的分片号。
    fn rotate_to(&self, st: &mut SinkState, date: &str) -> bool {
        if st.date == date {
            return false;
        }
        // 先放手旧句柄:Windows 删不掉正被打开的文件,不放手 prune 会白跑
        st.file = None;
        st.date = date.to_string();
        st.part = self.pick_part(date);
        st.bytes = 0;
        true
    }

    /// 重启续写:找当日**最后一个未满档**的分片号(全满则停在 max_parts,由轮转判丢行)。
    fn pick_part(&self, date: &str) -> u32 {
        let mut best = 0u32;
        for p in 0..=self.max_parts {
            match std::fs::metadata(self.dir.join(archive_name(date, p))) {
                Ok(md) => {
                    best = p;
                    if md.len() < self.max_file_bytes {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
        best
    }

    /// 开(或重开)当前档;失败返回 false(调用点计 dropped)。
    fn ensure_open(&self, st: &mut SinkState) -> bool {
        if st.file.is_some() {
            return true;
        }
        let path = self.dir.join(archive_name(&st.date, st.part));
        match std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
        {
            Ok(f) => {
                st.bytes = f.metadata().map(|m| m.len()).unwrap_or(0);
                st.file = Some(f);
                true
            }
            Err(_) => false,
        }
    }

    /// 满档切下一片;切不动(已达 max_parts)= false(这一行按上限丢弃)。
    fn next_part(&self, st: &mut SinkState) -> bool {
        if st.part >= self.max_parts {
            return false;
        }
        st.part += 1;
        st.file = None;
        st.bytes = 0;
        self.ensure_open(st)
    }

    /// 写 + flush。std::fs::File 无用户态缓冲,write 即落到 OS —— 进程被 abort/强杀
    /// 也丢不掉这一行(真正的用户态缓冲在上游 LineSink,那里按 '\n' 即时冲)。
    fn write_now(&self, st: &mut SinkState, line: &str) -> std::io::Result<()> {
        // 调用点刚 ensure_open 过;真拿不到句柄 = 状态被外部改坏,当 IO 故障报(dropped 由调用点计)
        let Some(f) = st.file.as_mut() else {
            return Err(std::io::Error::other("宿主日志句柄不在位"));
        };
        f.write_all(line.as_bytes())?;
        f.write_all(b"\n")?;
        f.flush()?;
        st.bytes = st.bytes.saturating_add(line.len() as u64 + 1);
        Ok(())
    }

    /// 保留闸:删最旧直到档数 <= keep。只在轮转点调用(每条日志一次 read_dir 太贵)。
    fn prune(&self) {
        let names: Vec<String> = match std::fs::read_dir(&self.dir) {
            Ok(rd) => rd
                .flatten()
                .filter_map(|e| e.file_name().to_str().map(str::to_string))
                .collect(),
            Err(_) => return,
        };
        for n in prune_plan(&names, self.keep) {
            if std::fs::remove_file(self.dir.join(&n)).is_ok() {
                self.pruned.fetch_add(1, Ordering::Relaxed);
            }
        }
    }
}

// ── 写器(tracing fmt 每事件一次 write_all,已核实 0.3.23 fmt_layer.rs:1049)──

/// 落点选择:发布版 = 宿主日志档;调试版 = stderr(见 [`init`] 的 cfg 分支)。
/// `Host` 支只在发布版构造,调试档放宽 dead_code(别把警告留给别人猜)。
enum Sink {
    #[cfg_attr(debug_assertions, allow(dead_code))]
    Host(Arc<HostLog>),
    Stderr,
}

/// 行缓冲写器:上游分块写入,**凑成一行就立刻交给落点**(脱敏/截断在落点内做)。
/// 为什么不整段缓冲到 flush:进程 abort 时 Drop 不一定跑,行缓冲让"最后一条日志"
/// 在正常路径上就已经在盘上。
struct LineSink {
    sink: Sink,
    buf: Vec<u8>,
}

impl LineSink {
    fn feed(&mut self, chunk: &[u8]) {
        self.buf.extend_from_slice(chunk);
        while let Some(nl) = self.buf.iter().position(|c| *c == b'\n') {
            let line: Vec<u8> = self.buf.drain(..=nl).collect();
            let text = String::from_utf8_lossy(&line[..line.len() - 1]);
            if !text.is_empty() {
                self.emit(&text);
            }
        }
    }

    fn emit(&mut self, line: &str) {
        match &self.sink {
            Sink::Host(h) => {
                let _ = h.write_line(line);
            }
            Sink::Stderr => {
                let s = sanitize_line(line);
                let _ = std::io::stderr().write_all(s.as_bytes());
                let _ = std::io::stderr().write_all(b"\n");
            }
        }
    }
}

impl Write for LineSink {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.feed(buf);
        Ok(buf.len())
    }

    fn write_all(&mut self, buf: &[u8]) -> std::io::Result<()> {
        self.feed(buf);
        Ok(())
    }

    /// 半行也要出去(钩子要求"日志可能一行不落"这条不成立)。
    fn flush(&mut self) -> std::io::Result<()> {
        self.take_tail();
        Ok(())
    }
}

impl Drop for LineSink {
    fn drop(&mut self) {
        self.take_tail();
    }
}

impl LineSink {
    fn take_tail(&mut self) {
        if self.buf.is_empty() {
            return;
        }
        let rest = std::mem::take(&mut self.buf);
        let text = String::from_utf8_lossy(&rest);
        let text = text.trim_end_matches(['\r', '\n']);
        if !text.is_empty() {
            // 已经在盘上的半行不许再补换行之外的东西
            match &self.sink {
                Sink::Host(h) => {
                    let _ = h.write_line(text);
                }
                Sink::Stderr => {
                    let s = sanitize_line(text);
                    let _ = std::io::stderr().write_all(s.as_bytes());
                    let _ = std::io::stderr().write_all(b"\n");
                }
            }
        }
    }
}

/// 发布版写器(唯一构造点在 [`init`] 的 `not(debug_assertions)` 分支,故调试档放宽警告)。
#[cfg_attr(debug_assertions, allow(dead_code))]
struct MakeHostLog(Arc<HostLog>);
struct MakeStderr;

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for MakeHostLog {
    type Writer = LineSink;
    fn make_writer(&'a self) -> LineSink {
        LineSink {
            sink: Sink::Host(Arc::clone(&self.0)),
            buf: Vec::new(),
        }
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for MakeStderr {
    type Writer = LineSink;
    fn make_writer(&'a self) -> LineSink {
        LineSink {
            sink: Sink::Stderr,
            buf: Vec::new(),
        }
    }
}

// ── 全局宿主日志(钩子与 UI 的读取口) ───────────────────────────

static HOST: Mutex<Option<Arc<HostLog>>> = Mutex::new(None);

/// 装上(或换掉)全局宿主日志;返回旧的。测试用它注入临时目录。
pub fn set_host_log(log: Option<Arc<HostLog>>) -> Option<Arc<HostLog>> {
    let mut g = HOST.lock().unwrap_or_else(|p| p.into_inner());
    std::mem::replace(&mut g, log)
}

/// 当前全局宿主日志(未 init / 调试版 = None)。
pub fn host_log() -> Option<Arc<HostLog>> {
    let g = HOST.lock().unwrap_or_else(|p| p.into_inner());
    g.clone()
}

/// 日志初始化:发布版 = 日期档文件;调试版 = stderr。两条都套同一道脱敏/截断闸。
///
/// 失败策略:**装不上就退回默认 stderr,再退回"什么都不做"** —— 日志设施自己不许 panic
/// (`try_init` 而非 `init`,重复调用/已被别处占位都不炸)。
pub fn init(log_dir: &Path) {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info,bg_app=debug"));
    let sub = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .with_ansi(false) // 文件/重定向里 ANSI 只脏行,还会打乱键名匹配的边界
        .with_timer(
            write_stamp as fn(&mut tracing_subscriber::fmt::format::Writer<'_>) -> std::fmt::Result,
        );

    #[cfg(debug_assertions)]
    {
        // 调试版不建宿主日志档:控制台在,tail 它就行;panic 钩子随之退回 stderr。
        let _ = log_dir;
        let _ = sub.with_writer(MakeStderr).try_init();
    }
    #[cfg(not(debug_assertions))]
    {
        match HostLog::open(log_dir) {
            Ok(h) => {
                let h = Arc::new(h);
                set_host_log(Some(Arc::clone(&h)));
                let _ = sub.with_writer(MakeHostLog(h)).try_init();
            }
            Err(e) => {
                // GUI 子系统无控制台:开不了档只能往 stderr 试(重定向到文件时仍可见),
                // 宁丢不炸,但**绝不静默** —— 这条 warn 本身也走同一道脱敏闸。
                let _ = std::io::stderr().write_all(
                    format!("[bg-kernel] 宿主日志档打不开: {e} —— 降级 stderr\n").as_bytes(),
                );
                let _ = sub.with_writer(MakeStderr).try_init();
            }
        }
    }
}

// ── B9 崩溃兜底 ──────────────────────────────────────────────────

/// panic 载荷 → 文本。三类必须都接住(实测口径:`panic!("字面量")` 的载荷是
/// `&'static str`,`panic!(format!(…))` 是 `String`,`panic_any(其它)` 是任意类型):
/// 非字符串载荷不许让钩子自己炸掉 —— 钩子二次 panic = abort 里再 abort,日志一行不落。
pub fn panic_payload_text(payload: &(dyn Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        return (*s).to_string();
    }
    if let Some(s) = payload.downcast_ref::<String>() {
        return s.clone();
    }
    // `panic_any(Box<dyn Any + Send>)` 会多包一层(std 自己会拆一次,这里防演化)
    if let Some(b) = payload.downcast_ref::<Box<dyn Any + Send>>() {
        if let Some(s) = b.downcast_ref::<&str>() {
            return (*s).to_string();
        }
        if let Some(s) = b.downcast_ref::<String>() {
            return s.clone();
        }
    }
    // 拿不到类型名(std 不给 `dyn Any` 的 readable name),如实说"非字符串",不假装
    "<非字符串 panic 载荷>".to_string()
}

/// 现场 → **一行**可落盘文本(纯函数,无 IO,回归闸钉的就是它):
/// 线程名 + `file:line:col` + 载荷 + 回溯可得性。
///
/// 为什么要折成一行:轮转/保留按"行"计,多行 panic 报告会让 `app-YYYY-MM-DD.log` 里
/// 一半的行没有前缀,tail 与 grep 都读不出上下文。
pub fn panic_report(
    thread: &str,
    payload: &str,
    at: Option<(&str, u32, u32)>,
    backtrace: Option<&str>,
) -> String {
    let mut s = String::with_capacity(128 + payload.len());
    let _ = write!(s, "PANIC 线程={thread} ");
    match at {
        Some((file, line, col)) => {
            let _ = write!(s, "位置={}:{}:{} ", file, line, col);
        }
        None => s.push_str("位置=<未知(优化内联/无 debuginfo)> "),
    }
    let _ = write!(s, "载荷={}", fold_line(payload));
    match backtrace {
        None => s.push_str(
            " 回溯=不可得(未设 RUST_BACKTRACE=1;发布版还多一层 panic=abort+strip,真机要栈请设该环境变量复现)",
        ),
        Some(bt) => {
            let frames: Vec<&str> = bt.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
            let head = frames
                .iter()
                .take(REPORT_FRAMES)
                .copied()
                .collect::<Vec<_>>()
                .join(" ‖ ");
            let _ = write!(s, " 回溯={} 帧[{}]", frames.len(), fold_line(&head));
            if frames.len() > REPORT_FRAMES {
                let _ = write!(s, " …(+{} 帧省略)", frames.len() - REPORT_FRAMES);
            }
        }
    }
    s
}

/// 把任意文本压成一行(换行/回车显式转义,不留裸控制字符)。
fn fold_line(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('\r', "\\r")
        .replace('\n', "\\n")
        .replace('\t', "\\t")
}

thread_local! {
    /// 钩子重入闸:落盘自身若再 panic,第二次进钩子直接返回,不无限递归。
    static IN_HOOK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// 装载 panic 兜底钩子(B9)。**装得越早覆盖越广**:钩子在 panic 时刻才取全局宿主日志,
/// 所以 `logging::init` 之前的 panic 只能退回 stderr(发布版无控制台 = 看不见),init 之后的
/// 一律进日期档 —— 装配根因此把本调用放在 `main` 第一句(bg-app/src/main.rs:18)。
/// 幂等:重复调用只装一次(`Once`),并把此前已装的钩子接在后面(不吞掉默认钩子)。
///
/// **release 档 `panic = "abort"` 的边界(如实写清,不许含糊)**:
/// - 钩子**会执行** —— abort 发生在 panic 展开之前/std 在 abort 档里仍先跑钩子,
///   所以现场文本能落盘(这正是本项要的:进程无声消失时至少留下一行"为什么");
/// - 但**不可恢复**:`abort` 直接终止进程,`catch_unwind` 拿不到控制权,UI 不会"跳过这次
///   回调继续跑"。要可恢复必须把 `[profile.release] panic` 从 `"abort"` 改成 `"unwind"`
///   (这是既有决策,本轮不动),代价 = ① 体积/链接:unwind 表 +  landing pad,发布 exe
///   变大并吃 D18 的 15 MiB 预算;② 正确性:Slint 回调/tokio 任务里恢复 unwind 等于
///   让被中断的 UI/状态机带着半成品继续跑,档案 #16 那类"回调内 panic"会变成界面假活
///   而不是干净退出 —— 收益存疑,风险实打实;③ 现有 `unsafe`(只收口在 bg-win32)在
///   unwind 路径上的清理不变式没人证明过。
///   **结论:留给机主裁决,本轮不改 profile。**
pub fn install_panic_hook() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            // 重入闸:已在钩子里 → 立刻返回(宁可少打一条,绝不递归 panic)
            if IN_HOOK.with(|c| c.replace(true)) {
                return;
            }
            let text = panic_hook_text(info);
            match host_log() {
                Some(h) => h.record_error(&text),
                // 没宿主日志档(调试版/ init 失败):控制台看得见就算落盘
                None => {
                    let _ = writeln!(std::io::stderr(), "ERROR {text}");
                }
            }
            // 把 OS 侧缓冲冲掉:debug 档的 stdout/stderr 是行缓冲,挂死前先落
            let _ = std::io::stderr().flush();
            let _ = std::io::stdout().flush();
            // 再交给上一个钩子(默认钩子会往 stderr 打展开信息)
            prev(info);
            IN_HOOK.with(|c| c.set(false));
        }));
    });
}

/// 从钩子入参拼现场文本(把"取数据"和"格式化"分开:格式化是纯函数 [`panic_report`])。
fn panic_hook_text(info: &std::panic::PanicHookInfo<'_>) -> String {
    let thread = std::thread::current();
    let name = thread.name().unwrap_or("<unnamed>");
    let at = info.location().map(|l| (l.file(), l.line(), l.column()));
    let payload = panic_payload_text(info.payload());
    // 回溯能不能拿到,本身就是要落进日志的事实(release strip 后常常拿不到)
    let bt = std::backtrace::Backtrace::capture();
    let frames = match bt.status() {
        std::backtrace::BacktraceStatus::Captured => Some(bt.to_string()),
        _ => None,
    };
    panic_report(name, &payload, at, frames.as_deref())
}
