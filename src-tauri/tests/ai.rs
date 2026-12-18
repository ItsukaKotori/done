mod common;

use async_trait::async_trait;
use done_lib::db::dao;
use done_lib::domain::types::{MonthlyMode, ParsedTask, RepeatType};
use done_lib::error::{ApiError, AppResult};
use done_lib::services::ai_key_store::{ai_key_hint, set_ai_key, KeyStore};
use done_lib::services::ai_parser::{
    validate_parsed, AiParser, AiTransport, ExchangeResponse, ReqwestTransport,
};
use done_lib::services::ai_providers::{
    build_chat_body, resolve_endpoint, system_prompt, AI_PROVIDERS,
};
use done_lib::services::ai_settings::{load_ai_config, AiConfig};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::Duration;

struct MemKeyStore {
    inner: Mutex<Option<String>>,
    unavailable: bool,
}
impl MemKeyStore {
    fn new(key: Option<&str>) -> Self {
        Self {
            inner: Mutex::new(key.map(|s| s.to_string())),
            unavailable: false,
        }
    }
}
impl KeyStore for MemKeyStore {
    fn save(&self, key: &str) -> AppResult<()> {
        if self.unavailable {
            return Err(ApiError::new(
                "AI_NO_KEYRING",
                "系统安全存储不可用，无法保存 API Key",
            ));
        }
        *self.inner.lock().unwrap() = Some(key.into());
        Ok(())
    }
    fn load(&self) -> AppResult<Option<String>> {
        if self.unavailable {
            return Err(ApiError::new(
                "AI_NO_KEYRING",
                "系统安全存储不可用，无法读取 API Key",
            ));
        }
        Ok(self.inner.lock().unwrap().clone())
    }
    fn delete(&self) -> AppResult<()> {
        *self.inner.lock().unwrap() = None;
        Ok(())
    }
}

enum Reply {
    Resp(ExchangeResponse),
    Err(ApiError),
    Delay(u64, ExchangeResponse),
}

struct FakeTransport {
    responses: Mutex<Vec<Reply>>,
    calls: Mutex<Vec<(String, String, bool)>>,
}

impl FakeTransport {
    fn new(responses: Vec<Reply>) -> Self {
        Self {
            responses: Mutex::new(responses),
            calls: Mutex::new(Vec::new()),
        }
    }
}

#[async_trait]
impl AiTransport for FakeTransport {
    async fn post(
        &self,
        url: &str,
        body: String,
        _key: &str,
        minimal: bool,
    ) -> AppResult<ExchangeResponse> {
        self.calls
            .lock()
            .unwrap()
            .push((url.into(), body, minimal));
        let reply = self.responses.lock().unwrap().remove(0);
        match reply {
            Reply::Resp(r) => Ok(r),
            Reply::Err(e) => Err(e),
            Reply::Delay(ms, r) => {
                tokio::time::sleep(Duration::from_millis(ms)).await;
                Ok(r)
            }
        }
    }
}

fn ok_content() -> String {
    json!({"title":"开周会","dueDate":"2026-11-18","timeOfDay":"15:00","priority":1,"tags":["工作"],
      "repeat":{"repeatType":"weekly","repeatInterval":null,"repeatWeekdays":[3,5],"monthlyMode":null,
      "monthlyDay":null,"monthlyWeekday":null,"monthlyWhich":null}})
    .to_string()
}

fn resp_ok(content: &str) -> ExchangeResponse {
    ExchangeResponse {
        status: 200,
        ok: true,
        content: Some(content.to_string()),
    }
}

fn cfg() -> AiConfig {
    AiConfig {
        base_url: "https://api.test/v1".into(),
        model: "m".into(),
        api_key: "sk-test".into(),
    }
}

fn fixed_clock(ms: i64) -> Arc<Mutex<i64>> {
    Arc::new(Mutex::new(ms))
}

fn clock_arc(clock: &Arc<Mutex<i64>>) -> Arc<dyn Fn() -> i64 + Send + Sync> {
    let c = clock.clone();
    Arc::new(move || *c.lock().unwrap())
}

