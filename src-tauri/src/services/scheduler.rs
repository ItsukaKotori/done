use crate::db::dao;
use crate::domain::recurrence::{
    add_days, date_to_local_ms, date_to_num, next_occurrences, today_str,
};
use crate::domain::types::{
    OccurrenceStatus, RecurrenceSpec, RepeatType, Todo,
};
use crate::error::AppResult;
use rusqlite::Connection;
use serde::Serialize;
use serde_json::Value;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NotifyItem {
    pub todo_id: i64,
    pub occurrence_date: String,
    pub title: String,
    pub time_of_day: Option<String>,
    pub overdue: bool,
}

pub trait Notifier: Send + Sync {
    fn notify(&self, items: &[NotifyItem], with_sound: bool);
}

fn spec_of(t: &Todo) -> RecurrenceSpec {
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

fn non_active_dates(conn: &Connection, todo_id: i64) -> AppResult<HashSet<String>> {
    let mut out = HashSet::new();
    for (d, s) in dao::get_occurrences_by_todo(conn, todo_id)? {
        if s != OccurrenceStatus::Active {
            out.insert(d);
        }
    }
    Ok(out)
}

/// 为任务排“今天或未来第一个尚未过点的发生日”。
fn enqueue_for(conn: &Connection, todo: &Todo, now: i64) -> AppResult<()> {
    let Some(time) = todo.time_of_day.as_deref().filter(|s| !s.is_empty()) else {
        return Ok(());
    };
    if todo.completed_at.is_some() {
        return Ok(());
    }
    let today = today_str(now);
    let Some(anchor) = todo.start_date.as_deref().or(todo.due_date.as_deref()) else {
        return Ok(());
    };

    let fire_date: String = if todo.repeat_type == RepeatType::None {
        // 已过期的一次性不再排
        if date_to_num(anchor) < date_to_num(&today) {
            return Ok(());
        }
        anchor.to_string()
    } else {
        let spec = spec_of(todo);
        // 排除已 done/skipped 的发生日；今天已完成/跳过则顺延下一期
        let exclude = non_active_dates(conn, todo.id)?;
        let occurs_today = date_to_num(anchor) <= date_to_num(&today)
            && next_occurrences(&spec, anchor, &add_days(&today, -1), 1, &exclude)
                .first()
                .map(|d| d == &today)
                .unwrap_or(false);
        if occurs_today && date_to_local_ms(&today, time) > now {
            today.clone()
        } else {
            match next_occurrences(&spec, anchor, &today, 1, &exclude).first() {
                Some(d) => d.clone(),
                None => return Ok(()),
            }
        }
    };
    let fire_at = date_to_local_ms(&fire_date, time);
    // 过点不重排：一次性 fired 消费即止，避免每次 start 重复补发
    if fire_at <= now {
        return Ok(());
    }
    dao::insert_pending_reminder(conn, todo.id, &fire_date, fire_at, now)?;
    Ok(())
}

pub struct SchedulerCore {
    conn: Arc<Mutex<Connection>>,
    notifier: Arc<dyn Notifier>,
    paused_until: AtomicI64,
}

impl SchedulerCore {
    pub fn new(conn: Arc<Mutex<Connection>>, notifier: Arc<dyn Notifier>) -> Self {
        Self {
            conn,
            notifier,
            paused_until: AtomicI64::new(0),
        }
    }

    pub fn sync_all(&self, now: i64) {
        let res: AppResult<()> = (|| {
            let conn = self.conn.lock().unwrap();
            for t in dao::list_active_todos(&conn)? {
                enqueue_for(&conn, &t, now)?;
            }
            Ok(())
        })();
        if let Err(e) = res {
            log::error!("scheduler sync_all failed: {}", e.message);
        }
    }

    pub fn sync_for(&self, todo: &Todo, now: i64) {
        let res: AppResult<()> = (|| {
            let conn = self.conn.lock().unwrap();
            dao::dismiss_reminders_for(&conn, todo.id)?;
            enqueue_for(&conn, todo, now)?;
            Ok(())
        })();
        if let Err(e) = res {
            log::error!("scheduler sync_for failed: {}", e.message);
        }
    }

    pub fn snooze(&self, todo_id: i64, date: &str, minutes: i64, now: i64) {
        let res: AppResult<()> = (|| {
            let conn = self.conn.lock().unwrap();
            dao::insert_snoozed_reminder(
                &conn,
                todo_id,
                date,
                now + minutes * 60_000,
                now,
            )?;
            Ok(())
        })();
        if let Err(e) = res {
            log::error!("scheduler snooze failed: {}", e.message);
        }
    }

    pub fn pause(&self, ms: i64, now: i64) {
        self.paused_until.store(now + ms, Ordering::SeqCst);
    }

    pub fn start(&self, now: i64) {
        self.deliver_expired_and_roll(now);
    }

    pub fn tick(&self, now: i64) {
        self.deliver_expired_and_roll(now);
    }

    pub fn next_fire_delay_ms(&self, now: i64) -> Option<u64> {
        let conn = self.conn.lock().unwrap();
        match dao::next_pending_reminder(&conn, now) {
            Ok(Some(r)) => Some(((r.fire_at - now).max(1000).min(2_147_000_000)) as u64),
            Ok(None) => None,
            Err(e) => {
                log::error!("scheduler next_fire_delay failed: {}", e.message);
                None
            }
        }
    }

    fn deliver_expired_and_roll(&self, now: i64) {
        let result: AppResult<(Vec<NotifyItem>, bool)> = (|| {
            let conn = self.conn.lock().unwrap();
            let expired = dao::list_expired_reminders(&conn, now)?;
            if expired.is_empty() {
                return Ok((Vec::new(), true));
            }
            let tx = conn.unchecked_transaction()?;
            let ids: Vec<i64> = expired.iter().map(|r| r.id).collect();
            // 先消费：暂停/失败都不重复投递
            dao::mark_reminders_fired(&tx, &ids)?;

            let active = dao::list_active_todos(&tx)?;
            let today = today_str(now);
            let mut items = Vec::with_capacity(expired.len());
            for r in &expired {
                let t = active.iter().find(|x| x.id == r.todo_id);
                let title = t
                    .map(|x| x.title.clone())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "任务".to_string());
                let time_of_day = t.and_then(|x| x.time_of_day.clone());
                let overdue = r.occurrence_date < today
                    || date_to_local_ms(
                        &r.occurrence_date,
                        time_of_day.as_deref().unwrap_or("00:00"),
                    ) < now;
                items.push(NotifyItem {
                    todo_id: r.todo_id,
                    occurrence_date: r.occurrence_date.clone(),
                    title,
                    time_of_day,
                    overdue,
                });
            }
            let with_sound = match dao::get_setting(&tx, "notify_sound")? {
                Some(Value::Bool(b)) => b,
                _ => true,
            };

            // 触发过的任务滚动排下一期
            let mut seen: HashSet<i64> = HashSet::new();
            for r in &expired {
                if seen.insert(r.todo_id) {
                    if let Some(t) = active.iter().find(|x| x.id == r.todo_id) {
                        enqueue_for(&tx, t, now)?;
                    }
                }
            }
            tx.commit()?;
            Ok((items, with_sound))
        })();

        match result {
            Ok((items, with_sound)) => {
                if now >= self.paused_until.load(Ordering::SeqCst) && !items.is_empty() {
                    self.notifier.notify(&items, with_sound);
                }
            }
            Err(e) => log::error!("scheduler deliver failed: {}", e.message),
        }
    }
}

