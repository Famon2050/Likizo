//! Approvals as the screens see them. The database is never held while the network is in use.
use tauri::{AppHandle, Manager, Runtime};

use super::*;
use crate::connect::blocking;
use crate::{auth, DbState, State};

async fn remote(account: Account, action: &'static str, body: Value) -> Result<Value, String> {
    blocking(move || call(SERVER, &account, action, body)).await
}

fn connected<R: Runtime>(app: &AppHandle<R>) -> Result<Account, String> {
    app.state::<DbState>().read(|c| account(c).ok_or_else(|| "Connect approvals first, under Settings, Approvals.".into()))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View { connected: bool, channels: Vec<String>, setup: Setup, departments: Vec<String> }

#[tauri::command]
pub fn approval_view(state: State<'_>) -> Result<View, String> {
    state.read(|c| {
        let mut q = c.prepare("SELECT DISTINCT TRIM(department) FROM employees WHERE deleted_at IS NULL AND TRIM(COALESCE(department, '')) <> '' ORDER BY 1").map_err(err)?;
        let departments = q.query_map([], |r| r.get(0)).map_err(err)?.collect::<Result<Vec<String>, _>>().map_err(err)?;
        Ok(View { connected: account(c).is_some(), channels: load(c, "approval_channels"), setup: setup(c), departments })
    })
}

#[tauri::command]
pub async fn approval_connect<R: Runtime>(app: AppHandle<R>, setup_code: String, password: String) -> Result<(), String> {
    let user = app.state::<DbState>().require_user()?;
    let (new, name) = app.state::<DbState>().read(|c| {
        auth::confirm_password(c, &user, &password)?;
        Ok((account(c).unwrap_or_else(new_account), setting(c, "org_name")))
    })?;
    let name = if name.trim().is_empty() { "Our organisation".to_string() } else { name };
    let got = remote(new.clone(), "register", json!({ "setupCode": setup_code.trim(), "name": name })).await?;
    app.state::<DbState>().read(|c| {
        put(c, "approval_org", &new.org)?;
        put(c, "approval_secret", &new.secret)?;
        save(c, "approval_channels", &got["channels"])
    })
}

#[tauri::command]
pub fn approval_save_setup(state: State<'_>, setup: Setup, password: String) -> Result<(), String> {
    let user = state.require_user()?;
    // who may approve leave is as sensitive as a password
    state.read(|c| { auth::confirm_password(c, &user, &password)?; save_setup(c, setup) })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress { connected: bool, chain: Vec<Approver>, track: Option<Track> }

#[tauri::command]
pub fn approval_progress(state: State<'_>, application_id: String) -> Result<Progress, String> {
    state.read(|c| Ok(Progress { connected: account(c).is_some(), chain: chain(c, &application_id), track: tracks(c).remove(&application_id) }))
}

#[derive(Serialize)]
pub struct Sent { link: String, sent: bool }

fn keep<R: Runtime>(app: &AppHandle<R>, application: &str, change: impl FnOnce(&mut Track)) -> Result<(), String> {
    app.state::<DbState>().read(|c| {
        let mut all = tracks(c);
        change(all.entry(application.to_string()).or_default());
        save_tracks(c, &all)
    })
}

#[tauri::command]
pub async fn approval_send<R: Runtime>(app: AppHandle<R>, application_id: String, note: String) -> Result<Sent, String> {
    app.state::<DbState>().require_user()?;
    let account = connected(&app)?;
    let (card, people, basis) = app.state::<DbState>().read(|c| Ok((card(c, &application_id, &note)?, chain(c, &application_id), basis(c, &application_id))))?;
    if people.is_empty() { return Err("No approver is set for this department. Add one under Settings, Approvals.".into()); }
    let got = remote(account, "send", json!({ "ref": application_id, "card": card, "chain": people })).await?;
    let sent = Sent { link: got["link"].as_str().unwrap_or_default().into(), sent: got["sent"].as_bool().unwrap_or(false) };
    keep(&app, &application_id, |t| *t = Track { status: "open".into(), steps: people.len(), waiting_on: people[0].name.clone(), link: sent.link.clone(), basis, ..Track::default() })?;
    Ok(sent)
}

#[tauri::command]
pub async fn approval_resend<R: Runtime>(app: AppHandle<R>, application_id: String) -> Result<Sent, String> {
    app.state::<DbState>().require_user()?;
    let got = remote(connected(&app)?, "resend", json!({ "ref": application_id })).await?;
    let sent = Sent { link: got["link"].as_str().unwrap_or_default().into(), sent: got["sent"].as_bool().unwrap_or(false) };
    keep(&app, &application_id, |t| { t.link = sent.link.clone(); t.expired = false; })?;
    Ok(sent)
}

#[tauri::command]
pub async fn approval_withdraw<R: Runtime>(app: AppHandle<R>, application_id: String) -> Result<(), String> {
    app.state::<DbState>().require_user()?;
    remote(connected(&app)?, "withdraw", json!({ "ref": application_id })).await?;
    keep(&app, &application_id, |t| { t.status = "withdrawn".into(); t.settled = true; })
}

#[tauri::command]
pub fn approval_record(state: State<'_>, application_id: String, decision: String, from: String, note: String) -> Result<(), String> {
    state.require_user()?;
    state.write(|c| record(c, &application_id, &decision, &from, &note))
}

/// Collects answers. Returns the leave records decided just now, so their notices can be sent.
#[tauri::command]
pub async fn approval_sync<R: Runtime>(app: AppHandle<R>) -> Result<Vec<String>, String> {
    app.state::<DbState>().require_user()?;
    let Some((account, waiting)) = app.state::<DbState>().read(|c| Ok(account(c).map(|a| (a, tracks(c).values().any(|t| !t.settled)))))? else { return Ok(vec![]) };
    // nothing out, nothing to ask
    if !waiting { return Ok(vec![]); }
    let got = remote(account.clone(), "poll", json!({})).await?;
    let remotes: Vec<Remote> = serde_json::from_value(got["requests"].clone()).map_err(err)?;
    let (decided, stale) = app.state::<DbState>().write(|c| apply(c, &remotes))?;
    for application in stale { let _ = remote(account.clone(), "withdraw", json!({ "ref": application })).await; }
    Ok(decided)
}
