//! MSI **管理映像提取**通道（piclite 形态：`msiexec /a` 只解包、不装机）。
//!
//! **这不是 `/i /qn` 系统安装**：管理提取（administrative install）是纯用户态动作，
//! 免提权、不写注册表、无 ProductCode 概念、无 `/L` 日志参数——hanxi 全仓在 MSI 通道上
//! **零** ProductCode 获取 / 注册表读写 / UAC 处理（取证 `agent://MediaFacts` a1，
//! 判据符号 `piclite/version/manager.go` 的 `buildMSIExtractCmd` / `runMSIAdminInstall`）。
//!
//! 逐字口径来源（hanxi，只读取证）：
//! - argv 恒为定形五元组 `[msiexec.exe, /a, <msi>, /qn, TARGETDIR=<stage>]`，
//!   `exec.Command` 直启不经 shell —— 判据符号 `buildMSIExtractCmd`；
//! - 注入防护闸：两路径均系统生成，拒绝空 / 非绝对 / 含引号控制字符 —— 同上符号；
//! - 执行接缝 `msiExtract = runMSIAdminInstall`（测试注入假实现，不真跑 msiexec）；
//! - 客户端返回后轮询等 payload 落盘（Installer 服务侧落盘与客户端返回理论上有间隙），
//!   预算/间隔判据符号 `extractMSI`（常量 `msiPayloadWaitBudget` / `msiPayloadPollInterval`）；
//! - 递归定位含目标 exe 的目录、大小写不敏感、只取第一个命中 —— 判据符号 `findPayloadDir`。
//!
//! 边界：本模块只做到「组命令 / 跑命令 / 在映像里定位 payload 目录 / 布局自检」。
//! 把 payload 平铺进 `versions/piclite_<ver>/`（hanxi `copyTree`）与模块账
//! `msi-extract.json` 属 bg-artifact Tree / bg-modules 职责，不在 bg-win32。
//!
//! 测试纪律：参数构造口与执行口分离，全部单测**零执行**（假 runner 注入），
//! 绝不在本机调用 msiexec。

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// 安装客户端程序名（argv[0]，由系统 PATH 解析）。
/// 出处：hanxi `piclite/version/manager.go` `buildMSIExtractCmd` 的字面量 `msiexec.exe`。
pub const MSIEXEC_EXE: &str = "msiexec.exe";
/// 管理提取旗标（**不是** `/i`）。
pub const ADMIN_EXTRACT_FLAG: &str = "/a";
/// 全程静默旗标。
pub const QUIET_NO_UI_FLAG: &str = "/qn";
/// TARGETDIR 属性前缀（argv[4] = `TARGETDIR=` + stage，单 token，中间无空格）。
pub const TARGETDIR_PREFIX: &str = "TARGETDIR=";

/// 参数标签（错误文案沿用 hanxi 措辞，便于两仓对账）。
pub const LABEL_MSI: &str = "MSI 缓存路径";
/// 参数标签：管理映像目标目录。
pub const LABEL_TARGETDIR: &str = "TARGETDIR";

/// payload 落盘轮询预算默认值（hanxi `msiPayloadWaitBudget = 10s`）。
pub const DEFAULT_PAYLOAD_WAIT_BUDGET: Duration = Duration::from_secs(10);
/// payload 落盘轮询间隔默认值（hanxi `msiPayloadPollInterval = 200ms`）。
pub const DEFAULT_PAYLOAD_POLL_INTERVAL: Duration = Duration::from_millis(200);

/// CREATE_NO_WINDOW（msiexec.exe 是控制台子系统，不挂此旗会闪黑框）。
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// 注入防护的拒绝原因（判据：hanxi `buildMSIExtractCmd` 的三段检查）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathRejection {
    /// 空串或纯空白。
    Empty,
    /// 非绝对路径（相对路径经不起 argv 解析歧义）。
    NotAbsolute,
    /// 含 `"` 或任意控制字符（`" \r \n \t` 是 hanxi 明写的四项，见下）。
    QuoteOrControlChar,
}

impl PathRejection {
    /// 面向用户的短说明（逐字对齐 hanxi 错误文案里的判定语）。
    pub fn detail(self) -> &'static str {
        match self {
            PathRejection::Empty => "不能为空",
            PathRejection::NotAbsolute => "必须是绝对路径",
            PathRejection::QuoteOrControlChar => "含引号或控制字符",
        }
    }
}

/// payload 布局自检的失败形状（hanxi `extractMSI` 末段：exe 存在、非目录、regular、非空）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutIssue {
    /// 不存在或 stat 失败。
    Missing,
    /// 同名但是目录。
    IsDir,
    /// 零字节。
    Empty,
}

