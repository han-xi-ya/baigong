//! 流控背压(SPIKE S5 落点):日志/进度等高频事件合并投递。
//! 策略:环形缓冲上限 + 16ms flush 批 + 溢出计数(UI 显"N 行已折叠")。

use std::collections::VecDeque;

use crate::Event;

#[derive(Debug)]
pub struct Backpressure {
    pub capacity: usize,
    ring: VecDeque<Event>,
    dropped: u64,
}

impl Backpressure {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            ring: VecDeque::with_capacity(capacity),
            dropped: 0,
        }
    }

    /// 入队;超容按"保留最新、计数丢弃"策略(LogStream 虚拟列表可折叠)。
    pub fn push(&mut self, ev: Event) {
        if self.ring.len() >= self.capacity {
            self.ring.pop_front();
            self.dropped += 1;
        }
        self.ring.push_back(ev);
    }

    /// 一次 flush 取走整批(UI 侧合并为一次模型更新)。
    pub fn drain(&mut self) -> (Vec<Event>, u64) {
        let dropped = std::mem::take(&mut self.dropped);
        (self.ring.drain(..).collect(), dropped)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_keeps_latest() {
        let mut bp = Backpressure::new(2);
        for i in 0..3 {
            bp.push(Event::LogLine {
                module: "m".into(),
                level: 0,
                line: format!("L{i}"),
            });
        }
        let (batch, dropped) = bp.drain();
        assert_eq!(batch.len(), 2);
        assert_eq!(dropped, 1);
    }
}
