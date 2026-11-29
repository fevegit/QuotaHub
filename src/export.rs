//! Explicit, local export of recorded quota samples (never forecasts or account metadata).
use crate::history::Point;
use std::fmt::Write;

const RETENTION_SECONDS: i64 = 7 * 86_400;
const HEADER: &str = "timestamp_utc,timestamp_unix,cadence_seconds,five_hour_remaining_percent,five_hour_used_percent,five_hour_reset_utc,weekly_remaining_percent,weekly_used_percent,weekly_reset_utc\r\n";
fn utc(at: i64) -> String {
    chrono::DateTime::from_timestamp(at, 0)
        .map(|t| t.format("%Y-%m-%dT%H:%M:%SZ").to_string())
        .unwrap_or_default()
}
fn numeric(v: Option<i32>) -> String { v.map(|n| n.to_string()).unwrap_or_default() }
fn eligible(p: &Point, now: i64) -> bool {
    p.at >= now.saturating_sub(RETENTION_SECONDS) && p.at <= now
}
pub fn available(points: &[Point], now: i64) -> bool {
    points.iter().any(|p| eligible(p, now) && p.remaining.iter().any(Option::is_some))
}
pub fn history_csv(points: &[Point], now: i64) -> String {
    let mut out = String::from(HEADER);
    for p in points.iter().filter(|p| eligible(p, now)) {
        let _ = write!(out, "{},{},{}", utc(p.at), p.at, p.cadence);
        for i in 0..2 {
            let remaining = p.remaining[i].filter(|n| (0..=100).contains(n));
            let reset = remaining.and(p.resets[i]).map(utc).unwrap_or_default();
            let _ = write!(out, ",{},{},{}", numeric(remaining), numeric(remaining.map(|n| 100 - n)), reset);
        }
        out.push_str("\r\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn point(at: i64) -> Point { Point { at, cadence: 60, remaining: [Some(81), Some(94)], resets: [Some(3600), Some(7200)] } }
    #[test] fn both_quotas_and_utc() {
        let csv = history_csv(&[point(0)], 0);
        assert_eq!(csv, format!("{HEADER}1970-01-01T00:00:00Z,0,60,81,19,1970-01-01T01:00:00Z,94,6,1970-01-01T02:00:00Z\r\n"));
    }
    #[test] fn missing_values_stay_blank_and_zero_is_valid() {
        let p = Point {remaining: [None, Some(0)], resets:[Some(3600), None], ..point(0)};
        assert!(history_csv(&[p],0).ends_with(",60,,,,0,100,\r\n"));
        assert!(available(&[p], 0));
        assert!(!available(&[Point{remaining:[None,None],..p}],0));
    }
    #[test] fn retention_inclusive_and_future_excluded() {
        let now = 700_000;
        let pts = [point(now-RETENTION_SECONDS-1),point(now-RETENTION_SECONDS),point(now),point(now+1)];
        assert_eq!(history_csv(&pts,now).lines().count(),3);
        assert!(!available(&[pts[0],pts[3]],now));
    }
    #[test] fn gaps_and_renewals_are_not_filled() {
        let a=point(0);let b=Point{remaining:[Some(100),Some(90)], resets:[Some(9999),Some(7200)], ..point(1000)};
        let csv=history_csv(&[a,b],1000);
        assert_eq!(csv.lines().count(),3);
        assert!(csv.lines().all(|line|line.split(',').count()==9));
        assert!(!csv.contains("account"));
        assert!(!csv.contains("forecast"));
    }
}
