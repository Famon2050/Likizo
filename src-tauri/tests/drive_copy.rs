use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::sync::{Arc, Mutex};

use likizo_lib::{auth, backup, db, drive::*, seed};

type Files = Arc<Mutex<BTreeMap<String, (String, Vec<u8>)>>>;

/// Just enough of Google Drive, on this computer.
fn fake_drive() -> (Endpoints, Files) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let files: Files = Default::default();
    let (kept, host) = (files.clone(), base.clone());
    std::thread::spawn(move || {
        let (mut next, mut pending) = (0, String::new());
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut first = String::new();
            reader.read_line(&mut first).unwrap();
            let mut length = 0usize;
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if line.trim().is_empty() { break; }
                if let Some((k, v)) = line.split_once(':') { if k.eq_ignore_ascii_case("content-length") { length = v.trim().parse().unwrap(); } }
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            let mut parts = first.split_whitespace();
            let (method, target) = (parts.next().unwrap(), parts.next().unwrap());
            let path = target.split('?').next().unwrap();
            let id = path.rsplit('/').next().unwrap().to_string();
            let mut kept = kept.lock().unwrap();
            let mut extra = String::new();
            let reply: Vec<u8> = match method {
                "GET" if path == "/files" => serde_json::json!({ "files": kept.iter().map(|(id, (n, _))| serde_json::json!({ "id": id, "name": n })).collect::<Vec<_>>() }).to_string().into_bytes(),
                "GET" => kept[&id].1.clone(),
                "POST" => { pending = serde_json::from_slice::<serde_json::Value>(&body).unwrap()["name"].as_str().unwrap().to_string(); extra = format!("Location: {host}/put\r\n"); vec![] }
                "PUT" => { next += 1; kept.insert(format!("f{next}"), (pending.clone(), body)); b"{}".to_vec() }
                "PATCH" => { kept.get_mut(&id).unwrap().1 = body; b"{}".to_vec() }
                _ => { kept.remove(&id); vec![] }
            };
            drop(kept);
            let _ = write!(stream, "HTTP/1.1 200 OK\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n", reply.len());
            let _ = stream.write_all(&reply);
        }
    });
    (Endpoints { api: base.clone(), upload: base }, files)
}

#[test]
fn a_new_computer_gets_everything_back_and_the_old_one_stops() {
    let dir = std::env::temp_dir().join(format!("likizo-drive-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut c = rusqlite::Connection::open(dir.join("old.db")).unwrap();
    c.pragma_update(None, "key", "k").unwrap();
    db::migrations::get_migrations().to_latest(&mut c).unwrap();
    seed::seed_leave_types(&mut c).unwrap();
    let user = "u1";
    let hash = auth::hash_secret("harbour-lantern-7").unwrap();
    c.execute("INSERT INTO users (id, email, password_hash, full_name, role, active, created_at, updated_at, device_id) VALUES (?1, 'hr@acme.test', ?2, 'HR', 'admin', 1, datetime('now'), datetime('now'), 'local')", rusqlite::params![user, hash]).unwrap();

    assert!(turn_on(&c, user, "short", "r", "hr@gmail.test").is_err());
    let code = turn_on(&c, user, "harbour-lantern-7", "r", "hr@gmail.test").unwrap();
    assert_eq!(code.len(), 29);

    let (ep, files) = fake_drive();
    let drive = Drive::new(ep, "token");
    let job = prepare(&c, &dir, false).unwrap().unwrap();
    let seen = job.seen.clone();
    let done = upload(&drive, &job, true);
    finished(&c, &seen, &done).unwrap();
    done.unwrap();
    assert!(prepare(&c, &dir, false).unwrap().is_none(), "nothing changed, nothing sent");
    assert_eq!(files.lock().unwrap().len(), 2);

    // neither the password, the code nor the key travels in clear
    let on_drive: Vec<u8> = files.lock().unwrap().values().flat_map(|f| f.1.clone()).collect();
    let text = String::from_utf8_lossy(&on_drive);
    for secret in ["harbour-lantern-7", code.as_str(), &setting(&c, "drive_key"), "hr@acme.test"] { assert!(!text.contains(secret)); }

    assert!(fetch_latest(&drive, "wrong-password-1", &dir.join("new")).is_err());
    for secret in ["harbour-lantern-7".to_string(), code.to_lowercase().replace('-', " ")] {
        let (path, key) = fetch_latest(&drive, &secret, &dir.join("new")).unwrap();
        assert_eq!(backup::verify_backup(&path, &key).unwrap().users, 1);
    }

    // the new computer takes over; the old one is told to stop
    let (path, key) = fetch_latest(&drive, "harbour-lantern-7", &dir.join("new")).unwrap();
    let (new, _) = backup::install(&dir.join("new").join("likizo.db"), &path, &key, "k2").unwrap();
    take_over(&new, "r2", "hr@gmail.test", &key).unwrap();
    upload(&drive, &prepare(&new, &dir, true).unwrap().unwrap(), true).unwrap();
    assert_eq!(upload(&drive, &prepare(&c, &dir, true).unwrap().unwrap(), false), Err(TAKEN_OVER.to_string()));

    // a blank computer pointed at the same account changes nothing
    let blank = prepare(&new, &dir, true).unwrap().unwrap();
    let stranger = Job { key_id: "other".into(), device: "someone-else".into(), ..blank };
    let before = files.lock().unwrap().clone();
    assert!(occupied("someone-else", &drive).unwrap());
    assert_eq!(upload(&drive, &stranger, true), Err(OCCUPIED.to_string()));
    assert_eq!(*files.lock().unwrap(), before);

    // only the newest copies are kept, and one key file
    for _ in 0..16 {
        std::thread::sleep(std::time::Duration::from_millis(3));
        upload(&drive, &prepare(&new, &dir, true).unwrap().unwrap(), false).unwrap();
    }
    assert_eq!(files.lock().unwrap().len(), 15);
    let _ = std::fs::remove_dir_all(&dir);
}
