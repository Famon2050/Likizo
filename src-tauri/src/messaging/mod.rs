//! The message suite: composing to people, the SMS outbox, automatic messages and reminders.
//! Email goes through the existing `email_queue`; SMS rows live in `messages`, grouped into batches that
//! share one Idempotency-Key.
use chrono::{Duration, NaiveDate};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::email;
use crate::sms::{self, normalize_msisdn, Gateway, SmsError};

pub const SMS_PREFIX: &str = "SMS: ";

/// Built-in SMS wording. Kept short: one SMS holds about 160 characters.
pub const SMS_TEMPLATES: [(&str, &str); 4] = [
    ("Leave Approved", "Hello {{employee_name}}, your leave {{start_date}} to {{end_date}} is approved. Report back on {{reporting_date}}. {{company}}"),
    ("Leave Rejected", "Hello {{employee_name}}, your leave request {{reference}} was not approved. Please see HR. {{company}}"),
    ("Leave Cancelled", "Hello {{employee_name}}, your leave {{start_date}} to {{end_date}} has been cancelled. {{company}}"),
    ("Return Reminder", "Hello {{employee_name}}, a reminder that you report back on {{reporting_date}}. {{company}}"),
];

fn err(e: impl std::fmt::Display) -> String { e.to_string() }
fn now() -> String { chrono::Utc::now().to_rfc3339() }
fn new_id() -> String { uuid::Uuid::now_v7().to_string() }

pub fn setting(conn: &Connection, key: &str) -> String {
    conn.query_row("SELECT value FROM settings WHERE key = ?1 AND deleted_at IS NULL", params![key], |r| r.get::<_, String>(0)).unwrap_or_default().trim().to_string()
}

pub fn put_setting(conn: &Connection, key: &str, value: &str) -> Result<(), String> {
    conn.execute(
        "INSERT INTO settings (key, value, created_at, updated_at, device_id) VALUES (?1, ?2, ?3, ?3, 'local')
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at, deleted_at = NULL",
        params![key, value.trim(), now()],
    ).map_err(err)?;
    Ok(())
}

// ------------------------------------------------------------ settings
#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Options {
    /// Text employees when leave is approved, rejected or cancelled.
    pub sms_on_decision: bool,
    /// Queue return reminders and overdue-return notices each day.
    pub reminders: bool,
    /// Send leave messages as soon as they are created.
    pub send_automatically: bool,
}

pub fn options(conn: &Connection) -> Options {
    Options {
        sms_on_decision: setting(conn, "sms_on_decision") == "1",
        reminders: setting(conn, "auto_reminders") == "1",
        send_automatically: setting(conn, "send_automatically") != "0",
    }
}

pub fn save_options(conn: &Connection, o: &Options) -> Result<(), String> {
    let flag = |b: bool| if b { "1" } else { "0" };
    put_setting(conn, "sms_on_decision", flag(o.sms_on_decision))?;
    put_setting(conn, "auto_reminders", flag(o.reminders))?;
    put_setting(conn, "send_automatically", flag(o.send_automatically))
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SmsAccountSetup { pub has_token: bool, pub sender: String }

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SmsSetup {
    /// The provider new texts go through.
    pub provider: &'static str,
    pub wesend: SmsAccountSetup,
    pub njiwa: SmsAccountSetup,
}

/// The settings that hold one provider's key and sender name.
fn keys(provider: &str) -> Result<(&'static str, &'static str), String> {
    match provider {
        sms::WESEND => Ok(("wesend_token", "wesend_sender")),
        sms::NJIWA => Ok(("njiwa_token", "njiwa_sender")),
        _ => Err("Unknown SMS provider.".into()),
    }
}

pub fn provider(conn: &Connection) -> &'static str {
    // Njiwa took SwalaSMS's place, so a switch left on SwalaSMS now means Njiwa
    if matches!(setting(conn, "sms_provider").as_str(), sms::NJIWA | "swalasms") { sms::NJIWA } else { sms::WESEND }
}

