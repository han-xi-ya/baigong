//! 官网解析层的共用件:纯数字段扫描与**日期口径**。
//!
//! 为什么手写而不用正则:仓里没有 regex 依赖(`bg-modules/Cargo.toml`),而为六条模式
//! 引一枚新依赖要机主裁决;手写件逐条对旧仓 `internal/modules/envcheck/*version/compare.go`
//! 的 regexp 字面量,读起来比正则更难写错。
//!
//! 全部纯函数:零 IO、零时钟、零网络。"今天"由调用方以 `YYYY-MM-DD` 传入
//! (旧仓用 `time.Now()`,百工的判据必须可在离线测试里钉死)。

/// 整段必须是十进制数字(≥1 位)且能进 u64;否则 None。
/// 对应 Go 的 `(\d+)` + `strconv.ParseUint(_,10,64)`。
pub(crate) fn uint(s: &str) -> Option<u64> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse::<u64>().ok()
}

/// 形如 `YYYY-MM-DD`(不校验月日区间,只校验形状)。
/// 对应旧仓 `dotnetversion/remote.go:40` 的 `^\d{4}-\d{2}-\d{2}$`。
pub(crate) fn is_iso_date_shape(raw: &str) -> bool {
    let b = raw.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter().enumerate().all(|(i, c)| {
            if i == 4 || i == 7 {
                *c == b'-'
            } else {
                c.is_ascii_digit()
            }
        })
}

/// 真实存在的日历日(Go `time.Parse("2006-01-02")` 的严格档:形状 + 区间)。
/// 对应旧仓 `nodeversion/remote.go:178-181` 与 python `validLifecycleDate` 的日期档。
pub(crate) fn is_iso_date(raw: &str) -> bool {
    if !is_iso_date_shape(raw) {
        return false;
    }
    let month = raw[5..7].parse::<u32>().unwrap_or(0);
    let day = raw[8..10].parse::<u32>().unwrap_or(0);
    let year = raw[0..4].parse::<u32>().unwrap_or(0);
    if !(1..=12).contains(&month) {
        return false;
    }
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let last = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ => {
            if leap {
                29
            } else {
                28
            }
        }
    };
    (1..=last).contains(&day)
}

/// `YYYY-MM` 形状(Go `time.Parse("2006-01")` 只要求年份 + 月 1-12)。
/// 对应旧仓 `pythonversion/remote.go:199-204` 的第二档。
pub(crate) fn is_iso_year_month(raw: &str) -> bool {
    let b = raw.as_bytes();
    if b.len() != 7 || b[4] != b'-' {
        return false;
    }
    if !b.iter().enumerate().all(|(i, c)| {
        if i == 4 {
            *c == b'-'
        } else {
            c.is_ascii_digit()
        }
    }) {
        return false;
    }
    matches!(raw[5..7].parse::<u32>(), Ok(m) if (1..=12).contains(&m))
}

/// 生命周期那一格的日期口径:`YYYY-MM-DD` 或 `YYYY-MM` 都算有效
/// (旧仓 `pythonversion/remote.go:198-203` 的两段试解析)。
pub(crate) fn is_lifecycle_date(raw: &str) -> bool {
    is_iso_date(raw) || is_iso_year_month(raw)
}

