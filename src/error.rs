use std::path::PathBuf;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ParseError {
    #[error("io error reading {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("invalid json line in {path} at line {line}: {source}")]
    Json {
        path: PathBuf,
        line: usize,
        #[source]
        source: serde_json::Error,
    },

    #[error("missing or invalid timestamp in {path} at line {line}")]
    MissingTimestamp { path: PathBuf, line: usize },

    #[error("file is empty: {path}")]
    EmptyFile { path: PathBuf },
}
