//! 桌面快捷方式接线:`create_shortcut` 动作 → [`bg_win32::shortcut`](已实现,本文件只调用不改它),
//! 外加"这快捷方式现在指向谁"的**状态判定**与**失败分类**(TASKS-STORAGE §2 D)。
//!
//! # 与 hanxi 的对齐点(逐条出处)
//! - 名称取 [`Spec::shortcut_name`] 单源(airsnip = 「AirSnip 轻截」,
//!   hanxi `internal/modules/airsnip/service.go:682`
//!   `plat.CreateDesktopShortcut("AirSnip 轻截", exe, filepath.Dir(exe))`)。
//!   **引擎侧不许出现产品名字面量** —— 名字是模块数据,不是内核知识。
//! - 工作目录 = exe 所在目录(同上行 `filepath.Dir(exe)`)。
//! - 同名覆盖:bg-win32 侧由 `IPersistFile::Save` 全路径覆盖写天然保证
//!   (`crates/bg-win32/src/shortcut.rs` 的 create_link 尾注),对应 hanxi 注释
//!   「在桌面为当前使用版本创建快捷方式(同名覆盖)」(service.go:670-671)。
//! - **未装必须指名「请先下载」,不许静默成功**:hanxi 的实证口径是
//!   service.go:600-616 `resolveActiveVersion` 那句「尚未安装任何 AirSnip 版本,
//!   请先在版本管理下载或导入」,并由 `service_test.go:409` 断言错误串必含「下载」
//!   (原文注释「未装版本时建快捷方式应给出下载指引而非 panic」)。
//!   百工侧把产品名换成 `spec.name_cn`,句子形状保留。
//!
//! # stale 怎么判(2026-12-04 起:以 .lnk 文件里的真指向为准)
//! 首选判据是**回读 .lnk**:bg-win32 已补 `shortcut::read_shortcut`
//! (`IShellLinkW::GetPath/GetWorkingDirectory/GetDescription`,hanxi 未实现,百工新增)。
//! [`state`] 拿回读到的 target 与当前 `current_exe_dir()` 的 exe 路径比对;不等 =
//! 版本换了而快捷方式还指旧 exe = `stale`,且 `recorded` 说的是**文件里记的那条路径**。
//! 只有回读不了时(非 Windows / COM 起不来 / .lnk 不是合法快捷方式)才退到
//! `state/shortcuts.json` 里上次成功创建记下的 target 比对 —— 账本降级为**补充证据**,
//! 不再是指据。
//! 残留边界(必须写清,不许藏在沉默里):
//! ① 回读失败且百工无账 → 只能报 `created`(没有指向证据,不许猜 stale);
//! ② 用户删掉 .lnk → 报 `absent`(文件系统在场优先)。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use bg_artifact::spec::Spec;
use serde::{Deserialize, Serialize};

/// 一次成功创建的落账(读回时按模块 id 索引)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    /// 快捷方式指向的 exe(绝对路径字符串,落账即快照)
    pub target: String,
    /// .lnk 的落盘路径
    pub lnk: String,
    /// 创建时刻(RFC3339,展示用;判 stale 不参与)
    pub created_at: String,
    /// 创建时的版本号(话术里说"指向 0.14.0",不靠从路径里猜)
    pub version: String,
}

/// 账本文件:`state/shortcuts.json`(与 `state/app.json` 同目录、同 jsonstore 原子写)。
pub fn store_path(state_root: &Path) -> PathBuf {
    state_root.join("shortcuts.json")
}

fn load(state_root: &Path) -> BTreeMap<String, Record> {
    bg_kernel::jsonstore::load_json::<BTreeMap<String, Record>>(&store_path(state_root))
        .unwrap_or_else(|e| {
            // 缺档 = 从没建过快捷方式(正常初值);坏档 = 按空账走并留痕,
            // 绝不让"目录多大/快捷方式指向谁"这种展示面信息把总览打挂。
            tracing::debug!(%e, "shortcuts.json 不可读:按无记录处理");
            BTreeMap::new()
        })
}

/// 记一笔(创建成功后)。失败原样上抛给调用方,由回执如实说"账没记上"。
pub fn remember(state_root: &Path, module: &str, rec: &Record) -> bg_kernel::Result<()> {
    let mut map = load(state_root);
    map.insert(module.to_string(), rec.clone());
    bg_kernel::jsonstore::save_json(&store_path(state_root), &map)
}

