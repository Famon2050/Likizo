use std::time::Duration;

use base64::Engine;
use lettre::{
    message::{header::ContentType, Attachment, Mailbox, MultiPart, SinglePart},
    transport::smtp::authentication::Credentials,
    Address, Message, SmtpTransport, Transport,
};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use crate::seed::SeedResult;

// ------------------------------------------------------------------ types
#[derive(Serialize)]
pub struct EmailQueueItem {
    pub id: String,
    pub to_address: String,
    pub subject: String,
    pub body: String,
    pub status: String,
    pub created_at: String,
    /// Last delivery message (error text for failed / skipped mails).
    pub error: Option<String>,
}

#[derive(Serialize, Deserialize)]
pub struct EmailTemplate {
    pub id: String,
    pub name: String,
    pub subject: String,
    pub body_text: String,
}

#[derive(Serialize)]
pub struct EmailRunSummary {
    pub sent: usize,
    pub failed: usize,
    pub errors: Vec<String>,
}

#[derive(Clone)]
pub struct SmtpConfig {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub pass: String,
    /// "starttls" | "ssl" | "none"
    pub encryption: String,
    pub from_name: String,
    pub from_email: String,
    /// The organisation logo (picture bytes and type), shown at the top of each message.
    pub logo: Option<(Vec<u8>, String)>,
}

pub struct QueuedEmail {
    pub id: String,
    pub to: String,
    pub subject: String,
    pub body: String,
}

pub struct DeliveryResult {
    pub id: String,
    pub outcome: Result<String, String>,
}

pub const NO_RECIPIENT: &str = "(no email address)";

fn new_id() -> String { uuid::Uuid::now_v7().to_string() }
fn now_ts() -> String { chrono::Utc::now().to_rfc3339() }

// ------------------------------------------------------- queue & templates
pub fn get_email_queue(conn: &Connection) -> Result<Vec<EmailQueueItem>, String> {
    let mut stmt = conn.prepare(
        "SELECT q.id, q.\"to\", COALESCE(q.subject, ''), COALESCE(q.body, ''), COALESCE(q.status, 'queued'), q.created_at,
                (SELECT l.smtp_response FROM email_log l WHERE l.queue_id = q.id AND l.deleted_at IS NULL ORDER BY l.created_at DESC LIMIT 1)
         FROM email_queue q WHERE q.deleted_at IS NULL ORDER BY q.created_at DESC LIMIT 200",
    ).map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], |row| {
        Ok(EmailQueueItem { id: row.get(0)?, to_address: row.get(1)?, subject: row.get(2)?, body: row.get(3)?, status: row.get(4)?, created_at: row.get(5)?, error: row.get(6)? })
    }).map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

pub fn get_email_templates(conn: &Connection) -> Result<Vec<EmailTemplate>, String> {
    let mut stmt = conn.prepare("SELECT id, name, COALESCE(subject, ''), COALESCE(body_text, '') FROM email_templates WHERE deleted_at IS NULL ORDER BY name ASC").map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], |row| Ok(EmailTemplate { id: row.get(0)?, name: row.get(1)?, subject: row.get(2)?, body_text: row.get(3)? })).map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

pub fn update_email_template(conn: &Connection, tpl: EmailTemplate) -> Result<(), String> {
    if tpl.subject.trim().is_empty() { return Err("The subject cannot be empty.".into()); }
    if tpl.body_text.trim().is_empty() { return Err("The body cannot be empty.".into()); }
    let changed = conn.execute(
        "UPDATE email_templates SET subject = ?1, body_text = ?2, updated_at = ?3 WHERE id = ?4",
        params![tpl.subject, tpl.body_text, now_ts(), tpl.id],
    ).map_err(|e| e.to_string())?;
    if changed == 0 { return Err("Template not found.".into()); }
    Ok(())
}

/// Moves failed (and stuck "sending") messages back to the queue. Skipped mails are left alone.
pub fn retry_failed(conn: &Connection) -> Result<usize, String> {
    conn.execute("UPDATE email_queue SET status = 'queued', updated_at = ?1 WHERE status IN ('failed', 'sending') AND deleted_at IS NULL", params![now_ts()]).map_err(|e| e.to_string())
}

