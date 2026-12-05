//! bg-artifact —— 托管引擎(ARCHITECTURE §1/§3;REFACTOR §2 纪律 2:
//! 事务/校验逻辑只准在本 crate,模块方言不得绕过)。
//!
//! 四大件:
//! - **[`spec`]** —— 模块差异面的数据描述(repo/asset/tree/process/update/quirks);
//! - **[`fetch`]** —— 版本列表拉取 + 摘要双核(GitHub API / 官网 feed,镜像回退 + 取消/重试/预检);
//! - **[`tree`]** —— versions/&lt;module&gt;/&lt;entry&gt;_&lt;ver&gt; 事务目录(落位/回滚);
//! - **[`journal`]** —— 崩溃恢复账本(强杀测试是 M4 验收项)。
//!
//! 另有 **[`cancel`]** —— D33 的取消令牌(下载/解包两段共用,零依赖)。
//!
//! 骨架期:类型全部定型,函数体是 todo 边界;fixture 测试从 Go 版逐字节平移(§6)。

pub mod cancel;
pub mod fetch;
pub mod journal;
pub mod msix;
pub mod packagecache;
pub mod releaseinfo;
pub mod spec;
pub mod tree;
pub mod unpack;
pub mod versioncmp;

pub use cancel::Cancel;
pub use spec::{AssetRule, Layout, ProcessRule, Quirks, RadarPolicy, Spec, UpdateRule};
pub use tree::{Meta, Tree};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("下载失败: {url} ({reason})")]
    Fetch { url: String, reason: String },
    #[error("摘要不符: expect={expect} got={got}")]
    DigestMismatch { expect: String, got: String },
    /// 用户强制取消(D33)。**独立档位是硬要求**:上层话术要分「已取消」与「失败」,
    /// 折进 `Fetch` 就把"我按了停止"说成了"上游坏了",并会诱发无谓的重试/换镜像。
    #[error("已取消")]
    Cancelled,
    /// 磁盘预检不足(B8):在**任何落盘动作之前**判定并拒绝,所以这一档天然零残留。
    /// `need`/`have` 原样带上,给 UI 说"还差多少"而不是"空间不足"。
    #[error("磁盘余量不足[{stage}]: 需 {need} 字节,可用 {have} 字节 ({})", path.display())]
    NoDiskSpace {
        path: std::path::PathBuf,
        stage: crate::fetch::Stage,
        need: u64,
        have: u64,
    },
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

impl Error {
    /// 「取消」档话术的**前缀单源**(D33⑤)。
    ///
    /// 装配根把完整句子写成"`CANCELLED_PREFIX`安装 <版本>",泵按这个前缀判"这是取消、
    /// 不是故障"(不标红行、回执走中性档)。两边各抄一份字面量的话,改 Display 文案就静默
    /// 退化成"用户按了停止却被标成失败"—— 档案 #2 的病(字面量漂一个字 = 判据失效)。
    /// 下面那条闸把常量与 `Display` 钉在一起:文案改了而常量没改 = 红。
    pub const CANCELLED_PREFIX: &'static str = "已取消";
}

#[cfg(test)]
mod d33_wording {
    use super::Error;

    /// 前缀常量必须与 `Error::Cancelled` 的实际 Display 文案一致(单源的守门人)。
    #[test]
    fn cancelled_prefix_matches_display() {
        assert_eq!(
            Error::Cancelled.to_string(),
            Error::CANCELLED_PREFIX,
            "改文案必须同改 CANCELLED_PREFIX,否则装配根的取消档判据静默失效"
        );
    }

    /// 别的档位不许被前缀误判成取消(尤其"下载失败"这类真故障)。
    #[test]
    fn other_kinds_are_not_cancelled() {
        let fetch = Error::Fetch {
            url: "https://x/y.zip".into(),
            reason: "连接超时".into(),
        }
        .to_string();
        let disk = Error::NoDiskSpace {
            path: std::path::PathBuf::from("versions"),
            stage: crate::fetch::Stage::Download,
            need: 1 << 30,
            have: 1 << 20,
        }
        .to_string();
        for s in [fetch, disk] {
            assert!(
                !s.starts_with(Error::CANCELLED_PREFIX),
                "真故障档位被前缀误判成取消: {s}"
            );
        }
    }
}
