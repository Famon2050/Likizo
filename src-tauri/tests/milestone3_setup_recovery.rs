//! Milestone 3: the seven-step setup and getting back in after forgetting the password.
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::mpsc;

use likizo_lib::*;
use rusqlite::Connection;
use serde_json::{json, Value};
use tauri::test::{get_ipc_response, mock_builder, mock_context, noop_assets, MockRuntime, INVOKE_KEY};
use tauri::Manager;

type Window = tauri::WebviewWindow<MockRuntime>;

fn app() -> (tauri::App<MockRuntime>, Window) {
    let mut c = Connection::open_in_memory().unwrap();
    db::migrations::get_migrations().to_latest(&mut c).unwrap();
    let app = configure(mock_builder()).build(mock_context(noop_assets())).unwrap();
    app.state::<DbState>().attach(c);
    let webview = tauri::WebviewWindowBuilder::new(&app, "main", Default::default()).build().unwrap();
    (app, webview)
}

fn call(w: &Window, cmd: &str, args: Value) -> Result<Value, String> {
    let request = tauri::webview::InvokeRequest {
        cmd: cmd.into(),
        callback: tauri::ipc::CallbackFn(0),
        error: tauri::ipc::CallbackFn(1),
        url: "tauri://localhost".parse().unwrap(),
        body: tauri::ipc::InvokeBody::Json(args),
        headers: Default::default(),
        invoke_key: INVOKE_KEY.to_string(),
    };
    get_ipc_response(w, request)
        .map(|b| b.deserialize::<Value>().unwrap())
        .map_err(|e| e.as_str().map(str::to_string).unwrap_or_else(|| e.to_string()))
}

/// A tiny mail server: accepts everything and hands each received message to the test.
fn mail_server() -> (u16, mpsc::Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut out = stream;
            out.write_all(b"220 test\r\n").ok();
            let (mut data, mut in_data, mut line) = (String::new(), false, String::new());
            loop {
                line.clear();
                if reader.read_line(&mut line).unwrap_or(0) == 0 { break; }
                if in_data {
                    if line == ".\r\n" { in_data = false; tx.send(std::mem::take(&mut data)).ok(); out.write_all(b"250 ok\r\n").ok(); }
                    else { data.push_str(&line); }
                    continue;
                }
                let reply: &[u8] = if line.starts_with("DATA") { in_data = true; b"354 go\r\n" }
                    else if line.starts_with("QUIT") { b"221 bye\r\n" } else { b"250 ok\r\n" };
                if out.write_all(reply).is_err() { break; }
            }
        }
    });
    (port, rx)
}

fn code_in(mail: &str) -> String {
    let after = mail.split("Your Likizo code is ").nth(1).expect("code in mail");
    after.chars().take(6).collect()
}

const PASSWORD: &str = "correct horse";

fn admin() -> Value {
    json!({ "admin": { "fullName": "Neema HR", "email": "neema@example.com", "password": PASSWORD, "position": "HR Officer",
        "phone": "0700000000", "address": "Dar es Salaam", "avatar": null, "termsVersion": "test-1" } })
}
fn login(w: &Window, password: &str) -> Result<Value, String> {
    call(w, "login", json!({ "email": "neema@example.com", "password": password }))
}
fn organisation() -> Value {
    json!({ "org": { "name": "PRSL", "location": "Dar es Salaam", "email": "office@prsl.example", "licenceNo": "L-42",
        "logo": "data:image/png;base64,iVBORw0KGgo=" } })
}
fn state(w: &Window) -> Value { call(w, "get_setup_state", json!({})).unwrap() }

