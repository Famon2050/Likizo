//! What the employee list and the person's page read.
use likizo_lib::*;
use rusqlite::Connection;

fn fresh() -> Connection {
    let mut c = Connection::open_in_memory().unwrap();
    db::migrations::get_migrations().to_latest(&mut c).unwrap();
    c
}

fn person(c: &Connection, id: &str, email: &str) {
    c.execute("INSERT INTO employees (id, employee_id, full_name, email, created_at, updated_at, device_id) VALUES (?1, ?1, ?1, ?2, 'n', 'n', 'local')", [id, email]).unwrap();
}

fn leave(c: &Connection, id: &str, who: &str, from: &str, to: &str, status: &str) {
    c.execute("INSERT INTO applications (id, reference, employee_id, start_date, end_date, status, created_at, updated_at, device_id) VALUES (?1, ?1, ?2, date('now', 'localtime', ?3), date('now', 'localtime', ?4), ?5, 'n', 'n', 'local')", [id, who, from, to, status]).unwrap();
}

#[test]
fn the_list_says_who_is_away_and_who_is_going() {
    let c = fresh();
    person(&c, "a", "a@x.tz");
    person(&c, "b", "b@x.tz");
    leave(&c, "1", "a", "-1 day", "+2 days", "Approved");
    leave(&c, "2", "a", "+30 days", "+32 days", "Registered");
    // not decided, or cancelled: not away
    leave(&c, "3", "b", "-1 day", "+2 days", "Registered");
    leave(&c, "4", "b", "+5 days", "+6 days", "Cancelled");
    let list = catalog::get_employees(&c).unwrap();
    assert!(list[0].on_leave_until.is_some() && list[0].next_leave_from.is_some());
    assert!(list[1].on_leave_until.is_none() && list[1].next_leave_from.is_none());
}

#[test]
fn a_person_sees_only_their_own_messages() {
    let c = fresh();
    person(&c, "a", "a@x.tz");
    person(&c, "b", "b@x.tz");
    for (id, to, at) in [("1", "A@x.tz", "2026-01-01"), ("2", "b@x.tz", "2026-01-02")] {
        c.execute("INSERT INTO email_queue (id, \"to\", subject, body, status, created_at, updated_at, device_id) VALUES (?1, ?2, 'Hello', '', 'sent', ?3, ?3, 'local')", [id, to, at]).unwrap();
    }
    c.execute("INSERT INTO messages (id, channel, employee_id, recipient, body, status, created_at, updated_at) VALUES ('s', 'sms', 'a', '255700000000', 'Habari', 'submitted', '2026-02-01', '2026-02-01')", []).unwrap();
    let got: Vec<String> = people::messages(&c, "a").unwrap().into_iter().map(|m| m.channel).collect();
    assert_eq!(got, ["sms", "email"]);
}
