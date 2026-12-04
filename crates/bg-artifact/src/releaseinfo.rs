//! releaseinfo —— 托管「可用版本列表」的信息呈现层纯函数。
//!
//! 定位:把 [`crate::fetch::Release`] / [`crate::fetch::Asset`] 的原始字段
//! (size / published_at / digest / 资产名)投影成表格单元文本。零 IO、零网络、
//! 零系统时钟、不得 panic ——GitHub / Site / Channels 三类源字段完整度不同,
//! 缺失一律降级为占位符 `—`([`NONE_TEXT`])或空集合,绝不用假值填空。
//!
//! 每个格式化函数在条注里写明规则出处(照 hanxi `文件:行`,或 hanxi 无对应实现时
//! 标注「自定」并给理由)。

use crate::fetch::Asset;

/// 缺失字段的统一占位符(全角破折号)。hanxi 同源:
/// `hanxi/frontend/src/utils/format.ts:8-15`(`fmtSize` 空值 → `—`)、
/// 同文件 `:32-35`(`fmtDate` 空值 → `—`)、
/// `hanxi/frontend/src/components/managed/ManagedVersionPanel.vue:307`(资产列表空 → `—`)。
pub const NONE_TEXT: &str = "—";

// ============================================================================
// 1. CPU 架构
// ============================================================================

/// 资产名解析出的 CPU 架构档位。
///
/// `Ord` 派生顺序即展示排序(稳定序判据):X64 → Arm64 → X86 → Arm → Unknown。
/// 本机在用的 X64 恒排前,ARM 其次,32 位再次,判不出的集中最后一档。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Arch {
    X64,
    Arm64,
    X86,
    Arm,
    Unknown,
}

impl Arch {
    /// 表格用短标签。词形对齐 hanxi 已有的中文口径
    /// (`hanxi/internal/modules/wsl/releases/releases.go:39` 注释「"x64" | "ARM64"」、
    /// `hanxi/internal/modules/wsl/readiness/evaluate.go:31`「非 x64 / ARM64」);
    /// 「未知」承 hanxi 占位词形(`frontend/src/views/NanaZipView.vue:177` 的 `|| '—'` 兜底纪律)。
    pub fn label(self) -> &'static str {
        match self {
            Arch::X64 => "x64",
            Arch::Arm64 => "arm64",
            Arch::X86 => "x86",
            Arch::Arm => "arm",
            Arch::Unknown => "未知",
        }
    }
}

impl std::fmt::Display for Arch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}

