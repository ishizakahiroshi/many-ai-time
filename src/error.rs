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

/// Coarse classification of a [`ParseError`], used for diagnostics counts.
///
/// Diagnostics are built from this kind only, never from the error's
/// `Display` text, because that text contains absolute paths.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseErrorKind {
    /// The file could not be opened or read.
    Unreadable,
    /// The file was read but its content is broken (bad JSON, bad timestamp,
    /// invalid UTF-8).
    Malformed,
    /// The file is valid but holds no timestamped events.
    NoEvents,
}

impl ParseError {
    pub fn kind(&self) -> ParseErrorKind {
        match self {
            ParseError::Io { source, .. } if source.kind() == std::io::ErrorKind::InvalidData => {
                ParseErrorKind::Malformed
            }
            ParseError::Io { .. } => ParseErrorKind::Unreadable,
            ParseError::Json { .. } | ParseError::MissingTimestamp { .. } => {
                ParseErrorKind::Malformed
            }
            ParseError::EmptyFile { .. } => ParseErrorKind::NoEvents,
        }
    }
}

/// A log root the user named explicitly (CLI flag or environment variable)
/// is unusable. `origin` is the flag or variable name, never the path.
#[derive(Debug, Error)]
pub enum ScanError {
    #[error("{origin}: directory not found")]
    RootNotFound { origin: &'static str },

    #[error("{origin}: not a directory")]
    RootNotDirectory { origin: &'static str },

    #[error("{origin}: directory cannot be read: {kind}")]
    RootUnreadable {
        origin: &'static str,
        kind: std::io::ErrorKind,
    },
}