#[test]
fn validate_rejects_bad_date_and_cleans_fields() {
    assert!(validate_parsed(&json!({"title": ""}), "2026-11-14").is_none());
    assert!(validate_parsed(&json!({"title":"x","dueDate":"2026/11/20"}), "2026-11-14").is_none());
    assert!(validate_parsed(&json!(null), "2026-11-14").is_none());
    assert!(validate_parsed(&json!([1,2]), "2026-11-14").is_none());
    let p = validate_parsed(
        &json!({"title":" x ","priority":9,"tags":["#工作","#工作",""],"repeat":{"repeatType":"weekly","repeatWeekdays":[9,3]}}),
        "2026-11-14",
    )
    .unwrap();
    assert_eq!(p.title, "x");
    assert_eq!(p.priority, 1);
    assert_eq!(p.tags, vec!["工作"]);
    assert_eq!(p.repeat.repeat_weekdays, Some(vec![3]));
    assert_eq!(p.source, "ai");
    assert!(p.due_date.is_none());
}

#[test]
fn validate_edge_cases() {
    // 非法 timeOfDay 降级 null；priority 0/2 保留
    let p = validate_parsed(
        &json!({"title":"x","timeOfDay":"25:00","priority":0}),
        "2026-11-14",
    )
    .unwrap();
    assert!(p.time_of_day.is_none());
    assert_eq!(p.priority, 0);
    let p2 = validate_parsed(&json!({"title":"x","priority":2}), "2026-11-14").unwrap();
    assert_eq!(p2.priority, 2);
    // weekly 无有效 weekdays 降级 none
    let p3 = validate_parsed(
        &json!({"title":"x","repeat":{"repeatType":"weekly","repeatWeekdays":[9,-1]}}),
        "2026-11-14",
    )
    .unwrap();
    assert_eq!(p3.repeat.repeat_type, RepeatType::None);
    assert!(p3.repeat.repeat_weekdays.is_none());
    // weekly 非数组 weekdays 同样降级
    let p4 = validate_parsed(
        &json!({"title":"x","repeat":{"repeatType":"weekly","repeatWeekdays":null}}),
        "2026-11-14",
    )
    .unwrap();
    assert_eq!(p4.repeat.repeat_type, RepeatType::None);
    // custom 间隔 clamp 2
    let p5 = validate_parsed(
        &json!({"title":"x","repeat":{"repeatType":"custom","repeatInterval":1}}),
        "2026-11-14",
    )
    .unwrap();
    assert_eq!(p5.repeat.repeat_interval, Some(2));
    let p6 = validate_parsed(
        &json!({"title":"x","repeat":{"repeatType":"custom","repeatInterval":5}}),
        "2026-11-14",
    )
    .unwrap();
    assert_eq!(p6.repeat.repeat_interval, Some(5));
    // monthly 字段规则
    let p7 = validate_parsed(
        &json!({"title":"x","repeat":{"repeatType":"monthly","monthlyMode":"by_weekday","monthlyDay":15,"monthlyWeekday":2,"monthlyWhich":5}}),
        "2026-11-14",
    )
    .unwrap();
    assert_eq!(p7.repeat.monthly_mode, Some(MonthlyMode::ByWeekday));
    assert_eq!(p7.repeat.monthly_day, Some(15));
    assert_eq!(p7.repeat.monthly_weekday, Some(2));
    assert_eq!(p7.repeat.monthly_which, Some(5));
    let p8 = validate_parsed(
        &json!({"title":"x","repeat":{"repeatType":"monthly","monthlyMode":"by_date","monthlyDay":15}}),
        "2026-11-14",
    )
    .unwrap();
    assert_eq!(p8.repeat.monthly_day, Some(15));
    // daily 不带 repeat 字段
    let p9 = validate_parsed(&json!({"title":"x","dueDate":null}), "2026-11-14").unwrap();
    assert_eq!(p9.repeat.repeat_type, RepeatType::None);
}