// ----------------------------------------------------------- rendering
pub fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;")
}

/// Replaces {{placeholders}}; unknown ones become empty. With `escape` values are HTML-escaped.
pub fn render(template: &str, vars: &[(&str, String)], escape: bool) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(i) = rest.find("{{") {
        out.push_str(&rest[..i]);
        let after = &rest[i + 2..];
        match after.find("}}") {
            Some(j) => {
                let key = after[..j].trim();
                let val = vars.iter().find(|(k, _)| *k == key).map(|(_, v)| v.as_str()).unwrap_or("");
                if escape { out.push_str(&html_escape(val)); } else { out.push_str(val); }
                rest = &after[j + 2..];
            }
            None => { out.push_str(&rest[i..]); rest = ""; break; }
        }
    }
    out.push_str(rest);
    out
}

pub(crate) fn looks_like_html(s: &str) -> bool {
    s.as_bytes().windows(2).any(|w| w[0] == b'<' && (w[1].is_ascii_alphabetic() || w[1] == b'/'))
}

fn plain_to_html(text: &str) -> String {
    format!(
        "<div style=\"font-family:Arial,Helvetica,sans-serif;font-size:14px;line-height:1.55;color:#111827\">{}</div>",
        html_escape(text).replace("\r\n", "\n").replace('\n', "<br>\n")
    )
}

/// Body for sending: plain-text templates keep their line breaks, HTML templates are used as written.
pub fn render_body(template_body: &str, vars: &[(&str, String)]) -> String {
    if looks_like_html(template_body) { render(template_body, vars, true) } else { plain_to_html(&render(template_body, vars, false)) }
}

pub fn strip_tags(html: &str) -> String {
    let mut out = String::new();
    let mut tag = String::new();
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => { in_tag = true; tag.clear(); }
            '>' if in_tag => {
                in_tag = false;
                let t = tag.trim_start_matches('/').to_lowercase();
                if t.starts_with("br") || t.starts_with("p") || t.starts_with("div") || t.starts_with("li") || t.starts_with("tr") { out.push('\n'); }
            }
            _ if in_tag => tag.push(c),
            _ => out.push(c),
        }
    }
    out.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").lines().map(|l| l.trim_end()).collect::<Vec<_>>().join("\n").trim().to_string()
}

pub fn is_plausible_email(s: &str) -> bool {
    let s = s.trim();
    match s.split_once('@') {
        Some((local, domain)) => !local.is_empty() && domain.contains('.') && !domain.starts_with('.') && !domain.ends_with('.') && !s.chars().any(char::is_whitespace),
        None => false,
    }
}

