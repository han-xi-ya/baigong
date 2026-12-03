//! 信使协议编解码(ARCHITECTURE §1:src/msghost.rs)。
//! 三种上游协议:quicklook 命名管道、papertodo WM_COPYDATA、openidea 端口探活。
//! Win32 投递/接收原语在 bg-win32,这里只做字节/结构语义。

use crate::Error;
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

/// COPYDATA 载荷:dwData 判别码 + UTF-16 载荷(REFACTOR §1 协议字段)。
///
/// **未接线,且刻意不提前造**:当前没有任何模块走 WM_COPYDATA(airsnip 走
/// `Messenger::WinCommand` 直投消息窗,见 bg-process::guard)。dwData 判别码与
/// 载荷编码是**上游私有协议**,必须按首个需要它的模块(papertodo 类)的实证协议写,
/// 猜一套等于给未来埋雷。这里只保证:调用即明确失败,绝不 panic、绝不假成功。
pub fn encode_copydata(_cmd: &Command) -> crate::Result<(usize, String)> {
    Err(Error::Refused(
        "WM_COPYDATA 编解码未接线(等首个需要它的模块按实证协议补)".into(),
    ))
}

/// 管道一行 → 命令。同上:词表是上游私有(papertodo show/hide/exit 三家各异),
/// 未接线时如实拒绝,不 panic。
pub fn decode_pipe_line(_line: &str) -> crate::Result<Command> {
    Err(Error::Refused(
        "命名管道信使解码未接线(等首个需要它的模块按实证协议补)".into(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 判据:未接线的信使面必须"明确失败",而不是 `todo!()`  panic 或假成功。
    #[test]
    fn unwired_messengers_refuse_instead_of_panicking() {
        let enc = encode_copydata(&Command::Show);
        assert!(enc.is_err(), "未接线不得返回 Ok");
        assert!(
            enc.unwrap_err().to_string().contains("未接线"),
            "错误话术要说明缺什么"
        );
        let dec = decode_pipe_line("show");
        assert!(dec.is_err(), "未接线不得返回 Ok");
        assert!(dec.unwrap_err().to_string().contains("未接线"));
    }
}
