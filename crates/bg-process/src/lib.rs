//! bg-process —— 托管进程的唯一启停面(ARCHITECTURE §2:JobObject 语义 1:1)。
//! Guard 不知道"模块"概念,只认 exe+规则;模块级编排在 bg-modules/bg-app。

pub mod guard;
pub mod logpump;
pub mod messenger;
pub mod msghost;
pub mod ports;
pub mod ready;
pub mod status;
/// 外部实例结束的编排层(引擎在 `bg_win32::terminate`;本层只管调用 + 审计落日志)。
pub mod terminate;

pub use guard::Guard;
pub use logpump::{ChannelSink, LogSink, PumpLine};
pub use status::{InstanceState, Lifecycle};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Win32(#[from] bg_win32::Error),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("信使/状态机拒绝: {0}")]
    Refused(String),
}

pub type Result<T> = std::result::Result<T, Error>;
