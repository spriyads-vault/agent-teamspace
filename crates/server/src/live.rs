//! Sends changes to open screens as they happen.

use std::{
    collections::{HashMap, HashSet},
    convert::Infallible,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use axum::{
    http::StatusCode,
    response::sse::{Event as Sse, KeepAlive, Sse as Stream},
};
use futures_util::stream;
use rand::Rng;
use teamspace_core::{PersonId, WorkspaceId};
use teamspace_store::live::{Event, Heard, Listener};
use tokio::{
    sync::{OwnedSemaphorePermit, Semaphore, broadcast},
    time::{Instant, sleep_until},
};
use uuid::Uuid;

use crate::{Shared, auth::Me, error::ApiError};

/// A screen that falls this far behind is told to load again.
const QUEUE: usize = 256;
/// Open tabs for one person. One person can never take every seat.
const TABS: u32 = 20;

#[derive(Clone)]
enum Note {
    Event(Arc<Event>),
    Reload,
}

/// Passes events from the database to every open screen on this server.
pub struct Hub {
    companies: Mutex<HashMap<WorkspaceId, broadcast::Sender<Note>>>,
    seats: Arc<Semaphore>,
    tabs: Mutex<HashMap<PersonId, u32>>,
    /// How many screens may look at the database at once, after a break.
    looking: Semaphore,
}

/// Gives the seat back when the screen closes.
struct Tab {
    app: Shared,
    person: PersonId,
    _seat: OwnedSemaphorePermit,
}

impl Drop for Tab {
    fn drop(&mut self) {
        let mut all = self.app.hub.tabs.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(n) = all.get_mut(&self.person) {
            *n -= 1;
            if *n == 0 {
                all.remove(&self.person);
            }
        }
    }
}

fn sit(app: &Shared, person: PersonId) -> Result<Tab, ApiError> {
    let full = || ApiError(StatusCode::SERVICE_UNAVAILABLE, "Teamspace is busy. Trying again shortly.".into());
    let seat = app.hub.seats.clone().try_acquire_owned().map_err(|_| full())?;
    let mut all = app.hub.tabs.lock().unwrap_or_else(PoisonError::into_inner);
    let n = all.entry(person).or_default();
    if *n >= TABS {
        return Err(full());
    }
    *n += 1;
    Ok(Tab { app: app.clone(), person, _seat: seat })
}

impl Hub {
    #[must_use]
    pub fn new(seats: usize) -> Self {
        Self {
            companies: Mutex::default(),
            seats: Arc::new(Semaphore::new(seats)),
            tabs: Mutex::default(),
            looking: Semaphore::new(6),
        }
    }

    fn join(&self, ws: WorkspaceId) -> broadcast::Receiver<Note> {
        let mut all = self.companies.lock().unwrap_or_else(PoisonError::into_inner);
        all.entry(ws).or_insert_with(|| broadcast::channel(QUEUE).0).subscribe()
    }

    fn pass_on(&self, ws: WorkspaceId, event: Event) {
        let mut all = self.companies.lock().unwrap_or_else(PoisonError::into_inner);
        // An error means nobody from this company is watching here.
        if all.get(&ws).is_some_and(|c| c.send(Note::Event(Arc::new(event))).is_err()) {
            all.remove(&ws);
        }
    }

    fn reload_all(&self) {
        let mut all = self.companies.lock().unwrap_or_else(PoisonError::into_inner);
        all.retain(|_, c| c.send(Note::Reload).is_ok());
    }
}

/// Sends a beat every half minute, so that a dead connection is noticed.
pub async fn beat(app: Shared) {
    let mut tick = tokio::time::interval(Duration::from_secs(30));
    loop {
        tick.tick().await;
        if let Err(e) = app.work.beat().await {
            tracing::warn!(error = %e, "could not send a beat");
        }
    }
}

/// Listens to the database for as long as the server runs.
pub async fn listen(app: Shared, wake: Arc<tokio::sync::Notify>) {
    loop {
        match app.work.listen().await {
            Ok(l) => {
                // We may have missed events before this point.
                app.hub.reload_all();
                wake.notify_waiters();
                hear(&app, &wake, l).await;
            }
            Err(e) => tracing::warn!(error = %e, "live updates cannot start; trying again"),
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
}

/// Passes events on until the connection breaks or falls silent.
async fn hear(app: &Shared, wake: &tokio::sync::Notify, mut l: Listener) {
    loop {
        match tokio::time::timeout(Duration::from_secs(90), l.next()).await {
            Ok(Ok(Heard::Live(e))) => app.hub.pass_on(e.ws, e.event),
            Ok(Ok(Heard::Jobs)) => wake.notify_waiters(),
            Ok(Ok(Heard::Beat)) => {}
            Ok(Ok(Heard::Gap)) => {
                app.hub.reload_all();
                wake.notify_waiters();
            }
            Ok(Err(e)) => {
                tracing::warn!(error = %e, "live updates stopped; trying again");
                return;
            }
            Err(_) => {
                tracing::warn!("live updates fell silent; connecting again");
                return;
            }
        }
    }
}

struct Screen {
    me: Me,
    notes: broadcast::Receiver<Note>,
    rooms: HashSet<Uuid>,
    until: Instant,
    greeted: bool,
    _tab: Tab,
}

impl Screen {
    async fn refresh(&mut self) -> Result<(), ApiError> {
        let _turn = self.me.app.hub.looking.acquire().await;
        // Also ends the stream of a person who was just removed.
        self.me.app.store.session(&self.me.token).await?;
        self.rooms = self.me.scope().await?.visible_rooms().await?.into_iter().collect();
        Ok(())
    }

    fn may_see(&self, e: &Event) -> bool {
        match e {
            Event::Message { room } | Event::Run { room, .. } | Event::Words { room, .. } => self.rooms.contains(room),
            Event::Actions { person } | Event::Notices { person } => *person == self.me.id.0,
            Event::SignedOut { .. } => false,
            Event::Rooms | Event::Docs | Event::Decisions | Event::Items | Event::Work | Event::People => true,
        }
    }

    async fn next(mut self) -> Option<(Result<Sse, Infallible>, Self)> {
        if !self.greeted {
            self.greeted = true;
            return Some((Ok(Sse::default().data(r#"{"type":"hello"}"#)), self));
        }
        loop {
            let note = tokio::select! {
                () = sleep_until(self.until) => return None,
                () = self.me.app.stop.cancelled() => return None,
                n = self.notes.recv() => n,
            };
            let reload = Sse::default().data(r#"{"type":"reload"}"#);
            match note {
                Ok(Note::Event(e)) => {
                    let mine = matches!(*e, Event::SignedOut { person } if person == self.me.id.0);
                    if (mine || matches!(*e, Event::Rooms)) && self.refresh().await.is_err() {
                        return None;
                    }
                    if self.may_see(&e) {
                        let data = Sse::default().json_data(&*e).ok()?;
                        return Some((Ok(data), self));
                    }
                }
                Ok(Note::Reload) | Err(broadcast::error::RecvError::Lagged(_)) => {
                    // Everyone hears this together, so each waits its own time.
                    let pause = rand::thread_rng().gen_range(0..5_000);
                    tokio::time::sleep(Duration::from_millis(pause)).await;
                    return if self.refresh().await.is_ok() { Some((Ok(reload), self)) } else { None };
                }
                Err(broadcast::error::RecvError::Closed) => return None,
            }
        }
    }
}

/// # Errors
/// 503 when this server has no seat left, so people already here stay fast.
pub async fn stream(me: Me) -> Result<Stream<impl futures_util::Stream<Item = Result<Sse, Infallible>>>, ApiError> {
    let tab = sit(&me.app, me.id)?;
    // Azure ends a request after 240 seconds. We end first, at slightly
    // different times, so screens do not all come back together.
    let life = Duration::from_secs(rand::thread_rng().gen_range(170..210));
    let notes = me.app.hub.join(me.ws);
    let mut screen =
        Screen { notes, rooms: HashSet::new(), until: Instant::now() + life, greeted: false, _tab: tab, me };
    screen.refresh().await?;
    Ok(Stream::new(stream::unfold(screen, Screen::next)).keep_alive(KeepAlive::new().interval(Duration::from_secs(25))))
}
