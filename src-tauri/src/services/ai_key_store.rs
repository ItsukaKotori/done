use crate::error::AppResult;

pub trait KeyStore: Send + Sync {
    fn save(&self, key: &str) -> AppResult<()>;
    fn load(&self) -> AppResult<Option<String>>;
    fn delete(&self) -> AppResult<()>;
}

/// 保存 API Key：trim 后为空则删除条目。
pub fn set_ai_key(keys: &dyn KeyStore, key: &str) -> AppResult<()> {
    let trimmed = key.trim();
    if trimmed.is_empty() {
        keys.delete()
    } else {
        keys.save(trimmed)
    }
}

/// 只返回尾 4 位提示，完整 key 不出后端。
pub fn ai_key_hint(keys: &dyn KeyStore) -> AppResult<Option<String>> {
    match keys.load()? {
        None => Ok(None),
        Some(key) if key.trim().is_empty() => Ok(None),
        Some(key) => {
            let chars: Vec<char> = key.chars().collect();
            let start = chars.len().saturating_sub(4);
            let tail: String = chars[start..].iter().collect();
            Ok(Some(format!("…{tail}")))
        }
    }
}
