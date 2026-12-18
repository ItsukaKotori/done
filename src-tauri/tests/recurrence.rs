use done_lib::domain::recurrence::*;
use done_lib::domain::tags::normalize_tags;
use done_lib::domain::types::{MonthlyMode, RecurrenceSpec, RepeatType};
use std::collections::HashSet;

fn base(repeat_type: RepeatType) -> RecurrenceSpec {
    RecurrenceSpec {
        repeat_type,
        repeat_interval: None,
        repeat_weekdays: None,
        monthly_mode: None,
        monthly_day: None,
        monthly_weekday: None,
        monthly_which: None,
    }
}

#[test]
fn none_only_matches_start_day() {
    let s = base(RepeatType::None);
    assert!(occurs_on(&s, "2026-10-27", "2026-10-27"));
    assert!(!occurs_on(&s, "2026-10-27", "2026-10-28"));
    assert!(!occurs_on(&s, "2026-10-27", "2026-10-26"));
}

#[test]
fn daily_covers_every_day_from_start() {
    let s = base(RepeatType::Daily);
    assert!(occurs_on(&s, "2026-10-01", "2026-12-31"));
    assert!(!occurs_on(&s, "2026-10-01", "2026-09-30"));
}

#[test]
fn weekly_filters_by_weekdays() {
    let s = RecurrenceSpec {
        repeat_weekdays: Some(vec![1, 4]),
        ..base(RepeatType::Weekly)
    };
    assert!(occurs_on(&s, "2026-10-01", "2026-10-05")); // Mon
    assert!(occurs_on(&s, "2026-10-01", "2026-10-08")); // Thu
    assert!(!occurs_on(&s, "2026-10-01", "2026-10-06")); // Tue
}

#[test]
fn custom_every_three_days() {
    let s = RecurrenceSpec {
        repeat_interval: Some(3),
        ..base(RepeatType::Custom)
    };
    assert!(occurs_on(&s, "2026-10-01", "2026-10-01"));
    assert!(occurs_on(&s, "2026-10-01", "2026-10-04"));
    assert!(!occurs_on(&s, "2026-10-01", "2026-10-03"));
}

#[test]
fn monthly_by_date_31_skips_february_and_hits_march() {
    let s = RecurrenceSpec {
        monthly_mode: Some(MonthlyMode::ByDate),
        monthly_day: Some(31),
        ..base(RepeatType::Monthly)
    };
    assert!(occurs_on(&s, "2026-01-31", "2026-01-31"));
    assert!(!occurs_on(&s, "2026-01-31", "2026-02-28"));
    assert!(occurs_on(&s, "2026-01-31", "2026-03-31"));
}

#[test]
fn monthly_by_date_29_hits_leap_february_only() {
    let s = RecurrenceSpec {
        monthly_mode: Some(MonthlyMode::ByDate),
        monthly_day: Some(29),
        ..base(RepeatType::Monthly)
    };
    assert!(occurs_on(&s, "2024-01-29", "2024-02-29"));
    assert!(!occurs_on(&s, "2024-01-29", "2025-02-28"));
}

#[test]
fn monthly_by_weekday_third_tuesday() {
    let s = RecurrenceSpec {
        monthly_mode: Some(MonthlyMode::ByWeekday),
        monthly_weekday: Some(2),
        monthly_which: Some(3),
        ..base(RepeatType::Monthly)
    };
    // 2026-10 Tuesdays: 6/13/20/27 -> 3rd = 20
    assert!(occurs_on(&s, "2026-10-06", "2026-10-20"));
    assert!(!occurs_on(&s, "2026-10-06", "2026-10-13"));
    // 2026-11 Tuesdays: 3/10/17/24 -> 3rd = 17
    assert!(occurs_on(&s, "2026-10-06", "2026-11-17"));
}

#[test]
fn monthly_by_weekday_which_five_means_last() {
    let s = RecurrenceSpec {
        monthly_mode: Some(MonthlyMode::ByWeekday),
        monthly_weekday: Some(0),
        monthly_which: Some(5),
        ..base(RepeatType::Monthly)
    };
    // 2026-10 Sundays: 4/11/18/25 -> last = 25
    assert!(occurs_on(&s, "2026-10-01", "2026-10-25"));
    assert!(!occurs_on(&s, "2026-10-01", "2026-10-18"));
}

#[test]
fn weekdays_accessor_matches_js_get_day() {
    assert_eq!(weekday_of("2026-10-01"), 4); // Thu
    assert_eq!(weekday_of("2026-10-05"), 1); // Mon
    assert_eq!(weekday_of("2026-10-04"), 0); // Sun
}

