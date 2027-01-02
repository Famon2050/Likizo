//! Leave that somebody else approves. The computer sends a card to the approval server, collects the
//! answers, applies the final one through the same checks as a decision at the desk, and keeps the proof.
use std::collections::BTreeMap;
use std::time::Duration;

use base64::Engine;
use rand::Rng;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::{applications, documents, reports};

pub mod commands;

pub const SERVER: &str = "https://bzaacwhmhobrhmyrdvfi.supabase.co/functions/v1/approve";

fn err(e: impl std::fmt::Display) -> String { e.to_string() }

use crate::drive::{put, setting};

fn load<T: Default + serde::de::DeserializeOwned>(c: &Connection, key: &str) -> T { serde_json::from_str(&setting(c, key)).unwrap_or_default() }
fn save<T: Serialize>(c: &Connection, key: &str, value: &T) -> Result<(), String> { put(c, key, &serde_json::to_string(value).map_err(err)?) }

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Approver { pub id: String, pub name: String, pub role: String, pub email: String, pub phone: String }

#[derive(Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Setup {
    pub people: Vec<Approver>,
    /// Department name to approver ids in order; "" is everyone else.
    pub routes: BTreeMap<String, Vec<String>>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Answer { pub step: usize, pub name: String, pub role: String, pub decision: String, pub note: String, pub at: String, pub device: String, #[serde(rename = "sentTo")] pub sent_to: String }

/// What the server says about one request.
#[derive(Deserialize, Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Remote { pub r#ref: String, pub status: String, pub step: usize, pub steps: usize, pub waiting_on: String, pub expired: bool, pub answers: Vec<Answer> }

/// What this computer knows about a request it sent, keyed by the leave record.
#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Track {
    /// "open", "approved", "rejected" or "withdrawn"
    pub status: String,
    pub step: usize,
    pub steps: usize,
    pub waiting_on: String,
    pub expired: bool,
    pub answers: Vec<Answer>,
    /// The latest link, so it can be passed on by hand. It opens nothing without the approver's code.
    pub link: String,
    /// What the computer did with the final answer.
    pub outcome: String,
    pub settled: bool,
    /// The leave as it was when sent. An answer only counts while this still holds.
    pub basis: String,
}

pub fn setup(c: &Connection) -> Setup { load(c, "approval_setup") }
pub fn tracks(c: &Connection) -> BTreeMap<String, Track> { load(c, "approval_requests") }
pub fn save_tracks(c: &Connection, t: &BTreeMap<String, Track>) -> Result<(), String> { save(c, "approval_requests", t) }

pub fn save_setup(c: &Connection, mut s: Setup) -> Result<(), String> {
    for p in &mut s.people {
        p.name = p.name.trim().into();
        p.email = p.email.trim().to_lowercase();
        p.phone = p.phone.trim().into();
        if p.name.is_empty() { return Err("Every approver needs a name.".into()); }
        if p.email.is_empty() && p.phone.is_empty() { return Err(format!("{} needs an email address or a phone number.", p.name)); }
        if p.id.is_empty() { p.id = uuid::Uuid::now_v7().to_string(); }
    }
    for route in s.routes.values_mut() {
        route.retain(|id| s.people.iter().any(|p| &p.id == id));
        route.dedup();
        if route.len() > 3 { return Err("A request can pass through three approvers at most.".into()); }
    }
    s.routes.retain(|_, r| !r.is_empty());
    save(c, "approval_setup", &s)
}

/// The people a request for this leave record would go to, in order.
pub fn chain(c: &Connection, application: &str) -> Vec<Approver> {
    let department: String = c.query_row("SELECT TRIM(COALESCE(e.department, '')) FROM applications a JOIN employees e ON e.id = a.employee_id WHERE a.id = ?1", params![application], |r| r.get(0)).unwrap_or_default();
    let s = setup(c);
    s.routes.get(&department).or_else(|| s.routes.get("")).map(|ids| ids.iter().filter_map(|id| s.people.iter().find(|p| &p.id == id).cloned()).collect()).unwrap_or_default()
}

// ------------------------------------------------------------- the card

/// What an approver is really saying yes to.
pub fn basis(c: &Connection, application: &str) -> String {
    c.query_row("SELECT leave_type_id || '|' || start_date || '|' || end_date || '|' || days_deducted FROM applications WHERE id = ?1", params![application], |r| r.get(0)).unwrap_or_default()
}

