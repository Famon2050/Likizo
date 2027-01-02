//! The signed-in session. One gate sits in front of every command, so a new command is protected by default.
use rusqlite::{params, Connection};
use tauri::{ipc::Invoke, Manager, Runtime};

use crate::DbState;

pub const NOT_SIGNED_IN: &str = "Please sign in to continue.";

/// The only commands that work without signing in.
pub const PUBLIC_COMMANDS: [&str; 16] = [
    "is_setup_complete", "create_admin", "login", "logout",
    // getting data back on a new computer, or when the database cannot be opened; refused otherwise
    "get_startup_state", "list_recovery_backups", "restore_at_start", "drive_restore_connect", "drive_restore",
    // Google: signs in only an account that was linked while signed in
    "google_available", "google_sign_in", "google_cancel",
    // forgot password: each one proves itself with a code
    "get_recovery_options", "request_reset_code", "reset_with_email_code", "reset_with_recovery_code",
];

pub fn gate<R: Runtime>(
    handler: impl Fn(Invoke<R>) -> bool + Send + Sync + 'static,
) -> impl Fn(Invoke<R>) -> bool + Send + Sync + 'static {
    move |invoke| {
        let public = PUBLIC_COMMANDS.contains(&invoke.message.command());
        if !public && invoke.message.webview_ref().state::<DbState>().user_id().is_none() {
            invoke.resolver.reject(NOT_SIGNED_IN);
            return true;
        }
        handler(invoke)
    }
}

/// Remembers who is acting, so audit entries carry the real user instead of "system".
pub fn record_actor(conn: &Connection, user_id: Option<&str>) -> Result<(), String> {
    conn.execute("DELETE FROM session_actor", []).map_err(|e| e.to_string())?;
    if let Some(id) = user_id {
        conn.execute("INSERT INTO session_actor (id, user_id) VALUES (1, ?1)", params![id]).map_err(|e| e.to_string())?;
    }
    Ok(())
}
