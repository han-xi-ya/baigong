//! msixbundle 离线核验层:纯本地文件校验(NanaZip 式 `.msixbundle`)。
//! 不解包落位、不碰系统、不调任何安装 API——缓存整体保留、核验代替布局锚点
//! (对照 hanxi `nanazip/version/manager.go:21-23`:msixbundle 缓存于
//! `versions/nanazip/packages/<ver>/`,核验模式串 manager.go:19
//! `github-sha256+size+zip-crc+bundle-identity+app-manifest+architecture` 中的
//! zip-crc + bundle-identity + app-manifest 三段由本模块承担;
//! github-sha256/size 两段属下载层职责,不在本模块)。
//!
//! 闸门顺序与上限数值照搬 hanxi `nanazip/version/bundle.go` 的 `inspectBundle`
//! (bundle.go:50-133),逐闸门出处见 [`inspect_bundle`] 文档。
//!
//! 与 hanxi 的差异(均为有意收紧或补洞,行号即理由):
//! - 条目数上限:bundle.go 没有此闸;本仓 unpack.rs:11 同类归档约定 20_000,沿用。
//! - manifest 条目名:hanxi 只认 `AppxMetadata/AppxBundleManifest.xml`
//!   (bundle.go:77);本模块按任务口径同时接受根目录 `AppxBundleManifest.xml`。
//! - 总大小累加:Go uint64 溢出会绕回(bundle.go:68),Rust 侧 saturating_add,更严。
//! - Package 属性拼写:hanxi 结构体钉 `Architecture`/`FileName`(bundle.go:35-38),
//!   真实 AppxBundleManifest.xml 多用 `ARCH`/`URI`;本模块两种都接受(见 parse 处注释)。
//! - Identity 的 `ProcessorArchitecture` 会被读出,但**故意不并入 architectures**:
//!   bundle 本体该值恒为 `Neutral`,混入会让 [`matches_local_arch`] 恒真、
//!   架空 arm-only 包的拒用判定(bundle.go:98-124 的架构口径全部来自 Packages)。
//! - 重复 manifest(根 + AppxMetadata 各一份)直接拒;hanxi 静默取最后一个。

use std::collections::HashSet;
use std::io::Read;
use std::path::Path;

use zip::ZipArchive;

use crate::{Error, Result};

/// 单条目 uncompressed 声明上限(hanxi bundle.go:18 `maxBundleEntrySize = 128 << 20`)。
const MAX_ENTRY_SIZE: u64 = 128 << 20;
/// 全包 uncompressed 声明总和上限(hanxi bundle.go:19 `maxBundleTotalSize = 512 << 20`)。
const MAX_TOTAL_SIZE: u64 = 512 << 20;
/// manifest 读取上限(hanxi bundle.go:85 `readZipEntry(manifestFile, 2<<20)`)。
const MAX_MANIFEST_SIZE: u64 = 2 << 20;
/// 条目数上限。hanxi 无此闸;沿用本仓 unpack.rs:11 `MAX_ENTRIES`(NanaZip 真实
/// bundle 条目为数百量级,顶到 2 万即半路炸弹,整包拒)。
const MAX_ENTRIES: usize = 20_000;

/// 本机可跑的架构 token(hanxi bundle.go:192-197 GOARCH=amd64 分支:x64/amd64/neutral;
/// 另按任务口径收 x86_64 别名——hanxi 不认,但它是 x64 的无歧义同义词,无假阳性面)。
const LOCAL_X64_TOKENS: &[&str] = &["x64", "amd64", "x86_64", "neutral"];

/// 文件名里可识别的架构 token(URI 兜底提取用;覆盖 hanxi bundle.go:191-209 认识的全集)。
const KNOWN_ARCH: &[&str] = &[
    "x64", "amd64", "x86_64", "arm64", "aarch64", "arm", "arm32", "x86", "i386", "neutral",
];

/// 从 AppxBundleManifest.xml 解出的包身份(对应 hanxi models.go:5-10 的四元组 +
/// bundle.go:100-110 收集的架构表)。调用方负责与钉死的期望值比对
/// (`40174MouriNaruto.NanaZip` / `CN=E310A153-74A9-4D81-800B-857A8D58408A` /
/// AppID `NanaZip.Modern`,models.go:6-9;hanxi 在 bundle.go:92-95 用常量硬比,
/// 本模块按共享契约只吐事实、由上层钉身份)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BundleIdentity {
    /// Identity@Name(如 `40174MouriNaruto.NanaZip`)。
    pub name: String,
    /// Identity@Publisher(证书指纹,如 `CN=E310A153-...`,models.go:8)。
    pub publisher: String,
    /// Identity@Version,已过四段号形状闸(remote.go:33)。
    pub version: String,
    /// 去重后的架构列表(小写;来自 Packages>Package,来源口径见模块文档)。
    pub architectures: Vec<String>,
    /// Applications>Application 的 Id 列表(去重保序)。
    pub app_ids: Vec<String>,
}

/// Windows 包版本的**固定段数**:`Identity@Version`、AppxBundleManifest 的 `Version`、
/// `Get-AppxPackage` 回查回来的那一列,全都是四段 `a.b.c.d`(hanxi `service.go` InstallMsix
/// 给部署栈传 `version + ".0.0"`、`models.go:33-34` 把包版本归到发布号两段,
/// 两头都是在**这一条形制**上做加减法,不是在换判据)。
pub const PACKAGE_VERSION_SEGMENTS: usize = 4;

/// 版本段形状 `^\d+(\.\d+){segments-1}$`:每段非空且全十进制数字,段数**恰好**等于声明值。
///
/// **单源一份**:第一家(nanazip)的四段白名单 = 本函数取
/// [`PACKAGE_VERSION_SEGMENTS`],第二家(translucenttb)的两段年份号 = 取 spec 声明的
/// `tag_segments`;缓存层的拒语、装配根的删缓存预检、本模块的 `cache_dir_name`
/// 全都调它,不再各留一份同款循环(旧注释说"msix 那份是私有函数所以另抄一遍",
/// 私有位今天公开了,重复就该收掉——档案 #2)。
/// `segments == 0` 一律假:段数不可能是零,填了这个位就是写坏了 spec。
pub fn is_numeric_version_shape(version: &str, segments: usize) -> bool {
    if segments == 0 {
        return false;
    }
    let mut segs = 0usize;
    for seg in version.split('.') {
        if seg.is_empty() || !seg.bytes().all(|b| b.is_ascii_digit()) {
            return false;
        }
        segs += 1;
    }
    segs == segments
}

/// 段数的中文数量词(只给话术用:写死"四段"的拒语落在第二家身上就是说谎)。
/// 1~4 有现成词形;其它值退回顾数字——那不是本仓任何一家的形制,照实说出来即可。
pub fn segments_word(segments: usize) -> String {
    match segments {
        1 => "一段".to_string(),
        2 => "两段".to_string(),
        3 => "三段".to_string(),
        4 => "四段".to_string(),
        n => format!("{n} 段"),
    }
}

/// 版本 tag 形状白名单 `^\d+\.\d+\.\d+\.\d+$`(hanxi remote.go:33 `stableVersionRe`,
/// remote.go:169 用它把 Draft/Prerelease 之外的畸形 tag 挡在列表外)。
fn is_stable_version(v: &str) -> bool {
    is_numeric_version_shape(v, PACKAGE_VERSION_SEGMENTS)
}

