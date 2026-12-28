//! Reports as PDF or Excel, written natively to the Downloads folder. Cells are written as text or
//! numbers, never as formulas, so an imported name cannot run anything in a spreadsheet.
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use chrono::{Datelike, NaiveDate};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use base64::Engine as _;

use crate::applications::load_holidays_for;
use crate::policy;

pub(crate) mod pdf;
mod xlsx;

#[derive(Serialize)]
pub struct ExportResult {
    pub path: String,
    pub file_name: String,
    pub rows: usize,
}

pub(crate) fn num(n: f64) -> String {
    if (n - n.round()).abs() < 1e-9 { format!("{}", n as i64) } else { format!("{:.2}", n) }
}

fn unique_path(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let mut candidate = dir.join(format!("{}.{}", stem, ext));
    let mut n = 2;
    while candidate.exists() {
        candidate = dir.join(format!("{}-{}.{}", stem, n, ext));
        n += 1;
    }
    candidate
}

struct MonthlyRow {
    reference: String, code: String, name: String, location: String, leave_type: String,
    start: String, end: String, reporting: String, days: f64, status: String,
}

fn month_bounds(month: &str) -> Result<(NaiveDate, NaiveDate), String> {
    let first = NaiveDate::parse_from_str(&format!("{}-01", month.trim()), "%Y-%m-%d").map_err(|_| "Choose a valid month (YYYY-MM).".to_string())?;
    let next = if first.month() == 12 { NaiveDate::from_ymd_opt(first.year() + 1, 1, 1) } else { NaiveDate::from_ymd_opt(first.year(), first.month() + 1, 1) }.ok_or("Month out of range")?;
    Ok((first, next.pred_opt().ok_or("Month out of range")?))
}

pub(crate) struct Table {
    pub title: String,
    /// File name without the ending.
    pub stem: String,
    pub header: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

impl Table {
    /// Columns that count days: written as numbers, right-aligned and totalled.
    pub(crate) fn counts(&self, column: usize) -> bool {
        self.header.get(column).is_some_and(|h| h.to_lowercase().contains("days"))
    }

    fn totals(&self) -> Option<Vec<String>> {
        let counted: Vec<bool> = (0..self.header.len()).map(|i| self.counts(i)).collect();
        if self.rows.is_empty() || !counted.contains(&true) { return None; }
        let mut out: Vec<String> = counted.iter().enumerate()
            .map(|(i, c)| if *c { num(self.rows.iter().filter_map(|r| r[i].parse::<f64>().ok()).sum()) } else { String::new() })
            .collect();
        if !counted[0] { out[0] = "Total".into(); }
        Some(out)
    }

