//! Milestone 14: Likizo makes the leave form itself.
use likizo_lib::forms;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;

fn plan(types: &[String]) -> forms::Plan<'_> { forms::Plan { organisation: "Pwani", hr_email: "hr@example.com", leave_types: types } }

#[test]
fn the_form_has_three_pages_and_the_questions_likizo_reads() {
    let types = vec!["Annual".to_string(), "Sick".to_string()];
    let requests = forms::template_requests("leave", &plan(&types));
    let items: Vec<_> = requests.iter().filter_map(|r| r.pointer("/createItem/item")).collect();
    assert_eq!(items.iter().filter(|i| i.get("pageBreakItem").is_some()).count(), 2);
    for (n, r) in requests.iter().filter(|r| r.get("createItem").is_some()).enumerate() {
        assert_eq!(r.pointer("/createItem/location/index").unwrap().as_u64().unwrap(), n as u64);
    }
    let questions: Vec<forms::Question> = items.iter().filter(|i| i.get("questionItem").is_some()).enumerate()
        .map(|(n, i)| forms::Question { id: n.to_string(), title: i["title"].as_str().unwrap().to_string() }).collect();
    let map = forms::guess(&questions);
    let title = |id: &str| questions.iter().find(|q| q.id == id).map(|q| q.title.as_str()).unwrap_or("");
    assert_eq!((title(&map.staff_no), title(&map.leave_type), title(&map.start), title(&map.end), title(&map.reason)), ("Staff number", "Leave type", "Start date", "End date", "Reason"));
}

/// Answers each request with the next reply and keeps the request lines and bodies.
fn google(replies: Vec<&'static str>) -> (String, std::thread::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/v1/forms", listener.local_addr().unwrap());
    let handle = std::thread::spawn(move || replies.into_iter().map(|reply| {
        let (mut stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let (mut first, mut length) = (String::new(), 0);
        reader.read_line(&mut first).unwrap();
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            if line.trim().is_empty() { break; }
            if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") { length = v.trim().parse().unwrap(); }
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body).unwrap();
        write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", reply.len(), reply).unwrap();
        format!("{} {}", first.trim(), String::from_utf8_lossy(&body))
    }).collect());
    (base, handle)
}

#[test]
fn a_form_is_created_filled_published_and_read_back() {
    let id = "abcdefghijklmnopqrstuvwxyz0123";
    let made = r#"{"formId":"abcdefghijklmnopqrstuvwxyz0123","info":{"title":"Pwani leave request"},"responderUri":"https://example/viewform"}"#;
    let (base, server) = google(vec![made, "{}", "{}", made]);
    let types = vec!["Annual".to_string()];
    let form = forms::create_form(&base, "token", "leave", &plan(&types)).unwrap();
    assert_eq!((form.id.as_str(), form.link.as_str()), (id, "https://example/viewform"));
    let seen = server.join().unwrap();
    assert!(seen[0].starts_with("POST /v1/forms "), "{}", seen[0]);
    assert!(seen[1].contains(":batchUpdate") && seen[1].contains("DROP_DOWN"));
    assert!(seen[2].contains(":setPublishSettings") && seen[2].contains("isAcceptingResponses"));
    assert!(seen[3].starts_with("GET "));
    assert!(forms::create_form(&base, "token", "leave", &plan(&[])).is_err());
}

#[test]
fn every_template_builds_and_the_swahili_one_fills_intake_by_itself() {
    let types = vec!["Annual".to_string()];
    for name in forms::TEMPLATES {
        let requests = forms::template_requests(name, &plan(&types));
        let asks_email = requests.iter().any(|r| r.get("updateSettings").is_some());
        assert_eq!(asks_email, name != "feedback", "{name}");
        assert!(requests.iter().filter(|r| r.get("createItem").is_some()).count() >= 3, "{name}");
    }
    for name in ["quick", "swahili"] {
        let questions: Vec<forms::Question> = forms::template_requests(name, &plan(&types)).iter().filter_map(|r| {
            r.pointer("/createItem/item/title").and_then(|t| t.as_str()).map(|t| forms::Question { id: t.to_string(), title: t.to_string() })
        }).collect();
        let map = forms::guess(&questions);
        assert!([&map.staff_no, &map.leave_type, &map.start, &map.end, &map.reason].iter().all(|q| !q.is_empty()), "{name}: {map:?}");
    }
    assert!(forms::create_form("http://127.0.0.1:9", "token", "nonsense", &plan(&types)).is_err());
}