/// msixbundle 离线核验。闸门顺序严格照 hanxi bundle.go `inspectBundle`:
///
/// 1. 打开 zip(bundle.go:51-55);
/// 2. 条目数 ≤ 20_000(自定规则,理由见 MAX_ENTRIES 注释);
/// 3. 逐条目 bundle.go:59-78:ZipSlip 路径审(绝对/盘符冒号/`..` 段一律拒,
///    bundle.go:62-63)→ 单条目声明 >128MiB 拒(bundle.go:65-67)→
///    声明总量 >512MiB 拒(bundle.go:68-70)→ 小写路径重复条目拒(bundle.go:73-75)
///    → 顺带定位 manifest 条目(AppxMetadata/ 或根目录,bundle.go:76-78);
/// 4. manifest 缺失拒(bundle.go:80-82);读取按 2MiB 声明+实读双限(bundle.go:85);
/// 5. 手写 XML 属性解析(策略与拒绝面见 tokenize)+ Identity 完备性 +
///    Version 四段号(形状闸 hanxi remote.go:33;hanxi 此处比期望值,bundle.go:92-95)
///    + Packages/Package 架构收集(bundle.go:98-110 口径)+ Applications Id 收集;
/// 6. 全量流式读一遍每个条目让 zip crate 逐条验 CRC32(bundle.go:127-131,
///    verificationMode 的 zip-crc 段,manager.go:19),放在最后、与 hanxi 同位。
///
/// 不做的(hanxi 有、本任务未覆盖,上层接线时需补):内层 msix 嵌套核验
/// `inspectInnerPackage`(bundle.go:136-177:内部 AppxManifest.xml 身份/架构/AppID 钉死)
/// 与 Package@FileName 条目存在性检查(bundle.go:111-115)。
/// 任何失败路径都是带原因的 `Error::Tx`;绝不返回半截身份。
pub fn inspect_bundle(path: &Path) -> Result<BundleIdentity> {
    let file = std::fs::File::open(path).map_err(|e| Error::Io {
        path: path.to_path_buf(),
        source: e,
    })?;
    let mut archive: ZipArchive<std::fs::File> =
        ZipArchive::new(file).map_err(|e| Error::Tx(format!("打开 MSIXBundle 失败: {e}")))?;

    if archive.len() > MAX_ENTRIES {
        return Err(Error::Tx(format!(
            "Bundle 条目异常多: {}(上限 {MAX_ENTRIES})",
            archive.len()
        )));
    }

    let mut seen: HashSet<String> = HashSet::new();
    let mut total: u64 = 0;
    let mut manifest_idx: Option<usize> = None;
    for i in 0..archive.len() {
        let entry = archive
            .by_index(i)
            .map_err(|e| Error::Tx(format!("Bundle 条目 {i} 损坏: {e}")))?;
        let raw = entry.name().to_string();
        // 闸 3a:ZipSlip(bundle.go:62-63 语义;比 Go 更严——任何盘符冒号、任意位置 `..` 段)
        audit_entry_path(&raw)?;
        // 闸 3b:单条目声明上限(bundle.go:65-67)
        let declared = entry.size(); // zip 2.6 read.rs:1713 size() 即 uncompressed_size
        if declared > MAX_ENTRY_SIZE {
            return Err(Error::Tx(format!(
                "Bundle 条目过大: {raw}(声明 {declared} > 上限 {})",
                MAX_ENTRY_SIZE
            )));
        }
        // 闸 3c:总声明量上限(bundle.go:68-70;saturating 防 hanxi 没有的绕回)
        total = total.saturating_add(declared);
        if total > MAX_TOTAL_SIZE {
            return Err(Error::Tx(format!(
                "Bundle 解压尺寸超过限制(累计声明 {total} > 上限 {MAX_TOTAL_SIZE})"
            )));
        }
        // 闸 3d:大小写归一重复条目(bundle.go:71-75)
        let key = raw.replace('\\', "/").to_lowercase();
        if !seen.insert(key.clone()) {
            return Err(Error::Tx(format!("Bundle 包含重复条目 {key}")));
        }
        // 闸 3e:manifest 定位(bundle.go:76-78;根目录变体是任务要求的放宽)
        if key == "appxmetadata/appxbundlemanifest.xml" || key == "appxbundlemanifest.xml" {
            if manifest_idx.is_some() {
                return Err(Error::Tx("Bundle 存在多份 AppxBundleManifest.xml".into()));
            }
            manifest_idx = Some(i);
        }
    }

    // 闸 4:manifest 必须存在(bundle.go:80-82)
    let mi = manifest_idx.ok_or_else(|| Error::Tx("Bundle 缺少 AppxBundleManifest.xml".into()))?;
    let manifest = read_capped(&mut archive, mi, MAX_MANIFEST_SIZE, "Bundle manifest")?;

    // 闸 5:解析 + 完备性(身份比对留给调用方,见 BundleIdentity 文档)
    let identity = parse_bundle_manifest(&manifest)?;

    // 闸 6:CRC 全量过一遍(bundle.go:127-131)
    let n = archive.len();
    for i in 0..n {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| Error::Tx(format!("Bundle 条目 {i} 损坏: {e}")))?;
        let name = entry.name().to_string();
        let mut buf = [0u8; 64 * 1024];
        loop {
            match entry.read(&mut buf) {
                Ok(0) => break,
                Ok(_) => {}
                Err(e) => {
                    return Err(Error::Tx(format!("Bundle CRC 校验失败 {name}: {e}")));
                }
            }
        }
    }
    Ok(identity)
}

/// ZipSlip 审:先反斜杠归一,再拒 绝对路径(前导 `/`、UNC)、任何 `:`(盘符,
/// 顺带封 NTFS 数据流)、任何 `..` 段、空名。hanxi bundle.go:62-63 用
/// filepath.IsAbs + Clean 前缀判定;这里逐段判定,口径只严不松。
fn audit_entry_path(raw: &str) -> Result<()> {
    let reject = || Error::Tx(format!("Bundle 包含非法路径 {raw:?}"));
    if raw.is_empty() {
        return Err(reject());
    }
    if raw.contains(':') {
        return Err(reject());
    }
    let norm = raw.replace('\\', "/");
    if norm.starts_with('/') {
        return Err(reject());
    }
    if norm.split('/').any(|seg| seg == "..") {
        return Err(reject());
    }
    Ok(())
}

/// 读单条目,声明值与实读字节数双双封顶(hanxi bundle.go:179-187 `readZipEntry`:
/// 先查 UncompressedSize64 > limit,再 LimitReader(limit+1);此处同构,
/// 读不满/超额都是 Err)。zip crate 在 read 收尾处校验 CRC32。
fn read_capped(
    archive: &mut ZipArchive<std::fs::File>,
    idx: usize,
    limit: u64,
    what: &str,
) -> Result<Vec<u8>> {
    let mut entry = archive
        .by_index(idx)
        .map_err(|e| Error::Tx(format!("{what} 条目损坏: {e}")))?;
    if entry.size() > limit {
        return Err(Error::Tx(format!(
            "{what} 声明尺寸超限: {} > {limit}",
            entry.size()
        )));
    }
    let mut buf = Vec::new();
    entry
        .by_ref()
        .take(limit + 1)
        .read_to_end(&mut buf)
        .map_err(|e| Error::Tx(format!("读取 {what} 失败: {e}")))?;
    if buf.len() as u64 > limit {
        return Err(Error::Tx(format!("{what} 实际读取超过上限 {limit}")));
    }
    Ok(buf)
}