// ------------------------------------------------- default templates (15)
pub const DEFAULT_TEMPLATES: [(&str, &str, &str); 15] = [
    ("Receipt Acknowledgment", "Leave application received: {{reference}}", "Hello {{employee_name}},\n\nYour leave request has been received and registered in Likizo.\n\nReference: {{reference}}\nLeave type: {{leave_type}}\nRequested dates: {{start_date}} to {{end_date}}\nReporting date: {{reporting_date}}\nDays requested: {{days}}\n\nHR will review the request and may ask for additional information.\nPlease quote {{reference}} if you write to us about it."),
    ("Approval Required", "Action required: Leave for {{employee_name}} ({{reference}})", "Hello {{approver_name}},\n\nA leave request needs your decision.\nEmployee: {{employee_name}}\nDates: {{start_date}} to {{end_date}}\nDays: {{days}}\n\nOpen the request to approve or reject."),
    ("Leave Approved", "Leave approved — {{start_date}} to {{end_date}} ({{reference}})", "Hello {{employee_name}},\n\nYour leave request has been approved.\n\nReference: {{reference}}\nApproved dates: {{start_date}} to {{end_date}}\nReporting date: {{reporting_date}}\nDays deducted: {{days}}\n\nPlease report back to work on {{reporting_date}}."),
    ("Leave Rejected", "Leave request not approved — {{reference}}", "Hello {{employee_name}},\n\nYour leave request has not been approved.\nReason: {{decision_reason}}\n\nYour leave balance has not been changed."),
    ("Information Requested", "More information needed for your leave request — {{reference}}", "Hello {{employee_name}},\n\nHR needs more information before your leave request can be decided.\n\nPlease provide:\n{{info_needed}}"),
    ("Leave Cancelled", "Leave cancelled — {{reference}}", "Hello {{employee_name}},\n\nThe following leave has been cancelled.\nReference: {{reference}}\nOriginal dates: {{start_date}} to {{end_date}}\n\nBalance effect: Days returned: {{days}}"),
    ("Pending Approval Reminder", "Reminder: {{days_pending}} day(s) pending — {{employee_name}} ({{reference}})", "Hello {{approver_name}},\n\nThis is a reminder that a leave request is still awaiting your decision.\nEmployee: {{employee_name}}\nPending: {{days_pending}} day(s)"),
    ("Escalation", "Escalated: Leave request overdue for decision — {{reference}}", "Hello,\n\nA leave request has been escalated because it has not been decided within the expected time.\nEmployee: {{employee_name}}\nReference: {{reference}}"),
    ("Return Reminder", "Returning to work on {{reporting_date}} — {{reference}}", "Hello {{employee_name}},\n\nThis is a reminder that your leave ends soon.\nReporting date: {{reporting_date}}\n\nPlease report back to work on {{reporting_date}}."),
    ("Overdue Return", "Not yet reported back — {{employee_name}} ({{reference}})", "Hello,\n\nOur records show that {{employee_name}} has not yet been marked as returned from leave.\nReporting date: {{reporting_date}}"),
    ("Balance Adjustment", "Your leave balance has been updated — {{reference}}", "Hello {{employee_name}},\n\nYour {{leave_type}} balance has been updated by HR.\nAdjustment: {{adjustment_days}} day(s)\nReason: {{adjustment_reason}}"),
    ("Expiry Reminder", "{{expiring_days}} leave days expire on {{expiry_date}}", "Hello {{employee_name}},\n\nYou have leave days that will expire soon.\nDays expiring: {{expiring_days}}\nExpiry date: {{expiry_date}}"),
    ("Monthly HR Summary", "{{company}} leave summary — {{report_period}}", "Hello,\n\nHere is the leave and absence summary for {{report_period}}.\nGranted: {{granted_count}}\nRejected: {{rejected_count}}"),
    ("Import Summary", "Import completed — {{import_summary}}", "Hello {{approver_name}},\n\nYour import has finished.\nResult: {{import_summary}}\n\nRollback is available for 24 hours."),
    ("Password Reset", "Reset your {{system_name}} password", "Hello {{employee_name}},\n\nA password reset was requested for your account.\nReset link: {{reset_link}}\nThis link expires in {{reset_expiry}}."),
];

/// Inserts the standard templates that are missing (existing, possibly edited ones are never touched).
pub fn seed_email_templates(conn: &mut Connection) -> Result<SeedResult, String> {
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let now = now_ts();
    let mut res = SeedResult::default();
    for (name, subject, body) in DEFAULT_TEMPLATES {
        let found: i64 = tx.query_row("SELECT COUNT(*) FROM email_templates WHERE name = ?1 AND deleted_at IS NULL", params![name], |r| r.get(0)).map_err(|e| e.to_string())?;
        if found > 0 { res.existing += 1; continue; }
        tx.execute("INSERT INTO email_templates (id, name, subject, body_text, active, created_at, updated_at, device_id) VALUES (?1, ?2, ?3, ?4, 1, ?5, ?5, 'local')", params![new_id(), name, subject, body, now]).map_err(|e| e.to_string())?;
        res.added += 1;
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(res)
}

/// Renders a template (DB version if present, built-in default otherwise) and puts it in the queue.
/// Returns "queued", "skipped" (recipient has no address) or "duplicate" (same idempotency key already queued).
pub fn enqueue_template(conn: &Connection, template: &str, to: Option<&str>, vars: &[(&str, String)], idempotency_key: Option<String>) -> Result<&'static str, String> {
    enqueue_template_in(conn, "en", template, to, vars, idempotency_key)
}

