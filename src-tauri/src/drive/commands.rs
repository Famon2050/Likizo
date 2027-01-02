//! The Drive copy as the screens see it. The database is never held while the network is in use.
use tauri::{AppHandle, Manager, Runtime};

use super::*;
use crate::connect::{self, blocking};
use crate::DbState;

fn scratch<R: Runtime>(app: &AppHandle<R>) -> Result<std::path::PathBuf, String> {
    Ok(app.path().app_cache_dir().map_err(err)?.join("drive"))
}

/// One upload, if one is due.
async fn run<R: Runtime>(app: &AppHandle<R>, force: bool, first: bool) -> Result<Status, String> {
    let dir = scratch(app)?;
    let state = app.state::<DbState>();
    let Some((job, client)) = state.read(|c| Ok(prepare(c, &dir, force)?.map(|j| (j, connect::client_config(c)))))? else { return state.read(|c| Ok(status(c))) };
    let seen = job.seen.clone();
    let result = match client {
        Ok(client) => blocking(move || {
            let token = crate::google::refresh(&crate::google::Endpoints::default(), &client, &job.refresh_token)?;
            upload(&Drive::new(Endpoints::default(), &token), &job, first)
        }).await,
        Err(e) => Err(e),
    };
    app.state::<DbState>().read(|c| { finished(c, &seen, &result)?; Ok(status(c)) })
}

#[tauri::command]
pub fn drive_status(state: crate::State<'_>) -> Result<Status, String> { state.read(|c| Ok(status(c))) }

/// Asks Google for access, switches the copy on and sends the first one. Returns the recovery code.
#[tauri::command]
pub async fn drive_turn_on<R: Runtime>(app: AppHandle<R>, password: String) -> Result<String, String> {
    let user = app.state::<DbState>().require_user()?;
    let client = app.state::<DbState>().read(|c| { auth::confirm_password(c, &user, &password)?; connect::client_config(c) })?;
    if password.chars().count() < 10 { return Err("This password protects the Drive copy, so it needs at least 10 characters. Change it under Profile first.".into()); }
    let (refresh, email) = connect::drive_access(&app, client).await?;
    let device = app.state::<DbState>().read(|c| Ok(setting(c, "drive_device")))?;
    let (config, token) = (app.state::<DbState>().read(connect::client_config)?, refresh.clone());
    let taken = blocking(move || {
        let access = crate::google::refresh(&crate::google::Endpoints::default(), &config, &token)?;
        occupied(&device, &Drive::new(Endpoints::default(), &access))
    }).await?;
    if taken { return Err(OCCUPIED.into()); }
    let code = app.state::<DbState>().read(|c| turn_on(c, &user, &password, &refresh, &email))?;
    // a failure here is shown on the card and retried; the code must still reach the person
    let _ = run(&app, true, true).await;
    Ok(code)
}

#[tauri::command]
pub async fn drive_sync<R: Runtime>(app: AppHandle<R>, force: bool) -> Result<Status, String> {
    app.state::<DbState>().require_user()?;
    run(&app, force, false).await
}

#[tauri::command]
pub fn drive_turn_off(state: crate::State<'_>, password: String) -> Result<(), String> {
    let user = state.require_user()?;
    state.read(|c| { auth::confirm_password(c, &user, &password)?; turn_off(c) })
}

/// Google access kept in memory between connecting and restoring on a new computer.
#[derive(Default)]
pub struct Pending(std::sync::Mutex<Option<(String, String)>>);

/// Restoring from Drive before anyone can sign in. Returns the Google address that was connected.
#[tauri::command]
pub async fn drive_restore_connect<R: Runtime>(app: AppHandle<R>) -> Result<String, String> {
    crate::may_restore_at_start(&app.state::<DbState>())?;
    let client = app.state::<DbState>().read(connect::client_config).or_else(|_| connect::built_in_client().ok_or("This copy of Likizo was built without Google access.".to_string()))?;
    let (refresh, email) = connect::drive_access(&app, client).await?;
    *app.state::<Pending>().0.lock().map_err(err)? = Some((refresh, email.clone()));
    Ok(email)
}

#[tauri::command]
pub async fn drive_restore<R: Runtime>(app: AppHandle<R>, secret: String) -> Result<crate::RestoreResult, String> {
    crate::may_restore_at_start(&app.state::<DbState>())?;
    let (refresh, email) = app.state::<Pending>().0.lock().map_err(err)?.clone().ok_or("Connect your Google account first.")?;
    let client = app.state::<DbState>().read(connect::client_config).ok().or_else(connect::built_in_client).ok_or("This copy of Likizo was built without Google access.")?;
    let dir = scratch(&app)?;
    let token = refresh.clone();
    let (path, key) = blocking(move || {
        let access = crate::google::refresh(&crate::google::Endpoints::default(), &client, &token)?;
        fetch_latest(&Drive::new(Endpoints::default(), &access), &secret, &dir)
    }).await?;
    let state = app.state::<DbState>();
    let restored = crate::install_backup(&app, &state, &path, &key);
    let _ = std::fs::remove_file(&path);
    let restored = restored?;
    state.read(|c| take_over(c, &refresh, &email, &key))?;
    *app.state::<Pending>().0.lock().map_err(err)? = None;
    let _ = run(&app, true, true).await;
    Ok(restored)
}
