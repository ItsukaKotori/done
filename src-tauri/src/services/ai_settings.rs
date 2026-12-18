use crate::db::dao;
use crate::error::{ApiError, AppResult};
use crate::services::ai_key_store::KeyStore;
use crate::services::ai_providers::AI_PROVIDERS;
use rusqlite::Connection;
use serde_json::Value;

pub struct AiConfig {
    pub base_url: String,
    pub model: String,
    pub api_key: String,
}

fn get_string(conn: &Connection, key: &str) -> AppResult<Option<String>> {
    Ok(dao::get_setting(conn, key)?
        .and_then(|v| v.as_str().map(|s| s.to_string())))
}

/// parse 与 testConnection 共用的配置装配：enabled → preset/baseUrl/model/key 缺一不可。
pub fn load_ai_config(conn: &Connection, keys: &dyn KeyStore) -> AppResult<AiConfig> {
    let enabled = matches!(dao::get_setting(conn, "ai_enabled")?, Some(Value::Bool(true)));
    if !enabled {
        return Err(ApiError::new("AI_DISABLED", "智能快添未启用"));
    }
    let id = get_string(conn, "ai_provider")?.unwrap_or_default();
    let preset = AI_PROVIDERS
        .iter()
        .find(|p| p.id == id)
        .unwrap_or(&AI_PROVIDERS[0]);
    let base_url = if preset.id == "custom" {
        get_string(conn, "ai_base_url")?.unwrap_or_default()
    } else {
        preset.base_url.to_string()
    };
    let model_raw = get_string(conn, "ai_model")?.unwrap_or_default();
    let model = if model_raw.is_empty() {
        preset.default_model.to_string()
    } else {
        model_raw
    };
    if base_url.is_empty() || model.is_empty() {
        return Err(ApiError::new(
            "AI_NOT_CONFIGURED",
            "请先在设置中完成模型配置",
        ));
    }
    let api_key = keys.load()?.unwrap_or_default();
    if api_key.trim().is_empty() {
        return Err(ApiError::new(
            "AI_NOT_CONFIGURED",
            "请先在设置中完成模型配置",
        ));
    }
    Ok(AiConfig {
        base_url,
        model,
        api_key,
    })
}
