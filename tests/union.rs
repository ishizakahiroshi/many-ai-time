use many_ai_time::types::{EventSource, Session, TimestampMs};
use many_ai_time::union::aggregate_by_project;
use std::path::PathBuf;

fn sess(project: &str, min: i64, max: i64) -> Session {
    Session {
        source: EventSource::Claude,
        project: Some(project.to_string()),
        path: PathBuf::from("dummy.jsonl"),
        min_ts: TimestampMs::new(min),
        max_ts: TimestampMs::new(max),
        event_count: 1,
    }
}

#[test]
fn parallel_sessions_count_once_per_project() {
    let sessions = vec![sess("p", 0, 100), sess("p", 50, 150)];
    let agg = aggregate_by_project(&sessions);
    assert_eq!(agg.get(&Some("p".to_string())).unwrap().as_millis(), 150);
}

#[test]
fn distinct_projects_aggregated_independently() {
    let sessions = vec![sess("p", 0, 100), sess("q", 50, 150)];
    let agg = aggregate_by_project(&sessions);
    assert_eq!(agg.get(&Some("p".to_string())).unwrap().as_millis(), 100);
    assert_eq!(agg.get(&Some("q".to_string())).unwrap().as_millis(), 100);
}

#[test]
fn three_overlapping_sessions_in_same_project() {
    let sessions = vec![sess("p", 0, 50), sess("p", 40, 100), sess("p", 90, 110)];
    let agg = aggregate_by_project(&sessions);
    assert_eq!(agg.get(&Some("p".to_string())).unwrap().as_millis(), 110);
}

#[test]
fn disjoint_sessions_sum_naturally() {
    let sessions = vec![sess("p", 0, 50), sess("p", 100, 150)];
    let agg = aggregate_by_project(&sessions);
    assert_eq!(agg.get(&Some("p".to_string())).unwrap().as_millis(), 100);
}

#[test]
fn unknown_project_groups_under_none_key() {
    let mut s = sess("p", 0, 100);
    s.project = None;
    let agg = aggregate_by_project(&[s]);
    assert_eq!(agg.get(&None).unwrap().as_millis(), 100);
}
