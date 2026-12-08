//! One warm build of the base per repository on this Mac, in the checkout
//! `adapters::leasing::warm` keeps, which every lease clones a slot's `setup.seed.paths` from.
//! `docs/concepts/manifest.md`, *Seeding a worktree's build*.
//!
//! **Off the reading of main**, as `crate::base_moves` is. A warm-up starts where none runs on the
//! machine and the repository's last one started at least `timeouts.warmBuildMinutes` ago, so the
//! tips seen while one runs fold into one more run after it, at the tip then current. It waits for
//! a place behind every Check (`Asking::SeedWarmup`), gives each command a walk build's budget,
//! and the checkout is marked ready only after every `setup.seed.warm` command succeeded. A
//! failure is said on Fleet's console and is not tried again until main moves; meanwhile slots
//! build cold.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use adapters::leasing::warm;
use checks_runner::{Priority, Writing};
use core_model::{FieldValue, Level, ManifestId};
use verification::Exit;

use crate::base_moves::tail;
use crate::daemon::Fleet;
use crate::places::Asking;
use crate::repositories::Served;

/// Each repository's warm-ups, by Manifest id. Never written down: a Fleet that starts warms
/// once at the first tip it reads, unless the checkout is already ready there.
#[derive(Default)]
pub struct WarmBuilds(Mutex<State>);

#[derive(Default)]
struct State {
    /// Main's last tip read.
    seen: BTreeMap<String, String>,
    /// The tip the last warm-up started at, and when; no time where it was found warm already.
    started: BTreeMap<String, (String, Option<Instant>)>,
    /// One warm-up at a time on the machine: each is a whole build.
    running: bool,
}

impl WarmBuilds {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Main's tip in `repository` was read as `tip`.
    pub fn seen(&self, repository: &str, tip: &str) {
        self.state().seen.insert(repository.to_string(), tip.to_string());
    }

    /// The repository whose warm-up is due at `now`, and the tip to warm, claimed for a run.
    /// `ready` says whether a repository's checkout is already warm at a tip, as after a restart.
    pub fn due(
        &self,
        every: Duration,
        now: Instant,
        ready: impl Fn(&str, &str) -> bool,
    ) -> Option<(String, String)> {
        let mut state = self.state();
        let State { seen, started, running } = &mut *state;
        if *running {
            return None;
        }
        for (repository, tip) in seen.iter() {
            let last = started.get(repository);
            if last.is_some_and(|(at, _)| at == tip) {
                continue;
            }
            let lately = last.and_then(|(_, when)| *when);
            if lately.is_some_and(|when| now.duration_since(when) < every) {
                continue;
            }
            if ready(repository, tip) {
                started.insert(repository.clone(), (tip.clone(), None));
                continue;
            }
            started.insert(repository.clone(), (tip.clone(), Some(now)));
            *running = true;
            return Some((repository.clone(), tip.clone()));
        }
        None
    }

    /// The warm-up [`due`](WarmBuilds::due) handed out ended, however it ended.
    pub fn ended(&self) {
        self.state().running = false;
    }
}

impl Fleet {
    /// Main's tip on the forge is `head`, read after the catch-up. Noted where the repository
    /// declares a seed.
    pub fn warm_build_seen(&self, served: &Served, head: &str) {
        if served.manifest().seed().is_some() {
            self.warm_builds().seen(served.manifest().id().as_str(), head);
        }
    }

    /// Start the warm-up that is due, on a task of its own, so the reading of main goes on.
    pub fn warm_builds_started(self: &Arc<Self>) {
        let minutes = self.machine_settings().now().get(config::settings::WARM_BUILD_MINUTES);
        let every = Duration::from_secs(60 * u64::try_from(minutes).unwrap_or(0));
        let ready = |repository: &str, tip: &str| {
            self.repositories()
                .serving(repository)
                .is_some_and(|served| warm::ready(Path::new(served.root())).as_deref() == Some(tip))
        };
        let Some((repository, tip)) = self.warm_builds().due(every, Instant::now(), ready) else {
            return;
        };
        let fleet = Arc::clone(self);
        tokio::spawn(async move {
            fleet.warm_build_ran(&repository, &tip).await;
            fleet.warm_builds().ended();
        });
    }

    /// One warm-up: the checkout moved to `tip` once a place is held, each warm command run there
    /// in order, and the checkout marked ready only where every one succeeded.
    async fn warm_build_ran(&self, repository: &str, tip: &str) {
        let Some(served) = self.repositories().serving(repository) else { return };
        let Some(seed) = served.manifest().seed() else { return };
        let id = served.manifest().id().clone();
        let _place = self.room_asking(Asking::SeedWarmup).place().await;
        let root = PathBuf::from(served.root());
        let moved = {
            let (root, tip) = (root.clone(), tip.to_string());
            tokio::task::spawn_blocking(move || warm::moved_to(&root, &tip)).await
        };
        let at = match moved {
            Ok(Ok(at)) => at,
            Ok(Err(why)) => return self.warm_build_failed(&id, "moving the warm checkout", &why),
            Err(joined) => return self.warm_build_failed(&id, "moving the warm checkout", &joined.to_string()),
        };
        // At a Check's width and utility priority, and a walk build's budget: each is a whole build.
        let minutes = self.machine_settings().now().get(config::settings::WALK_BUILD_MINUTES);
        let budget = Duration::from_secs(60 * u64::try_from(minutes).unwrap_or(0));
        let width = self.places_width();
        let env: Vec<(String, String)> = checks_runner::build_cap(width).into_iter().collect();
        for command in seed.warmed_by() {
            let attempt = checks_runner::run_until(
                &checks_runner::resolve_width(command.run(), width),
                &at,
                budget,
                Writing::Nowhere,
                &env,
                std::future::pending(),
                Priority::Low,
            )
            .await;
            if attempt.exit == Exit::Code(0) {
                continue;
            }
            let printed = format!("{}{}", attempt.output.stdout, attempt.output.stderr);
            let said = format!("ended {:?}: {}", attempt.exit, tail(&printed));
            return self.warm_build_failed(&id, command.name(), &said);
        }
        if let Err(why) = warm::mark_ready(&root, tip) {
            self.warm_build_failed(&id, "marking the warm checkout ready", &why);
        }
    }

    /// Said on Fleet's console: the warm build of `id`'s base stopped at `step`.
    fn warm_build_failed(&self, id: &ManifestId, step: &str, why: &str) {
        self.said(
            Level::Warn,
            "the warm build of the base did not finish, so slots build cold until main moves",
            id,
            [
                ("step", FieldValue::Str(step.to_string())),
                ("said", FieldValue::Str(why.to_string())),
            ],
        );
    }
}
