use crate::domain::types::{
    MonthlyMode, ParsedTask, RecurrenceSpec, RepeatType,
};
use crate::error::{ApiError, AppResult};
use crate::services::ai_providers::{build_chat_body, resolve_endpoint};
use crate::services::ai_settings::AiConfig;
use async_trait::async_trait;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const CACHE_TTL: i64 = 60_000;
const CACHE_MAX: usize = 20;
const DEFAULT_TIMEOUT_MS: u64 = 3000;

fn valid_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
}

fn valid_time(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 5 || b[2] != b':' {
        return false;
    }
    let digits = [b[0], b[1], b[3], b[4]];
    if !digits.iter().all(|c| c.is_ascii_digit()) {
        return false;
    }
    let h = (b[0] - b'0') * 10 + (b[1] - b'0');
    let m = (b[3] - b'0') * 10 + (b[4] - b'0');
    h <= 23 && m <= 59
}

fn as_int(v: &Value) -> Option<i64> {
    match v {
        Value::Number(n) => n.as_i64().or_else(|| {
            let f = n.as_f64()?;
            if f.is_finite()
                && f.fract() == 0.0
                && f >= (i64::MIN as f64)
                && f <= (i64::MAX as f64)
            {
                Some(f as i64)
            } else {
                None
            }
        }),
        _ => None,
    }
}

/// 严格白名单校验；非法整体返回 None（上层保留规则结果）。
pub fn validate_parsed(raw: &Value, _today: &str) -> Option<ParsedTask> {
    let Value::Object(o) = raw else {
        return None;
    };
    let title = o
        .get("title")
        .and_then(|v| v.as_str())
        .map(|s| s.trim())
        .unwrap_or("");
    if title.is_empty() {
        return None;
    }

    // 提供了 dueDate 但格式非法 → 整体视为非法输出
    if let Some(v) = o.get("dueDate") {
        if !v.is_null() && !v.as_str().map(valid_date).unwrap_or(false) {
            return None;
        }
    }
    let due_date = o
        .get("dueDate")
        .and_then(|v| v.as_str())
        .filter(|s| valid_date(s))
        .map(|s| s.to_string());
    // 时刻字段宽松：格式非法时降级为 null
    let time_of_day = o
        .get("timeOfDay")
        .and_then(|v| v.as_str())
        .filter(|s| valid_time(s))
        .map(|s| s.to_string());
    let prio_raw = o.get("priority").and_then(as_int);
    let priority = match prio_raw {
        Some(0) => 0,
        Some(2) => 2,
        _ => 1,
    };

    // 剥离 AI 可能带回的前导 #，保留首次出现顺序
    let tags = match o.get("tags") {
        Some(Value::Array(arr)) => {
            let mut seen = HashSet::new();
            let mut out = Vec::new();
            for v in arr {
                if let Some(t) = v.as_str() {
                    let cleaned = t.trim().trim_start_matches('#').to_string();
                    if !cleaned.is_empty() && seen.insert(cleaned.clone()) {
                        out.push(cleaned);
                    }
                }
            }
            out
        }
        _ => Vec::new(),
    };

    let r = o.get("repeat").and_then(|v| v.as_object());
    let rget = |key: &str| r.and_then(|m| m.get(key));

    let repeat_type_raw = match rget("repeatType").and_then(|v| v.as_str()) {
        Some("daily") => RepeatType::Daily,
        Some("weekly") => RepeatType::Weekly,
        Some("monthly") => RepeatType::Monthly,
        Some("custom") => RepeatType::Custom,
        _ => RepeatType::None,
    };
    let weekdays: Option<Vec<i64>> = match rget("repeatWeekdays") {
        Some(Value::Array(arr)) => {
            let mut seen = HashSet::new();
            let mut out = Vec::new();
            for v in arr {
                if let Some(n) = as_int(v) {
                    if (0..=6).contains(&n) && seen.insert(n) {
                        out.push(n);
                    }
                }
            }
            out.sort();
            Some(out)
        }
        _ => None,
    };
    // weekly 但无有效 weekdays 会成为永不发生的任务 → 降级为一次性
    let repeat_type = if repeat_type_raw == RepeatType::Weekly
        && weekdays.as_ref().map(|w| w.is_empty()).unwrap_or(true)
    {
        RepeatType::None
    } else {
        repeat_type_raw
    };
    let repeat_interval = if repeat_type == RepeatType::Custom {
        Some(as_int_val(rget("repeatInterval")).unwrap_or(2).max(2))
    } else {
        None
    };
    let repeat_weekdays = if repeat_type == RepeatType::Weekly {
        weekdays
    } else {
        None
    };
    let monthly_mode = match rget("monthlyMode").and_then(|v| v.as_str()) {
        Some("by_date") => Some(MonthlyMode::ByDate),
        Some("by_weekday") => Some(MonthlyMode::ByWeekday),
        _ => None,
    };
    let monthly_day = if repeat_type == RepeatType::Monthly {
        as_int_val(rget("monthlyDay"))
    } else {
        None
    };
    let monthly_weekday = as_int_val(rget("monthlyWeekday"));
    let monthly_which = as_int_val(rget("monthlyWhich"));

    Some(ParsedTask {
        title: title.to_string(),
        due_date,
        time_of_day,
        priority,
        tags,
        start_date: None,
        repeat: RecurrenceSpec {
            repeat_type,
            repeat_interval,
            repeat_weekdays,
            monthly_mode,
            monthly_day,
            monthly_weekday,
            monthly_which,
        },
        source: "ai".to_string(),
    })
}

