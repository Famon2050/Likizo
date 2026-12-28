use chrono::NaiveDate;
use likizo_lib::*;
use likizo_lib::catalog::LeaveTypeInput;
use likizo_lib::holidays::{self, HolidayImportRow, HolidayInput, HolidayImportSummary};
use rusqlite::Connection;

fn fresh() -> Connection {
    let mut c = Connection::open_in_memory().unwrap();
    db::migrations::get_migrations().to_latest(&mut c).unwrap();
    c
}
fn d(s: &str) -> NaiveDate { NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap() }
fn on(year: i32, name: &str) -> NaiveDate { holidays::candidates(year).into_iter().find(|c| c.name == name).unwrap().date }

#[test]
fn easter_and_fixed_dates() {
    assert_eq!(holidays::easter(2024), d("2024-03-31"));
    assert_eq!(holidays::easter(2025), d("2025-04-20"));
    assert_eq!(holidays::easter(2026), d("2026-04-05"));
    assert_eq!(holidays::easter(2027), d("2027-03-28"));
    assert_eq!(on(2026, "Good Friday"), d("2026-04-03"));
    assert_eq!(on(2026, "Easter Monday"), d("2026-04-06"));
    assert_eq!(on(2027, "Independence Day"), d("2027-12-09"));
    assert_eq!(on(2027, "Union Day"), d("2027-04-26"));
}

#[test]
fn islamic_holidays_are_within_a_day_of_the_observed_dates() {
    // dates announced / widely reported (moon sighting can differ by one day between countries)
    let known = [
        ("Eid al-Fitr", "2024-04-10"), ("Eid al-Fitr", "2025-03-31"), ("Eid al-Fitr", "2026-03-20"), ("Eid al-Fitr", "2027-03-10"),
        ("Eid al-Adha", "2024-06-17"), ("Eid al-Adha", "2025-06-07"), ("Eid al-Adha", "2026-05-27"), ("Eid al-Adha", "2027-05-17"),
        ("Maulid Day", "2024-09-16"), ("Maulid Day", "2025-09-05"), ("Maulid Day", "2026-08-26"), ("Maulid Day", "2027-08-15"),
    ];
    for (name, expected) in known {
        let year = d(expected).format("%Y").to_string().parse::<i32>().unwrap();
        let got = on(year, name);
        let off = (got - d(expected)).num_days().abs();
        eprintln!("{} {}: computed {} expected {} (off by {})", name, year, got, expected, off);
        assert!(off <= 1, "{} {} computed {} vs {}", name, year, got, expected);
    }
    // every Islamic holiday is flagged provisional, nothing else is
    for c in holidays::candidates(2026) {
        assert_eq!(c.provisional, holidays::islamic_key(&c.name).is_some(), "{}", c.name);
    }
    assert_eq!(holidays::candidates(2026).len(), 17);
    // a year where a moon-dependent holiday occurs twice must not collide codes
    for y in 2020..2060 {
        let cs = holidays::candidates(y);
        let mut codes: Vec<_> = cs.iter().map(|c| c.code.clone()).collect();
        codes.sort(); codes.dedup();
        assert_eq!(codes.len(), cs.len(), "duplicate codes in {}", y);
    }
}

#[test]
fn generate_is_idempotent_and_respects_edits_and_deletes() {
    let mut c = fresh();
    let r = holidays::generate_year(&mut c, 2027).unwrap();
    assert_eq!(r.added, 17);
    assert_eq!(holidays::generate_year(&mut c, 2027).unwrap().added, 0);
    assert!(holidays::generate_year(&mut c, 1800).is_err());

    let rows = holidays::list_for_year(&c, 2027).unwrap();
    assert_eq!(rows.len(), 17);
    let eid = rows.iter().find(|h| h.name == "Eid al-Adha").unwrap();
    assert!(eid.provisional && eid.source == "generated");

    // HR confirms Eid one day later after the moon sighting: regenerating must not add a second Eid
    holidays::save(&c, HolidayInput { id: Some(eid.id.clone()), name: "Eid al-Adha".into(), date: "2027-05-18".into(), provisional: false, scope: None }).unwrap();
    assert_eq!(holidays::generate_year(&mut c, 2027).unwrap().added, 0);
    assert_eq!(holidays::list_for_year(&c, 2027).unwrap().iter().filter(|h| h.name == "Eid al-Adha").count(), 1);

    // a deleted generated holiday stays deleted
    let boxing = holidays::list_for_year(&c, 2027).unwrap().into_iter().find(|h| h.name == "Boxing Day").unwrap();
    holidays::delete(&c, &boxing.id).unwrap();
    assert_eq!(holidays::generate_year(&mut c, 2027).unwrap().added, 0);
    assert_eq!(holidays::list_for_year(&c, 2027).unwrap().len(), 16);
    assert!(holidays::delete(&c, &boxing.id).is_err());
}

