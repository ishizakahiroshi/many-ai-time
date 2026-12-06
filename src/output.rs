use crate::types::Session;
use crate::union::aggregate_by_project_and_date;
use serde::Serialize;
use std::collections::BTreeMap;
use std::io::Write;

#[derive(Debug, Serialize)]
pub struct Report {
    pub generated_at: String,
    pub range: ReportRange,
    pub projects: Vec<ProjectReport>,
}

#[derive(Debug, Serialize)]
pub struct ReportRange {
    pub from: Option<String>,
    pub to: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ProjectReport {
    pub project: Option<String>,
    pub total_seconds: u64,
    pub by_date: Vec<DateBucket>,
}

#[derive(Debug, Serialize)]
pub struct DateBucket {
    pub date: String,
    pub seconds: u64,
}

pub fn build_report(
    sessions: &[Session],
    from: Option<&str>,
    to: Option<&str>,
    generated_at: String,
) -> Report {
    let agg = aggregate_by_project_and_date(sessions);
    let mut by_project: BTreeMap<Option<String>, Vec<DateBucket>> = BTreeMap::new();
    for ((proj, date), dur) in agg {
        if !date_in_range(&date, from, to) {
            continue;
        }
        by_project.entry(proj).or_default().push(DateBucket {
            date,
            seconds: dur.as_secs(),
        });
    }
    let projects: Vec<ProjectReport> = by_project
        .into_iter()
        .map(|(project, by_date)| ProjectReport {
            total_seconds: by_date.iter().map(|b| b.seconds).sum(),
            project,
            by_date,
        })
        .collect();
    Report {
        generated_at,
        range: ReportRange {
            from: from.map(String::from),
            to: to.map(String::from),
        },
        projects,
    }
}

fn date_in_range(date: &str, from: Option<&str>, to: Option<&str>) -> bool {
    if let Some(f) = from {
        if date < f {
            return false;
        }
    }
    if let Some(t) = to {
        if date > t {
            return false;
        }
    }
    true
}

pub fn write_json<W: Write>(mut w: W, report: &Report) -> std::io::Result<()> {
    serde_json::to_writer_pretty(&mut w, report)?;
    writeln!(w)
}

pub fn write_csv<W: Write>(w: W, report: &Report) -> std::io::Result<()> {
    let mut writer = csv::Writer::from_writer(w);
    writer.write_record(["project", "date", "seconds"])?;
    for proj in &report.projects {
        let project_label: &str = proj.project.as_deref().unwrap_or("(unknown)");
        for bucket in &proj.by_date {
            writer.write_record([project_label, &bucket.date, &bucket.seconds.to_string()])?;
        }
    }
    writer.flush()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{EventSource, Session, TimestampMs};
    use std::path::PathBuf;

    fn sess(project: &str, min_ms: i64, max_ms: i64) -> Session {
        Session {
            source: EventSource::Claude,
            project: Some(project.to_string()),
            path: PathBuf::from("dummy.jsonl"),
            min_ts: TimestampMs::new(min_ms),
            max_ts: TimestampMs::new(max_ms),
            event_count: 1,
        }
    }

    #[test]
    fn report_collects_projects_and_totals() {
        let sessions = vec![sess("p", 0, 60_000), sess("q", 0, 30_000)];
        let report = build_report(&sessions, None, None, "test".to_string());
        assert_eq!(report.projects.len(), 2);
        let p = report
            .projects
            .iter()
            .find(|r| r.project.as_deref() == Some("p"))
            .unwrap();
        let q = report
            .projects
            .iter()
            .find(|r| r.project.as_deref() == Some("q"))
            .unwrap();
        assert_eq!(p.total_seconds, 60);
        assert_eq!(q.total_seconds, 30);
    }

    #[test]
    fn from_to_filter_excludes_out_of_range_dates() {
        let day = 86_400_000;
        let sessions = vec![
            sess("p", 0, 1_000),                 // 1970-01-01
            sess("p", day, day + 1_000),         // 1970-01-02
            sess("p", 2 * day, 2 * day + 1_000), // 1970-01-03
        ];
        let report = build_report(
            &sessions,
            Some("1970-01-02"),
            Some("1970-01-02"),
            "test".to_string(),
        );
        let p = report
            .projects
            .iter()
            .find(|r| r.project.as_deref() == Some("p"))
            .unwrap();
        assert_eq!(p.by_date.len(), 1);
        assert_eq!(p.by_date[0].date, "1970-01-02");
    }

    #[test]
    fn write_csv_emits_expected_header_and_rows() {
        let sessions = vec![sess("p", 0, 60_000)];
        let report = build_report(&sessions, None, None, "test".to_string());
        let mut buf: Vec<u8> = Vec::new();
        write_csv(&mut buf, &report).unwrap();
        let s = String::from_utf8(buf).unwrap();
        assert!(s.starts_with("project,date,seconds\n"));
        assert!(s.contains("p,1970-01-01,60\n"));
    }

    #[test]
    fn write_json_is_pretty_and_valid() {
        let sessions = vec![sess("p", 0, 60_000)];
        let report = build_report(&sessions, None, None, "fixed".to_string());
        let mut buf: Vec<u8> = Vec::new();
        write_json(&mut buf, &report).unwrap();
        let s = String::from_utf8(buf).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&s).unwrap();
        assert_eq!(parsed["generated_at"], "fixed");
        assert_eq!(parsed["projects"][0]["project"], "p");
        assert_eq!(parsed["projects"][0]["total_seconds"], 60);
    }

    #[test]
    fn unknown_project_renders_as_placeholder_in_csv() {
        let mut s = sess("p", 0, 30_000);
        s.project = None;
        let report = build_report(std::slice::from_ref(&s), None, None, "t".to_string());
        let mut buf: Vec<u8> = Vec::new();
        write_csv(&mut buf, &report).unwrap();
        let csv = String::from_utf8(buf).unwrap();
        assert!(csv.contains("(unknown),1970-01-01,30\n"));
    }
}
