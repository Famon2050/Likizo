//! Milestone 6: getting data back, and the checks in front of backups and the mail server.
use std::fs;
use std::path::PathBuf;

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

const PASS: &str = "correct horse battery";

fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("likizo-m6-{}-{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn employees(c: &Connection) -> i64 {
    c.query_row("SELECT COUNT(*) FROM employees", [], |r| r.get(0)).unwrap()
}

/// A backup of one employee made on "another computer".
fn backup_elsewhere(dir: &std::path::Path) -> PathBuf {
    let c = dbops::open_db(&dir.join("other.db"), "key-of-the-old-computer").unwrap();
    c.execute("INSERT INTO employees (id, employee_id, full_name, status, created_at, updated_at, device_id) VALUES ('1', 'E1', 'Amina Hassan', 'Active', 'x', 'x', 'local')", []).unwrap();
    PathBuf::from(backup::create_backup(&c, dir, PASS).unwrap().path)
}

#[test]
fn a_backup_replaces_a_database_whose_key_is_lost_and_keeps_the_old_file() {
    let dir = temp_dir("lost-key");
    let made = backup_elsewhere(&dir);
    let db = dir.join("likizo.db");
    drop(dbops::open_db(&db, "the-lost-key").unwrap());
    let before = fs::read(&db).unwrap();
    assert!(dbops::open_db(&db, "a-new-key").is_err());

    // a wrong passphrase leaves everything as it was
    assert!(backup::install(&db, &made, "not the passphrase", "a-new-key").is_err());
    assert_eq!(fs::read(&db).unwrap(), before);

    let (restored, previous) = backup::install(&db, &made, PASS, "a-new-key").unwrap();
    assert_eq!(employees(&restored), 1);
    assert_eq!(fs::read(previous).unwrap(), before);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn restoring_without_signing_in_is_refused_once_there_is_an_account() {
    let (_app, w) = app();
    // nothing to protect yet
    assert!(call(&w, "list_recovery_backups", json!({})).is_ok());
    assert_eq!(call(&w, "get_startup_state", json!({})).unwrap(), Value::Null);

    call(&w, "create_admin", setup_args()).unwrap();
    for (cmd, args) in [("list_recovery_backups", json!({})), ("restore_at_start", json!({ "fileName": "x.likizobak", "passphrase": PASS }))] {
        assert!(call(&w, cmd, args).unwrap_err().contains("already has an account"), "{cmd}");
    }
}

#[test]
fn a_backup_needs_the_account_password() {
    let (_app, w) = app();
    call(&w, "create_admin", setup_args()).unwrap();
    sign_in(&w).unwrap();
    for (cmd, args) in [
        ("create_backup", json!({ "passphrase": PASS, "password": "wrong" })),
        ("restore_backup", json!({ "fileName": "x.likizobak", "passphrase": PASS, "password": "wrong" })),
    ] {
        assert_eq!(call(&w, cmd, args).unwrap_err(), "Incorrect password.", "{cmd}");
    }
}

#[test]
fn changing_the_mail_server_needs_the_password_once_recovery_is_set_up() {
    let (app, w) = app();
    call(&w, "create_admin", setup_args()).unwrap();
    sign_in(&w).unwrap();
    let save = |host: &str, password: Option<&str>| call(&w, "save_settings", json!({
        "settings": [{ "key": "smtp_host", "value": host }, { "key": "smtp_pass", "value": "app password" }], "password": password }));
    save("smtp.first.example", None).unwrap();
    app.state::<DbState>().read_for_test(|c| {
        c.execute("UPDATE settings SET value = 'done' WHERE key = 'setup_step'", []).unwrap();
        c.execute("UPDATE users SET recovery_email = 'r@example.org', recovery_verified_at = 'now'", []).unwrap();
    });

    assert!(save("smtp.attacker.example", None).unwrap_err().contains("recovery codes"));
    assert_eq!(save("smtp.attacker.example", Some("wrong")).unwrap_err(), "Incorrect password.");
    save("smtp.first.example", None).unwrap(); // not a change
    save("smtp.second.example", Some("correct horse")).unwrap();
}
