pub mod account;
pub mod accrual;
pub mod analytics;
pub mod applications;
pub mod approvals;
pub mod auth;
pub mod backup;
pub mod catalog;
pub mod connect;
pub mod dashboard;
pub mod db;
pub mod dbops;
pub mod intake;
pub mod language;
pub mod documents;
pub mod drive;
pub mod share;
mod share_commands;
pub mod email;
pub mod forms;
pub mod google;
pub mod holidays;
pub mod hub;
pub mod inbox;
pub mod messaging;
pub mod notifications;
pub mod people;
pub mod phone;
pub mod policy;
pub mod reports;
pub mod seed;
pub mod session;
pub mod updates;
pub mod sms;

use std::sync::Mutex;

use rusqlite::Connection;
use tauri::Manager;

use applications::{
    AbsenceRecord, AdvancedStats, AmendRequest, Application, ApplicationDetail, BalanceAdjustment, CalendarEvent, CancelRequest,
    DashboardSummary, DecisionRequest, TimelineEntry, EmployeeProfile, ImportEmployeeRow, ImportSummary, IntakeItem, LedgerEntry, NewApplication, NewIntake,
    ReturnConfirmation, SettingUpdate, ValidationRequest,
};
use applications::AuditLog;
use policy::ApplicationPreview;

/// The one encrypted connection, plus the reason it could not be opened (if so).
pub struct DbState {
    conn: Mutex<Option<Connection>>,
    init_error: Mutex<Option<String>>,
    /// The signed-in user. Held here, never taken from the screen.
    user: Mutex<Option<String>>,
}

impl DbState {
    fn new() -> Self {
        DbState { conn: Mutex::new(None), init_error: Mutex::new(None), user: Mutex::new(None) }
    }

    /// Hands an opened database to the app (start-up, and tests).
    pub fn attach(&self, conn: Connection) {
        if let Ok(mut guard) = self.conn.lock() {
            *guard = Some(conn);
        }
    }

    /// Lets integration tests look at what a command wrote.
    #[doc(hidden)]
    pub fn read_for_test<T>(&self, f: impl FnOnce(&Connection) -> T) -> T {
        self.read(|c| Ok(f(c))).expect("database attached")
    }

    pub fn user_id(&self) -> Option<String> {
        self.user.lock().ok().and_then(|g| g.clone())
    }

    fn require_user(&self) -> Result<String, String> {
        self.user_id().ok_or_else(|| session::NOT_SIGNED_IN.to_string())
    }

    fn set_user(&self, user_id: Option<String>) {
        if let Ok(mut g) = self.user.lock() {
            *g = user_id;
        }
    }

    fn not_ready(&self) -> String {
        let reason = self.init_error.lock().ok().and_then(|g| g.clone());
        match reason {
            Some(r) => format!("Database is not available: {}", r),
            None => "Database not initialized".to_string(),
        }
    }

    fn read<T>(&self, f: impl FnOnce(&Connection) -> Result<T, String>) -> Result<T, String> {
        let guard = self.conn.lock().map_err(|_| "Database lock poisoned".to_string())?;
        match guard.as_ref() {
            Some(conn) => f(conn),
            None => Err(self.not_ready()),
        }
    }

    fn write<T>(&self, f: impl FnOnce(&mut Connection) -> Result<T, String>) -> Result<T, String> {
        let mut guard = self.conn.lock().map_err(|_| "Database lock poisoned".to_string())?;
        match guard.as_mut() {
            Some(conn) => f(conn),
            None => Err(self.not_ready()),
        }
    }
}

type State<'a> = tauri::State<'a, DbState>;

// ---------------------------------------------------------------- auth
#[tauri::command]
fn is_setup_complete(state: State<'_>) -> Result<bool, String> {
    state.read(auth::is_setup_complete)
}

#[tauri::command]
fn create_admin(state: State<'_>, admin: account::NewAdmin) -> Result<(), String> {
    state.write(|c| account::create_admin(c, admin))
}

#[tauri::command]
fn login(state: State<'_>, email: String, password: String) -> Result<auth::AuthResponse, String> {
    state.set_user(None);
    let res = state.read(|c| {
        let res = auth::login(c, &email, &password)?;
        session::record_actor(c, Some(&res.user_id))?;
        // so that this sign-in can open the Drive copy; never a reason to refuse it
        let _ = drive::remember_password(c, &res.user_id, &password);
        Ok(res)
    })?;
    state.set_user(Some(res.user_id.clone()));
    Ok(res)
}

#[tauri::command]
fn logout(state: State<'_>) -> Result<(), String> {
    state.set_user(None);
    state.read(|c| session::record_actor(c, None))
}

#[tauri::command]
fn change_password(state: State<'_>, old_password: String, new_password: String) -> Result<(), String> {
    let user_id = state.require_user()?;
    state.read(|c| auth::change_password(c, &user_id, &old_password, &new_password))
}

#[tauri::command]
fn update_profile(state: State<'_>, full_name: String) -> Result<(), String> {
    let user_id = state.require_user()?;
    state.read(|c| auth::update_full_name(c, &user_id, &full_name))
}

#[tauri::command]
fn update_avatar(state: State<'_>, avatar: String) -> Result<(), String> {
    let user_id = state.require_user()?;
    state.read(|c| auth::update_avatar(c, &user_id, &avatar))
}

