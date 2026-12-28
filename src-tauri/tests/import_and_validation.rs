use likizo_lib::*;
use likizo_lib::applications::*;
use rusqlite::Connection;

fn fresh() -> Connection {
    let mut c = Connection::open_in_memory().unwrap();
    c.pragma_update(None, "foreign_keys", "ON").unwrap();
    db::migrations::get_migrations().to_latest(&mut c).unwrap();
    c
}
fn row(name: &str, id: &str, bal: f64, hist: Vec<ImportLeaveHistory>) -> ImportEmployeeRow {
    ImportEmployeeRow { full_name: name.into(), employee_id: id.into(), department: "Ops".into(), designation: "".into(), location: "Mbeya".into(),
        gender: "".into(), terms_of_employment: "".into(), joining_date: "".into(), email: "".into(), opening_balance: bal, leave_history: hist, phone: String::new(), extra: Default::default() }
}
fn h(s: &str, e: &str) -> ImportLeaveHistory { ImportLeaveHistory { start_date: s.into(), end_date: e.into(), reporting_date: "".into(), leave_type: "".into() } }

#[test]
fn import_is_robust() {
    let mut c = fresh();
    let rows = vec![
        row("Amina Hassan", "E1", 20.0, vec![h("2025-03-03", "2025-03-07"), h("2025-12-22", "2025-12-26")]),
        row("Duplicate Id", "E1", 5.0, vec![]),            // dup code -> skipped, not fatal
        row("Juma Ally", "", 12.5, vec![h("2025-06-02", "2025-06-02")]),
        row("juma ally", "", 1.0, vec![]),                  // dup name (no id) -> skipped
        row("No Hist 1", "", 1.0, vec![]), row("No Hist 2", "", 1.0, vec![]),
        row("Bad Dates", "E9", 0.0, vec![h("garbage", "2025-01-01"), h("2025-02-10", "2025-02-01")]),
    ];
    let s = bulk_import_employees(&mut c, rows).unwrap();
    assert_eq!((s.imported, s.skipped, s.history_imported), (5, 2, 3), "{:?}", s.skipped_details);
    // second import of same file: everything skipped, nothing crashes
    let again = bulk_import_employees(&mut c, vec![row("Amina Hassan", "E1", 1.0, vec![])]).unwrap();
    assert_eq!((again.imported, again.skipped), (0, 1));

    let emps = catalog::get_employees(&c).unwrap();
    let amina = emps.iter().find(|e| e.employee_id == "E1").unwrap();
    assert_eq!(amina.current_balance, 20.0);
    let p = get_employee_profile(&c, &amina.id).unwrap();
    assert_eq!(p.history.len(), 2);
    assert!(p.history.iter().all(|a| a.status == "Returned"));
    assert_eq!(p.history.iter().map(|a| a.days_deducted).sum::<f64>(), 10.0);
    assert_eq!(p.ledger.len(), 1);
    assert_eq!(p.balances.iter().find(|b| b.leave_type_name == "Annual").unwrap().balance, 20.0);
}

