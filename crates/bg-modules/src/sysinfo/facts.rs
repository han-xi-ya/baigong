//! sysinfo 的**纯判据面** —— 事实三态、字段归一、话术词表。零 IO、零 WinAPI、零时钟。
//!
//! ## 为什么三态是这一族的第一纪律
//! hanxi 侧的口径写在两处,方向一致但强度不同:
//! - 包注释 `../hanxi/internal/modules/sysinfo/report.go:3-4`「个别事实……首版**如实缺席**
//!   (前端不装作"没有=不存在",字段级空值即事实边界)」;
//! - 段级降级 `../hanxi/internal/modules/sysinfo/service.go:202-203`「段级失败如实记入
//!   Errors(前端告警条呈现),成功段照常送达——**绝不为"表观全绿"隐藏采集边界**」。
//!   前端把空串渲染成 `—`(`SysInfoView.vue:163` 等十余处 `x || '—'`),
//!   而 `format.ts:8-14` 的 `fmtSize` 把 **0 也折成 `—`**,hanxi 自己为此另开一档
//!   (`SysInfoView.vue:83-85` 原注「fmtSize 把 0 显示为 '—'(档案缺项语义),但实测 0 是
//!   **结论**不是缺项……必须如实显示 "0 B"」)。
//!
//! ⇒ 空串/0/null 同时背负"值"与"没值"两种意思,是这一族最容易说谎的地方。百工侧因此
//!   把**每个字段**做成 [`Fact`] 三态:`Known(0)` 与 `Absent(原因)` 在类型层就分家,
//!   采集器不可能用空串冒充"这台机器没有",UI 也不可能拿到一个看不出差别的值。
//!
//! ## 归一函数为什么住在这里(而不是装配根)
//! 每一段都要照 hanxi 的口径改写过原文(产品名规一、构建号取段、开机时长人话化、
//! 驱动日期两形制),这些是**判据**不是取数:纯函数、可表驱动测、跨机器成立。
//! 逐条出处写在每个函数的注释里,不采信草案。

use std::fmt::Write as _;

use serde_json::{json, Value};

// ── 事实三态 ──────────────────────────────────────────────────────────────

/// 一个字段的事实。`Known` 里 `0`/`false`/`"0 B"` 都是**结论**;
/// `Absent` 必须带原因档 —— "拿不到"与"没有"是两件事(见文件头注)。
#[derive(Debug, Clone, PartialEq)]
pub enum Fact {
    /// 采集成功的事实(带值)
    Known(Value),
    /// 采集不到:原因档,供话术与 errors 复用
    Absent(Reason),
}

/// 拿不到的原因。分档的依据是**处置不同**:键不存在与 API 失败不是一回事,
/// 前者是这台机器的形状(组装机常缺 SKU),后者是采集件自己坏了(必须出声)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reason {
    /// 注册表键在本机不存在(实证:`HKLM\HARDWARE\DESCRIPTION\System\BaseBoard`
    /// 在本机 2026-12-06 直查即缺席,而 hanxi `collect_windows.go:56` 拿它做型号回落)
    KeyAbsent,
    /// 键在、值名不在(hanxi `Get*Value` 的 `err != nil` 分支同款)
    ValueAbsent,
    /// 值在场但类型不合(实证:本机 GPU 的 `DriverDate` 是 `REG_SZ`「8-21-2025」,
    /// hanxi `collect_windows.go:320` 只读整型档 ⇒ 它那一格恒空)
    TypeMismatch,
    /// 系统调用失败,带原始错误文本(采集件的失败必须**逐字**上抛,不许折成"没有")
    ApiFailure(String),
    /// 采集器没交这一格(装配根漏接一格时用它,与"机器上真没有"区分开)
    NotCollected,
}

impl Reason {
    /// 原因的人话档(单源;UI 不许自造第二套 —— 口径同 `bg_artifact::spec::ProofClass::phrase`)。
    pub fn phrase(&self) -> String {
        match self {
            Reason::KeyAbsent => "本机没有这个注册表键".to_string(),
            Reason::ValueAbsent => "该注册表值不存在".to_string(),
            Reason::TypeMismatch => "值类型与预期不符,读不出内容".to_string(),
            Reason::ApiFailure(e) => format!("采集调用失败：{e}"),
            Reason::NotCollected => "采集器未提供这一格".to_string(),
        }
    }
}

impl Fact {
    /// 文本字段:空白一律判"没读到",不许当值下发(空串冒充"这台机器没有名字"的形状起点)。
    pub fn text(raw: &str) -> Self {
        if raw.trim().is_empty() {
            Fact::Absent(Reason::ValueAbsent)
        } else {
            Fact::Known(json!(raw))
        }
    }

    /// 数值字段:**0 是合法结论**(待机页归零、可用内存 0、逻辑核 0 都是事实)。
    /// 数值没有"空串"这一说,所以本口不做非空判定 —— 拿不到请交给 [`Fact::absent`]。
    pub fn number(v: i64) -> Self {
        Fact::Known(json!(v))
    }

