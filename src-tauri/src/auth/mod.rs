use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use rusqlite::{params, Connection};
use uuid::Uuid;

pub const MIN_PASSWORD: usize = 8;
pub const MAX_PASSWORD: usize = 128;
/// Wrong passwords allowed before sign-in pauses; each further miss doubles the pause.
const FREE_ATTEMPTS: i64 = 5;
const FIRST_LOCK_SECONDS: i64 = 30;
const MAX_LOCK_SECONDS: i64 = 15 * 60;

pub fn check_password(password: &str) -> Result<(), String> {
    let n = password.chars().count();
    if n < MIN_PASSWORD { return Err(format!("Password must be at least {} characters.", MIN_PASSWORD)); }
    if n > MAX_PASSWORD { return Err(format!("Password must be at most {} characters.", MAX_PASSWORD)); }
    if password.trim().is_empty() { return Err("Password cannot be only spaces.".into()); }
    Ok(())
}

fn locked_message(seconds: i64) -> String {
    format!("Too many failed attempts. Try again in {} seconds.", seconds)
}

#[derive(serde::Serialize)]
pub struct AuthResponse {
    pub user_id: String,
    pub full_name: String,
    pub role: String,
    pub avatar: Option<String>,
}

pub fn is_setup_complete(conn: &Connection) -> Result<bool, String> {
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM users", [], |row| row.get(0)).map_err(|e| e.to_string())?;
    Ok(count > 0)
}

const REMEMBERED_PASSWORDS: usize = 5;

pub fn hash_secret(secret: &str) -> Result<String, String> {
    let salt = SaltString::generate(&mut OsRng);
    Ok(Argon2::default().hash_password(secret.as_bytes(), &salt).map_err(|e| e.to_string())?.to_string())
}

pub fn verify_secret(secret: &str, hash: &str) -> bool {
    PasswordHash::new(hash).is_ok_and(|h| Argon2::default().verify_password(secret.as_bytes(), &h).is_ok())
}

fn current_hash(conn: &Connection, user_id: &str) -> Result<String, String> {
    conn.query_row("SELECT password_hash FROM users WHERE id = ?1", params![user_id], |r| r.get(0)).map_err(|e| e.to_string())
}

/// Inserts the one HR account. Refused once any account exists.
pub fn insert_hr_user(conn: &Connection, email: &str, password: &str, full_name: &str, avatar: Option<String>) -> Result<(), String> {
    if is_setup_complete(conn)? { return Err("This workspace is already set up. Sign in instead.".into()); }
    check_password(password)?;
    let now = chrono::Utc::now().to_rfc3339();
    conn.execute(
        "INSERT INTO users (id, email, password_hash, full_name, role, avatar, created_at, updated_at, device_id)
         VALUES (?1, ?2, ?3, ?4, 'HR Admin', ?5, ?6, ?6, 'local')",
        params![Uuid::now_v7().to_string(), email.trim(), hash_secret(password)?, full_name, avatar, now],
    ).map_err(|e| e.to_string())?;
    Ok(())
}

#[derive(serde::Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SignIn {
    pub id: String,
    pub full_name: String,
    pub email: String,
    pub role: String,
    pub active: bool,
}

pub fn role_of(conn: &Connection, user_id: &str) -> Result<String, String> {
    conn.query_row("SELECT role FROM users WHERE id = ?1 AND active = 1", params![user_id], |r| r.get(0)).map_err(|_| "Unknown account.".to_string())
}

fn require_admin(conn: &Connection, user_id: &str, password: &str) -> Result<(), String> {
    if role_of(conn, user_id)? != "HR Admin" { return Err("Only the HR Admin can change who signs in.".into()); }
    confirm_password(conn, user_id, password)
}

pub fn list_users(conn: &Connection) -> Result<Vec<SignIn>, String> {
    let mut stmt = conn.prepare("SELECT id, full_name, email, role, active FROM users ORDER BY created_at, id").map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], |r| Ok(SignIn { id: r.get(0)?, full_name: r.get(1)?, email: r.get(2)?, role: r.get(3)?, active: r.get::<_, i64>(4)? != 0 })).map_err(|e| e.to_string())?;
    rows.collect::<Result<_, _>>().map_err(|e| e.to_string())
}

