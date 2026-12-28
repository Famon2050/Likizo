//! Leave accrual, year-end carry-forward and carry-forward expiry, all posted as ledger entries.
//!
//! * `monthly`  : entitlement / 12 is added on the 1st of every month (the last month absorbs rounding).
//! * `yearly`   : the full entitlement is granted on 1 January (prorated for people who joined during the year).
//! * A month/year only counts for an employee who had joined by the 1st of that month / year.
//! * Nothing is ever posted for months before `accrual_start_month`, so opening balances are never double counted.
//! * Year-end: unused days beyond the carry-forward cap (or all of them, if the type does not carry forward) expire.
//! * Carry-forward expiry: after N months, carried days that were not used expire.
//!
//! Every posting is idempotent: running the engine twice, or catching up after months away, never duplicates.
use chrono::{Datelike, NaiveDate};
use rusqlite::{params, Connection};
use serde::Serialize;

#[derive(Serialize, Debug, Default)]
pub struct AccrualSummary {
    pub entries: usize,
    pub employees: usize,
    pub days_added: f64,
    pub days_removed: f64,
    /// A sample of what was (or would be) posted.
    pub details: Vec<String>,
}

#[derive(Serialize)]
pub struct AccrualType {
    pub name: String,
    pub accrual: String,
    pub entitlement: f64,
    pub carry_forward: bool,
    pub carry_cap: Option<f64>,
    pub carry_expiry_months: Option<i64>,
}

#[derive(Serialize)]
pub struct AccrualStatus {
    pub enabled: bool,
    pub start_month: Option<String>,
    pub last_run: Option<String>,
    pub types: Vec<AccrualType>,
}

struct TypeCfg {
    id: String,
    name: String,
    entitlement: f64,
    accrual: String,
    carry: bool,
    cap: Option<f64>,
    expiry_months: Option<i64>,
}

struct Emp {
    id: String,
    name: String,
    joined: Option<NaiveDate>,
}

fn round2(x: f64) -> f64 { (x * 100.0).round() / 100.0 }
fn fmt(x: f64) -> String { format!("{}", round2(x)) }
fn employed_on(e: &Emp, d: NaiveDate) -> bool { e.joined.map(|j| j <= d).unwrap_or(true) }
fn ts(d: NaiveDate, end_of_day: bool) -> String { format!("{}T{}+00:00", d, if end_of_day { "23:59:59" } else { "00:00:00" }) }
fn first_of(year: i32, month: u32) -> NaiveDate { NaiveDate::from_ymd_opt(year, month, 1).expect("valid month") }

fn setting(conn: &Connection, key: &str) -> Option<String> {
    conn.query_row("SELECT value FROM settings WHERE key = ?1 AND deleted_at IS NULL", params![key], |r| r.get::<_, String>(0)).ok().filter(|v| !v.trim().is_empty())
}

fn put_setting(conn: &Connection, key: &str, value: &str) -> Result<(), String> {
    let now = chrono::Utc::now().to_rfc3339();
    conn.execute(
        "INSERT INTO settings (key, value, created_at, updated_at, device_id) VALUES (?1, ?2, ?3, ?3, 'local') ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at, deleted_at = NULL",
        params![key, value, now],
    ).map_err(|e| e.to_string())?;
    Ok(())
}

fn parse_start(s: &str) -> Option<(i32, u32)> {
    let (y, m) = s.split_once('-')?;
    let (y, m) = (y.parse::<i32>().ok()?, m.parse::<u32>().ok()?);
    if (1..=12).contains(&m) { Some((y, m)) } else { None }
}

