//! Web requests that cannot be aimed at private machines.
//!
//! An owner can type an address, such as a GitLab server. Without this check
//! that address could point inside the network Teamspace runs in.

use std::{
    net::{IpAddr, SocketAddr},
    time::Duration,
};

use reqwest::{
    Client, Response, Url,
    dns::{Addrs, Name, Resolve, Resolving},
    redirect::Policy,
};

/// Is this address on the open internet?
#[must_use]
pub fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => {
            let [a, b, c, _] = v.octets();
            !(v.is_private()
                || v.is_loopback()
                || v.is_link_local()
                || v.is_unspecified()
                || v.is_broadcast()
                || v.is_documentation()
                || v.is_multicast()
                || a == 0
                || a >= 240
                // Azure's own services answer here from inside any machine.
                || v.octets() == [168, 63, 129, 16]
                || (a == 100 && (64..128).contains(&b))
                || (a == 192 && b == 0 && c == 0)
                || (a == 198 && (b == 18 || b == 19)))
        }
        IpAddr::V6(v) => {
            let s = v.segments();
            if let Some(v4) = v.to_ipv4_mapped() {
                return is_public(IpAddr::V4(v4));
            }
            // Only 2000::/3 is handed out on the internet. Inside it, 6to4,
            // Teredo and documentation ranges can hide or stand for others.
            matches!(s, [0x2000..=0x3fff, ..])
                && !matches!(s, [0x2002, ..] | [0x2001, 0..=0x1ff, ..] | [0x2001, 0xdb8, ..] | [0x3fff, ..])
        }
    }
}

/// Looks a name up and drops every private answer. Because the request uses
/// this same answer, the name cannot change between the check and the call.
struct PublicOnly;

impl Resolve for PublicOnly {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let found: Vec<SocketAddr> =
                tokio::net::lookup_host((name.as_str(), 0)).await?.filter(|a| is_public(a.ip())).collect();
            if found.is_empty() {
                return Err("this address is private or does not exist".into());
            }
            Ok(Box::new(found.into_iter()) as Addrs)
        })
    }
}

/// Makes web requests for models and connectors.
#[derive(Clone)]
pub struct Net {
    client: Client,
    allow_private: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum NetError {
    #[error("That address is not valid. Use https:// and a public name.")]
    Address,
    #[error("The web client could not start: {0}")]
    Client(#[from] reqwest::Error),
}

impl Net {
    /// `allow_private` is for people who run a model on their own computer.
    ///
    /// # Errors
    /// If the TLS library cannot start.
    pub fn new(allow_private: bool) -> Result<Self, NetError> {
        let mut b = Client::builder()
            .user_agent("teamspace")
            .redirect(Policy::none())
            .no_proxy()
            .connect_timeout(Duration::from_secs(10))
            .read_timeout(Duration::from_secs(120))
            .timeout(Duration::from_secs(600));
        if !allow_private {
            b = b.dns_resolver(std::sync::Arc::new(PublicOnly));
        }
        Ok(Self { client: b.build()?, allow_private })
    }

    #[must_use]
    pub fn client(&self) -> &Client {
        &self.client
    }

    /// Checks an address a person typed.
    ///
    /// # Errors
    /// [`NetError::Address`] if it is not a safe web address.
    pub fn check(&self, address: &str) -> Result<Url, NetError> {
        let url = Url::parse(address).map_err(|_| NetError::Address)?;
        let clean =
            url.username().is_empty() && url.password().is_none() && url.query().is_none() && url.fragment().is_none();
        let host = url.host_str().ok_or(NetError::Address)?;
        let ip = host.trim_matches(['[', ']']).parse::<IpAddr>().ok();
        let open = url.scheme() == "https" && ip.is_none_or(is_public);
        let private_ok = self.allow_private && matches!(url.scheme(), "http" | "https");
        if clean && (open || private_ok) { Ok(url) } else { Err(NetError::Address) }
    }

    /// Finds a mail server, which does not go through the web client. Connect to
    /// the address this returns. Looking the name up again could give another.
    ///
    /// # Errors
    /// [`NetError::Address`] if any of its addresses is private.
    pub async fn find_host(&self, host: &str, port: u16) -> Result<IpAddr, NetError> {
        let all: Vec<SocketAddr> =
            tokio::net::lookup_host((host, port)).await.map_err(|_| NetError::Address)?.collect();
        let safe = self.allow_private || all.iter().all(|a| is_public(a.ip()));
        // Many servers have IPv6 names but no IPv6 route.
        let best = all.iter().find(|a| a.is_ipv4()).or(all.first());
        best.filter(|_| safe).map(SocketAddr::ip).ok_or(NetError::Address)
    }
}

/// Reads an answer, but never more than `max` bytes.
pub async fn limited(mut r: Response, max: usize) -> Option<Vec<u8>> {
    let mut all = Vec::new();
    while let Some(part) = r.chunk().await.ok()? {
        if all.len() + part.len() > max {
            return None;
        }
        all.extend_from_slice(&part);
    }
    Some(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_addresses_are_refused() {
        for bad in [
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "168.63.129.16",
            "0.0.0.0",
            "100.64.0.1",
            "::1",
            "fe80::1",
            "fc00::1",
            "::ffff:127.0.0.1",
            "64:ff9b::7f00:1",
            "2002:7f00:1::",
            "::",
        ] {
            assert!(!is_public(bad.parse().unwrap()), "{bad}");
        }
        for good in ["1.1.1.1", "140.82.121.4", "2606:4700:4700::1111", "2a00:1450:4009:81f::200e"] {
            assert!(is_public(good.parse().unwrap()), "{good}");
        }
    }

    #[test]
    fn typed_addresses_are_checked() {
        let net = Net::new(false).unwrap();
        for bad in [
            "http://example.com",
            "https://127.0.0.1",
            "https://[::1]/",
            "https://2130706433/",
            "https://0x7f.1/",
            "https://a:b@example.com",
            "file:///etc/passwd",
            "https://example.com/?a=b",
            "nonsense",
        ] {
            assert!(net.check(bad).is_err(), "{bad}");
        }
        assert!(net.check("https://gitlab.com").is_ok());
        let home = Net::new(true).unwrap();
        assert!(home.check("http://localhost:11434/v1").is_ok());
        assert!(home.check("file:///etc/passwd").is_err());
    }

    #[tokio::test]
    async fn a_name_that_points_inside_is_refused() {
        let net = Net::new(false).unwrap();
        let e = net.client().get("https://localhost:1/").send().await.unwrap_err();
        assert!(format!("{e:?}").contains("private"), "{e:?}");
        assert!(net.find_host("localhost", 25).await.is_err());
    }
}
