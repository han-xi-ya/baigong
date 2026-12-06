//! envcheck 的**纯判据面** —— 探测四态、Git 配置四态与脱敏、空间家底词表、
//! 版本关系推导、逐工具版本解析。零 IO、零子进程、零注册表、零出网、零时钟。
//!
//! ## 为什么这是自建轨道里判据最厚的一家
//! hanxi 把 envcheck 分成 `detect/`、`gitconfig/`、`diskusage/`、`remoteversion/`、
//! 以及九个 `<tool>version/` 子包(见 `../hanxi/internal/modules/envcheck/`),
//! 判据散在十几个文件;百工侧全部收进这一份 facts,采集与注入件住装配根(轨道分工,
//! 形制逐件照 `bg-modules/src/sysinfo/facts.rs` 与 `portkill/facts.rs`)。
//!
//! ## 四态是这一族的第一纪律(任务书红线②)
//! 旧仓 `detect/detect.go:14-64` `DetectOne` 把结果压成四个 Status
//! (`installed`/`missing`/`error`/`store-stub`),其中 `error` 同时背负
//! "跑起来了但认不出版本"与"根本没跑成"两种意思(逐字看 Hint:
//! `执行 %s %s 失败` / `版本命令无输出` / `版本输出无法识别`)。任务书要的是**四套话术**,
//! 于是百工侧把 `error` 拆成"已装但版本读不出"(`Unreadable`,输出在场、解析落空)
//! 与"探测失败"(`ProbeFailed`,LookPath 命中但执行报错 / 超时 / 空输出 / 商店存根),
//! 加上 `Installed`(已装且判得清)与 `Missing`(这台没装)= **恰四态,互不折叠**
//! (判据 `envcheck_spec.rs::the_four_states_never_collapse`)。
//!
//! ## 写半边:装/升已派工(D57b ⑩),卸仍零痕迹
//! 探测半边入库时本文件对写面**零登记**(红线①);D57b 批准"装/升"、第⑩档派工后,
//! 白名单目录与固定 argv 作为**判据数据**进本文件 ⑥(执行流程与接缝住 `exec.rs`),
//! 空间家底目录表进 ⑦(照抄 hanxi `diskusage/diskusage.go`,供装配根 DiskProbe 适配器
//! 单源取用)。**"卸"依旧零痕迹**:不声明动词、不拼 argv、不预留状态位
//! (`manager.go:56-59` 的 `npm uninstall -g` 在百工不存在;`UninstallOmpOfficial`
//! `service.go:527-534` 同)。omp 官方脚本通道(hanxi `service.go:426-544`,装=官方
//! `install.ps1 -Binary`、更/修=`omp update[--force]`)不在 npm 白名单片内,未派工、
//! 本波零登记。

use std::cmp::Ordering;

use serde_json::{json, Value};

// ── ① 探测四态(已装且判得清 / 已装但版本读不出 / 这台没装 / 探测失败) ──────────

/// 单个工具的探测结论。**四态各自带一句成品话术,任何两态都不许折叠**
/// (任务书红线②;旧仓把后两态折进 `error` 是它的口径,百工侧拆开)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// 已装且判得清:LookPath 命中 + 版本命令跑成 + 解析出版本号
    Installed,
    /// 已装但版本读不出:命令跑出了东西,但本工具的解析规则没认出版本号
    Unreadable,
    /// 这台没装:PATH 里找不到可执行文件
    Missing,
    /// 探测失败:PATH 命中但执行报错 / 超时 / 无输出,或命中的是 Microsoft Store 存根
    ProbeFailed,
}

impl Outcome {
    /// 下发键(UI 分派与筛选的稳定词,不与中文话术混)。
    pub fn key(self) -> &'static str {
        match self {
            Outcome::Installed => "installed",
            Outcome::Unreadable => "unreadable",
            Outcome::Missing => "missing",
            Outcome::ProbeFailed => "probe-failed",
        }
    }

    /// 四态标题(呈现层单源,逐字对任务书红线②的四件事,零折叠)。
    pub fn label_cn(self) -> &'static str {
        match self {
            Outcome::Installed => "已装且判得清",
            Outcome::Unreadable => "已装但版本读不出",
            Outcome::Missing => "这台没装",
            Outcome::ProbeFailed => "探测失败",
        }
    }

    /// 排序权重(照旧仓 `detect.go:84-95` statusRank 的方向:能用的在前;
    /// 但百工把"读不出"与"探测失败"分列,不再共用一个 rank)。
    pub fn rank(self) -> u8 {
        match self {
            Outcome::Installed => 0,
            Outcome::Unreadable => 1,
            Outcome::ProbeFailed => 2,
            Outcome::Missing => 3,
        }
    }
}

/// "探测失败"的四种子形状(全落在 ProbeFailed 之下,但话术要指得出真死因)。
/// 刻意不作为第五态:任务书钉的是四件事;store-stub 旧仓虽单列 Status,
/// 本质仍是"PATH 命中却没拿到版本",归 ProbeFailed 并保留专属话术(信息不丢)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProbeFail {
    /// 执行版本命令报错(含退出码非零)
    Exec(String),
    /// 执行超时(旧仓 5s 子超时,`detect/runner.go:12`)
    Timeout,
    /// 命令跑成了但输出为空
    NoOutput,
    /// 命中的是 Microsoft Store 存根(假 python:`%LOCALAPPDATA%\Microsoft\WindowsApps`)
    StoreStub,
}

impl ProbeFail {
    pub fn key(self: &ProbeFail) -> &'static str {
        match self {
            ProbeFail::Exec(_) => "exec",
            ProbeFail::Timeout => "timeout",
            ProbeFail::NoOutput => "no-output",
            ProbeFail::StoreStub => "store-stub",
        }
    }

    /// 探测失败的具体话术(逐字承旧仓语义,再补百工侧"四态不折叠"的落点说明)。
    pub fn phrase(self: &ProbeFail, tool: &str) -> String {
        match self {
            ProbeFail::Exec(e) => format!("探测失败：执行 {tool} 的版本命令报错({e})"),
            ProbeFail::Timeout => format!("探测失败：{tool} 的版本命令超过 5 秒未返回"),
            ProbeFail::NoOutput => format!("探测失败：{tool} 的版本命令没有输出任何内容"),
            ProbeFail::StoreStub => format!(
                "探测失败：{tool} 命中的是 Microsoft Store 存根(假 {tool}),\
                 请到官网装正式版并确保其目录在 PATH 中 WindowsApps 之前"
            ),
        }
    }
}

// ── ② Git 全局配置四态 + 脱敏(任务书红线"Git 信息脱敏") ──────────────────────

/// git config --global --list 的读取结论。逐态对旧仓 `gitconfig/models.go:6-12`;
/// **失败绝不退化成空列表糊弄**(`config.go:29-30` 原注)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigState {
    /// 读取成功且含配置条目
    Configured,
    /// git 已安装,但全局配置不存在或无任何条目
    Unconfigured,
    /// PATH 中找不到 git
    NotInstalled,
    /// 非零退出 / 超时等,读取未能完成(detail 说明真死因)
    Error,
}

impl ConfigState {
    pub fn key(self) -> &'static str {
        match self {
            ConfigState::Configured => "configured",
            ConfigState::Unconfigured => "unconfigured",
            ConfigState::NotInstalled => "not-installed",
            ConfigState::Error => "error",
        }
    }
    /// 四态标题(与探测四态各自成套,别家不许串用)。
    pub fn label_cn(self) -> &'static str {
        match self {
            ConfigState::Configured => "已配置",
            ConfigState::Unconfigured => "已装但无全局配置",
            ConfigState::NotInstalled => "未安装 Git",
            ConfigState::Error => "读取失败",
        }
    }
}

