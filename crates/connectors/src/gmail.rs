//! Gmail: reads new email through IMAP with an app password. Replies go out
//! through the same account, over SMTP, with `email::send`.
//!
//! It only looks. Messages stay unread and nothing is moved or deleted.

use std::{sync::Arc, time::Duration};

use futures_util::TryStreamExt;
use mail_parser::MessageParser;
use serde::{Deserialize, Serialize};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    net::TcpStream,
};
use tokio_rustls::{
    TlsConnector,
    rustls::{ClientConfig, RootCertStore, pki_types::ServerName},
};

use crate::{email::Server, net::Net};

/// Where a person's mail is. The defaults are Gmail's own addresses.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Mailbox {
    pub user: String,
    #[serde(default = "imap_host")]
    pub imap_host: String,
    #[serde(default = "imap_port")]
    pub imap_port: u16,
    #[serde(default = "smtp_host")]
    pub smtp_host: String,
    #[serde(default = "smtp_port")]
    pub smtp_port: u16,
    /// Without encryption. Only for a test server on your own computer.
    #[serde(default)]
    pub plain: bool,
    /// The newest message we have seen. Zero before the first look.
    #[serde(default)]
    pub seen: u32,
}
fn imap_host() -> String {
    "imap.gmail.com".into()
}
fn imap_port() -> u16 {
    993
}
fn smtp_host() -> String {
    "smtp.gmail.com".into()
}
fn smtp_port() -> u16 {
    587
}

impl Mailbox {
    #[must_use]
    pub fn new(user: &str) -> Self {
        Self {
            user: user.to_owned(),
            imap_host: imap_host(),
            imap_port: imap_port(),
            smtp_host: smtp_host(),
            smtp_port: smtp_port(),
            plain: false,
            seen: 0,
        }
    }
    /// How to send from this account.
    #[must_use]
    pub fn sender(&self) -> Server {
        Server {
            host: self.smtp_host.clone(),
            port: self.smtp_port,
            user: self.user.clone(),
            from: self.user.clone(),
            plain: self.plain,
        }
    }
}

/// One email, cut down to what a person needs to decide.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Letter {
    pub uid: u32,
    /// The same email always has the same one.
    pub id: String,
    pub name: String,
    pub address: String,
    pub subject: String,
    /// Seconds since 1970.
    pub at: i64,
    pub body: String,
    /// A newsletter or a machine, not a person.
    pub bulk: bool,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum MailError {
    #[error("Gmail did not accept the address and app password.")]
    LogIn,
    #[error("Gmail could not be reached.")]
    Offline,
}

/// The most messages to read in one look, oldest first. The rest wait.
const MOST: usize = 10;
/// What one look found.
pub struct Found {
    pub letters: Vec<Letter>,
    /// The newest message that was looked at.
    pub newest: u32,
    /// There is more to read right away.
    pub more: bool,
}

/// Longer than this is almost always a quoted thread.
const LETTERS: usize = 6_000;
const BYTES: u32 = 400_000;

/// Reads what arrived since `m.seen`. The first look covers three days.
///
/// # Errors
/// [`MailError::LogIn`] if the password is wrong, so the person can fix it.
pub async fn read(net: &Net, m: &Mailbox, password: &str) -> Result<Found, MailError> {
    tokio::time::timeout(Duration::from_secs(60), look(net, m, password)).await.map_err(|_| MailError::Offline)?
}

#[expect(deprecated, reason = "the web client and SMTP use the same small library; one switch will move all three")]
async fn look(net: &Net, m: &Mailbox, password: &str) -> Result<Found, MailError> {
    let ip = net.find_host(&m.imap_host, m.imap_port).await.map_err(|_| MailError::Offline)?;
    let tcp = TcpStream::connect((ip, m.imap_port)).await.map_err(|_| MailError::Offline)?;
    if m.plain {
        return talk(tcp, m, password).await;
    }
    let mut roots = RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let provider = Arc::new(tokio_rustls::rustls::crypto::ring::default_provider());
    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|_| MailError::Offline)?
        .with_root_certificates(roots)
        .with_no_client_auth();
    let name = ServerName::try_from(m.imap_host.clone()).map_err(|_| MailError::Offline)?;
    let tls = TlsConnector::from(Arc::new(config)).connect(name, tcp).await.map_err(|_| MailError::Offline)?;
    talk(tls, m, password).await
}

