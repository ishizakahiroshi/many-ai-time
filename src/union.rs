use crate::types::{Session, TimestampMs};
use std::collections::BTreeMap;
use std::time::Duration;

const DAY_MS: i64 = 86_400_000;

pub fn merge_intervals(
    mut intervals: Vec<(TimestampMs, TimestampMs)>,
) -> Vec<(TimestampMs, TimestampMs)> {
    if intervals.is_empty() {
        return Vec::new();
    }
    for iv in intervals.iter_mut() {
        if iv.0 > iv.1 {
            std::mem::swap(&mut iv.0, &mut iv.1);
        }
    }
    intervals.sort_by_key(|(start, _)| *start);
    let mut merged: Vec<(TimestampMs, TimestampMs)> = Vec::with_capacity(intervals.len());
    for (start, end) in intervals {
        if let Some(last) = merged.last_mut() {
            if start <= last.1 {
                if end > last.1 {
                    last.1 = end;
                }
                continue;
            }
        }
        merged.push((start, end));
    }
    merged
}

pub fn aggregate_by_project(sessions: &[Session]) -> BTreeMap<Option<String>, Duration> {
    let mut by_project: BTreeMap<Option<String>, Vec<(TimestampMs, TimestampMs)>> = BTreeMap::new();
    for s in sessions {
        by_project
            .entry(s.project.clone())
            .or_default()
            .push((s.min_ts, s.max_ts));
    }
    by_project
        .into_iter()
        .map(|(proj, intervals)| {
            let merged = merge_intervals(intervals);
            let total_ms: i64 = merged.iter().map(|(s, e)| (*e - *s).max(0)).sum();
            (proj, Duration::from_millis(total_ms as u64))
        })
        .collect()
}

pub fn aggregate_by_project_and_date(
    sessions: &[Session],
) -> BTreeMap<(Option<String>, String), Duration> {
    let mut by_project: BTreeMap<Option<String>, Vec<(TimestampMs, TimestampMs)>> = BTreeMap::new();
    for s in sessions {
        by_project
            .entry(s.project.clone())
            .or_default()
            .push((s.min_ts, s.max_ts));
    }
    let mut out: BTreeMap<(Option<String>, String), Duration> = BTreeMap::new();
    for (proj, intervals) in by_project {
        let merged = merge_intervals(intervals);
        for (start, end) in merged {
            for (date, dur_ms) in split_by_day_utc(start.as_i64(), end.as_i64()) {
                let entry = out.entry((proj.clone(), date)).or_insert(Duration::ZERO);
                *entry += Duration::from_millis(dur_ms as u64);
            }
        }
    }
    out
}

fn split_by_day_utc(start_ms: i64, end_ms: i64) -> Vec<(String, i64)> {
    let mut out: Vec<(String, i64)> = Vec::new();
    if start_ms >= end_ms {
        return out;
    }
    let mut cursor = start_ms;
    while cursor < end_ms {
        let day_start = cursor.div_euclid(DAY_MS) * DAY_MS;
        let day_end = day_start + DAY_MS;
        let segment_end = day_end.min(end_ms);
        let dur = segment_end - cursor;
        let date = format_utc_date(cursor);
        if let Some(last) = out.last_mut() {
            if last.0 == date {
                last.1 += dur;
                cursor = segment_end;
                continue;
            }
        }
        out.push((date, dur));
        cursor = segment_end;
    }
    out
}

fn format_utc_date(ms: i64) -> String {
    jiff::Timestamp::from_millisecond(ms)
        .map(|ts| ts.strftime("%Y-%m-%d").to_string())
        .unwrap_or_else(|_| "1970-01-01".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(ms: i64) -> TimestampMs {
        TimestampMs::new(ms)
    }

    #[test]
    fn empty_input_returns_empty() {
        assert!(merge_intervals(vec![]).is_empty());
    }

    #[test]
    fn singleton_passes_through() {
        let r = merge_intervals(vec![(t(0), t(10))]);
        assert_eq!(r, vec![(t(0), t(10))]);
    }

    #[test]
    fn overlapping_intervals_merge() {
        let r = merge_intervals(vec![(t(0), t(10)), (t(5), t(15))]);
        assert_eq!(r, vec![(t(0), t(15))]);
    }

    #[test]
    fn adjacent_intervals_merge() {
        let r = merge_intervals(vec![(t(0), t(10)), (t(10), t(20))]);
        assert_eq!(r, vec![(t(0), t(20))]);
    }

    #[test]
    fn contained_intervals_collapse() {
        let r = merge_intervals(vec![(t(0), t(20)), (t(5), t(10))]);
        assert_eq!(r, vec![(t(0), t(20))]);
    }

    #[test]
    fn disjoint_intervals_kept_separate() {
        let r = merge_intervals(vec![(t(20), t(30)), (t(0), t(10))]);
        assert_eq!(r, vec![(t(0), t(10)), (t(20), t(30))]);
    }

    #[test]
    fn split_within_a_single_utc_day() {
        let r = split_by_day_utc(1_000, 61_000);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].1, 60_000);
    }

    #[test]
    fn split_across_two_utc_days() {
        let day = 86_400_000;
        let start = day - 1_000;
        let end = day + 2_000;
        let r = split_by_day_utc(start, end);
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].1, 1_000);
        assert_eq!(r[1].1, 2_000);
        assert_eq!(r[0].0, "1970-01-01");
        assert_eq!(r[1].0, "1970-01-02");
    }

    #[test]
    fn split_handles_zero_length_interval() {
        let r = split_by_day_utc(100, 100);
        assert!(r.is_empty());
    }

    #[test]
    fn aggregate_by_project_and_date_splits_at_day_boundary() {
        use crate::types::{EventSource, Session};
        use std::path::PathBuf;
        let day = 86_400_000_i64;
        let sessions = vec![Session {
            source: EventSource::Claude,
            project: Some("p".to_string()),
            path: PathBuf::from("dummy.jsonl"),
            min_ts: TimestampMs::new(day - 1_000),
            max_ts: TimestampMs::new(day + 2_000),
            event_count: 2,
        }];
        let agg = aggregate_by_project_and_date(&sessions);
        let v1 = agg
            .get(&(Some("p".to_string()), "1970-01-01".to_string()))
            .unwrap();
        let v2 = agg
            .get(&(Some("p".to_string()), "1970-01-02".to_string()))
            .unwrap();
        assert_eq!(v1.as_millis(), 1_000);
        assert_eq!(v2.as_millis(), 2_000);
    }

    #[test]
    fn aggregate_by_project_and_date_unions_overlap_before_splitting() {
        use crate::types::{EventSource, Session};
        use std::path::PathBuf;
        let sessions = vec![
            Session {
                source: EventSource::Claude,
                project: Some("p".to_string()),
                path: PathBuf::from("a.jsonl"),
                min_ts: TimestampMs::new(0),
                max_ts: TimestampMs::new(60_000),
                event_count: 2,
            },
            Session {
                source: EventSource::Codex,
                project: Some("p".to_string()),
                path: PathBuf::from("b.jsonl"),
                min_ts: TimestampMs::new(30_000),
                max_ts: TimestampMs::new(90_000),
                event_count: 2,
            },
        ];
        let agg = aggregate_by_project_and_date(&sessions);
        let v = agg
            .get(&(Some("p".to_string()), "1970-01-01".to_string()))
            .unwrap();
        // union = [0, 90_000] = 90s, NOT 60+60 = 120s
        assert_eq!(v.as_millis(), 90_000);
    }
}
