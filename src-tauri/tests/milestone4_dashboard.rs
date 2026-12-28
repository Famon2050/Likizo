use chrono::NaiveDate;
use likizo_lib::*;
use rusqlite::Connection;

#[test]
fn twelve_months_of_dashboard_figures() {
    let mut c = Connection::open_in_memory().unwrap();
    db::migrations::get_migrations().to_latest(&mut c).unwrap();
    c.execute_batch(
        "INSERT INTO employees (id, employee_id, full_name, status, created_at, updated_at, device_id) VALUES
           ('a', 'A', 'Asha', 'Active', '2025-03-01T00:00:00Z', 'x', 'local'),
           ('b', 'B', 'Baraka', 'Active', '2026-12-02T00:00:00Z', 'x', 'local');
         INSERT INTO applications (id, reference, employee_id, start_date, end_date, days_deducted, status, created_at, updated_at, device_id) VALUES
           ('1', 'LV-1', 'a', '2026-11-30', '2026-12-02', 3, 'Returned', '2026-11-01T00:00:00Z', 'x', 'local'),
           ('2', 'LV-2', 'a', '2026-12-10', '2026-12-11', 2, 'Approved', '2026-12-01T00:00:00Z', 'x', 'local'),
           ('3', 'LV-3', 'b', '2026-12-15', '2026-12-16', 2, 'Cancelled', '2026-12-05T00:00:00Z', 'x', 'local'),
           ('4', 'LV-HIST-1', 'b', '2025-01-05', '2025-01-06', 2, 'Returned', '2026-12-05T00:00:00Z', 'x', 'local');",
    ).unwrap();
    let m = dashboard::monthly(&c, NaiveDate::from_ymd_opt(2026, 12, 24).unwrap()).unwrap();
    assert_eq!(m.len(), 12);
    assert_eq!((m[0].month.as_str(), m[11].month.as_str()), ("2026-01", "2026-12"));
    let (nov, dec) = (&m[10], &m[11]);
    assert_eq!((nov.leave_days, nov.requests, nov.people_on_leave, nov.absences, nov.employees), (3.0, 1, 1, 1, 1));
    // the leave that began in November still counts as an absence in December, but its days do not
    assert_eq!((dec.leave_days, dec.requests, dec.people_on_leave, dec.absences, dec.employees), (2.0, 2, 1, 2, 2));
}
