//! SwalaSMS developer API (https://swalasms.com/api). Unlike WeSendSMS it reports delivery to the handset.
//! Its description leaves several live replies untyped, so replies are read forgivingly.
use std::time::Duration;

use serde_json::{json, Value};

use super::{normalize_msisdn, Balance, Gateway, Quote, SmsError, Submission, SWALA};

pub const BASE_URL: &str = "https://swalasms.com/api";
pub const MAX_CHARS: usize = 1600;

#[derive(Clone)]
pub struct Client { base: String, token: String }

fn text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn first(v: &Value, names: &[&str]) -> Option<String> { names.iter().find_map(|n| v.get(n).and_then(text)) }

/// `data` as an object, whether it came bare, wrapped, or as a one-item list.
fn data(v: &Value) -> &Value {
    let d = v.get("data").unwrap_or(v);
    d.as_array().and_then(|a| a.first()).unwrap_or(d)
}

fn rows(v: &Value) -> Vec<Value> {
    let d = v.get("data").unwrap_or(v);
    d.as_array().or_else(|| d.get("data").and_then(Value::as_array)).cloned().unwrap_or_default()
}

fn plus(numbers: &[String]) -> Vec<String> { numbers.iter().map(|n| format!("+{}", n.trim_start_matches('+'))).collect() }

/// Parts an SMS is billed as: 160 plain characters, or 70 once any other symbol appears.
pub fn parts(message: &str) -> i64 {
    let n = message.chars().count() as i64;
    let (single, multi) = if message.is_ascii() { (160, 153) } else { (70, 67) };
    if n <= single { 1 } else { (n + multi - 1) / multi }
}

fn explain(status: u16, body: Option<&Value>) -> SmsError {
    let said = body.and_then(|b| b.get("message")).and_then(Value::as_str).unwrap_or("");
    let text = match status {
        401 => "SwalaSMS did not accept the API key. Check that it is complete and still active.".to_string(),
        403 => "The SwalaSMS key does not have permission for this.".to_string(),
        429 => "SwalaSMS is asking us to slow down. Send the rest in a minute.".to_string(),
        _ if said.is_empty() => format!("SwalaSMS returned error {}.", status),
        _ => format!("SwalaSMS: {}", said),
    };
    let unsure = body.and_then(|b| b.get("acceptance_state")).and_then(Value::as_str) == Some("UNKNOWN");
    if unsure || status == 429 || status >= 500 { SmsError::Retry(text) } else { SmsError::Rejected(text) }
}

impl Client {
    pub fn new(base: &str, token: &str) -> Client { Client { base: base.trim_end_matches('/').to_string(), token: token.to_string() } }

    fn call(&self, path: &str, body: Option<&Value>, key: Option<&str>) -> Result<Value, SmsError> {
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
        let mut response = sent.map_err(|e| SmsError::Retry(format!("Could not reach SwalaSMS: {}", e)))?;
        let status = response.status().as_u16();
        let value: Option<Value> = response.body_mut().read_json().ok();
        if (200..300).contains(&status) {
            let value = value.ok_or_else(|| SmsError::Retry("SwalaSMS sent an unreadable reply.".into()))?;
            if value.get("success").and_then(Value::as_bool) == Some(false) { return Err(explain(422, Some(&value))); }
            return Ok(value);
        }
        Err(explain(status, value.as_ref()))
    }

    fn send_one(&self, sender: &str, message: &str, number: &str, key: &str) -> Result<Submission, SmsError> {
        let reply = self.call("/v1/sms/messages", Some(&json!({ "recipient": number, "sender_id": sender, "body": message })), Some(key))?;
        let d = data(&reply);
        let id = first(d, &["uid", "message_uid"]).or_else(|| d.get("message").and_then(|m| first(m, &["uid", "message_uid"]))).or_else(|| first(&reply, &["uid", "message_uid"]));
        Ok(Submission { id: id.unwrap_or_default(), status: first(d, &["status"]).unwrap_or_else(|| "queued".into()), recipient_count: 1, ..Default::default() })
    }