/// The switch between providers. Texts still waiting go through the one chosen now.
pub fn set_provider(conn: &Connection, id: &str) -> Result<(), String> {
    keys(id)?;
    put_setting(conn, "sms_provider", id)
}

fn account(conn: &Connection, id: &str) -> SmsAccountSetup {
    let (token, sender) = keys(id).unwrap_or(("wesend_token", "wesend_sender"));
    SmsAccountSetup { has_token: !setting(conn, token).is_empty(), sender: setting(conn, sender) }
}

pub fn sms_setup(conn: &Connection) -> SmsSetup {
    SmsSetup { provider: provider(conn), wesend: account(conn, sms::WESEND), njiwa: account(conn, sms::NJIWA) }
}

/// An empty token keeps the stored one; the token is never sent back to the screen.
pub fn save_sms_setup(conn: &Connection, id: &str, token: &str, sender: &str) -> Result<(), String> {
    let (token_key, sender_key) = keys(id)?;
    let sender = sender.trim();
    if sender.chars().count() > 24 { return Err("A sender name has at most 24 characters.".into()); }
    let token = token.trim();
    if !token.is_empty() {
        if !token.chars().all(|c| c.is_ascii_graphic()) { return Err("The token has spaces or unusual characters. Copy it again.".into()); }
        put_setting(conn, token_key, token)?;
    }
    put_setting(conn, sender_key, sender)
}

pub fn remove_sms_token(conn: &Connection, id: &str) -> Result<(), String> { put_setting(conn, keys(id)?.0, "") }

pub fn client_for(conn: &Connection, id: &str) -> Result<Box<dyn Gateway>, String> {
    let token = setting(conn, keys(id)?.0);
    if token.is_empty() { return Err(format!("SMS is not set up. Add your {} key under Messages, Settings.", sms::provider_name(id))); }
    Ok(if id == sms::NJIWA { Box::new(sms::njiwa::Client::new(sms::njiwa::BASE_URL, &token)) } else { Box::new(sms::Client::new(sms::BASE_URL, &token)) })
}

/// The client for the provider switched on now.
pub fn client(conn: &Connection) -> Result<Box<dyn Gateway>, String> { client_for(conn, provider(conn)) }

pub fn sender(conn: &Connection) -> Result<String, String> {
    let s = account(conn, provider(conn)).sender;
    if s.is_empty() { return Err(format!("Choose an approved {} sender name under Messages, Settings.", sms::provider_name(provider(conn)))); }
    Ok(s)
}

// ------------------------------------------------------------- composing
#[derive(Deserialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Audience {
    /// "everyone" | "department" | "people"
    pub kind: String,
    pub department: String,
    pub employee_ids: Vec<String>,
}

#[derive(Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Draft {
    /// Made by the screen once per draft, so pressing Send twice sends once.
    pub request_id: String,
    pub audience: Audience,
    pub email: bool,
    pub sms: bool,
    #[serde(default)] pub subject: String,
    #[serde(default)] pub body: String,
    #[serde(default)] pub sms_body: String,
}

struct Person { id: String, name: String, email: String, phone: String }

fn people(conn: &Connection, a: &Audience) -> Result<Vec<Person>, String> {
    let mut stmt = conn.prepare("SELECT id, full_name, COALESCE(email, ''), COALESCE(phone, ''), COALESCE(department, ''), status FROM employees WHERE deleted_at IS NULL ORDER BY full_name").map_err(err)?;
    let rows = stmt.query_map([], |r| Ok((Person { id: r.get(0)?, name: r.get(1)?, email: r.get(2)?, phone: r.get(3)? }, r.get::<_, String>(4)?, r.get::<_, String>(5)?))).map_err(err)?;
    let mut out = vec![];
    for row in rows {
        let (p, department, status) = row.map_err(err)?;
        let wanted = match a.kind.as_str() {
            "everyone" => status == "Active",
            "department" => status == "Active" && !a.department.trim().is_empty() && department.trim().eq_ignore_ascii_case(a.department.trim()),
            "people" => a.employee_ids.contains(&p.id),
            _ => return Err("Choose who the message is for.".into()),
        };
        if wanted { out.push(p); }
    }
    Ok(out)
}

