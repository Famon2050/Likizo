use likizo_lib::{approvals::*, applications, db, documents, seed};
use rusqlite::{params, Connection};

fn setup_db() -> (Connection, String) {
    let mut c = Connection::open_in_memory().unwrap();
    db::migrations::get_migrations().to_latest(&mut c).unwrap();
    seed::seed_leave_types(&mut c).unwrap();
    let annual: String = c.query_row("SELECT id FROM leave_types WHERE name LIKE 'Annual%'", [], |r| r.get(0)).unwrap();
    let t = "datetime('now')";
    c.execute_batch(&format!(
        "INSERT INTO employees (id, employee_id, full_name, department, designation, status, created_at, updated_at, device_id) VALUES ('e1', 'A1', 'Amina Juma', 'Finance', 'Clerk', 'Active', {t}, {t}, 'local');
         INSERT INTO ledger_entries (id, employee_id, leave_type_id, amount, reason, transaction_date, created_at, updated_at, device_id) VALUES ('g1', 'e1', '{annual}', 20, 'Opening', {t}, {t}, {t}, 'local');"
    )).unwrap();
    (c, annual)
}

fn register(c: &mut Connection, annual: &str, from: i64) -> String {
    let day = |n: i64| (chrono::Local::now().date_naive() + chrono::Duration::days(n)).to_string();
    let end = day(from + 3);
    let reporting_date = applications::suggest_reporting_date(c, "e1", &end).unwrap();
    let reference = applications::register_application_from(c, applications::NewApplication { employee_id: "e1".into(), leave_type_id: annual.into(), start_date: day(from), end_date: end, reporting_date, days_deducted: 0.0 }, None).unwrap();
    c.query_row("SELECT id FROM applications WHERE reference = ?1", params![reference], |r| r.get(0)).unwrap()
}

fn remote(id: &str, status: &str) -> Remote {
    let answer = Answer { step: 0, name: "Grace".into(), role: "Head".into(), decision: status.into(), note: "Fine".into(), at: "2027-01-02T08:00:00Z".into(), device: "Phone".into(), sent_to: "grace@acme.test".into() };
    Remote { r#ref: id.into(), status: status.into(), step: 0, steps: 1, waiting_on: "Grace".into(), expired: false, answers: if status == "open" { vec![] } else { vec![answer] } }
}

fn status(c: &Connection, id: &str) -> String { c.query_row("SELECT status FROM applications WHERE id = ?1", params![id], |r| r.get(0)).unwrap() }

#[test]
fn an_answer_is_recorded_once_with_proof_and_never_overturns_the_desk() {
    let (mut c, annual) = setup_db();
    let approver = Approver { id: String::new(), name: "Grace".into(), role: "Head".into(), email: "Grace@Acme.test".into(), phone: String::new() };
    save_setup(&c, Setup { people: vec![approver], routes: Default::default() }).unwrap();
    let mut s = setup(&c);
    s.routes.insert(String::new(), vec![s.people[0].id.clone()]);
    // a department route wins over the one for everyone
    s.people.push(Approver { id: "head".into(), name: "Neema".into(), role: String::new(), email: "neema@acme.test".into(), phone: String::new() });
    s.routes.insert("Finance".into(), vec!["head".into()]);
    save_setup(&c, s).unwrap();

    let first = register(&mut c, &annual, 20);
    let second = register(&mut c, &annual, 40);
    assert_eq!(chain(&c, &first)[0].name, "Neema");
    let mut s = setup(&c);
    s.routes.remove("Finance");
    save_setup(&c, s).unwrap();
    assert_eq!(chain(&c, &first)[0].email, "grace@acme.test");
    let shown = card(&c, &first, "Cover arranged").unwrap();
    assert_eq!((shown["employee"].as_str().unwrap(), shown["balance"].as_f64().unwrap()), ("Amina Juma", 20.0));
    assert_eq!((shown["department"].as_str(), shown["job"].as_str()), (Some("Finance"), Some("Clerk")));

    let mut all = tracks(&c);
    for id in [&first, &second] { all.insert(id.clone(), Track { status: "open".into(), basis: basis(&c, id), ..Track::default() }); }
    save_tracks(&c, &all).unwrap();

    let (decided, stale) = apply(&mut c, &[remote(&first, "approved"), remote(&second, "open")]).unwrap();
    assert_eq!((decided, stale.len(), status(&c, &first)), (vec![first.clone()], 0, "Approved".to_string()));
    assert_eq!(documents::list(&c, "e1").unwrap().len(), 1);
    assert_eq!(apply(&mut c, &[remote(&first, "rejected")]).unwrap().0.len(), 0, "a settled request is left alone");
    assert!(card(&c, &first, "").is_err(), "decided leave cannot be sent again");

    // decided at the desk while it was out: the link is withdrawn
    applications::process_decision(&mut c, applications::DecisionRequest { id: second.clone(), decision: "Rejected".into(), reason: None }).unwrap();
    let (_, stale) = apply(&mut c, &[remote(&second, "open")]).unwrap();
    assert_eq!(stale, vec![second.clone()]);
}

#[test]
fn an_answer_for_dates_that_have_since_changed_is_not_recorded() {
    let (mut c, annual) = setup_db();
    let (out, back) = (register(&mut c, &annual, 20), register(&mut c, &annual, 40));
    let mut all = tracks(&c);
    for id in [&out, &back] { all.insert(id.clone(), Track { status: "open".into(), basis: basis(&c, id), ..Track::default() }); }
    save_tracks(&c, &all).unwrap();
    c.execute("UPDATE applications SET days_deducted = days_deducted + 5", []).unwrap();

    let (decided, stale) = apply(&mut c, &[remote(&out, "open"), remote(&back, "approved")]).unwrap();
    assert_eq!((decided.len(), stale), (0, vec![out.clone()]), "the link still out is withdrawn");
    assert_eq!((status(&c, &out), status(&c, &back)), ("Registered".to_string(), "Registered".to_string()));
    assert!(tracks(&c)[&out].outcome.contains("changed"));
    assert!(tracks(&c)[&back].outcome.contains("changed"));
}

#[test]
fn an_answer_received_another_way_is_recorded_with_its_own_proof() {
    let (mut c, annual) = setup_db();
    let id = register(&mut c, &annual, 20);
    c.execute("INSERT INTO intake_items (id, application_id, reason, status, created_at, updated_at, device_id) VALUES ('i1', ?1, 'Family matter', 'Registered', datetime('now'), datetime('now'), 'local')", params![id]).unwrap();
    assert_eq!(card(&c, &id, "").unwrap()["reason"], "Family matter");

    assert!(record(&mut c, &id, "Approved", "Grace", "  ").is_err(), "how it reached her must be written down");
    assert!(record(&mut c, &id, "Pending", "Grace", "By phone").is_err());
    record(&mut c, &id, "Approved", "Grace", "Signed note").unwrap();
    assert_eq!(status(&c, &id), "Approved");
    assert_eq!(documents::list(&c, "e1").unwrap().len(), 1);
    assert!(tracks(&c)[&id].outcome.contains("recorded by you"));
    assert!(record(&mut c, &id, "Rejected", "Grace", "Again").is_err());
}
