use crate::adapter::{scan, ClaudeAdapter, CodexAdapter, RootOrigin, ScanTarget};
use crate::output::{build_report, write_csv, write_diagnostics_summary, write_json, Diagnostics};
use clap::{Parser, ValueEnum};
use std::io::{self, Write};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(
    name = "many-ai-time",
    version,
    about = "Reconstruct per-project working time from AI agent local logs"
)]
pub struct Args {
    #[arg(long, value_name = "YYYY-MM-DD")]
    pub from: Option<String>,

    #[arg(long, value_name = "YYYY-MM-DD")]
    pub to: Option<String>,

    #[arg(long, value_enum, default_value = "json")]
    pub format: Format,

    #[arg(
        long,
        value_delimiter = ',',
        default_value = "claude,codex",
        value_name = "claude,codex"
    )]
    pub source: Vec<Source>,

    #[arg(long, value_name = "DIR")]
    pub claude_dir: Option<PathBuf>,

    #[arg(long, value_name = "DIR")]
    pub codex_dir: Option<PathBuf>,

    #[arg(long, value_name = "ZONE", default_value = "UTC")]
    pub tz: String,

    /// Exit non-zero (after printing the report) when any log file could not
    /// be read or parsed.
    #[arg(long)]
    pub strict: bool,
}

#[derive(ValueEnum, Clone, Debug, PartialEq, Eq)]
pub enum Format {
    Json,
    Csv,
}

#[derive(ValueEnum, Clone, Debug, PartialEq, Eq)]
pub enum Source {
    Claude,
    Codex,
}

pub fn run(args: Args) -> anyhow::Result<()> {
    validate_date(args.from.as_deref(), "--from")?;
    validate_date(args.to.as_deref(), "--to")?;
    if args.tz != "UTC" {
        anyhow::bail!(
            "--tz {} is not supported in this version (only UTC). Pass --tz UTC or omit.",
            args.tz
        );
    }

    let mut targets: Vec<ScanTarget> = Vec::new();
    if args.source.contains(&Source::Claude) {
        let (adapter, origin) = match args.claude_dir.clone() {
            Some(dir) => (
                ClaudeAdapter::with_root(dir),
                RootOrigin::Flag("--claude-dir"),
            ),
            None => ClaudeAdapter::detect(),
        };
        let base_dir = adapter.root().to_path_buf();
        targets.push(ScanTarget {
            adapter: Box::new(adapter),
            base_dir,
            origin,
        });
    }
    if args.source.contains(&Source::Codex) {
        let (adapter, origin) = match args.codex_dir.clone() {
            Some(dir) => (
                CodexAdapter::with_root(dir),
                RootOrigin::Flag("--codex-dir"),
            ),
            None => CodexAdapter::detect(),
        };
        let base_dir = adapter.root().to_path_buf();
        targets.push(ScanTarget {
            adapter: Box::new(adapter),
            base_dir,
            origin,
        });
    }

    // An explicitly named root that is missing or unusable stops here, before
    // anything is written to stdout.
    let outcome = scan(&targets)?;
    let generated_at = jiff::Timestamp::now()
        .strftime("%Y-%m-%dT%H:%M:%SZ")
        .to_string();
    let mut report = build_report(
        &outcome.sessions,
        args.from.as_deref(),
        args.to.as_deref(),
        generated_at,
    );
    report.diagnostics = Some(Diagnostics::from_sources(&outcome.sources));

    // Best effort: a closed stderr must not stop the report.
    let _ = write_diagnostics_summary(io::stderr().lock(), &outcome.sources);

    let stdout = io::stdout();
    let mut handle = stdout.lock();
    match args.format {
        Format::Json => write_json(&mut handle, &report)?,
        Format::Csv => write_csv(&mut handle, &report)?,
    }
    handle.flush()?;

    if args.strict && !outcome.is_complete() {
        anyhow::bail!("scan incomplete: some log files could not be read or parsed (--strict)");
    }
    Ok(())
}

fn validate_date(date: Option<&str>, label: &str) -> anyhow::Result<()> {
    let Some(s) = date else {
        return Ok(());
    };
    s.parse::<jiff::civil::Date>()
        .map_err(|e| anyhow::anyhow!("{} must be a calendar date YYYY-MM-DD ({})", label, e))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_date_accepts_iso_calendar_date() {
        validate_date(Some("2026-06-23"), "--from").unwrap();
    }

    #[test]
    fn validate_date_rejects_short_string() {
        assert!(validate_date(Some("2026-6-23"), "--from").is_err());
    }

    #[test]
    fn validate_date_rejects_non_digits() {
        assert!(validate_date(Some("2026-06-XX"), "--from").is_err());
    }

    #[test]
    fn validate_date_accepts_none() {
        validate_date(None, "--from").unwrap();
    }

    #[test]
    fn validate_date_rejects_impossible_calendar_date() {
        assert!(validate_date(Some("2026-02-30"), "--from").is_err());
    }

    #[test]
    fn validate_date_rejects_zero_month() {
        assert!(validate_date(Some("2026-00-10"), "--from").is_err());
    }
}
