//! The Teamspace server: web requests, live updates and background work.

pub mod api;
pub mod auth;
mod company;
pub mod config;
pub mod demo;
pub mod desk;
pub mod error;
pub mod hooks;
pub mod limits;
pub mod live;
mod mail;
pub mod models;
pub mod rules;
pub mod worker;

use std::sync::Arc;

use axum::{
    Router,
    body::Body,
    extract::{Request, State},
    http::{HeaderValue, Method, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
};
use teamspace_connectors::{net::Net, vault::Vault};
use teamspace_store::Store;
use tokio::sync::Semaphore;
use tokio_util::sync::CancellationToken;
use tower_http::{
    compression::{CompressionLayer, Predicate, predicate::DefaultPredicate, predicate::NotForContentType},
    services::{ServeDir, ServeFile},
};

use config::Config;

/// Everything the server shares.
pub struct App {
    pub store: Store,
    /// The same database, with connections kept for background work. Many
    /// people arriving at once can then not stop an agent halfway.
    pub work: Store,
    /// Cancelled when the server should stop.
    pub stop: CancellationToken,
    pub vault: Vault,
    pub net: Net,
    pub config: Config,
    pub hub: live::Hub,
    /// Counts for people who are signed in.
    pub limits: limits::Limits,
    /// Counts for everyone else. Kept apart, so that strangers can never use
    /// up the space of people who are working.
    pub public_limits: limits::Limits,
    /// Password checks are slow on purpose, so only a few run at once.
    pub password_seats: Semaphore,
    /// How many may wait for one. More are told to try again.
    pub password_queue: Semaphore,
}

pub type Shared = Arc<App>;

#[derive(Debug, thiserror::Error)]
pub enum StartError {
    #[error(transparent)]
    Setting(#[from] config::BadSetting),
    #[error(transparent)]
    Store(#[from] teamspace_store::Error),
    #[error("could not update the database tables: {0}")]
    Migrate(String),
    #[error(transparent)]
    Vault(#[from] teamspace_connectors::vault::VaultError),
    #[error(transparent)]
    Net(#[from] teamspace_connectors::net::NetError),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

impl App {
    /// Connects to the database and prepares it.
    ///
    /// # Errors
    /// [`StartError`] says what to fix.
    pub async fn start(config: Config) -> Result<Shared, StartError> {
        let vault = Vault::new(&config.secret_key)?;
        let net = Net::new(config.allow_private_network)?;
        let store = Store::connect(&config.database_url, config.db_connections).await?;
        store.migrate().await.map_err(|e| StartError::Migrate(e.to_string()))?;
        let for_work = u32::try_from(config.workers).unwrap_or(8) + 2;
        let work = Store::connect(&config.database_url, for_work).await?;
        Ok(Arc::new(Self {
            store,
            work,
            stop: CancellationToken::new(),
            vault,
            net,
            hub: live::Hub::new(config.max_screens),
            limits: limits::Limits::default(),
            public_limits: limits::Limits::default(),
            password_seats: Semaphore::new(4),
            password_queue: Semaphore::new(40),
            config,
        }))
    }
}

/// Every address the server answers.
pub fn router(app: Shared) -> Router {
    let web = ServeDir::new(&app.config.web_dir).fallback(ServeFile::new(app.config.web_dir.join("index.html")));
    let api = api::routes()
        .fallback(|| async { error::ApiError::not_found() })
        .layer(middleware::from_fn(whole_body))
        .layer(middleware::from_fn(same_site_only));
    Router::new()
        .nest("/api", api)
        .nest("/hooks", hooks::routes())
        .route("/healthz", get(|| async { "ok" }))
        .route("/readyz", get(ready))
        .fallback_service(web)
        .layer(middleware::from_fn_with_state(app.clone(), safe_headers))
        // Compressing a live stream would hold words back.
        .layer(CompressionLayer::new().compress_when(DefaultPredicate::new().and(NotForContentType::SSE)))
        .with_state(app)
}

async fn ready(State(app): State<Shared>) -> Response {
    match app.store.ping().await {
        Ok(()) => "ok".into_response(),
        Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}

/// Another website can make a browser send a form here with the person's
/// cookie. It cannot add this header without asking us, and we never agree.
async fn same_site_only(request: Request, next: Next) -> Response {
    let reads = matches!(*request.method(), Method::GET | Method::HEAD);
    if reads || request.headers().contains_key("x-teamspace") {
        next.run(request).await
    } else {
        error::ApiError(StatusCode::FORBIDDEN, "This request did not come from Teamspace.".into()).into_response()
    }
}

/// The largest request the app sends is a long page.
const MAX_BODY: usize = 1_000_000;

/// Takes the whole body within a few seconds. A caller who sends it one byte
/// at a time cannot hold memory for long.
async fn whole_body(request: Request, next: Next) -> Response {
    let (parts, body) = request.into_parts();
    let read = axum::body::to_bytes(body, MAX_BODY);
    match tokio::time::timeout(std::time::Duration::from_secs(20), read).await {
        Ok(Ok(bytes)) => next.run(Request::from_parts(parts, Body::from(bytes))).await,
        Ok(Err(_)) => error::ApiError(StatusCode::PAYLOAD_TOO_LARGE, "That is too long.".into()).into_response(),
        Err(_) => {
            error::ApiError(StatusCode::REQUEST_TIMEOUT, "That took too long. Please try again.".into()).into_response()
        }
    }
}

async fn safe_headers(State(app): State<Shared>, request: Request, next: Next) -> Response {
    let is_api = request.uri().path().starts_with("/api");
    let mut r = next.run(request).await;
    let h = r.headers_mut();
    let mut set = |k: header::HeaderName, v: &'static str| drop(h.insert(k, HeaderValue::from_static(v)));
    set(
        header::CONTENT_SECURITY_POLICY,
        "default-src 'none'; script-src 'self'; style-src 'self'; font-src 'self'; img-src 'self' data:; connect-src 'self'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'",
    );
    set(header::X_CONTENT_TYPE_OPTIONS, "nosniff");
    set(header::REFERRER_POLICY, "no-referrer");
    if app.config.is_https() {
        set(header::STRICT_TRANSPORT_SECURITY, "max-age=31536000");
    }
    if is_api {
        set(header::CACHE_CONTROL, "no-store");
    }
    r
}
