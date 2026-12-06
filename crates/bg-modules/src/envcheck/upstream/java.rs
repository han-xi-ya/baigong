//! Java:Eclipse Temurin 的 Adoptium API(**两段取数**:先问通道,再按 feature 线取 GA 资产)。
//!
//! 出处逐字对照(hanxi 源仓 `internal/modules/envcheck/javaversion/`):
//! · 端点 `remote.go:17-22`:`https://api.adoptium.net/v3`(下载页 `remote.go:18`
//!   `https://adoptium.net/temurin/releases/`),正文上限 `2 << 20`,
//!  通道信息上限 `64 << 10`,`pageSize = 20`;
//!  第一段 `remote.go:129` `GET {base}/info/available_releases`(`Accept: application/json`,`:130`);
//!  第二段 `remote.go:162-180` `GET {base}/assets/feature_releases/<feature>/ga`
//!  带 query `architecture=x64&heap_size=normal&image_type=jdk&jvm_impl=hotspot&os=windows`
//!   `&page=0&page_size=20&project=jdk&sort_method=DEFAULT&sort_order=DESC&vendor=eclipse`
//!  (`url.Values.Encode()` 按 key 字典序输出,`feature_endpoint` 逐字复现);
//! · **取哪两条线** `remote.go:71-76`:`features = [most_recent_lts]`,
//!  当 `most_recent_feature_release != most_recent_lts` 时再追加那条;两值任一 ≤0 → 失败
//!  (`remote.go:135-137` "Adoptium 发布通道响应不完整");
//! · **正式版口径** `validRelease`(`remote.go:183-193`):
//!  ① `release_type != "ga"` → 出局(预发布在 `/beta` 那一侧,这里根本不会请求);
//!  ② `vendor != "eclipse"` → 出局(别的发行商不算官网口径);
//!  ③ `version_data.major != feature` → 出局;
//!  ④ `normalizeVersion` 为空 → 出局(`:195-205`:`version_data.openjdk_version` 能按 JEP223
//!  解就用它,否则退到 `release_name` 去掉 `jdk-` 前缀再解,都解不了 = 空);
//!  ⑤ `binaries` 里必须有一条 **同时**满足 `architecture=="x64" && image_type=="jdk"
//!  && jvm_impl=="hotspot" && os=="windows" && project=="jdk"`(`:187-191`)
//!  —— 只有 linux/mac 包的行出局(这条是"Windows 这台真能装"的闸,不是版本口径);
//!  ⑥ 页内取**第一条通过**的行(请求已按 `sort_order=DESC`,所以是最新 GA);
//! · 通道:⑦ `kind = version_data.optional == "LTS" ? "LTS" : "Feature"`(`remote.go:100-102`),
//!  detail 逐字 `<kind> · Temurin JDK HotSpot GA`(`:106`),label `Java <feature>`,
//!   `published` 走 `normalizeDate`(`:209-215`:RFC3339 → UTC 日期,解不了给空串);
//!  ⑧ 按 feature 数值降序(`:117-120`);全空 → 失败
//!  (`:114-116` "Adoptium 响应中未找到 Temurin JDK HotSpot GA 版本")。
//!
//! 版本形态归一(`compare.go:7,26-40`):`^(?:1\.)?(\d+)(?:\.(\d+))?(?:\.(\d+))?
//! (?:[._](\d+))?(?:(?:\+|-b)(\d+))?(?:-LTS)?$`,旧式 `1.8.0_402` 归一成 `8.0.402.x`
//! (按 feature=8 比,不按 1 比)。**版本关系**(是否 Temurin 才比补丁级)是屏上投影的事,
//! 住 `collect.rs`,这里不重做。

use serde_json::Value;

use super::util;
use super::{Channel, Row};

pub const API_BASE: &str = "https://api.adoptium.net/v3";
pub const DOWNLOAD_PAGE: &str = "https://adoptium.net/temurin/releases/";
pub const INFO_MAX_BYTES: u64 = 64 << 10;
pub const PAGE_MAX_BYTES: u64 = 2 << 20;
pub const HEADERS: &[(&str, &str)] = &[("Accept", "application/json")];