pub fn departments(conn: &Connection) -> Result<Vec<String>, String> {
    let mut stmt = conn.prepare("SELECT DISTINCT trim(department) FROM employees WHERE deleted_at IS NULL AND status = 'Active' AND trim(COALESCE(department, '')) <> '' ORDER BY 1").map_err(err)?;
    let rows = stmt.query_map([], |r| r.get(0)).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

fn vars(conn: &Connection, name: &str) -> Vec<(&'static str, String)> {
    vec![("employee_name", name.to_string()), ("company", setting(conn, "org_name"))]
}

#[derive(Serialize, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub people: usize,
    pub email_count: usize,
    pub sms_count: usize,
    pub no_email: Vec<String>,
    pub no_phone: Vec<String>,
    /// How many of them read another language, for example "2 Swahili, 1 French".
    pub other_languages: String,
    /// What the first person will receive.
    pub sample_subject: String,
    pub sample_email: String,
    pub sample_sms: String,
    /// Numbers for a cost quote.
    #[serde(skip)] pub numbers: Vec<String>,
}

pub fn preview(conn: &Connection, d: &Draft) -> Result<Preview, String> {
    let list = people(conn, &d.audience)?;
    let mut p = Preview { people: list.len(), ..Default::default() };
    for person in &list {
        if d.email { if email::is_plausible_email(&person.email) { p.email_count += 1 } else { p.no_email.push(person.name.clone()) } }
        if d.sms { match normalize_msisdn(&person.phone) { Some(n) => { p.sms_count += 1; p.numbers.push(n) } None => p.no_phone.push(person.name.clone()) } }
    }
    let codes: Vec<String> = list.iter().map(|p| crate::language::of(conn, &p.id)).collect();
    p.other_languages = crate::language::LANGUAGES.iter().filter(|(c, _)| *c != "en")
        .filter_map(|(c, n)| { let count = codes.iter().filter(|x| x == c).count(); (count > 0).then(|| format!("{count} {n}")) })
        .collect::<Vec<_>>().join(", ");
    if let Some(first) = list.first() {
        let v = vars(conn, &first.name);
        p.sample_subject = email::render(&d.subject, &v, false);
        p.sample_email = email::render_body(&d.body, &v);
        p.sample_sms = email::render(&d.sms_body, &v, false);
    }
    Ok(p)
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Queued { pub emails: usize, pub texts: usize }

fn check(d: &Draft) -> Result<(), String> {
    if d.request_id.len() < 8 || d.request_id.len() > 40 || !d.request_id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') { return Err("Reload the page and try again.".into()); }
    if !d.email && !d.sms { return Err("Choose email, SMS or both.".into()); }
    if d.email && (d.subject.trim().is_empty() || d.body.trim().is_empty()) { return Err("Write a subject and a message for the email.".into()); }
    if d.sms && d.sms_body.trim().is_empty() { return Err("Write the SMS text.".into()); }
    Ok(())
}

/// Puts the messages in the outbox. Nothing is sent here.
pub fn compose(conn: &mut Connection, d: &Draft) -> Result<Queued, String> {
    check(d)?;
    let tx = conn.transaction().map_err(err)?;
    let list = people(&tx, &d.audience)?;
    if list.is_empty() { return Err("Nobody matches that choice.".into()); }
    let prefix = format!("compose:{}:", d.request_id);
    let used: i64 = tx.query_row(
        "SELECT (SELECT COUNT(*) FROM email_queue WHERE idempotency_key LIKE ?1) + (SELECT COUNT(*) FROM messages WHERE idempotency_key LIKE ?1)",
        params![format!("{}%", prefix)], |r| r.get(0),
    ).map_err(err)?;
    if used > 0 { return Err("This message is already in the outbox.".into()); }
    let stamp = now();
    let mut queued = Queued { emails: 0, texts: 0 };

    if d.email {
        for p in list.iter().filter(|p| email::is_plausible_email(&p.email)) {
            let v = vars(&tx, &p.name);
            tx.execute(
                "INSERT INTO email_queue (id, \"to\", subject, body, status, idempotency_key, created_at, updated_at, device_id) VALUES (?1, ?2, ?3, ?4, 'queued', ?5, ?6, ?6, 'local')",
                params![new_id(), p.email.trim(), email::render(&d.subject, &v, false), email::render_body(&d.body, &v), format!("{}{}", prefix, p.id), stamp],
            ).map_err(err)?;
            queued.emails += 1;
        }
    }

    if d.sms {
        let from = sender(&tx)?;
        // people who get exactly the same text share a submission, up to the provider's limit
        let mut groups: Vec<(String, Vec<(String, String)>)> = vec![];
        for p in &list {
            let Some(number) = normalize_msisdn(&p.phone) else { continue };
            let text = email::render(&d.sms_body, &vars(&tx, &p.name), false);
            if text.chars().count() > sms::MAX_CHARS { return Err(format!("The SMS is longer than {} characters.", sms::MAX_CHARS)); }
            match groups.iter_mut().find(|(t, g)| *t == text && g.len() < sms::MAX_RECIPIENTS) {
                Some((_, g)) => g.push((p.id.clone(), number)),
                None => groups.push((text, vec![(p.id.clone(), number)])),
            }
        }
        for (text, group) in groups {
            let batch = format!("lkz-{}", new_id());
            for (id, number) in group {
                insert_sms(&tx, &batch, &from, Some(&id), &number, &text, &format!("{}sms:{}", prefix, id), &stamp)?;
                queued.texts += 1;
            }
        }
    }

    if queued.emails + queued.texts == 0 { return Err("None of the chosen people has the contact details needed.".into()); }
    tx.execute(
        "INSERT INTO audit_log (id, user_id, action, entity, entity_id, details, created_at, updated_at, device_id) VALUES (?1, COALESCE((SELECT user_id FROM session_actor), 'system'), 'COMPOSE_MESSAGE', 'messages', ?2, ?3, ?4, ?4, 'local')",
        params![new_id(), d.request_id, format!("{} email(s) and {} SMS put in the outbox", queued.emails, queued.texts), stamp],
    ).map_err(err)?;
    tx.commit().map_err(err)?;
    Ok(queued)
}

#[allow(clippy::too_many_arguments)]
fn insert_sms(conn: &Connection, batch: &str, from: &str, employee: Option<&str>, number: &str, text: &str, key: &str, stamp: &str) -> Result<(), String> {
    conn.execute(
        "INSERT OR IGNORE INTO messages (id, channel, employee_id, recipient, body, status, idempotency_key, batch_key, sender, created_at, updated_at) VALUES (?1, 'sms', ?2, ?3, ?4, 'queued', ?5, ?6, ?7, ?8, ?8)",
        params![new_id(), employee, number, text, key, batch, from, stamp],
    ).map_err(err)?;
    Ok(())
}

// ------------------------------------------------------- automatic texts
pub fn ensure_sms_templates(conn: &Connection) -> Result<(), String> {
    let stamp = now();
    for (name, body) in SMS_TEMPLATES {
        conn.execute(
            "INSERT INTO email_templates (id, name, subject, body_text, active, created_at, updated_at, device_id)
             SELECT ?1, ?2, 'SMS', ?3, 1, ?4, ?4, 'local' WHERE NOT EXISTS (SELECT 1 FROM email_templates WHERE name = ?2 AND deleted_at IS NULL)",
            params![new_id(), format!("{}{}", SMS_PREFIX, name), body, stamp],
        ).map_err(err)?;
    }
    Ok(())
}

/// The SMS wording for someone who reads `code`. Falls back to English.
pub fn sms_text(conn: &Connection, template: &str, code: &str) -> Option<String> {
    let stored = format!("{SMS_PREFIX}{template}");
    if code != "en" {
        if let Some((_, body)) = crate::language::own_template(conn, &stored, code) { return Some(body); }
        if let Some(body) = crate::language::sms(code, template) { return Some(body.to_string()); }
    }
    conn.query_row("SELECT body_text FROM email_templates WHERE name = ?1 AND deleted_at IS NULL LIMIT 1", params![stored], |r| r.get(0))
        .optional().ok().flatten()
        .or_else(|| SMS_TEMPLATES.iter().find(|(n, _)| *n == template).map(|(_, b)| b.to_string()))
}

/// Queues the SMS that goes with a leave email, when SMS is set up and the person has a mobile number.
/// Called inside the same transaction as the leave change.
pub fn queue_leave_sms(conn: &Connection, template: &str, application_id: &str, phone: &str, vars: &[(&str, String)], key: &str) -> Result<(), String> {
    if !SMS_TEMPLATES.iter().any(|(n, _)| *n == template) { return Ok(()) }
    let o = options(conn);
    let wanted = if template == "Return Reminder" { o.reminders } else { o.sms_on_decision };
    let now_on = account(conn, provider(conn));
    let from = now_on.sender;
    if !wanted || from.is_empty() || !now_on.has_token { return Ok(()); }
    let Some(number) = normalize_msisdn(phone) else { return Ok(()) };
    let mut all = vars.to_vec();
    all.push(("company", setting(conn, "org_name")));
    let employee: Option<String> = conn.query_row("SELECT employee_id FROM applications WHERE id = ?1", params![application_id], |r| r.get(0)).optional().map_err(err)?.flatten();
    let code = employee.as_deref().map_or_else(|| "en".to_string(), |id| crate::language::of(conn, id));
    let Some(body) = sms_text(conn, template, &code) else { return Ok(()) };
    let text: String = email::render(&body, &all, false).chars().take(sms::MAX_CHARS).collect();
    insert_sms(conn, &format!("lkz-{}", new_id()), &from, employee.as_deref(), &number, &text, key, &now())
}

/// (application, employee name, email, phone, reference, reporting date, language)
type Due = (String, String, Option<String>, Option<String>, String, String, String);

#[derive(Serialize, Debug, Default)]
pub struct Reminders { pub returning: usize, pub overdue: usize }

/// Return reminders (up to two days ahead) and overdue-return notices to HR. Safe to run repeatedly.
pub fn queue_reminders(conn: &mut Connection, today: NaiveDate) -> Result<Reminders, String> {
    let mut done = Reminders::default();
    if !options(conn).reminders { return Ok(done); }
    let tx = conn.transaction().map_err(err)?;
    let mut hr = setting(&tx, "report_email");
    if hr.is_empty() { hr = tx.query_row("SELECT email FROM users WHERE active = 1 ORDER BY created_at, id LIMIT 1", [], |r| r.get(0)).unwrap_or_default(); }
    let rows: Vec<Due> = {
        let mut stmt = tx.prepare(
            "SELECT a.id, e.full_name, e.email, e.phone, a.reference, a.reporting_date, e.language FROM applications a JOIN employees e ON e.id = a.employee_id
             WHERE a.status = 'Approved' AND a.deleted_at IS NULL AND a.reporting_date IS NOT NULL AND a.start_date <= ?1 AND a.reporting_date <= ?2 AND a.reporting_date >= ?3",
        ).map_err(err)?;
        // overdue notices stop after a month, so old records do not suddenly all write at once
        let found = stmt.query_map(params![today.to_string(), (today + Duration::days(2)).to_string(), (today - Duration::days(30)).to_string()],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?))).map_err(err)?;
        found.collect::<Result<_, _>>().map_err(err)?
    };
    for (id, name, address, phone, reference, reporting, code) in rows {
        let Ok(date) = NaiveDate::parse_from_str(&reporting, "%Y-%m-%d") else { continue };
        // overdue notices go to HR, so they stay in English
        let written_in = if date >= today { code.as_str() } else { "en" };
        let vars = vec![("employee_name", name), ("reference", reference), ("reporting_date", crate::language::date(written_in, &reporting))];
        if date >= today {
            let key = format!("Return Reminder:{}:{}", id, reporting);
            if email::enqueue_template_in(&tx, &code, "Return Reminder", address.as_deref(), &vars, Some(key.clone()))? != "duplicate" { done.returning += 1; }
            queue_leave_sms(&tx, "Return Reminder", &id, phone.as_deref().unwrap_or(""), &vars, &format!("sms:{}", key))?;
        } else if email::enqueue_template(&tx, "Overdue Return", Some(&hr), &vars, Some(format!("Overdue Return:{}:{}", id, reporting)))? != "duplicate" {
            done.overdue += 1;
        }
    }
    tx.commit().map_err(err)?;
    Ok(done)
}

