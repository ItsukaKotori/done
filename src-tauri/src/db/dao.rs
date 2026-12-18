use crate::db::models::{
    monthly_mode_str, occurrence_status_str, parse_occurrence_status, repeat_type_str,
    ReminderRow, TimerRow, TodoRow, REMINDER_COLS, TODO_COLS,
};
use crate::domain::tags::normalize_tags;
use crate::domain::types::{
    ExportTimer, OccurrenceStateExport, OccurrenceStatus, Reminder, TimerState, Todo, TodoDraft,
};
use crate::error::{ApiError, AppResult};
use rusqlite::{params, params_from_iter, Connection, OptionalExtension};
use serde_json::Value;
use std::collections::HashMap;

pub use crate::domain::types::ListStatus;

pub fn create_todo(conn: &Connection, draft: &TodoDraft, now: i64) -> AppResult<Todo> {
    let weekdays_json = draft
        .repeat_weekdays
        .as_ref()
        .map(|v| serde_json::to_string(v))
        .transpose()?;
    let tags_json = serde_json::to_string(&normalize_tags(
        draft.tags.clone().unwrap_or_default(),
    ))?;
    let monthly_mode = draft.monthly_mode.map(monthly_mode_str);
    conn.execute(
        "INSERT INTO todos (title, notes, priority, due_date, time_of_day, repeat_type,
            repeat_interval, repeat_weekdays, monthly_mode, monthly_day, monthly_weekday,
            monthly_which, start_date, completed_at, created_at, updated_at, tags)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
        params![
            draft.title,
            draft.notes,
            draft.priority,
            draft.due_date,
            draft.time_of_day,
            repeat_type_str(draft.repeat_type),
            draft.repeat_interval,
            weekdays_json,
            monthly_mode,
            draft.monthly_day,
            draft.monthly_weekday,
            draft.monthly_which,
            draft.start_date,
            draft.completed_at,
            now,
            now,
            tags_json,
        ],
    )?;
    let id = conn.last_insert_rowid();
    get_todo(conn, id)?.ok_or_else(|| ApiError::internal("todo not found after insert"))
}

pub fn get_todo(conn: &Connection, id: i64) -> AppResult<Option<Todo>> {
    let sql = format!("SELECT {TODO_COLS} FROM todos WHERE id = ?1");
    let row = conn
        .query_row(&sql, params![id], TodoRow::from_row)
        .optional()?;
    Ok(row.map(TodoRow::unpack))
}

pub fn update_todo(
    conn: &Connection,
    id: i64,
    todo: &Todo,
    updated_at: i64,
) -> AppResult<Option<Todo>> {
    if get_todo(conn, id)?.is_none() {
        return Ok(None);
    }
    let weekdays_json = todo
        .repeat_weekdays
        .as_ref()
        .map(|v| serde_json::to_string(v))
        .transpose()?;
    let tags_json = serde_json::to_string(&normalize_tags(todo.tags.clone()))?;
    let monthly_mode = todo.monthly_mode.map(monthly_mode_str);
    conn.execute(
        "UPDATE todos SET title = ?1, notes = ?2, priority = ?3, due_date = ?4,
            time_of_day = ?5, repeat_type = ?6, repeat_interval = ?7, repeat_weekdays = ?8,
            monthly_mode = ?9, monthly_day = ?10, monthly_weekday = ?11, monthly_which = ?12,
            start_date = ?13, completed_at = ?14, updated_at = ?15, tags = ?16
         WHERE id = ?17",
        params![
            todo.title,
            todo.notes,
            todo.priority,
            todo.due_date,
            todo.time_of_day,
            repeat_type_str(todo.repeat_type),
            todo.repeat_interval,
            weekdays_json,
            monthly_mode,
            todo.monthly_day,
            todo.monthly_weekday,
            todo.monthly_which,
            todo.start_date,
            todo.completed_at,
            updated_at,
            tags_json,
            id,
        ],
    )?;
    get_todo(conn, id)
}

