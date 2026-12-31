//! Leave requests from a Google Form. Responses are read with the Forms API and land in Intake for HR to
//! decide; nothing is registered or approved here.
use chrono::NaiveDate;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::google::percent;

fn err(e: impl std::fmt::Display) -> String { e.to_string() }

/// The form's ID from its edit address. The link people fill in (…/forms/d/e/…) is not it.
pub fn form_id(input: &str) -> Result<String, String> {
    let s = input.trim();
    let id = if let Some((_, rest)) = s.split_once("/forms/d/") {
        if rest.starts_with("e/") { return Err("That is the link people fill in. Open the form for editing and copy the address from the browser bar.".into()); }
        rest.split(['/', '?', '#']).next().unwrap_or("")
    } else { s };
    if id.len() < 20 || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err("Paste the address of the form as you see it while editing it: https://docs.google.com/forms/d/…/edit".into());
    }
    Ok(id.to_string())
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Question { pub id: String, pub title: String }

/// Which question answers what.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Mapping {
    pub email: String,
    pub staff_no: String,
    pub leave_type: String,
    pub start: String,
    pub end: String,
    pub reason: String,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Form { pub id: String, pub title: String, pub link: String, pub questions: Vec<Question> }

pub fn parse_form(v: &Value) -> Result<Form, String> {
    let id = v.get("formId").and_then(Value::as_str).ok_or("Google sent no form.")?;
    let questions = v.get("items").and_then(Value::as_array).map(|items| items.iter().filter_map(|i| {
        Some(Question { id: i.pointer("/questionItem/question/questionId")?.as_str()?.to_string(), title: i.get("title").and_then(Value::as_str).unwrap_or("Untitled question").to_string() })
    }).collect()).unwrap_or_default();
    Ok(Form {
        id: id.to_string(),
        title: v.pointer("/info/title").or_else(|| v.pointer("/info/documentTitle")).and_then(Value::as_str).unwrap_or("Untitled form").to_string(),
        link: v.get("responderUri").and_then(Value::as_str).unwrap_or("").to_string(),
        questions,
    })
}

/// A first guess from the question titles, English or Swahili; HR can change it.
pub fn guess(questions: &[Question]) -> Mapping {
    // single words must stand alone, so "end" does not match "Gender"
    let has = |title: &str, word: &str| if word.contains(' ') { title.contains(word) } else { title.split(|c: char| !c.is_alphanumeric()).any(|t| t == word) };
    let find = |words: &[&str]| words.iter().find_map(|w| questions.iter().find(|q| has(&q.title.to_lowercase(), w))).map(|q| q.id.clone()).unwrap_or_default();
    Mapping {
        email: find(&["email", "e mail", "barua pepe"]),
        staff_no: find(&["staff", "employee id", "employee number", "payroll", "namba ya mfanyakazi"]),
        leave_type: find(&["leave type", "type of leave", "aina ya likizo"]),
        start: find(&["start", "from", "first day", "kuanzia"]),
        end: find(&["end", "last day", "until", "mwisho", "hadi"]),
        reason: find(&["reason", "sababu"]),
    }
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(30))).http_status_as_error(false).max_redirects(0).build().into()
}

fn get(url: &str, access_token: &str) -> Result<Value, String> {
    let mut response = agent().get(url).header("Authorization", &format!("Bearer {}", access_token)).call().map_err(|e| format!("Could not reach Google: {}", e))?;
    let status = response.status().as_u16();
    let body: Value = response.body_mut().read_json().unwrap_or(Value::Null);
    match status {
        200 => Ok(body),
        403 => Err("Google refused access to this form. Connect with the account that owns it, and check that the Forms API is enabled in your Google project.".into()),
        404 => Err("Google could not find that form for the connected account.".into()),
        _ => Err(body.pointer("/error/message").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| format!("Google returned error {}.", status))),
    }
}

pub fn fetch_form(base: &str, id: &str, access_token: &str) -> Result<Form, String> {
    parse_form(&get(&format!("{}/{}", base, form_id(id)?), access_token)?)
}

pub fn fetch_responses(base: &str, id: &str, access_token: &str) -> Result<Vec<Value>, String> {
    let (mut all, mut page) = (vec![], String::new());
    // 20 pages of 500 is far more than one organisation's form will hold
    for _ in 0..20 {
        let mut url = format!("{}/{}/responses?pageSize=500", base, form_id(id)?);
        if !page.is_empty() { url.push_str(&format!("&pageToken={}", percent(&page))); }
        let body = get(&url, access_token)?;
        if let Some(list) = body.get("responses").and_then(Value::as_array) { all.extend(list.iter().cloned()); }
        match body.get("nextPageToken").and_then(Value::as_str) { Some(next) if !next.is_empty() => page = next.to_string(), _ => break }
    }
    Ok(all)
}

