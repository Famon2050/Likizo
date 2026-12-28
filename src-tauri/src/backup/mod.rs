//! Encrypted backups. A backup is a SQLCipher database protected by a passphrase chosen by the user
//! (not by the keyring), so it can be restored on another computer.
use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OpenFlags};
use serde::Serialize;

use crate::dbops;

pub const EXTENSION: &str = "likizobak";

#[derive(Serialize, Debug)]
pub struct BackupSummary {
    pub employees: i64,
    pub applications: i64,
    pub users: i64,
    pub schema_version: i64,
}

#[derive(Serialize)]
pub struct BackupResult {
    pub path: String,
    pub file_name: String,
    pub size_bytes: u64,
    pub employees: i64,
    pub applications: i64,
}

#[derive(Serialize)]
pub struct BackupInfo {
    pub file_name: String,
    pub size_bytes: u64,
    pub modified: String,
}

pub fn check_passphrase(p: &str) -> Result<(), String> {
    if p.chars().count() < 8 { return Err("The passphrase must be at least 8 characters.".into()); }
    Ok(())
}

fn path_str(p: &Path) -> Result<&str, String> {
    p.to_str().ok_or_else(|| "The file path contains characters that cannot be used.".to_string())
}

fn unique_path(dir: &Path, stem: &str) -> PathBuf {
    let mut p = dir.join(format!("{}.{}", stem, EXTENSION));
    let mut n = 2;
    while p.exists() {
        p = dir.join(format!("{}-{}.{}", stem, n, EXTENSION));
        n += 1;
    }
    p
}

/// Writes an encrypted copy of the whole database into `dir`, then reopens it to prove it works.
pub fn create_backup(conn: &Connection, dir: &Path, passphrase: &str) -> Result<BackupResult, String> {
    create_named(conn, dir, passphrase, "likizo-backup-")
}

fn create_named(conn: &Connection, dir: &Path, passphrase: &str, prefix: &str) -> Result<BackupResult, String> {
    check_passphrase(passphrase)?;
    fs::create_dir_all(dir).map_err(|e| format!("Cannot create {}: {}", dir.display(), e))?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    let path = unique_path(dir, &format!("{}{}", prefix, stamp));
    let target = path_str(&path)?.to_string();

    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).map_err(|e| e.to_string())?;
    conn.execute("ATTACH DATABASE ?1 AS bk KEY ?2", params![target, passphrase]).map_err(|e| format!("Could not create the backup file: {}", e))?;
    let exported = conn
        .query_row("SELECT sqlcipher_export('bk')", [], |_| Ok(()))
        .and_then(|_| conn.execute_batch(&format!("PRAGMA bk.user_version = {};", version)));
    let _ = conn.execute_batch("DETACH DATABASE bk;");
    if let Err(e) = exported {
        let _ = fs::remove_file(&path);
        return Err(format!("The backup failed: {}", e));
    }

    // prove the file opens with the passphrase and holds the data
    let summary = match verify_backup(&path, passphrase) {
        Ok(s) => s,
        Err(e) => { let _ = fs::remove_file(&path); return Err(format!("The backup could not be verified and was deleted: {}", e)); }
    };

    // remember when (written after the copy, so the backup itself does not claim to be newer than it is)
    let now = chrono::Utc::now().to_rfc3339();
    conn.execute(
        "INSERT INTO settings (key, value, created_at, updated_at, device_id) VALUES ('last_backup_at', ?1, ?1, ?1, 'local') ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        params![now],
    ).map_err(|e| e.to_string())?;

    Ok(BackupResult {
        file_name: path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
        size_bytes: fs::metadata(&path).map(|m| m.len()).unwrap_or(0),
        path: path.to_string_lossy().to_string(),
        employees: summary.employees,
        applications: summary.applications,
    })
}

