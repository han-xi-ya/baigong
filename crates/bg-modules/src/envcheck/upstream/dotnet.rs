//! .NET:微软官方 CDN 的 release-metadata 索引(单一官方口径,无 vendor 歧义)。
//!
//! 出处逐字对照(hanxi 源仓 `internal/modules/envcheck/dotnetversion/`):
//! · 端点 `remote.go:20` `https://builds.dotnet.microsoft.com/dotnet/release-metadata/releases-index.json`
//!  (上限 `256 << 10`,`remote.go:22`);下载页 `remote.go:21` `https://dotnet.microsoft.com/download/dotnet`;
//!  请求头 `remote.go:80` `Accept: application/json`;
//! · 读取的字段 `remote.go:42-50`:顶层 `releases-index` 数组里每条线的
//!   `channel-version` / `latest-release` / `latest-release-date` / `support-phase` /
//!   `release-type` / `latest-runtime` / `latest-sdk` / `eol-date`;
//! · **正式版口径** `remote.go:96-160`(这一家的特点是**结构漂移一律报错**,不静默吞):
//!  ① 索引为空 → 失败(`:97-99` ".NET 发布索引为空");
//!  ② `channel-version` 必须整串 `^(\d+)\.(\d+)$`,否则失败(`:102-104`);
//!  ③ 版本线重复 → 失败(`:105-107`);
//!  ④ `support-phase`(去空白小写)只认受控词表 `remote.go:27-32`:
//!      `active`/`maintenance` 保留,`preview`/`eol` 映射为空标签 → **整线出局**(`:110-116`);
//!  词表外的取值 → 失败(`:111-113`,支持策略改名必须响);
//!  ⑤ `release-type` 只认 `lts`/`sts`(`remote.go:34-38`),词表外 → 失败(`:117-120`);
//!  ⑥ **版本以 `latest-runtime` 为权威**,缺失才回退 `latest-release`(`:122-125`);
//!  且必须整串 `^(\d+)\.(\d+)\.(\d+)$`(`compare.go:11`)—— 带 `-preview`/`-rc` 后缀的一律
//!  当"不是正式版本"报错(`:126-128`),这是 preview 线之外的第二道预发布闸;
//!  ⑦ `eol-date` 非空时必须是 `^\d{4}-\d{2}-\d{2}$`(`remote.go:40,130-133`),否则失败;
//!  且 `eol < today` → 整线出局(`:134-137`);
//!  ⑧ `latest-release-date` 归一:空 → 空;已是 `YYYY-MM-DD` → 原样;否则按 RFC3339 解成 UTC 日期,
//!  解不了 → 失败(`normalizeDate` `remote.go:195-206` + 调用点 `:138-141`);
//!  ⑨ 通道:key `dotnet-<线>`、label `.NET <线>`、detail 逐字拼
//!      `<LTS|STS> · <活跃支持|维护支持>[ · SDK <sdk>][ · 支持至 <eol>]`(`:143-148,159-168`);
//!  ⑩ 受支持线为零 → 失败(`:150-152`);排序按版本线数值降序(`:153-155`)。
//!
//! 屏上只挂两条通道(`models.go:34-47` 的 `SelectChannels`:本机线置顶 + 最新线)——
//! 那是投影层的事,`collect.rs::upstream_query` 今天只取 `releases[0]`,本模块不掺和。

use serde_json::Value;

use super::util;
use super::{Channel, Row};

pub const ENDPOINT: &str =
    "https://builds.dotnet.microsoft.com/dotnet/release-metadata/releases-index.json";
pub const DOWNLOAD_PAGE: &str = "https://dotnet.microsoft.com/download/dotnet";
pub const MAX_BYTES: u64 = 256 << 10;
pub const HEADERS: &[(&str, &str)] = &[("Accept", "application/json")];

/// `remote.go:27-32` 的受控词表:值 = 屏上的支持阶段话术,空串 = 不作为受支持正式版线展示。
const SUPPORT_PHASES: &[(&str, &str)] = &[
    ("active", "活跃支持"),
    ("maintenance", "维护支持"),
    ("preview", ""),
    ("eol", ""),
];

/// `remote.go:35-38` 的策略标签词表(词表外报错)。
const RELEASE_TYPES: &[(&str, &str)] = &[("lts", "LTS"), ("sts", "STS")];

fn word<'a>(table: &[(&'a str, &'a str)], key: &str) -> Option<&'a str> {
    table.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}

