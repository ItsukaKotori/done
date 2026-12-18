mod common;

use done_lib::db::dao::*;
use done_lib::domain::types::*;
use serde_json::json;

fn draft(title: &str) -> TodoDraft {
    TodoDraft {
        title: title.into(),
        notes: None,
        priority: 1,
        due_date: Some("2026-10-27".into()),
        time_of_day: Some("10:00".into()),
        repeat_type: RepeatType::None,
        repeat_interval: None,
        repeat_weekdays: None,
        monthly_mode: None,
        monthly_day: None,
        monthly_weekday: None,
        monthly_which: None,
        start_date: Some("2026-10-27".into()),
        completed_at: None,
        tags: None,
    }
}

#[test]
fn create_get_roundtrip_and_cascade_delete() {
    let (_dir, conn) = common::test_db();
    let t = create_todo(&conn, &draft("写报告"), 1_000).unwrap();
    assert_eq!(t.title, "写报告");
    assert_eq!(
        get_todo(&conn, t.id).unwrap().unwrap().time_of_day.as_deref(),
        Some("10:00")
    );
    set_occurrence_state(&conn, t.id, "2026-10-27", OccurrenceStatus::Done, Some(2_000)).unwrap();
    insert_pending_reminder(&conn, t.id, "2026-10-27", 3_000, 1_000).unwrap();
    upsert_timer(
        &conn,
        t.id,
        "",
        &TimerState {
            accumulated_ms: 5,
            running_since: None,
            total_ms: Some(5),
        },
    )
    .unwrap();
    delete_todo(&conn, t.id).unwrap();
    assert!(get_todo(&conn, t.id).unwrap().is_none());
    let occ: i64 = conn
        .query_row("SELECT COUNT(*) FROM occurrence_states", [], |r| r.get(0))
        .unwrap();
    let rem: i64 = conn
        .query_row("SELECT COUNT(*) FROM reminders", [], |r| r.get(0))
        .unwrap();
    let timers: i64 = conn
        .query_row("SELECT COUNT(*) FROM task_timers", [], |r| r.get(0))
        .unwrap();
    assert_eq!((occ, rem, timers), (0, 0, 0));
}

#[test]
fn update_preserves_created_at_and_normalizes_tags_and_weekdays() {
    let (_dir, conn) = common::test_db();
    let mut d = draft("A");
    d.tags = Some(vec![" x ".into(), "".into(), "x".into()]);
    d.repeat_type = RepeatType::Weekly;
    d.repeat_weekdays = Some(vec![1, 4]);
    let t = create_todo(&conn, &d, 1_000).unwrap();
    assert_eq!(t.tags, vec!["x"]);
    assert_eq!(t.repeat_weekdays, Some(vec![1, 4]));
    assert_eq!(t.created_at, 1_000);

    let mut edited = t.clone();
    edited.title = "B".into();
    edited.tags = vec![" y ".into(), "y".into()];
    let u = update_todo(&conn, t.id, &edited, 5_000).unwrap().unwrap();
    assert_eq!(u.title, "B");
    assert_eq!(u.tags, vec!["y"]);
    assert_eq!(u.created_at, 1_000);
    assert_eq!(u.updated_at, 5_000);
    assert_eq!(u.repeat_weekdays, Some(vec![1, 4]));

    // 缺失 id 返回 None
    assert!(update_todo(&conn, 9999, &edited, 5_000).unwrap().is_none());
}

#[test]
fn list_filters_and_completion() {
    let (_dir, conn) = common::test_db();
    let a = create_todo(&conn, &draft("A"), 1_000).unwrap();
    let b = create_todo(&conn, &draft("B"), 1_001).unwrap();
    set_todo_completed(&conn, a.id, 2_000).unwrap();
    assert_eq!(list_todos(&conn, ListStatus::All).unwrap().len(), 2);
    let open = list_todos(&conn, ListStatus::Open).unwrap();
    assert_eq!(open.len(), 1);
    assert_eq!(open[0].id, b.id);
    let done = list_todos(&conn, ListStatus::Done).unwrap();
    assert_eq!(done.len(), 1);
    assert_eq!(done[0].id, a.id);
    assert_eq!(done[0].completed_at, Some(2_000));
    assert_eq!(list_active_todos(&conn).unwrap()[0].id, b.id);
}

