//! End-to-end checks of how the binary reports missing, empty, partial and
//! uninstalled log sources. Every test builds its logs in a temp dir.

use std::path::Path;
use std::process::{Command, Output};

const OK_SESSION: &str = "{\"timestamp\":\"2030-01-01T00:00:00Z\"}\n\
                          {\"timestamp\":\"2030-01-01T00:01:00Z\"}\n";
const BROKEN_SESSION: &str = "{not json at all\n";

/// The binary with the agents' environment variables cleared, so the host's
/// real logs are never read.
fn bin() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_many-ai-time"));
    cmd.env_remove("CLAUDE_CONFIG_DIR").env_remove("CODEX_HOME");
    cmd
}

fn write(path: &Path, body: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, body).unwrap();
}

fn run(cmd: &mut Command) -> Output {
    cmd.output().expect("run many-ai-time")
}

fn stdout(o: &Output) -> String {
    String::from_utf8(o.stdout.clone()).unwrap()
}

fn stderr(o: &Output) -> String {
    String::from_utf8(o.stderr.clone()).unwrap()
}

fn json(o: &Output) -> serde_json::Value {
    serde_json::from_slice(&o.stdout).expect("stdout is JSON")
}

fn claude_csv(dir: &Path) -> Output {
    run(bin()
        .args(["--source", "claude", "--format", "csv", "--claude-dir"])
        .arg(dir))
}

// 1. Empty directory: a clean, empty report.

#[test]
fn empty_projects_dir_gives_header_only_csv() {
    let tmp = tempfile::tempdir().unwrap();
    std::fs::create_dir(tmp.path().join("projects")).unwrap();
    let out = claude_csv(tmp.path());
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert_eq!(stdout(&out), "project,date,seconds\n");
    assert!(stderr(&out).contains("claude: no sessions found"));
}

#[test]
fn empty_claude_dir_without_projects_hints_but_succeeds() {
    let tmp = tempfile::tempdir().unwrap();
    let out = claude_csv(tmp.path());
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert_eq!(stdout(&out), "project,date,seconds\n");
    assert!(stderr(&out).contains("no session directory under --claude-dir"));
}

#[test]
fn empty_dir_json_has_zero_counts() {
    let tmp = tempfile::tempdir().unwrap();
    std::fs::create_dir(tmp.path().join("projects")).unwrap();
    let out = run(bin()
        .args(["--source", "claude", "--claude-dir"])
        .arg(tmp.path()));
    assert!(out.status.success());
    let v = json(&out);
    assert_eq!(v["projects"], serde_json::json!([]));
    assert_eq!(v["diagnostics"]["complete"], true);
    assert_eq!(v["diagnostics"]["sources"][0]["source"], "claude");
    assert_eq!(v["diagnostics"]["sources"][0]["status"], "scanned");
    assert_eq!(v["diagnostics"]["sources"][0]["ok"], 0);
}

// 2. A path given explicitly that does not exist: an error, no report.

#[test]
fn missing_claude_dir_flag_is_an_error() {
    let tmp = tempfile::tempdir().unwrap();
    let out = claude_csv(&tmp.path().join("nope"));
    assert!(!out.status.success());
    assert!(out.stdout.is_empty(), "no report on error");
    let err = stderr(&out);
    assert!(err.contains("--claude-dir: directory not found"), "{err}");
    assert!(
        !err.contains(&*tmp.path().to_string_lossy()),
        "no path echoed"
    );
}

#[test]
fn missing_codex_dir_flag_is_an_error() {
    let tmp = tempfile::tempdir().unwrap();
    let out = run(bin()
        .args(["--source", "codex", "--codex-dir"])
        .arg(tmp.path().join("nope")));
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
    assert!(stderr(&out).contains("--codex-dir: directory not found"));
}

#[test]
fn missing_env_dir_is_an_error() {
    let tmp = tempfile::tempdir().unwrap();
    let out = run(bin()
        .args(["--source", "claude"])
        .env("CLAUDE_CONFIG_DIR", tmp.path().join("nope")));
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
    assert!(stderr(&out).contains("CLAUDE_CONFIG_DIR: directory not found"));
}

// 3. One good session and one broken JSONL: report the good one, count the
// broken one, keep the CSV identical.