/// A second person who can sign in. They do the same HR work but cannot manage accounts.
pub fn add_officer(conn: &Connection, by: &str, by_password: &str, full_name: &str, email: &str, password: &str) -> Result<String, String> {
    require_admin(conn, by, by_password)?;
    let name = full_name.split_whitespace().collect::<Vec<_>>().join(" ");
    let email = email.trim();
    if name.is_empty() { return Err("Name cannot be empty.".into()); }
    if !crate::email::is_plausible_email(email) { return Err("Enter a valid email address.".into()); }
    check_password(password)?;
    let taken: i64 = conn.query_row("SELECT COUNT(*) FROM users WHERE lower(email) = lower(?1)", params![email], |r| r.get(0)).map_err(|e| e.to_string())?;
    if taken > 0 { return Err("Someone already signs in with that email.".into()); }
    let id = Uuid::now_v7().to_string();
    let now = chrono::Utc::now().to_rfc3339();
    conn.execute(
        "INSERT INTO users (id, email, password_hash, full_name, role, personal_email, created_at, updated_at, device_id)
         VALUES (?1, ?2, ?3, ?4, 'HR Officer', ?2, ?5, ?5, 'local')",
        params![id, email, hash_secret(password)?, name, now],
    ).map_err(|e| e.to_string())?;
    Ok(id)
}

/// Stops or restores a sign-in. The account and its audit history are kept.
pub fn set_user_active(conn: &Connection, by: &str, by_password: &str, user_id: &str, active: bool) -> Result<(), String> {
    require_admin(conn, by, by_password)?;
    if by == user_id { return Err("You cannot switch off your own sign-in.".into()); }
    let changed = conn.execute("UPDATE users SET active = ?1, updated_at = ?2 WHERE id = ?3 AND role <> 'HR Admin'", params![active as i64, chrono::Utc::now().to_rfc3339(), user_id]).map_err(|e| e.to_string())?;
    if changed == 0 { return Err("User not found.".into()); }
    Ok(())
}

/// A new password for a colleague who has forgotten theirs.
pub fn reset_officer_password(conn: &Connection, by: &str, by_password: &str, user_id: &str, password: &str) -> Result<(), String> {
    require_admin(conn, by, by_password)?;
    check_password(password)?;
    if role_of_any(conn, user_id)? == "HR Admin" { return Err("Change your own password under Settings.".into()); }
    store_password(conn, user_id, password)
}

fn role_of_any(conn: &Connection, user_id: &str) -> Result<String, String> {
    conn.query_row("SELECT role FROM users WHERE id = ?1", params![user_id], |r| r.get(0)).map_err(|_| "Unknown account.".to_string())
}

/// The pause that follows repeated wrong sign-ins or recovery codes.
pub fn check_lock(conn: &Connection, user_id: &str) -> Result<(), String> {
    let until: Option<String> = conn.query_row("SELECT locked_until FROM users WHERE id = ?1", params![user_id], |r| r.get(0)).map_err(|e| e.to_string())?;
    if let Some(until) = until.and_then(|u| chrono::DateTime::parse_from_rfc3339(&u).ok()) {
        let left = (until.with_timezone(&chrono::Utc) - chrono::Utc::now()).num_seconds();
        if left > 0 { return Err(locked_message(left)); }
    }
    Ok(())
}

/// Counts a wrong attempt; returns the "try again in" message once the account is paused.
pub fn record_failure(conn: &Connection, user_id: &str) -> Result<Option<String>, String> {
    let failed: i64 = conn.query_row("SELECT failed_logins FROM users WHERE id = ?1", params![user_id], |r| r.get(0)).map_err(|e| e.to_string())?;
    let failed = failed + 1;
    let lock = (failed >= FREE_ATTEMPTS).then(|| (FIRST_LOCK_SECONDS << (failed - FREE_ATTEMPTS).min(10)).min(MAX_LOCK_SECONDS));
    let until = lock.map(|s| (chrono::Utc::now() + chrono::Duration::seconds(s)).to_rfc3339());
    conn.execute("UPDATE users SET failed_logins = ?1, locked_until = ?2 WHERE id = ?3", params![failed, until, user_id]).map_err(|e| e.to_string())?;
    Ok(lock.map(locked_message))
}

