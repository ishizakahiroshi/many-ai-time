use many_ai_time::adapter::{Adapter, CodexAdapter};
use std::path::PathBuf;

#[test]
fn parses_new_codex_session_and_follows_latest_cwd() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/codex");
    let adapter = CodexAdapter::with_root(root.clone());
    let path = root.join("sessions/2030/01/01/rollout-abc.jsonl");
    let session = adapter.parse_file(&path).expect("parse");
    assert_eq!(session.project.as_deref(), Some("/tmp/synth/proj-b"));
    assert_eq!(session.event_count, 4);
    assert_eq!(session.duration().as_secs(), 120);
}

#[test]
fn legacy_codex_session_resolves_as_unknown_project() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/codex-legacy");
    let adapter = CodexAdapter::with_root(root.clone());
    let path = root.join("old-session.jsonl");
    let session = adapter.parse_file(&path).expect("parse");
    assert!(session.project.is_none());
    assert_eq!(session.event_count, 2);
    assert_eq!(session.duration().as_secs(), 30);
}
