//! Commands for the message suite and Google. Each one reads what it needs, lets go of the database,
//! talks to the network, then records what happened.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use tauri::Manager;

use crate::google::{self, ClientConfig, Endpoints};
use crate::messaging::{self, put_setting, setting};
use crate::{auth, email, forms, hub, inbox, session, sms, DbState, State};

/// Only one browser sign-in at a time, and it can be cancelled.
#[derive(Default)]
pub struct GoogleFlow {
    busy: AtomicBool,
    cancel: Arc<AtomicBool>,
}

fn err(e: impl std::fmt::Display) -> String { e.to_string() }

pub(crate) async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(err)?
}

// ------------------------------------------------------------- messages
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageSetup {
    sms: messaging::SmsSetup,
    options: messaging::Options,
    departments: Vec<String>,
    email_ready: bool,
}

#[tauri::command]
pub fn get_message_setup(state: State<'_>) -> Result<MessageSetup, String> {
    state.read(|c| {
        messaging::ensure_sms_templates(c)?;
        Ok(MessageSetup { sms: messaging::sms_setup(c), options: messaging::options(c), departments: messaging::departments(c)?, email_ready: email::load_smtp_config(c).is_ok() })
    })
}

#[tauri::command]
pub fn save_sms_setup(state: State<'_>, provider: String, token: String, sender: String) -> Result<(), String> {
    state.read(|c| messaging::save_sms_setup(c, &provider, &token, &sender))
}

#[tauri::command]
pub fn remove_sms_token(state: State<'_>, provider: String) -> Result<(), String> {
    state.read(|c| messaging::remove_sms_token(c, &provider))
}

#[tauri::command]
pub fn set_sms_provider(state: State<'_>, provider: String) -> Result<(), String> {
    state.read(|c| messaging::set_provider(c, &provider))
}

#[tauri::command]
pub fn save_message_options(state: State<'_>, options: messaging::Options) -> Result<(), String> {
    state.read(|c| messaging::save_options(c, &options))
}

#[derive(Serialize)]
pub struct SmsAccount { balance: Option<sms::Balance>, senders: Vec<String> }

#[tauri::command]
pub async fn get_sms_account<R: tauri::Runtime>(app: tauri::AppHandle<R>, provider: String) -> Result<SmsAccount, String> {
    let client = app.state::<DbState>().read(|c| messaging::client_for(c, &provider))?;
    blocking(move || {
        let senders = client.senders().map_err(|e| e.message().to_string())?;
        let balance = client.balance().ok();
        Ok(SmsAccount { balance, senders })
    }).await
}

#[tauri::command]
pub fn preview_message(state: State<'_>, draft: messaging::Draft) -> Result<messaging::Preview, String> {
    state.read(|c| messaging::preview(c, &draft))
}

/// What the SMS would cost. With names in the text the first person's wording stands for everyone.
#[tauri::command]
pub async fn quote_message<R: tauri::Runtime>(app: tauri::AppHandle<R>, draft: messaging::Draft) -> Result<sms::Quote, String> {
    let (client, from, preview) = app.state::<DbState>().read(|c| Ok((messaging::client(c)?, messaging::sender(c)?, messaging::preview(c, &draft)?)))?;
    if preview.numbers.is_empty() || preview.sample_sms.trim().is_empty() { return Err("There is no SMS to price yet.".into()); }
    blocking(move || {
        let mut total = sms::Quote::default();
        for chunk in preview.numbers.chunks(sms::MAX_RECIPIENTS) {
            let q = client.quote(&from, &preview.sample_sms, chunk).map_err(|e| e.message().to_string())?;
            total.recipient_count += q.recipient_count;
            total.duplicates_removed += q.duplicates_removed;
            total.sms_units += q.sms_units;
            total.cost_tzs += q.cost_tzs;
            total.segments = q.segments;
        }
        Ok(total)
    }).await
}