/// Gives each person the days of the leave types that have a yearly figure but no accrual (sick,
/// maternity and so on), and renews those that do not carry forward when a new year starts.
/// Annual leave starts from the balance typed or imported for the person, so it is left alone.
/// Safe to run any number of times.
pub fn grant_entitlements(conn: &Connection, today: NaiveDate) -> Result<usize, String> {
    let e = |e: rusqlite::Error| e.to_string();
    let year = today.year().to_string();
    let due: Vec<(String, String, f64, bool, f64, f64)> = {
        let mut stmt = conn.prepare(
            "SELECT p.id, t.id, t.entitlement,
                    EXISTS (SELECT 1 FROM ledger_entries l WHERE l.employee_id = p.id AND l.leave_type_id = t.id),
                    COALESCE((SELECT SUM(l.amount) FROM ledger_entries l WHERE l.employee_id = p.id AND l.leave_type_id = t.id AND l.deleted_at IS NULL), 0.0),
                    COALESCE((SELECT SUM(a.days_deducted) FROM applications a WHERE a.employee_id = p.id AND a.leave_type_id = t.id AND a.deleted_at IS NULL
                              AND a.status IN ('Approved', 'Returned', 'Returned (Late)', 'Absent') AND substr(a.start_date, 1, 4) = ?1), 0.0)
             FROM employees p JOIN leave_types t ON t.deleted_at IS NULL AND COALESCE(t.entitlement, 0) > 0
                  AND COALESCE(t.accrual, 'none') IN ('', 'none') AND lower(t.name) NOT LIKE 'annual%'
             WHERE p.deleted_at IS NULL
                  AND NOT (lower(t.name) LIKE 'maternity%' AND COALESCE(p.gender, '') = 'Male')
                  AND NOT (lower(t.name) LIKE 'paternity%' AND COALESCE(p.gender, '') = 'Female')
                  AND (NOT EXISTS (SELECT 1 FROM ledger_entries l WHERE l.employee_id = p.id AND l.leave_type_id = t.id)
                       OR (COALESCE(t.carry_forward, 0) = 0
                           AND EXISTS (SELECT 1 FROM ledger_entries l WHERE l.employee_id = p.id AND l.leave_type_id = t.id AND l.reason LIKE 'Yearly entitlement %' AND substr(l.reason, 20, 4) < ?1)
                           AND NOT EXISTS (SELECT 1 FROM ledger_entries l WHERE l.employee_id = p.id AND l.leave_type_id = t.id AND l.reason = 'Yearly entitlement ' || ?1)))",
        ).map_err(e)?;
        let rows = stmt.query_map(params![year], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?))).map_err(e)?;
        rows.collect::<Result<_, _>>().map_err(e)?
    };
    let stamp = chrono::Utc::now().to_rfc3339();
    for (person, kind, entitlement, has_history, balance, taken) in &due {
        // first time: the year's days less what was already taken; a new year: back up to the full figure
        let amount = if *has_history { entitlement - balance } else { (entitlement - taken).max(0.0) };
        conn.execute(
            "INSERT INTO ledger_entries (id, employee_id, leave_type_id, amount, reason, transaction_date, created_at, updated_at, device_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6, ?6, 'local')",
            params![uuid::Uuid::now_v7().to_string(), person, kind, amount, format!("Yearly entitlement {year}"), stamp],
        ).map_err(e)?;
    }
    Ok(due.len())
}

fn load_types(conn: &Connection) -> Result<Vec<TypeCfg>, String> {
    let mut stmt = conn.prepare(
        "SELECT id, name, COALESCE(entitlement, 0), COALESCE(accrual, 'none'), COALESCE(carry_forward, 0), carry_cap, carry_expiry_months
         FROM leave_types WHERE deleted_at IS NULL AND COALESCE(accrual, 'none') IN ('monthly', 'yearly') AND COALESCE(entitlement, 0) > 0 ORDER BY name",
    ).map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], |r| Ok(TypeCfg { id: r.get(0)?, name: r.get(1)?, entitlement: r.get(2)?, accrual: r.get(3)?, carry: r.get::<_, i64>(4)? != 0, cap: r.get(5)?, expiry_months: r.get(6)? })).map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

fn load_employees(conn: &Connection) -> Result<Vec<Emp>, String> {
    let mut stmt = conn.prepare("SELECT id, full_name, joining_date FROM employees WHERE status = 'Active' AND deleted_at IS NULL ORDER BY full_name").map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], |r| {
        let joined: Option<String> = r.get(2)?;
        Ok(Emp { id: r.get(0)?, name: r.get(1)?, joined: joined.and_then(|j| NaiveDate::parse_from_str(&j, "%Y-%m-%d").ok()) })
    }).map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

fn has_reason(conn: &Connection, emp: &str, lt: &str, like: &str) -> Result<bool, String> {
    let n: i64 = conn.query_row("SELECT COUNT(*) FROM ledger_entries WHERE employee_id = ?1 AND leave_type_id = ?2 AND reason LIKE ?3 AND deleted_at IS NULL", params![emp, lt, like], |r| r.get(0)).map_err(|e| e.to_string())?;
    Ok(n > 0)
}

