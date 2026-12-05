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

    /// **销账**:确认这单没做成、半件也已经清干净(取消路径专用)→ 账上不该再挂着它。
    ///
    /// 与 [`Journal::finish`] 的分工要说清,别当成同一个函数的两个拼写:
    /// - `finish` = 成功落位后的消账,空账本留在盘上无害(`shutdown.rs` 读到
    ///   `ops.is_empty()` 报"journal 干净");
    /// - `abort` = 用户强制取消后的消账,**摘空即删账本文件** —— 对齐
    ///   `crates/bg-app/src/shutdown.rs:14` 的口径「无未提交事务则应无账本」,
    ///   也让下一次启动的 [`Journal::recover`] 不会去清理一个早已被取消者自己抹掉的幽灵。
    ///
    /// 与 finish 同样按枚举变体匹配:同一 root 下同类事务同时只有一单。
    /// 幂等:账本文件不存在 / 条目不在册,都不报错。
    pub fn abort(&mut self, root: &Path, op: &Op) -> Result<()> {
        self.ops
            .retain(|o| std::mem::discriminant(o) != std::mem::discriminant(op));
        if self.ops.is_empty() {
            match std::fs::remove_file(Self::path(root)) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(e.into()),
            }
        } else {
            jsonstore::save_json(&Self::path(root), self)?;
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn sandbox(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("bgj_{}_{}_{}", std::process::id(), tag, nanos));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn unpacking(root: &Path, version: &str) -> Op {
        Op::Unpacking {
            module: "m".into(),
            version: version.into(),
            staging: root.join(format!(".staging_{version}")),
        }
    }

    /// `abort` 摘空即删账本:主动取消不该在 shutdown 的判据里留幽灵。
    #[test]
    fn abort_removes_ledger_when_empty() {
        let root = sandbox("abort_empty");
        let op = unpacking(&root, "1.0.0");
        let mut j = Journal::open(&root).unwrap();
        j.begin(&root, op.clone()).unwrap();
        assert!(Journal::path(&root).exists());
        // 半包自己抹掉(解包段的回滚承诺),再销账
        std::fs::create_dir_all(op_staging(&op)).unwrap();
        std::fs::remove_dir_all(op_staging(&op)).unwrap();
        j.abort(&root, &op).unwrap();
        assert!(
            !Journal::path(&root).exists(),
            "无未提交事务则应无账本(shutdown.rs:14 口径)"
        );
        // 幂等:再来一次不报错(recover 也读不到东西)
        j.abort(&root, &op).unwrap();
        assert_eq!(Journal::recover(&root).unwrap(), 0);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// `abort` 只摘自己那条:同时存在的另一单(崩溃风险面)必须继续受 recover 保护。
    #[test]
    fn abort_keeps_other_pending_ops() {
        let root = sandbox("abort_two");
        let a = unpacking(&root, "1.0.0");
        let b = Op::Committing {
            module: "m".into(),
            version: "2.0.0".into(),
            staging: root.join(".staging_2.0.0"),
            dest: root.join("m_entry_2.0.0"),
        };
        let mut j = Journal::open(&root).unwrap();
        j.begin(&root, a.clone()).unwrap();
        j.begin(&root, b.clone()).unwrap();
        j.abort(&root, &a).unwrap();
        assert!(Journal::path(&root).exists(), "还有一单在途,账本不许消失");
        let back = Journal::open(&root).unwrap();
        assert_eq!(back.ops.len(), 1, "abort 只该摘自己那条");
        assert!(matches!(back.ops[0], Op::Committing { .. }));
        // recover 仍能销掉在途那单的半包
        std::fs::create_dir_all(op_staging(&b)).unwrap();
        assert_eq!(Journal::recover(&root).unwrap(), 1);
        assert!(!op_staging(&b).exists());
        assert!(!Journal::path(&root).exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// 崩溃口径(recover)不变:未 commit = 清 staging + 删账本,无账本 = 0 不报错。
    #[test]
    fn recover_cleans_half_package() {
        let root = sandbox("recover");
        assert_eq!(Journal::recover(&root).unwrap(), 0, "无账本 = 0,不该报错");
        let op = unpacking(&root, "3.0.0");
        let staging = root.join(".staging_3.0.0");
        let mut j = Journal::open(&root).unwrap();
        j.begin(&root, op).unwrap();
        std::fs::create_dir_all(&staging).unwrap();
        std::fs::write(staging.join("half.exe"), "半包".as_bytes()).unwrap();
        assert_eq!(Journal::recover(&root).unwrap(), 1);
        assert!(!staging.exists(), "半包必须清掉");
        assert!(!Journal::path(&root).exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    fn op_staging(op: &Op) -> &Path {
        match op {
            Op::Unpacking { staging, .. } | Op::Committing { staging, .. } => staging,
        }
    }
}
