use crate::db::dao;
use crate::domain::recurrence::{
    date_to_local_ms, date_to_num, next_occurrences, occurrences_in_range, today_str,
};
use crate::domain::types::{
    ListStatus, OccurrenceHistory, OccurrenceHistoryItem, OccurrenceItem, OccurrenceStatus,
    RecurrenceSpec, RepeatType, Todo, TodoDraft, TodoPatch,
};
use crate::error::AppResult;
use rusqlite::Connection;
use std::collections::HashSet;

fn spec_of_todo(t: &Todo) -> RecurrenceSpec {
    RecurrenceSpec {
        repeat_type: t.repeat_type,
        repeat_interval: t.repeat_interval,
        repeat_weekdays: t.repeat_weekdays.clone(),
        monthly_mode: t.monthly_mode,
        monthly_day: t.monthly_day,
        monthly_weekday: t.monthly_weekday,
        monthly_which: t.monthly_which,
    }
}

fn spec_of_draft(d: &TodoDraft) -> RecurrenceSpec {
    RecurrenceSpec {
        repeat_type: d.repeat_type,
        repeat_interval: d.repeat_interval,
        repeat_weekdays: d.repeat_weekdays.clone(),
        monthly_mode: d.monthly_mode,
        monthly_day: d.monthly_day,
        monthly_weekday: d.monthly_weekday,
        monthly_which: d.monthly_which,
    }
}

/// 计时键：一次性任务用 '' 哨兵，重复任务用发生日。
fn timer_key(t: &Todo, date: Option<&str>) -> String {
    if t.repeat_type == RepeatType::None {
        String::new()
    } else {
        date.unwrap_or("").to_string()
    }
}

fn make_item(
    t: &Todo,
    date: &str,
    state: OccurrenceStatus,
    today: &str,
    now: i64,
) -> OccurrenceItem {
    let overdue = state == OccurrenceStatus::Active
        && (date_to_num(date) < date_to_num(today)
            || (date == today
                && t.time_of_day
                    .as_deref()
                    .map(|time| !time.is_empty() && date_to_local_ms(date, time) < now)
                    .unwrap_or(false)));
    OccurrenceItem {
        todo_id: t.id,
        date: date.to_string(),
        title: t.title.clone(),
        priority: t.priority,
        time_of_day: t.time_of_day.clone(),
        repeat_type: t.repeat_type,
        state,
        overdue,
        timer: None,
    }
}

pub fn create(conn: &Connection, draft: &TodoDraft, now: i64) -> AppResult<Todo> {
    let mut normalized = draft.clone();
    // 统一锚点：重复与一次性都用 startDate 驱动展开
    if normalized
        .start_date
        .as_deref()
        .map(|s| s.is_empty())
        .unwrap_or(true)
    {
        normalized.start_date = normalized.due_date.clone();
    }
    dao::create_todo(conn, &normalized, now)
}

pub fn update(
    conn: &Connection,
    id: i64,
    patch: &TodoPatch,
    now: i64,
) -> AppResult<Option<Todo>> {
    let Some(cur) = dao::get_todo(conn, id)? else {
        return Ok(None);
    };
    let mut next = patch.apply_to(&cur);
    // 锚点不变式：仅当 patch 未携带锚点或锚点仍等于旧值（未被真正改动）时才随 dueDate 重算。
    let start_unchanged = match &patch.start_date {
        None => true,
        Some(v) => *v == cur.start_date,
    };
    if patch.due_date.is_some() && start_unchanged {
        next.start_date = next.due_date.clone();
    }
    dao::update_todo(conn, id, &next, now)
}

pub fn delete(conn: &Connection, id: i64) -> AppResult<()> {
    dao::delete_todo(conn, id)
}

pub fn list_all(conn: &Connection, status: ListStatus) -> AppResult<Vec<Todo>> {
    let todos = dao::list_todos(conn, status)?;
    let mut out = Vec::with_capacity(todos.len());
    for mut t in todos {
        if t.repeat_type == RepeatType::None {
            t.timer = dao::get_timer(conn, t.id, "")?;
        } else {
            t.timer = None;
        }
        out.push(t);
    }
    Ok(out)
}