// ── 手写极简 XML 属性提取 ─────────────────────────────────────────────
//
// 策略(自定规则,理由如下):本仓无 XML crate、不许加依赖,而 Appx 清单
// 的全部关键信息都在**属性**里,故只做一个"标签流扫描器":按 `<tag attr="v" ...>`
// 抽 标签名+属性表,维护元素栈以判定父链(Identity/Packages>Package/Applications>Application
// 都要求直接子级,防任意位置伪造标签)。
//
// 明确的拒绝面(遇到即 Err,绝不猜):
// - 属性值必须是**双引号** `attr="value"`;单引号值、裸值、缺 `=` 一律 Err。
// - 属性值含 `&`(实体引用)→ Err:不解码实体就没有"值"的确定语义(hanxi 用
//   encoding/xml 全量解码,bundle.go:86-88;手写解码器做实体还原才是事故源)。
// - 元素名/非 xmlns 属性名含 `:`(命名空间前缀)→ Err:真实 Appx 清单全用
//   默认命名空间,出现前缀即非预期形态。`xmlns="..."`/`xmlns:*="..."` 声明本身
//   只当普通属性跳过(不解 URI、不做前缀解析)。
// - DOCTYPE / CDATA / 非 xml 声明的 PI / 注释未闭合 / 标签失配 / 截断 → Err
//   (DOCTYPE 同时封掉实体注入/XXE 面)。

type Attrs<'a> = Vec<(&'a str, &'a str)>;

enum Event<'a> {
    Open {
        name: &'a str,
        attrs: Attrs<'a>,
        empty: bool,
    },
    /// 闭合事件只用于深度恢复;配对校验已在 tokenize 内完成,名字不再携带。
    Close,
}

const fn is_ws(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r')
}

fn tx(msg: impl Into<String>) -> Error {
    Error::Tx(msg.into())
}

fn utf<'a>(r: &'a [u8], ctx: &str) -> Result<&'a str> {
    std::str::from_utf8(r).map_err(|_| tx(format!("XML {ctx} 不是合法 UTF-8")))
}

/// 把清单文本切成标签事件流(边界见上)。只扫字节到 `<`/`>` 结构,字符数据
/// 一律跳过(清单里文本节点无信息量,实体在文本中同样不解读)。
fn tokenize(src: &str) -> Result<Vec<Event<'_>>> {
    let b = src.as_bytes();
    let mut i = 0usize;
    let mut out: Vec<Event<'_>> = Vec::new();
    let mut stack: Vec<&str> = Vec::new();
    while i < b.len() {
        while i < b.len() && b[i] != b'<' {
            i += 1;
        }
        if i >= b.len() {
            break;
        }
        let rest = &b[i..];
        if rest.starts_with(b"<!--") {
            let end = (i + 4..b.len() - 2)
                .find(|&j| b[j..].starts_with(b"-->"))
                .ok_or_else(|| tx("XML 注释未闭合"))?;
            i = end + 3;
            continue;
        }
        if rest.starts_with(b"<!") {
            return Err(tx("不支持的 XML 构造(DOCTYPE/CDATA/内部实体声明)"));
        }
        if rest.starts_with(b"<?") {
            if !rest.starts_with(b"<?xml") && !rest.starts_with(b"<?XML") {
                return Err(tx("不支持 xml 声明之外的处理指令"));
            }
            let end = (i + 2..b.len() - 1)
                .find(|&j| b[j..].starts_with(b"?>"))
                .ok_or_else(|| tx("XML 处理指令未闭合"))?;
            i = end + 2;
            continue;
        }
        if rest.starts_with(b"</") {
            let mut j = i + 2;
            let ns = j;
            while j < b.len() && !is_ws(b[j]) && b[j] != b'>' {
                j += 1;
            }
            if j >= b.len() {
                return Err(tx("截断的闭合标签"));
            }
            let name = utf(&b[ns..j], "闭合标签名")?;
            while j < b.len() && is_ws(b[j]) {
                j += 1;
            }
            if j >= b.len() || b[j] != b'>' {
                return Err(tx(format!("畸形闭合标签 {name:?}")));
            }
            match stack.pop() {
                Some(top) if top == name => {}
                other => {
                    return Err(tx(format!(
                        "XML 标签失配: 闭合 {name:?} 但栈顶是 {other:?}"
                    )));
                }
            }
            out.push(Event::Close);
            i = j + 1;
            continue;
        }
        // 开标签
        let mut j = i + 1;
        let ns = j;
        while j < b.len() && !is_ws(b[j]) && b[j] != b'>' && b[j] != b'/' {
            j += 1;
        }
        if j == ns {
            return Err(tx("空标签名"));
        }
        if b[ns..j].contains(&b':') {
            return Err(tx("不支持带命名空间前缀的元素"));
        }
        let name = utf(&b[ns..j], "标签名")?;
        let mut attrs: Attrs = Vec::new();
        let mut empty = false;
        loop {
            while j < b.len() && is_ws(b[j]) {
                j += 1;
            }
            if j >= b.len() {
                return Err(tx(format!("标签 {name:?} 未闭合(截断)")));
            }
            if b[j] == b'>' {
                j += 1;
                break;
            }
            if b[j] == b'/' {
                j += 1;
                while j < b.len() && is_ws(b[j]) {
                    j += 1;
                }
                if j >= b.len() || b[j] != b'>' {
                    return Err(tx(format!("标签 {name:?} 自闭合形式畸形")));
                }
                empty = true;
                j += 1;
                break;
            }
            let ans = j;
            while j < b.len() && !is_ws(b[j]) && b[j] != b'=' && b[j] != b'>' && b[j] != b'/' {
                j += 1;
            }
            if j == ans || j >= b.len() || b[j] != b'=' {
                return Err(tx(format!("标签 {name:?} 属性形非 attr=\"value\"")));
            }
            let aname = utf(&b[ans..j], "属性名")?;
            if aname.contains(':') && !aname.starts_with("xmlns:") {
                return Err(tx(format!("不支持带命名空间前缀的属性 {aname}")));
            }
            j += 1;
            while j < b.len() && is_ws(b[j]) {
                j += 1;
            }
            if j >= b.len() {
                return Err(tx(format!("属性 {aname} 值缺失")));
            }
            if b[j] == b'\'' {
                return Err(tx(format!(
                    "属性 {aname} 用单引号,只支持双引号 attr=\"value\" 形,不猜"
                )));
            }
            if b[j] != b'"' {
                return Err(tx(format!(
                    "属性 {aname} 值未以双引号开始,只支持 attr=\"value\" 形"
                )));
            }
            j += 1;
            let vs = j;
            while j < b.len() && b[j] != b'"' {
                j += 1;
            }
            if j >= b.len() {
                return Err(tx(format!("属性 {aname} 值引号未闭合")));
            }
            let vraw = &b[vs..j];
            if vraw.contains(&b'&') {
                return Err(tx(format!("属性 {aname} 值含 XML 实体,无法安全解析")));
            }
            if vraw.contains(&b'<') {
                return Err(tx(format!("属性 {aname} 值含 '<',XML 畸形")));
            }
            let val = utf(vraw, "属性值")?;
            if attrs.iter().any(|(k, _)| *k == aname) {
                return Err(tx(format!("标签 {name:?} 重复属性 {aname}")));
            }
            attrs.push((aname, val));
            j += 1;
        }
        out.push(Event::Open { name, attrs, empty });
        if !empty {
            stack.push(name);
        }
        i = j;
    }
    if !stack.is_empty() {
        return Err(tx(format!("XML 未闭合,栈残留 {:?}", stack)));
    }
    Ok(out)
}

