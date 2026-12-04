//! bg-artifact —— 托管引擎(ARCHITECTURE §1/§3;REFACTOR §2 纪律 2:
//! 事务/校验逻辑只准在本 crate,模块方言不得绕过)。
//!
//! 四大件:
//! - **[`spec`]** —— 模块差异面的数据描述(repo/asset/tree/process/update/quirks);
//! - **[`fetch`]** —— 版本列表拉取 + 摘要双核(GitHub API / 官网 feed,镜像回退);
//! - **[`tree`]** —— versions/&lt;module&gt;/&lt;entry&gt;_&lt;ver&gt; 事务目录(落位/回滚);
//! - **[`journal`]** —— 崩溃恢复账本(强杀测试是 M4 验收项)。
//!
//! 骨架期:类型全部定型,函数体是 todo 边界;fixture 测试从 Go 版逐字节平移(§6)。

pub mod fetch;
pub mod journal;
pub mod msix;
pub mod packagecache;
pub mod releaseinfo;
pub mod spec;
pub mod tree;
pub mod unpack;
pub mod versioncmp;

pub use spec::{AssetRule, Layout, ProcessRule, Quirks, RadarPolicy, Spec, UpdateRule};
pub use tree::{Meta, Tree};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("下载失败: {url} ({reason})")]
    Fetch { url: String, reason: String },
    #[error("摘要不符: expect={expect} got={got}")]
    DigestMismatch { expect: String, got: String },
    /// ZipSlip 闸(继承 hanxi 安全设计)
    #[error("解包越界: {entry} → 目标 {target} 在落位根之外")]
    ZipSlip { entry: String, target: String },
    #[error("布局锚点缺失: 找 {anchor},解出 {} 项", .found.len())]
    AnchorMissing { anchor: String, found: Vec<String> },
    #[error("事务冲突: {0}")]
    Tx(String),
    #[error("io {}: {source}", .path.display())]
    Io {
        path: std::path::PathBuf,
        source: std::io::Error,
    },
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Kernel(#[from] bg_kernel::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

impl From<std::io::Error> for Error {
    fn from(source: std::io::Error) -> Self {
        Self::Io {
            path: std::path::PathBuf::new(),
            source,
        }
    }
}