pub fn list(
    conn: &Connection,
    from: &str,
    to: &str,
    now: i64,
) -> AppResult<Vec<OccurrenceItem>> {
    let today = today_str(now);
    let mut out = Vec::new();
    for t in dao::list_todos(conn, ListStatus::All)? {
        let Some(anchor) = t.start_date.clone().or_else(|| t.due_date.clone()) else {
            continue;
        };
        let timer_map = dao::get_timers_by_todo(conn, t.id)?;
        if t.repeat_type == RepeatType::None {
            if date_to_num(&anchor) < date_to_num(from)
                || date_to_num(&anchor) > date_to_num(to)
            {
                continue;
            }
            let state = if t.completed_at.is_some() {
                OccurrenceStatus::Done
            } else {
                OccurrenceStatus::Active
            };
            let mut item = make_item(&t, &anchor, state, &today, now);
            item.timer = timer_map.get("").cloned();
            out.push(item);
        } else {
            let states = dao::get_occurrences_by_todo(conn, t.id)?;
            let spec = spec_of_todo(&t);
            for date in occurrences_in_range(&spec, &anchor, from, to) {
                let state = states
                    .get(&date)
                    .copied()
                    .unwrap_or(OccurrenceStatus::Active);
                let mut item = make_item(&t, &date, state, &today, now);
                item.timer = timer_map.get(&date).cloned();
                out.push(item);
            }
        }
    }
    out.sort_by(|a, b| {
        date_to_num(&a.date)
            .cmp(&date_to_num(&b.date))
            .then(a.todo_id.cmp(&b.todo_id))
    });
    Ok(out)
}

pub fn complete(
    conn: &Connection,
    todo_id: i64,
    date: Option<&str>,
    now: i64,
) -> AppResult<()> {
    let Some(t) = dao::get_todo(conn, todo_id)? else {
        return Ok(());
    };
    let key = timer_key(&t, date);
    let tx = conn.unchecked_transaction()?;
    dao::settle_timer(&tx, todo_id, &key, now)?;
    if t.repeat_type == RepeatType::None {
        dao::set_todo_completed(&tx, todo_id, now)?;
    } else if let Some(d) = date.filter(|d| !d.is_empty()) {
        dao::set_occurrence_state(&tx, todo_id, d, OccurrenceStatus::Done, Some(now))?;
    }
    tx.commit()?;
    Ok(())
}

pub fn set_status(
    conn: &Connection,
    todo_id: i64,
    date: &str,
    status: OccurrenceStatus,
    now: i64,
) -> AppResult<()> {
    let Some(t) = dao::get_todo(conn, todo_id)? else {
        return Ok(());
    };
    let key = timer_key(&t, Some(date));
    let tx = conn.unchecked_transaction()?;
    if t.repeat_type == RepeatType::None {
        // 一次性任务无“跳过”维度：done 映射为完成，active 映射为取消完成；skipped 忽略
        match status {
            OccurrenceStatus::Done => {
                dao::settle_timer(&tx, todo_id, &key, now)?;
                dao::set_todo_completed(&tx, todo_id, now)?;
            }
            OccurrenceStatus::Active => {
                dao::reset_completed_timer(&tx, todo_id, &key)?;
                let mut next = t.clone();
                next.completed_at = None;
                dao::update_todo(&tx, todo_id, &next, now)?;
            }
            OccurrenceStatus::Skipped => {}
        }
    } else {
        match status {
            OccurrenceStatus::Active => {
                dao::reset_completed_timer(&tx, todo_id, &key)?;
                dao::delete_occurrence_state(&tx, todo_id, date)?;
            }
            OccurrenceStatus::Done => {
                dao::settle_timer(&tx, todo_id, &key, now)?;
                dao::set_occurrence_state(
                    &tx,
                    todo_id,
                    date,
                    OccurrenceStatus::Done,
                    Some(now),
                )?;
            }
            OccurrenceStatus::Skipped => {
                dao::set_occurrence_state(
                    &tx,
                    todo_id,
                    date,
                    OccurrenceStatus::Skipped,
                    None,
                )?;
            }
        }
    }
    tx.commit()?;
    Ok(())
}

