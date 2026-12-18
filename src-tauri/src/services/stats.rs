use crate::db::dao;
use crate::domain::recurrence::{add_days, today_str, weekday_of};
use crate::domain::types::{
    ListStatus, OccurrenceStatus, RepeatType, StatsDailyPoint, StatsSummary,
};
use crate::error::AppResult;
use crate::services::todo;
use rusqlite::Connection;
use std::collections::{HashMap, HashSet};

const DAILY_DAYS: i64 = 14;

/// 复盘聚合：完成数、专注时长、逾期数。数据全部来自既有表，不新增存储。
pub fn summary(conn: &Connection, now: i64) -> AppResult<StatsSummary> {
    let today = today_str(now);
    let mut count_by_date: HashMap<String, i64> = HashMap::new();

    // 一次性：completed_at 的本地日期；重复：occurrence_states 的 done 日期
    for t in dao::list_todos(conn, ListStatus::All)? {
        if t.repeat_type == RepeatType::None {
            if let Some(completed) = t.completed_at {
                *count_by_date.entry(today_str(completed)).or_insert(0) += 1;
            }
        }
    }
    for o in dao::list_all_occurrence_states(conn)? {
        if o.status == OccurrenceStatus::Done {
            *count_by_date.entry(o.date).or_insert(0) += 1;
        }
    }

    let mut daily = Vec::new();
    for i in (0..DAILY_DAYS).rev() {
        let d = add_days(&today, -i);
        daily.push(StatsDailyPoint {
            done: count_by_date.get(&d).copied().unwrap_or(0),
            date: d,
        });
    }

    let today_done = count_by_date.get(&today).copied().unwrap_or(0);

    // 周一为一周起点（weekday_of: 0=周日）
    let dow = weekday_of(&today) as i64;
    let monday_offset = (dow + 6) % 7;
    let mut week_done = 0;
    for i in 0..=monday_offset {
        week_done += count_by_date
            .get(&add_days(&today, -i))
            .copied()
            .unwrap_or(0);
    }

    let total_focus_ms: i64 = dao::list_all_timers(conn)?
        .iter()
        .map(|r| r.total_ms.unwrap_or(0))
        .sum();

    // 逾期未完成（按 todo 去重，与今日视图口径一致）
    let mut overdue: HashSet<i64> = HashSet::new();
    for it in todo::list(conn, "2020-01-01", &today, now)? {
        if it.state == OccurrenceStatus::Active && it.overdue {
            overdue.insert(it.todo_id);
        }
    }

    Ok(StatsSummary {
        today_done,
        week_done,
        total_focus_ms,
        overdue_active: overdue.len() as i64,
        daily,
    })
}
