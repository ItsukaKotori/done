mod common;

use done_lib::db::dao::{self, ListStatus};
use done_lib::domain::recurrence::date_to_local_ms;
use done_lib::domain::types::*;
use done_lib::services::todo;
use serde_json::json;

fn at(date: &str, time: &str) -> i64 {
    date_to_local_ms(date, time)
}

fn draft(title: &str) -> TodoDraft {
    TodoDraft {
        title: title.into(),
        notes: None,
        priority: 1,
        due_date: Some("2026-10-27".into()),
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

fn daily_draft() -> TodoDraft {
    TodoDraft {
        title: "喝水".into(),
        notes: None,
        priority: 1,
        due_date: Some("2026-10-20".into()),
        time_of_day: Some("10:00".into()),
        repeat_type: RepeatType::Daily,
        repeat_interval: None,
        repeat_weekdays: None,
        monthly_mode: None,
        monthly_day: None,
        monthly_weekday: None,
        monthly_which: None,
        start_date: Some("2026-10-20".into()),
        completed_at: None,
        tags: None,
    }
}

#[test]
fn create_fills_start_date_and_update_reanchors_rules() {
    let (_dir, conn) = common::test_db();
    let now = at("2026-10-27", "12:00");
    let mut d = daily_draft();
    d.due_date = Some("2026-10-25".into());
    d.start_date = None;
    let t = todo::create(&conn, &d, now).unwrap();
    assert_eq!(t.start_date.as_deref(), Some("2026-10-25"));

    // 改期同步锚点：只传 dueDate 与旧 startDate
    let patch: TodoPatch = serde_json::from_value(json!({
        "dueDate": "2026-10-26", "startDate": "2026-10-25"
    }))
    .unwrap();
    let t2 = todo::update(&conn, t.id, &patch, now + 1).unwrap().unwrap();
    assert_eq!(t2.start_date.as_deref(), Some("2026-10-26"));

    // 显式改动 startDate 时不被覆写
    let patch2: TodoPatch = serde_json::from_value(json!({
        "dueDate": "2026-10-27", "startDate": "2026-10-22"
    }))
    .unwrap();
    let t3 = todo::update(&conn, t.id, &patch2, now + 2).unwrap().unwrap();
    assert_eq!(t3.start_date.as_deref(), Some("2026-10-22"));
}

#[test]
fn repeating_daily_expands_and_complete_only_marks_that_day() {
    let (_dir, conn) = common::test_db();
    let now = at("2026-10-27", "12:00");
    let t = todo::create(&conn, &daily_draft(), now).unwrap();
    let items = todo::list(&conn, "2026-10-20", "2026-10-31", now).unwrap();
    assert_eq!(items.len(), 12);
    assert!(items.iter().all(|i| i.state == OccurrenceStatus::Active));
    todo::complete(&conn, t.id, Some("2026-10-20"), now + 1000).unwrap();
    let items = todo::list(&conn, "2026-10-20", "2026-10-21", now + 1000).unwrap();
    assert_eq!(items[0].state, OccurrenceStatus::Done);
    assert_eq!(items[1].state, OccurrenceStatus::Active);
}

#[test]
fn update_patch_distinguishes_absent_and_null() {
    let (_dir, conn) = common::test_db();
    let now = at("2026-10-27", "12:00");
    let t = todo::create(&conn, &daily_draft(), now).unwrap();
    let patch: TodoPatch = serde_json::from_value(json!({"completedAt": null})).unwrap();
    let updated = todo::update(&conn, t.id, &patch, now + 1).unwrap().unwrap();
    assert!(updated.notes.is_none());
    assert_eq!(updated.title, "喝水");
    assert_eq!(updated.start_date, t.start_date);
    let patch2: TodoPatch = serde_json::from_value(json!({"title": "多喝水"})).unwrap();
    let updated2 = todo::update(&conn, t.id, &patch2, now + 2).unwrap().unwrap();
    assert_eq!(updated2.title, "多喝水");
    assert_eq!(updated2.start_date, t.start_date);

    // 显式 null 清空可空字段并触发锚点重算
    let patch3: TodoPatch = serde_json::from_value(json!({"dueDate": null})).unwrap();
    let updated3 = todo::update(&conn, t.id, &patch3, now + 3).unwrap().unwrap();
    assert_eq!(updated3.due_date, None);
    assert_eq!(updated3.start_date, None);

    // 缺失字段与空 patch 不改动
    let empty: TodoPatch = serde_json::from_value(json!({})).unwrap();
    let updated4 = todo::update(&conn, t.id, &empty, now + 4).unwrap().unwrap();
    assert_eq!(updated4.title, "多喝水");

    // 不存在的 id 返回 None
    assert!(todo::update(&conn, 999, &empty, now).unwrap().is_none());
}

#[test]
fn timer_single_running_constraint_and_settle_on_complete() {
    let (_dir, conn) = common::test_db();
    let now = at("2026-10-27", "12:00");
    let today = done_lib::domain::recurrence::today_str(now);
    let once = |title: &str| TodoDraft {
        title: title.into(),
        notes: None,
        priority: 1,
        due_date: Some(today.clone()),
        time_of_day: None,
        repeat_type: RepeatType::None,
        repeat_interval: None,
        repeat_weekdays: None,
        monthly_mode: None,
        monthly_day: None,
        monthly_weekday: None,
        monthly_which: None,
        start_date: Some(today.clone()),
        completed_at: None,
        tags: None,
    };
    let a = todo::create(&conn, &once("A"), now).unwrap();
    let b = todo::create(&conn, &once("B"), now).unwrap();

    todo::start_timer(&conn, a.id, None, now + 1_000).unwrap();
    todo::start_timer(&conn, b.id, None, now + 5_000).unwrap();
    let items = todo::list(&conn, &today, &today, now + 5_000).unwrap();
    let ta = items
        .iter()
        .find(|i| i.todo_id == a.id)
        .unwrap()
        .timer
        .as_ref()
        .unwrap();
    let tb = items
        .iter()
        .find(|i| i.todo_id == b.id)
        .unwrap()
        .timer
        .as_ref()
        .unwrap();
    assert!(ta.running_since.is_none());
    assert_eq!(ta.accumulated_ms, 4_000);
    assert_eq!(tb.running_since, Some(now + 5_000));

    todo::complete(&conn, b.id, None, now + 8_000).unwrap();
    let items = todo::list(&conn, &today, &today, now + 8_000).unwrap();
    let tb = items
        .iter()
        .find(|i| i.todo_id == b.id)
        .unwrap()
        .timer
        .as_ref()
        .unwrap();
    assert_eq!(tb.total_ms, Some(3_000));
    assert!(tb.running_since.is_none());
}

#[test]
fn overdue_rules_and_sorting() {
    let (_dir, conn) = common::test_db();
    let now = at("2026-10-27", "12:00");
    let past = todo::create(&conn, &draft("过去"), now).unwrap();
    // 默认 dueDate 2026-10-27；再造过去的
    let mut past_draft = draft("更早");
    past_draft.due_date = Some("2026-10-20".into());
    let early = todo::create(&conn, &past_draft, now).unwrap();
    let mut early_item = draft("早九点");
    early_item.time_of_day = Some("09:00".into());
    let early_t = todo::create(&conn, &early_item, now).unwrap();
    let mut late_item = draft("晚九点");
    late_item.time_of_day = Some("21:00".into());
    let late_t = todo::create(&conn, &late_item, now).unwrap();

    let items = todo::list(&conn, "2026-10-20", "2026-10-27", now).unwrap();
    let find = |id: i64| items.iter().find(|i| i.todo_id == id).unwrap();
    assert!(find(early.id).overdue);
    assert!(find(early_t.id).overdue);
    assert!(!find(late_t.id).overdue);
    assert!(!find(past.id).overdue);
    let dates: Vec<&str> = items.iter().map(|i| i.date.as_str()).collect();
    assert_eq!(dates.first(), Some(&"2026-10-20"));
    assert_eq!(dates.last(), Some(&"2026-10-27"));
}

#[test]
fn list_sorts_by_date_then_todo_id() {
    let (_dir, conn) = common::test_db();
    let now = at("2026-10-27", "12:00");
    let mut d1 = draft("A");
    d1.repeat_type = RepeatType::Daily;
    d1.due_date = Some("2026-10-26".into());
    let a = todo::create(&conn, &d1, now).unwrap();
    let mut d2 = d1.clone();
    d2.title = "B".into();
    let b = todo::create(&conn, &d2, now).unwrap();
    let items = todo::list(&conn, "2026-10-27", "2026-10-27", now).unwrap();
    assert_eq!(
        items
            .iter()
            .map(|i| (i.date.as_str(), i.todo_id))
            .collect::<Vec<_>>(),
        vec![("2026-10-27", a.id), ("2026-10-27", b.id)]
    );
}

#[test]
fn set_status_branches() {
    let (_dir, conn) = common::test_db();
    let now = at("2026-10-27", "12:00");
    // 重复任务
    let t = todo::create(&conn, &daily_draft(), now).unwrap();
    todo::set_status(&conn, t.id, "2026-10-28", OccurrenceStatus::Skipped, now).unwrap();
    let items = todo::list(&conn, "2026-10-28", "2026-10-28", now).unwrap();
    assert_eq!(items[0].state, OccurrenceStatus::Skipped);
    todo::set_status(&conn, t.id, "2026-10-28", OccurrenceStatus::Active, now).unwrap();
    let items = todo::list(&conn, "2026-10-28", "2026-10-28", now).unwrap();
    assert_eq!(items[0].state, OccurrenceStatus::Active);
    assert_eq!(
        dao::get_occurrence_state(&conn, t.id, "2026-10-28").unwrap(),
        None
    );
    todo::set_status(&conn, t.id, "2026-10-29", OccurrenceStatus::Done, now).unwrap();
    let details = dao::get_occurrence_details_by_todo(&conn, t.id).unwrap();
    assert_eq!(
        details.get("2026-10-29"),
        Some(&(OccurrenceStatus::Done, Some(now)))
    );
    todo::set_status(&conn, t.id, "2026-10-28", OccurrenceStatus::Skipped, now).unwrap();
    let details = dao::get_occurrence_details_by_todo(&conn, t.id).unwrap();
    assert_eq!(
        details.get("2026-10-28"),
        Some(&(OccurrenceStatus::Skipped, None))
    );

    // 一次性任务
    let one = todo::create(&conn, &draft("once"), now).unwrap();
    todo::set_status(&conn, one.id, "2026-10-27", OccurrenceStatus::Done, now).unwrap();
    let items = todo::list(&conn, "2026-10-27", "2026-10-27", now).unwrap();
    assert_eq!(
        items.iter().find(|i| i.todo_id == one.id).unwrap().state,
        OccurrenceStatus::Done
    );
    todo::set_status(&conn, one.id, "2026-10-27", OccurrenceStatus::Active, now).unwrap();
    let items = todo::list(&conn, "2026-10-27", "2026-10-27", now).unwrap();
    assert_eq!(
        items.iter().find(|i| i.todo_id == one.id).unwrap().state,
        OccurrenceStatus::Active
    );
    todo::set_status(&conn, one.id, "2026-10-27", OccurrenceStatus::Skipped, now).unwrap();
    let items = todo::list(&conn, "2026-10-27", "2026-10-27", now).unwrap();
    assert_eq!(
        items.iter().find(|i| i.todo_id == one.id).unwrap().state,
        OccurrenceStatus::Active
    );
    assert!(dao::get_occurrence_state(&conn, one.id, "2026-10-27")
        .unwrap()
        .is_none());
}

#[test]
fn complete_one_time_marks_completed_at_and_listall_filters() {
    let (_dir, conn) = common::test_db();
    let now = at("2026-10-27", "12:00");
    let t = todo::create(&conn, &draft("t"), now).unwrap();
    todo::create(&conn, &draft("open"), now).unwrap();
    todo::complete(&conn, t.id, None, now + 500).unwrap();
    let stored = dao::get_todo(&conn, t.id).unwrap().unwrap();
    assert_eq!(stored.completed_at, Some(now + 500));
    assert_eq!(todo::list_all(&conn, ListStatus::Open).unwrap().len(), 1);
    let done = todo::list_all(&conn, ListStatus::Done).unwrap();
    assert_eq!(done.len(), 1);
    assert_eq!(done[0].id, t.id);
    assert_eq!(todo::list_all(&conn, ListStatus::All).unwrap().len(), 2);
}

#[test]
fn update_rule_reflects_in_list_and_remove_hides_item() {
    let (_dir, conn) = common::test_db();
    let now = at("2026-10-27", "12:00");
    let t = todo::create(&conn, &daily_draft(), now).unwrap();
    let patch: TodoPatch = serde_json::from_value(json!({
        "repeatType": "weekly", "repeatWeekdays": [1]
    }))
    .unwrap();
    todo::update(&conn, t.id, &patch, now).unwrap();
    let items = todo::list(&conn, "2026-10-27", "2026-11-03", now).unwrap();
    assert_eq!(
        items.iter().map(|i| i.date.as_str()).collect::<Vec<_>>(),
        vec!["2026-11-02"]
    );
    todo::delete(&conn, t.id).unwrap();
    assert!(todo::list(&conn, "2026-10-27", "2026-11-03", now)
        .unwrap()
        .is_empty());
}

#[test]
fn update_reanchors_one_time_task_and_dialog_payload() {
    let (_dir, conn) = common::test_db();
    let now = at("2026-10-27", "12:00");
    let t = todo::create(&conn, &draft("t"), now).unwrap();
    let patch: TodoPatch = serde_json::from_value(json!({"dueDate": "2026-10-30"})).unwrap();
    todo::update(&conn, t.id, &patch, now).unwrap();
    assert!(todo::list(&conn, "2026-10-27", "2026-10-27", now)
        .unwrap()
        .is_empty());
    let items = todo::list(&conn, "2026-10-30", "2026-10-30", now).unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].date, "2026-10-30");
    assert_eq!(
        dao::get_todo(&conn, t.id).unwrap().unwrap().start_date.as_deref(),
        Some("2026-10-30")
    );

    // 对话框原样回传旧 startDate + 新 dueDate
    let dialog_patch: TodoPatch = serde_json::from_value(json!({
        "dueDate": "2026-11-02", "startDate": "2026-10-30"
    }))
    .unwrap();
    todo::update(&conn, t.id, &dialog_patch, now).unwrap();
    assert_eq!(
        dao::get_todo(&conn, t.id).unwrap().unwrap().start_date.as_deref(),
        Some("2026-11-02")
    );
    assert!(todo::list(&conn, "2026-10-30", "2026-10-30", now)
        .unwrap()
        .is_empty());
    assert_eq!(
        todo::list(&conn, "2026-11-02", "2026-11-02", now)
            .unwrap()
            .len(),
        1
    );

    // 显式改动 startDate（真正重定锚）时不被覆写
    let explicit: TodoPatch = serde_json::from_value(json!({
        "dueDate": "2026-11-10", "startDate": "2026-11-05"
    }))
    .unwrap();
    todo::update(&conn, t.id, &explicit, now).unwrap();
    assert_eq!(
        dao::get_todo(&conn, t.id).unwrap().unwrap().start_date.as_deref(),
        Some("2026-11-05")
    );
}

