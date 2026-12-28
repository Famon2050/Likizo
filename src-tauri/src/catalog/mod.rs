//! Lookup lists, the employee list and the dashboard counters.
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

#[derive(Serialize)]
pub struct LookupItem {
    pub id: String,
    pub name: String,
}

#[derive(Serialize)]
pub struct EmployeeRow {
    pub id: String,
    pub employee_id: String,
    pub full_name: String,
    pub location_name: Option<String>,
    pub department: Option<String>,
    pub designation: Option<String>,
    pub status: String,
    pub current_balance: f64,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub photo: Option<String>,
    pub joining_date: Option<String>,
    /// The last day of the approved leave they are on today.
    pub on_leave_until: Option<String>,
    /// The first day of their next approved or registered leave.
    pub next_leave_from: Option<String>,
}

#[derive(Deserialize)]
pub struct NewEmployee {
    pub employee_id: String,
    pub full_name: String,
    pub gender: Option<String>,
    pub terms_of_employment: Option<String>,
    pub location_id: Option<String>,
    pub department: Option<String>,
    pub designation: Option<String>,
    pub joining_date: Option<String>,
    pub opening_balance: f64,
    pub leave_type_id: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
}

#[derive(Serialize)]
pub struct HolidayItem {
    pub name: String,
    pub date: String,
    pub provisional: bool,
}

#[derive(Serialize)]
pub struct HomeStats {
    pub total_employees: i64,
    pub absences_this_month: i64,
}