    /// 列表字段(网卡的地址、以后各家的多值格)。**空列表是事实**
    /// (一块没分到地址的网卡确实存在),拿不到才给 [`Fact::absent`]。
    /// 反例出处:hanxi `collect_windows.go:392` 写的是 `if addrs, aerr := ifi.Addrs(); aerr == nil`
    /// —— `aerr != nil` 时既不记 errors 也不置字段,地址栏静默变空。本家不许学这一手。
    pub fn list(items: Vec<Value>) -> Self {
        Fact::Known(Value::Array(items))
    }

    /// 布尔字段(同样没有空值档;真拿不到用 [`Fact::absent`])。
    pub fn flag(v: bool) -> Self {
        Fact::Known(json!(v))
    }

    /// 采集失败:必须带原因。
    pub fn absent(reason: Reason) -> Self {
        Fact::Absent(reason)
    }

    pub fn is_known(&self) -> bool {
        matches!(self, Fact::Known(_))
    }

    /// 下发档:`Known` 原样给值;`Absent` 给**带原因的对象**(键 `absent`),
    /// 于是消费方永远分得清"这是值"还是"这是缺项",零二次约定。
    pub fn to_json(&self) -> Value {
        match self {
            Fact::Known(v) => v.clone(),
            Fact::Absent(r) => json!({ "absent": r.phrase() }),
        }
    }
}

// ── 话术词表 ──────────────────────────────────────────────────────────────

/// "拿不到"的统一前缀(呈现层的单源;`—` 单独出现就是谎报 —— 见文件头注的 `fmtSize` 坑)。
pub const UNAVAILABLE_PREFIX: &str = "采集不到";

/// 本家**一句都不许发出**的话术。自建模块只读 ⇒ 任何"已改动机器"的完成式都是谎话:
/// 维护动作(清待机/清空工作集)只登记不实施(机主裁决 `docs/refactor/DECISIONS.md:251`
/// D54 行「sysinfo 只读报告先行；内存清理等写动作不捆绑」、
/// `docs/refactor/MODULES.md:101`「其他维护动作需单列」),
/// 而安装/启停整族在本家没有对应物(B 路裁决,见 `spec.rs` 头注)。
pub const FORBIDDEN_CLAIMS: &[&str] = &[
    "已清理",
    "清理完成",
    "已释放",
    "已安装",
    "已卸载",
    "已启动",
    "已停止",
    "无需清理",
];

/// 段级失败串模板(hanxi `service.go:215` 原文 `rep.Errors = append(rep.Errors, name+": "+err.Error())`)。
/// 段名用下发键(`gpus`/`network`/…),与前端 banner 的枚举值同文(`SysInfoView.vue:150`)。
pub fn section_error(section_key: &str, cause: &str) -> String {
    format!("{section_key}: {cause}")
}

// ── 归一函数(逐条对 hanxi 行号) ─────────────────────────────────────────

/// 注册表 `ProductName` 规一(hanxi `collect_windows.go:97-103`)。
/// 一手事实:本机 `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProductName`
/// 2026-12-06 直查为 `Windows 10 Pro`,而同键 `BuildLabEx` = `22621.1.amd64fre.…`
/// ⇒ 构建号 ≥22000 时按 11 显示,除此之外原样透出(hanxi 原注「不猜不造」)。
pub fn normalize_product_name(registry_name: &str, build: &str) -> String {
    if registry_name.contains("Windows 10") && major_build(build) >= 22000 {
        return registry_name.replacen("Windows 10", "Windows 11", 1);
    }
    registry_name.to_string()
}

/// 构建号主段(`"22631.4317"` → 22631;非数字 → 0)。hanxi `collect_windows.go:106-116`
/// 同判据(逐字符累乘,字典序不参与)。
pub fn major_build(build: &str) -> u32 {
    let base = build.trim().split('.').next().unwrap_or("").trim();
    let mut n: u32 = 0;
    for c in base.chars() {
        if !c.is_ascii_digit() {
            return 0;
        }
        n = n.saturating_mul(10).saturating_add(c as u32 - '0' as u32);
    }
    n
}

/// `BuildLabEx` 剥壳取两段(hanxi `collect_windows.go:73-77` + `:118-124`)。
/// 原注「BuildLabEx 带 UBR」;本机实测 `22621.1.amd64fre.ni_release.220506-1250`,
/// 所以 `TrimSuffix(".amd64fre")` 在这条形制上**是空操作**(尾巴不在末尾),
/// 真正生效的是随后的取两段 ⇒ 本口两步都留,与 hanxi 逐字同序。
pub fn build_from_lab(lab: &str) -> String {
    let trimmed = lab.strip_suffix(".amd64fre").unwrap_or(lab);
    first_two_segments(trimmed)
}