/// 整串 `X.Y.Z`(compare.go:11):严格三段,预发布后缀一律拒。
fn parse_version(raw: &str) -> Option<(u64, u64, u64)> {
    let s = raw.trim();
    let mut it = s.split('.');
    let major = util::uint(it.next()?)?;
    let minor = util::uint(it.next()?)?;
    let patch = util::uint(it.next()?)?;
    if it.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

/// `linePattern`(compare.go:12):整串 `X.Y`。
fn parse_line(raw: &str) -> Option<(u64, u64)> {
    let s = raw.trim();
    let mut it = s.split('.');
    let major = util::uint(it.next()?)?;
    let minor = util::uint(it.next()?)?;
    if it.next().is_some() {
        return None;
    }
    Some((major, minor))
}

/// `normalizeDate`(remote.go:195-206)。
fn normalize_date(raw: &str) -> Result<String, String> {
    if raw.is_empty() {
        return Ok(String::new());
    }
    if util::is_iso_date_shape(raw) {
        return Ok(raw.to_string());
    }
    util::rfc3339_utc_date(raw).ok_or_else(|| format!("{raw:?} 不是可识别的发布日期"))
}

fn text(item: &Value, key: &str) -> String {
    item.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_string()
}

/// `remote.go:159-168` 的 detail 拼装。
fn channel_detail(type_label: &str, phase_label: &str, sdk: &str, eol: &str) -> String {
    let mut detail = format!("{type_label} · {phase_label}");
    if !sdk.is_empty() {
        detail.push_str(&format!(" · SDK {sdk}"));
    }
    if !eol.is_empty() {
        detail.push_str(&format!(" · 支持至 {eol}"));
    }
    detail
}

/// releases-index 响应体 + "今天"(`YYYY-MM-DD`)→ 受支持版本线通道(口径见头注①-⑩)。
/// 结构漂移返回 Err(旧仓同调:报错而不是猜)。
pub fn channels(body: &str, today: &str) -> Result<Vec<Channel>, String> {
    let root: Value =
        serde_json::from_str(body).map_err(|e| format!("解析 .NET 发布索引失败: {e}"))?;
    let items = root
        .get("releases-index")
        .and_then(Value::as_array)
        .ok_or_else(|| "解析 .NET 发布索引失败: 缺少 releases-index 数组".to_string())?;
    if items.is_empty() {
        return Err(".NET 发布索引为空".to_string());
    }
    let mut seen: Vec<(u64, u64)> = Vec::new();
    let mut out: Vec<((u64, u64), Channel)> = Vec::new();
    for line in items {
        let channel_version = text(line, "channel-version");
        let Some(parsed) = parse_line(&channel_version) else {
            return Err(format!(
                ".NET channel-version {channel_version:?} 不符合 major.minor 结构"
            ));
        };
        if seen.contains(&parsed) {
            return Err(format!(".NET channel-version {channel_version:?} 重复出现"));
        }
        seen.push(parsed);
        let phase_key = text(line, "support-phase").to_lowercase();
        let Some(phase_label) = word(SUPPORT_PHASES, &phase_key) else {
            return Err(format!(
                ".NET {channel_version} support-phase {:?} 无法识别",
                text(line, "support-phase")
            ));
        };
        if phase_label.is_empty() {
            continue; // preview / eol 线整条出局
        }
        let type_key = text(line, "release-type").to_lowercase();
        let Some(type_label) = word(RELEASE_TYPES, &type_key) else {
            return Err(format!(
                ".NET {channel_version} release-type {:?} 无法识别",
                text(line, "release-type")
            ));
        };
        // ⑥ latest-runtime 是版本关系的权威口径
        let mut runtime = text(line, "latest-runtime");
        if runtime.is_empty() {
            runtime = text(line, "latest-release");
        }
        if parse_version(&runtime).is_none() {
            return Err(format!(
                ".NET {channel_version} latest-runtime {runtime:?} 不是正式版本"
            ));
        }
        let raw_eol = text(line, "eol-date");
        let mut eol = String::new();
        if !raw_eol.is_empty() {
            if !util::is_iso_date_shape(&raw_eol) {
                return Err(format!(
                    ".NET {channel_version} eol-date {raw_eol:?} 不是 ISO 日期"
                ));
            }
            eol = raw_eol;
            if eol.as_str() < today {
                continue;
            }
        }
        let published = normalize_date(&text(line, "latest-release-date"))
            .map_err(|e| format!(".NET {channel_version} latest-release-date: {e}"))?;
        out.push((
            parsed,
            Channel {
                key: format!("dotnet-{channel_version}"),
                label: format!(".NET {channel_version}"),
                detail: channel_detail(type_label, phase_label, &text(line, "latest-sdk"), &eol),
                releases: vec![Row {
                    version: runtime,
                    published,
                }],
            },
        ));
    }
    if out.is_empty() {
        return Err(".NET 发布索引中没有受支持的版本线".to_string());
    }
    out.sort_by_key(|entry| std::cmp::Reverse(entry.0));
    Ok(out.into_iter().map(|(_, channel)| channel).collect())
}

/// `dotnetversion.VersionLine`(compare.go:29-39):接受 `9.0` 与 `9.0.8` 两种形态,归一到 `X.Y`。
pub fn version_line(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some((major, minor)) = parse_line(trimmed) {
        return format!("{major}.{minor}");
    }
    match parse_version(trimmed) {
        Some((major, minor, _)) => format!("{major}.{minor}"),
        None => String::new(),
    }
}

/// `dotnetversion.Compare`(compare.go:42-55):严格三段数值序(预发布后缀解不出 → None)。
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
