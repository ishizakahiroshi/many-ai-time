pub mod claude;
pub mod codex;

pub use claude::ClaudeAdapter;
pub use codex::CodexAdapter;

use crate::error::ParseError;
use crate::types::{EventSource, Session};
use std::path::{Path, PathBuf};

pub trait Adapter {
    fn source(&self) -> EventSource;

    fn roots(&self) -> Vec<PathBuf>;

    fn parse_file(&self, path: &Path) -> Result<Session, ParseError>;
}

pub fn home_dir() -> Option<PathBuf> {
    dirs::home_dir()
}

pub fn scan_all(adapters: &[Box<dyn Adapter>]) -> Vec<Session> {
    let mut sessions = Vec::new();
    for adapter in adapters {
        for root in adapter.roots() {
            if !root.exists() {
                continue;
            }
            for entry in walkdir::WalkDir::new(&root)
                .into_iter()
                .filter_map(Result::ok)
            {
                if !entry.file_type().is_file() {
                    continue;
                }
                let path = entry.path();
                if path.extension().and_then(|s| s.to_str()) != Some("jsonl") {
                    continue;
                }
                if let Ok(session) = adapter.parse_file(path) {
                    sessions.push(session);
                }
            }
        }
    }
    sessions
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::TimestampMs;
    use tempfile::tempdir;

    struct UnusedAdapter {
        roots: Vec<PathBuf>,
    }

    impl Adapter for UnusedAdapter {
        fn source(&self) -> EventSource {
            EventSource::Unknown
        }

        fn roots(&self) -> Vec<PathBuf> {
            self.roots.clone()
        }

        fn parse_file(&self, path: &Path) -> Result<Session, ParseError> {
            Ok(Session {
                source: EventSource::Unknown,
                project: None,
                path: path.to_path_buf(),
                min_ts: TimestampMs::new(0),
                max_ts: TimestampMs::new(0),
                event_count: 0,
            })
        }
    }

    #[test]
    fn scan_all_returns_empty_for_nonexistent_roots() {
        let adapter: Box<dyn Adapter> = Box::new(UnusedAdapter {
            roots: vec![PathBuf::from("/path/that/does/not/exist/xyz")],
        });
        let sessions = scan_all(std::slice::from_ref(&adapter));
        assert!(sessions.is_empty());
    }

    #[test]
    fn scan_all_returns_empty_for_empty_directory() {
        let dir = tempdir().expect("tempdir");
        let adapter: Box<dyn Adapter> = Box::new(UnusedAdapter {
            roots: vec![dir.path().to_path_buf()],
        });
        let sessions = scan_all(std::slice::from_ref(&adapter));
        assert!(sessions.is_empty());
    }

    #[test]
    fn scan_all_picks_up_jsonl_files_and_skips_others() {
        let dir = tempdir().expect("tempdir");
        std::fs::write(dir.path().join("a.jsonl"), b"").unwrap();
        std::fs::write(dir.path().join("b.txt"), b"").unwrap();
        let nested = dir.path().join("nested");
        std::fs::create_dir(&nested).unwrap();
        std::fs::write(nested.join("c.jsonl"), b"").unwrap();

        let adapter: Box<dyn Adapter> = Box::new(UnusedAdapter {
            roots: vec![dir.path().to_path_buf()],
        });
        let sessions = scan_all(std::slice::from_ref(&adapter));
        assert_eq!(sessions.len(), 2);
    }

    #[test]
    fn home_dir_resolves_on_this_host() {
        assert!(home_dir().is_some());
    }
}