#[test]
fn editing_rules() {
    let c = fresh();
    holidays::save(&c, HolidayInput { id: None, name: "  Company   Day ".into(), date: "2026-06-15".into(), provisional: false, scope: None }).unwrap();
    let rows = holidays::list_for_year(&c, 2026).unwrap();
    assert_eq!((rows.len(), rows[0].name.as_str(), rows[0].source.as_str()), (1, "Company Day", "manual"));
    // same date refused, with the name of the clash
    let e = holidays::save(&c, HolidayInput { id: None, name: "Other".into(), date: "2026-06-15".into(), provisional: false, scope: None }).unwrap_err();
    assert!(e.contains("Company Day"));
    assert!(holidays::save(&c, HolidayInput { id: None, name: "".into(), date: "2026-06-16".into(), provisional: false, scope: None }).is_err());
    assert!(holidays::save(&c, HolidayInput { id: None, name: "X".into(), date: "2026-13-40".into(), provisional: false, scope: None }).is_err());
    assert!(holidays::save(&c, HolidayInput { id: Some("nope".into()), name: "X".into(), date: "2026-06-17".into(), provisional: false, scope: None }).is_err());
    // editing a row onto its own date is fine
    holidays::save(&c, HolidayInput { id: Some(rows[0].id.clone()), name: "Company Day!".into(), date: "2026-06-15".into(), provisional: true, scope: None }).unwrap();
    assert!(holidays::list_for_year(&c, 2026).unwrap()[0].provisional);
}

#[test]
fn import_matches_moon_dependent_holidays() {
    let mut c = fresh();
    holidays::generate_year(&mut c, 2026).unwrap(); // Eid al-Fitr computed for 2026-03-20 (+ holiday 03-21)
    let fitr = on(2026, "Eid al-Fitr");
    let wrong = fitr + chrono::Duration::days(1);
    let row = |n: &str, dt: &str| HolidayImportRow { name: n.into(), date: dt.into(), provisional: false };
    let sum = holidays::import_rows(&mut c, vec![
        row("Idd el Fitr", &wrong.to_string()),        // 1 day off the computed one -> date corrected, not duplicated
        row("Independence Day", "2026-12-09"),          // already there
        row("Company Founders Day", "2026-09-01"),      // new
        row("Broken", "not a date"),                    // invalid
        row("", "2026-09-02"),                          // invalid
    ], "ics").unwrap();
    assert_eq!(sum, HolidayImportSummary { added: 1, updated: 1, existing: 1, invalid: 2 });
    let rows = holidays::list_for_year(&c, 2026).unwrap();
    assert_eq!(rows.iter().filter(|h| h.name.starts_with("Eid al-Fitr")).count(), 2); // day 1 + day 2, no extra
    let moved = rows.iter().find(|h| h.name == "Eid al-Fitr").unwrap();
    assert_eq!((moved.date.as_str(), moved.source.as_str()), (wrong.to_string().as_str(), "ics"));
    assert_eq!(rows.len(), 18);
    // the second day of Eid moved with the first one
    let day2 = rows.iter().find(|h| h.name == "Eid al-Fitr Holiday").unwrap();
    assert_eq!(day2.date, (fitr + chrono::Duration::days(2)).to_string());
    // importing the same file again changes nothing
    let again = holidays::import_rows(&mut c, vec![row("Company Founders Day", "2026-09-01")], "bogus-source").unwrap();
    assert_eq!(again.existing, 1);
}

#[test]
fn upcoming_list() {
    let mut c = fresh();
    holidays::generate_year(&mut c, 2026).unwrap();
    let up = holidays::upcoming(&c, "2026-12-01", 3).unwrap();
    assert_eq!(up.iter().map(|u| u.name.as_str()).collect::<Vec<_>>(), ["Independence Day", "Christmas Day", "Boxing Day"]);
    assert_eq!((up[0].days_until, up[1].days_until), (8, 24));
    let today = holidays::upcoming(&c, "2026-12-09", 1).unwrap();
    assert_eq!(today[0].days_until, 0);
    assert!(holidays::upcoming(&c, "2030-01-01", 5).unwrap().is_empty());
    assert!(holidays::upcoming(&c, "garbage", 5).is_err());
    assert!(holidays::upcoming(&c, "2026-03-01", 20).unwrap().iter().any(|u| u.provisional));
}

