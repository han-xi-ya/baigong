//! NSIS 静默安装通道（recordly 形态）+ HKCU 卸载表**外部安装卫兵** + 卸载版本防呆。
//!
//! 逐字口径来源（hanxi，只读取证）：
//! - 命令行形状 `"<installer>" /S /D=<target>`：判据符号 `runInstallerSilent`
//!   （`recordly/version/nsis_windows.go`）——NSIS 两条反直觉硬约束：
//!   **`/D=` 恒为末参数**且**路径不得加引号**（NSIS 取「`/D=` 之后的整段」，
//!   自动引号化会把尾引号算进目录名），故必须走**原始命令行**（Go 用
//!   `SysProcAttr.CmdLine`；百工用 `CreateProcessW(lpCommandLine)`）；
//! - 15 分钟超时真杀（`exec.CommandContext`，超时判定必须先于 ExitError 判定）；
//! - 退出码分族语义：判据符号 `decodeInstallerExit`；
//! - 卫兵：判据符号 `foreignInstallLocation` —— 只读 `HKCU\…\Uninstall\*` 的
//!   **`DisplayName`（等值、大小写不敏感）与 `InstallLocation`（去引号 trim）两字段**，
//!   `UninstallString` / `QuietUninstallString` / `DisplayVersion` 在 hanxi **零消费点**，
//!   也**刻意不调卸载器**（子键 GUID 派生自 electron-builder appId，多版本静默安装后
//!   指向哪套不可靠）；**读失败一律按「无外部安装」放行**（卫兵只拦确定证据）；
//! - 卸载防呆：判据符号 `Manager.Remove`（`recordly/version/manager.go`）。
//! - NSIS oneClick 安装器启动即按 HKCU 的 InstallLocation 静默卸载旧实例，
//!   **覆盖重装天然幂等**，引擎侧无需自行清旧目录（判据注释见同文件头注）。
//!
//! 副作用红线（本模块自证）：注册表面**只读**（`RegOpenKeyExW`/`RegEnumKeyExW`/
//! `RegGetValueW`，无任何写 API）；[`run_silent`] 是真执行口，**默认不参与测试**，
//! 只能在机主点头的真机验收里跑。

use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::msiexec::check_inert_path_str;

/// electron-builder NSIS 静默旗标。
pub const SILENT_FLAG: &str = "/S";
/// NSIS 目标目录参数前缀（**必须末位、路径不加引号**）。
pub const DIR_PREFIX: &str = "/D=";
/// HKCU 卸载表根键（判据：hanxi `foreignInstallLocation` 打开的字面量子键）。
pub const UNINSTALL_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
/// 卫兵比对的 DisplayValue 字段名（hanxi 只读这两个字段，别的字段不消费）。
pub const VALUE_DISPLAY_NAME: &str = "DisplayName";
/// 卫兵比对的 InstallLocation 字段名。
pub const VALUE_INSTALL_LOCATION: &str = "InstallLocation";
/// recordly 的产品显示名（判据：hanxi `strings.EqualFold(…, "Recordly")`）。
/// 引擎面不硬编码产品名，卫兵按参数匹配，此常量供模块层直接取用。
pub const RECORDLY_DISPLAY_NAME: &str = "Recordly";
/// 安装超时预算（判据：hanxi `runInstallerSilent` 的 15 分钟 `CommandContext`）。
pub const INSTALL_TIMEOUT: Duration = Duration::from_secs(15 * 60);
/// CREATE_NO_WINDOW（与 [`crate::process::spawn`] 的「托管工具不闪黑框」恒定旗同规）。
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// STARTF_USESHOWWINDOW（SW_HIDE 双旗之一，判据见 `process::spawn` 头注的实测结论）。
#[cfg(windows)]
const STARTF_USESHOWWINDOW: u32 = 0x0000_0001;

/// 参数标签（错误文案面向用户）。
pub const LABEL_INSTALLER: &str = "安装包路径";
/// 参数标签：NSIS `/D=` 目标目录。
pub const LABEL_TARGET: &str = "NSIS 安装目录";