pub fn delete_todo(conn: &Connection, id: i64) -> AppResult<()> {
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "DELETE FROM occurrence_states WHERE todo_id = ?1",
        params![id],
    )?;
    tx.execute("DELETE FROM reminders WHERE todo_id = ?1", params![id])?;
    tx.execute("DELETE FROM task_timers WHERE todo_id = ?1", params![id])?;
    tx.execute("DELETE FROM todos WHERE id = ?1", params![id])?;
    tx.commit()?;
    Ok(())
}

pub fn list_todos(conn: &Connection, status: ListStatus) -> AppResult<Vec<Todo>> {
    let where_clause = match status {
        ListStatus::All => "",
        ListStatus::Open => "WHERE completed_at IS NULL",
        ListStatus::Done => "WHERE completed_at IS NOT NULL",
    };
    let sql = format!("SELECT {TODO_COLS} FROM todos {where_clause} ORDER BY id DESC");
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map([], TodoRow::from_row)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?.unpack());
    }
    Ok(out)
}

pub fn list_active_todos(conn: &Connection) -> AppResult<Vec<Todo>> {
    let sql = format!("SELECT {TODO_COLS} FROM todos WHERE completed_at IS NULL ORDER BY id");
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map([], TodoRow::from_row)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?.unpack());
    }
    Ok(out)
}

pub fn set_todo_completed(conn: &Connection, id: i64, at: i64) -> AppResult<()> {
    conn.execute(
        "UPDATE todos SET completed_at = ?1, updated_at = ?2 WHERE id = ?3",
        params![at, at, id],
    )?;
    Ok(())
}

pub fn set_occurrence_state(
    conn: &Connection,
    todo_id: i64,
    date: &str,
    status: OccurrenceStatus,
    completed_at: Option<i64>,
) -> AppResult<()> {
    conn.execute(
        "INSERT INTO occurrence_states (todo_id, occurrence_date, status, completed_at)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(todo_id, occurrence_date) DO UPDATE SET
            status = excluded.status, completed_at = excluded.completed_at",
        params![todo_id, date, occurrence_status_str(status), completed_at],
    )?;
    Ok(())
}

pub fn delete_occurrence_state(conn: &Connection, todo_id: i64, date: &str) -> AppResult<()> {
    conn.execute(
        "DELETE FROM occurrence_states WHERE todo_id = ?1 AND occurrence_date = ?2",
        params![todo_id, date],
    )?;
    Ok(())
}

pub fn get_occurrence_state(
    conn: &Connection,
    todo_id: i64,
    date: &str,
) -> AppResult<Option<OccurrenceStatus>> {
    let raw: Option<String> = conn
        .query_row(
            "SELECT status FROM occurrence_states WHERE todo_id = ?1 AND occurrence_date = ?2",
            params![todo_id, date],
            |r| r.get(0),
        )
        .optional()?;
    Ok(raw.and_then(|s| parse_occurrence_status(&s)))
}

pub fn get_occurrences_by_todo(
    conn: &Connection,
    todo_id: i64,
) -> AppResult<HashMap<String, OccurrenceStatus>> {
    let mut stmt = conn.prepare(
        "SELECT occurrence_date, status FROM occurrence_states WHERE todo_id = ?1",
    )?;
    let rows = stmt.query_map(params![todo_id], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
    })?;
    let mut out = HashMap::new();
    for row in rows {
        let (date, status) = row?;
        if let Some(st) = parse_occurrence_status(&status) {
            out.insert(date, st);
        }
    }
    Ok(out)
}

pub fn get_occurrence_details_by_todo(
    conn: &Connection,
    todo_id: i64,
) -> AppResult<HashMap<String, (OccurrenceStatus, Option<i64>)>> {
    let mut stmt = conn.prepare(
        "SELECT occurrence_date, status, completed_at FROM occurrence_states WHERE todo_id = ?1",
    )?;
    let rows = stmt.query_map(params![todo_id], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, Option<i64>>(2)?,
        ))
    })?;
    let mut out = HashMap::new();
    for row in rows {
        let (date, status, completed_at) = row?;
        if let Some(st) = parse_occurrence_status(&status) {
            out.insert(date, (st, completed_at));
        }
    }
    Ok(out)
}

