use chrono::NaiveDate;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use crate::email;
use crate::policy::{self, ApplicationPreview, ValidationResult};

// ------------------------------------------------------------------ types
#[derive(Serialize)]
pub struct IntakeItem { pub employee_pk: Option<String>, pub leave_type_id: Option<String>, pub start_date: Option<String>, pub end_date: Option<String>, pub note: Option<String>, pub source: String, pub id: String, pub full_name: String, pub received_date: String, pub expected_days: Option<f64>, pub reason: Option<String>, pub status: String, pub age_days: i64 }
#[derive(Deserialize)]
pub struct NewIntake { pub first_name: String, pub middle_name: Option<String>, pub last_name: String, pub employee_id: Option<String>, pub location_id: Option<String>, pub designation: Option<String>, pub leave_type_id: Option<String>, pub reason: Option<String>, pub expected_days: Option<f64>, pub received_via: String, #[serde(default)] pub start_date: Option<String>, #[serde(default)] pub end_date: Option<String>, #[serde(default)] pub message_key: Option<String> }
#[derive(Serialize)]
pub struct Application { pub id: String, pub reference: String, pub employee_name: String, pub leave_type: String, pub start_date: String, pub end_date: String, pub days_deducted: f64, pub status: String,
    /// Still on the everyday list: open, or finished in the last seven days and not cleared since.
    pub current: bool }
#[derive(Deserialize)]
pub struct NewApplication { pub employee_id: String, pub leave_type_id: String, pub start_date: String, pub end_date: String, pub reporting_date: String, pub days_deducted: f64 }
#[derive(Deserialize)]
pub struct ValidationRequest { pub employee_id: String, pub leave_type_id: String, pub start_date: String, pub end_date: String, pub reporting_date: String, #[serde(default)] pub exclude_application_id: Option<String> }
#[derive(Deserialize)]
pub struct BalanceAdjustment { pub employee_id: String, pub leave_type_id: String, pub amount: f64, pub reason: String }
#[derive(Serialize)]
pub struct ApplicationDetail { pub id: String, pub reference: String, pub employee_id: String, pub employee_name: String, pub leave_type_id: String, pub leave_type: String, pub start_date: String, pub end_date: String, pub reporting_date: String, pub days_deducted: f64, pub status: String, pub created_at: String }
#[derive(Deserialize)]
pub struct DecisionRequest { pub id: String, pub decision: String, pub reason: Option<String> }
#[derive(Serialize)]
pub struct LedgerEntry { pub id: String, pub date: String, pub leave_type: String, pub amount: f64, pub reason: String }
#[derive(Serialize)]
pub struct AbsenceRecord { pub id: String, pub reference: String, pub employee_name: String, pub start_date: String, pub end_date: String, pub reporting_date: String, pub status: String }
#[derive(Deserialize)]
pub struct ReturnConfirmation { pub application_id: String, pub return_status: String }
#[derive(Serialize)]
pub struct CalendarEvent { pub id: String, pub employee_name: String, pub leave_type: String, pub location_name: Option<String>, pub start_date: String, pub end_date: String, pub status: String, pub employee_id: String }
#[derive(Serialize)]
pub struct EmployeeProfile { pub id: String, pub employee_id: String, pub full_name: String, pub gender: Option<String>, pub terms_of_employment: Option<String>, pub location_name: Option<String>, pub department: Option<String>, pub designation: Option<String>, pub joining_date: Option<String>, pub status: String, pub email: Option<String>, pub phone: Option<String>, pub photo: Option<String>, pub extra: Option<String>, pub language: String, pub balances: Vec<LeaveBalance>, pub history: Vec<Application>, pub ledger: Vec<LedgerEntry> }
#[derive(Serialize)]
pub struct LeaveBalance { pub leave_type_id: String, pub leave_type_name: String, pub balance: f64 }
#[derive(Serialize)]
pub struct StatItem { pub label: String, pub count: f64 }
#[derive(Serialize)]
pub struct AdvancedStats { pub top_people: Vec<StatItem>, pub top_cities: Vec<StatItem>, pub monthly_trends: Vec<StatItem> }
#[derive(Serialize)]
pub struct DashboardSummary { pub pending_applications: i64, pub currently_on_leave: i64, pub pending_requests_list: Vec<Application>, pub audit_logs: Vec<AuditLog> }
#[derive(Deserialize)]
pub struct CancelRequest { pub id: String, pub reason: Option<String> }
#[derive(Deserialize)]
pub struct AmendRequest { pub id: String, pub start_date: String, pub end_date: String, pub reporting_date: String }
#[derive(Serialize)]
pub struct TimelineEntry { pub id: String, pub action: String, pub details: String, pub created_at: String }
#[derive(Serialize)]
pub struct AuditLog { pub id: String, pub action: String, pub entity: String, pub details: String, pub created_at: String }

#[derive(Serialize, Deserialize)]
pub struct SettingUpdate { pub key: String, pub value: String }

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ImportLeaveHistory {
    pub start_date: String,
    pub end_date: String,
    #[serde(default)]
    pub reporting_date: String,
    /// Leave type name; defaults to "Annual".
    #[serde(default)]
    pub leave_type: String,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct ImportEmployeeRow {
    pub full_name: String,
    #[serde(default)] pub employee_id: String,
    #[serde(default)] pub department: String,
    #[serde(default)] pub designation: String,
    #[serde(default)] pub location: String,
    #[serde(default)] pub gender: String,
    #[serde(default)] pub terms_of_employment: String,
    #[serde(default)] pub joining_date: String,
    #[serde(default)] pub email: String,
    #[serde(default)] pub opening_balance: f64,
    #[serde(default)] pub leave_history: Vec<ImportLeaveHistory>,
    #[serde(default)] pub phone: String,
    /// Columns Likizo has no field for, kept as they were in the file.
    #[serde(default)] pub extra: std::collections::BTreeMap<String, String>,
}

#[derive(Serialize)]
pub struct ImportSummary {
    pub imported: usize,
    pub skipped: usize,
    pub history_imported: usize,
    /// People already on file who only gained past leave records.
    pub updated: usize,
    pub skipped_details: Vec<String>,
}

// ---------------------------------------------------------------- helpers
fn collect<T>(rows: rusqlite::MappedRows<'_, impl FnMut(&rusqlite::Row<'_>) -> rusqlite::Result<T>>) -> Result<Vec<T>, String> {
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

fn new_id() -> String { uuid::Uuid::now_v7().to_string() }
fn now_ts() -> String { chrono::Utc::now().to_rfc3339() }

fn parse_ymd(s: &str) -> Option<NaiveDate> { NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok() }

fn fmt_days(d: f64) -> String {
    if (d - d.round()).abs() < f64::EPSILON { format!("{}", d as i64) } else { format!("{:.1}", d) }
}

pub fn load_holidays(conn: &Connection) -> Vec<NaiveDate> {
    load_holidays_for(conn, "")
}

/// National holidays plus those kept only in `location`.
pub fn load_holidays_for(conn: &Connection, location: &str) -> Vec<NaiveDate> {
    let Ok(mut stmt) = conn.prepare("SELECT date FROM holidays WHERE deleted_at IS NULL AND (COALESCE(location_scope, 'National') IN ('', 'National') OR lower(location_scope) = lower(?1))") else { return vec![] };
    let Ok(rows) = stmt.query_map(params![location.trim()], |r| r.get::<_, String>(0)) else { return vec![] };
    rows.filter_map(Result::ok).filter_map(|d| parse_ymd(&d)).collect()
}

/// The first day after `end_date` that is neither a weekend nor a holiday for that employee's location.
pub fn suggest_reporting_date(conn: &Connection, employee_id: &str, end_date: &str) -> Option<String> {
    let location: String = conn.query_row("SELECT l.name FROM employees e JOIN locations l ON e.location_id = l.id WHERE e.id = ?1", params![employee_id], |r| r.get(0)).unwrap_or_default();
    let holidays = load_holidays_for(conn, &location);
    let mut day = parse_ymd(end_date)?.succ_opt()?;
    while policy::is_weekend(day) || holidays.contains(&day) {
        day = day.succ_opt()?;
    }
    Some(day.format("%Y-%m-%d").to_string())
}

/// A temporary employee code that is guaranteed not to exist yet.
fn unique_tmp_code(conn: &Connection) -> String {
    loop {
        let code = format!("TMP-{:04}", rand::random::<u16>() % 10000);
        let taken: i64 = conn.query_row("SELECT COUNT(*) FROM employees WHERE employee_id = ?1", params![code], |r| r.get(0)).unwrap_or(0);
        if taken == 0 { return code; }
    }
}

fn audit(conn: &Connection, action: &str, entity: &str, entity_id: &str, details: &str, now: &str) -> Result<(), String> {
    conn.execute(
        "INSERT INTO audit_log (id, user_id, action, entity, entity_id, details, created_at, updated_at, device_id) VALUES (?1, COALESCE((SELECT user_id FROM session_actor), 'system'), ?2, ?3, ?4, ?5, ?6, ?6, 'local')",
        params![new_id(), action, entity, entity_id, details, now],
    ).map_err(|e| e.to_string())?;
    Ok(())
}

fn get_or_create_leave_type(conn: &Connection, name: &str, now: &str) -> Result<String, String> {
    let name = if name.trim().is_empty() { "Annual" } else { name.trim() };
    if let Ok(id) = conn.query_row("SELECT id FROM leave_types WHERE lower(name) = lower(?1) AND deleted_at IS NULL LIMIT 1", params![name], |r| r.get::<_, String>(0)) {
        return Ok(id);
    }
    let id = new_id();
    conn.execute("INSERT INTO leave_types (id, name, created_at, updated_at, device_id) VALUES (?1, ?2, ?3, ?3, 'local')", params![id, name, now]).map_err(|e| e.to_string())?;
    Ok(id)
}

/// (name, email, leave type, reference, start, end, reporting date, days, phone, language)
type LeaveNotice = (String, Option<String>, String, String, String, String, String, f64, Option<String>, String);

/// Renders the named template for an application and queues it for the employee.
/// An employee without an email address gets a visible "skipped" entry instead of a lost message.
fn queue_leave_email(conn: &Connection, template: &str, application_id: &str, reason: Option<&str>, days_override: Option<f64>) -> Result<(), String> {
    let (name, to, leave_type, reference, start, end, reporting, days, phone, code): LeaveNotice = conn.query_row(
        "SELECT e.full_name, e.email, lt.name, a.reference, COALESCE(a.start_date, ''), COALESCE(a.end_date, ''), COALESCE(a.reporting_date, ''), COALESCE(a.days_deducted, 0.0), e.phone, e.language
         FROM applications a JOIN employees e ON a.employee_id = e.id JOIN leave_types lt ON a.leave_type_id = lt.id WHERE a.id = ?1",
        params![application_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?, r.get(9)?)),
    ).map_err(|e| format!("Could not prepare the notification: {}", e))?;
    let vars: Vec<(&str, String)> = vec![
        ("employee_name", name), ("leave_type", crate::language::leave_type(&code, &leave_type)), ("reference", reference),
        ("start_date", crate::language::date(&code, &start)), ("end_date", crate::language::date(&code, &end)), ("reporting_date", crate::language::date(&code, &reporting)),
        ("days", fmt_days(days_override.unwrap_or(days))), ("decision_reason", reason.map(str::trim).filter(|r| !r.is_empty()).unwrap_or(crate::language::no_reason(&code)).to_string()),
    ];
    email::enqueue_template_in(conn, &code, template, to.as_deref(), &vars, Some(format!("{}:{}", template, application_id)))?;
    crate::messaging::queue_leave_sms(conn, template, application_id, phone.as_deref().unwrap_or(""), &vars, &format!("sms:{}:{}", template, application_id))?;
    Ok(())
}

pub fn set_employee_email(conn: &Connection, employee_id: &str, address: &str) -> Result<(), String> {
    let address = address.trim();
    if !address.is_empty() && !email::is_plausible_email(address) { return Err("That does not look like a valid email address.".into()); }
    let value: Option<&str> = if address.is_empty() { None } else { Some(address) };
    let changed = conn.execute("UPDATE employees SET email = ?1, updated_at = ?2 WHERE id = ?3 AND deleted_at IS NULL", params![value, now_ts(), employee_id]).map_err(|e| e.to_string())?;
    if changed == 0 { return Err("Employee not found".into()); }
    audit(conn, "UPDATE_EMPLOYEE_EMAIL", "employees", employee_id, if value.is_some() { "Email address updated" } else { "Email address removed" }, &now_ts())
}

// ------------------------------------------------------ Intake functions
pub fn get_intake_items(conn: &Connection) -> Result<Vec<IntakeItem>, String> {
    // Older items have no employee code, so fall back to the person's name.
    let mut stmt = conn.prepare(
        "SELECT i.id, COALESCE(i.first_name, '') || ' ' || COALESCE(i.middle_name, '') || ' ' || COALESCE(i.last_name, ''), i.received_date, i.expected_days, i.reason, i.status,
                CAST((julianday('now') - julianday(i.received_date)) AS INTEGER), i.leave_type_id, i.employee_id, i.start_date, i.end_date, i.note, COALESCE(i.received_via, '')
         FROM intake_items i WHERE i.status = 'Received' AND i.deleted_at IS NULL ORDER BY i.received_date ASC",
    ).map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], |row| {
        let full_name = row.get::<_, String>(1)?.split_whitespace().collect::<Vec<_>>().join(" ");
        let code: Option<String> = row.get(8)?;
        Ok((IntakeItem { id: row.get(0)?, full_name, received_date: row.get(2)?, expected_days: row.get(3)?, reason: row.get(4)?, status: row.get(5)?, age_days: row.get::<_, Option<i64>>(6)?.unwrap_or(0), leave_type_id: row.get(7)?, start_date: row.get(9)?, end_date: row.get(10)?, note: row.get(11)?, source: row.get(12)?, employee_pk: None }, code))
    }).map_err(|e| e.to_string())?;
    let mut items = Vec::new();
    for (mut item, code) in collect(rows)? {
        item.employee_pk = match code {
            Some(c) => conn.query_row("SELECT id FROM employees WHERE employee_id = ?1 AND deleted_at IS NULL", params![c], |r| r.get(0)).ok(),
            // a form sender we could not identify is never matched by name
            None if item.source == "Google Form" => None,
            None => conn.query_row("SELECT id FROM employees WHERE lower(full_name) = lower(?1) AND deleted_at IS NULL LIMIT 1", params![item.full_name], |r| r.get(0)).ok(),
        };
        items.push(item);
    }
    Ok(items)
}

