//! The message hub (what each suite has done lately), template files, the connection check and
//! the signed-in person's own activity.
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

use chrono::NaiveDate;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::email::DEFAULT_TEMPLATES;
use crate::messaging::{SMS_PREFIX, SMS_TEMPLATES};

fn err(e: impl std::fmt::Display) -> String { e.to_string() }
fn now() -> String { chrono::Utc::now().to_rfc3339() }

// --------------------------------------------------------------- overview
pub const DAYS: i64 = 14;

#[derive(Serialize, Debug)]
pub struct Recent { pub to: String, pub text: String, pub status: String, pub at: String }

#[derive(Serialize, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Channel {
    /// Sent in the last 30 days, and ever.
    pub sent_30: i64,
    pub sent_total: i64,
    pub waiting: i64,
    pub attention: i64,
    pub templates: i64,
    /// Messages sent on each of the last 14 days, oldest first.
    pub days: Vec<i64>,
    pub recent: Vec<Recent>,
}

#[derive(Serialize, Debug)]
pub struct Overview { pub email: Channel, pub sms: Channel }

struct Source { table: &'static str, to: &'static str, text: &'static str, filter: &'static str, sent: &'static str }

const EMAIL: Source = Source { table: "email_queue", to: "\"to\"", text: "subject", filter: "deleted_at IS NULL", sent: "'sent'" };
const SMS: Source = Source { table: "messages", to: "recipient", text: "body", filter: "channel = 'sms'", sent: "'accepted', 'submitted', 'delivered', 'partial'" };

fn channel(conn: &Connection, s: &Source, today: NaiveDate) -> Result<Channel, String> {
    let Source { table, to, text, filter, sent } = s;
    let count = |extra: &str| -> Result<i64, String> {
        conn.query_row(&format!("SELECT COUNT(*) FROM {table} WHERE {filter} AND {extra}"), [], |r| r.get(0)).map_err(err)
    };
    let since = |days: i64| (today - chrono::Duration::days(days - 1)).to_string();
    let mut c = Channel {
        sent_30: count(&format!("status IN ({sent}) AND substr(updated_at, 1, 10) >= '{}'", since(30)))?,
        sent_total: count(&format!("status IN ({sent})"))?,
        waiting: count("status IN ('queued', 'sending')")?,
        attention: count("status IN ('failed', 'needs_review')")?,
        days: vec![0; DAYS as usize],
        ..Default::default()
    };
    let mut stmt = conn.prepare(&format!("SELECT substr(updated_at, 1, 10), COUNT(*) FROM {table} WHERE {filter} AND status IN ({sent}) AND substr(updated_at, 1, 10) >= ?1 GROUP BY 1")).map_err(err)?;
    for row in stmt.query_map(params![since(DAYS)], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))).map_err(err)? {
        let (day, n) = row.map_err(err)?;
        if let Ok(day) = NaiveDate::parse_from_str(&day, "%Y-%m-%d") {
            let ago = (today - day).num_days();
            if (0..DAYS).contains(&ago) { c.days[(DAYS - 1 - ago) as usize] = n; }
        }
    }
    let mut stmt = conn.prepare(&format!("SELECT {to}, COALESCE({text}, ''), status, created_at FROM {table} WHERE {filter} ORDER BY created_at DESC LIMIT 5")).map_err(err)?;
    let rows = stmt.query_map([], |r| Ok(Recent { to: r.get(0)?, text: r.get(1)?, status: r.get(2)?, at: r.get(3)? })).map_err(err)?;
    c.recent = rows.collect::<Result<_, _>>().map_err(err)?;
    Ok(c)
}

pub fn overview(conn: &Connection, today: NaiveDate) -> Result<Overview, String> {
    let templates = |sms: bool| -> Result<i64, String> {
        let not = if sms { "" } else { "NOT" };
        conn.query_row(&format!("SELECT COUNT(*) FROM email_templates WHERE deleted_at IS NULL AND name {not} LIKE ?1"), params![format!("{SMS_PREFIX}%")], |r| r.get(0)).map_err(err)
    };
    let mut o = Overview { email: channel(conn, &EMAIL, today)?, sms: channel(conn, &SMS, today)? };
    o.email.templates = templates(false)?;
    o.sms.templates = templates(true)?;
    Ok(o)
}

// --------------------------------------------------------- template files
const MAX_FILE: usize = 200_000;
const MAX_TEMPLATES: usize = 100;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Incoming {
    pub name: String,
    #[serde(default)] pub subject: String,
    pub body: String,
    /// A template of this name exists and will be overwritten.
    #[serde(default)] pub replaces: bool,
    /// Why it cannot be imported.
    #[serde(default)] pub problem: Option<String>,
}