fn post(url: &str, access_token: &str, body: &Value) -> Result<Value, String> {
    let mut response = agent().post(url).header("Authorization", &format!("Bearer {}", access_token)).send_json(body).map_err(|e| format!("Could not reach Google: {}", e))?;
    let status = response.status().as_u16();
    let reply: Value = response.body_mut().read_json().unwrap_or(Value::Null);
    if status == 200 { return Ok(reply); }
    Err(reply.pointer("/error/message").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| format!("Google returned error {}.", status)))
}

/// What goes into a new leave form.
pub struct Plan<'a> {
    pub organisation: &'a str,
    pub hr_email: &'a str,
    pub leave_types: &'a [String],
}

/// The forms Likizo can make. The first three feed Intake; answers to the others are read in Google.
pub const TEMPLATES: [&str; 7] = ["leave", "quick", "swahili", "cancel", "return", "details", "feedback"];
pub fn feeds_intake(template: &str) -> bool { matches!(template, "leave" | "quick" | "swahili") }

fn heading(template: &str) -> &'static str {
    match template {
        "quick" => "emergency leave",
        "swahili" => "ombi la likizo",
        "cancel" => "change or cancel leave",
        "return" => "return to work",
        "details" => "staff details update",
        "feedback" => "staff feedback",
        _ => "leave request",
    }
}

/// The changes that turn an empty form into the chosen template.
pub fn template_requests(template: &str, plan: &Plan) -> Vec<Value> {
    let text = |title: &str, help: &str, required: bool, paragraph: bool| json!({ "title": title, "description": help, "questionItem": { "question": { "required": required, "textQuestion": { "paragraph": paragraph } } } });
    let date = |title: &str, help: &str| json!({ "title": title, "description": help, "questionItem": { "question": { "required": true, "dateQuestion": { "includeYear": true } } } });
    let choice = |title: &str, help: &str, kind: &str, options: &[String]| json!({ "title": title, "description": help, "questionItem": { "question": { "required": true, "choiceQuestion": { "type": kind, "options": options.iter().map(|o| json!({ "value": o })).collect::<Vec<_>>() } } } });
    let page = |title: &str, help: &str| json!({ "title": title, "description": help, "pageBreakItem": {} });
    let list = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let evidence = if plan.hr_email.is_empty() { "Give the file to HR.".to_string() } else { format!("Email the file to {} with \"leave\" in the subject.", plan.hr_email) };

    let who = || vec![
        text("Staff number", "As printed on your staff ID.", true, false),
        text("Full name", "As it appears in your employment records.", true, false),
    ];
    let org = plan.organisation;
    let (about, items): (String, Vec<Value>) = match template {
        "quick" => (format!("For sudden leave from {org}. Send it as soon as you can, then tell your supervisor."), [who(), vec![
            choice("Leave type", "", "DROP_DOWN", plan.leave_types),
            date("Start date", "Your first day away."),
            date("End date", "Your best guess is fine."),
            text("Reason", "One line is enough.", true, true),
            text("Phone number while away", "", true, false),
        ]].concat()),
        "swahili" => (format!("Omba likizo kutoka {org}. Utapata namba ya kumbukumbu baada ya HR kupokea."), vec![
            text("Namba ya mfanyakazi", "Kama ilivyo kwenye kitambulisho chako.", true, false),
            text("Jina kamili", "Kama lilivyo kwenye kumbukumbu za kazi.", true, false),
            choice("Aina ya likizo", "", "DROP_DOWN", plan.leave_types),
            date("Kuanzia tarehe", "Siku yako ya kwanza ya likizo."),
            date("Hadi tarehe", "Siku yako ya mwisho ya likizo."),
            text("Sababu", "Maelezo mafupi yanatosha.", true, true),
            text("Atakayekusaidia kazi", "Jina la mfanyakazi mwenzako.", false, false),
            choice("Tamko", "", "CHECKBOX", &list(&["Maelezo niliyotoa ni ya kweli, na naelewa likizo haijaidhinishwa hadi HR ithibitishe."])),
        ]),
        "cancel" => (format!("Change or cancel leave you already asked {org} for."), [who(), vec![
            text("Reference number", "If you have it.", false, false),
            date("Original start date", ""),
            choice("What do you want to do?", "", "RADIO", &list(&["Cancel the leave", "Move it to new dates", "Make it shorter", "Make it longer"])),
            text("New dates", "Leave empty when cancelling.", false, false),
            text("Reason", "", true, true),
        ]].concat()),
        "return" => (format!("Tell {org} you are back at work."), [who(), vec![
            date("Date you returned", ""),
            choice("Did you return on the planned day?", "", "RADIO", &list(&["Yes", "No, earlier", "No, later"])),
            text("Anything HR should know?", "", false, true),
        ]].concat()),
        "details" => (format!("Keep your records at {org} up to date. Fill in only what has changed."), [who(), vec![
            text("New phone number", "", false, false),
            text("New email address", "", false, false),
            text("New home address", "", false, true),
            text("Emergency contact name", "", false, false),
            text("Emergency contact phone", "", false, false),
        ]].concat()),
        "feedback" => (format!("Tell {org} what is working and what is not. Your name is not asked."), vec![
            choice("How are things at work?", "", "RADIO", &list(&["Very good", "Good", "Fair", "Poor"])),
            text("What is working well?", "", false, true),
            text("What should change?", "", false, true),
        ]),
        _ => (format!("Request leave from {org}. It takes about two minutes. You will get a reference number once HR has received it."), vec![
        text("Staff number", "As printed on your staff ID.", true, false),
        text("Full name", "As it appears in your employment records.", true, false),
        page("Your leave", "Choose the dates you will be away. Weekends and public holidays are worked out for you."),
        choice("Leave type", "", "DROP_DOWN", plan.leave_types),
        date("Start date", "Your first day away."),
        date("End date", "Your last day away."),
        text("Reason", "A short explanation is enough.", true, true),
        page("Before you send", "Help your team cover for you."),
        text("Who will cover your work?", "A colleague's name.", false, false),
        text("Phone number while away", "In case something urgent comes up.", false, false),
        choice("Do you have a supporting document?", &format!("A doctor's note or receipt, if your leave needs one. {evidence}"), "RADIO", &list(&["Yes, I will send it to HR", "No, none is needed"])),
        choice("Declaration", "", "CHECKBOX", &list(&["The details above are true, and I understand that leave is not approved until HR confirms it."])),
        ]),
    };
    let mut requests = vec![json!({ "updateFormInfo": { "info": { "description": about }, "updateMask": "description" } })];
    if template != "feedback" {
        requests.push(json!({ "updateSettings": { "settings": { "emailCollectionType": "VERIFIED" }, "updateMask": "emailCollectionType" } }));
    }
    requests.extend(items.into_iter().enumerate().map(|(i, item)| json!({ "createItem": { "item": item, "location": { "index": i } } })));
    requests
}