pub fn log_intake(conn: &Connection, item: NewIntake) -> Result<(), String> {
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    let id = new_id();
    let now = now_ts();
    let middle = item.middle_name.as_deref().unwrap_or("").trim().to_string();
    let full_name = [item.first_name.trim(), middle.as_str(), item.last_name.trim()].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" ");
    if full_name.is_empty() { return Err("A name is required.".into()); }
    let given_code = item.employee_id.as_deref().and_then(opt);
    // the screen sends "" when a list is empty
    let location_id = item.location_id.as_deref().and_then(opt);
    let leave_type_id = item.leave_type_id.as_deref().and_then(opt);

    // Does this person already exist (by code, otherwise by name)?
    let known: Option<String> = match &given_code {
        Some(code) => tx.query_row("SELECT employee_id FROM employees WHERE employee_id = ?1", params![code], |r| r.get(0)).ok(),
        None => tx.query_row("SELECT employee_id FROM employees WHERE lower(full_name) = lower(?1) AND deleted_at IS NULL LIMIT 1", params![full_name], |r| r.get(0)).ok(),
    };

    let code = match known {
        Some(code) => code,
        None => {
            let new_emp_id = new_id();
            let code = given_code.unwrap_or_else(|| unique_tmp_code(&tx));
            tx.execute("INSERT INTO employees (id, employee_id, full_name, location_id, designation, status, created_at, updated_at, device_id) VALUES (?1, ?2, ?3, ?4, ?5, 'Pending', ?6, ?6, 'local')", params![new_emp_id, code, full_name, location_id, item.designation, now]).map_err(|e| format!("Failed: {}", e))?;
            let lt_id: String = match &leave_type_id {
                Some(v) => v.clone(),
                None => get_or_create_leave_type(&tx, "Annual", &now)?,
            };
            tx.execute("INSERT INTO ledger_entries (id, employee_id, leave_type_id, amount, reason, transaction_date, created_at, updated_at, device_id) VALUES (?1, ?2, ?3, 0.0, 'Opening Balance', ?4, ?4, ?4, 'local')", params![new_id(), new_emp_id, lt_id, now]).map_err(|e| format!("Failed: {}", e))?;
            crate::accrual::grant_entitlements(&tx, chrono::Local::now().date_naive())?;
            code
        }
    };

    let date = |d: &Option<String>| d.as_deref().and_then(parse_ymd).map(|d| d.to_string());
    let (start, end) = (date(&item.start_date), date(&item.end_date));
    tx.execute("INSERT INTO intake_items (id, first_name, middle_name, last_name, employee_id, location_id, designation, leave_type_id, reason, expected_days, received_via, received_date, status, start_date, end_date, created_at, updated_at, device_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, 'Received', ?13, ?14, ?12, ?12, 'local')", params![id, item.first_name, item.middle_name, item.last_name, code, location_id, item.designation, leave_type_id, item.reason, item.expected_days, item.received_via, now, start, end]).map_err(|e| e.to_string())?;
    if let Some(key) = item.message_key.as_deref().and_then(opt) {
        crate::intake::link_mail(&tx, &key, &id, &code)?;
    }
    tx.commit().map_err(|e| e.to_string())
}

