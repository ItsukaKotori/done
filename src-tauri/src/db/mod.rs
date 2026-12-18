pub mod dao;
pub mod models;
pub mod schema;

use crate::error::{ApiError, AppResult};
use rusqlite::Connection;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub struct DbHandle {
    pub conn: Connection,
    pub corrupt_file: Option<String>,
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

pub fn integrity_ok(file: &Path) -> bool {
    let Ok(conn) = Connection::open_with_flags(file, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
    else {
        return false;
    };
    matches!(
        conn.pragma_query_value(None, "integrity_check", |r| r.get::<_, String>(0)),
        Ok(v) if v == "ok"
    )
}

pub fn migrate(conn: &mut Connection) -> AppResult<()> {
    let ver: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    let tx = conn.transaction()?;
    for v in (ver + 1)..=schema::SCHEMA_VERSION {
        if let Some(stmts) = schema::migrations(v) {
            for sql in stmts {
                tx.execute_batch(sql)?;
            }
        }
    }
    tx.pragma_update(None, "user_version", schema::SCHEMA_VERSION)?;
    tx.commit()?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    Ok(())
}

pub fn open_db(data_dir: &Path) -> AppResult<DbHandle> {
    std::fs::create_dir_all(data_dir).map_err(ApiError::internal)?;
    let file = data_dir.join("todo.db");
    let mut corrupt_file = None;
    if file.exists() && !integrity_ok(&file) {
        let name = format!("todo.db.corrupt.{}", now_ms());
        std::fs::rename(&file, data_dir.join(&name)).map_err(ApiError::internal)?;
        corrupt_file = Some(name);
    }
    let mut conn = Connection::open(&file)?;
    migrate(&mut conn)?;
    Ok(DbHandle { conn, corrupt_file })
}
