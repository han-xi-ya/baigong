//! Node.js:官网版本面是 nodejs.org 的 dist 索引 + nodejs/Release 的生命周期表,**两家一起**才出结论。
//!
//! 出处逐字对照(hanxi 源仓 `internal/modules/envcheck/nodeversion/`):
//! · 端点 `remote.go:18-19`:`https://nodejs.org/dist/index.json`(上限 `1 << 20`,`remote.go:20`)
//!  与 `https://raw.githubusercontent.com/nodejs/Release/main/schedule.json`
//!  (上限 `512 << 10`,`remote.go:21`);下载页 `remote.go:22` `https://nodejs.org/en/download`;
//!  请求头 `remote.go:81,85` 均 `Accept: application/json`;
//! · 读取的字段 `remote.go:37-40`:索引数组元素的 `version` / `date` / `lts`
//!  (`lts` 两种形态:`false`/`null` 或 LTS 代号字符串 —— `ltsValue.UnmarshalJSON` `remote.go:27-35`);
//!  schedule 是 `{"v22":{start,lts,maintenance,end,codename},...}` 的映射(`remote.go:42-48`);
//! · **正式版口径** `remote.go:107-176`:
//!  ① 行版本必须整三段匹配 `^v?(\d+)\.(\d+)\.(\d+)$`(`compare.go:8`),
//!      `v27.0.0-alpha.0.2.0` 这类多段/带后缀的**形状**直接出局(`remote.go:108-110`);
//!  ② `date` 必须是**真实日历日**(`validDate` `remote.go:178-181`);
//!  ③ 同 major 内按数值序降序(`:112-118`);
//!  ④ schedule 的键必须带 `v` 前缀且主干可解为整数(`scheduleMajor` `remote.go:183-187`);
//!  ⑤ 通道资格看"今天":`start` 为空、`today < start`、`end` 非空且 `today >= end` → 该线整条出局
//!  (`remote.go:125-127`);
//!  ⑥ **LTS 线** = `lts` 非空且 `today >= lts` 的最大 major(`:128-133`);
//!  **Current 线** = 未进 LTS 且 `today < (lts|maintenance|end 之首个非空)` 的最大 major(`:134-142`);
//!  ⑦ LTS 通道只认**该线里第一条 `lts` 字段非空**的行(`:148-151`)——
//!  同 major 的 `lts:false` 行(取证里 v26.12.1/26.12.0/26.11.1/26.11.0)一律不能当 LTS;
//!  ⑧ 通道版本去前导 `v`(`strings.TrimPrefix`,`:158,170`),LTS 代号取自行本身,
//!      `today >= maintenance` 时话术落 "· Maintenance LTS",否则 "· Active LTS"(`:152-157`);
//!  Current 通道话术固定 "最新功能通道"(`:169`)。
//! · 两通道皆空 = 失败(`remote.go:97-99` "Node.js 官网响应中未找到 LTS 或 Current 版本")。

use std::collections::BTreeMap;

use serde_json::Value;

use super::util;
use super::{Channel, Row};

pub const INDEX_ENDPOINT: &str = "https://nodejs.org/dist/index.json";
pub const SCHEDULE_ENDPOINT: &str =
    "https://raw.githubusercontent.com/nodejs/Release/main/schedule.json";
pub const DOWNLOAD_PAGE: &str = "https://nodejs.org/en/download";
pub const INDEX_MAX_BYTES: u64 = 1 << 20;
pub const SCHEDULE_MAX_BYTES: u64 = 512 << 10;
pub const HEADERS: &[(&str, &str)] = &[("Accept", "application/json")];

/// 一条索引行(已按①②筛过)。
struct Indexed {
    key: (u64, u64, u64),
    version: String,
    date: String,
    lts: Option<String>,
}

/// schedule 的一行(逐字 `scheduleEntry`,remote.go:42-48)。
struct Schedule {
    start: String,
    lts: String,
    maintenance: String,
    end: String,
}

