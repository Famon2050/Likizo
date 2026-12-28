//! Sending and printing what is on file: one person's leave summary, or a report for managers.
use base64::Engine as _;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::email;
use crate::messaging::{put_setting, setting};
use crate::reports::{self, num, pdf};

pub const MAX_RECIPIENTS: usize = 20;
const MAX_REMEMBERED: usize = 30;

fn err(e: impl std::fmt::Display) -> String { e.to_string() }

fn day(value: &str) -> String {
    chrono::NaiveDate::parse_from_str(value.get(..10).unwrap_or(value), "%Y-%m-%d").map_or_else(|_| value.to_string(), |d| d.format("%d %b %Y").to_string())
}

pub struct Attachment {
    pub name: String,
    pub mime: &'static str,
    pub bytes: Vec<u8>,
}

#[derive(Serialize)]
pub struct Shown {
    pub name: String,
    /// Base64.
    pub data: String,
}

pub fn shown(name: String, bytes: &[u8]) -> Shown {
    Shown { name, data: base64::engine::general_purpose::STANDARD.encode(bytes) }
}

fn jpeg(logo: Option<&str>) -> Option<Vec<u8>> {
    logo.and_then(|l| l.strip_prefix("data:image/jpeg;base64,")).and_then(|b| base64::engine::general_purpose::STANDARD.decode(b).ok())
}

/// Everything on file about one employee, as a PDF.
pub fn profile_summary(conn: &Connection, employee_id: &str, logo: Option<&str>) -> Result<Attachment, String> {
    let p = crate::applications::get_employee_profile(conn, employee_id)?;
    let (organisation, details) = reports::letterhead(conn);
    let or = |v: &Option<String>| v.clone().filter(|s| !s.is_empty()).unwrap_or_else(|| "Not recorded".into());
    let strings = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();

    let mut facts: Vec<(String, String)> = vec![
        ("Employee ID".into(), p.employee_id.clone()), ("Status".into(), p.status.clone()),
        ("Department".into(), or(&p.department)), ("Position".into(), or(&p.designation)),
        ("City".into(), or(&p.location_name)), ("Terms".into(), or(&p.terms_of_employment)),
        ("Gender".into(), or(&p.gender)), ("Joined".into(), p.joining_date.as_deref().map_or_else(|| "Not recorded".into(), day)),
        ("Email".into(), or(&p.email)), ("Phone".into(), or(&p.phone)),
    ];
    if let Some(extra) = p.extra.as_deref().and_then(|x| serde_json::from_str::<std::collections::BTreeMap<String, serde_json::Value>>(x).ok()) {
        facts.extend(extra.into_iter().map(|(k, v)| (k, v.as_str().map_or_else(|| v.to_string(), str::to_string))));
    }
    let pairs: Vec<Vec<String>> = facts.chunks(2).map(|c| {
        let mut row = vec![c[0].0.clone(), c[0].1.clone()];
        match c.get(1) { Some(b) => row.extend([b.0.clone(), b.1.clone()]), None => row.extend([String::new(), String::new()]) }
        row
    }).collect();

    let documents = crate::documents::list(conn, employee_id)?;
    let sections = [
        pdf::Section { heading: "Personal and job details".into(), header: vec![], widths: vec![1.0, 1.8, 1.0, 1.8], rows: pairs },
        pdf::Section { heading: "Leave balances".into(), header: strings(&["Leave type", "Days left"]), widths: vec![3.0, 1.0],
            rows: p.balances.iter().map(|b| vec![b.leave_type_name.clone(), num(b.balance)]).collect() },
        pdf::Section { heading: "Leave history".into(), header: strings(&["Reference", "Type", "From", "To", "Days", "Status"]), widths: vec![2.0, 1.4, 1.2, 1.2, 0.6, 1.3],
            rows: p.history.iter().map(|a| vec![a.reference.clone(), a.leave_type.clone(), day(&a.start_date), day(&a.end_date), num(a.days_deducted), a.status.clone()]).collect() },
        pdf::Section { heading: "Documents on file".into(), header: strings(&["File", "Kind", "Added"]), widths: vec![3.0, 1.4, 1.0],
            rows: documents.iter().map(|d| vec![d.name.clone(), d.kind.clone(), day(&d.created_at)]).collect() },
    ];
    let logo = jpeg(logo);
    let bytes = pdf::document(&pdf::Document {
        organisation: &organisation, details: &details, title: &p.full_name, subtitle: "Employee leave summary",
        generated: &chrono::Local::now().format("Generated %d %b %Y").to_string(), sections: &sections, logo: logo.as_deref(),
    });
    // the file is named after the person, with anything a file system dislikes taken out
    let who: String = p.full_name.chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
    let who = who.split('-').filter(|s| !s.is_empty()).collect::<Vec<_>>().join("-");
    Ok(Attachment { name: format!("leave-summary-{who}-{}.pdf", chrono::Local::now().format("%Y-%m-%d")), mime: "application/pdf", bytes })
}