pub fn list_all_occurrence_states(conn: &Connection) -> AppResult<Vec<OccurrenceStateExport>> {
    let mut stmt = conn.prepare(
        "SELECT todo_id, occurrence_date, status, completed_at
         FROM occurrence_states ORDER BY todo_id, occurrence_date",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, Option<i64>>(3)?,
        ))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (todo_id, date, status, completed_at) = row?;
        out.push(OccurrenceStateExport {
            todo_id,
            date,
            status: parse_occurrence_status(&status).unwrap_or(OccurrenceStatus::Active),
            completed_at,
        });
    }
    Ok(out)
}

pub fn insert_pending_reminder(
    conn: &Connection,
    todo_id: i64,
    date: &str,
    fire_at: i64,
    created_at: i64,
) -> AppResult<()> {
    let existing: Option<i64> = conn
        .query_row(
            "SELECT id FROM reminders
             WHERE todo_id = ?1 AND occurrence_date = ?2 AND status IN ('pending','snoozed')
             LIMIT 1",
            params![todo_id, date],
            |r| r.get(0),
        )
        .optional()?;
    if existing.is_some() {
        return Ok(()); // 幂等：同发生日不重复排队
    }
    conn.execute(
        "INSERT INTO reminders (todo_id, occurrence_date, fire_at, status, created_at)
         VALUES (?1, ?2, ?3, 'pending', ?4)",
        params![todo_id, date, fire_at, created_at],
    )?;
    Ok(())
}

pub fn insert_snoozed_reminder(
    conn: &Connection,
    todo_id: i64,
    date: &str,
    fire_at: i64,
    created_at: i64,
) -> AppResult<()> {
    conn.execute(
        "INSERT INTO reminders (todo_id, occurrence_date, fire_at, status, snoozed_until, created_at)
         VALUES (?1, ?2, ?3, 'snoozed', ?3, ?4)",
        params![todo_id, date, fire_at, created_at],
    )?;
    Ok(())
}

pub fn dismiss_reminders_for(conn: &Connection, todo_id: i64) -> AppResult<()> {
    conn.execute(
        "UPDATE reminders SET status = 'dismissed'
         WHERE todo_id = ?1 AND status IN ('pending','snoozed')",
        params![todo_id],
    )?;
    Ok(())
}

pub fn next_pending_reminder(conn: &Connection, now: i64) -> AppResult<Option<Reminder>> {
    let sql = format!(
        "SELECT {REMINDER_COLS} FROM reminders
         WHERE status IN ('pending','snoozed') AND fire_at > ?1
         ORDER BY fire_at LIMIT 1"
    );
    let row = conn
        .query_row(&sql, params![now], ReminderRow::from_row)
        .optional()?;
    Ok(row.map(ReminderRow::unpack))
}

pub fn list_expired_reminders(conn: &Connection, now: i64) -> AppResult<Vec<Reminder>> {
    let sql = format!(
        "SELECT {REMINDER_COLS} FROM reminders
         WHERE status IN ('pending','snoozed') AND fire_at <= ?1
         ORDER BY fire_at"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params![now], ReminderRow::from_row)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?.unpack());
    }
    Ok(out)
}

pub fn mark_reminders_fired(conn: &Connection, ids: &[i64]) -> AppResult<()> {
    if ids.is_empty() {
        return Ok(());
    }
    let placeholders = vec!["?"; ids.len()].join(",");
    let sql = format!("UPDATE reminders SET status = 'fired' WHERE id IN ({placeholders})");
    conn.execute(&sql, params_from_iter(ids.iter()))?;
    Ok(())
}

pub fn get_setting(conn: &Connection, key: &str) -> AppResult<Option<Value>> {
    let raw: Option<String> = conn
        .query_row(
            "SELECT value FROM settings WHERE key = ?1",
            params![key],
            |r| r.get(0),
        )
        .optional()?;
    match raw {
        Some(raw) => Ok(Some(serde_json::from_str(&raw)?)),
        None => Ok(None),
    }
}

pub fn set_setting(conn: &Connection, key: &str, value: &Value) -> AppResult<()> {
    let raw = serde_json::to_string(value)?;
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, raw],
    )?;
    Ok(())
}

pub fn all_settings(conn: &Connection) -> AppResult<serde_json::Map<String, Value>> {
    let mut stmt = conn.prepare("SELECT key, value FROM settings")?;
    let rows = stmt.query_map([], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
    })?;
    let mut out = serde_json::Map::new();
    for row in rows {
        let (key, raw) = row?;
        let value = serde_json::from_str(&raw).unwrap_or(Value::String(raw));
        out.insert(key, value);
    }
    Ok(out)
}