fn as_int_val(v: Option<&Value>) -> Option<i64> {
    v.and_then(as_int)
}

#[derive(Debug, Clone)]
pub struct ExchangeResponse {
    pub status: u16,
    pub ok: bool,
    pub content: Option<String>,
}

#[async_trait]
pub trait AiTransport: Send + Sync {
    async fn post(
        &self,
        url: &str,
        body: String,
        api_key: &str,
        minimal: bool,
    ) -> AppResult<ExchangeResponse>;
}

struct CacheEntry {
    key: String,
    at: i64,
    task: ParsedTask,
}

pub struct AiParser {
    transport: Arc<dyn AiTransport>,
    cache: Mutex<Vec<CacheEntry>>,
    clock: Arc<dyn Fn() -> i64 + Send + Sync>,
    timeout_ms: u64,
}

fn system_now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn map_transport_error(e: ApiError) -> ApiError {
    if e.code.starts_with("AI_") {
        e
    } else {
        ApiError::new("AI_NETWORK", "无法连接模型服务")
    }
}

fn classify_status(resp: &ExchangeResponse) -> AppResult<()> {
    if resp.status == 401 || resp.status == 403 {
        return Err(ApiError::new("AI_AUTH", "API Key 无效或无权限"));
    }
    if !resp.ok {
        return Err(ApiError::new(
            "AI_HTTP",
            format!("模型服务返回 HTTP {}", resp.status),
        ));
    }
    Ok(())
}

impl AiParser {
    pub fn new(transport: Arc<dyn AiTransport>) -> Self {
        Self::with_clock_and_timeout(transport, Arc::new(system_now_ms), DEFAULT_TIMEOUT_MS)
    }

    pub fn with_clock_and_timeout(
        transport: Arc<dyn AiTransport>,
        clock: Arc<dyn Fn() -> i64 + Send + Sync>,
        timeout_ms: u64,
    ) -> Self {
        Self {
            transport,
            cache: Mutex::new(Vec::new()),
            clock,
            timeout_ms,
        }
    }

