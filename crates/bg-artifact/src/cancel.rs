//! 取消令牌(D33/B8):下载段与解包段共用的零依赖中断位。
//!
//! 为什么自己造而不用 `tokio_util::sync::CancellationToken`:`select!` 只能打断
//! **正在 await 的 future**,而生产路径是 `spawn_blocking` 里的一段同步 ureq 读循环
//! (fetch.rs)——future 早在 blocking 段之外,取消位必须能被同步循环逐块读到。
//! 顺带成立:D18 发布体积预算,零新依赖。
//!
//! 红线:
//! - 本类型只回答"该不该收手"一件事。进度、结果、重试次数各有各的通道,不许往这里塞;
//! - `is_cancelled()` 是**纯谓词**(无副作用、可重复调用、可只读共享),
//!   "第 N 次检查就翻脸"那类测试机关一律不许长在它身上(要机关就去
//!   `unpack::Gate` 那条接缝注入);
//! - 命中取消必须上抛 [`Error::Cancelled`],不得折进 `Error::Fetch`:
//!   上层话术要分「已取消」与「失败」(D33 验收:取消后界面回到可操作且不误报故障)。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use crate::{Error, Result};

/// 取消响应粒度:`pause()` 每次最多睡这么久就醒来查位。
/// 依据:GUI 按下"取消"到下载/解包真正停手,上界 = 一个块(fetch 64 KiB)或 25 ms;
/// 再小就把退避睡成了忙轮询,再大就不是"随时强制取消"了。
const PAUSE_TICK: Duration = Duration::from_millis(25);

/// 一次性取消位。`Clone` 共享同一位(Arc),所以"同一个任务的多个段"天然同进退;
/// 反过来,**不同任务各拿各的令牌**,取消 A 不会误伤 B。
#[derive(Debug, Clone, Default)]
pub struct Cancel {
    flag: Arc<AtomicBool>,
}

impl Cancel {
    pub fn new() -> Self {
        Self::default()
    }

    /// 置位(幂等;任意线程可调 —— 装配根的"取消"按钮就是这条路)。
    pub fn cancel(&self) {
        // 单向 latch:Relaxed 足够(没有"取消之前发生的写必须可见"这类配对契约,
        // 各检查点只会因为它而**停止**新动作,已写出的字节由回滚段负责清)。
        self.flag.store(true, Ordering::Relaxed);
    }

    /// 纯谓词:只读,无副作用。
    pub fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::Relaxed)
    }

    /// 检查点:亮即 [`Error::Cancelled`]。写法 `cancel.check()?`。
    pub fn check(&self) -> Result<()> {
        if self.is_cancelled() {
            Err(Error::Cancelled)
        } else {
            Ok(())
        }
    }

    /// 可打断的睡眠(同址重试的退避用它)。返回 `Err(Cancelled)` = 睡到一半被叫停,
    /// 调用方**直接上抛**即可:这既满足"取消在重试边界生效",也不会把一次退避
    /// 误记成"又一轮失败"。
    pub fn pause(&self, d: Duration) -> Result<()> {
        let mut left = d;
        while !left.is_zero() {
            self.check()?;
            let step = left.min(PAUSE_TICK);
            std::thread::sleep(step);
            left -= step;
        }
        // 末段再查一次:睡眠期间亮的位不该拖到下一轮检查点才生效
        self.check()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 分档话术的前提:Cancelled 与网络失败/摘要不符是**不同变体**,
    /// `to_string()` 不许撞成同一句(否则 UI 只能显示"失败",D33 白做)。
    #[test]
    fn cancelled_is_its_own_bucket() {
        let c = Cancel::new();
        assert!(!c.is_cancelled());
        assert!(c.check().is_ok());
        c.cancel();
        c.cancel(); // 幂等
        assert!(c.is_cancelled());
        let e = c.check().unwrap_err();
        assert!(
            matches!(e, Error::Cancelled),
            "取消必须落在 Cancelled 档: {e}"
        );
        assert_eq!(e.to_string(), "已取消");
        let io = Error::Io {
            path: Default::default(),
            source: std::io::Error::other("链路断"),
        };
        assert_ne!(
            e.to_string(),
            io.to_string(),
            "「已取消」不许与故障同句,否则 UI 分不出档"
        );
    }

    /// Clone 共享同一位;另一个 Clone 置位,原令牌必须立刻看见(Arc 而非值拷贝)。
    #[test]
    fn clone_shares_one_bit() {
        let a = Cancel::new();
        let b = a.clone();
        b.cancel();
        assert!(
            a.is_cancelled(),
            "Clone 必须是同一位,否则下载段收不到解包段的取消"
        );
    }

    /// 跨线程可见 + pause 能被叫醒(退避段卡死 = "随时取消"落空)。
    #[test]
    fn cross_thread_and_pause_interruptible() {
        let c = Cancel::new();
        let other = c.clone();
        std::thread::spawn(move || other.cancel());
        // 置位可能已在对端完成,也可能晚于本次读:两者都不算失败,只验"最终一致"
        let _ = c.is_cancelled();
        for _ in 0..200 {
            if c.is_cancelled() {
                break;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(c.check().is_err());
        let t = std::time::Instant::now();
        let e = c.pause(Duration::from_secs(30)).unwrap_err();
        assert!(matches!(e, Error::Cancelled));
        assert!(
            t.elapsed() < PAUSE_TICK * 4,
            "取消后还在睡: {:?}",
            t.elapsed()
        );
    }
}