    /// Repeating one text through the single endpoint is rate-limited, so groups go as a campaign.
    fn send_many(&self, sender: &str, message: &str, numbers: &[String], key: &str) -> Result<Submission, SmsError> {
        let reply = self.call("/v2/sms/send-bulk", Some(&json!({ "recipients": numbers, "message": message, "sender_id": sender })), Some(key))?;
        let d = data(&reply);
        let number_of = |row: &Value| first(row, &["recipient", "to", "phone", "number"]).and_then(|n| normalize_msisdn(&n));
        let refused: Vec<(String, String)> = d.get("failures").and_then(Value::as_array).map(|f| f.iter()
            // a number listed twice was still sent once
            .filter(|row| !row.get("message").and_then(Value::as_str).unwrap_or("").contains("more than once"))
            .filter_map(|row| Some((number_of(row)?, first(row, &["message"]).unwrap_or_else(|| "Refused".into())))).collect()).unwrap_or_default();
        let listed = d.get("messages").and_then(Value::as_array).cloned().unwrap_or_default();
        // rows that do not name their number are in the order sent, leaving out the refused ones
        let mut in_order = numbers.iter().filter_map(|n| normalize_msisdn(n)).filter(|n| !refused.iter().any(|(r, _)| r == n));
        let parts = listed.iter().filter_map(|row| {
            let next = in_order.next();
            Some((number_of(row).or(next)?, first(row, &["message_uid", "uid"])?))
        }).collect();
        Ok(Submission { id: first(d, &["uid"]).unwrap_or_default(), status: first(d, &["status"]).unwrap_or_else(|| "queued".into()), recipient_count: numbers.len() as i64, parts, refused, ..Default::default() })
    }
}

impl Gateway for Client {
    fn id(&self) -> &'static str { SWALA }

    /// SwalaSMS has no price check for a message, so this only counts the units.
    fn quote(&self, _sender: &str, message: &str, recipients: &[String]) -> Result<Quote, SmsError> {
        let n = recipients.len() as i64;
        Ok(Quote { recipient_count: n, duplicates_removed: 0, segments: parts(message), sms_units: n * parts(message), cost_tzs: 0.0 })
    }

    fn send(&self, sender: &str, message: &str, recipients: &[String], key: &str) -> Result<Submission, SmsError> {
        if message.chars().count() > MAX_CHARS { return Err(SmsError::Rejected(format!("SwalaSMS allows at most {} characters in one text.", MAX_CHARS))); }
        let numbers = plus(recipients);
        match numbers.as_slice() {
            [one] => self.send_one(sender, message, one, key),
            _ => self.send_many(sender, message, &numbers, key),
        }
    }

    fn submission(&self, id: &str) -> Result<Submission, SmsError> {
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') { return Err(SmsError::Rejected("Unknown message.".into())); }
        let reply = self.call(&format!("/v1/sms/messages/{}", id), None, None)?;
        let d = data(&reply);
        let status = first(d, &["status"]).ok_or_else(|| SmsError::Retry("SwalaSMS sent an unexpected reply.".into()))?;
        Ok(Submission { id: id.to_string(), status, reason: first(d, &["failure_reason"]), ..Default::default() })
    }

    fn balance(&self) -> Result<Balance, SmsError> {
        let reply = self.call("/v1/balance", None, None)?;
        let units = first(data(&reply), &["balance"]).and_then(|b| b.replace(',', "").parse::<f64>().ok())
            .ok_or_else(|| SmsError::Retry("SwalaSMS sent an unexpected reply.".into()))?;
        Ok(Balance { sms_credits: units, balance_tzs: 0.0 })
    }

    fn senders(&self) -> Result<Vec<String>, SmsError> {
        let reply = self.call("/v1/sender-ids", None, None)?;
        Ok(rows(&reply).iter()
            .filter(|r| r.get("is_usable").and_then(Value::as_bool).unwrap_or_else(|| r.get("status").and_then(Value::as_str) == Some("approved")))
            .filter_map(|r| first(r, &["sender_id", "name"])).collect())
    }
}
