use crate::error::{ApiError, AppResult};
use crate::services::ai_key_store::KeyStore;
use keyring::Entry;

const SERVICE: &str = "com.done.todo";
const ACCOUNT: &str = "ai_api_key";

/// macOS 钥匙串实现：service `com.done.todo` / account `ai_api_key`。
pub struct MacKeyStore;

impl MacKeyStore {
    pub fn new() -> Self {
        Self
    }

    fn entry(&self) -> AppResult<Entry> {
        Entry::new(SERVICE, ACCOUNT).map_err(|_| {
            ApiError::new(
                "AI_NO_KEYRING",
                "系统安全存储不可用，无法读取 API Key",
            )
        })
    }
}

impl Default for MacKeyStore {
    fn default() -> Self {
        Self::new()
    }
}

impl KeyStore for MacKeyStore {
    fn save(&self, key: &str) -> AppResult<()> {
        let entry = self.entry()?;
        match entry.set_password(key) {
            Ok(()) => Ok(()),
            Err(keyring::Error::NoEntry) => entry.set_password(key).map_err(|_| {
                ApiError::new(
                    "AI_NO_KEYRING",
                    "系统安全存储不可用，无法保存 API Key",
                )
            }),
            Err(_) => Err(ApiError::new(
                "AI_NO_KEYRING",
                "系统安全存储不可用，无法保存 API Key",
            )),
        }
    }

    fn load(&self) -> AppResult<Option<String>> {
        let entry = self.entry()?;
        match entry.get_password() {
            Ok(pw) => Ok(Some(pw)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(_) => Err(ApiError::new(
                "AI_NO_KEYRING",
                "系统安全存储不可用，无法读取 API Key",
            )),
        }
    }

    fn delete(&self) -> AppResult<()> {
        let entry = self.entry()?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err(ApiError::new(
                "AI_NO_KEYRING",
                "系统安全存储不可用，无法删除 API Key",
            )),
        }
    }
}
