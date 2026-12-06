use many_ai_time::adapter::{Adapter, ClaudeAdapter};
use many_ai_time::error::ParseError;
use std::path::PathBuf;

fn fixture_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/claude")
}

#[test]
fn parses_regular_claude_session() {
    let adapter = ClaudeAdapter::with_root(fixture_root());
    let path = fixture_root().join("projects/sample/session-abc.jsonl");
    let session = adapter.parse_file(&path).expect("parse");
    assert_eq!(session.project.as_deref(), Some("sample"));
    assert_eq!(session.event_count, 3);
    assert_eq!(session.duration().as_secs(), 60);
}

#[test]
fn parses_subagent_claude_session() {
    let adapter = ClaudeAdapter::with_root(fixture_root());
    let path = fixture_root().join("projects/sample/sub-session/chat.jsonl");
    let session = adapter.parse_file(&path).expect("parse");
    assert_eq!(session.project.as_deref(), Some("sample"));
    assert_eq!(session.event_count, 2);
    assert_eq!(session.duration().as_secs(), 30);
}

#[test]
fn empty_file_returns_empty_error() {
    let adapter = ClaudeAdapter::with_root(fixture_root());
    let tmp = tempfile::NamedTempFile::new().expect("tempfile");
    let err = adapter.parse_file(tmp.path()).unwrap_err();
    assert!(matches!(err, ParseError::EmptyFile { .. }));
}

#[test]
fn invalid_json_returns_json_error() {
    let adapter = ClaudeAdapter::with_root(fixture_root());
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("broken.jsonl");
    std::fs::write(&path, "not-json-at-all\n").unwrap();
    let err = adapter.parse_file(&path).unwrap_err();
    assert!(matches!(err, ParseError::Json { .. }));
}