/// Runs all seven steps and returns the printed code.
fn set_up(w: &Window, port: u16, mails: &mpsc::Receiver<String>) -> String {
    call(w, "create_admin", admin()).unwrap();
    login(w, PASSWORD).unwrap();
    call(w, "save_organisation", organisation()).unwrap();
    call(w, "save_settings", json!({ "settings": [
        { "key": "smtp_host", "value": "127.0.0.1" }, { "key": "smtp_port", "value": port.to_string() },
        { "key": "smtp_encryption", "value": "none" }, { "key": "smtp_from_email", "value": "office@prsl.example" },
    ] })).unwrap();
    call(w, "send_test_email", json!({ "to": "office@prsl.example" })).unwrap();
    assert!(mails.recv().unwrap().contains("Content-ID: <org-logo>"), "the logo travels with the message");
    call(w, "advance_setup", json!({ "step": 5 })).unwrap();

    call(w, "start_recovery_email", json!({ "password": PASSWORD, "address": "backup@other.example" })).unwrap();
    let code = code_in(&mails.recv().unwrap());
    call(w, "confirm_recovery_email", json!({ "code": code })).unwrap();
    call(w, "set_security_question", json!({ "password": PASSWORD, "question": "First school attended?", "answer": "Uhuru  Primary" })).unwrap();
    let printed = call(w, "new_recovery_code", json!({ "password": PASSWORD })).unwrap().as_str().unwrap().to_string();
    for step in [6, 7] { call(w, "advance_setup", json!({ "step": step })).unwrap(); }
    for cmd in ["seed_locations", "seed_leave_types", "seed_email_templates"] { call(w, cmd, json!({})).unwrap(); }
    call(w, "generate_holidays", json!({ "year": 2027 })).unwrap();
    call(w, "finish_setup", json!({})).unwrap();
    printed
}

#[test]
fn a_fresh_install_completes_all_seven_steps() {
    let (app, w) = app();
    let (port, mails) = mail_server();
    set_up(&w, port, &mails);
    let s = state(&w);
    assert_eq!(s["complete"], true);
    assert_eq!(s["orgName"], "PRSL");
    assert_eq!(s["licenceNo"], "L-42");
    assert_eq!(s["recovery"]["emailVerified"], true);
    assert_eq!(s["recovery"]["hasPrintedCode"], true);
    // only hashes are stored
    let stored: String = app.state::<DbState>().read_for_test(|c| c.query_row("SELECT recovery_code_hash || security_answer_hash FROM users", [], |r| r.get(0)).unwrap());
    assert!(stored.starts_with("$argon2"));
    let terms: String = app.state::<DbState>().read_for_test(|c| c.query_row("SELECT terms_version || terms_accepted_at FROM users", [], |r| r.get(0)).unwrap());
    assert!(terms.starts_with("test-1"));
}

#[test]
fn closing_the_app_resumes_where_setup_stopped_and_old_installs_count_as_done() {
    let (app, w) = app();
    call(&w, "create_admin", admin()).unwrap();
    assert!(call(&w, "create_admin", admin()).unwrap_err().contains("already set up"));
    assert_eq!(call(&w, "get_setup_state", json!({})).unwrap_err(), session::NOT_SIGNED_IN);
    login(&w, PASSWORD).unwrap();
    assert_eq!(state(&w)["step"], 3);
    assert!(call(&w, "advance_setup", json!({ "step": 6 })).unwrap_err().contains("organisation"));
    assert!(call(&w, "finish_setup", json!({})).is_err());
    call(&w, "save_organisation", organisation()).unwrap();
    // email and recovery can be left for later
    call(&w, "advance_setup", json!({ "step": 6 })).unwrap();
    call(&w, "advance_setup", json!({ "step": 4 })).unwrap();
    assert_eq!(state(&w)["step"], 6, "going back does not lose progress");
    assert_eq!(state(&w)["complete"], false);

    app.state::<DbState>().read_for_test(|c| c.execute("DELETE FROM settings WHERE key = 'setup_step'", []).unwrap());
    assert_eq!(state(&w)["complete"], true);
}

#[test]
fn recovery_email_must_be_a_different_address_and_needs_the_password() {
    let (_app, w) = app();
    let (port, _mails) = mail_server();
    call(&w, "create_admin", admin()).unwrap();
    login(&w, PASSWORD).unwrap();
    call(&w, "save_organisation", organisation()).unwrap();
    call(&w, "save_settings", json!({ "settings": [{ "key": "smtp_host", "value": "127.0.0.1" }, { "key": "smtp_port", "value": port.to_string() }, { "key": "smtp_encryption", "value": "none" }, { "key": "smtp_from_email", "value": "office@prsl.example" }] })).unwrap();
    for address in ["NEEMA@example.com", "office@prsl.example"] {
        let e = call(&w, "start_recovery_email", json!({ "password": PASSWORD, "address": address })).unwrap_err();
        assert!(e.contains("different"), "{e}");
    }
    assert!(call(&w, "new_recovery_code", json!({ "password": "wrong password" })).unwrap_err().contains("Incorrect password"));
}

