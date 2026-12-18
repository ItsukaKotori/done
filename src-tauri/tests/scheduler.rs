mod common;

use done_lib::db::dao;
use done_lib::domain::recurrence::date_to_local_ms;
use done_lib::domain::types::*;
use done_lib::services::scheduler::{Notifier, NotifyItem, SchedulerCore};
use done_lib::services::todo;
use rusqlite::Connection;
use serde_json::json;
use std::sync::{Arc, Mutex};

struct FakeNotifier {
    calls: Mutex<Vec<(Vec<NotifyItem>, bool)>>,
}

impl Notifier for FakeNotifier {
    fn notify(&self, items: &[NotifyItem], sound: bool) {
        self.calls.lock().unwrap().push((items.to_vec(), sound));
    }
}

fn at(date: &str, hhmm: &str) -> i64 {
    date_to_local_ms(date, hhmm)
}

fn daily_draft(title: &str, date: &str, time: Option<&str>) -> TodoDraft {
    TodoDraft {
        title: title.into(),
        notes: None,
        priority: 1,
        due_date: Some(date.into()),
        time_of_day: time.map(Into::into),
        repeat_type: RepeatType::Daily,
        repeat_interval: None,
        repeat_weekdays: None,
        monthly_mode: None,
        monthly_day: None,
        monthly_weekday: None,
        monthly_which: None,
        start_date: Some(date.into()),
        completed_at: None,
        tags: None,
    }
}

fn one_time_draft(title: &str, date: &str, time: Option<&str>) -> TodoDraft {
    TodoDraft {
        repeat_type: RepeatType::None,
        ..daily_draft(title, date, time)
    }
}

fn setup(conn: Connection) -> (Arc<Mutex<Connection>>, Arc<FakeNotifier>, SchedulerCore) {
    let arc = Arc::new(Mutex::new(conn));
    let fake = Arc::new(FakeNotifier {
        calls: Mutex::new(Vec::new()),
    });
    let core = SchedulerCore::new(arc.clone(), fake.clone());
    (arc, fake, core)
}

#[test]
fn sync_all_enqueues_today_future_and_skips_completed_or_no_time() {
    let (_dir, conn) = common::test_db();
    todo::create(&conn, &daily_draft("喝水", "2026-10-27", Some("10:00")), at("2026-10-27", "09:00"))
        .unwrap();
    todo::create(&conn, &one_time_draft("无时刻", "2026-10-27", None), at("2026-10-27", "09:00"))
        .unwrap();
    let completed = todo::create(
        &conn,
        &one_time_draft("已完成", "2026-10-27", Some("10:00")),
        at("2026-10-27", "09:00"),
    )
    .unwrap();
    todo::complete(&conn, completed.id, None, at("2026-10-27", "09:00")).unwrap();
    let (arc, fake, core) = setup(conn);
    let now = at("2026-10-27", "09:00");
    core.sync_all(now);
    core.start(now);
    assert!(fake.calls.lock().unwrap().is_empty());
    assert_eq!(core.next_fire_delay_ms(now), Some(3_600_000));
    let pending = dao::next_pending_reminder(&arc.lock().unwrap(), now)
        .unwrap()
        .unwrap();
    assert_eq!(pending.fire_at, at("2026-10-27", "10:00"));
}

#[test]
fn tick_delivers_marks_fired_and_rolls_to_next_day() {
    let (_dir, conn) = common::test_db();
    let t = todo::create(
        &conn,
        &daily_draft("喝水", "2026-10-27", Some("10:00")),
        at("2026-10-27", "09:00"),
    )
    .unwrap();
    let (arc, fake, core) = setup(conn);
    core.sync_all(at("2026-10-27", "09:00"));
    core.tick(at("2026-10-27", "10:00"));
    {
        let calls = fake.calls.lock().unwrap();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].0[0].todo_id, t.id);
        assert_eq!(calls[0].0[0].occurrence_date, "2026-10-27");
        assert_eq!(calls[0].0[0].title, "喝水");
        assert_eq!(calls[0].0[0].time_of_day.as_deref(), Some("10:00"));
        assert!(!calls[0].0[0].overdue);
        assert!(calls[0].1);
    }
    let next = dao::next_pending_reminder(&arc.lock().unwrap(), at("2026-10-27", "10:00"))
        .unwrap()
        .unwrap();
    assert_eq!(next.fire_at, at("2026-10-28", "10:00"));
}