#[test]
fn occurrence_states_upsert_delete_and_details() {
    let (_dir, conn) = common::test_db();
    let t = create_todo(&conn, &draft("A"), 1_000).unwrap();
    assert_eq!(get_occurrence_state(&conn, t.id, "2026-10-27").unwrap(), None);
    set_occurrence_state(&conn, t.id, "2026-10-27", OccurrenceStatus::Done, Some(7)).unwrap();
    set_occurrence_state(&conn, t.id, "2026-10-28", OccurrenceStatus::Skipped, None).unwrap();
    assert_eq!(
        get_occurrence_state(&conn, t.id, "2026-10-27").unwrap(),
        Some(OccurrenceStatus::Done)
    );
    let map = get_occurrences_by_todo(&conn, t.id).unwrap();
    assert_eq!(map.len(), 2);
    assert_eq!(map.get("2026-10-28"), Some(&OccurrenceStatus::Skipped));
    let details = get_occurrence_details_by_todo(&conn, t.id).unwrap();
    assert_eq!(
        details.get("2026-10-27"),
        Some(&(OccurrenceStatus::Done, Some(7)))
    );
    let all = list_all_occurrence_states(&conn).unwrap();
    assert_eq!(all.len(), 2);
    assert_eq!(all[0].todo_id, t.id);
    assert_eq!(all[0].date, "2026-10-27");
    assert_eq!(all[0].status, OccurrenceStatus::Done);
    assert_eq!(all[0].completed_at, Some(7));
    delete_occurrence_state(&conn, t.id, "2026-10-27").unwrap();
    assert_eq!(get_occurrence_state(&conn, t.id, "2026-10-27").unwrap(), None);
    assert!(list_all_occurrence_states(&conn).unwrap().len() == 1);
    assert!(get_occurrences_by_todo(&conn, 999).unwrap().is_empty());
}

#[test]
fn reminders_pending_idempotent_ordering_boundaries_and_dismiss() {
    let (_dir, conn) = common::test_db();
    let t = create_todo(&conn, &draft("A"), 1_000).unwrap();
    insert_pending_reminder(&conn, t.id, "2026-10-27", 3_000, 1_000).unwrap();
    insert_pending_reminder(&conn, t.id, "2026-10-27", 4_000, 1_001).unwrap(); // 幂等
    assert_eq!(list_expired_reminders(&conn, 9_999).unwrap().len(), 1);
    let next = next_pending_reminder(&conn, 2_999).unwrap().unwrap();
    assert_eq!(next.fire_at, 3_000);
    assert_eq!(next.todo_id, t.id);
    assert_eq!(next.occurrence_date, "2026-10-27");
    assert_eq!(next.status, "pending");
    // 边界互补：> now 与 <= now
    assert!(next_pending_reminder(&conn, 3_000).unwrap().is_none());
    assert_eq!(list_expired_reminders(&conn, 3_000).unwrap().len(), 1);

    insert_pending_reminder(&conn, t.id, "2026-10-28", 5_000, 1_000).unwrap();
    assert_eq!(
        next_pending_reminder(&conn, 1_000).unwrap().unwrap().fire_at,
        3_000
    );

    let expired = list_expired_reminders(&conn, 5_000).unwrap();
    let ids: Vec<i64> = expired.iter().map(|r| r.id).collect();
    mark_reminders_fired(&conn, &ids).unwrap();
    assert!(list_expired_reminders(&conn, 5_000).unwrap().is_empty());
    assert!(next_pending_reminder(&conn, 1_000).unwrap().is_none());

    insert_snoozed_reminder(&conn, t.id, "2026-10-29", 9_000, 5_000).unwrap();
    let snoozed = next_pending_reminder(&conn, 8_999).unwrap().unwrap();
    assert_eq!(snoozed.status, "snoozed");
    assert_eq!(snoozed.fire_at, 9_000);
    dismiss_reminders_for(&conn, t.id).unwrap();
    assert!(next_pending_reminder(&conn, 8_999).unwrap().is_none());
}

