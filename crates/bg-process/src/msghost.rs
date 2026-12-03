//! 信使协议编解码(ARCHITECTURE §1:src/msghost.rs)。
//! 三种上游协议:quicklook 命名管道、papertodo WM_COPYDATA、openidea 端口探活。
//! Win32 投递/接收原语在 bg-win32,这里只做字节/结构语义。

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Command {
    /// 优雅退出(quicklook)
    Quit,
    /// 显示/聚焦(papertodo)
    Show,
    /// 自定义载荷(方言模块自解释)
    Raw { kind: u32, payload: String },
}

/// COPYDATA 载荷:dwData 判别码 + UTF-16 文本(REFACTOR §1 协议字段)。
pub fn encode_copydata(_cmd: &Command) -> (usize, String) {
    todo!("波0")
}

pub fn decode_pipe_line(_line: &str) -> Option<Command> {
    todo!("波0")
}