#[test]
fn broken_jsonl_is_counted_and_csv_is_unchanged() {
    let clean = tempfile::tempdir().unwrap();
    write(&clean.path().join("projects/p/ok.jsonl"), OK_SESSION);
    let mixed = tempfile::tempdir().unwrap();
    write(&mixed.path().join("projects/p/ok.jsonl"), OK_SESSION);
    write(&mixed.path().join("projects/p/bad.jsonl"), BROKEN_SESSION);

    let clean_out = claude_csv(clean.path());
    let mixed_out = claude_csv(mixed.path());
    assert!(clean_out.status.success());
    assert!(mixed_out.status.success(), "partial read still succeeds");
    assert_eq!(clean_out.stdout, mixed_out.stdout, "CSV unchanged");
    assert!(stdout(&mixed_out).contains("p,2030-01-01,60"));
    assert!(stderr(&clean_out).is_empty(), "clean run is silent");

    let err = stderr(&mixed_out);
    assert!(
        err.contains("claude: 1 ok, 1 malformed, 0 unreadable"),
        "{err}"
    );
    assert!(!err.contains("not json"), "no log content");
    assert!(!err.contains(&*mixed.path().to_string_lossy()), "no path");
}

#[test]
fn broken_jsonl_shows_in_json_diagnostics() {
    let tmp = tempfile::tempdir().unwrap();
    write(&tmp.path().join("projects/p/ok.jsonl"), OK_SESSION);
    write(&tmp.path().join("projects/p/bad.jsonl"), BROKEN_SESSION);
    let out = run(bin()
        .args(["--source", "claude", "--claude-dir"])
        .arg(tmp.path()));
    assert!(out.status.success());
    let v = json(&out);
    assert_eq!(v["projects"][0]["total_seconds"], 60);
    assert_eq!(v["diagnostics"]["complete"], false);
    let d = &v["diagnostics"]["sources"][0];
    assert_eq!(
        (d["ok"].as_u64(), d["malformed"].as_u64()),
        (Some(1), Some(1))
    );
    assert!(!stdout(&out).contains(&*tmp.path().to_string_lossy()));
}

#[test]
fn strict_fails_after_printing_partial_report() {
    let tmp = tempfile::tempdir().unwrap();
    write(&tmp.path().join("projects/p/ok.jsonl"), OK_SESSION);
    write(&tmp.path().join("projects/p/bad.jsonl"), BROKEN_SESSION);
    let out = run(bin()
        .args([
            "--source",
            "claude",
            "--format",
            "csv",
            "--strict",
            "--claude-dir",
        ])
        .arg(tmp.path()));
    assert!(!out.status.success());
    assert!(stdout(&out).contains("p,2030-01-01,60"));
    assert!(stderr(&out).contains("--strict"));
}

#[cfg(unix)]
#[test]
fn unreadable_file_is_counted() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = tempfile::tempdir().unwrap();
    write(&tmp.path().join("projects/p/ok.jsonl"), OK_SESSION);
    let locked = tmp.path().join("projects/p/locked.jsonl");
    write(&locked, OK_SESSION);
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(&locked).is_ok() {
        // Running as root: permissions are not enforced, nothing to test.
        return;
    }
    let out = claude_csv(tmp.path());
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o600)).unwrap();
    assert!(out.status.success());
    assert!(stderr(&out).contains("claude: 1 ok, 0 malformed, 1 unreadable"));
}

// 4. Auto-detect with only one agent installed: the other is a normal skip.

#[cfg(unix)]
#[test]
fn uninstalled_agent_is_skipped_not_an_error() {
    let home = tempfile::tempdir().unwrap();
    write(&home.path().join(".claude/projects/p/ok.jsonl"), OK_SESSION);

    let csv = run(bin().args(["--format", "csv"]).env("HOME", home.path()));
    assert!(csv.status.success(), "stderr: {}", stderr(&csv));
    assert!(stdout(&csv).contains("p,2030-01-01,60"));
    let err = stderr(&csv);
    assert!(err.contains("codex: not installed (skipped)"), "{err}");
    assert!(!err.contains("warning"), "{err}");

    let out = run(bin().env("HOME", home.path()));
    let v = json(&out);
    assert_eq!(v["diagnostics"]["complete"], true);
    let sources = v["diagnostics"]["sources"].as_array().unwrap();
    let codex = sources.iter().find(|s| s["source"] == "codex").unwrap();
    assert_eq!(codex["status"], "not_installed");
    assert_eq!(codex["root_from"], "default");
    let claude = sources.iter().find(|s| s["source"] == "claude").unwrap();
    assert_eq!(claude["ok"], 1);
}
