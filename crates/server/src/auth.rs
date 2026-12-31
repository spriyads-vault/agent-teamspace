//! Passwords, sessions and one-time links.

use std::{
    net::{IpAddr, SocketAddr},
    time::Duration,
};

use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::SaltString};
use axum::{
    Json,
    extract::{ConnectInfo, FromRequestParts, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode, header, request::Parts},
    response::{IntoResponse, Response},
};
use hmac::{Hmac, Mac};
use rand::{RngCore, rngs::OsRng};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use subtle::ConstantTimeEq;
use teamspace_connectors::{email, net::Net};
use teamspace_core::{PersonId, Role, WorkspaceId};
use teamspace_store::{
    Error, Scope,
    accounts::{Link, LinkKind, NewPerson, OpenInvite},
    live::Event,
};
use time::OffsetDateTime;
use ts_rs::TS;

use crate::{
    App, Shared,
    error::{Answer, ApiError},
};

const SESSION_DAYS: i64 = 30;
const QUARTER_HOUR: Duration = Duration::from_secs(900);

/// A signed-in person. Any handler that takes this is closed to everyone else.
pub struct Me {
    pub app: Shared,
    pub id: PersonId,
    pub ws: WorkspaceId,
    pub role: Role,
    pub token: String,
}

impl Me {
    /// # Errors
    /// If no database connection is free.
    pub async fn scope(&self) -> Result<Scope, ApiError> {
        Ok(self.app.store.scope(self.ws, self.id).await?)
    }
    /// # Errors
    /// If this person is not an owner or an admin.
    pub fn must_be_admin(&self) -> Result<(), ApiError> {
        if self.role == Role::Member { Err(ApiError::owners_only()) } else { Ok(()) }
    }
    /// # Errors
    /// If this person did this too often.
    pub fn at_most(&self, what: &str, most: u32, window: Duration) -> Result<(), ApiError> {
        let ok = self.app.limits.allow(&format!("{what}:{}", self.id.0), most, window);
        if ok { Ok(()) } else { Err(ApiError::slow_down()) }
    }
}

impl FromRequestParts<Shared> for Me {
    type Rejection = ApiError;
    async fn from_request_parts(parts: &mut Parts, app: &Shared) -> Result<Self, ApiError> {
        let token = cookie(app, &parts.headers).ok_or_else(ApiError::sign_in)?;
        match app.store.session(&token).await {
            Ok(s) => {
                let me = Self { app: app.clone(), id: s.person, ws: s.workspace, role: s.role, token };
                // Far more than a person does, and enough to stop a script.
                if parts.method != Method::GET {
                    me.at_most("write", 600, Duration::from_secs(60))?;
                }
                Ok(me)
            }
            Err(Error::NotFound) => Err(ApiError::sign_in()),
            Err(e) => Err(e.into()),
        }
    }
}

/// `__Host-` makes browsers insist on HTTPS and on this exact address.
fn cookie_name(app: &App) -> &'static str {
    if app.config.is_https() { "__Host-teamspace" } else { "teamspace" }
}

fn cookie(app: &App, headers: &HeaderMap) -> Option<String> {
    let name = cookie_name(app);
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|c| c.trim().split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| v.to_owned())
}

fn set_cookie(app: &App, token: &str, seconds: i64) -> Result<HeaderValue, ApiError> {
    let secure = if app.config.is_https() { "; Secure" } else { "" };
    let text = format!("{}={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={seconds}{secure}", cookie_name(app));
    HeaderValue::from_str(&text).map_err(|e| ApiError::inside("cookie", e))
}

/// 256 random bits.
#[must_use]
pub fn new_token() -> String {
    let mut b = [0u8; 32];
    OsRng.fill_bytes(&mut b);
    hex::encode(b)
}

async fn slow_work<T: Send + 'static>(app: &App, work: impl FnOnce() -> T + Send + 'static) -> Result<T, ApiError> {
    let full = |_| ApiError(StatusCode::SERVICE_UNAVAILABLE, "Teamspace is busy. Please try again in a moment.".into());
    let _place = app.password_queue.try_acquire().map_err(full)?;
    let _seat = app.password_seats.acquire().await.map_err(|e| ApiError::inside("password seat", e))?;
    tokio::task::spawn_blocking(work).await.map_err(|e| ApiError::inside("password work", e))
}