// ---------------------------------------------------------------- outbox
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SmsRow {
    pub batch: String,
    pub body: String,
    pub first: String,
    pub count: i64,
    /// queued | sending | accepted | submitted | delivered | partial | failed | needs_review
    pub status: String,
    /// Who took it; empty while it has not left.
    pub provider: String,
    pub error: Option<String>,
    pub created_at: String,
}

pub fn sms_outbox(conn: &Connection) -> Result<Vec<SmsRow>, String> {
    let mut stmt = conn.prepare(
        "SELECT m.batch_key, m.body, COALESCE(MIN(e.full_name), MIN(m.recipient)), COUNT(*),
                CASE WHEN MIN(m.status) = MAX(m.status) THEN MIN(m.status)
                     WHEN SUM(m.status IN ('queued', 'sending')) > 0 THEN 'queued'
                     WHEN SUM(m.status = 'accepted') > 0 THEN 'accepted'
                     WHEN SUM(m.status IN ('failed', 'needs_review')) > 0 THEN 'partial'
                     ELSE 'submitted' END,
                MAX(m.error), MIN(m.created_at), COALESCE(MAX(m.provider), '')
         FROM messages m LEFT JOIN employees e ON e.id = m.employee_id WHERE m.channel = 'sms' GROUP BY m.batch_key ORDER BY MIN(m.created_at) DESC LIMIT 200",
    ).map_err(err)?;
    let rows = stmt.query_map([], |r| Ok(SmsRow { batch: r.get(0)?, body: r.get(1)?, first: r.get(2)?, count: r.get(3)?, status: r.get(4)?, error: r.get(5)?, created_at: r.get(6)?, provider: r.get(7)? })).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

pub struct Batch { pub key: String, pub sender: String, pub body: String, pub recipients: Vec<String> }

/// Takes queued batches and marks them "sending". `only` limits it to idempotency keys matching these patterns.
pub fn take_sms(conn: &Connection, only: Option<&[String]>) -> Result<Vec<Batch>, String> {
    let mut stmt = conn.prepare("SELECT batch_key, sender, body, recipient, idempotency_key FROM messages WHERE channel = 'sms' AND status = 'queued' ORDER BY created_at, batch_key, rowid").map_err(err)?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, String>(4)?))).map_err(err)?;
    let current = sender(conn).ok();
    let mut batches: Vec<Batch> = vec![];
    for row in rows {
        let (key, sender, body, recipient, idem) = row.map_err(err)?;
        if only.is_some_and(|p| !p.iter().any(|p| like(&idem, p))) { continue; }
        match batches.iter_mut().find(|b| b.key == key) {
            Some(b) => b.recipients.push(recipient),
            // sender names differ between providers, so the one switched on now is used
            None => batches.push(Batch { key, sender: current.clone().unwrap_or(sender), body, recipients: vec![recipient] }),
        }
    }
    for b in &batches { conn.execute("UPDATE messages SET status = 'sending', updated_at = ?1 WHERE batch_key = ?2", params![now(), b.key]).map_err(err)?; }
    Ok(batches)
}

