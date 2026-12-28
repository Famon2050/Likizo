use chrono::NaiveDate;
use likizo_lib::applications::*;
use likizo_lib::catalog::LeaveTypeInput;
use likizo_lib::*;
use rusqlite::Connection;

fn d(s: &str) -> NaiveDate { NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap() }
fn near(a: f64, b: f64) -> bool { (a - b).abs() < 0.0051 }

fn emp(name: &str, id: &str, joined: &str, bal: f64) -> ImportEmployeeRow {
    ImportEmployeeRow { full_name: name.into(), employee_id: id.into(), department: "".into(), designation: "".into(), location: "".into(), gender: "".into(),
        terms_of_employment: "".into(), joining_date: joined.into(), email: "".into(), opening_balance: bal, leave_history: vec![] , phone: String::new(), extra: Default::default()}
}

struct W { c: Connection }
impl W {
    /// Annual: monthly 28 days, carry up to 5 days, carried days expire after 3 months. Sick: yearly 14, no carry.
    fn new() -> W {
        let mut c = Connection::open_in_memory().unwrap();
        db::migrations::get_migrations().to_latest(&mut c).unwrap();
        seed::seed_leave_types(&mut c).unwrap();
        bulk_import_employees(&mut c, vec![emp("Amina Hassan", "A", "2020-01-01", 10.0), emp("Baraka Mollel", "B", "2026-09-15", 10.0), emp("Pending Person", "C", "2020-01-01", 10.0)]).unwrap();
        c.execute("UPDATE employees SET status = 'Pending' WHERE employee_id = 'C'", []).unwrap();
        // the import stamps opening balances with today's date; pin them so the test does not depend on when it runs
        c.execute("UPDATE ledger_entries SET transaction_date = '2025-12-01T00:00:00+00:00' WHERE reason = 'Imported Opening Balance'", []).unwrap();
        // these tests are about the accrual engine, starting from opening balances only
        c.execute("DELETE FROM ledger_entries WHERE reason LIKE 'Yearly entitlement %'", []).unwrap();
        let w = W { c };
        w.configure("Annual", "monthly", true, Some(5.0), Some(3));
        w.configure("Sick", "yearly", false, None, None);
        w
    }
    fn configure(&self, name: &str, accrual: &str, carry: bool, cap: Option<f64>, expiry: Option<i64>) {
        let row = catalog::get_leave_type_rows(&self.c).unwrap().into_iter().find(|r| r.name == name).unwrap();
        catalog::save_leave_type(&self.c, LeaveTypeInput { id: Some(row.id), name: name.into(), entitlement: row.entitlement, carry_forward: carry,
            accrual: Some(accrual.into()), carry_cap: cap, carry_expiry_months: expiry, notice_days: row.notice_days, max_consecutive_days: row.max_consecutive_days }).unwrap();
    }
    fn emp_id(&self, code: &str) -> String { self.c.query_row("SELECT id FROM employees WHERE employee_id = ?1", [code], |r| r.get(0)).unwrap() }
    fn lt_id(&self, name: &str) -> String { self.c.query_row("SELECT id FROM leave_types WHERE name = ?1", [name], |r| r.get(0)).unwrap() }
    fn bal(&self, code: &str, lt: &str) -> f64 {
        self.c.query_row("SELECT COALESCE(SUM(amount), 0) FROM ledger_entries WHERE employee_id = ?1 AND leave_type_id = ?2", [self.emp_id(code), self.lt_id(lt)], |r| r.get(0)).unwrap()
    }
    fn count(&self, code: &str, lt: &str, like: &str) -> i64 {
        self.c.query_row("SELECT COUNT(*) FROM ledger_entries WHERE employee_id = ?1 AND leave_type_id = ?2 AND reason LIKE ?3", rusqlite::params![self.emp_id(code), self.lt_id(lt), like], |r| r.get(0)).unwrap()
    }
    fn sum(&self, code: &str, lt: &str, like: &str) -> f64 {
        self.c.query_row("SELECT COALESCE(SUM(amount), 0) FROM ledger_entries WHERE employee_id = ?1 AND leave_type_id = ?2 AND reason LIKE ?3", rusqlite::params![self.emp_id(code), self.lt_id(lt), like], |r| r.get(0)).unwrap()
    }
    fn take(&self, code: &str, lt: &str, days: f64, on: &str) {
        self.c.execute("INSERT INTO ledger_entries (id, employee_id, leave_type_id, amount, reason, transaction_date, created_at, updated_at, device_id) VALUES (?1, ?2, ?3, ?4, 'Leave Granted - TEST', ?5, ?5, ?5, 'local')",
            rusqlite::params![uuid::Uuid::now_v7().to_string(), self.emp_id(code), self.lt_id(lt), -days, format!("{}T00:00:00+00:00", on)]).unwrap();
    }
    fn run(&mut self, as_of: &str) -> accrual::AccrualSummary { accrual::run(&mut self.c, d(as_of), false).unwrap() }
}