/// Removes an item from the inbox without registering leave (duplicate, withdrawn, already handled).
pub fn dismiss_intake(conn: &mut Connection, id: &str) -> Result<(), String> {
    let now = now_ts();
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let changed = tx.execute("UPDATE intake_items SET status = 'Dismissed', updated_at = ?1 WHERE id = ?2 AND status = 'Received'", params![now, id]).map_err(|e| e.to_string())?;
    if changed == 0 { return Err("This item is no longer in the inbox.".into()); }
    audit(&tx, "DISMISS_INTAKE", "intake_items", id, "Removed from the intake inbox", &now)?;
    tx.commit().map_err(|e| e.to_string())
}

// ------------------------------------------------------ Balance adjusts
pub fn adjust_balance(conn: &Connection, adj: BalanceAdjustment) -> Result<(), String> {
    if adj.reason.trim().is_empty() { return Err("A reason is required for balance adjustments.".into()); }
    let now = now_ts();
    conn.execute("INSERT INTO ledger_entries (id, employee_id, leave_type_id, amount, reason, transaction_date, created_at, updated_at, device_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6, ?6, 'local')", params![new_id(), adj.employee_id, adj.leave_type_id, adj.amount, adj.reason.trim(), now]).map_err(|e| e.to_string())?;
    audit(conn, "ADJUST_BALANCE", "ledger_entries", &adj.employee_id, &format!("Balance adjusted by {} day(s): {}", fmt_days(adj.amount), adj.reason.trim()), &now)?;
    Ok(())
}

// --------------------------------------------------------- Applications
/// How long finished work stays on the everyday lists.
const KEEP_DAYS: i64 = 7;

/// The time before which finished entries have dropped off a list: a week ago, or when it was last cleared.
fn list_cutoff(conn: &Connection, list: &str) -> String {
    let week = (chrono::Utc::now() - chrono::Duration::days(KEEP_DAYS)).to_rfc3339();
    let cleared: String = conn.query_row("SELECT value FROM settings WHERE key = ?1 AND deleted_at IS NULL", params![format!("{list}_cleared_at")], |r| r.get(0)).unwrap_or_default();
    week.max(cleared)
}

