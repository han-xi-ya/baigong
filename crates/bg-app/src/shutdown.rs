//! 退出编排:关窗→托盘分流(波1)→ kill_tree 全托管 → journal 收尾。
//! 骨架:顺序在此定型;Guard 注册表进 bg-process 接线后替换 todo 日志。

use bg_kernel::dataroot::DataRoot;

use crate::Core;

pub fn orchestrate(core: &Core, root: &DataRoot) {
    // Guard 注册表(波0接线)后:for g in guards { g.kill_tree() }
    // —— JobObject kill-on-close 兜底(S4 判据:孤儿=0)
    tracing::info!("退出编排:托管进程终结");
    // journal 收尾:无未提交事务则应无账本;有 = 半包,下次启动 recover 清理
    match bg_artifact::journal::Journal::open(&root.versions()) {
        Ok(j) if j.ops.is_empty() => tracing::info!("退出编排:journal 干净"),
        Ok(j) => tracing::warn!(
            pending = j.ops.len(),
            "退出编排:存在未提交事务,启动时将清理"
        ),
        Err(e) => tracing::error!(%e, "退出编排:journal 读取失败"),
    }
    let _ = &core.runtime;
}
