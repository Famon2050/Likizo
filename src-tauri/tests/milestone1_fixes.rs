//! Milestone 1: intake, imported leave, settings, accrual dating and the database upgrade.
use chrono::NaiveDate;
use likizo_lib::applications::*;
use likizo_lib::*;
use rusqlite::{params, Connection};

fn d(s: &str) -> NaiveDate { NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap() }
fn near(a: f64, b: f64) -> bool { (a - b).abs() < 0.0051 }
fn fresh() -> Connection {
    let mut c = Connection::open_in_memory().unwrap();
    db::migrations::get_migrations().to_latest(&mut c).unwrap();
    seed::seed_leave_types(&mut c).unwrap();
    c
}
fn lt(c: &Connection, name: &str) -> String { c.query_row("SELECT id FROM leave_types WHERE name = ?1", [name], |r| r.get(0)).unwrap() }
fn person(c: &mut Connection, balance: f64, history: Vec<ImportLeaveHistory>) -> String {
    bulk_import_employees(c, vec![ImportEmployeeRow { full_name: "Amina Hassan".into(), employee_id: "E1".into(), department: "".into(), designation: "".into(), location: "".into(), gender: "".into(),
        terms_of_employment: "".into(), joining_date: "2020-01-01".into(), email: "".into(), opening_balance: balance, leave_history: history , phone: String::new(), extra: Default::default()}]).unwrap();
    c.query_row("SELECT id FROM employees WHERE employee_id = 'E1'", [], |r| r.get(0)).unwrap()
}
fn balance(c: &Connection, emp: &str) -> f64 {
    c.query_row("SELECT COALESCE(SUM(amount), 0) FROM ledger_entries WHERE employee_id = ?1 AND leave_type_id = ?2", params![emp, lt(c, "Annual")], |r| r.get(0)).unwrap()
}
fn newcomer(first: &str) -> NewIntake {
    NewIntake { first_name: first.into(), middle_name: None, last_name: "Juma".into(), employee_id: None, location_id: Some("".into()), designation: Some("Driver".into()), leave_type_id: Some("".into()), reason: Some("Family".into()), expected_days: Some(2.0), received_via: "Paper".into(), start_date: None, end_date: None, message_key: None }
}
// a Monday to Wednesday well in the future
const FUTURE: (&str, &str, &str) = ("2031-03-03", "2031-03-05", "2031-03-06");

#[test]
fn registering_from_intake_clears_the_item_and_activates_the_person() {
    let mut c = fresh();
    log_intake(&c, newcomer("Baraka")).unwrap(); // no locations set up: used to fail
    let item = get_intake_items(&c).unwrap().remove(0);
    let emp = item.employee_pk.clone().expect("linked to the new employee");
    let app = NewApplication { employee_id: emp.clone(), leave_type_id: lt(&c, "Unpaid"), start_date: FUTURE.0.into(), end_date: FUTURE.1.into(), reporting_date: FUTURE.2.into(), days_deducted: 0.0 };
    register_application_from(&mut c, app, Some(&item.id)).unwrap();
    assert!(get_intake_items(&c).unwrap().is_empty());
    let status: String = c.query_row("SELECT status FROM employees WHERE id = ?1", [&emp], |r| r.get(0)).unwrap();
    assert_eq!(status, "Active");
}

#[test]
fn intake_items_can_be_dismissed() {
    let mut c = fresh();
    log_intake(&c, newcomer("Chiku")).unwrap();
    let id = get_intake_items(&c).unwrap()[0].id.clone();
    dismiss_intake(&mut c, &id).unwrap();
    assert!(get_intake_items(&c).unwrap().is_empty());
    assert!(dismiss_intake(&mut c, &id).is_err());
}

fn imported_future_leave(c: &mut Connection) -> (String, String) {
    let emp = person(c, 10.0, vec![ImportLeaveHistory { start_date: FUTURE.0.into(), end_date: FUTURE.1.into(), reporting_date: "".into(), leave_type: "".into() }]);
    let id = c.query_row("SELECT id FROM applications", [], |r| r.get(0)).unwrap();
    (emp, id)
}

