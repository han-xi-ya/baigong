use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("io {}: {source}", .path.display())]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("json {}: {source}", .path.display())]
    Json {
        path: PathBuf,
        source: serde_json::Error,
    },
    #[error("数据根不可用: {0}")]
    NoDataRoot(String),
    #[error(transparent)]
    Env(#[from] std::env::VarError),
}

pub type Result<T> = std::result::Result<T, Error>;
