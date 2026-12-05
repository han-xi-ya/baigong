//! 在跑安装的**取消位登记表**(D33 的装配根一半;引擎侧的位消费在 `bg_artifact::{fetch,unpack}`)。
//!
//! 形状为什么是这样:
//! - 键是 module 而不是 request_id:`Core::hosted_inflight` 已经保证**同一模块同时只有一单**
//!   (pump 侧也只给每模块记一条 pending),取消要表达的就是"这模块的装卸停下";让 UI 去追
//!   request_id 是把它不需要的东西塞进契约。真出现同模块并发(按上面不该有)就是后者覆盖
//!   前者,[`begin`] 在覆盖时先把旧位置成取消再 warn,不静默。
//! - 生命周期用 [`Ticket`] 的 `Drop` 收口,不靠调用方记得摘牌:安装链有六条出口(预检拒、
//!   下载失败、取消、摘要不符、落位失败、成功),漏一条就是"登记表里永远挂着一个死位",
//!   下一次同模块取消会打到这一位上、真在跑的那单反而取消不掉。
//! - 放进程级 static 而不进 [`crate::Core`]:与 `sizes.rs:138-142` 同一条理由 —— 现有八处
//!   `Core { … }` 构造点(main.rs + 七个集成测试)会因一个与它们职责无关的字段集体改形。
//!   百工是单实例应用(`bg_win32::single_instance::acquire` 启动即闸死),一进程一份登记表成立。
//!
//! 红线:这里绝不"代答"取消成功。[`cancel`] 找不到在跑的单就返回 `false`,命令面必须如实
//! 回执"没有在跑的安装"——把空操作报成成功,正是档案 #17/#18 那一类假账。

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering as MemOrder};
use std::sync::{LazyLock, Mutex};

use bg_artifact::Cancel;

struct Slot {
    seq: u64,
    cancel: Cancel,
}

static INFLIGHT: LazyLock<Mutex<HashMap<String, Slot>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static NEXT_SEQ: AtomicU64 = AtomicU64::new(1);

fn with_table<R>(f: impl FnOnce(&mut HashMap<String, Slot>) -> R) -> R {
    // 锁中毒 = 持锁期间 panic。登记表不是真相(真相是磁盘上的 staging 与 journal),
    // 中毒就沿用内里那份继续跑,绝不让"取消"这件事因为一次无关 panic 而永久失效。
    let mut guard = INFLIGHT.lock().unwrap_or_else(|e| e.into_inner());
    f(&mut guard)
}

/// 一单在跑登记的凭据。drop = 摘牌,所以六条出口路径都不需要额外代码。
pub struct Ticket {
    module: String,
    seq: u64,
    /// 喂给引擎侧(下载与解包共用同一位,`Cancel::clone` 共享)。
    pub cancel: Cancel,
}

impl Drop for Ticket {
    fn drop(&mut self) {
        with_table(|t| {
            // 只摘**自己那一号**:被新单覆盖过(见 begin 的 warn 分支)就不该动新单的登记。
            if t.get(&self.module).is_some_and(|s| s.seq == self.seq) {
                t.remove(&self.module);
            }
        });
    }
}

/// 开单:登记取消位并返回凭据(把 [`Ticket::cancel`] 一路传到 `fetch`/`tree.install`)。
pub fn begin(module: &str) -> Ticket {
    let seq = NEXT_SEQ.fetch_add(1, MemOrder::Relaxed);
    let cancel = Cancel::new();
    let stale = with_table(|t| {
        t.insert(
            module.to_string(),
            Slot {
                seq,
                cancel: cancel.clone(),
            },
        )
    });
    if let Some(old) = stale {
        // 上一单还挂着 = 它已不再被 pending 账本跟踪(回执丢失/任务被强杀)。
        // 先把它置成取消:那个任务若还活着,继续往磁盘写才是真危险。
        tracing::warn!(module, "安装登记表出现残位在跑单:先置取消位再覆盖");
        old.cancel.cancel();
    }
    Ticket {
        module: module.to_string(),
        seq,
        cancel,
    }
}

/// 取消一单:命中返回 true(位已翻,引擎在下一个检查点自己收手并返回 `Error::Cancelled`)。
pub fn cancel(module: &str) -> bool {
    with_table(|t| match t.get(module) {
        Some(slot) => {
            slot.cancel.cancel();
            true
        }
        None => false,
    })
}

/// 该模块是否有在跑的单(诊断与回归闸用)。
///
/// 判据**按模块**而不是数总数:登记表是进程级 static,而集成/单元测试跑在多个线程上,
/// 拿全局条数当断言会把别人的在跑单算进来(本模块第一版就这么自锁过)。
pub fn has(module: &str) -> bool {
    with_table(|t| t.contains_key(module))
}

/// 在场单数(仅供诊断打印,不许进断言 —— 理由见 [`has`])。
pub fn inflight() -> usize {
    with_table(|t| t.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 钉住三类假账:①没在跑的安装被取消却报成功;②旧单结束把**新单**的登记摘掉;
    /// ③出口忘摘牌(靠 Drop,这里连早退路径一起验)。
    #[test]
    fn cancel_only_touches_a_live_registration() {
        let module = "unit-installctl";
        assert!(!cancel(module), "无在跑单必须报 false");

        let a = begin(module);
        assert!(has(module));
        assert!(cancel(module), "在跑单必须命中");
        assert!(a.cancel.is_cancelled(), "翻位必须落到那一位上");

        // 覆盖式开单:begin 先置旧位、再登记新位
        let b = begin(module);
        assert!(!b.cancel.is_cancelled(), "新单不该生下来就被取消");

        drop(a); // 旧单收口:不许把新单的登记一起带走
        assert!(has(module), "旧句柄的 Drop 不许摘掉新单");
        assert!(cancel(module), "新单仍可被取消");
        assert!(b.cancel.is_cancelled(), "取消必须打在新单那一位上");

        drop(b);
        assert!(!has(module));
        assert!(!cancel(module), "摘牌之后再取消必须报 false");
    }

    /// 早退(模拟 `?` 直接 return)同样必须摘牌 —— 六条出口路径的通则。
    #[test]
    fn early_exit_still_unregisters() {
        let module = "unit-early-exit";
        fn inner(module: &str, early: bool) -> bool {
            let _t = begin(module);
            if early {
                return false; // 取消/预检拒等早退出口
            }
            true
        }
        assert!(!inner(module, true));
        assert!(!has(module), "早退不许在登记表里留下幽灵位");
        assert!(inner(module, false));
        assert!(!has(module));
    }
}
