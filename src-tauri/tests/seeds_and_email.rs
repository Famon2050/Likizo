use likizo_lib::*;
use likizo_lib::applications::*;
use rusqlite::Connection;

fn fresh() -> Connection {
    let mut c = Connection::open_in_memory().unwrap();
    db::migrations::get_migrations().to_latest(&mut c).unwrap();
    c
}
fn emp(name: &str, id: &str, email: &str) -> ImportEmployeeRow {
    ImportEmployeeRow { full_name: name.into(), employee_id: id.into(), department: "".into(), designation: "".into(), location: "".into(), gender: "".into(),
        terms_of_employment: "".into(), joining_date: "".into(), email: email.into(), opening_balance: 20.0, leave_history: vec![] , phone: String::new(), extra: Default::default()}
}

#[test]
fn seeds_are_complete_and_idempotent() {
    let mut c = fresh();
    assert_eq!(seed::seed_locations(&mut c).unwrap(), seed::SeedResult { added: 31, existing: 0 });
    assert_eq!(seed::seed_locations(&mut c).unwrap(), seed::SeedResult { added: 0, existing: 31 });
    assert_eq!(seed::seed_leave_types(&mut c).unwrap().added, 8);
    assert_eq!(seed::seed_leave_types(&mut c).unwrap().added, 0);
    assert_eq!(seed::seed_holidays_for(&mut c, &[2026]).unwrap().added, 17);
    assert_eq!(seed::seed_holidays_for(&mut c, &[2026]).unwrap().added, 0);
    assert_eq!(email::seed_email_templates(&mut c).unwrap().added, 15);
    assert_eq!(email::seed_email_templates(&mut c).unwrap().added, 0);
    assert_eq!(catalog::get_locations(&c).unwrap().len(), 31);
    // annual entitlement follows the setting
    let n: f64 = c.query_row("SELECT entitlement FROM leave_types WHERE name='Annual'", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 28.0);
    // holidays are real dates and all distinct
    let d: i64 = c.query_row("SELECT COUNT(DISTINCT date) FROM holidays", [], |r| r.get(0)).unwrap();
    assert_eq!(d, 17);
}

#[test]
fn rendering() {
    let v = vec![("employee_name", "A <b>&</b>".to_string()), ("reference", "LV-1".to_string())];
    assert_eq!(email::render("Hi {{ employee_name }} {{reference}} {{missing}}!", &v, false), "Hi A <b>&</b> LV-1 !");
    let html = email::render_body("Habari {{employee_name}},\nline2", &v);
    assert!(html.contains("A &lt;b&gt;&amp;&lt;/b&gt;") && html.contains("<br>"), "{html}");
    assert!(email::render_body("<p>Hi {{employee_name}}</p>", &v).contains("<p>Hi A &lt;b&gt;"));
    assert_eq!(email::strip_tags("<div>a<br>b &amp; c</div>"), "a\nb & c");
    assert!(email::is_plausible_email("a@b.co") && !email::is_plausible_email("a@b") && !email::is_plausible_email("a b@c.co"));
}

#[test]
fn leave_emails_use_templates_and_recipients() {
    let mut c = fresh();
    seed::seed_leave_types(&mut c).unwrap();
    bulk_import_employees(&mut c, vec![emp("Amina Hassan", "E1", "amina@example.org"), emp("Juma Ally", "E2", "")]).unwrap();
    let emps = catalog::get_employees(&c).unwrap();
    let lt = catalog::get_leave_types(&c).unwrap().into_iter().find(|l| l.name == "Annual").unwrap().id;
    let reg = |c: &mut Connection, id: &str, s: &str, e: &str, r: &str| register_application(c, NewApplication { employee_id: id.into(), leave_type_id: lt.clone(), start_date: s.into(), end_date: e.into(), reporting_date: r.into(), days_deducted: 0.0 }).unwrap();
    let amina = emps.iter().find(|e| e.employee_id == "E1").unwrap().id.clone();
    let juma = emps.iter().find(|e| e.employee_id == "E2").unwrap().id.clone();
    reg(&mut c, &amina, "2026-12-07", "2026-12-08", "2026-12-09");
    reg(&mut c, &juma, "2026-12-07", "2026-12-08", "2026-12-09");

    let q = email::get_email_queue(&c).unwrap();
    assert_eq!(q.len(), 2);
    let ok = q.iter().find(|m| m.to_address == "amina@example.org").unwrap();
    assert_eq!(ok.status, "queued");
    assert!(ok.subject.starts_with("Leave application received: LV-"), "{}", ok.subject);
    assert!(ok.body.contains("Hello Amina Hassan") && ok.body.contains("7 Dec 2026 to 8 Dec 2026"), "{}", ok.body);
    let skipped = q.iter().find(|m| m.to_address == email::NO_RECIPIENT).unwrap();
    assert_eq!(skipped.status, "skipped");
    assert!(skipped.error.as_deref().unwrap().contains("no valid email"));
    assert!(q.iter().all(|m| !m.to_address.contains("example.com")));

    // decision mail + idempotency
    let app_id = get_applications(&c).unwrap().into_iter().find(|a| a.employee_name == "Amina Hassan").unwrap().id;
    process_decision(&mut c, DecisionRequest { id: app_id.clone(), decision: "Rejected".into(), reason: Some("Peak season".into()) }).unwrap();
    let q = email::get_email_queue(&c).unwrap();
    let rej = q.iter().find(|m| m.subject.starts_with("Leave request not approved")).unwrap();
    assert!(rej.body.contains("Peak season"));
    assert!(process_decision(&mut c, DecisionRequest { id: app_id, decision: "Approved".into(), reason: None }).is_err());
    assert_eq!(email::get_email_queue(&c).unwrap().len(), 3);
}

