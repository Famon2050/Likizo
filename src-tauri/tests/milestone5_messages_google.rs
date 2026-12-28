//! Milestone 5: messages, SMS (against a fake WeSendSMS), Google sign-in (against a fake Google) and forms.
//! Nothing here touches the real services.
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

use base64::Engine;
use likizo_lib::*;
use likizo_lib::sms::Gateway;
use rusqlite::{params, Connection};
use serde_json::{json, Value};

fn fresh() -> Connection {
    let mut c = Connection::open_in_memory().unwrap();
    db::migrations::get_migrations().to_latest(&mut c).unwrap();
    c
}

fn put(c: &Connection, key: &str, value: &str) { messaging::put_setting(c, key, value).unwrap(); }

fn employee(c: &Connection, id: &str, name: &str, email: &str, phone: &str, department: &str) {
    c.execute("INSERT INTO employees (id, employee_id, full_name, email, phone, department, status, created_at, updated_at, device_id) VALUES (?1, upper(?1), ?2, ?3, ?4, ?5, 'Active', 'x', 'x', 'local')",
        params![id, name, email, phone, department]).unwrap();
}

fn count(c: &Connection, sql: &str) -> i64 { c.query_row(sql, [], |r| r.get(0)).unwrap() }

/// A tiny web server that answers each connection with the next reply and reports what it was sent.
fn serve(replies: Vec<(u16, Value)>) -> (String, Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        for (status, body) in replies {
            let (mut s, _) = listener.accept().unwrap();
            tx.send(read_request(&mut s)).unwrap();
            let body = body.to_string();
            write!(s, "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
        }
    });
    (base, rx)
}

fn read_request(s: &mut TcpStream) -> String {
    let mut all = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        let n = s.read(&mut buf).unwrap();
        all.extend_from_slice(&buf[..n]);
        let text = String::from_utf8_lossy(&all).to_string();
        if let Some(end) = text.find("\r\n\r\n") {
            let length = text[..end].lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap())).unwrap_or(0);
            if all.len() >= end + 4 + length { return text; }
        }
        if n == 0 { return text; }
    }
}

fn header(request: &str, name: &str) -> String {
    request.lines().find_map(|l| l.split_once(':').filter(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.trim().to_string())).unwrap_or_default()
}

#[test]
fn tanzanian_numbers_are_recognised() {
    for good in ["0712345678", "+255 712 345 678", "255712345678", "712345678", "0612-345-678"] {
        assert!(sms::normalize_msisdn(good).unwrap().starts_with("255"), "{good}");
    }
    for bad in ["", "12345", "+254712345678", "0222123456", "07123456789", "07x2345678"] {
        assert_eq!(sms::normalize_msisdn(bad), None, "{bad}");
    }
}

fn staff() -> Connection {
    let c = fresh();
    employee(&c, "e1", "Asha Juma", "asha@example.com", "0712000001", "Finance");
    employee(&c, "e2", "Baraka Said", "", "0712000002", "Finance");
    employee(&c, "e3", "Neema Paul", "neema@example.com", "", "Sales");
    put(&c, "org_name", "Acme");
    put(&c, "wesend_token", "tok-secret");
    put(&c, "wesend_sender", "ACME");
    c
}

fn draft(kind: &str, department: &str, sms_body: &str) -> messaging::Draft {
    messaging::Draft {
        request_id: "11111111-2222-3333".into(), email: true, sms: true,
        audience: messaging::Audience { kind: kind.into(), department: department.into(), employee_ids: vec![] },
        subject: "Notice for {{employee_name}}".into(), body: "Habari {{employee_name}}".into(), sms_body: sms_body.into(),
    }
}

