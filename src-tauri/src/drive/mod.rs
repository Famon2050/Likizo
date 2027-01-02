//! A safety copy in Google Drive. Each copy is an ordinary encrypted backup locked with a random key.
//! That key is stored beside the copies, itself locked once per sign-in password and once by a recovery
//! code, so a new computer needs only the Google account and one of those secrets.
use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use aes_gcm::{aead::Aead, Aes256Gcm, KeyInit, Nonce};
use base64::Engine;
use rand::Rng;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::{auth, backup};

pub mod commands;

pub const KEY_FILE: &str = "likizo-drive-key.json";
pub const PREFIX: &str = "likizo-drive-";
const KEEP: usize = 14;
const EVERY: i64 = 10 * 60;
pub const OCCUPIED: &str = "This Google account already holds the Likizo copy of another computer, so nothing was changed. To bring those records back, restore them on a computer with no Likizo account. To start separately, use a different Google account.";
pub const TAKEN_OVER: &str = "Another computer has restored this data and now owns the Drive copy. This computer has stopped copying.";

fn err(e: impl std::fmt::Display) -> String { e.to_string() }
fn b64(b: &[u8]) -> String { base64::engine::general_purpose::STANDARD.encode(b) }
fn unb64(s: &str) -> Result<Vec<u8>, String> { base64::engine::general_purpose::STANDARD.decode(s).map_err(err) }
fn random<const N: usize>() -> [u8; N] { let mut b = [0u8; N]; rand::rng().fill_bytes(&mut b); b }

pub fn setting(c: &Connection, key: &str) -> String {
    c.query_row("SELECT value FROM settings WHERE key = ?1 AND deleted_at IS NULL", params![key], |r| r.get(0)).unwrap_or_default()
}

pub fn put(c: &Connection, key: &str, value: &str) -> Result<(), String> {
    let now = chrono::Utc::now().to_rfc3339();
    c.execute("INSERT INTO settings (key, value, created_at, updated_at, device_id) VALUES (?1, ?2, ?3, ?3, 'local') ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at, deleted_at = NULL",
        params![key, value, now]).map_err(err)?;
    Ok(())
}

// ------------------------------------------------------------------ keys

/// The data key, locked with one secret.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Slot { salt: String, sealed: String }

#[derive(Serialize, Deserialize, Debug)]
pub struct KeyFile {
    pub v: u8,
    /// the computer that may write new copies
    pub owner: String,
    /// tells two keys apart without revealing either
    pub key_id: String,
    pub slots: Vec<Slot>,
}

fn stretch(secret: &str, salt: &[u8]) -> Result<[u8; 32], String> {
    // slow on purpose: someone holding the Drive account can only guess at this speed
    let cost = argon2::Params::new(64 * 1024, 3, 1, Some(32)).map_err(err)?;
    let mut out = [0u8; 32];
    argon2::Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, cost).hash_password_into(secret.as_bytes(), salt, &mut out).map_err(err)?;
    Ok(out)
}

pub fn wrap(data_key: &str, secret: &str) -> Result<Slot, String> {
    let (salt, iv) = (random::<16>(), random::<12>());
    let cipher = Aes256Gcm::new_from_slice(&stretch(secret, &salt)?).map_err(err)?;
    let mut sealed = iv.to_vec();
    sealed.extend(cipher.encrypt(&Nonce::from(iv), data_key.as_bytes()).map_err(err)?);
    Ok(Slot { salt: b64(&salt), sealed: b64(&sealed) })
}

fn unwrap(slot: &Slot, secret: &str) -> Option<String> {
    let sealed = unb64(&slot.sealed).ok()?;
    let (iv, body) = sealed.split_at_checked(12)?;
    let cipher = Aes256Gcm::new_from_slice(&stretch(secret, &unb64(&slot.salt).ok()?).ok()?).ok()?;
    let iv: [u8; 12] = iv.try_into().ok()?;
    String::from_utf8(cipher.decrypt(&Nonce::from(iv), body).ok()?).ok()
}

/// A recovery code can be typed with or without the dashes, in either case.
fn tidy_code(s: &str) -> String { s.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_uppercase() }

pub fn open_key(file: &KeyFile, secret: &str) -> Result<String, String> {
    let code = tidy_code(secret);
    file.slots.iter().find_map(|s| unwrap(s, secret).or_else(|| (code.len() == 24).then(|| unwrap(s, &code)).flatten()))
        .ok_or_else(|| "That password or recovery code does not open this copy.".into())
}

