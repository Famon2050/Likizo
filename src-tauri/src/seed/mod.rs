//! One-click reference data: Tanzanian regions, public holidays and standard leave types.
//! Every seeder is idempotent: it only inserts what is missing and reports both counts.
use chrono::Datelike;
use rusqlite::{params, Connection};
use serde::Serialize;

#[derive(Serialize, Debug, Default, PartialEq)]
pub struct SeedResult {
    pub added: usize,
    pub existing: usize,
}

fn new_id() -> String { uuid::Uuid::now_v7().to_string() }

/// The 31 regions of Tanzania: 26 on the Mainland and 5 in Zanzibar.
pub const REGIONS: [(&str, &str); 31] = [
    ("Arusha", "Mainland"), ("Dar es Salaam", "Mainland"), ("Dodoma", "Mainland"), ("Geita", "Mainland"),
    ("Iringa", "Mainland"), ("Kagera", "Mainland"), ("Katavi", "Mainland"), ("Kigoma", "Mainland"),
    ("Kilimanjaro", "Mainland"), ("Lindi", "Mainland"), ("Manyara", "Mainland"), ("Mara", "Mainland"),
    ("Mbeya", "Mainland"), ("Morogoro", "Mainland"), ("Mtwara", "Mainland"), ("Mwanza", "Mainland"),
    ("Njombe", "Mainland"), ("Pwani", "Mainland"), ("Rukwa", "Mainland"), ("Ruvuma", "Mainland"),
    ("Shinyanga", "Mainland"), ("Simiyu", "Mainland"), ("Singida", "Mainland"), ("Songwe", "Mainland"),
    ("Tabora", "Mainland"), ("Tanga", "Mainland"),
    ("Unguja North", "Zanzibar"), ("Unguja South", "Zanzibar"), ("Zanzibar Urban/West", "Zanzibar"),
    ("Pemba North", "Zanzibar"), ("Pemba South", "Zanzibar"),
];

fn setting_f64(conn: &Connection, key: &str, fallback: f64) -> f64 {
    conn.query_row("SELECT value FROM settings WHERE key = ?1", params![key], |r| r.get::<_, String>(0))
        .ok().and_then(|v| v.trim().parse::<f64>().ok()).unwrap_or(fallback)
}

pub fn seed_locations(conn: &mut Connection) -> Result<SeedResult, String> {
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let now = chrono::Utc::now().to_rfc3339();
    let mut res = SeedResult::default();
    for (name, region) in REGIONS {
        let found: i64 = tx.query_row("SELECT COUNT(*) FROM locations WHERE lower(name) = lower(?1) AND deleted_at IS NULL", params![name], |r| r.get(0)).map_err(|e| e.to_string())?;
        if found > 0 { res.existing += 1; continue; }
        tx.execute("INSERT INTO locations (id, name, region, working_week, created_at, updated_at, device_id) VALUES (?1, ?2, ?3, 'Mon-Fri', ?4, ?4, 'local')", params![new_id(), name, region, now]).map_err(|e| e.to_string())?;
        res.added += 1;
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(res)
}

/// Generates the holidays of the given years (fixed dates, Easter, Eid and Maulid).
pub fn seed_holidays_for(conn: &mut Connection, years: &[i32]) -> Result<SeedResult, String> {
    let mut total = SeedResult::default();
    for year in years {
        let r = crate::holidays::generate_year(conn, *year)?;
        total.added += r.added;
        total.existing += r.existing;
    }
    Ok(total)
}

/// This year and next year.
pub fn seed_holidays(conn: &mut Connection) -> Result<SeedResult, String> {
    let year = chrono::Local::now().year();
    seed_holidays_for(conn, &[year, year + 1])
}

pub fn seed_leave_types(conn: &mut Connection) -> Result<SeedResult, String> {
    let annual = setting_f64(conn, "default_annual", 28.0);
    let sick = setting_f64(conn, "default_sick", 14.0);
    let maternity = setting_f64(conn, "default_maternity", 84.0);
    // (name, entitlement per year, carries forward)
    let types: [(&str, Option<f64>, i64); 8] = [
        ("Annual", Some(annual), 1),
        ("Sick", Some(sick), 0),
        ("Maternity", Some(maternity), 0),
        ("Paternity", Some(3.0), 0),
        ("Compassionate", Some(4.0), 0),
        ("Study", None, 0),
        ("Unpaid", None, 0),
        ("Emergency", None, 0),
    ];
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let now = chrono::Utc::now().to_rfc3339();
    let mut res = SeedResult::default();
    for (name, entitlement, carry) in types {
        let existing: Option<(String, Option<f64>)> = tx
            .query_row("SELECT id, entitlement FROM leave_types WHERE lower(name) = lower(?1) AND deleted_at IS NULL LIMIT 1", params![name], |r| Ok((r.get(0)?, r.get(1)?)))
            .ok();
        match existing {
            Some((id, current)) => {
                res.existing += 1;
                // a type created on the fly (e.g. by an import) has no entitlement yet
                if current.is_none() && entitlement.is_some() {
                    tx.execute("UPDATE leave_types SET entitlement = ?1, carry_forward = ?2, updated_at = ?3 WHERE id = ?4", params![entitlement, carry, now, id]).map_err(|e| e.to_string())?;
                }
            }
            None => {
                tx.execute("INSERT INTO leave_types (id, name, entitlement, carry_forward, created_at, updated_at, device_id) VALUES (?1, ?2, ?3, ?4, ?5, ?5, 'local')", params![new_id(), name, entitlement, carry, now]).map_err(|e| e.to_string())?;
                res.added += 1;
            }
        }
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(res)
}
