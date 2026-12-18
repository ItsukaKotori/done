use crate::domain::tags::normalize_tags;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

pub type Priority = i64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum RepeatType {
    #[default]
    None,
    Daily,
    Weekly,
    Monthly,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MonthlyMode {
    ByDate,
    ByWeekday,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OccurrenceStatus {
    Active,
    Done,
    Skipped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ListStatus {
    #[default]
    All,
    Open,
    Done,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecurrenceSpec {
    pub repeat_type: RepeatType,
    #[serde(default)]
    pub repeat_interval: Option<i64>,
    #[serde(default)]
    pub repeat_weekdays: Option<Vec<i64>>,
    #[serde(default)]
    pub monthly_mode: Option<MonthlyMode>,
    #[serde(default)]
    pub monthly_day: Option<i64>,
    #[serde(default)]
    pub monthly_weekday: Option<i64>,
    #[serde(default)]
    pub monthly_which: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimerState {
    #[serde(default)]
    pub accumulated_ms: i64,
    #[serde(default)]
    pub running_since: Option<i64>,
    #[serde(default)]
    pub total_ms: Option<i64>,
}

impl Default for TimerState {
    fn default() -> Self {
        Self {
            accumulated_ms: 0,
            running_since: None,
            total_ms: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Todo {
    pub id: i64,
    pub title: String,
    pub notes: Option<String>,
    pub priority: Priority,
    pub due_date: Option<String>,
    pub time_of_day: Option<String>,
    pub start_date: Option<String>,
    pub completed_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
    pub tags: Vec<String>,
    pub repeat_type: RepeatType,
    pub repeat_interval: Option<i64>,
    pub repeat_weekdays: Option<Vec<i64>>,
    pub monthly_mode: Option<MonthlyMode>,
    pub monthly_day: Option<i64>,
    pub monthly_weekday: Option<i64>,
    pub monthly_which: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timer: Option<TimerState>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TodoDraft {
    pub title: String,
    pub notes: Option<String>,
    pub priority: Priority,
    pub due_date: Option<String>,
    pub time_of_day: Option<String>,
    pub start_date: Option<String>,
    pub completed_at: Option<i64>,
    pub tags: Option<Vec<String>>,
    pub repeat_type: RepeatType,
    pub repeat_interval: Option<i64>,
    pub repeat_weekdays: Option<Vec<i64>>,
    pub monthly_mode: Option<MonthlyMode>,
    pub monthly_day: Option<i64>,
    pub monthly_weekday: Option<i64>,
    pub monthly_which: Option<i64>,
}

impl Default for TodoDraft {
    fn default() -> Self {
        Self {
            title: String::new(),
            notes: None,
            priority: 1,
            due_date: None,
            time_of_day: None,
            start_date: None,
            completed_at: None,
            tags: None,
            repeat_type: RepeatType::None,
            repeat_interval: None,
            repeat_weekdays: None,
            monthly_mode: None,
            monthly_day: None,
            monthly_weekday: None,
            monthly_which: None,
        }
    }
}

fn double_option<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Ok(Some(Option::<T>::deserialize(deserializer)?))
}

/// 局部更新：区分“字段缺失”(None) 与“显式 null”(Some(None))。
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TodoPatch {
    #[serde(default, deserialize_with = "double_option")]
    pub title: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub notes: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub priority: Option<Option<Priority>>,
    #[serde(default, deserialize_with = "double_option")]
    pub due_date: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub time_of_day: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub repeat_type: Option<Option<RepeatType>>,
    #[serde(default, deserialize_with = "double_option")]
    pub repeat_interval: Option<Option<i64>>,
    #[serde(default, deserialize_with = "double_option")]
    pub repeat_weekdays: Option<Option<Vec<i64>>>,
    #[serde(default, deserialize_with = "double_option")]
    pub monthly_mode: Option<Option<MonthlyMode>>,
    #[serde(default, deserialize_with = "double_option")]
    pub monthly_day: Option<Option<i64>>,
    #[serde(default, deserialize_with = "double_option")]
    pub monthly_weekday: Option<Option<i64>>,
    #[serde(default, deserialize_with = "double_option")]
    pub monthly_which: Option<Option<i64>>,
    #[serde(default, deserialize_with = "double_option")]
    pub start_date: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub completed_at: Option<Option<i64>>,
    #[serde(default, deserialize_with = "double_option")]
    pub tags: Option<Option<Vec<String>>>,
}

impl TodoPatch {
    pub fn apply_to(&self, cur: &Todo) -> Todo {
        let mut t = cur.clone();
        if let Some(Some(v)) = &self.title {
            t.title = v.clone();
        }
        if let Some(v) = &self.notes {
            t.notes = v.clone();
        }
        if let Some(Some(v)) = &self.priority {
            t.priority = *v;
        }
        if let Some(v) = &self.due_date {
            t.due_date = v.clone();
        }
        if let Some(v) = &self.time_of_day {
            t.time_of_day = v.clone();
        }
        if let Some(Some(v)) = &self.repeat_type {
            t.repeat_type = *v;
        }
        if let Some(v) = &self.repeat_interval {
            t.repeat_interval = *v;
        }
        if let Some(v) = &self.repeat_weekdays {
            t.repeat_weekdays = v.clone();
        }
        if let Some(v) = &self.monthly_mode {
            t.monthly_mode = *v;
        }
        if let Some(v) = &self.monthly_day {
            t.monthly_day = *v;
        }
        if let Some(v) = &self.monthly_weekday {
            t.monthly_weekday = *v;
        }
        if let Some(v) = &self.monthly_which {
            t.monthly_which = *v;
        }
        if let Some(v) = &self.start_date {
            t.start_date = v.clone();
        }
        if let Some(v) = &self.completed_at {
            t.completed_at = *v;
        }
        if let Some(v) = &self.tags {
            t.tags = normalize_tags(v.clone().unwrap_or_default());
        }
        t
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OccurrenceItem {
    pub todo_id: i64,
    pub date: String,
    pub title: String,
    pub priority: Priority,
    pub time_of_day: Option<String>,
    pub repeat_type: RepeatType,
    pub state: OccurrenceStatus,
    pub overdue: bool,
    pub timer: Option<TimerState>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OccurrenceQuery {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OccurrenceHistoryItem {
    pub date: String,
    pub state: OccurrenceStatus,
    pub done_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OccurrenceHistory {
    pub done_count: i64,
    pub skipped_count: i64,
    pub total: i64,
    pub rate: i64,
    pub items: Vec<OccurrenceHistoryItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatsDailyPoint {
    pub date: String,
    pub done: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatsSummary {
    pub today_done: i64,
    pub week_done: i64,
    pub total_focus_ms: i64,
    pub overdue_active: i64,
    pub daily: Vec<StatsDailyPoint>,
}

pub type ParsedRepeat = RecurrenceSpec;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedTask {
    pub title: String,
    pub due_date: Option<String>,
    pub time_of_day: Option<String>,
    pub priority: Priority,
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_date: Option<String>,
    pub repeat: RecurrenceSpec,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reminder {
    pub id: i64,
    pub todo_id: i64,
    pub occurrence_date: String,
    pub fire_at: i64,
    pub status: String,
}

pub const EXPORT_FORMAT: &str = "done-export";
pub const EXPORT_VERSION: i64 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OccurrenceStateExport {
    pub todo_id: i64,
    pub date: String,
    pub status: OccurrenceStatus,
    pub completed_at: Option<i64>,
}

pub type ExportOccurrenceState = OccurrenceStateExport;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportTimer {
    pub todo_id: i64,
    pub date: String,
    pub accumulated_ms: i64,
    pub running_since: Option<i64>,
    pub total_ms: Option<i64>,
}

impl ExportTimer {
    pub fn from_state(todo_id: i64, date: impl Into<String>, state: &TimerState) -> Self {
        Self {
            todo_id,
            date: date.into(),
            accumulated_ms: state.accumulated_ms,
            running_since: state.running_since,
            total_ms: state.total_ms,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportData {
    pub todos: Vec<Todo>,
    pub occurrence_states: Vec<OccurrenceStateExport>,
    pub timers: Vec<ExportTimer>,
    pub settings: serde_json::Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportPayload {
    pub format: String,
    pub version: i64,
    pub schema_version: i64,
    pub exported_at: i64,
    pub app_version: String,
    pub data: ExportData,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FocusTodo {
    pub todo_id: i64,
    pub date: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct QuickAddDraftPayload {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub parsed: Option<ParsedTask>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ShowMainPayload {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focus_todo: Option<FocusTodo>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quick_add_draft: Option<QuickAddDraftPayload>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open_settings: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct StripState {
    pub expanded: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PreviewRequest {
    pub draft: TodoDraft,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub todo_id: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    pub saved: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}
