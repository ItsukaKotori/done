mod common;

use done_lib::db::{integrity_ok, migrate, open_db};

#[test]
fn fresh_db_migrates_to_schema_v4_with_tables() {
    let dir = tempfile::tempdir().unwrap();
    let handle = open_db(dir.path()).unwrap();
    assert!(handle.corrupt_file.is_none());
    let ver: i64 = handle
        .conn
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(ver, 4);
    let tables: Vec<String> = handle
        .conn
        .prepare(
            "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name",
        )
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert_eq!(
        tables,
        vec![
            "occurrence_states",
            "reminders",
            "settings",
            "task_timers",
            "todos",
        ]
    );
    let fk: i64 = handle
        .conn
        .pragma_query_value(None, "foreign_keys", |r| r.get(0))
        .unwrap();
    assert_eq!(fk, 1);
}

#[test]
fn corrupt_db_is_renamed_and_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("todo.db");
    std::fs::write(&file, b"not a sqlite database").unwrap();
    assert!(!integrity_ok(&file));
    let handle = open_db(dir.path()).unwrap();
    assert!(handle
        .corrupt_file
        .as_deref()
        .is_some_and(|n| n.starts_with("todo.db.corrupt.")));
    assert!(integrity_ok(&file));
    let corrupt: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.starts_with("todo.db.corrupt."))
        .collect();
    assert_eq!(corrupt.len(), 1);
}

#[test]
fn healthy_db_reopens_without_recovery_and_keeps_data() {
    let dir = tempfile::tempdir().unwrap();
    {
        let mut h = open_db(dir.path()).unwrap();
        h.conn
            .execute(
                "INSERT INTO settings (key, value) VALUES ('theme', '\"dark\"')",
                [],
            )
            .unwrap();
        migrate(&mut h.conn).unwrap();
    }
    let h = open_db(dir.path()).unwrap();
    assert!(h.corrupt_file.is_none());
    let v: String = h
        .conn
        .query_row("SELECT value FROM settings WHERE key='theme'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(v, "\"dark\"");
}