pub fn record_for(state_root: &Path, module: &str) -> Option<Record> {
    load(state_root).get(module).cloned()
}

/// 未装/没有可用 exe 时的统一拒绝话术。
///
/// 出处 hanxi `airsnip/service.go:600-616` 的 resolveActiveVersion 报错串
/// (「尚未安装任何 AirSnip 版本,请先在版本管理下载或导入」),
/// 断言口径见 `service_test.go:409`「必含『下载』」;产品名走 `spec.name_cn`,不进引擎。
pub fn not_installed_note(spec: &Spec) -> String {
    format!(
        "尚未安装任何 {} 版本，请先在版本管理下载或导入",
        spec.name_cn
    )
}

/// 参数构造(**不碰文件系统之外的任何东西**):动作要传给 bg-win32 的三个参数。
///
/// 返回 `(快捷方式名, 目标 exe, 工作目录)`;任何一条不成立都返回分类好的 [`Failure`],
/// 由调用方把 `reason()` 原样上屏 —— 这一档错误**绝不进入 COM**,所以测试可以在不写机主
/// 桌面的前提下逐条断言(TASKS-STORAGE §0「快捷方式一律写到临时目录并自清」的可测化前提)。
pub fn plan(spec: &Spec, exe_dir: Option<&Path>) -> Result<(String, PathBuf, PathBuf), Failure> {
    let name = spec.shortcut_name.trim();
    if name.is_empty() {
        // 未声明名字的模块(frpc 型)根本没有这个钮:能力面下发时入口就不渲染,
        // 走到这里说明有人绕过了能力面 —— 拒,不拿 name_cn 猜一个名字。
        return Err(Failure::Denied(format!(
            "{} 未声明桌面快捷方式名，不创建",
            spec.id
        )));
    }
    let Some(dir) = exe_dir else {
        return Err(Failure::MissingTarget(not_installed_note(spec)));
    };
    let target = dir.join(&spec.process.exe);
    // 「target 必须已存在」在 bg-win32 侧还有一道(create_desktop_shortcut 前置校验,
    // 报 code=2),这里提前判是为了**能把话说成「请先下载」**而不是甩一个 Win32 错误码。
    if !target.is_file() {
        return Err(Failure::MissingTarget(not_installed_note(spec)));
    }
    // 工作目录 = exe 所在目录(hanxi `filepath.Dir(exe)`,service.go:682)
    let work_dir = target.parent().unwrap_or(dir).to_path_buf();
    Ok((name.to_string(), target, work_dir))
}

/// 失败分类(TASKS-STORAGE §2 D 要求的三档 + 一档兜底)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// 桌面路径取不到(SHGetFolderPathW 失败/返回空/非 Windows)
    Desktop(String),
    /// 目标 exe 不存在(未装或被手删)—— 话术必须含「下载」
    MissingTarget(String),
    /// 写 .lnk 被拒(名字非法/桌面不可写/Save 失败/COM 起不来)
    Denied(String),
}

impl Failure {
    pub fn reason(&self) -> &str {
        match self {
            Failure::Desktop(s) | Failure::MissingTarget(s) | Failure::Denied(s) => s,
        }
    }
}

/// 把 [`bg_win32::Error`] 归到三档。判据取 `api` 字段字面量:
/// - `SHGetFolderPathW*` / 非 Windows 的 `NotWired{api:"SHGetFolderPathW"}` → 桌面档;
/// - `CreateDesktopShortcut(target 不存在)`(bg-win32 自己写的前置校验,code=2)→ 未装档;
/// - `Encoding`(名字非法/空名)与其余 Win32(CoInitializeEx、CoCreateInstance、
///   IShellLinkW::*、IPersistFile::Save)→ 被拒档。
pub fn classify(e: &bg_win32::Error, spec: &Spec) -> Failure {
    let text = e.to_string();
    match e {
        bg_win32::Error::NotWired { .. } => Failure::Desktop(format!("桌面路径不可得：{text}")),
        bg_win32::Error::Win32 { api, .. } => {
            if api.starts_with("SHGetFolderPathW") {
                Failure::Desktop(format!("桌面路径取不到：{text}"))
            } else if api.contains("target 不存在") {
                // 与 plan() 同口径:COM 侧发现目标不在,说的是"请先下载",不是错误码
                Failure::MissingTarget(not_installed_note(spec))
            } else {
                Failure::Denied(format!("写快捷方式失败：{text}"))
            }
        }
        bg_win32::Error::Encoding(_) => Failure::Denied(text),
    }
}

