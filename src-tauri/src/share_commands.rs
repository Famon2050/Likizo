//! The commands behind previewing, printing, saving and emailing documents.
use tauri::Manager;

use crate::connect::blocking;
use crate::share::{self, Attachment, Letter, Shown};
use crate::{email, inbox, reports, DbState, State};

fn downloads<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Result<std::path::PathBuf, String> {
    crate::export_dir(app)
}

#[tauri::command]
pub fn profile_report(state: State<'_>, id: String, logo: Option<String>) -> Result<Shown, String> {
    state.read(|c| share::profile_summary(c, &id, logo.as_deref()).map(|a| share::shown(a.name, &a.bytes)))
}

#[tauri::command]
pub fn save_profile_report<R: tauri::Runtime>(app: tauri::AppHandle<R>, state: State<'_>, id: String, logo: Option<String>) -> Result<String, String> {
    let dir = downloads(&app)?;
    state.read(|c| {
        let a = share::profile_summary(c, &id, logo.as_deref())?;
        Ok(reports::save(&dir, &a.name, &a.bytes)?.display().to_string())
    })
}

#[tauri::command]
pub fn report_document(state: State<'_>, report: String, month: Option<String>, filter: Option<reports::Filter>, logo: Option<String>) -> Result<Shown, String> {
    state.read(|c| share::report(c, &report, month.as_deref(), &filter.unwrap_or_default(), "pdf", logo.as_deref()).map(|a| share::shown(a.name, &a.bytes)))
}

#[tauri::command]
pub fn get_report_contacts(state: State<'_>) -> Result<Vec<share::Contact>, String> {
    state.read(share::contacts)
}

/// Sends one file to each address separately, so no recipient sees the others.
async fn send<R: tauri::Runtime>(app: tauri::AppHandle<R>, letter: Letter, file: Attachment, employee_id: Option<String>) -> Result<usize, String> {
    let to = share::recipients(&letter.to)?;
    let subject = letter.subject.trim().to_string();
    if subject.is_empty() { return Err("Add a subject.".into()); }
    let cfg = app.state::<DbState>().read(email::load_smtp_config)?;
    let (message, name, mime, bytes) = (letter.message, file.name, file.mime, file.bytes);
    let (list, title, text, file_name) = (to.clone(), subject.clone(), message.clone(), name.clone());
    let results = blocking(move || {
        Ok(list.into_iter().map(|address| {
            let outcome = email::send_with_attachment(&cfg, &address, &title, &text, &file_name, mime, bytes.clone());
            (address, outcome)
        }).collect::<Vec<_>>())
    }).await?;
    let mut delivered = vec![];
    let mut failed = vec![];
    for (address, outcome) in results {
        match outcome {
            Ok(()) => delivered.push(address),
            Err(e) => failed.push(format!("{address}: {e}")),
        }
    }
    app.state::<DbState>().read(|c| {
        for address in &delivered { share::record_sent(c, address, &subject, &message, &name, employee_id.as_deref())?; }
        share::remember(c, &delivered)
    })?;
    if !failed.is_empty() {
        return Err(format!("{} sent, {} not sent. {}", delivered.len(), failed.len(), failed.join("; ")));
    }
    Ok(delivered.len())
}

#[tauri::command]
pub async fn email_profile_report<R: tauri::Runtime>(app: tauri::AppHandle<R>, id: String, logo: Option<String>, letter: Letter) -> Result<usize, String> {
    let file = app.state::<DbState>().read(|c| share::profile_summary(c, &id, logo.as_deref()))?;
    send(app, letter, file, Some(id)).await
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn email_report<R: tauri::Runtime>(app: tauri::AppHandle<R>, report: String, month: Option<String>, filter: Option<reports::Filter>, format: String, logo: Option<String>, letter: Letter) -> Result<usize, String> {
    let file = app.state::<DbState>().read(|c| share::report(c, &report, month.as_deref(), &filter.unwrap_or_default(), &format, logo.as_deref()))?;
    send(app, letter, file, None).await
}

#[tauri::command]
pub fn document_content(state: State<'_>, id: String) -> Result<Shown, String> {
    state.read(|c| crate::documents::content(c, &id).map(|(name, data)| share::shown(name, &data)))
}

/// Reads one attachment to look at it. Nothing is saved.
#[tauri::command]
pub async fn mail_attachment_content<R: tauri::Runtime>(app: tauri::AppHandle<R>, uid: u32, index: usize, message_key: String) -> Result<Shown, String> {
    let cfg = app.state::<DbState>().read(inbox::config)?;
    let (name, data) = blocking(move || inbox::attachment(&cfg, uid, index, &message_key)).await?;
    // the same kinds of file that may be kept may be looked at
    let name = crate::documents::safe_name(&name)?;
    if data.len() > crate::documents::MAX_BYTES { return Err("This file is over 10 MB. Open it in your mail program.".into()); }
    Ok(share::shown(name, &data))
}

#[tauri::command]
pub fn print_page<R: tauri::Runtime>(window: tauri::WebviewWindow<R>) -> Result<(), String> {
    window.print().map_err(|e| format!("Printing is not available: {e}"))
}

/// Saves a picture drawn by the app, such as the form header or poster, to Downloads.
#[tauri::command]
pub fn save_picture<R: tauri::Runtime>(app: tauri::AppHandle<R>, state: State<'_>, name: String, data: String) -> Result<String, String> {
    use base64::Engine as _;
    state.require_user()?;
    let bytes = base64::engine::general_purpose::STANDARD.decode(data).map_err(|_| "The picture could not be read.".to_string())?;
    if !bytes.starts_with(&[0x89, b'P', b'N', b'G']) { return Err("Only PNG pictures are saved here.".into()); }
    let name = crate::documents::safe_name(&name)?;
    if !name.ends_with(".png") { return Err("Only PNG pictures are saved here.".into()); }
    Ok(reports::save(&downloads(&app)?, &name, &bytes)?.display().to_string())
}
