mod common;

use done_lib::db::dao;
use done_lib::domain::recurrence::date_to_local_ms;
use done_lib::domain::types::*;
use done_lib::services::{exporter, stats, todo};
use serde_json::json;

fn at(date: &str, time: &str) -> i64 {
    date_to_local_ms(date, time)
}

fn base(title: &str, due: &str) -> TodoDraft {
    TodoDraft {
        title: title.into(),
        notes: None,
        priority: 1,
        due_date: Some(due.into()),
        time_of_day: None,
        repeat_type: RepeatType::None,
        repeat_interval: None,
        repeat_weekdays: None,
        monthly_mode: None,
        monthly_day: None,
        monthly_weekday: None,
        monthly_which: None,
        start_date: None,
        completed_at: None,
        tags: None,
    }
}

#[test]
fn empty_db_stats_are_zero_and_export_is_empty() {
    let (_dir, conn) = common::test_db();
    let s = stats::summary(&conn, 1_793_062_800_000).unwrap();
    assert_eq!(s.today_done, 0);
    assert_eq!(s.week_done, 0);
    assert_eq!(s.total_focus_ms, 0);
    assert_eq!(s.overdue_active, 0);
    assert_eq!(s.daily.len(), 14);
    assert!(s.daily.iter().all(|d| d.done == 0));

    let payload = exporter::build(&conn, "0.1.0", 1234).unwrap();
    let v = serde_json::to_value(&payload).unwrap();
    assert_eq!(v["format"], "done-export");
    assert_eq!(v["version"], 1);
    assert_eq!(v["schemaVersion"], 4);
    assert_eq!(v["exportedAt"], 1234);
    assert_eq!(v["appVersion"], "0.1.0");
    assert_eq!(v["data"]["todos"], json!([]));
    assert_eq!(v["data"]["occurrenceStates"], json!([]));
    assert_eq!(v["data"]["timers"], json!([]));
    assert_eq!(v["data"]["settings"], json!({}));
    assert!(v["data"].get("reminders").is_none());
}

#[test]
fn stats_aggregates_today_week_daily_focus_and_overdue() {
    let (_dir, conn) = common::test_db();
    let now = at("2026-10-30", "12:00"); // 周五

    // 今日完成（一次性）
    let a = todo::create(&conn, &base("a", "2026-10-30"), now).unwrap();
    todo::complete(&conn, a.id, None, at("2026-10-30", "12:00")).unwrap();
    // 本周内非今日完成（周三 10-28）
    let b = todo::create(&conn, &base("b", "2026-10-28"), now).unwrap();
    todo::complete(&conn, b.id, None, at("2026-10-28", "12:00")).unwrap();
    // 14 天窗口外（10-10）
    let c = todo::create(&conn, &base("c", "2026-10-10"), now).unwrap();
    todo::complete(&conn, c.id, None, at("2026-10-10", "12:00")).unwrap();

    // 重复任务：今日与本周一（10-26）各完成一期
    let mut rd = base("r", "2026-10-30");
    rd.repeat_type = RepeatType::Daily;
    rd.start_date = Some("2026-10-30".into());
    let r = todo::create(&conn, &rd, now).unwrap();
    todo::set_status(&conn, r.id, "2026-10-30", OccurrenceStatus::Done, now).unwrap();
    todo::set_status(&conn, r.id, "2026-10-26", OccurrenceStatus::Done, now).unwrap();

    // 专注时长：两条已完成计时
    let t1 = todo::create(&conn, &base("t1", "2026-10-30"), now).unwrap();
    let t2 = todo::create(&conn, &base("t2", "2026-10-30"), now).unwrap();
    dao::upsert_timer(
        &conn,
        t1.id,
        "",
        &TimerState {
            accumulated_ms: 5000,
            running_since: None,
            total_ms: Some(5000),
        },
    )
    .unwrap();
    dao::upsert_timer(
        &conn,
        t2.id,
        "",
        &TimerState {
            accumulated_ms: 7000,
            running_since: None,
            total_ms: Some(7000),
        },
    )
    .unwrap();

    // 逾期未完成（10-25 到期且无完成）
    todo::create(&conn, &base("late", "2026-10-25"), now).unwrap();

    let s = stats::summary(&conn, now).unwrap();
    assert_eq!(s.today_done, 2);
    assert_eq!(s.week_done, 4);
    assert_eq!(s.total_focus_ms, 12000);
    assert_eq!(s.overdue_active, 1);
    assert_eq!(s.daily.len(), 14);
    assert_eq!(
        s.daily[13],
        StatsDailyPoint {
            date: "2026-10-30".into(),
            done: 2
        }
    );
    assert_eq!(
        s.daily[11],
        StatsDailyPoint {
            date: "2026-10-28".into(),
            done: 1
        }
    );
    let v = serde_json::to_value(&s).unwrap();
    assert_eq!(v["todayDone"], 2);
    assert_eq!(v["weekDone"], 4);
    assert_eq!(v["totalFocusMs"], 12000);
    assert_eq!(v["overdueActive"], 1);
}

#[test]
fn export_contains_full_snapshot_without_reminders() {
    let (_dir, conn) = common::test_db();
    let t = todo::create(&conn, &base("t", "2026-10-27"), 1_000).unwrap();
    let mut rd = base("r", "2026-10-27");
    rd.repeat_type = RepeatType::Daily;
    rd.start_date = Some("2026-10-27".into());
    let r = todo::create(&conn, &rd, 1_000).unwrap();
    dao::set_occurrence_state(&conn, r.id, "2026-10-27", OccurrenceStatus::Done, None).unwrap();
    dao::upsert_timer(
        &conn,
        t.id,
        "",
        &TimerState {
            accumulated_ms: 1000,
            running_since: None,
            total_ms: Some(1000),
        },
    )
    .unwrap();
    dao::set_setting(&conn, "theme", &json!("dark")).unwrap();

    let payload = exporter::build(&conn, "0.1.0", 123).unwrap();
    let v = serde_json::to_value(&payload).unwrap();
    assert_eq!(v["format"], "done-export");
    assert_eq!(v["version"], 1);
    assert_eq!(v["schemaVersion"], 4);
    assert_eq!(v["exportedAt"], 123);
    assert_eq!(v["appVersion"], "0.1.0");
    let mut ids: Vec<i64> = v["data"]["todos"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["id"].as_i64().unwrap())
        .collect();
    ids.sort();
    let mut expected = vec![t.id, r.id];
    expected.sort();
    assert_eq!(ids, expected);
    assert_eq!(
        v["data"]["occurrenceStates"],
        json!([{
            "todoId": r.id,
            "date": "2026-10-27",
            "status": "done",
            "completedAt": null
        }])
    );
    assert_eq!(
        v["data"]["timers"],
        json!([{
            "todoId": t.id,
            "date": "",
            "accumulatedMs": 1000,
            "runningSince": null,
            "totalMs": 1000
        }])
    );
    assert_eq!(v["data"]["settings"], json!({"theme": "dark"}));
    assert!(v["data"].get("reminders").is_none());
}