/// Tidies a list from the screen. Nothing is deleted.
pub fn clear_list(conn: &Connection, list: &str) -> Result<(), String> {
    let what = match list {
        "applications" => "Cleared finished applications from the list",
        "audit" => "Cleared the audit list",
        _ => return Err("That list cannot be cleared.".into()),
    };
    let now = now_ts();
    audit(conn, "LIST_CLEARED", "settings", list, what, &now)?;
    conn.execute("INSERT INTO settings (key, value, created_at, updated_at, device_id) VALUES (?1, ?2, ?2, ?2, 'local') ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at, deleted_at = NULL",
        params![format!("{list}_cleared_at"), now]).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn get_applications(conn: &Connection) -> Result<Vec<Application>, String> {
    let cutoff = list_cutoff(conn, "applications");
    let mut stmt = conn.prepare("SELECT a.id, a.reference, e.full_name, lt.name, COALESCE(a.start_date, ''), COALESCE(a.end_date, ''), COALESCE(a.days_deducted, 0.0), a.status, (a.status IN ('Registered', 'Approved', 'Absent') OR a.updated_at > ?1) FROM applications a JOIN employees e ON a.employee_id = e.id JOIN leave_types lt ON a.leave_type_id = lt.id WHERE a.deleted_at IS NULL ORDER BY a.created_at DESC").map_err(|e| e.to_string())?;
    let rows = stmt.query_map(params![cutoff], |row| Ok(Application { id: row.get(0)?, reference: row.get(1)?, employee_name: row.get(2)?, leave_type: row.get(3)?, start_date: row.get(4)?, end_date: row.get(5)?, days_deducted: row.get(6)?, status: row.get(7)?, current: row.get(8)? })).map_err(|e| e.to_string())?;
    collect(rows)
}

pub fn get_application_detail(conn: &Connection, id: &str) -> Result<ApplicationDetail, String> {
    let mut stmt = conn.prepare("SELECT a.id, a.reference, a.employee_id, e.full_name, a.leave_type_id, lt.name, COALESCE(a.start_date, ''), COALESCE(a.end_date, ''), COALESCE(a.reporting_date, ''), COALESCE(a.days_deducted, 0.0), a.status, a.created_at FROM applications a JOIN employees e ON a.employee_id = e.id JOIN leave_types lt ON a.leave_type_id = lt.id WHERE a.id = ?1").map_err(|e| e.to_string())?;
    stmt.query_row(params![id], |row| Ok(ApplicationDetail { id: row.get(0)?, reference: row.get(1)?, employee_id: row.get(2)?, employee_name: row.get(3)?, leave_type_id: row.get(4)?, leave_type: row.get(5)?, start_date: row.get(6)?, end_date: row.get(7)?, reporting_date: row.get(8)?, days_deducted: row.get(9)?, status: row.get(10)?, created_at: row.get(11)? })).map_err(|e| format!("Application not found: {}", e))
}

fn fail(message: impl Into<String>) -> ValidationResult { ValidationResult { status: "fail".into(), message: message.into() } }
fn pass(message: impl Into<String>) -> ValidationResult { ValidationResult { status: "pass".into(), message: message.into() } }
fn warn(message: impl Into<String>) -> ValidationResult { ValidationResult { status: "warn".into(), message: message.into() } }

/// Live validation used by the registration form AND re-run server-side on save.
/// No yearly figure and no days ever added by hand: nothing to run out of.
fn unlimited(conn: &Connection, employee_id: &str, leave_type_id: &str) -> bool {
    conn.query_row(
        "SELECT COALESCE(t.entitlement, 0) <= 0 AND NOT EXISTS (SELECT 1 FROM ledger_entries l WHERE l.employee_id = ?1 AND l.leave_type_id = t.id AND l.amount > 0 AND l.deleted_at IS NULL AND l.reason NOT LIKE 'Leave %')
                AND lower(t.name) NOT LIKE 'annual%' FROM leave_types t WHERE t.id = ?2",
        params![employee_id, leave_type_id], |r| r.get(0),
    ).unwrap_or(false)
}

pub fn validate_application(conn: &Connection, req: ValidationRequest) -> Result<ApplicationPreview, String> {
    let mut checks: Vec<ValidationResult> = Vec::new();

    let (Some(start), Some(end), Some(reporting)) = (parse_ymd(&req.start_date), parse_ymd(&req.end_date), parse_ymd(&req.reporting_date)) else {
        checks.push(fail("Enter valid start, end and reporting dates"));
        return Ok(ApplicationPreview { days_deducted: 0.0, checks });
    };

    // 1. Date order
    let order_ok = end >= start;
    checks.push(if order_ok { pass("End date is on or after start date") } else { fail("End date must be on or after the start date") });
    let reporting_ok = reporting > end;
    checks.push(if reporting_ok { pass("Reporting date is after the leave ends") } else { fail("Reporting date must be AFTER the leave end date") });

    // 2. Deductible working days (weekends + public holidays excluded)
    let location: String = conn.query_row("SELECT l.name FROM employees e JOIN locations l ON e.location_id = l.id WHERE e.id = ?1", params![req.employee_id], |r| r.get(0)).unwrap_or_default();
    let holidays = load_holidays_for(conn, &location);
    let days_deducted = if order_ok { policy::calculate_deductible_days(start, end, &holidays) } else { 0.0 };
    if order_ok {
        let skipped_holidays = policy::count_weekday_holidays(start, end, &holidays);
        if days_deducted <= 0.0 {
            checks.push(fail("These dates contain no working days (weekends and public holidays are excluded)"));
        } else if skipped_holidays > 0 {
            checks.push(pass(format!("{} deductible working day(s) — weekends and {} public holiday(s) excluded", fmt_days(days_deducted), skipped_holidays)));
        } else {
            checks.push(pass(format!("{} deductible working day(s) — weekends excluded", fmt_days(days_deducted))));
        }
    }
    if reporting_ok && (policy::is_weekend(reporting) || holidays.contains(&reporting)) {
        checks.push(warn("Reporting date falls on a weekend or public holiday"));
    }

    // 3. Balance (ledger balance minus days already pending approval)
    let leave_type_name: String = conn.query_row("SELECT name FROM leave_types WHERE id = ?1", params![req.leave_type_id], |r| r.get(0)).unwrap_or_default();
    if leave_type_name.is_empty() {
        checks.push(fail("Select a valid leave type"));
    } else if leave_type_name.to_lowercase().contains("unpaid") {
        checks.push(pass("Unpaid leave — no balance required"));
    } else if unlimited(conn, &req.employee_id, &req.leave_type_id) {
        checks.push(pass("This leave type has no set number of days"));
    } else {
        let own = req.exclude_application_id.clone().unwrap_or_default();
        let balance: f64 = conn.query_row("SELECT COALESCE(SUM(amount), 0.0) FROM ledger_entries WHERE employee_id = ?1 AND leave_type_id = ?2 AND deleted_at IS NULL", params![req.employee_id, req.leave_type_id], |r| r.get(0)).unwrap_or(0.0);
        let pending: f64 = conn.query_row("SELECT COALESCE(SUM(days_deducted), 0.0) FROM applications WHERE employee_id = ?1 AND leave_type_id = ?2 AND status = 'Registered' AND deleted_at IS NULL AND id != ?3", params![req.employee_id, req.leave_type_id, own], |r| r.get(0)).unwrap_or(0.0);
        // when amending an approved request its days are already deducted, so they are available again
        let already_deducted: f64 = conn.query_row("SELECT COALESCE(SUM(days_deducted), 0.0) FROM applications WHERE id = ?1 AND status = 'Approved'", params![own], |r| r.get(0)).unwrap_or(0.0);
        let available = balance + already_deducted - pending;
        let pending_note = if pending > 0.0 { format!(", {} already pending", fmt_days(pending)) } else { String::new() };
        if days_deducted <= available {
            checks.push(pass(format!("Sufficient balance (available {}{})", fmt_days(available), pending_note)));
        } else {
            checks.push(fail(format!("Insufficient balance (available {}{}, requested {})", fmt_days(available), pending_note, fmt_days(days_deducted))));
        }
    }

    // 4. Overlap with any live leave of the same employee
    if order_ok {
        let overlaps: i64 = conn.query_row(
            "SELECT COUNT(*) FROM applications WHERE employee_id = ?1 AND deleted_at IS NULL AND status NOT IN ('Rejected', 'Cancelled', 'Draft') AND start_date <= ?2 AND end_date >= ?3 AND id != ?4",
            params![req.employee_id, req.end_date, req.start_date, req.exclude_application_id.clone().unwrap_or_default()], |r| r.get(0)).unwrap_or(0);
        checks.push(if overlaps == 0 { pass("No overlapping leave detected") } else { fail("Overlaps with existing leave for this employee") });
    }

    // 5. Policy rules (only when a rule is configured for the leave type)
    if let Ok((notice, max_days)) = conn.query_row("SELECT notice_days, max_consecutive_days FROM policy_rules WHERE leave_type_id = ?1 AND deleted_at IS NULL LIMIT 1", params![req.leave_type_id], |r| Ok((r.get::<_, Option<i64>>(0)?, r.get::<_, Option<i64>>(1)?))) {
        if let Some(n) = notice.filter(|n| *n > 0) {
            let lead = (start - chrono::Local::now().date_naive()).num_days();
            if lead < n { checks.push(warn(format!("Policy asks for {} day(s) notice; this starts in {}", n, lead.max(0)))); }
        }
        if let (Some(m), true) = (max_days.filter(|m| *m > 0), order_ok) {
            let span = (end - start).num_days() + 1;
            if span > m { checks.push(fail(format!("Exceeds the maximum of {} consecutive days for this leave type", m))); }
        }
    }

    Ok(ApplicationPreview { days_deducted, checks })
}

pub fn register_application(conn: &mut Connection, app: NewApplication) -> Result<String, String> {
    register_application_from(conn, app, None)
}

/// Registers leave and, when it came from the inbox, closes that intake item in the same transaction.
pub fn register_application_from(conn: &mut Connection, app: NewApplication, intake_id: Option<&str>) -> Result<String, String> {
    let now = now_ts();
    let tx = conn.transaction().map_err(|e| e.to_string())?;

    // Never trust the browser: re-validate and take the day count from the server.
    let preview = validate_application(&tx, ValidationRequest { employee_id: app.employee_id.clone(), leave_type_id: app.leave_type_id.clone(), start_date: app.start_date.clone(), end_date: app.end_date.clone(), reporting_date: app.reporting_date.clone(), exclude_application_id: None })?;
    let failures: Vec<&str> = preview.checks.iter().filter(|c| c.status == "fail").map(|c| c.message.as_str()).collect();
    if !failures.is_empty() { return Err(failures.join("; ")); }
    let days = preview.days_deducted;

    let year = chrono::Local::now().format("%Y").to_string();
    let prefix = format!("LV-{}-", year);
    let last: i64 = tx.query_row("SELECT COALESCE(MAX(CAST(substr(reference, ?2) AS INTEGER)), 0) FROM applications WHERE reference LIKE ?1", params![format!("{}%", prefix), (prefix.len() + 1) as i64], |r| r.get(0)).unwrap_or(0);
    let reference = format!("{}{:06}", prefix, last + 1);
    let id = new_id();

    tx.execute("INSERT INTO applications (id, reference, employee_id, leave_type_id, start_date, end_date, reporting_date, days_deducted, status, created_at, updated_at, device_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'Registered', ?9, ?9, 'local')", params![id, reference, app.employee_id, app.leave_type_id, app.start_date, app.end_date, app.reporting_date, days, now]).map_err(|e| format!("Failed: {}", e))?;
    // someone first seen through Intake becomes a full employee once leave is registered for them
    tx.execute("UPDATE employees SET status = 'Active', updated_at = ?1 WHERE id = ?2 AND status = 'Pending'", params![now, app.employee_id]).map_err(|e| e.to_string())?;
    crate::intake::close_for_application(&tx, &id, intake_id)?;
    queue_leave_email(&tx, "Receipt Acknowledgment", &id, None, None)?;
    audit(&tx, "REGISTER_APPLICATION", "applications", &id, &format!("Registered leave {}", reference), &now)?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(reference)
}

pub fn process_decision(conn: &mut Connection, req: DecisionRequest) -> Result<(), String> {
    if req.decision != "Approved" && req.decision != "Rejected" { return Err("Invalid decision".into()); }
    let now = now_ts();
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let (emp_id, lt_id, days, reference): (String, String, f64, String) = tx.query_row("SELECT employee_id, leave_type_id, days_deducted, reference FROM applications WHERE id = ?1 AND status = 'Registered'", params![req.id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))).map_err(|_| "Application not found or already processed")?;
    tx.execute("UPDATE applications SET status = ?1, updated_at = ?2 WHERE id = ?3", params![req.decision, now, req.id]).map_err(|e| e.to_string())?;
    if req.decision == "Approved" {
        tx.execute("INSERT INTO ledger_entries (id, employee_id, leave_type_id, amount, reason, transaction_date, created_at, updated_at, device_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6, ?6, 'local')", params![new_id(), emp_id, lt_id, -days, format!("Leave Granted - {}", reference), now]).map_err(|e| e.to_string())?;
    }
    let template = if req.decision == "Approved" { "Leave Approved" } else { "Leave Rejected" };
    queue_leave_email(&tx, template, &req.id, req.reason.as_deref(), None)?;
    audit(&tx, &format!("DECISION_{}", req.decision), "applications", &req.id, &format!("Decision: {} ({})", req.decision, reference), &now)?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

/// Days actually taken off the balance for one request. Imported history has none: the
/// imported opening balance already reflected it.
fn net_deducted(conn: &Connection, employee_id: &str, reference: &str) -> Result<f64, String> {
    conn.query_row(
        "SELECT COALESCE(-SUM(amount), 0.0) FROM ledger_entries WHERE employee_id = ?1 AND deleted_at IS NULL AND (reason = 'Leave Granted - ' || ?2 OR reason LIKE 'Leave Amended - ' || ?2 || ' (%')",
        params![employee_id, reference], |r| r.get::<_, f64>(0),
    ).map(|d| d.max(0.0)).map_err(|e| e.to_string())
}

/// Cancels pending or approved leave. Approved leave gives its days back to the balance.
pub fn cancel_application(conn: &mut Connection, req: CancelRequest) -> Result<(), String> {
    let now = now_ts();
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let (status, emp, lt, reference): (String, String, String, String) = tx
        .query_row("SELECT status, employee_id, leave_type_id, reference FROM applications WHERE id = ?1 AND deleted_at IS NULL", params![req.id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .map_err(|_| "Application not found".to_string())?;
    if status != "Registered" && status != "Approved" {
        return Err(format!("Only pending or approved leave can be cancelled (this one is {}).", status));
    }
    tx.execute("UPDATE applications SET status = 'Cancelled', updated_at = ?1 WHERE id = ?2", params![now, req.id]).map_err(|e| e.to_string())?;
    let owed = if status == "Approved" { net_deducted(&tx, &emp, &reference)? } else { 0.0 };
    let returned = if owed > 0.0 {
        tx.execute("INSERT INTO ledger_entries (id, employee_id, leave_type_id, amount, reason, transaction_date, created_at, updated_at, device_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6, ?6, 'local')", params![new_id(), emp, lt, owed, format!("Leave Cancelled - {}", reference), now]).map_err(|e| e.to_string())?;
        owed
    } else { 0.0 };
    let reason = req.reason.as_deref().map(str::trim).filter(|r| !r.is_empty());
    let details = match reason { Some(r) => format!("Cancelled {} ({} day(s) returned): {}", reference, fmt_days(returned), r), None => format!("Cancelled {} ({} day(s) returned)", reference, fmt_days(returned)) };
    audit(&tx, "CANCEL_APPLICATION", "applications", &req.id, &details, &now)?;
    queue_leave_email(&tx, "Leave Cancelled", &req.id, reason, Some(returned))?;
    tx.commit().map_err(|e| e.to_string())
}

/// Changes the dates of pending or approved leave. For approved leave the balance is corrected by the difference.
pub fn amend_application(conn: &mut Connection, req: AmendRequest) -> Result<(), String> {
    let now = now_ts();
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let (status, emp, lt, old_days, reference, old_start, old_end, old_rep): (String, String, String, f64, String, String, String, String) = tx
        .query_row("SELECT status, employee_id, leave_type_id, COALESCE(days_deducted, 0.0), reference, COALESCE(start_date, ''), COALESCE(end_date, ''), COALESCE(reporting_date, '') FROM applications WHERE id = ?1 AND deleted_at IS NULL", params![req.id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?)))
        .map_err(|_| "Application not found".to_string())?;
    if status != "Registered" && status != "Approved" {
        return Err(format!("Only pending or approved leave can be changed (this one is {}).", status));
    }
    if old_start == req.start_date && old_end == req.end_date && old_rep == req.reporting_date { return Err("The dates are the same as before, so there is nothing to change.".into()); }

    let preview = validate_application(&tx, ValidationRequest { employee_id: emp.clone(), leave_type_id: lt.clone(), start_date: req.start_date.clone(), end_date: req.end_date.clone(), reporting_date: req.reporting_date.clone(), exclude_application_id: Some(req.id.clone()) })?;
    let failures: Vec<&str> = preview.checks.iter().filter(|c| c.status == "fail").map(|c| c.message.as_str()).collect();
    if !failures.is_empty() { return Err(failures.join("; ")); }
    let new_days = preview.days_deducted;

    tx.execute("UPDATE applications SET start_date = ?1, end_date = ?2, reporting_date = ?3, days_deducted = ?4, updated_at = ?5 WHERE id = ?6", params![req.start_date, req.end_date, req.reporting_date, new_days, now, req.id]).map_err(|e| e.to_string())?;
    let mut delta = old_days - new_days;
    if status == "Approved" && delta > 0.0 {
        delta = delta.min(net_deducted(&tx, &emp, &reference)?);
    }
    if status == "Approved" && delta.abs() > f64::EPSILON {
        tx.execute("INSERT INTO ledger_entries (id, employee_id, leave_type_id, amount, reason, transaction_date, created_at, updated_at, device_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6, ?6, 'local')", params![new_id(), emp, lt, delta, format!("Leave Amended - {} ({} to {} days)", reference, fmt_days(old_days), fmt_days(new_days)), now]).map_err(|e| e.to_string())?;
    }
    audit(&tx, "AMEND_APPLICATION", "applications", &req.id, &format!("Amended {}: {} to {} became {} to {} ({} to {} days)", reference, old_start, old_end, req.start_date, req.end_date, fmt_days(old_days), fmt_days(new_days)), &now)?;
    tx.commit().map_err(|e| e.to_string())
}

pub fn get_application_timeline(conn: &Connection, id: &str) -> Result<Vec<TimelineEntry>, String> {
    let mut stmt = conn.prepare("SELECT id, action, COALESCE(details, ''), created_at FROM audit_log WHERE entity = 'applications' AND entity_id = ?1 ORDER BY created_at ASC").map_err(|e| e.to_string())?;
    let rows = stmt.query_map(params![id], |r| Ok(TimelineEntry { id: r.get(0)?, action: r.get(1)?, details: r.get(2)?, created_at: r.get(3)? })).map_err(|e| e.to_string())?;
    collect(rows)
}

pub fn get_ledger(conn: &Connection, employee_id: &str) -> Result<Vec<LedgerEntry>, String> {
    let mut stmt = conn.prepare("SELECT l.id, l.transaction_date, lt.name, l.amount, l.reason FROM ledger_entries l JOIN leave_types lt ON l.leave_type_id = lt.id WHERE l.employee_id = ?1 AND l.deleted_at IS NULL ORDER BY l.transaction_date DESC, l.created_at DESC").map_err(|e| e.to_string())?;
    let rows = stmt.query_map(params![employee_id], |row| Ok(LedgerEntry { id: row.get(0)?, date: row.get(1)?, leave_type: row.get(2)?, amount: row.get(3)?, reason: row.get(4)? })).map_err(|e| e.to_string())?;
    collect(rows)
}

pub fn get_absences(conn: &Connection) -> Result<Vec<AbsenceRecord>, String> {
    let mut stmt = conn.prepare("SELECT a.id, a.reference, e.full_name, a.start_date, a.end_date, a.reporting_date, a.status FROM applications a JOIN employees e ON a.employee_id = e.id WHERE a.deleted_at IS NULL AND ((a.status = 'Approved' AND date('now') >= a.start_date) OR a.status = 'Absent') ORDER BY a.reporting_date ASC").map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], |row| Ok(AbsenceRecord { id: row.get(0)?, reference: row.get(1)?, employee_name: row.get(2)?, start_date: row.get(3)?, end_date: row.get(4)?, reporting_date: row.get(5)?, status: row.get(6)? })).map_err(|e| e.to_string())?;
    collect(rows)
}