pub fn get_timer(
    conn: &Connection,
    todo_id: i64,
    date: &str,
) -> AppResult<Option<TimerState>> {
    let row = conn
        .query_row(
            "SELECT accumulated_ms, running_since, total_ms FROM task_timers
             WHERE todo_id = ?1 AND occurrence_date = ?2",
            params![todo_id, date],
            |r| TimerRow::from_offset(r, 0),
        )
        .optional()?;
    Ok(row.map(TimerRow::unpack))
}

pub fn get_timers_by_todo(
    conn: &Connection,
    todo_id: i64,
) -> AppResult<HashMap<String, TimerState>> {
    let mut stmt = conn.prepare(
        "SELECT occurrence_date, accumulated_ms, running_since, total_ms
         FROM task_timers WHERE todo_id = ?1",
    )?;
    let rows = stmt.query_map(params![todo_id], |r| {
        let date: String = r.get(0)?;
        let state = TimerRow::from_offset(r, 1)?;
        Ok((date, state))
    })?;
    let mut out = HashMap::new();
    for row in rows {
        let (date, state) = row?;
        out.insert(date, state.unpack());
    }
    Ok(out)
}

pub fn upsert_timer(
    conn: &Connection,
    todo_id: i64,
    date: &str,
    state: &TimerState,
) -> AppResult<()> {
    conn.execute(
        "INSERT INTO task_timers (todo_id, occurrence_date, accumulated_ms, running_since, total_ms)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(todo_id, occurrence_date) DO UPDATE SET
            accumulated_ms = excluded.accumulated_ms,
            running_since = excluded.running_since,
            total_ms = excluded.total_ms",
        params![
            todo_id,
            date,
            state.accumulated_ms,
            state.running_since,
            state.total_ms
        ],
    )?;
    Ok(())
}

pub fn pause_all_running_timers(conn: &Connection, now: i64) -> AppResult<()> {
    conn.execute(
        "UPDATE task_timers
         SET accumulated_ms = accumulated_ms + (?1 - running_since), running_since = NULL
         WHERE running_since IS NOT NULL",
        params![now],
    )?;
    Ok(())
}

pub fn pause_timer(conn: &Connection, todo_id: i64, date: &str, now: i64) -> AppResult<()> {
    conn.execute(
        "UPDATE task_timers
         SET accumulated_ms = accumulated_ms + (?1 - running_since), running_since = NULL
         WHERE todo_id = ?2 AND occurrence_date = ?3 AND running_since IS NOT NULL",
        params![now, todo_id, date],
    )?;
    Ok(())
}

pub fn settle_timer(conn: &Connection, todo_id: i64, date: &str, now: i64) -> AppResult<()> {
    if let Some(cur) = get_timer(conn, todo_id, date)? {
        let total = cur.accumulated_ms + cur.running_since.map(|r| now - r).unwrap_or(0);
        upsert_timer(
            conn,
            todo_id,
            date,
            &TimerState {
                accumulated_ms: total,
                running_since: None,
                total_ms: Some(total),
            },
        )?;
    }
    Ok(())
}

pub fn reset_completed_timer(conn: &Connection, todo_id: i64, date: &str) -> AppResult<()> {
    conn.execute(
        "UPDATE task_timers SET total_ms = NULL, running_since = NULL
         WHERE todo_id = ?1 AND occurrence_date = ?2",
        params![todo_id, date],
    )?;
    Ok(())
}

pub fn list_all_timers(conn: &Connection) -> AppResult<Vec<ExportTimer>> {
    let mut stmt = conn.prepare(
        "SELECT todo_id, occurrence_date, accumulated_ms, running_since, total_ms
         FROM task_timers ORDER BY todo_id, occurrence_date",
    )?;
    let rows = stmt.query_map([], |r| {
        let todo_id: i64 = r.get(0)?;
        let date: String = r.get(1)?;
        let state = TimerRow::from_offset(r, 2)?;
        Ok(ExportTimer::from_state(todo_id, date, &state.unpack()))
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}