/// SQL LIKE with `%` only, which is all the patterns here use.
pub fn like(value: &str, pattern: &str) -> bool {
    match pattern.split_once('%') {
        None => value == pattern,
        Some((head, rest)) => value.strip_prefix(head).is_some_and(|tail| rest.is_empty() || (0..=tail.len()).any(|i| tail.is_char_boundary(i) && like(&tail[i..], rest))),
    }
}

pub struct SmsResult { pub key: String, pub provider: &'static str, pub outcome: Result<sms::Submission, SmsError> }

/// Network only: call WITHOUT the database lock. Stops at the first problem that would hit every batch.
pub fn deliver_sms(client: &dyn Gateway, batches: Vec<Batch>) -> Vec<SmsResult> {
    let mut stop: Option<String> = None;
    batches.into_iter().map(|b| {
        let outcome = match &stop {
            Some(why) => Err(SmsError::Retry(why.clone())),
            None => client.send(&b.sender, &b.body, &b.recipients, &b.key),
        };
        if let Err(SmsError::Retry(why)) = &outcome { stop = Some(why.clone()); }
        SmsResult { key: b.key, provider: client.id(), outcome }
    }).collect()
}

#[derive(Serialize, Debug, Default)]
pub struct SmsSummary { pub accepted: usize, pub waiting: usize, pub failed: usize, pub errors: Vec<String> }

/// The provider's own words for progress, mapped to ours. "delivered" only ever comes from the provider.
fn state_of(provider: &str) -> &'static str {
    match provider { "submitted" | "sent" => "submitted", "delivered" => "delivered", "partial" => "partial", "failed" | "cancelled" => "failed", "needs_review" => "needs_review", _ => "accepted" }
}