/// 创建快捷方式:参数构造 → COM 落盘 → 记账。任何一步失败都给出分类原因,不谎报 Ok。
///
/// 返回 `Ok((lnk 路径, 账是否记上))`:`record_saved=false` 是"快捷方式已建但下次
/// 判不了 stale"的**如实半成品**,回执必须把它说出来(见调用点 bootstrap),
/// 不许因为落账失败就把已成功的创建说成失败,也不许瞒着不报。
pub fn create(
    state_root: &Path,
    spec: &Spec,
    exe_dir: Option<&Path>,
) -> Result<(PathBuf, bool), Failure> {
    let (name, target, work_dir) = plan(spec, exe_dir)?;
    let created = bg_win32::shortcut::create_desktop_shortcut(&name, &target, &work_dir)
        .map_err(|e| classify(&e, spec))?;
    let version = exe_dir
        .and_then(|d| d.file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let rec = Record {
        target: target.to_string_lossy().into_owned(),
        lnk: created.to_string_lossy().into_owned(),
        created_at: now_stamp(),
        version,
    };
    let saved = match remember(state_root, spec.id, &rec) {
        Ok(()) => true,
        Err(e) => {
            tracing::warn!(%e, module = spec.id, "快捷方式已创建但落账失败:stale 判定将退化");
            false
        }
    };
    Ok((created, saved))
}

/// 时刻戳( unix 秒的十进制串)。
///
/// **不用 `chrono`**(本仓未引该依赖,`tree.rs::now_rfc3339` 是自己算的):
/// 这一位只给人看一眼"什么时候建的",不参与任何判据(判 stale 用的是 target 比对)。
fn now_stamp() -> String {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs().to_string())
        .unwrap_or_default()
}

/// 快捷方式状态。**只用引擎能证实的事实**,证实不了的不猜。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    /// 桌面没有这个 .lnk(从未创建,或用户删了)
    Absent,
    /// 桌面有,且指向当前使用版本(或指向证据取不到而百工无账 —— 无法证伪,如实说 created)
    Created,
    /// 桌面有,但 .lnk 里记的 target 已不是当前使用版本的 exe(版本换了、或被人手工改过指向);
    /// `recorded` = 回读到的真指向,回读失败时退为账本里的指向
    Stale { recorded: String },
    /// 判不了:桌面路径取不到(环境故障),reason 原样上屏
    Failed { reason: String },
}

impl State {
    /// → `(状态键, 失败原因, 账本指向)`,直接对应下发键 shortcut_state / shortcut_reason /
    /// shortcut_target。**`failed(reason)` 拆成两键**是刻意的:状态位必须是 UI 能 switch 的
    /// 稳定枚举,把动态原因塞进字符串里会让 UI 只能做前缀匹配(理由见 host_view::storage 注)。
    pub fn view(&self) -> (&'static str, Option<String>, Option<String>) {
        match self {
            State::Absent => ("absent", None, None),
            State::Created => ("created", None, None),
            State::Stale { recorded } => ("stale", None, Some(recorded.clone())),
            State::Failed { reason } => ("failed", Some(reason.clone()), None),
        }
    }
}