fn key_id(key: &str) -> String { b64(&Sha256::digest(key.as_bytes())[..8]) }

fn new_code() -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    random::<24>().iter().map(|b| ALPHABET[*b as usize % ALPHABET.len()] as char).collect()
}

fn dashed(code: &str) -> String {
    code.as_bytes().chunks(4).map(|c| String::from_utf8_lossy(c).into_owned()).collect::<Vec<_>>().join("-")
}

#[derive(Serialize, Deserialize, Default)]
struct Slots { code: Option<Slot>, users: BTreeMap<String, Slot> }

fn slots(c: &Connection) -> Slots { serde_json::from_str(&setting(c, "drive_slots")).unwrap_or_default() }
fn save_slots(c: &Connection, s: &Slots) -> Result<(), String> { put(c, "drive_slots", &serde_json::to_string(s).map_err(err)?) }

/// Called whenever a password has just been proved, so that every sign-in can open the copy.
pub fn remember_password(c: &Connection, user_id: &str, password: &str) -> Result<(), String> {
    let key = setting(c, "drive_key");
    if key.is_empty() { return Ok(()); }
    let mut all = slots(c);
    if all.users.get(user_id).is_some_and(|s| unwrap(s, password).is_some_and(|k| k == key)) { return Ok(()); }
    all.users.insert(user_id.into(), wrap(&key, password)?);
    save_slots(c, &all)
}

fn device_id(c: &Connection) -> String {
    Some(setting(c, "drive_device")).filter(|d| !d.is_empty()).unwrap_or_else(|| uuid::Uuid::now_v7().to_string())
}

/// Whether another computer's copy is already in this account. Asked before anything is switched on.
pub fn occupied(c_device: &str, drive: &Drive) -> Result<bool, String> {
    Ok(drive.key_file(&drive.list()?)?.is_some_and(|(_, k)| k.owner != c_device))
}

/// Switches the copy on. Returns the recovery code, which is shown once and never stored.
pub fn turn_on(c: &Connection, user_id: &str, password: &str, refresh_token: &str, email: &str) -> Result<String, String> {
    if password.chars().count() < 10 { return Err("This password protects the Drive copy, so it needs at least 10 characters. Change it under Profile first.".into()); }
    auth::confirm_password(c, user_id, password)?;
    let key = b64(&random::<32>());
    let code = new_code();
    let mut all = Slots { code: Some(wrap(&key, &code)?), users: BTreeMap::new() };
    all.users.insert(user_id.into(), wrap(&key, password)?);
    put(c, "drive_key", &key)?;
    save_slots(c, &all)?;
    put(c, "drive_refresh_token", refresh_token)?;
    put(c, "drive_email", email)?;
    put(c, "drive_device", &device_id(c))?;
    for k in ["drive_seen", "drive_at", "drive_error"] { put(c, k, "")?; }
    Ok(dashed(&code))
}