pub fn record_sms(conn: &Connection, results: &[SmsResult]) -> Result<SmsSummary, String> {
    let mut s = SmsSummary::default();
    for r in results {
        let (status, provider_id, error) = match &r.outcome {
            Ok(sub) => { s.accepted += 1; (state_of(&sub.status), Some(sub.id.clone()).filter(|i| !i.is_empty()), None) }
            // stays in the outbox; the next try reuses the same key, so it cannot be charged twice
            Err(SmsError::Retry(e)) => { s.waiting += 1; ("queued", None, Some(e.clone())) }
            Err(SmsError::Rejected(e)) => { s.failed += 1; ("failed", None, Some(e.clone())) }
        };
        if let Some(e) = &error { if s.errors.len() < 3 && !s.errors.contains(e) { s.errors.push(e.clone()); } }
        conn.execute("UPDATE messages SET status = ?1, provider_id = COALESCE(?2, provider_id), error = ?3, updated_at = ?4, provider = ?6 WHERE batch_key = ?5", params![status, provider_id, error, now(), r.key, r.provider]).map_err(err)?;
        let Ok(sub) = &r.outcome else { continue };
        if !sub.parts.is_empty() {
            // each person has a message of their own; a campaign number must not stand in for it
            conn.execute("UPDATE messages SET provider_id = NULL WHERE batch_key = ?1", params![r.key]).map_err(err)?;
            for (number, id) in &sub.parts {
                conn.execute("UPDATE messages SET provider_id = ?1 WHERE batch_key = ?2 AND recipient = ?3", params![id, r.key, number]).map_err(err)?;
            }
        }
        for (number, why) in &sub.refused {
            conn.execute("UPDATE messages SET status = 'failed', error = ?1, provider_id = NULL WHERE batch_key = ?2 AND recipient = ?3", params![why, r.key, number]).map_err(err)?;
        }
    }
    Ok(s)
}

