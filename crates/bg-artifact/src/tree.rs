//! Tree:versions/<module>/<entry>_<ver>/ 的事务目录。
//! 落位=staging→rename;半包清理=journal 恢复时执行。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::spec::Spec;
use crate::Result;

/// 单条已安装版本的账本(meta.json,形状继承 hanxi artifact.Meta)。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Meta {
    pub module: String,
    pub version: String,
    /// 上游 release 标识(tag / asset url 哈希)
    pub origin: String,
    pub installed_at: String,
    /// 相对 module 根的 exe 路径(落位完成后的实际值)
    pub exe: PathBuf,
    pub sha256: Option<String>,
    /// 导入兜底安装(非下载链)标记
    pub imported: bool,
}

/// 一个模块的版本树视图。
pub struct Tree {
    pub root: PathBuf,
    pub spec: &'static Spec,
}

impl Tree {
    pub fn open(root: PathBuf, spec: &'static Spec) -> Self {
        Self { root, spec }
    }

    /// 已安装版本,降序(versioncmp)。
    pub fn list(&self) -> Result<Vec<Meta>> {
        todo!("波0:扫目录读 meta.json 排序")
    }

    /// 事务安装:staging 解包 → 锚点定位 → rename 落位 → 写 meta.json。
    /// 任何一步失败:staging 清理,旧版本原封不动。
    pub fn install(&self, _archive: &Path, _meta_src: &Meta) -> Result<PathBuf> {
        todo!("波0:journal.begin → unpack → commit")
    }

    /// 本地导入兜底(已有目录/绿色包)。
    pub fn import(&self, _src_dir: &Path) -> Result<PathBuf> {
        todo!("波0")
    }

    /// 卸载 + 残留清理(quirks 决定是否动注册表/数据,方言回调注入)。
    pub fn uninstall(&self, _version: &str) -> Result<()> {
        todo!("波0")
    }
}