#[test]
fn composing_queues_only_what_can_be_sent_and_only_once() {
    let mut c = staff();
    let p = messaging::preview(&c, &draft("department", "finance", "Office closed Friday")).unwrap();
    assert_eq!((p.people, p.email_count, p.sms_count), (2, 1, 2));
    assert_eq!(p.no_email, vec!["Baraka Said".to_string()]);
    assert_eq!(p.sample_subject, "Notice for Asha Juma");

    let q = messaging::compose(&mut c, &draft("department", "Finance", "Office closed Friday")).unwrap();
    assert_eq!((q.emails, q.texts), (1, 2));
    // the same text goes out as one submission with one key
    assert_eq!(count(&c, "SELECT COUNT(DISTINCT batch_key) FROM messages"), 1);
    assert_eq!(messaging::sms_outbox(&c).unwrap()[0].count, 2);
    // pressing Send again does nothing
    assert!(messaging::compose(&mut c, &draft("department", "Finance", "Office closed Friday")).unwrap_err().contains("already"));
    assert_eq!(count(&c, "SELECT COUNT(*) FROM email_queue"), 1);
}

#[test]
fn personal_texts_are_separate_submissions() {
    let mut c = staff();
    let q = messaging::compose(&mut c, &draft("everyone", "", "Hi {{employee_name}}")).unwrap();
    assert_eq!((q.emails, q.texts), (2, 2));
    assert_eq!(count(&c, "SELECT COUNT(DISTINCT batch_key) FROM messages"), 2);
}

#[test]
fn a_retry_uses_the_same_key_and_never_claims_delivery() {
    let mut c = staff();
    messaging::compose(&mut c, &draft("department", "Finance", "Office closed Friday")).unwrap();
    let (base, seen) = serve(vec![
        (500, json!({ "error": { "message": "boom" } })),
        (202, json!({ "data": { "id": "0190-abc", "status": "queued", "recipient_count": 2, "sms_units": 2, "cost_tzs": 34 } })),
        (200, json!({ "data": { "id": "0190-abc", "status": "submitted" } })),
    ]);
    let client = sms::Client::new(&base, "tok-secret");

    let batches = messaging::take_sms(&c, None).unwrap();
    let first = messaging::record_sms(&c, &messaging::deliver_sms(&client, batches)).unwrap();
    assert_eq!((first.accepted, first.waiting, first.failed), (0, 1, 0));
    assert_eq!(messaging::sms_outbox(&c).unwrap()[0].status, "queued");
    let sent_first = seen.recv().unwrap();

    let batches = messaging::take_sms(&c, None).unwrap();
    assert_eq!(messaging::record_sms(&c, &messaging::deliver_sms(&client, batches)).unwrap().accepted, 1);
    let sent_again = seen.recv().unwrap();

    assert!(sent_first.starts_with("POST /messages "));
    assert_eq!(header(&sent_first, "authorization"), "Bearer tok-secret");
    let key = header(&sent_first, "idempotency-key");
    assert!((8..=100).contains(&key.len()), "{key}");
    assert_eq!(key, header(&sent_again, "idempotency-key"));
    assert_eq!(sent_first.split("\r\n\r\n").nth(1), sent_again.split("\r\n\r\n").nth(1));
    let body: Value = serde_json::from_str(sent_first.split("\r\n\r\n").nth(1).unwrap()).unwrap();
    assert_eq!(body, json!({ "sender_id": "ACME", "message": "Office closed Friday", "recipients": ["255712000001", "255712000002"] }));
    assert_eq!(messaging::sms_outbox(&c).unwrap()[0].status, "accepted");

    let pending = messaging::pending_sms(&c).unwrap();
    let found = vec![messaging::Checked { provider: pending[0].0.clone(), id: pending[0].1.clone(), status: client.submission(&pending[0].1).unwrap().status, reason: None }];
    messaging::record_statuses(&c, &found).unwrap();
    assert_eq!(messaging::sms_outbox(&c).unwrap()[0].status, "submitted");
}

#[test]
fn a_refused_send_says_why_and_can_be_retried() {
    let mut c = staff();
    messaging::compose(&mut c, &draft("department", "Finance", "Hello")).unwrap();
    let (base, _seen) = serve(vec![(422, json!({ "error": { "message": "The request contains invalid fields.", "details": { "credits": ["Not enough SMS credits."] } } }))]);
    let batches = messaging::take_sms(&c, None).unwrap();
    let s = messaging::record_sms(&c, &messaging::deliver_sms(&sms::Client::new(&base, "t"), batches)).unwrap();
    assert_eq!(s.failed, 1);
    let row = &messaging::sms_outbox(&c).unwrap()[0];
    assert!(row.status == "failed" && row.error.as_deref().unwrap().contains("Not enough SMS credits"));
    assert_eq!(messaging::retry_sms(&c).unwrap(), 2);
    assert_eq!(messaging::take_sms(&c, None).unwrap()[0].key, row.batch);
}