/// 判定入口。`desktop` = [`resolve_desktop`] 的结果(调用方负责只判一次,别在循环里调 API)。
///
/// `current_exe` = 当前使用版本的 exe 路径,未装为 None。
/// 顺序即判据:桌面拿不到 → failed;`.lnk` 不在场 → absent(文件系统在场优先);
/// 在场 → **先回读 .lnk 里的真指向**(`bg_win32::shortcut::read_shortcut`,COM 只读装载):
/// 读到指向就按文件为准比对当前 exe —— 等 → created,不等 → stale(带真指向);
/// 回读失败(非 Windows / COM 起不来 / 不是合法 .lnk)才退到**账本比对**:无账 → created
/// (没有指向证据,不许猜 stale),有账 → 比 target。
/// 回读把老边界里「用户手工建的、或手工改过指向的 .lnk 百工没有账 → 只能报 created」
/// 这块盲区补上了:那种 .lnk 账外,但文件里记着指向,判得出来。
pub fn state(
    spec: &Spec,
    desktop: &Result<PathBuf, String>,
    current_exe: Option<&Path>,
    rec: Option<&Record>,
) -> State {
    let Ok(desktop) = desktop else {
        return State::Failed {
            reason: desktop.clone().err().unwrap_or_default(),
        };
    };
    let name = spec.shortcut_name.trim();
    if name.is_empty() {
        // 该模块没有快捷方式这一说(frpc 型):状态位发 absent,UI 按"没有这个入口"处理
        return State::Absent;
    }
    let lnk = desktop.join(format!("{name}.lnk"));
    if !lnk.exists() {
        return State::Absent;
    }
    match bg_win32::shortcut::read_shortcut(&lnk) {
        // 账本让位:指向以文件为准。空指向(合法 .lnk 但没记目标)没有可比对的事实,
        // 不拿它去判 stale,退到账本通道并留痕。
        Ok(info) => match recorded_pointing(&info) {
            Some(pointed) => against_current(pointed, current_exe),
            None => {
                tracing::debug!(lnk = %lnk.display(), "回读到空指向:退化到账本判定");
                ledger_state(current_exe, rec)
            }
        },
        Err(e) => {
            tracing::debug!(%e, lnk = %lnk.display(), "回读 .lnk 失败:退化到账本判定");
            ledger_state(current_exe, rec)
        }
    }
}

/// 回读结果里确有目标时给出字符串;空目标 = 没有可比对的指向证据。
fn recorded_pointing(info: &bg_win32::shortcut::ShortcutInfo) -> Option<String> {
    (!info.target.as_os_str().is_empty()).then(|| info.target.to_string_lossy().into_owned())
}

/// `.lnk` 里记着的指向 → 状态。未装(没有当前 exe)而 .lnk 在场:指向必是已删的旧落位 → stale。
fn against_current(pointed: String, current_exe: Option<&Path>) -> State {
    match current_exe {
        None => State::Stale { recorded: pointed },
        Some(exe) if !same_path(exe, Path::new(&pointed)) => State::Stale { recorded: pointed },
        Some(_) => State::Created,
    }
}

/// 退化通道:回读拿不到指向时,用账本记的 target 比对(只能证实"百工自己写过的"那些)。
fn ledger_state(current_exe: Option<&Path>, rec: Option<&Record>) -> State {
    let Some(rec) = rec else {
        return State::Created;
    };
    against_current(rec.target.clone(), current_exe)
}