/// Opens a backup read-only with the passphrase and checks that it is a Likizo database this version understands.
pub fn verify_backup(path: &Path, passphrase: &str) -> Result<BackupSummary, String> {
    if !path.is_file() { return Err("The backup file was not found.".into()); }
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(|e| e.to_string())?;
    conn.pragma_update(None, "key", passphrase).map_err(|e| e.to_string())?;
    conn.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get::<_, i64>(0))
        .map_err(|_| "Wrong passphrase, or this is not a Likizo backup.".to_string())?;

    let tables: i64 = conn
        .query_row("SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name IN ('users', 'settings', 'employees', 'applications', 'ledger_entries')", [], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    if tables != 5 { return Err("This file is not a Likizo backup.".into()); }

    let schema_version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).map_err(|e| e.to_string())?;
    if schema_version > dbops::latest_schema_version() {
        return Err("This backup was made by a newer version of Likizo. Update the app first.".into());
    }
    let count = |sql: &str| -> Result<i64, String> { conn.query_row(sql, [], |r| r.get(0)).map_err(|e| e.to_string()) };
    Ok(BackupSummary {
        employees: count("SELECT count(*) FROM employees WHERE deleted_at IS NULL")?,
        applications: count("SELECT count(*) FROM applications WHERE deleted_at IS NULL")?,
        users: count("SELECT count(*) FROM users WHERE deleted_at IS NULL")?,
        schema_version,
    })
}

/// Re-encrypts a backup with the database's own key into `target` (a new file), ready to be swapped in.
pub fn export_to(backup: &Path, passphrase: &str, target: &Path, key: &str) -> Result<(), String> {
    verify_backup(backup, passphrase)?;
    let _ = fs::remove_file(target);
    // ATTACH creates the new file with the connection's own flags, so this one needs read-write + create
    // (the backup was verified to exist just above and is only read, never written)
    let conn = Connection::open_with_flags(backup, OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE).map_err(|e| e.to_string())?;
    conn.pragma_update(None, "key", passphrase).map_err(|e| e.to_string())?;
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).map_err(|e| e.to_string())?;
    conn.execute("ATTACH DATABASE ?1 AS fresh KEY ?2", params![path_str(target)?, key]).map_err(|e| e.to_string())?;
    let done = conn
        .query_row("SELECT sqlcipher_export('fresh')", [], |_| Ok(()))
        .and_then(|_| conn.execute_batch(&format!("PRAGMA fresh.user_version = {};", version)));
    let _ = conn.execute_batch("DETACH DATABASE fresh;");
    if let Err(e) = done {
        let _ = fs::remove_file(target);
        return Err(format!("Could not read the backup: {}", e));
    }
    Ok(())
}

/// Puts a backup in place of the database at `db_path`. The caller must have closed its connection.
/// The file it replaces is kept beside it, even when it can no longer be opened.
pub fn install(db_path: &Path, backup: &Path, passphrase: &str, key: &str) -> Result<(Connection, PathBuf), String> {
    let staging = db_path.with_file_name("likizo.db.restoring");
    export_to(backup, passphrase, &staging, key)?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    dbops::swap_database(db_path, &staging, key, &stamp).inspect_err(|_| { let _ = fs::remove_file(&staging); })
}

pub fn list_backups(dir: &Path) -> Vec<BackupInfo> {
    let Ok(entries) = fs::read_dir(dir) else { return vec![] };
    let mut out: Vec<(std::time::SystemTime, BackupInfo)> = entries
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().map(|x| x.eq_ignore_ascii_case(EXTENSION)).unwrap_or(false))
        .filter_map(|e| {
            let meta = e.metadata().ok()?;
            let modified = meta.modified().ok()?;
            let local: chrono::DateTime<chrono::Local> = modified.into();
            Some((modified, BackupInfo { file_name: e.file_name().to_string_lossy().to_string(), size_bytes: meta.len(), modified: local.format("%Y-%m-%d %H:%M").to_string() }))
        })
        .collect();
    out.sort_by_key(|b| std::cmp::Reverse(b.0));
    out.into_iter().map(|(_, i)| i).collect()
}

/// A file name chosen in the UI, resolved inside the backup folder (no path tricks).
pub fn resolve_in_dir(dir: &Path, file_name: &str) -> Result<PathBuf, String> {
    let ok = !file_name.is_empty() && !file_name.contains('/') && !file_name.contains('\\') && !file_name.contains("..");
    if !ok { return Err("Invalid backup file name.".into()); }
    let p = dir.join(file_name);
    if !p.is_file() { return Err("The backup file was not found in the folder.".into()); }
    Ok(p)
}