pub fn confirm_return(conn: &mut Connection, req: ReturnConfirmation) -> Result<(), String> {
    let now = now_ts();
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let new_status = match req.return_status.as_str() {
        "on_time" => "Returned", "late" => "Returned (Late)", "not_returned" => "Absent", _ => return Err("Invalid return status".into()),
    };
    // Approved leave can be closed out; someone already marked Absent can still be resolved when they turn up.
    let changed = tx.execute(
        "UPDATE applications SET status = ?1, updated_at = ?2 WHERE id = ?3 AND status IN ('Approved', 'Absent') AND status != ?1 AND deleted_at IS NULL",
        params![new_status, now, req.application_id],
    ).map_err(|e| format!("Failed: {}", e))?;
    if changed == 0 { return Err("This record is not waiting for a return confirmation (it may already be up to date).".into()); }
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    audit(&tx, "CONFIRM_RETURN", "applications", &req.application_id, &format!("Marked as {} on {}", new_status, today), &now)?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

pub fn get_calendar_events(conn: &Connection, start_date: &str, end_date: &str) -> Result<Vec<CalendarEvent>, String> {
    let mut stmt = conn.prepare("SELECT a.id, e.full_name, lt.name, l.name, a.start_date, a.end_date, a.status, e.id FROM applications a JOIN employees e ON a.employee_id = e.id JOIN leave_types lt ON a.leave_type_id = lt.id LEFT JOIN locations l ON e.location_id = l.id WHERE a.start_date <= ?1 AND a.end_date >= ?2 AND a.deleted_at IS NULL AND a.status NOT IN ('Rejected', 'Cancelled', 'Draft')").map_err(|e| e.to_string())?;
    let rows = stmt.query_map(params![end_date, start_date], |row| Ok(CalendarEvent { id: row.get(0)?, employee_name: row.get(1)?, leave_type: row.get(2)?, location_name: row.get(3)?, start_date: row.get(4)?, end_date: row.get(5)?, status: row.get(6)?, employee_id: row.get(7)? })).map_err(|e| e.to_string())?;
    collect(rows)
}

/// Profile = employee row + per-type balances + full leave history (applications) + ledger entries.
pub fn get_employee_profile(conn: &Connection, id: &str) -> Result<EmployeeProfile, String> {
    let mut stmt = conn.prepare("SELECT e.id, e.employee_id, e.full_name, e.gender, e.terms_of_employment, l.name, e.department, e.designation, e.joining_date, e.status, e.email, e.phone, e.photo, e.extra, e.language FROM employees e LEFT JOIN locations l ON e.location_id = l.id WHERE e.id = ?1 AND e.deleted_at IS NULL").map_err(|e| e.to_string())?;
    let profile = stmt.query_row(params![id], |row| Ok(EmployeeProfile { id: row.get(0)?, employee_id: row.get(1)?, full_name: row.get(2)?, gender: row.get(3)?, terms_of_employment: row.get(4)?, location_name: row.get(5)?, department: row.get(6)?, designation: row.get(7)?, joining_date: row.get(8)?, status: row.get(9)?, email: row.get(10)?, phone: row.get(11)?, photo: row.get(12)?, extra: row.get(13)?, language: row.get(14)?, balances: vec![], history: vec![], ledger: vec![] })).map_err(|_| "Employee not found".to_string())?;

    let mut b_stmt = conn.prepare("SELECT lt.id, lt.name, COALESCE(SUM(le.amount), 0.0) FROM leave_types lt LEFT JOIN ledger_entries le ON le.leave_type_id = lt.id AND le.employee_id = ?1 AND le.deleted_at IS NULL WHERE lt.deleted_at IS NULL GROUP BY lt.id, lt.name ORDER BY lt.name").map_err(|e| e.to_string())?;
    let b_rows = b_stmt.query_map(params![id], |row| Ok(LeaveBalance { leave_type_id: row.get(0)?, leave_type_name: row.get(1)?, balance: row.get(2)? })).map_err(|e| e.to_string())?;
    let balances = collect(b_rows)?;

    let mut h_stmt = conn.prepare("SELECT a.id, a.reference, e.full_name, lt.name, COALESCE(a.start_date, ''), COALESCE(a.end_date, ''), COALESCE(a.days_deducted, 0.0), a.status FROM applications a JOIN employees e ON a.employee_id = e.id JOIN leave_types lt ON a.leave_type_id = lt.id WHERE a.employee_id = ?1 AND a.deleted_at IS NULL ORDER BY a.start_date DESC, a.created_at DESC").map_err(|e| e.to_string())?;
    let h_rows = h_stmt.query_map(params![id], |row| Ok(Application { id: row.get(0)?, reference: row.get(1)?, employee_name: row.get(2)?, leave_type: row.get(3)?, start_date: row.get(4)?, end_date: row.get(5)?, days_deducted: row.get(6)?, status: row.get(7)?, current: true })).map_err(|e| e.to_string())?;
    let history = collect(h_rows)?;

    let ledger = get_ledger(conn, id)?;
    Ok(EmployeeProfile { balances, history, ledger, ..profile })
}

pub fn get_advanced_stats(conn: &Connection) -> Result<AdvancedStats, String> {
    let counted = "a.status IN ('Approved', 'Returned', 'Returned (Late)', 'Absent') AND a.deleted_at IS NULL";
    let mut stmt1 = conn.prepare(&format!("SELECT e.full_name, SUM(a.days_deducted) as total FROM applications a JOIN employees e ON a.employee_id = e.id WHERE {counted} GROUP BY e.id ORDER BY total DESC LIMIT 5")).map_err(|e| e.to_string())?;
    let rows1 = stmt1.query_map([], |row| Ok(StatItem { label: row.get(0)?, count: row.get(1)? })).map_err(|e| e.to_string())?;
    let top_people = collect(rows1)?;
    let mut stmt2 = conn.prepare(&format!("SELECT l.name, SUM(a.days_deducted) as total FROM applications a JOIN employees e ON a.employee_id = e.id JOIN locations l ON e.location_id = l.id WHERE {counted} GROUP BY l.id ORDER BY total DESC LIMIT 5")).map_err(|e| e.to_string())?;
    let rows2 = stmt2.query_map([], |row| Ok(StatItem { label: row.get(0)?, count: row.get(1)? })).map_err(|e| e.to_string())?;
    let top_cities = collect(rows2)?;
    let mut stmt3 = conn.prepare(&format!("SELECT substr(a.start_date, 1, 7) as month, SUM(a.days_deducted) as total FROM applications a WHERE {counted} GROUP BY month ORDER BY month DESC LIMIT 6")).map_err(|e| e.to_string())?;
    let rows3 = stmt3.query_map([], |row| Ok(StatItem { label: row.get(0)?, count: row.get(1)? })).map_err(|e| e.to_string())?;
    let monthly_trends = collect(rows3)?;
    Ok(AdvancedStats { top_people, top_cities, monthly_trends })
}

pub fn get_dashboard_summary(conn: &Connection) -> Result<DashboardSummary, String> {
    let pending: i64 = conn.query_row("SELECT COUNT(*) FROM applications WHERE status = 'Registered' AND deleted_at IS NULL", [], |r| r.get(0)).unwrap_or(0);
    let on_leave: i64 = conn.query_row("SELECT COUNT(*) FROM applications WHERE status = 'Approved' AND deleted_at IS NULL AND date('now') BETWEEN start_date AND end_date", [], |r| r.get(0)).unwrap_or(0);
    let mut stmt = conn.prepare("SELECT a.id, a.reference, e.full_name, lt.name, COALESCE(a.start_date, ''), COALESCE(a.end_date, ''), COALESCE(a.days_deducted, 0.0), a.status FROM applications a JOIN employees e ON a.employee_id = e.id JOIN leave_types lt ON a.leave_type_id = lt.id WHERE a.status = 'Registered' AND a.deleted_at IS NULL ORDER BY a.created_at ASC LIMIT 5").map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], |row| Ok(Application { id: row.get(0)?, reference: row.get(1)?, employee_name: row.get(2)?, leave_type: row.get(3)?, start_date: row.get(4)?, end_date: row.get(5)?, days_deducted: row.get(6)?, status: row.get(7)?, current: true })).map_err(|e| e.to_string())?;
    let pending_requests_list = collect(rows)?;
    let audit_logs = get_audit_logs_limited(conn, 5)?;
    Ok(DashboardSummary { pending_applications: pending, currently_on_leave: on_leave, pending_requests_list, audit_logs })
}

