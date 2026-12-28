//! Milestone 13: profile summaries, reports by email, and looking at a file before keeping it.
use likizo_lib::{db, documents, reports, share};
use rusqlite::Connection;

fn fresh() -> Connection {
    let mut c = Connection::open_in_memory().unwrap();
    db::migrations::get_migrations().to_latest(&mut c).unwrap();
    c.execute_batch(
        "INSERT INTO employees (id,employee_id,full_name,status,email,department,extra,created_at,updated_at,device_id) VALUES ('p','E1','Amina (HR) / Juma','Active','amina@example.com','Finance','{\"Next of kin\":\"Asha\"}','x','x','local');
         INSERT INTO leave_types (id,name,created_at,updated_at,device_id) VALUES ('l','Annual','x','x','local');",
    ).unwrap();
    for n in 0..90 {
        c.execute("INSERT INTO applications (id,reference,employee_id,leave_type_id,start_date,end_date,days_deducted,status,created_at,updated_at,device_id) VALUES (?1, ?1, 'p','l','2026-03-02','2026-03-04',3,'Approved','x','x','local')", [format!("LV-2026-{n:06}")]).unwrap();
    }
    c
}

#[test]
fn a_profile_summary_holds_the_person_and_all_their_leave() {
    let c = fresh();
    let a = share::profile_summary(&c, "p", None).unwrap();
    assert!(a.bytes.starts_with(b"%PDF") && a.bytes.ends_with(b"%%EOF\n"));
    assert!(a.name.starts_with("leave-summary-Amina-HR-Juma-") && a.name.ends_with(".pdf"), "{}", a.name);
    let text = String::from_utf8_lossy(&a.bytes);
    assert!(text.contains("Next of kin") && text.contains("LV-2026-000089"), "extra details and the last record");
    assert!(text.contains("Page 2 of"), "ninety records need more than one page");
    assert!(share::profile_summary(&c, "nobody", None).is_err());
}

#[test]
fn a_report_can_be_built_in_memory() {
    let c = fresh();
    let filter = reports::Filter::default();
    assert!(share::report(&c, "history", None, &filter, "pdf", None).unwrap().bytes.starts_with(b"%PDF"));
    assert!(share::report(&c, "history", None, &filter, "xlsx", None).unwrap().bytes.starts_with(b"PK"));
    assert!(share::report(&c, "history", None, &filter, "exe", None).is_err());
}

#[test]
fn only_addresses_are_accepted_and_what_was_sent_is_remembered() {
    let c = fresh();
    let list = share::recipients(&[" boss@example.com ".into(), "BOSS@example.com".into(), String::new()]).unwrap();
    assert_eq!(list, vec!["boss@example.com"]);
    for bad in ["not-an-address", "a@b.com, c@d.com"] {
        assert!(share::recipients(&[bad.to_string()]).is_err(), "{bad}");
    }
    assert!(share::recipients(&[]).is_err());
    assert!(share::recipients(&(0..21).map(|n| format!("p{n}@example.com")).collect::<Vec<_>>()).is_err());

    share::record_sent(&c, "amina@example.com", "Your summary", "Hello <b>", "a.pdf", Some("p")).unwrap();
    share::remember(&c, &list).unwrap();
    let contacts = share::contacts(&c).unwrap();
    assert_eq!(contacts[0].email, "boss@example.com");
    assert!(contacts.iter().any(|x| x.email == "amina@example.com"));
    let history = likizo_lib::people::messages(&c, "p").unwrap();
    assert_eq!((history[0].text.as_str(), history[0].status.as_str()), ("Your summary", "sent"));
    let body: String = c.query_row("SELECT body FROM email_queue", [], |r| r.get(0)).unwrap();
    assert!(body.contains("&lt;b&gt;"), "typed text is not treated as markup");
}

#[test]
fn a_saved_document_can_be_read_back_to_look_at() {
    let c = fresh();
    let id = documents::add(&c, &documents::NewDocument { employee_id: "p", application_id: None, name: "note.pdf", kind: "Doctor's note", note: "", source: "Upload", data: b"%PDF-1" }).unwrap();
    assert_eq!(documents::content(&c, &id).unwrap(), ("note.pdf".to_string(), b"%PDF-1".to_vec()));
    assert!(documents::content(&c, "gone").is_err());
}