    /// The figures shown above the table.
    fn summary(&self) -> Vec<(String, String)> {
        let mut out = vec![("Records".to_string(), self.rows.len().to_string())];
        if let Some(i) = self.header.iter().position(|h| h == "Employee ID") {
            let people: std::collections::HashSet<&String> = self.rows.iter().map(|r| &r[i]).collect();
            if people.len() != self.rows.len() { out.push(("People".into(), people.len().to_string())); }
        }
        if let Some(totals) = self.totals() {
            out.extend((0..self.header.len()).filter(|i| self.counts(*i)).take(3).map(|i| (self.header[i].clone(), totals[i].clone())));
        }
        out
    }
}

#[derive(Deserialize, Default)]
pub struct Filter {
    #[serde(default)]
    pub location: String,
    #[serde(default)]
    pub department: String,
}

#[derive(Serialize)]
pub struct Preview {
    pub title: String,
    pub header: Vec<String>,
    /// At most the first 50 rows; `total` counts them all.
    pub rows: Vec<Vec<String>>,
    pub total: usize,
}

fn build(conn: &Connection, report: &str, month: Option<&str>, filter: &Filter) -> Result<Table, String> {
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let mut table = match report {
        "liability" => liability(conn, &today)?,
        "monthly" => {
            let m = month.map(str::to_string).unwrap_or_else(|| chrono::Local::now().format("%Y-%m").to_string());
            monthly(conn, &m)?
        }
        "balances" => balances(conn, &today)?,
        "audit" => audit(conn, &today)?,
        "history" => history(conn, &today)?,
        other => return Err(format!("Unknown report: {}", other)),
    };
    // a filter only applies to reports that have that column
    for (column, wanted) in [("Location", &filter.location), ("Department", &filter.department)] {
        if wanted.is_empty() { continue; }
        if let Some(i) = table.header.iter().position(|h| h == column) {
            table.rows.retain(|r| &r[i] == wanted);
            table.title = format!("{} - {}", table.title, wanted);
        }
    }
    Ok(table)
}

pub fn preview(conn: &Connection, report: &str, month: Option<&str>, filter: &Filter) -> Result<Preview, String> {
    let mut t = build(conn, report, month, filter)?;
    let total = t.rows.len();
    t.rows.truncate(50);
    Ok(Preview { title: t.title, header: t.header, rows: t.rows, total })
}

/// Builds the named report and writes it as "pdf" or "xlsx".
#[allow(clippy::too_many_arguments)]
pub fn export(conn: &Connection, report: &str, month: Option<&str>, filter: &Filter, format: &str, logo: Option<&str>, dir: &Path) -> Result<ExportResult, String> {
    write(conn, build(conn, report, month, filter)?, format, logo, dir)
}

/// A report as a file in memory, ready to be saved, shown or attached.
pub struct File {
    pub name: String,
    pub bytes: Vec<u8>,
    pub rows: usize,
}

pub fn file(conn: &Connection, report: &str, month: Option<&str>, filter: &Filter, format: &str, logo: Option<&str>) -> Result<File, String> {
    render(conn, &build(conn, report, month, filter)?, format, logo)
}

fn render(conn: &Connection, t: &Table, format: &str, logo: Option<&str>) -> Result<File, String> {
    let (organisation, details) = letterhead(conn);
    let generated = chrono::Local::now().format("Generated %d %b %Y").to_string();
    let (summary, totals) = (t.summary(), t.totals());

    let bytes = match format {
        "pdf" => {
            let jpeg = logo.and_then(|l| l.strip_prefix("data:image/jpeg;base64,")).and_then(|b| base64::engine::general_purpose::STANDARD.decode(b).ok());
            pdf::render(&pdf::Page {
                organisation: &organisation, details: &details, title: &t.title, generated: &generated,
                header: &t.header, rows: &t.rows, totals: totals.as_deref(), summary: &summary,
                numeric: &(0..t.header.len()).map(|i| t.counts(i)).collect::<Vec<_>>(), logo: jpeg.as_deref(),
            })
        }
        "xlsx" => xlsx::render(t, &organisation, &details, &generated, totals.as_deref()).map_err(|e| format!("Could not build the Excel file: {e}"))?,
        other => return Err(format!("Reports are saved as PDF or Excel, not {other}.")),
    };
    Ok(File { name: format!("{}.{}", t.stem, format), bytes, rows: t.rows.len() })
}

/// The organisation's name and contact line, as shown at the top of documents.
pub(crate) fn letterhead(conn: &Connection) -> (String, String) {
    let setting = |key: &str| conn.query_row("SELECT value FROM settings WHERE key = ?1 AND deleted_at IS NULL", params![key], |r| r.get::<_, String>(0)).unwrap_or_default();
    let mut details = vec![setting("org_address"), setting("org_email")];
    let licence = setting("org_licence");
    if !licence.is_empty() { details.push(format!("Licence no. {}", licence)); }
    details.retain(|d| !d.is_empty());
    (setting("org_name"), details.join("   |   "))
}

/// Writes `bytes` into `dir` under `name`, never over an existing file.
pub(crate) fn save(dir: &Path, name: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    let (stem, ext) = name.rsplit_once('.').unwrap_or((name, "bin"));
    std::fs::create_dir_all(dir).map_err(|e| format!("Cannot create {}: {}", dir.display(), e))?;
    let path = unique_path(dir, stem, ext);
    std::fs::write(&path, bytes).map_err(|e| format!("Cannot write {}: {}", path.display(), e))?;
    Ok(path)
}

pub(crate) fn write(conn: &Connection, t: Table, format: &str, logo: Option<&str>, dir: &Path) -> Result<ExportResult, String> {
    let f = render(conn, &t, format, logo)?;
    let path = save(dir, &f.name, &f.bytes)?;
    Ok(ExportResult { file_name: path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), path: path.to_string_lossy().to_string(), rows: f.rows })
}