#[test]
fn turning_it_on_never_double_counts_existing_balances() {
    let mut w = W::new();
    assert!(accrual::run(&mut w.c, d("2026-12-31"), false).unwrap_err().contains("turned off"));
    assert!(accrual::run_if_enabled(&mut w.c, d("2026-12-31")).unwrap().is_none());

    accrual::set_enabled(&w.c, true, d("2026-11-15")).unwrap();
    assert_eq!(accrual::status(&w.c).unwrap().start_month.as_deref(), Some("2026-12"));
    // months before the start month (the current balance already covers them) post nothing
    assert_eq!(w.run("2026-11-30").entries, 0);
    assert!(near(w.bal("A", "Annual"), 10.0));

    // a dry run reports what would happen but changes nothing
    let dry = accrual::run(&mut w.c, d("2026-12-31"), true).unwrap();
    assert!(dry.entries > 0 && !dry.details.is_empty());
    assert!(near(w.bal("A", "Annual"), 10.0));

    let real = w.run("2026-12-31");
    assert_eq!(real.entries, dry.entries);
    // December only, plain monthly share (28/12), for Active employees only
    assert!(near(w.bal("A", "Annual"), 10.0 + 2.33));
    assert!(near(w.bal("B", "Annual"), 10.0 + 2.33));
    assert!(near(w.bal("C", "Annual"), 10.0), "pending employees do not accrue");
    // idempotent
    assert_eq!(w.run("2026-12-31").entries, 0);
    // the run is on the audit trail
    let n: i64 = w.c.query_row("SELECT COUNT(*) FROM audit_log WHERE action = 'ACCRUAL_RUN'", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 1);
    // enabling twice keeps the original start month; disabling and re-enabling restarts from the next month
    accrual::set_enabled(&w.c, true, d("2027-05-02")).unwrap();
    assert_eq!(accrual::status(&w.c).unwrap().start_month.as_deref(), Some("2026-12"));
    accrual::set_enabled(&w.c, false, d("2027-05-02")).unwrap();
    assert!(accrual::run(&mut w.c, d("2027-06-30"), false).is_err());
    accrual::set_enabled(&w.c, true, d("2027-05-02")).unwrap();
    assert_eq!(accrual::status(&w.c).unwrap().start_month.as_deref(), Some("2027-06"));
}

#[test]
fn a_full_year_adds_exactly_the_entitlement_and_joiners_are_prorated() {
    let mut w = W::new();
    accrual::set_enabled(&w.c, true, d("2025-12-15")).unwrap();
    w.run("2026-12-31");
    assert_eq!(w.count("A", "Annual", "Accrual 2026-%"), 12);
    assert!(near(w.sum("A", "Annual", "Accrual 2026-%"), 28.0), "December absorbs the rounding: {}", w.sum("A", "Annual", "Accrual 2026-%"));
    // B joined 15 Sep: employed on 1 Oct, so Oct-Dec only, with no rounding top-up
    assert_eq!(w.count("B", "Annual", "Accrual 2026-%"), 3);
    assert!(near(w.sum("B", "Annual", "Accrual 2026-%"), 3.0 * 2.33));
    // yearly type: full grant, prorated for the joiner (3/12 of 14)
    assert!(near(w.sum("A", "Sick", "Entitlement 2026"), 14.0));
    assert!(near(w.sum("B", "Sick", "Entitlement 2026"), 3.5));
}

#[test]
fn catching_up_after_time_away_never_duplicates() {
    let mut w = W::new();
    accrual::set_enabled(&w.c, true, d("2025-12-15")).unwrap();
    w.run("2026-03-10");
    assert_eq!(w.count("A", "Annual", "Accrual 2026-%"), 3);
    assert_eq!(w.run("2026-03-20").entries, 0);
    w.run("2026-12-31");
    assert_eq!(w.count("A", "Annual", "Accrual 2026-%"), 12);
    // a delete-and-rerun of the same period cannot double post either
    assert_eq!(w.run("2026-12-31").entries, 0);
}