/// 命中脱敏词表的值(与键名自身含凭据时的键)统一替换文本。
/// 前端与复制件同口径(`gitconfig/redact.go:7` MaskedValue)。
pub const MASKED_VALUE: &str = "[已脱敏]";

/// 按旧仓 `redact.go:36-58` 的三条规则就地打码单条配置(无 regex crate,手写扫描)。
/// 返回 `(键, 值)`,两者出界后均可安全渲染:
/// 1. `user.email` 键豁免:邮箱是标识非秘密,值原样;但键名若内嵌凭据 URL 仍走规则 3;
/// 2. 值命中「URL 内嵌凭据 / GitHub·GitLab token 形态 / Authorization 头」,
///    或键名命中「含 proxy / 以 token|passwd|password|secret|api[_-]?key|pat 收尾」→ 值替换为 MASKED_VALUE;
/// 3. 键名自身内嵌凭据 URL(如 `url.https://user:pass@host/.insteadof` 家族)→ 键也替换为 MASKED_VALUE。
///    `credential.helper` 的值(manager/osxkeychain 等)不命中任何规则,天然原样保留。
pub fn redact(key: &str, value: &str) -> (String, String) {
    let lower_key = key.to_lowercase();
    let key_has_credential = has_credential_url(key);
    let value_has_secret =
        has_credential_url(value) || has_git_token(value) || has_authorization_header(value);
    let key_has_secret =
        key_has_credential || lower_key.contains("proxy") || ends_with_secret_suffix(&lower_key);

    // 规则 1:豁免只护键名误伤;值里真有凭据形态照打。
    if !value_has_secret && !key_has_credential && lower_key.contains("user.email") {
        return (key.to_string(), value.to_string());
    }
    let mut out_value = value.to_string();
    let mut out_key = key.to_string();
    if value_has_secret || key_has_secret {
        out_value = MASKED_VALUE.to_string();
    }
    if key_has_credential {
        out_key = MASKED_VALUE.to_string();
    }
    (out_key, out_value)
}

/// `scheme://user:pass@host` 形态(userinfo 段带冒号密码)。
/// 刻意不匹配 scp 式 `git@github.com:user/repo.git`(无密码段),普通远程地址原样保留。
/// 移植旧仓 `redact.go:11` 的 `[a-zA-Z][a-zA-Z0-9+.-]*://[^/\s:@]+:[^@\s]+@`。
pub fn has_credential_url(s: &str) -> bool {
    let b = s.as_bytes();
    let mut i = 0usize;
    while i < b.len() {
        // 定位 scheme:// :首字符字母,随后 [A-Za-z0-9+.-]* 再接 "://"
        if !(b[i] as char).is_ascii_alphabetic() {
            i += 1;
            continue;
        }
        let mut j = i + 1;
        while j < b.len()
            && matches!(b[j] as char, c if c.is_ascii_alphanumeric() || "+.-".contains(c))
        {
            j += 1;
        }
        if b.get(j..j + 3) == Some(b"://") {
            let mut k = j + 3;
            // user 段:[^/\s:@]+ (≥1)
            let user_start = k;
            while k < b.len()
                && !(matches!(b[k] as char, c if c == '/' || c == ':' || c == '@' || c.is_whitespace()))
            {
                k += 1;
            }
            if k > user_start && b.get(k) == Some(&b':') {
                k += 1;
                // pass 段:[^@\s]+ (≥1),直到 '@'
                let pass_start = k;
                while k < b.len() && !(matches!(b[k] as char, c if c == '@' || c.is_whitespace())) {
                    k += 1;
                }
                if k > pass_start && b.get(k) == Some(&b'@') {
                    return true;
                }
            }
        }
        i += 1;
    }
    false
}

/// GitHub(`ghp_`/`gho_`/`ghu_`/`ghs_`/`ghr_`)、`github_pat_`、GitLab(`glpat-`)
/// token 形态:前缀 + ≥16 位随机串。旧仓 `redact.go:13` 的 `[A-Za-z0-9]{16,}` /
/// `[A-Za-z0-9_]{16,}` / `[A-Za-z0-9_-]{16,}`。
pub fn has_git_token(s: &str) -> bool {
    const GHP: [&str; 6] = ["ghp_", "gho_", "ghu_", "ghs_", "ghr_", "github_pat_"];
    for prefix in GHP {
        let mut at = 0usize;
        while let Some(off) = s[at..].find(prefix) {
            let start = at + off + prefix.len();
            if run_len(&s[start..], |c| {
                c.is_ascii_alphanumeric() || (prefix == "github_pat_" && c == '_')
            }) >= 16
            {
                return true;
            }
            at = at + off + prefix.len();
        }
    }
    // glpat-:[A-Za-z0-9_-]{16,}
    let mut at = 0usize;
    while let Some(off) = s[at..].find("glpat-") {
        let start = at + off + "glpat-".len();
        if run_len(&s[start..], |c| {
            c.is_ascii_alphanumeric() || c == '_' || c == '-'
        }) >= 16
        {
            return true;
        }
        at = start;
    }
    false
}

/// 值携带 HTTP 认证头(`http.extraheader` 里的 `Authorization: Bearer/Basic`)。
/// 旧仓 `redact.go:17` 的 `\bauthorization:`(大小写不敏感)。
pub fn has_authorization_header(s: &str) -> bool {
    let lower = s.to_lowercase();
    let needle = "authorization:";
    let mut at = 0usize;
    while let Some(off) = lower[at..].find(needle) {
        let pos = at + off;
        // \b:needle 前的字符不能是字母数字下划线
        let boundary_ok = pos == 0 || {
            let prev = lower.as_bytes()[pos - 1] as char;
            !(prev.is_ascii_alphanumeric() || prev == '_')
        };
        if boundary_ok {
            return true;
        }
        at = pos + needle.len();
    }
    false
}

/// 键名以秘密语义词收尾:token / passwd / password / secret / api[_-]?key / pat。
/// 旧仓 `redact.go:15` 的 `(?i)(token|passwd|password|secret|api[_-]?key|pat)$`。
/// 入参须已小写。
pub fn ends_with_secret_suffix(lower_key: &str) -> bool {
    for tail in [
        "token", "passwd", "password", "secret", "apikey", "api_key", "api-key", "pat",
    ] {
        if lower_key.ends_with(tail) {
            return true;
        }
    }
    false
}

/// 从 `git config --global --list` 原始输出切条目并就地脱敏;拆不出键值的行如实跳过
/// (旧仓 `config.go:120-137`:无法 Cut("=") 的行不进界面)。返回已脱敏的 `(键, 值)` 序列。
pub fn parse_config_entries(out: &str) -> Vec<(String, String)> {
    let mut items = Vec::new();
    for line in out.split('\n') {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let (key, value) = match line.split_once('=') {
            Some((k, v)) => (k.trim(), v),
            None => continue,
        };
        let (k, v) = redact(key, value);
        items.push((k, v));
    }
    items
}

/// 旧仓 `config.go:145-152` outputTail:引用失败输出尾部(rune 安全截 120),
/// 供 detail 说明真死因。空则空串。
pub fn output_tail(out: &str) -> String {
    let out = out.trim();
    if out.is_empty() {
        return String::new();
    }
    let clipped: String = out.chars().take(120).collect();
    let ellipsis = if out.chars().count() > 120 { "…" } else { "" };
    format!("（git 输出: {clipped}{ellipsis}）")
}

