use crate::adapter::{Adapter, RootOrigin};
use crate::error::ParseError;
use crate::types::{EventSource, Session, TimestampMs};
use std::io::BufRead;
use std::path::{Path, PathBuf};

pub const ENV_VAR: &str = "CODEX_HOME";

pub struct CodexAdapter {
    root: PathBuf,
}

impl CodexAdapter {
    pub fn new() -> Self {
        Self::detect().0
    }

    /// Resolve the root from `CODEX_HOME`, else `~/.codex`, and say which
    /// one was used.
    pub fn detect() -> (Self, RootOrigin) {
        if let Some(root) = super::env_dir(ENV_VAR) {
            return (Self { root }, RootOrigin::Env(ENV_VAR));
        }
        let root = super::home_dir()
            .map(|h| h.join(".codex"))
            .unwrap_or_else(|| PathBuf::from(".codex"));
        (Self { root }, RootOrigin::Default)
    }

    pub fn with_root(root: PathBuf) -> Self {
        Self { root }
    }

    /// The base directory (the one `--codex-dir` names).
    pub fn root(&self) -> &Path {
        &self.root
    }
}

impl Default for CodexAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl Adapter for CodexAdapter {
    fn source(&self) -> EventSource {
        EventSource::Codex
    }

    fn roots(&self) -> Vec<PathBuf> {
        vec![
            self.root.join("sessions"),
            self.root.join("archived_sessions"),
        ]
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
        let mut current_cwd: Option<String> = None;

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

            if let Some(ts_str) = value.get("timestamp").and_then(|v| v.as_str()) {
                if let Ok(ts) = TimestampMs::from_iso8601(ts_str) {
                    min_ts = Some(min_ts.map_or(ts, |m| m.min(ts)));
                    max_ts = Some(max_ts.map_or(ts, |m| m.max(ts)));
                    event_count += 1;
                }
            }

            let ty = value.get("type").and_then(|v| v.as_str());
            if matches!(ty, Some("session_meta") | Some("turn_context")) {
                if let Some(cwd) = value
                    .get("payload")
                    .and_then(|p| p.get("cwd"))
                    .and_then(|c| c.as_str())
                {
                    current_cwd = Some(cwd.to_string());
                }
            }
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
            source: EventSource::Codex,
            project: current_cwd,
            path: path.to_path_buf(),
            min_ts: min,
            max_ts: max,
            event_count,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roots_lists_sessions_and_archived_sessions() {
        let adapter = CodexAdapter::with_root(PathBuf::from("/tmp/codex-x"));
        assert_eq!(
            adapter.roots(),
            vec![
                PathBuf::from("/tmp/codex-x/sessions"),
                PathBuf::from("/tmp/codex-x/archived_sessions"),
            ]
        );
    }
}