/// MSI 通道的错误分族（对应任务书「参数非法 / 路径不存在 / 子进程失败带退出码 / 环境不支持」）。
#[derive(Debug, thiserror::Error)]
pub enum MsiError {
    /// 参数非法（注入防护闸命中）。
    #[error("{label} {detail}，拒绝进入 msiexec 命令行: {value:?}")]
    InvalidPath {
        label: &'static str,
        detail: &'static str,
        value: String,
    },
    /// 路径不存在（执行前置检查，省一次无谓的子进程）。
    #[error("{label} 不存在: {path:?}")]
    NotFound { label: &'static str, path: PathBuf },
    /// Win32 失败：API 名与错误码原样上抛（与 [`crate::Error::Win32`] 同形）。
    #[error("win32 {api} 失败: code={code:#010X}")]
    Win32 { api: &'static str, code: u32 },
    /// 子进程失败：退出码拿不到就如实 None，绝不编 0。
    #[error("msiexec 管理提取失败: 退出码 {}（输出: {output}）", match .code { Some(c) => format!("{c}"), None => "未知".to_string() })]
    Exit { code: Option<u32>, output: String },
    /// 文件系统面（建 stage 目录、遍历映像）失败。
    #[error("文件系统操作失败: {op}（{message}）")]
    Io { op: &'static str, message: String },
    /// 提取跑完但映像里没有目标 exe（hanxi 文案：`管理提取无效：映像中未找到 %s`）。
    #[error("管理提取无效：映像中未找到 {exe}")]
    PayloadNotFound { exe: String },
    /// 布局无效（hanxi 文案：`MSI 布局无效：缺少可用的 %s`）。
    #[error("MSI 布局无效: {path:?}（{}）", .reason.detail())]
    LayoutInvalid { path: PathBuf, reason: LayoutIssue },
    /// 环境不支持：本通道 Windows 专属。
    #[error("MSI 管理映像提取通道仅支持 Windows")]
    Unsupported,
}

impl LayoutIssue {
    /// 面向用户的短说明。
    pub fn detail(self) -> &'static str {
        match self {
            LayoutIssue::Missing => "缺失或不可 stat",
            LayoutIssue::IsDir => "同名项是目录",
            LayoutIssue::Empty => "长度为 0",
        }
    }
}

pub type Result<T, E = MsiError> = std::result::Result<T, E>;

/// 注入防护闸（判据：hanxi `buildMSIExtractCmd` 的三段检查）。
///
/// hanxi 的三段：① `strings.TrimSpace(p) == ""`；② `!filepath.IsAbs`；
/// ③ `strings.ContainsAny(p, "\"\r\n\t")`。百工在 ③ 上把集合放宽到
/// 「`"` + 全部控制字符」——**hanxi 未实现，百工新增**：`char::is_control()` 覆盖
/// NUL / `\0` 截断与其余 C0/C1 字符，Windows 文件名本就不允许这些形状，
/// 放宽不可能拒掉合法路径，只可能多拦下畸形路径。
///
/// 返回校验通过的字符串（**不做 trim**，与 hanxi 一致：判定用 trim 后的形状，
/// 进命令行的仍是原值，避免悄悄改写调用方路径）。
pub fn check_inert_path(label: &'static str, path: &Path) -> Result<String> {
    check_inert_path_str(label, &path.to_string_lossy())
}

/// 字符串面（供 `Path` 之外的调用方与单测逐字断言）。
pub fn check_inert_path_str(label: &'static str, raw: &str) -> Result<String> {
    if raw.trim().is_empty() {
        return Err(reject(label, PathRejection::Empty, raw));
    }
    if !Path::new(raw).is_absolute() {
        return Err(reject(label, PathRejection::NotAbsolute, raw));
    }
    if raw.contains('"') || raw.chars().any(char::is_control) {
        return Err(reject(label, PathRejection::QuoteOrControlChar, raw));
    }
    Ok(raw.to_string())
}

fn reject(label: &'static str, reason: PathRejection, value: &str) -> MsiError {
    MsiError::InvalidPath {
        label,
        detail: reason.detail(),
        value: value.to_string(),
    }
}

/// **参数构造口**（零执行、零副作用）：定形五元组 argv。
///
/// argv 形状与 hanxi `buildMSIExtractCmd` 逐字一致：
/// `[msiexec.exe, /a, <msi>, /qn, TARGETDIR=<stage>]`。
/// 两个路径都过 [`check_inert_path`]（含空格/中文路径合法，因为整元素由
/// CreateProcessW 侧统一加引号，`TARGETDIR=` 恒为单一 token，不会被拆参）。
pub fn extract_argv(msi: &Path, stage: &Path) -> Result<[String; 5]> {
    let msi = check_inert_path(LABEL_MSI, msi)?;
    let stage = check_inert_path(LABEL_TARGETDIR, stage)?;
    Ok([
        MSIEXEC_EXE.to_string(),
        ADMIN_EXTRACT_FLAG.to_string(),
        msi,
        QUIET_NO_UI_FLAG.to_string(),
        format!("{TARGETDIR_PREFIX}{stage}"),
    ])
}

/// payload 落盘轮询参数（默认值即 hanxi 常量；单测注入小预算避免拖时间）。
#[derive(Debug, Clone, Copy)]
pub struct PayloadWait {
    /// 总预算。
    pub budget: Duration,
    /// 每次轮询间隔。
    pub interval: Duration,
}

impl Default for PayloadWait {
    fn default() -> Self {
        Self {
            budget: DEFAULT_PAYLOAD_WAIT_BUDGET,
            interval: DEFAULT_PAYLOAD_POLL_INTERVAL,
        }
    }
}

/// 在 `stage` 下轮询等 payload 出现（判据：hanxi `extractMSI` 的 deadline 循环：
/// **先看是否已命中，再判超时，最后 sleep**，顺序不可换——否则预算 0 时会白睡一轮）。
pub fn wait_for_payload(stage: &Path, exe: &str, wait: PayloadWait) -> Result<PathBuf> {
    let deadline = Instant::now() + wait.budget;
    loop {
        if let Some(dir) = find_payload_dir(stage, exe) {
            return Ok(dir);
        }
        if Instant::now() >= deadline {
            return Err(MsiError::PayloadNotFound {
                exe: exe.to_string(),
            });
        }
        std::thread::sleep(wait.interval);
    }
}

/// **执行接缝**：`run` 收到定形 argv，负责真的把 msiexec 跑完（非零退出返 Err）。
/// 单测注入假实现（自造 stage 内容、零执行）；真机走 [`run_msiexec`]。
pub type Runner<'a> = &'a dyn Fn(&[String; 5]) -> Result<()>;

/// 管理提取全流程（可注入 runner）：校验 → 前置存在性检查 → 跑 argv → 轮询定位 payload →
/// 布局自检。**返回 payload 目录**（平铺复制由调用方做，见模块头注的边界结论）。
pub fn extract_with(
    msi: &Path,
    stage: &Path,
    exe: &str,
    wait: PayloadWait,
    run: Runner<'_>,
) -> Result<PathBuf> {
    let argv = extract_argv(msi, stage)?;
    // 前置检查：msiexec 对「源不存在」的返回码在不同 Installer 版本上不稳定，
    // 与其把一个不存在的 .msi 交给服务侧，不如自己先判（hanxi 未实现，百工新增：
    // 纯只读 stat，零副作用，只影响报错形状）。
    if !msi.is_file() {
        return Err(MsiError::NotFound {
            label: LABEL_MSI,
            path: msi.to_path_buf(),
        });
    }
    if !stage.is_dir() {
        return Err(MsiError::NotFound {
            label: LABEL_TARGETDIR,
            path: stage.to_path_buf(),
        });
    }
    run(&argv)?;
    let payload = wait_for_payload(stage, exe, wait)?;
    // hanxi 的布局自检在 copyTree 之后作用于 staging；本模块不做复制，
    // 等价位置 = 就地检查 payload 目录里的同名 exe（同源同一文件，判定形状不变）。
    check_payload_layout(&payload, exe)?;
    Ok(payload)
}

/// 真执行口：**默认不参与测试**（`cargo test` 全链走 [`extract_with`] + 假 runner）。
/// 只能真机验：需要本机 Windows Installer 服务、真实 .msi 与可写临时 stage。
#[cfg(windows)]
pub fn extract(msi: &Path, stage: &Path, exe: &str) -> Result<PathBuf> {
    extract_with(msi, stage, exe, PayloadWait::default(), &run_msiexec)
}

/// 非 Windows 无 Windows Installer：如实报「环境不支持」。
#[cfg(not(windows))]
pub fn extract(_msi: &Path, _stage: &Path, _exe: &str) -> Result<PathBuf> {
    Err(MsiError::Unsupported)
}

/// msiexec 真执行体（同步等待，判据：hanxi `runMSIAdminInstall` 的 `CombinedOutput`）。
///
/// 与 hanxi 同形的两点：① argv 直启不经 shell；② 阻塞到客户端返回。
/// 差异如实记录：hanxi 的 CombinedOutput 是 stdout/stderr **交错**的单流，
/// Rust `output()` 分两段，这里按 stdout→stderr 顺序拼接（只影响诊断文案，不影响判定）。
#[cfg(windows)]
pub fn run_msiexec(argv: &[String; 5]) -> Result<()> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    let out = Command::new(&argv[0])
        .args(&argv[1..])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| match e.raw_os_error() {
            Some(code) => MsiError::Win32 {
                api: "CreateProcessW",
                code: code.unsigned_abs(),
            },
            None => MsiError::Io {
                op: "Command::output",
                message: e.to_string(),
            },
        })?;
    if out.status.success() {
        return Ok(());
    }
    let mut text = String::from_utf8_lossy(&out.stdout).trim_end().to_string();
    let err_text = String::from_utf8_lossy(&out.stderr).trim_end().to_string();
    if !err_text.is_empty() {
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(&err_text);
    }
    Err(MsiError::Exit {
        code: out.status.code().map(|c| c as u32),
        output: text,
    })
}