#[test]
fn arm_only_schedules_nearest_fire() {
    let (_dir, conn) = common::test_db();
    todo::create(&conn, &daily_draft("A", "2026-10-27", Some("10:00")), at("2026-10-27", "09:00")).unwrap();
    todo::create(&conn, &daily_draft("B", "2026-10-27", Some("11:00")), at("2026-10-27", "09:00")).unwrap();
    let (arc, _fake, core) = setup(conn);
    core.sync_all(at("2026-10-27", "09:00"));
    assert_eq!(core.next_fire_delay_ms(at("2026-10-27", "09:00")), Some(3_600_000));
    let conn = arc.lock().unwrap();
    assert_eq!(
        dao::next_pending_reminder(&conn, at("2026-10-27", "09:00"))
            .unwrap()
            .unwrap()
            .fire_at,
        at("2026-10-27", "10:00")
    );
    assert_eq!(dao::list_expired_reminders(&conn, at("2026-10-27", "23:59")).unwrap().len(), 2);
}

#[test]
fn completed_or_skipped_today_rolls_to_next_day() {
    let (_dir, conn) = common::test_db();
    let daily = todo::create(
        &conn,
        &daily_draft("喝水", "2026-10-27", Some("10:00")),
        at("2026-10-27", "09:00"),
    )
    .unwrap();
    dao::set_occurrence_state(&conn, daily.id, "2026-10-27", OccurrenceStatus::Done, Some(1))
        .unwrap();
    let skipped = todo::create(
        &conn,
        &daily_draft("跳", "2026-10-27", Some("10:00")),
        at("2026-10-27", "09:00"),
    )
    .unwrap();
    dao::set_occurrence_state(&conn, skipped.id, "2026-10-27", OccurrenceStatus::Skipped, None)
        .unwrap();
    let clean = todo::create(
        &conn,
        &daily_draft("干净", "2026-10-27", Some("10:00")),
        at("2026-10-27", "09:00"),
    )
    .unwrap();
    let (arc, _fake, core) = setup(conn);
    let now = at("2026-10-27", "09:00");
    core.sync_all(now);
    let conn = arc.lock().unwrap();
    // 三条都排上：done/skipped 顺延到次日；未标记的仍排今天
    assert_eq!(
        dao::next_pending_reminder(&conn, now).unwrap().unwrap().fire_at,
        at("2026-10-27", "10:00")
    );
    let expired = dao::list_expired_reminders(&conn, at("2026-10-28", "23:00")).unwrap();
    assert_eq!(expired.len(), 3);
    let by_todo = |id: i64| expired.iter().find(|r| r.todo_id == id).unwrap();
    assert_eq!(by_todo(daily.id).fire_at, at("2026-10-28", "10:00"));
    assert_eq!(by_todo(skipped.id).fire_at, at("2026-10-28", "10:00"));
    assert_eq!(by_todo(clean.id).fire_at, at("2026-10-27", "10:00"));
}

#[test]
fn far_reminder_delay_is_clamped() {
    let (_dir, conn) = common::test_db();
    let far = "2026-12-06";
    todo::create(&conn, &daily_draft("远期", far, Some("10:00")), 1_000).unwrap();
    let (_arc, _fake, core) = setup(conn);
    core.sync_all(at("2026-10-27", "09:00"));
    let delay = core.next_fire_delay_ms(at("2026-10-27", "09:00")).unwrap();
    assert!(delay > 0);
    assert_eq!(delay, 2_147_000_000);
}

#[test]
fn start_delivers_expired_as_overdue_and_rolls() {
    let (_dir, conn) = common::test_db();
    todo::create(
        &conn,
        &daily_draft("喝水", "2026-10-27", Some("10:00")),
        at("2026-10-27", "09:00"),
    )
    .unwrap();
    let (arc, fake, core) = setup(conn);
    core.sync_all(at("2026-10-27", "09:00"));
    core.start(at("2026-10-27", "15:00"));
    {
        let calls = fake.calls.lock().unwrap();
        assert_eq!(calls.len(), 1);
        assert!(calls[0].0[0].overdue);
    }
    let conn = arc.lock().unwrap();
    let pending: Vec<_> = dao::list_expired_reminders(&conn, at("2026-12-01", "00:00")).unwrap();
    assert!(pending.iter().any(|r| r.fire_at == at("2026-10-28", "10:00")));
}

#[test]
fn multiple_expired_merge_into_one_notify_call() {
    let (_dir, conn) = common::test_db();
    todo::create(&conn, &daily_draft("A", "2026-10-27", Some("08:00")), at("2026-10-27", "07:00")).unwrap();
    todo::create(&conn, &daily_draft("B", "2026-10-27", Some("09:00")), at("2026-10-27", "07:00")).unwrap();
    let (_arc, fake, core) = setup(conn);
    core.sync_all(at("2026-10-27", "07:00"));
    core.start(at("2026-10-27", "12:00"));
    let calls = fake.calls.lock().unwrap();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].0.len(), 2);
    assert_eq!(calls[0].0[0].title, "A");
    assert_eq!(calls[0].0[1].title, "B");
}