#[test]
fn providers_table_endpoint_body_and_prompt() {
    let ids: Vec<&str> = AI_PROVIDERS.iter().map(|p| p.id).collect();
    assert_eq!(ids, vec!["deepseek", "qwen", "glm", "kimi", "custom"]);
    for p in AI_PROVIDERS.iter().filter(|p| p.id != "custom") {
        assert!(p.base_url.starts_with("https://"));
        assert!(!p.default_model.is_empty());
    }
    assert_eq!(
        resolve_endpoint("https://api.deepseek.com/v1/"),
        "https://api.deepseek.com/v1/chat/completions"
    );
    let prompt = system_prompt("2031-02-09");
    assert!(prompt.contains("2031-02-09"));
    let body: Value = serde_json::from_str(&build_chat_body("明天下午3点开会", "2031-02-09", "deepseek-chat")).unwrap();
    assert_eq!(body["model"], "deepseek-chat");
    assert_eq!(body["response_format"], json!({"type": "json_object"}));
    assert_eq!(body["temperature"], json!(0));
    assert_eq!(body["max_tokens"], json!(512));
    assert_eq!(body["messages"][0]["role"], "system");
    assert!(body["messages"][0]["content"].as_str().unwrap().contains("2031-02-09"));
    assert_eq!(body["messages"][1]["content"], "明天下午3点开会");
}