#[test]
fn smtp_config_delivery_and_settings() {
    let mut c = fresh();
    assert!(email::load_smtp_config(&c).err().unwrap().contains("not configured"));
    // port validation + masking
    assert!(save_settings(&mut c, vec![SettingUpdate { key: "smtp_port".into(), value: "abc".into() }]).is_err());
    let s = |k: &str, v: &str| SettingUpdate { key: k.into(), value: v.into() };
    save_settings(&mut c, vec![s("smtp_host", "127.0.0.1"), s("smtp_port", "1"), s("smtp_user", "hr@example.org"), s("smtp_pass", "secret"), s("smtp_encryption", "none"), s("org_name", "PRSL")]).unwrap();
    let shown = get_settings(&c).unwrap();
    assert_eq!(shown.iter().find(|x| x.key == "smtp_pass").unwrap().value, "********");
    save_settings(&mut c, vec![s("smtp_pass", "********")]).unwrap(); // masked value must not overwrite
    let raw: String = c.query_row("SELECT value FROM settings WHERE key='smtp_pass'", [], |r| r.get(0)).unwrap();
    assert_eq!(raw, "secret");
    let cfg = email::load_smtp_config(&c).unwrap();
    assert_eq!((cfg.port, cfg.encryption.as_str(), cfg.from_email.as_str(), cfg.from_name.as_str()), (1, "none", "hr@example.org", "PRSL"));

    // delivery to a closed port: no panic, message ends up 'failed' with a reason, and can be retried
    email::enqueue_template(&c, "Password Reset", Some("x@y.org"), &[("employee_name", "X".into())], None).unwrap();
    let queued = email::take_queued(&c).unwrap();
    assert_eq!(queued.len(), 1);
    assert!(email::take_queued(&c).unwrap().is_empty(), "already marked sending");
    let res = email::deliver(&cfg, queued);
    let sum = email::record_results(&c, &res).unwrap();
    assert_eq!((sum.sent, sum.failed), (0, 1));
    let q = email::get_email_queue(&c).unwrap();
    assert_eq!(q[0].status, "failed");
    assert!(q[0].error.is_some());
    assert_eq!(email::retry_failed(&c).unwrap(), 1);
    assert!(email::send_test(&cfg, "not-an-email").is_err());
    assert!(email::test_connection(&cfg).is_err());
}

#[test]
fn employee_email_roundtrip() {
    let mut c = fresh();
    bulk_import_employees(&mut c, vec![emp("Amina Hassan", "E1", "not valid")]).unwrap();
    let id = catalog::get_employees(&c).unwrap()[0].id.clone();
    assert_eq!(get_employee_profile(&c, &id).unwrap().email, None); // invalid import value ignored
    set_employee_email(&c, &id, "amina@x.org").unwrap();
    assert_eq!(get_employee_profile(&c, &id).unwrap().email.as_deref(), Some("amina@x.org"));
    assert!(set_employee_email(&c, &id, "bad").is_err());
    set_employee_email(&c, &id, "").unwrap();
    assert_eq!(get_employee_profile(&c, &id).unwrap().email, None);
}