fn balance_until(conn: &Connection, emp: &str, lt: &str, until_ts: &str) -> Result<f64, String> {
    // Leave recorded after it was taken counts on the date it was taken, not the date it was typed in.
    // Leave booked in advance still counts from the day it was approved, so booked days are never expired.
    conn.query_row(
        "SELECT COALESCE(SUM(l.amount), 0.0) FROM ledger_entries l
         LEFT JOIN applications a ON a.employee_id = l.employee_id AND (l.reason = 'Leave Granted - ' || a.reference
              OR l.reason = 'Leave Cancelled - ' || a.reference OR l.reason LIKE 'Leave Amended - ' || a.reference || ' (%')
         WHERE l.employee_id = ?1 AND l.leave_type_id = ?2 AND l.deleted_at IS NULL
           AND min(substr(l.transaction_date, 1, 10), COALESCE(a.start_date, substr(l.transaction_date, 1, 10))) <= substr(?3, 1, 10)",
        params![emp, lt, until_ts], |r| r.get(0),
    ).map_err(|e| e.to_string())
}

/// Working days of charged leave that fall between `from` and `to`, going by the dates of the leave itself.
/// With `posted_by`, only leave that had been charged by that day is counted.
fn leave_days_between(conn: &Connection, emp: &str, lt: &str, from: NaiveDate, to: NaiveDate, posted_by: Option<NaiveDate>) -> Result<f64, String> {
    let holidays = crate::applications::load_holidays(conn);
    let mut stmt = conn.prepare(
        "SELECT a.start_date, a.end_date, COALESCE(-SUM(l.amount), 0.0) FROM applications a
         JOIN ledger_entries l ON l.employee_id = a.employee_id AND l.leave_type_id = a.leave_type_id AND l.deleted_at IS NULL
              AND (l.reason = 'Leave Granted - ' || a.reference OR l.reason = 'Leave Cancelled - ' || a.reference OR l.reason LIKE 'Leave Amended - ' || a.reference || ' (%')
              AND substr(l.transaction_date, 1, 10) <= ?5
         WHERE a.employee_id = ?1 AND a.leave_type_id = ?2 AND a.deleted_at IS NULL AND a.end_date >= ?3 AND a.start_date <= ?4
         GROUP BY a.id",
    ).map_err(|e| e.to_string())?;
    let cutoff = posted_by.map(|d| d.to_string()).unwrap_or_else(|| "9999-12-31".into());
    let rows = stmt.query_map(params![emp, lt, from.to_string(), to.to_string(), cutoff], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, f64>(2)?))).map_err(|e| e.to_string())?;
    let mut total = 0.0;
    for row in rows {
        let (start, end, charged) = row.map_err(|e| e.to_string())?;
        let (Ok(start), Ok(end)) = (NaiveDate::parse_from_str(&start, "%Y-%m-%d"), NaiveDate::parse_from_str(&end, "%Y-%m-%d")) else { continue };
        let inside = crate::policy::calculate_deductible_days(start.max(from), end.min(to), &holidays);
        total += inside.min(charged.max(0.0));
    }
    Ok(total)
}

struct Poster<'a> {
    conn: &'a Connection,
    now: String,
    summary: AccrualSummary,
    touched: std::collections::HashSet<String>,
}

impl Poster<'_> {
    fn post(&mut self, e: &Emp, t: &TypeCfg, amount: f64, reason: &str, when: String) -> Result<(), String> {
        self.conn.execute(
            "INSERT INTO ledger_entries (id, employee_id, leave_type_id, amount, reason, transaction_date, created_at, updated_at, device_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7, 'local')",
            params![uuid::Uuid::now_v7().to_string(), e.id, t.id, amount, reason, when, self.now],
        ).map_err(|er| er.to_string())?;
        self.summary.entries += 1;
        if amount > 0.0 { self.summary.days_added += amount; } else { self.summary.days_removed += -amount; }
        self.touched.insert(e.id.clone());
        if self.summary.details.len() < 15 {
            self.summary.details.push(format!("{} · {} · {}: {}{}", e.name, t.name, reason, if amount >= 0.0 { "+" } else { "" }, fmt(amount)));
        }
        Ok(())
    }
}

/// "Year-end 2026: carried forward 5, expired 2" -> 5
fn parse_carried(reason: &str) -> Option<f64> {
    let rest = reason.split("carried forward ").nth(1)?;
    rest.split(',').next()?.trim().parse::<f64>().ok()
}

fn year_end(p: &mut Poster, e: &Emp, t: &TypeCfg, year: i32) -> Result<(), String> {
    let last_day = NaiveDate::from_ymd_opt(year, 12, 31).expect("valid date");
    if !employed_on(e, last_day) || has_reason(p.conn, &e.id, &t.id, &format!("Year-end {}:%", year))? { return Ok(()); }
    let bal = balance_until(p.conn, &e.id, &t.id, &ts(last_day, true))?;
    let pos = bal.max(0.0);
    let (carry, expired) = if t.carry {
        // days booked for next year were not used this year, so they are part of what carries
        let booked = leave_days_between(p.conn, &e.id, &t.id, first_of(year + 1, 1), NaiveDate::MAX, Some(last_day))?;
        let unused = (bal + booked).max(0.0);
        let c = unused.min(t.cap.unwrap_or(unused));
        // never expire days that are already promised to booked leave
        (c, (unused - c).min(pos))
    } else {
        (0.0, pos)
    };
    if carry <= 0.0 && expired <= 0.0 { return Ok(()); }
    let reason = format!("Year-end {}: carried forward {}, expired {}", year, fmt(carry), fmt(expired));
    p.post(e, t, -round2(expired), &reason, ts(last_day, true))
}