#[test]
fn validation_and_register() {
    let mut c = fresh();
    bulk_import_employees(&mut c, vec![row("Amina Hassan", "E1", 3.0, vec![])]).unwrap();
    let emp = catalog::get_employees(&c).unwrap()[0].id.clone();
    let lt = catalog::get_leave_types(&c).unwrap()[0].id.clone();
    c.execute("INSERT INTO holidays (id,name,date,created_at,updated_at,device_id) VALUES ('h1','Test','2026-12-09','x','x','local')", []).unwrap();

    let req = |s: &str, e: &str, r: &str| ValidationRequest { employee_id: emp.clone(), leave_type_id: lt.clone(), start_date: s.into(), end_date: e.into(), reporting_date: r.into(), exclude_application_id: None };
    // Mon 7 Dec -> Fri 11 Dec 2026, Wed 9 is a holiday => 4 days
    let p = validate_application(&c, req("2026-12-07", "2026-12-11", "2026-12-14")).unwrap();
    assert_eq!(p.days_deducted, 4.0);
    assert!(p.checks.iter().any(|k| k.status == "fail" && k.message.contains("Insufficient")), "balance is 3");
    // weekend only
    let p = validate_application(&c, req("2026-12-12", "2026-12-13", "2026-12-14")).unwrap();
    assert!(p.checks.iter().any(|k| k.status == "fail" && k.message.contains("no working days")));
    // garbage dates -> a fail check, not an Err
    let p = validate_application(&c, req("", "", "")).unwrap();
    assert_eq!(p.checks[0].status, "fail");
    // server refuses what the form would block, even if the browser lies about days
    let bad = register_application(&mut c, NewApplication { employee_id: emp.clone(), leave_type_id: lt.clone(), start_date: "2026-12-07".into(), end_date: "2026-12-11".into(), reporting_date: "2026-12-14".into(), days_deducted: 1.0 });
    assert!(bad.is_err());
    // valid 2-day request: server computes the days itself
    let r = register_application(&mut c, NewApplication { employee_id: emp.clone(), leave_type_id: lt.clone(), start_date: "2026-12-07".into(), end_date: "2026-12-08".into(), reporting_date: "2026-12-10".into(), days_deducted: 99.0 }).unwrap();
    assert!(r.ends_with("000001"));
    let d = get_application_detail(&c, &get_applications(&c).unwrap()[0].id).unwrap();
    assert_eq!(d.days_deducted, 2.0);
    // overlap + pending-aware balance now fail
    let p = validate_application(&c, req("2026-12-08", "2026-12-08", "2026-12-10")).unwrap();
    assert!(p.checks.iter().any(|k| k.status == "fail" && k.message.contains("Overlaps")));
    assert!(p.checks.iter().any(|k| k.message.contains("already pending")));
}

#[test]
fn history_is_added_to_people_already_on_file() {
    let mut c = fresh();
    let mut first = row("Amina Hassan", "E1", 12.0, vec![h("2025-03-03", "2025-03-07")]);
    first.phone = "0712 000 111".into();
    first.extra.insert("Blood group".into(), "O+".into());
    bulk_import_employees(&mut c, vec![first, row("Juma Ali", "", 5.0, vec![])]).unwrap();

    let s = bulk_import_employees(&mut c, vec![
        row("amina hassan", "E1", 99.0, vec![h("2025-03-03", "2025-03-07"), h("2024-08-05", "2024-08-09"), h("2099-01-05", "2099-01-09")]),
        row("Juma Ali", "", 0.0, vec![h("2024-05-06", "2024-05-08")]),
        row("Someone Else", "E1", 0.0, vec![h("2024-01-08", "2024-01-09")]),
    ]).unwrap();
    assert_eq!((s.imported, s.updated, s.history_imported, s.skipped), (0, 2, 2, 1), "{:?}", s.skipped_details);

    let people = catalog::get_employees(&c).unwrap();
    assert_eq!(people.len(), 2);
    let amina = people.iter().find(|e| e.employee_id == "E1").unwrap();
    assert_eq!((amina.current_balance, amina.phone.as_deref()), (12.0, Some("0712 000 111")));
    let p = get_employee_profile(&c, &amina.id).unwrap();
    assert_eq!(p.history.len(), 2, "the repeat and the future leave are left out");
    assert_eq!(p.extra.as_deref(), Some(r#"{"Blood group":"O+"}"#));

    let again = bulk_import_employees(&mut c, vec![row("Juma Ali", "", 0.0, vec![h("2024-05-06", "2024-05-08")])]).unwrap();
    assert_eq!((again.updated, again.history_imported, again.skipped), (0, 0, 1));
}

#[test]
fn suggested_reporting_date_skips_weekends_and_holidays() {
    let mut c = fresh();
    bulk_import_employees(&mut c, vec![row("Amina Hassan", "E1", 3.0, vec![])]).unwrap();
    let emp = catalog::get_employees(&c).unwrap()[0].id.clone();
    c.execute("INSERT INTO holidays (id,name,date,location_scope,created_at,updated_at,device_id) VALUES ('h1','New Year','2027-01-01','National','x','x','local'), ('h2','City day','2027-01-04','Mbeya','x','x','local'), ('h3','Elsewhere','2027-01-05','Arusha','x','x','local')", []).unwrap();
    // Thu 31 Dec -> Fri is New Year, weekend, Mon is a Mbeya holiday -> Tue (the Arusha one does not apply)
    assert_eq!(suggest_reporting_date(&c, &emp, "2026-12-31").as_deref(), Some("2027-01-05"));
    assert_eq!(suggest_reporting_date(&c, "nobody", "2026-12-31").as_deref(), Some("2027-01-04"));
    assert_eq!(suggest_reporting_date(&c, &emp, "not a date"), None);
}
