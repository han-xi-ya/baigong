//! 信使协议编解码(ARCHITECTURE §1:src/msghost.rs)。
//! 上游协议实测清单(2026-12-05 逐家读 hanxi 源码定案,见 DECISIONS D41/D46):
//! - **quicklook = 真命名管道客户端**:`quicklook/instance/pipes_windows.go:15`
//!   管道名 = `\\.\pipe\QuickLook.App.Pipe.` + 用户 SID(`:21-32` 现取令牌 SID),
//!   消息是行首字面量 `Quit` / `Reload`(`instance.go:28-34`,注释「与上游 PipeMessages 行首字段逐字对齐」);
//!   投递失败 → 回落强杀(`instance_test.go:264` 的冒烟就是钉这条)。
//! - **papertodo = 第二实例信使(带命令词)**:`papertodo/instance/messenger.go:10-31`
//!   同路径再拉一个实例,argv 传 `show`/`hide`/`exit`(`instance.go:101,136,145`),
//!   由上游 WPF SingleInstanceHelper 经命名管道转发给主实例;信使不 Wait、不进 Job。
//!   **旧注记「papertodo WM_COPYDATA」是未取证的字面量,作废。**
//! - **openidea = 第二实例信使(无参数)**:`openidea/instance/messenger.go:10-30`,
//!   回调无条件 show+focus;旧注记「端口探活」同样作废。
//!
//! 结论:到目前为止**没有任何模块**需要百工自己拼 WM_COPYDATA 帧 —— `encode_copydata`
//! 继续显式拒绝是对的,别为不存在的调用方造通用层。Win32 投递/接收原语在 bg-win32,
//! 这里只做字节/结构语义。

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