pub fn report(conn: &Connection, report: &str, month: Option<&str>, filter: &reports::Filter, format: &str, logo: Option<&str>) -> Result<Attachment, String> {
    let f = reports::file(conn, report, month, filter, format, logo)?;
    let mime = if format == "pdf" { "application/pdf" } else { "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" };
    Ok(Attachment { name: f.name, mime, bytes: f.bytes })
}

#[derive(Deserialize)]
pub struct Letter {
    pub to: Vec<String>,
    pub subject: String,
    pub message: String,
}

/// Trimmed addresses without repeats. Anything that is not an address stops the whole send.
pub fn recipients(to: &[String]) -> Result<Vec<String>, String> {
    let mut out: Vec<String> = vec![];
    for address in to.iter().map(|a| a.trim()).filter(|a| !a.is_empty()) {
        if !email::is_plausible_email(address) || address.contains([',', ';', '<', '>']) { return Err(format!("\"{address}\" is not an email address.")); }
        if !out.iter().any(|a| a.eq_ignore_ascii_case(address)) { out.push(address.to_string()); }
    }
    if out.is_empty() { return Err("Add at least one email address.".into()); }
    if out.len() > MAX_RECIPIENTS { return Err(format!("Send to at most {MAX_RECIPIENTS} people at a time.")); }
    Ok(out)
}

/// Notes a delivered message in the history and audit log. The file itself is not kept.
pub fn record_sent(conn: &Connection, to: &str, subject: &str, message: &str, file: &str, employee_id: Option<&str>) -> Result<(), String> {
    let now = chrono::Utc::now().to_rfc3339();
    let id = uuid::Uuid::now_v7().to_string();
    let body = format!("<p>{}</p><p>Attached: {}</p>", email::html_escape(message).replace('\n', "<br>"), email::html_escape(file));
    conn.execute(
        "INSERT INTO email_queue (id, \"to\", subject, body, status, idempotency_key, created_at, updated_at, device_id) VALUES (?1, ?2, ?3, ?4, 'sent', ?5, ?6, ?6, 'local')",
        params![id, to, subject, body, format!("Shared:{id}"), now],
    ).map_err(err)?;
    email::log_result(conn, &id, "Accepted by server", &now)?;
    conn.execute(
        "INSERT INTO audit_log (id, user_id, action, entity, entity_id, details, created_at, updated_at, device_id) VALUES (?1, COALESCE((SELECT user_id FROM session_actor), 'system'), 'SEND_REPORT', ?2, ?3, ?4, ?5, ?5, 'local')",
        params![uuid::Uuid::now_v7().to_string(), if employee_id.is_some() { "employees" } else { "reports" }, employee_id, format!("Emailed {file} to {to}"), now],
    ).map_err(err)?;
    Ok(())
}

#[derive(Serialize)]
pub struct Contact {
    pub name: String,
    pub email: String,
    pub detail: String,
}

/// Addresses to offer: those used before, then employees, so a department head is one click away.
pub fn contacts(conn: &Connection) -> Result<Vec<Contact>, String> {
    let used: Vec<String> = serde_json::from_str(&setting(conn, "report_recipients")).unwrap_or_default();
    let mut out = vec![];
    for email in used {
        let name: Option<String> = conn.query_row("SELECT full_name FROM employees WHERE deleted_at IS NULL AND lower(email) = lower(?1) LIMIT 1", params![email], |r| r.get(0)).optional().map_err(err)?;
        out.push(Contact { name: name.unwrap_or_default(), email, detail: "Sent to before".into() });
    }
    let mut stmt = conn.prepare("SELECT full_name, email, COALESCE(designation, ''), COALESCE(department, '') FROM employees WHERE deleted_at IS NULL AND COALESCE(email, '') <> '' ORDER BY full_name").map_err(err)?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?))).map_err(err)?;
    for row in rows {
        let (name, email, position, department) = row.map_err(err)?;
        if out.iter().any(|c| c.email.eq_ignore_ascii_case(&email)) { continue; }
        let detail = [position, department].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
        out.push(Contact { name, email, detail });
    }
    Ok(out)
}

pub fn remember(conn: &Connection, sent: &[String]) -> Result<(), String> {
    let mut list: Vec<String> = sent.to_vec();
    let old: Vec<String> = serde_json::from_str(&setting(conn, "report_recipients")).unwrap_or_default();
    list.extend(old.into_iter().filter(|a| !sent.iter().any(|s| s.eq_ignore_ascii_case(a))));
    list.truncate(MAX_REMEMBERED);
    put_setting(conn, "report_recipients", &serde_json::to_string(&list).map_err(err)?)
}