fn history(conn: &Connection, today: &str) -> Result<Table, String> {
    let mut stmt = conn.prepare(
        "SELECT a.reference, e.employee_id, e.full_name, COALESCE(e.department, ''), COALESCE(l.name, ''), lt.name,
                COALESCE(a.start_date, ''), COALESCE(a.end_date, ''), COALESCE(a.days_deducted, 0.0), a.status
         FROM applications a
         JOIN employees e ON a.employee_id = e.id AND e.deleted_at IS NULL
         JOIN leave_types lt ON a.leave_type_id = lt.id
         LEFT JOIN locations l ON e.location_id = l.id
         WHERE a.deleted_at IS NULL
         ORDER BY a.start_date DESC, e.full_name",
    ).map_err(|e| e.to_string())?;
    let rows: Vec<Vec<String>> = stmt.query_map([], |r| {
        let mut row = Vec::with_capacity(11);
        for i in 0..8 { row.push(r.get::<_, String>(i)?); }
        row.push(num(r.get::<_, f64>(8)?));
        row.push(r.get::<_, String>(9)?);
        row.push(if row[0].starts_with("LV-HIST-") { "Imported" } else { "Likizo" }.to_string());
        Ok(row)
    }).map_err(|e| e.to_string())?.collect::<Result<_, _>>().map_err(|e| e.to_string())?;
    Ok(Table { title: "Leave history".into(), stem: format!("likizo-leave-history-{today}"),
        header: ["Reference", "Employee ID", "Full Name", "Department", "Location", "Leave Type", "Start", "End", "Total Days", "Status", "Source"].map(String::from).to_vec(), rows })
}

fn liability(conn: &Connection, today: &str) -> Result<Table, String> {
    let mut stmt = conn.prepare(
        "SELECT e.employee_id, e.full_name, COALESCE(e.department, ''), COALESCE(l.name, ''), lt.name, SUM(le.amount) AS bal
         FROM ledger_entries le
         JOIN employees e ON le.employee_id = e.id AND e.deleted_at IS NULL
         JOIN leave_types lt ON le.leave_type_id = lt.id
         LEFT JOIN locations l ON e.location_id = l.id
         WHERE le.deleted_at IS NULL
           -- days that lapse at year end (sick, maternity and so on) are not owed to anyone
           AND (COALESCE(lt.carry_forward, 0) = 1 OR lower(lt.name) LIKE 'annual%')
         GROUP BY e.id, lt.id HAVING bal > 0
         ORDER BY e.full_name, lt.name",
    ).map_err(|e| e.to_string())?;
    let rows: Vec<Vec<String>> = stmt
        .query_map([], |r| Ok(vec![r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, String>(4)?, num(r.get::<_, f64>(5)?)]))
        .map_err(|e| e.to_string())?.collect::<Result<_, _>>().map_err(|e| e.to_string())?;
    Ok(Table { title: "Leave liability".into(), stem: format!("likizo-leave-liability-{}", today), header: ["Employee ID", "Full Name", "Department", "Location", "Leave Type", "Days Owed"].map(String::from).to_vec(), rows })
}

fn monthly(conn: &Connection, month: &str) -> Result<Table, String> {
    let (first, last) = month_bounds(month)?;
    let mut stmt = conn.prepare(
        "SELECT a.reference, e.employee_id, e.full_name, COALESCE(l.name, ''), lt.name, a.start_date, a.end_date, COALESCE(a.reporting_date, ''), COALESCE(a.days_deducted, 0.0), a.status
         FROM applications a
         JOIN employees e ON a.employee_id = e.id
         JOIN leave_types lt ON a.leave_type_id = lt.id
         LEFT JOIN locations l ON e.location_id = l.id
         WHERE a.deleted_at IS NULL AND a.status IN ('Approved', 'Returned', 'Returned (Late)', 'Absent')
           AND a.start_date <= ?1 AND a.end_date >= ?2
         ORDER BY a.start_date, e.full_name",
    ).map_err(|e| e.to_string())?;
    let found: Vec<MonthlyRow> = stmt
        .query_map(params![last.to_string(), first.to_string()], |r| {
            Ok(MonthlyRow {
                reference: r.get(0)?, code: r.get(1)?, name: r.get(2)?, location: r.get(3)?, leave_type: r.get(4)?,
                start: r.get(5)?, end: r.get(6)?, reporting: r.get(7)?, days: r.get(8)?, status: r.get(9)?,
            })
        })
        .map_err(|e| e.to_string())?.collect::<Result<_, _>>().map_err(|e| e.to_string())?;

    let rows: Vec<Vec<String>> = found.into_iter().map(|m| {
        let in_month = match (NaiveDate::parse_from_str(&m.start, "%Y-%m-%d"), NaiveDate::parse_from_str(&m.end, "%Y-%m-%d")) {
            (Ok(s), Ok(e)) => num(policy::calculate_deductible_days(s.max(first), e.min(last), &load_holidays_for(conn, &m.location))),
            _ => String::new(),
        };
        vec![m.reference, m.code, m.name, m.location, m.leave_type, m.start, m.end, m.reporting, num(m.days), in_month, m.status]
    }).collect();
    Ok(Table { title: format!("Absence for {}", first.format("%B %Y")), stem: format!("likizo-absence-{}", month.trim()),
        header: ["Reference", "Employee ID", "Full Name", "Location", "Leave Type", "Start", "End", "Reporting Date", "Total Days", "Working Days In Month", "Status"].map(String::from).to_vec(), rows })
}