#[tauri::command]
fn get_dashboard_trends(state: State<'_>) -> Result<Vec<dashboard::MonthFigures>, String> {
    let today = chrono::Local::now().date_naive();
    state.read(|c| dashboard::monthly(c, today))
}

#[tauri::command]
fn update_my_details(state: State<'_>, details: people::MyDetails) -> Result<(), String> {
    let user_id = state.require_user()?;
    state.read(|c| people::update_my_details(c, &user_id, details))
}

#[tauri::command]
fn set_employee_phone(state: State<'_>, id: String, phone: String) -> Result<(), String> {
    state.read(|c| people::set_phone(c, &id, &phone))
}

#[tauri::command]
fn set_employee_photo(state: State<'_>, id: String, photo: String) -> Result<(), String> {
    state.read(|c| people::set_photo(c, &id, &photo))
}

#[tauri::command]
fn get_employee_activity(state: State<'_>, id: String) -> Result<Vec<people::Activity>, String> {
    state.read(|c| people::activity(c, &id))
}

#[tauri::command]
fn get_employee_messages(state: State<'_>, id: String) -> Result<Vec<people::Message>, String> {
    state.read(|c| people::messages(c, &id))
}

#[tauri::command]
fn get_analytics(state: State<'_>, year: i32) -> Result<analytics::Analytics, String> {
    state.read(|c| analytics::for_year(c, year))
}

#[tauri::command]
fn export_analytics<R: tauri::Runtime>(app: tauri::AppHandle<R>, state: State<'_>, year: i32, format: String, logo: Option<String>) -> Result<reports::ExportResult, String> {
    let dir = export_dir(&app)?;
    state.read(|c| analytics::export(c, year, &format, logo.as_deref(), &dir))
}

#[tauri::command]
fn preview_report(state: State<'_>, report: String, month: Option<String>, filter: Option<reports::Filter>) -> Result<reports::Preview, String> {
    state.read(|c| reports::preview(c, &report, month.as_deref(), &filter.unwrap_or_default()))
}

// ------------------------------------------------------ setup and recovery
#[tauri::command]
fn get_setup_state(state: State<'_>) -> Result<account::SetupState, String> {
    let user_id = state.require_user()?;
    state.read(|c| account::setup_state(c, &user_id))
}

#[tauri::command]
fn save_organisation(state: State<'_>, org: account::Organisation) -> Result<(), String> {
    state.write(|c| account::save_organisation(c, org))
}

#[tauri::command]
fn advance_setup(state: State<'_>, step: u8) -> Result<(), String> {
    state.read(|c| account::advance(c, step))
}

#[tauri::command]
fn finish_setup(state: State<'_>) -> Result<(), String> {
    state.read(account::finish_setup)
}

/// Sends a code without holding the database lock while talking to the mail server.
async fn send_code(cfg: email::SmtpConfig, mail: account::CodeMail) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || email::send_text(&cfg, &mail.to, "Your Likizo code", &mail.body()))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn start_recovery_email<R: tauri::Runtime>(app: tauri::AppHandle<R>, password: String, address: String) -> Result<(), String> {
    let (cfg, mail) = {
        let state = app.state::<DbState>();
        let user_id = state.require_user()?;
        // the mail settings are checked first, so no code is made that could never be sent
        state.read(|c| Ok((email::load_smtp_config(c)?, account::start_recovery_email(c, &user_id, &password, &address)?)))?
    };
    send_code(cfg, mail).await
}

#[tauri::command]
fn confirm_recovery_email(state: State<'_>, code: String) -> Result<(), String> {
    let user_id = state.require_user()?;
    state.read(|c| account::confirm_recovery_email(c, &user_id, &code))
}

#[tauri::command]
fn set_security_question(state: State<'_>, password: String, question: String, answer: String) -> Result<(), String> {
    let user_id = state.require_user()?;
    state.read(|c| account::set_security_question(c, &user_id, &password, &question, &answer))
}

#[tauri::command]
fn new_recovery_code(state: State<'_>, password: String) -> Result<String, String> {
    let user_id = state.require_user()?;
    state.read(|c| account::new_printed_code(c, &user_id, &password))
}

#[tauri::command]
fn get_recovery_options(state: State<'_>, email: String) -> Result<account::RecoveryOptions, String> {
    state.read(|c| account::recovery_options(c, &email))
}

#[tauri::command]
async fn request_reset_code<R: tauri::Runtime>(app: tauri::AppHandle<R>, email: String) -> Result<(), String> {
    let (cfg, mail) = app.state::<DbState>().read(|c| Ok((email::load_smtp_config(c)?, account::start_reset(c, &email)?)))?;
    send_code(cfg, mail).await
}

#[tauri::command]
fn reset_with_email_code(state: State<'_>, email: String, code: String, new_password: String) -> Result<(), String> {
    state.write(|c| account::reset_with_email_code(c, &email, &code, &new_password))
}

#[tauri::command]
fn reset_with_recovery_code(state: State<'_>, email: String, code: String, answer: String, new_password: String) -> Result<(), String> {
    state.write(|c| account::reset_with_printed_code(c, &email, &code, &answer, &new_password))
}

// ------------------------------------------------------------- catalog
#[tauri::command]
fn get_home_stats(state: State<'_>) -> Result<catalog::HomeStats, String> {
    state.read(catalog::get_home_stats)
}

