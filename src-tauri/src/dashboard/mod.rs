//! Month-by-month figures behind the dashboard chart and trend cards.
use chrono::{Datelike, Months, NaiveDate};
use rusqlite::{params, Connection};
use serde::Serialize;

/// Leave that was actually granted (cancelled, rejected and undecided requests do not count).
const TAKEN: &str = "status IN ('Approved', 'Returned', 'Returned (Late)', 'Absent') AND deleted_at IS NULL";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthFigures {
    /// "YYYY-MM"
    pub month: String,
    /// Days of granted leave, counted in the month the leave starts.
    pub leave_days: f64,
    /// Requests registered during the month.
    pub requests: i64,
    /// Different people with granted leave touching the month.
    pub people_on_leave: i64,
    /// Granted leaves touching the month.
    pub absences: i64,
    /// Employees on the books at the end of the month.
    pub employees: i64,
}

/// The twelve months ending with the month of `today`, oldest first.
pub fn monthly(conn: &Connection, today: NaiveDate) -> Result<Vec<MonthFigures>, String> {
    let this_month = today.with_day(1).ok_or("Invalid date")?;
    (0..12u32).rev().map(|back| {
        let first = this_month.checked_sub_months(Months::new(back)).ok_or("Invalid date")?;
        let next = first.checked_add_months(Months::new(1)).ok_or("Invalid date")?;
        let (from, to) = (first.to_string(), next.to_string());
        let one = |sql: String| conn.query_row(&sql, params![from, to], |r| r.get::<_, f64>(0)).map_err(|e| e.to_string());
        Ok(MonthFigures {
            month: first.format("%Y-%m").to_string(),
            leave_days: one(format!("SELECT TOTAL(days_deducted) FROM applications WHERE {TAKEN} AND start_date >= ?1 AND start_date < ?2"))?,
            // imported history keeps LV-HIST references and was not requested when it was loaded
            requests: one("SELECT COUNT(*) FROM applications WHERE deleted_at IS NULL AND status != 'Draft' AND reference NOT LIKE 'LV-HIST-%' AND substr(created_at, 1, 10) >= ?1 AND substr(created_at, 1, 10) < ?2".into())? as i64,
            people_on_leave: one(format!("SELECT COUNT(DISTINCT employee_id) FROM applications WHERE {TAKEN} AND end_date >= ?1 AND start_date < ?2"))? as i64,
            absences: one(format!("SELECT COUNT(*) FROM applications WHERE {TAKEN} AND end_date >= ?1 AND start_date < ?2"))? as i64,
            employees: one("SELECT COUNT(*) FROM employees WHERE substr(created_at, 1, 10) < ?2 AND (deleted_at IS NULL OR substr(deleted_at, 1, 10) >= ?2) AND ?1 IS NOT NULL".into())? as i64,
        })
    }).collect()
}