/// 非 Windows 无 msiexec 可跑。
#[cfg(not(windows))]
pub fn run_msiexec(_argv: &[String; 5]) -> Result<()> {
    Err(MsiError::Unsupported)
}

/// 建独占临时 stage 目录（判据：hanxi `os.MkdirTemp("", "hanxi-piclite-msi-")`）。
///
/// **hanxi 未实现（Go runtime 内置），百工新增**：唯一名 = 纳秒尾 + 递增重试，
/// 不引随机源依赖；`parent` 由调用方给（生产传 `std::env::temp_dir()`，
/// 单测传自家临时根目录，自造自清）。
pub fn create_stage_dir(parent: &Path, prefix: &str) -> Result<PathBuf> {
    let base = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    for attempt in 0..128u32 {
        let name = format!("{prefix}{base:09}{attempt:03}");
        let cand = parent.join(name);
        match std::fs::create_dir(&cand) {
            Ok(()) => return Ok(cand),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => {
                return Err(MsiError::Io {
                    op: "CreateDirectory(stage)",
                    message: e.to_string(),
                })
            }
        }
    }
    Err(MsiError::Io {
        op: "CreateDirectory(stage)",
        message: "128 次命名冲突".to_string(),
    })
}

/// 布局自检：`dir` 下 `exe`（大小写不敏感）存在、是常规文件且非空。
/// 判据：hanxi `extractMSI` 末段 `fi.IsDir() || fi.Size() == 0` 即布局无效。
pub fn check_payload_layout(dir: &Path, exe: &str) -> Result<()> {
    let target = dir.join(exe);
    let hit = target.exists();
    let path = if hit {
        target
    } else {
        // 大小写不敏感兜底：映像内文件名可能是 `PicLite.exe` 而调用方传 `piclite.exe`
        // （hanxi 的 findPayloadDir 匹配时已折叠大小写，复制后按字面量 stat——
        // 百工新增同款兜底，避免大小写漂移把可用布局误判成无效）。
        match dir_children_ci(dir, exe).into_iter().next() {
            Some(p) => p,
            None => {
                return Err(MsiError::LayoutInvalid {
                    path: target,
                    reason: LayoutIssue::Missing,
                })
            }
        }
    };
    let md = std::fs::metadata(&path).map_err(|e| MsiError::Io {
        op: "GetFileMetadata",
        message: e.to_string(),
    })?;
    if md.is_dir() {
        return Err(MsiError::LayoutInvalid {
            path,
            reason: LayoutIssue::IsDir,
        });
    }
    if md.len() == 0 {
        return Err(MsiError::LayoutInvalid {
            path,
            reason: LayoutIssue::Empty,
        });
    }
    Ok(())
}

