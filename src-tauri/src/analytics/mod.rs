//! One year of granted leave, broken down for the Analytics page.
use std::path::Path;

use rusqlite::Connection;
use serde::Serialize;

use crate::reports::{self, ExportResult};

/// Granted leave that starts in the chosen year (?1 = first day, ?2 = first day of the next year).
const FROM: &str = "FROM applications a JOIN employees e ON e.id = a.employee_id AND e.deleted_at IS NULL
    LEFT JOIN leave_types lt ON lt.id = a.leave_type_id LEFT JOIN locations l ON l.id = e.location_id
    WHERE a.deleted_at IS NULL AND a.status IN ('Approved', 'Returned', 'Returned (Late)', 'Absent')
      AND a.start_date >= ?1 AND a.start_date < ?2";

#[derive(Serialize)]
pub struct Item {
    pub label: String,
    pub value: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Analytics {
    pub total_days: f64,
    pub leaves: i64,
    pub people: i64,
    pub late_returns: i64,
    pub absent: i64,
    pub by_type: Vec<Item>,
    /// Twelve entries, January to December.
    pub by_month: Vec<Item>,
    pub by_department: Vec<Item>,
    pub by_city: Vec<Item>,
    /// Days still owed today (positive balances), per leave type.
    pub owed: Vec<Item>,
    /// Number of leaves starting on each weekday, Monday to Friday.
    pub start_days: Vec<Item>,
    pub top_people: Vec<Item>,
}

fn items(conn: &Connection, sql: &str, p: impl rusqlite::Params) -> Result<Vec<Item>, String> {
    let mut stmt = conn.prepare(sql).map_err(|e| e.to_string())?;
    let rows = stmt.query_map(p, |r| Ok(Item { label: r.get(0)?, value: r.get(1)? })).map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

pub fn for_year(conn: &Connection, year: i32) -> Result<Analytics, String> {
    if !(1990..=2100).contains(&year) { return Err("Choose a year between 1990 and 2100.".into()); }
    let span = [format!("{year:04}-01-01"), format!("{:04}-01-01", year + 1)];
    let p = || span.clone();
    let grouped = |key: &str, limit: &str| {
        items(conn, &format!("SELECT {key} AS k, TOTAL(a.days_deducted) AS v {FROM} GROUP BY k ORDER BY v DESC, k {limit}"), p())
    };
    let count = |what: &str, more: &str| {
        conn.query_row(&format!("SELECT {what} {FROM} {more}"), p(), |r| r.get::<_, f64>(0)).map_err(|e| e.to_string())
    };

    let months = grouped("substr(a.start_date, 6, 2)", "")?;
    let by_month = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"].iter().enumerate()
        .map(|(i, name)| Item { label: (*name).into(), value: months.iter().find(|m| m.label == format!("{:02}", i + 1)).map_or(0.0, |m| m.value) })
        .collect();
    let weekdays = items(conn, &format!("SELECT strftime('%w', a.start_date) AS k, CAST(COUNT(*) AS REAL) {FROM} GROUP BY k"), p())?;
    let start_days = ["Mon", "Tue", "Wed", "Thu", "Fri"].iter().enumerate()
        .map(|(i, name)| Item { label: (*name).into(), value: weekdays.iter().find(|w| w.label == (i + 1).to_string()).map_or(0.0, |w| w.value) })
        .collect();

    Ok(Analytics {
        total_days: count("TOTAL(a.days_deducted)", "")?,
        leaves: count("CAST(COUNT(*) AS REAL)", "")? as i64,
        people: count("CAST(COUNT(DISTINCT a.employee_id) AS REAL)", "")? as i64,
        late_returns: count("CAST(COUNT(*) AS REAL)", "AND a.status = 'Returned (Late)'")? as i64,
        absent: count("CAST(COUNT(*) AS REAL)", "AND a.status = 'Absent'")? as i64,
        by_type: grouped("COALESCE(lt.name, 'No type')", "")?,
        by_month,
        by_department: grouped("COALESCE(NULLIF(e.department, ''), 'No department')", "LIMIT 8")?,
        by_city: grouped("COALESCE(l.name, 'No city')", "LIMIT 8")?,
        owed: items(conn,
            "SELECT name, TOTAL(bal) FROM (
               SELECT lt.name AS name, SUM(le.amount) AS bal FROM ledger_entries le
               JOIN employees e ON e.id = le.employee_id AND e.deleted_at IS NULL
               JOIN leave_types lt ON lt.id = le.leave_type_id
               WHERE le.deleted_at IS NULL GROUP BY le.employee_id, lt.id HAVING bal > 0
             ) GROUP BY name ORDER BY 2 DESC", [])?,
        start_days,
        top_people: items(conn, &format!("SELECT e.full_name AS k, TOTAL(a.days_deducted) AS v {FROM} GROUP BY e.id ORDER BY v DESC, k LIMIT 5"), p())?,
    })
}

pub fn export(conn: &Connection, year: i32, format: &str, logo: Option<&str>, dir: &Path) -> Result<ExportResult, String> {
    let a = for_year(conn, year)?;
    let sections: [(&str, &[Item]); 7] = [
        ("Days by leave type", &a.by_type), ("Days by month", &a.by_month), ("Days by department", &a.by_department),
        ("Days by city", &a.by_city), ("Days owed today", &a.owed), ("Leaves starting on", &a.start_days), ("Most days taken", &a.top_people),
    ];
    let rows = sections.iter()
        .flat_map(|(name, list)| list.iter().map(move |i| vec![(*name).to_string(), i.label.clone(), reports::num(i.value)]))
        .collect();
    let table = reports::Table { title: format!("Leave analytics {year}"), stem: format!("likizo-analytics-{year}"), header: ["Section", "Item", "Value"].map(String::from).to_vec(), rows };
    reports::write(conn, table, format, logo, dir)
}
