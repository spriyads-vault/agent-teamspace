//! Starts the server. It also holds the commands for the person who runs it:
//! `teamspace reset-link <email>`, `teamspace demo` and `teamspace delete-company <name>`.

use std::{net::SocketAddr, process::ExitCode, sync::Arc, time::Duration};

use teamspace_server::{App, StartError, auth, config::Config, demo, live, router, worker};
use time::format_description::well_known::Rfc3339;
use tokio::{net::TcpListener, sync::Notify};

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .json()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();
    match start().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            tracing::error!(error = %e, "Teamspace stopped");
            ExitCode::FAILURE
        }
    }
}

async fn start() -> Result<(), StartError> {
    let app = App::start(Config::from_env()?).await?;
    let mut words = std::env::args().skip(1);
    match words.next().as_deref() {
        Some("reset-link") => {
            let email = words.next().unwrap_or_default().trim().to_lowercase();
            println!("{}", auth::reset_link(&app, &email).await?);
            return Ok(());
        }
        Some("demo") => {
            // A second word sets "now", so that pictures of the app stay the same.
            let now = words.next().and_then(|t| time::OffsetDateTime::parse(&t, &Rfc3339).ok());
            let password = demo::create(&app, now.unwrap_or_else(time::OffsetDateTime::now_utc)).await?;
            println!("Log in as priya@mendwell.example with the password {password}");
            return Ok(());
        }
        Some("delete-company") => {
            let name = words.next().unwrap_or_default();
            println!(
                "{}",
                match app.store.delete_company(&name).await? {
                    0 => "No company has exactly this name. Nothing was deleted.",
                    1 => "Deleted, with everything in it.",
                    _ => "More than one company has this name. Nothing was deleted.",
                }
            );
            return Ok(());
        }
        _ => {}
    }

    let wake = Arc::new(Notify::new());
    tokio::spawn(live::listen(app.clone(), wake.clone()));
    tokio::spawn(live::beat(app.clone()));
    tokio::spawn(tidy(app.clone()));
    let workers = worker::start(&app, &wake);
    let stop = app.stop.clone();
    tokio::spawn(async move {
        asked_to_stop().await;
        tracing::info!("stopping");
        stop.cancel();
    });

    let address = SocketAddr::from(([0, 0, 0, 0], app.config.port));
    let listener = TcpListener::bind(address).await?;
    tracing::info!(%address, "Teamspace is ready");
    let stop = app.stop.clone();
    let service = router(app).into_make_service_with_connect_info::<SocketAddr>();
    let serving = axum::serve(listener, service).with_graceful_shutdown(stop.clone().cancelled_owned());
    let ending = async {
        stop.cancelled().await;
        tokio::time::sleep(Duration::from_secs(20)).await;
    };
    // Requests and agents get twenty seconds to end. Screens move at once.
    tokio::select! {
        done = async { tokio::join!(serving, workers.wait()) } => done.0?,
        () = ending => tracing::warn!("some work did not end in time; another server will pick it up"),
    }
    Ok(())
}

async fn tidy(app: Arc<App>) {
    let mut minute = tokio::time::interval(Duration::from_secs(60));
    let mut hour = tokio::time::interval(Duration::from_secs(3600));
    loop {
        tokio::select! {
            _ = minute.tick() => {
                app.limits.tidy();
                app.public_limits.tidy();
            }
            _ = hour.tick() => {
                if let Err(e) = app.store.tidy().await {
                    tracing::warn!(error = %e, "tidying old sessions");
                }
            }
        }
    }
}

async fn asked_to_stop() {
    let end = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut s) => drop(s.recv().await),
            Err(_) => std::future::pending().await,
        }
    };
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        () = end => {}
    }
}
