#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// 签名已定、实现待波 0(spawn/tray/jobobject 等)。
    #[error("bg-win32::{api} 未接线(波 0 实现)")]
    NotWired { api: &'static str },
    #[error("win32 {api} 失败: code={code:#010X}")]
    Win32 { api: &'static str, code: u32 },
    #[error("utf16 转换失败: {0}")]
    Encoding(String),
}

pub type Result<T> = std::result::Result<T, Error>;
