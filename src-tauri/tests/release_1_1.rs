//! SwalaSMS (against a fake server), the provider switch, daily backups and extra sign-ins.
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

use likizo_lib::{auth, backup, db::migrations, messaging, sms};
use rusqlite::{params, Connection};

fn db() -> Connection {
    let mut c = Connection::open_in_memory().unwrap();
    migrations::get_migrations().to_latest(&mut c).unwrap();
    c
}

fn put(c: &Connection, k: &str, v: &str) {
    c.execute("INSERT INTO settings (key, value, created_at, updated_at, device_id) VALUES (?1, ?2, 'n', 'n', 'local') ON CONFLICT(key) DO UPDATE SET value = excluded.value", params![k, v]).unwrap();
}

fn queue(c: &Connection, batch: &str, number: &str) {
    c.execute("INSERT INTO messages (id, channel, recipient, body, status, idempotency_key, batch_key, sender, created_at, updated_at) VALUES (?1, 'sms', ?2, 'Hello', 'queued', ?1, ?3, 'OLDNAME', ?4, ?4)",
        params![format!("{batch}-{number}"), number, batch, chrono::Utc::now().to_rfc3339()]).unwrap();
}

type Seen = Arc<Mutex<Vec<String>>>;

/// Answers each request with what `reply` says and remembers the request.
fn fake(reply: fn(&str) -> (u16, String)) -> (String, Seen) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let seen: Seen = Default::default();
    let log = seen.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut s = stream.unwrap();
            let mut raw = Vec::new();
            let mut buf = [0u8; 4096];
            loop {
                let n = s.read(&mut buf).unwrap_or(0);
                raw.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&raw).to_string();
                let Some(head) = text.find("\r\n\r\n") else { if n == 0 { break } continue };
                let want = text.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|v| v.trim().parse::<usize>().ok())).unwrap_or(0);
                if raw.len() >= head + 4 + want || n == 0 { break; }
            }
            let request = String::from_utf8_lossy(&raw).to_string();
            let (status, body) = reply(&request);
            log.lock().unwrap().push(request);
            let _ = write!(s, "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        }
    });
    (base, seen)
}