fn dir_children_ci(dir: &Path, exe: &str) -> Vec<PathBuf> {
    let wanted = exe.to_lowercase();
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for entry in rd.flatten() {
            if entry.file_name().to_string_lossy().to_lowercase() == wanted {
                out.push(entry.path());
            }
        }
    }
    out
}

/// 在管理映像根下递归定位含目标 exe 的目录（大小写不敏感），**只取第一个命中**。
///
/// 判据：hanxi `findPayloadDir` —— 「只取第一个命中；正常映像内 exe 唯一」。
/// 遍历序照 Go `filepath.WalkDir` 的口径复刻（见 [`find_payload_candidates`]），
/// 因此「第一个」是确定值而非目录项乱序的巧合。找不到返 `None`（hanxi 返空串）。
pub fn find_payload_dir(root: &Path, exe: &str) -> Option<PathBuf> {
    find_payload_candidates(root, exe).into_iter().next()
}

/// 全部命中目录（按 hanxi 的遍历序）。
///
/// **hanxi 未实现（它只要第一个），百工新增**：多个候选是异常映像形状
/// （例如包内同时放了 x64/x86 两份同名 exe 的子目录），调用方需要能看见
/// 「其实有几个候选、第一个是谁」才好诊断；[`find_payload_dir`] 恒等于
/// `candidates().first()`，判定行为与 hanxi 完全一致。
pub fn find_payload_candidates(root: &Path, exe: &str) -> Vec<PathBuf> {
    let wanted = exe.to_lowercase();
    let mut out = Vec::new();
    walk_payload(root, &wanted, &mut out);
    out
}

