//! Python:两个来源合成一份目录 —— python.org 的发布 API **加** devguide 的生命周期页。
//!
//! 出处逐字对照(hanxi 源仓 `internal/modules/envcheck/pythonversion/`):
//! · 端点 `remote.go:18-20`:
//!   `https://www.python.org/api/v2/downloads/release/?is_published=true&pre_release=false`
//!  (上限 `2 << 20`,`remote.go:21`)与 `https://devguide.python.org/versions/`
//!  (上限 `2 << 20`,`remote.go:22`,头 `Accept: text/html`,`remote.go:104`);
//!  下载页 `remote.go:20` `https://www.python.org/downloads/windows/`;
//! · **发布口径** `remote.go:127-152`:
//!  ① `is_published != true` 或 `pre_release == true` → 出局(`:128-130`);
//!  ② 名称必须逐字匹配 `^Python (\d+)\.(\d+)\.(\d+)$`(`finalPattern`,`compare.go:12`)
//!  —— `Python 3.15.0rc3` / `Python 3.16.0a2` / `Python install manager 26.4` / `Python 3.14`
//!   全都在这条出局(带后缀的 rc/beta 名称形状不合,两段名也不合);
//!  ③ `major != 3` → 出局(`remote.go:132`,Python 2.x 与未来 4.x 一并挡掉);
//!  ④ `release_date` 必须能按 RFC3339 解,否则整行出局(`:134-138`);
//!  ⑤ 归一 `%d.%d.%d` + 去重 + 数值序降序(`:139-152`);
//!  ⑥ 空集合 = 失败(`:113-115` "Python 官方响应中未找到正式版本")。
//! · **生命周期口径** `parseLifecycles`(`remote.go:154-192`):
//!  ⑦ 必须有 `<section id="supported-versions">` 区块与 `<tbody>`,缺 → 报错(`:156-163`);
//!  ⑧ 每行必须**恰好 6 个 `<td>`**,列数变了 = 站点结构漂移 → 报错(`:168-171`,宁错不猜);
//!  ⑨ 首格归一后必须是 `X.Y` 且 `major == 3`,否则跳过(取证里的 `main` 行在此出局,`:172-175`);
//!  ⑩ 第三格状态只认 `bugfix` / `security`(`:176-180`)——
//!  取证里 `main` 行的 `feature` 状态即由此出局,预发布/仅开发分支不进正式通道;
//!  ⑪ 第五格 EOL 必须是 `YYYY-MM-DD` 或 `YYYY-MM`(`validLifecycleDate` `:207-213`),
//!  否则报错;同一 minor 重复出现报错(`:187-190`);整表没有正式通道报错(`:192-194`)。
//! · **通道口径** `BuildChannels` / `BuildMinorChannels`(`remote.go:81-96,216-243`):
//!  ⑫ 第一条通道 `stable / Latest stable / "Python.org 最新正式 CPython"`,只放目录里的最新正式版;
//!  ⑬ 本机 minor 仍受支持(bugfix/security)时追加该版本线的最新补丁通道,
//!  话术 `Bugfix · EOL <日期>` 或 `Security fixes · EOL <日期>`;
//!  ⑭ 与 stable 通道同版本时**不重复挂**(`remote.go:90-94`)。
//!  本机版本无法解或 major 不是 3 → 只有 stable 一条(`remote.go:217-221`)。

use serde_json::Value;

use super::util;
use super::{Channel, Row};

pub const RELEASES_ENDPOINT: &str =
    "https://www.python.org/api/v2/downloads/release/?is_published=true&pre_release=false";
pub const LIFECYCLE_ENDPOINT: &str = "https://devguide.python.org/versions/";
pub const DOWNLOAD_PAGE: &str = "https://www.python.org/downloads/windows/";
pub const RELEASES_MAX_BYTES: u64 = 2 << 20;
pub const LIFECYCLE_MAX_BYTES: u64 = 2 << 20;

/// 官方生命周期声明的一条 minor 分支。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lifecycle {
    pub minor: String,
    pub status: String,
    pub end_of_life: String,
}

/// 严格校验后的官方发布 + 生命周期集合(旧仓 `Catalog`)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Catalog {
    pub releases: Vec<Row>,
    pub lifecycles: Vec<Lifecycle>,
}