fn parse_version(raw: &str) -> Option<(u64, u64, u64)> {
    let s = raw.trim();
    let s = match s.strip_prefix('v').or_else(|| s.strip_prefix('V')) {
        Some(rest) => rest,
        None => s,
    };
    let mut it = s.split('.');
    let major = util::uint(it.next()?)?;
    let minor = util::uint(it.next()?)?;
    let patch = util::uint(it.next()?)?;
    if it.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

fn str_field(item: &Value, key: &str) -> String {
    item.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

/// `ltsValue.UnmarshalJSON`:仅字符串形态算代号,`false`/`null`/缺失算无代号。
fn lts_codename(item: &Value) -> Option<String> {
    match item.get("lts") {
        Some(Value::String(s)) if !s.is_empty() => Some(s.clone()),
        _ => None,
    }
}

/// 两个响应体 + "今天"(`YYYY-MM-DD`)→ LTS / Current 通道(口径见文件头注①-⑧)。
pub fn channels(
    index_body: &str,
    schedule_body: &str,
    today: &str,
) -> Result<Vec<Channel>, String> {
    let root: Value =
        serde_json::from_str(index_body).map_err(|e| format!("解析 Node.js 官网版本失败: {e}"))?;
    let items = root
        .as_array()
        .ok_or_else(|| "解析 Node.js 官网版本失败: 响应不是数组".to_string())?;

    // ①②③ 按 major 分组,组内降序
    let mut by_major: BTreeMap<u64, Vec<Indexed>> = BTreeMap::new();
    for item in items {
        let raw = str_field(item, "version");
        let date = str_field(item, "date");
        let Some(key) = parse_version(&raw) else {
            continue;
        };
        if !util::is_iso_date(&date) {
            continue;
        }
        let version = raw
            .trim()
            .strip_prefix('v')
            .unwrap_or(raw.trim())
            .to_string();
        by_major.entry(key.0).or_default().push(Indexed {
            key,
            version,
            date,
            lts: lts_codename(item),
        });
    }
    for group in by_major.values_mut() {
        group.sort_by(|a, b| {
            b.key
                .0
                .cmp(&a.key.0)
                .then(b.key.1.cmp(&a.key.1))
                .then(b.key.2.cmp(&a.key.2))
        });
    }

    // ④⑤⑥ schedule 判定
    let sched: Value = serde_json::from_str(schedule_body)
        .map_err(|e| format!("解析 Node.js 生命周期失败: {e}"))?;
    let map = sched
        .as_object()
        .ok_or_else(|| "解析 Node.js 生命周期失败: 响应不是对象".to_string())?;
    let mut lts_major: Option<u64> = None;
    let mut lts_entry: Option<Schedule> = None;
    let mut current_major: u64 = 0;
    for (key, entry) in map {
        let Some(major) = schedule_major(key) else {
            continue;
        };
        let sch = Schedule {
            start: str_field(entry, "start"),
            lts: str_field(entry, "lts"),
            maintenance: str_field(entry, "maintenance"),
            end: str_field(entry, "end"),
        };
        if sch.start.is_empty()
            || today < sch.start.as_str()
            || (!sch.end.is_empty() && today >= sch.end.as_str())
        {
            continue;
        }
        if !sch.lts.is_empty() && today >= sch.lts.as_str() {
            if lts_major.map(|m| major > m).unwrap_or(true) {
                lts_major = Some(major);
                lts_entry = Some(sch);
            }
            continue;
        }
        let mut current_end = sch.lts.clone();
        if current_end.is_empty() {
            current_end = sch.maintenance.clone();
        }
        if current_end.is_empty() {
            current_end = sch.end.clone();
        }
        if (current_end.is_empty() || today < current_end.as_str()) && major > current_major {
            current_major = major;
        }
    }

    let mut channels: Vec<Channel> = Vec::new();
    // ⑦⑧ LTS 通道
    if let Some(major) = lts_major.filter(|m| *m > 0) {
        if let Some(group) = by_major.get(&major) {
            for row in group {
                let Some(codename) = row.lts.clone() else {
                    continue;
                };
                let maintenance = lts_entry
                    .as_ref()
                    .map(|s| s.maintenance.clone())
                    .unwrap_or_default();
                let suffix = if !maintenance.is_empty() && today >= maintenance.as_str() {
                    "· Maintenance LTS"
                } else {
                    "· Active LTS"
                };
                channels.push(Channel {
                    key: "lts".to_string(),
                    label: "LTS".to_string(),
                    detail: format!("{codename} {suffix}").trim().to_string(),
                    releases: vec![Row {
                        version: row.version.clone(),
                        published: row.date.clone(),
                    }],
                });
                break;
            }
        }
    }
    // Current 通道
    if current_major > 0 {
        if let Some(group) = by_major.get(&current_major) {
            if let Some(row) = group.first() {
                channels.push(Channel {
                    key: "current".to_string(),
                    label: "Current".to_string(),
                    detail: "最新功能通道".to_string(),
                    releases: vec![Row {
                        version: row.version.clone(),
                        published: row.date.clone(),
                    }],
                });
            }
        }
    }
    if channels.is_empty() {
        return Err("Node.js 官网响应中未找到 LTS 或 Current 版本".to_string());
    }
    Ok(channels)
}

/// `scheduleMajor`(remote.go:183-187):键必须带 `v` 前缀,其余全为数字。
fn schedule_major(key: &str) -> Option<u64> {
    let rest = key.strip_prefix('v')?;
    util::uint(rest)
}

/// `nodeversion.VersionLine`(compare.go:31-36):**主版本即线**(旧仓与百工 `facts::version_line` 同调)。
pub fn version_line(raw: &str) -> String {
    match parse_version(raw) {
        Some((major, _, _)) => major.to_string(),
        None => String::new(),
    }
}

/// `nodeversion.Compare`(compare.go:39-52)。
pub fn compare(a: &str, b: &str) -> Option<std::cmp::Ordering> {
    let left = parse_version(a)?;
    let right = parse_version(b)?;
    Some(
        left.0
            .cmp(&right.0)
            .then(left.1.cmp(&right.1))
            .then(left.2.cmp(&right.2)),
    )
}
