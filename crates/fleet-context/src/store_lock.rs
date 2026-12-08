//! The one lock on the store, which names whoever holds it too long.

use std::future::Future;
use std::ops::{Deref, DerefMut};
use std::panic::Location;
use std::sync::Arc;
use std::time::{Duration, Instant};

use core_model::{Component, Envelope, FieldValue, Level, Ulid};
use store::Store;
use tokio::sync::{Mutex, MutexGuard};

use crate::clock::Clock;

/// Every request waits on this lock, so a holder past this is the next latency report.
const LONG: Duration = Duration::from_millis(250);

/// A wait past this is a hang in the making: the waiter says where it asked, so the hang names its own cause.
const LONG_WAIT: Duration = Duration::from_secs(2);

/// The store's `Mutex`, whose guard says in Fleet's log where it was taken when held past [`LONG`].
pub struct StoreLock {
    store: Mutex<Store>,
    noting: Option<Noting>,
    /// Where the file is, known without the lock, for a read on a connection of its own.
    path: String,
}

/// What a line in Fleet's log is stamped with: the time and this process's run.
struct Noting {
    clock: Arc<dyn Clock>,
    run: Ulid,
}

impl StoreLock {
    /// A lock that notes nothing: a test's.
    pub fn new(store: Store) -> Self {
        StoreLock { path: store.path().to_string(), store: Mutex::new(store), noting: None }
    }

    /// Fleet's lock, which notes a long wait or hold as an envelope on Fleet's standard error.
    pub fn noting(store: Store, clock: Arc<dyn Clock>, run: Ulid) -> Self {
        StoreLock { path: store.path().to_string(), store: Mutex::new(store), noting: Some(Noting { clock, run }) }
    }

    /// The store's file, read without waiting on the lock.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// One warning line, with how long and where the lock was asked for.
    fn note(&self, msg: &str, millis: u128, at: &Location<'_>) {
        let Some(noting) = &self.noting else { return };
        let envelope = Envelope::new(noting.clock.now(), Level::Warn, Component::Fleet, noting.run.clone(), msg)
            .with_field("ms", FieldValue::Int(i64::try_from(millis).unwrap_or(i64::MAX)))
            .with_field("at", FieldValue::Str(format!("{}:{}", at.file(), at.line())));
        crate::transcript::note_aloud(&envelope);
    }

    /// Not an `async fn`, so `#[track_caller]` sees the call site rather than this file.
    #[track_caller]
    pub fn lock(&self) -> impl Future<Output = StoreGuard<'_>> + '_ {
        let at = Location::caller();
        async move {
            let asked = Instant::now();
            let held = self.store.lock().await;
            let waited = asked.elapsed();
            if waited > LONG_WAIT {
                self.note("waited for the store lock", waited.as_millis(), at);
            }
            StoreGuard { held, lock: self, since: Instant::now(), at }
        }
    }
}

pub struct StoreGuard<'a> {
    held: MutexGuard<'a, Store>,
    lock: &'a StoreLock,
    since: Instant,
    at: &'static Location<'static>,
}

impl Deref for StoreGuard<'_> {
    type Target = Store;
    fn deref(&self) -> &Store {
        &self.held
    }
}

impl DerefMut for StoreGuard<'_> {
    fn deref_mut(&mut self) -> &mut Store {
        &mut self.held
    }
}

impl Drop for StoreGuard<'_> {
    fn drop(&mut self) {
        let held = self.since.elapsed();
        if held > LONG {
            self.lock.note("the store was held", held.as_millis(), self.at);
        }
    }
}