/// 复刻 Go `filepath.WalkDir` 的访问序：每目录内**按文件名字典序**（UTF-8 字节序 =
/// 码点序），文件和子目录混排在同一列表里，遇到子目录**就地先递归**再继续后继条目；
/// 符号链接/junction 不跟随（`DirEntry::file_type` 报 symlink 非 dir）。
/// 条目读取错误：跳过该目录剩余内容（hanxi 回调里 `err != nil` 直接 return nil 跳过）。
fn walk_payload(dir: &Path, wanted: &str, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<(String, PathBuf, bool)> = rd
        .flatten()
        .map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            // file_type() 不跟随重析点，与 Go 的 lstat 语义同形；失败按「非目录」处理。
            let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
            (name, e.path(), is_dir)
        })
        .collect();
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    for (name, path, is_dir) in entries {
        if is_dir {
            walk_payload(&path, wanted, out);
        } else if name.to_lowercase() == wanted {
            out.push(dir.to_path_buf());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 临时目录守卫：自造自清（副作用红线——只在 temp 下动手，绝不碰真机安装面）。
    struct Tmp(PathBuf);

    impl Tmp {
        fn new(tag: &str) -> Self {
            static SEQ: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            let n = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let base =
                std::env::temp_dir().join(format!("bgwin32-msi-{}-{n}-{tag}", std::process::id()));
            let _ = std::fs::remove_dir_all(&base);
            std::fs::create_dir_all(&base).expect("建临时根目录");
            Self(base)
        }
        fn mkdir(&self, rel: &str) -> PathBuf {
            let p = self.0.join(rel);
            std::fs::create_dir_all(&p).unwrap();
            p
        }
        fn mk(&self, rel: &str, bytes: &[u8]) -> PathBuf {
            let p = self.0.join(rel);
            if let Some(parent) = p.parent() {
                std::fs::create_dir_all(parent).unwrap();
            }
            std::fs::write(&p, bytes).unwrap();
            p
        }
    }

    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn reason_of(err: &MsiError) -> Option<PathRejection> {
        let MsiError::InvalidPath { detail, .. } = err else {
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

    // ---------- 参数构造口：与 hanxi 定形五元组逐字对齐 ----------

    #[test]
    fn argv_is_the_fixed_hanxi_quintuple() {
        let argv = extract_argv(
            Path::new(r"C:\data\bg\piclite\piclite_1.2.3_x64_en-us.msi"),
            Path::new(r"C:\data\bg\tmp\stage1"),
        )
        .expect("纯 ASCII 绝对路径必须过闸");
        assert_eq!(
            argv,
            [
                "msiexec.exe".to_string(),
                "/a".to_string(),
                r"C:\data\bg\piclite\piclite_1.2.3_x64_en-us.msi".to_string(),
                "/qn".to_string(),
                r"TARGETDIR=C:\data\bg\tmp\stage1".to_string(),
            ],
            "argv 必须恒为 hanxi buildMSIExtractCmd 的定形五元组"
        );
        assert_eq!(
            argv.join(" "),
            r"msiexec.exe /a C:\data\bg\piclite\piclite_1.2.3_x64_en-us.msi /qn TARGETDIR=C:\data\bg\tmp\stage1"
        );
    }

    #[test]
    fn argv_keeps_spaces_inside_single_tokens() {
        let msi = Path::new(r"C:\Users\Some User\AppData\Local\Temp\piclite 1.2\piclite_x64.msi");
        let stage = Path::new(r"C:\ProgramData\bg\stage dir with space");
        let argv = extract_argv(msi, stage).expect("含空格绝对路径必须过闸");
        assert_eq!(argv.len(), 5);
        assert_eq!(argv[2], msi.to_string_lossy());
        assert_eq!(argv[4], format!(r"TARGETDIR={}", stage.to_string_lossy()));
        // TARGETDIR 属性值恒为单一 token 且自身不带引号（引号化由 CreateProcessW 侧
        // 对「整个 argv 元素」施加，属性值不会被拆参——hanxi 注入防护审查的同款前提）。
        assert!(argv[4].starts_with(TARGETDIR_PREFIX));
        assert!(!argv[4].contains('"'));
        assert!(!argv[2].contains('"'));
    }

    #[test]
    fn argv_accepts_non_ascii_paths_verbatim() {
        let msi = Path::new(r"E:\System\桌面\工具\百工\安装包\piclite_1.2.3_x64_zh-cn.msi");
        let stage = Path::new(r"E:\System\桌面\工具\百工\管理映像\stage 中文");
        let argv = extract_argv(msi, stage).expect("中文绝对路径必须过闸");
        assert_eq!(argv[2], msi.to_string_lossy());
        assert_eq!(argv[4], format!(r"TARGETDIR={}", stage.to_string_lossy()));
    }

    #[test]
    fn argv_accepts_long_absolute_path() {
        // 260 字符以上的深路径（托管数据根常见）必须原样进 argv，不截断、不加引号。
        let tail = r"piclite 包\piclite_1.2.3_x64_en-us.msi";
        let msi_s = format!(r"C:\bg\root\{}{}", "seg\\".repeat(60), tail);
        let stage_s = format!(r"C:\bg\root\{}", "seg\\".repeat(60));
        let msi = Path::new(&msi_s);
        let stage = Path::new(&stage_s);
        assert!(msi.to_string_lossy().len() > 260, "样本必须够长");
        let argv = extract_argv(msi, stage).expect("长绝对路径必须过闸");
        assert_eq!(argv[2], msi.to_string_lossy());
        assert_eq!(argv[4], format!(r"TARGETDIR={}", stage.to_string_lossy()));
        assert!(argv[4].ends_with("seg\\"), "尾段必须原样保留: {}", argv[4]);
    }

    #[test]
    fn argv_accepts_verbatim_prefixed_path() {
        // `\\?\` 扩展前缀：Rust 判绝对（VerbatimDisk），Go filepath.IsAbs 也判绝对（UNC）。
        let msi = Path::new(r"\\?\C:\bg\piclite.msi");
        let stage = Path::new(r"\\?\C:\bg\stage");
        let argv = extract_argv(msi, stage).expect("扩展前缀绝对路径必须过闸");
        assert_eq!(argv[2], r"\\?\C:\bg\piclite.msi");
        assert_eq!(argv[4], r"TARGETDIR=\\?\C:\bg\stage");
    }

    // ---------- 注入面拒绝清单 ----------

    #[test]
    fn injection_surface_is_rejected() {
        let quoted = format!(r"C:\bad{}quote.msi", '"');
        let cr = format!(r"C:\bad{}x.msi", '\r');
        let lf = format!(r"C:\bad{}x.msi", '\n');
        let tab = format!(r"C:\bad{}x.msi", '\t');
        let nul = format!(r"C:\bad{}x.msi", '\0');
        let esc = format!(r"C:\bad{}x.msi", '\u{1b}');
        let case: &[(&str, PathRejection)] = &[
            ("", PathRejection::Empty),
            ("   ", PathRejection::Empty),
            ("\t", PathRejection::Empty),
            ("piclite.msi", PathRejection::NotAbsolute),
            (r".\piclite.msi", PathRejection::NotAbsolute),
            // 盘符相对：Go filepath.IsAbs 与 Rust Path::is_absolute 都判非绝对。
            ("C:piclite.msi", PathRejection::NotAbsolute),
            (r"..\..\stage", PathRejection::NotAbsolute),
            (r"\仅根目录无盘符.msi", PathRejection::NotAbsolute),
            (&quoted, PathRejection::QuoteOrControlChar),
            (&cr, PathRejection::QuoteOrControlChar),
            (&lf, PathRejection::QuoteOrControlChar),
            (&tab, PathRejection::QuoteOrControlChar),
            (&nul, PathRejection::QuoteOrControlChar),
            (&esc, PathRejection::QuoteOrControlChar),
        ];
        for (raw, want) in case {
            let err = check_inert_path_str(LABEL_MSI, raw).expect_err(&format!("{raw:?} 必须被拒"));
            assert_eq!(
                reason_of(&err),
                Some(*want),
                "{raw:?} 的拒绝原因应为 {want:?}，实际错误: {err}"
            );
            // 两路径同闸：TARGETDIR 侧必须同样拒。
            let err2 = check_inert_path_str(LABEL_TARGETDIR, raw).expect_err("同闸必须同判");
            assert_eq!(reason_of(&err2), Some(*want));
        }
    }

    #[test]
    fn extract_argv_reports_which_label_failed() {
        // 两路径各自带标签：错误文案要指得出是谁脏（hanxi 同款：label 逐段检查）。
        let bad_stage = r"C:\stage".to_string() + &'"'.to_string() + "x";
        let err = extract_argv(Path::new(r"C:\ok\piclite.msi"), Path::new(&bad_stage))
            .expect_err("脏 stage 必须拒");
        assert!(
            matches!(&err, MsiError::InvalidPath { label, .. } if *label == LABEL_TARGETDIR),
            "应报 TARGETDIR，实际: {err}"
        );
        let err = extract_argv(Path::new("piclite.msi"), Path::new(r"C:\ok\stage"))
            .expect_err("相对 msi 必须拒");
        assert!(
            matches!(&err, MsiError::InvalidPath { label, .. } if *label == LABEL_MSI),
            "应报 MSI 缓存路径，实际: {err}"
        );
    }

    // ---------- find_payload_dir：递归定位（照 hanxi findPayloadDir 口径） ----------

    #[test]
    fn payload_dir_found_recursively() {
        let t = Tmp::new("payload-one");
        let stage = t.mkdir("stage");
        // 典型管理映像形状：<stage>\源.msi + <stage>\PFiles\PicLite\piclite.exe
        t.mk(r"stage\piclite.msi", b"fake-cabinet");
        t.mk(r"stage\PFiles\PicLite\piclite.exe", b"MZ\x90\x00");
        let found = find_payload_dir(&stage, "piclite.exe").expect("必须定位到 payload 目录");
        assert_eq!(found, stage.join(r"PFiles\PicLite"));
        // 不硬编码 PFiles 层级：换一层也照样找到（hanxi 注释的「吸收布局漂移」）。
        let t2 = Tmp::new("payload-drift");
        let stage2 = t2.mkdir("stage");
        t2.mk(r"stage\Program Files\piclite\bin\piclite.exe", b"MZ");
        assert_eq!(
            find_payload_dir(&stage2, "piclite.exe"),
            Some(stage2.join(r"Program Files\piclite\bin"))
        );
    }

    #[test]
    fn payload_dir_match_is_case_insensitive() {
        let t = Tmp::new("payload-ci");
        let stage = t.mkdir("stage");
        t.mk(r"stage\PFiles\PicLite\PicLite.EXE", b"MZ");
        assert_eq!(
            find_payload_dir(&stage, "piclite.exe"),
            Some(stage.join(r"PFiles\PicLite")),
            "hanxi findPayloadDir 两侧 ToLower 后比，百工同款"
        );
        assert_eq!(
            find_payload_dir(&stage, "PICLITE.exe")
                .unwrap()
                .file_name()
                .unwrap(),
            "PicLite"
        );
        // 映像里没有目标 exe = 未命中（hanxi 返空串）。
        assert_eq!(find_payload_dir(&stage, "other.exe"), None);
    }

    #[test]
    fn payload_dir_handles_missing_root_and_zero_byte_file() {
        let t = Tmp::new("payload-missing");
        let absent = t.0.join("no-such-image");
        assert_eq!(
            find_payload_dir(&absent, "piclite.exe"),
            None,
            "根不存在 = 未命中，不报错"
        );
        assert_eq!(
            find_payload_candidates(&absent, "piclite.exe"),
            Vec::<PathBuf>::new()
        );
        // 零字节命中文件仍算「目录定位成功」（非空判定属布局自检，两职责分开）。
        let stage = t.mkdir("stage2");
        t.mk(r"stage2\PFiles\PicLite\piclite.exe", b"");
        assert_eq!(
            find_payload_dir(&stage, "piclite.exe"),
            Some(stage.join(r"PFiles\PicLite"))
        );
    }

    #[test]
    fn multiple_candidates_take_first_in_go_walk_order() {
        // hanxi 口径：「只取第一个命中；正常映像内 exe 唯一」。第一个 = Go
        // filepath.WalkDir 的序（每目录按文件名排序、子目录就地先递归），
        // 因此「第一个」是确定值，不是目录项乱序的巧合。
        let t = Tmp::new("payload-multi");
        let stage = t.mkdir("stage");
        t.mk(r"stage\A\piclite.exe", b"MZ");
        t.mk(r"stage\PFiles\PicLite\piclite.exe", b"MZ");
        let all = find_payload_candidates(&stage, "piclite.exe");
        assert_eq!(
            all,
            vec![stage.join("A"), stage.join(r"PFiles\PicLite")],
            "候选必须按字典序全列（诊断面）"
        );
        assert_eq!(
            find_payload_dir(&stage, "piclite.exe"),
            all.first().cloned()
        );

        // Go 的 ASCII 序把大写目录排在前面：根里既有 `B\piclite.exe` 又有根级
        // `piclite.exe`，先递归 B（'B'=0x42 < 'p'=0x70）→ 返回 B，而不是根。
        let t2 = Tmp::new("payload-multi2");
        let stage2 = t2.mkdir("stage");
        t2.mk(r"stage\piclite.exe", b"MZ");
        t2.mk(r"stage\B\piclite.exe", b"MZ");
        assert_eq!(
            find_payload_dir(&stage2, "piclite.exe"),
            Some(stage2.join("B")),
            "多候选时的取舍必须是确定序（hanxi 同序）"
        );
        assert_eq!(
            find_payload_candidates(&stage2, "piclite.exe"),
            vec![stage2.join("B"), stage2.clone()],
            "根级命中在递归完 B 之后才入列"
        );
    }

    // ---------- 全流程接缝：零执行 ----------

    #[test]
    fn extract_with_fake_runner_never_executes() {
        let t = Tmp::new("extract-ok");
        let msi = t.mk("piclite_1.2.3_x64_en-us.msi", b"fake-cabinet-bytes");
        let stage = t.mkdir("stage");
        let seen = std::cell::RefCell::new(Vec::<String>::new());
        let argv_expect = extract_argv(&msi, &stage).expect("样本路径必须过闸");
        let runner = |argv: &[String; 5]| {
            *seen.borrow_mut() = argv.to_vec();
            // 假「提取落盘」：在 stage 里造出管理映像形状。
            std::fs::create_dir_all(stage.join(r"PFiles\PicLite")).unwrap();
            std::fs::write(stage.join(r"PFiles\PicLite\piclite.exe"), b"MZ fake exe").unwrap();
            Ok(())
        };
        let payload = extract_with(
            &msi,
            &stage,
            "piclite.exe",
            PayloadWait {
                budget: Duration::from_millis(50),
                interval: Duration::from_millis(5),
            },
            &runner,
        )
        .expect("假 runner 落盘后必须定位到 payload");
        assert_eq!(payload, stage.join(r"PFiles\PicLite"));
        // 执行口收到的 argv 与构造口逐字一致（定形五元组，无多余参数如无 /L 日志位）。
        assert_eq!(seen.borrow().as_slice(), &argv_expect[..]);
    }

    #[test]
    fn extract_with_propagates_runner_exit_code() {
        let t = Tmp::new("extract-fail");
        let msi = t.mk("piclite.msi", b"x");
        let stage = t.mkdir("stage");
        let called = std::cell::Cell::new(false);
        let runner = |_argv: &[String; 5]| {
            called.set(true);
            Err(MsiError::Exit {
                code: Some(1625),
                output: "此安装程序无法在此操作系统上运行".to_string(),
            })
        };
        let err = extract_with(
            &msi,
            &stage,
            "piclite.exe",
            PayloadWait {
                budget: Duration::from_millis(1),
                interval: Duration::from_millis(1),
            },
            &runner,
        )
        .expect_err("非零退出必须上抛");
        assert!(
            matches!(
                &err,
                MsiError::Exit {
                    code: Some(1625),
                    ..
                }
            ),
            "退出码必须原样带出，实际: {err}"
        );
        assert!(called.get());
        let text = err.to_string();
        assert!(
            text.contains("退出码") && text.contains("1625"),
            "文案要带退出码: {text}"
        );
        assert!(
            text.contains("此安装程序无法在此操作系统上运行"),
            "子进程输出要随错误带出: {text}"
        );
        // 失败后 stage 里什么都没有：不得凭空造目录（零副作用自证）。
        assert_eq!(std::fs::read_dir(&stage).unwrap().count(), 0);
    }

    #[test]
    fn extract_prechecks_run_before_executor() {
        let t = Tmp::new("extract-pre");
        let stage = t.mkdir("stage");
        let called = std::cell::Cell::new(false);
        let runner = |_argv: &[String; 5]| {
            called.set(true);
            Ok(())
        };
        let wait = PayloadWait {
            budget: Duration::from_millis(1),
            interval: Duration::from_millis(1),
        };
        // 缺 .msi
        let err = extract_with(
            &t.0.join("absent.msi"),
            &stage,
            "piclite.exe",
            wait,
            &runner,
        )
        .expect_err("源缺失必须拒");
        assert!(
            matches!(&err, MsiError::NotFound { label, .. } if *label == LABEL_MSI),
            "实际: {err}"
        );
        // 缺 stage 目录
        let msi = t.mk("piclite.msi", b"x");
        let err = extract_with(&msi, &t.0.join("no-stage"), "piclite.exe", wait, &runner)
            .expect_err("stage 缺失必须拒");
        assert!(
            matches!(&err, MsiError::NotFound { label, .. } if *label == LABEL_TARGETDIR),
            "实际: {err}"
        );
        assert!(!called.get(), "前置检查失败时执行口一次都不许被调");
    }

    #[test]
    fn extract_reports_payload_not_found_after_budget() {
        let t = Tmp::new("extract-nopayload");
        let msi = t.mk("piclite.msi", b"x");
        let stage = t.mkdir("stage");
        let runner = |_argv: &[String; 5]| Ok(()); // 假提取：什么都不落
        let err = extract_with(
            &msi,
            &stage,
            "piclite.exe",
            PayloadWait {
                budget: Duration::from_millis(30),
                interval: Duration::from_millis(10),
            },
            &runner,
        )
        .expect_err("空映像必须判失败");
        assert!(
            matches!(&err, MsiError::PayloadNotFound { exe } if exe == "piclite.exe"),
            "实际: {err}"
        );
    }

    #[test]
    fn zero_budget_does_not_sleep_first() {
        // hanxi 循环序 = 先查命中再判超时：预算 0 时命中项仍必须立即返回（不白睡一轮）。
        let t = Tmp::new("extract-zerobudget");
        let msi = t.mk("piclite.msi", b"x");
        let stage = t.mkdir("stage");
        t.mk(r"stage\files\piclite.exe", b"MZ");
        let runner = |_argv: &[String; 5]| Ok(());
        let started = Instant::now();
        let got = extract_with(
            &msi,
            &stage,
            "piclite.exe",
            PayloadWait {
                budget: Duration::ZERO,
                interval: Duration::from_secs(30),
            },
            &runner,
        );
        assert_eq!(got.ok(), Some(stage.join("files")));
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "零预算不得 sleep: {:?}",
            started.elapsed()
        );
    }

    // ---------- 布局自检 + stage 目录 ----------

    #[test]
    fn layout_check_rejects_missing_dir_and_empty_exe() {
        let t = Tmp::new("layout");
        let dir = t.mkdir("payload");
        // 缺失
        let err = check_payload_layout(&dir, "piclite.exe").expect_err("缺失必须拒");
        assert!(matches!(
            err,
            MsiError::LayoutInvalid {
                reason: LayoutIssue::Missing,
                ..
            }
        ));
        // 同名目录
        t.mk(r"payload\piclite.exe\inner.txt", b"x");
        let err = check_payload_layout(&dir, "piclite.exe").expect_err("目录不算有效载荷");
        assert!(
            matches!(
                err,
                MsiError::LayoutInvalid {
                    reason: LayoutIssue::IsDir,
                    ..
                }
            ),
            "实际: {err}"
        );
        // 零字节
        let t2 = Tmp::new("layout2");
        let dir2 = t2.mkdir("payload");
        t2.mk(r"payload\piclite.exe", b"");
        let err = check_payload_layout(&dir2, "piclite.exe").expect_err("空文件必须拒");
        assert!(
            matches!(
                err,
                MsiError::LayoutInvalid {
                    reason: LayoutIssue::Empty,
                    ..
                }
            ),
            "实际: {err}"
        );
        // 大小写漂移的可用载荷仍判通过
        let t3 = Tmp::new("layout3");
        let dir3 = t3.mkdir("payload");
        t3.mk(r"payload\PicLite.EXE", b"MZ");
        assert!(check_payload_layout(&dir3, "piclite.exe").is_ok());
    }

    #[test]
    fn stage_dir_is_unique_absolute_and_cleanable() {
        let t = Tmp::new("stage-create");
        let a = create_stage_dir(&t.0, "bg-piclite-msi-").expect("建 stage");
        let b = create_stage_dir(&t.0, "bg-piclite-msi-").expect("再建一个");
        assert!(a.is_absolute() && b.is_absolute());
        assert_ne!(a, b, "独占临时目录：同名即污染并发提取");
        assert!(a.is_dir() && b.is_dir());
        // 建出来的 stage 必须能过 TARGETDIR 闸（生产路径要进命令行）。
        assert!(extract_argv(Path::new(r"C:\x\piclite.msi"), &a).is_ok());
        std::fs::remove_dir_all(&a).unwrap();
        std::fs::remove_dir_all(&b).unwrap();
        // 父目录不存在 = 如实 Io 失败，不静默造出中间层。
        let err = create_stage_dir(&t.0.join("no-parent"), "bg-").expect_err("必须报错");
        assert!(matches!(err, MsiError::Io { .. }), "实际: {err}");
    }
}
