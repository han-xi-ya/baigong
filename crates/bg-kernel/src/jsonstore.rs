//! 统一 JSON 账本读写:state/<module>.json、meta.json 全走这里。
//! 写必须原子(tmp + rename),对应 hanxi jsonstore 语义。

use std::path::Path;

use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::{Error, Result};

pub fn load_json<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let text = std::fs::read_to_string(path).map_err(|source| Error::Io {
        path: path.to_path_buf(),
        source,
    })?;
    serde_json::from_str(&text).map_err(|source| Error::Json {
        path: path.to_path_buf(),
        source,
    })
}

/// 原子写:`path.tmp` → rename。崩溃不留半文件(坑 #159 族教训)。
pub fn save_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|source| Error::Io {
            path: dir.to_path_buf(),
            source,
        })?;
    }
    let tmp = path.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(value).map_err(|source| Error::Json {
        path: tmp.clone(),
        source,
    })?;
    std::fs::write(&tmp, text).map_err(|source| Error::Io {
        path: tmp.clone(),
        source,
    })?;
    std::fs::rename(&tmp, path).map_err(|source| Error::Io {
        path: path.to_path_buf(),
        source,
    })
}

/// 读旧写新的迁移入口(兼容读 hanxi 文件,波 4 向导用)。首版先占签名。
pub fn migrate_if_present<T: DeserializeOwned + Serialize>(
    legacy: Option<&Path>,
    target: &Path,
    upgrade: fn(serde_json::Value) -> serde_json::Result<T>,
) -> Result<bool> {
    let Some(legacy) = legacy.filter(|p| p.exists()) else {
        return Ok(false);
    };
    if target.exists() {
        return Ok(false); // 新根已有,不覆盖;冲突报告归迁移向导
    }
    let raw: serde_json::Value = load_json(legacy)?;
    let value: T = upgrade(raw).map_err(|source| Error::Json {
        path: legacy.to_path_buf(),
        source,
    })?;
    save_json(target, &value)?;
    Ok(true)
}