pub fn card(c: &Connection, application: &str, note: &str) -> Result<Value, String> {
    c.query_row(
        "SELECT e.full_name, e.employee_id, COALESCE(e.designation, ''), COALESCE(e.department, ''), t.name, a.start_date, a.end_date, a.reporting_date, a.days_deducted, a.reference, a.status, e.id, t.id,
                (SELECT COALESCE(i.reason, '') FROM intake_items i WHERE i.application_id = a.id AND i.deleted_at IS NULL LIMIT 1)
         FROM applications a JOIN employees e ON e.id = a.employee_id JOIN leave_types t ON t.id = a.leave_type_id
         WHERE a.id = ?1 AND a.deleted_at IS NULL", params![application], |r| {
            let status: String = r.get(10)?;
            let (employee, leave_type): (String, String) = (r.get(11)?, r.get(12)?);
            let balance: f64 = c.query_row("SELECT COALESCE(SUM(amount), 0.0) FROM ledger_entries WHERE employee_id = ?1 AND leave_type_id = ?2 AND deleted_at IS NULL", params![employee, leave_type], |b| b.get(0))?;
            Ok((status, json!({
                "employee": r.get::<_, String>(0)?, "code": r.get::<_, String>(1)?, "job": r.get::<_, String>(2)?, "department": r.get::<_, String>(3)?,
                "type": r.get::<_, String>(4)?, "start": r.get::<_, String>(5)?, "end": r.get::<_, String>(6)?, "back": r.get::<_, Option<String>>(7)?.unwrap_or_default(),
                "days": r.get::<_, f64>(8)?, "balance": balance, "reason": r.get::<_, Option<String>>(13)?.unwrap_or_default().chars().take(500).collect::<String>(), "reference": r.get::<_, String>(9)?, "note": note.trim().chars().take(500).collect::<String>(),
            })))
        })
        .map_err(|_| "That leave record was not found.".to_string())
        .and_then(|(status, card)| if status == "Registered" { Ok(card) } else { Err(format!("Only leave waiting for a decision can be sent. This one is {}.", status.to_lowercase())) })
}

// ------------------------------------------------------------- the server

#[derive(Clone)]
pub struct Account { pub org: String, pub secret: String }

pub fn account(c: &Connection) -> Option<Account> {
    Some(Account { org: setting(c, "approval_org"), secret: setting(c, "approval_secret") }).filter(|a| !a.org.is_empty() && !a.secret.is_empty())
}

pub fn new_account() -> Account {
    let mut org = [0u8; 16];
    let mut secret = [0u8; 32];
    rand::rng().fill_bytes(&mut org);
    rand::rng().fill_bytes(&mut secret);
    Account { org: org.iter().map(|b| format!("{b:02x}")).collect(), secret: base64::engine::general_purpose::STANDARD.encode(secret) }
}

pub fn call(server: &str, account: &Account, action: &str, mut body: Value) -> Result<Value, String> {
    body["action"] = json!(action);
    body["org"] = json!(account.org);
    body["secret"] = json!(account.secret);
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(40))).http_status_as_error(false).max_redirects(0).build().into();
    let mut r = agent.post(server).send_json(body).map_err(|e| format!("Could not reach the approval server: {e}"))?;
    let status = r.status().as_u16();
    let value: Value = r.body_mut().read_json().unwrap_or_default();
    if (200..300).contains(&status) { return Ok(value); }
    Err(value["error"].as_str().map(str::to_string).unwrap_or_else(|| format!("The approval server did not answer properly ({status}). A free server may be paused: open Supabase and restore it.")))
}

// ------------------------------------------------------------- answers

fn word(decision: &str) -> &str {
    match decision { "approved" => "Approved", "rejected" => "Rejected", _ => "Pending" }
}

/// The proof, kept on the employee's file.
fn evidence(c: &Connection, application: &str, remote: &Remote, outcome: &str) -> Result<(), String> {
    let (employee_id, name, code, leave, start, end, days, reference): (String, String, String, String, String, String, f64, String) = c.query_row(
        "SELECT e.id, e.full_name, e.employee_id, t.name, a.start_date, a.end_date, a.days_deducted, a.reference FROM applications a JOIN employees e ON e.id = a.employee_id JOIN leave_types t ON t.id = a.leave_type_id WHERE a.id = ?1",
        params![application], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?))).map_err(err)?;
    let organisation = setting(c, "org_name");
    let pair = |k: &str, v: String| vec![k.to_string(), v];
    let mut sections = vec![reports::pdf::Section {
        heading: "Request".into(), header: vec![], widths: vec![1.0, 2.0],
        rows: vec![pair("Employee", format!("{name} ({code})")), pair("Leave", leave), pair("Dates", format!("{start} to {end}, {days} day(s)")), pair("Reference", reference.clone())],
    }];
    // an answer with no address was typed in here, not given through the page
    let here = remote.answers.iter().all(|a| a.sent_to.is_empty());
    for a in &remote.answers {
        let mut rows = vec![pair("Answer", word(&a.decision).into()), pair("By", if a.role.is_empty() { a.name.clone() } else { format!("{}, {}", a.name, a.role) }), pair("When (UTC)", a.at.chars().take(19).collect::<String>().replace('T', " "))];
        if !a.note.is_empty() { rows.push(pair("Note", a.note.clone())); }
        if here { rows.push(pair("Recorded", a.device.clone())); }
        else { rows.extend([pair("Code sent to", a.sent_to.clone()), pair("Device", a.device.clone())]); }
        sections.push(reports::pdf::Section { heading: format!("Approver {} of {}", a.step + 1, remote.steps), header: vec![], widths: vec![1.0, 2.0], rows });
    }
    let mark: String = Sha256::digest(serde_json::to_vec(&(&reference, &remote.answers)).map_err(err)?).iter().map(|b| format!("{b:02x}")).collect();
    sections.push(reports::pdf::Section { heading: "Record".into(), header: vec![], widths: vec![1.0, 2.0], rows: vec![pair("Outcome", outcome.into()), pair("Fingerprint", mark)] });
    let pdf = reports::pdf::document(&reports::pdf::Document {
        organisation: &organisation, details: "", title: "Leave approval record", subtitle: if here { "Answer received another way and recorded by HR" } else { "Answers given through the Likizo approval page" },
        generated: &chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(), sections: &sections, logo: None,
    });
    documents::add(c, &documents::NewDocument { employee_id: &employee_id, application_id: Some(application), name: &format!("Approval {reference}.pdf"), kind: "Approval record", note: outcome, source: "Upload", data: &pdf })?;
    Ok(())
}

