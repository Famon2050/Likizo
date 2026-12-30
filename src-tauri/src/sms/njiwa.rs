//! Njiwa SMS (https://njiwasms.com/api/v1). One send covers many numbers; each person's progress,
//! up to delivery on the phone, is read from the send's message list.
use std::time::Duration;

use serde_json::{json, Value};

use super::{normalize_msisdn, Balance, Gateway, Quote, SmsError, Submission, NJIWA};

pub const BASE_URL: &str = "https://njiwasms.com/api/v1";
pub const MAX_CHARS: usize = 1600;
const PAGE: usize = 200;

#[derive(Clone)]
pub struct Client { base: String, token: String }

/// Ids and counts may arrive as text or as numbers.
fn text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn field(v: &Value, name: &str) -> Option<String> { v.get(name).and_then(text) }
fn count(v: &Value, name: &str) -> i64 { field(v, name).and_then(|n| n.parse().ok()).unwrap_or(0) }
fn odd() -> SmsError { SmsError::Retry("Njiwa SMS sent an unexpected reply.".into()) }
fn plus(numbers: &[String]) -> Vec<String> { numbers.iter().map(|n| format!("+{}", n.trim_start_matches('+'))).collect() }

fn explain(status: u16, body: Option<&Value>) -> SmsError {
    let error = body.and_then(|b| b.get("error"));
    let code = error.and_then(|e| e.get("code")).and_then(Value::as_str).unwrap_or("");
    let said = error.and_then(|e| e.get("message")).and_then(Value::as_str).unwrap_or("");
    let text = match status {
        401 => "Njiwa SMS did not accept the API key. Check that it is complete, not expired and not revoked.".to_string(),
        402 => format!("Not enough Njiwa SMS credits. Top up and press retry. {}", said).trim().to_string(),
        403 if code == "missing_scope" => "The Njiwa SMS key is missing a permission. It needs sms:send, sms:read and account:read.".to_string(),
        429 => "Njiwa SMS is asking us to slow down. Send the rest in a minute.".to_string(),
        _ if said.is_empty() => format!("Njiwa SMS returned error {}.", status),
        _ => format!("Njiwa SMS: {}", said),
    };
    if status == 429 || status >= 500 { SmsError::Retry(text) } else { SmsError::Rejected(text) }
}

impl Client {
    pub fn new(base: &str, token: &str) -> Client { Client { base: base.trim_end_matches('/').to_string(), token: token.to_string() } }

    fn call(&self, path: &str, body: Option<&Value>, key: Option<&str>) -> Result<(u16, Value), SmsError> {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(40)))
            .http_status_as_error(false)
            // the key must never follow a redirect to somewhere else
            .max_redirects(0)
            .build()
            .into();
        let url = format!("{}{}", self.base, path);
        let auth = format!("Bearer {}", self.token);
        let sent = match body {
            None => agent.get(&url).header("Authorization", &auth).header("Accept", "application/json").call(),
            Some(body) => {
                let mut req = agent.post(&url).header("Authorization", &auth).header("Accept", "application/json");
                if let Some(key) = key { req = req.header("Idempotency-Key", key); }
                req.send_json(body)
            }
        };
        let mut response = sent.map_err(|e| SmsError::Retry(format!("Could not reach Njiwa SMS: {}", e)))?;
        let status = response.status().as_u16();
        let value: Option<Value> = response.body_mut().read_json().ok();
        if (200..300).contains(&status) { return value.map(|v| (status, v)).ok_or_else(|| SmsError::Retry("Njiwa SMS sent an unreadable reply.".into())); }
        Err(explain(status, value.as_ref()))
    }

    fn get(&self, path: &str) -> Result<Value, SmsError> { Ok(self.call(path, None, None)?.1) }

    /// (number, status, why it failed) for everyone in one send.
    fn messages(&self, id: &str) -> Result<Vec<(String, String, Option<String>)>, SmsError> {
        let mut all = vec![];
        for page in 1.. {
            let reply = self.get(&format!("/sms/{}/messages?page={}&limit={}", id, page, PAGE))?;
            let rows = reply.get("data").and_then(Value::as_array).ok_or_else(odd)?;
            all.extend(rows.iter().filter_map(|r| Some((normalize_msisdn(&field(r, "to")?)?, field(r, "status")?, field(r, "error")))));
            if rows.is_empty() || page * PAGE >= count(&reply, "total") as usize { break; }
        }
        Ok(all)
    }
}

impl Gateway for Client {
    fn id(&self) -> &'static str { NJIWA }

    fn quote(&self, sender: &str, message: &str, recipients: &[String]) -> Result<Quote, SmsError> {
        let (_, reply) = self.call("/sms/estimate", Some(&json!({ "sender_id": sender, "to": plus(recipients), "message": message })), None)?;
        let n = count(&reply, "recipients");
        let credits = count(&reply, "credits");
        Ok(Quote { recipient_count: n, duplicates_removed: 0, segments: if n > 0 { (credits + n - 1) / n } else { 0 }, sms_units: credits, cost_tzs: 0.0 })
    }

    fn send(&self, sender: &str, message: &str, recipients: &[String], key: &str) -> Result<Submission, SmsError> {
        if message.chars().count() > MAX_CHARS { return Err(SmsError::Rejected(format!("Njiwa SMS allows at most {} characters in one text.", MAX_CHARS))); }
        let (_, reply) = self.call("/sms", Some(&json!({ "sender_id": sender, "to": plus(recipients), "message": message })), Some(key))?;
        if reply.get("test").and_then(Value::as_bool) == Some(true) {
            return Err(SmsError::Rejected("Test key: Njiwa SMS checked this text but did not send it. Add a live key, then press retry.".into()));
        }
        Ok(Submission { id: field(&reply, "id").ok_or_else(odd)?, status: field(&reply, "status").unwrap_or_else(|| "queued".into()), recipient_count: count(&reply, "recipients"), sms_units: count(&reply, "credits"), ..Default::default() })
    }

    fn submission(&self, id: &str) -> Result<Submission, SmsError> {
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') { return Err(SmsError::Rejected("Unknown send.".into())); }
        let send = match self.call(&format!("/sms/{}", id), None, None) {
            Ok((_, v)) => v,
            // a send from another account must not stop the others being checked
            Err(SmsError::Rejected(m)) if m.to_lowercase().contains("not found") => {
                return Ok(Submission { id: id.to_string(), status: "needs_review".into(), reason: Some("Njiwa SMS no longer has this text.".into()), ..Default::default() });
            }
            Err(e) => return Err(e),
        };
        let status = field(&send, "status").ok_or_else(odd)?;
        let each = self.messages(id)?;
        let finished = matches!(status.as_str(), "completed" | "cancelled");
        Ok(Submission { id: id.to_string(), status, each, finished, ..Default::default() })
    }

    fn balance(&self) -> Result<Balance, SmsError> {
        let credits = field(&self.get("/account")?, "balance").and_then(|b| b.parse::<f64>().ok()).ok_or_else(odd)?;
        Ok(Balance { sms_credits: credits, balance_tzs: 0.0 })
    }

    fn senders(&self) -> Result<Vec<String>, SmsError> {
        let reply = self.get("/sender-ids")?;
        Ok(reply.get("data").and_then(Value::as_array).ok_or_else(odd)?.iter().filter_map(|r| field(r, "name")).collect())
    }
}