#[test]
fn preview_variants() {
    let (_dir, conn) = common::test_db();
    let now = at("2026-10-27", "12:00");
    let d = TodoDraft {
        repeat_type: RepeatType::Daily,
        due_date: Some("2026-10-27".into()),
        start_date: Some("2026-10-27".into()),
        ..draft("preview")
    };
    assert_eq!(
        todo::preview(&conn, &d, 5, None, now).unwrap(),
        vec![
            "2026-10-27",
            "2026-10-28",
            "2026-10-29",
            "2026-10-30",
            "2026-10-31"
        ]
    );

    let t = todo::create(&conn, &d, now).unwrap();
    todo::set_status(&conn, t.id, "2026-10-28", OccurrenceStatus::Skipped, now).unwrap();
    todo::complete(&conn, t.id, Some("2026-10-29"), now).unwrap();
    let edit_draft = TodoDraft {
        repeat_type: t.repeat_type,
        due_date: t.due_date.clone(),
        start_date: t.start_date.clone(),
        ..d
    };
    assert_eq!(
        todo::preview(&conn, &edit_draft, 5, None, now).unwrap(),
        vec![
            "2026-10-27",
            "2026-10-28",
            "2026-10-29",
            "2026-10-30",
            "2026-10-31"
        ]
    );
    assert_eq!(
        todo::preview(&conn, &edit_draft, 5, Some(t.id), now).unwrap(),
        vec![
            "2026-10-27",
            "2026-10-30",
            "2026-10-31",
            "2026-11-01",
            "2026-11-02"
        ]
    );

    let mut future = draft("once");
    future.due_date = Some("2026-12-31".into());
    assert_eq!(
        todo::preview(&conn, &future, 5, None, now).unwrap(),
        vec!["2026-12-31"]
    );
    let mut past = draft("once");
    past.due_date = Some("2026-10-01".into());
    assert!(todo::preview(&conn, &past, 5, None, now).unwrap().is_empty());

    // 一次性的锚点缺省今天
    let mut no_date = draft("once");
    no_date.due_date = None;
    assert_eq!(
        todo::preview(&conn, &no_date, 5, None, now).unwrap(),
        vec!["2026-10-27"]
    );
}