fn attr<'a>(attrs: &'a [(&'a str, &'a str)], key: &str) -> Option<&'a str> {
    attrs
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, v)| *v)
        .map(str::trim)
        .filter(|v| !v.is_empty())
}

/// Identity 必备属性:缺失/空值都是带原因的 Err(hanxi bundle.go:92-95 硬比
/// 三属性,这里只保证属性在场且非空,值比对归上层)。
fn need_attr<'a>(id: &'a [(&'a str, &'a str)], key: &str) -> Result<&'a str> {
    attr(id, key).ok_or_else(|| {
        tx(format!(
            "Bundle Identity 缺 {key} 属性(或为空),属性表: {:?}",
            id.iter().map(|(k, _)| *k).collect::<Vec<_>>()
        ))
    })
}

/// 解析 AppxBundleManifest.xml。要求:根 `Package`;`Package>Identity` 恰好一个
/// 且 Name/Publisher/Version 齐备、Version 四段号;`Packages>Package` 至少一个
/// Type=application(hanxi bundle.go:99 过滤 ResourceId≠"" 的资源包);
/// `Applications>Application` 至少一个且都带 Id(核验模式串的 app-manifest 段,
/// manager.go:19——缺应用列表就无从钉 AppID,宁拒毋猜)。
fn parse_bundle_manifest(data: &[u8]) -> Result<BundleIdentity> {
    let text = std::str::from_utf8(data)
        .map_err(|_| Error::Tx("Bundle manifest 不是合法 UTF-8".into()))?;
    let events = tokenize(text)?;

    let mut root: Option<&str> = None;
    let mut stack: Vec<&str> = Vec::new();
    let mut identity: Option<&Attrs> = None;
    let mut pkgs: Vec<&Attrs> = Vec::new();
    let mut apps: Vec<&Attrs> = Vec::new();
    for ev in &events {
        match ev {
            Event::Open { name, attrs, empty } => {
                match stack.len() {
                    0 => {
                        if root.is_some() {
                            return Err(Error::Tx("Bundle manifest 存在多根".into()));
                        }
                        if *name != "Package" {
                            return Err(Error::Tx(format!(
                                "Bundle manifest 根标签非 Package: {name}"
                            )));
                        }
                        root = Some(*name);
                    }
                    1 => {
                        if *name == "Identity" {
                            if identity.is_some() {
                                return Err(Error::Tx(
                                    "Bundle manifest 存在多个 Identity 元素".into(),
                                ));
                            }
                            identity = Some(attrs);
                        }
                    }
                    2 => {
                        if *name == "Package" && stack[1] == "Packages" {
                            pkgs.push(attrs);
                        } else if *name == "Application" && stack[1] == "Applications" {
                            apps.push(attrs);
                        }
                    }
                    _ => {}
                }
                if !*empty {
                    stack.push(*name);
                }
            }
            Event::Close => {
                // tokenize 已强制成对/失配报错,这里只恢复深度
                stack.pop();
            }
        }
    }
    if root.is_none() {
        return Err(Error::Tx("Bundle manifest 没有根元素".into()));
    }
    if !stack.is_empty() {
        return Err(Error::Tx("Bundle manifest 文档截断".into()));
    }

    let id = identity.ok_or_else(|| Error::Tx("Bundle manifest 缺少 Identity 元素".into()))?;
    let name = need_attr(id, "Name")?.to_string();
    let publisher = need_attr(id, "Publisher")?.to_string();
    let version = need_attr(id, "Version")?.to_string();
    // hanxi 在 bundle.go:92-95 拿期望值硬比;本层只做形状闸(remote.go:33 口径),
    // 常量钉死归上层(身份四元组 models.go:5-10)。
    if !is_stable_version(&version) {
        return Err(Error::Tx(format!(
            "Bundle Identity Version {version:?} 不是四段号(形状 ^\\d+\\.\\d+\\.\\d+\\.\\d+$,hanxi remote.go:33)"
        )));
    }
    // 任务要求解析 ProcessorArchitecture;刻意不并入 architectures(模块文档第 5 条)。
    let _meta_arch = attr(id, "ProcessorArchitecture");

    if pkgs.is_empty() {
        return Err(Error::Tx(
            "Bundle manifest 缺少 Packages/Package 条目".to_string(),
        ));
    }
    let mut architectures: Vec<String> = Vec::new();
    let mut saw_application = false;
    for p in &pkgs {
        // hanxi bundle.go:99:只收 Type=application 且 ResourceId 为空的包(资源附属包剔除)
        let typ = attr(p, "Type").unwrap_or("");
        if !typ.eq_ignore_ascii_case("application") {
            continue;
        }
        if attr(p, "ResourceId").is_some() {
            continue;
        }
        saw_application = true;
        // 架构两源都收(任务口径):先读 Architecture(hanxi bundle.go:36)/真实
        // 清单拼写 ARCH 属性;两属性皆无时才退到 FileName(bundle.go:35)/URI 文件名。
        // 属性在场就不再并 URI token:真实 msix 文件名常带 `_neutral` 尾巴
        // (如 ..._arm64_neutral.msix),并入会让 arm-only 包被误判可用——
        // 同模块文档第 5 条 ProcessorArchitecture 不入表的理由。
        let declared = attr(p, "Architecture").or_else(|| attr(p, "ARCH"));
        let toks: Vec<String> = match declared {
            Some(a) => vec![a.to_lowercase()],
            None => {
                let uri = attr(p, "FileName").or_else(|| attr(p, "URI")).unwrap_or("");
                let base = uri.rsplit(['/', '\\']).next().unwrap_or("");
                base.split(['_', '.', '-', ' '])
                    .map(|t| t.to_lowercase())
                    .filter(|t| *t != "neutral" && KNOWN_ARCH.contains(&t.as_str()))
                    .collect()
            }
        };
        // 无属性且文件名无可识别 token → neutral 兜底(hanxi bundle.go:102-105:
        // Architecture 空即 neutral)
        let toks = if toks.is_empty() {
            vec!["neutral".to_string()]
        } else {
            toks
        };
        for t in toks {
            // 去重保序(hanxi bundle.go:106-109 seenArch)
            if !architectures.contains(&t) {
                architectures.push(t);
            }
        }
    }
    if !saw_application {
        return Err(Error::Tx(
            "Bundle manifest 没有 Type=application 的内部包".to_string(),
        ));
    }
    if apps.is_empty() {
        return Err(Error::Tx(
            "Bundle manifest 缺少 Applications/Application(无从钉 AppID)".to_string(),
        ));
    }
    let mut app_ids: Vec<String> = Vec::new();
    for a in &apps {
        let idv = attr(a, "Id")
            .ok_or_else(|| tx("Bundle manifest Application 缺 Id 属性(或为空)".to_string()))?;
        if !app_ids.iter().any(|e| e == idv) {
            app_ids.push(idv.to_string());
        }
    }

    Ok(BundleIdentity {
        name,
        publisher,
        version,
        architectures,
        app_ids,
    })
}

/// 本机(x64)可用性判定。口径对应 hanxi bundle.go:191-209
/// `isCompatibleArchitecture` 的 GOARCH=amd64 分支:x64/amd64(本模块另收别名
/// x86_64)+ neutral 视为可用(bundle.go:192-194 neutral 恒真);只有 arm/arm64
/// 视为不可用;空列表 false。大小写不敏感(上游已小写,这里防御调用方手拼)。
pub fn matches_local_arch(architectures: &[String]) -> bool {
    architectures.iter().any(|a| {
        let a = a.trim().to_lowercase();
        LOCAL_X64_TOKENS.contains(&a.as_str())
    })
}