/// NSIS 通道的错误分族。
#[derive(Debug, thiserror::Error)]
pub enum NsisError {
    /// 参数非法（注入防护闸命中；口径复用 [`crate::msiexec::check_inert_path_str`]）。
    #[error("{label} {detail}，拒绝进入安装器命令行: {value:?}")]
    InvalidPath {
        label: &'static str,
        detail: &'static str,
        value: String,
    },
    /// 安装包不存在。
    #[error("{label} 不存在: {path:?}")]
    NotFound { label: &'static str, path: PathBuf },
    /// Win32 失败（API 名 + 错误码原样上抛，与 [`crate::Error::Win32`] 同形）。
    #[error("win32 {api} 失败: code={code:#010X}")]
    Win32 { api: &'static str, code: u32 },
    /// 子进程失败：退出码原样带上（NSIS 语义见 [`decode_exit`]）；取不到就 None，不编 0。
    #[error("NSIS 安装器退出码 {}: {}",
        match .code { Some(c) => format!("{c}"), None => "未知".to_string() },
        decode_exit(*.code))]
    Exit { code: Option<u32> },
    /// 超时被杀（判据：hanxi 的 `context.DeadlineExceeded` 分支——必须在 ExitError 之前判）。
    #[error("NSIS 静默安装超时（{} 分钟）：安装器可能卡在隐藏对话框，{}",
        .budget.as_secs() / 60,
        if *.terminated { "已强制终止，重试安装即可（NSIS 覆盖重装托管目录）" } else { "强制终止亦失败，需手工结束安装器进程" })]
    Timeout { budget: Duration, terminated: bool },
    /// 文件系统面失败。
    #[error("文件系统操作失败: {op}（{message}）")]
    Io { op: &'static str, message: String },
    /// 注册表不可读（**仅严格探针口返回**；[`foreign_install_location`] 按 hanxi 口径
    /// 把它吞成「无外部安装」，绝不阻断正常下载流）。
    #[error("注册表不可读: {api} code={code:#010X}（按「无外部安装」放行）")]
    Registry { api: &'static str, code: u32 },
    /// 本 crate 底层的 Win32 失败（`CreateProcessW`/`WaitForSingleObject` 等）：
    /// 原样透传 [`crate::Error`]，保留 `{api, code}` 不改写。
    #[error(transparent)]
    Kernel(#[from] crate::Error),
    /// 环境不支持：NSIS 与 HKCU 卸载表都是 Windows 专属。
    #[error("NSIS 静默安装通道仅支持 Windows")]
    Unsupported,
}

pub type Result<T, E = NsisError> = std::result::Result<T, E>;

/// 单个参数过闸（空/非绝对/引号控制字符一律拒），返回可用于命令行的字符串。
fn inert(label: &'static str, path: &Path) -> Result<String> {
    check_inert_path_str(label, &path.to_string_lossy()).map_err(|e| match e {
        crate::msiexec::MsiError::InvalidPath {
            label,
            detail,
            value,
        } => NsisError::InvalidPath {
            label,
            detail,
            value,
        },
        other => NsisError::Io {
            op: "check_inert_path",
            message: other.to_string(),
        },
    })
}

/// **参数构造口**（零执行）：`["/S", "/D=<target>"]`。
///
/// `/D=` 恒为**末元素**（判据：hanxi 的 NSIS 硬约束 1）；路径**不得自带引号**——
/// 闸口已拒绝含 `"` 的输入，故这里不存在「路径里有引号」的形状。
pub fn install_args(target: &Path) -> Result<Vec<String>> {
    let target = inert(LABEL_TARGET, target)?;
    Ok(vec![
        SILENT_FLAG.to_string(),
        format!("{DIR_PREFIX}{target}"),
    ])
}

/// **原始命令行构造口**（零执行）：`"<installer>" /S /D=<target>`，与 hanxi
/// `runInstallerSilent` 里赋给 `SysProcAttr.CmdLine` 的串**逐字同形**。
///
/// installer 侧带引号（CreateProcessW 解析可执行文件路径需要），`/D=` 侧不带（NSIS 语义）。
/// 校验口径复用 MSI 通道的注入防护闸——**hanxi 未在此校验（路径同为引擎自生成），
/// 百工新增**：NSIS 走的是**完全不经引号化的原始命令行**，解释面比 argv 更宽，
/// 同一道闸必须同样立上（含 `"` 的安装包路径可直接把 `/D=` 之外的-token 拼歪）。
pub fn install_command_line(installer: &Path, target: &Path) -> Result<String> {
    let installer = inert(LABEL_INSTALLER, installer)?;
    let target = inert(LABEL_TARGET, target)?;
    Ok(format!(
        "\"{installer}\" {SILENT_FLAG} {DIR_PREFIX}{target}"
    ))
}

/// 退出码语义分族（判据：hanxi `decodeInstallerExit`；文案里的产品名做引擎化泛化，
/// 分族与指引逐条对齐）。
///
/// NSIS 契约：0 = 成功；非零码分两族且处置完全不同，不可并成一句猜测——
/// 小的正数是 Win32 错误码；`>= 0xC0000000` 是 NTSTATUS 异常（进程被系统异常终止）。
pub fn decode_exit(code: Option<u32>) -> String {
    match code {
        None => "取不到退出码（进程未能正常结束或句柄已失）：先确认安装器是否仍在运行，再重试安装".to_string(),
        Some(0) => "安装器返回 0（成功）：此分支不应当作失败上报".to_string(),
        // ERROR_CANCELLED：UAC 提示点了「否」
        Some(1223) => "提权请求被取消：重试安装并在 UAC 弹窗中点击\"是\"".to_string(),
        // ERROR_ACCESS_DENIED
        Some(5) => "拒绝访问：目标目录或注册表键被权限/安全策略拦截，请检查安全软件与目录权限后重试".to_string(),
        // 0xC0000005 访问违例
        Some(0xC000_0005) => "安装器进程崩溃（0xC0000005 访问违例），并非文件占用：安装包已通过 sha256 校验，而该类安装器未数字签名，最典型诱因是杀毒软件注入扫描干扰——暂时关闭实时防护或添加信任后重试；托管目录可能已写入一半，直接重新安装即可（NSIS 覆盖重装）".to_string(),
        Some(c) if c >= 0xC000_0000 => format!(
            "安装器进程被系统异常终止（NTSTATUS {c:#010X}），属崩溃而非安装逻辑失败：先重试一次，持续复现请排查安全软件注入"
        ),
        Some(_) => "安装中止（NSIS 非零返回）：最常见是正在运行的实例锁住目标文件，请先退出全部该应用再重试".to_string(),
    }
}

/// 卸载表条目（卫兵消费的**全部**字段；`UninstallString` 等刻意不读）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UninstallEntry {
    /// 卸载表子键名（recordly 场景是派生自 appId 的 GUID）。
    pub subkey: String,
    /// `DisplayName` 原值（未折叠大小写，供诊断）。
    pub display_name: String,
    /// `InstallLocation` 规整后的目录（[`normalize_install_location`] 返 None 时此字段为 None）。
    pub install_location: Option<PathBuf>,
}

/// 卫兵命中证据。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForeignInstall {
    /// 外部安装的实装目录（真实存在且不在托管目录内）。
    pub location: PathBuf,
    /// 命中的卸载表子键（**hanxi 未回传，百工新增**：只作诊断/日志，不参与判定）。
    pub subkey: String,
}

/// 一次卫兵扫描的完整结果。
#[derive(Debug)]
pub struct GuardReport {
    /// 命中的外部安装（None = 无外部安装，或注册表不可读按放行处理）。
    pub foreign: Option<ForeignInstall>,
    /// 根键是否可读（false ⇒ `failure` 必为 Some，判定按「无」放行）。
    pub readable: bool,
    /// 扫描到的卸载表子键数（诊断量）。
    pub scanned: usize,
    /// 注册表不可读的具体形状（hanxi 把它吞掉；百工在报告里显式化，便于「卫兵到底看没看」的可观测性）。
    pub failure: Option<NsisError>,
}

/// **卫兵只读口**（hanxi 口径）：命中外部安装返 `Some`，其余一律 `None`——
/// 包括注册表不可读（判据：hanxi `foreignInstallLocation` 的「读失败一律按无外部安装放行」）。
/// 永不返回 Err。
pub fn foreign_install_location(display: &str, managed_dir: &Path) -> Option<ForeignInstall> {
    guard_scan(display, managed_dir).foreign
}

/// 同 [`foreign_install_location`]，但把「注册表不可读」与「确实没有外部安装」分开返回：
/// `Err` = 根键/枚举不可读（调用方若采 hanxi 口径应忽略并放行）。
pub fn foreign_install_location_checked(
    display: &str,
    managed_dir: &Path,
) -> Result<Option<ForeignInstall>> {
    let report = guard_scan(display, managed_dir);
    match report.failure {
        Some(e) => Err(e),
        None => Ok(report.foreign),
    }
}

/// 卫兵扫描 + 诊断明细（只读；`readable=false` 时 `foreign` 必为 None）。
///
/// = 「读表」+ [`guard_report`]。判定内核拆成纯函数层的理由：真注册表里造不出
/// 「同名装在别处」的条目，而那条判据正是要防的事故形状，所以判定必须能拿造出来的
/// 条目清单离线验（bg-app 装配根的卫兵闸即走这条路）。
pub fn guard_scan(display: &str, managed_dir: &Path) -> GuardReport {
    guard_report(uninstall_entries(), display, managed_dir)
}

/// 把「读表结果」折成卫兵报告：读失败按 hanxi 口径放行成「无外部安装」
/// （`readable=false` + `failure` 留证据），读成功才交判定内核。
///
/// 折报告这件事只在这里做一次：装配根自己拼就等于把「读不到算不算外部安装」这条判据
/// 抄第二遍（档案 #2），注入假表时也就绕过了真口径。
pub fn guard_report(
    read: Result<Vec<UninstallEntry>>,
    display: &str,
    managed_dir: &Path,
) -> GuardReport {
    match read {
        Err(e) => GuardReport {
            foreign: None,
            readable: false,
            scanned: 0,
            failure: Some(e),
        },
        Ok(entries) => GuardReport {
            foreign: guard_scan_entries(display, managed_dir, &entries),
            readable: true,
            scanned: entries.len(),
            failure: None,
        },
    }
}