/// Failed and interrupted texts go back in the queue. A send whose outcome is unknown keeps its key, so it
/// cannot be charged twice; one the provider took and then failed needs a new key to be sent at all.
pub fn retry_sms(conn: &Connection) -> Result<usize, String> {
    let taken: Vec<String> = {
        let mut stmt = conn.prepare("SELECT DISTINCT batch_key FROM messages WHERE channel = 'sms' AND status = 'failed' AND provider IS NOT NULL AND provider_id IS NOT NULL").map_err(err)?;
        let rows = stmt.query_map([], |r| r.get(0)).map_err(err)?;
        rows.collect::<Result<_, _>>().map_err(err)?
    };
    for key in taken {
        conn.execute("UPDATE messages SET batch_key = ?1, provider_id = NULL WHERE batch_key = ?2 AND status = 'failed'", params![format!("lkz-{}", new_id()), key]).map_err(err)?;
    }
    conn.execute("UPDATE messages SET status = 'queued', error = NULL, updated_at = ?1 WHERE channel = 'sms' AND status IN ('failed', 'sending')", params![now()]).map_err(err)
}

/// Texts whose story is not over, oldest check first: (provider, message id). WeSendSMS stops at
/// "submitted"; Njiwa SMS goes on to say whether the phone received it.
pub fn pending_sms(conn: &Connection) -> Result<Vec<(String, String)>, String> {
    let mut stmt = conn.prepare(
        "SELECT COALESCE(provider, 'wesend'), provider_id FROM messages WHERE channel = 'sms' AND provider_id IS NOT NULL
           AND (status = 'accepted' OR (status = 'submitted' AND provider = 'njiwa' AND created_at >= ?1))
         GROUP BY 1, 2 ORDER BY MIN(updated_at) LIMIT 30").map_err(err)?;
    let since = (chrono::Utc::now() - Duration::days(3)).to_rfc3339();
    let rows = stmt.query_map(params![since], |r| Ok((r.get(0)?, r.get(1)?))).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

pub struct Checked { pub provider: String, pub id: String, pub found: sms::Submission }

pub fn record_statuses(conn: &Connection, checked: &[Checked]) -> Result<usize, String> {
    const ONE_SEND: &str = "channel = 'sms' AND COALESCE(provider, 'wesend') = ?4 AND provider_id = ?5";
    for c in checked {
        let f = &c.found;
        if f.each.is_empty() && !f.finished {
            conn.execute(&format!("UPDATE messages SET status = ?1, error = ?2, updated_at = ?3 WHERE {ONE_SEND}"), params![state_of(&f.status), f.reason, now(), c.provider, c.id]).map_err(err)?;
            continue;
        }
        let ours: Vec<String> = {
            let mut stmt = conn.prepare("SELECT recipient FROM messages WHERE channel = 'sms' AND COALESCE(provider, 'wesend') = ?1 AND provider_id = ?2").map_err(err)?;
            let rows = stmt.query_map(params![c.provider, c.id], |r| r.get(0)).map_err(err)?;
            rows.collect::<Result<_, _>>().map_err(err)?
        };
        for number in ours {
            let (status, why) = match f.each.iter().find(|(n, _, _)| *n == number) {
                Some((_, status, why)) => (state_of(status), why.clone()),
                // the send is over and this number was never in it
                None if f.finished => ("failed", Some("Not sent: the number is invalid or on the do-not-send list.".to_string())),
                None => ("accepted", None),
            };
            conn.execute(&format!("UPDATE messages SET status = ?1, error = ?2, updated_at = ?3 WHERE {ONE_SEND} AND recipient = ?6"), params![status, why, now(), c.provider, c.id, number]).map_err(err)?;
        }
    }
    Ok(checked.len())
}
