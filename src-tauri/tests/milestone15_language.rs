//! Each employee is written to in their own language; English unless chosen otherwise.
use likizo_lib::{email, language, messaging};
use rusqlite::{params, Connection};

fn db() -> Connection {
    let mut conn = Connection::open_in_memory().unwrap();
    likizo_lib::db::migrations::get_migrations().to_latest(&mut conn).unwrap();
    email::seed_email_templates(&mut conn).unwrap();
    conn.execute("INSERT INTO employees (id, employee_id, full_name, status, email, created_at, updated_at, device_id) VALUES ('e1', 'N-1', 'Asha Juma', 'Active', 'asha@example.com', 'x', 'x', 'local')", []).unwrap();
    conn
}

#[test]
fn english_is_the_default_and_greets_in_english() {
    let conn = db();
    assert_eq!(language::of(&conn, "e1"), "en");
    let (_, body) = email::template_text(&conn, "Leave Approved", "en").unwrap();
    assert!(body.starts_with("Hello {{employee_name}},"), "{body}");
    assert!(messaging::sms_text(&conn, "Leave Approved", "en").unwrap().starts_with("Hello "));
}

#[test]
fn a_chosen_language_changes_the_wording_and_only_listed_ones_are_accepted() {
    let conn = db();
    language::set(&conn, "e1", "fr").unwrap();
    assert!(language::set(&conn, "e1", "xx").is_err());
    let sample = language::sample(&conn, "e1").unwrap();
    assert!(sample.subject.starts_with("Congé approuvé"), "{}", sample.subject);
    assert!(sample.email.contains("Bonjour Asha Juma") && sample.sms.starts_with("Bonjour"));
    assert!(!sample.email.contains("{{") && !sample.sms.contains("{{"));
}

#[test]
fn the_officers_own_wording_wins_for_that_language() {
    let conn = db();
    conn.execute("INSERT INTO email_templates (id, name, subject, body_text, active, created_at, updated_at, device_id) VALUES ('t', 'Leave Approved [sw]', 'Sawa', ?1, 1, 'x', 'x', 'local')", params!["Mambo {{employee_name}}"]).unwrap();
    assert_eq!(email::template_text(&conn, "Leave Approved", "sw").unwrap().1, "Mambo {{employee_name}}");
    assert!(email::template_text(&conn, "Leave Approved", "de").unwrap().1.starts_with("Guten Tag"));
}

#[test]
fn every_automatic_message_exists_in_every_language_with_the_same_details() {
    let fields = |s: &str| { let mut f: Vec<&str> = s.split("{{").skip(1).filter_map(|p| p.split("}}").next()).collect(); f.sort(); f.dedup(); f.join(",") };
    let gsm = "éèàùìòÇØøÅåÄÖÑÜäöñüß{}";
    for (code, _) in language::LANGUAGES.iter().filter(|(c, _)| *c != "en") {
        for name in ["Receipt Acknowledgment", "Leave Approved", "Leave Rejected", "Leave Cancelled", "Return Reminder"] {
            assert!(language::email(code, name).is_some(), "{code} {name}");
        }
        for (name, english) in messaging::SMS_TEMPLATES {
            let text = language::sms(code, name).unwrap();
            assert_eq!(fields(text), fields(english), "{code} {name}");
            assert!(text.chars().all(|c| c.is_ascii() || gsm.contains(c)), "{code} {name} would cost double");
        }
    }
    assert_eq!(language::date("es", "2027-03-01"), "1 de marzo de 2027");
    assert_eq!(language::leave_type("sw", "Annual Leave"), "Likizo ya mwaka");
    assert_eq!(language::leave_type("fr", "Harvest days"), "Harvest days");
}