fn get_audit_logs_limited(conn: &Connection, limit: i64) -> Result<Vec<AuditLog>, String> {
    let mut stmt = conn.prepare("SELECT id, action, COALESCE(entity, ''), COALESCE(details, ''), created_at FROM audit_log ORDER BY created_at DESC LIMIT ?1").map_err(|e| e.to_string())?;
    let rows = stmt.query_map(params![limit], |row| Ok(AuditLog { id: row.get(0)?, action: row.get(1)?, entity: row.get(2)?, details: row.get(3)?, created_at: row.get(4)? })).map_err(|e| e.to_string())?;
    collect(rows)
}

/// The last week's entries since any clearing, or with `all` the whole record.
pub fn get_audit_logs(conn: &Connection, all: bool) -> Result<Vec<AuditLog>, String> {
    let since = if all { String::new() } else { list_cutoff(conn, "audit") };
    let mut stmt = conn.prepare("SELECT id, action, COALESCE(entity, ''), COALESCE(details, ''), created_at FROM audit_log WHERE created_at >= ?1 ORDER BY created_at DESC, id DESC").map_err(|e| e.to_string())?;
    let rows = stmt.query_map(params![since], |row| Ok(AuditLog { id: row.get(0)?, action: row.get(1)?, entity: row.get(2)?, details: row.get(3)?, created_at: row.get(4)? })).map_err(|e| e.to_string())?;
    collect(rows)
}