/// The subject and message of a template for someone who reads `code`. Falls back to English.
pub fn template_text(conn: &Connection, template: &str, code: &str) -> Result<(String, String), String> {
    if code != "en" {
        if let Some(t) = crate::language::own_template(conn, template, code).filter(|t| !t.0.trim().is_empty()) { return Ok(t); }
        if let Some((s, b)) = crate::language::email(code, template) { return Ok((s.to_string(), b.to_string())); }
    }
    match conn.query_row::<(String, String), _, _>(
        "SELECT COALESCE(subject, ''), COALESCE(body_text, '') FROM email_templates WHERE name = ?1 AND deleted_at IS NULL AND active = 1 LIMIT 1",
        params![template], |r| Ok((r.get(0)?, r.get(1)?)),
    ) {
        Ok(t) if !t.0.trim().is_empty() && !t.1.trim().is_empty() => Ok(t),
        _ => DEFAULT_TEMPLATES.iter().find(|(n, _, _)| *n == template).map(|(_, s, b)| (s.to_string(), b.to_string())).ok_or_else(|| format!("Unknown email template: {}", template)),
    }
}

/// As `enqueue_template`, in the recipient's language.
pub fn enqueue_template_in(conn: &Connection, code: &str, template: &str, to: Option<&str>, vars: &[(&str, String)], idempotency_key: Option<String>) -> Result<&'static str, String> {
    if let Some(key) = &idempotency_key {
        let dup: i64 = conn.query_row("SELECT COUNT(*) FROM email_queue WHERE idempotency_key = ?1", params![key], |r| r.get(0)).map_err(|e| e.to_string())?;
        if dup > 0 { return Ok("duplicate"); }
    }

    let (subject_tpl, body_tpl) = template_text(conn, template, code)?;

    let company: String = conn.query_row("SELECT value FROM settings WHERE key = 'org_name'", [], |r| r.get(0)).unwrap_or_default();
    let mut all: Vec<(&str, String)> = vars.to_vec();
    all.push(("company", company));
    all.push(("system_name", "Likizo".to_string()));

    let subject = render(&subject_tpl, &all, false);
    let body = render_body(&body_tpl, &all);
    let recipient = to.map(str::trim).filter(|t| is_plausible_email(t));
    let (to_addr, status) = match recipient { Some(t) => (t.to_string(), "queued"), None => (NO_RECIPIENT.to_string(), "skipped") };

    let id = new_id();
    let now = now_ts();
    conn.execute(
        "INSERT INTO email_queue (id, \"to\", subject, body, status, idempotency_key, created_at, updated_at, device_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7, 'local')",
        params![id, to_addr, subject, body, status, idempotency_key, now],
    ).map_err(|e| e.to_string())?;
    if status == "skipped" {
        log_result(conn, &id, "Not sent: the recipient has no valid email address on file.", &now)?;
    }
    Ok(status)
}

pub(crate) fn log_result(conn: &Connection, queue_id: &str, response: &str, now: &str) -> Result<(), String> {
    conn.execute("INSERT INTO email_log (id, queue_id, smtp_response, sent_at, created_at, updated_at, device_id) VALUES (?1, ?2, ?3, ?4, ?4, ?4, 'local')", params![new_id(), queue_id, response, now]).map_err(|e| e.to_string())?;
    Ok(())
}

// ----------------------------------------------------------------- SMTP
fn setting(conn: &Connection, key: &str) -> String {
    conn.query_row("SELECT value FROM settings WHERE key = ?1", params![key], |r| r.get::<_, String>(0)).unwrap_or_default().trim().to_string()
}

pub fn load_smtp_config(conn: &Connection) -> Result<SmtpConfig, String> {
    let host = setting(conn, "smtp_host");
    if host.is_empty() {
        return Err("SMTP is not configured. Open Messages → Email → Settings and enter your mail server details.".into());
    }
    let encryption = match setting(conn, "smtp_encryption").to_lowercase().as_str() { "ssl" => "ssl", "none" => "none", _ => "starttls" }.to_string();
    let default_port = match encryption.as_str() { "ssl" => 465, "none" => 25, _ => 587 };
    let port = setting(conn, "smtp_port").parse::<u16>().ok().filter(|p| *p > 0).unwrap_or(default_port);
    let user = setting(conn, "smtp_user");
    let from_email = { let f = setting(conn, "smtp_from_email"); if f.is_empty() { user.clone() } else { f } };
    if !is_plausible_email(&from_email) {
        return Err("Set a valid \"From email\" (or a username that is an email address) in Messages → Email → Settings.".into());
    }
    let from_name = { let n = setting(conn, "smtp_from_name"); if n.is_empty() { setting(conn, "org_name") } else { n } };
    let logo = decode_logo(&setting(conn, "org_logo"));
    Ok(SmtpConfig { host, port, user, pass: setting(conn, "smtp_pass"), encryption, from_name, from_email, logo })
}

