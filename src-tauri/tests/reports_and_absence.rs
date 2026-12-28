use likizo_lib::*;
use likizo_lib::applications::*;
use rusqlite::Connection;

fn fresh() -> Connection {
    let mut c = Connection::open_in_memory().unwrap();
    db::migrations::get_migrations().to_latest(&mut c).unwrap();
    c
}
fn emp(name: &str, id: &str, bal: f64, hist: Vec<ImportLeaveHistory>) -> ImportEmployeeRow {
    ImportEmployeeRow { full_name: name.into(), employee_id: id.into(), department: "Ops".into(), designation: "".into(), location: "Mbeya".into(), gender: "".into(),
        terms_of_employment: "".into(), joining_date: "".into(), email: "".into(), opening_balance: bal, leave_history: hist , phone: String::new(), extra: Default::default()}
}
fn h(s: &str, e: &str) -> ImportLeaveHistory { ImportLeaveHistory { start_date: s.into(), end_date: e.into(), reporting_date: "".into(), leave_type: "".into() } }
use calamine::{open_workbook, Data, Reader, Xlsx};

/// The table part of a saved workbook: the header row and the rows under it, as text.
fn read(p: &str) -> Vec<Vec<String>> {
    let mut book: Xlsx<_> = open_workbook(p).unwrap();
    assert!(book.worksheet_formula("Report").unwrap().used_cells().next().is_none(), "no formulas");
    let range = book.worksheet_range("Report").unwrap();
    range.rows().skip(4).map(|r| r.iter().map(|c| match c { Data::Empty => String::new(), other => other.to_string() }).collect()).collect()
}