// ── ③ 空间家底(目录占用;旧仓 diskusage 包) ──────────────────────────────

/// 目录类别(前端分组徽标;旧仓 `diskusage/diskusage.go:26-29`)。
pub const KIND_INSTALL: &str = "install";
pub const KIND_CACHE: &str = "cache";

/// 删留判定:静态建议徽章,**只回答"能不能删、删了会怎样",不是删除执行入口**
/// (旧仓 `diskusage/diskusage.go:31-42` 原注:清理动作留在包外归机主)。
/// 本家零写动作:这里只是呈现用的分类标签,不含任何"已删除/去删除"话术。
pub const VERDICT_KEEP: &str = "keep";
pub const VERDICT_RECOMMENDED: &str = "recommended";
pub const VERDICT_REDOWNLOAD: &str = "redownload";
pub const VERDICT_CAUTION: &str = "caution";

/// 删留徽章的中文题(呈现单源;四档词表,前端不许自造第五档)。
pub fn verdict_label(verdict: &str) -> &'static str {
    match verdict {
        VERDICT_KEEP => "保留",
        VERDICT_RECOMMENDED => "推荐删",
        VERDICT_REDOWNLOAD => "可删·会重下",
        VERDICT_CAUTION => "慎删",
        _ => "未判定",
    }
}

/// 路径归一(旧仓 `diskusage/diskusage.go:normalizePath`):去尾分隔符 + 盘符大写。
/// pip 等命令回显整串小写路径,与 OS 默认风格不一 ⇒ 统一成 `C:\...`(只判盘符位)。
pub fn normalize_path(p: &str) -> String {
    if p.is_empty() {
        return String::new();
    }
    let mut s = p.trim_end_matches(['/', '\\']).to_string();
    // 去双重尾分隔:连续分隔符折叠只影响极端回显,保守起见仅处理盘符大小写。
    let b = s.as_bytes();
    if b.len() >= 2 && b[1] == b':' && (b[0] as char).is_ascii_lowercase() {
        s.replace_range(0..1, &(b[0] as char).to_ascii_uppercase().to_string());
    }
    s
}

/// 取可执行文件的父目录(旧仓 `filepath.Dir(filepath.Clean(exe))` 的 Windows 近似:
/// 截到最后一个分隔符之前)。无分隔符则返回空(拿不到目录 = 不列,不臆造)。
pub fn parent_of(exe: &str) -> String {
    let clean = exe.trim_end_matches(['/', '\\']);
    match clean.rfind(['/', '\\']) {
        Some(idx) => clean[..idx].to_string(),
        None => String::new(),
    }
}

/// 空间行下发:Exists=false 时前端不列/灰列(旧仓 `diskusage.go:114-119` 不臆造);
/// Partial=true 时 Bytes 是**下限估算**不是精确值(预算截断,判据在 collect 侧透传)。
#[allow(clippy::too_many_arguments)] // 这一枚是"行视图 → 下发字段"的展开器:十个位置参数
                                     // 就是下发 JSON 的字段序,改成结构体反而要多一份定义与一次构造。
                                     // 下一轮若要收,连 `dir_usage_row` 的调用点一起收,别只改一半。
pub fn dir_usage_row(
    kind: &str,
    label: &str,
    path: &str,
    exists: bool,
    bytes: u64,
    files: u64,
    partial: bool,
    error_count: u64,
    note: Option<&str>,
    verdict: &str,
) -> Value {
    let mut v = json!({
        "kind": kind,
        "label": label,
        "path": path,
        "exists": exists,
        "bytes": bytes,
        "files": files,
        "partial": partial,
        "errorCount": error_count,
        "verdict": verdict,
        "verdictLabel": verdict_label(verdict),
    });
    if let Some(n) = note {
        v["note"] = json!(n);
    }
    v
}

// ── ④ 官方版本关系(旧仓 remoteversion/models.go) ──────────────────────────

/// 本机版本与官网通道目标版本的关系。逐档对 `remoteversion/models.go:5-11`。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relation {
    /// 无法判定(未装/无官网读数/版本形态不可比)
    Unknown,
    /// 这台没装(不比较)
    NotInstalled,
    /// 已是官网最新
    Latest,
    /// 有新版可升
    UpdateAvailable,
    /// 本机比官网读数还新(如 devel / 官方页滞后)
    Ahead,
}

impl Relation {
    pub fn key(self) -> &'static str {
        match self {
            Relation::Unknown => "unknown",
            Relation::NotInstalled => "not-installed",
            Relation::Latest => "latest",
            Relation::UpdateAvailable => "update-available",
            Relation::Ahead => "ahead",
        }
    }
    pub fn label_cn(self) -> &'static str {
        match self {
            Relation::Unknown => "无法判定",
            Relation::NotInstalled => "这台没装",
            Relation::Latest => "已是最新",
            Relation::UpdateAvailable => "有新版可升",
            Relation::Ahead => "本机更新",
        }
    }
}

/// 推导关系(旧仓 `remoteversion.RelationFor:19-38` 逐字语义):
/// - 未装 ⇒ NotInstalled;
/// - 官网 latest 为空 ⇒ Unknown(**绝不因为"没读到"就演成"没有新版"**——红线③);
/// - compare 返回 `None`(版本形态不可比,如本机 devel)⇒ Unknown(保守不猜);
/// - 否则按序落 update-available / ahead / latest。
pub fn relation_for(
    installed: bool,
    local: &str,
    latest: &str,
    compare: impl Fn(&str, &str) -> Option<Ordering>,
) -> Relation {
    if !installed {
        return Relation::NotInstalled;
    }
    if latest.is_empty() {
        return Relation::Unknown;
    }
    match compare(local, latest) {
        None => Relation::Unknown,
        Some(Ordering::Less) => Relation::UpdateAvailable,
        Some(Ordering::Greater) => Relation::Ahead,
        Some(Ordering::Equal) => Relation::Latest,
    }
}

/// 通用「数值段 + 可选预发布标记」比较(喂 `relation_for`)。
/// 两侧任一解析不出 ⇒ `None`(关系落 Unknown,不猜)。
/// - 先走 `bg_artifact::versioncmp::Version`(干净 semver:数值段逐位比,数值相等时
///   无 pre > 有 pre,段数不等以 0 补齐);
/// - 任一被 semver 拒(如 Git 的 `2.46.0.windows.1` 带词段)⇒ 回退**只比数值段**
///   (忽略 "windows" 这类词),两侧都拿不出数字才 `None`。
pub fn compare_versions(a: &str, b: &str) -> Option<Ordering> {
    if let (Some(va), Some(vb)) = (
        bg_artifact::versioncmp::Version::parse(a),
        bg_artifact::versioncmp::Version::parse(b),
    ) {
        return Some(va.cmp(&vb));
    }
    let na: Vec<u64> = a.split('.').filter_map(|p| p.parse::<u64>().ok()).collect();
    let nb: Vec<u64> = b.split('.').filter_map(|p| p.parse::<u64>().ok()).collect();
    if na.is_empty() || nb.is_empty() {
        return None;
    }
    let n = na.len().max(nb.len());
    for i in 0..n {
        match na
            .get(i)
            .copied()
            .unwrap_or(0)
            .cmp(&nb.get(i).copied().unwrap_or(0))
        {
            Ordering::Equal => continue,
            r => return Some(r),
        }
    }
    Some(Ordering::Equal)
}