/// 期望资产名 `NanaZip_<version>.msixbundle`(hanxi remote.go:172
/// `wanted := "NanaZip_" + item.TagName + ".msixbundle"`,精确名匹配,remote.go:174-178)。
/// 版本串应已过 `is_stable_version` 形状闸(hanxi remote.go:169 用它挡
/// Draft/Prerelease 之外的畸形 tag)。
pub fn expected_asset_name(version: &str) -> String {
    format!("NanaZip_{version}.msixbundle")
}

/// **按 spec 声明的资产 pattern 派生精确名**(通用面;第一家那条字面量不再是引擎的写法)。
///
/// 三条取法,全是"派生"而不是"再写一家字面量":
/// - pattern **不含 `*`** = 恒定资产名(translucenttb:`bundle.msixbundle`,hanxi
///   `version/msix.go:36-40` 精确匹配 + `:39-40` 落盘终名不吃上游动态 name)⇒ 原样返回,
///   名字里没有版本位可填;
/// - pattern **恰有一个 `*`** = 星号是版本位(nanazip:`NanaZip_*.msixbundle`)⇒ 把版本号
///   填进去,结果与 [`expected_asset_name`] **逐字相同**(第一家零变化,判据在
///   `bg-app/tests/msix_orchestration.rs::asset_name_follows_each_families_shape`);
/// - **两个以上 `*`** → `None`:派生不出唯一名就叫不准精确名,调用方(缓存提交)当场拒,
///   不许拿猜出来的文件名去过名闸。
pub fn expected_asset_name_from(pattern: &str, version: &str) -> Option<String> {
    match pattern.matches('*').count() {
        0 => Some(pattern.to_string()),
        1 => Some(pattern.replacen('*', version, 1)),
        _ => None,
    }
}

/// 上游 tag → **包注册/清单里的四段版本形制**(`2026.4` → `2026.4.0.0`)。
///
/// 这是"回查全等"那条闸的**取数**问题,不是比较规则问题:`apppackage` 的脚本侧 `-cne`
/// 与 Rust 侧 `!=` 保持区分大小写的严格全等(防线不许松),要改的是喂进去的期望值 ——
/// 归一只在本函数做一次,下游继续全等。
///
/// - `tag_segments >= 4`(第一家:tag 本身就是四段号)⇒ **原样返回**,零变化;
/// - 只有声明了两段/三段年份号的家族才在右侧补 `.0`,且**必须先过自己的形状闸**:
///   不合形的串(空、含字母、含路径分隔)原样交回,由形状闸去拒,这里不洗串;
/// - 段数超过四的串补不了(Windows 侧不存在这种版本),同样原样交回。
///
/// 出处三条互证(2026-12-06 实测,见 `bg-modules/src/translucenttb/facts.rs`
/// `REGISTRY_VERSION_SUFFIX` 注):hanxi `service.go` InstallMsix 传 `version + ".0.0"`;
/// `bundle.msixbundle@2026.4` 中央目录条目名 `AppPackage_2026.4.0.0_x64.msix`;
/// appinstaller `<MainBundle Version="2026.4.0.0">`。
pub fn package_version(version: &str, tag_segments: usize) -> String {
    if tag_segments >= PACKAGE_VERSION_SEGMENTS || !is_numeric_version_shape(version, tag_segments)
    {
        return version.to_string();
    }
    let mut out =
        String::with_capacity(version.len() + 2 * (PACKAGE_VERSION_SEGMENTS - tag_segments));
    out.push_str(version);
    for _ in tag_segments..PACKAGE_VERSION_SEGMENTS {
        out.push_str(".0");
    }
    out
}

/// **形制归一后的版本等价判定**:两段发布号与四段包注册值判等(`2026.4` = `2026.4.0.0`),
/// 但**不是**"看着像就算等"——逐段数值比较 + 右侧补零,`2026.4` 与 `2026.40`、`2026.5`
/// 与 `2026.4.0.0` 一律判不等。
///
/// 用它的地方只有"账上两段 / 系统四段"这两侧的对账(装配根的在册短路、卸前的指名版本、
/// 版本表的已装行),部署回查本身仍是严格全等(期望值已由 [`package_version`] 补齐形制)。
///
/// 规则:①两侧 trim 后全等 → 真;②两侧都是**规范十进制段**(每段非空、全数字、无多余前导零,
/// 1~4 段)→ 各补零到四段逐段比数值;③任一侧不合这套形制 → **假**(不再退化成字典序前缀)。
pub fn same_package_version(a: &str, b: &str) -> bool {
    let (a, b) = (a.trim(), b.trim());
    if a == b {
        return true;
    }
    match (canonical_parts(a), canonical_parts(b)) {
        (Some(x), Some(y)) => {
            // 缺的段按 0 算 = "右侧补零到四段";多出来的段已经在 canonical_parts 里挡掉
            (0..PACKAGE_VERSION_SEGMENTS)
                .all(|i| x.get(i).copied().unwrap_or(0) == y.get(i).copied().unwrap_or(0))
        }
        _ => false,
    }
}

/// 规范十进制段表:1~4 段、每段非空全数字、且没有多余前导零(`0` 本身合法,`04` 不合法)。
/// 前导零这一条不是洁癖:`1.02` 洗成 `2` 就等于允许上游写出一个系统里不存在的版本号。
fn canonical_parts(v: &str) -> Option<Vec<u64>> {
    if v.is_empty() {
        return None;
    }
    let mut out = Vec::with_capacity(PACKAGE_VERSION_SEGMENTS);
    for seg in v.split('.') {
        if seg.is_empty() || !seg.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        if seg.len() > 1 && seg.starts_with('0') {
            return None;
        }
        out.push(seg.parse().ok()?);
        if out.len() > PACKAGE_VERSION_SEGMENTS {
            return None;
        }
    }
    Some(out)
}