/// 本 release 全部资产解析出的 CPU 架构去重集合(按 [`Arch`] 声明序稳定排序);
/// 空资产 → 空 Vec。
///
/// **规则来源:hanxi 未找到通用「资产名 → CPU 架构」解析器,自定。** hanxi 只在个别
/// 模块里做二档硬判:`hanxi/internal/modules/wsl/download.go:222` 与
/// `hanxi/internal/modules/wsl/releases/releases.go:258` 都是
/// `strings.Contains(lower(name), "arm64") ? "ARM64" : "x64"`——非 arm64 一律算 x64,
/// 32 位包会被误标;`hanxi/internal/modules/paseo/version/remote.go:72-83` 的
/// `localWinArch` 只把本机 GOARCH 映射成上游资产名段(正向,非反向解析)。
/// 百工要在一列里如实呈现一个 release 的多架构分布,故自定本词表。
/// **hanxi 根本没有这一列 —— 超越点。**
///
/// 判定纪律(实现见 [`arch_of_name`]):**按分隔符切词后整词比对**,不用子串命中——
/// 子串法会把 `x86_64` 里的 `x86` 误判 X86,也会让含 `arm` 字面的无关词
/// (`charmap`/`firmware`)误判 ARM。优先级:x64 族 → arm64 族 → x86 族 → 裸 arm → 未知;
/// `win-x64` 与 `windows_amd64` 经切词归一到同一档 X64。
/// 一个架构字样都没有的载荷 → Unknown(宁降级不猜标,承 hanxi
/// `packages/go/hostfeed/hostfeed.go:104-108` Classify 的诚实边界纪律)。
/// 签名/清单类附属文件不参与判定,见 [`is_metadata_asset`]。
pub fn architectures(assets: &[Asset]) -> Vec<Arch> {
    let mut out: Vec<Arch> = Vec::new();
    for asset in assets {
        if is_metadata_asset(&asset.name) {
            continue;
        }
        let mut hits = arch_of_name(&asset.name);
        // 一个架构字样都没有的载荷 → Unknown(如实标「判不出」,不猜)
        if hits.is_empty() {
            hits.push(Arch::Unknown);
        }
        for arch in hits {
            if !out.contains(&arch) {
                out.push(arch);
            }
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// 单资产名 → 架构集合(一个名字给多个架构字样时全收;全无 → 空集,
/// 由 [`architectures`] 折算成 Unknown)。
fn arch_of_name(name: &str) -> Vec<Arch> {
    let toks = tokens(name);
    let mut out: Vec<Arch> = Vec::new();
    for (i, t) in toks.iter().enumerate() {
        let next = toks.get(i + 1).map(String::as_str);
        let prev = if i == 0 {
            None
        } else {
            Some(toks[i - 1].as_str())
        };
        let hit = match t.as_str() {
            "x64" | "amd64" | "intel64" | "em64t" => Some(Arch::X64),
            "aarch64" | "arm64" => Some(Arch::Arm64),
            // 顺序关键:`x86` 必须先与后邻 `64` 合判,否则 x86_64 掉进 X86
            "x86" => Some(if next == Some("64") {
                Arch::X64
            } else {
                Arch::X86
            }),
            "amd" => (next == Some("64")).then_some(Arch::X64),
            "arm" => Some(match next {
                Some("64") | Some("8") | Some("9") => Arch::Arm64,
                _ => Arch::Arm,
            }),
            "armv8" | "armv9" | "armv8l" => Some(Arch::Arm64),
            "armv6" | "armv7" | "armv7l" | "arm32" => Some(Arch::Arm),
            "i386" | "i486" | "i586" | "i686" => Some(Arch::X86),
            // 裸数字档:邻位是纯数字段即视为版本号(如 `1.386.0`),不作架构证据
            "386" | "486" | "586" | "686" => {
                let version_ish = prev.is_some_and(|p| p.bytes().all(|b| b.is_ascii_digit()))
                    || next.is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit()));
                (!version_ish).then_some(Arch::X86)
            }
            _ => None,
        };
        if let Some(a) = hit {
            if !out.contains(&a) {
                out.push(a);
            }
        }
    }
    out
}

/// 切词:小写化后按「非 ASCII 字母数字」切段(`-`/`_`/`.`/空格一视同仁),
/// 让 `x86_64`、`x86-64`、`win-x64`、`windows_amd64` 落到同一批整词上比对。
fn tokens(name: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    for ch in name.chars().flat_map(char::to_lowercase) {
        if ch.is_ascii_alphanumeric() {
            cur.push(ch);
        } else if !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// 签名/校验清单/更新通道类附属文件——不是发布载荷,不进架构/形态判定。
/// **照 hanxi `packages/go/hostfeed/hostfeed.go:75-102`(`IsMetadata`)** 的判据:
/// `.sig`/`.blockmap`/`.sbom` 扩展名、名含 `sha256sums`/`checksums`/`checksum.txt`、
/// `latest*.yml` 与 `latest.json` 更新清单、非 msi 的 `.xml`(msix 配套清单)。
/// hanxi 用它把这类文件挡在「上游发布」矩阵外,百工用它挡在信息列判定外。
fn is_metadata_asset(name: &str) -> bool {
    let n = name.trim().to_lowercase();
    let ext = ext_of(&n);
    if matches!(ext.as_str(), ".sig" | ".blockmap" | ".sbom") {
        return true;
    }
    let base = n.strip_suffix(ext.as_str()).unwrap_or(&n);
    if ext_of(base) == ".blockmap" {
        return true;
    }
    if n.contains("sha256sums") || n.contains("checksums") || n.contains("checksum.txt") {
        return true;
    }
    if n.starts_with("latest")
        && (n.ends_with(".yml") || n.ends_with(".yaml") || n == "latest.json")
    {
        return true;
    }
    n.ends_with(".xml") && !n.contains(".msi")
}

/// 末段扩展名(含点,无点回空串)。**复合后缀先归并,照 hanxi
/// `packages/go/hostfeed/hostfeed.go:184-191`(`suffixOf`)** 同一张表:
/// `.pkg.tar.zst`/`.tar.gz`/`.tar.zst`/`.tar.xz`/`.tgz`——防 `.tar.gz` 被读成 `.gz`。
fn ext_of(lower: &str) -> String {
    for compound in [".pkg.tar.zst", ".tar.gz", ".tar.zst", ".tar.xz", ".tgz"] {
        if lower.ends_with(compound) {
            return compound.to_string();
        }
    }
    match lower.rfind('.') {
        Some(i) => lower[i..].to_string(),
        None => String::new(),
    }
}

// ============================================================================
// 2. 体积
// ============================================================================

/// 人类可读体积:`None`/`0` → `—`。
///
/// **规则来源:照 hanxi `frontend/src/utils/format.ts:8-15`(`fmtSize`)**,逐分支等价:
/// - `>= 1024^4` → `x.x TB`(一位小数)
/// - `>= 1024^3` → `x.x GB`(一位小数)
/// - `>  1024^2` → `x.x MB`(一位小数;严格大于,故**恰好 1 MB 仍走 KB 档 = `1024 KB`**
///   —— hanxi 原注释点名锁定的「刻意保留的怪癖」,原样继承不修)
/// - 其余 → 整数 `KB`(四舍五入)
///
/// 空值判定同为 falsy 口径(照 `if (!bytes) return '—'`:`0` 与缺失都出 `—`)。
/// 舍入细节:JS `toFixed` 与 Rust `{:.1}` 在 `x.x5` 极端值上可能差 0.1,不影响判读,不作修正。
pub fn human_size(bytes: Option<u64>) -> String {
    let Some(b) = bytes.filter(|b| *b > 0) else {
        return NONE_TEXT.to_string();
    };
    const K: f64 = 1024.0;
    let n = b as f64;
    if n >= K * K * K * K {
        format!("{:.1} TB", n / (K * K * K * K))
    } else if n >= K * K * K {
        format!("{:.1} GB", n / (K * K * K))
    } else if n > K * K {
        format!("{:.1} MB", n / (K * K))
    } else {
        format!("{:.0} KB", n / K)
    }
}

// ============================================================================
// 3. 发布时间
// ============================================================================

/// 人类可读发布日期:缺失/非法 → `—`,合法 → `yyyy-MM-dd`。
///
/// **规则来源:照 hanxi `frontend/src/utils/format.ts:32-35`(`fmtDate`)** ——
/// 空值 → `—`,否则取 ISO 串前 10 位 `yyyy-MM-dd`;消费点见
/// `hanxi/frontend/src/components/managed/ManagedVersionPanel.vue:287`(`fmtDate(rel.published)`),
/// 上游契约注记见同仓 `frontend/src/components/managed/adapter.ts:230`
/// (「发布时间(RFC3339,面板 fmtDate 截前 10 位)」)。
/// **时区口径照 hanxi:不做换算**,呈现上游发布原文的日期(GitHub 恒为 UTC `Z`),
/// 免「同版本在两台不同时区机器上显示成两天」。
///
/// 唯一分歧:hanxi 盲切前 10 字符(非法串会切成乱码前缀),本函数先校验形态
/// (`yyyy-MM-dd` + 可选 `T`/空格 + `HH:MM[:SS]`[+小数秒] + 可选 `Z`/`±HH:MM`)
/// 再切,不合格一律 `—`——呈现层宁缺勿假。需要同时分表列时用 [`human_date_time`]。
pub fn human_date(iso: Option<&str>) -> String {
    match split_iso(iso) {
        Some((date, _)) => date.to_string(),
        None => NONE_TEXT.to_string(),
    }
}

/// 日期 + 时分(`yyyy-MM-dd HH:MM`,按上游原文、不做时区换算):缺失/非法 → `—`。
/// 日期档照 [`human_date`];时间形制(两位补零)照 hanxi
/// `frontend/src/utils/format.ts:42-56`(`fmtDateTimeSmart` 的 `HH:MM:SS` 补零纪律),
/// 但不照抄它的「今天只给时间、本年补月日、往年退全日期」相对化——版本表跨多年,
/// 相对形制会让同一列出现三种宽度、行宽抖动(自定分歧,理由即此)。
/// 秒位省略:发布列表同一天的两条已由 [`architectures`] 等其它列区分,分钟足够。
pub fn human_date_time(iso: Option<&str>) -> String {
    match split_iso(iso) {
        Some((date, Some(hm))) => format!("{date} {hm}"),
        Some((date, None)) => date.to_string(),
        None => NONE_TEXT.to_string(),
    }
}

/// 校验并切出 `(yyyy-MM-dd, 时间的 HH:MM)`;时间缺省回 `None`。非法回 `None`。
fn split_iso(iso: Option<&str>) -> Option<(&str, Option<&str>)> {
    let s = iso?.trim();
    let date = s.get(..10)?;
    let b = date.as_bytes();
    let digits = |i: usize, j: usize| b[i..j].iter().all(u8::is_ascii_digit);
    if !(digits(0, 4) && b[4] == b'-' && digits(5, 7) && b[7] == b'-' && digits(8, 10)) {
        return None;
    }
    let year: u32 = date[..4].parse().ok()?;
    let month: u32 = date[5..7].parse().ok()?;
    let day: u32 = date[8..10].parse().ok()?;
    if !(1900..=2999).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let rest = &s[10..];
    if rest.is_empty() {
        return Some((date, None));
    }
    if !matches!(rest.as_bytes()[0], b'T' | b't' | b' ') {
        return None;
    }
    let time = rest[1..].trim();
    // HH:MM 必需,[:SS] 可选,再跟 Z / ±HH:MM / ±HHMM / ±HH 偏移(小数秒容忍跳过)
    let tb = time.as_bytes();
    let tdigits = |i: usize, j: usize| tb[i..j].iter().all(u8::is_ascii_digit);
    let hm = tb.len() >= 5
        && tb[2] == b':'
        && tdigits(0, 2)
        && tdigits(3, 5)
        && time[..2].parse::<u32>().is_ok_and(|h| h <= 23)
        && time[3..5].parse::<u32>().is_ok_and(|m| m <= 59);
    if !hm {
        return None;
    }
    let mut tail = &time[5..];
    if tail.starts_with(':') {
        let sec = tail.get(1..3);
        match sec {
            Some(ss)
                if ss.bytes().all(|c| c.is_ascii_digit())
                    && ss.parse::<u32>().is_ok_and(|v| v <= 60) =>
            {
                tail = &tail[3..];
            }
            _ => return None,
        }
    }
    if let Some(frac) = tail.strip_prefix('.') {
        let n = frac.bytes().take_while(|c| c.is_ascii_digit()).count();
        if n == 0 {
            return None;
        }
        tail = &tail[1 + n..];
    }
    match tail.bytes().next() {
        None => {}
        Some(b'Z') | Some(b'z') => tail = &tail[1..],
        Some(b'+') | Some(b'-') => {
            let off = &tail[1..];
            let ok = matches!(off.len(), 2 | 4 | 5)
                && off.bytes().all(|c| c.is_ascii_digit() || c == b':')
                && off.replace(':', "").parse::<u32>().is_ok_and(|v| {
                    let h = v / 100;
                    let m = v % 100;
                    h <= 23 && m <= 59
                });
            if !ok {
                return None;
            }
            tail = "";
        }
        _ => return None,
    }
    if tail.is_empty() {
        Some((date, Some(&time[..5])))
    } else {
        None
    }
}

// ============================================================================
// 4. 摘要分级
// ============================================================================

/// 校验摘要的信任档位。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DigestGrade {
    /// 官方强摘要(SHA-256),可作安装信任根
    Official,
    /// 上游只给弱摘要(SHA-1/MD5),仅可判传输无损,不可作防篡改信任根
    Weak,
    /// 无摘要:下载不核
    None,
}

/// 摘要分级:`fetch::Asset.digest` 是 `algo:hex` 原样串(GitHub `digest` 恒 `sha256:`;
/// 官网清单在 `crates/bg-artifact/src/fetch.rs:34-35` 注明标 `sha1:`)。
///
/// **规则来源:hanxi 未找到通用分级器,自定。** hanxi 的做法是各模块硬编码
/// 「无官方 SHA-256 就拒装」(`hanxi/internal/modules/airsnip/version/manager.go:229`
/// 「上游未提供 AirSnip %s 的官方 SHA-256 摘要,拒绝无校验安装」),弱摘要只在
/// Snipaste 单模块给文案(`hanxi/frontend/src/views/SnipasteView.vue:280-284`
/// 「官方 SHA-1 + 大小 + ZIP CRC + 布局」)。百工要把这两条并成一列通用判据,
/// 让"这台机器能不能信这个包"在表格里可见,而不是散在 30 个模块的错误串里。
/// **hanxi 无这一列 —— 超越点。**
///
/// 判据:
/// - `sha256:` / `sha-256:` 前缀(算法名大小写不敏感)且后随十六进制 → [`DigestGrade::Official`]
/// - 裸 64 位 hex(GitHub 之外常见的纯摘要清单)→ [`DigestGrade::Official`]
/// - `sha1:` / `sha-1:` / `md5:` 前缀,或裸 40 位(SHA-1)/ 32 位(MD5)hex → [`DigestGrade::Weak`]
/// - `None` / 空串 / 非 hex / 词表外算法(如 `sha512:`)→ [`DigestGrade::None`]
///
/// 词表外算法按 None 呈现而非硬凑一档:百工当前两源(GitHub `digest` 恒 sha256、
/// 官网清单标 sha1/md5)不产第三类,真出现时宁可显示「无摘要」促使扩档复查,
/// 也不给未审算法贴可信标签(承 hanxi hostfeed 包注释「宁降级不猜标」纪律,
/// `packages/go/hostfeed/hostfeed.go:1-11`)。
pub fn digest_grade(digest: Option<&str>) -> DigestGrade {
    let Some(raw) = digest.map(str::trim).filter(|s| !s.is_empty()) else {
        return DigestGrade::None;
    };
    if let Some((algo, hex)) = raw.split_once(':') {
        let hex_ok = is_hex(hex) && !hex.is_empty();
        return match algo.to_lowercase().replace('-', "").as_str() {
            "sha256" if hex_ok => DigestGrade::Official,
            "sha1" | "md5" if hex_ok => DigestGrade::Weak,
            _ => DigestGrade::None,
        };
    }
    if !is_hex(raw) {
        return DigestGrade::None;
    }
    match raw.len() {
        64 => DigestGrade::Official,
        40 | 32 => DigestGrade::Weak,
        _ => DigestGrade::None,
    }
}

/// 摘要档位的中性文案(表格徽章/提示直用,不含判断色彩)。
///
/// 词形照 hanxi 既有表述:「官方 SHA-256 摘要」
/// (`hanxi/internal/modules/airsnip/version/manager.go:229`)、
/// 「官方 SHA-1」(`hanxi/frontend/src/views/SnipasteView.vue:284`);
/// 无摘要档承 hanxi 徽章文案「未验官方哈希」
/// (`hanxi/docs/REAL_DEVICE_ACCEPTANCE_2026-09-25.md:63`)的语义、缩为「无摘要」。
pub fn digest_label(grade: DigestGrade) -> &'static str {
    match grade {
        DigestGrade::Official => "官方 SHA-256",
        DigestGrade::Weak => "弱摘要(SHA-1/MD5)",
        DigestGrade::None => "无摘要",
    }
}

/// 本 release 的信任档:取全部资产中的**最高档**(有任一官方强摘要即算官方),
/// 无资产/全无摘要 → [`DigestGrade::None`]。整行徽章用这一条,
/// 单资产明细仍可逐条走 [`digest_grade`]。
pub fn release_digest_grade(assets: &[Asset]) -> DigestGrade {
    let mut best = DigestGrade::None;
    for a in assets {
        match digest_grade(a.digest.as_deref()) {
            DigestGrade::Official => return DigestGrade::Official,
            DigestGrade::Weak if best == DigestGrade::None => best = DigestGrade::Weak,
            _ => {}
        }
    }
    best
}

/// 十六进制串判定(非空、逐字符 `0-9a-fA-F`,**大小写不敏感、长度不限**):
/// 摘要分级 [`digest_grade`] 的底层构件。
/// **对 crate 内开放**(`pub(crate)`)——packagecache 的 sha256 形状闸据此派生
/// (见 [`is_sha256_hex`]),hex 判定全仓只此一份;对外仍不是公共 API。
pub(crate) fn is_hex(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// SHA-256 摘要形状:`^[0-9a-f]{64}$`(hanxi remote.go:29 `sha256Re` 原文口径,
/// GitHub 资产 digest 剥掉 `sha256:` 前缀后的形态)。**长度 64 + 全小写**两道
/// 都收口,判据建立在 [`is_hex`] 之上,不再另起一份内联实现。
///
/// 与 [`digest_grade`] 的分工(两条判据,刻意不同):分级器要容忍上游给的
/// 40 位 SHA-1 / 32 位 MD5 与大写 hex(那是「弱摘要」档,`sha256:abcd` 这类
/// 短串在分级里仍按算法名前缀定档),而缓存写入只认**规范形**的 sha256——
/// 放宽成「是 hex 就行」会让 40 位弱摘要或大写串混进 meta.json 的信任根。
pub(crate) fn is_sha256_hex(s: &str) -> bool {
    // is_hex 不分大小写,故再收一道「无大写」:hex 字符 ∧ 非大写 = `[0-9a-f]`
    s.len() == 64 && is_hex(s) && !s.bytes().any(|b| b.is_ascii_uppercase())
}

// ============================================================================
// 5. 包形态(扩展名档)
// ============================================================================

/// 包形态标签:按资产后缀归类,多形态以 ` / ` 连接(按下方表序稳定);
/// 无任一已知后缀或无资产 → `—`。
///
/// **规则来源:hanxi 只归五大形态类,不给具体格式,自定扩展名档。**
/// hanxi `packages/go/hostfeed/hostfeed.go:104-182`(`Classify`)输出
/// portable/installer/package/archive/binary,前端词表
/// `frontend/src/components/managed/adapter.ts:258-264`(`RELEASE_FORM_WORD`:
/// 便携/安装器/包/归档/程序)+ `ManagedVersionPanel.vue:62` 渲染成「Win 归档」。
/// 机主要的是「这一版给了 zip 还是 msi 还是 7z」的具体格式,五大类不够看:
/// 同为「归档」,zip 与 7z 的解包成本不同;同为「程序」,exe 与 AppImage 不同。
/// 故照 hanxi 的后缀证据优先次序(先扩展名硬证据、后文件名平台字样)细化成格式档。
/// **hanxi 表里没有这一列 —— 超越点。**
pub fn form_of(assets: &[Asset]) -> String {
    let mut found: Vec<usize> = Vec::new();
    for asset in assets {
        if is_metadata_asset(&asset.name) {
            continue;
        }
        let lower = asset.name.trim().to_lowercase();
        let ext = ext_of(&lower);
        if let Some(i) = FORM_LABELS.iter().position(|&(e, _)| e == ext.as_str()) {
            if !found.contains(&i) {
                found.push(i);
            }
        }
    }
    if found.is_empty() {
        return NONE_TEXT.to_string();
    }
    // 表序输出,不吃资产顺序(同一发布多资产时标签恒定)
    found.sort_unstable();
    found
        .iter()
        .map(|&i| FORM_LABELS[i].1)
        .collect::<Vec<&str>>()
        .join(" / ")
}

/// 形态表(扩展名 → 标签),序即展示序:Windows 托管常见格式在前。
/// 词集覆盖 hanxi Classify 认得的容器/安装介质全集
/// (`packages/go/hostfeed/hostfeed.go:109-182` 的 `.apk/.dmg/.msi/.appx/.msix/
/// .appinstaller/.msixbundle/.deb/.rpm/.flatpak/.pkg/.pkg.tar.zst/.appimage/
/// .zip/.7z/.rar/.exe/.tar.gz/.tgz`)。
const FORM_LABELS: &[(&str, &str)] = &[
    (".zip", "zip"),
    (".exe", "exe"),
    (".msi", "msi"),
    (".msixbundle", "msixbundle"),
    (".msix", "msix"),
    (".appx", "appx"),
    (".appinstaller", "appinstaller"),
    (".7z", "7z"),
    (".rar", "rar"),
    (".tar.gz", "tar.gz"),
    (".tgz", "tgz"),
    (".tar.zst", "tar.zst"),
    (".tar.xz", "tar.xz"),
    (".appimage", "appimage"),
    (".dmg", "dmg"),
    (".deb", "deb"),
    (".rpm", "rpm"),
    (".apk", "apk"),
    (".flatpak", "flatpak"),
    (".pkg", "pkg"),
    (".app", "app"),
];

// ============================================================================
// 6. Release 页链接
// ============================================================================

/// 该版本的 GitHub Release 网页地址:
/// `https://github.com/{owner}/{name}/releases/tag/{tag}`。
///
/// `version` 已被 `crates/bg-artifact/src/fetch.rs` 剥掉前导 `v`,而 **tag 可能带 v**
/// (hanxi 实测:RustDesk tag 无前缀 v、SubnetDesk 有,见
/// `hanxi/docs/TROUBLESHOOTING.md:684`),故由 `tag_had_v` 显式还原,绝不猜。
/// 本函数仍防御性再剥一次 `v`/`V`,避免调用方误传未剥前缀的号拼出 `vv1.2.3`。
/// URL 直串拼接不转义,照 hanxi 同形做法
/// (`hanxi/internal/modules/wsl/nav.go:44`、
/// `hanxi/internal/modules/heukms/version/remote.go:38` 的 `RepoURL() + "/releases/tag/"`);
/// owner/name 来自 [`crate::spec::Spec`] 的字面量,无空格与保留字符。
/// owner/name/version 任一为空 → 回空串(调用方据此禁用链接,不画假可点项)。
///
/// **规则来源:hanxi 无这一件,百工超越点。** hanxi 托管面板只有**整模块**「打开仓库」
/// (`hanxi/internal/modules/airsnip/service.go:696-702` `OpenRepository()` →
/// `plat.OpenURL(version.RepoURL())`,30 余个适配器同形,见
/// `hanxi/frontend/src/adapters/*.ts`),没有「打开这一版的 Release 页」;
/// 逐 tag 打开只在 WSL 这类 bespoke 模块里硬编码自家仓库
/// (`hanxi/internal/modules/wsl/releases/releases.go:312`)。
pub fn release_url(owner: &str, name: &str, version: &str, tag_had_v: bool) -> String {
    let (owner, name) = (owner.trim(), name.trim());
    let core = version.trim().trim_start_matches(['v', 'V']);
    if owner.is_empty() || name.is_empty() || core.is_empty() {
        return String::new();
    }
    let tag = if tag_had_v {
        format!("v{core}")
    } else {
        core.to_string()
    };
    format!("https://github.com/{owner}/{name}/releases/tag/{tag}")
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn asset(name: &str) -> Asset {
        Asset {
            name: name.to_string(),
            url: format!("https://example.invalid/{name}"),
            browser: None,
            size: None,
            digest: None,
        }
    }

    fn assets(names: &[&str]) -> Vec<Asset> {
        names.iter().map(|n| asset(n)).collect()
    }

    // ---- 架构 ----

    #[test]
    fn arch_win_x64() {
        assert_eq!(
            architectures(&assets(&["airsnip-v1.1.1-win-x64.zip"])),
            vec![Arch::X64]
        );
    }

    #[test]
    fn arch_windows_amd64() {
        assert_eq!(
            architectures(&assets(&["frp_0.72.0_windows_amd64.zip"])),
            vec![Arch::X64],
            "win-x64 与 windows_amd64 必须归一到同一档"
        );
    }

    #[test]
    fn arch_x86_64_is_not_x86() {
        // 共享契约的核心判据:x86_64 含子串 x86,绝不得判成 X86
        assert_eq!(
            architectures(&assets(&["tool-1.0-x86_64-pc-windows-msvc.zip"])),
            vec![Arch::X64]
        );
        assert_eq!(
            architectures(&assets(&["app_x86-64.tar.gz"])),
            vec![Arch::X64]
        );
        assert_eq!(arch_of_name("rustdesk-1.4.9-x86_64.exe"), vec![Arch::X64]);
    }

    #[test]
    fn arch_arm64() {
        assert_eq!(
            architectures(&assets(&["app-arm64.zip"])),
            vec![Arch::Arm64]
        );
        assert_eq!(
            architectures(&assets(&["tool_aarch64.deb"])),
            vec![Arch::Arm64]
        );
        assert_eq!(
            architectures(&assets(&["win-arm64.exe"])),
            vec![Arch::Arm64]
        );
    }

    #[test]
    fn arch_x86_bare() {
        assert_eq!(architectures(&assets(&["setup-386.exe"])), vec![Arch::X86]);
        assert_eq!(
            architectures(&assets(&["app-x86-portable.zip"])),
            vec![Arch::X86]
        );
        assert_eq!(architectures(&assets(&["app.i686.rpm"])), vec![Arch::X86]);
    }

    #[test]
    fn arch_bare_arm_and_armv7() {
        assert_eq!(
            architectures(&assets(&["app-linux-arm.zip"])),
            vec![Arch::Arm]
        );
        assert_eq!(
            architectures(&assets(&["app-armv7l.tar.gz"])),
            vec![Arch::Arm]
        );
    }

    #[test]
    fn arch_unknown_when_no_evidence() {
        assert_eq!(
            architectures(&assets(&["installer.zip"])),
            vec![Arch::Unknown]
        );
        // 子串陷阱:含 arm/ x86 字面的词不得命中(切词而非子串判据)
        assert_eq!(
            architectures(&assets(&["charmap-firmware.zip"])),
            vec![Arch::Unknown]
        );
    }

    #[test]
    fn arch_version_digits_are_not_arch() {
        // 1.386.0 的 386 是版本段,不是 i386 架构证据
        assert_eq!(
            architectures(&assets(&["tool-1.386.0-win.zip"])),
            vec![Arch::Unknown]
        );
    }

    #[test]
    fn arch_multi_asset_dedup_and_stable_order() {
        let a = assets(&[
            "app-arm64.zip",
            "SHA256SUMS.txt",
            "app-x64.zip",
            "app-arm64.msi",
            "app-x86.zip",
            "app-arm.zip",
            "app-win.exe",
        ]);
        assert_eq!(
            architectures(&a),
            vec![Arch::X64, Arch::Arm64, Arch::X86, Arch::Arm, Arch::Unknown],
            "去重且顺序恒为 X64,Arm64,X86,Arm,Unknown"
        );
        // 输入顺序颠倒,输出不变
        let mut rev = a.clone();
        rev.reverse();
        assert_eq!(architectures(&rev), architectures(&a));
    }

    #[test]
    fn arch_empty_assets() {
        assert_eq!(architectures(&[]), Vec::<Arch>::new());
    }

    #[test]
    fn arch_metadata_assets_do_not_add_unknown() {
        assert_eq!(
            architectures(&assets(&[
                "app-x64.zip",
                "latest.yml",
                "app-x64.zip.sig",
                "manifest.xml"
            ])),
            vec![Arch::X64],
            "签名/更新清单类不进架构列"
        );
    }

    #[test]
    fn arch_label_and_display() {
        assert_eq!(Arch::X64.label(), "x64");
        assert_eq!(Arch::Unknown.label(), "未知");
        assert_eq!(Arch::Arm64.to_string(), "arm64");
    }

    // ---- 大小 ----

    #[test]
    fn size_missing_or_zero() {
        assert_eq!(human_size(None), "—");
        assert_eq!(human_size(Some(0)), "—");
    }

    #[test]
    fn size_kb_band() {
        assert_eq!(human_size(Some(1)), "0 KB"); // 照 hanxi:>1MB 以下恒 KB 档取整
        assert_eq!(human_size(Some(1023)), "1 KB");
        assert_eq!(human_size(Some(1024)), "1 KB");
        assert_eq!(human_size(Some(1536)), "2 KB");
    }

    #[test]
    fn size_mb_band() {
        // hanxi fmtSize 的锁定怪癖:严格大于 1MB 才走 MB 档
        assert_eq!(human_size(Some(1024 * 1024 - 1)), "1024 KB");
        assert_eq!(human_size(Some(1024 * 1024)), "1024 KB");
        assert_eq!(human_size(Some(1024 * 1024 + 1)), "1.0 MB");
        assert_eq!(human_size(Some(46 * 1024 * 1024)), "46.0 MB");
        assert_eq!(human_size(Some(2 * 1024 * 1024 + 1024)), "2.0 MB");
    }

    #[test]
    fn size_gb_tb_band() {
        assert_eq!(human_size(Some(1024 * 1024 * 1024)), "1.0 GB");
        assert_eq!(human_size(Some(1536 * 1024 * 1024)), "1.5 GB");
        assert_eq!(human_size(Some(1024u64 * 1024 * 1024 * 1024)), "1.0 TB");
        assert_eq!(human_size(Some(u64::MAX)), "16777216.0 TB");
    }

    // ---- 日期 ----

    #[test]
    fn date_zulu() {
        assert_eq!(human_date(Some("2026-11-20T09:13:00Z")), "2026-11-20");
        assert_eq!(human_date(Some("2026-01-01T00:00:00Z")), "2026-01-01");
    }

    #[test]
    fn date_offset() {
        assert_eq!(human_date(Some("2026-11-20T17:13:00+08:00")), "2026-11-20");
        assert_eq!(
            human_date_time(Some("2026-11-20T17:13:00+08:00")),
            "2026-11-20 17:13"
        );
        assert_eq!(
            human_date_time(Some("2026-11-20T09:13:00Z")),
            "2026-11-20 09:13"
        );
        // 无时区偏移与纯日期串同样合法
        assert_eq!(human_date(Some("2026-11-20T09:13:00")), "2026-11-20");
        assert_eq!(human_date(Some("2026-11-20")), "2026-11-20");
        assert_eq!(human_date(Some("2026-11-20 09:13")), "2026-11-20");
    }

    #[test]
    fn date_missing_and_invalid_never_panics() {
        assert_eq!(human_date(None), "—");
        assert_eq!(human_date(Some("")), "—");
        assert_eq!(human_date(Some("   ")), "—");
        assert_eq!(human_date(Some("not-a-date")), "—");
        assert_eq!(human_date(Some("2026-1-2T00:00:00Z")), "—"); // 未补零
        assert_eq!(human_date(Some("2026-13-45T09:13:00Z")), "—"); // 月日越界
        assert_eq!(human_date(Some("2026-11-20T9:13:00Z")), "—"); // 时未补零
        assert_eq!(human_date(Some("2026-11-20T25:00:00Z")), "—"); // 时越界
        assert_eq!(human_date(Some("2026-11-20X09:13:00Z")), "—"); // 分隔符非法
        assert_eq!(human_date(Some("2026-11-20T09:13:00Q")), "—"); // 偏移非法
        assert_eq!(human_date(Some("2026-11-20T09:13:00+99:99")), "—");
        assert_eq!(human_date(Some("🎉")), "—");
        assert_eq!(human_date(Some("1970-01-01T00:00:00Z")), "1970-01-01");
        // 秒=60(闰秒)与 ±HHMM / ±HH 偏移形态容忍
        assert_eq!(human_date(Some("2026-11-20T09:13:60Z")), "2026-11-20");
        assert_eq!(human_date(Some("2026-11-20T09:13:00+0800")), "2026-11-20");
        assert_eq!(human_date(Some("2026-11-20T09:13:00.123Z")), "2026-11-20");
        assert_eq!(human_date_time(Some("2026-11-20")), "2026-11-20");
        assert_eq!(human_date_time(None), "—");
    }

    // ---- 摘要分级 ----

    #[test]
    fn digest_official() {
        assert_eq!(
            digest_grade(Some(&format!("sha256:{}", "ab".repeat(32)))),
            DigestGrade::Official
        );
        assert_eq!(digest_grade(Some(&"a".repeat(64))), DigestGrade::Official);
        assert_eq!(digest_grade(Some("SHA-256:abcd")), DigestGrade::Official);
    }

    #[test]
    fn digest_weak() {
        assert_eq!(
            digest_grade(Some("sha1:da39a3ee5e6b4b0d3255bfef95601890afd80709")),
            DigestGrade::Weak
        );
        assert_eq!(
            digest_grade(Some("md5:d41d8cd98f00b204e9800998ecf8427e")),
            DigestGrade::Weak
        );
        assert_eq!(digest_grade(Some(&"a".repeat(40))), DigestGrade::Weak);
        assert_eq!(digest_grade(Some(&"a".repeat(32))), DigestGrade::Weak);
    }

    #[test]
    fn digest_none() {
        assert_eq!(digest_grade(None), DigestGrade::None);
        assert_eq!(digest_grade(Some("")), DigestGrade::None);
        assert_eq!(digest_grade(Some("   ")), DigestGrade::None);
        assert_eq!(digest_grade(Some("sha256:")), DigestGrade::None);
        assert_eq!(digest_grade(Some("sha256:zz")), DigestGrade::None);
        assert_eq!(digest_grade(Some("sha512:abcd")), DigestGrade::None); // 词表外不猜
        assert_eq!(digest_grade(Some("latest.json")), DigestGrade::None);
    }

    #[test]
    fn digest_labels() {
        assert_eq!(digest_label(DigestGrade::Official), "官方 SHA-256");
        assert_eq!(digest_label(DigestGrade::Weak), "弱摘要(SHA-1/MD5)");
        assert_eq!(digest_label(DigestGrade::None), "无摘要");
    }

    #[test]
    fn release_digest_takes_best() {
        let mut a = assets(&["app-x64.zip", "app-x64.exe"]);
        a[1].digest = Some("md5:d41d8cd98f00b204e9800998ecf8427e".into());
        assert_eq!(release_digest_grade(&a), DigestGrade::Weak);
        a[0].digest = Some(format!("sha256:{}", "ab".repeat(32)));
        assert_eq!(release_digest_grade(&a), DigestGrade::Official);
        assert_eq!(release_digest_grade(&[]), DigestGrade::None);
    }

    // ---- 形态 ----

    #[test]
    fn form_single_and_multi() {
        assert_eq!(form_of(&assets(&["airsnip-v1.1.1-win-x64.zip"])), "zip");
        assert_eq!(form_of(&assets(&["rustdesk-1.4.9-x86_64.exe"])), "exe");
        assert_eq!(form_of(&assets(&["PicLite_1.2.0_x64_en-US.msi"])), "msi");
        assert_eq!(form_of(&assets(&["NanaZip_7z.msixbundle"])), "msixbundle");
        assert_eq!(form_of(&assets(&["app-1.0.aarch64.rpm"])), "rpm");
        assert_eq!(
            form_of(&assets(&["bili23_linux_amd64_portable.tar.gz"])),
            "tar.gz"
        );
        assert_eq!(
            form_of(&assets(&["tool.7z", "tool.zip", "setup.exe"])),
            "zip / exe / 7z"
        );
    }

    #[test]
    fn form_unknown_and_empty() {
        assert_eq!(form_of(&[]), "—");
        assert_eq!(form_of(&assets(&["README"])), "—");
        // 元数据类不进形态列
        assert_eq!(
            form_of(&assets(&["SHA256SUMS.txt", "app-x64.zip.sig"])),
            "—"
        );
        assert_eq!(form_of(&assets(&["app-x64.zip", "app-x64.zip.sig"])), "zip");
    }

    #[test]
    fn form_dedups() {
        assert_eq!(form_of(&assets(&["a-x64.zip", "a-arm64.zip"])), "zip");
    }

    // ---- Release 链接 ----

    #[test]
    fn url_tag_with_v() {
        assert_eq!(
            release_url("CC1stAirdrop", "AirSnip", "1.1.1", true),
            "https://github.com/CC1stAirdrop/AirSnip/releases/tag/v1.1.1"
        );
    }

    #[test]
    fn url_tag_without_v() {
        assert_eq!(
            release_url("sshnet", "GitExtensions", "4.2.0", false),
            "https://github.com/sshnet/GitExtensions/releases/tag/4.2.0"
        );
    }

    #[test]
    fn url_defensive() {
        // 误传未剥 v 的号也不产 vv
        assert_eq!(
            release_url("o", "n", "v1.2.3", true),
            "https://github.com/o/n/releases/tag/v1.2.3"
        );
        assert_eq!(
            release_url("o", "n", "1.2.3-beta.1", false),
            "https://github.com/o/n/releases/tag/1.2.3-beta.1"
        );
        assert_eq!(release_url("", "n", "1.0", true), "");
        assert_eq!(release_url("o", "", "1.0", true), "");
        assert_eq!(release_url("o", "n", "", false), "");
    }

    // ---- 杂项 ----

    #[test]
    fn none_text_is_fullwidth_dash() {
        assert_eq!(NONE_TEXT, "—");
        assert_eq!(NONE_TEXT.chars().count(), 1);
    }

    #[test]
    fn metadata_classifier_matches_hanxi_shapes() {
        for n in [
            "app.sig",
            "app.exe.blockmap",
            "SBOM.sbom",
            "frp_0.61.1_checksums.txt",
            "SHA256SUMS",
            "latest.yml",
            "latest.json",
            "NanaZip_1.0_x64.xml",
        ] {
            assert!(is_metadata_asset(n), "{n} 应判元数据(照 hanxi IsMetadata)");
        }
        for n in [
            "app-x64.zip",
            "setup.msi",
            "NanaZip_1.0.msi",
            "portable.tar.gz",
        ] {
            assert!(!is_metadata_asset(n), "{n} 不该被判元数据");
        }
    }

    #[test]
    fn no_panic_on_pathological_input() {
        // 全角/空名/超长串:呈现层不得 panic,缺失路径不得返回空串
        let long = "a".repeat(5000);
        let names: Vec<&str> = vec!["", "ｖ１／／..", &long, "x86", "..", "...."];
        let junk = assets(&names);
        let _ = architectures(&junk);
        let _ = form_of(&junk);
        let _ = release_digest_grade(&junk);
        for s in [
            "",
            "-",
            "x",
            "2026",
            "2026-11-20T09:13:00Z+08:00",
            "T00:00",
            "1736-12",
        ] {
            assert!(!human_date(Some(s)).is_empty(), "{s} 不应给空串");
        }
        assert!(!human_size(Some(7)).is_empty());
    }
}