#[test]
fn a_locked_out_user_gets_back_in_with_an_emailed_code() {
    let (app, w) = app();
    let (port, mails) = mail_server();
    set_up(&w, port, &mails);
    call(&w, "logout", json!({})).unwrap();
    for _ in 0..5 { let _ = login(&w, "forgotten"); }
    assert!(login(&w, PASSWORD).unwrap_err().contains("Too many"));

    let who = json!({ "email": "neema@example.com" });
    let options = call(&w, "get_recovery_options", who.clone()).unwrap();
    assert_eq!(options["emailHint"], "ba•••@other.example");
    // the set-up run just used a code; step past the one-a-minute rule
    app.state::<DbState>().read_for_test(|c| c.execute("UPDATE recovery_codes SET created_at = '2000-01-01T00:00:00+00:00'", []).unwrap());
    call(&w, "request_reset_code", who.clone()).unwrap();
    let code = code_in(&mails.recv().unwrap());
    assert!(call(&w, "request_reset_code", who).unwrap_err().contains("Wait a minute"));

    let reset = |code: &str, password: &str| call(&w, "reset_with_email_code", json!({ "email": "neema@example.com", "code": code, "newPassword": password }));
    let wrong = if code == "000000" { "000001" } else { "000000" };
    assert!(reset(wrong, "brand new password").unwrap_err().contains("wrong or has expired"));
    assert!(reset(&code, PASSWORD).unwrap_err().contains("not used"), "old password refused");
    reset(&code, "brand new password").unwrap();
    assert!(reset(&code, "another new password").is_err(), "a code works once");
    login(&w, "brand new password").unwrap();
}

#[test]
fn a_locked_out_user_gets_back_in_with_the_printed_code_and_answer() {
    let (_app, w) = app();
    let (port, mails) = mail_server();
    let printed = set_up(&w, port, &mails);
    call(&w, "logout", json!({})).unwrap();
    let reset = |code: &str, answer: &str| call(&w, "reset_with_recovery_code", json!({ "email": "neema@example.com", "code": code, "answer": answer, "newPassword": "brand new password" }));
    assert!(reset(&printed, "wrong school").is_err());
    assert!(reset("AAAA-AAAA-AAAA-AAAA", "uhuru primary").is_err());
    // typed back in lower case, without dashes, with a differently spaced answer
    reset(&printed.to_lowercase().replace('-', " "), " uhuru primary ").unwrap();
    assert!(reset(&printed, "uhuru primary").is_err(), "a printed code works once");
    login(&w, "brand new password").unwrap();
    assert_eq!(state(&w)["recovery"]["hasPrintedCode"], false);
}

#[test]
fn codes_expire_and_allow_few_tries_and_the_last_five_passwords_cannot_return() {
    let mut c = Connection::open_in_memory().unwrap();
    db::migrations::get_migrations().to_latest(&mut c).unwrap();
    auth::insert_hr_user(&c, "a@x.co", "password-0", "A", None).unwrap();
    let id: String = c.query_row("SELECT id FROM users", [], |r| r.get(0)).unwrap();
    c.execute("UPDATE users SET recovery_email = 'b@y.co', recovery_verified_at = 'x'", []).unwrap();
    let step_past_limits = |c: &Connection| { c.execute("UPDATE recovery_codes SET created_at = '2000-01-01T00:00:00+00:00'", []).unwrap(); };

    let mail = account::start_reset(&c, "a@x.co").unwrap();
    c.execute("UPDATE recovery_codes SET expires_at = '2000-01-01T00:00:00+00:00'", []).unwrap();
    assert!(account::reset_with_email_code(&mut c, "a@x.co", &mail.code, "password-new").is_err());

    step_past_limits(&c);
    let mail = account::start_reset(&c, "a@x.co").unwrap();
    let wrong = if mail.code == "000000" { "000001" } else { "000000" };
    for _ in 0..5 { assert!(account::reset_with_email_code(&mut c, "a@x.co", wrong, "password-new").is_err()); }
    assert!(account::reset_with_email_code(&mut c, "a@x.co", &mail.code, "password-new").is_err(), "too many tries");

    for n in 1..=5 { auth::change_password(&c, &id, &format!("password-{}", n - 1), &format!("password-{n}")).unwrap(); }
    assert!(auth::change_password(&c, &id, "password-5", "password-1").is_err());
    auth::change_password(&c, &id, "password-5", "password-0").unwrap();
}
