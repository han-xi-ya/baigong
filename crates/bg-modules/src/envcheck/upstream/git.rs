//! Git for Windows:官网版本面走的是 **GitHub Releases API**,下载页只是跳转。
//!
//! 出处逐字对照(hanxi 源仓 `internal/modules/envcheck/gitversion/`):
//! · 端点 `remote.go:16` `https://api.github.com/repos/git-for-windows/git/releases?per_page=10`;
//!  下载页 `remote.go:17` `https://git-scm.com/download/win` 只供"去下载"按钮,不参与取数
//!  (⇒ §7.3 里"git 走 git-scm.com 页面"的说法要更正:那一行是下载页常量,取数行是 `:16`);
//! · 请求头 `remote.go:45-48`:`Accept: application/vnd.github+json` +
//!   `X-GitHub-Api-Version: 2022-11-28`;正文上限 `remote.go:18` `4 << 20`;
//! · 读取的字段 `remote.go:25-30`:数组元素的 `tag_name` / `draft` / `prerelease` / `published_at`;
//! · **正式版口径** `remote.go:99-120`:
//!  ① `draft` 或 `prerelease` 为真 → 出局(`:99-101`);
//!  ② tag 去空白、去前导 `v` 后必须匹配 `(?i)^v?(\d+)\.(\d+)\.(\d+)(?:\.windows\.(\d+))?$`
//!  (`compare.go:8`),不匹配 → 出局(`remote.go:103-105`);
//!  ③ **修订号必须非零**且去前缀后的串小写里必须含 `.windows.`(`remote.go:104`)
//!  —— 上游 git/git 的裸 `v2.52.0` 与 `v2.52.0-rc1` 都在这条出局;
//!  ④ 归一成 `%d.%d.%d.windows.%d`(`remote.go:107`),同值去重(`:109-112`);
//!  ⑤ 按 major.minor.patch.revision 数值序降序,截到 `maxReleaseCount = 5`(`:19,115-120`);
//!  ⑥ `published_at` 走 `formatPublished`(`:127-133`):RFC3339 → UTC `YYYY-MM-DD`,
//!  解不了给空串(不猜日期)。
//! · 过滤后为空 = 取数失败(`remote.go:56-58` "Git for Windows 官网稳定版本列表为空"),
//!  不是"没有新版" —— 与百工红线③同调。
//!
//! **与托管引擎那一族的差别**:百工已有 `bg_artifact::fetch::releases_blocking(Source::Github)`,
//! 但它给不出②③两条 git 专属闸(它会放进上游裸 tag 与 rc 行),所以本家仍要自己的解析件。

use serde_json::Value;

use super::util;
use super::Row;

/// 端点与请求形状(装配根落适配器时逐字取用,别再抄第三份)。
pub const ENDPOINT: &str = "https://api.github.com/repos/git-for-windows/git/releases?per_page=10";
pub const DOWNLOAD_PAGE: &str = "https://git-scm.com/download/win";
pub const MAX_BYTES: u64 = 4 << 20;
/// 旧仓 `remote.go:45-48` 的两枚固定头。
pub const HEADERS: &[(&str, &str)] = &[
    ("Accept", "application/vnd.github+json"),
    ("X-GitHub-Api-Version", "2022-11-28"),
];

/// 逐字 `gitVersionPattern`(compare.go:8):`v?X.Y.Z.windows.N`(windows 段大小写不敏感,
/// 且 `.windows.N` 整段可选 —— 缺段即 revision 0,随后被③号闸拒掉)。
fn parse_version(raw: &str) -> Option<(u64, u64, u64, u64)> {
    let s = raw.trim();
    let s = match s.strip_prefix('v').or_else(|| s.strip_prefix('V')) {
        Some(rest) => rest,
        None => s,
    };
    let mut it = s.split('.');
    let major = util::uint(it.next()?)?;
    let minor = util::uint(it.next()?)?;
    let patch = util::uint(it.next()?)?;
    match it.next() {
        None => Some((major, minor, patch, 0)),
        Some(w) => {
            if !w.eq_ignore_ascii_case("windows") {
                return None;
            }
            let revision = util::uint(it.next()?)?;
            if it.next().is_some() {
                return None;
            }
            Some((major, minor, patch, revision))
        }
    }
}

/// GitHub Releases 响应体 → 近期最多五条 Git for Windows 正式版(口径见文件头注①-⑥)。
pub fn releases(body: &str) -> Result<Vec<Row>, String> {
    let root: Value =
        serde_json::from_str(body).map_err(|e| format!("解析 GitHub Releases 响应失败: {e}"))?;
    let items = root
        .as_array()
        .ok_or_else(|| "解析 GitHub Releases 响应失败: 响应不是数组".to_string())?;
    let mut seen: Vec<String> = Vec::new();
    let mut rows: Vec<((u64, u64, u64, u64), Row)> = Vec::new();
    for item in items {
        // ① draft / prerelease
        if item.get("draft").and_then(Value::as_bool).unwrap_or(false)
            || item
                .get("prerelease")
                .and_then(Value::as_bool)
                .unwrap_or(false)
        {
            continue;
        }
        // ②③ 形状 + 非零修订 + 必含 .windows.(逐字 remote.go:102-105)
        let tag = item
            .get("tag_name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        let version = tag.strip_prefix('v').unwrap_or(tag);
        let Some(parsed) = parse_version(version) else {
            continue;
        };
        if parsed.3 == 0 || !version.to_lowercase().contains(".windows.") {
            continue;
        }
        // ④ 归一 + 去重
        let canonical = format!(
            "{}.{}.{}.windows.{}",
            parsed.0, parsed.1, parsed.2, parsed.3
        );
        if seen.contains(&canonical) {
            continue;
        }
        seen.push(canonical.clone());
        // ⑥ 发布日期:解不了给空串
        let published = item
            .get("published_at")
            .and_then(Value::as_str)
            .and_then(util::rfc3339_utc_date)
            .unwrap_or_default();
        rows.push((
            parsed,
            Row {
                version: canonical,
                published,
            },
        ));
    }
    // ⑤ 降序 + 截 5
    rows.sort_by(|a, b| cmp_tuple(&b.0, &a.0));
    rows.truncate(5);
    if rows.is_empty() {
        return Err("Git for Windows 官网稳定版本列表为空".to_string());
    }
    Ok(rows.into_iter().map(|(_, row)| row).collect())
}

/// `gitversion.Compare` 的四元组序(compare.go:47-58):逐位 major/minor/patch/revision。
fn cmp_tuple(a: &(u64, u64, u64, u64), b: &(u64, u64, u64, u64)) -> std::cmp::Ordering {
    a.0.cmp(&b.0)
        .then(a.1.cmp(&b.1))
        .then(a.2.cmp(&b.2))
        .then(a.3.cmp(&b.3))
}

/// `gitversion.VersionLine` 旧仓没有(git 只有一条通道),这里给 `major.minor.patch` 线。
pub fn version_line(raw: &str) -> String {
    match parse_version(raw) {
        Some((major, minor, patch, _)) => format!("{major}.{minor}.{patch}"),
        None => String::new(),
    }
}

/// `gitversion.Compare`(compare.go:47-58):四元组逐位比。
pub fn compare(a: &str, b: &str) -> Option<std::cmp::Ordering> {
    let left = parse_version(a)?;
    let right = parse_version(b)?;
    Some(cmp_tuple(&left, &right))
}