#[test]
fn year_end_carry_cap_and_expiry() {
    let mut w = W::new();
    accrual::set_enabled(&w.c, true, d("2025-12-15")).unwrap();
    w.run("2026-12-31");
    w.take("A", "Annual", 3.0, "2026-06-10"); // 10 + 28 - 3 = 35 at year end
    assert!(near(w.bal("A", "Annual"), 35.0));

    // 10 January: year-end 2026 runs first (carry 5, 30 expire), then January 2027 accrues
    w.run("2027-01-10");
    assert!(near(w.sum("A", "Annual", "Year-end 2026:%"), -30.0));
    assert_eq!(w.count("A", "Annual", "Year-end 2026: carried forward 5, expired 30"), 1);
    assert!(near(w.bal("A", "Annual"), 35.0 - 30.0 + 2.33));
    // B: 10 + 6.99 = 16.99 -> carry 5, expire 11.99
    assert!(near(w.sum("B", "Annual", "Year-end 2026:%"), -11.99));
    // Pending person is untouched
    assert!(near(w.bal("C", "Annual"), 10.0));
    // Sick does not carry: everything unused expires, the new year starts with a fresh grant
    assert!(near(w.sum("A", "Sick", "Year-end 2026:%"), -14.0));
    assert!(near(w.sum("B", "Sick", "Year-end 2026:%"), -3.5));
    assert!(near(w.bal("A", "Sick"), 14.0));
    // re-running changes nothing
    assert_eq!(w.run("2027-01-10").entries, 0);

    // A uses 2 carried days in February; carried days are good until 31 March
    w.take("A", "Annual", 2.0, "2027-02-10");
    let r = w.run("2027-03-31");
    assert_eq!(w.count("A", "Annual", "Carry expiry%"), 0, "not yet: {:?}", r.details);
    w.run("2027-04-01");
    // carried 5, 2 used in the window -> 3 expire
    assert!(near(w.sum("A", "Annual", "Carry expiry 2027:%"), -3.0));
    // B used none of the 5 carried days
    assert!(near(w.sum("B", "Annual", "Carry expiry 2027:%"), -5.0));
    assert_eq!(w.run("2027-04-01").entries, 0);
    let a_bal = w.bal("A", "Annual");
    assert!(near(a_bal, 35.0 - 30.0 + 4.0 * 2.33 - 2.0 - 3.0), "{a_bal}");
}

#[test]
fn only_configured_types_accrue_and_settings_are_validated() {
    let mut w = W::new();
    accrual::set_enabled(&w.c, true, d("2025-12-15")).unwrap();
    w.run("2026-06-30");
    for other in ["Maternity", "Paternity", "Unpaid", "Emergency"] {
        assert_eq!(w.count("A", other, "%"), 0, "{other} must not accrue");
    }
    let st = accrual::status(&w.c).unwrap();
    assert!(st.enabled && st.last_run.is_some());
    let names: Vec<_> = st.types.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["Annual", "Sick"]);

    let sabbatical = catalog::save_leave_type(&w.c, LeaveTypeInput { id: None, name: "Sabbatical".into(), entitlement: None, carry_forward: false, accrual: Some("monthly".into()), carry_cap: None, carry_expiry_months: None, notice_days: None, max_consecutive_days: None });
    assert!(sabbatical.unwrap_err().contains("days per year"));
    let bad = |a: &str, cap: Option<f64>, exp: Option<i64>| catalog::save_leave_type(&w.c, LeaveTypeInput { id: None, name: "Odd".into(), entitlement: Some(10.0), carry_forward: true, accrual: Some(a.into()), carry_cap: cap, carry_expiry_months: exp, notice_days: None, max_consecutive_days: None });
    assert!(bad("weekly", None, None).is_err());
    assert!(bad("monthly", Some(-1.0), None).is_err());
    assert!(bad("monthly", None, Some(13)).is_err());
    assert!(bad("monthly", Some(5.0), Some(6)).is_ok());
    // carry settings are dropped when carry-forward is off
    let row = catalog::get_leave_type_rows(&w.c).unwrap().into_iter().find(|r| r.name == "Sick").unwrap();
    assert_eq!((row.carry_cap, row.carry_expiry_months, row.accrual.as_str()), (None, None, "yearly"));
}