/// Takes in what the server says. Returns the leave records decided just now, and the ones whose
/// request should be withdrawn because they were already dealt with at the desk.
pub fn apply(c: &mut Connection, remotes: &[Remote]) -> Result<(Vec<String>, Vec<String>), String> {
    let mut all = tracks(c);
    let (mut decided, mut stale) = (vec![], vec![]);
    for remote in remotes {
        let Some(track) = all.get_mut(&remote.r#ref) else { continue };
        if track.settled { continue; }
        let application = remote.r#ref.clone();
        let now: String = c.query_row("SELECT status FROM applications WHERE id = ?1 AND deleted_at IS NULL", params![application], |r| r.get(0)).unwrap_or_else(|_| "Removed".into());
        (track.status, track.step, track.steps, track.waiting_on, track.expired, track.answers) = (remote.status.clone(), remote.step, remote.steps, remote.waiting_on.clone(), remote.expired, remote.answers.clone());
        let changed = now == "Registered" && track.basis != basis(c, &application);
        match remote.status.as_str() {
            "open" if changed => {
                stale.push(application);
                (track.status, track.settled) = ("withdrawn".into(), true);
                track.outcome = "The leave was changed after it was sent, so the request was withdrawn. Send it again.".into();
            }
            "open" if now != "Registered" => { stale.push(application); track.status = "withdrawn".into(); track.settled = true; }
            "approved" | "rejected" => {
                let decision = word(&remote.status).to_string();
                track.outcome = if changed {
                    format!("{decision} by the approvers, but the leave was changed after it was sent. Nothing was recorded. Send it again.")
                } else if now == "Registered" {
                    let reason = remote.answers.last().map(|a| a.note.clone()).filter(|n| !n.is_empty());
                    match applications::process_decision(c, applications::DecisionRequest { id: application.clone(), decision: decision.clone(), reason }) {
                        Ok(()) => { decided.push(application.clone()); format!("{decision} and recorded.") }
                        Err(e) => format!("{decision} by the approvers, but not recorded: {e}"),
                    }
                } else {
                    format!("{decision} by the approvers after it was already {} here. Nothing was changed.", now.to_lowercase())
                };
                track.settled = true;
                if let Err(e) = evidence(c, &application, remote, &track.outcome) { track.outcome.push_str(&format!(" The proof could not be saved: {e}")); }
            }
            "withdrawn" => track.settled = true,
            _ => {}
        }
    }
    save_tracks(c, &all)?;
    Ok((decided, stale))
}

/// An answer that reached HR another way: a call, a signed note. The proof says it was typed in here.
pub fn record(c: &mut Connection, application: &str, decision: &str, from: &str, note: &str) -> Result<(), String> {
    let (from, note) = (from.trim(), note.trim());
    if !matches!(decision, "Approved" | "Rejected") { return Err("Choose approved or rejected.".into()); }
    if from.is_empty() || note.is_empty() { return Err("Write who answered and how the answer reached you.".into()); }
    let mut all = tracks(c);
    if all.get(application).is_some_and(|t| t.status == "open") { return Err("Withdraw the link you sent first.".into()); }
    applications::process_decision(c, applications::DecisionRequest { id: application.to_string(), decision: decision.to_string(), reason: Some(note.to_string()) })?;
    let status = decision.to_lowercase();
    let answer = Answer { step: 0, name: from.into(), role: String::new(), decision: status.clone(), note: note.into(), at: chrono::Utc::now().to_rfc3339(), device: "By HR in Likizo".into(), sent_to: String::new() };
    let remote = Remote { r#ref: application.into(), status: status.clone(), step: 0, steps: 1, waiting_on: String::new(), expired: false, answers: vec![answer] };
    let mut outcome = format!("{decision}, recorded by you.");
    if let Err(e) = evidence(c, application, &remote, &outcome) { outcome.push_str(&format!(" The proof could not be saved: {e}")); }
    all.insert(application.into(), Track { status, steps: 1, answers: remote.answers, outcome, settled: true, ..Track::default() });
    save_tracks(c, &all)
}
