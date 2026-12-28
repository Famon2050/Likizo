//! Reading the mail inbox over IMAP with the same account and app password that send mail.
//! Messages are read when asked for, shown as plain text and left unread on the server. Only the sender,
//! subject and date of leave messages are kept, so they can be followed up.
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

use mail_parser::{Message, MessageParser};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use crate::intake;
use crate::messaging::setting;

/// How many of the newest messages are looked through for leave mail.
pub const PAGE: u32 = 100;
/// Enough of each message to tell whether it is about leave.
const PEEK: u32 = 16_384;
/// Room for a leave request with a scanned note or two; anything beyond this is cut off.
const MAX_MESSAGE: u32 = 15 * 1024 * 1024;
const WAIT: Duration = Duration::from_secs(20);

#[derive(Clone, Debug, PartialEq)]
pub struct InboxConfig {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub pass: String,
}

/// The reading server that goes with a sending server, for the common providers.
pub fn inbox_host(smtp_host: &str) -> String {
    let host = smtp_host.trim().to_ascii_lowercase();
    match host.as_str() {
        "smtp.office365.com" | "smtp-mail.outlook.com" => "outlook.office365.com".into(),
        _ => match host.strip_prefix("smtp.") { Some(rest) => format!("imap.{rest}"), None => host },
    }
}

pub fn config(conn: &Connection) -> Result<InboxConfig, String> {
    let (smtp, user, pass) = (setting(conn, "smtp_host"), setting(conn, "smtp_user"), setting(conn, "smtp_pass"));
    if smtp.is_empty() || user.is_empty() || pass.is_empty() {
        return Err("Set up the mail server with a username and app password first, under Email, Settings.".into());
    }
    let host = Some(setting(conn, "imap_host")).filter(|h| !h.is_empty()).unwrap_or_else(|| inbox_host(&smtp));
    let port = setting(conn, "imap_port").parse().unwrap_or(993);
    Ok(InboxConfig { host, port, user, pass })
}

pub trait Stream: Read + Write {}
impl<T: Read + Write> Stream for T {}
type Session = imap::Session<Box<dyn Stream>>;

fn plain_words(e: impl std::fmt::Display) -> String {
    format!("Could not read the inbox: {e}")
}

/// Always encrypted, except to a server on this computer itself.
fn connect(cfg: &InboxConfig) -> Result<Session, String> {
    let address = (cfg.host.as_str(), cfg.port).to_socket_addrs().map_err(plain_words)?.next().ok_or("The inbox server was not found.")?;
    let tcp = TcpStream::connect_timeout(&address, WAIT).map_err(plain_words)?;
    tcp.set_read_timeout(Some(WAIT)).map_err(plain_words)?;
    tcp.set_write_timeout(Some(WAIT)).map_err(plain_words)?;
    let stream: Box<dyn Stream> = if cfg.host == "127.0.0.1" {
        Box::new(tcp)
    } else {
        let roots = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let tls = rustls::ClientConfig::builder_with_provider(provider).with_safe_default_protocol_versions().map_err(plain_words)?
            .with_root_certificates(roots).with_no_client_auth();
        let name = rustls::pki_types::ServerName::try_from(cfg.host.clone()).map_err(plain_words)?;
        let session = rustls::ClientConnection::new(Arc::new(tls), name).map_err(plain_words)?;
        Box::new(rustls::StreamOwned::new(session, tcp))
    };
    let mut client = imap::Client::new(stream);
    client.read_greeting().map_err(plain_words)?;
    client.login(&cfg.user, &cfg.pass).map_err(|(e, _)| format!("The inbox refused the sign-in. Check the app password, and that IMAP is turned on. ({e})"))
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub uid: u32,
    pub from_name: String,
    pub from_address: String,
    pub subject: String,
    /// RFC 3339, or empty when the message carries no usable date.
    pub date: String,
    pub unread: bool,
    /// Set when the sender is one of the employees.
    pub employee_id: Option<String>,
    /// Stays the same however often the mailbox is read.
    pub message_key: String,
    /// The message is about leave.
    pub leave: bool,
    /// Where a leave message stands; absent for other mail.
    pub state: Option<intake::MailState>,
    #[serde(skip)]
    pub quoted: Option<String>,
}

#[derive(Serialize, Debug)]
pub struct Full {
    #[serde(flatten)]
    pub summary: Summary,
    pub text: String,
    pub attachments: Vec<String>,
}

fn summary(uid: u32, unread: bool, m: Option<&Message>) -> Summary {
    let from = m.and_then(|m| m.from()).and_then(|a| a.first());
    let subject = m.and_then(|m| m.subject()).unwrap_or("(no subject)").to_string();
    let body = m.and_then(|m| m.body_text(0)).map(|t| t.into_owned()).unwrap_or_default();
    let date = m.and_then(|m| m.date()).map(|d| d.to_rfc3339()).unwrap_or_default();
    let message_key = m.and_then(|m| m.message_id()).map(str::to_string)
        .unwrap_or_else(|| format!("{}|{}|{}", from.and_then(|a| a.address()).unwrap_or_default(), date, subject));
    Summary {
        leave: intake::is_leave_mail(&subject, &body),
        quoted: intake::quoted_reference(&format!("{subject} {body}")),
        state: None,
        message_key,
        uid,
        from_name: from.and_then(|a| a.name()).unwrap_or_default().to_string(),
        from_address: from.and_then(|a| a.address()).unwrap_or_default().to_string(),
        subject,
        date,
        unread,
        employee_id: None,
    }
}