fn blank(name: &str, subject: &str, body: &str) -> Incoming {
    Incoming { name: name.trim().to_string(), subject: subject.trim().to_string(), body: body.trim().to_string(), replaces: false, problem: None }
}

fn from_json(text: &str) -> Result<Vec<Incoming>, String> {
    let value: Value = serde_json::from_str(text).map_err(|e| format!("This is not valid JSON: {e}"))?;
    let list = match &value {
        Value::Array(a) => a.clone(),
        Value::Object(o) => o.get("templates").and_then(Value::as_array).cloned().unwrap_or_else(|| vec![value.clone()]),
        _ => return Err("The file needs a template or a list of templates.".into()),
    };
    Ok(list.iter().map(|item| {
        let get = |keys: &[&str]| keys.iter().find_map(|k| item.get(*k).and_then(Value::as_str)).unwrap_or("");
        blank(get(&["name", "title"]), get(&["subject"]), get(&["body", "message", "text", "body_text"]))
    }).collect())
}

/// Templates separated by a line of three dashes. Each starts with `Name:` and optionally `Subject:`;
/// everything after those lines is the message. A file without a name line is one template, named after the file.
fn from_text(text: &str, file_stem: &str) -> Vec<Incoming> {
    let text = text.replace("\r\n", "\n");
    let mut blocks = vec![String::new()];
    for line in text.lines() {
        if line.trim() == "---" { blocks.push(String::new()); continue; }
        let last = blocks.last_mut().expect("never empty");
        last.push_str(line);
        last.push('\n');
    }
    blocks.retain(|b| !b.trim().is_empty());
    let only = blocks.len() == 1;
    blocks.iter().map(|block| {
        let (mut name, mut subject) = (String::new(), String::new());
        let mut lines = block.trim().lines().peekable();
        while let Some(line) = lines.peek() {
            let Some((key, value)) = line.split_once(':') else { break };
            match key.trim().to_ascii_lowercase().as_str() {
                "name" => name = value.trim().to_string(),
                "subject" => subject = value.trim().to_string(),
                _ => break,
            }
            lines.next();
        }
        let body = lines.collect::<Vec<_>>().join("\n");
        if name.is_empty() && only { name = file_stem.to_string(); }
        blank(&name, &subject, &body)
    }).collect()
}

fn stored_name(name: &str, sms: bool) -> String {
    let name = name.trim();
    let name = name.strip_prefix(SMS_PREFIX).unwrap_or(name);
    if sms { format!("{SMS_PREFIX}{name}") } else { name.to_string() }
}

fn existing(conn: &Connection, name: &str) -> Result<Option<String>, String> {
    conn.query_row("SELECT id FROM email_templates WHERE lower(name) = lower(?1) AND deleted_at IS NULL LIMIT 1", params![name], |r| r.get(0)).optional().map_err(err)
}

fn check(conn: &Connection, mut t: Incoming, sms: bool) -> Result<Incoming, String> {
    t.problem = if t.name.is_empty() { Some("It has no name.".into()) }
        else if t.name.chars().count() > 60 { Some("The name is longer than 60 characters.".into()) }
        else if t.body.is_empty() { Some("It has no message.".into()) }
        else if !sms && t.subject.is_empty() { Some("It has no subject.".into()) }
        else if sms && t.body.chars().count() > crate::sms::MAX_CHARS { Some("The text is too long for an SMS.".into()) }
        else { None };
    t.replaces = !t.name.is_empty() && existing(conn, &stored_name(&t.name, sms))?.is_some();
    Ok(t)
}

/// Reads a template file and says what would happen. Nothing is saved.
pub fn read_templates(conn: &Connection, text: &str, file_name: &str, sms: bool) -> Result<Vec<Incoming>, String> {
    if text.len() > MAX_FILE { return Err("The file is too large to be a template file.".into()); }
    let text = text.trim_start_matches('\u{feff}');
    let stem = file_name.rsplit_once('.').map(|(s, _)| s).unwrap_or(file_name);
    let list = if file_name.to_ascii_lowercase().ends_with(".json") { from_json(text)? } else { from_text(text, stem) };
    if list.is_empty() { return Err("No templates were found in the file.".into()); }
    if list.len() > MAX_TEMPLATES { return Err(format!("A file may hold at most {MAX_TEMPLATES} templates.")); }
    list.into_iter().map(|t| check(conn, t, sms)).collect()
}