#[test]
fn timer_accumulation_recurring_and_list_attachment() {
    let (_dir, conn) = common::test_db();
    let mut now = 1_000_000_i64;
    let t = todo::create(&conn, &draft("t"), at("2026-10-27", "12:00")).unwrap();
    todo::start_timer(&conn, t.id, None, now).unwrap();
    now += 5_000;
    todo::pause_timer(&conn, t.id, None, now).unwrap();
    assert_eq!(
        dao::get_timer(&conn, t.id, "").unwrap().unwrap(),
        TimerState {
            accumulated_ms: 5_000,
            running_since: None,
            total_ms: None
        }
    );
    now += 1_000;
    todo::start_timer(&conn, t.id, None, now).unwrap();
    now += 3_000;
    todo::pause_timer(&conn, t.id, None, now).unwrap();
    assert_eq!(
        dao::get_timer(&conn, t.id, "").unwrap().unwrap().accumulated_ms,
        8_000
    );

    // complete 冻结 totalMs
    now += 1_000;
    todo::start_timer(&conn, t.id, None, now).unwrap();
    now += 6_000;
    todo::complete(&conn, t.id, None, now).unwrap();
    let timer = dao::get_timer(&conn, t.id, "").unwrap().unwrap();
    assert_eq!(timer.accumulated_ms, 14_000);
    assert_eq!(timer.running_since, None);
    assert_eq!(timer.total_ms, Some(14_000));

    // 取消完成保留累计、清 total；再开始继续累加
    todo::set_status(&conn, t.id, "2026-10-27", OccurrenceStatus::Active, now).unwrap();
    let timer = dao::get_timer(&conn, t.id, "").unwrap().unwrap();
    assert_eq!(
        timer,
        TimerState {
            accumulated_ms: 14_000,
            running_since: None,
            total_ms: None
        }
    );
    todo::start_timer(&conn, t.id, None, now).unwrap();
    now += 2_000;
    todo::complete(&conn, t.id, None, now).unwrap();
    assert_eq!(
        dao::get_timer(&conn, t.id, "").unwrap().unwrap().total_ms,
        Some(16_000)
    );

    // 重复任务按发生日独立计时
    let r = todo::create(&conn, &daily_draft(), at("2026-10-27", "12:00")).unwrap();
    todo::start_timer(&conn, r.id, Some("2026-10-27"), now).unwrap();
    now += 3_000;
    todo::pause_timer(&conn, r.id, Some("2026-10-27"), now).unwrap();
    todo::start_timer(&conn, r.id, Some("2026-10-28"), now).unwrap();
    now += 1_000;
    todo::pause_timer(&conn, r.id, Some("2026-10-28"), now).unwrap();
    assert_eq!(
        dao::get_timer(&conn, r.id, "2026-10-27").unwrap().unwrap().accumulated_ms,
        3_000
    );
    assert_eq!(
        dao::get_timer(&conn, r.id, "2026-10-28").unwrap().unwrap().accumulated_ms,
        1_000
    );

    // list 关联 timer（一次性用 '' 键）
    todo::start_timer(&conn, t.id, None, now).unwrap();
    let items = todo::list(&conn, "2026-10-27", "2026-10-27", now).unwrap();
    let item = items.iter().find(|i| i.todo_id == t.id).unwrap();
    assert_eq!(item.timer.as_ref().unwrap().running_since, Some(now));

    // listAll：一次性带 timer，重复任务 timer 为 None
    let rows = todo::list_all(&conn, ListStatus::All).unwrap();
    assert_eq!(
        rows.iter()
            .find(|x| x.id == t.id)
            .unwrap()
            .timer
            .as_ref()
            .unwrap()
            .running_since,
        Some(now)
    );
    assert!(rows.iter().find(|x| x.id == r.id).unwrap().timer.is_none());
}

