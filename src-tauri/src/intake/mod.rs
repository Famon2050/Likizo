//! The intake desk: which mail is about leave, what happened to it, and the history of logged requests.
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

fn err(e: rusqlite::Error) -> String { e.to_string() }
fn now() -> String { chrono::Utc::now().to_rfc3339() }

/// Words and phrases (English and Swahili) that mark a message as being about leave.
const LEAVE_WORDS: [&str; 24] = [
    "leave", "leaves", "likizo", "ruhusa", "ugonjwa", "mgonjwa", "uzazi", "msiba", "sick", "maternity", "paternity",
    "sabbatical", "bereavement", "compassionate", "absence", "absent", "time off", "day off", "days off", "off duty",
    "medical certificate", "doctor s note", "admitted to hospital", "sitaweza kufika",
];

/// True when the subject or the start of the message talks about leave.
pub fn is_leave_mail(subject: &str, body: &str) -> bool {
    let text: String = subject.chars().chain(std::iter::once(' ')).chain(body.chars().take(3000)).collect::<String>().to_lowercase();
    let words: String = text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
    let padded = format!(" {words} ");
    LEAVE_WORDS.iter().any(|w| padded.contains(&format!(" {w} "))) || quoted_reference(&text).is_some()
}

/// The first leave number (LV-2026-000001) written in a message.
pub fn quoted_reference(text: &str) -> Option<String> {
    let upper = text.to_ascii_uppercase();
    upper.match_indices("LV-").find_map(|(at, _)| {
        let code = upper.get(at..at + 14)?;
        let b = code.as_bytes();
        (b[3..7].iter().all(u8::is_ascii_digit) && b[7] == b'-' && b[8..].iter().all(u8::is_ascii_digit)).then(|| code.to_string())
    })
}

/// What is known about one message once it has been looked at.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MailState {
    /// "new", "logged", "registered", "handled", "dismissed" or "follow_up"
    pub status: String,
    pub reference: Option<String>,
    /// The application the reference belongs to.
    pub application_id: Option<String>,
}

pub struct SeenMail<'a> {
    pub key: &'a str,
    pub employee_id: Option<&'a str>,
    pub from_address: &'a str,
    pub from_name: &'a str,
    pub subject: &'a str,
    pub received_at: &'a str,
    pub quoted: Option<&'a str>,
}

/// Records a leave message (headers only, never the body) and says where it stands.
pub fn see_mail(conn: &Connection, m: &SeenMail) -> Result<MailState, String> {
    conn.execute(
        "INSERT INTO received_mail (message_key, employee_id, from_address, from_name, subject, received_at, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT (message_key) DO UPDATE SET employee_id = COALESCE(received_mail.employee_id, excluded.employee_id)",
        params![m.key, m.employee_id, m.from_address, m.from_name, m.subject, m.received_at, now()],
    ).map_err(err)?;
    let (intake, handled): (Option<String>, Option<String>) = conn.query_row(
        "SELECT i.status, r.handled_at FROM received_mail r LEFT JOIN intake_items i ON i.id = r.intake_id WHERE r.message_key = ?1",
        params![m.key], |r| Ok((r.get(0)?, r.get(1)?)),
    ).map_err(err)?;
    let application = |sql: &str, key: &str| conn.query_row(sql, params![key], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))).optional().map_err(err);
    let linked = application("SELECT a.id, a.reference FROM received_mail r JOIN intake_items i ON i.id = r.intake_id JOIN applications a ON a.id = i.application_id WHERE r.message_key = ?1", m.key)?;
    let quoted = match m.quoted { Some(code) => application("SELECT id, reference FROM applications WHERE reference = ?1 AND deleted_at IS NULL", code)?, None => None };
    let status = match (intake.as_deref(), handled.is_some(), quoted.is_some()) {
        (Some("Received"), _, _) => "logged",
        (Some("Registered"), _, _) => "registered",
        (Some("Dismissed"), _, _) => "dismissed",
        (_, true, _) => "handled",
        (_, _, true) => "follow_up",
        _ => "new",
    };
    let (application_id, reference) = linked.or(quoted).map_or((None, None), |(id, code)| (Some(id), Some(code)));
    Ok(MailState { status: status.into(), reference, application_id })
}

pub fn mark_handled(conn: &Connection, key: &str, handled: bool) -> Result<(), String> {
    let at = handled.then(now);
    let changed = conn.execute("UPDATE received_mail SET handled_at = ?1 WHERE message_key = ?2", params![at, key]).map_err(err)?;
    if changed == 0 { return Err("That message is not on record. Check the inbox again.".into()); }
    Ok(())
}