/// 版本"线"归一(旧仓各 `<tool>version` 的 `VersionLine`,喂 `PrioritizeLocalLine`):
/// 取到能构成主/次线的段为止。解析不出 ⇒ 空串(不重排,维持原序)。
/// go: "1.22.5"→"1.22";node: "20.15.1"→"20"(主版本即线);
/// python: "3.12.4"→"3.12";java: "21.0.2"→"21";dotnet: "9.0.100"→"9.0"。
pub fn version_line(tool: &str, raw: &str) -> String {
    let digits: Vec<String> = raw
        .trim()
        .trim_start_matches(['v', 'V'])
        .split('.')
        .map(|s| {
            s.chars()
                .take_while(|c| c.is_ascii_digit())
                .collect::<String>()
        })
        .filter(|s| !s.is_empty())
        .collect();
    match tool {
        "node" | "java" => digits.first().cloned().unwrap_or_default(),
        "go" | "python" | "dotnet" | "git" | "npm" | "pnpm" | "omp" => {
            if digits.len() >= 2 {
                format!("{}.{}", digits[0], digits[1])
            } else {
                digits.first().cloned().unwrap_or_default()
            }
        }
        _ => String::new(),
    }
}

// ── ⑤ 逐工具版本解析(旧仓 detect/*.go 的 regex,手写移植,无 regex 依赖) ──────

/// 取输出首行(旧仓 `detect.go:firstLine`:剔 \r、截 120 rune 加省略号),
/// 供"无法识别 / 执行失败"话术引用原文。
pub fn first_line(s: &str) -> String {
    let s = s.trim();
    let head = match s.find('\n') {
        Some(i) => s[..i].trim(),
        None => s,
    };
    let clipped: String = head.chars().take(120).collect();
    let ellipsis = if head.chars().count() > 120 {
        "…"
    } else {
        ""
    };
    format!("{clipped}{ellipsis}")
}

/// 从 `start` 起数一段满足 `pred` 的字符,返回长度。
fn run_len(s: &str, pred: impl Fn(char) -> bool) -> usize {
    s.chars().take_while(|c| pred(*c)).count()
}

/// 解析形如 `d.d.d(.seg)*` 的版本 token,从字节切片的 `at` 处起。
/// 返回 (匹配到的子串, 结束偏移)。前三段必须纯数字;其后可接 `.` + 字母数字段。
/// 语义对旧仓 git `\d+\.\d+\.\d+(?:\.[0-9A-Za-z]+)*`。
fn read_dotted_v3_then_alnum(bytes: &[u8], at: usize) -> Option<(String, usize)> {
    let mut i = at;
    for seg in 0..3 {
        let start = i;
        while i < bytes.len() && (bytes[i] as char).is_ascii_digit() {
            i += 1;
        }
        if i == start {
            return None; // 这一段没数字
        }
        if seg < 2 {
            if bytes.get(i) != Some(&b'.') {
                return None;
            }
            i += 1;
        }
    }
    // 可选 .alnum 尾段(可多段,如 2.46.0.windows.1)
    while bytes.get(i) == Some(&b'.') {
        let seg_start = i + 1;
        let mut j = seg_start;
        while j < bytes.len() && (bytes[j] as char).is_ascii_alphanumeric() {
            j += 1;
        }
        if j == seg_start {
            break; // '.' 后没字母数字,退回上一有效位
        }
        i = j;
    }
    String::from_utf8(bytes[at..i].to_vec())
        .ok()
        .map(|s| (s, i))
}

/// 解析 `d.d[.d][(-|+)pre]` 的 npm/node 族版本(前三段:至少两段数字;第三段可选)。
/// 对旧仓 node `\d+\.\d+\.\d+` 与 npm `[-+][0-9A-Za-z.-]+` 预发布后缀。
fn read_semverish(bytes: &[u8], at: usize) -> Option<(String, usize)> {
    let mut i = at;
    let mut segs = 0usize;
    while segs < 3 {
        let start = i;
        while i < bytes.len() && (bytes[i] as char).is_ascii_digit() {
            i += 1;
        }
        if i == start {
            break;
        }
        segs += 1;
        if bytes.get(i) == Some(&b'.') {
            i += 1;
        } else {
            break;
        }
    }
    if segs < 2 {
        return None;
    }
    // 若第三段被吃掉但实际缺(尾点是分隔),上面循环已处理;
    // 预发布/构建后缀 `[-+][0-9A-Za-z.-]+`:
    if matches!(bytes.get(i), Some(&b'-') | Some(&b'+')) {
        let mark = i;
        let mut j = i + 1;
        while j < bytes.len() {
            let c = bytes[j] as char;
            if c.is_ascii_alphanumeric() || "-+.".contains(c) {
                j += 1;
            } else {
                break;
            }
        }
        if j > mark + 1 {
            i = j; // 符号后确有内容才吃进版本号
        }
    }
    String::from_utf8(bytes[at..i].to_vec())
        .ok()
        .map(|s| (s, i))
}

/// `git version 2.46.0.windows.1` / `git version 2.39.3 (Apple Git-145)`。
/// 旧仓 `\bgit version\s+(\d+\.\d+\.\d+(?:\.[0-9A-Za-z]+)*)`(大小写不敏感)。
pub fn parse_git(out: &str) -> Option<String> {
    let lower = out.to_lowercase();
    let b = out.as_bytes();
    let mut at = 0usize;
    while let Some(off) = lower[at..].find("git version ") {
        let pos = at + off + "git version ".len();
        // 跳过多余空白
        let mut k = pos;
        while k < b.len() && (b[k] as char).is_whitespace() {
            k += 1;
        }
        if let Some((v, _)) = read_dotted_v3_then_alnum(b, k) {
            if b.get(k)
                .copied()
                .is_none_or(|c| (c as char).is_ascii_digit())
            {
                return Some(v);
            }
        }
        at = pos;
    }
    None
}

/// `v20.15.1` / CRLF / 前导空白。旧仓 `(?m)^\s*v?(\d+\.\d+\.\d+)`(node/npm/pnpm 同族形制)。
/// 逐行扫描,返回第一处命中。
pub fn parse_node(out: &str) -> Option<String> {
    for line in out.lines() {
        let t = line.trim_start();
        let body = t.strip_prefix(['v', 'V']).unwrap_or(t);
        if let Some((v, end)) = read_semverish(body.as_bytes(), 0) {
            // 必须是"整段以数字开头 + 至少两段";且 node 要求到 patch(三段)——旧仓 node 明确 `\d+\.\d+\.\d+`
            if segment_count(&v) >= 3 && starts_digit(body) {
                let _ = end;
                return Some(v);
            }
        }
    }
    None
}

/// `10.8.3` / 可带 `-beta.1`。旧仓 npm/pnpm `\d+\.\d+\.\d+(?:[-+][0-9A-Za-z.-]+)?`,允许缺第三段? 不,旧仓要三段。
pub fn parse_npm(out: &str) -> Option<String> {
    for line in out.lines() {
        let t = line.trim_start();
        let body = t.strip_prefix(['v', 'V']).unwrap_or(t);
        if !starts_digit(body) {
            continue;
        }
        if let Some(v) = read_semverish(body.as_bytes(), 0) {
            if segment_count(&v.0) >= 3 {
                return Some(v.0);
            }
        }
    }
    None
}