fn clear_failures(conn: &Connection, user_id: &str) -> Result<(), String> {
    conn.execute("UPDATE users SET failed_logins = 0, locked_until = NULL WHERE id = ?1", params![user_id]).map_err(|e| e.to_string())?;
    Ok(())
}

/// Asked again before recovery methods change, so an unattended screen cannot be used to take over the account.
pub fn confirm_password(conn: &Connection, user_id: &str, password: &str) -> Result<(), String> {
    check_lock(conn, user_id)?;
    if verify_secret(password, &current_hash(conn, user_id)?) { return clear_failures(conn, user_id); }
    Err(record_failure(conn, user_id)?.unwrap_or_else(|| "Incorrect password.".into()))
}

/// The last five passwords, including the current one, cannot be used again.
pub fn refuse_reuse(conn: &Connection, user_id: &str, new_password: &str) -> Result<(), String> {
    let mut hashes = vec![current_hash(conn, user_id)?];
    let mut stmt = conn.prepare("SELECT password_hash FROM password_history WHERE user_id = ?1 ORDER BY created_at DESC, id DESC LIMIT ?2").map_err(|e| e.to_string())?;
    let older = stmt.query_map(params![user_id, (REMEMBERED_PASSWORDS - 1) as i64], |r| r.get::<_, String>(0)).map_err(|e| e.to_string())?;
    for hash in older { hashes.push(hash.map_err(|e| e.to_string())?); }
    if hashes.iter().any(|h| verify_secret(new_password, h)) {
        return Err(format!("Choose a password you have not used in your last {} passwords.", REMEMBERED_PASSWORDS));
    }
    Ok(())
}

/// Saves a new password (callers check the rules first) and lifts any sign-in pause.
pub fn store_password(conn: &Connection, user_id: &str, new_password: &str) -> Result<(), String> {
    let now = chrono::Utc::now().to_rfc3339();
    conn.execute(
        "INSERT INTO password_history (id, user_id, password_hash, created_at) VALUES (?1, ?2, ?3, ?4)",
        params![Uuid::now_v7().to_string(), user_id, current_hash(conn, user_id)?, now],
    ).map_err(|e| e.to_string())?;
    conn.execute("UPDATE users SET password_hash = ?1, updated_at = ?2 WHERE id = ?3", params![hash_secret(new_password)?, now, user_id]).map_err(|e| e.to_string())?;
    clear_failures(conn, user_id)
}

pub fn login(conn: &Connection, email: &str, password: &str) -> Result<AuthResponse, String> {
    let user = conn.query_row(
        "SELECT id, full_name, role, avatar, password_hash FROM users WHERE email = ?1 AND active = 1",
        params![email.trim()],
        |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, String>(2)?, row.get::<_, Option<String>>(3)?, row.get::<_, String>(4)?)),
    ).ok();
    let Some((id, full_name, role, avatar, hash)) = user else { return Err("Invalid email or password".into()) };

    check_lock(conn, &id)?;
    if verify_secret(password, &hash) {
        clear_failures(conn, &id)?;
        return Ok(AuthResponse { user_id: id, full_name, role, avatar });
    }
    Err(record_failure(conn, &id)?.unwrap_or_else(|| "Invalid email or password".into()))
}

pub fn change_password(conn: &Connection, user_id: &str, old_password: &str, new_password: &str) -> Result<(), String> {
    if !verify_secret(old_password, &current_hash(conn, user_id)?) {
        return Err("Incorrect current password".into());
    }
    check_password(new_password)?;
    refuse_reuse(conn, user_id, new_password)?;
    store_password(conn, user_id, new_password)
}

pub fn update_avatar(conn: &Connection, user_id: &str, avatar: &str) -> Result<(), String> {
    conn.execute("UPDATE users SET avatar = ?1 WHERE id = ?2", params![avatar, user_id]).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn update_full_name(conn: &Connection, user_id: &str, full_name: &str) -> Result<(), String> {
    let name = full_name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() { return Err("Name cannot be empty.".into()); }
    let changed = conn
        .execute("UPDATE users SET full_name = ?1, updated_at = ?2 WHERE id = ?3", params![name, chrono::Utc::now().to_rfc3339(), user_id])
        .map_err(|e| e.to_string())?;
    if changed == 0 { return Err("User not found.".into()); }
    Ok(())
}
