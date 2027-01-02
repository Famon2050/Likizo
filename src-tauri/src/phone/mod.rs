//! The linked phone. The computer shows a code holding a mailbox number and a key; the phone scans it.
//! Everything that passes through the relay is locked with that key (AES-256-GCM) before it leaves.
use aes_gcm::{aead::Aead, Aes256Gcm, KeyInit, Nonce};
use base64::{engine::general_purpose::STANDARD, engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::connect::blocking;
use crate::{applications, State};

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
        "SELECT a.id, a.reference, a.employee_id, t.name, a.start_date, a.end_date, a.days_deducted, a.status
         FROM applications a LEFT JOIN leave_types t ON t.id = a.leave_type_id
         WHERE a.deleted_at IS NULL AND (a.end_date >= date('now', 'localtime', '-60 days') OR a.status = 'Registered') ORDER BY a.start_date",
        &["id", "reference", "employee", "type", "start", "end", "days", "status"])?;
    let holidays = rows(c,
        "SELECT name, date FROM holidays WHERE deleted_at IS NULL AND date >= date('now', 'localtime') ORDER BY date LIMIT 20",
        &["name", "date"])?;
    let types = rows(c, "SELECT id, name FROM leave_types WHERE deleted_at IS NULL ORDER BY name", &["id", "name"])?;
    let done: Vec<Done> = done_list(c);
    let recent = &done[done.len().saturating_sub(200)..];
    Ok(json!({ "v": 1, "at": chrono::Utc::now().to_rfc3339(), "organisation": setting(c, "org_name"), "employees": employees, "balances": balances, "leave": leave, "holidays": holidays, "types": types, "done": recent }))
}

/// Something asked for on the phone while away.
#[derive(Deserialize, Default, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Op {
    pub id: String,
    /// "decide" or "intake"
    pub kind: String,
    pub at: String,
    pub application: String,
    pub decision: String,
    pub reason: String,
    pub employee: String,
    pub leave_type: String,
    pub start: String,
    pub end: String,
    /// for an intake: also register and approve it
    pub grant: bool,
}

/// What became of it, sent back to the phone.
#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Done { pub id: String, pub ok: bool, pub message: String }

fn done_list(c: &Connection) -> Vec<Done> { serde_json::from_str(&setting(c, "phone_done")).unwrap_or_default() }

fn decide(c: &mut Connection, op: &Op) -> Result<(String, Option<String>), String> {
    let reason = Some(op.reason.trim().to_string()).filter(|r| !r.is_empty());
    let now: String = c.query_row("SELECT status FROM applications WHERE id = ?1 AND deleted_at IS NULL", params![op.application], |r| r.get(0))
        .map_err(|_| "That request is no longer on the computer.".to_string())?;
    // what was decided at the desk is never overturned by an older choice on the phone
    if now != "Registered" { return Err(format!("Not changed: it is already {} on the computer.", now.to_lowercase())); }
    applications::process_decision(c, applications::DecisionRequest { id: op.application.clone(), decision: op.decision.clone(), reason })?;
    Ok((if op.decision == "Approved" { "Granted." } else { "Rejected." }.to_string(), Some(op.application.clone())))
}

