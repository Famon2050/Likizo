use likizo_lib::*;
use rusqlite::Connection;

fn fresh() -> Connection {
    let mut c = Connection::open_in_memory().unwrap();
    c.pragma_update(None, "foreign_keys", "ON").unwrap();
    db::migrations::get_migrations().to_latest(&mut c).unwrap();
    c
}

#[test]
fn m1_flow() {
    let mut c = fresh();
    assert!(!auth::is_setup_complete(&c).unwrap());
    // empty DB -> zeros, no errors
    let s = catalog::get_home_stats(&c).unwrap();
    assert_eq!((s.total_employees, s.absences_this_month), (0, 0));
    let d = applications::get_dashboard_summary(&c).unwrap();
    assert_eq!((d.pending_applications, d.currently_on_leave), (0, 0));

    auth::insert_hr_user(&c, "a@b.co", "password123", "Amina Hassan", None).unwrap();
    assert!(auth::is_setup_complete(&c).unwrap());
    let u = auth::login(&c, "a@b.co", "password123").unwrap();
    assert_eq!(u.full_name, "Amina Hassan");
    assert!(auth::login(&c, "a@b.co", "wrong").is_err());

    c.execute("INSERT INTO locations (id,name,created_at,updated_at,device_id) VALUES ('l1','Dar es Salaam','x','x','local')", []).unwrap();
    c.execute("INSERT INTO leave_types (id,name,created_at,updated_at,device_id) VALUES ('t1','Annual','x','x','local')", []).unwrap();
    catalog::create_employee(&mut c, catalog::NewEmployee {
        employee_id: "E1".into(), full_name: "Juma Ally".into(), gender: Some("Male".into()),
        terms_of_employment: Some("Permanent".into()), location_id: Some("l1".into()), department: Some("".into()),
        designation: None, joining_date: Some("2024-01-01".into()), opening_balance: 28.0, leave_type_id: Some("t1".into()), email: None,
    }).unwrap();
    assert!(catalog::create_employee(&mut c, catalog::NewEmployee {
        employee_id: "E1".into(), full_name: "Dup".into(), gender: None, terms_of_employment: None, location_id: None,
        department: None, designation: None, joining_date: None, opening_balance: 0.0, leave_type_id: None, email: None }).is_err());

    let emps = catalog::get_employees(&c).unwrap();
    assert_eq!(emps.len(), 1);
    assert_eq!(emps[0].current_balance, 28.0);
    assert_eq!(emps[0].location_name.as_deref(), Some("Dar es Salaam"));
    assert_eq!(catalog::get_locations(&c).unwrap().len(), 1);
    assert_eq!(catalog::get_leave_types(&c).unwrap().len(), 1);

    let eid = emps[0].id.clone();
    let r = applications::register_application(&mut c, applications::NewApplication {
        employee_id: eid, leave_type_id: "t1".into(), start_date: "2026-11-02".into(), end_date: "2026-11-04".into(),
        reporting_date: "2026-11-05".into(), days_deducted: 3.0 }).unwrap();
    assert!(r.starts_with("LV-"));
    let d = applications::get_dashboard_summary(&c).unwrap();
    assert_eq!(d.pending_applications, 1);
    assert_eq!(d.pending_requests_list.len(), 1);
    assert!(!d.audit_logs.is_empty());
    assert_eq!(catalog::get_home_stats(&c).unwrap().total_employees, 1);
}