/// Saves new templates and overwrites ones with the same name. Everything is checked again first.
pub fn save_templates(conn: &mut Connection, items: Vec<Incoming>, sms: bool) -> Result<usize, String> {
    let tx = conn.transaction().map_err(err)?;
    let mut saved = 0;
    for item in items {
        let t = check(&tx, blank(&item.name, &item.subject, &item.body), sms)?;
        if let Some(problem) = t.problem { return Err(format!("\"{}\": {problem}", t.name)); }
        let name = stored_name(&t.name, sms);
        let subject = if sms { "SMS".to_string() } else { t.subject };
        match existing(&tx, &name)? {
            Some(id) => tx.execute("UPDATE email_templates SET subject = ?1, body_text = ?2, updated_at = ?3 WHERE id = ?4", params![subject, t.body, now(), id]),
            None => tx.execute(
                "INSERT INTO email_templates (id, name, subject, body_text, active, created_at, updated_at, device_id) VALUES (?1, ?2, ?3, ?4, 1, ?5, ?5, 'local')",
                params![uuid::Uuid::now_v7().to_string(), name, subject, t.body, now()]),
        }.map_err(err)?;
        saved += 1;
    }
    tx.commit().map_err(err)?;
    Ok(saved)
}

/// The templates Likizo sends by itself. They can be reworded but not removed.
pub fn is_built_in(name: &str) -> bool {
    match name.strip_prefix(SMS_PREFIX) {
        Some(rest) => SMS_TEMPLATES.iter().any(|(n, _)| *n == rest),
        None => DEFAULT_TEMPLATES.iter().any(|(n, _, _)| *n == name),
    }
}

pub fn delete_template(conn: &Connection, id: &str) -> Result<(), String> {
    let name: String = conn.query_row("SELECT name FROM email_templates WHERE id = ?1 AND deleted_at IS NULL", params![id], |r| r.get(0)).map_err(|_| "That template is no longer there.".to_string())?;
    if is_built_in(&name) { return Err("Likizo sends this one itself. You can reword it, but not remove it.".into()); }
    // the name is freed so it can be used again
    conn.execute("UPDATE email_templates SET deleted_at = ?1, name = name || ' (removed ' || ?1 || ')' WHERE id = ?2", params![now(), id]).map_err(err)?;
    Ok(())
}

// ------------------------------------------------------------- connection
/// Whether the internet answers: a connection to any one of these is enough. Nothing is sent.
pub fn online(addresses: &[SocketAddr], wait: Duration) -> bool {
    addresses.iter().any(|a| TcpStream::connect_timeout(a, wait).is_ok())
}

pub fn public_addresses() -> [SocketAddr; 3] {
    [([1, 1, 1, 1], 443).into(), ([8, 8, 8, 8], 443).into(), ([9, 9, 9, 9], 443).into()]
}

// -------------------------------------------------------------- my activity
#[derive(Serialize, Debug)]
pub struct Entry { pub action: String, pub details: String, pub at: String }

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Activity {
    pub member_since: String,
    pub leave_registered: i64,
    pub changes_to_leave: i64,
    pub messages_written: i64,
    pub backups: i64,
    pub recent: Vec<Entry>,
}

pub fn activity(conn: &Connection, user_id: &str) -> Result<Activity, String> {
    let count = |actions: &str| -> Result<i64, String> {
        conn.query_row(&format!("SELECT COUNT(*) FROM audit_log WHERE user_id = ?1 AND action IN ({actions})"), params![user_id], |r| r.get(0)).map_err(err)
    };
    let mut stmt = conn.prepare("SELECT action, COALESCE(details, ''), created_at FROM audit_log WHERE user_id = ?1 ORDER BY created_at DESC, id DESC LIMIT 8").map_err(err)?;
    let recent = stmt.query_map(params![user_id], |r| Ok(Entry { action: r.get(0)?, details: r.get(1)?, at: r.get(2)? })).map_err(err)?.collect::<Result<_, _>>().map_err(err)?;
    Ok(Activity {
        member_since: conn.query_row("SELECT created_at FROM users WHERE id = ?1", params![user_id], |r| r.get(0)).map_err(err)?,
        leave_registered: count("'REGISTER_APPLICATION'")?,
        changes_to_leave: count("'AMEND_APPLICATION', 'CANCEL_APPLICATION', 'CONFIRM_RETURN', 'DECISION_Approved', 'DECISION_Rejected'")?,
        messages_written: count("'COMPOSE_MESSAGE'")?,
        backups: count("'BACKUP_CREATED'")?,
        recent,
    })
}