async fn talk<S>(stream: S, m: &Mailbox, password: &str) -> Result<Found, MailError>
where
    S: AsyncRead + AsyncWrite + Unpin + Send + std::fmt::Debug,
{
    let offline = |_| MailError::Offline;
    let mut client = async_imap::Client::new(stream);
    client.read_response().await.map_err(|_| MailError::Offline)?.ok_or(MailError::Offline)?;
    let mut s = client.login(&m.user, password).await.map_err(|_| MailError::LogIn)?;
    // EXAMINE opens the inbox for reading only, so nothing can change in it.
    s.examine("INBOX").await.map_err(offline)?;
    let question = if m.seen == 0 {
        let from = time_days_ago(3);
        format!("SINCE {from}")
    } else {
        format!("UID {}:*", m.seen.saturating_add(1))
    };
    let mut uids: Vec<u32> = s.uid_search(question).await.map_err(offline)?.into_iter().collect();
    // "9:*" also returns the last message when nothing is newer.
    uids.retain(|u| *u > m.seen);
    uids.sort_unstable();
    let more = uids.len() > MOST;
    uids.truncate(MOST);
    let newest = uids.last().copied().unwrap_or(m.seen);
    let mut letters = Vec::new();
    if !uids.is_empty() {
        let set = uids.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
        // PEEK leaves the message unread.
        let mut found = s.uid_fetch(set, format!("(UID BODY.PEEK[]<0.{BYTES}>)")).await.map_err(offline)?;
        while let Some(f) = found.try_next().await.map_err(offline)? {
            if let Some(l) = f.uid.zip(f.body()).and_then(|(uid, raw)| open(uid, raw)) {
                letters.push(l);
            }
        }
    }
    let _ = s.logout().await;
    letters.sort_by_key(|l| l.uid);
    Ok(Found { letters, newest, more })
}

/// "27-Dec-2026", the way IMAP writes a day.
fn time_days_ago(days: i64) -> String {
    let d = (time::OffsetDateTime::now_utc() - time::Duration::days(days)).date();
    let month = d.month().to_string();
    format!("{}-{}-{}", d.day(), month.get(..3).unwrap_or("Jan"), d.year())
}

fn open(uid: u32, raw: &[u8]) -> Option<Letter> {
    let m = MessageParser::default().parse(raw)?;
    let from = m.from().and_then(|a| a.first())?;
    let address = clean(from.address()?).to_lowercase();
    if address.len() > 254 || !address.contains('@') {
        return None;
    }
    // These headers sit at the top, before the first empty line.
    let top = raw.windows(4).position(|w| w == b"\r\n\r\n").map_or(raw, |end| raw.get(..end).unwrap_or(raw));
    let top = String::from_utf8_lossy(top).to_lowercase();
    let has = |name: &str| top.lines().any(|l| l.starts_with(name));
    let robot =
        ["noreply", "no-reply", "donotreply", "notifications", "mailer-daemon"].iter().any(|r| address.contains(r));
    let body = m.body_text(0).unwrap_or_default();
    Some(Letter {
        uid,
        id: m.message_id().map_or_else(|| format!("uid {uid}"), |i| clean(i).chars().take(500).collect()),
        name: clean(from.name().filter(|n| !n.trim().is_empty()).unwrap_or(&address)).chars().take(80).collect(),
        subject: clean(m.subject().unwrap_or("No subject")).chars().take(200).collect(),
        at: m.date().map_or_else(|| time::OffsetDateTime::now_utc().unix_timestamp(), |d| d.to_timestamp()),
        body: new_words(&clean(&body)).chars().take(LETTERS).collect(),
        bulk: robot || has("list-unsubscribe:") || has("list-id:") || has("auto-submitted: auto"),
        address,
    })
}

/// Takes out invisible control characters. The database refuses some of them,
/// and a stranger could use the others to hide text.
#[must_use]
pub fn clean(text: &str) -> String {
    text.chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).collect()
}

/// Leaves out the older emails quoted at the end.
fn new_words(body: &str) -> String {
    let mut lines = Vec::new();
    for l in body.lines() {
        let t = l.trim();
        let quote =
            t.starts_with('>') || (t.starts_with("On ") && t.ends_with("wrote:")) || t.starts_with("-----Original");
        if quote {
            break;
        }
        lines.push(l.trim_end());
    }
    lines.join("\n").trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_new_words_and_knows_a_newsletter() {
        let raw = b"From: Jonas Weber <Jonas@Fieldstone.example>\r\nSubject: December numbers\r\nDate: Wed, 30 Dec 2026 08:14:00 +0000\r\nContent-Type: text/plain; charset=utf-8\r\n\r\nHi Priya,\r\n\r\nCould you send them?\r\n\r\nOn Mon, 28 Dec 2026 Priya wrote:\r\n> old words\r\n";
        let l = open(7, raw).unwrap();
        assert_eq!((l.name.as_str(), l.address.as_str()), ("Jonas Weber", "jonas@fieldstone.example"));
        assert_eq!(l.body, "Hi Priya,\n\nCould you send them?");
        assert!(!l.bulk);
        let news =
            b"From: Shop <hello@shop.example>\r\nSubject: Sale\r\nList-Unsubscribe: <https://x.example>\r\n\r\nBuy now";
        assert!(open(8, news).unwrap().bulk);
        assert!(open(9, b"no headers at all").is_none());
    }
}