#[test]
fn existing_seeded_holidays_survive_the_upgrade() {
    // a database as shipped in M3/M4: old schema, holidays seeded with "(provisional)" in the name
    let mut c = Connection::open_in_memory().unwrap();
    let migrations = db::migrations::get_migrations();
    migrations.to_version(&mut c, 2).unwrap();
    for (name, date) in [("New Year's Day", "2026-01-01"), ("Eid al-Fitr (provisional)", "2026-03-20"), ("Eid al-Fitr Holiday (provisional)", "2026-03-21"),
                         ("Eid al-Adha (provisional)", "2026-05-27"), ("Maulid Day (provisional)", "2026-08-26"), ("Nane Nane (Farmers' Day)", "2026-08-08"), ("My own holiday", "2026-02-02")] {
        c.execute("INSERT INTO holidays (id,name,date,location_scope,created_at,updated_at,device_id) VALUES (?1,?2,?3,'National','x','x','local')", [name, name, date]).unwrap();
    }
    migrations.to_latest(&mut c).unwrap();
    let rows = holidays::list_for_year(&c, 2026).unwrap();
    let eid = rows.iter().find(|h| h.name == "Eid al-Fitr").expect("name cleaned");
    assert!(eid.provisional);
    assert!(!rows.iter().find(|h| h.name == "New Year's Day").unwrap().provisional);
    assert!(rows.iter().any(|h| h.name == "My own holiday"));
    // the generator recognises what is already there instead of duplicating it
    let r = holidays::generate_year(&mut c, 2026).unwrap();
    assert_eq!(rows.len(), 7);
    assert_eq!(r.added, 17 - 6, "only the six seeded ones are known; my own holiday has no code");
    assert_eq!(holidays::list_for_year(&c, 2026).unwrap().len(), 7 + 11);
}

#[test]
fn leave_type_editor() {
    let mut c = fresh();
    seed::seed_leave_types(&mut c).unwrap();
    let rows = catalog::get_leave_type_rows(&c).unwrap();
    assert_eq!(rows.len(), 8);
    assert_eq!(rows.iter().find(|r| r.name == "Annual").unwrap().entitlement, Some(28.0));
    assert!(rows.iter().find(|r| r.name == "Annual").unwrap().carry_forward);

    let input = |id: Option<String>, name: &str, e: Option<f64>| LeaveTypeInput { id, name: name.into(), entitlement: e, carry_forward: false, accrual: None, carry_cap: None, carry_expiry_months: None, notice_days: None, max_consecutive_days: None };
    catalog::save_leave_type(&c, input(None, "  Sabbatical ", Some(10.0))).unwrap();
    assert!(catalog::save_leave_type(&c, input(None, "sabbatical", None)).unwrap_err().contains("already exists"));
    assert!(catalog::save_leave_type(&c, input(None, "", None)).is_err());
    assert!(catalog::save_leave_type(&c, input(None, "Huge", Some(400.0))).is_err());
    assert!(catalog::save_leave_type(&c, input(None, "Negative", Some(-1.0))).is_err());

    let id = catalog::get_leave_type_rows(&c).unwrap().into_iter().find(|r| r.name == "Sabbatical").unwrap().id;
    catalog::save_leave_type(&c, LeaveTypeInput { id: Some(id.clone()), name: "Sabbatical".into(), entitlement: None, carry_forward: true, accrual: None, carry_cap: None, carry_expiry_months: None, notice_days: None, max_consecutive_days: None }).unwrap();
    let r = catalog::get_leave_type_rows(&c).unwrap().into_iter().find(|r| r.id == id).unwrap();
    assert_eq!((r.entitlement, r.carry_forward, r.in_use), (None, true, 0));

    // archive hides it from the dropdown list but never touches history; Annual is protected
    catalog::archive_leave_type(&c, &id).unwrap();
    assert!(catalog::get_leave_types(&c).unwrap().iter().all(|l| l.name != "Sabbatical"));
    assert!(catalog::archive_leave_type(&c, &id).is_err());
    let annual = catalog::get_leave_type_rows(&c).unwrap().into_iter().find(|r| r.name == "Annual").unwrap().id;
    assert!(catalog::archive_leave_type(&c, &annual).unwrap_err().contains("cannot be archived"));
    // the name can be reused after archiving
    catalog::save_leave_type(&c, input(None, "Sabbatical", None)).unwrap();
}
