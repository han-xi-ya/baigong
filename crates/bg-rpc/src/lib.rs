//! bg-rpc —— 类型化边界,替代 wails bindings(ARCHITECTURE §2:坑#9 由 enum 天然消灭)。
//!
//! 纪律:
//! - UI 侧只发 [`Command`]、只听 [`Event`],没有字符串方法名反射;
//! - 托管三件套走通用 [`HostedCommand`](7 个),方言才单独列;
//! - 日志流等高频事件过 [`flow`] 背压闸(S5:10万行/秒不 OOM 不掉帧)——每 module
//!   一路 [`flow::LogFlow`] 环形,批量按"16ms 窗口 + 256 行阈值"双触发下发,
//!   脱敏/截断/代际守卫都在入环前生效;
//! - 本 crate 只做传输面,派发逻辑在装配根 bg-app(避免反向依赖 bg-modules)。

pub mod envelope;
pub mod flow;
pub mod router;

pub use envelope::{Command, Event, HostedCommand, Reply, ThemeMode};
pub use flow::{
    FlowConfig, FlowStats, LineMask, LogFlow, Pushed, DEFAULT_CAPACITY, FLUSH_THRESHOLD,
    FLUSH_WINDOW_MS, MAX_LINE_BYTES, TRUNCATED_MARK,
};
pub use router::{Router, Subscriber};
