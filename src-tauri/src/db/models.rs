use crate::domain::types::{
    MonthlyMode, OccurrenceStatus, Reminder, RepeatType, TimerState, Todo,
};
use rusqlite::Row;

pub struct TodoRow {
    pub id: i64,
    pub title: String,
    pub notes: Option<String>,
    pub priority: i64,
    pub due_date: Option<String>,
    pub time_of_day: Option<String>,
    pub repeat_type: String,
    pub repeat_interval: Option<i64>,
    pub repeat_weekdays: Option<String>,
    pub monthly_mode: Option<String>,
    pub monthly_day: Option<i64>,
    pub monthly_weekday: Option<i64>,
    pub monthly_which: Option<i64>,
    pub start_date: Option<String>,
    pub completed_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
    pub tags: Option<String>,
}

pub const TODO_COLS: &str = "id, title, notes, priority, due_date, time_of_day, repeat_type, \
repeat_interval, repeat_weekdays, monthly_mode, monthly_day, monthly_weekday, \
monthly_which, start_date, completed_at, created_at, updated_at, tags";

pub fn parse_repeat_type(s: &str) -> RepeatType {
    match s {
        "daily" => RepeatType::Daily,
        "weekly" => RepeatType::Weekly,
        "monthly" => RepeatType::Monthly,
        "custom" => RepeatType::Custom,
        _ => RepeatType::None,
    }
}

pub fn repeat_type_str(t: RepeatType) -> &'static str {
    match t {
        RepeatType::None => "none",
        RepeatType::Daily => "daily",
        RepeatType::Weekly => "weekly",
        RepeatType::Monthly => "monthly",
        RepeatType::Custom => "custom",
    }
}

pub fn parse_monthly_mode(s: &str) -> Option<MonthlyMode> {
    match s {
        "by_date" => Some(MonthlyMode::ByDate),
        "by_weekday" => Some(MonthlyMode::ByWeekday),
        _ => None,
    }
}

pub fn monthly_mode_str(m: MonthlyMode) -> &'static str {
    match m {
        MonthlyMode::ByDate => "by_date",
        MonthlyMode::ByWeekday => "by_weekday",
    }
}

pub fn parse_occurrence_status(s: &str) -> Option<OccurrenceStatus> {
    match s {
        "active" => Some(OccurrenceStatus::Active),
        "done" => Some(OccurrenceStatus::Done),
        "skipped" => Some(OccurrenceStatus::Skipped),
        _ => None,
    }
}

pub fn occurrence_status_str(s: OccurrenceStatus) -> &'static str {
    match s {
        OccurrenceStatus::Active => "active",
        OccurrenceStatus::Done => "done",
        OccurrenceStatus::Skipped => "skipped",
    }
}

impl TodoRow {
    pub fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            title: row.get("title")?,
            notes: row.get("notes")?,
            priority: row.get("priority")?,
            due_date: row.get("due_date")?,
            time_of_day: row.get("time_of_day")?,
            repeat_type: row.get("repeat_type")?,
            repeat_interval: row.get("repeat_interval")?,
            repeat_weekdays: row.get("repeat_weekdays")?,
            monthly_mode: row.get("monthly_mode")?,
            monthly_day: row.get("monthly_day")?,
            monthly_weekday: row.get("monthly_weekday")?,
            monthly_which: row.get("monthly_which")?,
            start_date: row.get("start_date")?,
            completed_at: row.get("completed_at")?,
            created_at: row.get("created_at")?,
            updated_at: row.get("updated_at")?,
            tags: row.get("tags")?,
        })
    }

    pub fn unpack(self) -> Todo {
        Todo {
            id: self.id,
            title: self.title,
            notes: self.notes,
            priority: self.priority,
            due_date: self.due_date,
            time_of_day: self.time_of_day,
            start_date: self.start_date,
            completed_at: self.completed_at,
            created_at: self.created_at,
            updated_at: self.updated_at,
            tags: self
                .tags
                .as_deref()
                .and_then(|s| serde_json::from_str::<Vec<String>>(s).ok())
                .unwrap_or_default(),
            repeat_type: parse_repeat_type(&self.repeat_type),
            repeat_interval: self.repeat_interval,
            repeat_weekdays: self
                .repeat_weekdays
                .as_deref()
                .and_then(|s| serde_json::from_str::<Vec<i64>>(s).ok()),
            monthly_mode: self.monthly_mode.as_deref().and_then(parse_monthly_mode),
            monthly_day: self.monthly_day,
            monthly_weekday: self.monthly_weekday,
            monthly_which: self.monthly_which,
            timer: None,
        }
    }
}

pub struct ReminderRow {
    pub id: i64,
    pub todo_id: i64,
    pub occurrence_date: String,
    pub fire_at: i64,
    pub status: String,
}

pub const REMINDER_COLS: &str = "id, todo_id, occurrence_date, fire_at, status";

impl ReminderRow {
    pub fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            todo_id: row.get("todo_id")?,
            occurrence_date: row.get("occurrence_date")?,
            fire_at: row.get("fire_at")?,
            status: row.get("status")?,
        })
    }

    pub fn unpack(self) -> Reminder {
        Reminder {
            id: self.id,
            todo_id: self.todo_id,
            occurrence_date: self.occurrence_date,
            fire_at: self.fire_at,
            status: self.status,
        }
    }
}

pub struct TimerRow {
    pub accumulated_ms: i64,
    pub running_since: Option<i64>,
    pub total_ms: Option<i64>,
}

impl TimerRow {
    pub fn from_offset(row: &Row<'_>, offset: usize) -> rusqlite::Result<Self> {
        Ok(Self {
            accumulated_ms: row.get(offset)?,
            running_since: row.get(offset + 1)?,
            total_ms: row.get(offset + 2)?,
        })
    }

    pub fn unpack(self) -> TimerState {
        TimerState {
            accumulated_ms: self.accumulated_ms,
            running_since: self.running_since,
            total_ms: self.total_ms,
        }
    }
}