fn expire_carry(p: &mut Poster, e: &Emp, t: &TypeCfg, year: i32, as_of: NaiveDate) -> Result<(), String> {
    let Some(n) = t.expiry_months.filter(|n| *n > 0) else { return Ok(()) };
    if !t.carry { return Ok(()); }
    let months_total = (n - 1) as u32 + 1; // first day of the month after the n-th month
    let deadline = first_of(year + (months_total / 12) as i32, months_total % 12 + 1); // e.g. n=3 -> 1 April
    if as_of < deadline || has_reason(p.conn, &e.id, &t.id, &format!("Carry expiry {}:%", year))? { return Ok(()); }

    let carried_reason: Option<String> = p.conn
        .query_row("SELECT reason FROM ledger_entries WHERE employee_id = ?1 AND leave_type_id = ?2 AND reason LIKE ?3 AND deleted_at IS NULL LIMIT 1", params![e.id, t.id, format!("Year-end {}:%", year - 1)], |r| r.get(0))
        .ok();
    let carried = carried_reason.as_deref().and_then(parse_carried).unwrap_or(0.0);
    if carried <= 0.0 { return Ok(()); }

    let window_start = ts(first_of(year, 1), false);
    let window_end = ts(deadline.pred_opt().expect("valid date"), true);
    // days of leave taken during the carry window, going by the leave dates
    let requested = leave_days_between(p.conn, &e.id, &t.id, first_of(year, 1), deadline.pred_opt().expect("valid date"), None)?;
    // ledger lines that belong to no request (manual history) still go by their own date
    let loose: f64 = p.conn.query_row(
        "SELECT COALESCE(-SUM(l.amount), 0.0) FROM ledger_entries l WHERE l.employee_id = ?1 AND l.leave_type_id = ?2 AND l.reason LIKE 'Leave %' AND l.transaction_date >= ?3 AND l.transaction_date <= ?4 AND l.deleted_at IS NULL
           AND NOT EXISTS (SELECT 1 FROM applications a WHERE a.employee_id = l.employee_id AND instr(l.reason, a.reference) > 0)",
        params![e.id, t.id, window_start, window_end], |r| r.get(0)).map_err(|er| er.to_string())?;
    let net_used = requested + loose;
    let remaining = (carried - net_used.max(0.0)).max(0.0);
    let bal = balance_until(p.conn, &e.id, &t.id, &window_end)?.max(0.0);
    let expire = round2(remaining.min(bal));
    if expire <= 0.0 { return Ok(()); }
    let reason = format!("Carry expiry {}: {} day(s) of carried-forward leave expired", year, fmt(expire));
    p.post(e, t, -expire, &reason, window_end)
}

pub fn status(conn: &Connection) -> Result<AccrualStatus, String> {
    let enabled = setting(conn, "accrual_enabled").as_deref() == Some("1");
    let last_run: Option<String> = conn.query_row("SELECT created_at FROM audit_log WHERE action = 'ACCRUAL_RUN' ORDER BY created_at DESC LIMIT 1", [], |r| r.get(0)).ok();
    let types = load_types(conn)?.into_iter().map(|t| AccrualType { name: t.name, accrual: t.accrual, entitlement: t.entitlement, carry_forward: t.carry, carry_cap: t.cap, carry_expiry_months: t.expiry_months }).collect();
    Ok(AccrualStatus { enabled, start_month: setting(conn, "accrual_start_month"), last_run, types })
}