/// 第一段:通道信息端点。
pub fn info_endpoint() -> String {
    format!("{API_BASE}/info/available_releases")
}

/// 第二段:某 feature 线的 GA 资产端点(query 顺序 = Go `url.Values.Encode()` 的字典序)。
pub fn feature_endpoint(feature: u64) -> String {
    format!(
        "{API_BASE}/assets/feature_releases/{feature}/ga?architecture=x64&heap_size=normal&image_type=jdk&jvm_impl=hotspot&os=windows&page=0&page_size=20&project=jdk&sort_method=DEFAULT&sort_order=DESC&vendor=eclipse"
    )
}

/// 取走开头连续的十进制数字,返回 (值, 余串);无数字 → None。
fn digits(s: &str) -> Option<(u64, &str)> {
    let n = s.chars().take_while(|c| c.is_ascii_digit()).count();
    if n == 0 {
        return None;
    }
    Some((util::uint(&s[..n])?, &s[n..]))
}

/// JEP223 形态校验与归一(`compare.go:7,19-45`),逐段对
/// `^(?:1\.)?(\d+)(?:\.(\d+))?(?:\.(\d+))?(?:[._](\d+))?(?:(?:\+|-b)(\d+))?(?:-LTS)?$`,
/// 返回 (feature, interim, update, patch, build)。
fn parse_version(raw: &str) -> Option<(u64, u64, u64, u64, u64)> {
    let value = raw.trim();
    let (body, legacy) = match value.strip_prefix("1.") {
        Some(rest) => (rest, true),
        None => (value, false),
    };
    let mut rest = body;
    let mut parts = [0u64; 5];
    // g1:必需的一段
    let (g1, tail) = digits(rest)?;
    parts[0] = g1;
    rest = tail;
    // g2 / g3:`.` 分隔(逐字正则里是两段独立的可选组)
    if let Some(after_dot) = rest.strip_prefix('.') {
        if let Some((value, tail)) = digits(after_dot) {
            parts[1] = value;
            rest = tail;
        }
    }
    if let Some(after_dot) = rest.strip_prefix('.') {
        if let Some((value, tail)) = digits(after_dot) {
            parts[2] = value;
            rest = tail;
        }
    }
    // g4:`.` 或 `_` 分隔
    if rest.starts_with('.') || rest.starts_with('_') {
        if let Some((value, tail)) = digits(&rest[1..]) {
            parts[3] = value;
            rest = tail;
        }
    }
    // g5:`+N` 或 `-bN`
    for prefix in ["+", "-b"] {
        if let Some(after) = rest.strip_prefix(prefix) {
            if let Some((value, tail)) = digits(after) {
                parts[4] = value;
                rest = tail;
            }
        }
    }
    // 可选的 `-LTS` 之后必须到头
    rest = rest.strip_suffix("-LTS").unwrap_or(rest);
    if !rest.is_empty() {
        return None;
    }
    if legacy {
        // `1.8.0_402` → feature 8、interim 0、update 402(compare.go:34-38),不按首段 1 比
        return Some((parts[0], parts[1], parts[3], 0, parts[4]));
    }
    Some((parts[0], parts[1], parts[2], parts[3], parts[4]))
}

