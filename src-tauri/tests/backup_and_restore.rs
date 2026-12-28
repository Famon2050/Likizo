use std::fs;
use std::path::PathBuf;

use likizo_lib::{backup, dbops};
use rusqlite::Connection;

const KEY: &str = "live-database-key-0123456789abcd";
const PASS: &str = "correct horse battery";

fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("likizo-{}-{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn add_employee(c: &Connection, id: &str, name: &str) {
    c.execute("INSERT INTO employees (id, employee_id, full_name, status, created_at, updated_at, device_id) VALUES (?1, ?1, ?2, 'Active', 'x', 'x', 'local')", [id, name]).unwrap();
}
fn names(c: &Connection) -> Vec<String> {
    let mut s = c.prepare("SELECT full_name FROM employees WHERE deleted_at IS NULL ORDER BY full_name").unwrap();
    s.query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect()
}

#[test]
fn backup_is_encrypted_verified_and_restorable() {
    let dir = temp_dir("backup");
    let db = dir.join("likizo.db");
    let conn = dbops::open_db(&db, KEY).unwrap();
    add_employee(&conn, "E1", "Amina Hassan");
    add_employee(&conn, "E2", "Juma Ally");

    // weak passphrase refused, nothing written
    assert!(backup::create_backup(&conn, &dir, "short").is_err());
    assert!(backup::list_backups(&dir).is_empty());

    let made = backup::create_backup(&conn, &dir, PASS).unwrap();
    assert_eq!((made.employees, made.applications), (2, 0));
    assert!(made.file_name.ends_with(".likizobak") && made.size_bytes > 0);

    // the file is really encrypted: no SQLite header, no readable names
    let raw = fs::read(&made.path).unwrap();
    assert!(!raw.starts_with(b"SQLite format 3"));
    assert!(!raw.windows(5).any(|w| w == b"Amina"));
    // and the last-backup time was recorded in the live database
    let last: String = conn.query_row("SELECT value FROM settings WHERE key = 'last_backup_at'", [], |r| r.get(0)).unwrap();
    assert!(last.starts_with("20"));

    // a second backup in the same second never overwrites the first
    let again = backup::create_backup(&conn, &dir, PASS).unwrap();
    assert_ne!(made.path, again.path);
    assert_eq!(backup::list_backups(&dir).len(), 2);

    // wrong passphrase / not a Likizo file / traversal
    let path = PathBuf::from(&made.path);
    assert!(backup::verify_backup(&path, "wrong passphrase!").unwrap_err().contains("Wrong passphrase"));
    fs::write(dir.join("junk.likizobak"), b"this is not a database at all").unwrap();
    assert!(backup::verify_backup(&dir.join("junk.likizobak"), PASS).is_err());
    assert!(backup::resolve_in_dir(&dir, "../likizo.db").is_err());
    assert!(backup::resolve_in_dir(&dir, "a/b.likizobak").is_err());
    assert!(backup::resolve_in_dir(&dir, "missing.likizobak").is_err());
    assert!(backup::resolve_in_dir(&dir, &made.file_name).is_ok());

    // ---- disaster: data is changed, then restored from the backup
    conn.execute("DELETE FROM employees WHERE id = 'E1'", []).unwrap();
    add_employee(&conn, "E3", "Added After Backup");
    assert_eq!(names(&conn), ["Added After Backup", "Juma Ally"]);

    let staging = dir.join("likizo.db.restoring");
    backup::export_to(&path, PASS, &staging, KEY).unwrap();
    drop(conn); // the live connection must be closed before the swap
    let (restored, previous) = dbops::swap_database(&db, &staging, KEY, "test").unwrap();
    assert_eq!(names(&restored), ["Amina Hassan", "Juma Ally"]);
    // the data from before the restore is kept, never deleted
    let old = dbops::open_db(&previous, KEY).unwrap();
    assert_eq!(names(&old), ["Added After Backup", "Juma Ally"]);
    // schema is current and foreign keys are on after a restore
    let fk: i64 = restored.query_row("PRAGMA foreign_keys", [], |r| r.get(0)).unwrap();
    assert_eq!(fk, 1);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_failed_restore_leaves_the_current_data_untouched() {
    let dir = temp_dir("rollback");
    let db = dir.join("likizo.db");
    let conn = dbops::open_db(&db, KEY).unwrap();
    add_employee(&conn, "E1", "Keep Me");
    drop(conn);

    // a staging file that is not a valid database
    let bad = dir.join("likizo.db.restoring");
    fs::write(&bad, b"garbage garbage garbage garbage").unwrap();
    let err = dbops::swap_database(&db, &bad, KEY, "test").unwrap_err();
    assert!(err.contains("left unchanged"), "{err}");

    let back = dbops::open_db(&db, KEY).unwrap();
    assert_eq!(names(&back), ["Keep Me"]);
    assert!(!dir.join("likizo.db.before-restore-test").exists(), "the aside copy was moved back");

    // a staging file encrypted with the WRONG key is rejected the same way
    let other = dir.join("other.db");
    let c2 = dbops::open_db(&other, "a-completely-different-key-000000000").unwrap();
    add_employee(&c2, "E9", "Wrong Key");
    drop(c2);
    assert!(dbops::swap_database(&db, &other, KEY, "test2").is_err());
    assert_eq!(names(&dbops::open_db(&db, KEY).unwrap()), ["Keep Me"]);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn backups_from_other_programs_or_newer_versions_are_refused() {
    let dir = temp_dir("foreign");
    // an encrypted database that is not Likizo's
    let other = dir.join("other.likizobak");
    let c = Connection::open(&other).unwrap();
    c.pragma_update(None, "key", PASS).unwrap();
    c.execute("CREATE TABLE notes (id INTEGER)", []).unwrap();
    drop(c);
    assert!(backup::verify_backup(&other, PASS).unwrap_err().contains("not a Likizo backup"));

    // a real backup whose schema version is newer than this build knows
    let db = dir.join("likizo.db");
    let live = dbops::open_db(&db, KEY).unwrap();
    let made = backup::create_backup(&live, &dir, PASS).unwrap();
    let c = Connection::open(&made.path).unwrap();
    c.pragma_update(None, "key", PASS).unwrap();
    c.pragma_update(None, "user_version", 999).unwrap();
    drop(c);
    assert!(backup::verify_backup(&PathBuf::from(&made.path), PASS).unwrap_err().contains("newer version"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn an_older_backup_is_upgraded_when_restored() {
    // a backup taken when the database was at schema version 2 (before holidays/accrual columns existed)
    let dir = temp_dir("older");
    let old_path = dir.join("old.likizobak");
    {
        let mut c = Connection::open(&old_path).unwrap();
        c.pragma_update(None, "key", PASS).unwrap();
        likizo_lib::db::migrations::get_migrations().to_version(&mut c, 2).unwrap();
        add_employee(&c, "E1", "Old Employee");
    }
    assert_eq!(backup::verify_backup(&old_path, PASS).unwrap().schema_version, 2);
    let db = dir.join("likizo.db");
    drop(dbops::open_db(&db, KEY).unwrap());
    let staging = dir.join("likizo.db.restoring");
    backup::export_to(&old_path, PASS, &staging, KEY).unwrap();
    let (conn, _) = dbops::swap_database(&db, &staging, KEY, "t").unwrap();
    assert_eq!(names(&conn), ["Old Employee"]);
    let v: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
    assert_eq!(v, dbops::latest_schema_version());
    conn.execute("SELECT provisional FROM holidays LIMIT 1", []).ok(); // column exists after the upgrade
    assert!(conn.prepare("SELECT provisional, source, code FROM holidays").is_ok());
    let _ = fs::remove_dir_all(&dir);
}
