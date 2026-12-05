//! 退出编排:kill_tree 全托管 → journal 收尾(顺序定型;runtime 随 Core drop 关停)。

use std::sync::Arc;

use crate::bootstrap;
use crate::Core;

pub fn orchestrate(core: &Arc<Core>) {
    // 雷达先收手:避免退出途中还在打上游/发事件
    core.radar_stop
        .store(true, std::sync::atomic::Ordering::Relaxed);
    // Guard 全数终结:JobObject kill-on-close(S4:孤儿=0)
    bootstrap::kill_all_guards(&core.guards);
    // 在跑安装登记表必须是空的:`installctl::Ticket` 的 Drop 负责摘牌,这里非空只有两种来路
    // —— 要么安装任务被硬中断(退出比落终态快),要么某条出口漏摘。两种都得响一声:
    // 残留的位在下次启动后会被新单的 begin 覆盖并置取消,表现为"装到一半自己停了",
    // 没有这条日志就查不到源头(与 #17/#18 同族:静默的中间态最会骗人)。
    match crate::installctl::inflight() {
        0 => tracing::debug!("退出编排:安装登记表干净"),
        n => tracing::warn!(n, "退出编排:仍有在跑安装登记未摘牌"),
    }
    // journal 收尾:无未提交事务则应无账本;有 = 半包,下次启动 recover 清理
    match bg_artifact::journal::Journal::open(&core.versions_root) {
        Ok(j) if j.ops.is_empty() => tracing::info!("退出编排:journal 干净"),
        Ok(j) => tracing::warn!(
            pending = j.ops.len(),
            "退出编排:存在未提交事务,启动时将清理"
        ),
        Err(e) => tracing::error!(%e, "退出编排:journal 读取失败"),
    }
}