/// **卫兵判定内核**（纯函数、零副作用）：条目清单里有没有「同名的外部安装」。
///
/// 逐条判据照 hanxi `foreignInstallLocation`，顺序不可换：
/// ① `DisplayName` 等值（trim + 大小写不敏感）不匹配 ⇒ 跳过；
/// ② 没有 `InstallLocation` ⇒ 跳过（hanxi 同款 `continue`）；
/// ③ 位置指向已消失的目录 ⇒ 跳过（陈旧残留项不构成「外部安装」证据）；
/// ④ 位置在托管目录**之内** ⇒ 跳过（自家覆盖升级路径，不是外部安装）；
/// 四条都过了才算命中，返第一条命中的证据（同名多条时以枚举序为准，与 hanxi 一致）。
pub fn guard_scan_entries(
    display: &str,
    managed_dir: &Path,
    entries: &[UninstallEntry],
) -> Option<ForeignInstall> {
    for entry in entries {
        if !display_name_matches(&entry.display_name, display) {
            continue;
        }
        let Some(loc) = entry.install_location.clone() else {
            continue;
        };
        if loc.as_os_str().is_empty() {
            continue;
        }
        // 注册表残留指向已消失目录：无害陈旧项，不构成「外部安装」证据。
        if !loc.is_dir() {
            continue;
        }
        // 自家托管目录内的安装 = NSIS 正常覆盖升级路径。
        if is_under_dir(&loc, managed_dir) {
            continue;
        }
        return Some(ForeignInstall {
            location: loc,
            subkey: entry.subkey.clone(),
        });
    }
    None
}

/// `DisplayName` 等值匹配：**先 trim 再大小写不敏感全等**（判据：hanxi
/// `strings.EqualFold(strings.TrimSpace(display), "Recordly")`）。
pub fn display_name_matches(raw: &str, want: &str) -> bool {
    raw.trim().to_lowercase() == want.to_lowercase()
}

/// `InstallLocation` 规整：**先去首尾引号、再 trim 空白**，顺序照抄 hanxi
/// `strings.TrimSpace(strings.Trim(loc, "\""))`（**hanxi 就是这个顺序**：值以空格开头时
/// 引号会留在串里，随后 stat 失败被当陈旧项跳过——不自行加严，只记差异）。
/// 结果全空 ⇒ None。
pub fn normalize_install_location(raw: &str) -> Option<PathBuf> {
    let s = raw.trim_matches('"');
    let s = s.trim();
    if s.is_empty() {
        None
    } else {
        Some(PathBuf::from(s))
    }
}

/// 目录包含判定（判据：hanxi `recordly/version/manager.go` 的 `isUnderDir`：
/// `filepath.Rel` 后 `rel != ".." && !starts_with("../") && rel != "."`——
/// **同一目录不算「之下」**）。
///
/// **hanxi 逐字大小写敏感（`filepath.Rel` 不折叠大小写），百工新增大小写不敏感**：
/// 注册表写入的 `InstallLocation` 大小写可能与引擎拼出的托管目录不一致，
/// 折叠后自家托管目录不会被误判成「外部安装」（方向安全：Windows 路径本就大小写不敏感，
/// 折叠不会漏判真外部安装）。不同卷/不同 UNC 主机名 → 前缀不同 → 不算包含。
pub fn is_under_dir(path: &Path, parent: &Path) -> bool {
    let Some(pc) = folded_components(parent) else {
        return false;
    };
    let Some(tc) = folded_components(path) else {
        return false;
    };
    if pc.is_empty() || tc.len() <= pc.len() {
        return false;
    }
    tc.starts_with(&pc[..])
}

/// 词法归一 + 大小写折叠的组件序列（判据：hanxi `isUnderDir` 靠 `filepath.Rel`
/// 内置的 `Clean` 折叠 `.` / `..`；百工复刻同款，否则
/// `<托管>\..\..\Users\me\Recordly` 这种带 `..` 的注册表值会被误判成「在托管目录内」而放行）。
/// 相对路径 / 根之上的多余 `..` ⇒ None（无从判定包含关系，按「不算自家」处理）。
fn folded_components(p: &Path) -> Option<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for c in p.components() {
        match c {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => match out.last().map(|s| s.as_str()) {
                // 已经退到列表外：保留 `..` 让上层判 None（根之上的形状）。
                Some("..") | None => out.push("..".to_string()),
                _ => {
                    out.pop();
                }
            },
            other => out.push(other.as_os_str().to_string_lossy().to_lowercase()),
        }
    }
    // 至少要有「盘符/UNC 前缀 + 根」两段才当绝对基准用（"" 与相对路径一律 None）。
    if out.len() < 2 || out.iter().any(|s| s == "..") {
        return None;
    }
    Some(out)
}

// ---------- 卸载防呆（纯函数，零副作用） ----------

/// 拆 semver：`"v1.3.5-beta.2"` → 数值核心 `[1,3,5]` + 预发布串 `"beta.2"`。
///
/// 判据：hanxi `recordly/version/semver.go` 的 `splitSemver`——trim 空白、去单个 `v` 前缀、
/// 第一个 `-` 之后为预发布、剩余必须**恰好三段**且逐段可解析为非负整数，否则返 None。
/// 差异如实记：hanxi 用 `strconv.Atoi`（接受前导 `+`），百工同样放行 `+`，
/// 负号一律不可解析（与 hanxi 的 `n < 0` 判负等价）。
pub fn split_semver(v: &str) -> Option<([u64; 3], String)> {
    let s = v.trim().strip_prefix('v').unwrap_or(v.trim());
    let (core, pre) = match s.find('-') {
        Some(i) => (&s[..i], s[i + 1..].to_string()),
        None => (s, String::new()),
    };
    let parts: Vec<&str> = core.split('.').collect();
    if parts.len() != 3 {
        return None;
    }
    let mut out = [0u64; 3];
    for (i, p) in parts.iter().enumerate() {
        let digits = p.strip_prefix('+').unwrap_or(p);
        match digits.parse::<u64>() {
            Ok(n) => out[i] = n,
            Err(_) => return None,
        }
    }
    Some((out, pre))
}

/// 数值核心比较（判据：hanxi `CompareCore`——任一侧不可解析则退化为**原始串逐字节比较**，
/// 于是 `imported-<sha12>` 这类目录令牌靠「完全相同」才互认）。
pub fn compare_core(a: &str, b: &str) -> Ordering {
    let (na, nb) = match (split_semver(a), split_semver(b)) {
        (Some((na, _)), Some((nb, _))) => (na, nb),
        // 任一侧不是三段数值核心：退化为原始串逐字节比较（hanxi `strings.Compare`）。
        _ => return a.as_bytes().cmp(b.as_bytes()),
    };
    for i in 0..3 {
        match na[i].cmp(&nb[i]) {
            Ordering::Equal => continue,
            other => return other,
        }
    }
    Ordering::Equal
}