/// # Errors
/// If the password is too short or too long.
pub async fn hash_password(app: &App, password: String) -> Result<String, ApiError> {
    let letters = password.chars().count();
    if letters < 10 || password.len() > 200 {
        return Err(ApiError::bad("Please use a password of at least 10 characters."));
    }
    slow_work(app, move || {
        Argon2::default().hash_password(password.as_bytes(), &SaltString::generate(&mut OsRng)).map(|h| h.to_string())
    })
    .await?
    .map_err(|e| ApiError::inside("password hash", e))
}

/// Takes the same time for an unknown email, so nobody can test who has an
/// account.
async fn check_password(app: &App, hash: Option<String>, password: String) -> Result<bool, ApiError> {
    if password.len() > 200 {
        return Ok(false);
    }
    slow_work(app, move || match hash.as_deref().map(PasswordHash::new) {
        Some(Ok(h)) => Argon2::default().verify_password(password.as_bytes(), &h).is_ok(),
        _ => {
            let _ = Argon2::default().hash_password(password.as_bytes(), &SaltString::generate(&mut OsRng));
            false
        }
    })
    .await
}

/// # Errors
/// If it is not one plain email address.
pub fn clean_email(text: &str) -> Result<String, ApiError> {
    let t = text.trim().to_lowercase();
    if email::is_address(&t) { Ok(t) } else { Err(ApiError::bad("Please enter one email address.")) }
}

/// # Errors
/// If it is empty or too long.
pub fn clean_name(text: &str, what: &str) -> Result<String, ApiError> {
    let t = text.trim();
    let ok = !t.is_empty() && t.chars().count() <= 80 && !t.chars().any(char::is_control);
    if ok { Ok(t.to_owned()) } else { Err(ApiError::bad(format!("Please enter {what}, up to 80 characters."))) }
}

/// Who is calling, for counting tries. One home or server usually has a whole
/// /64 of IPv6 addresses, so those count as one caller.
fn caller(app: &App, peer: SocketAddr, headers: &HeaderMap) -> String {
    // A proxy adds the real address at the end. Anything before it could have
    // been typed by the caller.
    let told = headers.get_all("x-forwarded-for").iter().next_back().and_then(|v| v.to_str().ok());
    let told = told.and_then(|v| v.rsplit(',').next()).and_then(|v| v.trim().parse().ok());
    let ip: IpAddr = told.filter(|_| app.config.trust_proxy).unwrap_or(peer.ip());
    match ip.to_canonical() {
        IpAddr::V4(v) => v.to_string(),
        IpAddr::V6(v) => format!("{:x?}", v.segments().get(..4)),
    }
}

/// Counts by caller, never by account alone. A limit on the account would let
/// a stranger lock its owner out.
fn slow_guessing(app: &App, from: &str, what: &str, email: &str) -> Result<(), ApiError> {
    let ok = app.public_limits.allow(&format!("ip:{from}"), 60, QUARTER_HOUR)
        && app.public_limits.allow(&format!("{what}:{from}:{email}"), 10, QUARTER_HOUR);
    if ok { Ok(()) } else { Err(ApiError::slow_down()) }
}