/// `Python 3.12.4` / `Python 3.12`。旧仓 `(?m)^\s*[Pp]ython\s+(\d+\.\d+(?:\.\d+)?)`。
pub fn parse_python(out: &str) -> Option<String> {
    for line in out.lines() {
        let t = line.trim_start();
        let rest = match t
            .strip_prefix("Python")
            .or_else(|| t.strip_prefix("python"))
        {
            Some(r) => r.trim_start(),
            None => continue,
        };
        // 抓 d.d(.d)?
        if let Some((v, _)) = read_dotted_2or3(rest.as_bytes(), 0) {
            return Some(v);
        }
    }
    None
}

/// `go version go1.22.5 windows/amd64` / `go version devel go1.24-8a0e33a`。
/// 旧仓 `(?i)\bgo(\d+(?:\.\d+){1,2})\b`,devel 版追加 "-devel"。
pub fn parse_go(out: &str) -> Option<String> {
    let lower = out.to_lowercase();
    let b = out.as_bytes();
    let mut at = 0usize;
    while let Some(off) = lower[at..].find("go") {
        let pos = at + off;
        // \b 前界:前字符不是字母数字下划线
        let left_ok =
            pos == 0 || !(matches!(b[pos - 1] as char, c if c.is_ascii_alphanumeric() || c == '_'));
        let after = pos + 2;
        if left_ok && matches!(b.get(after), Some(c) if (*c as char).is_ascii_digit()) {
            if let Some((v, end)) = read_dotted_1to3(b, after) {
                // \b 后界
                let right_ok = b.get(end).is_none_or(
                    |c| !(matches!(*c as char, x if x.is_ascii_alphanumeric() || *c == b'_')),
                );
                if right_ok {
                    if lower.contains("version devel ") {
                        return Some(format!("{v}-devel"));
                    }
                    return Some(v);
                }
            }
        }
        at = pos + 2;
    }
    None
}

/// `openjdk version "21.0.2" 2024-01-16` / `java version "1.8.0_392"`。
/// 旧仓 `(?im)^\s*(?:openjdk|java)\s+version\s+"([^"]+)"`。
pub fn parse_java(out: &str) -> Option<String> {
    for line in out.lines() {
        let t = line.trim_start();
        let rest = if let Some(r) = t.strip_prefix("openjdk") {
            r
        } else if let Some(r) = t.strip_prefix("java") {
            r
        } else if let Some(r) = t.strip_prefix("OpenJDK") {
            r
        } else {
            continue;
        };
        let rest = rest.trim_start();
        let rest = match rest.strip_prefix("version") {
            Some(r) => r.trim_start(),
            None => continue,
        };
        let rest = match rest.strip_prefix('"') {
            Some(r) => r,
            None => continue,
        };
        if let Some(end) = rest.find('"') {
            let v = &rest[..end];
            if !v.is_empty() {
                return Some(v.to_string());
            }
        }
    }
    None
}

/// dotnet --info:SDK 优先,纯运行时机器回退最高 Microsoft.NETCore.App 版本。
/// 旧仓 `dotnet.go` 的 parseDotNetInfo + highestDotNetVersion。手写:
/// - 运行时行 `Microsoft.(NETCore|AspNetCore|WindowsDesktop).App X.Y.Z[...]`
/// - SDK 行 `  X.Y.Z [...]`(缩进 + 版本 + 方括号)。
///   返回 SDK 最高,无 SDK 则返回 NETCore 运行时最高;都无 ⇒ None。
pub fn parse_dotnet(out: &str) -> Option<String> {
    let info = parse_dotnet_info(out);
    info.sdks
        .last()
        .cloned()
        .or_else(|| info.runtimes.last().cloned())
}

/// dotnet 结构化详情(SDKs/Runtimes/Desktops/AspNetCore 各去重升序)。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DotNetInfo {
    pub sdks: Vec<String>,
    pub runtimes: Vec<String>,
    pub desktops: Vec<String>,
    pub aspnet: Vec<String>,
}

impl DotNetInfo {
    pub fn is_empty(&self) -> bool {
        self.sdks.is_empty()
            && self.runtimes.is_empty()
            && self.desktops.is_empty()
            && self.aspnet.is_empty()
    }
    pub fn to_json(&self) -> Value {
        json!({
            "sdks": self.sdks,
            "runtimes": self.runtimes,
            "desktops": self.desktops,
            "aspnet": self.aspnet,
        })
    }
}

/// 归并 dotnet --info 数据行(旧仓 `dotnet.go:parseDotNetInfo`:每族收集全部已装版本,
/// 去重并按版本升序,.NET 并排安装低版本线也在运行)。
pub fn parse_dotnet_info(out: &str) -> DotNetInfo {
    let mut info = DotNetInfo::default();
    for line in out.lines() {
        if let Some(f) = line.find("Microsoft.NETCore.App ") {
            if let Some(v) = after_word(&line[f + "Microsoft.NETCore.App ".len()..]) {
                push_dotnet_sorted(&mut info.runtimes, &v);
            }
        } else if let Some(f) = line.find("Microsoft.AspNetCore.App ") {
            if let Some(v) = after_word(&line[f + "Microsoft.AspNetCore.App ".len()..]) {
                push_dotnet_sorted(&mut info.aspnet, &v);
            }
        } else if let Some(f) = line.find("Microsoft.WindowsDesktop.App ") {
            if let Some(v) = after_word(&line[f + "Microsoft.WindowsDesktop.App ".len()..]) {
                push_dotnet_sorted(&mut info.desktops, &v);
            }
        }
        // SDK 行:缩进 + "X.Y.Z [",旧仓 `(?m)^\s+(\d+\.\d+\.\d+...)\s+\[`。
        // 运行时行同样带 " [",但其 trim_start 后以 "Microsoft." 起头,不是纯版本号,
        // 由 is_dotnet_version + 起始数字自然排除。
        let has_indent = line.starts_with(' ') || line.starts_with('\t');
        let s = line.trim_end().trim_start();
        if has_indent && starts_digit(s) {
            if let Some(idx) = s.find(" [") {
                let cand = &s[..idx];
                if is_dotnet_version(cand) {
                    push_dotnet_sorted(&mut info.sdks, cand);
                }
            }
        }
    }
    info
}

/// 去重收集 + 按 dotnet 版本升序(末位最高)。旧仓 `parseDotNetInfo` 内联 add 闭包。
fn push_dotnet_sorted(list: &mut Vec<String>, v: &str) {
    if !is_dotnet_version(v) || list.iter().any(|x| x == v) {
        return;
    }
    list.push(v.to_string());
    list.sort_by(|a, b| dotnet_cmp(a, b));
}

fn after_word(s: &str) -> Option<String> {
    let s = s.trim_start();
    let token: String = s
        .chars()
        .take_while(|c| !c.is_whitespace() && *c != '[')
        .collect();
    if is_dotnet_version(&token) {
        Some(token)
    } else {
        None
    }
}

/// dotnet 版本号形制:`\d+\.\d+\.\d+(-pre)?`。旧仓 `dotnet.go` dotnetVersionRe。
fn is_dotnet_version(raw: &str) -> bool {
    let raw = raw.trim();
    let (core, pre) = match raw.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (raw, None),
    };
    let segs: Vec<&str> = core.split('.').collect();
    if segs.len() != 3
        || !segs
            .iter()
            .all(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit()))
    {
        return false;
    }
    if let Some(p) = pre {
        return !p.is_empty()
            && p.chars()
                .all(|c| c.is_ascii_alphanumeric() || ".-_".contains(c));
    }
    true
}