fn balances(conn: &Connection, today: &str) -> Result<Table, String> {
    let mut lt_stmt = conn.prepare("SELECT id, name FROM leave_types WHERE deleted_at IS NULL ORDER BY name").map_err(|e| e.to_string())?;
    let types: Vec<(String, String)> = lt_stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).map_err(|e| e.to_string())?.collect::<Result<_, _>>().map_err(|e| e.to_string())?;

    let mut b_stmt = conn.prepare("SELECT employee_id, leave_type_id, SUM(amount) FROM ledger_entries WHERE deleted_at IS NULL GROUP BY employee_id, leave_type_id").map_err(|e| e.to_string())?;
    let mut bal: HashMap<(String, String), f64> = HashMap::new();
    for r in b_stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, f64>(2)?))).map_err(|e| e.to_string())? {
        let (e, l, v) = r.map_err(|e| e.to_string())?;
        bal.insert((e, l), v);
    }

    let mut e_stmt = conn.prepare("SELECT e.id, e.employee_id, e.full_name, COALESCE(e.department, ''), COALESCE(l.name, '') FROM employees e LEFT JOIN locations l ON e.location_id = l.id WHERE e.deleted_at IS NULL ORDER BY e.full_name").map_err(|e| e.to_string())?;
    let employees: Vec<(String, String, String, String, String)> = e_stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))).map_err(|e| e.to_string())?.collect::<Result<_, _>>().map_err(|e| e.to_string())?;

    let mut header: Vec<String> = ["Employee ID", "Full Name", "Department", "Location"].map(String::from).to_vec();
    header.extend(types.iter().map(|(_, n)| format!("{n} (days)")));
    let rows: Vec<Vec<String>> = employees.into_iter().map(|(id, code, name, dept, loc)| {
        let mut row = vec![code, name, dept, loc];
        for (lt_id, _) in &types { row.push(num(*bal.get(&(id.clone(), lt_id.clone())).unwrap_or(&0.0))); }
        row
    }).collect();
    Ok(Table { title: "Employee balances".into(), stem: format!("likizo-balances-{}", today), header, rows })
}

fn audit(conn: &Connection, today: &str) -> Result<Table, String> {
    let mut stmt = conn.prepare("SELECT created_at, COALESCE(user_id, ''), action, COALESCE(entity, ''), COALESCE(details, '') FROM audit_log ORDER BY created_at DESC").map_err(|e| e.to_string())?;
    let rows: Vec<Vec<String>> = stmt
        .query_map([], |r| Ok(vec![r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, String>(4)?]))
        .map_err(|e| e.to_string())?.collect::<Result<_, _>>().map_err(|e| e.to_string())?;
    Ok(Table { title: "Audit trail".into(), stem: format!("likizo-audit-trail-{}", today), header: ["Timestamp", "User", "Action", "Entity", "Details"].map(String::from).to_vec(), rows })
}

/// The import screen's repaired copy of a file, saved as a workbook.
pub fn cleaned_sheet(conn: &Connection, header: Vec<String>, rows: Vec<Vec<String>>, dir: &Path) -> Result<ExportResult, String> {
    if header.is_empty() || header.len() > 200 || rows.len() > 100_000 || rows.iter().any(|r| r.len() != header.len()) {
        return Err("That sheet is too large or uneven to save.".into());
    }
    write(conn, Table { title: "Cleaned import file".into(), stem: "likizo-cleaned-import".into(), header, rows }, "xlsx", None, dir)
}
