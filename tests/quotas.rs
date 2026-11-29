use quotahub::model::Snapshot;
use serde_json::json;

#[test]
fn selects_named_bucket_and_duration_not_position() {
    let data = json!({"rateLimits":{"limitId":"codex","primary":{"usedPercent":99,"windowDurationMins":300}},
        "rateLimitsByLimitId":{"codex":{"limitId":"codex","primary":{"usedPercent":76,"windowDurationMins":10080,"resetsAt":2000000000},
        "secondary":{"usedPercent":32,"windowDurationMins":300,"resetsAt":1900000000}},
        "codex_other":{"primary":{"usedPercent":99,"windowDurationMins":300}}}, "rateLimitResetCredits":{"availableCount":2}});
    let s = Snapshot::from_result(&data, Some("plus".into()), 1800000000).unwrap();
    assert_eq!(s.five_hour.unwrap().remaining_percent, 68);
    assert_eq!(s.weekly.unwrap().remaining_percent, 24);
    assert_eq!(s.available_reset_credits, Some(2));
}
#[test]
fn weekly_only_does_not_invent_five_hour_window() {
    let s = Snapshot::from_result(&json!({"rateLimits":{"primary":{"usedPercent":40,"windowDurationMins":10080},"secondary":null}}), None, 1).unwrap();
    assert!(s.five_hour.is_none()); assert_eq!(s.weekly.unwrap().remaining_percent,60);
}
#[test]
fn rejects_other_buckets_and_malformed_values() {
    assert!(Snapshot::from_result(&json!({"rateLimits":{"limitId":"codex_other"}}),None,1).is_err());
    let s=Snapshot::from_result(&json!({"rateLimits":{"primary":{"usedPercent":101,"windowDurationMins":300},"secondary":{"usedPercent":0,"windowDurationMins":10080,"resetsAt":-10}}}),None,1).unwrap();
    assert!(s.five_hour.is_none()); let w=s.weekly.unwrap(); assert_eq!(w.remaining_percent,100); assert_eq!(w.reset_at_unix,None);
}
#[test]
fn missing_duration_is_not_guessed_and_duplicate_is_ambiguous() {
    let s=Snapshot::from_result(&json!({"rateLimits":{"primary":{"usedPercent":25},"secondary":{"usedPercent":40,"windowDurationMins":10080}}}),None,1).unwrap();
    assert!(s.five_hour.is_none());
    let s=Snapshot::from_result(&json!({"rateLimits":{"primary":{"usedPercent":25,"windowDurationMins":300},"secondary":{"usedPercent":40,"windowDurationMins":300}}}),None,1).unwrap();
    assert!(s.five_hour.is_none());
}
#[test]
fn zero_and_full_are_valid() {
    let s=Snapshot::from_result(&json!({"rateLimits":{"primary":{"usedPercent":0,"windowDurationMins":300},"secondary":{"usedPercent":100,"windowDurationMins":10080}}}),None,1).unwrap();
    assert_eq!(s.five_hour.unwrap().remaining_percent,100); assert_eq!(s.weekly.unwrap().remaining_percent,0);
}

#[test]
fn explicit_remaining_percent_is_used_for_display() {
    let s = Snapshot::from_result(&json!({"rateLimits":{"primary":{"usedPercent":100,"remainingPercent":1,"windowDurationMins":10080}}}), None, 1).unwrap();
    assert_eq!(s.weekly.as_ref().unwrap().remaining_percent, 1);
    assert_eq!(s.weekly.as_ref().unwrap().used_percent, 100);
}
