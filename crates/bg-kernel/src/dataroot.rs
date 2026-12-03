//! 数据根解析:便携优先(exe 同盘 `baigongdata/`),否则 `%APPDATA%\baigongdata`。
//! 首启检测旧根 `hanxi` → 只探测、只报告,**搬家动作在 bg-app 迁移向导**(波 4)。
//! 纪律:解析失败绝不静默降级(REFACTOR §2 硬性纪律 4)。

use std::path::{Path, PathBuf};

use crate::{Error, Product, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootKind {
    /// exe 旁边有 `baigongdata/` → 便携模式
    Portable,
    /// `%APPDATA%\baigongdata`
    Roaming,
}

#[derive(Debug)]
pub struct DataRoot {
    pub kind: RootKind,
    pub path: PathBuf,
    /// 检测到的旧 `hanxi` 根(存在且非空才算);迁移向导的输入
    pub legacy: Option<PathBuf>,
}

impl DataRoot {
    pub fn versions(&self) -> PathBuf {
        self.path.join("versions")
    }
    pub fn state(&self) -> PathBuf {
        self.path.join("state")
    }
    pub fn history(&self) -> PathBuf {
        self.path.join("history")
    }
    pub fn logs(&self) -> PathBuf {
        self.path.join("logs")
    }

    /// ARCHITECTURE §5 目录骨架;首启建目录是幂等的。
    pub fn ensure_layout(&self) -> Result<()> {
        for dir in [
            self.path.clone(),
            self.versions(),
            self.state(),
            self.history(),
            self.logs(),
        ] {
            std::fs::create_dir_all(&dir).map_err(|source| Error::Io { path: dir, source })?;
        }
        Ok(())
    }
}

pub fn resolve(product: &Product) -> Result<DataRoot> {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."));

    let portable = exe_dir.join(product.data_dir);
    let (kind, path) = if portable.is_dir() {
        (RootKind::Portable, portable)
    } else {
        let appdata = std::env::var("APPDATA")?;
        (
            RootKind::Roaming,
            PathBuf::from(appdata).join(product.data_dir),
        )
    };

    let legacy = detect_legacy(product, &exe_dir);
    Ok(DataRoot { kind, path, legacy })
}

/// 旧根探测:便携 `hanxi/` 或 `%APPDATA%\hanxi`,目录存在且含内容才算。
fn detect_legacy(product: &Product, exe_dir: &Path) -> Option<PathBuf> {
    let candidates = [
        exe_dir.join(product.legacy_data_dir),
        std::env::var("APPDATA")
            .ok()
            .map(|a| PathBuf::from(a).join(product.legacy_data_dir))?,
    ];
    candidates.into_iter().find(|p| {
        p.is_dir()
            && std::fs::read_dir(p)
                .map(|mut r| r.next().is_some())
                .unwrap_or(false)
    })
}