#[test]
fn occurrences_in_range_weekly_and_before_start() {
    let s = RecurrenceSpec {
        repeat_weekdays: Some(vec![1, 4]),
        ..base(RepeatType::Weekly)
    };
    assert_eq!(
        occurrences_in_range(&s, "2026-10-01", "2026-10-01", "2026-10-14"),
        vec![
            "2026-10-01",
            "2026-10-05",
            "2026-10-08",
            "2026-10-12"
        ]
    );
    assert!(occurrences_in_range(&base(RepeatType::Daily), "2026-10-10", "2026-10-01", "2026-10-05")
        .is_empty());
    assert_eq!(
        occurrences_in_range(&s, "2026-10-01", "2026-10-01", "2026-10-15"),
        vec![
            "2026-10-01",
            "2026-10-05",
            "2026-10-08",
            "2026-10-12",
            "2026-10-15"
        ]
    );
}

#[test]
fn weekly_in_range_and_next_excludes_done_dates() {
    let s = RecurrenceSpec {
        repeat_weekdays: Some(vec![1, 4]),
        ..base(RepeatType::Weekly)
    };
    let exclude: HashSet<String> = ["2026-10-05".to_string()].into();
    assert_eq!(
        next_occurrences(&s, "2026-10-01", "2026-10-04", 2, &exclude),
        vec!["2026-10-08", "2026-10-12"]
    );
}

#[test]
fn next_occurrences_excludes_done_dates_for_daily() {
    let s = base(RepeatType::Daily);
    let exclude: HashSet<String> = ["2026-10-07".to_string()].into();
    assert_eq!(
        next_occurrences(&s, "2026-10-01", "2026-10-05", 3, &exclude),
        vec!["2026-10-06", "2026-10-08", "2026-10-09"]
    );
}

#[test]
fn next_occurrences_none_future_and_past() {
    let s = base(RepeatType::None);
    assert_eq!(
        next_occurrences(&s, "2026-12-31", "2026-10-01", 3, &HashSet::new()),
        vec!["2026-12-31"]
    );
    assert!(next_occurrences(&s, "2026-01-01", "2026-10-01", 3, &HashSet::new()).is_empty());
}

#[test]
fn next_occurrences_has_730_day_safety_valve() {
    let never = RecurrenceSpec {
        repeat_weekdays: Some(vec![]),
        ..base(RepeatType::Weekly)
    };
    assert!(next_occurrences(&never, "2026-10-01", "2026-10-01", 5, &HashSet::new()).is_empty());
    let s = base(RepeatType::Daily);
    assert_eq!(
        next_occurrences(&s, "2026-10-01", "2026-10-01", 1, &HashSet::new()),
        vec!["2026-10-02"]
    );
}

#[test]
fn safety_valve_does_not_truncate_long_lived_anchor() {
    let s = base(RepeatType::Daily);
    assert_eq!(
        next_occurrences(&s, "2023-06-01", "2026-10-27", 2, &HashSet::new()),
        vec!["2026-10-28", "2026-10-29"]
    );
}

#[test]
fn date_to_local_ms_roundtrips_to_local_day() {
    let ms = date_to_local_ms("2026-03-08", "02:30");
    assert_eq!(today_str(ms), "2026-03-08");
    let normal = date_to_local_ms("2026-06-15", "18:30");
    assert_eq!(today_str(normal), "2026-06-15");
}

#[test]
fn dst_transition_days_are_monotonic() {
    assert!(
        date_to_local_ms("2026-11-01", "01:30")
            <= date_to_local_ms("2026-11-02", "01:30")
    );
    assert!(
        date_to_local_ms("2026-03-08", "01:30")
            <= date_to_local_ms("2026-03-09", "01:30")
    );
}

#[test]
fn add_days_handles_month_year_and_leap_boundaries() {
    assert_eq!(add_days("2026-01-31", 1), "2026-02-01");
    assert_eq!(add_days("2026-12-31", 1), "2027-01-01");
    assert_eq!(add_days("2024-02-28", 1), "2024-02-29");
    assert_eq!(add_days("2026-03-01", -1), "2026-02-28");
}

#[test]
fn tags_trim_dedupe_drop_empty() {
    assert_eq!(
        normalize_tags(vec![" a ".into(), "".into(), "a".into(), "b".into()]),
        vec!["a", "b"]
    );
    assert_eq!(
        normalize_tags(vec!["b".into(), "a".into(), "b".into(), "a".into()]),
        vec!["b", "a"]
    );
    assert_eq!(
        normalize_tags(vec!["".into(), "  ".into(), "x".into()]),
        vec!["x"]
    );
    assert!(normalize_tags(vec![]).is_empty());
}
