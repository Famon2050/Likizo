//! Milestone 7: the message hub, template files, the inbox, the connection check and own activity.
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener};
use std::time::Duration;

use chrono::NaiveDate;
use likizo_lib::*;
use rusqlite::Connection;

fn fresh() -> Connection {
    let mut c = Connection::open_in_memory().unwrap();
    db::migrations::get_migrations().to_latest(&mut c).unwrap();
    c
}

fn put(c: &Connection, k: &str, v: &str) { messaging::put_setting(c, k, v).unwrap(); }

#[test]
fn the_overview_counts_each_channel_on_its_own() {
    let c = fresh();
    let mail = |id: &str, status: &str, day: &str| c.execute(
        "INSERT INTO email_queue (id, \"to\", subject, body, status, created_at, updated_at, device_id) VALUES (?1, 'a@b.tz', 'Hello', 'x', ?2, ?3, ?3, 'local')", [id, status, day]).unwrap();
    mail("1", "sent", "2026-12-25T08:00:00Z");
    mail("2", "sent", "2026-12-12T08:00:00Z");
    mail("3", "sent", "2026-10-01T08:00:00Z");
    mail("4", "failed", "2026-12-25T09:00:00Z");
    mail("5", "queued", "2026-12-25T10:00:00Z");
    c.execute("INSERT INTO messages (id, channel, recipient, body, status, created_at, updated_at) VALUES ('s', 'sms', '255712000111', 'Habari', 'submitted', '2026-12-24T08:00:00Z', '2026-12-24T08:00:00Z')", []).unwrap();

    let o = hub::overview(&c, NaiveDate::from_ymd_opt(2026, 12, 25).unwrap()).unwrap();
    assert_eq!((o.email.sent_30, o.email.sent_total, o.email.waiting, o.email.attention), (2, 3, 1, 1));
    assert_eq!(o.email.days.len(), 14);
    assert_eq!((o.email.days[0], o.email.days[13]), (1, 1));
    assert_eq!(o.email.recent[0].status, "queued");
    assert_eq!((o.sms.sent_30, o.sms.days[12], o.sms.recent.len()), (1, 1, 1));
}

#[test]
fn template_files_are_previewed_then_saved() {
    let mut c = fresh();
    let txt = "Name: Office closure\nSubject: Closed on {{start_date}}\n\nHabari {{employee_name}},\nThe office is closed: see you Monday.\n---\nName: Broken\n\nno subject here\n";
    let found = hub::read_templates(&c, txt, "notices.txt", false).unwrap();
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].name, "Office closure");
    assert!(found[0].body.starts_with("Habari") && found[0].body.ends_with("see you Monday."));
    assert!(found[0].problem.is_none() && !found[0].replaces);
    assert!(found[1].problem.is_some());
    // one bad template stops the whole save
    assert!(hub::save_templates(&mut c, found.clone(), false).is_err());
    assert_eq!(hub::save_templates(&mut c, found[..1].to_vec(), false).unwrap(), 1);

    // the same name again replaces instead of duplicating
    let json = r#"{"templates":[{"name":"office closure","subject":"New","message":"Updated"}]}"#;
    let again = hub::read_templates(&c, json, "t.json", false).unwrap();
    assert!(again[0].replaces);
    hub::save_templates(&mut c, again, false).unwrap();
    let rows: Vec<String> = c.prepare("SELECT body_text FROM email_templates").unwrap().query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
    assert_eq!(rows, ["Updated"]);

    // SMS needs no subject, and lives beside an email template of the same name
    let sms = hub::read_templates(&c, "See you Monday.", "Office closure.txt", true).unwrap();
    assert_eq!((sms[0].name.as_str(), sms[0].problem.clone(), sms[0].replaces), ("Office closure", None, false));
    hub::save_templates(&mut c, sms, true).unwrap();
    assert!(hub::read_templates(&c, "{not json", "x.json", false).is_err());
    assert!(hub::read_templates(&c, "", "x.txt", false).is_err());
}

#[test]
fn own_templates_can_be_removed_but_built_in_ones_cannot() {
    let mut c = fresh();
    messaging::ensure_sms_templates(&c).unwrap();
    hub::save_templates(&mut c, vec![hub::Incoming { name: "Mine".into(), subject: "s".into(), body: "b".into(), replaces: false, problem: None }], false).unwrap();
    let id = |name: &str| c.query_row("SELECT id FROM email_templates WHERE name = ?1", [name], |r| r.get::<_, String>(0)).unwrap();
    assert!(hub::delete_template(&c, &id("SMS: Leave Approved")).is_err());
    let mine = id("Mine");
    hub::delete_template(&c, &mine).unwrap();
    assert!(hub::read_templates(&c, "Name: Mine\nSubject: s\n\nb", "x.txt", false).unwrap()[0].problem.is_none());
    assert!(!hub::read_templates(&c, "Name: Mine\nSubject: s\n\nb", "x.txt", false).unwrap()[0].replaces);
}

