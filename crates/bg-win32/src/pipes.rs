//! 命名管道信使(quicklook 优雅退出 / papertodo 命令协议)。
//! 服务端跑独立线程,消息转 mpsc 给 bg-process。

use std::path::Path;

use crate::{Error, Result};

pub struct PipeServer {
    pub name: String,
}

impl PipeServer {
    /// `\\.\pipe\<name>`;接收循环体是闭包以免泄漏线程语义。
    pub fn start(_name: &str, _on_message: fn(&str)) -> Result<Self> {
        Err(Error::NotWired {
            api: "CreateNamedPipeW",
        })
    }
}

pub fn send(_pipe: &str, _payload: &str) -> Result<()> {
    Err(Error::NotWired {
        api: "CallNamedPipe",
    })
}

/// netsh/wmic 等 CLI 代理(不属 unsafe,但 Win32 生态归口在此)。
pub fn run_hidden(_exe: &Path, _args: &[&str]) -> Result<String> {
    Err(Error::NotWired {
        api: "CreateProcessW(CREATE_NO_WINDOW)",
    })
}
