pub mod claude;
pub mod codex;

pub use claude::ClaudeAdapter;
pub use codex::CodexAdapter;

use crate::error::{ParseError, ParseErrorKind, ScanError};
use crate::types::{EventSource, Session};
use serde::Serialize;
use std::path::{Path, PathBuf};

pub trait Adapter {
    fn source(&self) -> EventSource;

    fn roots(&self) -> Vec<PathBuf>;

    fn parse_file(&self, path: &Path) -> Result<Session, ParseError>;
}

pub fn home_dir() -> Option<PathBuf> {
    dirs::home_dir()
}

/// Read an environment variable that names a directory. An empty value is
/// treated as unset.
pub(crate) fn env_dir(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// Where a source's base directory came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootOrigin {
    /// Named by a CLI flag such as `--claude-dir`.
    Flag(&'static str),
    /// Named by an environment variable such as `CLAUDE_CONFIG_DIR`.
    Env(&'static str),
    /// The built-in default under the home directory.
    Default,
}

impl RootOrigin {
    /// An explicit root that does not exist is an error; a default root that
    /// does not exist means the agent is simply not installed.
    pub fn is_explicit(self) -> bool {
        !matches!(self, RootOrigin::Default)
    }

    /// The flag or variable name, or `"default"`. Never a path.
    pub fn label(self) -> &'static str {
        match self {
            RootOrigin::Flag(name) | RootOrigin::Env(name) => name,
            RootOrigin::Default => "default",
        }
    }
}

/// One source to scan: its adapter, its base directory (the directory the
/// flag, variable or default names; `roots()` live under it) and where that
/// directory came from.
pub struct ScanTarget {
    pub adapter: Box<dyn Adapter>,
    pub base_dir: PathBuf,
    pub origin: RootOrigin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceStatus {
    /// The base directory exists and was scanned.
    Scanned,
    /// The default base directory does not exist: the agent is not installed.
    /// This is a normal, complete outcome.
    NotInstalled,
    /// The default base directory exists but cannot be read.
    RootUnreadable,
}

/// Per-source counts. Holds no paths and no file content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SourceDiagnostics {
    pub source: &'static str,
    /// `--claude-dir`, `CLAUDE_CONFIG_DIR`, `default`, ...
    pub root_from: &'static str,
    pub status: SourceStatus,
    /// Session files parsed successfully.
    pub ok: usize,
    /// Session files read but with broken content; dropped from the report.
    pub malformed: usize,
    /// Files or directories that could not be read; dropped from the report.
    pub unreadable: usize,
    /// Valid session files without timestamped events (nothing to count).
    pub no_events: usize,
    /// Session directories under an existing base directory that do not exist.
    pub roots_missing: usize,
}

impl SourceDiagnostics {
    fn new(source: EventSource, origin: RootOrigin) -> Self {
        Self {
            source: source.as_str(),
            root_from: origin.label(),
            status: SourceStatus::Scanned,
            ok: 0,
            malformed: 0,
            unreadable: 0,
            no_events: 0,
            roots_missing: 0,
        }
    }

    fn record(&mut self, kind: ParseErrorKind) {
        match kind {
            ParseErrorKind::Unreadable => self.unreadable += 1,
            ParseErrorKind::Malformed => self.malformed += 1,
            ParseErrorKind::NoEvents => self.no_events += 1,
        }
    }

    /// True when nothing that exists was dropped from the report.
    pub fn is_complete(&self) -> bool {
        self.status != SourceStatus::RootUnreadable && self.malformed == 0 && self.unreadable == 0
    }

    /// True when this source deserves a line on stderr.
    pub fn needs_notice(&self) -> bool {
        self.status != SourceStatus::Scanned || !self.is_complete() || self.ok == 0
    }
}

#[derive(Debug)]
pub struct ScanOutcome {
    pub sessions: Vec<Session>,
    pub sources: Vec<SourceDiagnostics>,
}

impl ScanOutcome {
    pub fn is_complete(&self) -> bool {
        self.sources.iter().all(SourceDiagnostics::is_complete)
    }
}

enum DirState {
    Dir,
    NotFound,
    NotDir,
    Error(std::io::ErrorKind),
}

fn dir_state(path: &Path) -> DirState {
    match std::fs::metadata(path) {
        Ok(m) if m.is_dir() => DirState::Dir,
        Ok(_) => DirState::NotDir,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => DirState::NotFound,
        Err(e) => DirState::Error(e.kind()),
    }
}

/// Scan every target. Fails only when an explicitly named base directory is
/// missing or unusable; everything else is counted in the diagnostics.
pub fn scan(targets: &[ScanTarget]) -> Result<ScanOutcome, ScanError> {
    let mut sessions = Vec::new();
    let mut sources = Vec::with_capacity(targets.len());
    for target in targets {
        let origin = target.origin;
        let mut diag = SourceDiagnostics::new(target.adapter.source(), origin);
        match dir_state(&target.base_dir) {
            DirState::Dir => {
                for root in target.adapter.roots() {
                    match dir_state(&root) {
                        DirState::Dir => {
                            scan_root(target.adapter.as_ref(), &root, &mut sessions, &mut diag)
                        }
                        DirState::NotFound => diag.roots_missing += 1,
                        DirState::NotDir | DirState::Error(_) => diag.unreadable += 1,
                    }
                }
            }
            DirState::NotFound if origin.is_explicit() => {
                return Err(ScanError::RootNotFound {
                    origin: origin.label(),
                })
            }
            DirState::NotFound => diag.status = SourceStatus::NotInstalled,
            DirState::NotDir if origin.is_explicit() => {
                return Err(ScanError::RootNotDirectory {
                    origin: origin.label(),
                })
            }
            DirState::Error(kind) if origin.is_explicit() => {
                return Err(ScanError::RootUnreadable {
                    origin: origin.label(),
                    kind,
                })
            }
            DirState::NotDir | DirState::Error(_) => diag.status = SourceStatus::RootUnreadable,
        }
        sources.push(diag);
    }
    Ok(ScanOutcome { sessions, sources })
}

fn scan_root(
    adapter: &dyn Adapter,
    root: &Path,
    sessions: &mut Vec<Session>,
    diag: &mut SourceDiagnostics,
) {
    for entry in walkdir::WalkDir::new(root) {
        let entry = match entry {
            Ok(entry) => entry,
            Err(_) => {
                diag.unreadable += 1;
                continue;
            }
        };
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("jsonl") {
            continue;
        }
        match adapter.parse_file(path) {
            Ok(session) => {
                diag.ok += 1;
                sessions.push(session);
            }
            Err(e) => diag.record(e.kind()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::TimestampMs;
    use tempfile::tempdir;

    /// Parses by file content: "bad" is malformed, "empty" has no events,
    /// anything else is a session.
    struct FakeAdapter {
        roots: Vec<PathBuf>,
    }

    impl Adapter for FakeAdapter {
        fn source(&self) -> EventSource {
            EventSource::Unknown
        }

        fn roots(&self) -> Vec<PathBuf> {
            self.roots.clone()
        }

        fn parse_file(&self, path: &Path) -> Result<Session, ParseError> {
            let body = std::fs::read_to_string(path).map_err(|e| ParseError::Io {
                path: path.to_path_buf(),
                source: e,
            })?;
            match body.as_str() {
                "bad" => Err(ParseError::Json {
                    path: path.to_path_buf(),
                    line: 1,
                    source: serde_json::from_str::<serde_json::Value>("bad").unwrap_err(),
                }),
                "empty" => Err(ParseError::EmptyFile {
                    path: path.to_path_buf(),
                }),
                _ => Ok(Session {
                    source: EventSource::Unknown,
                    project: None,
                    path: path.to_path_buf(),
                    min_ts: TimestampMs::new(0),
                    max_ts: TimestampMs::new(0),
                    event_count: 1,
                }),
            }
        }
    }

    /// A target whose single session directory is `base/sessions`.
    fn target(base: &Path, origin: RootOrigin) -> ScanTarget {
        ScanTarget {
            adapter: Box::new(FakeAdapter {
                roots: vec![base.join("sessions")],
            }),
            base_dir: base.to_path_buf(),
            origin,
        }
    }

    #[test]
    fn missing_default_root_is_not_installed() {
        let dir = tempdir().expect("tempdir");
        let t = target(&dir.path().join("absent"), RootOrigin::Default);
        let out = scan(std::slice::from_ref(&t)).expect("scan");
        assert!(out.sessions.is_empty());
        assert_eq!(out.sources[0].status, SourceStatus::NotInstalled);
        assert!(out.is_complete());
    }

    #[test]
    fn missing_flag_root_is_an_error() {
        let dir = tempdir().expect("tempdir");
        let t = target(&dir.path().join("absent"), RootOrigin::Flag("--x-dir"));
        let err = scan(std::slice::from_ref(&t)).unwrap_err();
        assert!(matches!(err, ScanError::RootNotFound { origin: "--x-dir" }));
        assert!(!err.to_string().contains(&*dir.path().to_string_lossy()));
    }

    #[test]
    fn missing_env_root_is_an_error() {
        let dir = tempdir().expect("tempdir");
        let t = target(&dir.path().join("absent"), RootOrigin::Env("X_HOME"));
        assert!(matches!(
            scan(std::slice::from_ref(&t)),
            Err(ScanError::RootNotFound { origin: "X_HOME" })
        ));
    }

    #[test]
    fn explicit_root_that_is_a_file_is_an_error() {
        let dir = tempdir().expect("tempdir");
        let file = dir.path().join("file");
        std::fs::write(&file, b"").unwrap();
        let t = target(&file, RootOrigin::Flag("--x-dir"));
        assert!(matches!(
            scan(std::slice::from_ref(&t)),
            Err(ScanError::RootNotDirectory { .. })
        ));
    }

    #[test]
    fn existing_base_without_session_dir_is_empty_not_error() {
        let dir = tempdir().expect("tempdir");
        let t = target(dir.path(), RootOrigin::Flag("--x-dir"));
        let out = scan(std::slice::from_ref(&t)).expect("scan");
        let d = &out.sources[0];
        assert_eq!(d.status, SourceStatus::Scanned);
        assert_eq!(d.roots_missing, 1);
        assert_eq!(d.ok, 0);
        assert!(d.is_complete());
        assert!(d.needs_notice());
    }

    #[test]
    fn empty_session_dir_scans_to_zero() {
        let dir = tempdir().expect("tempdir");
        std::fs::create_dir(dir.path().join("sessions")).unwrap();
        let t = target(dir.path(), RootOrigin::Default);
        let out = scan(std::slice::from_ref(&t)).expect("scan");
        let d = &out.sources[0];
        assert_eq!((d.ok, d.roots_missing), (0, 0));
        assert!(out.is_complete());
    }

    #[test]
    fn picks_up_jsonl_files_and_skips_others() {
        let dir = tempdir().expect("tempdir");
        let sessions = dir.path().join("sessions");
        let nested = sessions.join("nested");
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::write(sessions.join("a.jsonl"), b"ok").unwrap();
        std::fs::write(sessions.join("b.txt"), b"ok").unwrap();
        std::fs::write(nested.join("c.jsonl"), b"ok").unwrap();
        let t = target(dir.path(), RootOrigin::Default);
        let out = scan(std::slice::from_ref(&t)).expect("scan");
        assert_eq!(out.sessions.len(), 2);
        assert_eq!(out.sources[0].ok, 2);
    }

    #[test]
    fn counts_malformed_and_no_event_files_separately() {
        let dir = tempdir().expect("tempdir");
        let sessions = dir.path().join("sessions");
        std::fs::create_dir(&sessions).unwrap();
        std::fs::write(sessions.join("ok.jsonl"), b"ok").unwrap();
        std::fs::write(sessions.join("bad.jsonl"), b"bad").unwrap();
        std::fs::write(sessions.join("empty.jsonl"), b"empty").unwrap();
        let t = target(dir.path(), RootOrigin::Default);
        let out = scan(std::slice::from_ref(&t)).expect("scan");
        let d = &out.sources[0];
        assert_eq!((d.ok, d.malformed, d.no_events, d.unreadable), (1, 1, 1, 0));
        assert_eq!(out.sessions.len(), 1);
        assert!(!out.is_complete());
    }

    #[test]
    fn io_invalid_data_counts_as_malformed() {
        let err = ParseError::Io {
            path: PathBuf::from("x.jsonl"),
            source: std::io::Error::new(std::io::ErrorKind::InvalidData, "utf8"),
        };
        assert_eq!(err.kind(), ParseErrorKind::Malformed);
        let err = ParseError::Io {
            path: PathBuf::from("x.jsonl"),
            source: std::io::Error::new(std::io::ErrorKind::PermissionDenied, "denied"),
        };
        assert_eq!(err.kind(), ParseErrorKind::Unreadable);
    }

    #[test]
    fn home_dir_resolves_on_this_host() {
        assert!(home_dir().is_some());
    }
}