fn non_empty(v: Option<String>) -> Option<String> {
    v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

pub fn get_locations(conn: &Connection) -> Result<Vec<LookupItem>, String> {
    let mut stmt = conn
        .prepare("SELECT id, name FROM locations WHERE deleted_at IS NULL AND active = 1 ORDER BY name ASC")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| Ok(LookupItem { id: r.get(0)?, name: r.get(1)? }))
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

pub fn get_leave_types(conn: &Connection) -> Result<Vec<LookupItem>, String> {
    let mut stmt = conn
        .prepare("SELECT id, name FROM leave_types WHERE deleted_at IS NULL ORDER BY name ASC")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| Ok(LookupItem { id: r.get(0)?, name: r.get(1)? }))
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

pub fn get_employees(conn: &Connection) -> Result<Vec<EmployeeRow>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT e.id, e.employee_id, e.full_name, l.name, e.department, e.designation, e.status,
                    COALESCE((SELECT SUM(le.amount) FROM ledger_entries le
                              WHERE le.employee_id = e.id AND le.deleted_at IS NULL), 0.0),
                    e.email, e.phone, e.photo, e.joining_date,
                    (SELECT MAX(a.end_date) FROM applications a WHERE a.employee_id = e.id AND a.deleted_at IS NULL
                       AND a.status = 'Approved' AND date('now', 'localtime') BETWEEN a.start_date AND a.end_date),
                    (SELECT MIN(a.start_date) FROM applications a WHERE a.employee_id = e.id AND a.deleted_at IS NULL
                       AND a.status IN ('Approved', 'Registered') AND a.start_date > date('now', 'localtime'))
             FROM employees e
             LEFT JOIN locations l ON e.location_id = l.id
             WHERE e.deleted_at IS NULL
             ORDER BY e.full_name ASC",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok(EmployeeRow {
                id: r.get(0)?,
                employee_id: r.get(1)?,
                full_name: r.get(2)?,
                location_name: r.get(3)?,
                department: r.get(4)?,
                designation: r.get(5)?,
                status: r.get(6)?,
                current_balance: r.get(7)?,
                email: r.get(8)?,
                phone: r.get(9)?,
                photo: r.get(10)?,
                joining_date: r.get(11)?,
                on_leave_until: r.get(12)?,
                next_leave_from: r.get(13)?,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

/// Returns the new employee's record id.
pub fn create_employee(conn: &mut Connection, emp: NewEmployee) -> Result<String, String> {
    let full_name = emp.full_name.trim().to_string();
    let employee_code = emp.employee_id.trim().to_string();
    if full_name.is_empty() {
        return Err("Full name is required.".into());
    }
    if employee_code.is_empty() {
        return Err("Employee ID is required.".into());
    }

    let email = non_empty(emp.email.clone());
    if let Some(addr) = &email {
        if !crate::email::is_plausible_email(addr) { return Err("That does not look like a valid email address.".into()); }
    }

    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let taken: i64 = tx
        .query_row("SELECT COUNT(*) FROM employees WHERE employee_id = ?1", params![employee_code], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    if taken > 0 {
        return Err(format!("Employee ID {} is already in use.", employee_code));
    }

    let now = chrono::Utc::now().to_rfc3339();
    let id = uuid::Uuid::now_v7().to_string();
    tx.execute(
        "INSERT INTO employees (id, employee_id, full_name, gender, terms_of_employment, location_id, department,
                                designation, joining_date, status, created_at, updated_at, device_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'Active', ?10, ?10, 'local')",
        params![
            id,
            employee_code,
            full_name,
            non_empty(emp.gender),
            non_empty(emp.terms_of_employment),
            non_empty(emp.location_id),
            non_empty(emp.department),
            non_empty(emp.designation),
            non_empty(emp.joining_date),
            now
        ],
    )
    .map_err(|e| format!("Could not save employee: {}", e))?;

    if let Some(addr) = email {
        tx.execute("UPDATE employees SET email = ?1 WHERE id = ?2", params![addr, id]).map_err(|e| e.to_string())?;
    }

    if let Some(leave_type_id) = non_empty(emp.leave_type_id) {
        let ledger_id = uuid::Uuid::now_v7().to_string();
        tx.execute(
            "INSERT INTO ledger_entries (id, employee_id, leave_type_id, amount, reason, transaction_date, created_at, updated_at, device_id)
             VALUES (?1, ?2, ?3, ?4, 'Opening Balance', ?5, ?5, ?5, 'local')",
            params![ledger_id, id, leave_type_id, emp.opening_balance, now],
        )
        .map_err(|e| e.to_string())?;
    }

    let audit_id = uuid::Uuid::now_v7().to_string();
    tx.execute(
        "INSERT INTO audit_log (id, user_id, action, entity, entity_id, details, created_at, updated_at, device_id)
         VALUES (?1, COALESCE((SELECT user_id FROM session_actor), 'system'), 'CREATE_EMPLOYEE', 'employees', ?2, ?3, ?4, ?4, 'local')",
        params![audit_id, id, format!("Added employee {}", full_name), now],
    )
    .map_err(|e| e.to_string())?;

    crate::accrual::grant_entitlements(&tx, chrono::Local::now().date_naive())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(id)
}

/// Real counters for the dashboard tiles (0 when the database is empty).
pub fn get_home_stats(conn: &Connection) -> Result<HomeStats, String> {
    let total_employees: i64 = conn
        .query_row("SELECT COUNT(*) FROM employees WHERE deleted_at IS NULL", [], |r| r.get(0))
        .map_err(|e| e.to_string())?;

    let absences_this_month: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM applications
             WHERE deleted_at IS NULL
               AND status IN ('Approved', 'Returned', 'Returned (Late)', 'Absent')
               AND start_date <= date('now', 'start of month', '+1 month', '-1 day')
               AND end_date   >= date('now', 'start of month')",
            [],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;

    Ok(HomeStats { total_employees, absences_this_month })
}

/// Public holidays between two dates (inclusive), for the calendar.
pub fn get_holidays(conn: &Connection, start_date: &str, end_date: &str) -> Result<Vec<HolidayItem>, String> {
    let mut stmt = conn
        .prepare("SELECT name, date, provisional FROM holidays WHERE deleted_at IS NULL AND date >= ?1 AND date <= ?2 ORDER BY date")
        .map_err(|e| e.to_string())?;
    let rows = stmt.query_map(params![start_date, end_date], |r| Ok(HolidayItem { name: r.get(0)?, date: r.get(1)?, provisional: r.get::<_, i64>(2)? != 0 })).map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

// ------------------------------------------------------------ leave types
#[derive(Serialize)]
pub struct LeaveTypeRow {
    pub id: String,
    pub name: String,
    pub entitlement: Option<f64>,
    pub carry_forward: bool,
    /// "none" | "monthly" | "yearly"
    pub accrual: String,
    pub carry_cap: Option<f64>,
    pub carry_expiry_months: Option<i64>,
    pub notice_days: Option<i64>,
    pub max_consecutive_days: Option<i64>,
    /// Applications + ledger entries that use this type.
    pub in_use: i64,
}

#[derive(Deserialize)]
pub struct LeaveTypeInput {
    pub id: Option<String>,
    pub name: String,
    pub entitlement: Option<f64>,
    #[serde(default)]
    pub carry_forward: bool,
    #[serde(default)]
    pub accrual: Option<String>,
    #[serde(default)]
    pub carry_cap: Option<f64>,
    #[serde(default)]
    pub carry_expiry_months: Option<i64>,
    #[serde(default)]
    pub notice_days: Option<i64>,
    #[serde(default)]
    pub max_consecutive_days: Option<i64>,
}

pub fn get_leave_type_rows(conn: &Connection) -> Result<Vec<LeaveTypeRow>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT lt.id, lt.name, lt.entitlement, COALESCE(lt.carry_forward, 0), COALESCE(lt.accrual, 'none'), lt.carry_cap, lt.carry_expiry_months,
                    (SELECT COUNT(*) FROM applications a WHERE a.leave_type_id = lt.id AND a.deleted_at IS NULL)
                  + (SELECT COUNT(*) FROM ledger_entries l WHERE l.leave_type_id = lt.id AND l.deleted_at IS NULL),
                    (SELECT notice_days FROM policy_rules p WHERE p.leave_type_id = lt.id AND p.deleted_at IS NULL LIMIT 1),
                    (SELECT max_consecutive_days FROM policy_rules p WHERE p.leave_type_id = lt.id AND p.deleted_at IS NULL LIMIT 1)
             FROM leave_types lt WHERE lt.deleted_at IS NULL ORDER BY lt.name",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| Ok(LeaveTypeRow { id: r.get(0)?, name: r.get(1)?, entitlement: r.get(2)?, carry_forward: r.get::<_, i64>(3)? != 0, accrual: r.get(4)?, carry_cap: r.get(5)?, carry_expiry_months: r.get(6)?, in_use: r.get(7)?, notice_days: r.get(8)?, max_consecutive_days: r.get(9)? }))
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

fn audit_leave_type(conn: &Connection, action: &str, id: &str, details: &str) -> Result<(), String> {
    let now = chrono::Utc::now().to_rfc3339();
    conn.execute(
        "INSERT INTO audit_log (id, user_id, action, entity, entity_id, details, created_at, updated_at, device_id) VALUES (?1, COALESCE((SELECT user_id FROM session_actor), 'system'), ?2, 'leave_types', ?3, ?4, ?5, ?5, 'local')",
        params![uuid::Uuid::now_v7().to_string(), action, id, details, now],
    ).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn save_leave_type(conn: &Connection, input: LeaveTypeInput) -> Result<(), String> {
    let name = input.name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() || name.chars().count() > 60 { return Err("The name must be between 1 and 60 characters.".into()); }
    if let Some(e) = input.entitlement {
        if !(0.0..=365.0).contains(&e) { return Err("Entitlement must be between 0 and 365 days (leave it empty if there is no yearly entitlement).".into()); }
    }
    let accrual = input.accrual.clone().unwrap_or_else(|| "none".into());
    if !matches!(accrual.as_str(), "none" | "monthly" | "yearly") { return Err("Accrual must be none, monthly or yearly.".into()); }
    if accrual != "none" && input.entitlement.unwrap_or(0.0) <= 0.0 { return Err("Set the days per year before turning accrual on for this leave type.".into()); }
    let (carry_cap, carry_expiry) = if input.carry_forward { (input.carry_cap, input.carry_expiry_months) } else { (None, None) };
    if let Some(cap) = carry_cap { if !(0.0..=365.0).contains(&cap) { return Err("The carry-forward limit must be between 0 and 365 days.".into()); } }
    if let Some(m) = carry_expiry { if !(1..=12).contains(&m) { return Err("Carried-forward days can expire after 1 to 12 months.".into()); } }
    for (label, v) in [("Notice days", input.notice_days), ("The longest single leave", input.max_consecutive_days)] {
        if v.is_some_and(|n| !(0..=365).contains(&n)) { return Err(format!("{label} must be between 0 and 365.")); }
    }
    let clash: i64 = conn.query_row(
        "SELECT COUNT(*) FROM leave_types WHERE lower(name) = lower(?1) AND deleted_at IS NULL AND id != ?2",
        params![name, input.id.clone().unwrap_or_default()], |r| r.get(0),
    ).map_err(|e| e.to_string())?;
    if clash > 0 { return Err(format!("A leave type called \"{}\" already exists.", name)); }

    let now = chrono::Utc::now().to_rfc3339();
    match input.id {
        Some(id) => {
            let changed = conn.execute(
                "UPDATE leave_types SET name = ?1, entitlement = ?2, carry_forward = ?3, accrual = ?4, carry_cap = ?5, carry_expiry_months = ?6, updated_at = ?7 WHERE id = ?8 AND deleted_at IS NULL",
                params![name, input.entitlement, input.carry_forward as i64, accrual, carry_cap, carry_expiry, now, id],
            ).map_err(|e| e.to_string())?;
            if changed == 0 { return Err("Leave type not found.".into()); }
            save_rule(conn, &id, input.notice_days, input.max_consecutive_days)?;
            audit_leave_type(conn, "UPDATE_LEAVE_TYPE", &id, &format!("Updated leave type {}", name))
        }
        None => {
            let id = uuid::Uuid::now_v7().to_string();
            conn.execute(
                "INSERT INTO leave_types (id, name, entitlement, carry_forward, accrual, carry_cap, carry_expiry_months, created_at, updated_at, device_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8, 'local')",
                params![id, name, input.entitlement, input.carry_forward as i64, accrual, carry_cap, carry_expiry, now],
            ).map_err(|e| e.to_string())?;
            save_rule(conn, &id, input.notice_days, input.max_consecutive_days)?;
            audit_leave_type(conn, "ADD_LEAVE_TYPE", &id, &format!("Added leave type {}", name))
        }
    }
}

/// The request rules live in `policy_rules`, one live row per leave type.
fn save_rule(conn: &Connection, leave_type_id: &str, notice: Option<i64>, max: Option<i64>) -> Result<(), String> {
    let now = chrono::Utc::now().to_rfc3339();
    let notice = notice.filter(|n| *n > 0);
    let max = max.filter(|n| *n > 0);
    conn.execute("UPDATE policy_rules SET deleted_at = ?1, updated_at = ?1 WHERE leave_type_id = ?2 AND deleted_at IS NULL", params![now, leave_type_id]).map_err(|e| e.to_string())?;
    if notice.is_some() || max.is_some() {
        conn.execute(
            "INSERT INTO policy_rules (id, leave_type_id, notice_days, max_consecutive_days, created_at, updated_at, device_id) VALUES (?1, ?2, ?3, ?4, ?5, ?5, 'local')",
            params![uuid::Uuid::now_v7().to_string(), leave_type_id, notice, max, now],
        ).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Archives a leave type: hidden from new requests, kept for history and balances.
pub fn archive_leave_type(conn: &Connection, id: &str) -> Result<(), String> {
    let name: String = conn.query_row("SELECT name FROM leave_types WHERE id = ?1 AND deleted_at IS NULL", params![id], |r| r.get(0)).map_err(|_| "Leave type not found.".to_string())?;
    if name.eq_ignore_ascii_case("annual") { return Err("Annual leave is required by imports and intake and cannot be archived.".into()); }
    let now = chrono::Utc::now().to_rfc3339();
    conn.execute("UPDATE leave_types SET deleted_at = ?1, updated_at = ?1 WHERE id = ?2", params![now, id]).map_err(|e| e.to_string())?;
    audit_leave_type(conn, "ARCHIVE_LEAVE_TYPE", id, &format!("Archived leave type {}", name))
}