/// Ties a logged request to the message it came from. An employee with no address gets the sender's.
pub fn link_mail(conn: &Connection, key: &str, intake_id: &str, employee_code: &str) -> Result<(), String> {
    let changed = conn.execute(
        "UPDATE received_mail SET intake_id = ?1, employee_id = (SELECT id FROM employees WHERE employee_id = ?2) WHERE message_key = ?3 AND intake_id IS NULL",
        params![intake_id, employee_code, key],
    ).map_err(err)?;
    if changed == 0 { return Err("This message has already been logged.".into()); }
    conn.execute(
        "UPDATE employees SET email = (SELECT from_address FROM received_mail WHERE message_key = ?1), updated_at = ?2
         WHERE employee_id = ?3 AND COALESCE(trim(email), '') = ''",
        params![key, now(), employee_code],
    ).map_err(err)?;
    Ok(())
}

/// Marks waiting requests as dealt with once leave is registered for them. With `intake_id` it is that
/// one; without, any waiting request of the same person and leave type whose dates do not disagree.
pub fn close_for_application(conn: &Connection, application_id: &str, intake_id: Option<&str>) -> Result<(), String> {
    let at = now();
    match intake_id {
        Some(id) => conn.execute("UPDATE intake_items SET status = 'Registered', application_id = ?1, updated_at = ?2 WHERE id = ?3 AND status = 'Received'", params![application_id, at, id]),
        None => conn.execute(
            "UPDATE intake_items SET status = 'Registered', application_id = ?1, updated_at = ?2
             WHERE status = 'Received' AND EXISTS (SELECT 1 FROM applications a JOIN employees e ON e.id = a.employee_id
               WHERE a.id = ?1 AND e.employee_id = intake_items.employee_id AND a.leave_type_id = intake_items.leave_type_id
                 AND (intake_items.start_date IS NULL OR intake_items.start_date = a.start_date)
                 AND (intake_items.end_date IS NULL OR intake_items.end_date = a.end_date))",
            params![application_id, at],
        ),
    }.map_err(err)?;
    Ok(())
}

#[derive(Serialize)]
pub struct Past {
    pub id: String,
    pub full_name: String,
    pub source: String,
    pub received_date: String,
    pub status: String,
    pub closed_at: String,
    pub application_id: Option<String>,
    pub reference: Option<String>,
}

pub fn history(conn: &Connection) -> Result<Vec<Past>, String> {
    let mut stmt = conn.prepare(
        "SELECT i.id, TRIM(COALESCE(i.first_name, '') || ' ' || COALESCE(NULLIF(i.middle_name, '') || ' ', '') || COALESCE(i.last_name, '')),
                COALESCE(i.received_via, ''), COALESCE(i.received_date, ''), i.status, i.updated_at, a.id, a.reference
         FROM intake_items i LEFT JOIN applications a ON a.id = i.application_id
         WHERE i.status <> 'Received' AND i.deleted_at IS NULL ORDER BY i.updated_at DESC LIMIT 200",
    ).map_err(err)?;
    let rows = stmt.query_map([], |r| Ok(Past { id: r.get(0)?, full_name: r.get(1)?, source: r.get(2)?, received_date: r.get(3)?, status: r.get(4)?, closed_at: r.get(5)?, application_id: r.get(6)?, reference: r.get(7)? })).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// Moves every waiting request to the history. Nothing is deleted; each one can be put back.
pub fn clear(conn: &Connection) -> Result<usize, String> {
    let moved = conn.execute("UPDATE intake_items SET status = 'Dismissed', updated_at = ?1 WHERE status = 'Received' AND deleted_at IS NULL", params![now()]).map_err(err)?;
    if moved > 0 {
        conn.execute(
            "INSERT INTO audit_log (id, user_id, action, entity, entity_id, details, created_at, updated_at, device_id) VALUES (?1, COALESCE((SELECT user_id FROM session_actor), 'system'), 'CLEAR_INTAKE', 'intake_items', 'all', ?2, ?3, ?3, 'local')",
            params![uuid::Uuid::now_v7().to_string(), format!("Moved {moved} waiting request(s) to history"), now()],
        ).map_err(err)?;
    }
    Ok(moved)
}

pub fn restore(conn: &Connection, id: &str) -> Result<(), String> {
    let changed = conn.execute("UPDATE intake_items SET status = 'Received', updated_at = ?1 WHERE id = ?2 AND status = 'Dismissed'", params![now(), id]).map_err(err)?;
    if changed == 0 { return Err("Only a dismissed request can be put back.".into()); }
    Ok(())
}