// ------------------------------------------------------------ daily backups

pub const AUTO_PREFIX: &str = "likizo-auto-";
/// Older automatic backups are removed; backups made by hand are never touched.
pub const AUTO_KEEP: usize = 14;

fn setting(conn: &Connection, key: &str) -> String {
    conn.query_row("SELECT value FROM settings WHERE key = ?1 AND deleted_at IS NULL", params![key], |r| r.get::<_, String>(0)).unwrap_or_default()
}

fn put_setting(conn: &Connection, key: &str, value: &str) -> Result<(), String> {
    let now = chrono::Utc::now().to_rfc3339();
    conn.execute(
        "INSERT INTO settings (key, value, created_at, updated_at, device_id) VALUES (?1, ?2, ?3, ?3, 'local') ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at, deleted_at = NULL",
        params![key, value, now],
    ).map_err(|e| e.to_string())?;
    Ok(())
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AutoBackup {
    pub enabled: bool,
    /// Empty means the usual export folder.
    pub folder: String,
    pub has_passphrase: bool,
    pub last_day: String,
    /// Why the last attempt did not work; empty when it did.
    pub error: String,
}

pub fn auto_settings(conn: &Connection) -> AutoBackup {
    AutoBackup {
        enabled: setting(conn, "auto_backup") == "1",
        folder: setting(conn, "auto_backup_folder"),
        has_passphrase: !setting(conn, "auto_backup_passphrase").is_empty(),
        last_day: setting(conn, "auto_backup_day"),
        error: setting(conn, "auto_backup_error"),
    }
}

/// An empty passphrase keeps the stored one. It is kept inside the encrypted database.
pub fn save_auto(conn: &Connection, enabled: bool, folder: &str, passphrase: &str) -> Result<(), String> {
    let folder = folder.trim();
    if !folder.is_empty() {
        let path = Path::new(folder);
        if !path.is_absolute() { return Err("Give the full path of the folder, for example /media/usb/likizo or E:\\Likizo.".into()); }
        if !path.is_dir() { return Err("That folder does not exist. Create it, or plug in the drive, first.".into()); }
    }
    if !passphrase.is_empty() {
        check_passphrase(passphrase)?;
        put_setting(conn, "auto_backup_passphrase", passphrase)?;
    }
    if enabled && setting(conn, "auto_backup_passphrase").is_empty() { return Err("Choose a passphrase for the backups first.".into()); }
    put_setting(conn, "auto_backup", if enabled { "1" } else { "0" })?;
    put_setting(conn, "auto_backup_folder", folder)?;
    put_setting(conn, "auto_backup_error", "")?;
    // a change of place or passphrase deserves a fresh copy
    put_setting(conn, "auto_backup_day", "")
}

fn prune(dir: &Path) {
    let old = list_backups(dir).into_iter().filter(|b| b.file_name.starts_with(AUTO_PREFIX)).skip(AUTO_KEEP);
    for b in old { let _ = fs::remove_file(dir.join(b.file_name)); }
}

/// Makes today's backup if it is switched on and not yet done. Returns the new file's name.
pub fn run_due(conn: &Connection, usual: &Path, today: &str) -> Result<Option<String>, String> {
    let s = auto_settings(conn);
    if !s.enabled || s.last_day == today { return Ok(None); }
    let dir = if s.folder.is_empty() { usual.to_path_buf() } else { PathBuf::from(&s.folder) };
    let made = if !s.folder.is_empty() && !dir.is_dir() {
        // never quietly write to the computer's own disk when the chosen drive is missing
        Err("The backup folder is not there. Is the drive plugged in?".to_string())
    } else {
        create_named(conn, &dir, &setting(conn, "auto_backup_passphrase"), AUTO_PREFIX)
    };
    match made {
        Ok(made) => {
            prune(&dir);
            put_setting(conn, "auto_backup_day", today)?;
            put_setting(conn, "auto_backup_error", "")?;
            Ok(Some(made.file_name))
        }
        Err(e) => { put_setting(conn, "auto_backup_error", &e)?; Err(e) }
    }
}
