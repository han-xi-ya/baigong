//! 路由:命令通道 + 事件多播。装配根 bg-app 消费命令、驱动 flush 定时器,
//! 本 crate 无窗、无 IO、不认识 Registry —— 纯传输面。
//!
//! 日志/进度按 **module 分路**进 [`LogFlow`](每路独立环形+折叠计数):一个实例的
//! 日志风暴不许把另一个实例的行挤掉(共享单环时 frpc 10 万行/秒会把 ddns-go 的
//! 每行都折叠掉;hanxi 是每引擎一环 —— piik/frpc 各自持有 `logs`,此处对齐)。

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use tokio::sync::{broadcast, mpsc};

use crate::envelope::{Command, Event};
use crate::flow::{FlowConfig, FlowStats, LineMask, LogFlow, Pushed};

/// 无名下模块的批量事件兜底路(理论上到不了:所有缓冲变体都带 module)。
const MISC: &str = "\u{0}misc";

/// UI 订阅端;每窗口/每方言页各一路。
pub struct Subscriber {
    rx: broadcast::Receiver<Event>,
    /// 总线溢出跳过的条数(Lagged)。环形→总线容量已论证不会溢出(router.rs::new),
    /// 一旦非零 = 有旁路直发洪峰,必须可见,不许静默吞。
    lagged: u64,
}

impl Subscriber {
    /// UI 主线程泵:非阻塞取一条。总线报 Lagged 时**记账并继续**,不让 while 泵
    /// 因一次滞后错误提前停摆(旧实现 try_recv().ok() 把 Lagged 当 None,当帧余批全废)。
    pub fn try_recv(&mut self) -> Option<Event> {
        loop {
            match self.rx.try_recv() {
                Ok(ev) => return Some(ev),
                Err(broadcast::error::TryRecvError::Lagged(n)) => self.lagged += n,
                Err(broadcast::error::TryRecvError::Empty)
                | Err(broadcast::error::TryRecvError::Closed) => return None,
            }
        }
    }

    /// 取走并清零滞后计数(诊断/UI 注记用)。
    pub fn take_lagged(&mut self) -> u64 {
        std::mem::take(&mut self.lagged)
    }
}

pub struct Router {
    tx: broadcast::Sender<Event>,
    cmds: mpsc::Sender<Command>,
    flows: Mutex<HashMap<String, LogFlow>>,
    /// 生产时钟基准(单调毫秒;测试用显式 *_at 变体注入假时钟,零真 sleep)。
    epoch: Instant,
}

impl Router {
    /// 返回 (路由, 命令接收端) —— 接收端由装配根 bg-app 的 dispatch 循环消费。
    pub fn new(cmd_cap: usize) -> (Arc<Router>, mpsc::Receiver<Command>) {
        let (tx, _) = broadcast::channel(1024);
        let (cmd_tx, cmd_rx) = mpsc::channel(cmd_cap);
        (
            Arc::new(Self {
                tx,
                cmds: cmd_tx,
                flows: Mutex::new(HashMap::new()),
                epoch: Instant::now(),
            }),
            cmd_rx,
        )
    }

    /// UI 侧投递命令的句柄。
    pub fn command_sender(&self) -> mpsc::Sender<Command> {
        self.cmds.clone()
    }

    pub fn subscribe(&self) -> Subscriber {
        Subscriber {
            rx: self.tx.subscribe(),
            lagged: 0,
        }
    }

    pub fn now_ms(&self) -> u64 {
        self.epoch.elapsed().as_millis() as u64
    }

    // ── 代际 / 脱敏接线(bg-process 起泵处调用) ──────────────────

    /// 该路当前代。起泵线程启动时取走,随每行交回。
    pub fn generation(&self, module: &str) -> u64 {
        self.flows
            .lock()
            .unwrap()
            .entry(module.into())
            .or_default()
            .generation()
    }

    /// 进程重启/重连:抬该路一代并返回新代;此前在途的旧泵行到达即被拒(hanxi
    /// `instance.go:576` `e.run == run` 判据的整数化)。
    pub fn next_generation(&self, module: &str) -> u64 {
        self.flows
            .lock()
            .unwrap()
            .entry(module.into())
            .or_default()
            .restart()
    }

