//! Public holidays: a generator for any year (fixed dates, Easter, and the Islamic holidays),
//! an editor, file/online import and the "upcoming" list for the dashboard.
//!
//! Islamic holidays depend on moon sighting, so generated dates come from the tabular Islamic
//! calendar (usually correct, sometimes one day off) and are flagged `provisional` until confirmed.
use chrono::{Datelike, Duration, NaiveDate};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use crate::seed::SeedResult;

#[derive(Serialize)]
pub struct HolidayRow {
    pub id: String,
    pub name: String,
    pub date: String,
    pub provisional: bool,
    pub source: String,
    /// "National", or the one city that keeps it.
    pub scope: String,
}

#[derive(Deserialize)]
pub struct HolidayInput {
    pub id: Option<String>,
    pub name: String,
    pub date: String,
    #[serde(default)]
    pub provisional: bool,
    /// Empty or missing means the whole country.
    #[serde(default)]
    pub scope: Option<String>,
}

#[derive(Serialize)]
pub struct UpcomingHoliday {
    pub id: String,
    pub name: String,
    pub date: String,
    pub provisional: bool,
    pub days_until: i64,
}

#[derive(Deserialize)]
pub struct HolidayImportRow {
    pub name: String,
    pub date: String,
    #[serde(default)]
    pub provisional: bool,
}

#[derive(Serialize, Default, Debug, PartialEq)]
pub struct HolidayImportSummary {
    pub added: usize,
    pub updated: usize,
    pub existing: usize,
    pub invalid: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub code: String,
    pub name: String,
    pub date: NaiveDate,
    pub provisional: bool,
}

fn new_id() -> String { uuid::Uuid::now_v7().to_string() }
fn now_ts() -> String { chrono::Utc::now().to_rfc3339() }
fn parse_ymd(s: &str) -> Option<NaiveDate> { NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok() }
fn valid_year(d: NaiveDate) -> bool { (1990..=2100).contains(&d.year()) }

fn audit(conn: &Connection, action: &str, entity_id: &str, details: &str) -> Result<(), String> {
    let now = now_ts();
    conn.execute(
        "INSERT INTO audit_log (id, user_id, action, entity, entity_id, details, created_at, updated_at, device_id) VALUES (?1, COALESCE((SELECT user_id FROM session_actor), 'system'), ?2, 'holidays', ?3, ?4, ?5, ?5, 'local')",
        params![new_id(), action, entity_id, details, now],
    ).map_err(|e| e.to_string())?;
    Ok(())
}

// ------------------------------------------------------------ calendars
/// Easter Sunday (Meeus/Jones/Butcher algorithm).
pub fn easter(year: i32) -> NaiveDate {
    let y = year;
    let a = y % 19;
    let b = y / 100;
    let c = y % 100;
    let d = b / 4;
    let e = b % 4;
    let f = (b + 8) / 25;
    let g = (b - f + 1) / 3;
    let h = (19 * a + b - d - g + 15) % 30;
    let i = c / 4;
    let k = c % 4;
    let l = (32 + 2 * e + 2 * i - h - k) % 7;
    let m = (a + 11 * h + 22 * l) / 451;
    let month = (h + l - 7 * m + 114) / 31;
    let day = (h + l - 7 * m + 114) % 31 + 1;
    NaiveDate::from_ymd_opt(y, month as u32, day as u32).expect("valid Easter date")
}

/// Tabular (civil) Islamic calendar -> Gregorian. Within a day of the observed date in most years.
pub fn islamic_to_gregorian(year: i64, month: i64, day: i64) -> Option<NaiveDate> {
    let days = day + (59 * (month - 1) + 1) / 2 + (year - 1) * 354 + (3 + 11 * year).div_euclid(30) - 492_149;
    NaiveDate::from_ymd_opt(1970, 1, 1)?.checked_add_signed(Duration::days(days))
}

const FIXED: [(&str, &str, u32, u32); 11] = [
    ("NEWYEAR", "New Year's Day", 1, 1),
    ("REVOLUTION", "Zanzibar Revolution Day", 1, 12),
    ("KARUME", "Karume Day", 4, 7),
    ("UNION", "Union Day", 4, 26),
    ("WORKERS", "Workers' Day", 5, 1),
    ("SABASABA", "Saba Saba Day", 7, 7),
    ("NANENANE", "Nane Nane (Farmers' Day)", 8, 8),
    ("NYERERE", "Nyerere Day", 10, 14),
    ("INDEPENDENCE", "Independence Day", 12, 9),
    ("CHRISTMAS", "Christmas Day", 12, 25),
    ("BOXING", "Boxing Day", 12, 26),
];