#[test]
fn settings_json_roundtrip_and_all_keeps_invalid_raw() {
    let (_dir, conn) = common::test_db();
    set_setting(
        &conn,
        "strip_geometry",
        &json!({"x":1,"y":2,"w":600,"expandedH":380}),
    )
    .unwrap();
    assert_eq!(
        get_setting(&conn, "strip_geometry").unwrap().unwrap()["w"],
        600
    );
    assert_eq!(
        all_settings(&conn).unwrap()["strip_geometry"]["expandedH"],
        380
    );
    assert_eq!(get_setting(&conn, "missing").unwrap(), None);
    conn.execute(
        "INSERT INTO settings (key, value) VALUES ('broken', 'not-json')",
        [],
    )
    .unwrap();
    let all = all_settings(&conn).unwrap();
    assert_eq!(all["broken"], json!("not-json"));
}

#[test]
fn timer_upsert_pause_settle_reset_and_list() {
    let (_dir, conn) = common::test_db();
    let t = create_todo(&conn, &draft("A"), 1_000).unwrap();
    assert_eq!(get_timer(&conn, t.id, "").unwrap(), None);
    assert!(list_all_timers(&conn).unwrap().is_empty());

    upsert_timer(
        &conn,
        t.id,
        "",
        &TimerState {
            accumulated_ms: 100,
            running_since: Some(1_000),
            total_ms: None,
        },
    )
    .unwrap();
    pause_timer(&conn, t.id, "", 1_500).unwrap();
    let paused = get_timer(&conn, t.id, "").unwrap().unwrap();
    assert_eq!(paused.accumulated_ms, 600);
    assert_eq!(paused.running_since, None);
    // 非运行中暂停为空操作
    pause_timer(&conn, t.id, "", 9_999).unwrap();
    assert_eq!(get_timer(&conn, t.id, "").unwrap().unwrap().accumulated_ms, 600);

    // settle 合并当前运行段
    upsert_timer(
        &conn,
        t.id,
        "",
        &TimerState {
            accumulated_ms: 600,
            running_since: Some(2_000),
            total_ms: None,
        },
    )
    .unwrap();
    settle_timer(&conn, t.id, "", 2_400).unwrap();
    let settled = get_timer(&conn, t.id, "").unwrap().unwrap();
    assert_eq!(settled.accumulated_ms, 1_000);
    assert_eq!(settled.running_since, None);
    assert_eq!(settled.total_ms, Some(1_000));

    // 无记录 settle 空操作
    settle_timer(&conn, t.id, "2026-10-28", 3_000).unwrap();
    assert_eq!(get_timer(&conn, t.id, "2026-10-28").unwrap(), None);

    // resetCompleted 保留 accumulated，清 total/running
    reset_completed_timer(&conn, t.id, "").unwrap();
    let reset = get_timer(&conn, t.id, "").unwrap().unwrap();
    assert_eq!(reset.accumulated_ms, 1_000);
    assert_eq!(reset.total_ms, None);
    assert_eq!(reset.running_since, None);

    // 多任务 pause_all_running
    let b = create_todo(&conn, &draft("B"), 1_000).unwrap();
    let c = create_todo(&conn, &draft("C"), 1_000).unwrap();
    upsert_timer(
        &conn,
        b.id,
        "",
        &TimerState {
            accumulated_ms: 10,
            running_since: Some(1_000),
            total_ms: None,
        },
    )
    .unwrap();
    upsert_timer(
        &conn,
        c.id,
        "",
        &TimerState {
            accumulated_ms: 0,
            running_since: Some(1_200),
            total_ms: None,
        },
    )
    .unwrap();
    pause_all_running_timers(&conn, 2_000).unwrap();
    assert_eq!(get_timer(&conn, b.id, "").unwrap().unwrap().accumulated_ms, 1_010);
    assert_eq!(get_timer(&conn, c.id, "").unwrap().unwrap().accumulated_ms, 800);

    // getByTodo & listAll
    upsert_timer(
        &conn,
        b.id,
        "2026-10-28",
        &TimerState {
            accumulated_ms: 5,
            running_since: None,
            total_ms: Some(5),
        },
    )
    .unwrap();
    let by = get_timers_by_todo(&conn, b.id).unwrap();
    assert_eq!(by.len(), 2);
    assert_eq!(by.get("").unwrap().accumulated_ms, 1_010);
    let all = list_all_timers(&conn).unwrap();
    assert_eq!(all.len(), 4);
    let row = all
        .iter()
        .find(|r| r.todo_id == b.id && r.date == "2026-10-28")
        .unwrap();
    assert_eq!(row.total_ms, Some(5));
}