/// 归一后的版本号(空串 = 这条行没有可比的正式版本,`normalizeVersion` `remote.go:195-207`)。
fn normalize_version(item: &Value) -> String {
    let openjdk = item
        .get("version_data")
        .and_then(|d| d.get("openjdk_version"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    if parse_version(openjdk).is_some() {
        return openjdk.to_string();
    }
    let mut name = item
        .get("release_name")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    if name.len() > 4 && name.starts_with("jdk-") {
        name = name[4..].to_string();
    }
    if parse_version(&name).is_some() {
        return name;
    }
    String::new()
}

fn normalize_date(raw: &str) -> String {
    util::rfc3339_utc_date(raw).unwrap_or_default()
}

/// 第一段响应 → 要取哪几条 feature 线(`remote.go:71-76,135-137`)。
pub fn features(info_body: &str) -> Result<Vec<u64>, String> {
    let root: Value =
        serde_json::from_str(info_body).map_err(|e| format!("解析 Adoptium 发布通道失败: {e}"))?;
    let feature = root
        .get("most_recent_feature_release")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let lts = root
        .get("most_recent_lts")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    if feature == 0 || lts == 0 {
        return Err("Adoptium 发布通道响应不完整".to_string());
    }
    let mut out = vec![lts];
    if feature != lts {
        out.push(feature);
    }
    Ok(out)
}

/// 一条 feature 线的响应体 → 通道(取不到合格 GA 行时回 `None`,旧仓同调:该线静默缺席,
/// 但**全线皆空**由 `channels` 汇总处报错)。
pub fn channel(feature: u64, page_body: &str) -> Result<Option<Channel>, String> {
    let root: Value = serde_json::from_str(page_body)
        .map_err(|e| format!("解析 Java {feature} Adoptium 版本失败: {e}"))?;
    let items = root
        .as_array()
        .ok_or_else(|| format!("解析 Java {feature} Adoptium 版本失败: 响应不是数组"))?;
    for release in items {
        if !valid_release(release, feature) {
            continue;
        }
        let version = normalize_version(release);
        let optional = release
            .get("version_data")
            .and_then(|d| d.get("optional"))
            .and_then(Value::as_str)
            .unwrap_or_default();
        let kind = if optional == "LTS" { "LTS" } else { "Feature" };
        let published = normalize_date(
            release
                .get("timestamp")
                .and_then(Value::as_str)
                .unwrap_or_default(),
        );
        return Ok(Some(Channel {
            key: feature.to_string(),
            label: format!("Java {feature}"),
            detail: format!("{kind} · Temurin JDK HotSpot GA"),
            releases: vec![Row { version, published }],
        }));
    }
    Ok(None)
}

/// 汇总:把 `features()` 得到的线与各页响应配对(`remote.go:78-121`)。
pub fn channels(pages: &[(u64, &str)]) -> Result<Vec<Channel>, String> {
    let mut out: Vec<Channel> = Vec::new();
    for (feature, body) in pages {
        if let Some(channel) = channel(*feature, body)? {
            out.push(channel);
        }
    }
    if out.is_empty() {
        return Err("Adoptium 响应中未找到 Temurin JDK HotSpot GA 版本".to_string());
    }
    out.sort_by(|a, b| {
        let left = a.key.parse::<u64>().unwrap_or(0);
        let right = b.key.parse::<u64>().unwrap_or(0);
        right.cmp(&left)
    });
    Ok(out)
}

/// `validRelease`(remote.go:183-193)①-⑤。
fn valid_release(release: &Value, feature: u64) -> bool {
    let release_type = release
        .get("release_type")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let vendor = release
        .get("vendor")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let major = release
        .get("version_data")
        .and_then(|d| d.get("major"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    if release_type != "ga"
        || vendor != "eclipse"
        || major != feature
        || normalize_version(release).is_empty()
    {
        return false;
    }
    release
        .get("binaries")
        .and_then(Value::as_array)
        .map(|bins| {
            bins.iter().any(|b| {
                let field = |key: &str| b.get(key).and_then(Value::as_str).unwrap_or_default();
                field("architecture") == "x64"
                    && field("image_type") == "jdk"
                    && field("jvm_impl") == "hotspot"
                    && field("os") == "windows"
                    && field("project") == "jdk"
            })
        })
        .unwrap_or(false)
}

/// `javaversion.VersionLine`(compare.go:49-54):**feature 号即线**(`1.8.0_402` → `8`)。
pub fn version_line(raw: &str) -> String {
    match parse_version(raw) {
        Some((feature, ..)) => feature.to_string(),
        None => String::new(),
    }
}

/// `javaversion.Compare`(compare.go:57-73):feature/interim/update/patch/build 逐位数值序。
pub fn compare(a: &str, b: &str) -> Option<std::cmp::Ordering> {
    let left = parse_version(a)?;
    let right = parse_version(b)?;
    Some(
        left.0
            .cmp(&right.0)
            .then(left.1.cmp(&right.1))
            .then(left.2.cmp(&right.2))
            .then(left.3.cmp(&right.3))
            .then(left.4.cmp(&right.4)),
    )
}