#[tauri::command]
fn get_employees(state: State<'_>) -> Result<Vec<catalog::EmployeeRow>, String> {
    state.read(catalog::get_employees)
}

#[tauri::command]
fn create_employee(state: State<'_>, emp: catalog::NewEmployee) -> Result<String, String> {
    state.write(|c| catalog::create_employee(c, emp))
}

#[tauri::command]
fn get_holidays(state: State<'_>, start_date: String, end_date: String) -> Result<Vec<catalog::HolidayItem>, String> {
    state.read(|c| catalog::get_holidays(c, &start_date, &end_date))
}

#[tauri::command]
fn get_locations(state: State<'_>) -> Result<Vec<catalog::LookupItem>, String> {
    state.read(catalog::get_locations)
}

#[tauri::command]
fn get_leave_types(state: State<'_>) -> Result<Vec<catalog::LookupItem>, String> {
    state.read(catalog::get_leave_types)
}

// -------------------------------------------------------- notifications
#[tauri::command]
fn get_notifications(state: State<'_>) -> Result<Vec<notifications::Note>, String> {
    state.read(|c| notifications::list(c, chrono::Local::now().date_naive()))
}

#[tauri::command]
fn mark_notifications(state: State<'_>, ids: Vec<String>, action: String) -> Result<(), String> {
    state.read(|c| notifications::mark(c, &ids, &action))
}

#[tauri::command]
fn restore_notifications(state: State<'_>) -> Result<(), String> {
    state.read(notifications::restore)
}

// -------------------------------------------------------- applications
#[tauri::command]
fn get_dashboard_summary(state: State<'_>) -> Result<DashboardSummary, String> {
    state.read(applications::get_dashboard_summary)
}

#[tauri::command]
fn get_audit_logs(state: State<'_>, all: bool) -> Result<Vec<AuditLog>, String> {
    state.read(|c| applications::get_audit_logs(c, all))
}

#[tauri::command]
fn clear_list(state: State<'_>, list: String) -> Result<(), String> {
    state.require_user()?;
    state.read(|c| applications::clear_list(c, &list))
}

#[tauri::command]
fn get_intake(state: State<'_>) -> Result<Vec<IntakeItem>, String> {
    state.read(applications::get_intake_items)
}

#[tauri::command]
fn log_intake(state: State<'_>, item: NewIntake) -> Result<(), String> {
    state.read(|c| applications::log_intake(c, item))
}

#[tauri::command]
fn get_applications(state: State<'_>) -> Result<Vec<Application>, String> {
    state.read(applications::get_applications)
}

#[tauri::command]
fn get_application_detail(state: State<'_>, id: String) -> Result<ApplicationDetail, String> {
    state.read(|c| applications::get_application_detail(c, &id))
}

#[tauri::command]
fn validate_application(state: State<'_>, req: ValidationRequest) -> Result<ApplicationPreview, String> {
    state.read(|c| applications::validate_application(c, req))
}

#[tauri::command]
fn suggest_reporting_date(state: State<'_>, employee_id: String, end_date: String) -> Result<Option<String>, String> {
    state.read(|c| Ok(applications::suggest_reporting_date(c, &employee_id, &end_date)))
}

#[tauri::command]
fn get_intake_history(state: State<'_>) -> Result<Vec<intake::Past>, String> {
    state.read(intake::history)
}

#[tauri::command]
fn clear_intake(state: State<'_>) -> Result<usize, String> {
    state.write(|c| intake::clear(c))
}

#[tauri::command]
fn restore_intake(state: State<'_>, id: String) -> Result<(), String> {
    state.write(|c| intake::restore(c, &id))
}

#[tauri::command]
fn mark_mail_handled(state: State<'_>, key: String, handled: bool) -> Result<(), String> {
    state.read(|c| intake::mark_handled(c, &key, handled))
}

#[tauri::command]
fn get_balance_board(state: State<'_>) -> Result<people::Board, String> {
    let year = chrono::Datelike::year(&chrono::Local::now());
    state.read(|c| people::balance_board(c, year))
}

#[tauri::command]
fn get_documents(state: State<'_>, employee_id: String) -> Result<Vec<documents::Document>, String> {
    state.read(|c| documents::list(c, &employee_id))
}

/// The file comes over as base64, which is far quicker than a list of numbers.
#[tauri::command]
fn add_document(state: State<'_>, employee_id: String, application_id: Option<String>, name: String, kind: String, note: String, data: String) -> Result<(), String> {
    use base64::Engine as _;
    if data.len() > documents::MAX_BYTES / 3 * 4 + 8 { return Err("Files up to 10 MB can be kept.".into()); }
    let data = base64::engine::general_purpose::STANDARD.decode(data).map_err(|_| "The file could not be read.".to_string())?;
    state.read(|c| documents::add(c, &documents::NewDocument { employee_id: &employee_id, application_id: application_id.as_deref(), name: &name, kind: &kind, note: &note, source: "Upload", data: &data }).map(|_| ()))
}

#[tauri::command]
fn save_document_copy<R: tauri::Runtime>(app: tauri::AppHandle<R>, state: State<'_>, id: String) -> Result<String, String> {
    let dir = export_dir(&app)?;
    state.read(|c| documents::save_copy(c, &id, &dir).map(|p| p.display().to_string()))
}

