//! Go:官网版本面就是 `go.dev/dl/` 的 JSON 模式,**没有 GitHub**。
//!
//! 出处逐字对照(hanxi 源仓 `internal/modules/envcheck/goversion/`):
//! · 端点 `remote.go:16` `https://go.dev/dl/?mode=json`;下载页 `remote.go:17`
//!   `https://go.dev/dl/`(只跳转,不取数);
//! · 正文上限 `remote.go:18` `1 << 20`;请求头 `remote.go:47` `Accept: application/json`;
//! · 读取的字段 `remote.go:21-24`:数组元素的 `version` / `stable`;
//! · **正式版口径** `remote.go:69-76`:
//!  ① `stable != true` → 整行出局(`:70-72`)—— 这条是 rc/beta 的唯一闸,
//!      `go1.27rc3` 这类串形状上能被 `compare.go:8` 的 `^(?:go)?(\d+)\.(\d+)(?:\.(\d+))?$`
//!  拒掉,但旧仓**先看 stable 字段**再看形状,两道都在;
//!  ② 归一成 `%d.%d.%d`,缺补丁段补 0(`:75-77`);同值去重(`:78-81`);
//!  ③ 按 major.minor.patch 数值序降序(`:83-86` + `compare.go:36-49`);
//!  ④ 只保留**前两条版本线**(major.minor 去重),第一条命名 `stable/Stable`,
//!  第二条命名 `oldstable/Oldstable`,拿到两条即停(`remote.go:18,88-108`);
//!  ⑤ 通道里只有一条 release,**没有发布日期**(旧仓不读 `files[].latest`,
//!  所以 `published` 逐字为空串 —— 别顺手补,屏上那一格本来就是空的)。
//! · 解析后为空 = 失败(`remote.go:55-57` "Go 官网响应中未找到稳定版本")。

use serde_json::Value;

use super::util;
use super::{Channel, Row};

/// `goVersionPattern`(compare.go:8):`(?:go)?X.Y[.Z]`,补丁段可缺。
fn parse_version(raw: &str) -> Option<(u64, u64, u64)> {
    let s = raw.trim().strip_prefix("go").unwrap_or(raw.trim());
    let mut it = s.split('.');
    let major = util::uint(it.next()?)?;
    let minor = util::uint(it.next()?)?;
    match it.next() {
        Some(patch) => {
            let patch = util::uint(patch)?;
            if it.next().is_some() {
                return None;
            }
            Some((major, minor, patch))
        }
        None => Some((major, minor, 0)),
    }
}

/// `?mode=json` 的响应体 → stable/oldstable 两条通道(口径见文件头注)。
pub fn channels(body: &str) -> Result<Vec<Channel>, String> {
    let root: Value =
        serde_json::from_str(body).map_err(|e| format!("解析 Go 官网版本失败: {e}"))?;
    let items = root
        .as_array()
        .ok_or_else(|| "解析 Go 官网版本失败: 响应不是数组".to_string())?;
    let mut seen: Vec<String> = Vec::new();
    let mut rows: Vec<((u64, u64, u64), Row)> = Vec::new();
    for item in items {
        if !item.get("stable").and_then(Value::as_bool).unwrap_or(false) {
            continue;
        }
        let raw = item.get("version").and_then(Value::as_str).unwrap_or("");
        let Some(parsed) = parse_version(raw) else {
            continue;
        };
        let version = format!("{}.{}.{}", parsed.0, parsed.1, parsed.2);
        if seen.contains(&version) {
            continue;
        }
        seen.push(version.clone());
        rows.push((
            parsed,
            Row {
                version,
                published: String::new(),
            },
        ));
    }
    rows.sort_by(|a, b| {
        b.0 .0
            .cmp(&a.0 .0)
            .then(b.0 .1.cmp(&a.0 .1))
            .then(b.0 .2.cmp(&a.0 .2))
    });

    let mut channels: Vec<Channel> = Vec::new();
    let mut seen_line: Vec<(u64, u64)> = Vec::new();
    for (parsed, row) in rows {
        let line = (parsed.0, parsed.1);
        if seen_line.contains(&line) {
            continue;
        }
        seen_line.push(line);
        let (key, label) = if channels.is_empty() {
            ("stable", "Stable")
        } else {
            ("oldstable", "Oldstable")
        };
        channels.push(Channel {
            key: key.to_string(),
            label: label.to_string(),
            detail: String::new(),
            releases: vec![row],
        });
        if channels.len() == 2 {
            break;
        }
    }
    if channels.is_empty() {
        return Err("Go 官网响应中未找到稳定版本".to_string());
    }
    Ok(channels)
}

// ── 端点形状与严格比较(供 `super::plan` / `super::compare` 取用)───────────────────

pub const ENDPOINT: &str = "https://go.dev/dl/?mode=json";
pub const DOWNLOAD_PAGE: &str = "https://go.dev/dl/";
pub const MAX_BYTES: u64 = 1 << 20;
pub const HEADERS: &[(&str, &str)] = &[("Accept", "application/json")];

/// `goversion.VersionLine`(compare.go:31-36):`X.Y`,解不出给空串。
pub fn version_line(raw: &str) -> String {
    match parse_version(raw) {
        Some((major, minor, _)) => format!("{major}.{minor}"),
        None => String::new(),
    }
}

/// `goversion.Compare`(compare.go:39-55):major.minor.patch 数值序。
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
