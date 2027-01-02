//! What HR should know about now, worked out from the records each time it is asked.
//! Reading or clearing a notice only remembers its id; no record is changed.
use chrono::{Duration, NaiveDate};
use rusqlite::{params, Connection};
use serde::Serialize;
use sha2::{Digest, Sha256};

const READ_KEY: &str = "notifications_read";
const CLEARED_KEY: &str = "notifications_cleared";
const REMEMBER: usize = 1000;

#[derive(Serialize, Debug, Clone)]
pub struct Note {
    pub id: String,
    /// "approval", "problem", "reminder" or "activity"
    pub kind: &'static str,
    pub title: String,
    pub detail: String,
    pub link: String,
    pub at: String,
    pub read: bool,
}

fn note(id: String, kind: &'static str, title: impl Into<String>, detail: impl Into<String>, link: impl Into<String>, at: impl Into<String>) -> Note {
    Note { id, kind, title: title.into(), detail: detail.into(), link: link.into(), at: at.into(), read: false }
}

fn rows<T>(c: &Connection, sql: &str, args: impl rusqlite::Params, map: impl FnMut(&rusqlite::Row) -> rusqlite::Result<T>) -> Result<Vec<T>, String> {
    let mut stmt = c.prepare(sql).map_err(|e| e.to_string())?;
    let found = stmt.query_map(args, map).map_err(|e| e.to_string())?;
    found.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

fn setting(c: &Connection, key: &str) -> String {
    c.query_row("SELECT value FROM settings WHERE key = ?1 AND deleted_at IS NULL", params![key], |r| r.get(0)).unwrap_or_default()
}

fn ids(c: &Connection, key: &str) -> Vec<String> { serde_json::from_str(&setting(c, key)).unwrap_or_default() }

fn store(c: &Connection, key: &str, list: &[String]) -> Result<(), String> {
    let kept = &list[list.len().saturating_sub(REMEMBER)..];
    let value = serde_json::to_string(kept).map_err(|e| e.to_string())?;
    let now = chrono::Utc::now().to_rfc3339();
    c.execute("INSERT INTO settings (key, value, created_at, updated_at, device_id) VALUES (?1, ?2, ?3, ?3, 'local') ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at, deleted_at = NULL",
        params![key, value, now]).map_err(|e| e.to_string())?;
    Ok(())
}

fn sentence(action: &str) -> String {
    let words = action.replace('_', " ").to_lowercase();
    let mut letters = words.chars();
    letters.next().map(|f| f.to_uppercase().collect::<String>() + letters.as_str()).unwrap_or_default()
}

fn collect_all(c: &Connection, today: NaiveDate) -> Result<Vec<Note>, String> {
    let day = |offset: i64| (today + Duration::days(offset)).format("%Y-%m-%d").to_string();
    let mut all = Vec::new();

    let error = setting(c, "auto_backup_error");
    if !error.is_empty() {
        let mark: String = Sha256::digest(format!("{}{error}", day(0))).iter().take(6).map(|b| format!("{b:02x}")).collect();
        all.push(note(format!("backup-{mark}"), "problem", "Today's backup was not made", error, "/settings?tab=backup", ""));
    }

    // nudge until there is a copy somewhere other than this computer
    if setting(c, "drive_key").is_empty() && crate::connect::client_config(c).is_ok() {
        all.push(note("drive-off".into(), "problem", "Your records exist only on this computer", "Connect Google Drive so a dead computer does not take them with it.", "/settings?tab=backup", ""));
    } else if !setting(c, "drive_key").is_empty() && !setting(c, "drive_error").is_empty() {
        all.push(note(format!("drive-{}", day(0)), "problem", "The Google Drive copy is not up to date", setting(c, "drive_error"), "/settings?tab=backup", ""));
    }

    let (failed, latest): (i64, String) = c.query_row("SELECT COUNT(*), COALESCE(MAX(updated_at), '') FROM messages WHERE status IN ('failed', 'needs_review')", [], |r| Ok((r.get(0)?, r.get(1)?))).map_err(|e| e.to_string())?;
    if failed > 0 {
        all.push(note(format!("messages-{failed}-{latest}"), "problem", format!("{failed} message(s) not delivered"), "Open Messages to see why and send again.", "/messages", latest));
    }

    all.extend(rows(c, "SELECT a.id, e.full_name, lt.name, COALESCE(a.days_deducted, 0.0), a.created_at FROM applications a JOIN employees e ON a.employee_id = e.id JOIN leave_types lt ON a.leave_type_id = lt.id WHERE a.status = 'Registered' AND a.deleted_at IS NULL ORDER BY a.created_at DESC LIMIT 100", [], |r| {
        let (id, name, leave, days, at): (String, String, String, f64, String) = (r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?);
        Ok(note(format!("approval-{id}"), "approval", "Leave waiting for approval", format!("{name}: {days} day(s) of {leave}."), format!("/applications/{id}"), at))
    })?);

    let (waiting, newest): (i64, String) = c.query_row("SELECT COUNT(*), COALESCE(MAX(created_at), '') FROM intake_items WHERE status = 'Received' AND deleted_at IS NULL", [], |r| Ok((r.get(0)?, r.get(1)?))).map_err(|e| e.to_string())?;
    if waiting > 0 {
        all.push(note(format!("intake-{waiting}-{newest}"), "approval", format!("{waiting} request(s) waiting in Intake"), "Check them and register the leave.", "/intake", newest));
    }

    // only recent return dates, so imported history does not flood the list
    all.extend(rows(c, "SELECT a.id, e.full_name, a.reporting_date, a.status FROM applications a JOIN employees e ON a.employee_id = e.id WHERE a.status IN ('Approved', 'Absent') AND a.deleted_at IS NULL AND a.reference NOT LIKE 'LV-HIST-%' AND a.reporting_date BETWEEN ?1 AND ?2 ORDER BY a.reporting_date DESC LIMIT 50", params![day(-30), day(0)], |r| {
        let (id, name, due, status): (String, String, String, String) = (r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?);
        let (title, detail) = if status == "Absent" { ("Marked absent", format!("{name} was due back on {due}.")) }
            else if due == day(0) { ("Due back today", format!("{name} is expected at work today.")) }
            else { ("Return not confirmed", format!("{name} was due back on {due}.")) };
        Ok(note(format!("return-{id}-{status}-{}", due == day(0)), "reminder", title, detail, format!("/applications/{id}"), ""))
    })?);

    all.extend(rows(c, "SELECT a.id, e.full_name, a.start_date FROM applications a JOIN employees e ON a.employee_id = e.id WHERE a.status = 'Approved' AND a.deleted_at IS NULL AND a.start_date IN (?1, ?2)", params![day(0), day(1)], |r| {
        let (id, name, start): (String, String, String) = (r.get(0)?, r.get(1)?, r.get(2)?);
        let when = if start == day(0) { "today" } else { "tomorrow" };
        Ok(note(format!("start-{id}-{when}"), "reminder", format!("Leave starts {when}"), format!("{name} begins leave on {start}."), format!("/applications/{id}"), ""))
    })?);

    all.extend(rows(c, "SELECT id, name, date FROM holidays WHERE deleted_at IS NULL AND date BETWEEN ?1 AND ?2 ORDER BY date", params![day(0), day(3)], |r| {
        let (id, name, date): (String, String, String) = (r.get(0)?, r.get(1)?, r.get(2)?);
        Ok(note(format!("holiday-{id}-{date}"), "reminder", "Public holiday coming", format!("{name} on {date}."), "/holidays", ""))
    })?);

    let week = (chrono::Utc::now() - Duration::days(7)).to_rfc3339();
    all.extend(rows(c, "SELECT id, action, COALESCE(details, ''), created_at FROM audit_log WHERE created_at >= ?1 AND action <> 'LIST_CLEARED' ORDER BY created_at DESC, id DESC LIMIT 30", params![week], |r| {
        let (id, action, details, at): (String, String, String, String) = (r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?);
        Ok(note(format!("activity-{id}"), "activity", sentence(&action), details, "/audit", at))
    })?);
    Ok(all)
}

pub fn list(c: &Connection, today: NaiveDate) -> Result<Vec<Note>, String> {
    let (read, cleared) = (ids(c, READ_KEY), ids(c, CLEARED_KEY));
    let mut all = collect_all(c, today)?;
    all.retain(|n| !cleared.contains(&n.id));
    for n in &mut all { n.read = read.contains(&n.id); }
    Ok(all)
}

/// `action` is "read" or "clear".
pub fn mark(c: &Connection, chosen: &[String], action: &str) -> Result<(), String> {
    let key = match action { "read" => READ_KEY, "clear" => CLEARED_KEY, _ => return Err("That cannot be done to a notification.".into()) };
    let mut known = ids(c, key);
    for id in chosen { if !known.contains(id) { known.push(id.clone()); } }
    store(c, key, &known)
}

pub fn restore(c: &Connection) -> Result<(), String> { store(c, CLEARED_KEY, &[]) }