fn decode_logo(data_url: &str) -> Option<(Vec<u8>, String)> {
    let (head, body) = data_url.split_once(";base64,")?;
    let mime = head.strip_prefix("data:")?;
    let bytes = base64::engine::general_purpose::STANDARD.decode(body).ok()?;
    Some((bytes, mime.to_string()))
}

fn build_transport(cfg: &SmtpConfig) -> Result<SmtpTransport, String> {
    let builder = match cfg.encryption.as_str() {
        "ssl" => SmtpTransport::relay(&cfg.host),
        "none" => Ok(SmtpTransport::builder_dangerous(&cfg.host)),
        _ => SmtpTransport::starttls_relay(&cfg.host),
    }.map_err(|e| format!("Invalid SMTP server \"{}\": {}", cfg.host, e))?;
    let mut builder = builder.port(cfg.port).timeout(Some(Duration::from_secs(20)));
    if !cfg.user.is_empty() { builder = builder.credentials(Credentials::new(cfg.user.clone(), cfg.pass.clone())); }
    Ok(builder.build())
}

fn build_message(cfg: &SmtpConfig, to: &str, subject: &str, html: &str) -> Result<Message, String> {
    let address: Address = cfg.from_email.parse().map_err(|_| format!("Invalid From address: {}", cfg.from_email))?;
    let from = Mailbox::new(if cfg.from_name.is_empty() { None } else { Some(cfg.from_name.clone()) }, address);
    let to: Mailbox = to.trim().parse().map_err(|_| format!("Invalid recipient address: {}", to))?;
    let builder = Message::builder().from(from).to(to).subject(subject);
    let plain = strip_tags(html);
    let logo = cfg.logo.as_ref().and_then(|(bytes, mime)| Some((bytes.clone(), ContentType::parse(mime).ok()?)));
    match logo {
        None => builder.multipart(MultiPart::alternative_plain_html(plain, html.to_string())),
        Some((bytes, kind)) => {
            let with_logo = format!("<p><img src=\"cid:org-logo\" alt=\"\" style=\"max-height:64px\"></p>{}", html);
            builder.multipart(
                MultiPart::alternative().singlepart(SinglePart::plain(plain)).multipart(
                    MultiPart::related().singlepart(SinglePart::html(with_logo)).singlepart(Attachment::new_inline("org-logo".into()).body(bytes, kind)),
                ),
            )
        }
    }
    .map_err(|e| format!("Could not build the message: {}", e))
}

/// Takes the queued messages and marks them "sending" so a double click cannot send them twice.
pub fn take_queued(conn: &Connection) -> Result<Vec<QueuedEmail>, String> {
    take_queued_matching(conn, None)
}

/// As above, limited to messages whose key matches one of the patterns.
pub fn take_queued_matching(conn: &Connection, only: Option<&[String]>) -> Result<Vec<QueuedEmail>, String> {
    let mut stmt = conn.prepare("SELECT id, \"to\", COALESCE(subject, ''), COALESCE(body, ''), COALESCE(idempotency_key, '') FROM email_queue WHERE status = 'queued' AND deleted_at IS NULL ORDER BY created_at ASC").map_err(|e| e.to_string())?;
    let items: Vec<QueuedEmail> = stmt.query_map([], |r| Ok((QueuedEmail { id: r.get(0)?, to: r.get(1)?, subject: r.get(2)?, body: r.get(3)? }, r.get::<_, String>(4)?))).map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .filter(|(_, key)| only.is_none_or(|p| p.iter().any(|p| crate::messaging::like(key, p))))
        .map(|(mail, _)| mail)
        .take(200)
        .collect();
    let now = now_ts();
    for it in &items {
        conn.execute("UPDATE email_queue SET status = 'sending', updated_at = ?1 WHERE id = ?2", params![now, it.id]).map_err(|e| e.to_string())?;
    }
    Ok(items)
}