/// **卸载防呆**：请求卸载的版本与实装版本是否可放行。
///
/// 判据：hanxi `recordly/version/manager.go` 的 `Remove`——`version != ""` 且
/// `CompareCore(actual, version) != 0` 即**拒删**；传空 = 接受任何版本。
///
/// 它防的是什么：托管是**单目录单版本**，删的就是那一份固定目录。不做这层核对，
/// 调用方随便传一个不匹配的版本号就能绕过 service 层的「运行中禁删」保护
/// （保护按参数比对、删除按实际目录执行），把**正在运行的安装连锅端掉**。
/// 空串放行是 hanxi 明示的契约（「传空 = 接受任何版本」），不是漏洞面。
pub fn version_matches_or_accepts_empty(requested: &str, installed: &str) -> bool {
    // 判据口径：hanxi 用字面 `version != ""`，纯空白串不算空（照样走核对）。
    if requested.is_empty() {
        return true;
    }
    compare_core(installed, requested) == Ordering::Equal
}

// ---------- 执行口（真机才跑；测试一律走参数构造口） ----------

/// 一次静默安装的**执行计划**（纯构造 + 只读 stat，零副作用、零进程）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallPlan {
    /// 交给 `CreateProcessW(lpCommandLine)` 的原始命令行（`/D=` 末位、路径免引号）。
    pub command_line: String,
    /// `lpCurrentDirectory`：安装包所在目录（判据：hanxi `cmd.Dir = filepath.Dir(installer)`）。
    pub working_dir: PathBuf,
    /// 安装包绝对路径。
    pub installer: PathBuf,
    /// `/D=` 指向的目标目录（原样，未规范化）。
    pub target: PathBuf,
}

/// **计划口**：参数过闸 + 安装包存在性检查，产出 [`InstallPlan`]。
/// [`run_silent`] 只做「取计划 → 起进程 → 等退出」，所有可在离线断言的形状都在这里。
pub fn install_plan(installer: &Path, target: &Path) -> Result<InstallPlan> {
    let command_line = install_command_line(installer, target)?;
    if !installer.is_file() {
        return Err(NsisError::NotFound {
            label: LABEL_INSTALLER,
            path: installer.to_path_buf(),
        });
    }
    let working_dir = installer
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .to_path_buf();
    Ok(InstallPlan {
        command_line,
        working_dir,
        installer: installer.to_path_buf(),
        target: target.to_path_buf(),
    })
}

/// 真执行口：**默认不参与测试**（本仓 `cargo test` 全链零执行，见 [`install_plan`]）。
///
/// 形状逐字对齐 hanxi `runInstallerSilent`：原始命令行 + `cmd.Dir` = 安装包所在目录 +
/// 15 分钟预算到点真杀进程（`CREATE_NO_WINDOW` + `SW_HIDE` 双旗按本 crate 口径附加）。
/// **只能真机验**：真跑安装器会写 HKCU、建快捷方式、落程序目录，越出本任务的红线。
#[cfg(windows)]
pub fn run_silent(installer: &Path, target: &Path) -> Result<()> {
    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::System::Threading::{
        CreateProcessW, PROCESS_CREATION_FLAGS, PROCESS_INFORMATION, STARTUPINFOW,
        STARTUPINFOW_FLAGS,
    };
    use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;

    let plan = install_plan(installer, target)?;
    let mut cmd_w = crate::utf16(&plan.command_line);
    let dir_w = crate::utf16(&plan.working_dir.to_string_lossy());

    let mut si = STARTUPINFOW {
        cb: std::mem::size_of::<STARTUPINFOW>() as u32,
        ..Default::default()
    };
    // SW_HIDE 双旗口径同 `process::spawn`（单设一侧仍闪黑框）。
    si.dwFlags = STARTUPINFOW_FLAGS(STARTF_USESHOWWINDOW);
    si.wShowWindow = SW_HIDE.0 as u16;
    let mut pi = PROCESS_INFORMATION::default();
    unsafe {
        CreateProcessW(
            PCWSTR::null(),
            Some(PWSTR(cmd_w.as_mut_ptr())),
            None,
            None,
            false, // 不继承父句柄（安装器不需要本进程任何句柄）
            PROCESS_CREATION_FLAGS(CREATE_NO_WINDOW),
            None,
            PCWSTR(dir_w.as_ptr()),
            &si,
            &mut pi,
        )
        .map_err(|e| NsisError::Win32 {
            api: "CreateProcessW",
            code: e.code().0 as u32,
        })?;
    }
    let process = crate::OwnedHandle::from_raw(pi.hProcess.0 as isize);
    unsafe {
        // 主线程句柄本模块不用（不进 JobObject、不挂起），立即还掉。
        let _ = windows::Win32::Foundation::CloseHandle(pi.hThread);
    }
    let budget_ms = INSTALL_TIMEOUT.as_millis().min(u32::MAX as u128) as u32;
    match crate::process::wait_exit(&process, budget_ms) {
        Ok(Some(0)) => Ok(()),
        Ok(Some(code)) => Err(NsisError::Exit { code: Some(code) }),
        // 没等到 = 预算耗尽，真杀（判据：hanxi 的 CommandContext 兜底杀）。
        Ok(None) => {
            let terminated = crate::process::terminate(&process, 1).is_ok();
            Err(NsisError::Timeout {
                budget: INSTALL_TIMEOUT,
                terminated,
            })
        }
        Err(e) => Err(NsisError::Kernel(e)),
    }
}

/// 非 Windows 无 NSIS 安装器可跑，也无 HKCU 卸载表。
#[cfg(not(windows))]
pub fn run_silent(_installer: &Path, _target: &Path) -> Result<()> {
    Err(NsisError::Unsupported)
}

/// 从 HKCU 卸载表读**全部**子键的两字段（只读，零写入）。
///
/// `Err` 只在根键打不开或枚举失败时返回（卫兵口径下会被吞成「无外部安装」）；
/// 单个子键打不开 / 字段缺失 / 类型不对 = 跳过该子键（判据：hanxi 循环里的 `continue`）。
#[cfg(windows)]
pub fn uninstall_entries() -> Result<Vec<UninstallEntry>> {
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
    };

    let root_w = crate::utf16(UNINSTALL_SUBKEY);
    let mut hkey = HKEY::default();
    let err = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(root_w.as_ptr()),
            None,
            KEY_READ,
            &mut hkey,
        )
    };
    if err.is_err() {
        return Err(NsisError::Registry {
            api: "RegOpenKeyExW",
            code: err.0,
        });
    }
    let subkeys = unsafe { enum_sub_keys(hkey) };
    unsafe {
        let _ = RegCloseKey(hkey);
    }
    let subkeys = subkeys?;
    let mut out = Vec::with_capacity(subkeys.len());
    for name in subkeys {
        let path = format!("{UNINSTALL_SUBKEY}\\{name}");
        let path_w = crate::utf16(&path);
        let display = read_string(PCWSTR(path_w.as_ptr()), VALUE_DISPLAY_NAME);
        // DisplayName 读不到/类型不对 = 该条目无从判定，跳过（hanxi 同款 continue）。
        let Ok(Some(display)) = display else {
            continue;
        };
        let location = match read_string(PCWSTR(path_w.as_ptr()), VALUE_INSTALL_LOCATION) {
            Ok(Some(raw)) => normalize_install_location(&raw),
            // 字段缺失/不可读 = 无 InstallLocation（hanxi：lcErr != nil → continue）。
            _ => None,
        };
        out.push(UninstallEntry {
            subkey: name,
            display_name: display,
            install_location: location,
        });
    }
    Ok(out)
}