/// Every holiday Tanzania observes in `year`, sorted by date.
pub fn candidates(year: i32) -> Vec<Candidate> {
    let mut out: Vec<Candidate> = Vec::new();
    for (key, name, m, d) in FIXED {
        if let Some(date) = NaiveDate::from_ymd_opt(year, m, d) {
            out.push(Candidate { code: format!("TZ-{}-{}", key, year), name: name.into(), date, provisional: false });
        }
    }
    let easter_sunday = easter(year);
    out.push(Candidate { code: format!("TZ-GOODFRIDAY-{}", year), name: "Good Friday".into(), date: easter_sunday - Duration::days(2), provisional: false });
    out.push(Candidate { code: format!("TZ-EASTERMON-{}", year), name: "Easter Monday".into(), date: easter_sunday + Duration::days(1), provisional: false });

    // Islamic holidays: (code key, name, hijri month, hijri day)
    let islamic: [(&str, &str, i64, i64); 4] = [
        ("EIDFITR1", "Eid al-Fitr", 10, 1),
        ("EIDFITR2", "Eid al-Fitr Holiday", 10, 2),
        ("EIDADHA", "Eid al-Adha", 12, 10),
        ("MAULID", "Maulid Day", 3, 12),
    ];
    let approx = ((year as f64 - 621.5655) * 33.0 / 32.0).floor() as i64;
    for hijri in (approx - 1)..=(approx + 1) {
        for (key, name, hm, hd) in islamic {
            if let Some(date) = islamic_to_gregorian(hijri, hm, hd) {
                if date.year() == year {
                    out.push(Candidate { code: format!("TZ-{}-H{}", key, hijri), name: name.into(), date, provisional: true });
                }
            }
        }
    }
    out.sort_by(|a, b| a.date.cmp(&b.date).then(a.name.cmp(&b.name)));
    out
}

/// Which moon-dependent holiday a name refers to, so imports can match "Idd el Fitr" with "Eid al-Fitr".
pub fn islamic_key(name: &str) -> Option<&'static str> {
    let n = name.to_lowercase();
    if n.contains("fitr") {
        return Some(if n.contains("holiday") || n.contains("day 2") || n.contains("second") || n.contains("2nd") || n.contains("(2)") { "fitr2" } else { "fitr" });
    }
    if n.contains("adha") || n.contains("adhha") || n.contains("sacrifice") { return Some("adha"); }
    if n.contains("maulid") || n.contains("mawlid") || n.contains("milad") || n.contains("prophet") { return Some("maulid"); }
    None
}

// -------------------------------------------------------------- queries
pub fn list_for_year(conn: &Connection, year: i32) -> Result<Vec<HolidayRow>, String> {
    let mut stmt = conn.prepare("SELECT id, name, date, provisional, source, COALESCE(NULLIF(location_scope, ''), 'National') FROM holidays WHERE deleted_at IS NULL AND date >= ?1 AND date <= ?2 ORDER BY date, name").map_err(|e| e.to_string())?;
    let rows = stmt.query_map(params![format!("{:04}-01-01", year), format!("{:04}-12-31", year)], |r| {
        Ok(HolidayRow { id: r.get(0)?, name: r.get(1)?, date: r.get(2)?, provisional: r.get::<_, i64>(3)? != 0, source: r.get(4)?, scope: r.get(5)? })
    }).map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

pub fn upcoming(conn: &Connection, today: &str, limit: i64) -> Result<Vec<UpcomingHoliday>, String> {
    let base = parse_ymd(today).ok_or("Invalid date")?;
    let mut stmt = conn.prepare("SELECT id, name, date, provisional FROM holidays WHERE deleted_at IS NULL AND date >= ?1 ORDER BY date, name LIMIT ?2").map_err(|e| e.to_string())?;
    let rows = stmt.query_map(params![today, limit.clamp(1, 50)], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, i64>(3)? != 0))
    }).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for r in rows {
        let (id, name, date, provisional) = r.map_err(|e| e.to_string())?;
        let days_until = parse_ymd(&date).map(|d| (d - base).num_days()).unwrap_or(0);
        out.push(UpcomingHoliday { id, name, date, provisional, days_until });
    }
    Ok(out)
}

