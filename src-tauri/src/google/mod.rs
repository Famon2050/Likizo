//! Google sign-in for a desktop app: the system browser, a loopback address on this computer and PKCE.
//! There is no server. Google treats a desktop client secret as public, so PKCE is what protects the code.
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use base64::Engine;
use rand::Rng;
use serde_json::Value;
use sha2::{Digest, Sha256};

pub const SIGN_IN_SCOPES: &str = "openid email";
pub const FORMS_SCOPES: &str = "openid email https://www.googleapis.com/auth/forms.body.readonly https://www.googleapis.com/auth/forms.responses.readonly";

/// Asked for when the app makes the form itself. It reaches only files Likizo created, never the rest
/// of the account, and Google treats it as non-sensitive.
pub const CREATE_SCOPES: &str = "openid email https://www.googleapis.com/auth/drive.file";

#[derive(Clone)]
pub struct Endpoints { pub auth: String, pub token: String, pub forms: String }

impl Default for Endpoints {
    fn default() -> Self {
        Endpoints {
            auth: "https://accounts.google.com/o/oauth2/v2/auth".into(),
            token: "https://oauth2.googleapis.com/token".into(),
            forms: "https://forms.googleapis.com/v1/forms".into(),
        }
    }
}

#[derive(Clone)]
pub struct ClientConfig { pub id: String, pub secret: String }

#[derive(Debug)]
pub struct Tokens { pub access_token: String, pub refresh_token: Option<String>, pub id_token: Option<String>, pub scope: String }

#[derive(Debug, PartialEq)]
pub struct Identity { pub sub: String, pub email: String }

fn b64(bytes: &[u8]) -> String { base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes) }

fn random(len: usize) -> String {
    let mut bytes = vec![0u8; len];
    rand::rng().fill_bytes(&mut bytes);
    b64(&bytes)
}

pub fn challenge(verifier: &str) -> String { b64(&Sha256::digest(verifier.as_bytes())) }

pub fn percent(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{:02X}", b) }).collect()
}

fn unpercent(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (Vec::with_capacity(b.len()), 0);
    while i < b.len() {
        match b[i] {
            b'%' if i + 2 < b.len() => match std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
                Some(v) => { out.push(v); i += 3; continue; }
                None => out.push(b'%'),
            },
            b'+' => out.push(b' '),
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn query(path: &str) -> Vec<(String, String)> {
    path.split_once('?').map(|(_, q)| q.split('&').filter_map(|kv| kv.split_once('=')).map(|(k, v)| (unpercent(k), unpercent(v))).collect()).unwrap_or_default()
}

const DONE_PAGE: &str = "<!doctype html><meta charset=utf-8><title>Likizo</title><body style=\"font-family:sans-serif;text-align:center;margin-top:20vh\"><h2>You can close this tab</h2><p>Return to Likizo.</p>";

fn respond(stream: &mut std::net::TcpStream, status: &str, body: &str) {
    let _ = write!(stream, "HTTP/1.1 {}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", status, body.len(), body);
}

/// Waits for Google to send the browser back. Only a request carrying our `state` is believed.
fn wait_for_code(listener: &TcpListener, state: &str, timeout: Duration, cancel: &AtomicBool) -> Result<String, String> {
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let start = Instant::now();
    loop {
        if cancel.load(Ordering::SeqCst) { return Err("Cancelled.".into()); }
        if start.elapsed() > timeout { return Err("Google did not answer in time. Try again.".into()); }
        let (mut stream, _) = match listener.accept() {
            Ok(x) => x,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => { std::thread::sleep(Duration::from_millis(100)); continue; }
            Err(e) => return Err(e.to_string()),
        };
        let _ = stream.set_nonblocking(false);
        let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
        let mut line = String::new();
        if BufReader::new(&stream).read_line(&mut line).is_err() { continue; }
        let params = query(line.split_whitespace().nth(1).unwrap_or(""));
        let get = |k: &str| params.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
        if get("state").as_deref() != Some(state) { respond(&mut stream, "400 Bad Request", "Not a Likizo sign-in."); continue; }
        respond(&mut stream, "200 OK", DONE_PAGE);
        if let Some(code) = get("code") { return Ok(code); }
        return Err(match get("error").as_deref() { Some("access_denied") => "Sign-in was cancelled in the browser.".into(), other => format!("Google refused the sign-in ({}).", other.unwrap_or("no code")) });
    }
}

fn token_request(url: &str, form: &[(&str, &str)]) -> Result<Value, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(25))).http_status_as_error(false).max_redirects(0).build().into();
    let mut response = agent.post(url).send_form(form.iter().copied()).map_err(|e| format!("Could not reach Google: {}", e))?;
    let status = response.status().as_u16();
    let body: Value = response.body_mut().read_json().map_err(|_| "Google sent an unreadable reply.".to_string())?;
    if (200..300).contains(&status) { return Ok(body); }
    let code = body.get("error").and_then(Value::as_str).unwrap_or("unknown");
    Err(match code {
        "invalid_grant" => "Google access has expired or was removed. Connect again. (A Google project left in Testing status expires every 7 days.)".into(),
        "invalid_client" => "Google did not accept the client ID and secret. Check them in Settings.".into(),
        _ => format!("Google refused the request: {}", body.get("error_description").and_then(Value::as_str).unwrap_or(code)),
    })
}