/// 取前两段(`"22621.1.x"` → `"22621.1"`)。hanxi `collect_windows.go:118-124`。
pub fn first_two_segments(lab: &str) -> String {
    let parts: Vec<&str> = lab.split('.').collect();
    if parts.len() >= 2 {
        format!("{}.{}", parts[0], parts[1])
    } else {
        lab.to_string()
    }
}

/// 开机时长人话化(hanxi `collect_windows.go:403-417`)。
/// 差异只有一处:hanxi 对负数返回**空串**,百工侧返回 `None` —— 空串会和三态里的
/// "值"混在一起(文件头注那条),而"拿不到 tick"根本不该走到格式化这一步。
pub fn format_uptime(seconds: i64) -> Option<String> {
    if seconds < 0 {
        return None;
    }
    let (d, h, m) = (seconds / 86400, seconds % 86400 / 3600, seconds % 3600 / 60);
    let mut s = String::new();
    if d > 0 {
        let _ = write!(s, "{d}天{h}小时{m}分钟");
    } else if h > 0 {
        let _ = write!(s, "{h}小时{m}分钟");
    } else if m > 0 {
        let _ = write!(s, "{m}分钟");
    } else {
        let _ = write!(s, "{seconds}秒");
    }
    Some(s)
}

/// 驱动日期 `REG_SZ` 形制(`"8-21-2025"` → `"2025-08-21"`)。
/// 本机实测 `HKLM\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-…}\0000\DriverDate`
/// 就是这个字符串形制(hanxi `collect_windows.go:320-322` 只读整型档,拿不到它)。
/// 只认 `月-日-年` 三段纯数字,不合即 `None`(不猜分隔符,不猜顺序)。
pub fn driver_date_from_text(s: &str) -> Option<String> {
    let segs: Vec<&str> = s.trim().split('-').collect();
    if segs.len() != 3 {
        return None;
    }
    let month: u32 = segs[0].parse().ok()?;
    let day: u32 = segs[1].parse().ok()?;
    let year: u32 = segs[2].parse().ok().filter(|y| (1970..2100).contains(y))?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    Some(format!("{year:04}-{month:02}-{day:02}"))
}

/// 驱动日期 FILETIME 形制(`DriverDateData`/整型 `DriverDate`,100ns 自 1601-01-01)
/// → `YYYY-MM-DD`。换算口径与 hanxi `collect_windows.go:321` 同(减 116444736000000000
/// 个 100ns 再按秒取日期),但**偏移分钟数由调用方给**:
/// 复用 `bg_win32::time::local_offset_min()`(time.rs:137,GetDynamicTimeZoneInformation)。
/// 本机金标准(2026-12-06 实测,同一键内两值互证):
/// `0x01DC122E89904000` +480 分 → `2025-08-21` = 同键 `DriverDate` 文本「8-21-2025」;
/// `0x01D9763FB070C000` 是 UTC `2023-04-23T23:59:49Z`,+480 分 → `2023-04-24` = 文本「4-24-2023」
/// ⇒ **必须带本地时区偏移**,否则第二枚会少一天(判据在 `tests/sysinfo_spec.rs` 钉死)。
pub fn driver_date_from_filetime(ticks_100ns: i64, offset_minutes: i32) -> Option<String> {
    const TICKS_PER_DAY: i64 = 86400 * 10_000_000;
    const EPOCH_1601: i64 = 116_444_736_000_000_000;
    if ticks_100ns <= 0 {
        return None; // hanxi :320 同判据(ft > 0 才格式化)
    }
    // div_euclid 而不是 `/`:偏移为负(西半球)时截断除法会少一天
    let days = (ticks_100ns - EPOCH_1601 + i64::from(offset_minutes) * 60 * 10_000_000)
        .div_euclid(TICKS_PER_DAY);
    Some(civil_from_days(days))
}

/// days-from-1970-01-01 → `YYYY-MM-DD`(Howard Hinnant 的 civil_from_days,纯算术、跨平台可跑)。
/// 刻意不用 `SystemTime`/`chrono`:判据要能在任何机器(含 CI)上复现同一组金标准。
fn civil_from_days(days: i64) -> String {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = doy - (153 * mp + 2) / 5 + 1; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{year:04}-{m:02}-{d:02}")
}

/// 卷类型码 → 词表(hanxi `collect_windows.go:346-359` 的六档;词表值原样照抄,
/// 前端 `SysInfoView.vue:128` 拿 `unknown: '未知'` 兜底,所以本家**不许**自创新词)。
pub fn drive_type_label(code: u32) -> &'static str {
    match code {
        3 => "fixed",     // DRIVE_FIXED
        2 => "removable", // DRIVE_REMOVABLE
        4 => "network",   // DRIVE_REMOTE
        5 => "cdrom",     // DRIVE_CDROM
        6 => "ramdisk",   // DRIVE_RAMDISK
        _ => "unknown",   // DRIVE_UNKNOWN / DRIVE_NO_ROOT_DIR
    }
}