pub fn turn_off(c: &Connection) -> Result<(), String> {
    for k in ["drive_key", "drive_slots", "drive_refresh_token", "drive_email", "drive_seen", "drive_at", "drive_error"] { put(c, k, "")?; }
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status { pub on: bool, pub email: String, pub last: String, pub error: String }

pub fn status(c: &Connection) -> Status {
    Status { on: !setting(c, "drive_key").is_empty(), email: setting(c, "drive_email"), last: setting(c, "drive_at"), error: setting(c, "drive_error") }
}

// ------------------------------------------------------------- the copies

#[derive(Clone)]
pub struct Endpoints { pub api: String, pub upload: String }

impl Default for Endpoints {
    fn default() -> Self { Endpoints { api: "https://www.googleapis.com/drive/v3".into(), upload: "https://www.googleapis.com/upload/drive/v3".into() } }
}

#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct Remote { pub id: String, pub name: String }

pub struct Drive { agent: ureq::Agent, ep: Endpoints, bearer: String }

impl Drive {
    pub fn new(ep: Endpoints, access_token: &str) -> Self {
        let agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(300))).http_status_as_error(false).build().into();
        Drive { agent, ep, bearer: format!("Bearer {access_token}") }
    }

    fn check(r: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<ureq::http::Response<ureq::Body>, String> {
        let r = r.map_err(|e| format!("Could not reach Google Drive: {e}"))?;
        let status = r.status().as_u16();
        if (200..300).contains(&status) { return Ok(r); }
        Err(format!("Google Drive refused the request ({status})."))
    }

    /// Every file Likizo has put there, newest first. Google only shows an app its own files here.
    pub fn list(&self) -> Result<Vec<Remote>, String> {
        let mut r = Self::check(self.agent.get(format!("{}/files", self.ep.api)).header("Authorization", &self.bearer)
            .query("q", format!("trashed = false and name contains '{PREFIX}'")).query("fields", "files(id,name)").query("pageSize", "200").call())?;
        let body: Value = r.body_mut().read_json().map_err(err)?;
        let mut files: Vec<Remote> = serde_json::from_value(body["files"].clone()).map_err(err)?;
        files.retain(|f| f.name.starts_with(PREFIX));
        files.sort_by(|a, b| b.name.cmp(&a.name));
        Ok(files)
    }

    pub fn get(&self, id: &str) -> Result<Vec<u8>, String> {
        let mut r = Self::check(self.agent.get(format!("{}/files/{id}", self.ep.api)).header("Authorization", &self.bearer).query("alt", "media").call())?;
        r.body_mut().with_config().limit(1024 * 1024 * 1024).read_to_vec().map_err(err)
    }

    pub fn create(&self, name: &str, bytes: &[u8]) -> Result<(), String> {
        let r = Self::check(self.agent.post(format!("{}/files", self.ep.upload)).header("Authorization", &self.bearer).query("uploadType", "resumable").send_json(json!({ "name": name })))?;
        let place = r.headers().get("location").and_then(|v| v.to_str().ok()).ok_or("Google Drive did not say where to send the file.")?.to_string();
        Self::check(self.agent.put(place).header("Authorization", &self.bearer).send(bytes))?;
        Ok(())
    }

    pub fn replace(&self, id: &str, bytes: &[u8]) -> Result<(), String> {
        Self::check(self.agent.patch(format!("{}/files/{id}", self.ep.upload)).header("Authorization", &self.bearer).query("uploadType", "media").send(bytes))?;
        Ok(())
    }

    pub fn delete(&self, id: &str) -> Result<(), String> {
        Self::check(self.agent.delete(format!("{}/files/{id}", self.ep.api)).header("Authorization", &self.bearer).call())?;
        Ok(())
    }

    pub fn key_file(&self, files: &[Remote]) -> Result<Option<(String, KeyFile)>, String> {
        let Some(f) = files.iter().find(|f| f.name == KEY_FILE) else { return Ok(None) };
        let file = serde_json::from_slice(&self.get(&f.id)?).map_err(|_| "The key file on Google Drive cannot be read.".to_string())?;
        Ok(Some((f.id.clone(), file)))
    }
}

/// Changes when the records change, and not because of the app's own bookkeeping.
pub fn fingerprint(c: &Connection) -> String {
    let one = |sql: &str| c.query_row(sql, [], |r| r.get::<_, String>(0)).unwrap_or_default();
    let tables = ["employees", "applications", "ledger_entries", "intake_items", "leave_types", "holidays", "users", "documents"];
    let mut parts: Vec<String> = tables.iter().map(|t| one(&format!("SELECT COUNT(*) || ':' || COALESCE(MAX(updated_at), '') FROM {t}"))).collect();
    parts.push(one("SELECT COALESCE(MAX(updated_at), '') FROM settings WHERE key NOT LIKE 'drive\\_%' ESCAPE '\\' AND key NOT LIKE 'phone\\_%' ESCAPE '\\' AND key NOT IN ('last_backup_at', 'google_form_last_check', 'auto_backup_day', 'auto_backup_error')"));
    parts.join("|")
}

/// What one upload needs, taken from the database so that nothing is locked while talking to Google.
pub struct Job { pub key_id: String, pub name: String, pub bytes: Vec<u8>, pub key_json: String, pub device: String, pub refresh_token: String, pub seen: String }