#[test]
fn cancelling_imported_leave_adds_nothing_to_the_balance() {
    let mut c = fresh();
    let (emp, id) = imported_future_leave(&mut c);
    cancel_application(&mut c, CancelRequest { id, reason: None }).unwrap();
    assert!(near(balance(&c, &emp), 10.0), "{}", balance(&c, &emp));
}

#[test]
fn imported_leave_can_be_extended_then_cancelled_without_gaining_days() {
    let mut c = fresh();
    let (emp, id) = imported_future_leave(&mut c);
    // shorten: nothing was deducted, so nothing comes back
    amend_application(&mut c, AmendRequest { id: id.clone(), start_date: FUTURE.0.into(), end_date: "2031-03-04".into(), reporting_date: "2031-03-05".into() }).unwrap();
    assert!(near(balance(&c, &emp), 10.0));
    // extend by two days: they are charged, and come back on cancel
    amend_application(&mut c, AmendRequest { id: id.clone(), start_date: FUTURE.0.into(), end_date: "2031-03-06".into(), reporting_date: "2031-03-07".into() }).unwrap();
    assert!(near(balance(&c, &emp), 8.0), "{}", balance(&c, &emp));
    cancel_application(&mut c, CancelRequest { id, reason: None }).unwrap();
    assert!(near(balance(&c, &emp), 10.0));
}

fn set(key: &str, value: &str) -> SettingUpdate { SettingUpdate { key: key.into(), value: value.into() } }
fn get(c: &Connection, key: &str) -> String { get_settings(c).unwrap().into_iter().find(|s| s.key == key).map(|s| s.value).unwrap_or_default() }

#[test]
fn settings_screen_cannot_overwrite_app_owned_values() {
    let mut c = fresh();
    accrual::set_enabled(&c, true, d("2026-12-01")).unwrap();
    save_settings(&mut c, vec![set("accrual_enabled", "0"), set("last_backup_at", "stale"), set("org_name", "PRSL")]).unwrap();
    assert_eq!(get(&c, "accrual_enabled"), "1");
    assert_eq!(get(&c, "last_backup_at"), "");
    assert_eq!(get(&c, "org_name"), "PRSL");
}

#[test]
fn a_stored_mail_password_is_not_reused_for_a_new_server() {
    let mut c = fresh();
    save_settings(&mut c, vec![set("smtp_host", "smtp.gmail.com"), set("smtp_pass", "app-password")]).unwrap();
    assert!(save_settings(&mut c, vec![set("smtp_host", "evil.example"), set("smtp_pass", "********")]).is_err());
    assert!(save_settings(&mut c, vec![set("smtp_host", "evil.example")]).is_err());
    assert!(save_settings(&mut c, vec![set("smtp_encryption", "none")]).is_err());
    save_settings(&mut c, vec![set("smtp_host", "smtp.office365.com"), set("smtp_pass", "other")]).unwrap();
    assert_eq!(get(&c, "smtp_host"), "smtp.office365.com");
}

/// Annual leave: 28 a year, monthly, carry 5, carried days expire after 3 months.
fn accruing(balance_now: f64) -> (Connection, String) {
    let mut c = fresh();
    let emp = person(&mut c, balance_now, vec![]);
    c.execute("UPDATE ledger_entries SET transaction_date = '2025-12-01T00:00:00+00:00'", []).unwrap();
    c.execute("UPDATE leave_types SET accrual = 'monthly', entitlement = 28, carry_forward = 1, carry_cap = 5, carry_expiry_months = 3 WHERE name = 'Annual'", []).unwrap();
    c.execute("UPDATE leave_types SET accrual = 'none' WHERE name != 'Annual'", []).unwrap();
    accrual::set_enabled(&c, true, d("2026-11-15")).unwrap();
    (c, emp)
}
fn charge(c: &Connection, emp: &str, reference: &str, start: &str, end: &str, days: f64, typed_on: &str) {
    let annual = lt(c, "Annual");
    c.execute("INSERT INTO applications (id,reference,employee_id,leave_type_id,start_date,end_date,reporting_date,days_deducted,status,created_at,updated_at,device_id) VALUES (?1,?1,?2,?3,?4,?5,?5,?6,'Approved','x','x','local')", params![reference, emp, annual, start, end, days]).unwrap();
    c.execute("INSERT INTO ledger_entries (id, employee_id, leave_type_id, amount, reason, transaction_date, created_at, updated_at, device_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6, ?6, 'local')", params![format!("l-{reference}"), emp, annual, -days, format!("Leave Granted - {reference}"), format!("{typed_on}T08:00:00+00:00")]).unwrap();
}
fn posted(c: &Connection, like: &str) -> f64 {
    c.query_row("SELECT COALESCE(SUM(amount), 0) FROM ledger_entries WHERE reason LIKE ?1", [like], |r| r.get(0)).unwrap()
}

