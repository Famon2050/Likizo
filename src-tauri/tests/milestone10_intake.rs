//! Milestone 10: leave mail, logging it, closing it on registration and the intake history.
use likizo_lib::{applications::*, db, intake, people};
use rusqlite::Connection;

fn fresh() -> Connection {
    let mut c = Connection::open_in_memory().unwrap();
    c.pragma_update(None, "foreign_keys", "ON").unwrap();
    db::migrations::get_migrations().to_latest(&mut c).unwrap();
    c.execute_batch(
        "INSERT INTO employees (id,employee_id,full_name,status,created_at,updated_at,device_id) VALUES ('p','E1','Amina Hassan','Active','x','x','local');
         INSERT INTO leave_types (id,name,created_at,updated_at,device_id) VALUES ('unpaid','Unpaid','x','x','local');",
    ).unwrap();
    c
}

fn request(key: Option<&str>) -> NewIntake {
    NewIntake { first_name: "Amina".into(), middle_name: None, last_name: "Hassan".into(), employee_id: Some("E1".into()), location_id: None,
        designation: None, leave_type_id: Some("unpaid".into()), reason: Some("Family".into()), expected_days: Some(2.0), received_via: "Email".into(),
        start_date: None, end_date: None, message_key: key.map(Into::into) }
}

fn seen<'a>(key: &'a str, quoted: Option<&'a str>) -> intake::SeenMail<'a> {
    intake::SeenMail { key, employee_id: Some("p"), from_address: "amina@example.tz", from_name: "Amina", subject: "Leave request", received_at: "2026-12-20T08:00:00+03:00", quoted }
}

#[test]
fn only_leave_mail_is_picked_out() {
    for (subject, body) in [("Annual leave", ""), ("Hello", "Naomba ruhusa ya siku mbili"), ("Re: LV-2026-000004", "ok"), ("Unwell", "I am sick today")] {
        assert!(intake::is_leave_mail(subject, body), "{subject} {body}");
    }
    for (subject, body) in [("December payroll", "Figures attached"), ("New sleeves", "The believers club"), ("Quote", "LV-12 cable")] {
        assert!(!intake::is_leave_mail(subject, body), "{subject} {body}");
    }
    assert_eq!(intake::quoted_reference("about lv-2026-000012, thanks").as_deref(), Some("LV-2026-000012"));
}

#[test]
fn a_mail_goes_from_new_to_registered_and_shows_on_the_profile() {
    let mut c = fresh();
    assert_eq!(intake::see_mail(&c, &seen("m1", None)).unwrap().status, "new");
    log_intake(&c, request(Some("m1"))).unwrap();
    assert_eq!(intake::see_mail(&c, &seen("m1", None)).unwrap().status, "logged");
    assert!(log_intake(&c, request(Some("m1"))).is_err(), "a message is logged once");
    assert_eq!(get_intake_items(&c).unwrap().len(), 1);

    // the employee had no address: the sender's is kept, so the acknowledgement can go
    let item = get_intake_items(&c).unwrap()[0].id.clone();
    let reference = register_application_from(&mut c, NewApplication { employee_id: "p".into(), leave_type_id: "unpaid".into(), start_date: "2027-03-01".into(), end_date: "2027-03-02".into(), reporting_date: "2027-03-03".into(), days_deducted: 0.0 }, Some(&item)).unwrap();
    let (to, subject): (String, String) = c.query_row("SELECT \"to\", subject FROM email_queue", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    assert_eq!(to, "amina@example.tz");
    assert!(subject.contains(&reference), "{subject}");

    let state = intake::see_mail(&c, &seen("m1", None)).unwrap();
    assert_eq!((state.status.as_str(), state.reference.as_deref()), ("registered", Some(reference.as_str())));
    assert!(get_intake_items(&c).unwrap().is_empty());
    assert_eq!(intake::history(&c).unwrap()[0].reference.as_deref(), Some(reference.as_str()));

    // a later message quoting the number is a follow-up until someone marks it handled
    assert_eq!(intake::see_mail(&c, &seen("m2", Some(&reference))).unwrap().status, "follow_up");
    intake::mark_handled(&c, "m2", true).unwrap();
    assert_eq!(intake::see_mail(&c, &seen("m2", Some(&reference))).unwrap().status, "handled");

    let history = people::messages(&c, "p").unwrap();
    assert_eq!(history.iter().filter(|m| m.status == "received").count(), 2);
    assert!(history.iter().any(|m| m.status != "received" && m.text.contains(&reference)));
}

#[test]
fn registering_without_the_inbox_still_clears_it_and_clearing_can_be_undone() {
    let mut c = fresh();
    log_intake(&c, request(None)).unwrap();
    register_application_from(&mut c, NewApplication { employee_id: "p".into(), leave_type_id: "unpaid".into(), start_date: "2027-03-01".into(), end_date: "2027-03-02".into(), reporting_date: "2027-03-03".into(), days_deducted: 0.0 }, None).unwrap();
    assert!(get_intake_items(&c).unwrap().is_empty());

    log_intake(&c, request(None)).unwrap();
    assert_eq!(intake::clear(&c).unwrap(), 1);
    let id = intake::history(&c).unwrap().into_iter().find(|p| p.status == "Dismissed").unwrap().id;
    intake::restore(&c, &id).unwrap();
    assert_eq!(get_intake_items(&c).unwrap().len(), 1);
}

#[test]
fn upgrading_ticks_off_requests_that_were_already_registered() {
    let mut c = Connection::open_in_memory().unwrap();
    db::migrations::get_migrations().to_version(&mut c, 8).unwrap();
    c.execute_batch(
        "INSERT INTO employees (id,employee_id,full_name,created_at,updated_at,device_id) VALUES ('p','E1','Amina','x','x','local');
         INSERT INTO leave_types (id,name,created_at,updated_at,device_id) VALUES ('l','Annual','x','x','local');
         INSERT INTO intake_items (id,employee_id,leave_type_id,status,created_at,updated_at,device_id) VALUES ('done','E1','l','Received','2026-01-01','x','local'), ('waiting','E2','l','Received','2026-01-01','x','local');
         INSERT INTO applications (id,reference,employee_id,leave_type_id,status,created_at,updated_at,device_id) VALUES ('a','LV-2026-000001','p','l','Approved','2026-01-02','x','local');",
    ).unwrap();
    db::migrations::get_migrations().to_latest(&mut c).unwrap();
    let status = |id: &str| -> String { c.query_row("SELECT status FROM intake_items WHERE id = ?1", [id], |r| r.get(0)).unwrap() };
    assert_eq!((status("done"), status("waiting")), ("Registered".into(), "Received".into()));
}