fn swala_reply(r: &str) -> (u16, String) {
    let ok = |b: &str| (202, b.to_string());
    if r.starts_with("POST /v2/sms/send-bulk") {
        ok(r#"{"success":true,"data":{"uid":"camp-1","status":"queued","messages":[{"message_uid":"m-a","recipient":"+255712000001"},{"message_uid":"m-b","recipient":"+255712000002"}],"failures":[{"recipient":"+255712000003","message":"This number has opted out."}]}}"#)
    } else if r.starts_with("POST /v1/sms/messages") {
        ok(r#"{"success":true,"data":{"uid":"one-1","status":"queued"}}"#)
    } else if r.starts_with("GET /v1/sms/messages/m-b") {
        (200, r#"{"success":true,"data":[{"status":"failed","failure_reason":"Phone switched off too long."}]}"#.into())
    } else if r.starts_with("GET /v1/sms/messages/") {
        (200, r#"{"success":true,"data":{"status":"delivered"}}"#.into())
    } else if r.starts_with("GET /v1/sender-ids") {
        (200, r#"{"success":true,"data":[{"sender_id":"ACME","status":"approved","is_usable":true},{"sender_id":"WAIT","status":"pending","is_usable":false}]}"#.into())
    } else {
        (200, r#"{"success":true,"data":{"balance":"1,250"}}"#.into())
    }
}

fn status(c: &Connection, id: &str) -> (String, Option<String>, Option<String>) {
    c.query_row("SELECT status, provider_id, error FROM messages WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap()
}

#[test]
fn swala_sends_and_follows_each_person_to_delivery() {
    let c = db();
    put(&c, "swala_token", "swl_test_x");
    put(&c, "swala_sender", "ACME");
    messaging::set_provider(&c, sms::SWALA).unwrap();
    for n in ["255712000001", "255712000002", "255712000003"] { queue(&c, "lkz-group", n); }
    queue(&c, "lkz-solo", "255712000009");

    let (base, seen) = fake(swala_reply);
    let client = sms::swala::Client::new(&base, "swl_test_x");
    let batches = messaging::take_sms(&c, None).unwrap();
    assert!(batches.iter().all(|b| b.sender == "ACME"), "the sender of the provider switched on is used");
    messaging::record_sms(&c, &messaging::deliver_sms(&client, batches)).unwrap();

    assert_eq!(status(&c, "lkz-group-255712000001").1.as_deref(), Some("m-a"));
    assert_eq!(status(&c, "lkz-group-255712000002").1.as_deref(), Some("m-b"));
    assert_eq!(status(&c, "lkz-group-255712000003").0, "failed");
    assert_eq!(status(&c, "lkz-solo-255712000009").1.as_deref(), Some("one-1"));
    {
        let seen = seen.lock().unwrap();
        assert!(seen.iter().any(|r| r.contains("+255712000009") && r.to_ascii_lowercase().contains("idempotency-key: lkz-solo")));
    }

    let found: Vec<messaging::Checked> = messaging::pending_sms(&c).unwrap().into_iter().map(|(provider, id)| {
        let s = sms::Gateway::submission(&client, &id).unwrap();
        messaging::Checked { provider, id, status: s.status, reason: s.reason }
    }).collect();
    messaging::record_statuses(&c, &found).unwrap();
    assert_eq!(status(&c, "lkz-group-255712000001").0, "delivered");
    assert_eq!(status(&c, "lkz-group-255712000002").0, "failed");
    assert_eq!(status(&c, "lkz-group-255712000002").2.as_deref(), Some("Phone switched off too long."));
    assert!(messaging::pending_sms(&c).unwrap().is_empty());
    let row = messaging::sms_outbox(&c).unwrap().into_iter().find(|r| r.batch == "lkz-group").unwrap();
    assert_eq!((row.status.as_str(), row.provider.as_str()), ("partial", "swalasms"));

    // failed texts are resent under a new key, or SwalaSMS would just repeat the old answer
    messaging::retry_sms(&c).unwrap();
    let again: String = c.query_row("SELECT batch_key FROM messages WHERE id = 'lkz-group-255712000002'", [], |r| r.get(0)).unwrap();
    assert_ne!(again, "lkz-group");

    assert_eq!(sms::Gateway::senders(&client).unwrap(), vec!["ACME".to_string()]);
    assert_eq!(sms::Gateway::balance(&client).unwrap().sms_credits, 1250.0);
}

#[test]
fn an_unsure_answer_waits_and_a_refusal_fails() {
    let (base, _) = fake(|_| (503, r#"{"success":false,"message":"Could not confirm.","acceptance_state":"UNKNOWN"}"#.into()));
    let unsure = sms::Gateway::send(&sms::swala::Client::new(&base, "k"), "ACME", "Hi", &["255712000001".into()], "key-12345678");
    assert!(matches!(unsure, Err(sms::SmsError::Retry(_))));
    let (base, _) = fake(|_| (422, r#"{"success":false,"message":"Sender ID is not approved."}"#.into()));
    let refused = sms::Gateway::send(&sms::swala::Client::new(&base, "k"), "ACME", "Hi", &["255712000001".into()], "key-12345678");
    assert!(matches!(refused, Err(sms::SmsError::Rejected(m)) if m.contains("not approved")));
}

#[test]
fn the_switch_keeps_both_accounts() {
    let c = db();
    messaging::save_sms_setup(&c, sms::WESEND, "tok-a", "ONE").unwrap();
    messaging::save_sms_setup(&c, sms::SWALA, "tok-b", "TWO").unwrap();
    assert_eq!(messaging::sender(&c).unwrap(), "ONE");
    messaging::set_provider(&c, sms::SWALA).unwrap();
    assert_eq!(messaging::sender(&c).unwrap(), "TWO");
    assert_eq!(messaging::client(&c).unwrap().id(), sms::SWALA);
    messaging::set_provider(&c, sms::WESEND).unwrap();
    assert_eq!(messaging::sender(&c).unwrap(), "ONE");
    assert!(messaging::set_provider(&c, "other").is_err());
}

#[test]
fn a_daily_backup_is_made_once_and_old_ones_pruned() {
    let c = db();
    let dir = std::env::temp_dir().join(format!("likizo-auto-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    assert!(backup::save_auto(&c, true, "", "").is_err(), "needs a passphrase");
    assert!(backup::save_auto(&c, true, "relative/path", "long enough pass").is_err());
    backup::save_auto(&c, true, dir.to_str().unwrap(), "long enough pass").unwrap();
    for i in 0..backup::AUTO_KEEP { std::fs::write(dir.join(format!("likizo-auto-old{i}.likizobak")), b"x").unwrap(); }
    std::fs::write(dir.join("likizo-backup-mine.likizobak"), b"x").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));

    let made = backup::run_due(&c, &dir, "2027-01-01").unwrap().expect("a backup");
    assert!(backup::run_due(&c, &dir, "2027-01-01").unwrap().is_none(), "once a day");
    backup::verify_backup(&dir.join(&made), "long enough pass").unwrap();
    let names: Vec<String> = backup::list_backups(&dir).into_iter().map(|b| b.file_name).collect();
    assert_eq!(names.iter().filter(|n| n.starts_with(backup::AUTO_PREFIX)).count(), backup::AUTO_KEEP);
    assert!(names.contains(&made) && names.contains(&"likizo-backup-mine.likizobak".to_string()));

    std::fs::remove_dir_all(&dir).unwrap();
    assert!(backup::run_due(&c, &std::env::temp_dir(), "2027-01-02").is_err(), "a missing drive is not replaced");
    assert!(!dir.exists());
    assert!(!backup::auto_settings(&c).error.is_empty());
}

#[test]
fn only_the_admin_manages_sign_ins() {
    let c = db();
    auth::insert_hr_user(&c, "boss@acme.tz", "first password", "Boss", None).unwrap();
    let boss = auth::login(&c, "boss@acme.tz", "first password").unwrap().user_id;
    assert!(auth::add_officer(&c, &boss, "wrong password", "Asha", "asha@acme.tz", "second password").is_err());
    let asha = auth::add_officer(&c, &boss, "first password", "Asha Juma", "asha@acme.tz", "second password").unwrap();
    assert!(auth::add_officer(&c, &boss, "first password", "Twin", "ASHA@acme.tz", "second password").is_err());
    assert_eq!(auth::login(&c, "asha@acme.tz", "second password").unwrap().role, "HR Officer");
    assert!(auth::add_officer(&c, &asha, "second password", "Eve", "eve@acme.tz", "third password").is_err());
    assert!(auth::set_user_active(&c, &asha, "second password", &boss, false).is_err());
    assert!(auth::set_user_active(&c, &boss, "first password", &boss, false).is_err());
    auth::set_user_active(&c, &boss, "first password", &asha, false).unwrap();
    assert!(auth::login(&c, "asha@acme.tz", "second password").is_err());
    auth::set_user_active(&c, &boss, "first password", &asha, true).unwrap();
    auth::reset_officer_password(&c, &boss, "first password", &asha, "a fresh password").unwrap();
    assert!(auth::login(&c, "asha@acme.tz", "a fresh password").is_ok());
}
