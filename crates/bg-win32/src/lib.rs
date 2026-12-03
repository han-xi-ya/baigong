//! bg-win32 —— unsafe 只准出现在本 crate(REFACTOR §2 硬性纪律 1)。
//! 对外一律纯 Rust 类型(isize 句柄/String/PathBuf),`windows` 类型不得泄漏出边界。
//!
//! 分两档:
//! - **已接通**(证明 windows crate 链路与边界设计):single_instance、dpapi;
//! - **波 0 待接线**(签名即边界,实现返回 [`error::Error::NotWired`]):
//!   tray/jobobject/process/window/pipes/registry/elevate。

pub mod dpapi;
pub mod elevate;
pub mod error;
pub mod handle;
pub mod jobobject;
pub mod pipes;
pub mod process;
pub mod registry;
pub mod single_instance;
pub mod tray;
pub mod window;

pub use error::{Error, Result};
pub use handle::OwnedHandle;

/// 各模块信使/托盘统一用的自定义消息基址(hanxi WM_APP 系列平移)。
pub const WM_APP_BASE: u32 = 0x8000;