/// "Chrome on macOS", from what the browser says about itself.
fn device(headers: &HeaderMap) -> String {
    let agent = headers.get(header::USER_AGENT).and_then(|v| v.to_str().ok()).unwrap_or_default();
    let first = |all: &[(&str, &'static str)]| all.iter().find(|(k, _)| agent.contains(k)).map(|(_, v)| *v);
    // Edge and Opera also say Chrome, and Chrome also says Safari.
    let browser =
        first(&[("Edg", "Edge"), ("OPR", "Opera"), ("Firefox", "Firefox"), ("Chrome", "Chrome"), ("Safari", "Safari")]);
    let system = first(&[
        ("iPhone", "iPhone"),
        ("iPad", "iPad"),
        ("Android", "Android"),
        ("Windows", "Windows"),
        ("Mac OS", "Mac"),
        ("Linux", "Linux"),
    ]);
    format!("{} on {}", browser.unwrap_or("A browser"), system.unwrap_or("another device"))
}

async fn signed_in(app: &App, headers: &HeaderMap, me: PersonId, password_hash: &str) -> Result<Response, ApiError> {
    let token = new_token();
    app.store
        .start_session(
            me,
            password_hash,
            &token,
            &device(headers),
            OffsetDateTime::now_utc() + time::Duration::days(SESSION_DAYS),
        )
        .await?;
    let c = set_cookie(app, &token, SESSION_DAYS * 86_400)?;
    Ok(([(header::SET_COOKIE, c)], Json(serde_json::json!({}))).into_response())
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct Setup {
    /// False on a new server: the first person creates the company.
    pub ready: bool,
    /// Someone has an account here, if only in the sample company.
    pub can_log_in: bool,
    pub open_signup: bool,
    pub can_email: bool,
    /// The first sign-up needs the link that setting up the server printed.
    pub needs_link: bool,
}

pub async fn setup(State(app): State<Shared>) -> Answer<Setup> {
    let ready = app.store.has_workspace().await?;
    Ok(Json(Setup {
        ready,
        can_log_in: app.store.has_login().await?,
        needs_link: !ready && app.config.setup_code.is_some(),
        open_signup: app.config.open_signup,
        can_email: app.config.mail.is_some(),
    }))
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct SignUp {
    pub company: String,
    pub name: String,
    pub email: String,
    pub password: String,
    /// The robot they picked.
    pub face: Option<i16>,
    /// From the email, on servers that can send one.
    pub code: Option<String>,
    /// From the link that setting up the server printed.
    #[serde(default)]
    pub setup: Option<String>,
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct AskCode {
    pub email: String,
}

/// Emails a six-digit code. The answer never says if the address has an account.
pub async fn send_code(
    State(app): State<Shared>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(f): Json<AskCode>,
) -> Answer<serde_json::Value> {
    let email = clean_email(&f.email)?;
    slow_guessing(&app, &caller(&app, peer, &headers), "code", &email)?;
    if app.config.mail.is_none() || (!app.config.open_signup && app.store.has_workspace().await?) {
        return Err(ApiError(StatusCode::FORBIDDEN, "Please ask an owner for an invite.".into()));
    }
    if app.public_limits.allow(&format!("code-to:{email}"), 5, Duration::from_secs(3600)) {
        let code = code_for(&app, &email, now_window())?;
        tokio::spawn(async move {
            let text = format!(
                "Your Teamspace code is {code}. It works for 10 minutes.\n\nIf you did not ask for this, you can ignore it."
            );
            mail(&app, &email, "Your Teamspace code", &text).await;
        });
    }
    Ok(Json(serde_json::json!({})))
}

pub async fn check_code(
    State(app): State<Shared>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(f): Json<CheckCode>,
) -> Answer<serde_json::Value> {
    let email = clean_email(&f.email)?;
    slow_guessing(&app, &caller(&app, peer, &headers), "check", &email)?;
    if right_code(&app, &caller(&app, peer, &headers), &email, f.code.trim())? {
        Ok(Json(serde_json::json!({})))
    } else {
        Err(wrong_code())
    }
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct CheckCode {
    pub email: String,
    pub code: String,
}

const CODE_SECONDS: i64 = 600;
fn now_window() -> i64 {
    OffsetDateTime::now_utc().unix_timestamp() / CODE_SECONDS
}

/// Six digits made from the server's secret, the address and the time, so
/// there is nothing to store and nothing to steal from the database.
fn code_for(app: &App, email: &str, window: i64) -> Result<String, ApiError> {
    let mut mac =
        Hmac::<Sha256>::new_from_slice(app.config.secret_key.as_bytes()).map_err(|e| ApiError::inside("code", e))?;
    mac.update(format!("sign-up code {window} {email}").as_bytes());
    let n = mac.finalize().into_bytes().iter().take(8).fold(0u64, |n, b| (n << 8) | u64::from(*b));
    Ok(format!("{:06}", n % 1_000_000))
}

/// Ten tries in ten minutes for each caller, and fifty for each address. So a
/// stranger cannot use up someone's tries, and a guesser has about one chance
/// in 10,000 for an account that still belongs to nobody.
fn right_code(app: &App, from: &str, email: &str, code: &str) -> Result<bool, ApiError> {
    let ten = Duration::from_secs(600);
    if !app.public_limits.allow(&format!("code-try:{from}:{email}"), 10, ten)
        || !app.public_limits.allow(&format!("code-try:{email}"), 50, ten)
    {
        return Err(ApiError::slow_down());
    }
    let now = now_window();
    let mut right = false;
    for window in [now, now - 1] {
        right |= bool::from(code_for(app, email, window)?.as_bytes().ct_eq(code.as_bytes()));
    }
    Ok(right)
}

fn wrong_code() -> ApiError {
    ApiError::bad("That code is not right, or is too old. You can ask for a new one.")
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct AskToJoin {
    pub email: String,
    pub company: String,
    pub why: String,
    /// True when their team already uses Teamspace here.
    pub join: bool,
}

/// Always gives the same answer, so nobody can test which companies are here.
pub async fn ask_to_join(
    State(app): State<Shared>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(f): Json<AskToJoin>,
) -> Answer<serde_json::Value> {
    let email = clean_email(&f.email)?;
    let from = caller(&app, peer, &headers);
    slow_guessing(&app, &from, "ask", &email)?;
    if !app.public_limits.allow(&format!("ask:{from}"), 5, Duration::from_secs(3600)) {
        return Err(ApiError::slow_down());
    }
    let company = clean_name(&f.company, "the company name")?;
    let why: String = f.why.trim().chars().take(500).collect();
    // Done after the answer, so its speed does not tell what was found.
    tokio::spawn(async move {
        let found = match app.store.ask_to_join(&email, &company, &why, f.join).await {
            Ok(Some(ws)) => app.store.tell(ws, Event::People).await,
            Ok(None) => Ok(()),
            Err(e) => Err(e),
        };
        if let Err(e) = found {
            tracing::warn!(error = %e, "a request to join was not saved");
        }
    });
    Ok(Json(serde_json::json!({})))
}

pub async fn sign_up(
    State(app): State<Shared>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(f): Json<SignUp>,
) -> Result<Response, ApiError> {
    let email = clean_email(&f.email)?;
    slow_guessing(&app, &caller(&app, peer, &headers), "signup", &email)?;
    // These addresses belong to the sample company.
    if email.ends_with("@mendwell.example") {
        return Err(ApiError::bad("Please use your own email address."));
    }
    let ready = app.store.has_workspace().await?;
    if !app.config.open_signup && ready {
        return Err(ApiError(StatusCode::FORBIDDEN, "Please ask an owner for an invite.".into()));
    }
    if let (false, Some(code)) = (ready, &app.config.setup_code)
        && !bool::from(f.setup.unwrap_or_default().as_bytes().ct_eq(code.as_bytes()))
    {
        return Err(ApiError::bad("This server is new. Please open the link that was shown when it was set up."));
    }
    let (company, name) = (clean_name(&f.company, "your company name")?, clean_name(&f.name, "your name")?);
    let hash = hash_password(&app, f.password).await?;
    // Checked last, because each look at the code uses up one try.
    if app.config.mail.is_some()
        && !right_code(&app, &caller(&app, peer, &headers), &email, f.code.as_deref().unwrap_or_default())?
    {
        return Err(wrong_code());
    }
    let password_hash = hash;
    let p = NewPerson { name: &name, email: &email, password_hash: &password_hash, face: f.face.map(face) };
    match app.store.create_workspace(&company, &p, !app.config.open_signup).await {
        Ok((_, me)) => signed_in(&app, &headers, me, &password_hash).await,
        Err(Error::Conflict) => Err(ApiError::bad("This email cannot be used here. Try logging in instead.")),
        Err(e) => Err(e.into()),
    }
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct LogIn {
    pub email: String,
    pub password: String,
}

pub async fn log_in(
    State(app): State<Shared>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(f): Json<LogIn>,
) -> Result<Response, ApiError> {
    let wrong = || ApiError(StatusCode::UNAUTHORIZED, "That email and password do not match.".into());
    let email = clean_email(&f.email).map_err(|_| wrong())?;
    slow_guessing(&app, &caller(&app, peer, &headers), "login", &email)?;
    let login = match app.store.login(&email).await {
        Ok(l) => Some(l),
        Err(Error::NotFound) => None,
        Err(e) => return Err(e.into()),
    };
    let right = check_password(&app, login.as_ref().map(|l| l.password_hash.clone()), f.password).await?;
    match login {
        Some(l) if right => signed_in(&app, &headers, l.person, &l.password_hash).await,
        _ => Err(wrong()),
    }
}

pub async fn log_out(me: Me) -> Result<Response, ApiError> {
    me.app.store.end_session(&me.token).await?;
    me.app.store.tell(me.ws, Event::SignedOut { person: me.id.0 }).await?;
    let c = set_cookie(&me.app, "", 0)?;
    Ok(([(header::SET_COOKIE, c)], Json(serde_json::json!({}))).into_response())
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct Forgot {
    pub email: String,
}

/// Always gives the same answer, so nobody can test who has an account.
pub async fn forgot(
    State(app): State<Shared>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(f): Json<Forgot>,
) -> Answer<serde_json::Value> {
    let email = clean_email(&f.email)?;
    slow_guessing(&app, &caller(&app, peer, &headers), "forgot", &email)?;
    if app.public_limits.allow(&format!("reset:{email}"), 3, Duration::from_secs(3600)) {
        tokio::spawn(async move {
            match reset_link(&app, &email).await {
                Ok(link) => {
                    let text = format!(
                        "Use this link to choose a new password. It works once, for 30 minutes.\n\n{link}\n\nIf you did not ask for this, you can ignore it."
                    );
                    mail(&app, &email, "Choose a new Teamspace password", &text).await;
                }
                Err(Error::NotFound) => {}
                Err(e) => tracing::error!(error = %e, "password reset"),
            }
        });
    }
    Ok(Json(serde_json::json!({})))
}

/// Makes a password link. Also used by `teamspace reset-link`.
///
/// # Errors
/// [`Error::NotFound`] if nobody has this email.
pub async fn reset_link(app: &App, email: &str) -> Result<String, Error> {
    let who = app.store.login(email).await?;
    let token = new_token();
    let l = Link {
        workspace: who.workspace,
        person: Some(who.person),
        email: email.to_owned(),
        role: Role::Member,
        created_by: None,
    };
    app.store.create_link(LinkKind::Reset, &l, &token, OffsetDateTime::now_utc() + time::Duration::minutes(30)).await?;
    // After `#`, so the token never reaches a server log.
    Ok(format!("{}/#/reset/{token}", app.config.url))
}

/// Sends a system email. True if it went.
async fn mail(app: &App, to: &str, subject: &str, body: &str) -> bool {
    let Some((server, password)) = &app.config.mail else { return false };
    // The person who runs the server chose this mail server, so it may be private.
    let Ok(net) = Net::new(true) else { return false };
    let sent = email::send(&net, server, password, &new_token(), to, subject, body).await;
    if let Err(e) = &sent {
        tracing::warn!(error = %e, "a system email was not sent");
    }
    sent.is_ok()
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct Reset {
    pub token: String,
    pub password: String,
}

/// The robot is one of 6 shapes, 6 expressions and 6 colours.
#[must_use]
pub fn face(n: i16) -> i16 {
    n.clamp(0, 215)
}

fn first_name(name: &str) -> String {
    name.split_whitespace().next().unwrap_or_default().to_owned()
}

/// A teammate as someone with an invite sees them: a first name and a robot.
#[derive(Serialize, TS)]
#[ts(export)]
pub struct Greeting {
    pub name: String,
    pub face: i16,
}

fn old_link(e: Error) -> ApiError {
    if matches!(e, Error::NotFound) {
        ApiError::bad("This link was used already, or is too old. Please ask for a new one.")
    } else {
        e.into()
    }
}

pub async fn reset(
    State(app): State<Shared>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(f): Json<Reset>,
) -> Answer<serde_json::Value> {
    slow_guessing(&app, &caller(&app, peer, &headers), "reset", "")?;
    app.store.check_link(LinkKind::Reset, &f.token).await.map_err(old_link)?;
    let hash = hash_password(&app, f.password).await?;
    let (ws, person) = app.store.reset_password(&f.token, &hash).await.map_err(old_link)?;
    app.store.tell(ws, Event::SignedOut { person: person.0 }).await?;
    Ok(Json(serde_json::json!({})))
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct Token {
    pub token: String,
}
#[derive(Serialize, TS)]
#[ts(export)]
pub struct InviteInfo {
    pub company: String,
    /// Who sent it, and how many people are there already.
    pub by: String,
    #[ts(type = "number")]
    pub people: i64,
    /// Their robot, to greet the new person.
    pub faces: Vec<Greeting>,
    pub email: String,
}

pub async fn look_at_invite(
    State(app): State<Shared>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(f): Json<Token>,
) -> Answer<InviteInfo> {
    slow_guessing(&app, &caller(&app, peer, &headers), "look", "")?;
    let (l, company) = app.store.invite(&f.token).await.map_err(old_link)?;
    let people: Vec<_> = app.store.machine_scope(l.workspace).await?.people().await?;
    let people: Vec<_> = people.into_iter().filter(|p| !p.removed).collect();
    let by = people.iter().find(|p| l.created_by.is_some_and(|c| c.0 == p.id));
    Ok(Json(InviteInfo {
        company,
        email: l.email,
        by: by.map(|p| first_name(&p.name)).unwrap_or_default(),
        people: i64::try_from(people.len()).unwrap_or(0),
        faces: people.iter().take(4).map(|p| Greeting { name: first_name(&p.name), face: p.face }).collect(),
    }))
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct Accept {
    pub token: String,
    pub name: String,
    pub password: String,
    pub face: Option<i16>,
}

pub async fn accept_invite(
    State(app): State<Shared>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(f): Json<Accept>,
) -> Result<Response, ApiError> {
    slow_guessing(&app, &caller(&app, peer, &headers), "accept", "")?;
    let name = clean_name(&f.name, "your name")?;
    app.store.check_link(LinkKind::Invite, &f.token).await.map_err(old_link)?;
    let hash = hash_password(&app, f.password).await?;
    let (ws, me) = app.store.accept_invite(&f.token, &name, &hash, f.face.map(face)).await.map_err(|e| match e {
        Error::Conflict => ApiError::bad("This email already has an account."),
        e => old_link(e),
    })?;
    app.store.tell(ws, Event::People).await?;
    signed_in(&app, &headers, me, &hash).await
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct Invite {
    pub email: String,
    pub role: Role,
}
#[derive(Serialize, TS)]
#[ts(export)]
pub struct InviteMade {
    pub link: String,
    pub emailed: bool,
}

pub async fn invite(me: Me, Json(f): Json<Invite>) -> Answer<InviteMade> {
    me.must_be_admin()?;
    if f.role == Role::Owner && me.role != Role::Owner {
        return Err(ApiError::owners_only());
    }
    Ok(Json(make_invite(&me, &f.email, f.role).await?))
}

/// Makes the link and emails it, if this server can send email.
pub async fn make_invite(me: &Me, email: &str, role: Role) -> Result<InviteMade, ApiError> {
    me.at_most("invite", 50, Duration::from_secs(3600))?;
    let email = clean_email(email)?;
    let token = new_token();
    let l = Link { workspace: me.ws, person: None, email: email.clone(), role, created_by: Some(me.id) };
    me.app.store.create_link(LinkKind::Invite, &l, &token, OffsetDateTime::now_utc() + time::Duration::days(7)).await?;
    let link = format!("{}/#/invite/{token}", me.app.config.url);
    let mut s = me.scope().await?;
    let w = s.workspace().await?;
    let (company, s_demo) = (w.name, w.demo);
    s.note("people", &format!("invited {email}")).await?;
    s.commit().await?;
    let text =
        format!("You are invited to join {company} on Teamspace. This link works once, for seven days.\n\n{link}");
    let emailed = !s_demo && mail(&me.app, &email, &format!("Join {company} on Teamspace"), &text).await;
    Ok(InviteMade { link, emailed })
}

pub async fn invites(me: Me) -> Answer<Vec<OpenInvite>> {
    me.must_be_admin()?;
    Ok(Json(me.scope().await?.invites().await?))
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct CancelInvite {
    pub email: String,
}

pub async fn cancel_invite(me: Me, Json(f): Json<CancelInvite>) -> Answer<serde_json::Value> {
    me.must_be_admin()?;
    let mut s = me.scope().await?;
    s.cancel_invite(&f.email).await?;
    s.note("people", &format!("cancelled the invite for {}", f.email)).await?;
    s.commit().await?;
    Ok(Json(serde_json::json!({})))
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct ChangePassword {
    pub current: String,
    pub new: String,
}

pub async fn change_password(me: Me, Json(f): Json<ChangePassword>) -> Answer<serde_json::Value> {
    me.at_most("password", 10, QUARTER_HOUR)?;
    let mut s = me.scope().await?;
    let email = s.person_by_id(me.id.0).await?.email;
    drop(s);
    let hash = me.app.store.login(&email).await?.password_hash;
    if !check_password(&me.app, Some(hash), f.current).await? {
        return Err(ApiError::bad("Your current password is not right."));
    }
    let hash = hash_password(&me.app, f.new).await?;
    me.app.store.set_password(me.id, &hash).await?;
    let mut s = me.scope().await?;
    s.note("security", "changed their password").await?;
    s.commit().await?;
    me.app.store.end_other_sessions(me.id, Some(&me.token)).await?;
    me.app.store.tell(me.ws, Event::SignedOut { person: me.id.0 }).await?;
    Ok(Json(serde_json::json!({})))
}