// -------------------------------------------------------------- editing
pub fn save(conn: &Connection, input: HolidayInput) -> Result<(), String> {
    let name = input.name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() { return Err("Give the holiday a name.".into()); }
    let date = parse_ymd(&input.date).filter(|d| valid_year(*d)).ok_or("Choose a valid date.")?;
    let date_s = date.to_string();

    let scope = input.scope.as_deref().map(str::trim).filter(|s| !s.is_empty()).unwrap_or("National").to_string();
    let clash: Option<String> = conn.query_row(
        "SELECT name FROM holidays WHERE date = ?1 AND deleted_at IS NULL AND id != ?2 AND (?3 = 'National' OR COALESCE(NULLIF(location_scope, ''), 'National') IN ('National', ?3)) LIMIT 1",
        params![date_s, input.id.clone().unwrap_or_default(), scope], |r| r.get(0),
    ).ok();
    if let Some(other) = clash { return Err(format!("There is already a holiday on that date: {}.", other)); }

    let now = now_ts();
    match input.id {
        Some(id) => {
            let changed = conn.execute(
                "UPDATE holidays SET name = ?1, date = ?2, provisional = ?3, updated_at = ?4, location_scope = ?6 WHERE id = ?5 AND deleted_at IS NULL",
                params![name, date_s, input.provisional as i64, now, id, scope],
            ).map_err(|e| e.to_string())?;
            if changed == 0 { return Err("Holiday not found.".into()); }
            audit(conn, "UPDATE_HOLIDAY", &id, &format!("{} on {}", name, date_s))
        }
        None => {
            let id = new_id();
            conn.execute(
                "INSERT INTO holidays (id, name, date, location_scope, provisional, source, created_at, updated_at, device_id) VALUES (?1, ?2, ?3, ?6, ?4, 'manual', ?5, ?5, 'local')",
                params![id, name, date_s, input.provisional as i64, now, scope],
            ).map_err(|e| e.to_string())?;
            audit(conn, "ADD_HOLIDAY", &id, &format!("{} on {}", name, date_s))
        }
    }
}

/// Soft delete. Generated holidays you delete are not brought back by "Generate".
pub fn delete(conn: &Connection, id: &str) -> Result<(), String> {
    let name: String = conn.query_row("SELECT name FROM holidays WHERE id = ?1 AND deleted_at IS NULL", params![id], |r| r.get(0)).map_err(|_| "Holiday not found.".to_string())?;
    conn.execute("UPDATE holidays SET deleted_at = ?1, updated_at = ?1 WHERE id = ?2", params![now_ts(), id]).map_err(|e| e.to_string())?;
    audit(conn, "DELETE_HOLIDAY", id, &format!("Removed {}", name))
}

// ----------------------------------------------------------- generation
/// Adds the holidays of `year` that are missing. Safe to repeat; respects edits and deletions.
pub fn generate_year(conn: &mut Connection, year: i32) -> Result<SeedResult, String> {
    if !(1990..=2100).contains(&year) { return Err("Choose a year between 1990 and 2100.".into()); }
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let now = now_ts();
    let mut res = SeedResult::default();
    for c in candidates(year) {
        // a code that was ever used (even if the row was edited or deleted) is never re-added
        let known: i64 = tx.query_row("SELECT COUNT(*) FROM holidays WHERE code = ?1", params![c.code], |r| r.get(0)).map_err(|e| e.to_string())?;
        let taken: i64 = tx.query_row("SELECT COUNT(*) FROM holidays WHERE date = ?1 AND deleted_at IS NULL", params![c.date.to_string()], |r| r.get(0)).map_err(|e| e.to_string())?;
        if known > 0 || taken > 0 { res.existing += 1; continue; }
        tx.execute(
            "INSERT INTO holidays (id, name, date, location_scope, provisional, source, code, created_at, updated_at, device_id) VALUES (?1, ?2, ?3, 'National', ?4, 'generated', ?5, ?6, ?6, 'local')",
            params![new_id(), c.name, c.date.to_string(), c.provisional as i64, c.code, now],
        ).map_err(|e| e.to_string())?;
        res.added += 1;
    }
    if res.added > 0 { audit(&tx, "GENERATE_HOLIDAYS", &year.to_string(), &format!("Generated {} holiday(s) for {}", res.added, year))?; }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(res)
}

