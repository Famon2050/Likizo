//! Milestone 11: documents on an employee's file, and the balance board.
use likizo_lib::{db, documents, inbox, people};
use rusqlite::Connection;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;

fn fresh() -> Connection {
    let mut c = Connection::open_in_memory().unwrap();
    c.pragma_update(None, "foreign_keys", "ON").unwrap();
    db::migrations::get_migrations().to_latest(&mut c).unwrap();
    c.execute_batch(
        "INSERT INTO employees (id,employee_id,full_name,status,created_at,updated_at,device_id) VALUES ('p','E1','Amina','Active','x','x','local'), ('q','E2','Juma','Active','x','x','local');
         INSERT INTO leave_types (id,name,created_at,updated_at,device_id) VALUES ('l','Annual','x','x','local');
         INSERT INTO applications (id,reference,employee_id,leave_type_id,start_date,days_deducted,status,created_at,updated_at,device_id) VALUES
           ('a','LV-2026-000001','p','l','2026-03-02',3,'Approved','x','x','local'), ('b','LV-2026-000002','p','l','2026-09-02',2,'Registered','x','x','local'),
           ('old','LV-2025-000001','p','l','2025-03-02',9,'Returned','x','x','local');
         INSERT INTO ledger_entries (id,employee_id,leave_type_id,amount,reason,transaction_date,created_at,updated_at,device_id) VALUES ('e','p','l',20,'Opening','x','x','x','local'), ('f','p','l',-3,'Leave','x','x','x','local');",
    ).unwrap();
    c
}

fn doc<'a>(name: &'a str, data: &'a [u8]) -> documents::NewDocument<'a> {
    documents::NewDocument { employee_id: "p", application_id: Some("a"), name, kind: "Doctor's note", note: "", source: "Upload", data }
}

#[test]
fn file_names_cannot_escape_the_folder_or_be_programs() {
    assert_eq!(documents::safe_name("../../etc/note.PDF").unwrap(), "note.pdf");
    assert_eq!(documents::safe_name("C:\\x\\my:note?.jpg").unwrap(), "my_note_.jpg");
    for bad in ["run.sh", "virus.exe", "noending", "..", "page.html"] {
        assert!(documents::safe_name(bad).is_err(), "{bad}");
    }
}

#[test]
fn a_document_is_kept_copied_and_deleted() {
    let c = fresh();
    let id = documents::add(&c, &doc("note.pdf", b"%PDF-1")).unwrap();
    assert!(documents::add(&c, &doc("note.pdf", b"%PDF-1")).is_err(), "same file twice");
    assert!(documents::add(&c, &documents::NewDocument { employee_id: "q", ..doc("x.pdf", b"1") }).is_err(), "another person's leave record");
    assert!(documents::add(&c, &doc("big.pdf", &vec![0; documents::MAX_BYTES + 1])).is_err());
    let list = documents::list(&c, "p").unwrap();
    assert_eq!((list.len(), list[0].reference.as_deref()), (1, Some("LV-2026-000001")));

    let dir = std::env::temp_dir().join(format!("likizo-docs-{}", std::process::id()));
    let first = documents::save_copy(&c, &id, &dir).unwrap();
    let second = documents::save_copy(&c, &id, &dir).unwrap();
    assert_ne!(first, second, "nothing is overwritten");
    assert_eq!(std::fs::read(second).unwrap(), b"%PDF-1");
    documents::remove(&c, &id).unwrap();
    assert!(documents::list(&c, "p").unwrap().is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_board_shows_available_pending_and_used_this_year() {
    let board = people::balance_board(&fresh(), 2026).unwrap();
    let amina = board.people.iter().find(|p| p.id == "p").unwrap();
    let annual = &amina.balances[board.types.iter().position(|t| t.id == "l").unwrap()];
    assert_eq!((annual.available, annual.pending, annual.used), (17.0, 2.0, 3.0));
}

#[test]
fn attachment_needs_a_configured_mailbox() {
    let cfg = inbox::InboxConfig { host: "127.0.0.1".into(), port: 1, user: "a".into(), pass: "b".into() };
    assert!(inbox::attachment(&cfg, 1, 0, "k").is_err());
}

fn fake_imap() -> (u16, std::thread::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let handle = std::thread::spawn(move || {
        let mut asked = vec![];
        for _ in 0..1 {
            let (mut out, _) = listener.accept().unwrap();
            let mut input = BufReader::new(out.try_clone().unwrap());
            write!(out, "* OK ready\r\n").unwrap();
            loop {
                let mut line = String::new();
                if input.read_line(&mut line).unwrap() == 0 { break; }
                asked.push(line.trim().to_string());
                let tag = line.split(' ').next().unwrap().to_string();
                let header = "From: Amina <amina@example.tz>\r\nSubject: Sick leave\r\nMessage-ID: <m1@example.tz>\r\nDate: Thu, 24 Dec 2026 10:00:00 +0300\r\nMIME-Version: 1.0\r\nContent-Type: multipart/mixed; boundary=b\r\n\r\n";
                let whole = format!("{header}--b\r\nContent-Type: text/plain\r\n\r\nI am sick.\r\n--b\r\nContent-Type: application/pdf; name=note.pdf\r\nContent-Disposition: attachment; filename=note.pdf\r\nContent-Transfer-Encoding: base64\r\n\r\nJVBERi0x\r\n--b--\r\n");
                let part = if line.contains("BODY.PEEK[HEADER]") { Some(("BODY[HEADER]", header.to_string())) } else if line.contains("BODY.PEEK[]") { Some(("BODY[]<0>", whole)) } else { None };
                if line.contains("EXAMINE") { write!(out, "* 1 EXISTS\r\n").unwrap(); }
                if let Some((name, text)) = part { write!(out, "* 1 FETCH (UID 7 FLAGS () {name} {{{}}}\r\n{text})\r\n", text.len()).unwrap(); }
                write!(out, "{tag} OK done\r\n").unwrap();
                if line.contains("LOGOUT") { break; }
            }
        }
        asked
    });
    (port, handle)
}

#[test]
fn an_attachment_is_fetched_whole_and_only_from_the_same_message() {
    let fetch = |key: &str| {
        let (port, server) = fake_imap();
        let cfg = inbox::InboxConfig { host: "127.0.0.1".into(), port, user: "hr@example.tz".into(), pass: "p".into() };
        let got = inbox::attachment(&cfg, 7, 0, key);
        let asked = server.join().unwrap().join(" ");
        assert!(asked.contains("EXAMINE") && asked.contains("BODY.PEEK"));
        got
    };
    assert_eq!(fetch("m1@example.tz").unwrap(), ("note.pdf".to_string(), b"%PDF-1".to_vec()));
    assert!(fetch("another").unwrap_err().contains("changed"));
}
