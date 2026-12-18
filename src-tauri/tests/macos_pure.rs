use done_lib::platform::macos::notify::plan_notifications;
use done_lib::platform::macos::windows::*;
use done_lib::services::scheduler::NotifyItem;

fn item(id: i64, title: &str, overdue: bool) -> NotifyItem {
    NotifyItem {
        todo_id: id,
        occurrence_date: "2026-10-27".into(),
        title: title.into(),
        time_of_day: Some("10:00".into()),
        overdue,
    }
}

#[test]
fn single_notification_and_overdue_prefix() {
    let p = plan_notifications(&[item(1, "喝水", false)], true).unwrap();
    assert_eq!(p.title, "喝水");
    assert_eq!(p.body, "提醒时间 10:00");
    assert!(p.with_sound);
    let p2 = plan_notifications(&[item(1, "喝水", true)], false).unwrap();
    assert_eq!(p2.title, "⚠ 已过期 · 喝水");
    assert!(!p2.with_sound);
    assert_eq!(p2.focus.todo_id, 1);
    let mut no_time = item(2, "提醒", false);
    no_time.time_of_day = None;
    assert_eq!(plan_notifications(&[no_time], true).unwrap().body, "定时提醒");
}

#[test]
fn multiple_notifications_merge_and_truncate_120_chars() {
    let items = vec![
        item(1, &"甲".repeat(80), false),
        item(2, &"乙".repeat(80), true),
    ];
    let p = plan_notifications(&items, true).unwrap();
    assert_eq!(p.title, "⚠ 1 条任务已过期");
    assert_eq!(p.body.chars().count(), 120);
    assert_eq!(p.focus.todo_id, 1);
    let clean = vec![item(1, "a", false), item(2, "b", false)];
    assert_eq!(plan_notifications(&clean, true).unwrap().title, "2 条提醒");
    assert!(plan_notifications(&[], true).is_none());
}

#[test]
fn strip_geometry_helpers() {
    let areas = vec![WorkArea {
        x: 0,
        y: 0,
        width: 1440,
        height: 900,
    }];
    let g = StripGeometry {
        x: -500,
        y: 0,
        w: 600,
        expanded_h: 380,
    };
    assert!(!inside_some_display(&g, &areas));
    let g2 = StripGeometry {
        x: 400,
        y: 0,
        w: 600,
        expanded_h: 380,
    };
    assert!(inside_some_display(&g2, &areas));
    assert_eq!(clamp_strip_width(100), 320);
    assert_eq!(clamp_strip_width(900), 900);
    assert_eq!(expanded_height(100), 240);
    assert_eq!(expanded_height(420), 420);
}
