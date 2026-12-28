use likizo_lib::applications::*;
use likizo_lib::*;
use rusqlite::Connection;

fn fresh() -> Connection {
    let mut c = Connection::open_in_memory().unwrap();
    db::migrations::get_migrations().to_latest(&mut c).unwrap();
    seed::seed_leave_types(&mut c).unwrap();
    c
}
fn imp(name: &str, id: &str, email: &str, bal: f64) -> ImportEmployeeRow {
    ImportEmployeeRow { full_name: name.into(), employee_id: id.into(), department: "".into(), designation: "".into(), location: "".into(), gender: "".into(),
        terms_of_employment: "".into(), joining_date: "".into(), email: email.into(), opening_balance: bal, leave_history: vec![] , phone: String::new(), extra: Default::default()}
}
fn annual_balance(c: &Connection, emp: &str) -> f64 {
    c.query_row("SELECT COALESCE(SUM(amount),0) FROM ledger_entries l JOIN leave_types t ON t.id=l.leave_type_id WHERE l.employee_id=?1 AND t.name='Annual'", [emp], |r| r.get(0)).unwrap()
}
struct Ctx { c: Connection, emp: String, lt: String }
fn ctx() -> Ctx {
    let mut c = fresh();
    bulk_import_employees(&mut c, vec![imp("Amina Hassan", "E1", "amina@x.org", 20.0), imp("Juma Ally", "E2", "", 20.0)]).unwrap();
    let emp = catalog::get_employees(&c).unwrap().into_iter().find(|e| e.employee_id == "E1").unwrap().id;
    let lt = catalog::get_leave_types(&c).unwrap().into_iter().find(|l| l.name == "Annual").unwrap().id;
    Ctx { c, emp, lt }
}
fn register(x: &mut Ctx, s: &str, e: &str, r: &str) -> String {
    register_application(&mut x.c, NewApplication { employee_id: x.emp.clone(), leave_type_id: x.lt.clone(), start_date: s.into(), end_date: e.into(), reporting_date: r.into(), days_deducted: 0.0 }).unwrap();
    get_applications(&x.c).unwrap().into_iter().next().unwrap().id
}
fn approve(x: &mut Ctx, id: &str) { process_decision(&mut x.c, DecisionRequest { id: id.into(), decision: "Approved".into(), reason: None }).unwrap(); }
fn amend(x: &mut Ctx, id: &str, s: &str, e: &str, r: &str) -> Result<(), String> { amend_application(&mut x.c, AmendRequest { id: id.into(), start_date: s.into(), end_date: e.into(), reporting_date: r.into() }) }

#[test]
fn amend_approved_leave_corrects_the_balance() {
    let mut x = ctx();
    // Mon 1 - Wed 3 March 2027 = 3 days
    let id = register(&mut x, "2027-03-01", "2027-03-03", "2027-03-04");
    approve(&mut x, &id);
    assert_eq!(annual_balance(&x.c, &x.emp), 17.0);

    // extend to Fri: 5 days -> balance 15; the request is still approved
    amend(&mut x, &id, "2027-03-01", "2027-03-05", "2027-03-08").unwrap();
    let d = get_application_detail(&x.c, &id).unwrap();
    assert_eq!((d.status.as_str(), d.days_deducted, d.end_date.as_str()), ("Approved", 5.0, "2027-03-05"));
    assert_eq!(annual_balance(&x.c, &x.emp), 15.0);

    // shorten to 2 days -> 3 days come back
    amend(&mut x, &id, "2027-03-01", "2027-03-02", "2027-03-03").unwrap();
    assert_eq!(annual_balance(&x.c, &x.emp), 18.0);

    // nothing to change / bad dates / not enough days are refused and change nothing
    assert!(amend(&mut x, &id, "2027-03-01", "2027-03-02", "2027-03-03").unwrap_err().contains("nothing to change"));
    assert!(amend(&mut x, &id, "2027-03-05", "2027-03-01", "2027-03-08").is_err());
    assert!(amend(&mut x, &id, "2027-03-01", "2027-06-30", "2027-07-01").unwrap_err().contains("Insufficient"));
    assert_eq!(annual_balance(&x.c, &x.emp), 18.0);
    // shifting one day later overlaps only with ITSELF, which must not count as a clash
    amend(&mut x, &id, "2027-03-02", "2027-03-03", "2027-03-04").unwrap();
    assert_eq!(annual_balance(&x.c, &x.emp), 18.0);
}

