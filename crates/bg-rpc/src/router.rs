//! 路由:命令通道 + 事件多播。装配根 bg-app 消费命令、驱动 flush 定时器,
//! 本 crate 无窗、无 IO、不认识 Registry —— 纯传输面。

use std::sync::{Arc, Mutex};

use tokio::sync::{broadcast, mpsc};

use crate::envelope::{Command, Event};
use crate::flow::Backpressure;

/// UI 订阅端;每窗口/每方言页各一路。
pub struct Subscriber(broadcast::Receiver<Event>);

impl Subscriber {
    /// UI 主线程泵:非阻塞取一条。
    pub fn try_recv(&mut self) -> Option<Event> {
        self.0.try_recv().ok()
    }
}

pub struct Router {
    tx: broadcast::Sender<Event>,
    cmds: mpsc::Sender<Command>,
    flow: Mutex<Backpressure>,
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
                flow: Mutex::new(Backpressure::new(2048)),
            }),
            cmd_rx,
        )
    }

    /// UI 侧投递命令的句柄。
    pub fn command_sender(&self) -> mpsc::Sender<Command> {
        self.cmds.clone()
    }

    pub fn subscribe(&self) -> Subscriber {
        Subscriber(self.tx.subscribe())
    }

    /// 高吞吐通道:日志/进度先入环形缓冲,pump 定时器取批(S5)。
    pub fn emit_buffered(&self, ev: Event) {
        self.flow.lock().unwrap().push(ev);
    }

    /// 低频事件直发(状态变化/雷达结果/回执)。
    pub fn emit(&self, ev: Event) {
        let _ = self.tx.send(ev);
    }

    /// bg-app flush 定时器(Slint Timer 16ms 对应物)调用:环形缓冲 → 总线。
    /// 返回溢出计数(UI 显"N 行已折叠")。
    pub fn pump(&self) -> u64 {
        let (batch, dropped) = self.flow.lock().unwrap().drain();
        for ev in batch {
            let _ = self.tx.send(ev);
        }
        dropped
    }

    /// 取批但不投递(测试/自定义节流)。
    pub fn flush(&self) -> (Vec<Event>, u64) {
        self.flow.lock().unwrap().drain()
    }
}
