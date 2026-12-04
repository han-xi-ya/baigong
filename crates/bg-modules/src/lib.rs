//! bg-modules —— Module trait + Registry(对应 hanxi extapi.Module + catalog.go 单源)。
//!
//! 一个托管模块 = 一份 `spec.rs`(纯数据 Spec)+ 超限才写的 `mod.rs` 方言。
//! 现状统计:35 托管里约 12 个需要非空方言(ARCHITECTURE §3)。
//! 方言预算 ≤300 行由 `cargo xtask check` 的 dialect 闸门机械保证。
//!
//! 样例形态(三类各一;snipaste 已砍 D12,零方言样例看 airsnip 的 spec):
//! - **[`airsnip`]** —— 托管 + WM_COMMAND 信使方言;
//! - **[`openidea`]** —— 双通道 + COPYDATA 信使;
//! - **[`frpc`]** —— Hosted 版本面 + 方言 rpc。

pub mod registry;
pub mod trait_;

pub mod airsnip;
pub mod flclash;
pub mod frpc;
pub mod nanazip;
pub mod openidea;

// 其余 52 模块目录随波次批次在此追加 MODULES.md 对应清单。

pub use registry::{CatalogEntry, KindTag, Registration, Registry, REGISTRY_PLANNED};
pub use trait_::{Module, ModuleKind, UpdateInfo};
