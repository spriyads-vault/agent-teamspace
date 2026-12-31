//! Sending email through any SMTP server.

use std::time::Duration;

use lettre::{
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
    message::{Mailbox, header::ContentType},
    transport::smtp::{
        authentication::Credentials,
        client::{Tls, TlsParameters},
    },
};
use serde::{Deserialize, Serialize};

use crate::{SendError, net::Net};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Server {
    pub host: String,
    pub port: u16,
    pub user: String,
    /// The address shown to the person who receives it.
    pub from: String,
    /// Without encryption. Only for a test server on your own computer.
    #[serde(default)]
    pub plain: bool,
}

/// Is this one plain email address?
#[must_use]
pub fn is_address(text: &str) -> bool {
    text.len() <= 254 && text.parse::<lettre::Address>().is_ok()
}

/// Sends one plain-text email. `id` becomes the Message-ID, so a mail server
/// can recognise a second copy.
///
/// # Errors
/// [`SendError`] says whether it may have gone out anyway.
pub async fn send(
    net: &Net,
    s: &Server,
    password: &str,
    id: &str,
    to: &str,
    subject: &str,
    body: &str,
) -> Result<String, SendError> {
    let refused = |t: &str| SendError::Refused(t.into());
    let to: lettre::Address = to.parse().map_err(|_| refused("That is not one email address."))?;
    let from: Mailbox = s.from.parse().map_err(|_| refused("The sender address in Settings is not valid."))?;
    let domain = from.email.domain().to_owned();
    let mail = Message::builder()
        .from(from)
        .to(Mailbox::new(None, to))
        .message_id(Some(format!("<{id}@{domain}>")))
        .subject(subject)
        .header(ContentType::TEXT_PLAIN)
        .body(body.to_owned())
        .map_err(|_| refused("This email could not be put together."))?;

    let ip = net
        .find_host(&s.host, s.port)
        .await
        .map_err(|_| refused("The mail server was not found, or its address is private."))?;
    // The address is fixed, but the certificate must still be for the name.
    let tls = TlsParameters::new(s.host.clone()).map_err(|_| refused("The mail server name is not valid."))?;
    let tls = match (s.plain, s.port) {
        (true, _) => Tls::None,
        (false, 465) => Tls::Wrapper(tls),
        (false, _) => Tls::Required(tls),
    };
    let mut builder = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(ip.to_string())
        .port(s.port)
        .tls(tls)
        .timeout(Some(Duration::from_secs(30)));
    if !s.user.is_empty() {
        builder = builder.credentials(Credentials::new(s.user.clone(), password.to_owned()));
    }
    match builder.build().send(mail).await {
        Ok(_) => Ok("Sent".into()),
        Err(e) if e.is_permanent() => Err(refused("The mail server refused it. Check the address and your password.")),
        Err(e) if e.is_transient() => Err(SendError::TryAgain("The mail server asked us to try later.".into())),
        Err(e) if e.is_tls() || e.is_client() => Err(refused("A safe connection to the mail server was not possible.")),
        Err(_) => Err(SendError::Unsure("The mail server stopped answering. It may have been sent.".into())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_plain_address_only() {
        assert!(is_address("elena@halden.example"));
        for bad in ["", "elena", "a@b.c, d@e.f", "Elena <a@b.c>", "a@b.c\r\nBcc: x@y.z"] {
            assert!(!is_address(bad), "{bad}");
        }
    }
}
