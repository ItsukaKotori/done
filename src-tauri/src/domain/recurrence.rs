use crate::domain::types::{MonthlyMode, RecurrenceSpec, RepeatType};
use chrono::{
    DateTime, Datelike, Duration, Local, LocalResult, NaiveDate, Offset, TimeZone, Weekday,
};
use std::collections::HashSet;

fn parse_date(d: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()
}

fn parse(d: &str) -> (i32, u32, u32) {
    match parse_date(d) {
        Some(dt) => (dt.year(), dt.month(), dt.day()),
        None => (1970, 1, 1),
    }
}

/// 'YYYY-MM-DD' -> 可比较数值（20261027）；仅用于大小比较，不用于跨月运算。
pub fn date_to_num(d: &str) -> i64 {
    d.replace('-', "").parse::<i64>().unwrap_or(0)
}

pub fn format_date(y: i32, m: u32, day: u32) -> String {
    format!("{y:04}-{m:02}-{day:02}")
}

fn weekday_num(dt: NaiveDate) -> u32 {
    match dt.weekday() {
        Weekday::Sun => 0,
        Weekday::Mon => 1,
        Weekday::Tue => 2,
        Weekday::Wed => 3,
        Weekday::Thu => 4,
        Weekday::Fri => 5,
        Weekday::Sat => 6,
    }
}

/// JS getDay() 语义：0=周日 .. 6=周六。
pub fn weekday_of(d: &str) -> u32 {
    parse_date(d).map(weekday_num).unwrap_or(0)
}

pub fn add_days(d: &str, n: i64) -> String {
    match parse_date(d) {
        Some(dt) => {
            let out = dt + Duration::days(n);
            format_date(out.year(), out.month(), out.day())
        }
        None => d.to_string(),
    }
}

fn days_in_month(y: i32, m: u32) -> u32 {
    let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
    let first_next = NaiveDate::from_ymd_opt(ny, nm, 1).unwrap_or_else(|| NaiveDate::from_ymd_opt(1970, 1, 1).unwrap());
    let last = first_next - Duration::days(1);
    last.day()
}

fn day_diff(a: &str, b: &str) -> i64 {
    // 使用日期差而非本地时间戳，避免 DST 干扰天数差。
    match (parse_date(a), parse_date(b)) {
        (Some(x), Some(y)) => (y - x).num_days(),
        _ => 0,
    }
}

pub fn today_str(now_ms: i64) -> String {
    let dt = Local
        .timestamp_millis_opt(now_ms)
        .earliest()
        .or_else(|| Local.timestamp_millis_opt(now_ms).latest());
    match dt {
        Some(dt) => format_date(dt.year(), dt.month(), dt.day()),
        None => "1970-01-01".to_string(),
    }
}

/// 本地时区时间戳。DST 跳变导致的不存在时刻归一到实际存在的本地时刻，
/// 语义对齐 JS `new Date(y, m-1, d, h, mi)` 的归一行为。
pub fn date_to_local_ms(date: &str, time_of_day: &str) -> i64 {
    let (y, m, day) = parse(date);
    let mut parts = time_of_day.split(':');
    let h: u32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let mi: u32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let naive = NaiveDate::from_ymd_opt(y, m, day)
        .and_then(|d| d.and_hms_opt(h.min(23), mi.min(59), 0))
        .unwrap_or_else(|| NaiveDate::from_ymd_opt(1970, 1, 1).unwrap().and_hms_opt(0, 0, 0).unwrap());
    match Local.from_local_datetime(&naive) {
        LocalResult::Single(dt) => dt.timestamp_millis(),
        LocalResult::Ambiguous(a, b) => a.timestamp_millis().min(b.timestamp_millis()),
        LocalResult::None => {
            // 缺口：逐分钟找到首个有效本地时刻，再按缺口长度平移，等价于 JS Date 归一。
            let mut shifted = naive;
            let mut found: Option<DateTime<Local>> = None;
            for _ in 0..(24 * 60) {
                shifted += Duration::minutes(1);
                if let Some(dt) = Local.from_local_datetime(&shifted).earliest() {
                    found = Some(dt);
                    break;
                }
            }
            match found {
                Some(dt) => {
                    let off_after = dt.offset().fix().local_minus_utc();
                    let before_ts = dt.timestamp_millis() - 86_400_000;
                    let off_before = Local
                        .timestamp_millis_opt(before_ts)
                        .earliest()
                        .map(|b| b.offset().fix().local_minus_utc())
                        .unwrap_or(off_after);
                    let gap_secs = (off_after - off_before) as i64;
                    let target = if gap_secs > 0 {
                        match Local.from_local_datetime(&(naive + Duration::seconds(gap_secs))).earliest() {
                            Some(t) => t,
                            None => dt,
                        }
                    } else {
                        dt
                    };
                    target.timestamp_millis()
                }
                None => naive.and_utc().timestamp_millis(),
            }
        }
    }
}