/// 枚举直接子键名（调用方已持有打开的键；本函数不负责关闭）。
#[cfg(windows)]
unsafe fn enum_sub_keys(hkey: windows::Win32::System::Registry::HKEY) -> Result<Vec<String>> {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::{ERROR_MORE_DATA, ERROR_NO_MORE_ITEMS};
    use windows::Win32::System::Registry::RegEnumKeyExW;

    // 子键名常规上限 255 字符（不含 NUL），但注册表允许更长名字；ERROR_MORE_DATA 时
    // 扩缓冲重试（**hanxi 未实现，百工新增**：Go x/sys 的 ReadSubKeyNames(-1) 自带
    // 扩缓冲，不补这一段会让整轮扫描因一个畸形长名而失败、卫兵静默变成「无外部安装」）。
    let mut buf = vec![0u16; 256];
    let mut names = Vec::new();
    let mut index = 0u32;
    loop {
        let mut len = buf.len() as u32;
        let err = unsafe {
            RegEnumKeyExW(
                hkey,
                index,
                Some(PWSTR(buf.as_mut_ptr())),
                &mut len,
                None,
                None,
                None,
                None,
            )
        };
        if err == ERROR_NO_MORE_ITEMS {
            return Ok(names);
        }
        if err == ERROR_MORE_DATA && buf.len() < 16 * 1024 {
            buf.resize(buf.len() * 2, 0);
            continue;
        }
        if err.is_err() {
            return Err(NsisError::Registry {
                api: "RegEnumKeyExW",
                code: err.0,
            });
        }
        let n = (len as usize).min(buf.len());
        names.push(String::from_utf16_lossy(&buf[..n]));
        index += 1;
    }
}

/// 读一个 REG_SZ / REG_EXPAND_SZ 值。`Ok(None)` = 键或值不存在（语义上的「没写」，非故障）。
///
/// 与 hanxi 的差异如实记：hanxi 用 `x/sys/registry` 的 `GetStringValue`
/// （**不展开** REG_EXPAND_SZ）；百工用 `RegGetValueW` 且允许 REG_EXPAND_SZ，
/// 默认会展开环境变量——展开后才是真实落位目录，卫兵的「目录是否存在」判定因此更准。
#[cfg(windows)]
fn read_string(subkey: windows::core::PCWSTR, value: &str) -> Result<Option<String>> {
    use std::ptr::addr_of_mut;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND};
    use windows::Win32::System::Registry::{
        RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ,
    };

    let value_w = crate::utf16(value);
    let flags = RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ;
    let mut size = 0u32;
    let err = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey,
            PCWSTR(value_w.as_ptr()),
            flags,
            None,
            None,
            Some(addr_of_mut!(size)),
        )
    };
    if err == ERROR_FILE_NOT_FOUND || err == ERROR_PATH_NOT_FOUND {
        return Ok(None);
    }
    if err.is_err() {
        return Err(NsisError::Registry {
            api: "RegGetValueW",
            code: err.0,
        });
    }
    if size == 0 {
        // 长度 0 的值 = 语义上的「没写」，不是故障（不拿 code=0 冒充失败码）。
        return Ok(None);
    }
    let units = (size as usize) / std::mem::size_of::<u16>();
    let mut buf = vec![0u16; units];
    let mut actual = size;
    let err = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey,
            PCWSTR(value_w.as_ptr()),
            flags,
            None,
            Some(buf.as_mut_ptr() as *mut core::ffi::c_void),
            Some(addr_of_mut!(actual)),
        )
    };
    if err == ERROR_FILE_NOT_FOUND || err == ERROR_PATH_NOT_FOUND {
        return Ok(None);
    }
    if err.is_err() {
        return Err(NsisError::Registry {
            api: "RegGetValueW",
            code: err.0,
        });
    }
    let n = ((actual as usize) / std::mem::size_of::<u16>()).min(buf.len());
    // REG_* 以 NUL 结尾，按 NUL 截断（多个 NUL 也只取第一段）。
    let end = buf[..n].iter().position(|&c| c == 0).unwrap_or(n);
    Ok(Some(String::from_utf16_lossy(&buf[..end])))
}