/// Creates the form in the connected account, fills it and opens it for answers.
pub fn create_form(base: &str, access_token: &str, template: &str, plan: &Plan) -> Result<Form, String> {
    if !TEMPLATES.contains(&template) { return Err("Likizo does not have that form.".into()); }
    if plan.leave_types.is_empty() && feeds_intake(template) { return Err("Add at least one leave type first.".into()); }
    let title = if plan.organisation.is_empty() { heading(template).to_string() } else { format!("{} {}", plan.organisation, heading(template)) };
    let title = title.chars().next().map(|c| c.to_uppercase().collect::<String>() + &title[c.len_utf8()..]).unwrap_or_default();
    let made = post(base, access_token, &json!({ "info": { "title": title, "documentTitle": title } }))?;
    let id = form_id(made.get("formId").and_then(Value::as_str).ok_or("Google sent no form.")?)?;
    post(&format!("{base}/{id}:batchUpdate"), access_token, &json!({ "requests": template_requests(template, plan) }))?;
    post(&format!("{base}/{id}:setPublishSettings"), access_token, &json!({ "publishSettings": { "publishState": { "isPublished": true, "isAcceptingResponses": true } }, "updateMask": "publishState" }))?;
    fetch_form(base, &id, access_token)
}

#[derive(Serialize, Debug, Default, PartialEq)]
pub struct Imported { pub added: usize, pub known: usize, pub flagged: usize }

fn answer(response: &Value, question: &str) -> String {
    if question.is_empty() { return String::new(); }
    response.get("answers").and_then(|a| a.get(question)).and_then(|a| a.pointer("/textAnswers/answers")).and_then(Value::as_array)
        .map(|list| list.iter().filter_map(|x| x.get("value").and_then(Value::as_str)).collect::<Vec<_>>().join(", "))
        .unwrap_or_default().trim().to_string()
}

struct Person { id: String, code: String, name: String, location: Option<String>, designation: Option<String> }

