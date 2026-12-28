//! First-run setup progress and account recovery.
use argon2::password_hash::rand_core::{OsRng, RngCore};
use chrono::{Duration, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{auth, email};

/// The setting that remembers how far setup got. Absent means an install from before the wizard: done.
const STEP_KEY: &str = "setup_step";
const DONE: &str = "done";
const LAST_STEP: u8 = 7;
const CODE_MINUTES: i64 = 15;
const CODE_ATTEMPTS: i64 = 5;
const CODES_PER_HOUR: i64 = 5;
const RESEND_SECONDS: i64 = 60;
const MAX_LOGO_CHARS: usize = 400_000;
/// No I, O, 0 or 1, so a printed code can be typed back without guessing.
const CODE_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const BAD_CODE: &str = "That code is wrong or has expired.";

fn err(e: impl std::fmt::Display) -> String { e.to_string() }
fn now() -> String { Utc::now().to_rfc3339() }
fn clean(s: &str) -> String { s.split_whitespace().collect::<Vec<_>>().join(" ") }

fn setting(conn: &Connection, key: &str) -> String {
    conn.query_row("SELECT value FROM settings WHERE key = ?1 AND deleted_at IS NULL", params![key], |r| r.get::<_, String>(0)).unwrap_or_default()
}

fn put_setting(conn: &Connection, key: &str, value: &str) -> Result<(), String> {
    conn.execute(
        "INSERT INTO settings (key, value, created_at, updated_at, device_id) VALUES (?1, ?2, ?3, ?3, 'local') ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at, deleted_at = NULL",
        params![key, value, now()],
    ).map_err(err)?;
    Ok(())
}

// ------------------------------------------------------------------ setup

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewAdmin {
    pub full_name: String,
    pub email: String,
    pub password: String,
    pub position: String,
    pub phone: String,
    pub address: String,
    pub avatar: Option<String>,
    pub terms_version: String,
}

/// Steps 1 and 2: the terms were accepted and the HR officer's account is created.
pub fn create_admin(conn: &mut Connection, a: NewAdmin) -> Result<(), String> {
    let (name, email) = (clean(&a.full_name), a.email.trim().to_string());
    if a.terms_version.trim().is_empty() { return Err("Accept the terms before creating the account.".into()); }
    if name.is_empty() || clean(&a.position).is_empty() || a.phone.trim().is_empty() || a.address.trim().is_empty() {
        return Err("Name, position, phone and address are required.".into());
    }
    if !email::is_plausible_email(&email) { return Err("Enter a valid email address.".into()); }
    let tx = conn.transaction().map_err(err)?;
    auth::insert_hr_user(&tx, &email, &a.password, &name, a.avatar)?;
    tx.execute(
        "UPDATE users SET personal_email = ?1, position = ?2, phone = ?3, address = ?4, terms_version = ?5, terms_accepted_at = ?6 WHERE email = ?1",
        params![email, clean(&a.position), a.phone.trim(), a.address.trim(), a.terms_version.trim(), now()],
    ).map_err(err)?;
    put_setting(&tx, STEP_KEY, "3")?;
    tx.commit().map_err(err)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Organisation {
    pub name: String,
    pub location: String,
    pub email: String,
    pub licence_no: String,
    /// A small PNG or JPEG as a data URL.
    pub logo: Option<String>,
}

/// Step 3.
pub fn save_organisation(conn: &mut Connection, o: Organisation) -> Result<(), String> {
    if clean(&o.name).is_empty() || o.location.trim().is_empty() { return Err("Organisation name and location are required.".into()); }
    if !email::is_plausible_email(&o.email) { return Err("Enter a valid business email.".into()); }
    if let Some(logo) = o.logo.as_deref().filter(|l| !l.is_empty()) {
        if !(logo.starts_with("data:image/png;base64,") || logo.starts_with("data:image/jpeg;base64,")) {
            return Err("The logo must be a PNG or JPEG picture.".into());
        }
        if logo.len() > MAX_LOGO_CHARS { return Err("The logo is too large. Use a smaller picture.".into()); }
    }
    let tx = conn.transaction().map_err(err)?;
    put_setting(&tx, "org_name", &clean(&o.name))?;
    put_setting(&tx, "org_address", o.location.trim())?;
    put_setting(&tx, "org_email", o.email.trim())?;
    put_setting(&tx, "org_licence", o.licence_no.trim())?;
    if let Some(logo) = &o.logo { put_setting(&tx, "org_logo", logo)?; }
    tx.commit().map_err(err)?;
    advance(conn, 4)
}

/// Records the furthest step reached, so closing the app does not restart setup.
pub fn advance(conn: &Connection, step: u8) -> Result<(), String> {
    if !(3..=LAST_STEP).contains(&step) { return Err("Unknown setup step.".into()); }
    let current = setting(conn, STEP_KEY);
    let Ok(current) = current.parse::<u8>() else { return Ok(()) }; // already finished
    // nothing past the organisation step until there is an organisation
    if step > 3 && setting(conn, "org_name").trim().is_empty() { return Err("Save the organisation details first.".into()); }
    if step > current { put_setting(conn, STEP_KEY, &step.to_string())?; }
    Ok(())
}

pub fn finish_setup(conn: &Connection) -> Result<(), String> {
    if setting(conn, "org_name").trim().is_empty() { return Err("Save the organisation details first.".into()); }
    put_setting(conn, STEP_KEY, DONE)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupState {
    pub complete: bool,
    pub step: u8,
    pub full_name: String,
    pub email: String,
    pub position: String,
    pub phone: String,
    pub address: String,
    pub org_name: String,
    pub org_location: String,
    pub org_email: String,
    pub licence_no: String,
    pub logo: String,
    pub email_configured: bool,
    pub recovery: RecoveryState,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryState {
    pub email: String,
    pub email_verified: bool,
    pub question: String,
    pub has_printed_code: bool,
}

pub fn recovery_state(conn: &Connection, user_id: &str) -> Result<RecoveryState, String> {
    conn.query_row(
        "SELECT COALESCE(recovery_email, ''), recovery_verified_at IS NOT NULL, COALESCE(security_question, ''), recovery_code_hash IS NOT NULL FROM users WHERE id = ?1",
        params![user_id],
        |r| Ok(RecoveryState { email: r.get(0)?, email_verified: r.get(1)?, question: r.get(2)?, has_printed_code: r.get(3)? }),
    ).map_err(err)
}

pub fn setup_state(conn: &Connection, user_id: &str) -> Result<SetupState, String> {
    let step = setting(conn, STEP_KEY);
    let (full_name, email, position, phone, address) = conn.query_row(
        "SELECT full_name, email, COALESCE(position, ''), COALESCE(phone, ''), COALESCE(address, '') FROM users WHERE id = ?1",
        params![user_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
    ).map_err(err)?;
    Ok(SetupState {
        complete: step.is_empty() || step == DONE,
        step: step.parse().unwrap_or(LAST_STEP),
        full_name, email, position, phone, address,
        org_name: setting(conn, "org_name"),
        org_location: setting(conn, "org_address"),
        org_email: setting(conn, "org_email"),
        licence_no: setting(conn, "org_licence"),
        logo: setting(conn, "org_logo"),
        email_configured: !setting(conn, "smtp_host").trim().is_empty(),
        recovery: recovery_state(conn, user_id)?,
    })
}

// ------------------------------------------------------- recovery methods

fn random_text(len: usize) -> String {
    // the alphabet has 32 letters, so taking 5 bits is unbiased
    (0..len).map(|_| CODE_ALPHABET[(OsRng.next_u32() >> 27) as usize] as char).collect()
}

fn random_digits() -> String {
    // reject the top of the range so every code is equally likely
    let limit = u32::MAX - u32::MAX % 1_000_000;
    loop {
        let n = OsRng.next_u32();
        if n < limit { return format!("{:06}", n % 1_000_000); }
    }
}

fn normal_answer(answer: &str) -> String { clean(answer).to_lowercase() }
fn normal_code(code: &str) -> String { code.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_uppercase() }

fn masked(address: &str) -> String {
    let (local, domain) = address.split_once('@').unwrap_or((address, ""));
    format!("{}•••@{}", local.chars().take(2).collect::<String>(), domain)
}

fn invalidate(conn: &Connection, user_id: &str, purpose: &str) -> Result<(), String> {
    conn.execute("UPDATE recovery_codes SET used_at = ?1 WHERE user_id = ?2 AND purpose = ?3 AND used_at IS NULL", params![now(), user_id, purpose]).map_err(err)?;
    Ok(())
}

/// Makes a six-digit code, keeping only its hash. Older codes for the same purpose stop working.
fn issue_code(conn: &Connection, user_id: &str, purpose: &str) -> Result<String, String> {
    let since = |secs: i64| -> Result<i64, String> {
        conn.query_row(
            "SELECT COUNT(*) FROM recovery_codes WHERE user_id = ?1 AND purpose = ?2 AND created_at > ?3",
            params![user_id, purpose, (Utc::now() - Duration::seconds(secs)).to_rfc3339()],
            |r| r.get(0),
        ).map_err(err)
    };
    if since(RESEND_SECONDS)? > 0 { return Err("A code was just sent. Wait a minute before asking again.".into()); }
    if since(3600)? >= CODES_PER_HOUR { return Err("Too many codes were requested. Try again in an hour.".into()); }
    invalidate(conn, user_id, purpose)?;
    let code = random_digits();
    conn.execute(
        "INSERT INTO recovery_codes (id, user_id, purpose, code_hash, expires_at, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![Uuid::now_v7().to_string(), user_id, purpose, auth::hash_secret(&code)?, (Utc::now() + Duration::minutes(CODE_MINUTES)).to_rfc3339(), now()],
    ).map_err(err)?;
    Ok(code)
}

/// A code works once, for fifteen minutes, with a handful of tries.
fn use_code(conn: &Connection, user_id: &str, purpose: &str, code: &str) -> Result<(), String> {
    let row: Option<(String, String, String, i64)> = conn.query_row(
        "SELECT id, code_hash, expires_at, attempts FROM recovery_codes WHERE user_id = ?1 AND purpose = ?2 AND used_at IS NULL ORDER BY created_at DESC LIMIT 1",
        params![user_id, purpose],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    ).optional().map_err(err)?;
    let Some((id, hash, expires_at, attempts)) = row else { return Err(BAD_CODE.into()) };
    let expired = chrono::DateTime::parse_from_rfc3339(&expires_at).map(|t| t < Utc::now()).unwrap_or(true);
    if expired || attempts >= CODE_ATTEMPTS { return Err(BAD_CODE.into()); }
    if !auth::verify_secret(code.trim(), &hash) {
        conn.execute("UPDATE recovery_codes SET attempts = attempts + 1 WHERE id = ?1", params![id]).map_err(err)?;
        return Err(BAD_CODE.into());
    }
    conn.execute("UPDATE recovery_codes SET used_at = ?1 WHERE id = ?2", params![now(), id]).map_err(err)?;
    Ok(())
}

/// A message waiting to be sent, carrying a code that is stored only as a hash.
pub struct CodeMail {
    pub to: String,
    pub code: String,
}

impl CodeMail {
    pub fn body(&self) -> String {
        format!("Your Likizo code is {}.\n\nIt works once and expires in {} minutes. If you did not ask for it, you can ignore this message.", self.code, CODE_MINUTES)
    }
}

/// Stores the new address as unproven and prepares the code that proves it.
pub fn start_recovery_email(conn: &Connection, user_id: &str, password: &str, address: &str) -> Result<CodeMail, String> {
    auth::confirm_password(conn, user_id, password)?;
    let address = address.trim().to_string();
    if !email::is_plausible_email(&address) { return Err("Enter a valid email address.".into()); }
    let (sign_in, personal): (String, String) = conn.query_row("SELECT email, COALESCE(personal_email, '') FROM users WHERE id = ?1", params![user_id], |r| Ok((r.get(0)?, r.get(1)?))).map_err(err)?;
    if [sign_in, personal, setting(conn, "org_email"), setting(conn, "smtp_user")].iter().any(|other| other.trim().eq_ignore_ascii_case(&address)) {
        return Err("Use an address different from your personal and business emails.".into());
    }
    conn.execute("UPDATE users SET recovery_email = ?1, recovery_verified_at = NULL WHERE id = ?2", params![address, user_id]).map_err(err)?;
    let code = issue_code(conn, user_id, "verify_email")?;
    Ok(CodeMail { to: address, code })
}

pub fn confirm_recovery_email(conn: &Connection, user_id: &str, code: &str) -> Result<(), String> {
    use_code(conn, user_id, "verify_email", code)?;
    conn.execute("UPDATE users SET recovery_verified_at = ?1 WHERE id = ?2", params![now(), user_id]).map_err(err)?;
    Ok(())
}

pub fn set_security_question(conn: &Connection, user_id: &str, password: &str, question: &str, answer: &str) -> Result<(), String> {
    auth::confirm_password(conn, user_id, password)?;
    let question = clean(question);
    let answer = normal_answer(answer);
    if question.len() < 8 { return Err("Write or choose a question.".into()); }
    if answer.chars().count() < 3 { return Err("The answer needs at least 3 characters.".into()); }
    conn.execute("UPDATE users SET security_question = ?1, security_answer_hash = ?2 WHERE id = ?3", params![question, auth::hash_secret(&answer)?, user_id]).map_err(err)?;
    Ok(())
}

/// The one-time code to print. It is returned once and only its hash is kept.
pub fn new_printed_code(conn: &Connection, user_id: &str, password: &str) -> Result<String, String> {
    auth::confirm_password(conn, user_id, password)?;
    let raw = random_text(16);
    conn.execute("UPDATE users SET recovery_code_hash = ?1 WHERE id = ?2", params![auth::hash_secret(&raw)?, user_id]).map_err(err)?;
    Ok(raw.as_bytes().chunks(4).map(|c| String::from_utf8_lossy(c).into_owned()).collect::<Vec<_>>().join("-"))
}

/// Recovery codes are mailed through the configured server, so whoever can point the app at another
/// server could catch them. Once recovery is set up, changing the server needs the password.
pub fn guard_mail_server(conn: &Connection, user_id: &str, changes: &[(String, String)], password: Option<&str>) -> Result<(), String> {
    if !matches!(setting(conn, STEP_KEY).as_str(), "" | DONE) { return Ok(()); }
    let changed = changes.iter().any(|(key, value)| {
        if !matches!(key.as_str(), "smtp_host" | "smtp_port" | "smtp_encryption") { return false; }
        let stored = setting(conn, key);
        !stored.is_empty() && !stored.eq_ignore_ascii_case(value.trim())
    });
    if !changed || !recovery_state(conn, user_id)?.email_verified { return Ok(()); }
    match password.filter(|p| !p.is_empty()) {
        Some(p) => auth::confirm_password(conn, user_id, p),
        None => Err("Enter your Likizo password to change the mail server: it carries your recovery codes.".into()),
    }
}

// ------------------------------------------------------- forgot password

fn find_user(conn: &Connection, sign_in_email: &str) -> Result<Option<String>, String> {
    conn.query_row("SELECT id FROM users WHERE email = ?1 AND active = 1", params![sign_in_email.trim()], |r| r.get(0)).optional().map_err(err)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryOptions {
    /// Partly hidden address an emailed code would go to.
    pub email_hint: Option<String>,
    pub printed_code: bool,
    pub question: Option<String>,
}

pub fn recovery_options(conn: &Connection, sign_in_email: &str) -> Result<RecoveryOptions, String> {
    let Some(id) = find_user(conn, sign_in_email)? else {
        return Ok(RecoveryOptions { email_hint: None, printed_code: false, question: None });
    };
    let r = recovery_state(conn, &id)?;
    let can_email = r.email_verified && !setting(conn, "smtp_host").trim().is_empty();
    Ok(RecoveryOptions {
        email_hint: can_email.then(|| masked(&r.email)),
        printed_code: r.has_printed_code,
        question: (r.has_printed_code && !r.question.is_empty()).then_some(r.question),
    })
}

pub fn start_reset(conn: &Connection, sign_in_email: &str) -> Result<CodeMail, String> {
    let unavailable = "No emailed code is available for this account.";
    let id = find_user(conn, sign_in_email)?.ok_or(unavailable)?;
    let r = recovery_state(conn, &id)?;
    if !r.email_verified { return Err(unavailable.into()); }
    let code = issue_code(conn, &id, "reset")?;
    Ok(CodeMail { to: r.email, code })
}

pub fn reset_with_email_code(conn: &mut Connection, sign_in_email: &str, code: &str, new_password: &str) -> Result<(), String> {
    auth::check_password(new_password)?;
    let id = find_user(conn, sign_in_email)?.ok_or(BAD_CODE)?;
    // checked before the code is spent, so a refused password does not waste it
    auth::refuse_reuse(conn, &id, new_password)?;
    use_code(conn, &id, "reset", code)?;
    auth::store_password(conn, &id, new_password)?;
    audit(conn, &id, "PASSWORD_RESET", "Password reset with an emailed code")
}

pub fn reset_with_printed_code(conn: &mut Connection, sign_in_email: &str, code: &str, answer: &str, new_password: &str) -> Result<(), String> {
    auth::check_password(new_password)?;
    let wrong = "The recovery code or answer is wrong.";
    let id = find_user(conn, sign_in_email)?.ok_or(wrong)?;
    auth::check_lock(conn, &id)?;
    let (code_hash, answer_hash): (Option<String>, Option<String>) = conn.query_row("SELECT recovery_code_hash, security_answer_hash FROM users WHERE id = ?1", params![id], |r| Ok((r.get(0)?, r.get(1)?))).map_err(err)?;
    let code_ok = code_hash.is_some_and(|h| auth::verify_secret(&normal_code(code), &h));
    let answer_ok = answer_hash.is_none_or(|h| auth::verify_secret(&normal_answer(answer), &h));
    if !(code_ok && answer_ok) { return Err(auth::record_failure(conn, &id)?.unwrap_or_else(|| wrong.into())); }
    auth::refuse_reuse(conn, &id, new_password)?;
    auth::store_password(conn, &id, new_password)?;
    conn.execute("UPDATE users SET recovery_code_hash = NULL WHERE id = ?1", params![id]).map_err(err)?;
    audit(conn, &id, "PASSWORD_RESET", "Password reset with the printed recovery code")
}

pub fn audit(conn: &Connection, user_id: &str, action: &str, details: &str) -> Result<(), String> {
    let now = now();
    conn.execute(
        "INSERT INTO audit_log (id, user_id, action, entity, entity_id, details, created_at, updated_at, device_id) VALUES (?1, ?2, ?3, 'User', ?2, ?4, ?5, ?5, 'local')",
        params![Uuid::now_v7().to_string(), user_id, action, details, now],
    ).map_err(err)?;
    Ok(())
}