#[test]
fn reports_export() {
    let mut c = fresh();
    seed::seed_leave_types(&mut c).unwrap();
    c.execute("INSERT INTO holidays (id,name,date,created_at,updated_at,device_id) VALUES ('h','Test','2026-12-02','x','x','local')", []).unwrap();
    bulk_import_employees(&mut c, vec![
        emp("Amina Hassan", "E1", 20.0, vec![h("2026-11-30", "2026-12-04"), h("2026-10-05", "2026-10-06")]),
        emp("=HYPERLINK(\"http://evil\")", "E2", 5.5, vec![]),
        emp("Zero Balance", "E3", 0.0, vec![]),
    ]).unwrap();
    let dir = std::env::temp_dir().join(format!("likizo-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);

    let save = |report: &str, month: Option<&str>| reports::export(&c, report, month, &reports::Filter::default(), "xlsx", None, &dir);

    // liability: only positive balances; a name that looks like a formula stays text
    let r = save("liability", None).unwrap();
    assert_eq!(r.rows, 2);
    let t = read(&r.path);
    assert_eq!(t[0][5], "Days Owed");
    assert!(t.iter().any(|row| row[1].starts_with("=HYPERLINK") && row[5] == "5.5"), "{t:?}");
    assert!(!t.iter().any(|row| row[1] == "Zero Balance"));
    assert_eq!((t[3][0].as_str(), t[3][5].as_str()), ("Total", "25.5"));
    // second export the same day does not overwrite
    let r2 = save("liability", None).unwrap();
    assert_ne!(r.path, r2.path);
    assert!(r2.file_name.ends_with("-2.xlsx"));

    // monthly: December includes the Nov30-Dec4 leave (Dec working days: 1,2(holiday),3,4 => 3), not the October one
    let m = save("monthly", Some("2026-12")).unwrap();
    assert_eq!(m.rows, 1);
    let t = read(&m.path);
    assert_eq!((t[1][2].as_str(), t[1][8].as_str(), t[1][9].as_str(), t[1][10].as_str()), ("Amina Hassan", "4", "3", "Returned"));
    assert!(save("monthly", Some("nonsense")).is_err());
    assert_eq!(save("monthly", Some("2026-10")).unwrap().rows, 1);
    assert_eq!(save("monthly", Some("2026-01")).unwrap().rows, 0);

    // balances: one column per leave type
    let b = save("balances", None).unwrap();
    assert_eq!(b.rows, 3);
    let head = read(&b.path)[0].join(",");
    assert!(head.contains("Annual (days)") && head.contains("Sick (days)") && head.contains("Unpaid (days)"), "{head}");

    let h = save("history", None).unwrap();
    assert_eq!(h.rows, 2);
    assert!(read(&h.path).iter().skip(1).take(2).all(|row| row[10] == "Imported"));

    // audit; CSV is no longer offered
    assert!(save("audit", None).unwrap().rows >= 1);
    assert!(save("nope", None).is_err());
    assert!(reports::export(&c, "audit", None, &reports::Filter::default(), "csv", None, &dir).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn absence_lifecycle() {
    let mut c = fresh();
    seed::seed_leave_types(&mut c).unwrap();
    bulk_import_employees(&mut c, vec![emp("Amina Hassan", "E1", 20.0, vec![])]).unwrap();
    let e = catalog::get_employees(&c).unwrap()[0].id.clone();
    let lt = catalog::get_leave_types(&c).unwrap().into_iter().find(|l| l.name == "Annual").unwrap().id;
    // an approved leave that started last week
    let start = (chrono::Local::now() - chrono::Duration::days(14)).format("%Y-%m-%d").to_string();
    let end = (chrono::Local::now() - chrono::Duration::days(10)).format("%Y-%m-%d").to_string();
    let rep = (chrono::Local::now() - chrono::Duration::days(9)).format("%Y-%m-%d").to_string();
    c.execute("INSERT INTO applications (id,reference,employee_id,leave_type_id,start_date,end_date,reporting_date,days_deducted,status,created_at,updated_at,device_id) VALUES ('a1','LV-X-1',?1,?2,?3,?4,?5,3,'Approved','x','x','local')", rusqlite::params![e, lt, start, end, rep]).unwrap();

    assert_eq!(get_absences(&c).unwrap().len(), 1);
    confirm_return(&mut c, ReturnConfirmation { application_id: "a1".into(), return_status: "not_returned".into() }).unwrap();
    // still visible after being marked absent, so HR can resolve it later
    let abs = get_absences(&c).unwrap();
    assert_eq!((abs.len(), abs[0].status.as_str()), (1, "Absent"));
    assert!(confirm_return(&mut c, ReturnConfirmation { application_id: "a1".into(), return_status: "not_returned".into() }).is_err());
    confirm_return(&mut c, ReturnConfirmation { application_id: "a1".into(), return_status: "late".into() }).unwrap();
    assert_eq!(get_absences(&c).unwrap().len(), 0);
    assert_eq!(get_application_detail(&c, "a1").unwrap().status, "Returned (Late)");
    // closed records cannot be re-closed; garbage status rejected
    assert!(confirm_return(&mut c, ReturnConfirmation { application_id: "a1".into(), return_status: "on_time".into() }).is_err());
    assert!(confirm_return(&mut c, ReturnConfirmation { application_id: "a1".into(), return_status: "x".into() }).is_err());
    // statistics count returned leave too (the heatmap used to show nothing once leave was closed out)
    let st = get_advanced_stats(&c).unwrap();
    assert_eq!(st.top_people[0].count, 3.0);
    assert_eq!(st.top_cities[0].label, "Mbeya");
    assert!(!st.monthly_trends.is_empty());
    // holidays query
    c.execute("INSERT INTO holidays (id,name,date,created_at,updated_at,device_id) VALUES ('h','Test','2026-12-09','x','x','local')", []).unwrap();
    assert_eq!(catalog::get_holidays(&c, "2026-12-01", "2026-12-31").unwrap().len(), 1);
    assert_eq!(catalog::get_holidays(&c, "2026-01-01", "2026-01-31").unwrap().len(), 0);
}