#[test]
fn december_leave_typed_in_january_counts_against_december() {
    let (mut c, emp) = accruing(20.0);
    charge(&c, &emp, "LV-A", "2026-12-07", "2026-12-18", 10.0, "2027-01-04");
    accrual::run(&mut c, d("2027-01-10"), false).unwrap();
    // 20 + 2.33 - 10 = 12.33 unused at year end: carry 5, expire 7.33 (not 17.33)
    assert!(near(posted(&c, "Year-end 2026:%"), -7.33), "{}", posted(&c, "Year-end 2026:%"));
}

#[test]
fn carried_days_used_by_leave_in_the_window_do_not_expire_even_if_approved_earlier() {
    let (mut c, emp) = accruing(20.0);
    // approved in December, taken in January
    charge(&c, &emp, "LV-B", "2027-01-11", "2027-01-13", 3.0, "2026-12-20");
    accrual::run(&mut c, d("2027-04-02"), false).unwrap();
    assert!(near(posted(&c, "Carry expiry 2027:%"), -2.0), "{}", posted(&c, "Carry expiry 2027:%"));
}

#[test]
fn leave_approved_before_the_window_but_taken_after_it_does_not_save_carried_days() {
    let (mut c, emp) = accruing(20.0);
    charge(&c, &emp, "LV-C", "2027-06-07", "2027-06-09", 3.0, "2027-02-01");
    accrual::run(&mut c, d("2027-04-02"), false).unwrap();
    assert!(near(posted(&c, "Carry expiry 2027:%"), -5.0), "{}", posted(&c, "Carry expiry 2027:%"));
}

#[test]
fn year_end_never_expires_days_already_booked() {
    let (mut c, emp) = accruing(10.0);
    charge(&c, &emp, "LV-D", "2027-02-01", "2027-02-12", 10.0, "2026-12-15");
    accrual::run(&mut c, d("2027-01-01"), false).unwrap();
    assert!(balance(&c, &emp) >= 0.0, "{}", balance(&c, &emp));
}

#[test]
fn a_database_from_the_current_release_upgrades_without_losing_data() {
    let mut c = Connection::open_in_memory().unwrap();
    db::migrations::get_migrations().to_version(&mut c, 4).unwrap();
    c.execute_batch(
        "INSERT INTO users (id,email,password_hash,full_name,role,created_at,updated_at,device_id) VALUES ('u','a@x.com','h','A','HR Admin','x','x','local');
         INSERT INTO employees (id,employee_id,full_name,status,created_at,updated_at,device_id) VALUES ('p','T1','Stuck Person','Pending','x','x','local'), ('q','T2','Still Waiting','Pending','x','x','local');
         INSERT INTO applications (id,reference,employee_id,status,created_at,updated_at,device_id) VALUES ('a','LV-1','p','Approved','x','x','local');",
    ).unwrap();
    db::migrations::get_migrations().to_latest(&mut c).unwrap();
    let one = |sql: &str| -> String { c.query_row(sql, [], |r| r.get(0)).unwrap() };
    assert_eq!(one("SELECT full_name FROM users WHERE failed_logins = 0"), "A");
    assert_eq!(one("SELECT status FROM employees WHERE id = 'p'"), "Active");
    assert_eq!(one("SELECT status FROM employees WHERE id = 'q'"), "Pending");
}