    /// 注册该路行级脱敏(默认恒等)。契约:凡是要进环形缓冲/事件的行,明文必须先过钩子
    /// —— 百工侧口令类输出照 hanxi machine.go:77-84 在**入环前**置换。
    pub fn set_mask(&self, module: &str, mask: LineMask) {
        self.flows
            .lock()
            .unwrap()
            .entry(module.into())
            .or_default()
            .set_mask(mask);
    }

    // ── 生产侧 ────────────────────────────────────────────────────

    /// 托管进程输出一行的正式入口(代际守卫 + 脱敏 + 截断 + 折叠,全在 LogFlow 内)。
    /// 返回 `Pushed` 供泵自检;无论结果如何都**立即返回** —— 调用方是读子进程管道
    /// 的线程,任何等待都会把回压传回被托管进程。
    pub fn emit_log(
        &self,
        module: &str,
        gen: u64,
        level: u8,
        line: impl Into<String>,
        now_ms: u64,
    ) -> Pushed {
        let mut flows = self.flows.lock().unwrap();
        let flow = flows.entry(module.to_string()).or_default();
        flow.push_line(gen, now_ms, module, level, line)
    }

    /// 同 [`Router::emit_log`],用生产时钟盖戳的便捷壳。
    pub fn emit_log_now(
        &self,
        module: &str,
        gen: u64,
        level: u8,
        line: impl Into<String>,
    ) -> Pushed {
        self.emit_log(module, gen, level, line, self.now_ms())
    }

    /// 高吞吐通道(既有 API):日志/进度先入分路环形,pump 定时器取批(S5)。
    /// LogLine 走完整行级闸(脱敏→截断→折叠),代取当前值(不带守卫的兼容口 ——
    /// 需要守卫的生产者请用 [`Router::emit_log`])。
    pub fn emit_buffered(&self, ev: Event) {
        let now = self.now_ms();
        let key = flow_key(&ev).to_string();
        let mut flows = self.flows.lock().unwrap();
        let flow = flows.entry(key).or_default();
        match ev {
            Event::LogLine {
                module,
                level,
                line,
            } => {
                let gen = flow.generation();
                flow.push_line(gen, now, &module, level, line);
            }
            other => flow.push_event(now, other),
        }
    }

    /// 低频事件直发(状态变化/雷达结果/回执)。**不经行级闸** —— 带秘密的行禁走此口
    /// (hanxi 教训:OnLog 即前端可见;这里 emit 连折叠账都不记,只用于平台级事件)。
    pub fn emit(&self, ev: Event) {
        let _ = self.tx.send(ev);
    }

    // ── 消费侧 ────────────────────────────────────────────────────

    /// bg-app 16ms 泵(Slint Timer 对应物)调用:全部环形缓冲 → 总线(无条件清批,
    /// 兼容既有 pump.rs)。返回各路新增折叠数之和(UI 显"N 行已折叠")。
    pub fn pump(&self) -> u64 {
        self.pump_at(self.now_ms(), true)
    }

    /// 双触发泵:只投递到点(due)的批,未到的留在环里。`force_all = true` 等价于
    /// pump()。bg-app 若接入假时钟/异步定时器可用本口;返回值为投递后各路折叠增量之和。
    pub fn pump_due(&self, now_ms: u64) -> u64 {
        self.pump_at(now_ms, false)
    }

    fn pump_at(&self, now_ms: u64, force_all: bool) -> u64 {
        let mut dropped = 0;
        let mut batches: Vec<Vec<Event>> = Vec::new();
        {
            let mut flows = self.flows.lock().unwrap();
            for flow in flows.values_mut() {
                let taken = if force_all {
                    Some(flow.drain())
                } else {
                    flow.drain_if_due(now_ms)
                };
                if let Some((batch, d)) = taken {
                    dropped += d;
                    if !batch.is_empty() {
                        batches.push(batch);
                    }
                }
            }
        }
        // 总线投递移出锁外:broadcast::send 只克隆事件,不在临界区里做。
        for batch in batches {
            for ev in batch {
                let _ = self.tx.send(ev);
            }
        }
        dropped
    }

    /// 取批但不投递(测试/自定义节流)。
    pub fn flush(&self) -> (Vec<Event>, u64) {
        let mut out = Vec::new();
        let mut dropped = 0;
        let mut flows = self.flows.lock().unwrap();
        for flow in flows.values_mut() {
            let (batch, d) = flow.drain();
            dropped += d;
            out.extend(batch);
        }
        (out, dropped)
    }

