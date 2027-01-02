use likizo_lib::phone::{new_link, seal, unseal};
use serde_json::json;

#[test]
fn only_the_holder_of_the_key_can_read_a_message() {
    let (link, code) = new_link();
    assert_eq!(code, format!("likizo1.{}.{}", link.mailbox, link.key));
    assert_eq!((link.mailbox.len(), link.key.len()), (32, 43));
    let locked = seal(&link.key, &json!({ "name": "Amina Juma" })).unwrap();
    assert!(!locked.contains("Amina"));
    assert_eq!(unseal(&link.key, &locked).unwrap()["name"], "Amina Juma");
    assert!(unseal(&new_link().0.key, &locked).is_err());
    assert!(unseal(&link.key, "AAAA").is_err());
}

#[test]
fn a_message_locked_by_the_phone_opens_here() {
    // made with the browser's AES-GCM from the same key and {"device":"Android phone"}
    let key = "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8";
    let from_phone = include_str!("phone_hello.txt").trim();
    assert_eq!(unseal(key, from_phone).unwrap()["device"], "Android phone");
}

#[test]
fn the_phone_gets_records_and_no_secrets() {
    use likizo_lib::{db, phone::snapshot, seed};
    let mut c = rusqlite::Connection::open_in_memory().unwrap();
    db::migrations::get_migrations().to_latest(&mut c).unwrap();
    seed::seed_leave_types(&mut c).unwrap();
    let t = "datetime('now')";
    c.execute_batch(&format!(
        "INSERT INTO employees (id, employee_id, full_name, status, created_at, updated_at, device_id) VALUES ('e1', 'A1', 'Amina Juma', 'Active', {t}, {t}, 'local');
         INSERT INTO ledger_entries (id, employee_id, leave_type_id, amount, reason, transaction_date, created_at, updated_at, device_id) SELECT 'g1', 'e1', id, 21, 'Opening', {t}, {t}, {t}, 'local' FROM leave_types LIMIT 1;
         INSERT INTO applications (id, reference, employee_id, leave_type_id, start_date, end_date, days_deducted, status, created_at, updated_at, device_id) SELECT 'a1', 'LV-1', 'e1', id, date('now'), date('now', '+2 days'), 3, 'Registered', {t}, {t}, 'local' FROM leave_types LIMIT 1;
         INSERT INTO settings (key, value, created_at, updated_at, device_id) VALUES ('google_refresh_token', 'TOP-SECRET', {t}, {t}, 'local');"
    )).unwrap();
    let s = snapshot(&c).unwrap();
    assert_eq!(s["employees"][0]["name"], "Amina Juma");
    assert_eq!(s["balances"][0]["days"], 21.0);
    assert_eq!(s["leave"][0]["status"], "Registered");
    assert!(!s.to_string().contains("TOP-SECRET") && !s.to_string().contains("password"));
}

#[test]
fn what_the_phone_asks_is_done_once_and_never_overturns_the_desk() {
    use likizo_lib::{db, phone::{apply, snapshot, Op}, seed};
    let mut c = rusqlite::Connection::open_in_memory().unwrap();
    db::migrations::get_migrations().to_latest(&mut c).unwrap();
    seed::seed_leave_types(&mut c).unwrap();
    let t = "datetime('now')";
    let annual: String = c.query_row("SELECT id FROM leave_types WHERE name LIKE 'Annual%'", [], |r| r.get(0)).unwrap();
    c.execute_batch(&format!(
        "INSERT INTO employees (id, employee_id, full_name, status, created_at, updated_at, device_id) VALUES ('e1', 'A1', 'Amina Juma', 'Active', {t}, {t}, 'local');
         INSERT INTO ledger_entries (id, employee_id, leave_type_id, amount, reason, transaction_date, created_at, updated_at, device_id) VALUES ('g1', 'e1', '{annual}', 20, 'Opening', {t}, {t}, {t}, 'local');"
    )).unwrap();
    let day = |n: i64| (chrono::Local::now().date_naive() + chrono::Duration::days(n)).to_string();
    let now = chrono::Utc::now().to_rfc3339();
    let ask = |id: &str, grant: bool, from: i64, to: i64| Op { id: id.into(), kind: "intake".into(), at: now.clone(), employee: "e1".into(), leave_type: annual.clone(), start: day(from), end: day(to), reason: "Family".into(), grant, ..Op::default() };

    let ops = [ask("1", false, 30, 31), ask("2", true, 60, 64)];
    let (count, decided) = apply(&mut c, &ops, "u").unwrap();
    assert_eq!((count, decided.len()), (2, 1));
    assert_eq!(apply(&mut c, &ops, "u").unwrap(), (0, vec![]), "sent again, nothing happens twice");
    let s = snapshot(&c).unwrap();
    assert!(s["done"][1]["message"].as_str().unwrap().starts_with("Granted as LV-"), "{}", s["done"]);
    let waiting: i64 = c.query_row("SELECT COUNT(*) FROM intake_items WHERE status = 'Received'", [], |r| r.get(0)).unwrap();
    assert_eq!(waiting, 1, "the one not granted waits in Intake");

    // more days than there are: kept for a person to look at
    apply(&mut c, &[ask("3", true, 100, 190)], "u").unwrap();
    let last = snapshot(&c).unwrap()["done"][2]["message"].as_str().unwrap().to_string();
    assert!(last.starts_with("Added to Intake but not granted"), "{last}");

    let reject = Op { id: "4".into(), kind: "decide".into(), at: now.clone(), application: decided[0].clone(), decision: "Rejected".into(), ..Op::default() };
    assert_eq!(apply(&mut c, &[reject], "u").unwrap(), (1, vec![]));
    let status: String = c.query_row("SELECT status FROM applications", [], |r| r.get(0)).unwrap();
    assert_eq!(status, "Approved");
    let old = Op { id: "5".into(), at: "2000-01-01T00:00:00Z".into(), ..ask("5", true, 200, 201) };
    apply(&mut c, &[old], "u").unwrap();
    assert!(!snapshot(&c).unwrap()["done"][4]["ok"].as_bool().unwrap());
}