// ------------------------------------------------------ Settings & Import
const MASK: &str = "********";

/// What the Settings screen may change. Everything else (accrual switches, backup date, ...) is owned by the app.
const EDITABLE_SETTINGS: [&str; 20] = [
    "org_licence", "org_logo",
    "org_name", "org_address", "org_email", "org_phone", "report_email", "working_hours",
    "default_annual", "default_sick", "default_maternity",
    "smtp_host", "smtp_port", "smtp_encryption", "smtp_user", "smtp_pass", "smtp_from_name", "smtp_from_email",
    "email_signature", "sms_signature",
];

const SECRET_SETTINGS: [&str; 14] = ["approval_secret", "approval_requests", "drive_key", "drive_slots", "drive_refresh_token", "phone_link", "phone_pending", "phone_done", "wesend_token", "njiwa_token", "swala_token", "auto_backup_passphrase", "google_client_secret", "google_refresh_token"];

pub fn get_settings(conn: &Connection) -> Result<Vec<SettingUpdate>, String> {
    let mut stmt = conn.prepare("SELECT key, value FROM settings WHERE deleted_at IS NULL").map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], |row| Ok(SettingUpdate { key: row.get(0)?, value: row.get(1)? })).map_err(|e| e.to_string())?;
    let mut all = collect(rows)?;
    // tokens and secrets stay in the backend
    all.retain(|s| !SECRET_SETTINGS.contains(&s.key.as_str()));
    // the SMTP password never travels to the UI
    for s in all.iter_mut() { if s.key == "smtp_pass" && !s.value.is_empty() { s.value = MASK.to_string(); } }
    Ok(all)
}

pub fn save_settings(conn: &mut Connection, settings: Vec<SettingUpdate>) -> Result<(), String> {
    for s in &settings {
        if s.key.trim().is_empty() { return Err("Setting names cannot be empty.".into()); }
        if s.key == "org_logo" && !s.value.is_empty() {
            if !(s.value.starts_with("data:image/png;base64,") || s.value.starts_with("data:image/jpeg;base64,")) { return Err("The logo must be a PNG or JPEG picture.".into()); }
            if s.value.len() > 400_000 { return Err("The logo is too large. Use a smaller picture.".into()); }
        }
        if s.key.starts_with("auto_backup") { return Err("Change daily backups under Settings, Backup.".into()); }
        if s.key == "smtp_port" && !s.value.trim().is_empty() && s.value.trim().parse::<u16>().map(|p| p == 0).unwrap_or(true) {
            return Err("SMTP port must be a number between 1 and 65535.".into());
        }
        if s.key.starts_with("default_") && s.value.trim().parse::<f64>().map(|n| n < 0.0).unwrap_or(true) {
            return Err(format!("{} must be a non-negative number.", s.key.trim_start_matches("default_")));
        }
    }
    // a stored mail password must never be sent to a different server, or unencrypted, without being typed again
    let stored = |key: &str| conn.query_row("SELECT value FROM settings WHERE key = ?1 AND deleted_at IS NULL", params![key], |r| r.get::<_, String>(0)).unwrap_or_default();
    let given = |key: &str| settings.iter().find(|s| s.key == key).map(|s| s.value.trim().to_string());
    let host_changed = given("smtp_host").is_some_and(|h| !stored("smtp_host").is_empty() && !h.eq_ignore_ascii_case(stored("smtp_host").trim()));
    let now_plain = given("smtp_encryption").is_some_and(|e| e == "none" && stored("smtp_encryption") != "none");
    let password_retyped = given("smtp_pass").is_some_and(|p| p != MASK);
    if (host_changed || now_plain) && !stored("smtp_pass").is_empty() && !password_retyped {
        return Err("Type the mail password again after changing the mail server or turning encryption off.".into());
    }

    let now = now_ts();
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    {
        let mut stmt = tx.prepare("INSERT INTO settings (key, value, created_at, updated_at, device_id) VALUES (?1, ?2, ?3, ?3, 'local') ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at, deleted_at = NULL").map_err(|e| e.to_string())?;
        for s in settings {
            if !EDITABLE_SETTINGS.contains(&s.key.trim()) { continue; }
            if s.key == "smtp_pass" && s.value == MASK { continue; } // unchanged
            stmt.execute(params![s.key.trim(), s.value.trim(), now]).map_err(|e| e.to_string())?;
        }
    }
    tx.commit().map_err(|e| e.to_string())
}

fn clean(s: &str) -> String { s.split_whitespace().collect::<Vec<_>>().join(" ") }
fn opt(s: &str) -> Option<String> { let t = s.trim(); if t.is_empty() { None } else { Some(t.to_string()) } }

/// What one row of an import did.
struct Imported {
    created: bool,
    history: usize,
}

/// The person already on file that a row is about, if it can only be one.
fn existing_person(conn: &Connection, code: &str, name: &str) -> Result<Option<(String, String)>, String> {
    let (sql, key) = if code.is_empty() {
        ("SELECT id, full_name FROM employees WHERE lower(full_name) = lower(?1) AND deleted_at IS NULL", name)
    } else {
        ("SELECT id, full_name FROM employees WHERE employee_id = ?1 AND deleted_at IS NULL", code)
    };
    let mut stmt = conn.prepare(sql).map_err(|e| e.to_string())?;
    let found: Vec<(String, String)> = stmt.query_map(params![key], |r| Ok((r.get(0)?, r.get(1)?))).map_err(|e| e.to_string())?
        .collect::<Result<_, _>>().map_err(|e| e.to_string())?;
    Ok(if found.len() == 1 { found.into_iter().next() } else { None })
}