/// Turning accrual on starts it NEXT month, because current balances already include this month.
pub fn set_enabled(conn: &Connection, enabled: bool, today: NaiveDate) -> Result<(), String> {
    if enabled {
        if setting(conn, "accrual_enabled").as_deref() == Some("1") { return Ok(()); }
        let next = if today.month() == 12 { first_of(today.year() + 1, 1) } else { first_of(today.year(), today.month() + 1) };
        put_setting(conn, "accrual_start_month", &format!("{}-{:02}", next.year(), next.month()))?;
        put_setting(conn, "accrual_enabled", "1")?;
    } else {
        put_setting(conn, "accrual_enabled", "0")?;
    }
    let now = chrono::Utc::now().to_rfc3339();
    conn.execute(
        "INSERT INTO audit_log (id, user_id, action, entity, entity_id, details, created_at, updated_at, device_id) VALUES (?1, COALESCE((SELECT user_id FROM session_actor), 'system'), ?2, 'settings', 'accrual', ?3, ?4, ?4, 'local')",
        params![uuid::Uuid::now_v7().to_string(), if enabled { "ACCRUAL_ENABLED" } else { "ACCRUAL_DISABLED" }, if enabled { "Leave accrual turned on" } else { "Leave accrual turned off" }, now],
    ).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn run(conn: &mut Connection, as_of: NaiveDate, dry_run: bool) -> Result<AccrualSummary, String> {
    if setting(conn, "accrual_enabled").as_deref() != Some("1") { return Err("Leave accrual is turned off.".into()); }
    let (start_year, start_month) = setting(conn, "accrual_start_month").as_deref().and_then(parse_start).ok_or("Accrual has no start month. Turn it off and on again.")?;
    let types = load_types(conn)?;
    let employees = load_employees(conn)?;

    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let mut p = Poster { conn: &tx, now: chrono::Utc::now().to_rfc3339(), summary: AccrualSummary::default(), touched: Default::default() };

    for year in start_year..=as_of.year() {
        for t in &types {
            for e in &employees {
                if year > start_year {
                    year_end(&mut p, e, t, year - 1)?;
                }
            }
            let last_month = if year < as_of.year() { 12 } else { as_of.month() };
            if t.accrual == "monthly" {
                let monthly = round2(t.entitlement / 12.0);
                for month in 1..=last_month {
                    if (year, month) < (start_year, start_month) { continue; }
                    let reason = format!("Accrual {}-{:02}", year, month);
                    for e in &employees {
                        // days already given in full for this year are not earned a second time
                        if employed_on(e, first_of(year, month)) && !has_reason(&tx, &e.id, &t.id, &reason)? && !has_reason(&tx, &e.id, &t.id, &format!("Yearly entitlement {year}"))? {
                            // December absorbs the rounding, but only for people who accrued all twelve months
                            let full_year = (year, 1) >= (start_year, start_month) && employed_on(e, first_of(year, 1));
                            let amount = if month == 12 && full_year { round2(t.entitlement - monthly * 11.0) } else { monthly };
                            p.post(e, t, amount, &reason, ts(first_of(year, month), false))?;
                        }
                    }
                }
            } else if (year, 1) >= (start_year, start_month) {
                let reason = format!("Entitlement {}", year);
                for e in &employees {
                    let months = (1..=12).filter(|m| employed_on(e, first_of(year, *m))).count();
                    if months == 0 || has_reason(&tx, &e.id, &t.id, &reason)? || has_reason(&tx, &e.id, &t.id, &format!("Yearly entitlement {year}"))? { continue; }
                    p.post(e, t, round2(t.entitlement * months as f64 / 12.0), &reason, ts(first_of(year, 1), false))?;
                }
            }
            // after this year's accrual, so catching up gives the same result as opening the app every month
            if year > start_year {
                for e in &employees { expire_carry(&mut p, e, t, year, as_of)?; }
            }
        }
    }

    p.summary.employees = p.touched.len();
    let summary = std::mem::take(&mut p.summary);
    if !dry_run && summary.entries > 0 {
        tx.execute(
            "INSERT INTO audit_log (id, user_id, action, entity, entity_id, details, created_at, updated_at, device_id) VALUES (?1, COALESCE((SELECT user_id FROM session_actor), 'system'), 'ACCRUAL_RUN', 'ledger_entries', 'accrual', ?2, ?3, ?3, 'local')",
            params![uuid::Uuid::now_v7().to_string(), format!("Accrual posted {} entr{} for {} employee(s): +{} / -{} days", summary.entries, if summary.entries == 1 { "y" } else { "ies" }, summary.employees, fmt(summary.days_added), fmt(summary.days_removed)), chrono::Utc::now().to_rfc3339()],
        ).map_err(|e| e.to_string())?;
    }
    if dry_run { drop(tx); } else { tx.commit().map_err(|e| e.to_string())?; }
    Ok(summary)
}

/// Used at start-up and on the dashboard: catches up silently when accrual is on, does nothing otherwise.
pub fn run_if_enabled(conn: &mut Connection, as_of: NaiveDate) -> Result<Option<AccrualSummary>, String> {
    if setting(conn, "accrual_enabled").as_deref() != Some("1") { return Ok(None); }
    run(conn, as_of, false).map(Some)
}
