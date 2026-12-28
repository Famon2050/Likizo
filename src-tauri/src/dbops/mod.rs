//! Opening and swapping the encrypted database file. No Tauri types here, so it is easy to test.
use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::Connection;

use crate::db::migrations;

/// Opens (and if needed creates) the database, proves the key is right, then migrates to the latest schema.
pub fn open_db(path: &Path, key: &str) -> Result<Connection, String> {
    let mut conn = Connection::open(path).map_err(|e| e.to_string())?;
    conn.pragma_update(None, "key", key).map_err(|e| e.to_string())?;
    conn.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get::<_, i64>(0))
        .map_err(|e| format!("Could not unlock the database (wrong encryption key, or the file is damaged): {}", e))?;
    conn.pragma_update(None, "foreign_keys", "ON").map_err(|e| e.to_string())?;
    conn.pragma_update(None, "journal_mode", "WAL").map_err(|e| e.to_string())?;
    migrations::get_migrations().to_latest(&mut conn).map_err(|e| format!("Migration failed: {:?}", e))?;
    // nobody is signed in when a database is (re)opened
    conn.execute("DELETE FROM session_actor", []).map_err(|e| e.to_string())?;
    Ok(conn)
}

/// Schema version of the newest migration (what a database must be at to be fully up to date).
pub fn latest_schema_version() -> i64 {
    let mut mem = Connection::open_in_memory().expect("in-memory database");
    migrations::get_migrations().to_latest(&mut mem).expect("migrations apply");
    mem.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap_or(0)
}

fn sidecar(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    name.push(suffix);
    path.with_file_name(name)
}

/// Replaces the live database file with `new_file` (already encrypted with `key`) and reopens it.
/// The caller must have closed its connection first. The old database is kept next to it as
/// `<name>.before-restore-<stamp>`. If the new file cannot be opened, the old one is put back untouched.
pub fn swap_database(db_path: &Path, new_file: &Path, key: &str, stamp: &str) -> Result<(Connection, PathBuf), String> {
    let safety = sidecar(db_path, &format!(".before-restore-{}", stamp));

    // 1. move the current database (and its WAL files) out of the way
    if db_path.exists() {
        fs::rename(db_path, &safety).map_err(|e| format!("Could not move the current database aside: {}", e))?;
    }
    for ext in ["-wal", "-shm"] {
        let src = sidecar(db_path, ext);
        if src.exists() {
            let _ = fs::rename(&src, sidecar(&safety, ext));
        }
    }

    let undo = |reason: String| -> String {
        let _ = fs::remove_file(db_path);
        for ext in ["-wal", "-shm"] { let _ = fs::remove_file(sidecar(db_path, ext)); }
        if safety.exists() {
            let _ = fs::rename(&safety, db_path);
            for ext in ["-wal", "-shm"] {
                let s = sidecar(&safety, ext);
                if s.exists() { let _ = fs::rename(&s, sidecar(db_path, ext)); }
            }
        }
        format!("Restore failed and your current data was left unchanged: {}", reason)
    };

    // 2. put the restored file in place and open it
    if let Err(e) = fs::rename(new_file, db_path) {
        return Err(undo(format!("could not install the restored file ({})", e)));
    }
    match open_db(db_path, key) {
        Ok(conn) => Ok((conn, safety)),
        Err(e) => Err(undo(e)),
    }
}
