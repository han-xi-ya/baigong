//! 事务 journal:versions/ 根下 `journal.json`,先记账后动手。
//! 启动时 recover():未 commit 条目 = 半包 → 清 staging(强杀安全,M4 演练项)。

use std::path::{Path, PathBuf};

use bg_kernel::jsonstore;
use serde::{Deserialize, Serialize};

use crate::Result;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Op {
    /// 正在向 staging 解包
    Unpacking {
        module: String,
        version: String,
        staging: PathBuf,
    },
    /// 正在 rename 落位
    Committing {
        module: String,
        version: String,
        staging: PathBuf,
        dest: PathBuf,
    },
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Journal {
    pub ops: Vec<Op>,
}

impl Journal {
    fn path(root: &Path) -> PathBuf {
        root.join("journal.json")
    }

    pub fn open(root: &Path) -> Result<Self> {
        let p = Self::path(root);
        if !p.exists() {
            return Ok(Self::default());
        }
        jsonstore::load_json::<Journal>(&p).map_err(|e| std::io::Error::other(e.to_string()).into())
    }

    /// 写盘先于动作(crash point A)。
    pub fn begin(&mut self, root: &Path, op: Op) -> Result<()> {
        self.ops.push(op.clone());
        jsonstore::save_json(&Self::path(root), self)?;
        Ok(())
    }

    /// 动作完成后消账(crash point B)。
    pub fn finish(&mut self, root: &Path, op: &Op) -> Result<()> {
        self.ops
            .retain(|o| std::mem::discriminant(o) != std::mem::discriminant(op));
        jsonstore::save_json(&Self::path(root), self)?;
        Ok(())
    }

    /// 启动早期调用;返回清理掉的半包数(进日志与报告)。无账本 = 0,不报错。
    pub fn recover(root: &Path) -> Result<usize> {
        let p = Self::path(root);
        if !p.exists() {
            return Ok(0);
        }
        let j: Journal = jsonstore::load_json(&p)?;
        let n = j.ops.len();
        for op in &j.ops {
            let staging = match op {
                Op::Unpacking { staging, .. } | Op::Committing { staging, .. } => staging,
            };
            if staging.exists() {
                std::fs::remove_dir_all(staging)?;
            }
        }
        std::fs::remove_file(&p)?;
        Ok(n)
    }
}