fn tokens(v: Value) -> Result<Tokens, String> {
    let text = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
    Ok(Tokens { access_token: text("access_token").ok_or("Google sent no access token.")?, refresh_token: text("refresh_token"), id_token: text("id_token"), scope: text("scope").unwrap_or_default() })
}

/// The whole browser round trip. Returns the tokens and the nonce the identity token must carry.
pub fn authorize(ep: &Endpoints, client: &ClientConfig, scopes: &str, offline: bool, timeout: Duration, cancel: &AtomicBool, open_browser: impl FnOnce(&str) -> Result<(), String>) -> Result<(Tokens, String), String> {
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| format!("Could not listen for Google's reply: {}", e))?;
    let redirect = format!("http://127.0.0.1:{}", listener.local_addr().map_err(|e| e.to_string())?.port());
    let (state, nonce, verifier) = (random(24), random(24), random(48));
    let mut url = format!(
        "{}?response_type=code&client_id={}&redirect_uri={}&scope={}&state={}&nonce={}&code_challenge={}&code_challenge_method=S256",
        ep.auth, percent(&client.id), percent(&redirect), percent(scopes), state, nonce, challenge(&verifier),
    );
    url.push_str(if offline { "&access_type=offline&prompt=consent" } else { "&prompt=select_account" });
    open_browser(&url)?;
    let code = wait_for_code(&listener, &state, timeout, cancel)?;
    let body = token_request(&ep.token, &[
        ("grant_type", "authorization_code"), ("code", &code), ("client_id", &client.id), ("client_secret", &client.secret),
        ("redirect_uri", &redirect), ("code_verifier", &verifier),
    ])?;
    Ok((tokens(body)?, nonce))
}

pub fn refresh(ep: &Endpoints, client: &ClientConfig, refresh_token: &str) -> Result<String, String> {
    let body = token_request(&ep.token, &[("grant_type", "refresh_token"), ("refresh_token", refresh_token), ("client_id", &client.id), ("client_secret", &client.secret)])?;
    Ok(tokens(body)?.access_token)
}

/// Reads the identity token. It came straight from Google's token address over TLS, which OpenID Connect
/// (Core, 3.1.3.7) accepts in place of checking the signature; the claims are still checked.
pub fn identity(id_token: &str, client_id: &str, nonce: &str, now: i64) -> Result<Identity, String> {
    let bad = || "Google's sign-in answer could not be verified.".to_string();
    let payload = id_token.split('.').nth(1).ok_or_else(bad)?;
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(payload.trim_end_matches('=')).map_err(|_| bad())?;
    let claims: Value = serde_json::from_slice(&bytes).map_err(|_| bad())?;
    let text = |k: &str| claims.get(k).and_then(Value::as_str).unwrap_or("");
    let verified = claims.get("email_verified").is_some_and(|v| v.as_bool() == Some(true) || v.as_str() == Some("true"));
    let ok = matches!(text("iss"), "https://accounts.google.com" | "accounts.google.com")
        && text("aud") == client_id
        && text("nonce") == nonce
        && claims.get("exp").and_then(Value::as_i64).is_some_and(|exp| exp > now - 60)
        && !text("sub").is_empty()
        && verified;
    if !ok { return Err(bad()); }
    Ok(Identity { sub: text("sub").to_string(), email: text("email").to_string() })
}
