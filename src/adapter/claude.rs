use crate::adapter::{Adapter, RootOrigin};
use crate::error::ParseError;
use crate::types::{EventSource, Session, TimestampMs};
use std::io::BufRead;
use std::path::{Path, PathBuf};

pub const ENV_VAR: &str = "CLAUDE_CONFIG_DIR";

pub struct ClaudeAdapter {
    root: PathBuf,
}

impl ClaudeAdapter {
    pub fn new() -> Self {
        Self::detect().0
    }

    /// Resolve the root from `CLAUDE_CONFIG_DIR`, else `~/.claude`, and say
    /// which one was used.
    pub fn detect() -> (Self, RootOrigin) {
        if let Some(root) = super::env_dir(ENV_VAR) {
            return (Self { root }, RootOrigin::Env(ENV_VAR));
        }
        let root = super::home_dir()
            .map(|h| h.join(".claude"))
            .unwrap_or_else(|| PathBuf::from(".claude"));
        (Self { root }, RootOrigin::Default)
    }

    pub fn with_root(root: PathBuf) -> Self {
        Self { root }
    }

    /// The base directory (the one `--claude-dir` names).
    pub fn root(&self) -> &Path {
        &self.root
    }

    fn projects_dir(&self) -> PathBuf {
        self.root.join("projects")
    }
}

impl Default for ClaudeAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl Adapter for ClaudeAdapter {
    fn source(&self) -> EventSource {
        EventSource::Claude
    }

    fn roots(&self) -> Vec<PathBuf> {
        vec![self.projects_dir()]
    }

    fn parse_file(&self, path: &Path) -> Result<Session, ParseError> {
        let file = std::fs::File::open(path).map_err(|e| ParseError::Io {
            path: path.to_path_buf(),
            source: e,
        })?;
        let reader = std::io::BufReader::new(file);

        let mut min_ts: Option<TimestampMs> = None;
        let mut max_ts: Option<TimestampMs> = None;
        let mut event_count: usize = 0;

        for (idx, line) in reader.lines().enumerate() {
            let line = line.map_err(|e| ParseError::Io {
                path: path.to_path_buf(),
                source: e,
            })?;
            if line.trim().is_empty() {
                continue;
            }
            let value: serde_json::Value =
                serde_json::from_str(&line).map_err(|e| ParseError::Json {
                    path: path.to_path_buf(),
                    line: idx + 1,
                    source: e,
                })?;
            let Some(ts_str) = value.get("timestamp").and_then(|v| v.as_str()) else {
                continue;
            };
            let ts =
                TimestampMs::from_iso8601(ts_str).map_err(|_| ParseError::MissingTimestamp {
                    path: path.to_path_buf(),
                    line: idx + 1,
                })?;
            min_ts = Some(min_ts.map_or(ts, |m| m.min(ts)));
            max_ts = Some(max_ts.map_or(ts, |m| m.max(ts)));
            event_count += 1;
        }

        let (min, max) = match (min_ts, max_ts) {
            (Some(a), Some(b)) => (a, b),
            _ => {
                return Err(ParseError::EmptyFile {
                    path: path.to_path_buf(),
                })
            }
        };

        Ok(Session {
            source: EventSource::Claude,
            project: extract_project_from_path(path),
            path: path.to_path_buf(),
            min_ts: min,
            max_ts: max,
            event_count,
        })
    }
}

pub fn extract_project_from_path(path: &Path) -> Option<String> {
    let mut current = path.parent()?;
    loop {
        let parent = current.parent()?;
        if parent.file_name().and_then(|n| n.to_str()) == Some("projects") {
            return current.file_name()?.to_str().map(|s| s.to_string());
        }
        current = parent;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_project_from_regular_layout() {
        let p = PathBuf::from("/tmp/u/.claude/projects/my-proj/abc.jsonl");
        assert_eq!(extract_project_from_path(&p).as_deref(), Some("my-proj"));
    }

    #[test]
    fn extract_project_from_subagent_layout() {
        let p = PathBuf::from("/tmp/u/.claude/projects/my-proj/session-xyz/chat.jsonl");
        assert_eq!(extract_project_from_path(&p).as_deref(), Some("my-proj"));
    }

    #[test]
    fn extract_project_returns_none_when_no_projects_segment() {
        let p = PathBuf::from("/tmp/foo/bar.jsonl");
        assert!(extract_project_from_path(&p).is_none());
    }

    #[test]
    fn roots_uses_projects_subdir_of_root() {
        let adapter = ClaudeAdapter::with_root(PathBuf::from("/tmp/claude-x"));
        assert_eq!(
            adapter.roots(),
            vec![PathBuf::from("/tmp/claude-x/projects")]
        );
    }
}