#[derive(Clone)]
pub struct SchedulerHandle {
    core: Arc<SchedulerCore>,
    wake: Arc<tokio::sync::Notify>,
    stop: Arc<AtomicBool>,
    clock: Arc<dyn Fn() -> i64 + Send + Sync>,
}

impl SchedulerHandle {
    pub fn spawn(
        conn: Arc<Mutex<Connection>>,
        notifier: Arc<dyn Notifier>,
        clock: Arc<dyn Fn() -> i64 + Send + Sync>,
        on_periodic: Option<Arc<dyn Fn() + Send + Sync>>,
    ) -> Self {
        let core = Arc::new(SchedulerCore::new(conn, notifier));
        let wake = Arc::new(tokio::sync::Notify::new());
        let stop = Arc::new(AtomicBool::new(false));
        let handle = Self {
            core: core.clone(),
            wake: wake.clone(),
            stop: stop.clone(),
            clock: clock.clone(),
        };
        let loop_core = core;
        let loop_wake = wake;
        let loop_stop = stop;
        let future = async move {
            let mut wait_ms: u64 = 60_000;
            loop {
                tokio::select! {
                    _ = loop_wake.notified() => {}
                    _ = tokio::time::sleep(Duration::from_millis(wait_ms)) => {}
                }
                if loop_stop.load(Ordering::SeqCst) {
                    break;
                }
                loop_core.tick(clock());
                if let Some(cb) = &on_periodic {
                    cb();
                }
                wait_ms = loop_core
                    .next_fire_delay_ms(clock())
                    .unwrap_or(60_000)
                    .min(60_000);
            }
        };
        if tokio::runtime::Handle::try_current().is_ok() {
            tokio::spawn(future);
        } else {
            tauri::async_runtime::spawn(future);
        }
        handle
    }

    pub fn sync_all(&self) {
        self.core.sync_all((self.clock)());
        self.wake.notify_one();
    }

    pub fn sync_for(&self, todo: &Todo) {
        self.core.sync_for(todo, (self.clock)());
        self.wake.notify_one();
    }

    pub fn snooze(&self, todo_id: i64, date: &str, minutes: i64) {
        self.core.snooze(todo_id, date, minutes, (self.clock)());
        self.wake.notify_one();
    }

    pub fn pause(&self, ms: i64) {
        self.core.pause(ms, (self.clock)());
        self.wake.notify_one();
    }

    pub fn start(&self) {
        self.core.start((self.clock)());
        self.wake.notify_one();
    }

    pub fn wake(&self) {
        self.wake.notify_one();
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
        self.wake.notify_one();
    }
}