#[tokio::test]
async fn parser_returns_task_and_uses_cache_lru() {
    let responses = (0..25).map(|_| Reply::Resp(resp_ok(&ok_content()))).collect();
    let transport = Arc::new(FakeTransport::new(responses));
    let parser = AiParser::new(transport.clone());
    let p = parser.parse("每周三五", "2026-11-14", &cfg()).await.unwrap();
    assert_eq!(p.title, "开周会");
    assert_eq!(p.repeat.repeat_weekdays, Some(vec![3, 5]));
    {
        let calls = transport.calls.lock().unwrap();
        assert_eq!(calls[0].0, "https://api.test/v1/chat/completions");
        assert!(!calls[0].2);
    }
    parser.parse("每周三五", "2026-11-14", &cfg()).await.unwrap();
    assert_eq!(transport.calls.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn parser_status_and_output_errors() {
    // 401/403 -> AI_AUTH
    for status in [401u16, 403] {
        let t = Arc::new(FakeTransport::new(vec![Reply::Resp(ExchangeResponse {
            status,
            ok: false,
            content: None,
        })]));
        let err = AiParser::new(t).parse("x", "2026-11-14", &cfg()).await.unwrap_err();
        assert_eq!(err.code, "AI_AUTH");
        assert_eq!(err.message, "API Key 无效或无权限");
    }
    // 500 -> AI_HTTP with status text
    let t = Arc::new(FakeTransport::new(vec![Reply::Resp(ExchangeResponse {
        status: 500,
        ok: false,
        content: None,
    })]));
    let err = AiParser::new(t).parse("x", "2026-11-14", &cfg()).await.unwrap_err();
    assert_eq!(err.code, "AI_HTTP");
    assert_eq!(err.message, "模型服务返回 HTTP 500");
    // invalid JSON content -> AI_BAD_OUTPUT
    let t = Arc::new(FakeTransport::new(vec![Reply::Resp(resp_ok("不是JSON"))]));
    let err = AiParser::new(t).parse("x", "2026-11-14", &cfg()).await.unwrap_err();
    assert_eq!(err.code, "AI_BAD_OUTPUT");
    // valid JSON invalid structure -> AI_BAD_OUTPUT
    let t = Arc::new(FakeTransport::new(vec![Reply::Resp(resp_ok(r#"{"title":""}"#))]));
    let err = AiParser::new(t).parse("x", "2026-11-14", &cfg()).await.unwrap_err();
    assert_eq!(err.code, "AI_BAD_OUTPUT");
    // transport custom error passes through
    let t = Arc::new(FakeTransport::new(vec![Reply::Err(ApiError::new(
        "AI_BAD_OUTPUT",
        "模型返回格式无法解析",
    ))]));
    let err = AiParser::new(t).parse("x", "2026-11-14", &cfg()).await.unwrap_err();
    assert_eq!(err.code, "AI_BAD_OUTPUT");
    // unknown transport error maps to AI_NETWORK
    let t = Arc::new(FakeTransport::new(vec![Reply::Err(ApiError::internal("boom"))]));
    let err = AiParser::new(t).parse("x", "2026-11-14", &cfg()).await.unwrap_err();
    assert_eq!(err.code, "AI_NETWORK");
}

#[tokio::test]
async fn parser_timeout() {
    let t = Arc::new(FakeTransport::new(vec![Reply::Delay(100, resp_ok(&ok_content()))]));
    let clock = Arc::new(|| 1_000i64);
    let parser = AiParser::with_clock_and_timeout(t, clock, 20);
    let err = parser.parse("x", "2026-11-14", &cfg()).await.unwrap_err();
    assert_eq!(err.code, "AI_TIMEOUT");
    assert_eq!(err.message, "模型服务响应超时");
}

#[tokio::test]
async fn parser_cache_lru_and_ttl_and_no_cache_on_failure() {
    // LRU：20 条容量，命中第 0 条后插入新条目，第 0 条仍命中
    let responses = (0..25).map(|_| Reply::Resp(resp_ok(&ok_content()))).collect();
    let transport = Arc::new(FakeTransport::new(responses));
    let parser = AiParser::new(transport.clone());
    for i in 0..20 {
        parser.parse(&format!("任务{i}"), "2026-11-14", &cfg()).await.unwrap();
    }
    parser.parse("任务0", "2026-11-14", &cfg()).await.unwrap();
    assert_eq!(transport.calls.lock().unwrap().len(), 20);
    parser.parse("任务20", "2026-11-14", &cfg()).await.unwrap();
    assert_eq!(transport.calls.lock().unwrap().len(), 21);
    parser.parse("任务0", "2026-11-14", &cfg()).await.unwrap();
    assert_eq!(transport.calls.lock().unwrap().len(), 21); // 仍命中

    // TTL：推进 60_001ms 后重新请求
    let clock = fixed_clock(1_000);
    let transport = Arc::new(FakeTransport::new(vec![
        Reply::Resp(resp_ok(&ok_content())),
        Reply::Resp(resp_ok(&ok_content())),
    ]));
    let parser = AiParser::with_clock_and_timeout(transport.clone(), clock_arc(&clock), 1000);
    parser.parse("x", "2026-11-14", &cfg()).await.unwrap();
    parser.parse("x", "2026-11-14", &cfg()).await.unwrap();
    assert_eq!(transport.calls.lock().unwrap().len(), 1);
    *clock.lock().unwrap() += 60_001;
    parser.parse("x", "2026-11-14", &cfg()).await.unwrap();
    assert_eq!(transport.calls.lock().unwrap().len(), 2);

    // 仅缓存成功结果：失败后重试仍发起请求
    let transport = Arc::new(FakeTransport::new(vec![
        Reply::Resp(ExchangeResponse {
            status: 500,
            ok: false,
            content: None,
        }),
        Reply::Resp(resp_ok(&ok_content())),
    ]));
    let parser = AiParser::new(transport.clone());
    assert!(parser.parse("y", "2026-11-14", &cfg()).await.is_err());
    assert!(parser.parse("y", "2026-11-14", &cfg()).await.is_ok());
    assert_eq!(transport.calls.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn test_connection_uses_minimal_request() {
    let transport = Arc::new(FakeTransport::new(vec![Reply::Resp(ExchangeResponse {
        status: 200,
        ok: true,
        content: None,
    })]));
    let parser = AiParser::new(transport.clone());
    parser.test_connection(&cfg()).await.unwrap();
    {
        let calls = transport.calls.lock().unwrap();
        assert_eq!(calls[0].0, "https://api.test/v1/chat/completions");
        assert!(calls[0].2);
        let body: Value = serde_json::from_str(&calls[0].1).unwrap();
        assert_eq!(body["model"], "m");
        assert_eq!(body["messages"][0]["content"], "ping");
        assert_eq!(body["max_tokens"], 8);
        assert_eq!(body["response_format"], json!({"type": "json_object"}));
    }
    let transport = Arc::new(FakeTransport::new(vec![Reply::Resp(ExchangeResponse {
        status: 401,
        ok: false,
        content: None,
    })]));
    let parser = AiParser::new(transport);
    let err = parser.test_connection(&cfg()).await.unwrap_err();
    assert_eq!(err.code, "AI_AUTH");
}

#[test]
fn key_hint_never_returns_full_key_and_empty_clears() {
    let store = MemKeyStore::new(None);
    set_ai_key(&store, " sk-12345678 ").unwrap();
    assert_eq!(ai_key_hint(&store).unwrap().as_deref(), Some("…5678"));
    assert_eq!(store.load().unwrap().as_deref(), Some("sk-12345678"));
    set_ai_key(&store, "   ").unwrap();
    assert_eq!(ai_key_hint(&store).unwrap(), None);
    assert_eq!(store.load().unwrap(), None);
    // 短 key
    set_ai_key(&store, "ab").unwrap();
    assert_eq!(ai_key_hint(&store).unwrap().as_deref(), Some("…ab"));
    // 空 key 存档视为无提示
    let empty = MemKeyStore::new(Some("   "));
    assert_eq!(ai_key_hint(&empty).unwrap(), None);
    let broken = MemKeyStore {
        inner: Mutex::new(None),
        unavailable: true,
    };
    assert_eq!(set_ai_key(&broken, "x").unwrap_err().code, "AI_NO_KEYRING");
    assert_eq!(ai_key_hint(&broken).unwrap_err().code, "AI_NO_KEYRING");
}

#[test]
fn load_ai_config_variants() {
    let (_dir, conn) = common::test_db();
    let keys = MemKeyStore::new(Some("sk-test"));
    // disabled (missing)
    let err = load_ai_config(&conn, &keys).err().unwrap();
    assert_eq!(err.code, "AI_DISABLED");
    dao::set_setting(&conn, "ai_enabled", &json!(false)).unwrap();
    assert_eq!(load_ai_config(&conn, &keys).err().unwrap().code, "AI_DISABLED");

    dao::set_setting(&conn, "ai_enabled", &json!(true)).unwrap();
    // 无 key
    let no_key = MemKeyStore::new(None);
    assert_eq!(
        load_ai_config(&conn, &no_key).err().unwrap().code,
        "AI_NOT_CONFIGURED"
    );
    // 空 key
    let blank = MemKeyStore::new(Some("   "));
    assert_eq!(
        load_ai_config(&conn, &blank).err().unwrap().code,
        "AI_NOT_CONFIGURED"
    );
    // happy path with default preset
    let cfg = load_ai_config(&conn, &keys).unwrap();
    assert_eq!(cfg.base_url, "https://api.deepseek.com/v1");
    assert_eq!(cfg.model, "deepseek-chat");
    assert_eq!(cfg.api_key, "sk-test");

    // unknown provider falls back to first preset
    dao::set_setting(&conn, "ai_provider", &json!("unknown")).unwrap();
    assert_eq!(
        load_ai_config(&conn, &keys).unwrap().base_url,
        "https://api.deepseek.com/v1"
    );

    // custom provider missing base_url -> AI_NOT_CONFIGURED
    dao::set_setting(&conn, "ai_provider", &json!("custom")).unwrap();
    assert_eq!(
        load_ai_config(&conn, &keys).err().unwrap().code,
        "AI_NOT_CONFIGURED"
    );
    dao::set_setting(&conn, "ai_base_url", &json!("https://custom.test/v1")).unwrap();
    dao::set_setting(&conn, "ai_model", &json!("my-model")).unwrap();
    let custom = load_ai_config(&conn, &keys).unwrap();
    assert_eq!(custom.base_url, "https://custom.test/v1");
    assert_eq!(custom.model, "my-model");

    // preset with empty model falls back to default
    dao::set_setting(&conn, "ai_provider", &json!("qwen")).unwrap();
    dao::set_setting(&conn, "ai_model", &json!("")).unwrap();
    let qwen = load_ai_config(&conn, &keys).unwrap();
    assert_eq!(qwen.base_url, "https://dashscope.aliyuncs.com/compatible-mode/v1");
    assert_eq!(qwen.model, "qwen-turbo");

    // key store unavailable -> AI_NO_KEYRING
    let broken = MemKeyStore {
        inner: Mutex::new(None),
        unavailable: true,
    };
    assert_eq!(
        load_ai_config(&conn, &broken).err().unwrap().code,
        "AI_NO_KEYRING"
    );
}

#[test]
fn reqwest_transport_constructs() {
    let _ = ReqwestTransport::new();
    let _ = ReqwestTransport;
    fn assert_parsed(_: Option<ParsedTask>) {}
    assert_parsed(None);
}
