//! Settings from the environment. A bad value stops the server at the start,
//! not later while people are using it.

use std::{env, path::PathBuf};

use teamspace_connectors::email::Server;

#[derive(Clone)]
pub struct Config {
    pub database_url: String,
    pub secret_key: String,
    /// The address people type, without a final slash.
    pub url: String,
    pub port: u16,
    pub web_dir: PathBuf,
    pub open_signup: bool,
    /// The first sign-up must know this, so that no stranger can claim a new
    /// server before its owner does.
    pub setup_code: Option<String>,
    pub allow_private_network: bool,
    /// Believe `X-Forwarded-For`. Only when a proxy you run always sets it.
    pub trust_proxy: bool,
    pub max_screens: usize,
    pub workers: usize,
    pub db_connections: u32,
    /// For invites and password resets. Without it, owners copy links by hand.
    pub mail: Option<(Server, String)>,
    /// A stand-in for Gmail, for tests: host and port, without encryption.
    pub test_mail: Option<(String, u16)>,
}

#[derive(Debug, thiserror::Error)]
#[error("{0} is missing or not valid. See .env.example")]
pub struct BadSetting(&'static str);

fn text(name: &'static str) -> Option<String> {
    env::var(name).ok().map(|v| v.trim().to_owned()).filter(|v| !v.is_empty())
}
fn parsed<T: std::str::FromStr>(name: &'static str, default: T) -> Result<T, BadSetting> {
    text(name).map_or(Ok(default), |v| v.parse().map_err(|_| BadSetting(name)))
}

impl Config {
    /// # Errors
    /// [`BadSetting`] names the setting to fix.
    pub fn from_env() -> Result<Self, BadSetting> {
        let need = |n| text(n).ok_or(BadSetting(n));
        let url = need("TEAMSPACE_URL")?.trim_end_matches('/').to_owned();
        if !(url.starts_with("https://") || url.starts_with("http://")) {
            return Err(BadSetting("TEAMSPACE_URL"));
        }
        let mail = match text("SMTP_HOST") {
            None => None,
            Some(host) => Some((
                Server {
                    host,
                    port: parsed("SMTP_PORT", 587)?,
                    user: text("SMTP_USER").unwrap_or_default(),
                    from: need("SMTP_FROM")?,
                    plain: parsed("SMTP_PLAIN", false)?,
                },
                text("SMTP_PASSWORD").unwrap_or_default(),
            )),
        };
        Ok(Self {
            database_url: need("DATABASE_URL")?,
            secret_key: need("TEAMSPACE_SECRET_KEY")?,
            url,
            port: parsed("PORT", 8080)?,
            web_dir: text("TEAMSPACE_WEB_DIR").unwrap_or_else(|| "web/dist".into()).into(),
            open_signup: parsed("TEAMSPACE_OPEN_SIGNUP", false)?,
            setup_code: text("TEAMSPACE_SETUP_CODE"),
            allow_private_network: parsed("TEAMSPACE_ALLOW_PRIVATE_NETWORK", false)?,
            trust_proxy: parsed("TEAMSPACE_TRUST_PROXY", false)?,
            max_screens: parsed("TEAMSPACE_MAX_SCREENS", 20_000)?,
            workers: parsed("TEAMSPACE_WORKERS", 8)?,
            db_connections: parsed("TEAMSPACE_DB_CONNECTIONS", 20)?,
            mail,
            test_mail: None,
        })
    }

    #[must_use]
    pub fn is_https(&self) -> bool {
        self.url.starts_with("https://")
    }
}
