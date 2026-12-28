//! Milestone 1: the sign-in gate, setup guard, lockout and password rules.
use likizo_lib::*;
use rusqlite::Connection;
use serde_json::{json, Value};
use tauri::test::{get_ipc_response, mock_builder, mock_context, noop_assets, MockRuntime, INVOKE_KEY};
use tauri::Manager;

fn fresh() -> Connection {
    let mut c = Connection::open_in_memory().unwrap();
    db::migrations::get_migrations().to_latest(&mut c).unwrap();
    c
}

fn app() -> (tauri::App<MockRuntime>, tauri::WebviewWindow<MockRuntime>) {
    let app = configure(mock_builder()).build(mock_context(noop_assets())).unwrap();
    app.state::<DbState>().attach(fresh());
    let webview = tauri::WebviewWindowBuilder::new(&app, "main", Default::default()).build().unwrap();
    (app, webview)
}

fn call(w: &tauri::WebviewWindow<MockRuntime>, cmd: &str, args: Value) -> Result<Value, String> {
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

fn setup_args() -> Value {
    json!({ "admin": { "fullName": "Neema HR", "email": "hr@example.com", "password": "correct horse", "position": "HR Officer",
        "phone": "0700000000", "address": "Dar es Salaam", "avatar": null, "termsVersion": "test" } })
}
fn sign_in(w: &tauri::WebviewWindow<MockRuntime>) -> Result<Value, String> {
    call(w, "login", json!({ "email": "hr@example.com", "password": "correct horse" }))
}

#[test]
fn commands_are_refused_until_signed_in() {
    let (_app, w) = app();
    call(&w, "create_admin", setup_args()).unwrap();
    // one of each kind: reading, writing, settings, backup, async mail
    for (cmd, args) in [
        ("get_employees", json!({})),
        ("get_settings", json!({})),
        ("save_settings", json!({ "settings": [] })),
        ("process_decision", json!({ "req": { "id": "x", "decision": "Approved", "reason": null } })),
        ("restore_backup", json!({ "fileName": "x", "passphrase": "x" })),
        ("process_email_queue", json!({})),
        ("change_password", json!({ "oldPassword": "a", "newPassword": "b" })),
    ] {
        assert_eq!(call(&w, cmd, args).unwrap_err(), session::NOT_SIGNED_IN, "{cmd}");
    }
    sign_in(&w).unwrap();
    assert!(call(&w, "get_employees", json!({})).is_ok());
    call(&w, "logout", json!({})).unwrap();
    assert_eq!(call(&w, "get_employees", json!({})).unwrap_err(), session::NOT_SIGNED_IN);
}

#[test]
fn profile_changes_apply_to_the_signed_in_user_and_are_audited_to_them() {
    let (_app, w) = app();
    call(&w, "create_admin", setup_args()).unwrap();
    let me = sign_in(&w).unwrap();
    // a user id sent by the screen is ignored
    call(&w, "update_profile", json!({ "userId": "someone-else", "fullName": "Neema Mushi" })).unwrap();
    assert_eq!(sign_in(&w).unwrap()["full_name"], "Neema Mushi");
    assert!(call(&w, "change_password", json!({ "oldPassword": "correct horse", "newPassword": "short" })).unwrap_err().contains("at least 8"));
    call(&w, "change_password", json!({ "oldPassword": "correct horse", "newPassword": "battery staple" })).unwrap();
    // audit entries carry the signed-in person, not "system"
    call(&w, "set_accrual_enabled", json!({ "enabled": true })).unwrap();
    let actor: String = _app.state::<DbState>().read_for_test(|c| c.query_row("SELECT user_id FROM audit_log WHERE action = 'ACCRUAL_ENABLED'", [], |r| r.get(0)).unwrap());
    assert_eq!(actor, me["user_id"].as_str().unwrap());
}

#[test]
fn setup_runs_only_once_and_checks_the_password() {
    let c = fresh();
    assert!(auth::insert_hr_user(&c, "a@x.com", "short", "A", None).is_err());
    assert!(auth::insert_hr_user(&c, "a@x.com", &"x".repeat(129), "A", None).is_err());
    assert!(!auth::is_setup_complete(&c).unwrap());
    auth::insert_hr_user(&c, "a@x.com", "long enough", "A", None).unwrap();
    let again = auth::insert_hr_user(&c, "b@x.com", "long enough", "B", None).unwrap_err();
    assert!(again.contains("already set up"), "{again}");
}

#[test]
fn repeated_wrong_passwords_pause_sign_in() {
    let c = fresh();
    auth::insert_hr_user(&c, "a@x.com", "long enough", "A", None).unwrap();
    for _ in 0..4 {
        assert_eq!(auth::login(&c, "a@x.com", "nope").err().unwrap(), "Invalid email or password");
    }
    assert!(auth::login(&c, "a@x.com", "nope").err().unwrap().contains("Too many failed attempts"));
    // even the right password waits
    assert!(auth::login(&c, "a@x.com", "long enough").err().unwrap().contains("Too many"));
    c.execute("UPDATE users SET locked_until = '2000-01-01T00:00:00+00:00'", []).unwrap();
    assert!(auth::login(&c, "a@x.com", "long enough").is_ok());
    let failed: i64 = c.query_row("SELECT failed_logins FROM users", [], |r| r.get(0)).unwrap();
    assert_eq!(failed, 0);
}
