//! The two SMS providers. Network calls only; nothing here touches the database.
//! This file is WeSendSMS v2 (https://wesendsms.co.tz/api/v2); `njiwa` is Njiwa SMS.
//! "submitted" means the provider accepted a message, not that a phone received it.
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub mod njiwa;

pub const WESEND: &str = "wesend";
pub const NJIWA: &str = "njiwa";

pub fn provider_name(id: &str) -> &'static str { if id == NJIWA { "Njiwa SMS" } else { "WeSendSMS" } }

/// What Likizo needs from a provider, so either one can be switched in.
pub trait Gateway: Send {
    fn id(&self) -> &'static str;
    fn quote(&self, sender: &str, message: &str, recipients: &[String]) -> Result<Quote, SmsError>;
    /// The same key with the same content never charges twice.
    fn send(&self, sender: &str, message: &str, recipients: &[String], key: &str) -> Result<Submission, SmsError>;
    fn submission(&self, id: &str) -> Result<Submission, SmsError>;
    fn balance(&self) -> Result<Balance, SmsError>;
    fn senders(&self) -> Result<Vec<String>, SmsError>;
}

pub const BASE_URL: &str = "https://wesendsms.co.tz/api/v2";
pub const MAX_RECIPIENTS: usize = 1000;
pub const MAX_CHARS: usize = 4020;

/// Tanzanian mobile numbers as 255XXXXXXXXX. Local (07.., 06..) and international forms are accepted.
pub fn normalize_msisdn(raw: &str) -> Option<String> {
    let compact: String = raw.chars().filter(|c| !matches!(c, ' ' | '-' | '(' | ')' | '.')).collect();
    let digits = compact.strip_prefix('+').unwrap_or(&compact);
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) { return None; }
    let national = if digits.len() == 12 && digits.starts_with("255") { &digits[3..] }
        else if digits.len() == 10 && digits.starts_with('0') { &digits[1..] }
        else if digits.len() == 9 { digits }
        else { return None };
    matches!(national.as_bytes()[0], b'6' | b'7').then(|| format!("255{}", national))
}

#[derive(Debug, PartialEq)]
pub enum SmsError {
    /// Nothing is certain (no connection, rate limit, server fault): try again with the SAME key.
    Retry(String),
    /// The provider refused it: something has to change first.
    Rejected(String),
}

impl SmsError {
    pub fn message(&self) -> &str { match self { SmsError::Retry(m) | SmsError::Rejected(m) => m } }
}

#[derive(Deserialize, Serialize, Debug, Clone, Default)]
pub struct Submission {
    pub id: String,
    #[serde(default)] pub status: String,
    #[serde(default)] pub recipient_count: i64,
    #[serde(default)] pub sms_units: i64,
    #[serde(default)] pub cost_tzs: f64,
    /// (number, message id) where the provider tracks each person separately.
    #[serde(skip)] pub parts: Vec<(String, String)>,
    /// Numbers refused while the rest of the send went ahead: (number, why).
    #[serde(skip)] pub refused: Vec<(String, String)>,
    /// Why delivery failed, when the provider says.
    #[serde(skip)] pub reason: Option<String>,
    /// (number, status, why) for each person, where the provider lists them under one send.
    #[serde(skip)] pub each: Vec<(String, String, Option<String>)>,
    /// The provider has nothing more to do with this send.
    #[serde(skip)] pub finished: bool,
}

#[derive(Deserialize, Serialize, Debug, Clone, Default)]
pub struct Quote {
    #[serde(default)] pub recipient_count: i64,
    #[serde(default)] pub duplicates_removed: i64,
    #[serde(default)] pub segments: i64,
    #[serde(default)] pub sms_units: i64,
    #[serde(default)] pub cost_tzs: f64,
}

#[derive(Deserialize, Serialize, Debug, Clone, Default)]
pub struct Balance {
    #[serde(default)] pub sms_credits: f64,
    #[serde(default)] pub balance_tzs: f64,
}

#[derive(Clone)]
pub struct Client { base: String, token: String }

impl Client {
    pub fn new(base: &str, token: &str) -> Client { Client { base: base.trim_end_matches('/').to_string(), token: token.to_string() } }

    fn call(&self, path: &str, body: Option<&Value>, key: Option<&str>) -> Result<Value, SmsError> {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(25)))
            .http_status_as_error(false)
            // the token must never follow a redirect to somewhere else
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
        let mut response = sent.map_err(|e| SmsError::Retry(format!("Could not reach WeSendSMS: {}", e)))?;
        let status = response.status().as_u16();
        let value: Option<Value> = response.body_mut().read_json().ok();
        if (200..300).contains(&status) {
            return value.ok_or_else(|| SmsError::Retry("WeSendSMS sent an unreadable reply.".into()));
        }
        Err(explain(status, value.as_ref()))
    }

    fn data<T: for<'de> Deserialize<'de>>(value: Value) -> Result<T, SmsError> {
        serde_json::from_value(value.get("data").cloned().unwrap_or(Value::Null)).map_err(|_| SmsError::Retry("WeSendSMS sent an unexpected reply.".into()))
    }
}

impl Gateway for Client {
    fn id(&self) -> &'static str { WESEND }

    fn quote(&self, sender: &str, message: &str, recipients: &[String]) -> Result<Quote, SmsError> {
        Self::data(self.call("/messages/quote", Some(&json!({ "sender_id": sender, "message": message, "recipients": recipients })), None)?)
    }

    fn send(&self, sender: &str, message: &str, recipients: &[String], key: &str) -> Result<Submission, SmsError> {
        Self::data(self.call("/messages", Some(&json!({ "sender_id": sender, "message": message, "recipients": recipients })), Some(key))?)
    }

    fn submission(&self, id: &str) -> Result<Submission, SmsError> {
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') { return Err(SmsError::Rejected("Unknown submission.".into())); }
        Self::data(self.call(&format!("/messages/{}", id), None, None)?)
    }

    fn balance(&self) -> Result<Balance, SmsError> { Self::data(self.call("/balance", None, None)?) }

    fn senders(&self) -> Result<Vec<String>, SmsError> {
        let rows: Vec<Value> = Self::data(self.call("/senders", None, None)?)?;
        Ok(rows.iter().filter_map(|r| r.get("sender_id").and_then(Value::as_str).map(str::to_string)).collect())
    }
}

fn explain(status: u16, body: Option<&Value>) -> SmsError {
    let said = body.and_then(|b| b.pointer("/error/message")).and_then(Value::as_str).unwrap_or("");
    let details = body.and_then(|b| b.pointer("/error/details")).and_then(Value::as_object).map(|d| {
        d.values().filter_map(Value::as_array).flatten().filter_map(Value::as_str).collect::<Vec<_>>().join(" ")
    }).unwrap_or_default();
    let base = match status {
        401 => "WeSendSMS did not accept the API token. Check that it is complete and has not expired.",
        403 => "The API token does not have permission for this. It needs messages:write, messages:read and account:read.",
        409 => "This send was already made with different content.",
        429 => "WeSendSMS is asking us to slow down. Send the rest in a minute.",
        _ => "",
    };
    let text = [if base.is_empty() { said } else { base }, details.as_str()].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" ");
    let text = if text.is_empty() { format!("WeSendSMS returned error {}.", status) } else { text };
    if status == 429 || status >= 500 { SmsError::Retry(text) } else { SmsError::Rejected(text) }
}
