//! The linked phone. The computer shows a code holding a mailbox number and a key; the phone scans it.
//! Everything that passes through the relay is locked with that key (AES-256-GCM) before it leaves.
use aes_gcm::{aead::Aead, Aes256Gcm, KeyInit, Nonce};
use base64::{engine::general_purpose::STANDARD, engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::connect::blocking;
use crate::State;

pub const RELAY: &str = "https://bzaacwhmhobrhmyrdvfi.supabase.co/functions/v1/relay";

fn err(e: impl std::fmt::Display) -> String { e.to_string() }

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Link { pub mailbox: String, pub key: String, pub name: String, pub linked_at: String, pub last_sent: String }

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status { linked: bool, name: String, linked_at: String, last_sent: String }

pub fn seal(key: &str, value: &Value) -> Result<String, String> {
    let cipher = Aes256Gcm::new_from_slice(&URL_SAFE_NO_PAD.decode(key).map_err(err)?).map_err(err)?;
    let iv: [u8; 12] = rand::random();
    let mut out = iv.to_vec();
    out.extend(cipher.encrypt(&Nonce::from(iv), value.to_string().as_bytes()).map_err(|_| "Could not lock the data.".to_string())?);
    Ok(STANDARD.encode(out))
}

pub fn unseal(key: &str, text: &str) -> Result<Value, String> {
    let bad = || "That message was not from your phone.".to_string();
    let cipher = Aes256Gcm::new_from_slice(&URL_SAFE_NO_PAD.decode(key).map_err(err)?).map_err(err)?;
    let bytes = STANDARD.decode(text).map_err(|_| bad())?;
    if bytes.len() < 13 { return Err(bad()); }
    let iv: [u8; 12] = bytes[..12].try_into().map_err(|_| bad())?;
    let plain = cipher.decrypt(&Nonce::from(iv), &bytes[12..]).map_err(|_| bad())?;
    serde_json::from_slice(&plain).map_err(|_| bad())
}

/// A new mailbox and key, and the text the code on screen holds.
pub fn new_link() -> (Link, String) {
    let mailbox: String = rand::random::<[u8; 16]>().iter().map(|b| format!("{b:02x}")).collect();
    let key = URL_SAFE_NO_PAD.encode(rand::random::<[u8; 32]>());
    let code = format!("likizo1.{mailbox}.{key}");
    (Link { mailbox, key, ..Link::default() }, code)
}

fn relay(base: &str, mailbox: &str, slot: &str, body: Option<&str>) -> Result<Option<String>, String> {
    let offline = "Could not reach the phone service. Check the internet and try again.";
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(40))).http_status_as_error(false).max_redirects(0).build().into();
    let mut sent = json!({ "box": mailbox, "slot": slot });
    if let Some(b) = body { sent["body"] = json!(b); }
    let mut reply = agent.post(base).send_json(&sent).map_err(|_| offline.to_string())?;
    let status = reply.status().as_u16();
    let got: Value = reply.body_mut().read_json().map_err(|_| offline.to_string())?;
    if status != 200 { return Err(got.get("error").and_then(Value::as_str).unwrap_or(offline).to_string()); }
    Ok(got.get("body").and_then(Value::as_str).map(str::to_string))
}

fn rows(c: &Connection, sql: &str, names: &[&str]) -> Result<Vec<Value>, String> {
    let mut stmt = c.prepare(sql).map_err(err)?;
    let found = stmt.query_map([], |r| {
        let mut row = serde_json::Map::new();
        for (i, name) in names.iter().enumerate() {
            let value = match r.get_ref(i)? {
                rusqlite::types::ValueRef::Integer(n) => json!(n),
                rusqlite::types::ValueRef::Real(n) => json!(n),
                rusqlite::types::ValueRef::Text(t) => json!(String::from_utf8_lossy(t)),
                _ => Value::Null,
            };
            row.insert((*name).to_string(), value);
        }
        Ok(Value::Object(row))
    }).map_err(err)?;
    found.collect::<Result<_, _>>().map_err(err)
}

fn setting(c: &Connection, key: &str) -> String {
    c.query_row("SELECT value FROM settings WHERE key = ?1 AND deleted_at IS NULL", params![key], |r| r.get(0)).unwrap_or_default()
}

fn put(c: &Connection, key: &str, value: &str) -> Result<(), String> {
    c.execute(
        "INSERT INTO settings (key, value, created_at, updated_at, device_id) VALUES (?1, ?2, ?3, ?3, 'local') ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at, deleted_at = NULL",
        params![key, value, chrono::Utc::now().to_rfc3339()],
    ).map_err(err)?;
    Ok(())
}

fn saved(c: &Connection, key: &str) -> Option<Link> { serde_json::from_str::<Link>(&setting(c, key)).ok().filter(|l| !l.mailbox.is_empty()) }

fn note(c: &Connection, user: &str, action: &str, details: &str) -> Result<(), String> {
    let now = chrono::Utc::now().to_rfc3339();
    c.execute(
        "INSERT INTO audit_log (id, user_id, action, entity, entity_id, details, created_at, updated_at, device_id) VALUES (?1, ?2, ?3, 'phone', '', ?4, ?5, ?5, 'local')",
        params![uuid::Uuid::now_v7().to_string(), user, action, details, now],
    ).map_err(err)?;
    Ok(())
}

