//! SPDX-License-Identifier: GPL-3.0-or-later
use chrono::{Local, TimeZone, Utc};
use serde::Serialize;
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Window {
    pub used_percent: i32,
    pub remaining_percent: i32,
    pub duration_minutes: i64,
    pub reset_at_unix: Option<i64>,
}

impl Window {
    fn parse(v: &Value) -> Option<Self> {
        let used = v.get("usedPercent").and_then(Value::as_i64)
            .filter(|used| (0..=100).contains(used));
        let remaining = v.get("remainingPercent").and_then(Value::as_i64)
            .filter(|remaining| (0..=100).contains(remaining));
        if used.is_none() && remaining.is_none() { return None; }
        let duration = v.get("windowDurationMins")?.as_i64()?;
        if duration <= 0 { return None; }
        let reset = v.get("resetsAt").and_then(Value::as_i64)
            .filter(|&t| t > 0 && Utc.timestamp_opt(t, 0).single().is_some());
        let remaining_percent = remaining.unwrap_or_else(|| 100 - used.unwrap()) as i32;
        let used_percent = used.unwrap_or_else(|| 100 - remaining.unwrap()) as i32;
        Some(Self { used_percent, remaining_percent,
            duration_minutes: duration, reset_at_unix: reset })
    }
    pub fn reset_local(&self) -> String {
        self.reset_at_unix.and_then(|t| Utc.timestamp_opt(t, 0).single())
            .map(|t| t.with_timezone(&Local).format("%Y-%m-%d %H:%M:%S %:z").to_string())
            .unwrap_or_else(|| "Unavailable".into())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Snapshot {
    #[serde(skip)]
    pub scope: Option<String>,
    pub fetched_at_unix: i64,
    pub plan: Option<String>,
    pub five_hour: Option<Window>,
    pub weekly: Option<Window>,
    pub available_reset_credits: Option<u64>,
}

impl Snapshot {
    pub fn from_result(result: &Value, plan: Option<String>, now: i64) -> Result<Self, String> {
        // Prefer the explicitly named Codex bucket. Never read another model's limit.
        let bucket = result.get("rateLimitsByLimitId").and_then(|v| v.get("codex"))
            .filter(|v| v.is_object())
            .or_else(|| result.get("rateLimits").filter(|v| v.is_object() &&
                v.get("limitId").and_then(Value::as_str).is_none_or(|s| s == "codex")))
            .ok_or_else(|| "Codex quota not returned by server".to_string())?;
        if bucket.get("limitId").and_then(Value::as_str).is_some_and(|s| s != "codex") {
            return Err("Unexpected quota bucket".into());
        }
        let windows: Vec<_> = ["primary", "secondary"].iter()
            .filter_map(|key| bucket.get(*key).and_then(Window::parse)).collect();
        let find = |minutes| {
            let mut matches = windows.iter().filter(|w| w.duration_minutes == minutes);
            let first = matches.next();
            if matches.next().is_some() { None } else { first.cloned() }
        };
        Ok(Self {
            scope: None,
            fetched_at_unix: now,
            plan: plan.or_else(|| bucket.get("planType").and_then(Value::as_str).map(str::to_owned)),
            five_hour: find(300), weekly: find(10080),
            available_reset_credits: result.pointer("/rateLimitResetCredits/availableCount").and_then(Value::as_u64),
        })
    }
    pub fn safe_summary(&self) -> String {
        let row = |label: &str, w: &Option<Window>| match w {
            Some(w) => format!("{label}: {}% remaining ({}% used)\nResets: {}", w.remaining_percent, w.used_percent, w.reset_local()),
            None => format!("{label}: unavailable"),
        };
        let fetched = Utc.timestamp_opt(self.fetched_at_unix, 0).single()
            .map(|t| t.with_timezone(&Local).format("%Y-%m-%d %H:%M:%S %:z").to_string())
            .unwrap_or_else(|| "Unknown".into());
        format!("Plan: {}\n\n{}\n\n{}\n\nAvailable reset credits: {}\nLast successful refresh: {}",
            self.plan.as_deref().unwrap_or("Unknown"), row("5-hour limit", &self.five_hour), row("Weekly limit", &self.weekly),
            self.available_reset_credits.map(|x| x.to_string()).unwrap_or_else(|| "Unavailable".into()), fetched)
    }
}

#[cfg(test)]mod privacy_tests{use super::*;#[test]fn local_scope_not_in_probe_output(){let s=Snapshot{scope:Some("private-scope".into()),..Default::default()};let j=serde_json::to_string(&s).unwrap();assert!(!j.contains("private-scope"));assert!(!j.contains("scope"));}}