/// `None` when there is nothing to do.
pub fn prepare(c: &Connection, scratch: &Path, force: bool) -> Result<Option<Job>, String> {
    let key = setting(c, "drive_key");
    if key.is_empty() { return Ok(None); }
    let seen = fingerprint(c);
    if !force {
        if setting(c, "drive_error") == TAKEN_OVER || seen == setting(c, "drive_seen") { return Ok(None); }
        let recent = chrono::DateTime::parse_from_rfc3339(&setting(c, "drive_at")).is_ok_and(|at| chrono::Utc::now().signed_duration_since(at).num_seconds() < EVERY);
        if recent { return Ok(None); }
    }
    let made = backup::create_backup(c, scratch, &key)?;
    let bytes = std::fs::read(&made.path).map_err(err);
    let _ = std::fs::remove_file(&made.path);

    // a sign-in that has been switched off no longer opens new key files
    let all = slots(c);
    let active: Vec<String> = auth::list_users(c)?.into_iter().filter(|u| u.active).map(|u| u.id).collect();
    let device = setting(c, "drive_device");
    let file = KeyFile { v: 1, owner: device.clone(), key_id: key_id(&key), slots: all.code.into_iter().chain(all.users.into_iter().filter(|(id, _)| active.contains(id)).map(|(_, s)| s)).collect() };
    Ok(Some(Job {
        name: format!("{PREFIX}{}.{}", chrono::Utc::now().format("%Y%m%d-%H%M%S%3f"), backup::EXTENSION),
        bytes: bytes?, key_id: file.key_id.clone(), key_json: serde_json::to_string(&file).map_err(err)?, device, refresh_token: setting(c, "drive_refresh_token"), seen,
    }))
}

/// Sends one copy. `first` is set right after switching on or restoring, when this computer takes over.
pub fn upload(drive: &Drive, job: &Job, first: bool) -> Result<(), String> {
    let files = drive.list()?;
    let existing = drive.key_file(&files)?;
    if let Some((_, k)) = existing.as_ref().filter(|(_, k)| k.owner != job.device) {
        if !first { return Err(TAKEN_OVER.into()); }
        // taking over is for a computer that restored this very copy, never for one that knows nothing of it
        if k.key_id != job.key_id { return Err(OCCUPIED.into()); }
    }
    // the copy first, then the key: a key file never points ahead of what is there
    drive.create(&job.name, &job.bytes)?;
    match existing {
        Some((id, _)) => drive.replace(&id, job.key_json.as_bytes())?,
        None => drive.create(KEY_FILE, job.key_json.as_bytes())?,
    }
    let old: Vec<&Remote> = files.iter().filter(|f| f.name.ends_with(backup::EXTENSION)).skip(KEEP - 1).collect();
    for f in old { let _ = drive.delete(&f.id); }
    Ok(())
}

pub fn finished(c: &Connection, job_seen: &str, result: &Result<(), String>) -> Result<(), String> {
    match result {
        Ok(()) => {
            put(c, "drive_seen", job_seen)?;
            put(c, "drive_at", &chrono::Utc::now().to_rfc3339())?;
            put(c, "drive_error", "")
        }
        Err(e) => put(c, "drive_error", e),
    }
}

/// Fetches the newest copy into `into` and returns the key that opens it.
pub fn fetch_latest(drive: &Drive, secret: &str, into: &Path) -> Result<(std::path::PathBuf, String), String> {
    let files = drive.list()?;
    let (_, key_file) = drive.key_file(&files)?.ok_or("There is no Likizo copy in this Google account.")?;
    let key = open_key(&key_file, secret)?;
    std::fs::create_dir_all(into).map_err(err)?;
    let path = into.join("likizo-from-drive.likizobak");
    for copy in files.iter().filter(|f| f.name.ends_with(backup::EXTENSION)).take(3) {
        std::fs::write(&path, drive.get(&copy.id)?).map_err(err)?;
        if backup::verify_backup(&path, &key).is_ok() { return Ok((path, key)); }
    }
    let _ = std::fs::remove_file(&path);
    Err("No copy in this Google account could be opened. Update Likizo and try again.".into())
}

/// After a restore the data still names the old computer. This one takes over with the same key.
pub fn take_over(c: &Connection, refresh_token: &str, email: &str, key: &str) -> Result<(), String> {
    put(c, "drive_key", key)?;
    put(c, "drive_refresh_token", refresh_token)?;
    put(c, "drive_email", email)?;
    put(c, "drive_device", &uuid::Uuid::now_v7().to_string())?;
    for k in ["drive_seen", "drive_at", "drive_error"] { put(c, k, "")?; }
    Ok(())
}