#[test]
fn amend_cannot_collide_with_other_leave_and_pending_leave_is_amended_without_ledger() {
    let mut x = ctx();
    let first = register(&mut x, "2027-03-01", "2027-03-02", "2027-03-03");
    approve(&mut x, &first);
    let second = register(&mut x, "2027-04-05", "2027-04-06", "2027-04-07"); // stays pending
    assert!(amend(&mut x, &second, "2027-03-02", "2027-03-03", "2027-03-04").unwrap_err().contains("Overlaps"));
    let before = annual_balance(&x.c, &x.emp);
    amend(&mut x, &second, "2027-04-05", "2027-04-09", "2027-04-12").unwrap();
    assert_eq!(annual_balance(&x.c, &x.emp), before, "pending leave never touches the ledger");
    assert_eq!(get_application_detail(&x.c, &second).unwrap().days_deducted, 5.0);
    // once it is approved the corrected days are deducted
    approve(&mut x, &second);
    assert_eq!(annual_balance(&x.c, &x.emp), before - 5.0);
}

#[test]
fn cancel_returns_days_and_notifies() {
    let mut x = ctx();
    let id = register(&mut x, "2027-03-01", "2027-03-03", "2027-03-04");
    approve(&mut x, &id);
    assert_eq!(annual_balance(&x.c, &x.emp), 17.0);

    cancel_application(&mut x.c, CancelRequest { id: id.clone(), reason: Some("Project deadline".into()) }).unwrap();
    assert_eq!(annual_balance(&x.c, &x.emp), 20.0);
    assert_eq!(get_application_detail(&x.c, &id).unwrap().status, "Cancelled");
    let mail = email::get_email_queue(&x.c).unwrap().into_iter().find(|m| m.subject.starts_with("Leave cancelled")).expect("cancellation email");
    assert_eq!(mail.to_address, "amina@x.org");
    assert!(mail.body.contains("Days returned: 3"), "{}", mail.body);
    // it cannot be cancelled twice, and the dates are free again
    assert!(cancel_application(&mut x.c, CancelRequest { id: id.clone(), reason: None }).is_err());
    assert!(amend(&mut x, &id, "2027-03-01", "2027-03-02", "2027-03-03").is_err());
    let again = register(&mut x, "2027-03-01", "2027-03-03", "2027-03-04");
    assert_ne!(again, id);
    // cancelled leave disappears from the calendar
    let events = get_calendar_events(&x.c, "2027-03-01", "2027-03-31").unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].id, again);
}

#[test]
fn cancelling_pending_leave_changes_no_balance_and_closed_leave_cannot_be_cancelled() {
    let mut x = ctx();
    let id = register(&mut x, "2027-03-01", "2027-03-03", "2027-03-04");
    cancel_application(&mut x.c, CancelRequest { id: id.clone(), reason: None }).unwrap();
    assert_eq!(annual_balance(&x.c, &x.emp), 20.0);
    let n: i64 = x.c.query_row("SELECT COUNT(*) FROM ledger_entries WHERE reason LIKE 'Leave Cancelled%'", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 0);
    let mail = email::get_email_queue(&x.c).unwrap().into_iter().find(|m| m.subject.starts_with("Leave cancelled")).unwrap();
    assert!(mail.body.contains("Days returned: 0"));

    let done = register(&mut x, "2027-05-03", "2027-05-04", "2027-05-05");
    approve(&mut x, &done);
    confirm_return(&mut x.c, ReturnConfirmation { application_id: done.clone(), return_status: "on_time".into() }).unwrap();
    assert!(cancel_application(&mut x.c, CancelRequest { id: done.clone(), reason: None }).unwrap_err().contains("Returned"));
    assert!(amend(&mut x, &done, "2027-05-03", "2027-05-05", "2027-05-06").is_err());
    assert!(cancel_application(&mut x.c, CancelRequest { id: "nope".into(), reason: None }).is_err());
}

#[test]
fn the_timeline_tells_the_whole_story() {
    let mut x = ctx();
    let id = register(&mut x, "2027-03-01", "2027-03-03", "2027-03-04");
    approve(&mut x, &id);
    amend(&mut x, &id, "2027-03-01", "2027-03-04", "2027-03-05").unwrap();
    cancel_application(&mut x.c, CancelRequest { id: id.clone(), reason: Some("Plans changed".into()) }).unwrap();
    let t = get_application_timeline(&x.c, &id).unwrap();
    let actions: Vec<&str> = t.iter().map(|e| e.action.as_str()).collect();
    assert_eq!(actions, ["REGISTER_APPLICATION", "DECISION_Approved", "AMEND_APPLICATION", "CANCEL_APPLICATION"]);
    assert!(t[3].details.contains("Plans changed") && t[3].details.contains("4 day(s) returned"));
    assert!(get_application_timeline(&x.c, "other").unwrap().is_empty());
}
