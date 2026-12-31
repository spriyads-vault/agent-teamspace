//! Slows down guessing and floods. Counts live in memory, so each server
//! counts for itself; a front door should limit the total.

use std::{
    collections::HashMap,
    hash::{BuildHasher, RandomState},
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

/// Past this many names, new ones are refused until old ones run out.
const MAX_NAMES: usize = 100_000;

/// Names are kept as short hashes, so a long name costs no more memory.
#[derive(Default)]
pub struct Limits {
    hasher: RandomState,
    all: Mutex<HashMap<u64, (u32, Instant)>>,
}

impl Limits {
    /// Counts one try. False means there were too many in this window.
    pub fn allow(&self, name: &str, most: u32, window: Duration) -> bool {
        self.allow_at(name, most, window, Instant::now())
    }

    fn allow_at(&self, name: &str, most: u32, window: Duration, now: Instant) -> bool {
        let mut all = self.all.lock().unwrap_or_else(PoisonError::into_inner);
        let name = self.hasher.hash_one(name);
        if all.len() >= MAX_NAMES {
            all.retain(|_, (_, until)| *until > now);
            // Someone with many addresses can fill this. Names seen once go
            // first, so the counts that matter stay and others can still log in.
            if all.len() >= MAX_NAMES {
                all.retain(|_, (count, _)| *count > 1);
            }
            if all.len() >= MAX_NAMES && !all.contains_key(&name) {
                return false;
            }
        }
        let entry = all.entry(name).or_insert((0, now + window));
        if entry.1 <= now {
            *entry = (0, now + window);
        }
        entry.0 = entry.0.saturating_add(1);
        entry.0 <= most
    }

    /// Forgets names whose time is over. Runs every minute.
    pub fn tidy(&self) {
        let now = Instant::now();
        self.all.lock().unwrap_or_else(PoisonError::into_inner).retain(|_, (_, until)| *until > now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_each_name_and_starts_again_after_the_window() {
        let (l, t, w) = (Limits::default(), Instant::now(), Duration::from_secs(60));
        assert!((0..3).all(|_| l.allow_at("a", 3, w, t)));
        assert!(!l.allow_at("a", 3, w, t));
        assert!(l.allow_at("b", 3, w, t));
        assert!(l.allow_at("a", 3, w, t + w));
    }
}