// --------------------------------------------------------------- import
fn rows_between(conn: &Connection, lo: &str, hi: &str) -> Result<Vec<(String, String, NaiveDate)>, String> {
    let mut stmt = conn.prepare("SELECT id, name, date FROM holidays WHERE deleted_at IS NULL AND date >= ?1 AND date <= ?2 ORDER BY date").map_err(|e| e.to_string())?;
    let rows = stmt.query_map(params![lo, hi], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?))).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for r in rows {
        let (id, name, date) = r.map_err(|e| e.to_string())?;
        if let Some(d) = parse_ymd(&date) { out.push((id, name, d)); }
    }
    Ok(out)
}

/// Imports holidays from a calendar file or an online list.
/// * same date already present -> left alone
/// * same moon-dependent holiday within 3 days (e.g. a provisional Eid) -> its date is corrected
/// * otherwise added
pub fn import_rows(conn: &mut Connection, rows: Vec<HolidayImportRow>, source: &str) -> Result<HolidayImportSummary, String> {
    let source = match source { "ics" | "csv" | "online" => source, _ => "import" };
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let now = now_ts();
    let mut sum = HolidayImportSummary::default();

    for row in rows {
        let name = row.name.split_whitespace().collect::<Vec<_>>().join(" ");
        let Some(date) = parse_ymd(&row.date).filter(|d| valid_year(*d)) else { sum.invalid += 1; continue };
        if name.is_empty() { sum.invalid += 1; continue; }
        let date_s = date.to_string();

        // Moon-dependent holidays first: the same holiday a day or two away is a correction, not a clash.
        if let Some(key) = islamic_key(&name) {
            let lo = (date - Duration::days(3)).to_string();
            let hi = (date + Duration::days(3)).to_string();
            let near = rows_between(&tx, &lo, &hi)?;
            if let Some((id, _, old_date)) = near.iter().find(|(_, n, _)| islamic_key(n) == Some(key)).cloned() {
                if old_date == date {
                    sum.existing += 1;
                } else {
                    tx.execute("UPDATE holidays SET date = ?1, source = ?2, updated_at = ?3 WHERE id = ?4", params![date_s, source, now, id]).map_err(|e| e.to_string())?;
                    let delta = (date - old_date).num_days();
                    if key == "fitr" {
                        // keep the second day of Eid right behind the first one (only the one we generated)
                        if let Some((id2, _, old2)) = near.iter().find(|(_, n, _)| islamic_key(n) == Some("fitr2")).cloned() {
                            let new2 = (old2 + Duration::days(delta)).to_string();
                            let free: i64 = tx.query_row("SELECT COUNT(*) FROM holidays WHERE date = ?1 AND deleted_at IS NULL", params![new2], |r| r.get(0)).map_err(|e| e.to_string())?;
                            if free == 0 {
                                tx.execute("UPDATE holidays SET date = ?1, updated_at = ?2 WHERE id = ?3 AND source IN ('generated', 'seed')", params![new2, now, id2]).map_err(|e| e.to_string())?;
                            }
                        }
                    }
                    sum.updated += 1;
                }
                continue;
            }
        }

        let same_day: i64 = tx.query_row("SELECT COUNT(*) FROM holidays WHERE date = ?1 AND deleted_at IS NULL", params![date_s], |r| r.get(0)).map_err(|e| e.to_string())?;
        if same_day > 0 { sum.existing += 1; continue; }

        tx.execute(
            "INSERT INTO holidays (id, name, date, location_scope, provisional, source, created_at, updated_at, device_id) VALUES (?1, ?2, ?3, 'National', ?4, ?5, ?6, ?6, 'local')",
            params![new_id(), name, date_s, row.provisional as i64, source, now],
        ).map_err(|e| e.to_string())?;
        sum.added += 1;
    }
    if sum.added + sum.updated > 0 {
        audit(&tx, "IMPORT_HOLIDAYS", source, &format!("Imported holidays: {} added, {} corrected", sum.added, sum.updated))?;
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(sum)
}