fn intake(c: &mut Connection, op: &Op) -> Result<(String, Option<String>), String> {
    let (code, name): (String, String) = c.query_row("SELECT employee_id, full_name FROM employees WHERE id = ?1 AND deleted_at IS NULL", params![op.employee], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(|_| "That employee is no longer on the computer.".to_string())?;
    let day = |d: &str| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").map_err(|_| "A date is missing.".to_string());
    let (start, end) = (day(&op.start)?, day(&op.end)?);
    if end < start { return Err("The end date is before the start date.".into()); }
    applications::log_intake(c, applications::NewIntake {
        first_name: name, middle_name: None, last_name: String::new(), employee_id: Some(code.clone()), location_id: None, designation: None,
        leave_type_id: Some(op.leave_type.clone()), reason: Some(op.reason.trim().chars().take(500).collect()), expected_days: Some(((end - start).num_days() + 1) as f64),
        received_via: "Phone".into(), start_date: Some(op.start.clone()), end_date: Some(op.end.clone()), message_key: None,
    })?;
    if !op.grant { return Ok(("Added to Intake.".into(), None)); }

    let item: String = c.query_row("SELECT id FROM intake_items WHERE employee_id = ?1 ORDER BY id DESC LIMIT 1", params![code], |r| r.get(0)).map_err(err)?;
    let registered = applications::suggest_reporting_date(c, &op.employee, &op.end).ok_or_else(|| "no return date could be worked out".to_string())
        .and_then(|reporting_date| applications::register_application_from(c, applications::NewApplication {
            employee_id: op.employee.clone(), leave_type_id: op.leave_type.clone(), start_date: op.start.clone(), end_date: op.end.clone(), reporting_date, days_deducted: 0.0,
        }, Some(&item)));
    let reference = match registered {
        Ok(r) => r,
        // kept in Intake for a person to look at, rather than forced through
        Err(why) => return Ok((format!("Added to Intake but not granted: {why}"), None)),
    };
    let application: String = c.query_row("SELECT id FROM applications WHERE reference = ?1", params![reference], |r| r.get(0)).map_err(err)?;
    applications::process_decision(c, applications::DecisionRequest { id: application.clone(), decision: "Approved".into(), reason: None })?;
    Ok((format!("Granted as {reference}."), Some(application)))
}

/// Carries out what the phone asked, each thing once. Returns how many were new and which leave was decided.
pub fn apply(c: &mut Connection, ops: &[Op], user: &str) -> Result<(usize, Vec<String>), String> {
    let mut done = done_list(c);
    let (mut count, mut decided) = (0, vec![]);
    for op in ops.iter().take(200) {
        if op.id.is_empty() || done.iter().any(|d| d.id == op.id) { continue; }
        let recent = chrono::DateTime::parse_from_rfc3339(&op.at).is_ok_and(|at| chrono::Utc::now().signed_duration_since(at).num_days() <= 30);
        let outcome = match op.kind.as_str() {
            _ if !recent => Err("Too old to apply. Do it again.".to_string()),
            "decide" => decide(c, op),
            "intake" => intake(c, op),
            _ => Err("This computer needs a newer Likizo for that.".to_string()),
        };
        let (ok, message) = match outcome {
            Ok((message, application)) => { decided.extend(application); (true, message) }
            Err(why) => (false, why),
        };
        done.push(Done { id: op.id.clone(), ok, message: message.clone() });
        if done.len() > 500 { done.remove(0); }
        put(c, "phone_done", &serde_json::to_string(&done).map_err(err)?)?;
        note(c, user, "PHONE_CHANGE", &message)?;
        count += 1;
    }
    Ok((count, decided))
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
        put(c, "phone_done", "")?;
        note(c, &user, "PHONE_LINKED", &link.name)
    })?;
    Ok(Some(link.name))
}

#[derive(Serialize, Default)]
pub struct Sync { linked: bool, applied: usize, decided: Vec<String> }

/// Carries out what the phone asked for, then sends the latest records when something changed, when asked
/// to, or when the phone's copy is getting old. Does nothing when no phone is linked.
#[tauri::command]
pub async fn phone_send<R: tauri::Runtime>(app: tauri::AppHandle<R>, force: bool) -> Result<Sync, String> {
    use tauri::Manager;
    let user = app.state::<crate::DbState>().require_user()?;
    let Some(mut link) = app.state::<crate::DbState>().read(|c| Ok(saved(c, "phone_link")))? else { return Ok(Sync::default()) };
    let mailbox = link.mailbox.clone();
    let mut out = Sync { linked: true, ..Sync::default() };
    if let Some(text) = blocking(move || relay(RELAY, &mailbox, "changes", None)).await? {
        let ops: Vec<Op> = serde_json::from_value(unseal(&link.key, &text)?["ops"].clone()).map_err(err)?;
        // applied and remembered under one lock, so nothing can be done twice
        (out.applied, out.decided) = app.state::<crate::DbState>().write(|c| apply(c, &ops, &user))?;
    }
    let stale = chrono::DateTime::parse_from_rfc3339(&link.last_sent).map_or(true, |at| chrono::Utc::now().signed_duration_since(at).num_seconds() >= 270);
    if force || stale || out.applied > 0 {
        link.last_sent = deliver(&app, &link).await?;
        app.state::<crate::DbState>().read(|c| {
            // not if it was unlinked while sending
            if saved(c, "phone_link").is_some_and(|now| now.mailbox == link.mailbox) { put(c, "phone_link", &serde_json::to_string(&link).map_err(err)?)?; }
            Ok(())
        })?;
    }
    Ok(out)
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
