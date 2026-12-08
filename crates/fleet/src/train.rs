//! The train: the branches Jobs offered for the preview, each at the last commit the Check bay passed, built
//! together into a kept snapshot the owner swaps onto. `docs/concepts/fleet.md`, *The train*.
//!
//! **Only while `features.train` is on**, and only where the Check bay is on for the repository whose preview
//! this Fleet builds. A car is an offer: a push to an offered branch that the bay passes moves the offer to that
//! commit, keeping what the Job said of it, and the preview check then checks it with the others on main.
//!
//! **A couple of minutes after the cars last changed, Fleet builds the train once**, through
//! `scripts/restart-build train`, at utility priority. Nothing here waits on load: a build that cannot start now
//! is asked for again on the next sweep. The build swaps nothing, and a round that fails is told by
//! `scripts/preview` to the Jobs it names, as a preview's is.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use core_model::{FieldValue, Level};
use store::SessionState;

use crate::building::NotSnapshotted;
use crate::daemon::Fleet;

/// How long the cars stay as they are before the train is built: a couple of minutes, so a Job that pushes
/// twice in a row is built once.
pub const QUIET: Duration = Duration::from_secs(120);

/// What `scripts/preview` reads as the train, in `crate::runtime::support_dir`.
const OFFERED: &str = "preview-offered";

/// The train's timer. In memory: a Fleet that starts builds the train once the cars have been quiet again.
pub struct Train {
    /// The cars as last read, and since when they have stood so.
    seen: Mutex<Option<(String, Instant)>>,
    /// The cars the last build was started on.
    built: Mutex<Option<String>>,
    quiet: Mutex<Duration>,
}

impl Default for Train {
    fn default() -> Self {
        Train { seen: Mutex::new(None), built: Mutex::new(None), quiet: Mutex::new(QUIET) }
    }
}

impl Train {
    /// How long the cars must stand before a build, from here on. A test sets none.
    #[cfg(any(test, feature = "test-support"))]
    pub fn quiet_for(&self, quiet: Duration) {
        *self.quiet.lock().unwrap_or_else(PoisonError::into_inner) = quiet;
    }

    /// The cars as read now, at `now`: whether a build of them is due. **Due once a set**: a set that changed
    /// restarts the wait, and a set built already, or with no car in it, is not built.
    pub fn due(&self, cars: &str, now: Instant) -> bool {
        let mut seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        let since = match seen.as_ref() {
            Some((was, since)) if was == cars => *since,
            _ => {
                *seen = Some((cars.to_string(), now));
                now
            }
        };
        let quiet = *self.quiet.lock().unwrap_or_else(PoisonError::into_inner);
        let built = self.built.lock().unwrap_or_else(PoisonError::into_inner);
        has_cars(cars) && built.as_deref() != Some(cars) && now.duration_since(since) >= quiet
    }

    /// A build of `cars` started.
    pub fn started(&self, cars: &str) {
        *self.built.lock().unwrap_or_else(PoisonError::into_inner) = Some(cars.to_string());
    }
}

/// Whether the file holds a car: a line that is not blank and not a `#` remark.
fn has_cars(cars: &str) -> bool {
    cars.lines().any(|line| !line.trim().is_empty() && !line.starts_with('#'))
}

impl Fleet {
    /// Whether the train runs: the setting is on, and the Check bay is on for the repository whose preview this
    /// Fleet builds.
    pub fn train_on(&self) -> bool {
        if !self.machine_settings().now().get(config::settings::TRAIN) {
            return false;
        }
        self.preview_place().is_some_and(|(_, served)| self.bay_on(served.manifest().id().as_str()))
    }

    /// The bay passed `sha`, the head of `branch` that `job` pushed. Where the Job offered that branch, the offer
    /// moves to `sha` with what the Job said of it, and its card with it, its tests are queued in the lane, and the
    /// cars are checked again.
    pub async fn train_boarded(self: &Arc<Self>, job: &str, branch: Option<&str>, sha: &str) {
        let Some(branch) = branch else { return };
        if !self.train_on() {
            return;
        }
        let at = self.now().as_str().to_string();
        {
            let mut store = self.store().lock().await;
            let Ok(Some(offer)) = store.preview_offered_of(job, branch) else { return };
            if offer.tip == sha || !store.session(job).ok().flatten().is_some_and(|row| row.state != SessionState::Ended) {
                return;
            }
            let card = store.build_note_newest(job, branch).ok().flatten().map(|note| note.card).unwrap_or_default();
            if store.keep_preview_offered(job, branch, sha, &offer.about, offer.look.as_deref(), &offer.steps, &at).is_err() {
                return;
            }
            let _ = store.keep_build_note_card(branch, sha, &card);
        }
        self.lane_asked(job, branch, sha).await;
        self.preview_moved().await;
        self.ready_cards_moved(job).await;
        self.preview_check_wanted();
    }

    /// The sweep's part: queue the cars the test lane has not seen, and build the train where its cars have stood a
    /// couple of minutes and were not built yet. **Not while a check runs or a car is still being checked**, since what is ready is not yet written.
    pub async fn train_watched(self: &Arc<Self>) {
        if !self.train_on() {
            return;
        }
        self.lane_filled().await;
        if !self.previewing().idle() {
            return;
        }
        let checking = self.preview_listed(&*self.store().lock().await).iter().any(|offer| offer.state == crate::previewing::CHECKING);
        if checking {
            return;
        }
        let support = crate::runtime::support_dir(&self.host().home);
        let cars = std::fs::read_to_string(support.join(OFFERED)).unwrap_or_default();
        if !self.previewing().train.due(&cars, Instant::now()) {
            return;
        }
        let checkout = self.build_checkout();
        match self.building().train(checkout.as_deref(), &support, SystemTime::now()) {
            Ok(()) => self.previewing().train.started(&cars),
            // Another build holds the snapshot or the restart: asked again on the next sweep.
            Err(NotSnapshotted::Restarting(_) | NotSnapshotted::Snapshotting) => {}
            Err(why) => {
                self.previewing().train.started(&cars);
                if let Some((_, served)) = self.preview_place() {
                    self.said(Level::Warn, "the train's build did not start", served.manifest().id(), [("why", FieldValue::Str(format!("{why:?}")))]);
                }
            }
        }
    }
}