/// Records past leave for reference. No ledger entry: balances already reflect leave taken before now.
/// Records already on file for the same dates are left alone. `past_only` also leaves out leave that is
/// not over yet, which for an existing employee has to be registered and approved in the normal way.
fn add_history(conn: &Connection, emp_id: &str, items: &[ImportLeaveHistory], past_only: bool, holidays: &[NaiveDate], today: NaiveDate, now: &str) -> Result<usize, String> {
    let mut added = 0;
    for h in items {
        let (Some(start), Some(end)) = (parse_ymd(&h.start_date), parse_ymd(&h.end_date)) else { continue };
        if end < start { continue; }
        let reporting = parse_ymd(&h.reporting_date).filter(|r| *r > end).unwrap_or_else(|| end.succ_opt().unwrap_or(end));
        if past_only && reporting > today { continue; }
        let seen: i64 = conn.query_row(
            "SELECT COUNT(*) FROM applications WHERE employee_id = ?1 AND start_date = ?2 AND end_date = ?3 AND deleted_at IS NULL",
            params![emp_id, start.to_string(), end.to_string()], |r| r.get(0),
        ).map_err(|e| e.to_string())?;
        if seen > 0 { continue; }
        let days = policy::calculate_deductible_days(start, end, holidays);
        let lt_id = get_or_create_leave_type(conn, &h.leave_type, now)?;
        let status = if reporting <= today { "Returned" } else { "Approved" };

        let last: i64 = conn.query_row("SELECT COALESCE(MAX(CAST(substr(reference, 9) AS INTEGER)), 0) FROM applications WHERE reference LIKE 'LV-HIST-%'", [], |r| r.get(0)).unwrap_or(0);
        let reference = format!("LV-HIST-{:06}", last + 1);
        conn.execute(
            "INSERT INTO applications (id, reference, employee_id, leave_type_id, start_date, end_date, reporting_date, days_deducted, status, created_at, updated_at, device_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10, 'local')",
            params![new_id(), reference, emp_id, lt_id, start.to_string(), end.to_string(), reporting.to_string(), days, status, now],
        ).map_err(|e| e.to_string())?;
        added += 1;
    }
    Ok(added)
}

/// Inserts one employee (+ opening balance + history), or adds past leave to one already on file.
/// Runs inside a savepoint so one bad row cannot abort the whole import.
fn import_one(conn: &Connection, row: &ImportEmployeeRow, holidays: &[NaiveDate], today: NaiveDate, now: &str) -> Result<Imported, String> {
    let name = clean(&row.full_name);
    let code = row.employee_id.trim().to_string();

    if !row.leave_history.is_empty() {
        if let Some((id, known)) = existing_person(conn, &code, &name)? {
            if clean(&known).to_lowercase() != name.to_lowercase() {
                return Err(format!("employee ID {} belongs to {}", code, known));
            }
            let history = add_history(conn, &id, &row.leave_history, true, holidays, today, now)?;
            if history == 0 { return Err("already on file, with no new past leave in this row".into()); }
            return Ok(Imported { created: false, history });
        }
    }

    // duplicate guard
    if !code.is_empty() {
        let taken: i64 = conn.query_row("SELECT COUNT(*) FROM employees WHERE employee_id = ?1", params![code], |r| r.get(0)).map_err(|e| e.to_string())?;
        if taken > 0 { return Err(format!("employee ID {} already exists", code)); }
    } else {
        let taken: i64 = conn.query_row("SELECT COUNT(*) FROM employees WHERE lower(full_name) = lower(?1) AND deleted_at IS NULL", params![name], |r| r.get(0)).map_err(|e| e.to_string())?;
        if taken > 0 { return Err("an employee with this name already exists".into()); }
    }
    let final_code = if code.is_empty() { unique_tmp_code(conn) } else { code };

    let loc_id: Option<String> = match opt(&row.location) {
        None => None,
        Some(loc) => match conn.query_row("SELECT id FROM locations WHERE lower(name) = lower(?1) AND deleted_at IS NULL LIMIT 1", params![loc], |r| r.get::<_, String>(0)) {
            Ok(id) => Some(id),
            Err(_) => {
                let id = new_id();
                conn.execute("INSERT INTO locations (id, name, created_at, updated_at, device_id) VALUES (?1, ?2, ?3, ?3, 'local')", params![id, loc, now]).map_err(|e| e.to_string())?;
                Some(id)
            }
        },
    };

    let emp_id = new_id();
    conn.execute(
        "INSERT INTO employees (id, employee_id, full_name, gender, terms_of_employment, location_id, department, designation, joining_date, status, created_at, updated_at, device_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'Active', ?10, ?10, 'local')",
        params![emp_id, final_code, name, opt(&row.gender), opt(&row.terms_of_employment), loc_id, opt(&row.department), opt(&row.designation), opt(&row.joining_date), now],
    ).map_err(|e| e.to_string())?;

    if email::is_plausible_email(&row.email) {
        conn.execute("UPDATE employees SET email = ?1 WHERE id = ?2", params![row.email.trim(), emp_id]).map_err(|e| e.to_string())?;
    }

    // Opening balance (Annual) as a ledger entry
    let annual_id = get_or_create_leave_type(conn, "Annual", now)?;
    conn.execute("INSERT INTO ledger_entries (id, employee_id, leave_type_id, amount, reason, transaction_date, created_at, updated_at, device_id) VALUES (?1, ?2, ?3, ?4, 'Imported Opening Balance', ?5, ?5, ?5, 'local')", params![new_id(), emp_id, annual_id, row.opening_balance, now]).map_err(|e| e.to_string())?;

    if let Some(phone) = opt(&row.phone) {
        conn.execute("UPDATE employees SET phone = ?1 WHERE id = ?2", params![phone.chars().take(40).collect::<String>(), emp_id]).map_err(|e| e.to_string())?;
    }
    let extra: std::collections::BTreeMap<String, String> = row.extra.iter()
        .filter(|(k, v)| !k.trim().is_empty() && !v.trim().is_empty())
        .take(30)
        .map(|(k, v)| (k.trim().chars().take(60).collect(), v.trim().chars().take(500).collect()))
        .collect();
    if !extra.is_empty() {
        let json = serde_json::to_string(&extra).map_err(|e| e.to_string())?;
        conn.execute("UPDATE employees SET extra = ?1 WHERE id = ?2", params![json, emp_id]).map_err(|e| e.to_string())?;
    }

    let history = add_history(conn, &emp_id, &row.leave_history, false, holidays, today, now)?;
    Ok(Imported { created: true, history })
}

pub fn bulk_import_employees(conn: &mut Connection, rows: Vec<ImportEmployeeRow>) -> Result<ImportSummary, String> {
    let mut tx = conn.transaction().map_err(|e| e.to_string())?;
    let now = now_ts();
    let today = chrono::Local::now().date_naive();
    let mut imported = 0usize;
    let mut history_imported = 0usize;
    let mut skipped = 0usize;
    let mut updated = 0usize;
    let mut skipped_details: Vec<String> = Vec::new();

    for row in &rows {
        if clean(&row.full_name).is_empty() { continue; }
        let sp = tx.savepoint().map_err(|e| e.to_string())?;
        let holidays = load_holidays_for(&sp, &row.location);
        match import_one(&sp, row, &holidays, today, &now) {
            Ok(done) => {
                sp.commit().map_err(|e| e.to_string())?;
                if done.created { imported += 1; } else { updated += 1; }
                history_imported += done.history;
            }
            Err(reason) => {
                // dropping the savepoint rolls this row back; the rest continues
                drop(sp);
                skipped += 1;
                if skipped_details.len() < 50 { skipped_details.push(format!("{}: {}", clean(&row.full_name), reason)); }
            }
        }
    }

    if imported + updated > 0 {
        crate::accrual::grant_entitlements(&tx, chrono::Local::now().date_naive())?;
        audit(&tx, "IMPORT_EMPLOYEES", "employees", "bulk", &format!("Imported {} employee(s), added leave history to {} already on file, {} history record(s); {} skipped", imported, updated, history_imported, skipped), &now)?;
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(ImportSummary { imported, skipped, history_imported, updated, skipped_details })
}