/// dotnet 版本比较(major.minor.patch 数值序;同号时正式 > 预发布,两个预发布按字典序)。
/// 旧仓 `dotnet.go:compareDotNetVersion`。仅在双方均可解析时有意义。
fn dotnet_cmp(a: &str, b: &str) -> Ordering {
    let pa = dotnet_parts(a);
    let pb = dotnet_parts(b);
    for i in 0..3 {
        match pa.0[i].cmp(&pb.0[i]) {
            Ordering::Equal => continue,
            r => return r,
        }
    }
    match (pa.1.as_str(), pb.1.as_str()) {
        (x, y) if x == y => Ordering::Equal,
        ("", _) => Ordering::Greater,
        (_, "") => Ordering::Less,
        (x, y) => x.cmp(y),
    }
}

fn dotnet_parts(raw: &str) -> ([u64; 3], String) {
    let raw = raw.trim();
    let (core, pre) = match raw.split_once('-') {
        Some((c, p)) => (c, p.to_string()),
        None => (raw, String::new()),
    };
    let mut nums = [0u64; 3];
    for (i, seg) in core.split('.').take(3).enumerate() {
        nums[i] = seg.parse().unwrap_or(0);
    }
    (nums, pre)
}

/// omp 形制 `omp/18.16.0`(斜杠前缀单独锚定)。旧仓 `^omp/v?(\d+\.\d+\.\d+...)`。
pub fn parse_omp(out: &str) -> Option<String> {
    for line in out.lines() {
        let t = line.trim();
        let rest = match t.strip_prefix("omp/") {
            Some(r) => r,
            None => continue,
        };
        let rest = rest.strip_prefix(['v', 'V']).unwrap_or(rest);
        if let Some((v, _)) = read_semverish(rest.as_bytes(), 0) {
            if segment_count(&v) >= 3 {
                return Some(v);
            }
        }
    }
    None
}

/// `protoc-gen-go-grpc 1.5.1`。旧仓 `\bprotoc-gen-go-grpc\s+v?(\d+(?:\.\d+){1,2})\b`。
pub fn parse_protoc(out: &str) -> Option<String> {
    let b = out.as_bytes();
    let lower = out.to_lowercase();
    let mut at = 0usize;
    while let Some(off) = lower[at..].find("protoc-gen-go-grpc") {
        let pos = at + off + "protoc-gen-go-grpc".len();
        let mut k = pos;
        while k < b.len() && (b[k] as char).is_whitespace() {
            k += 1;
        }
        if matches!(b.get(k), Some(&b'v') | Some(&b'V')) {
            k += 1;
        }
        if let Some((v, end)) = read_dotted_1to3(b, k) {
            let right_ok = b.get(end).is_none_or(|c| !(matches!(*c as char, x if x.is_ascii_alphanumeric() || x == '_' || *c == b'.')));
            if right_ok {
                return Some(v);
            }
        }
        at = pos;
    }
    None
}

// 手写解析的小工具 ────────────────────────────────────────────────────────

/// `\d+(\.\d+){0,2}`:第一段数字 + 最多两段 `.`数字(旧仓 go/protoc 的 {1,2} 由调用侧段数校验)。
fn read_dotted_1to3(bytes: &[u8], at: usize) -> Option<(String, usize)> {
    let mut i = at;
    let mut segs = 0usize;
    let start = i;
    while i < bytes.len() && (bytes[i] as char).is_ascii_digit() {
        i += 1;
    }
    if i == start {
        return None;
    }
    segs += 1;
    while segs < 3 && bytes.get(i) == Some(&b'.') {
        let ns = i + 1;
        let mut j = ns;
        while j < bytes.len() && (bytes[j] as char).is_ascii_digit() {
            j += 1;
        }
        if j == ns {
            break;
        }
        i = j;
        segs += 1;
    }
    String::from_utf8(bytes[at..i].to_vec())
        .ok()
        .map(|s| (s, i))
}

/// python:`\d+\.\d+(\.\d+)?`,返回两段或三段。
fn read_dotted_2or3(bytes: &[u8], at: usize) -> Option<(String, usize)> {
    let (v, end) = read_dotted_1to3(bytes, at)?;
    if v.split('.').count() >= 2 {
        Some((v, end))
    } else {
        None
    }
}

fn starts_digit(s: &str) -> bool {
    s.as_bytes()
        .first()
        .is_some_and(|c| (*c as char).is_ascii_digit())
}

fn segment_count(v: &str) -> usize {
    v.split(['-', '+'])
        .next()
        .unwrap_or(v)
        .split('.')
        .filter(|s| !s.is_empty())
        .count()
}

// ── 话术黑名单(任务书红线①三层机械钉的词源之一) ──────────────────────────

/// **只读面**一句都不许发出的**写动作完成式 / 入口话术**(判据层3用它扫六枚只读动词的
/// 每一串值;执行档的非终态档同样整表扫 —— `exec.rs` 头注)。
/// 探测/查询回执任何"已安装/已升级/已清理"都是谎报;完成式只允许出现在
/// `npm.install`/`npm.upgrade` 的**终态回执**且**仅当接缝回报成功**(判据
/// `terminal_receipts_carry_hanxi_wording_and_no_uninstall` 与
/// `unwired_seam_never_claims_completion` 双向钉死)。
pub const FORBIDDEN_CLAIMS: &[&str] = &[
    "已安装",
    "已升级",
    "已更新",
    "已卸载",
    "安装完成",
    "升级完成",
    "卸载完成",
    "开始安装",
    "开始升级",
    "去安装",
    "去升级",
    "一键安装",
    "一键升级",
    "一键卸载",
    "重装",
    "已清理",
    "清理完成",
    "已删除",
];

/// 段级失败串模板(照 sysinfo `facts::section_error`,本家轴是"工具级"不是"段级")。
pub fn tool_error(tool: &str, cause: &str) -> String {
    format!("{tool}: {cause}")
}

// ── ⑥ npm 白名单目录(装/升动作面的唯一词源;hanxi `npmtool/catalog.go:25-28`) ──

/// 一个受管 npm 全局 CLI(hanxi `catalog.go:12-19` `ToolSpec` 的**动作半张**:
/// 百工本档只有装/升要读目录,探测卡片不在本波 ⇒ 不带 VersionArgs/VersionRegexp)。
/// 包名是 argv 的**唯一来源**:动词参数里只许出现目录键(id),包名/版本/路径
/// 任何形态都不进 argv(hanxi `service.go:614-619` 红线注,判据
/// `exec_argument_shape_gate_blocks_version_path_and_registry`)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NpmTool {
    /// 目录 ID = 可执行文件名(hanxi `catalog.go:26 Command`,兼 detect 注册键)。
    pub id: &'static str,
    /// 展示名(hanxi `catalog.go:26 Display`,如 "Claude Code")。
    pub display: &'static str,
    /// npm 包名(hanxi `catalog.go:26-27 Package`,动作参数唯一来源)。
    pub package: &'static str,
}

/// 白名单目录(hanxi `catalog.go:25-28` `specs` 两条,逐字;`catalog.go:21-24` 原注:
/// **omp 不走本目录** —— 它的主流装法是官方脚本单文件自更新,塞进 npm 受管区会让
/// 按钮对主流装法无效,判据 `omp_is_not_in_the_npm_catalog` 钉住这条裁决)。
/// 新增工具 = 这里加一行 + 判据同步对源(hanxi `catalog.go:9` "后续加工具在此追加一行"同式)。
pub const NPM_CATALOG: &[NpmTool] = &[
    NpmTool {
        id: "claude",
        display: "Claude Code",
        package: "@anthropic-ai/claude-code",
    },
    NpmTool {
        id: "codex",
        display: "Codex CLI",
        package: "@openai/codex",
    },
];

