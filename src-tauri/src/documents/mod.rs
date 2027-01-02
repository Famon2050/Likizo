//! Evidence kept on an employee's file (doctor's notes, receipts). Stored inside the encrypted database,
//! so it is protected like every other record and travels with backups.
use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

pub const MAX_BYTES: usize = 10 * 1024 * 1024;
pub const KINDS: [&str; 5] = ["Doctor's note", "Receipt", "Application letter", "Other", "Approval record"];
/// Only ordinary documents and pictures: nothing that runs when opened.
const ALLOWED: [&str; 11] = ["pdf", "png", "jpg", "jpeg", "webp", "heic", "doc", "docx", "xls", "xlsx", "txt"];

fn err(e: rusqlite::Error) -> String { e.to_string() }

/// A file name with no folders or odd characters in it, whatever the sender called it.
pub fn safe_name(name: &str) -> Result<String, String> {
    let last = name.rsplit(['/', '\\']).next().unwrap_or("");
    let cleaned: String = last.chars().map(|c| if c.is_alphanumeric() || " .-_()".contains(c) { c } else { '_' }).collect();
    let cleaned = cleaned.trim_matches(['.', ' ']).to_string();
    let (stem, ext) = cleaned.rsplit_once('.').ok_or("The file needs an ending such as .pdf or .jpg.")?;
    let ext = ext.to_ascii_lowercase();
    if !ALLOWED.contains(&ext.as_str()) { return Err(format!("Files of type .{ext} cannot be kept. Use a PDF, picture, Word, Excel or text file.")); }
    let stem: String = stem.chars().take(80).collect();
    Ok(format!("{}.{ext}", if stem.is_empty() { "document" } else { &stem }))
}

fn audit(conn: &Connection, action: &str, employee_id: &str, details: &str) -> Result<(), String> {
    let now = chrono::Utc::now().to_rfc3339();
    conn.execute(
        "INSERT INTO audit_log (id, user_id, action, entity, entity_id, details, created_at, updated_at, device_id) VALUES (?1, COALESCE((SELECT user_id FROM session_actor), 'system'), ?2, 'employees', ?3, ?4, ?5, ?5, 'local')",
        params![uuid::Uuid::now_v7().to_string(), action, employee_id, details, now],
    ).map_err(err)?;
    Ok(())
}

pub struct NewDocument<'a> {
    pub employee_id: &'a str,
    pub application_id: Option<&'a str>,
    pub name: &'a str,
    pub kind: &'a str,
    pub note: &'a str,
    /// "Upload" or "Email"
    pub source: &'a str,
    pub data: &'a [u8],
}

pub fn add(conn: &Connection, d: &NewDocument) -> Result<String, String> {
    let name = safe_name(d.name)?;
    if d.data.is_empty() { return Err("That file is empty.".into()); }
    if d.data.len() > MAX_BYTES { return Err("Files up to 10 MB can be kept.".into()); }
    if !KINDS.contains(&d.kind) { return Err("Choose what kind of document this is.".into()); }
    let known: i64 = conn.query_row("SELECT COUNT(*) FROM employees WHERE id = ?1 AND deleted_at IS NULL", params![d.employee_id], |r| r.get(0)).map_err(err)?;
    if known == 0 { return Err("Employee not found".into()); }
    let application = d.application_id.filter(|a| !a.is_empty());
    if let Some(a) = application {
        let theirs: i64 = conn.query_row("SELECT COUNT(*) FROM applications WHERE id = ?1 AND employee_id = ?2", params![a, d.employee_id], |r| r.get(0)).map_err(err)?;
        if theirs == 0 { return Err("That leave record belongs to someone else.".into()); }
    }
    let same: i64 = conn.query_row("SELECT COUNT(*) FROM documents WHERE employee_id = ?1 AND name = ?2 AND data = ?3", params![d.employee_id, name, d.data], |r| r.get(0)).map_err(err)?;
    if same > 0 { return Err("This file is already on their record.".into()); }
    let id = uuid::Uuid::now_v7().to_string();
    conn.execute(
        "INSERT INTO documents (id, employee_id, application_id, name, kind, note, source, size, data, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![id, d.employee_id, application, name, d.kind, d.note.trim(), d.source, d.data.len() as i64, d.data, chrono::Utc::now().to_rfc3339()],
    ).map_err(err)?;
    audit(conn, "ADD_DOCUMENT", d.employee_id, &format!("Added {}: {name}", d.kind.to_lowercase()))?;
    Ok(id)
}

#[derive(Serialize)]
pub struct Document {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub note: String,
    pub source: String,
    pub size: i64,
    pub created_at: String,
    pub reference: Option<String>,
}

pub fn list(conn: &Connection, employee_id: &str) -> Result<Vec<Document>, String> {
    let mut stmt = conn.prepare(
        "SELECT d.id, d.name, d.kind, d.note, d.source, d.size, d.created_at, a.reference FROM documents d
         LEFT JOIN applications a ON a.id = d.application_id WHERE d.employee_id = ?1 ORDER BY d.created_at DESC, d.id DESC",
    ).map_err(err)?;
    let rows = stmt.query_map(params![employee_id], |r| Ok(Document { id: r.get(0)?, name: r.get(1)?, kind: r.get(2)?, note: r.get(3)?, source: r.get(4)?, size: r.get(5)?, created_at: r.get(6)?, reference: r.get(7)? })).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// The file's name and contents, to be looked at inside the app.
pub fn content(conn: &Connection, id: &str) -> Result<(String, Vec<u8>), String> {
    conn.query_row("SELECT name, data FROM documents WHERE id = ?1", params![id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional().map_err(err)?.ok_or_else(|| "That document is no longer on file.".into())
}

/// Writes a copy into `dir` without overwriting anything already there.
pub fn save_copy(conn: &Connection, id: &str, dir: &Path) -> Result<PathBuf, String> {
    let (name, data, employee): (String, Vec<u8>, String) = conn.query_row(
        "SELECT name, data, employee_id FROM documents WHERE id = ?1", params![id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    ).optional().map_err(err)?.ok_or("That document is no longer on file.")?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let (stem, ext) = name.rsplit_once('.').unwrap_or((&name, ""));
    for n in 1..1000 {
        let path = dir.join(if n == 1 { name.clone() } else { format!("{stem} {n}.{ext}") });
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut file) => {
                std::io::Write::write_all(&mut file, &data).map_err(|e| e.to_string())?;
                audit(conn, "COPY_DOCUMENT", &employee, &format!("Saved a copy of {name}"))?;
                return Ok(path);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("Could not save the file: {e}")),
        }
    }
    Err("There are too many copies of this file already.".into())
}

pub fn remove(conn: &Connection, id: &str) -> Result<(), String> {
    let (name, employee): (String, String) = conn.query_row("SELECT name, employee_id FROM documents WHERE id = ?1", params![id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional().map_err(err)?.ok_or("That document is no longer on file.")?;
    conn.execute("DELETE FROM documents WHERE id = ?1", params![id]).map_err(err)?;
    audit(conn, "DELETE_DOCUMENT", &employee, &format!("Deleted {name}"))
}