#[test]
fn history_summary_limit_and_edge_cases() {
    let (_dir, conn) = common::test_db();
    let now = at("2026-10-30", "12:00");
    let d = TodoDraft {
        repeat_type: RepeatType::Daily,
        due_date: Some("2026-10-20".into()),
        start_date: Some("2026-10-20".into()),
        ..draft("h")
    };
    let t = todo::create(&conn, &d, now).unwrap();
    todo::set_status(&conn, t.id, "2026-10-21", OccurrenceStatus::Done, now).unwrap();
    todo::set_status(&conn, t.id, "2026-10-25", OccurrenceStatus::Done, now).unwrap();
    todo::set_status(&conn, t.id, "2026-10-22", OccurrenceStatus::Skipped, now).unwrap();

    let h = todo::history(&conn, t.id, 60, now).unwrap();
    assert_eq!(h.total, 11);
    assert_eq!(h.done_count, 2);
    assert_eq!(h.skipped_count, 1);
    assert_eq!(h.rate, 18); // round(2/11*100)
    assert_eq!(h.items[0].date, "2026-10-30");
    let done = h.items.iter().find(|i| i.date == "2026-10-25").unwrap();
    assert_eq!(done.state, OccurrenceStatus::Done);
    assert_eq!(done.done_at, Some(now));
    let skipped = h.items.iter().find(|i| i.date == "2026-10-22").unwrap();
    assert_eq!(skipped.state, OccurrenceStatus::Skipped);
    assert_eq!(skipped.done_at, None);

    let h3 = todo::history(&conn, t.id, 3, now).unwrap();
    assert_eq!(h3.items.len(), 3);
    assert_eq!(h3.total, 11);
    assert_eq!(h3.done_count, 2);

    // 一次性任务返回空汇总
    let one = todo::create(&conn, &draft("one"), now).unwrap();
    let empty = todo::history(&conn, one.id, 60, now).unwrap();
    assert_eq!(
        empty,
        OccurrenceHistory {
            done_count: 0,
            skipped_count: 0,
            total: 0,
            rate: 0,
            items: vec![]
        }
    );

    // 未来锚点返回空汇总
    let mut future = d.clone();
    future.due_date = Some("2026-11-30".into());
    future.start_date = Some("2026-11-30".into());
    let f = todo::create(&conn, &future, now).unwrap();
    assert_eq!(todo::history(&conn, f.id, 60, now).unwrap().total, 0);

    // 不存在任务返回空汇总
    assert_eq!(todo::history(&conn, 999, 60, now).unwrap().total, 0);
}

