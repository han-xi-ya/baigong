//! 外部实例结束的**编排层**:引擎在 [`bg_win32::terminate`](unsafe 与判据都在那里),
//! 本模块只做两件事 —— 把动作交出去,把**审计**落到运行日志。
//!
//! ## 为什么需要这一层
//! `bg-win32` 没有日志依赖(它的依赖只有 thiserror/serde/windows),而审计必须真的落盘。
//! hanxi 的做法是把留痕放在 service 层(`internal/modules/portkill/service.go:355-406` 的
//! `recordKill` 走 `history.Store`,MCP 通道再叠一层 `internal/mcp/guarded.go:353-377` 的
//! `portkillAudit` 走 slog);百工同形制:**引擎出结构化记录,编排层负责写**。
//!
//! ## 与 `Guard::stop` 的边界(不许混)
//! - [`Guard::stop`](crate::Guard::stop) 在 `Lifecycle::External` 分档**仍然直接短路**:
//!   不投 WM_CLOSE、不结束进程、只回 [`EXTERNAL_GUIDANCE`](crate::guard::EXTERNAL_GUIDANCE)
//!   指引(档案 #23 的立场原样保留,本轮没有改它一行)。
//! - 本模块是**另一个入口**:调用方必须已经拿着一个用户点名的 pid,并且已经取得
//!   [`bg_win32::terminate::TargetInfo`] 身份令牌。它不是"停止按钮"的实现,
//!   也永远不会被 `stop()` 调到。
//! - 引擎侧没有"按进程名结束"的入口(见模块头注),本层也不提供:层的存在不放宽纪律。

use bg_win32::terminate::{
    audit_record, probe_target, terminate_target, terminate_tree, AuditRecord, TargetInfo,
    TerminateError, TerminateMode, TerminateReport, TerminateScope,
};

/// 审计级别口径(hanxi 同规则:`internal/mcp/guarded.go:371-375` —— 成功 INFO,
/// 拒绝/失败/需提权一律 WARN,便于在日志里一眼筛出"当时为什么没杀掉")。
pub fn audit_level(record: &AuditRecord) -> tracing::Level {
    match record.outcome {
        "ended_gracefully" | "already_gone" => tracing::Level::INFO,
        _ => tracing::Level::WARN,
    }
}

/// 把一条审计记录写进运行日志(带单行摘要;字段都在这行里)。
fn emit(record: &AuditRecord) {
    let line = record.line();
    if audit_level(record) == tracing::Level::WARN {
        tracing::warn!(target: "audit::terminate", %line);
    } else {
        tracing::info!(target: "audit::terminate", %line);
    }
}

/// 探测身份(**只读,零副作用**):界面确认框的数据源。
/// 回显字段清单见 [`TargetInfo`] 的文档;`denied` 非空时按钮该置灰并显示原因。
pub fn probe(pid: u32) -> Result<TargetInfo, TerminateError> {
    probe_target(pid)
}

/// **显式结束单个外部实例**(子孙只报告,绝不动)。成败都写审计。
pub fn terminate_external(
    token: &TargetInfo,
    mode: TerminateMode,
    actor: &str,
) -> Result<TerminateReport, TerminateError> {
    run(token, mode, actor, TerminateScope::Single, |t, m, a| {
        terminate_target(t, m, a)
    })
}

/// **显式结束外部实例及其进程树**(独立入口,不是上面那个的开关位)。
pub fn terminate_external_tree(
    token: &TargetInfo,
    mode: TerminateMode,
    actor: &str,
) -> Result<TerminateReport, TerminateError> {
    run(token, mode, actor, TerminateScope::Tree, |t, m, a| {
        terminate_tree(t, m, a)
    })
}

/// 共同路径:调引擎 → 生成审计 → 落日志 → 原样上抛结果。
fn run(
    token: &TargetInfo,
    mode: TerminateMode,
    actor: &str,
    scope: TerminateScope,
    call: impl FnOnce(&TargetInfo, TerminateMode, &str) -> Result<TerminateReport, TerminateError>,
) -> Result<TerminateReport, TerminateError> {
    let result = call(token, mode, actor);
    // 拒绝与失败同样成条(Q3 口径:回看"当时为什么没杀掉"要靠这条)
    emit(&audit_record(token, actor, mode, scope, &result));
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn token(pid: u32, name: &str, path: Option<&str>) -> TargetInfo {
        TargetInfo {
            pid,
            name: name.to_string(),
            image_path: path.map(str::to_string),
            started_at: None,
            parent_pid: Some(1),
            siblings_with_same_name: Vec::new(),
            descendants: Vec::new(),
            presence: bg_win32::terminate::Presence::Alive,
            top_windows: 0,
            denied: None,
            identity_notes: Vec::new(),
        }
    }

    /// **审计级别口径**:成功/已退 = INFO,拒绝/需提权/身份不足/失败 = WARN。
    /// 这条是日志可筛性的前提(照 hanxi `guarded.go:371-375` 的同款映射)。
    #[test]
    fn audit_level_splits_success_from_denial() {
        let t = token(4321, "airsnip_it.exe", Some("d:\\a\\airsnip_it.exe"));
        let level_of = |outcome: &'static str| {
            let mut rec = audit_record(
                &t,
                "test",
                TerminateMode::Immediate,
                TerminateScope::Single,
                &Err(TerminateError::Protected {
                    pid: t.pid,
                    reason: bg_win32::terminate::DenyReason::SelfProcess,
                }),
            );
            rec.outcome = outcome;
            audit_level(&rec)
        };
        assert_eq!(level_of("ended_gracefully"), tracing::Level::INFO);
        assert_eq!(level_of("already_gone"), tracing::Level::INFO);
        for bad in [
            "denied",
            "need_elevation",
            "identity_refused",
            "failed",
            "forced",
        ] {
            assert_eq!(
                level_of(bad),
                tracing::Level::WARN,
                "{bad} 必须是 WARN,否则日志里筛不出没杀干净的那批"
            );
        }
    }

    /// 被名单拒时:本层**同样不动进程**,且错误原样上抛(不许吞成"成功")。
    /// 目标是本进程自己 —— 若闸被绕过,`is_alive` 这条断言立刻红。
    #[test]
    fn denied_target_is_refused_and_process_survives() {
        let me = std::process::id();
        let t = token(me, "baigong.exe", Some("c:\\baigong\\baigong.exe"));
        let err =
            terminate_external(&t, TerminateMode::Immediate, "test").expect_err("百工自身必须被拒");
        assert!(
            matches!(err, TerminateError::Protected { .. }),
            "该回 Protected,实得 {err}"
        );
        assert!(bg_win32::process::is_alive(me), "被拒后本进程必还在场");

        let t = token(4, "System", None);
        let err = terminate_external_tree(&t, TerminateMode::Immediate, "test")
            .expect_err("pid 4 必须被拒");
        assert!(matches!(err, TerminateError::Protected { .. }));
    }

    /// 身份不足(路径取不到)在本层也是**拒绝执行**,不是"尽力一试"。
    #[test]
    fn blind_token_is_refused() {
        let t = token(987_654, "whatever.exe", None);
        let err =
            terminate_external(&t, TerminateMode::Immediate, "test").expect_err("无路径令牌必须拒");
        assert!(
            matches!(
                err,
                TerminateError::IdentityUnavailable { .. } | TerminateError::AccessDenied { .. }
            ),
            "该归身份不足/权限档,实得 {err}"
        );
    }
}