fn occurs_by_date(spec: &RecurrenceSpec, date: &str) -> bool {
    let (y, m, day) = parse(date);
    let target = spec.monthly_day.unwrap_or(1);
    // 当月无该日 -> 跳过该月（月末滚动规则）。
    target <= days_in_month(y, m) as i64 && day as i64 == target
}

fn occurs_by_weekday(spec: &RecurrenceSpec, date: &str) -> bool {
    let (y, m, day) = parse(date);
    let target_weekday = spec.monthly_weekday.unwrap_or(1);
    if weekday_of(date) as i64 != target_weekday {
        return false;
    }
    let which = spec.monthly_which.unwrap_or(1);
    if which == 5 {
        return day as i64 > days_in_month(y, m) as i64 - 7; // 最后一个
    }
    ((day as i64) + 6) / 7 == which
}

pub fn occurs_on(spec: &RecurrenceSpec, start: &str, date: &str) -> bool {
    if date_to_num(date) < date_to_num(start) {
        return false;
    }
    match spec.repeat_type {
        RepeatType::None => date == start,
        RepeatType::Daily => true,
        RepeatType::Weekly => spec
            .repeat_weekdays
            .as_ref()
            .map(|days| days.contains(&(weekday_of(date) as i64)))
            .unwrap_or(false),
        RepeatType::Monthly => {
            if spec.monthly_mode == Some(MonthlyMode::ByWeekday) {
                occurs_by_weekday(spec, date)
            } else {
                occurs_by_date(spec, date)
            }
        }
        RepeatType::Custom => {
            let interval = spec.repeat_interval.unwrap_or(1).max(1);
            day_diff(start, date) % interval == 0
        }
    }
}

/// 区间内全部发生日（含端点）。
pub fn occurrences_in_range(
    spec: &RecurrenceSpec,
    start: &str,
    from: &str,
    to: &str,
) -> Vec<String> {
    let mut out = Vec::new();
    let begin = if date_to_num(start) >= date_to_num(from) {
        start
    } else {
        from
    };
    if date_to_num(to) < date_to_num(begin) {
        return out;
    }
    let mut cur = begin.to_string();
    while date_to_num(&cur) <= date_to_num(to) {
        if occurs_on(spec, start, &cur) {
            out.push(cur.clone());
        }
        cur = add_days(&cur, 1);
    }
    out
}

/// after_exclusive 之后的前 count 个发生日。exclude 过滤 done/skipped；
/// 安全阀从扫描起点（而非锚点）起算 730 天，防止永不命中的规则死循环。
pub fn next_occurrences(
    spec: &RecurrenceSpec,
    start: &str,
    after_exclusive: &str,
    count: usize,
    exclude: &HashSet<String>,
) -> Vec<String> {
    let mut out = Vec::new();
    let scan_from = if date_to_num(after_exclusive) >= date_to_num(start) {
        add_days(after_exclusive, 1)
    } else {
        start.to_string()
    };
    let limit = date_to_num(&add_days(&scan_from, 730));
    let mut cur = scan_from;
    while out.len() < count && date_to_num(&cur) <= limit {
        if occurs_on(spec, start, &cur) && !exclude.contains(&cur) {
            out.push(cur.clone());
        }
        cur = add_days(&cur, 1);
    }
    out
}