/// 公历日 → 纪元日(Hinnant days_from_civil;用于 RFC3339 带偏移时的跨月/跨年进位)。
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Go `time.Parse(time.RFC3339, raw)` 成功后的 `.UTC().Format("2006-01-02")`。
/// 失败一律 None(旧仓把失败映射成空串或整行出局,由各调用点决定)。
///
/// 支持:可选小数秒(截断丢弃)、`Z`/`z`/`±HH:MM` 偏移;偏移会把 UTC 日期挪一天,
/// 这一步**必须**做——旧仓是 Go 标准库在做,跳过它就会出现"发布日期比本机今天还早/晚一天"
/// 的假象(取证:`untagged` 行 published 2026-03-10T17:46:43Z 之类均在 UTC 侧)。
pub(crate) fn rfc3339_utc_date(raw: &str) -> Option<String> {
    let s = raw.trim();
    if s.len() < 20 {
        return None;
    }
    let (date, rest) = s.split_at(10);
    if !is_iso_date(date) {
        return None;
    }
    // Go 的 RFC3339 布局只认 T/t 分隔(空格不是合法分隔符,别放宽)
    if !rest.starts_with('T') && !rest.starts_with('t') {
        return None;
    }
    let rest = &rest[1..];
    // HH:MM:SS
    let b = rest.as_bytes();
    if b.len() < 8
        || b[2] != b':'
        || b[5] != b':'
        || !b[0..2].iter().all(|c| c.is_ascii_digit())
        || !b[3..5].iter().all(|c| c.is_ascii_digit())
        || !b[6..8].iter().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let hour: i64 = rest[0..2].parse().ok()?;
    let min: i64 = rest[3..5].parse().ok()?;
    let sec: i64 = rest[6..8].parse().ok()?;
    if hour > 23 || min > 59 || sec > 60 {
        return None;
    }
    let mut rest = &rest[8..];
    if let Some(tail) = rest.strip_prefix('.') {
        let digits: String = tail.chars().take_while(|c| c.is_ascii_digit()).collect();
        if digits.is_empty() {
            return None;
        }
        rest = &rest[1 + digits.len()..];
    }
    let offset_min: i64 = if rest.eq_ignore_ascii_case("z") {
        0
    } else if rest.len() == 6
        && (rest.as_bytes()[0] == b'+' || rest.as_bytes()[0] == b'-')
        && rest.as_bytes()[3] == b':'
        && rest[1..3].bytes().all(|c| c.is_ascii_digit())
        && rest[4..6].bytes().all(|c| c.is_ascii_digit())
    {
        let sign = if rest.as_bytes()[0] == b'+' { 1 } else { -1 };
        let oh: i64 = rest[1..3].parse().ok()?;
        let om: i64 = rest[4..6].parse().ok()?;
        if oh > 23 || om > 59 {
            return None;
        }
        sign * (oh * 60 + om)
    } else {
        return None;
    };
    let y: i64 = date[0..4].parse().ok()?;
    let m: i64 = date[5..7].parse().ok()?;
    let d: i64 = date[8..10].parse().ok()?;
    let utc = days_from_civil(y, m, d) * 86400 + hour * 3600 + min * 60 + sec - offset_min * 60;
    let day = utc.div_euclid(86400);
    let (yy, mm, dd) = civil_from_days(day);
    Some(format!("{yy:04}-{mm:02}-{dd:02}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_date_shape_and_real_day_differ() {
        assert!(is_iso_date_shape("2026-02-30"));
        assert!(!is_iso_date("2026-02-30"));
        assert!(is_iso_date("2024-02-29"));
        assert!(is_iso_year_month("2032-10"));
        assert!(!is_iso_year_month("2032-13"));
    }

    #[test]
    fn offset_shifts_the_utc_date() {
        assert_eq!(
            rfc3339_utc_date("2026-12-03T18:14:19Z").as_deref(),
            Some("2026-12-03")
        );
        // 08:00 偏移:本地 12-03 07:00 → UTC 12-02
        assert_eq!(
            rfc3339_utc_date("2026-12-03T07:00:00+08:00").as_deref(),
            Some("2026-12-02")
        );
        assert_eq!(rfc3339_utc_date("2026-12-03 18:14:19").as_deref(), None);
        assert_eq!(
            rfc3339_utc_date("2026-12-03 18:14:19Z").as_deref(),
            None,
            "空格分隔不是 RFC3339"
        );
        assert_eq!(
            rfc3339_utc_date("2026-12-03t18:14:19Z").as_deref(),
            Some("2026-12-03")
        );
        assert_eq!(
            rfc3339_utc_date("2026-02-30T00:00:00Z").as_deref(),
            None,
            "不存在的日子要拒"
        );
        assert_eq!(rfc3339_utc_date("2026-12-03").as_deref(), None);
        assert_eq!(
            rfc3339_utc_date("2026-12-03T18:14:19.123456Z").as_deref(),
            Some("2026-12-03")
        );
    }
}