/// 缓存目录版本段名:`versions/nanazip/packages/<ver>/` 的 `<ver>` 段
/// (hanxi manager.go:31 cacheRoot = versions/nanazip/packages;
/// manager.go:142,151 目录名即版本原文,meta.json 同目录配对)。
/// 只做命名、零 IO。hanxi 由上游 stableVersionRe 白名单挡路径注入
/// (manager.go:127 附近 EnsureCachedContext 文档);这里做双保险:
/// 形状合规原样返回,否则把非 `[0-9A-Za-z._-]` 字符换成 `_`(绝不产出
/// 含分隔符或整段 `..` 的可注入名)。
pub fn cache_dir_name(version: &str) -> String {
    if is_stable_version(version) {
        return version.to_string();
    }
    let mut out = String::with_capacity(version.len());
    for c in version.chars() {
        if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
            out.push(c);
        } else {
            out.push('_');
        }
    }
    // 单段名安全底线:空、`.`、`..` 都不可作目录名
    if out.is_empty() || out == "." || out == ".." {
        out.clear();
        out.push_str("invalid");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::path::{Path, PathBuf};

    const NAME: &str = "40174MouriNaruto.NanaZip";
    const PUB: &str = "CN=E310A153-74A9-4D81-800B-857A8D58408A";
    const VER: &str = "3.1.1422.0";

    /// 临时目录 guard:Drop 时整目录删除,测试自造自清。
    struct Scratch(PathBuf);
    impl Scratch {
        fn new(tag: &str) -> Self {
            let n = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .subsec_nanos();
            let dir =
                std::env::temp_dir().join(format!("bg_msix_{tag}_{}_{n}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
        fn path(&self) -> &Path {
            &self.0
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// 用 zip 依赖现造真包(声明尺寸诚实,能走完 CRC 闸)。
    fn real_zip(dir: &Path, file: &str, entries: &[(&str, &[u8])]) -> PathBuf {
        let p = dir.join(file);
        let f = std::fs::File::create(&p).unwrap();
        let mut w = zip::ZipWriter::new(f);
        let opts: zip::write::SimpleFileOptions = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for (n, data) in entries {
            w.start_file(*n, opts).unwrap();
            w.write_all(data).unwrap();
        }
        w.finish().unwrap();
        p
    }

    fn crc32(data: &[u8]) -> u32 {
        let mut crc = !0u32;
        for &byte in data {
            crc ^= byte as u32;
            for _ in 0..8 {
                crc = (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
            }
        }
        !crc
    }

    /// 手搓 stored 条目 zip:中央目录 uncompressed 声明可为谎言(>真实数据),
    /// 用于喂超限闸——声明值判定,不需要真写 128MiB。
    /// 注意:中央目录记录必须自洽——nlen 声明了就**必须**在记录尾附上名字字节
    /// (此前漏写,5 条目时记录错位、zip 库连 EOCD 都定位不到;单条目时靠
    /// zip-rs 宽容吞掉脏名侥幸通过,教训记录在此)。
    fn raw_zip(dir: &Path, file: &str, entries: &[(&str, &[u8], u64)]) -> PathBuf {
        fn put_u16(v: &mut Vec<u8>, x: u16) {
            v.extend_from_slice(&x.to_le_bytes());
        }
        fn put_u32(v: &mut Vec<u8>, x: u32) {
            v.extend_from_slice(&x.to_le_bytes());
        }
        let mut out: Vec<u8> = Vec::new();
        let mut central: Vec<u8> = Vec::new();
        let mut off = 0u32;
        for (name, data, declared) in entries {
            let nb = name.as_bytes();
            let crc = crc32(data);
            put_u32(&mut out, 0x0403_4b50);
            put_u16(&mut out, 20);
            put_u16(&mut out, 0);
            put_u16(&mut out, 0); // stored
            put_u16(&mut out, 0); // time
            put_u16(&mut out, 0x21); // date 1980-01-01
            put_u32(&mut out, crc);
            put_u32(&mut out, data.len() as u32);
            put_u32(&mut out, data.len() as u32);
            put_u16(&mut out, nb.len() as u16);
            put_u16(&mut out, 0);
            out.extend_from_slice(nb);
            out.extend_from_slice(data);
            put_u32(&mut central, 0x0201_4b50);
            put_u16(&mut central, 20);
            put_u16(&mut central, 20);
            put_u16(&mut central, 0);
            put_u16(&mut central, 0);
            put_u16(&mut central, 0);
            put_u16(&mut central, 0x21);
            put_u32(&mut central, crc);
            put_u32(&mut central, data.len() as u32);
            put_u32(&mut central, *declared as u32); // 声明谎言位
            put_u16(&mut central, nb.len() as u16);
            put_u16(&mut central, 0);
            put_u16(&mut central, 0);
            put_u16(&mut central, 0);
            put_u16(&mut central, 0);
            put_u32(&mut central, 0);
            put_u32(&mut central, off);
            central.extend_from_slice(nb);
            off += 30 + nb.len() as u32 + data.len() as u32;
        }
        let cd_off = out.len() as u32;
        out.extend_from_slice(&central);
        let cd_len = central.len() as u32;
        put_u32(&mut out, 0x0605_4b50);
        put_u16(&mut out, 0);
        put_u16(&mut out, 0);
        put_u16(&mut out, entries.len() as u16);
        put_u16(&mut out, entries.len() as u16);
        put_u32(&mut out, cd_len);
        put_u32(&mut out, cd_off);
        put_u16(&mut out, 0);
        let p = dir.join(file);
        std::fs::write(&p, out).unwrap();
        p
    }

    fn manifest(identity: &str, packages: &str, apps: &str) -> String {
        format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
             <Package xmlns=\"http://schemas.microsoft.com/appx/appxbundlemanifest/2010\">\n\
             <Identity {identity} ProcessorArchitecture=\"Neutral\"/>\n\
             <Applications>\n{apps}\n</Applications>\n\
             <Packages>\n{packages}\n</Packages>\n\
             </Package>\n"
        )
    }

    const GOOD_IDENTITY: &str =
        "Name=\"40174MouriNaruto.NanaZip\" Publisher=\"CN=E310A153-74A9-4D81-800B-857A8D58408A\" Version=\"3.1.1422.0\"";
    const GOOD_APPS: &str = "\
        <Application Id=\"NanaZip.Modern\" Executable=\"NanaZipX64/NanaZip.Modern.exe\" EntryPoint=\"Windows.FullTrustApplication\"/>\n\
        <Application Id=\"NanaZip\" Executable=\"NanaZipX64/NanaZip.exe\" EntryPoint=\"Windows.FullTrustApplication\"/>";
    const GOOD_PACKAGES: &str = "\
        <Package Architecture=\"x64\" FileName=\"NanaZip_3.1.1422.0_Bundle/x64.msix\" Type=\"application\"/>\n\
        <Package Architecture=\"arm64\" FileName=\"NanaZip_3.1.1422.0_Bundle/arm64.msix\" Type=\"application\"/>\n\
        <Package LANG=\"zh-CN\" FileName=\"NanaZip_3.1.1422.0_Bundle/zh.msix\" Type=\"resource\" ResourceId=\"Chinese\"/>";

    fn good_manifest() -> String {
        manifest(GOOD_IDENTITY, GOOD_PACKAGES, GOOD_APPS)
    }

    #[test]
    fn parses_good_bundle_with_real_identity() {
        let dir = Scratch::new("good");
        let p = real_zip(
            dir.path(),
            "NanaZip_3.1.1422.0.msixbundle",
            &[
                (
                    "AppxMetadata/AppxBundleManifest.xml",
                    good_manifest().as_bytes(),
                ),
                ("Files/NanaZip.exe", b"MZ fake exe".as_slice()),
                ("AppxMetadata/CodeIntegrity.cat", b"cat".as_slice()),
            ],
        );
        let id = inspect_bundle(&p).expect("好包必须过");
        assert_eq!(id.name, NAME);
        assert_eq!(id.publisher, PUB);
        assert_eq!(id.version, VER);
        assert_eq!(
            id.architectures,
            vec!["x64".to_string(), "arm64".to_string()]
        );
        assert!(matches_local_arch(&id.architectures));
        assert_eq!(
            id.app_ids,
            vec!["NanaZip.Modern".to_string(), "NanaZip".to_string()]
        );
    }

    #[test]
    fn accepts_root_level_manifest() {
        let dir = Scratch::new("rootmf");
        let p = real_zip(
            dir.path(),
            "b.msixbundle",
            &[("AppxBundleManifest.xml", good_manifest().as_bytes())],
        );
        let id = inspect_bundle(&p).expect("根目录 manifest 也要接受");
        assert_eq!(id.name, NAME);
    }

    #[test]
    fn collects_arch_from_uri_filename() {
        // 真实清单拼写 ARCH + URI(任务:Uri 文件名与 Architecture 属性两者都要收)
        let dir = Scratch::new("urifile");
        let pkgs = "<Package ARCH=\"x64\" URI=\"NanaZip_Bundle/nanazip_3.1.1422.0_x64_neutral.msix\" Type=\"Application\"/>\n\
                     <Package URI=\"NanaZip_Bundle/nanazip_3.1.1422.0_arm64_neutral.msix\" Type=\"Application\"/>";
        let p = real_zip(
            dir.path(),
            "b.msixbundle",
            &[(
                "AppxMetadata/AppxBundleManifest.xml",
                manifest(GOOD_IDENTITY, pkgs, GOOD_APPS).as_bytes(),
            )],
        );
        let id = inspect_bundle(&p).unwrap();
        // pkg1 走 ARCH 属性,pkg2 属性皆无 → URI 文件名 token;
        // 文件名的 `_neutral` 尾巴刻意不并入(防 arm-only 包被中和成可用)
        assert_eq!(
            id.architectures,
            vec!["x64".to_string(), "arm64".to_string()]
        );
        assert!(matches_local_arch(&id.architectures));
    }

    #[test]
    fn arm_only_bundle_not_compatible() {
        // 只给 arm64 的假想包(文件名还带 neutral 尾巴)必须判不可用
        let dir = Scratch::new("armonly");
        let pkgs = "<Package ARCH=\"arm64\" URI=\"B/nanazip_3.1.1422.0_arm64_neutral.msix\" Type=\"Application\"/>";
        let p = real_zip(
            dir.path(),
            "b.msixbundle",
            &[(
                "AppxBundleManifest.xml",
                manifest(GOOD_IDENTITY, pkgs, GOOD_APPS).as_bytes(),
            )],
        );
        let id = inspect_bundle(&p).unwrap();
        assert_eq!(id.architectures, vec!["arm64".to_string()]);
        assert!(!matches_local_arch(&id.architectures));
    }

    #[test]
    fn rejects_zipslip_names() {
        for bad in [
            "../evil.txt",
            "C:/evil.txt",
            "/etc/evil",
            "..\\evil.txt",
            "\\\\srv\\x",
        ] {
            let dir = Scratch::new("slip");
            let p = real_zip(
                dir.path(),
                "b.msixbundle",
                &[
                    (
                        "AppxMetadata/AppxBundleManifest.xml",
                        good_manifest().as_bytes(),
                    ),
                    (bad, b"x".as_slice()),
                ],
            );
            let e = inspect_bundle(&p).expect_err(&format!("{bad:?} 必须拒"));
            let Error::Tx(msg) = &e else {
                panic!("必须 Tx 带原因, got {e:?}");
            };
            assert!(msg.contains("非法路径"), "{msg}");
        }
    }

    #[test]
    fn rejects_oversize_entry_by_declared() {
        let dir = Scratch::new("big1");
        // 声明 uncompressed = 128MiB+1,真实数据 4 字节(小压缩内容骗声明)
        let p = raw_zip(
            dir.path(),
            "b.msixbundle",
            &[("a.bin", b"tiny", MAX_ENTRY_SIZE + 1)],
        );
        let e = inspect_bundle(&p).unwrap_err();
        assert!(
            format!("{e}").contains("条目过大"),
            "单条目上限必须走声明值: {e}"
        );
    }

    #[test]
    fn rejects_oversize_total_by_declared() {
        let dir = Scratch::new("big2");
        // 5 条 × 恰好 128MiB 声明:单条全过,总量 640MiB > 512MiB
        let entries: Vec<(&str, &[u8], u64)> = (0..5)
            .map(|i| {
                static N: [&str; 5] = ["a", "b", "c", "d", "e"];
                (N[i], b"tiny".as_slice(), MAX_ENTRY_SIZE)
            })
            .collect();
        let p = raw_zip(dir.path(), "b.msixbundle", &entries);
        let e = inspect_bundle(&p).unwrap_err();
        assert!(
            format!("{e}").contains("超过限制"),
            "总上限必须走声明值: {e}"
        );
    }

    #[test]
    fn rejects_duplicate_entry() {
        let dir = Scratch::new("dup");
        let p = real_zip(
            dir.path(),
            "b.msixbundle",
            &[
                (
                    "AppxMetadata/AppxBundleManifest.xml",
                    good_manifest().as_bytes(),
                ),
                ("a.txt", b"1".as_slice()),
                ("A.TXT", b"2".as_slice()),
            ],
        );
        let e = inspect_bundle(&p).unwrap_err();
        assert!(format!("{e}").contains("重复条目"), "{e}");
    }

    #[test]
    fn rejects_missing_manifest() {
        let dir = Scratch::new("nomanifest");
        let p = real_zip(
            dir.path(),
            "b.msixbundle",
            &[("Files/app.exe", b"x".as_slice())],
        );
        let e = inspect_bundle(&p).unwrap_err();
        assert!(format!("{e}").contains("缺少 AppxBundleManifest"), "{e}");
    }

    #[test]
    fn rejects_double_manifest() {
        let dir = Scratch::new("twomanifest");
        let p = real_zip(
            dir.path(),
            "b.msixbundle",
            &[
                ("AppxBundleManifest.xml", good_manifest().as_bytes()),
                (
                    "AppxMetadata/AppxBundleManifest.xml",
                    good_manifest().as_bytes(),
                ),
            ],
        );
        let e = inspect_bundle(&p).unwrap_err();
        assert!(format!("{e}").contains("多份"), "{e}");
    }

    #[test]
    fn rejects_identity_missing_attr() {
        let dir = Scratch::new("idmiss");
        let m = manifest(
            "Name=\"40174MouriNaruto.NanaZip\" Version=\"3.1.1422.0\"",
            GOOD_PACKAGES,
            GOOD_APPS,
        );
        let p = real_zip(
            dir.path(),
            "b.msixbundle",
            &[("AppxMetadata/AppxBundleManifest.xml", m.as_bytes())],
        );
        let e = inspect_bundle(&p).unwrap_err();
        let Error::Tx(msg) = &e else {
            panic!("必须 Tx: {e:?}")
        };
        assert!(
            msg.contains("Publisher") && msg.contains("Identity"),
            "{msg}"
        );
    }

    #[test]
    fn rejects_bad_version_shape() {
        let dir = Scratch::new("badver");
        let m = manifest(
            "Name=\"40174MouriNaruto.NanaZip\" Publisher=\"CN=E310A153-74A9-4D81-800B-857A8D58408A\" Version=\"3.1.1422\"",
            GOOD_PACKAGES,
            GOOD_APPS,
        );
        let p = real_zip(
            dir.path(),
            "b.msixbundle",
            &[("AppxMetadata/AppxBundleManifest.xml", m.as_bytes())],
        );
        let e = inspect_bundle(&p).unwrap_err();
        let Error::Tx(msg) = &e else {
            panic!("必须 Tx: {e:?}")
        };
        assert!(msg.contains("四段号"), "原因要可读且点名形状: {msg}");
    }

    #[test]
    fn rejects_entity_prefixed_and_doctype() {
        let dir = Scratch::new("xmlno");
        // 实体:Publisher 含 &amp; → 拒绝不猜
        let m = manifest(
            "Name=\"X\" Publisher=\"CN=A&amp;B\" Version=\"1.2.3.4\"",
            GOOD_PACKAGES,
            GOOD_APPS,
        );
        let p = real_zip(
            dir.path(),
            "e.msixbundle",
            &[("AppxBundleManifest.xml", m.as_bytes())],
        );
        assert!(format!("{}", inspect_bundle(&p).unwrap_err()).contains("实体"));
        // 命名空间前缀元素
        let m = "<mp:Package xmlns:mp=\"u\"><Identity Name=\"X\" Publisher=\"Y\" Version=\"1.2.3.4\"/></mp:Package>";
        let p = real_zip(
            dir.path(),
            "ns.msixbundle",
            &[("AppxBundleManifest.xml", m.as_bytes())],
        );
        assert!(format!("{}", inspect_bundle(&p).unwrap_err()).contains("前缀"));
        // DOCTYPE
        let m = format!("<!DOCTYPE foo>\n{}", good_manifest());
        let p = real_zip(
            dir.path(),
            "dt.msixbundle",
            &[("AppxBundleManifest.xml", m.as_bytes())],
        );
        assert!(format!("{}", inspect_bundle(&p).unwrap_err()).contains("DOCTYPE"));
    }

    #[test]
    fn rejects_no_application_or_missing_id() {
        let dir = Scratch::new("noapp");
        let m = manifest(GOOD_IDENTITY, GOOD_PACKAGES, "");
        let p = real_zip(
            dir.path(),
            "b.msixbundle",
            &[("AppxBundleManifest.xml", m.as_bytes())],
        );
        assert!(format!("{}", inspect_bundle(&p).unwrap_err()).contains("Application"));
        let m = manifest(
            GOOD_IDENTITY,
            GOOD_PACKAGES,
            "<Application Executable=\"x\"/>",
        );
        let p = real_zip(
            dir.path(),
            "c.msixbundle",
            &[("AppxBundleManifest.xml", m.as_bytes())],
        );
        assert!(format!("{}", inspect_bundle(&p).unwrap_err()).contains("Id"));
    }

    #[test]
    fn rejects_spoofed_identity_outside_root() {
        // 非直接子级伪造 Identity 不算数(hanxi xml.Unmarshal 同样只认声明路径)
        let dir = Scratch::new("spoof");
        let m = "<Package xmlns=\"u\"><Resources><Identity Name=\"X\" Publisher=\"Y\" Version=\"1.2.3.4\"/></Resources></Package>";
        let p = real_zip(
            dir.path(),
            "b.msixbundle",
            &[("AppxBundleManifest.xml", m.as_bytes())],
        );
        assert!(format!("{}", inspect_bundle(&p).unwrap_err()).contains("Identity"));
    }

    #[test]
    fn arch_match_matrix() {
        let v = |ss: &[&str]| -> Vec<String> { ss.iter().map(|s| s.to_string()).collect() };
        assert!(matches_local_arch(&v(&["x64"])));
        assert!(matches_local_arch(&v(&["Neutral"])));
        assert!(matches_local_arch(&v(&["x86_64"])));
        assert!(matches_local_arch(&v(&["AMD64"])));
        assert!(matches_local_arch(&v(&["ARM64", "x64"])));
        assert!(!matches_local_arch(&v(&["ARM64"])));
        assert!(!matches_local_arch(&v(&["arm", "aarch64"])));
        assert!(!matches_local_arch(&v(&[])));
        assert!(!matches_local_arch(&v(&["x86"]))); // hanxi bundle.go:196-199:x86 不算 x64 可用
        assert!(!matches_local_arch(&v(&[""])));
    }

    #[test]
    fn asset_and_dir_names() {
        assert_eq!(
            expected_asset_name("3.1.1422.0"),
            "NanaZip_3.1.1422.0.msixbundle"
        );
        assert_eq!(cache_dir_name("3.1.1422.0"), "3.1.1422.0");
        assert!(is_stable_version("3.1.1422.0"));
        assert!(!is_stable_version("3.1.1422"));
        assert!(!is_stable_version("3.1.1422.0-rc1"));
        assert!(!is_stable_version("3.1.1422.0000000001x"));
        // 路径注入面:兜底命名后不得含分隔符/冒号,也不得是 . / ..
        for evil in ["../x", "..\\..\\a", "C:/w", "", "..", "/", "a/b"] {
            let n = cache_dir_name(evil);
            assert!(
                !n.contains('/')
                    && !n.contains('\\')
                    && !n.contains(':')
                    && n != ".."
                    && n != "."
                    && !n.is_empty(),
                "目录段名不安全: {evil:?} → {n:?}"
            );
        }
    }

    /// 形制派生三件套:精确名 / 包版本补齐 / 归一等价(纯函数取值表)。
    /// 跨家族那一条(第一家仍走精确名、第二家走自己的形制)钉在
    /// `bg-app/tests/msix_orchestration.rs::asset_name_follows_each_families_shape`。
    #[test]
    fn shape_derivation_tables() {
        // ① 精确名:一个星号 = 版本位;无星号 = 恒定名;两个星 = 派生不出来
        assert_eq!(
            expected_asset_name_from("NanaZip_*.msixbundle", "3.1.1422.0").as_deref(),
            Some(expected_asset_name("3.1.1422.0").as_str()),
            "第一家按 spec pattern 派生必须与旧字面量逐字同值"
        );
        assert_eq!(
            expected_asset_name_from("bundle.msixbundle", "2026.4").as_deref(),
            Some("bundle.msixbundle"),
            "恒定资产名不吃版本号"
        );
        assert_eq!(
            expected_asset_name_from("a_*_b*.msixbundle", "1.2"),
            None,
            "两个版本位 = 派生不出唯一精确名,必须回 None 让调用方拒"
        );
        // ② 包版本形制:第一家原样返回,第二家右侧补零到四段
        assert_eq!(package_version("3.1.1422.0", 4), "3.1.1422.0");
        assert_eq!(package_version("2026.4", 2), "2026.4.0.0");
        assert_eq!(package_version("2026.4.1", 3), "2026.4.1.0");
        // 已经是四段 / 不合形的串一律不洗(形状闸去拒,这里不造第二个数)
        assert_eq!(package_version("2026.4.0.0", 2), "2026.4.0.0");
        assert_eq!(package_version("../x", 2), "../x");
        assert_eq!(package_version("2026.4-rc", 2), "2026.4-rc");
        // ③ 归一等价:只允许"补零",不允许前缀匹配、包含匹配或字典序近似
        let table: &[(&str, &str, bool)] = &[
            ("2026.4", "2026.4.0.0", true),
            ("2026.4.0.0", "2026.4", true),
            ("2026.4", "2026.4", true),
            ("3.1.1422.0", "3.1.1422.0", true),
            ("7.0.1882.0", "6.5.1800.0", false),
            ("2026.5", "2026.4.0.0", false),
            ("2026.4", "2026.40.0.0", false),
            ("2026.4", "2026.4.1.0", false),
            ("2026", "2026.4.0.0", false),
            ("3.1.1422.1", "3.1.1422.0", false),
            ("v2026.4", "2026.4.0.0", false),
            ("2026.04", "2026.4.0.0", false),
            ("", "2026.4.0.0", false),
            ("2026.4.0.0.0", "2026.4", false),
            ("2026.4 ", "2026.4.0.0", true),
        ];
        for (a, b, want) in table {
            assert_eq!(
                same_package_version(a, b),
                *want,
                "same_package_version({a:?}, {b:?}) 应为 {want}"
            );
            assert_eq!(
                same_package_version(b, a),
                *want,
                "等价判定必须对称:({a:?}, {b:?})"
            );
        }
        // 形状闸单源:四段是旧口径,两段/三段按声明,0 段一律假
        assert!(is_numeric_version_shape("3.1.1422.0", 4));
        assert!(!is_numeric_version_shape("2026.4", 4));
        assert!(is_numeric_version_shape("2026.4", 2));
        assert!(!is_numeric_version_shape("2026.4.0.0", 2));
        assert!(!is_numeric_version_shape("2026.4", 0));
        assert!(!is_numeric_version_shape("", 2));
        assert!(!is_numeric_version_shape("2026.", 2));
        assert!(!is_numeric_version_shape("2026.4.", 3));
    }
}