#[tauri::command]
fn delete_document(state: State<'_>, id: String) -> Result<(), String> {
    state.read(|c| documents::remove(c, &id))
}

#[tauri::command]
fn register_application(state: State<'_>, app: NewApplication, intake_id: Option<String>) -> Result<String, String> {
    state.write(|c| applications::register_application_from(c, app, intake_id.as_deref()))
}

#[tauri::command]
fn dismiss_intake(state: State<'_>, id: String) -> Result<(), String> {
    state.write(|c| applications::dismiss_intake(c, &id))
}

#[tauri::command]
fn process_decision(state: State<'_>, req: DecisionRequest) -> Result<(), String> {
    state.write(|c| applications::process_decision(c, req))
}

#[tauri::command]
fn cancel_application(state: State<'_>, req: CancelRequest) -> Result<(), String> {
    state.write(|c| applications::cancel_application(c, req))
}

#[tauri::command]
fn amend_application(state: State<'_>, req: AmendRequest) -> Result<(), String> {
    state.write(|c| applications::amend_application(c, req))
}

#[tauri::command]
fn get_application_timeline(state: State<'_>, id: String) -> Result<Vec<TimelineEntry>, String> {
    state.read(|c| applications::get_application_timeline(c, &id))
}

#[tauri::command]
fn get_ledger(state: State<'_>, employee_id: String) -> Result<Vec<LedgerEntry>, String> {
    state.read(|c| applications::get_ledger(c, &employee_id))
}

#[tauri::command]
fn adjust_balance(state: State<'_>, adj: BalanceAdjustment) -> Result<(), String> {
    state.read(|c| applications::adjust_balance(c, adj))
}

#[tauri::command]
fn get_absences(state: State<'_>) -> Result<Vec<AbsenceRecord>, String> {
    state.read(applications::get_absences)
}

#[tauri::command]
fn confirm_return(state: State<'_>, req: ReturnConfirmation) -> Result<(), String> {
    state.write(|c| applications::confirm_return(c, req))
}

#[tauri::command]
fn get_calendar_events(state: State<'_>, start_date: String, end_date: String) -> Result<Vec<CalendarEvent>, String> {
    state.read(|c| applications::get_calendar_events(c, &start_date, &end_date))
}

#[tauri::command]
fn set_employee_email(state: State<'_>, id: String, email: String) -> Result<(), String> {
    state.read(|c| applications::set_employee_email(c, &id, &email))
}

#[tauri::command]
fn set_employee_language(state: State<'_>, id: String, language: String) -> Result<(), String> {
    state.write(|c| language::set(c, &id, &language))
}

#[tauri::command]
fn language_sample(state: State<'_>, id: String) -> Result<language::Sample, String> {
    state.read(|c| language::sample(c, &id))
}

#[tauri::command]
fn summary_cover(state: State<'_>, id: String) -> Result<language::Cover, String> {
    state.read(|c| {
        let name: String = c.query_row("SELECT full_name FROM employees WHERE id = ?1 AND deleted_at IS NULL", rusqlite::params![id], |r| r.get(0)).map_err(|_| "Employee not found".to_string())?;
        Ok(language::summary_cover(&language::of(c, &id), &name))
    })
}

#[tauri::command]
fn get_employee_profile(state: State<'_>, id: String) -> Result<EmployeeProfile, String> {
    state.read(|c| applications::get_employee_profile(c, &id))
}

#[tauri::command]
fn get_advanced_stats(state: State<'_>) -> Result<AdvancedStats, String> {
    state.read(applications::get_advanced_stats)
}

#[tauri::command]
fn get_settings(state: State<'_>) -> Result<Vec<SettingUpdate>, String> {
    state.read(applications::get_settings)
}

#[tauri::command]
fn save_settings(state: State<'_>, settings: Vec<SettingUpdate>, password: Option<String>) -> Result<(), String> {
    let user_id = state.require_user()?;
    state.write(|c| {
        let changes: Vec<(String, String)> = settings.iter().map(|s| (s.key.clone(), s.value.clone())).collect();
        account::guard_mail_server(c, &user_id, &changes, password.as_deref())?;
        applications::save_settings(c, settings)
    })
}

#[tauri::command]
fn bulk_import_employees(state: State<'_>, rows: Vec<ImportEmployeeRow>) -> Result<ImportSummary, String> {
    state.write(|c| applications::bulk_import_employees(c, rows))
}

#[tauri::command]
fn save_cleaned_sheet<R: tauri::Runtime>(app: tauri::AppHandle<R>, state: State<'_>, header: Vec<String>, rows: Vec<Vec<String>>) -> Result<reports::ExportResult, String> {
    let dir = export_dir(&app)?;
    state.read(|c| reports::cleaned_sheet(c, header, rows, &dir))
}

// --------------------------------------------------------------- email
#[tauri::command]
fn get_email_queue(state: State<'_>) -> Result<Vec<email::EmailQueueItem>, String> {
    state.read(email::get_email_queue)
}

#[tauri::command]
fn get_email_templates(state: State<'_>) -> Result<Vec<email::EmailTemplate>, String> {
    state.read(email::get_email_templates)
}

#[tauri::command]
fn update_email_template(state: State<'_>, tpl: email::EmailTemplate) -> Result<(), String> {
    state.read(|c| email::update_email_template(c, tpl))
}