/// 路径同一性:Windows 路径大小写无关、分隔符可混(`bg_win32::shortcut::read_shortcut`
/// 回读的 target 是 shell 规范化过的反斜杠形态,而 `tree.rs` 拼出来的是它自己的形态),
/// 故只归一分隔符、`\\?\` 前缀与末尾分隔符,不做任何 IO(判据不许把"能不能访问"混进来)。
fn same_path(a: &Path, b: &Path) -> bool {
    fn norm(p: &Path) -> String {
        let s = p.to_string_lossy().replace('/', "\\");
        let s = s.strip_prefix(r"\\?\").unwrap_or(&s);
        s.trim_end_matches('\\').to_lowercase()
    }
    norm(a) == norm(b)
}

/// 桌面目录解析(一次性,只读)。失败原因按 [`Failure::Desktop`] 同口径成文。
pub fn resolve_desktop() -> Result<PathBuf, String> {
    bg_win32::shortcut::desktop_dir().map_err(|e| format!("桌面路径取不到：{e}"))
}

/// 总览用的一站式判定:解析桌面目录(一次只读 API)+ 读账本 + 比对当前 exe。
///
/// `exe_dir` = `Tree::current_exe_dir()`(未装为 None)。整条链**只读**:
/// 不存在"看一眼状态就把快捷方式建了/删了"的副作用(hanxi 的 CreateDesktopShortcut
/// 也是独立方法,service.go:670-682,查询面与写面分开)。
pub fn overview(state_root: &Path, spec: &Spec, exe_dir: Option<&Path>) -> State {
    let desktop = resolve_desktop();
    let current_exe = exe_dir.map(|d| d.join(&spec.process.exe));
    let rec = record_for(state_root, spec.id);
    state(spec, &desktop, current_exe.as_deref(), rec.as_ref())
}

#[cfg(test)]
mod tests {
    use super::*;
    use bg_artifact::spec::Spec;

    /// 用真 airsnip spec 的形状但**换掉名字**,证明名字是从 spec 来的、不是引擎里抄的。
    fn spec_with(name: &str, exe: &str) -> Spec {
        let mut s = bg_modules::airsnip::spec().clone();
        s.shortcut_name = name.into();
        s.process = bg_artifact::spec::ProcessRule {
            exe: exe.into(),
            ..s.process.clone()
        };
        s
    }

    fn tmp(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("bgshortcut_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    /// 参数构造三要素:名字走 spec、目标 = exe_dir/process.exe、工作目录 = exe 所在目录
    /// (hanxi `service.go:682` 的 `filepath.Dir(exe)`)。
    #[test]
    fn plan_uses_spec_name_and_exe_dir_as_workdir() {
        let dir = tmp("plan");
        let exe_dir = dir.join("0.14.0");
        std::fs::create_dir_all(&exe_dir).unwrap();
        std::fs::write(exe_dir.join("airsnip.exe"), b"MZ").unwrap();

        let spec = spec_with("自定义名字", "airsnip.exe");
        let (name, target, work) = plan(&spec, Some(&exe_dir)).expect("有 exe 就必须能构造");
        assert_eq!(name, "自定义名字", "名字单源 = spec.shortcut_name");
        assert_eq!(target, exe_dir.join("airsnip.exe"));
        assert_eq!(work, exe_dir, "工作目录 = exe 所在目录");

        // airsnip 真 spec 的名字字面量钉住(hanxi service.go:682)
        let real = bg_modules::airsnip::spec();
        assert_eq!(real.shortcut_name, "AirSnip 轻截");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// **未装拒绝**:目录不存在 / 存在但没有 exe → `MissingTarget` 且话术含「下载」;
    /// 空 shortcut_name → `Denied`(配置缺失,不是未装,两档话术不许混)。
    /// 三条都在 COM 之前,测试不碰机主桌面。
    #[test]
    fn plan_refuses_before_touching_com() {
        let dir = tmp("refuse");
        let spec = bg_modules::airsnip::spec();

        let e = plan(spec, None).unwrap_err();
        assert!(matches!(e, Failure::MissingTarget(_)), "{e:?}");
        assert!(
            e.reason().contains("下载"),
            "未装必须指名『请先下载』(hanxi service_test.go:409 口径):{}",
            e.reason()
        );
        assert!(
            e.reason().contains(spec.name_cn),
            "话术带工具名且名字来自 spec 字段:{}",
            e.reason()
        );

        // 版本目录在、锚点没了(被手删/半包)→ 同档拒绝,不许建指向空气的快捷方式
        let broken = dir.join("0.14.0");
        std::fs::create_dir_all(&broken).unwrap();
        let e2 = plan(spec, Some(&broken)).unwrap_err();
        assert!(e2.reason().contains("下载"), "{e2:?}");

        // 未声明名字 = 该模块没有快捷方式面(frpc 型):拒,不拿 name_cn 顶上
        let noname = spec_with("  ", "airsnip.exe");
        std::fs::write(broken.join("airsnip.exe"), b"MZ").unwrap();
        let e3 = plan(&noname, Some(&broken)).unwrap_err();
        assert!(matches!(e3, Failure::Denied(_)), "空名归被拒档:{e3:?}");
        assert!(e3.reason().contains("未声明"), "空名必须拒:{}", e3.reason());
        assert!(
            !e3.reason().contains("下载"),
            "这是配置缺失,不是未装,不许混话术"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// `create` 的未装档:同样在 COM 之前返回,绝不落到机主桌面。
    #[test]
    fn create_refuses_uninstalled_without_com() {
        let state_root = tmp("create_refuse");
        let spec = bg_modules::airsnip::spec();
        let err = create(&state_root, spec, None).unwrap_err();
        assert!(
            matches!(err, Failure::MissingTarget(_)),
            "未装归 MissingTarget,实得 {err:?}"
        );
        assert!(err.reason().contains("下载"));
        // 拒绝路径不许留下账
        assert!(record_for(&state_root, spec.id).is_none());
        std::fs::remove_dir_all(&state_root).unwrap();
    }

    /// **stale 判据**:.lnk 在场 + 账本 target ≠ 当前 exe → stale;相等 → created;
    /// .lnk 不在场 → absent(文件系统优先于账本);无账 → created(不许判 stale);
    /// 未装 + .lnk 在场 → stale;桌面取不到 → failed。
    #[test]
    fn state_matrix_over_desktop_and_record() {
        let root = tmp("state");
        let desktop = root.join("Desktop");
        let v1 = root.join("versions\\0.14.0");
        let v2 = root.join("versions\\0.15.0");
        std::fs::create_dir_all(&desktop).unwrap();
        std::fs::create_dir_all(&v1).unwrap();
        std::fs::create_dir_all(&v2).unwrap();
        let spec = bg_modules::airsnip::spec();
        let ok: Result<PathBuf, String> = Ok(desktop.clone());
        let rec = |target: &Path| Record {
            target: target.to_string_lossy().into_owned(),
            lnk: String::new(),
            created_at: "0".into(),
            version: "0.14.0".into(),
        };
        let lnk = desktop.join("AirSnip 轻截.lnk");
        let exe1 = v1.join("airsnip.exe");
        let exe2 = v2.join("airsnip.exe");

        // 桌面没有 .lnk
        assert_eq!(state(spec, &ok, Some(&exe1), None), State::Absent);
        assert_eq!(
            state(spec, &ok, Some(&exe1), Some(&rec(&exe1))),
            State::Absent
        );

        // 有 .lnk:无账 → created(不猜 stale);账相符 → created;账不符 → stale + 带旧指向
        std::fs::write(&lnk, [0u8; 4]).unwrap();
        assert_eq!(state(spec, &ok, Some(&exe2), None), State::Created);
        assert_eq!(
            state(spec, &ok, Some(&exe2), Some(&rec(&exe2))),
            State::Created
        );
        assert_eq!(
            state(spec, &ok, Some(&exe2), Some(&rec(&exe1))),
            State::Stale {
                recorded: exe1.to_string_lossy().into_owned()
            },
            "版本换了但快捷方式还指旧 exe,必须看得出"
        );
        // 未装而 .lnk 在场 → 指向空气 = stale
        assert_eq!(
            state(spec, &ok, None, Some(&rec(&exe1))),
            State::Stale {
                recorded: exe1.to_string_lossy().into_owned()
            }
        );

        // 桌面取不到 → failed,reason 上屏
        let bad: Result<PathBuf, String> = Err("桌面路径取不到:SHGetFolderPathW code=1".into());
        let s = state(spec, &bad, Some(&exe1), None);
        assert!(matches!(s, State::Failed { .. }));
        let (tag, reason, _) = s.view();
        assert_eq!(tag, "failed");
        assert!(reason.unwrap().contains("桌面路径取不到"));

        // 状态键集合钉住(下发侧只有这四档)
        assert_eq!(State::Absent.view().0, "absent");
        assert_eq!(State::Created.view().0, "created");
        assert_eq!(
            State::Stale {
                recorded: "x".into()
            }
            .view()
            .0,
            "stale"
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// **盲区补上了**:.lnk 是**真**快捷方式时,判据走 `bg_win32::shortcut::read_shortcut`
    /// 回读的文件指向,账本只作后备。故:
    /// ① 百工无账(用户手工建的、或手工改过指向)但 .lnk 指向旧版本 → stale(旧行为:created);
    /// ② 账本写着指向新版本、文件里其实还指旧版本 → 以文件为准报 stale,`recorded` 是**文件里**那条。
    /// 成功判据落在临时目录(`create_shortcut_in` 注入目录),不碰机主桌面(档案 #32)。
    #[cfg(windows)]
    #[test]
    fn state_reads_the_real_lnk_instead_of_trusting_the_ledger() {
        let root = tmp("readback");
        let desktop = root.join("Desktop");
        std::fs::create_dir_all(&desktop).unwrap();
        let old_dir = root.join("versions").join("0.14.0");
        let new_dir = root.join("versions").join("0.15.0");
        std::fs::create_dir_all(&old_dir).unwrap();
        let exe_old = old_dir.join("airsnip.exe");
        std::fs::write(&exe_old, b"MZ").unwrap();
        let exe_new = new_dir.join("airsnip.exe"); // 不必在场:判据只比字符串

        let spec = spec_with("BgApp 回读探针", "airsnip.exe");
        let ok: Result<PathBuf, String> = Ok(desktop.clone());
        let rec = |target: &Path| Record {
            target: target.to_string_lossy().into_owned(),
            lnk: String::new(),
            created_at: "0".into(),
            version: "0.15.0".into(),
        };

        // .lnk 真指向 exe_old
        let lnk = bg_win32::shortcut::create_shortcut_in(
            &desktop,
            &spec.shortcut_name,
            &exe_old,
            &old_dir,
        )
        .expect("临时目录建快捷方式");
        assert!(lnk.is_file());

        // ① 无账 + 版本已换到 exe_new:回读说出真指向 → stale(旧实现只能报 created)
        assert_eq!(
            state(&spec, &ok, Some(&exe_new), None),
            State::Stale {
                recorded: exe_old.to_string_lossy().into_owned()
            },
            "账外 .lnk 也必须看得出还指旧 exe"
        );

        // ② 账本说指向 exe_new(与当前相符)但文件里是 exe_old → 文件为准
        assert_eq!(
            state(&spec, &ok, Some(&exe_new), Some(&rec(&exe_new))),
            State::Stale {
                recorded: exe_old.to_string_lossy().into_owned()
            },
            "回读优先于账本:账不符实必须报 stale 并带文件里的指向"
        );

        // 指向确实等于当前版本时 → created(不许误报 stale)
        assert_eq!(state(&spec, &ok, Some(&exe_old), None), State::Created);
        // 未装而 .lnk 在场 → 指向空气 = stale,且带的是文件里的指向
        assert_eq!(
            state(&spec, &ok, None, None),
            State::Stale {
                recorded: exe_old.to_string_lossy().into_owned()
            }
        );

        std::fs::remove_file(&lnk).unwrap();
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// 账本读得回来、按模块分键、坏档降级为空账不 panic。
    #[test]
    fn record_roundtrip_and_bad_file_degrades() {
        let root = tmp("record");
        let rec = Record {
            target: "D:\\v\\airsnip.exe".into(),
            lnk: "C:\\Desktop\\AirSnip 轻截.lnk".into(),
            created_at: "1764800000".into(),
            version: "0.14.0".into(),
        };
        assert!(record_for(&root, "airsnip").is_none(), "缺档 = 无记录");
        remember(&root, "airsnip", &rec).unwrap();
        remember(
            &root,
            "openidea",
            &Record {
                version: "1.0.0".into(),
                ..rec.clone()
            },
        )
        .unwrap();
        assert_eq!(record_for(&root, "airsnip").unwrap(), rec);
        assert_eq!(record_for(&root, "openidea").unwrap().version, "1.0.0");
        // 坏档:按空账走(展示面信息不许把总览打挂)
        std::fs::write(store_path(&root), b"{ not json").unwrap();
        assert!(record_for(&root, "airsnip").is_none());
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// 失败分类三档(hanxi 无对应结构,百工新增:回执要能说出"卡在哪一步")。
    #[test]
    fn failure_classification_three_buckets() {
        let spec = bg_modules::airsnip::spec();
        let desktop = classify(
            &bg_win32::Error::Win32 {
                api: "SHGetFolderPathW",
                code: 1,
            },
            spec,
        );
        assert!(matches!(desktop, Failure::Desktop(_)));
        assert!(desktop.reason().contains("桌面"));

        let missing = classify(
            &bg_win32::Error::Win32 {
                api: "CreateDesktopShortcut(target 不存在)",
                code: 2,
            },
            spec,
        );
        assert!(matches!(missing, Failure::MissingTarget(_)));
        assert!(
            missing.reason().contains("下载"),
            "COM 侧发现目标不在也要说『请先下载』,不许露错误码:{}",
            missing.reason()
        );

        for api in [
            "IPersistFile::Save",
            "CoCreateInstance(CLSID_ShellLink)",
            "IShellLinkW::SetPath",
        ] {
            let denied = classify(&bg_win32::Error::Win32 { api, code: 5 }, spec);
            assert!(matches!(denied, Failure::Denied(_)), "{api} 属写被拒档");
        }
        let encoding = classify(
            &bg_win32::Error::Encoding("快捷方式名含路径分隔符或冒号,拒绝写出目录边界".into()),
            spec,
        );
        assert!(matches!(encoding, Failure::Denied(_)));
        let notwired = classify(
            &bg_win32::Error::NotWired {
                api: "SHGetFolderPathW",
            },
            spec,
        );
        assert!(matches!(notwired, Failure::Desktop(_)));
    }
}
