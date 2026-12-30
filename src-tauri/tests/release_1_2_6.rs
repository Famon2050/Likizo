//! Notifications follow the records, and clearing them changes nothing else.
use chrono::NaiveDate;
use likizo_lib::{db::migrations, notifications};
use rusqlite::Connection;

fn db() -> Connection {
    let mut c = Connection::open_in_memory().unwrap();
    migrations::get_migrations().to_latest(&mut c).unwrap();
    c.execute_batch("PRAGMA foreign_keys = OFF;
        INSERT INTO employees (id, employee_id, full_name, created_at, updated_at, device_id) VALUES ('e','E1','Amina','n','n','local');
        INSERT INTO leave_types (id, name, created_at, updated_at, device_id) VALUES ('t','Annual','n','n','local');
        INSERT INTO applications (id, reference, employee_id, leave_type_id, status, days_deducted, start_date, reporting_date, created_at, updated_at, device_id) VALUES
          ('w','R1','e','t','Registered',3,'2027-02-01','2027-02-04','n','n','local'),
          ('s','R2','e','t','Approved',2,'2027-01-11','2027-01-13','n','n','local'),
          ('b','R3','e','t','Approved',2,'2027-01-04','2027-01-10','n','n','local'),
          ('old','LV-HIST-1','e','t','Approved',2,'2027-01-04','2027-01-08','n','n','local');
        INSERT INTO messages (id, channel, recipient, body, status, created_at, updated_at) VALUES ('m','sms','x','hi','failed','n','n');").unwrap();
    c
}

fn today() -> NaiveDate { NaiveDate::from_ymd_opt(2027, 1, 10).unwrap() }
fn titles(c: &Connection) -> Vec<String> { notifications::list(c, today()).unwrap().into_iter().map(|n| n.title).collect() }

#[test]
fn notices_follow_the_records() {
    let c = db();
    assert_eq!(titles(&c), ["1 message(s) not delivered", "Leave waiting for approval", "Due back today", "Leave starts tomorrow"]);
    c.execute("UPDATE applications SET status = 'Approved' WHERE id = 'w'", []).unwrap();
    assert!(!titles(&c).contains(&"Leave waiting for approval".to_string()));
}

#[test]
fn read_and_cleared_notices_are_remembered_and_can_come_back() {
    let c = db();
    let ids: Vec<String> = notifications::list(&c, today()).unwrap().into_iter().map(|n| n.id).collect();
    notifications::mark(&c, &ids[..1], "read").unwrap();
    assert!(notifications::list(&c, today()).unwrap()[0].read);
    notifications::mark(&c, &ids, "clear").unwrap();
    assert!(titles(&c).is_empty());
    let kept: i64 = c.query_row("SELECT COUNT(*) FROM applications", [], |r| r.get(0)).unwrap();
    assert_eq!(kept, 4);
    // something new still shows after clearing
    c.execute("UPDATE messages SET updated_at = 'later'", []).unwrap();
    assert_eq!(titles(&c), ["1 message(s) not delivered"]);
    notifications::restore(&c).unwrap();
    assert_eq!(titles(&c).len(), 4);
    assert!(notifications::mark(&c, &ids, "delete").is_err());
}