/// 按目录 ID 精确查找(hanxi `catalog.go:43-50` `Spec`;调用方先 trim,同
/// `manager.go:81` `strings.TrimSpace(id)`)。名单外 ⇒ None ⇒ 当场拒、零子进程。
pub fn npm_spec(id: &str) -> Option<&'static NpmTool> {
    NPM_CATALOG.iter().find(|t| t.id == id)
}

/// 装/升的固定 argv(hanxi `manager.go:42-52`:Install 与 Upgrade **同形**
/// `install -g <pkg>@latest`,@latest 覆盖式天然幂等)。**没有第三个 argv 模板** ——
/// 卸未批,`["uninstall","-g",pkg]`(hanxi `manager.go:56-59`)在百工零出处。
pub fn npm_install_argv(tool: &NpmTool) -> Vec<String> {
    vec![
        "install".to_string(),
        "-g".to_string(),
        format!("{}@latest", tool.package),
    ]
}

/// 合法 npm 包名(含 scoped;手抄 hanxi `catalog.go:35` `packageNamePattern`
/// `^(@[A-Za-z0-9-~][A-Za-z0-9-._~]*/)?[A-Za-z0-9-~][A-Za-z0-9-._~]*$`,无 regex 依赖)。
/// 杜绝任何 shell 语义字符进入命令参数(目录自洽判据 `npm_catalog_is_self_consistent` 用它)。
pub fn is_valid_npm_package(s: &str) -> bool {
    fn name_seg_ok(seg: &str) -> bool {
        let mut it = seg.chars();
        match it.next() {
            None => false,
            Some(c) if !(c.is_ascii_alphanumeric() || c == '-' || c == '~') => false,
            Some(_) => it.all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_' | '~')),
        }
    }
    match s.strip_prefix('@') {
        Some(rest) => match rest.split_once('/') {
            // name_seg_ok 的字符集不含 '/',多段 `@a/b/c` 天然落在 name 侧被拒
            Some((scope, name)) => name_seg_ok(scope) && name_seg_ok(name),
            None => false,
        },
        None => name_seg_ok(s),
    }
}

// ── ⑦ 空间家底目录表(DiskProbe 装配根适配器的单源;照抄 hanxi `diskusage/diskusage.go`) ──

/// 工具自述命令输出的取读方式(旧仓 `diskusage.go:cmdFirstLine:269-271` /
/// `resolveDotnet:231-234` 两种)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CmdRead {
    /// `firstLine:281-294`:trim → 截首行 → 拦截失败话术(含 "not found" / "Usage:" /
    /// 前缀 "Unknown" ⇒ 该档作废降下一档,`diskusage.go:289`)。
    FirstLineGuarded,
    /// NuGet 形态:按**第一个冒号**切尾(`diskusage.go:232` `strings.Cut(out, ":")` + trim,
    /// "global-packages: C:\\Users\\…" 回包)。
    CutAfterColon,
}

/// 三档回退的最后档(env 与自述命令都拿不到时;旧仓各 `resolve*` 尾支)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fallback {
    /// exe 所在目录(`parentOf:296` = filepath.Dir(filepath.Clean(exe));本家同名
    /// `parent_of` 判据已钉)。node/dotnet/python 安装目录、go 的 GOROOT。
    ExeDir,
    /// exe 目录 + 后缀(`resolveNpm:189-191` 全局包目录 `<prefix>/node_modules`)。
    ExeDirJoin(&'static [&'static str]),
    /// `%LocalAppData%` + 后缀(`localAppDataOf:322-326`:LocalAppData→LOCALAPPDATA→HOME/AppData/Local)。
    LocalAppDataJoin(&'static [&'static str]),
    /// 家目录 + 后缀(`homeOf:320`:HOME→USERPROFILE;空 ⇒ 该行**不列**,见 Java 注)。
    HomeJoin(&'static [&'static str]),
    /// GOPATH 首段 + 后缀(`resolveGo:156`:GOPATH env → HOME/go;PathListSeparator 切首段)。
    GopathJoin(&'static [&'static str]),
    /// 上两级(Windows 形态 exe 在 `<root>/bin|cmd/` 下;`filepath.Dir(parentOf(exe))`)。
    TwoUpIf(TwoUpCond),
}

/// TwoUpIf 的成立条件(两家的门不同,不许合并)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TwoUpCond {
    /// java(`resolveJava:216-220`):exe 基名(大小写不敏感)∈ 名单才取上两级,
    /// 否则(如 shim 形态)退回 exe 同级。
    ExeNamed(&'static [&'static str]),
    /// git(`resolveGit:245-253` + `isGitRoot:255-263`):上两级命中任一 marker(文件/目录
    /// stat 成功)才算根;否则退回 exe 同级。dir 为空或 "." 恒 false(`:256-258`)。
    RootHas(&'static [&'static str]),
}

/// 一条目录推导规则(装配根 DiskProbe 适配器按 env→cmd→fallback 三档取数,
/// 每档失败**降下一档**、最终路径不存在 ⇒ Exists=false 行,绝不臆造
/// —— `diskusage.go:94-117` `collectWith`/`measureDir` 纪律)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirRule {
    /// 探测器名(= hanxi resolvers 键,`diskusage.go:76-85`)。
    pub tool: &'static str,
    /// 类别词表单源(`KIND_INSTALL`/`KIND_CACHE`,`diskusage.go:32-33`)。
    pub kind: &'static str,
    /// 行标签(hanxi 各 `dirs.append` 的 Label **原文**,前端呈现用)。
    pub label: &'static str,
    /// 删留徽章(`VERDICT_*`,`diskusage.go:39-42`;呈现建议,非删除入口)。
    pub verdict: &'static str,
    /// 第一档:环境变量名(按序取首个非空;无则空表)。
    pub env_keys: &'static [&'static str],
    /// 第二档:工具 exe 自述命令参数(空 = 该档跳过)。npm/pnpm 等 `.cmd` 分发器
    /// 经 `cmd /C` 包装 + 隐藏窗口,单命令 5s 子超时(`defaultRun:330-343`)。
    pub cmd: &'static [&'static str],
    /// 第二档输出读法。
    pub read: CmdRead,
    /// 第三档:回退配方。
    pub fallback: Fallback,
}