pub fn start_timer(
    conn: &Connection,
    todo_id: i64,
    date: Option<&str>,
    now: i64,
) -> AppResult<()> {
    let Some(t) = dao::get_todo(conn, todo_id)? else {
        return Ok(());
    };
    let key = timer_key(&t, date);
    let tx = conn.unchecked_transaction()?;
    dao::pause_all_running_timers(&tx, now)?; // 单任务约束
    let mut state = dao::get_timer(&tx, todo_id, &key)?.unwrap_or_default();
    state.running_since = Some(now);
    state.total_ms = None;
    dao::upsert_timer(&tx, todo_id, &key, &state)?;
    tx.commit()?;
    Ok(())
}

pub fn pause_timer(
    conn: &Connection,
    todo_id: i64,
    date: Option<&str>,
    now: i64,
) -> AppResult<()> {
    let Some(t) = dao::get_todo(conn, todo_id)? else {
        return Ok(());
    };
    let key = timer_key(&t, date);
    dao::pause_timer(conn, todo_id, &key, now)
}

pub fn preview(
    conn: &Connection,
    draft: &TodoDraft,
    count: usize,
    todo_id: Option<i64>,
    now: i64,
) -> AppResult<Vec<String>> {
    let today = today_str(now);
    let anchor = draft
        .start_date
        .clone()
        .or_else(|| draft.due_date.clone())
        .unwrap_or_else(|| today.clone());
    if draft.repeat_type == RepeatType::None {
        return Ok(if date_to_num(&anchor) >= date_to_num(&today) {
            vec![anchor]
        } else {
            Vec::new()
        });
    }
    let spec = spec_of_draft(draft);
    let mut exclude: HashSet<String> = HashSet::new();
    if let Some(id) = todo_id {
        for (d, s) in dao::get_occurrences_by_todo(conn, id)? {
            if s != OccurrenceStatus::Active {
                exclude.insert(d);
            }
        }
    }
    // “今天”单独判断命中，剩余量由 next_occurrences（今天之后）补齐
    let today_hit: Vec<String> = occurrences_in_range(&spec, &anchor, &today, &today)
        .into_iter()
        .filter(|d| !exclude.contains(d))
        .collect();
    let mut exclude_all = exclude;
    for d in &today_hit {
        exclude_all.insert(d.clone());
    }
    let rest = next_occurrences(
        &spec,
        &anchor,
        &today,
        count.saturating_sub(today_hit.len()),
        &exclude_all,
    );
    let mut out = today_hit;
    out.extend(rest);
    Ok(out)
}

pub fn history(
    conn: &Connection,
    todo_id: i64,
    limit: usize,
    now: i64,
) -> AppResult<OccurrenceHistory> {
    let empty = OccurrenceHistory {
        done_count: 0,
        skipped_count: 0,
        total: 0,
        rate: 0,
        items: Vec::new(),
    };
    let Some(t) = dao::get_todo(conn, todo_id)? else {
        return Ok(empty);
    };
    if t.repeat_type == RepeatType::None {
        return Ok(empty);
    }
    let Some(anchor) = t.start_date.clone().or_else(|| t.due_date.clone()) else {
        return Ok(empty);
    };
    let today = today_str(now);
    if date_to_num(&anchor) > date_to_num(&today) {
        return Ok(empty);
    }
    let details = dao::get_occurrence_details_by_todo(conn, todo_id)?;
    let spec = spec_of_todo(&t);
    let dates = occurrences_in_range(&spec, &anchor, &anchor, &today);
    let mut all: Vec<OccurrenceHistoryItem> = Vec::with_capacity(dates.len());
    for date in dates {
        let (state, done_at) = match details.get(&date) {
            Some((status, completed_at)) => (*status, *completed_at),
            None => (OccurrenceStatus::Active, None),
        };
        all.push(OccurrenceHistoryItem {
            date,
            state,
            done_at,
        });
    }
    let done_count = all
        .iter()
        .filter(|i| i.state == OccurrenceStatus::Done)
        .count() as i64;
    let skipped_count = all
        .iter()
        .filter(|i| i.state == OccurrenceStatus::Skipped)
        .count() as i64;
    let total = all.len() as i64;
    let rate = if total > 0 {
        ((done_count as f64 / total as f64) * 100.0).round() as i64
    } else {
        0
    };
    let take = limit.max(1);
    let items = all.iter().rev().take(take).cloned().collect();
    Ok(OccurrenceHistory {
        done_count,
        skipped_count,
        total,
        rate,
        items,
    })
}