    pub async fn parse(
        &self,
        input: &str,
        today: &str,
        cfg: &AiConfig,
    ) -> AppResult<ParsedTask> {
        let ck = format!("{}\0{}\0{}\0{}", cfg.model, cfg.base_url, input, today);
        let now = (self.clock)();
        {
            let mut cache = self.cache.lock().unwrap();
            if let Some(pos) = cache.iter().position(|e| e.key == ck) {
                if now - cache[pos].at < CACHE_TTL {
                    let entry = cache.remove(pos);
                    let task = entry.task.clone();
                    cache.push(entry);
                    return Ok(task);
                }
                cache.remove(pos);
            }
        }

        let url = resolve_endpoint(&cfg.base_url);
        let body = build_chat_body(input, today, &cfg.model);
        let resp = match tokio::time::timeout(
            Duration::from_millis(self.timeout_ms),
            self.transport.post(&url, body, &cfg.api_key, false),
        )
        .await
        {
            Err(_) => return Err(ApiError::new("AI_TIMEOUT", "模型服务响应超时")),
            Ok(Err(e)) => return Err(map_transport_error(e)),
            Ok(Ok(r)) => r,
        };
        classify_status(&resp)?;

        let content = resp.content.unwrap_or_default();
        let parsed: Option<Value> = serde_json::from_str(&content).ok();
        let task = parsed
            .as_ref()
            .and_then(|v| validate_parsed(v, today))
            .ok_or_else(|| ApiError::new("AI_BAD_OUTPUT", "模型返回内容不符合约定结构"))?;

        let at = (self.clock)();
        let mut cache = self.cache.lock().unwrap();
        if let Some(pos) = cache.iter().position(|e| e.key == ck) {
            cache.remove(pos);
        }
        cache.push(CacheEntry {
            key: ck,
            at,
            task: task.clone(),
        });
        while cache.len() > CACHE_MAX {
            cache.remove(0);
        }
        Ok(task)
    }

    pub async fn test_connection(&self, cfg: &AiConfig) -> AppResult<()> {
        let url = resolve_endpoint(&cfg.base_url);
        let body = json!({
            "model": cfg.model,
            "messages": [{ "role": "user", "content": "ping" }],
            "max_tokens": 8,
            "response_format": { "type": "json_object" },
        })
        .to_string();
        let resp = match tokio::time::timeout(
            Duration::from_millis(self.timeout_ms),
            self.transport.post(&url, body, &cfg.api_key, true),
        )
        .await
        {
            Err(_) => return Err(ApiError::new("AI_TIMEOUT", "模型服务响应超时")),
            Ok(Err(e)) => return Err(map_transport_error(e)),
            Ok(Ok(r)) => r,
        };
        classify_status(&resp)?;
        Ok(())
    }
}

pub struct ReqwestTransport;

impl ReqwestTransport {
    pub fn new() -> Self {
        Self
    }
}

impl Default for ReqwestTransport {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl AiTransport for ReqwestTransport {
    async fn post(
        &self,
        url: &str,
        body: String,
        api_key: &str,
        minimal: bool,
    ) -> AppResult<ExchangeResponse> {
        let client = reqwest::Client::new();
        let res = client
            .post(url)
            .header("content-type", "application/json")
            .header("authorization", format!("Bearer {api_key}"))
            .body(body)
            .send()
            .await
            .map_err(|_| ApiError::new("AI_NETWORK", "无法连接模型服务"))?;
        let status = res.status();
        let code = status.as_u16();
        let ok = status.is_success();
        if minimal || !ok {
            return Ok(ExchangeResponse {
                status: code,
                ok,
                content: None,
            });
        }
        let text = res
            .text()
            .await
            .map_err(|_| ApiError::new("AI_NETWORK", "无法连接模型服务"))?;
        let v: Value = serde_json::from_str(&text)
            .map_err(|_| ApiError::new("AI_BAD_OUTPUT", "模型返回格式无法解析"))?;
        let content = v
            .get("choices")
            .and_then(|c| c.get(0))
            .and_then(|c| c.get("message"))
            .and_then(|m| m.get("content"))
            .and_then(|c| c.as_str())
            .unwrap_or("")
            .to_string();
        Ok(ExchangeResponse {
            status: code,
            ok,
            content: Some(content),
        })
    }
}