/// Network work only: must be called WITHOUT holding the database lock.
pub fn deliver(cfg: &SmtpConfig, emails: Vec<QueuedEmail>) -> Vec<DeliveryResult> {
    let transport = match build_transport(cfg) {
        Ok(t) => t,
        Err(e) => return emails.into_iter().map(|m| DeliveryResult { id: m.id, outcome: Err(e.clone()) }).collect(),
    };
    emails.into_iter().map(|m| {
        let outcome = build_message(cfg, &m.to, &m.subject, &m.body)
            .and_then(|msg| transport.send(&msg).map_err(|e| format!("{}", e)))
            .map(|resp| { let t = resp.message().collect::<Vec<_>>().join(" "); if t.is_empty() { "Accepted by server".to_string() } else { t } });
        DeliveryResult { id: m.id, outcome }
    }).collect()
}

pub fn record_results(conn: &Connection, results: &[DeliveryResult]) -> Result<EmailRunSummary, String> {
    let now = now_ts();
    let mut summary = EmailRunSummary { sent: 0, failed: 0, errors: vec![] };
    for r in results {
        let (status, response) = match &r.outcome {
            Ok(msg) => { summary.sent += 1; ("sent", msg.clone()) }
            Err(e) => {
                summary.failed += 1;
                if summary.errors.len() < 5 && !summary.errors.contains(e) { summary.errors.push(e.clone()); }
                ("failed", e.clone())
            }
        };
        conn.execute("UPDATE email_queue SET status = ?1, updated_at = ?2 WHERE id = ?3", params![status, now, r.id]).map_err(|e| e.to_string())?;
        log_result(conn, &r.id, &response, &now)?;
    }
    Ok(summary)
}

pub fn send_test(cfg: &SmtpConfig, to: &str) -> Result<(), String> {
    if !is_plausible_email(to) { return Err("Enter a valid recipient address.".into()); }
    let transport = build_transport(cfg)?;
    let html = plain_to_html("This is a test message from Likizo.\n\nIf you can read it, your email settings work.");
    let msg = build_message(cfg, to, "Likizo test email", &html)?;
    transport.send(&msg).map(|_| ()).map_err(|e| format!("{}", e))
}

/// A message with one file attached, sent at once.
pub fn send_with_attachment(cfg: &SmtpConfig, to: &str, subject: &str, text: &str, name: &str, mime: &str, data: Vec<u8>) -> Result<(), String> {
    let address: Address = cfg.from_email.parse().map_err(|_| format!("Invalid From address: {}", cfg.from_email))?;
    let from = Mailbox::new((!cfg.from_name.is_empty()).then(|| cfg.from_name.clone()), address);
    let to: Mailbox = to.trim().parse().map_err(|_| format!("Invalid recipient address: {}", to))?;
    let kind = ContentType::parse(mime).map_err(|e| e.to_string())?;
    let msg = Message::builder().from(from).to(to).subject(subject)
        .multipart(MultiPart::mixed().singlepart(SinglePart::plain(text.to_string())).singlepart(Attachment::new(name.to_string()).body(data, kind)))
        .map_err(|e| format!("Could not build the message: {}", e))?;
    build_transport(cfg)?.send(&msg).map(|_| ()).map_err(|e| format!("Could not send the email: {}", e))
}

/// One plain message sent at once. Used for codes, which must not sit readable in the queue.
pub fn send_text(cfg: &SmtpConfig, to: &str, subject: &str, text: &str) -> Result<(), String> {
    let transport = build_transport(cfg)?;
    let msg = build_message(cfg, to, subject, &plain_to_html(text))?;
    transport.send(&msg).map(|_| ()).map_err(|e| format!("Could not send the email: {}", e))
}

pub fn test_connection(cfg: &SmtpConfig) -> Result<(), String> {
    let transport = build_transport(cfg)?;
    match transport.test_connection() {
        Ok(true) => Ok(()),
        Ok(false) => Err("The server did not accept the connection.".into()),
        Err(e) => Err(format!("{}", e)),
    }
}