/// `versionPattern`(compare.go:11):`(?:Python\s+)?X.Y[.Z]`,本机读数可能是两段。
fn parse_version(raw: &str) -> Option<(u64, u64, u64)> {
    let s = raw.trim();
    let s = s
        .strip_prefix("Python ")
        .or_else(|| s.strip_prefix("Python\t"))
        .unwrap_or(s);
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

/// `finalPattern`(compare.go:12):`Python X.Y.Z` 三段整串,一段不多一段不少。
fn parse_final_name(raw: &str) -> Option<(u64, u64, u64)> {
    let s = raw.trim();
    let rest = s.strip_prefix("Python ")?;
    let mut it = rest.split('.');
    let major = util::uint(it.next()?)?;
    let minor = util::uint(it.next()?)?;
    let patch = util::uint(it.next()?)?;
    if it.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

/// 发布 API 响应体 → 目录里的正式版(口径①-⑥)。
pub fn releases(body: &str) -> Result<Vec<Row>, String> {
    let root: Value =
        serde_json::from_str(body).map_err(|e| format!("解析 Python 官方发布失败: {e}"))?;
    let items = root
        .as_array()
        .ok_or_else(|| "解析 Python 官方发布失败: 响应不是数组".to_string())?;
    let mut seen: Vec<String> = Vec::new();
    let mut rows: Vec<((u64, u64, u64), Row)> = Vec::new();
    for item in items {
        if !item
            .get("is_published")
            .and_then(Value::as_bool)
            .unwrap_or(false)
            || item
                .get("pre_release")
                .and_then(Value::as_bool)
                .unwrap_or(false)
        {
            continue;
        }
        let name = item.get("name").and_then(Value::as_str).unwrap_or_default();
        let Some(parsed) = parse_final_name(name) else {
            continue;
        };
        if parsed.0 != 3 {
            continue;
        }
        let date = item
            .get("release_date")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let Some(published) = util::rfc3339_utc_date(date) else {
            continue;
        };
        let version = format!("{}.{}.{}", parsed.0, parsed.1, parsed.2);
        if seen.contains(&version) {
            continue;
        }
        seen.push(version.clone());
        rows.push((parsed, Row { version, published }));
    }
    rows.sort_by(|a, b| {
        b.0 .0
            .cmp(&a.0 .0)
            .then(b.0 .1.cmp(&a.0 .1))
            .then(b.0 .2.cmp(&a.0 .2))
    });
    if rows.is_empty() {
        return Err("Python 官方响应中未找到正式版本".to_string());
    }
    Ok(rows.into_iter().map(|(_, row)| row).collect())
}

/// 生命周期页 → minor 分支表(口径⑦-⑪;结构漂移一律 Err,不猜)。
pub fn lifecycles(html: &str) -> Result<Vec<Lifecycle>, String> {
    let section = find_section(html, "supported-versions")
        .ok_or_else(|| "缺少 supported-versions 区块".to_string())?;
    let tbody =
        between(&section, "<tbody", "</tbody>").ok_or_else(|| "缺少受支持版本表格".to_string())?;
    let mut out: Vec<Lifecycle> = Vec::new();
    for row in all_between(&tbody, "<tr", "</tr>") {
        let cells = all_between(&row, "<td", "</td>");
        if cells.len() != 6 {
            return Err(format!("受支持版本表格列数变化: {}", cells.len()));
        }
        let minor = plain_text(&cells[0]);
        let (major, minor_no) = match parse_minor(&minor) {
            Some(v) => v,
            None => continue,
        };
        if major != 3 {
            continue; // main 等未来开发分支不属于正式 minor 通道
        }
        let status = plain_text(&cells[2]);
        if status != "bugfix" && status != "security" {
            continue; // prerelease/feature 不得进入正式版本通道
        }
        let eol = plain_text(&cells[4]);
        if !util::is_lifecycle_date(&eol) {
            return Err(format!(
                "版本 {major}.{minor_no} 的生命周期日期无效: {eol:?}"
            ));
        }
        let minor = format!("{major}.{minor_no}");
        if out.iter().any(|l| l.minor == minor) {
            return Err(format!("版本 {minor} 生命周期重复"));
        }
        out.push(Lifecycle {
            minor,
            status,
            end_of_life: eol,
        });
    }
    if out.is_empty() {
        return Err("受支持版本表格中没有正式版本通道".to_string());
    }
    out.sort_by(|a, b| {
        let (am, amin) = parse_minor(&a.minor).unwrap_or((0, 0));
        let (bm, bmin) = parse_minor(&b.minor).unwrap_or((0, 0));
        bm.cmp(&am).then(bmin.cmp(&amin))
    });
    Ok(out)
}

/// 发布目录 + 生命周期 + 本机版本 → 通道(口径⑫-⑭)。
pub fn channels(local: &str, catalog: &Catalog) -> Vec<Channel> {
    let mut channels: Vec<Channel> = Vec::new();
    if let Some(row) = catalog.releases.first() {
        channels.push(Channel {
            key: "stable".to_string(),
            label: "Latest stable".to_string(),
            detail: "Python.org 最新正式 CPython".to_string(),
            releases: vec![row.clone()],
        });
    }
    for channel in minor_channels(local, catalog) {
        let same = match (channels.first(), channel.releases.first()) {
            (Some(first), Some(row)) => first
                .releases
                .first()
                .map(|r| r.version == row.version)
                .unwrap_or(false),
            _ => false,
        };
        if same {
            continue;
        }
        channels.push(channel);
    }
    channels
}

/// `BuildMinorChannels`(remote.go:216-243):本机 minor 仍受支持且该线有正式发布才给通道。
fn minor_channels(local: &str, catalog: &Catalog) -> Vec<Channel> {
    let Some(parsed) = parse_version(local) else {
        return Vec::new();
    };
    if parsed.0 != 3 {
        return Vec::new();
    }
    let minor = format!("{}.{}", parsed.0, parsed.1);
    let Some(life) = catalog.lifecycles.iter().find(|l| l.minor == minor) else {
        return Vec::new();
    };
    if life.status != "bugfix" && life.status != "security" {
        return Vec::new();
    }
    for row in &catalog.releases {
        let Some(candidate) = parse_version(&row.version) else {
            continue;
        };
        if candidate.0 != parsed.0 || candidate.1 != parsed.1 {
            continue;
        }
        let detail = if life.status == "security" {
            format!("Security fixes · EOL {}", life.end_of_life)
        } else {
            format!("Bugfix · EOL {}", life.end_of_life)
        };
        return vec![Channel {
            key: format!("python-{minor}"),
            label: format!("Python {minor}"),
            detail,
            releases: vec![row.clone()],
        }];
    }
    Vec::new()
}

fn parse_minor(raw: &str) -> Option<(u64, u64)> {
    let mut it = raw.trim().split('.');
    let major = util::uint(it.next()?)?;
    let minor = util::uint(it.next()?)?;
    if it.next().is_some() {
        return None;
    }
    Some((major, minor))
}

// ── 页面扫描件(手写,替代旧仓的六条 regexp;逐字对 `remote.go:24-31`)──────────────

/// ASCII 大小写不敏感查找(`(?i)` 的等价物;不动多字节边界,返回**原文**下标)。
fn find_ci(hay: &str, needle: &str, from: usize) -> Option<usize> {
    let h = hay.as_bytes();
    let n = needle.as_bytes();
    if n.is_empty() || from > h.len() {
        return None;
    }
    let lower = |c: u8| c.to_ascii_lowercase();
    (from..=h.len().saturating_sub(n.len())).find(|&i| {
        h[i..i + n.len()]
            .iter()
            .zip(n.iter())
            .all(|(a, b)| lower(*a) == lower(*b))
    })
}

fn find(hay: &str, needle: &str, from: usize) -> Option<usize> {
    hay[from..].find(needle).map(|i| from + i)
}

/// `<section id="supported-versions" ...>`(双/单引号、属性顺序、大小写都按旧仓 `(?is)` 放宽)
/// 到**最近的** `</section>`(非贪婪,对 `.*?` 同义)。
fn find_section(html: &str, id: &str) -> Option<String> {
    let mut at = 0usize;
    loop {
        let at_new = find_ci(html, "<section ", at).or_else(|| find_ci(html, "<section\t", at))?;
        let gt = find(html, ">", at_new)?;
        let attrs = html[at_new + "<section ".len()..gt].trim_start();
        if attrs_have_id(attrs, id) {
            let close = find_ci(html, "</section>", gt + 1)?;
            return Some(html[gt + 1..close].to_string());
        }
        at = gt + 1;
    }
}

/// 逐字 `remote.go:25` 的 `(?is)<section\s+id=["']supported-versions["'][^>]*>`:
/// `id` 必须是紧跟 `<section` 空白后的**第一个属性**,引号双单皆可,取值大小写不敏感。
fn attrs_have_id(attrs: &str, id: &str) -> bool {
    let after = attrs.trim_start();
    let Some(after) = after.strip_prefix("id") else {
        return false;
    };
    if after
        .chars()
        .next()
        .map(|c| c.is_ascii_alphanumeric())
        .unwrap_or(false)
    {
        return false; // `<section idx="...">` 之类不算
    }
    let after = after.trim_start();
    let Some(after) = after.strip_prefix('=') else {
        return false;
    };
    let after = after.trim_start();
    let quote = match after.as_bytes().first() {
        Some(b'"') => '"',
        Some(b'\'') => '\'',
        _ => return false,
    };
    let value = &after[1..];
    match value.find(quote) {
        Some(end) => value[..end].eq_ignore_ascii_case(id),
        None => false,
    }
}

/// 第一个 `<tag ...>` 到对应 `</tag>` 之间的内容(非贪婪)。
fn between(hay: &str, open: &str, close: &str) -> Option<String> {
    let at = find_ci(hay, open, 0)?;
    let gt = find(hay, ">", at)?;
    let body = gt + 1;
    let end = find_ci(hay, close, body)?;
    Some(hay[body..end].to_string())
}

/// 所有 `<tag ...>` … `</tag>` 片段(非贪婪,按序)。
fn all_between(hay: &str, open: &str, close: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut at = 0usize;
    while let Some(tag_at) = find_ci(hay, open, at) {
        let Some(gt) = find(hay, ">", tag_at) else {
            break;
        };
        let body = gt + 1;
        let Some(end) = find_ci(hay, close, body) else {
            break;
        };
        out.push(hay[body..end].to_string());
        at = end + close.len();
    }
    out
}

/// `plainText`(remote.go:205-209):标签换成空格 → 反转义 → 折叠连续空白 → 去两端空白。
fn plain_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut in_tag = false;
    for ch in raw.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    let unescaped = unescape(&out);
    unescaped
        .split_ascii_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// 够用档的 HTML 实体反转义(旧仓走 `html.UnescapeString` 全表;
/// 生命周期页里出现的只有这几个,多余实体保留原文 —— 记入汇报的偏差)。
fn unescape(s: &str) -> String {
    let mut out = s.to_string();
    for (from, to) in [
        ("&amp;", "&"),
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&quot;", "\""),
        ("&#39;", "'"),
        ("&apos;", "'"),
        ("&nbsp;", " "),
    ] {
        out = out.replace(from, to);
    }
    out
}

// ── 端点头、合成目录与严格比较 ────────────────────────────────────────────────

pub const RELEASES_HEADERS: &[(&str, &str)] = &[("Accept", "application/json")];
pub const LIFECYCLE_HEADERS: &[(&str, &str)] = &[("Accept", "text/html")];

/// 两个响应合成一份目录(旧仓 `source.fetch` `remote.go:99-125`:发布为空或生命周期报错都是失败)。
pub fn catalog(releases_body: &str, lifecycle_body: &str) -> Result<Catalog, String> {
    let releases = releases(releases_body)?;
    let lifecycles = lifecycles(lifecycle_body)?;
    Ok(Catalog {
        releases,
        lifecycles,
    })
}

/// `pythonversion.VersionLine`(compare.go:78-84):`X.Y`,解不出给空串。
pub fn version_line(raw: &str) -> String {
    match parse_version(raw) {
        Some((major, minor, _)) => format!("{major}.{minor}"),
        None => String::new(),
    }
}

/// `pythonversion.Compare`(compare.go:87-104):两段形态按 `X.Y.0` 参与比较;
/// alpha/beta/rc/dev/vendor 后缀一律解不出(`versionPattern` 只吃纯三段/两段)。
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