/// What the phone is given: enough to look things up while away. No passwords, settings or documents.
pub fn snapshot(c: &Connection) -> Result<Value, String> {
    let employees = rows(c,
        "SELECT e.id, e.employee_id, e.full_name, e.department, e.designation, l.name, e.status, e.email, e.phone
         FROM employees e LEFT JOIN locations l ON l.id = e.location_id WHERE e.deleted_at IS NULL ORDER BY e.full_name",
        &["id", "code", "name", "department", "designation", "location", "status", "email", "phone"])?;
    let balances = rows(c,
        "SELECT g.employee_id, t.name, ROUND(SUM(g.amount), 2) FROM ledger_entries g JOIN leave_types t ON t.id = g.leave_type_id
         WHERE g.deleted_at IS NULL AND t.deleted_at IS NULL GROUP BY g.employee_id, t.id ORDER BY t.name",
        &["employee", "type", "days"])?;
    let leave = rows(c,
        "SELECT a.reference, a.employee_id, t.name, a.start_date, a.end_date, a.days_deducted, a.status
         FROM applications a LEFT JOIN leave_types t ON t.id = a.leave_type_id
         WHERE a.deleted_at IS NULL AND (a.end_date >= date('now', 'localtime', '-60 days') OR a.status = 'Registered') ORDER BY a.start_date",
        &["reference", "employee", "type", "start", "end", "days", "status"])?;
    let holidays = rows(c,
        "SELECT name, date FROM holidays WHERE deleted_at IS NULL AND date >= date('now', 'localtime') ORDER BY date LIMIT 20",
        &["name", "date"])?;
    Ok(json!({ "v": 1, "at": chrono::Utc::now().to_rfc3339(), "organisation": setting(c, "org_name"), "employees": employees, "balances": balances, "leave": leave, "holidays": holidays }))
}

/// Locks the records and leaves them for the phone. The database is not held while the network is used.
async fn deliver<R: tauri::Runtime>(app: &tauri::AppHandle<R>, link: &Link) -> Result<String, String> {
    use tauri::Manager;
    let data = app.state::<crate::DbState>().read(snapshot)?;
    let (mailbox, locked) = (link.mailbox.clone(), seal(&link.key, &data)?);
    blocking(move || relay(RELAY, &mailbox, "data", Some(&locked))).await?;
    Ok(chrono::Utc::now().to_rfc3339())
}

#[tauri::command]
pub fn phone_status(state: State<'_>) -> Result<Status, String> {
    state.read(|c| {
        let link = saved(c, "phone_link");
        let linked = link.is_some();
        let l = link.unwrap_or_default();
        Ok(Status { linked, name: l.name, linked_at: l.linked_at, last_sent: l.last_sent })
    })
}

/// Returns the text to draw as the code. A new one each time, so an old photo of the screen is useless.
#[tauri::command]
pub fn phone_start_link(state: State<'_>) -> Result<String, String> {
    state.require_user()?;
    let (link, code) = new_link();
    state.read(|c| put(c, "phone_pending", &serde_json::to_string(&link).map_err(err)?))?;
    Ok(code)
}

/// Looks for the phone's answer. Gives its name once it has linked.
#[tauri::command]
pub async fn phone_check_link<R: tauri::Runtime>(app: tauri::AppHandle<R>) -> Result<Option<String>, String> {
    use tauri::Manager;
    let user = app.state::<crate::DbState>().require_user()?;
    let Some(mut link) = app.state::<crate::DbState>().read(|c| Ok(saved(c, "phone_pending")))? else { return Ok(None) };
    let mailbox = link.mailbox.clone();
    let Some(text) = blocking(move || relay(RELAY, &mailbox, "hello", None)).await? else { return Ok(None) };
    let hello = unseal(&link.key, &text)?;
    link.name = hello.get("device").and_then(Value::as_str).unwrap_or("Phone").chars().take(60).collect();
    link.linked_at = chrono::Utc::now().to_rfc3339();
    link.last_sent = deliver(&app, &link).await?;
    app.state::<crate::DbState>().read(|c| {
        put(c, "phone_link", &serde_json::to_string(&link).map_err(err)?)?;
        put(c, "phone_pending", "")?;
        note(c, &user, "PHONE_LINKED", &link.name)
    })?;
    Ok(Some(link.name))
}

/// Sends the latest records. Does nothing when no phone is linked.
#[tauri::command]
pub async fn phone_send<R: tauri::Runtime>(app: tauri::AppHandle<R>) -> Result<bool, String> {
    use tauri::Manager;
    app.state::<crate::DbState>().require_user()?;
    let Some(mut link) = app.state::<crate::DbState>().read(|c| Ok(saved(c, "phone_link")))? else { return Ok(false) };
    link.last_sent = deliver(&app, &link).await?;
    app.state::<crate::DbState>().read(|c| {
        // not if it was unlinked while sending
        if saved(c, "phone_link").is_some_and(|now| now.mailbox == link.mailbox) { put(c, "phone_link", &serde_json::to_string(&link).map_err(err)?)?; }
        Ok(())
    })?;
    Ok(true)
}

/// Tells the phone to erase its copy, and forgets it. The computer forgets even when there is no internet.
#[tauri::command]
pub async fn phone_unlink<R: tauri::Runtime>(app: tauri::AppHandle<R>) -> Result<bool, String> {
    use tauri::Manager;
    let user = app.state::<crate::DbState>().require_user()?;
    let Some(link) = app.state::<crate::DbState>().read(|c| Ok(saved(c, "phone_link")))? else { return Ok(true) };
    let (mailbox, locked) = (link.mailbox.clone(), seal(&link.key, &json!({ "unlinked": true }))?);
    let told = blocking(move || relay(RELAY, &mailbox, "data", Some(&locked))).await.is_ok();
    app.state::<crate::DbState>().read(|c| {
        put(c, "phone_link", "")?;
        put(c, "phone_pending", "")?;
        note(c, &user, "PHONE_UNLINKED", &link.name)
    })?;
    Ok(told)
}