fn is_unread(flags: &[imap::types::Flag]) -> bool {
    !flags.iter().any(|f| matches!(f, imap::types::Flag::Seen))
}

/// The newest messages first.
pub fn list(cfg: &InboxConfig) -> Result<Vec<Summary>, String> {
    let mut session = connect(cfg)?;
    let total = session.examine("INBOX").map_err(plain_words)?.exists;
    let mut found = vec![];
    if total > 0 {
        let range = format!("{}:{}", total.saturating_sub(PAGE - 1).max(1), total);
        let fetched = session.fetch(range, format!("(UID FLAGS BODY.PEEK[]<0.{PEEK}>)")).map_err(plain_words)?;
        for f in fetched.iter() {
            let Some(uid) = f.uid else { continue };
            let parsed = f.body().and_then(|b| MessageParser::default().parse(b));
            found.push(summary(uid, is_unread(f.flags()), parsed.as_ref()));
        }
    }
    let _ = session.logout();
    found.sort_by_key(|s| std::cmp::Reverse(s.uid));
    Ok(found)
}

/// Fetches one message without marking it read. The flag says whether it was cut off.
fn fetch(cfg: &InboxConfig, uid: u32) -> Result<(Vec<u8>, bool, bool), String> {
    let mut session = connect(cfg)?;
    session.examine("INBOX").map_err(plain_words)?;
    let fetched = session.uid_fetch(uid.to_string(), format!("(UID FLAGS BODY.PEEK[]<0.{MAX_MESSAGE}>)")).map_err(plain_words)?;
    let f = fetched.iter().find(|f| f.uid == Some(uid)).ok_or("That message is no longer in the inbox.")?;
    let raw = f.body().ok_or("The message could not be read.")?.to_vec();
    let (unread, cut) = (is_unread(f.flags()), raw.len() >= MAX_MESSAGE as usize);
    let _ = session.logout();
    Ok((raw, unread, cut))
}

fn named_attachments<'a>(m: &'a Message<'a>) -> impl Iterator<Item = (&'a str, &'a [u8])> {
    m.attachments().filter_map(|a| mail_parser::MimeHeaders::attachment_name(a).map(|name| (name, a.contents())))
}

pub fn read(cfg: &InboxConfig, uid: u32) -> Result<Full, String> {
    let (raw, unread, _) = fetch(cfg, uid)?;
    let parsed = MessageParser::default().parse(&raw).ok_or("The message could not be read.")?;
    Ok(Full {
        summary: summary(uid, unread, Some(&parsed)),
        // HTML-only mail is turned into plain text; nothing from a message is ever rendered
        text: parsed.body_text(0).map(|t| t.into_owned()).unwrap_or_default(),
        attachments: named_attachments(&parsed).map(|(name, _)| name.to_string()).collect(),
    })
}

/// One attached file, by its place in the list `read` returned. `message_key` guards against the
/// mailbox having changed in between.
pub fn attachment(cfg: &InboxConfig, uid: u32, index: usize, message_key: &str) -> Result<(String, Vec<u8>), String> {
    let (raw, unread, cut) = fetch(cfg, uid)?;
    let parsed = MessageParser::default().parse(&raw).ok_or("The message could not be read.")?;
    if summary(uid, unread, Some(&parsed)).message_key != message_key { return Err("The inbox has changed. Check again and retry.".into()); }
    let mut found = named_attachments(&parsed).skip(index);
    let (name, data) = found.next().ok_or("That attachment is no longer there.")?;
    // the last part of an over-long message is incomplete
    if cut && found.next().is_none() { return Err("This message is too large to save from here. Download the file in your mail program and upload it.".into()); }
    Ok((name.to_string(), data.to_vec()))
}

/// Marks the messages whose sender is in the employee list.
pub fn match_senders(conn: &Connection, list: &mut [Summary]) -> Result<(), String> {
    for item in list.iter_mut() {
        let found: Option<(String, String)> = conn.query_row(
            "SELECT id, full_name FROM employees WHERE deleted_at IS NULL AND lower(trim(email)) = lower(?1) AND ?1 <> '' LIMIT 1",
            params![item.from_address.trim()], |r| Ok((r.get(0)?, r.get(1)?)),
        ).optional().map_err(|e| e.to_string())?;
        if let Some((id, name)) = found { item.employee_id = Some(id); item.from_name = name; }
    }
    Ok(())
}

/// Records the leave messages in the list and fills in where each one stands.
pub fn track_leave_mail(conn: &Connection, list: &mut [Summary]) -> Result<(), String> {
    for item in list.iter_mut().filter(|m| m.leave) {
        item.state = Some(intake::see_mail(conn, &intake::SeenMail {
            key: &item.message_key, employee_id: item.employee_id.as_deref(), from_address: &item.from_address,
            from_name: &item.from_name, subject: &item.subject, received_at: &item.date, quoted: item.quoted.as_deref(),
        })?);
    }
    Ok(())
}
