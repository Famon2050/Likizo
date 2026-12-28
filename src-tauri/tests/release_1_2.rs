//! The logo and licence number stay saved, and tidying a list never deletes anything.
use likizo_lib::{applications, db::migrations};
use rusqlite::{params, Connection};

fn db() -> Connection {
    let mut c = Connection::open_in_memory().unwrap();
    migrations::get_migrations().to_latest(&mut c).unwrap();
    c
}

fn set(k: &str, v: &str) -> applications::SettingUpdate { applications::SettingUpdate { key: k.into(), value: v.into() } }

fn value(c: &Connection, key: &str) -> String {
    applications::get_settings(c).unwrap().into_iter().find(|s| s.key == key).map(|s| s.value).unwrap_or_default()
}

#[test]
fn a_new_logo_and_licence_number_are_kept() {
    let mut c = db();
    applications::save_settings(&mut c, vec![set("org_logo", "data:image/png;base64,AAAA"), set("org_licence", "L-1")]).unwrap();
    applications::save_settings(&mut c, vec![set("org_logo", "data:image/png;base64,BBBB"), set("org_licence", "L-2")]).unwrap();
    assert_eq!(value(&c, "org_logo"), "data:image/png;base64,BBBB");
    assert_eq!(value(&c, "org_licence"), "L-2");
    assert!(applications::save_settings(&mut c, vec![set("org_logo", "https://example.com/x.png")]).is_err());
}

fn application(c: &Connection, id: &str, status: &str, days_ago: i64) {
    let at = (chrono::Utc::now() - chrono::Duration::days(days_ago)).to_rfc3339();
    c.execute("INSERT INTO applications (id, reference, employee_id, leave_type_id, status, created_at, updated_at, device_id) VALUES (?1, ?1, 'e', 't', ?2, ?3, ?3, 'local')", params![id, status, at]).unwrap();
}

fn current(c: &Connection) -> Vec<String> {
    let mut ids: Vec<String> = applications::get_applications(c).unwrap().into_iter().filter(|a| a.current).map(|a| a.id).collect();
    ids.sort();
    ids
}

#[test]
fn finished_applications_leave_the_list_but_open_ones_stay() {
    let c = db();
    c.execute_batch("PRAGMA foreign_keys = OFF;
        INSERT INTO employees (id, employee_id, full_name, created_at, updated_at, device_id) VALUES ('e','E1','Amina','n','n','local');
        INSERT INTO leave_types (id, name, created_at, updated_at, device_id) VALUES ('t','Annual','n','n','local');").unwrap();
    application(&c, "old-waiting", "Registered", 40);
    application(&c, "old-returned", "Returned", 8);
    application(&c, "new-rejected", "Rejected", 1);
    assert_eq!(current(&c), ["new-rejected", "old-waiting"]);
    applications::clear_list(&c, "applications").unwrap();
    assert_eq!(current(&c), ["old-waiting"]);
    assert_eq!(applications::get_applications(&c).unwrap().len(), 3);
}

#[test]
fn clearing_the_audit_list_hides_entries_without_deleting_them() {
    let c = db();
    let old = (chrono::Utc::now() - chrono::Duration::days(9)).to_rfc3339();
    for (id, at) in [("a", old), ("b", chrono::Utc::now().to_rfc3339())] {
        c.execute("INSERT INTO audit_log (id, user_id, action, entity, entity_id, details, created_at, updated_at, device_id) VALUES (?1, 'u', 'X', 'y', 'z', ?1, ?2, ?2, 'local')", params![id, at]).unwrap();
    }
    assert_eq!(applications::get_audit_logs(&c, false).unwrap().len(), 1);
    applications::clear_list(&c, "audit").unwrap();
    let shown = applications::get_audit_logs(&c, false).unwrap();
    assert_eq!(shown.iter().map(|l| l.action.as_str()).collect::<Vec<_>>(), ["LIST_CLEARED"]);
    assert_eq!(applications::get_audit_logs(&c, true).unwrap().len(), 3);
    assert!(applications::clear_list(&c, "employees").is_err());
}

#[test]
fn the_copy_taken_before_an_update_stays_encrypted() {
    let dir = std::env::temp_dir().join(format!("likizo-update-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let c = Connection::open(dir.join("likizo.db")).unwrap();
    c.pragma_update(None, "key", "secret").unwrap();
    c.execute_batch("CREATE TABLE t (v TEXT); INSERT INTO t VALUES ('kept');").unwrap();
    likizo_lib::updates::keep_copy(&c, &dir, "1.2.0").unwrap();
    likizo_lib::updates::keep_copy(&c, &dir, "1.2.0").unwrap(); // a second try replaces it
    let path = dir.join("likizo-before-1.2.0.db");
    assert!(!std::fs::read(&path).unwrap().starts_with(b"SQLite format 3"));
    let copy = Connection::open(&path).unwrap();
    copy.pragma_update(None, "key", "secret").unwrap();
    assert_eq!(copy.query_row("SELECT v FROM t", [], |r| r.get::<_, String>(0)).unwrap(), "kept");
    std::fs::remove_dir_all(dir).unwrap();
}
