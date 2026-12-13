use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct TimestampMs(pub i64);

impl TimestampMs {
    pub const fn new(ms: i64) -> Self {
        Self(ms)
    }

    pub const fn as_i64(self) -> i64 {
        self.0
    }

    pub fn from_iso8601(s: &str) -> Result<Self, jiff::Error> {
        let ts: Timestamp = s.parse()?;
        Ok(Self(ts.as_millisecond()))
    }
}

impl std::ops::Sub for TimestampMs {
    type Output = i64;

    fn sub(self, other: Self) -> i64 {
        self.0 - other.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EventSource {
    Claude,
    Codex,
    Unknown,
}

impl EventSource {
    pub const fn as_str(self) -> &'static str {
        match self {
            EventSource::Claude => "claude",
            EventSource::Codex => "codex",
            EventSource::Unknown => "unknown",
        }
    }
}

#[derive(Debug, Clone)]
pub struct RawEvent {
    pub ts: TimestampMs,
    pub kind: String,
    pub raw: serde_json::Value,
}

#[derive(Debug, Clone)]
pub struct Session {
    pub source: EventSource,
    pub project: Option<String>,
    pub path: PathBuf,
    pub min_ts: TimestampMs,
    pub max_ts: TimestampMs,
    pub event_count: usize,
}

impl Session {
    pub fn duration(&self) -> Duration {
        let diff = self.max_ts - self.min_ts;
        let ms = diff.max(0) as u64;
        Duration::from_millis(ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn sample_session(min: i64, max: i64) -> Session {
        Session {
            source: EventSource::Claude,
            project: Some("demo".to_string()),
            path: PathBuf::from("dummy.jsonl"),
            min_ts: TimestampMs::new(min),
            max_ts: TimestampMs::new(max),
            event_count: 2,
        }
    }

    #[test]
    fn timestamp_subtraction_yields_ms_difference() {
        let a = TimestampMs::new(1_000);
        let b = TimestampMs::new(2_500);
        assert_eq!(b - a, 1_500);
    }

    #[test]
    fn timestamp_ordering_is_monotonic() {
        let a = TimestampMs::new(10);
        let b = TimestampMs::new(20);
        assert!(a < b);
    }

    #[test]
    fn duration_is_zero_when_min_equals_max() {
        let s = sample_session(1_000, 1_000);
        assert_eq!(s.duration(), Duration::from_millis(0));
    }

    #[test]
    fn duration_is_positive_diff_in_ms() {
        let s = sample_session(1_000, 1_500);
        assert_eq!(s.duration(), Duration::from_millis(500));
    }

    #[test]
    fn duration_clamps_negative_diff_to_zero() {
        let s = sample_session(2_000, 1_000);
        assert_eq!(s.duration(), Duration::from_millis(0));
    }

    #[test]
    fn parse_iso8601_with_millis_and_z_suffix_returns_post_1970_ms() {
        let ts = TimestampMs::from_iso8601("2026-06-23T00:39:49.824Z").unwrap();
        assert!(ts.as_i64() > 1_700_000_000_000);
        assert!(ts.as_i64() < 1_900_000_000_000);
    }

    #[test]
    fn parse_iso8601_z_and_positive_offset_are_equivalent() {
        let utc = TimestampMs::from_iso8601("2026-06-23T00:39:49.824Z").unwrap();
        let jst = TimestampMs::from_iso8601("2026-06-23T09:39:49.824+09:00").unwrap();
        assert_eq!(utc, jst);
    }

    #[test]
    fn parse_iso8601_rejects_garbage() {
        assert!(TimestampMs::from_iso8601("not-a-timestamp").is_err());
    }
}