/// Sends everything that is queued. The database lock is held only to read and to record the
/// results, never while talking to the mail server.
#[tauri::command]
async fn process_email_queue<R: tauri::Runtime>(app: tauri::AppHandle<R>) -> Result<email::EmailRunSummary, String> {
    let (cfg, queued) = {
        let state = app.state::<DbState>();
        state.read(|c| {
            let cfg = email::load_smtp_config(c)?;
            Ok((cfg, email::take_queued(c)?))
        })?
    };
    if queued.is_empty() {
        return Ok(email::EmailRunSummary { sent: 0, failed: 0, errors: vec![] });
    }
    let results = tauri::async_runtime::spawn_blocking(move || email::deliver(&cfg, queued))
        .await
        .map_err(|e| e.to_string())?;
    let state = app.state::<DbState>();
    state.read(|c| email::record_results(c, &results))
}

#[tauri::command]
fn retry_failed_emails(state: State<'_>) -> Result<usize, String> {
    state.read(email::retry_failed)
}

#[tauri::command]
async fn send_test_email<R: tauri::Runtime>(app: tauri::AppHandle<R>, to: String) -> Result<(), String> {
    let cfg = app.state::<DbState>().read(email::load_smtp_config)?;
    tauri::async_runtime::spawn_blocking(move || email::send_test(&cfg, &to))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn test_smtp_connection<R: tauri::Runtime>(app: tauri::AppHandle<R>) -> Result<(), String> {
    let cfg = app.state::<DbState>().read(email::load_smtp_config)?;
    tauri::async_runtime::spawn_blocking(move || email::test_connection(&cfg))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn seed_email_templates(state: State<'_>) -> Result<seed::SeedResult, String> {
    state.write(email::seed_email_templates)
}

// -------------------------------------------------------------- holidays
#[tauri::command]
fn get_holidays_for_year(state: State<'_>, year: i32) -> Result<Vec<holidays::HolidayRow>, String> {
    state.read(|c| holidays::list_for_year(c, year))
}

#[tauri::command]
fn get_upcoming_holidays(state: State<'_>, limit: i64) -> Result<Vec<holidays::UpcomingHoliday>, String> {
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    state.read(|c| holidays::upcoming(c, &today, limit))
}

#[tauri::command]
fn save_holiday(state: State<'_>, holiday: holidays::HolidayInput) -> Result<(), String> {
    state.read(|c| holidays::save(c, holiday))
}

#[tauri::command]
fn delete_holiday(state: State<'_>, id: String) -> Result<(), String> {
    state.read(|c| holidays::delete(c, &id))
}

#[tauri::command]
fn generate_holidays(state: State<'_>, year: i32) -> Result<seed::SeedResult, String> {
    state.write(|c| holidays::generate_year(c, year))
}

#[tauri::command]
fn import_holidays(state: State<'_>, rows: Vec<holidays::HolidayImportRow>, source: String) -> Result<holidays::HolidayImportSummary, String> {
    state.write(|c| holidays::import_rows(c, rows, &source))
}

// ------------------------------------------------------------ leave types
#[tauri::command]
fn get_leave_type_rows(state: State<'_>) -> Result<Vec<catalog::LeaveTypeRow>, String> {
    state.read(catalog::get_leave_type_rows)
}

#[tauri::command]
fn save_leave_type(state: State<'_>, leave_type: catalog::LeaveTypeInput) -> Result<(), String> {
    state.read(|c| {
        catalog::save_leave_type(c, leave_type)?;
        accrual::grant_entitlements(c, chrono::Local::now().date_naive()).map(|_| ())
    })
}

#[tauri::command]
fn archive_leave_type(state: State<'_>, id: String) -> Result<(), String> {
    state.read(|c| catalog::archive_leave_type(c, &id))
}

// ---------------------------------------------------------------- backup
#[derive(serde::Serialize)]
struct BackupStatus {
    folder: String,
    last_backup_at: Option<String>,
    backups: Vec<backup::BackupInfo>,
}

#[derive(serde::Serialize)]
pub struct RestoreResult {
    employees: i64,
    applications: i64,
    /// Where the data you had before the restore was kept.
    previous_data: String,
}

/// A backup holds everything, so an unattended screen must not be enough to make one.
#[tauri::command]
fn create_backup<R: tauri::Runtime>(app: tauri::AppHandle<R>, state: State<'_>, passphrase: String, password: String) -> Result<backup::BackupResult, String> {
    let user_id = state.require_user()?;
    let dir = export_dir(&app)?;
    state.read(|c| {
        auth::confirm_password(c, &user_id, &password)?;
        let made = backup::create_backup(c, &dir, &passphrase)?;
        account::audit(c, &user_id, "BACKUP_CREATED", &made.file_name)?;
        Ok(made)
    })
}

#[tauri::command]
fn get_backup_status<R: tauri::Runtime>(app: tauri::AppHandle<R>, state: State<'_>) -> Result<BackupStatus, String> {
    let dir = export_dir(&app)?;
    let (last, auto) = state.read(|c| Ok((c.query_row("SELECT value FROM settings WHERE key = 'last_backup_at' AND deleted_at IS NULL", [], |r| r.get::<_, String>(0)).ok(), backup::auto_settings(c))))?;
    let mut backups = backup::list_backups(&dir);
    if !auto.folder.is_empty() && std::path::Path::new(&auto.folder) != dir { backups.extend(backup::list_backups(std::path::Path::new(&auto.folder))); }
    backups.sort_by(|a, b| b.modified.cmp(&a.modified));
    Ok(BackupStatus { folder: dir.to_string_lossy().to_string(), last_backup_at: last, backups })
}

#[tauri::command]
fn get_auto_backup(state: State<'_>) -> Result<backup::AutoBackup, String> {
    state.read(|c| Ok(backup::auto_settings(c)))
}

#[tauri::command]
fn save_auto_backup(state: State<'_>, enabled: bool, folder: String, passphrase: String, password: String) -> Result<(), String> {
    let user_id = state.require_user()?;
    state.read(|c| {
        auth::confirm_password(c, &user_id, &password)?;
        backup::save_auto(c, enabled, &folder, &passphrase)?;
        account::audit(c, &user_id, "AUTO_BACKUP_CHANGED", if enabled { "Daily backup turned on" } else { "Daily backup turned off" })
    })
}

#[tauri::command]
fn run_auto_backup<R: tauri::Runtime>(app: tauri::AppHandle<R>, state: State<'_>) -> Result<Option<String>, String> {
    let dir = export_dir(&app)?;
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    state.read(|c| backup::run_due(c, &dir, &today))
}

#[tauri::command]
fn list_users(state: State<'_>) -> Result<Vec<auth::SignIn>, String> {
    state.read(auth::list_users)
}

#[tauri::command]
fn add_user(state: State<'_>, full_name: String, email: String, new_password: String, password: String) -> Result<(), String> {
    let by = state.require_user()?;
    state.read(|c| {
        auth::add_officer(c, &by, &password, &full_name, &email, &new_password)?;
        account::audit(c, &by, "SIGN_IN_ADDED", &format!("Sign-in added for {}", email.trim()))
    })
}

#[tauri::command]
fn set_user_active(state: State<'_>, id: String, active: bool, password: String) -> Result<(), String> {
    let by = state.require_user()?;
    state.read(|c| {
        auth::set_user_active(c, &by, &password, &id, active)?;
        account::audit(c, &by, if active { "SIGN_IN_RESTORED" } else { "SIGN_IN_STOPPED" }, &format!("Sign-in {} for {}", if active { "switched on" } else { "switched off" }, sign_in_email(c, &id)))
    })
}

#[tauri::command]
fn reset_user_password(state: State<'_>, id: String, new_password: String, password: String) -> Result<(), String> {
    let by = state.require_user()?;
    state.read(|c| {
        auth::reset_officer_password(c, &by, &password, &id, &new_password)?;
        account::audit(c, &by, "SIGN_IN_PASSWORD_RESET", &format!("Password reset for {}", sign_in_email(c, &id)))
    })
}

fn sign_in_email(c: &Connection, id: &str) -> String {
    auth::list_users(c).ok().and_then(|all| all.into_iter().find(|u| u.id == id)).map(|u| u.email).unwrap_or_else(|| "a colleague".into())
}

/// Closes the live connection, puts the backup in its place and signs everyone out.
pub(crate) fn install_backup<R: tauri::Runtime>(app: &tauri::AppHandle<R>, state: &DbState, backup_path: &std::path::Path, passphrase: &str) -> Result<RestoreResult, String> {
    let summary = backup::verify_backup(backup_path, passphrase)?;
    let app_dir = app.path().app_data_dir().map_err(|_| "Could not find the app data directory".to_string())?;
    std::fs::create_dir_all(&app_dir).map_err(|e| e.to_string())?;
    let db_path = app_dir.join("likizo.db");
    // the keyring's key, or a new one if it was lost
    let key = db::get_db_key(false)?;

    let mut guard = state.conn.lock().map_err(|_| "Database lock poisoned".to_string())?;
    let was_open = guard.take().is_some(); // close the live connection so the file can be replaced
    match backup::install(&db_path, backup_path, passphrase, &key) {
        Ok((conn, previous)) => {
            let _ = conn.execute(
                "INSERT INTO audit_log (id, user_id, action, entity, entity_id, details, created_at, updated_at, device_id) VALUES (?1, 'system', 'BACKUP_RESTORED', 'Database', 'likizo', ?2, ?3, ?3, 'local')",
                rusqlite::params![uuid::Uuid::now_v7().to_string(), backup_path.file_name().map(|n| n.to_string_lossy().to_string()), chrono::Utc::now().to_rfc3339()],
            );
            *guard = Some(conn);
            if let Ok(mut g) = state.init_error.lock() { *g = None; }
            // the restored data has its own accounts: sign in again
            state.set_user(None);
            Ok(RestoreResult { employees: summary.employees, applications: summary.applications, previous_data: previous.to_string_lossy().to_string() })
        }
        Err(e) => {
            if was_open {
                match dbops::open_db(&db_path, &key) {
                    Ok(conn) => *guard = Some(conn),
                    Err(e2) => { if let Ok(mut g) = state.init_error.lock() { *g = Some(e2); } }
                }
            }
            Err(e)
        }
    }
}

/// Replaces ALL current data with the contents of a backup. The previous database is kept aside, never deleted.
#[tauri::command]
fn restore_backup<R: tauri::Runtime>(app: tauri::AppHandle<R>, state: State<'_>, file_name: String, passphrase: String, password: String) -> Result<RestoreResult, String> {
    let user_id = state.require_user()?;
    let auto = state.read(|c| { auth::confirm_password(c, &user_id, &password)?; Ok(backup::auto_settings(c)) })?;
    let mut backup_path = backup::resolve_in_dir(&export_dir(&app)?, &file_name);
    if backup_path.is_err() && !auto.folder.is_empty() { backup_path = backup::resolve_in_dir(std::path::Path::new(&auto.folder), &file_name); }
    let backup_path = backup_path?;
    install_backup(&app, &state, &backup_path, &passphrase)
}

/// Restoring without signing in is only for a computer with nothing to protect: no account yet,
/// or a database that cannot be opened.
pub(crate) fn may_restore_at_start(state: &DbState) -> Result<(), String> {
    let guard = state.conn.lock().map_err(|_| "Database lock poisoned".to_string())?;
    match guard.as_ref() {
        Some(conn) if auth::is_setup_complete(conn)? => Err("This computer already has an account. Sign in, then restore under Settings, Backup.".into()),
        _ => Ok(()),
    }
}

#[tauri::command]
fn list_recovery_backups<R: tauri::Runtime>(app: tauri::AppHandle<R>, state: State<'_>) -> Result<BackupStatus, String> {
    may_restore_at_start(&state)?;
    let dir = export_dir(&app)?;
    Ok(BackupStatus { folder: dir.to_string_lossy().to_string(), last_backup_at: None, backups: backup::list_backups(&dir) })
}

#[tauri::command]
fn restore_at_start<R: tauri::Runtime>(app: tauri::AppHandle<R>, state: State<'_>, file_name: String, passphrase: String) -> Result<RestoreResult, String> {
    may_restore_at_start(&state)?;
    let backup_path = backup::resolve_in_dir(&export_dir(&app)?, &file_name)?;
    install_backup(&app, &state, &backup_path, &passphrase)
}

/// Why the database could not be opened, if it could not.
#[tauri::command]
fn get_startup_state(state: State<'_>) -> Option<String> {
    let open = state.conn.lock().map(|g| g.is_some()).unwrap_or(false);
    (!open).then(|| state.not_ready())
}

// ---------------------------------------------------------------- accrual
#[tauri::command]
fn get_accrual_status(state: State<'_>) -> Result<accrual::AccrualStatus, String> {
    state.read(accrual::status)
}

#[tauri::command]
fn set_accrual_enabled(state: State<'_>, enabled: bool) -> Result<(), String> {
    state.read(|c| accrual::set_enabled(c, enabled, chrono::Local::now().date_naive()))
}

#[tauri::command]
fn run_accrual(state: State<'_>, dry_run: bool) -> Result<accrual::AccrualSummary, String> {
    state.write(|c| accrual::run(c, chrono::Local::now().date_naive(), dry_run))
}

/// Silent catch-up used by the dashboard; does nothing unless accrual is turned on.
#[tauri::command]
fn run_accrual_auto(state: State<'_>) -> Result<Option<accrual::AccrualSummary>, String> {
    state.write(|c| {
        let today = chrono::Local::now().date_naive();
        accrual::grant_entitlements(c, today)?;
        accrual::run_if_enabled(c, today)
    })
}

// --------------------------------------------------------------- reports
/// Folder for exported files: the user's Downloads (falls back to ~/Downloads, then the app data folder).
fn export_dir<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Result<std::path::PathBuf, String> {
    let paths = app.path();
    if let Ok(dir) = paths.download_dir() { return Ok(dir); }
    if let Ok(home) = paths.home_dir() { return Ok(home.join("Downloads")); }
    paths.app_data_dir().map_err(|e| format!("No folder available for exports: {}", e))
}

#[tauri::command]
fn export_report<R: tauri::Runtime>(app: tauri::AppHandle<R>, state: State<'_>, report: String, month: Option<String>, filter: Option<reports::Filter>, format: Option<String>, logo: Option<String>) -> Result<reports::ExportResult, String> {
    let dir = export_dir(&app)?;
    let filter = filter.unwrap_or_default();
    let format = format.unwrap_or_else(|| "pdf".into());
    state.read(|c| reports::export(c, &report, month.as_deref(), &filter, &format, logo.as_deref(), &dir))
}

// ---------------------------------------------------------------- seeding
#[tauri::command]
fn seed_locations(state: State<'_>) -> Result<seed::SeedResult, String> {
    state.write(seed::seed_locations)
}

#[tauri::command]
fn seed_holidays(state: State<'_>) -> Result<seed::SeedResult, String> {
    state.write(seed::seed_holidays)
}

#[tauri::command]
fn seed_leave_types(state: State<'_>) -> Result<seed::SeedResult, String> {
    state.write(seed::seed_leave_types)
}

/// State and commands, with the sign-in check in front of every command. Generic so tests can drive it.
pub fn configure<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    builder.manage(DbState::new()).manage(connect::GoogleFlow::default()).manage(drive::commands::Pending::default())
        .invoke_handler(session::gate(tauri::generate_handler![
            is_setup_complete,
            share_commands::profile_report,
            share_commands::save_profile_report,
            share_commands::report_document,
            share_commands::get_report_contacts,
            share_commands::email_profile_report,
            share_commands::email_report,
            share_commands::document_content,
            share_commands::mail_attachment_content,
            phone::phone_status,
            phone::phone_start_link,
            phone::phone_check_link,
            phone::phone_send,
            phone::phone_unlink,
            share_commands::print_page,
            share_commands::save_picture,
            connect::create_leave_form,
            get_startup_state,
            list_recovery_backups,
            restore_at_start,
            create_admin,
            get_setup_state,
            save_organisation,
            advance_setup,
            finish_setup,
            start_recovery_email,
            confirm_recovery_email,
            set_security_question,
            new_recovery_code,
            approvals::commands::approval_view, approvals::commands::approval_connect, approvals::commands::approval_save_setup, approvals::commands::approval_progress, approvals::commands::approval_send, approvals::commands::approval_resend, approvals::commands::approval_withdraw, approvals::commands::approval_sync, approvals::commands::approval_record,
            drive::commands::drive_status, drive::commands::drive_turn_on, drive::commands::drive_sync, drive::commands::drive_turn_off, drive::commands::drive_restore_connect, drive::commands::drive_restore,
            get_recovery_options,
            request_reset_code,
            reset_with_email_code,
            reset_with_recovery_code,
            login,
            logout,
            change_password,
            update_avatar,
            update_profile,
            get_home_stats,
            get_employees,
            create_employee,
            get_holidays,
            get_locations,
            get_leave_types,
            get_dashboard_summary,
            get_notifications,
            mark_notifications,
            restore_notifications,
            get_dashboard_trends,
            update_my_details,
            set_employee_phone,
            set_employee_photo,
            get_employee_activity,
            get_employee_messages,
            get_analytics,
            export_analytics,
            preview_report,
            get_audit_logs,
            clear_list,
            get_intake,
            log_intake,
            dismiss_intake,
            get_balance_board,
            get_documents,
            add_document,
            save_document_copy,
            delete_document,
            connect::save_mail_attachment,
            get_intake_history,
            clear_intake,
            restore_intake,
            mark_mail_handled,
            get_applications,
            get_application_detail,
            validate_application,
            suggest_reporting_date,
            register_application,
            process_decision,
            cancel_application,
            amend_application,
            get_application_timeline,
            get_ledger,
            adjust_balance,
            get_absences,
            confirm_return,
            get_calendar_events,
            get_employee_profile,
            set_employee_language,
            language_sample,
            summary_cover,
            set_employee_email,
            get_advanced_stats,
            get_settings,
            save_settings,
            bulk_import_employees,
            get_email_queue,
            get_email_templates,
            update_email_template,
            process_email_queue,
            retry_failed_emails,
            send_test_email,
            test_smtp_connection,
            seed_email_templates,
            seed_locations,
            seed_holidays,
            seed_leave_types,
            export_report,
            save_cleaned_sheet,
            create_backup,
            get_auto_backup,
            save_auto_backup,
            run_auto_backup,
            list_users,
            add_user,
            set_user_active,
            reset_user_password,
            get_backup_status,
            restore_backup,
            get_accrual_status,
            set_accrual_enabled,
            run_accrual,
            run_accrual_auto,
            get_holidays_for_year,
            connect::get_message_setup,
            connect::save_sms_setup,
            connect::remove_sms_token,
            connect::save_message_options,
            connect::get_sms_account,
            connect::preview_message,
            connect::quote_message,
            connect::compose_message,
            connect::send_outbox,
            connect::queue_reminders,
            connect::get_sms_outbox,
            connect::retry_sms,
            connect::refresh_sms,
            connect::set_sms_provider,
            connect::preview_template,
            updates::get_app_info,
            updates::check_update,
            updates::install_update,
            updates::open_web_page,
            updates::report_problem,
            connect::get_google_status,
            connect::save_google_client,
            connect::google_cancel,
            connect::google_available,
            connect::link_google,
            connect::unlink_google,
            connect::google_sign_in,
            connect::connect_forms,
            connect::disconnect_forms,
            connect::set_form,
            connect::save_form_mapping,
            connect::check_form,
            connect::get_message_overview,
            connect::read_template_file,
            connect::save_templates,
            connect::delete_template,
            connect::get_inbox,
            connect::read_inbox_message,
            connect::get_inbox_server,
            connect::save_inbox_server,
            connect::check_connection,
            connect::get_my_activity,
            get_upcoming_holidays,
            save_holiday,
            delete_holiday,
            generate_holidays,
            import_holidays,
            get_leave_type_rows,
            save_leave_type,
            archive_leave_type,
        ]))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    configure(tauri::Builder::default())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let state = app.state::<DbState>();
            match db::init_db(app.handle()) {
                Ok(mut conn) => {
                    // catch up on leave accrual that fell due while the app was closed
                    if let Err(e) = accrual::run_if_enabled(&mut conn, chrono::Local::now().date_naive()) {
                        eprintln!("Leave accrual catch-up failed: {}", e);
                    }
                    if let Err(e) = accrual::grant_entitlements(&conn, chrono::Local::now().date_naive()) {
                        eprintln!("Leave entitlements could not be added: {}", e);
                    }
                    state.attach(conn);
                }
                Err(e) => {
                    eprintln!("Database init failed: {}", e);
                    if let Ok(mut guard) = state.init_error.lock() {
                        *guard = Some(e);
                    }
                }
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Likizo");
}