/// 空间家底目录表 —— hanxi `diskusage.go:76-85` resolvers 的八家、十五条目录,
/// **逐条对源**(判据 `disk_rules_reproduce_hanxi_directory_table_exactly` 逐字比对;
/// 改坏任何一条 label/fallback 都当场红)。工具序取本家 DETECTORS 字母序;
/// 每家内规则序 = 旧仓 append 序(有本体的家,本体在前)。
pub const DISK_RULES: &[DirRule] = &[
    // dotnet:resolveDotnet(diskusage.go:229-243)
    DirRule {
        tool: "dotnet",
        kind: KIND_INSTALL,
        label: ".NET 安装目录",
        verdict: VERDICT_KEEP,
        env_keys: &[],
        cmd: &[],
        read: CmdRead::FirstLineGuarded,
        fallback: Fallback::ExeDir, // :230 parentOf(info.Path)
    },
    DirRule {
        tool: "dotnet",
        kind: KIND_CACHE,
        label: "NuGet 全局包",
        verdict: VERDICT_REDOWNLOAD,
        env_keys: &["NUGET_PACKAGES"],                          // :231
        cmd: &["nuget", "locals", "global-packages", "--list"], // :232(按首个冒号切尾)
        read: CmdRead::CutAfterColon,
        fallback: Fallback::HomeJoin(&[".nuget", "packages"]), // :238
    },
    // git:resolveGit(diskusage.go:245-253;isGitRoot:255-263)
    DirRule {
        tool: "git",
        kind: KIND_INSTALL,
        label: "Git 安装目录",
        verdict: VERDICT_KEEP,
        env_keys: &[],
        cmd: &[],
        read: CmdRead::FirstLineGuarded,
        fallback: Fallback::TwoUpIf(TwoUpCond::RootHas(&[
            "LICENSE.txt",
            "LICENSE.md",
            "git-bash.exe",
            "mingw64",
        ])), // Windows 装在 <root>/cmd/、便携在 <root>/bin/(:246 注)
    },
    // go:resolveGo(diskusage.go:139-169)
    DirRule {
        tool: "go",
        kind: KIND_INSTALL,
        label: "Go SDK (GOROOT)",
        verdict: VERDICT_KEEP,
        env_keys: &["GOROOT"],   // :142
        cmd: &["env", "GOROOT"], // :144
        read: CmdRead::FirstLineGuarded,
        fallback: Fallback::ExeDir, // :147 "…/bin/go[.exe]" ⇒ exe 同级即 bin(旧仓取 parentOf)
    },
    DirRule {
        tool: "go",
        kind: KIND_CACHE,
        label: "模块缓存 (GOMODCACHE)",
        verdict: VERDICT_REDOWNLOAD,
        env_keys: &["GOMODCACHE"],   // :151
        cmd: &["env", "GOMODCACHE"], // :153
        read: CmdRead::FirstLineGuarded,
        fallback: Fallback::GopathJoin(&["pkg", "mod"]), // :156-158 GOPATH 首段(缺省 HOME/go)+ pkg/mod
    },
    DirRule {
        tool: "go",
        kind: KIND_CACHE,
        label: "构建缓存 (GOCACHE)",
        verdict: VERDICT_RECOMMENDED,
        env_keys: &["GOCACHE"],   // :161
        cmd: &["env", "GOCACHE"], // :163
        read: CmdRead::FirstLineGuarded,
        fallback: Fallback::LocalAppDataJoin(&["go-build"]), // :166
    },
    // java:resolveJava(diskusage.go:214-227)
    DirRule {
        tool: "java",
        kind: KIND_INSTALL,
        label: "JDK/JRE 安装目录",
        verdict: VERDICT_KEEP,
        env_keys: &[],
        cmd: &[],
        read: CmdRead::FirstLineGuarded,
        fallback: Fallback::TwoUpIf(TwoUpCond::ExeNamed(&["java.exe", "java"])), // :216-220(EqualFold)
    },
    DirRule {
        tool: "java",
        kind: KIND_CACHE,
        label: "Maven 仓库",
        verdict: VERDICT_REDOWNLOAD,
        env_keys: &[],
        cmd: &[],
        read: CmdRead::FirstLineGuarded,
        // :222-224:home 非空才列;存在性判定在度量侧(未用过的缓存 Exists=false 灰列)
        fallback: Fallback::HomeJoin(&[".m2", "repository"]),
    },
    DirRule {
        tool: "java",
        kind: KIND_CACHE,
        label: "Gradle 缓存",
        verdict: VERDICT_REDOWNLOAD,
        env_keys: &[],
        cmd: &[],
        read: CmdRead::FirstLineGuarded,
        fallback: Fallback::HomeJoin(&[".gradle", "caches"]), // :224
    },
    // node:resolveNode(diskusage.go:172-175)
    DirRule {
        tool: "node",
        kind: KIND_INSTALL,
        label: "Node.js 安装目录",
        verdict: VERDICT_KEEP,
        env_keys: &[],
        cmd: &[],
        read: CmdRead::FirstLineGuarded,
        fallback: Fallback::ExeDir, // :174 Windows 官方 zip/installer 形态:exe 同级即安装目录
    },
    // npm:resolveNpm(diskusage.go:177-193)
    DirRule {
        tool: "npm",
        kind: KIND_CACHE,
        label: "npm 缓存",
        verdict: VERDICT_REDOWNLOAD,
        env_keys: &["npm_config_cache"],  // :179
        cmd: &["config", "get", "cache"], // :181
        read: CmdRead::FirstLineGuarded,
        fallback: Fallback::LocalAppDataJoin(&["npm-cache"]), // :184
    },
    DirRule {
        tool: "npm",
        kind: KIND_CACHE,
        label: "全局包目录",
        verdict: VERDICT_CAUTION, // 旧仓注(:191):删=全部 npm 全局 CLI 陪葬
        env_keys: &[],
        cmd: &["root", "-g"], // :187
        read: CmdRead::FirstLineGuarded,
        fallback: Fallback::ExeDirJoin(&["node_modules"]), // :189-190
    },
    // pnpm:resolvePnpm(diskusage.go:195-202)
    DirRule {
        tool: "pnpm",
        kind: KIND_CACHE,
        label: "pnpm 内容库",
        verdict: VERDICT_CAUTION, // :199 注:硬链断链要命,清理走 pnpm store prune
        env_keys: &[],
        cmd: &["store", "path"], // :196
        read: CmdRead::FirstLineGuarded,
        fallback: Fallback::LocalAppDataJoin(&["pnpm", "store"]), // :198
    },
    // python:resolvePython(diskusage.go:204-211)
    DirRule {
        tool: "python",
        kind: KIND_INSTALL,
        label: "Python 安装目录",
        verdict: VERDICT_KEEP,
        env_keys: &[],
        cmd: &[],
        read: CmdRead::FirstLineGuarded,
        fallback: Fallback::ExeDir, // :205
    },
    DirRule {
        tool: "python",
        kind: KIND_CACHE,
        label: "pip 缓存",
        verdict: VERDICT_REDOWNLOAD,
        env_keys: &[],
        cmd: &["-m", "pip", "cache", "dir"], // :206
        read: CmdRead::FirstLineGuarded,
        fallback: Fallback::LocalAppDataJoin(&["pip", "Cache"]), // :208
    },
];

/// 某工具的目录规则(按表序)。
pub fn disk_rules_for(tool: &str) -> Vec<&'static DirRule> {
    DISK_RULES.iter().filter(|r| r.tool == tool).collect()
}

/// resolvers 家数单源(hanxi `diskusage.go:76-85` 八家;omp/protoc 无规则 = 旧仓 map 里没有)。
pub const DISK_RULE_TOOLS: &[&str] = &[
    "dotnet", "git", "go", "java", "node", "npm", "pnpm", "python",
];

/// 整场/单目录预算(旧仓口径不许漂:`diskusage.go:47` 8s、`diskusage_service.go:16` 30s、
/// 推导命令 5s 子超时 `defaultRun:331-333`)。**度量住在装配根**,常量在此单源供判据对照。
pub const DISK_DIR_BUDGET_MS: u64 = 8_000;
pub const DISK_SCAN_BUDGET_MS: u64 = 30_000;
pub const DISK_CMD_SUB_BUDGET_MS: u64 = 5_000;
