//! New and imported staff can take every kind of leave that has a yearly figure.
use chrono::NaiveDate;
use likizo_lib::{accrual, applications::*, db, seed};
use rusqlite::Connection;

fn day(y: i32, m: u32, d: u32) -> NaiveDate { NaiveDate::from_ymd_opt(y, m, d).unwrap() }

fn imported() -> (Connection, String) {
    let mut c = Connection::open_in_memory().unwrap();
    db::migrations::get_migrations().to_latest(&mut c).unwrap();
    seed::seed_leave_types(&mut c).unwrap();
    let rows: Vec<ImportEmployeeRow> = serde_json::from_value(serde_json::json!([{ "full_name": "Asha Juma", "employee_id": "N-1", "location": "", "gender": "Female", "terms_of_employment": "", "joining_date": "2020-01-01", "opening_balance": 20, "leave_history": [] }])).unwrap();
    bulk_import_employees(&mut c, rows).unwrap();
    let id = c.query_row("SELECT id FROM employees", [], |r| r.get(0)).unwrap();
    (c, id)
}

fn balance(c: &Connection, person: &str, kind: &str) -> f64 {
    c.query_row("SELECT TOTAL(l.amount) FROM ledger_entries l JOIN leave_types t ON t.id = l.leave_type_id WHERE l.employee_id = ?1 AND t.name = ?2", [person, kind], |r| r.get(0)).unwrap()
}

#[test]
fn days_are_given_once_and_renewed_in_a_new_year() {
    let (c, person) = imported();
    assert_eq!((balance(&c, &person, "Annual"), balance(&c, &person, "Sick"), balance(&c, &person, "Paternity")), (20.0, 14.0, 0.0));
    let year = chrono::Datelike::year(&chrono::Local::now());
    assert_eq!(accrual::grant_entitlements(&c, day(year, 6, 1)).unwrap(), 0, "a second run adds nothing");
    c.execute("INSERT INTO ledger_entries (id, employee_id, leave_type_id, amount, reason, transaction_date, created_at, updated_at, device_id) SELECT 'x', ?1, id, -5, 'Leave Granted - T', 'x', 'x', 'x', 'local' FROM leave_types WHERE name = 'Sick'", [&person]).unwrap();
    accrual::grant_entitlements(&c, day(year + 1, 1, 2)).unwrap();
    accrual::grant_entitlements(&c, day(year + 1, 1, 3)).unwrap();
    assert_eq!(balance(&c, &person, "Sick"), 14.0);
    assert_eq!(balance(&c, &person, "Annual"), 20.0);
}

#[test]
fn sick_and_unlimited_leave_can_be_registered() {
    let (mut c, person) = imported();
    for (kind, start, end, back) in [("Sick", "2027-03-01", "2027-03-02", "2027-03-03"), ("Study", "2027-04-05", "2027-04-06", "2027-04-07")] {
        let lt = c.query_row("SELECT id FROM leave_types WHERE name = ?1", [kind], |r| r.get(0)).unwrap();
        register_application(&mut c, NewApplication { employee_id: person.clone(), leave_type_id: lt, start_date: start.into(), end_date: end.into(), reporting_date: back.into(), days_deducted: 0.0 }).unwrap();
    }
}