#[tauri::command]
pub fn compose_message(state: State<'_>, draft: messaging::Draft) -> Result<messaging::Queued, String> {
    state.write(|c| messaging::compose(c, &draft))
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SendReport {
    emails_sent: usize,
    emails_failed: usize,
    sms: messaging::SmsSummary,
    errors: Vec<String>,
}

/// Sends what is waiting. `application_id` limits it to one leave record; `automatic` is the send that
/// follows a change, which only covers leave and reminder messages and respects the setting.
#[tauri::command]
pub async fn send_outbox<R: tauri::Runtime>(app: tauri::AppHandle<R>, application_id: Option<String>, automatic: bool) -> Result<SendReport, String> {
    // the screen may name the record by its reference (LV-…), which is all a new registration returns
    let record = match &application_id {
        Some(given) => Some(app.state::<DbState>().read(|c| c.query_row("SELECT id FROM applications WHERE id = ?1 OR reference = ?1", params![given], |r| r.get::<_, String>(0)).map_err(|_| "Unknown record.".to_string()))?),
        None => None,
    };
    let only: Option<Vec<String>> = match (&record, automatic) {
        (Some(id), _) => Some(vec![format!("%:{}", id)]),
        (None, true) => Some(["Return Reminder:%", "sms:Return Reminder:%", "Overdue Return:%"].map(String::from).to_vec()),
        (None, false) => None,
    };
    let mut report = SendReport::default();
    let (mail, texts, blocked) = {
        let state = app.state::<DbState>();
        state.require_user()?;
        state.read(|c| {
            if automatic && !messaging::options(c).send_automatically { return Ok((None, None, vec![])); }
            // when someone presses Send, say why waiting messages cannot go
            let mut blocked = vec![];
            let waiting = |sql: &str| c.query_row(sql, [], |r| r.get::<_, i64>(0)).map_err(err);
            if !automatic {
                if let Err(e) = email::load_smtp_config(c) { if waiting("SELECT COUNT(*) FROM email_queue WHERE status = 'queued' AND deleted_at IS NULL")? > 0 { blocked.push(e); } }
                if let Err(e) = messaging::client(c) { if waiting("SELECT COUNT(*) FROM messages WHERE status = 'queued'")? > 0 { blocked.push(e); } }
            }
            let mail = match email::load_smtp_config(c) {
                Ok(cfg) => Some((cfg, email::take_queued_matching(c, only.as_deref())?)),
                Err(_) => None,
            };
            let texts = match messaging::client(c) {
                Ok(client) => Some((client, messaging::take_sms(c, only.as_deref())?)),
                Err(_) => None,
            };
            Ok((mail, texts, blocked))
        })?
    };
    report.errors.extend(blocked);
    if let Some((cfg, queued)) = mail.filter(|(_, q)| !q.is_empty()) {
        let results = blocking(move || Ok(email::deliver(&cfg, queued))).await?;
        let summary = app.state::<DbState>().read(|c| email::record_results(c, &results))?;
        report.emails_sent = summary.sent;
        report.emails_failed = summary.failed;
        report.errors.extend(summary.errors);
    }
    if let Some((client, batches)) = texts.filter(|(_, b)| !b.is_empty()) {
        let results = blocking(move || Ok(messaging::deliver_sms(client.as_ref(), batches))).await?;
        report.sms = app.state::<DbState>().read(|c| messaging::record_sms(c, &results))?;
        report.errors.extend(report.sms.errors.clone());
    }
    Ok(report)
}

#[tauri::command]
pub fn queue_reminders(state: State<'_>) -> Result<messaging::Reminders, String> {
    state.write(|c| messaging::queue_reminders(c, chrono::Local::now().date_naive()))
}

#[tauri::command]
pub fn get_sms_outbox(state: State<'_>) -> Result<Vec<messaging::SmsRow>, String> {
    state.read(messaging::sms_outbox)
}

#[tauri::command]
pub fn retry_sms(state: State<'_>) -> Result<usize, String> {
    state.read(messaging::retry_sms)
}

/// Asks each provider how the texts it took are getting on. Works for both, whichever is switched on.
#[tauri::command]
pub async fn refresh_sms<R: tauri::Runtime>(app: tauri::AppHandle<R>) -> Result<usize, String> {
    let (clients, pending) = app.state::<DbState>().read(|c| {
        let pending = messaging::pending_sms(c)?;
        let clients: Vec<_> = [sms::WESEND, sms::NJIWA].iter().filter_map(|p| messaging::client_for(c, p).ok()).collect();
        Ok((clients, pending))
    })?;
    let found = blocking(move || {
        let mut found: Vec<messaging::Checked> = vec![];
        let mut problem = None;
        let mut down: Vec<&str> = vec![];
        for (provider, id) in pending {
            let Some(client) = clients.iter().find(|c| c.id() == provider && !down.contains(&c.id())) else { continue };
            match client.submission(&id) {
                Ok(s) => found.push(messaging::Checked { provider, id, found: s }),
                Err(e) => { problem = Some(e.message().to_string()); down.push(client.id()); }
            }
        }
        match problem { Some(e) if found.is_empty() => Err(e), _ => Ok(found) }
    }).await?;
    app.state::<DbState>().read(|c| messaging::record_statuses(c, &found))
}

#[derive(Serialize)]
pub struct TemplatePreview { subject: String, html: String }

/// A template filled with made-up details, with the organisation's logo as the email will show it.
#[tauri::command]
pub fn preview_template(state: State<'_>, tpl: email::EmailTemplate) -> Result<TemplatePreview, String> {
    state.read(|c| {
        let vars: Vec<(&str, String)> = [
            ("employee_name", "Asha Juma"), ("approver_name", "HR Officer"), ("reference", "LV-2027-000012"), ("leave_type", "Annual"),
            ("start_date", "5 Apr 2027"), ("end_date", "9 Apr 2027"), ("reporting_date", "12 Apr 2027"), ("days", "5"),
            ("decision_reason", "The office is short-staffed that week."), ("system_name", "Likizo"),
        ].into_iter().map(|(k, v)| (k, v.to_string())).chain([("company", setting(c, "org_name"))]).collect();
        let subject = email::render(&tpl.subject, &vars, false);
        let body = email::render_body(&tpl.body_text, &vars);
        let logo = setting(c, "org_logo");
        let logo = if logo.starts_with("data:image/") && !logo.contains('"') { format!("<p><img src=\"{}\" alt=\"\" style=\"max-height:64px\"></p>", logo) } else { String::new() };
        Ok(TemplatePreview { subject, html: format!("{}{}", logo, body) })
    })
}

// --------------------------------------------------------------- Google
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GoogleStatus {
    client_id: String,
    has_secret: bool,
    ready: bool,
    built_in: bool,
    linked_email: Option<String>,
    forms_email: Option<String>,
    form: Option<forms::Form>,
    mapping: forms::Mapping,
    last_check: Option<String>,
}

fn some(s: String) -> Option<String> { (!s.is_empty()).then_some(s) }

/// The Google project built into this copy, given when the app is built.
pub(crate) fn built_in_client() -> Option<ClientConfig> {
    let id = option_env!("LIKIZO_GOOGLE_CLIENT_ID").unwrap_or("").trim();
    let secret = option_env!("LIKIZO_GOOGLE_CLIENT_SECRET").unwrap_or("").trim();
    (!id.is_empty() && !secret.is_empty()).then(|| ClientConfig { id: id.into(), secret: secret.into() })
}

/// A project typed into Settings wins over the built-in one.
pub(crate) fn client_config(c: &rusqlite::Connection) -> Result<ClientConfig, String> {
    let (id, secret) = (setting(c, "google_client_id"), setting(c, "google_client_secret"));
    if !id.is_empty() && !secret.is_empty() { return Ok(ClientConfig { id, secret }); }
    built_in_client().ok_or_else(|| "Add your Google client ID and secret under Settings, Google.".into())
}

fn stored_form(c: &rusqlite::Connection) -> Option<forms::Form> { serde_json::from_str(&setting(c, "google_form")).ok() }
fn stored_mapping(c: &rusqlite::Connection) -> forms::Mapping { serde_json::from_str(&setting(c, "google_form_map")).unwrap_or_default() }

#[tauri::command]
pub fn get_google_status(state: State<'_>) -> Result<GoogleStatus, String> {
    let user_id = state.require_user()?;
    state.read(|c| {
        let linked: Option<String> = c.query_row("SELECT google_email FROM users WHERE id = ?1 AND google_sub IS NOT NULL", params![user_id], |r| r.get(0)).optional().map_err(err)?.flatten();
        Ok(GoogleStatus {
            client_id: setting(c, "google_client_id"), has_secret: !setting(c, "google_client_secret").is_empty(), linked_email: linked,
            ready: client_config(c).is_ok(), built_in: built_in_client().is_some() && setting(c, "google_client_id").is_empty(),
            forms_email: some(setting(c, "google_forms_email")).filter(|_| !setting(c, "google_refresh_token").is_empty()),
            form: stored_form(c), mapping: stored_mapping(c), last_check: some(setting(c, "google_form_last_check")),
        })
    })
}

#[tauri::command]
pub fn save_google_client(state: State<'_>, client_id: String, client_secret: String) -> Result<(), String> {
    let (id, secret) = (client_id.trim(), client_secret.trim());
    if !id.is_empty() && !id.ends_with(".apps.googleusercontent.com") { return Err("A Google client ID ends in .apps.googleusercontent.com.".into()); }
    state.read(|c| {
        // access given to one Google project is no use to another
        if id != setting(c, "google_client_id") { put_setting(c, "google_refresh_token", "")?; put_setting(c, "google_client_secret", "")?; }
        put_setting(c, "google_client_id", id)?;
        if !secret.is_empty() { put_setting(c, "google_client_secret", secret)?; }
        Ok(())
    })
}

/// Runs the browser round trip, one at a time.
async fn browser_flow<R: tauri::Runtime>(app: &tauri::AppHandle<R>, client: ClientConfig, scopes: &'static str, offline: bool) -> Result<(google::Tokens, String), String> {
    let cancel = {
        let flow = app.state::<GoogleFlow>();
        if flow.busy.swap(true, Ordering::SeqCst) { return Err("A Google window is already open. Finish there, or cancel.".into()); }
        flow.cancel.store(false, Ordering::SeqCst);
        flow.cancel.clone()
    };
    let result = blocking(move || {
        google::authorize(&Endpoints::default(), &client, scopes, offline, Duration::from_secs(180), &cancel, |url| {
            open::that_detached(url).map_err(|e| format!("Could not open your browser: {}", e))
        })
    }).await;
    app.state::<GoogleFlow>().busy.store(false, Ordering::SeqCst);
    result
}

/// Lasting access to the files Likizo puts in a Drive, and the account's address.
pub(crate) async fn drive_access<R: tauri::Runtime>(app: &tauri::AppHandle<R>, client: ClientConfig) -> Result<(String, String), String> {
    let (tokens, nonce) = browser_flow(app, client.clone(), google::CREATE_SCOPES, true).await?;
    if !tokens.scope.is_empty() && !tokens.scope.contains("drive.file") { return Err("Google did not give access to Drive. Try again and leave the Drive box ticked.".into()); }
    let refresh = tokens.refresh_token.clone().ok_or("Google did not give lasting access. Try again.")?;
    let who = google::identity(tokens.id_token.as_deref().unwrap_or(""), &client.id, &nonce, chrono::Utc::now().timestamp())?;
    Ok((refresh, who.email))
}

#[tauri::command]
pub fn google_cancel(flow: tauri::State<'_, GoogleFlow>) {
    flow.cancel.store(true, Ordering::SeqCst);
}

/// Whether the sign-in screen should offer Google at all.
#[tauri::command]
pub fn google_available(state: State<'_>) -> Result<bool, String> {
    state.read(|c| {
        let linked: i64 = c.query_row("SELECT COUNT(*) FROM users WHERE google_sub IS NOT NULL AND active = 1", [], |r| r.get(0)).map_err(err)?;
        Ok(linked > 0 && client_config(c).is_ok())
    })
}

/// Ties a Google account to the signed-in person. The password is asked first, so an unattended screen
/// cannot be used to add someone else's account.
#[tauri::command]
pub async fn link_google<R: tauri::Runtime>(app: tauri::AppHandle<R>, password: String) -> Result<String, String> {
    let (user_id, client) = {
        let state = app.state::<DbState>();
        let user_id = state.require_user()?;
        let client = state.read(|c| { auth::confirm_password(c, &user_id, &password)?; client_config(c) })?;
        (user_id, client)
    };
    let (tokens, nonce) = browser_flow(&app, client.clone(), google::SIGN_IN_SCOPES, false).await?;
    let who = google::identity(tokens.id_token.as_deref().unwrap_or(""), &client.id, &nonce, chrono::Utc::now().timestamp())?;
    let state = app.state::<DbState>();
    // the screen may have been signed out while the browser was open
    if state.user_id().as_deref() != Some(user_id.as_str()) { return Err(session::NOT_SIGNED_IN.into()); }
    state.read(|c| link(c, &user_id, &who))?;
    Ok(who.email)
}

pub fn link(c: &rusqlite::Connection, user_id: &str, who: &google::Identity) -> Result<(), String> {
    c.execute("UPDATE users SET google_sub = ?1, google_email = ?2 WHERE id = ?3", params![who.sub, who.email, user_id]).map_err(|_| "That Google account is linked to another Likizo account.".to_string())?;
    Ok(())
}

#[tauri::command]
pub fn unlink_google(state: State<'_>) -> Result<(), String> {
    let user_id = state.require_user()?;
    state.read(|c| c.execute("UPDATE users SET google_sub = NULL, google_email = NULL WHERE id = ?1", params![user_id]).map(|_| ()).map_err(err))
}

/// The account already linked to this Google identity. Email addresses are never used to match.
pub fn account_for(c: &rusqlite::Connection, who: &google::Identity) -> Result<auth::AuthResponse, String> {
    c.query_row("SELECT id, full_name, role, avatar FROM users WHERE google_sub = ?1 AND active = 1", params![who.sub],
        |r| Ok(auth::AuthResponse { user_id: r.get(0)?, full_name: r.get(1)?, role: r.get(2)?, avatar: r.get(3)? }))
        .map_err(|_| "That Google account is not linked. Sign in with your password, then link it on your profile.".to_string())
}

#[tauri::command]
pub async fn google_sign_in<R: tauri::Runtime>(app: tauri::AppHandle<R>) -> Result<auth::AuthResponse, String> {
    let client = app.state::<DbState>().read(client_config)?;
    let (tokens, nonce) = browser_flow(&app, client.clone(), google::SIGN_IN_SCOPES, false).await?;
    let who = google::identity(tokens.id_token.as_deref().unwrap_or(""), &client.id, &nonce, chrono::Utc::now().timestamp())?;
    let state = app.state::<DbState>();
    let response = state.read(|c| {
        let res = account_for(c, &who)?;
        session::record_actor(c, Some(&res.user_id))?;
        Ok(res)
    })?;
    state.set_user(Some(response.user_id.clone()));
    Ok(response)
}

#[tauri::command]
pub async fn connect_forms<R: tauri::Runtime>(app: tauri::AppHandle<R>) -> Result<String, String> {
    let client = { let state = app.state::<DbState>(); state.require_user()?; state.read(client_config)? };
    let (tokens, nonce) = browser_flow(&app, client.clone(), google::FORMS_SCOPES, true).await?;
    if !tokens.scope.contains("forms.responses.readonly") || !tokens.scope.contains("forms.body.readonly") {
        return Err("Google was not allowed to share the form. Connect again and tick both Google Forms boxes.".into());
    }
    let refresh = tokens.refresh_token.clone().ok_or("Google did not give lasting access. Try connecting again.")?;
    let who = google::identity(tokens.id_token.as_deref().unwrap_or(""), &client.id, &nonce, chrono::Utc::now().timestamp())?;
    app.state::<DbState>().read(|c| { put_setting(c, "google_refresh_token", &refresh)?; put_setting(c, "google_forms_email", &who.email) })?;
    Ok(who.email)
}

#[tauri::command]
pub fn disconnect_forms(state: State<'_>) -> Result<(), String> {
    state.read(|c| {
        for key in ["google_refresh_token", "google_forms_email", "google_form", "google_form_map", "google_form_last_check"] { put_setting(c, key, "")?; }
        Ok(())
    })
}

fn forms_access(c: &rusqlite::Connection) -> Result<(ClientConfig, String), String> {
    let token = setting(c, "google_refresh_token");
    if token.is_empty() { return Err("Connect Google Forms first.".into()); }
    Ok((client_config(c)?, token))
}

/// Makes the leave form in the officer's own Google account and connects it, ready to share.
#[tauri::command]
pub async fn create_leave_form<R: tauri::Runtime>(app: tauri::AppHandle<R>, template: Option<String>) -> Result<String, String> {
    let template = template.unwrap_or_else(|| "leave".into());
    if !forms::TEMPLATES.contains(&template.as_str()) { return Err("Likizo does not have that form.".into()); }
    let connects = forms::feeds_intake(&template);
    let (client, organisation, hr_email, types) = {
        let state = app.state::<DbState>();
        state.require_user()?;
        state.read(|c| {
            let types: Vec<String> = crate::catalog::get_leave_types(c)?.into_iter().map(|t| t.name).collect();
            Ok((client_config(c)?, setting(c, "org_name"), setting(c, "org_email"), types))
        })?
    };
    let (tokens, nonce) = browser_flow(&app, client.clone(), google::CREATE_SCOPES, connects).await?;
    if !tokens.scope.split(' ').any(|s| s.ends_with("/auth/drive.file")) {
        return Err("Google was not allowed to make the form. Try again and tick the box for files used with this app.".into());
    }
    if !connects {
        // only made, not connected: the leave form already in use stays as it is
        let access = tokens.access_token.clone();
        let form = blocking(move || forms::create_form(&Endpoints::default().forms, &access, &template, &forms::Plan { organisation: &organisation, hr_email: &hr_email, leave_types: &types })).await?;
        return Ok(form.link);
    }
    let refresh = tokens.refresh_token.clone().ok_or("Google did not give lasting access. Try again.")?;
    let who = google::identity(tokens.id_token.as_deref().unwrap_or(""), &client.id, &nonce, chrono::Utc::now().timestamp())?;
    let access = tokens.access_token.clone();
    let form = blocking(move || forms::create_form(&Endpoints::default().forms, &access, &template, &forms::Plan { organisation: &organisation, hr_email: &hr_email, leave_types: &types })).await?;
    app.state::<DbState>().read(|c| {
        put_setting(c, "google_refresh_token", &refresh)?;
        put_setting(c, "google_forms_email", &who.email)?;
        put_setting(c, "google_form_map", &serde_json::to_string(&forms::guess(&form.questions)).map_err(err)?)?;
        put_setting(c, "google_form_last_check", "")?;
        put_setting(c, "google_form", &serde_json::to_string(&form).map_err(err)?)
    })?;
    Ok(form.link)
}

#[tauri::command]
pub async fn set_form<R: tauri::Runtime>(app: tauri::AppHandle<R>, address: String) -> Result<(), String> {
    let id = forms::form_id(&address)?;
    let (client, refresh) = app.state::<DbState>().read(forms_access)?;
    let form = blocking(move || {
        let ep = Endpoints::default();
        forms::fetch_form(&ep.forms, &id, &google::refresh(&ep, &client, &refresh)?)
    }).await?;
    app.state::<DbState>().read(|c| {
        if stored_form(c).map(|f| f.id) != Some(form.id.clone()) {
            put_setting(c, "google_form_map", &serde_json::to_string(&forms::guess(&form.questions)).map_err(err)?)?;
            put_setting(c, "google_form_last_check", "")?;
        }
        put_setting(c, "google_form", &serde_json::to_string(&form).map_err(err)?)
    })
}

fn check_mapping(m: &forms::Mapping) -> Result<(), String> {
    if m.start.is_empty() || m.end.is_empty() { return Err("Choose which questions hold the start and end dates.".into()); }
    Ok(())
}

#[tauri::command]
pub fn save_form_mapping(state: State<'_>, mapping: forms::Mapping) -> Result<(), String> {
    check_mapping(&mapping)?;
    state.read(|c| put_setting(c, "google_form_map", &serde_json::to_string(&mapping).map_err(err)?))
}

#[tauri::command]
pub async fn check_form<R: tauri::Runtime>(app: tauri::AppHandle<R>) -> Result<forms::Imported, String> {
    let (client, refresh, form, mapping) = {
        let state = app.state::<DbState>();
        state.require_user()?;
        state.read(|c| {
            let (client, refresh) = forms_access(c)?;
            Ok((client, refresh, stored_form(c).ok_or("Choose a form under Settings, Google.")?, stored_mapping(c)))
        })?
    };
    check_mapping(&mapping)?;
    let id = form.id.clone();
    let responses = blocking(move || {
        let ep = Endpoints::default();
        forms::fetch_responses(&ep.forms, &id, &google::refresh(&ep, &client, &refresh)?)
    }).await?;
    app.state::<DbState>().write(|c| {
        let result = forms::import(c, &form.id, &mapping, &responses)?;
        put_setting(c, "google_form_last_check", &chrono::Utc::now().to_rfc3339())?;
        Ok(result)
    })
}

// ------------------------------------------------------------ hub and inbox
#[tauri::command]
pub fn get_message_overview(state: State<'_>) -> Result<hub::Overview, String> {
    state.read(|c| {
        messaging::ensure_sms_templates(c)?;
        hub::overview(c, chrono::Utc::now().date_naive())
    })
}

#[tauri::command]
pub fn read_template_file(state: State<'_>, text: String, file_name: String, sms: bool) -> Result<Vec<hub::Incoming>, String> {
    state.read(|c| hub::read_templates(c, &text, &file_name, sms))
}

#[tauri::command]
pub fn save_templates(state: State<'_>, templates: Vec<hub::Incoming>, sms: bool) -> Result<usize, String> {
    state.write(|c| hub::save_templates(c, templates, sms))
}

#[tauri::command]
pub fn delete_template(state: State<'_>, id: String) -> Result<(), String> {
    state.read(|c| hub::delete_template(c, &id))
}

#[tauri::command]
pub async fn get_inbox<R: tauri::Runtime>(app: tauri::AppHandle<R>) -> Result<Vec<inbox::Summary>, String> {
    let cfg = app.state::<DbState>().read(inbox::config)?;
    let mut list = blocking(move || inbox::list(&cfg)).await?;
    app.state::<DbState>().read(|c| { inbox::match_senders(c, &mut list)?; inbox::track_leave_mail(c, &mut list) })?;
    Ok(list)
}

#[tauri::command]
pub async fn read_inbox_message<R: tauri::Runtime>(app: tauri::AppHandle<R>, uid: u32) -> Result<inbox::Full, String> {
    let cfg = app.state::<DbState>().read(inbox::config)?;
    let mut full = blocking(move || inbox::read(&cfg, uid)).await?;
    app.state::<DbState>().read(|c| { let one = std::slice::from_mut(&mut full.summary); inbox::match_senders(c, one)?; inbox::track_leave_mail(c, one) })?;
    Ok(full)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn save_mail_attachment<R: tauri::Runtime>(app: tauri::AppHandle<R>, uid: u32, index: usize, message_key: String, employee_id: String, application_id: Option<String>, kind: String) -> Result<String, String> {
    app.state::<DbState>().require_user()?;
    let cfg = app.state::<DbState>().read(inbox::config)?;
    let (name, data) = blocking(move || inbox::attachment(&cfg, uid, index, &message_key)).await?;
    app.state::<DbState>().read(|c| crate::documents::add(c, &crate::documents::NewDocument {
        employee_id: &employee_id, application_id: application_id.as_deref(), name: &name, kind: &kind, note: "", source: "Email", data: &data,
    }))?;
    Ok(name)
}

#[derive(Serialize)]
pub struct InboxServer { host: String, port: String, usual: String }

#[tauri::command]
pub fn get_inbox_server(state: State<'_>) -> Result<InboxServer, String> {
    state.read(|c| Ok(InboxServer { host: setting(c, "imap_host"), port: setting(c, "imap_port"), usual: inbox::inbox_host(&setting(c, "smtp_host")) }))
}

/// The mail password is sent to whatever server is named here, so naming one needs the account password.
#[tauri::command]
pub fn save_inbox_server(state: State<'_>, host: String, port: String, password: String) -> Result<(), String> {
    let user_id = state.require_user()?;
    let (host, port) = (host.trim().to_ascii_lowercase(), port.trim().to_string());
    if !host.is_empty() && !host.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-') { return Err("Enter a server name such as imap.example.com.".into()); }
    if !port.is_empty() && port.parse::<u16>().map_or(true, |p| p == 0) { return Err("The port must be a number between 1 and 65535.".into()); }
    state.read(|c| {
        auth::confirm_password(c, &user_id, &password)?;
        put_setting(c, "imap_host", &host)?;
        put_setting(c, "imap_port", &port)
    })
}

#[tauri::command]
pub async fn check_connection() -> Result<bool, String> {
    blocking(|| Ok(hub::online(&hub::public_addresses(), Duration::from_secs(3)))).await
}

#[tauri::command]
pub fn get_my_activity(state: State<'_>) -> Result<hub::Activity, String> {
    let user_id = state.require_user()?;
    state.read(|c| hub::activity(c, &user_id))
}
