use likizo_lib::*;
use rusqlite::Connection;

fn db() -> Connection {
    let mut c = Connection::open_in_memory().unwrap();
    db::migrations::get_migrations().to_latest(&mut c).unwrap();
    c.execute_batch(
        "INSERT INTO locations (id, name, created_at, updated_at, device_id) VALUES ('z', 'Zanzibar', 'x', 'x', 'local'), ('d', 'Dodoma', 'x', 'x', 'local');
         INSERT INTO employees (id, employee_id, full_name, location_id, department, created_at, updated_at, device_id) VALUES
           ('a', 'A', 'Asha', 'z', 'Finance', 'x', 'x', 'local'), ('b', 'B', 'Baraka', 'd', NULL, 'x', 'x', 'local');
         INSERT INTO leave_types (id, name, created_at, updated_at, device_id) VALUES ('an', 'Annual', 'x', 'x', 'local');
         INSERT INTO ledger_entries (id, employee_id, leave_type_id, amount, reason, transaction_date, created_at, updated_at, device_id) VALUES
           ('l1', 'a', 'an', 10, 'o', 'x', 'x', 'x', 'local'), ('l2', 'b', 'an', -2, 'o', 'x', 'x', 'x', 'local');
         INSERT INTO applications (id, reference, employee_id, leave_type_id, start_date, end_date, reporting_date, days_deducted, status, created_at, updated_at, device_id) VALUES
           ('1', 'LV-1', 'a', 'an', '2026-03-02', '2026-03-04', '2026-03-05', 3, 'Returned (Late)', 'x', 'x', 'local'),
           ('2', 'LV-2', 'b', 'an', '2026-04-06', '2026-04-07', '2026-04-08', 2, 'Cancelled', 'x', 'x', 'local');",
    ).unwrap();
    c
}

#[test]
fn a_city_holiday_only_counts_for_that_city() {
    let c = db();
    holidays::save(&c, holidays::HolidayInput { id: None, name: "Island day".into(), date: "2026-06-03".into(), provisional: false, scope: Some("Zanzibar".into()) }).unwrap();
    assert!(applications::load_holidays(&c).is_empty());
    assert_eq!(applications::load_holidays_for(&c, "Zanzibar").len(), 1);
    assert!(applications::load_holidays_for(&c, "Dodoma").is_empty());
    let days = |who: &str| applications::validate_application(&c, applications::ValidationRequest {
        employee_id: who.into(), leave_type_id: "an".into(), start_date: "2026-06-01".into(), end_date: "2026-06-05".into(), reporting_date: "2026-06-08".into(), exclude_application_id: None,
    }).unwrap().days_deducted;
    assert_eq!((days("a"), days("b")), (4.0, 5.0));
    assert_eq!(holidays::list_for_year(&c, 2026).unwrap()[0].scope, "Zanzibar");
}

#[test]
fn leave_rules_are_saved_and_cleared() {
    let c = db();
    let input = |notice, max| catalog::LeaveTypeInput { id: Some("an".into()), name: "Annual".into(), entitlement: Some(28.0), carry_forward: false, accrual: None, carry_cap: None, carry_expiry_months: None, notice_days: notice, max_consecutive_days: max };
    catalog::save_leave_type(&c, input(Some(14), Some(21))).unwrap();
    let row = &catalog::get_leave_type_rows(&c).unwrap()[0];
    assert_eq!((row.notice_days, row.max_consecutive_days), (Some(14), Some(21)));
    catalog::save_leave_type(&c, input(None, Some(0))).unwrap();
    let row = &catalog::get_leave_type_rows(&c).unwrap()[0];
    assert_eq!((row.notice_days, row.max_consecutive_days), (None, None));
    assert!(catalog::save_leave_type(&c, input(Some(-1), None)).is_err());
}

#[test]
fn contact_photo_and_activity() {
    let c = db();
    people::set_phone(&c, "a", "+255 712 000 111").unwrap();
    assert!(people::set_phone(&c, "a", "call me").is_err());
    assert!(people::set_photo(&c, "a", "http://example.com/x.png").is_err());
    people::set_photo(&c, "a", "data:image/png;base64,AAAA").unwrap();
    let p = applications::get_employee_profile(&c, "a").unwrap();
    assert_eq!(p.phone.as_deref(), Some("+255 712 000 111"));
    assert!(p.photo.is_some());
    assert_eq!(people::activity(&c, "a").unwrap().len(), 2);
    assert!(people::activity(&c, "b").unwrap().is_empty());
}

#[test]
fn analytics_counts_only_granted_leave() {
    let c = db();
    let a = analytics::for_year(&c, 2026).unwrap();
    assert_eq!((a.total_days, a.leaves, a.people, a.late_returns, a.absent), (3.0, 1, 1, 1, 0));
    assert_eq!((a.by_month.len(), a.by_month[2].value), (12, 3.0));
    assert_eq!((a.by_department[0].label.as_str(), a.by_city[0].label.as_str()), ("Finance", "Zanzibar"));
    assert_eq!(a.start_days[0].value, 1.0); // 2 March 2026 is a Monday
    assert_eq!((a.owed.len(), a.owed[0].value), (1, 10.0)); // a negative balance is not money owed
    let dir = std::env::temp_dir().join(format!("likizo-m4-{}", std::process::id()));
    assert!(analytics::export(&c, 2026, "xlsx", None, &dir).unwrap().rows > 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn report_preview_filter_and_pdf() {
    let c = db();
    c.execute_batch("INSERT INTO settings (key, value, created_at, updated_at, device_id) VALUES ('org_name', 'Mfano (Ltd)', 'x', 'x', 'local'), ('org_licence', 'BL-2026-77', 'x', 'x', 'local');").unwrap();
    let all = reports::preview(&c, "balances", None, &reports::Filter::default()).unwrap();
    assert_eq!(all.total, 2);
    let one = reports::Filter { location: "Zanzibar".into(), department: String::new() };
    assert_eq!(reports::preview(&c, "balances", None, &one).unwrap().total, 1);
    let dir = std::env::temp_dir().join(format!("likizo-m4pdf-{}", std::process::id()));
    let out = reports::export(&c, "balances", None, &one, "pdf", None, &dir).unwrap();
    let pdf = std::fs::read(&out.path).unwrap();
    let body = String::from_utf8_lossy(&pdf);
    assert!(pdf.starts_with(b"%PDF-1.4") && body.trim_end().ends_with("%%EOF"));
    assert!(body.contains("Mfano \\(Ltd\\)") && body.contains("Licence no. BL-2026-77") && body.contains("Asha") && !body.contains("Baraka"));
    let _ = std::fs::remove_dir_all(&dir);
}
