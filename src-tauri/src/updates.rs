//! Updates from GitHub releases. A release is only installed if it carries the signature of the
//! key this copy was built with, so nobody else can push code to it.
use std::path::Path;

use rusqlite::{params, Connection};
use serde::Serialize;
use tauri::Manager;
use tauri_plugin_updater::UpdaterExt;

use crate::DbState;

/// The public half of the signing key, given when the app is built. Empty in a test build.
const PUBLIC_KEY: Option<&str> = option_env!("LIKIZO_UPDATE_KEY");

fn key() -> Option<&'static str> { PUBLIC_KEY.map(str::trim).filter(|k| !k.is_empty()) }

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo { version: String, system: String, updates_ready: bool }

#[derive(Serialize)]
pub struct NewVersion { version: String, notes: String }

#[tauri::command]
pub fn get_app_info<R: tauri::Runtime>(app: tauri::AppHandle<R>) -> AppInfo {
    let system = match std::env::consts::OS { "windows" => "Windows", "linux" => "Linux", "macos" => "macOS", other => other };
    AppInfo { version: app.package_info().version.to_string(), system: format!("{system}, {}-bit", usize::BITS), updates_ready: key().is_some() }
}

async fn latest<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Result<Option<tauri_plugin_updater::Update>, String> {
    let key = key().ok_or("This copy was built without an update key, so it cannot update itself.")?;
    let updater = app.updater_builder().pubkey(key).timeout(std::time::Duration::from_secs(600)).build().map_err(explain)?;
    updater.check().await.map_err(explain)
}

fn explain(e: tauri_plugin_updater::Error) -> String {
    format!("Could not check for updates. Make sure you are online and try again. ({e})")
}

#[tauri::command]
pub async fn check_update<R: tauri::Runtime>(app: tauri::AppHandle<R>) -> Result<Option<NewVersion>, String> {
    Ok(latest(&app).await?.map(|u| NewVersion { version: u.version.clone(), notes: u.body.clone().unwrap_or_default() }))
}

/// A still-encrypted copy of the records, taken before a new version touches them.
pub fn keep_copy(c: &Connection, folder: &Path, version: &str) -> Result<(), String> {
    let path = folder.join(format!("likizo-before-{version}.db"));
    if path.exists() { std::fs::remove_file(&path).map_err(|e| e.to_string())?; }
    c.execute("VACUUM INTO ?1", params![path.to_string_lossy()]).map_err(|e| format!("Could not put a copy of your records aside, so nothing was changed: {e}"))?;
    Ok(())
}

#[tauri::command]
pub async fn install_update<R: tauri::Runtime>(app: tauri::AppHandle<R>) -> Result<(), String> {
    app.state::<DbState>().require_user()?;
    let update = latest(&app).await?.ok_or("Likizo is already up to date.")?;
    let folder = app.path().app_data_dir().map_err(|e| e.to_string())?;
    app.state::<DbState>().read(|c| keep_copy(c, &folder, &app.package_info().version.to_string()))?;
    update.download_and_install(|_, _| {}, || {}).await.map_err(|e| format!("The update was not installed. {e}"))?;
    app.restart();
}

/// The pages and contacts Likizo may open. The screen asks by name, so it cannot open any other address.
fn web_page(name: &str) -> Option<&'static str> {
    match name {
        "privacy" => Some("https://famon2050.github.io/privacy.html"),
        "terms" => Some("https://famon2050.github.io/terms.html"),
        "github" => Some("https://github.com/Famon2050"),
        "email" => Some("mailto:fnnetlabs@gmail.com"),
        "whatsapp" => Some("https://wa.me/255694067277"),
        _ => None,
    }
}

/// A WhatsApp message to the developer with the version and computer type filled in. Nothing from the records.
fn report_link(version: &str, system: &str) -> String {
    let text = format!("Hello Fakrudin, I have a problem with Likizo {version} on {system}. What happened: ");
    let coded: String = text.bytes().map(|b| match b {
        b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => (b as char).to_string(),
        _ => format!("%{b:02X}"),
    }).collect();
    format!("{}?text={coded}", web_page("whatsapp").unwrap_or_default())
}

#[tauri::command]
pub fn report_problem<R: tauri::Runtime>(app: tauri::AppHandle<R>) -> Result<(), String> {
    let info = get_app_info(app);
    open::that_detached(report_link(&info.version, &info.system)).map_err(|e| format!("Could not open your browser: {}", e))
}

#[tauri::command]
pub fn open_web_page(page: String) -> Result<(), String> {
    let url = web_page(&page).ok_or("Likizo does not have that page.")?;
    open::that_detached(url).map_err(|e| format!("Could not open your browser: {}", e))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_problem_report_names_the_version_and_computer() {
        let link = super::report_link("1.2.5", "Windows, 64-bit");
        assert!(link.starts_with("https://wa.me/255694067277?text=Hello%20Fakrudin"));
        assert!(link.contains("1.2.5") && link.contains("Windows%2C%2064-bit"));
        assert!(!link.contains(' '));
    }

    #[test]
    fn only_the_listed_addresses_open() {
        assert!(super::web_page("privacy").unwrap().ends_with("/privacy.html"));
        assert!(super::web_page("terms").unwrap().ends_with("/terms.html"));
        assert_eq!(super::web_page("whatsapp"), Some("https://wa.me/255694067277"));
        assert!(super::web_page("email").unwrap().starts_with("mailto:"));
        assert!(super::web_page("https://example.com").is_none());
    }
}
