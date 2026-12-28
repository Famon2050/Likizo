//! Contact details, photos and history for one person (an employee, or the signed-in officer).
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

const MAX_PHOTO_CHARS: usize = 400_000;

#[derive(Deserialize)]
pub struct MyDetails {
    pub full_name: String,
    #[serde(default)]
    pub position: String,
    #[serde(default)]
    pub phone: String,
    #[serde(default)]
    pub address: String,
}

#[derive(Serialize)]
pub struct Activity {
    pub id: String,
    pub action: String,
    pub details: String,
    pub created_at: String,
}

fn audit(conn: &Connection, id: &str, details: &str) -> Result<(), String> {
    let now = chrono::Utc::now().to_rfc3339();
    conn.execute(
        "INSERT INTO audit_log (id, user_id, action, entity, entity_id, details, created_at, updated_at, device_id) VALUES (?1, COALESCE((SELECT user_id FROM session_actor), 'system'), 'UPDATE_EMPLOYEE', 'employees', ?2, ?3, ?4, ?4, 'local')",
        params![uuid::Uuid::now_v7().to_string(), id, details, now],
    ).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn update_my_details(conn: &Connection, user_id: &str, d: MyDetails) -> Result<(), String> {
    crate::auth::update_full_name(conn, user_id, &d.full_name)?;
    conn.execute(
        "UPDATE users SET position = ?1, phone = ?2, address = ?3 WHERE id = ?4",
        params![d.position.trim(), d.phone.trim(), d.address.trim(), user_id],
    ).map_err(|e| e.to_string())?;
    Ok(())
}

fn update_employee(conn: &Connection, id: &str, column: &str, value: Option<&str>) -> Result<(), String> {
    // `column` is one of two fixed names below, never text from the screen
    let changed = conn.execute(
        &format!("UPDATE employees SET {column} = ?1, updated_at = ?2 WHERE id = ?3 AND deleted_at IS NULL"),
        params![value, chrono::Utc::now().to_rfc3339(), id],
    ).map_err(|e| e.to_string())?;
    if changed == 0 { return Err("Employee not found".into()); }
    Ok(())
}

pub fn set_phone(conn: &Connection, id: &str, phone: &str) -> Result<(), String> {
    let phone = phone.trim();
    if !phone.is_empty() && (phone.len() > 30 || !phone.chars().all(|c| c.is_ascii_digit() || "+ -()".contains(c))) {
        return Err("A phone number uses digits, spaces and + - ( ) only.".into());
    }
    update_employee(conn, id, "phone", Some(phone).filter(|p| !p.is_empty()))?;
    audit(conn, id, "Changed the phone number")
}

pub fn set_photo(conn: &Connection, id: &str, photo: &str) -> Result<(), String> {
    if !photo.is_empty() && !(photo.starts_with("data:image/jpeg;base64,") || photo.starts_with("data:image/png;base64,")) {
        return Err("The photo must be a PNG or JPEG picture.".into());
    }
    if photo.len() > MAX_PHOTO_CHARS { return Err("The photo is too large. Use a smaller picture.".into()); }
    update_employee(conn, id, "photo", Some(photo).filter(|p| !p.is_empty()))?;
    audit(conn, id, "Changed the photo")
}

/// What happened to this employee and their leave requests, newest first.
pub fn activity(conn: &Connection, id: &str) -> Result<Vec<Activity>, String> {
    let mut stmt = conn.prepare(
        "SELECT l.id, l.action, COALESCE(a.reference || ': ', '') || COALESCE(l.details, l.action), l.created_at
         FROM audit_log l LEFT JOIN applications a ON a.id = l.entity_id AND a.employee_id = ?1
         WHERE l.entity_id = ?1 OR a.id IS NOT NULL
         ORDER BY l.created_at DESC LIMIT 50",
    ).map_err(|e| e.to_string())?;
    let rows = stmt.query_map(params![id], |r| Ok(Activity { id: r.get(0)?, action: r.get(1)?, details: r.get(2)?, created_at: r.get(3)? })).map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

#[derive(Serialize)]
pub struct Message {
    pub channel: String,
    pub text: String,
    pub status: String,
    pub at: String,
}

/// Emails to this person's address and texts recorded against them, newest first.
pub fn messages(conn: &Connection, id: &str) -> Result<Vec<Message>, String> {
    let mut stmt = conn.prepare(
        "SELECT 'email', COALESCE(q.subject, ''), q.status, q.created_at FROM email_queue q
           JOIN employees e ON e.id = ?1 AND lower(q.\"to\") = lower(e.email) WHERE q.deleted_at IS NULL
         UNION ALL
         SELECT 'sms', body, status, created_at FROM messages WHERE channel = 'sms' AND employee_id = ?1
         UNION ALL
         SELECT 'email', COALESCE(subject, ''), 'received', COALESCE(NULLIF(received_at, ''), created_at) FROM received_mail WHERE employee_id = ?1
         ORDER BY 4 DESC LIMIT 50",
    ).map_err(|e| e.to_string())?;
    let rows = stmt.query_map(params![id], |r| Ok(Message { channel: r.get(0)?, text: r.get(1)?, status: r.get(2)?, at: r.get(3)? })).map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

#[derive(Serialize)]
pub struct TypeBalance {
    pub leave_type_id: String,
    pub available: f64,
    /// Days registered and waiting for a decision.
    pub pending: f64,
    /// Days of approved or completed leave starting this year.
    pub used: f64,
}

#[derive(Serialize)]
pub struct BoardPerson {
    pub id: String,
    pub employee_id: String,
    pub full_name: String,
    pub department: Option<String>,
    pub location_name: Option<String>,
    pub balances: Vec<TypeBalance>,
}

#[derive(Serialize)]
pub struct BoardType {
    pub id: String,
    pub name: String,
    pub entitlement: f64,
}

#[derive(Serialize)]
pub struct Board {
    pub types: Vec<BoardType>,
    pub people: Vec<BoardPerson>,
}

/// Everyone's balance for every leave type, with what is pending and used in `year`.
pub fn balance_board(conn: &Connection, year: i32) -> Result<Board, String> {
    let e = |e: rusqlite::Error| e.to_string();
    let mut stmt = conn.prepare("SELECT id, name, COALESCE(entitlement, 0.0) FROM leave_types WHERE deleted_at IS NULL ORDER BY name <> 'Annual', name").map_err(e)?;
    let types: Vec<BoardType> = stmt.query_map([], |r| Ok(BoardType { id: r.get(0)?, name: r.get(1)?, entitlement: r.get(2)? })).map_err(e)?.collect::<Result<_, _>>().map_err(e)?;

    let sum = |sql: &str, args: &[&dyn rusqlite::ToSql]| -> Result<std::collections::HashMap<(String, String), f64>, String> {
        let mut stmt = conn.prepare(sql).map_err(e)?;
        let rows = stmt.query_map(args, |r| Ok(((r.get(0)?, r.get(1)?), r.get(2)?))).map_err(e)?;
        rows.collect::<Result<_, _>>().map_err(e)
    };
    let available = sum("SELECT employee_id, leave_type_id, SUM(amount) FROM ledger_entries WHERE deleted_at IS NULL GROUP BY 1, 2", &[])?;
    let pending = sum("SELECT employee_id, leave_type_id, SUM(days_deducted) FROM applications WHERE status = 'Registered' AND deleted_at IS NULL GROUP BY 1, 2", &[])?;
    let used = sum("SELECT employee_id, leave_type_id, SUM(days_deducted) FROM applications WHERE status IN ('Approved', 'Returned', 'Returned (Late)', 'Absent') AND deleted_at IS NULL AND substr(start_date, 1, 4) = ?1 GROUP BY 1, 2", &[&year.to_string()])?;

    let mut stmt = conn.prepare("SELECT e.id, e.employee_id, e.full_name, e.department, l.name FROM employees e LEFT JOIN locations l ON l.id = e.location_id WHERE e.deleted_at IS NULL AND e.status <> 'Pending' ORDER BY e.full_name").map_err(e)?;
    let people = stmt.query_map([], |r| Ok(BoardPerson { id: r.get(0)?, employee_id: r.get(1)?, full_name: r.get(2)?, department: r.get(3)?, location_name: r.get(4)?, balances: vec![] })).map_err(e)?
        .map(|person| person.map(|mut p| {
            p.balances = types.iter().map(|t| {
                let key = (p.id.clone(), t.id.clone());
                let get = |m: &std::collections::HashMap<(String, String), f64>| m.get(&key).copied().unwrap_or(0.0);
                TypeBalance { leave_type_id: t.id.clone(), available: get(&available), pending: get(&pending), used: get(&used) }
            }).collect();
            p
        }))
        .collect::<Result<_, _>>().map_err(e)?;
    Ok(Board { types, people })
}
