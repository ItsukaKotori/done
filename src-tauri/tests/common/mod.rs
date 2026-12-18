use done_lib::db::open_db;
use rusqlite::Connection;

pub fn test_db() -> (tempfile::TempDir, Connection) {
    let dir = tempfile::tempdir().unwrap();
    let handle = open_db(dir.path()).unwrap();
    (dir, handle.conn)
}
