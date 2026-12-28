//! An encrypted database written by the first release opens with the new one and keeps its data.

use likizo_lib::{db::migrations::get_migrations, dbops};
use rusqlite::Connection;
use std::fs;

#[test]
fn an_encrypted_first_release_database_upgrades_in_place() {
    let dir = std::env::temp_dir().join(format!("likizo-upgrade-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("likizo.db");
    let key = "0123456789abcdef0123456789abcdef";
    {
        let mut c = Connection::open(&path).unwrap();
        c.pragma_update(None, "key", key).unwrap();
        get_migrations().to_version(&mut c, 4).unwrap();
        c.execute_batch(
            "INSERT INTO employees (id,employee_id,full_name,status,created_at,updated_at,device_id) VALUES ('p','T1','Amina Hassan','Active','x','x','local');
             INSERT INTO applications (id,reference,employee_id,status,created_at,updated_at,device_id) VALUES ('a','LV-1','p','Approved','x','x','local');",
        ).unwrap();
    }

    let c = dbops::open_db(&path, key).unwrap();
    let one = |sql: &str| -> String { c.query_row(sql, [], |r| r.get(0)).unwrap() };
    assert_eq!(one("SELECT full_name FROM employees WHERE id = 'p'"), "Amina Hassan");
    assert_eq!(one("SELECT reference FROM applications WHERE id = 'a'"), "LV-1");
    let version: i64 = c.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
    assert_eq!(version, dbops::latest_schema_version());
    drop(c);

    assert!(!fs::read(&path).unwrap().starts_with(b"SQLite format 3"), "the file must stay encrypted");
    assert!(dbops::open_db(&path, "not the key").is_err());
    let _ = fs::remove_dir_all(&dir);
}