/// 非 Windows 无 HKCU 卸载表：如实「环境不支持」（卫兵口据此放行成「无外部安装」）。
#[cfg(not(windows))]
pub fn uninstall_entries() -> Result<Vec<UninstallEntry>> {
    Err(NsisError::Unsupported)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::msiexec::PathRejection;

    fn reason_of(err: &NsisError) -> Option<PathRejection> {
        let NsisError::InvalidPath { detail, .. } = err else {
            return None;
        };
        [
            PathRejection::Empty,
            PathRejection::NotAbsolute,
            PathRejection::QuoteOrControlChar,
        ]
        .into_iter()
        .find(|r| r.detail() == *detail)
    }

    // ---------- 原始命令行：与 hanxi SysProcAttr.CmdLine 逐字对比 ----------

    #[test]
    fn raw_command_line_matches_hanxi_literal_shape() {
        // hanxi runInstallerSilent 的组串原文：
        //     CmdLine: `"` + installer + `" /S /D=` + targetDir
        // 下面按同一表达式拼接，逐字节比对百工构造口。
        for (installer, target) in [
            (
                r"C:\bg\recordly\recordly-windows-x64.exe",
                r"C:\bg\versions\recordly",
            ),
            (
                r"C:\Users\Some User\Downloads\recordly windows x64.exe",
                r"D:\Program Files\Recordly 录屏",
            ),
            (
                r"E:\System\桌面\工具\百工\安装包\recordly-windows-x64.exe",
                r"E:\System\桌面\工具\百工\版本\recordly",
            ),
        ] {
            let want = format!("\"{installer}\" /S /D={target}");
            let got = install_command_line(Path::new(installer), Path::new(target))
                .expect("绝对路径必须过闸");
            assert_eq!(got, want, "命令行必须与 hanxi 组串逐字一致");
        }
    }

    #[test]
    fn raw_command_line_keeps_dir_last_and_unquoted() {
        let target = r"D:\Program Files\Recordly 录屏";
        let got = install_command_line(
            Path::new(r"C:\a b\recordly-windows-x64.exe"),
            Path::new(target),
        )
        .unwrap();
        // 硬约束 1：`/D=` 恒为末参数。
        assert!(got.ends_with(&format!("{DIR_PREFIX}{target}")), "{got}");
        assert_eq!(
            got.find(DIR_PREFIX),
            got.rfind(DIR_PREFIX),
            "/D= 只出现一次且在末尾"
        );
        // 硬约束 2：`/D=` 之后不得有任何引号（引号会被 NSIS 算进目录名）。
        let after = &got[got.find(DIR_PREFIX).unwrap()..];
        assert!(!after.contains('"'), "/D= 段带引号会污染目录名: {after}");
        // 安装包侧必须带引号（含空格路径的 CreateProcessW 解析需求）。
        assert!(got.starts_with('"'), "installer 段必须整体加引号: {got}");
        assert!(
            got.contains(&format!("{SILENT_FLAG} ")),
            "静默旗标须在 /D= 之前: {got}"
        );
    }

    #[test]
    fn install_args_shape() {
        let args = install_args(Path::new(r"D:\Program Files\Recordly")).unwrap();
        assert_eq!(
            args,
            vec![
                "/S".to_string(),
                r"/D=D:\Program Files\Recordly".to_string()
            ]
        );
        assert!(args.last().unwrap().starts_with(DIR_PREFIX), "/D= 必须末位");
        // 尾分隔符形状：NSIS 取「/D= 之后整段」，尾反斜杠原样交安装器（百工不擅自裁）。
        let args = install_args(Path::new(r"D:\Program Files\Recordly\")).unwrap();
        assert_eq!(args[1], r"/D=D:\Program Files\Recordly\");
    }

    #[test]
    fn long_path_survives_command_line() {
        let installer_s = format!(r"C:\bg\{}\setup.exe", "深目录\\".repeat(100));
        let target_s = format!(r"D:\bg\{}", "版本\\".repeat(100));
        assert!(installer_s.chars().count() > 260);
        let got = install_command_line(Path::new(&installer_s), Path::new(&target_s)).unwrap();
        assert_eq!(got, format!("\"{installer_s}\" /S /D={target_s}"));
    }

    #[test]
    fn injection_surface_rejected_for_both_args() {
        let quoted = format!(r"C:\bad{}x.exe", '"');
        let cr = format!(r"C:\bad{}x.exe", '\r');
        let lf = format!(r"C:\install\x.msi{}y", '\n');
        let tab = format!(r"C:\bad{}x.exe", '\t');
        let nul = format!(r"C:\bad{}x.exe", '\0');
        let good_installer = r"C:\bg\recordly-windows-x64.exe";
        let good_target = r"C:\bg\versions\recordly";
        let bad: &[(&str, PathRejection)] = &[
            ("", PathRejection::Empty),
            ("   ", PathRejection::Empty),
            ("recordly-windows-x64.exe", PathRejection::NotAbsolute),
            (r".\setup.exe", PathRejection::NotAbsolute),
            ("D:x.exe", PathRejection::NotAbsolute),
            (&quoted, PathRejection::QuoteOrControlChar),
            (&cr, PathRejection::QuoteOrControlChar),
            (&lf, PathRejection::QuoteOrControlChar),
            (&tab, PathRejection::QuoteOrControlChar),
            (&nul, PathRejection::QuoteOrControlChar),
        ];
        for (raw, want) in bad {
            // 安装包侧
            let err = install_command_line(Path::new(raw), Path::new(good_target))
                .expect_err(&format!("安装包 {raw:?} 必须拒"));
            assert_eq!(reason_of(&err), Some(*want), "安装包 {raw:?}: {err}");
            assert!(
                matches!(&err, NsisError::InvalidPath { label, .. } if *label == LABEL_INSTALLER),
                "标签要指得出安装包: {err}"
            );
            // 目标目录侧
            let err = install_args(Path::new(raw)).expect_err(&format!("目标 {raw:?} 必须拒"));
            assert_eq!(reason_of(&err), Some(*want), "目标 {raw:?}: {err}");
            assert!(
                matches!(&err, NsisError::InvalidPath { label, .. } if *label == LABEL_TARGET),
                "标签要指得出安装目录: {err}"
            );
            // 好安装包 + 脏目标：报错必须指向目标而不是安装包（两参数各自过闸）。
            let err = install_command_line(Path::new(good_installer), Path::new(raw))
                .expect_err("脏目标必须拒");
            assert!(
                matches!(&err, NsisError::InvalidPath { label, .. } if *label == LABEL_TARGET),
                "标签归属错了: {err}"
            );
        }
    }

    // ---------- 计划口（执行口的全部前置形状） ----------

    #[test]
    fn install_plan_needs_a_real_installer() {
        // 不存在/不可执行的安装包形状：只读 stat，零进程。
        let err = install_plan(
            Path::new(r"C:\bg\definitely\absent-setup.exe"),
            Path::new(r"C:\bg\versions\recordly"),
        )
        .expect_err("缺安装包必须拒");
        assert!(
            matches!(&err, NsisError::NotFound { label, .. } if *label == LABEL_INSTALLER),
            "实际: {err}"
        );
        let err = install_plan(
            Path::new(r"C:\Windows"),
            Path::new(r"C:\bg\versions\recordly"),
        )
        .expect_err("目录不是安装包");
        assert!(matches!(&err, NsisError::NotFound { .. }), "实际: {err}");
    }

    // ---------- 注册表卫兵（只读；读失败/无键 = 「无外部安装」） ----------

    #[test]
    fn guard_never_errored_and_never_blocks_on_absent_key() {
        // 卫兵口永不 Err（判据：hanxi「读失败一律按无外部安装放行」）。
        // 不存在的应用名 ⇒ 恒 None，即便本机 Uninstall 键里有成百条目。
        let managed = Path::new(r"C:\does\not\exist\versions");
        assert_eq!(
            foreign_install_location("百工不存在的安装名 \u{1}", managed),
            None,
            "无匹配项必须判「无外部安装」"
        );
        // 托管面尚未建立（空串 / 不存在的目录）时判定必须一致：卫兵只认「确定证据」，
        // 不因托管路径的形状变化而改变结论。
        let a = foreign_install_location(RECORDLY_DISPLAY_NAME, Path::new(""));
        let b = foreign_install_location(
            RECORDLY_DISPLAY_NAME,
            Path::new(r"C:\bg\definitely\not\installed\here"),
        );
        assert_eq!(
            a.as_ref().map(|x| x.location.clone()),
            b.as_ref().map(|x| x.location.clone()),
            "托管目录未建立不应改变判定"
        );
    }

    #[cfg(windows)]
    #[test]
    fn guard_on_real_machine_reports_readability() {
        // 本机 HKCU 卸载表：只读探针，零写入、零残留。
        let report = guard_scan(RECORDLY_DISPLAY_NAME, Path::new(r"C:\bg\versions"));
        if let Some(f) = &report.failure {
            // 不可读也必须如实是「注册表不可读」族（卫兵本体已放行成 None）。
            assert!(
                matches!(f, NsisError::Registry { .. } | NsisError::Unsupported),
                "卫兵失败族越界: {f}"
            );
            assert!(!report.readable);
            assert!(report.foreign.is_none(), "不可读时不得判出外部安装");
            return;
        }
        assert!(report.readable);
        println!(
            "[本机卫兵实测] 卸载表入账条目={}，Recordly 外部安装命中={:?}",
            report.scanned,
            report
                .foreign
                .as_ref()
                .map(|f| (f.subkey.as_str(), f.location.as_path()))
        );
        if let Some(hit) = &report.foreign {
            // 命中形状自证：真目录、不在托管目录内、子键名非空。
            assert!(hit.location.is_dir(), "{:?}", hit.location);
            assert!(!is_under_dir(&hit.location, Path::new(r"C:\bg\versions")));
            assert!(!hit.subkey.is_empty());
        }
        let entries = uninstall_entries().expect("根键可读");
        assert!(
            entries.iter().all(|e| !e.display_name.trim().is_empty()),
            "条目必须有非空 DisplayName 才入账"
        );
        assert_eq!(entries.len(), report.scanned, "扫描计数与实际入账条目一致");
    }

    /// 判定内核的四种「不算外部安装」与唯一一种「算」——顺序判据必须逐条钉住。
    ///
    /// 这一层拆出来就是为了能离线造条目:真注册表里没法安全地写出一个
    /// 「Recordly 装在托管根之外」的键,而那正是拒装红线要防的形状。
    #[test]
    fn guard_scan_entries_requires_a_live_location_outside_the_managed_dir() {
        let root = std::env::temp_dir().join(format!("bgnsis_guard_{}", std::process::id()));
        let managed = root.join("versions").join("recordly");
        let own = managed.join("1.3.5").join("Recordly");
        let foreign = root.join("Users").join("me").join("Recordly");
        let gone = root.join("Users").join("me").join("Gone");
        for dir in [&managed, &own, &foreign] {
            std::fs::create_dir_all(dir).unwrap();
        }
        let entry = |subkey: &str, display: &str, loc: Option<&Path>| UninstallEntry {
            subkey: subkey.into(),
            display_name: display.into(),
            install_location: loc.map(PathBuf::from),
        };

        // ① 同名 + 真实存在 + 在托管根之外 ⇒ 唯一该拦的形状
        let hit = guard_scan_entries(
            RECORDLY_DISPLAY_NAME,
            &managed,
            &[entry("FOREIGN", "Recordly", Some(&foreign))],
        )
        .expect("外部真实安装必须命中");
        assert_eq!(hit.location, foreign);
        assert_eq!(hit.subkey, "FOREIGN");

        // ② 大小写与首尾空白不影响等值判定(hanxi EqualFold(TrimSpace(..)))
        assert!(guard_scan_entries(
            RECORDLY_DISPLAY_NAME,
            &managed,
            &[entry("CI", "  ReCoRdLy ", Some(&foreign))],
        )
        .is_some());

        // ③ 自家托管目录之内 = 覆盖升级路径,放行
        assert_eq!(
            guard_scan_entries(
                RECORDLY_DISPLAY_NAME,
                &managed,
                &[entry("OWN", "Recordly", Some(&own))],
            ),
            None,
            "托管根之内的安装不是外部安装"
        );

        // ④ 指向已消失目录的残留项 = 陈旧无害数据,放行(这条若判反,卸过载的机器就装不上了)
        assert_eq!(
            guard_scan_entries(
                RECORDLY_DISPLAY_NAME,
                &managed,
                &[entry("STALE", "Recordly", Some(&gone))],
            ),
            None,
            "目录不在场就不算确定证据"
        );

        // ⑤ 没有 InstallLocation / 名字不符 / 空表 ⇒ 一律放行
        assert_eq!(
            guard_scan_entries(
                RECORDLY_DISPLAY_NAME,
                &managed,
                &[
                    entry("NOLOC", "Recordly", None),
                    entry("OTHER", "Recordly Pro", Some(&foreign)),
                ],
            ),
            None
        );
        assert_eq!(
            guard_scan_entries(RECORDLY_DISPLAY_NAME, &managed, &[]),
            None
        );

        // 多条同名外部安装 ⇒ 取枚举序第一条(与 hanxi「命中即 return」一致)
        let second = root.join("Other").join("Recordly");
        std::fs::create_dir_all(&second).unwrap();
        let both = guard_scan_entries(
            RECORDLY_DISPLAY_NAME,
            &managed,
            &[
                entry("A", "Recordly", Some(&foreign)),
                entry("B", "Recordly", Some(&second)),
            ],
        )
        .unwrap();
        assert_eq!(both.subkey, "A");

        let _ = std::fs::remove_dir_all(&root);
    }

    /// 「读表失败」必须折成放行 + 留证据,而不是折成命中,也不是折成"没扫过"。
    #[test]
    fn guard_report_folds_an_unreadable_registry_into_a_pass_with_evidence() {
        let managed = std::env::temp_dir().join(format!("bgnsis_rep_{}", std::process::id()));
        let report = guard_report(
            Err(NsisError::Registry {
                api: "RegOpenKeyExW",
                code: 2,
            }),
            RECORDLY_DISPLAY_NAME,
            &managed,
        );
        assert!(!report.readable, "不可读要如实标不可读");
        assert!(report.foreign.is_none(), "不可读时不得判出外部安装");
        assert_eq!(report.scanned, 0);
        assert!(
            matches!(report.failure, Some(NsisError::Registry { .. })),
            "失败形状要留证据给诊断"
        );

        let clean = guard_report(Ok(Vec::new()), RECORDLY_DISPLAY_NAME, &managed);
        assert!(clean.readable && clean.foreign.is_none() && clean.failure.is_none());
        assert_eq!(clean.scanned, 0);
    }

    #[test]
    fn display_name_matching_is_equalfold_after_trim() {
        // 判据：hanxi strings.EqualFold(strings.TrimSpace(display), "Recordly")。
        for hit in [
            "Recordly",
            "recordly",
            "RECORDLY",
            "ReCoRdLy",
            "  Recordly  ",
            "\trecordly\n",
        ] {
            assert!(display_name_matches(hit, RECORDLY_DISPLAY_NAME), "{hit:?}");
        }
        for miss in [
            "Recordly 2",
            "Recordly Setup",
            "RecordlyX",
            "REcorder",
            "",
            "   ",
            "Recordl",
        ] {
            assert!(
                !display_name_matches(miss, RECORDLY_DISPLAY_NAME),
                "{miss:?}"
            );
        }
    }

    #[test]
    fn install_location_normalization_follows_hanxi_order() {
        // 判据：hanxi strings.TrimSpace(strings.Trim(loc, `"`)) —— **先去引号后去空白**。
        assert_eq!(
            normalize_install_location(r#""D:\Program Files\Recordly""#),
            Some(PathBuf::from(r"D:\Program Files\Recordly"))
        );
        assert_eq!(
            normalize_install_location(r"D:\Program Files\Recordly"),
            Some(PathBuf::from(r"D:\Program Files\Recordly"))
        );
        assert_eq!(normalize_install_location(""), None);
        assert_eq!(normalize_install_location("\"\""), None);
        assert_eq!(normalize_install_location("   "), None);
        assert_eq!(
            normalize_install_location(r"  D:\x  "),
            Some(PathBuf::from(r"D:\x"))
        );
        // hanxi 顺序的已知后果：前置空格时引号留在串里（值首字符不是引号，Trim 不动）。
        // 照抄口径不自行加严——这种形状后续 stat 失败会被当陈旧项跳过。
        assert_eq!(
            normalize_install_location(r#" "D:\x" "#),
            Some(PathBuf::from(r#""D:\x""#))
        );
    }

    #[test]
    fn is_under_dir_matrix() {
        let managed = Path::new(r"C:\bg\versions\recordly");
        assert!(is_under_dir(
            Path::new(r"C:\bg\versions\recordly\app"),
            managed
        ));
        assert!(
            is_under_dir(Path::new(r"C:\BG\Versions\Recordly\app"), managed),
            "百工新增大小写折叠"
        );
        assert!(is_under_dir(
            Path::new(r"C:\bg\versions\recordly\a\b\c"),
            managed
        ));
        // 同一目录不算「之下」（hanxi filepath.Rel 得 "." ⇒ false）。
        assert!(!is_under_dir(managed, managed));
        assert!(
            !is_under_dir(Path::new(r"C:\bg\versions"), managed),
            "父目录不算"
        );
        assert!(
            !is_under_dir(Path::new(r"C:\bg\versions\recordly2\x"), managed),
            "同前缀兄弟目录不算"
        );
        assert!(
            !is_under_dir(Path::new(r"D:\bg\versions\recordly\x"), managed),
            "异卷不算"
        );
        assert!(
            !is_under_dir(Path::new(r"\\nas\share\Recordly"), managed),
            "UNC 不算"
        );
        // 词法 `..` 必须折叠后再判（hanxi filepath.Rel 自带清理）：
        // 否则 C:\bg\versions\recordly\..\..\..\Users\me\Recordly 会被误认为在托管内。
        assert!(!is_under_dir(
            Path::new(r"C:\bg\versions\recordly\..\..\Other\Recordly"),
            managed
        ));
        assert!(is_under_dir(
            Path::new(r"C:\bg\versions\recordly\tmp\..\app"),
            managed
        ));
    }

    // ---------- 卸载防呆 ----------

    #[test]
    fn remove_guard_matrix() {
        // 判据：hanxi `Manager.Remove`——传空 = 接受任何版本；非空且 CompareCore 不符 = 拒删。
        // 这层防的是「调用方传任意版本号绕过 service 层运行中禁删保护，把运行中的安装连锅端」。
        let accepted: &[(&str, &str)] = &[
            ("", ""),
            ("", "1.2.3"),
            ("", "vunknown-20260101"),
            ("1.2.3", "1.2.3"),
            ("v1.2.3", "1.2.3"),
            ("1.2.3-beta.1", "1.2.3"), // 核心互认（hanxi CompareCore 口径）
            ("1.2.3", "1.2.3-beta.4"),
            ("imported-deadbeef1234", "imported-deadbeef1234"),
        ];
        for (req, installed) in accepted {
            assert!(
                version_matches_or_accepts_empty(req, installed),
                "应放行 {req:?} vs {installed:?}"
            );
        }
        let rejected: &[(&str, &str)] = &[
            ("1.2.3", "1.2.4"),
            ("1.9.0", "1.10.0"), // 数值核心，不是字典序
            ("2.0.0", "1.99.99"),
            // 带 `+build` 元数据的串在 hanxi 里同样不可解析（Atoi 不吃后缀），
            // 退化成逐字节比较 ⇒ 与纯核心串不等 ⇒ 拒删。
            ("1.2.3", "v1.2.3+build.9"),
            ("1.2.3", "imported-deadbeef1234"), // 令牌形状不同 ⇒ 拒
            ("imported-deadbeef1234", "1.2.3"),
            ("1.2", "1.2.0"), // 非三段 ⇒ 退化逐字节比较 ⇒ 不等
            (" ", "1.2.3"),   // 纯空白 ≠ 空值（hanxi 判字面 version != ""）
            ("1.2.3", ""),    // 实装版本读不出 ⇒ 不放行
        ];
        for (req, installed) in rejected {
            assert!(
                !version_matches_or_accepts_empty(req, installed),
                "应拒删 {req:?} vs {installed:?}"
            );
        }
    }

    #[test]
    fn split_semver_matches_hanxi_shape() {
        // 判据：hanxi `splitSemver`（trim 空白、去单个 v、首个 - 之后为预发布、恰好三段非负整数）。
        assert_eq!(
            split_semver("v1.3.5-beta.2"),
            Some(([1, 3, 5], "beta.2".to_string()))
        );
        assert_eq!(split_semver(" 1.3.5 "), Some(([1, 3, 5], String::new())));
        assert_eq!(split_semver("vv1.3.5"), None, "只去一个 v 前缀");
        assert_eq!(split_semver("1.2"), None, "不足三段不可解析");
        assert_eq!(split_semver("1.2.3.4"), None, "超过三段不可解析");
        assert_eq!(split_semver("1.2.x"), None);
        assert_eq!(split_semver("1.2.-3"), None, "负数段不可解析");
        assert_eq!(
            split_semver("1.0.0+build"),
            None,
            "hanxi Atoi 不吃 +build 后缀"
        );
        assert_eq!(split_semver(""), None);
        assert_eq!(split_semver("imported-abc123"), None);
        assert_eq!(
            split_semver("+1.2.3"),
            Some(([1, 2, 3], String::new())),
            "strconv.Atoi 吃前导 +"
        );
    }

    #[test]
    fn compare_core_is_numeric_not_lexicographic() {
        use Ordering::*;
        assert_eq!(compare_core("1.10.0", "1.9.0"), Greater, "字典序会判反");
        assert_eq!(compare_core("v1.2.3", "1.2.3-beta.7"), Equal, "核心互认");
        assert_eq!(compare_core("1.2.3", "1.2.4"), Less);
        // 不可解析侧：退化为原始串逐字节比较（hanxi strings.Compare）。
        assert_eq!(compare_core("imported-a", "imported-b"), Less);
        assert_eq!(compare_core("zz", "aa"), Greater);
        assert_eq!(compare_core("1.2", "1.2"), Equal, "同串仍相等");
        // 连字符字典序退化陷阱（recordly 稳定版 vs beta）：靠核心比较互认。
        assert_eq!(compare_core("1.4.0", "1.4.0-beta.1"), Equal);
    }

    // ---------- 退出码分族 ----------

    #[test]
    fn exit_code_families_are_distinct() {
        // 判据：hanxi `decodeInstallerExit` 的分族——UAC 取消 / 拒绝访问 /
        // 0xC0000005 崩溃 / 其它 NTSTATUS / NSIS 非零返回，处置指引各不同。
        assert!(decode_exit(Some(1223)).contains("UAC"), "1223 要指向 UAC");
        assert!(decode_exit(Some(5)).contains("拒绝访问"));
        let crash = decode_exit(Some(0xC000_0005));
        assert!(
            crash.contains("0xC0000005") && crash.contains("崩溃") && crash.contains("覆盖重装")
        );
        let nt = decode_exit(Some(0xC000_00FD));
        assert!(nt.contains("NTSTATUS") && nt.contains("0xC00000FD"), "{nt}");
        let other = decode_exit(Some(1603));
        assert!(
            other.contains("NSIS 非零返回") && other.contains("锁住"),
            "{other}"
        );
        assert!(decode_exit(None).contains("取不到退出码"));
        assert!(decode_exit(Some(0)).contains("成功"));
        // 各族文案必须互不相同（合并成一句猜测就是丢指引）。
        let texts = [1223u32, 5, 0xC000_0005, 0xC000_00FD, 1603]
            .iter()
            .map(|c| decode_exit(Some(*c)))
            .collect::<Vec<_>>();
        for i in 0..texts.len() {
            for j in i + 1..texts.len() {
                assert_ne!(texts[i], texts[j], "退出码 {} 与 {} 的指引不得同文", i, j);
            }
        }
    }
}