    // ── 观测(S5 断言与折叠注记的数据源) ──────────────────────────

    /// 各路累计账本(单调计数;hold/hold_bytes 为即时驻留)。
    pub fn stats(&self, module: &str) -> FlowStats {
        self.flows
            .lock()
            .unwrap()
            .get(module)
            .map(LogFlow::stats)
            .unwrap_or_default()
    }

    /// 全部路驻留行数之和(测试:突发下内存有界的直接断言点)。
    pub fn hold(&self) -> usize {
        self.flows.lock().unwrap().values().map(LogFlow::hold).sum()
    }

    /// 全部路驻留行文本字节之和。
    pub fn hold_bytes(&self) -> usize {
        self.flows
            .lock()
            .unwrap()
            .values()
            .map(LogFlow::hold_bytes)
            .sum()
    }

    /// 按路配置覆盖(Router::new 走默认常量;方言实例要不同容量时用)。
    pub fn configure(&self, module: &str, cfg: FlowConfig) {
        let mut flows = self.flows.lock().unwrap();
        flows.insert(module.to_string(), LogFlow::new(cfg));
    }
}

/// 分路键:带 module 的缓冲变体进各自的路,其余进兜底路。
fn flow_key(ev: &Event) -> &str {
    match ev {
        Event::LogLine { module, .. }
        | Event::Progress { module, .. }
        | Event::InstallTarget { module, .. }
        | Event::Instance { module, .. }
        | Event::Module { module, .. }
        | Event::HostedReply { module, .. } => module,
        _ => MISC,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn per_module_flows_do_not_evict_each_other() {
        let (router, _rx) = Router::new(4);
        router.configure(
            "a",
            FlowConfig {
                capacity: 4,
                flush_threshold: 4,
                ..Default::default()
            },
        );
        router.configure(
            "b",
            FlowConfig {
                capacity: 4,
                flush_threshold: 4,
                ..Default::default()
            },
        );
        // a 路风暴 100 行,不得折叠 b 路的行
        for i in 0..100 {
            router.emit_buffered(Event::LogLine {
                module: "a".into(),
                level: 0,
                line: format!("a{i}"),
            });
        }
        router.emit_buffered(Event::LogLine {
            module: "b".into(),
            level: 0,
            line: "b0".into(),
        });
        assert_eq!(router.stats("a").dropped, 96);
        assert_eq!(router.stats("b").dropped, 0);
        assert_eq!(router.stats("b").hold, 1);
    }

    #[test]
    fn pump_delivers_and_reports_drop_delta_once() {
        let (router, _rx) = Router::new(4);
        router.configure(
            "m",
            FlowConfig {
                capacity: 2,
                flush_threshold: 2,
                ..Default::default()
            },
        );
        for i in 0..4 {
            router.emit_buffered(Event::LogLine {
                module: "m".into(),
                level: 0,
                line: format!("L{i}"),
            });
        }
        let dropped_first = router.pump();
        assert_eq!(dropped_first, 2);
        // 折叠增量已随批交付,不得重复报
        assert_eq!(router.pump(), 0);
        assert_eq!(router.stats("m").dropped, 2);
    }

    #[test]
    fn generation_and_mask_wire_through() {
        let (router, _rx) = Router::new(4);
        let g = router.generation("piik");
        let mask: LineMask = Arc::new(|l| l.replace("pw=hunter2", "pw=***"));
        router.set_mask("piik", mask);
        assert_eq!(
            router.emit_log("piik", g, 0, "set pw=hunter2 ok", 0),
            Pushed::Accepted
        );
        let g2 = router.next_generation("piik");
        // 旧代泵迟到一行:拒收
        assert_eq!(
            router.emit_log("piik", g, 0, "ghost line", 1),
            Pushed::Stale
        );
        let (batch, _) = router.flush();
        assert_eq!(batch.len(), 1);
        match &batch[0] {
            Event::LogLine { line, .. } => assert_eq!(line, "set pw=*** ok"),
            other => panic!("{other:?}"),
        }
        assert_eq!(
            router.emit_log("piik", g2, 0, "new gen", 2),
            Pushed::Accepted
        );
    }
}
