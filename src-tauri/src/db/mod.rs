pub mod migrations;

use std::fs;

use keyring::Entry;
use rand::{distr::Alphanumeric, RngExt};
use rusqlite::Connection;
use tauri::AppHandle;
use tauri::Manager;

const KEYRING_SERVICE: &str = "tz.co.prsl.likizo";
const KEYRING_USER: &str = "db_encryption_key";

/// What to do about the database key, given what the keyring said and whether a database file exists.
#[derive(Debug, PartialEq)]
pub enum KeyPlan {
    Use(String),
    Generate,
    Fail(String),
}

/// Never invents a new key on top of existing data: that would make the database unreadable.
pub fn plan_key(stored: Result<Option<String>, String>, db_exists: bool) -> KeyPlan {
    match stored {
        Ok(Some(key)) if !key.is_empty() => KeyPlan::Use(key),
        Ok(_) if db_exists => KeyPlan::Fail(
            "The database already exists but its encryption key is missing from the system keyring. \
             Restore a backup to get your data back, or sign in to the computer account that created it. \
             Likizo will not create a new key over existing data."
                .into(),
        ),
        Ok(_) => KeyPlan::Generate,
        Err(e) => KeyPlan::Fail(format!(
            "Cannot reach the system keyring (Secret Service): {}. \
             On Kali/XFCE run scripts/check-keyring.sh, or install and start it: \
             sudo apt install gnome-keyring dbus-user-session && gnome-keyring-daemon --start --components=secrets",
            e
        )),
    }
}

fn read_stored_key(entry: &Entry) -> Result<Option<String>, String> {
    match entry.get_password() {
        Ok(key) => Ok(Some(key)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

pub fn get_db_key(db_exists: bool) -> Result<String, String> {
    let entry = match Entry::new(KEYRING_SERVICE, KEYRING_USER) {
        Ok(entry) => entry,
        Err(e) => return match plan_key(Err(e.to_string()), db_exists) {
            KeyPlan::Fail(msg) => Err(msg),
            _ => Err(e.to_string()),
        },
    };

    match plan_key(read_stored_key(&entry), db_exists) {
        KeyPlan::Use(key) => Ok(key),
        KeyPlan::Fail(msg) => Err(msg),
        KeyPlan::Generate => {
            let new_key: String = rand::rng().sample_iter(&Alphanumeric).take(32).map(char::from).collect();
            entry
                .set_password(&new_key)
                .map_err(|e| format!("Failed to save the encryption key to the system keyring: {}", e))?;
            Ok(new_key)
        }
    }
}

pub fn init_db(app_handle: &AppHandle) -> Result<Connection, String> {
    // Store the database in the standard app data directory
    let app_dir = app_handle.path().app_data_dir().map_err(|_| "Could not find the app data directory".to_string())?;
    fs::create_dir_all(&app_dir).map_err(|e| e.to_string())?;

    let db_path = app_dir.join("likizo.db");
    let db_exists = fs::metadata(&db_path).map(|m| m.len() > 0).unwrap_or(false);
    let key = get_db_key(db_exists)?;

    // open, unlock, set PRAGMAs and run migrations
    let conn = crate::dbops::open_db(&db_path, &key)?;

    Ok(conn)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn existing_key_is_used() {
        assert_eq!(plan_key(Ok(Some("abc".into())), true), KeyPlan::Use("abc".into()));
        assert_eq!(plan_key(Ok(Some("abc".into())), false), KeyPlan::Use("abc".into()));
    }

    #[test]
    fn new_key_only_on_a_fresh_install() {
        assert_eq!(plan_key(Ok(None), false), KeyPlan::Generate);
        assert_eq!(plan_key(Ok(Some(String::new())), false), KeyPlan::Generate);
    }

    #[test]
    fn never_replaces_the_key_of_existing_data() {
        match plan_key(Ok(None), true) {
            KeyPlan::Fail(msg) => assert!(msg.contains("will not create a new key")),
            other => panic!("expected Fail, got {:?}", other),
        }
    }

    #[test]
    fn unreachable_keyring_explains_how_to_fix_it() {
        for exists in [false, true] {
            match plan_key(Err("no secret service".into()), exists) {
                KeyPlan::Fail(msg) => assert!(msg.contains("gnome-keyring") && msg.contains("no secret service")),
                other => panic!("expected Fail, got {:?}", other),
            }
        }
    }
}