#[test]
fn tags_flow_through_service() {
    let (_dir, conn) = common::test_db();
    let now = at("2026-10-27", "12:00");
    let mut d = draft("tagged");
    d.tags = Some(vec![" a ".into(), "b".into(), "a".into(), "".into()]);
    let t = todo::create(&conn, &d, now).unwrap();
    assert_eq!(t.tags, vec!["a", "b"]);

    let patch: TodoPatch =
        serde_json::from_value(json!({"tags": ["y", "z", "y"]})).unwrap();
    let u = todo::update(&conn, t.id, &patch, now + 1).unwrap().unwrap();
    assert_eq!(u.tags, vec!["y", "z"]);

    let patch2: TodoPatch = serde_json::from_value(json!({"title": "changed"})).unwrap();
    let u2 = todo::update(&conn, t.id, &patch2, now + 2).unwrap().unwrap();
    assert_eq!(u2.tags, vec!["y", "z"]);
    assert_eq!(
        dao::get_todo(&conn, t.id).unwrap().unwrap().tags,
        vec!["y", "z"]
    );

    // 显式 null 清空 tags
    let patch3: TodoPatch = serde_json::from_value(json!({"tags": null})).unwrap();
    let u3 = todo::update(&conn, t.id, &patch3, now + 3).unwrap().unwrap();
    assert!(u3.tags.is_empty());
}