fn pending_leave(c: &mut Connection, employee_id: &str) -> String {
    c.execute("INSERT OR IGNORE INTO leave_types (id, name, created_at, updated_at, device_id) VALUES ('lt', 'Annual', 'x', 'x', 'local')", []).unwrap();
    c.execute("INSERT INTO applications (id, reference, employee_id, leave_type_id, start_date, end_date, reporting_date, days_deducted, status, created_at, updated_at, device_id) VALUES ('app-1', 'LV-1', ?1, 'lt', '2027-03-01', '2027-03-05', '2027-03-08', 5, 'Registered', 'x', 'x', 'local')", params![employee_id]).unwrap();
    "app-1".into()
}

#[test]
fn approval_queues_an_email_and_a_text_when_switched_on() {
    let mut c = staff();
    let id = pending_leave(&mut c, "e1");
    messaging::save_options(&c, &messaging::Options { sms_on_decision: true, reminders: true, send_automatically: true }).unwrap();
    applications::process_decision(&mut c, serde_json::from_value(json!({ "id": id, "decision": "Approved", "reason": null })).unwrap()).unwrap();
    let text: String = c.query_row("SELECT body FROM messages", [], |r| r.get(0)).unwrap();
    assert!(text.contains("Asha Juma") && text.contains("8 Mar 2027") && text.ends_with("Acme"), "{text}");
    // what the automatic send after this decision picks up
    let only = vec![format!("%:{id}")];
    assert_eq!(email::take_queued_matching(&c, Some(&only)).unwrap().len(), 1);
    assert_eq!(messaging::take_sms(&c, Some(&only)).unwrap().len(), 1);
}

#[test]
fn no_text_is_queued_unless_asked_for() {
    let mut c = staff();
    let id = pending_leave(&mut c, "e1");
    applications::process_decision(&mut c, serde_json::from_value(json!({ "id": id, "decision": "Approved", "reason": null })).unwrap()).unwrap();
    assert_eq!(count(&c, "SELECT COUNT(*) FROM messages"), 0);
    assert_eq!(count(&c, "SELECT COUNT(*) FROM email_queue"), 1);
}

#[test]
fn reminders_are_queued_once() {
    let mut c = staff();
    let id = pending_leave(&mut c, "e1");
    c.execute("UPDATE applications SET status = 'Approved' WHERE id = ?1", params![id]).unwrap();
    put(&c, "report_email", "hr@example.com");
    let day = |d: &str| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").unwrap();
    assert_eq!(messaging::queue_reminders(&mut c, day("2027-03-06")).unwrap().returning, 0, "off by default");
    messaging::save_options(&c, &messaging::Options { sms_on_decision: false, reminders: true, send_automatically: true }).unwrap();
    assert_eq!(messaging::queue_reminders(&mut c, day("2027-03-06")).unwrap().returning, 1);
    assert_eq!(messaging::queue_reminders(&mut c, day("2027-03-07")).unwrap().returning, 0);
    assert_eq!(messaging::queue_reminders(&mut c, day("2027-03-10")).unwrap().overdue, 1);
    assert_eq!(count(&c, "SELECT COUNT(*) FROM messages"), 1);
    assert_eq!(count(&c, "SELECT COUNT(*) FROM email_queue WHERE \"to\" = 'hr@example.com'"), 1);
}

// ------------------------------------------------------------- Google
fn id_token(claims: Value) -> String {
    format!("h.{}.s", base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(claims.to_string()))
}

fn param(url: &str, name: &str) -> String {
    url.split(['?', '&']).find_map(|kv| kv.strip_prefix(&format!("{name}="))).unwrap_or("").replace("%3A", ":").replace("%2F", "/")
}

