//! Fetch:版本列表 + 下载(双核缓存/镜像回退,摘要校验)。

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::spec::Source;
use crate::Result;

/// 上游发布条目(归一化后;GitHub/site 两核都折到这里)。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Release {
    pub version: String,
    pub pre_release: bool,
    pub published_at: Option<String>,
    pub assets: Vec<Asset>,
    /// 正文(变更点,雷达详情用)
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: Option<u64>,
    /// sha256(GitHub 无则走 sidecar/官网校验页通道,双核的"第二核")
    pub sha256: Option<String>,
}

/// 拉版本列表:命中 TTL 缓存则不回源;失败走 mirror 列表。
/// 返回按 [`crate::versioncmp`] 降序。
pub async fn releases(_source: &Source) -> Result<Vec<Release>> {
    todo!("波0:GitHub API + 缓存;fixture 平移 parseReleasesBody")
}

/// 下载到临时文件 + 摘要校验;断网/坏摘要/半包三路径有测试。
pub async fn download_to(_url: &str, _sha256: Option<&str>, _dest: &Path) -> Result<()> {
    todo!("波0:reqwest 流式 + sha2 增量")
}