fn people_where(conn: &Connection, column: &str, value: &str) -> Result<Vec<Person>, String> {
    let mut stmt = conn.prepare(&format!("SELECT id, employee_id, full_name, location_id, designation FROM employees WHERE deleted_at IS NULL AND lower(trim({column})) = lower(?1)")).map_err(err)?;
    let rows = stmt.query_map(params![value], |r| Ok(Person { id: r.get(0)?, code: r.get(1)?, name: r.get(2)?, location: r.get(3)?, designation: r.get(4)? })).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// Exactly one employee must match, and the email and staff number must not point at different people.
fn identify(conn: &Connection, address: &str, staff_no: &str) -> Result<Result<Person, String>, String> {
    let by_email = if address.is_empty() { vec![] } else { people_where(conn, "email", address)? };
    let by_code = if staff_no.is_empty() { vec![] } else { people_where(conn, "employee_id", staff_no)? };
    let who = [address, staff_no].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(", ");
    if let (Some(a), Some(b)) = (by_email.first(), by_code.first()) {
        if by_email.len() == 1 && a.id != b.id { return Ok(Err(format!("The email and staff number belong to different people ({}). Check who sent this.", who))); }
    }
    let mut found = if by_code.len() == 1 { by_code } else { by_email };
    Ok(match found.len() {
        1 => Ok(found.remove(0)),
        0 => Err(format!("Unknown sender{}. No employee has this email or staff number.", if who.is_empty() { String::new() } else { format!(" ({})", who) })),
        _ => Err(format!("More than one employee uses {}. Check who sent this.", who)),
    })
}

/// Adds new responses to Intake. A response already seen is never added again, even if it was edited.
pub fn import(conn: &mut Connection, form: &str, map: &Mapping, responses: &[Value]) -> Result<Imported, String> {
    let tx = conn.transaction().map_err(err)?;
    let now = chrono::Utc::now().to_rfc3339();
    let mut out = Imported::default();
    for r in responses {
        let Some(response_id) = r.get("responseId").and_then(Value::as_str) else { continue };
        let seen: Option<i64> = tx.query_row("SELECT 1 FROM form_responses WHERE form_id = ?1 AND response_id = ?2", params![form, response_id], |x| x.get(0)).optional().map_err(err)?;
        if seen.is_some() { out.known += 1; continue; }

        // an address Google collected beats one typed into a question
        let collected = r.get("respondentEmail").and_then(Value::as_str).unwrap_or("").trim().to_string();
        let address = if collected.is_empty() { answer(r, &map.email) } else { collected };
        let person = identify(&tx, &address, &answer(r, &map.staff_no))?;

        let mut notes: Vec<String> = vec![];
        let (code, employee, name, location, designation) = match person {
            Ok(p) => (Some(p.code), Some(p.id), p.name, p.location, p.designation),
            Err(why) => { notes.push(why); (None, None, if address.is_empty() { "Unknown sender".to_string() } else { address.clone() }, None, None) }
        };
        let kind = answer(r, &map.leave_type);
        let leave_type: Option<String> = tx.query_row("SELECT id FROM leave_types WHERE lower(name) = lower(?1) AND deleted_at IS NULL LIMIT 1", params![kind], |x| x.get(0)).optional().map_err(err)?;
        if leave_type.is_none() && !kind.is_empty() { notes.push(format!("Leave type \"{}\" is not one of yours.", kind)); }

        let date = |q: &str| NaiveDate::parse_from_str(&answer(r, q), "%Y-%m-%d").ok();
        let (start, end) = (date(&map.start), date(&map.end));
        let days = match (start, end) {
            (Some(s), Some(e)) if e >= s => Some(((e - s).num_days() + 1) as f64),
            (Some(_), Some(_)) => { notes.push("The end date is before the start date.".into()); None }
            _ => { notes.push("A start or end date is missing.".into()); None }
        };
        let reason = answer(r, &map.reason);
        let submitted = r.get("lastSubmittedTime").or_else(|| r.get("createTime")).and_then(Value::as_str).unwrap_or(&now).to_string();
        if !notes.is_empty() { out.flagged += 1; }

        let intake = uuid::Uuid::now_v7().to_string();
        tx.execute(
            "INSERT INTO intake_items (id, first_name, middle_name, last_name, employee_id, location_id, designation, leave_type_id, reason, expected_days, received_via, received_date, status, start_date, end_date, note, created_at, updated_at, device_id)
             VALUES (?1, ?2, '', '', ?3, ?4, ?5, ?6, ?7, ?8, 'Google Form', ?9, 'Received', ?10, ?11, ?12, ?13, ?13, 'local')",
            params![intake, name, code, location, designation, leave_type, (!reason.is_empty()).then_some(reason), days, submitted,
                start.map(|d| d.to_string()), end.map(|d| d.to_string()), (!notes.is_empty()).then(|| notes.join(" ")), now],
        ).map_err(err)?;
        tx.execute(
            "INSERT INTO form_responses (id, form_id, response_id, intake_id, employee_id, payload, status, submitted_at, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'new', ?7, ?8)",
            params![uuid::Uuid::now_v7().to_string(), form, response_id, intake, employee, r.to_string(), submitted, now],
        ).map_err(err)?;
        out.added += 1;
    }
    tx.commit().map_err(err)?;
    Ok(out)
}