#[test]
fn pause_consumes_silently_and_does_not_catch_up() {
    let (_dir, conn) = common::test_db();
    todo::create(
        &conn,
        &daily_draft("喝水", "2026-10-27", Some("10:00")),
        at("2026-10-27", "09:00"),
    )
    .unwrap();
    let (arc, fake, core) = setup(conn);
    let start = at("2026-10-27", "09:00");
    core.sync_all(start);
    core.pause(7_200_000, start); // 静音 2 小时，覆盖 10:00 触发点
    core.start(start);
    core.tick(at("2026-10-27", "10:00"));
    assert!(fake.calls.lock().unwrap().is_empty());
    let conn = arc.lock().unwrap();
    let fired: i64 = conn
        .query_row("SELECT COUNT(*) FROM reminders WHERE status = 'fired'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(fired, 1);
    let next = dao::next_pending_reminder(&conn, at("2026-10-27", "10:00"))
        .unwrap()
        .unwrap();
    assert_eq!(next.fire_at, at("2026-10-28", "10:00"));
    drop(conn);
    // 静音结束后也不补发
    core.tick(at("2026-10-27", "12:00"));
    assert!(fake.calls.lock().unwrap().is_empty());
}

#[test]
fn sync_for_dismisses_old_pending_and_reschedules() {
    let (_dir, conn) = common::test_db();
    let t = todo::create(
        &conn,
        &daily_draft("喝水", "2026-10-27", Some("10:00")),
        at("2026-10-27", "09:00"),
    )
    .unwrap();
    let (arc, _fake, core) = setup(conn);
    let now = at("2026-10-27", "09:00");
    core.sync_all(now);
    let patch: TodoPatch = serde_json::from_value(json!({"timeOfDay": "14:00"})).unwrap();
    let updated = todo::update(&arc.lock().unwrap(), t.id, &patch, now).unwrap().unwrap();
    core.sync_for(&updated, now);
    let conn = arc.lock().unwrap();
    let dismissed: i64 = conn
        .query_row("SELECT COUNT(*) FROM reminders WHERE status = 'dismissed'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(dismissed, 1);
    let next = dao::next_pending_reminder(&conn, now).unwrap().unwrap();
    assert_eq!(next.fire_at, at("2026-10-27", "14:00"));
}

#[test]
fn snooze_schedules_and_fires() {
    let (_dir, conn) = common::test_db();
    let t = todo::create(
        &conn,
        &daily_draft("喝水", "2026-10-27", Some("10:00")),
        at("2026-10-27", "09:00"),
    )
    .unwrap();
    let (arc, fake, core) = setup(conn);
    core.sync_all(at("2026-10-27", "09:00"));
    core.tick(at("2026-10-27", "10:00"));
    assert_eq!(fake.calls.lock().unwrap().len(), 1);
    core.snooze(t.id, "2026-10-27", 10, at("2026-10-27", "10:00"));
    {
        let conn = arc.lock().unwrap();
        let row = dao::next_pending_reminder(&conn, at("2026-10-27", "10:00"))
            .unwrap()
            .unwrap();
        assert_eq!(row.status, "snoozed");
        assert_eq!(row.fire_at, at("2026-10-27", "10:10"));
    }
    core.tick(at("2026-10-27", "10:10"));
    assert_eq!(fake.calls.lock().unwrap().len(), 2);
    let conn = arc.lock().unwrap();
    let fired: i64 = conn
        .query_row("SELECT COUNT(*) FROM reminders WHERE status = 'fired'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(fired, 2);
}

#[test]
fn one_time_task_only_schedules_once_and_not_after_due() {
    let (_dir, conn) = common::test_db();
    todo::create(
        &conn,
        &one_time_draft("一次性", "2026-10-27", Some("10:00")),
        at("2026-10-27", "09:00"),
    )
    .unwrap();
    let (arc, fake, core) = setup(conn);
    core.sync_all(at("2026-10-27", "09:00"));
    core.tick(at("2026-10-27", "10:00"));
    assert_eq!(fake.calls.lock().unwrap().len(), 1);
    core.sync_all(at("2026-10-27", "10:00"));
    {
        let conn = arc.lock().unwrap();
        assert!(dao::next_pending_reminder(&conn, at("2026-10-27", "10:00")).unwrap().is_none());
    }
    core.start(at("2026-10-27", "11:00"));
    assert_eq!(fake.calls.lock().unwrap().len(), 1);
}

#[test]
fn notify_sound_setting_is_passed_to_notifier() {
    let (_dir, conn) = common::test_db();
    dao::set_setting(&conn, "notify_sound", &json!(false)).unwrap();
    todo::create(
        &conn,
        &daily_draft("喝水", "2026-10-27", Some("10:00")),
        at("2026-10-27", "09:00"),
    )
    .unwrap();
    let (_arc, fake, core) = setup(conn);
    core.sync_all(at("2026-10-27", "09:00"));
    core.tick(at("2026-10-27", "10:00"));
    let calls = fake.calls.lock().unwrap();
    assert_eq!(calls.len(), 1);
    assert!(!calls[0].1);
}