fn visit(address: &str, path: &str) -> String {
    let mut s = TcpStream::connect(address.trim_start_matches("http://")).unwrap();
    write!(s, "GET {path} HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    out
}

#[test]
fn google_sign_in_uses_pkce_and_ignores_forged_replies() {
    let (base, seen) = serve(vec![(200, json!({ "access_token": "a", "id_token": "x.y.z", "scope": "openid email" }))]);
    let ep = google::Endpoints { token: base, ..Default::default() };
    let client = google::ClientConfig { id: "me.apps.googleusercontent.com".into(), secret: "s".into() };
    let mut opened = String::new();
    let (tokens, nonce) = google::authorize(&ep, &client, google::SIGN_IN_SCOPES, false, Duration::from_secs(10), &AtomicBool::new(false), |url| {
        opened = url.to_string();
        let back = param(url, "redirect_uri");
        let state = param(url, "state");
        std::thread::spawn(move || {
            assert!(visit(&back, "/?code=evil&state=guessed").starts_with("HTTP/1.1 400"));
            assert!(visit(&back, &format!("/?code=good%2Fcode&state={state}")).contains("close this tab"));
        });
        Ok(())
    }).unwrap();
    assert_eq!(tokens.access_token, "a");
    assert_eq!(param(&opened, "nonce"), nonce);
    assert_eq!(param(&opened, "code_challenge_method"), "S256");
    let request = seen.recv().unwrap();
    let body = request.split("\r\n\r\n").nth(1).unwrap();
    assert!(body.contains("code=good%2Fcode") && !body.contains("evil"), "{body}");
    let verifier = body.split('&').find_map(|kv| kv.strip_prefix("code_verifier=")).unwrap();
    assert_eq!(google::challenge(verifier), param(&opened, "code_challenge"));
}

#[test]
fn waiting_for_google_can_be_cancelled() {
    let client = google::ClientConfig { id: "i".into(), secret: "s".into() };
    let cancel = AtomicBool::new(false);
    let err = google::authorize(&google::Endpoints::default(), &client, "openid", false, Duration::from_secs(10), &cancel, |_| { cancel.store(true, std::sync::atomic::Ordering::SeqCst); Ok(()) }).unwrap_err();
    assert_eq!(err, "Cancelled.");
}

#[test]
fn identity_tokens_are_checked() {
    let good = json!({ "iss": "https://accounts.google.com", "aud": "me", "nonce": "n", "exp": 2000, "sub": "123", "email": "a@b.co", "email_verified": true });
    assert_eq!(google::identity(&id_token(good.clone()), "me", "n", 1000).unwrap().sub, "123");
    for (field, wrong) in [("iss", json!("https://evil.example")), ("aud", json!("other")), ("nonce", json!("other")), ("exp", json!(10)), ("email_verified", json!(false)), ("sub", json!(""))] {
        let mut bad = good.clone();
        bad[field] = wrong;
        assert!(google::identity(&id_token(bad), "me", "n", 1000).is_err(), "{field}");
    }
}

#[test]
fn google_only_signs_in_a_linked_account() {
    let c = fresh();
    auth::insert_hr_user(&c, "hr@example.com", "correct horse", "Neema", None).unwrap();
    // same email address, but never linked
    let who = google::Identity { sub: "123".into(), email: "hr@example.com".into() };
    assert!(connect::account_for(&c, &who).is_err());
    let id: String = c.query_row("SELECT id FROM users", [], |r| r.get(0)).unwrap();
    connect::link(&c, &id, &who).unwrap();
    assert_eq!(connect::account_for(&c, &who).unwrap().user_id, id);
}

// -------------------------------------------------------------- forms
fn response(id: &str, collected: &str, staff: &str, kind: &str, start: &str, end: &str) -> Value {
    let text = |v: &str| json!({ "textAnswers": { "answers": [{ "value": v }] } });
    json!({ "responseId": id, "lastSubmittedTime": "2027-02-01T08:00:00Z", "respondentEmail": collected,
        "answers": { "q2": text(staff), "q3": text(kind), "q4": text(start), "q5": text(end), "q6": text("Family") } })
}

fn mapping() -> forms::Mapping {
    forms::guess(&[("g", "Gender"), ("q1", "Work email"), ("q2", "Staff number"), ("q3", "Leave type"), ("q4", "Start date"), ("q5", "End date"), ("q6", "Reason")]
        .map(|(id, title)| forms::Question { id: id.into(), title: title.into() }))
}

#[test]
fn questions_are_recognised_by_their_titles() {
    let m = mapping();
    assert_eq!([m.email.as_str(), &m.staff_no, &m.leave_type, &m.start, &m.end, &m.reason], ["q1", "q2", "q3", "q4", "q5", "q6"]);
}

#[test]
fn only_the_editing_address_of_a_form_is_accepted() {
    let id = "1AbCdEfGhIjKlMnOpQrStUvWxYz_-012345";
    assert_eq!(forms::form_id(&format!("https://docs.google.com/forms/d/{id}/edit")).unwrap(), id);
    assert!(forms::form_id("https://docs.google.com/forms/d/e/1FAIpQLSd/viewform").is_err());
    assert!(forms::form_id("https://example.com/").is_err());
}

#[test]
fn a_response_lands_in_intake_once_and_nothing_is_approved() {
    let mut c = staff();
    c.execute("INSERT INTO leave_types (id, name, created_at, updated_at, device_id) VALUES ('lt', 'Annual', 'x', 'x', 'local')", []).unwrap();
    let responses = vec![
        response("r1", "ASHA@example.com", "", "annual", "2027-03-01", "2027-03-05"),
        // a stranger typing a real person's name is not matched to them
        response("r2", "stranger@example.com", "", "Annual", "2027-03-01", "2027-03-02"),
        // email of one person, staff number of another
        response("r3", "asha@example.com", "E2", "Annual", "2027-03-09", "2027-03-01"),
    ];
    let first = forms::import(&mut c, "form-1", &mapping(), &responses).unwrap();
    assert_eq!((first.added, first.known, first.flagged), (3, 0, 2));
    let again = forms::import(&mut c, "form-1", &mapping(), &responses).unwrap();
    assert_eq!((again.added, again.known), (0, 3));

    let items = applications::get_intake_items(&c).unwrap();
    assert_eq!(items.len(), 3);
    let asha = items.iter().find(|i| i.full_name == "Asha Juma").unwrap();
    assert_eq!(asha.employee_pk.as_deref(), Some("e1"));
    assert_eq!((asha.start_date.as_deref(), asha.end_date.as_deref(), asha.expected_days), (Some("2027-03-01"), Some("2027-03-05"), Some(5.0)));
    assert!(asha.note.is_none());
    let stranger = items.iter().find(|i| i.full_name == "stranger@example.com").unwrap();
    assert!(stranger.employee_pk.is_none() && stranger.note.as_deref().unwrap().starts_with("Unknown sender"));
    assert_eq!(count(&c, "SELECT COUNT(*) FROM applications"), 0);
    assert_eq!(count(&c, "SELECT COUNT(*) FROM employees"), 3, "a form never creates an employee");
}

#[test]
fn forms_are_read_page_by_page() {
    let (base, seen) = serve(vec![
        (200, json!({ "responses": [{ "responseId": "a" }], "nextPageToken": "n/2" })),
        (200, json!({ "responses": [{ "responseId": "b" }] })),
    ]);
    let all = forms::fetch_responses(&base, "1AbCdEfGhIjKlMnOpQrStUvWxYz", "at").unwrap();
    assert_eq!(all.len(), 2);
    assert_eq!(header(&seen.recv().unwrap(), "authorization"), "Bearer at");
    assert!(seen.recv().unwrap().contains("pageToken=n%2F2"));
}

#[test]
fn secrets_never_reach_the_screen() {
    let c = staff();
    put(&c, "google_client_secret", "gs");
    put(&c, "google_refresh_token", "rt");
    let shown = serde_json::to_string(&applications::get_settings(&c).unwrap()).unwrap();
    assert!(!shown.contains("tok-secret") && !shown.contains("\"gs\"") && !shown.contains("\"rt\""), "{shown}");
}