/// Answers just enough IMAP for one listing and one read, and records what was asked.
fn fake_imap() -> (u16, std::thread::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let handle = std::thread::spawn(move || {
        let mut asked = vec![];
        for _ in 0..2 {
            let (mut out, _) = listener.accept().unwrap();
            let mut input = BufReader::new(out.try_clone().unwrap());
            write!(out, "* OK ready\r\n").unwrap();
            loop {
                let mut line = String::new();
                if input.read_line(&mut line).unwrap() == 0 { break; }
                asked.push(line.trim().to_string());
                let tag = line.split(' ').next().unwrap().to_string();
                let header = "From: Someone <Amina@Example.tz>\r\nSubject: Leave in March\r\nDate: Thu, 24 Dec 2026 10:00:00 +0300\r\n\r\n";
                let whole = format!("{header}Naomba likizo.\r\n");
                let part = if line.contains("BODY.PEEK[HEADER]") { Some(("BODY[HEADER]", header.to_string())) } else if line.contains("BODY.PEEK[]") { Some(("BODY[]<0>", whole)) } else { None };
                if line.contains("EXAMINE") { write!(out, "* 1 EXISTS\r\n").unwrap(); }
                if let Some((name, text)) = part { write!(out, "* 1 FETCH (UID 7 FLAGS () {name} {{{}}}\r\n{text})\r\n", text.len()).unwrap(); }
                write!(out, "{tag} OK done\r\n").unwrap();
                if line.contains("LOGOUT") { break; }
            }
        }
        asked
    });
    (port, handle)
}

#[test]
fn the_inbox_is_read_without_marking_anything_and_knows_employees() {
    let c = fresh();
    c.execute("INSERT INTO employees (id, employee_id, full_name, email, status, created_at, updated_at, device_id) VALUES ('e', 'E1', 'Amina Hassan', 'amina@example.tz', 'Active', 'x', 'x', 'local')", []).unwrap();
    assert!(inbox::config(&c).is_err());
    let (port, server) = fake_imap();
    let cfg = inbox::InboxConfig { host: "127.0.0.1".into(), port, user: "hr@example.tz".into(), pass: "app pass".into() };

    let mut list = inbox::list(&cfg).unwrap();
    inbox::match_senders(&c, &mut list).unwrap();
    inbox::track_leave_mail(&c, &mut list).unwrap();
    assert!(list.iter().all(|m| m.leave == m.state.is_some()));
    assert!(list.iter().any(|m| m.leave), "{:?}", list.iter().map(|m| &m.subject).collect::<Vec<_>>());
    assert_eq!(list.len(), 1);
    assert_eq!((list[0].uid, list[0].subject.as_str(), list[0].unread), (7, "Leave in March", true));
    assert_eq!((list[0].from_name.as_str(), list[0].employee_id.as_deref()), ("Amina Hassan", Some("e")));

    let full = inbox::read(&cfg, 7).unwrap();
    assert_eq!(full.text.trim(), "Naomba likizo.");

    let asked = server.join().unwrap().join("\n");
    // read-only: EXAMINE rather than SELECT, and PEEK so nothing becomes "read"
    assert!(asked.contains("EXAMINE") && !asked.contains("SELECT") && asked.contains("BODY.PEEK"));
}

#[test]
fn the_reading_server_follows_the_sending_server() {
    let c = fresh();
    assert_eq!(inbox::inbox_host("smtp.gmail.com"), "imap.gmail.com");
    assert_eq!(inbox::inbox_host("smtp.office365.com"), "outlook.office365.com");
    assert_eq!(inbox::inbox_host("mail.company.co.tz"), "mail.company.co.tz");
    for (k, v) in [("smtp_host", "smtp.gmail.com"), ("smtp_user", "hr@x.tz"), ("smtp_pass", "p")] { put(&c, k, v); }
    assert_eq!(inbox::config(&c).unwrap().host, "imap.gmail.com");
    put(&c, "imap_host", "imap.other.tz");
    assert_eq!((inbox::config(&c).unwrap().host.as_str(), inbox::config(&c).unwrap().port), ("imap.other.tz", 993));
}

#[test]
fn online_means_something_answers() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let open = listener.local_addr().unwrap();
    let closed: SocketAddr = "127.0.0.1:1".parse().unwrap();
    assert!(hub::online(&[closed, open], Duration::from_secs(1)));
    assert!(!hub::online(&[closed], Duration::from_secs(1)));
}

#[test]
fn activity_is_only_the_signed_in_persons() {
    let c = fresh();
    c.execute("INSERT INTO users (id, email, password_hash, full_name, role, created_at, updated_at, device_id) VALUES ('me', 'a@b.tz', 'x', 'A', 'HR Admin', '2026-01-05', 'x', 'local')", []).unwrap();
    for (i, (user, action)) in [("me", "REGISTER_APPLICATION"), ("me", "DECISION_Approved"), ("me", "COMPOSE_MESSAGE"), ("system", "REGISTER_APPLICATION")].iter().enumerate() {
        c.execute("INSERT INTO audit_log (id, user_id, action, entity, entity_id, details, created_at, updated_at, device_id) VALUES (?1, ?2, ?3, 'x', 'x', 'd', ?1, ?1, 'local')", [&i.to_string(), *user, *action]).unwrap();
    }
    let a = hub::activity(&c, "me").unwrap();
    assert_eq!((a.leave_registered, a.changes_to_leave, a.messages_written, a.recent.len()), (1, 1, 1, 3));
    assert_eq!(a.member_since, "2026-01-05");
}
