//! The train's test lane: each car's tests, run once a car boards, and his Looks good held until they pass.
//! `docs/concepts/fleet.md`, *The train*.
//!
//! **Only while the train runs.** A car is queued when the Check bay boards it and when its Job offers it. The tests
//! are the ones the Job chose for it on `offer_preview`, else the ones the test map suggests for what the branch
//! changed since main, as an agent's `armada check test --changed` reads them. A suggested test the Job left out is
//! kept on the car as dropped, and the Job is told.
//!
//! **One car at a time per repository**, behind every Check a Drone waits on, in its own worktree whose `target/`
//! stays warm. A newer tip of a car replaces its tip still queued. The verdict is kept on the build note of the
//! car's (branch, tip), so a Fleet that starts reads it again; a car still queued then is queued again by the sweep.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use checks_runner::TouchedRun;
use core_model::{FieldValue, Level, ManifestId};
use ipc::{LaneState, TrainLane};
use store::KeptLane;
use tokio::sync::Notify;
use verification::Exit;

use crate::daemon::Fleet;
use crate::gate_checks::{mapped_tests, TEST_CHECK};
use crate::places::Asking;

pub(crate) const WAITING: &str = "waiting";
const RUNNING: &str = "running";
pub(crate) const PASSED: &str = "passed";
const FAILED: &str = "failed";

/// A car waiting for the lane: the Job, its branch and the tip to test.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaneCar {
    pub job: String,
    pub branch: String,
    pub tip: String,
}

/// What runs a car's tests where a test plants it, in place of the manifest's `test` Check.
pub trait LaneRun: Send + Sync {
    /// Run `tests` in `tree`, the lane's worktree at the car's tip: the names that failed, where any did.
    fn ran(&self, tree: &Path, tests: &[String]) -> Result<(), Vec<String>>;
}

#[derive(Default)]
struct Line {
    running: bool,
    queued: Vec<LaneCar>,
}

/// The cars owed, by repository. Never written down: the verdicts are, on the build notes.
#[derive(Default)]
pub struct Lane {
    lines: Mutex<BTreeMap<String, Line>>,
    woken: Notify,
    planted: Mutex<Option<Arc<dyn LaneRun>>>,
}

impl Lane {
    /// Run cars' tests with `run` from here on, in place of the manifest's `test` Check.
    pub fn running_with(&self, run: Arc<dyn LaneRun>) {
        *self.planted.lock().unwrap_or_else(PoisonError::into_inner) = Some(run);
    }

    fn planted(&self) -> Option<Arc<dyn LaneRun>> {
        self.planted.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// `car` in `repository`. Replaces the same branch's car still queued.
    fn asked(&self, repository: &str, car: LaneCar) {
        let mut lines = self.lines.lock().unwrap_or_else(PoisonError::into_inner);
        let line = lines.entry(repository.to_string()).or_default();
        match line.queued.iter_mut().find(|one| one.job == car.job && one.branch == car.branch) {
            Some(older) => *older = car,
            None => line.queued.push(car),
        }
        drop(lines);
        self.woken.notify_one();
    }

    /// Take `branch`'s car out of every queue: it left the train.
    fn left(&self, branch: &str) {
        let mut lines = self.lines.lock().unwrap_or_else(PoisonError::into_inner);
        for line in lines.values_mut() {
            line.queued.retain(|car| car.branch != branch);
        }
    }

    /// Resolves when a car was queued since the last wake.
    pub async fn woken(&self) {
        self.woken.notified().await;
    }

    /// The repositories with a car owed and none going, each marked as going.
    fn due(&self) -> Vec<String> {
        let mut lines = self.lines.lock().unwrap_or_else(PoisonError::into_inner);
        lines
            .iter_mut()
            .filter(|(_, line)| !line.running && !line.queued.is_empty())
            .map(|(repository, line)| {
                line.running = true;
                repository.clone()
            })
            .collect()
    }

    /// The oldest car owed in `repository`. None ends the repository's going: the next car starts it.
    fn next(&self, repository: &str) -> Option<LaneCar> {
        let mut lines = self.lines.lock().unwrap_or_else(PoisonError::into_inner);
        let line = lines.get_mut(repository)?;
        if line.queued.is_empty() {
            line.running = false;
            return None;
        }
        Some(line.queued.remove(0))
    }
}

/// A kept lane as the wire carries it. **None kept reads `waiting`**: the sweep queues a car the lane has not seen.
pub(crate) fn lane_wire(kept: Option<&KeptLane>) -> TrainLane {
    let Some(kept) = kept else {
        return TrainLane { state: LaneState::Waiting, failed: Vec::new(), dropped: Vec::new() };
    };
    let state = match kept.state.as_str() {
        RUNNING => LaneState::Running,
        PASSED => LaneState::Passed,
        FAILED => LaneState::Failed,
        _ => LaneState::Waiting,
    };
    TrainLane { state, failed: kept.failed.clone(), dropped: kept.dropped.clone() }
}

/// Why the car does not land yet, where the lane has not passed it.
pub(crate) fn not_passed(kept: Option<&KeptLane>) -> Option<String> {
    match kept {
        None => Some("that card's tests have not run on the train".to_string()),
        Some(lane) => match lane.state.as_str() {
            PASSED => None,
            FAILED if lane.failed.is_empty() => Some("that card's tests failed on the train".to_string()),
            FAILED => Some(format!("that card's tests failed on the train: {}", lane.failed.join(", "))),
            state => Some(format!("that card's tests are {state} on the train")),
        },
    }
}

/// What the Job is told of a verdict at `sha7`: the tests that failed, and those it dropped. None where it passed with
/// none dropped.
fn lane_said(sha7: &str, lane: &KeptLane) -> Option<String> {
    let mut said = match (lane.state.as_str(), lane.failed.is_empty()) {
        (FAILED, true) => format!("Tests failed on the train at {sha7}."),
        (FAILED, false) => format!("Tests failed on the train at {sha7}: {}.", lane.failed.join(", ")),
        _ if lane.dropped.is_empty() => return None,
        _ => format!("Tests passed on the train at {sha7}."),
    };
    if !lane.dropped.is_empty() {
        said.push_str(&format!(" You left out tests the test map suggested: {}.", lane.dropped.join(", ")));
    }
    Some(said)
}

/// The test names of a touched run's `said`, `<names> in <members>`.
fn names_of(said: &str) -> Vec<String> {
    let names = said.split_once(" in ").map_or(said, |(names, _)| names);
    names.split_whitespace().map(str::to_string).collect()
}

fn short(sha: &str) -> String {
    sha.chars().take(7).collect()
}

impl Fleet {
    /// Queue the car of `branch` at `tip`, which `job` offered, where the train runs. Its note reads `waiting`.
    pub(crate) async fn lane_asked(&self, job: &str, branch: &str, tip: &str) {
        if !self.train_on() {
            return;
        }
        let Some((_, served)) = self.preview_place() else { return };
        let waiting = KeptLane { state: WAITING.to_string(), failed: Vec::new(), dropped: Vec::new() };
        let _ = self.store().lock().await.keep_build_note_lane(branch, tip, &waiting);
        let car = LaneCar { job: job.to_string(), branch: branch.to_string(), tip: tip.to_string() };
        self.previewing().lane.asked(served.manifest().id().as_str(), car);
    }

    /// `branch` left the train: its car is no longer run.
    pub(crate) fn lane_left(&self, branch: &str) {
        self.previewing().lane.left(branch);
    }

    /// Queue each offer whose note at its tip the lane has not seen: one offered before the train ran, or kept
    /// queued by a Fleet that stopped.
    pub(crate) async fn lane_filled(&self) {
        let unseen: Vec<(String, String, String)> = {
            let store = self.store().lock().await;
            let offers = store.preview_offered_all().unwrap_or_default();
            offers
                .into_iter()
                .filter(|offer| store.build_note_of(&offer.branch, &offer.tip).ok().flatten().is_some_and(|note| note.lane.is_none()))
                .map(|offer| (offer.session_id, offer.branch, offer.tip))
                .collect()
        };
        for (job, branch, tip) in unseen {
            self.lane_asked(&job, &branch, &tip).await;
        }
    }

    /// Start each repository's cars owed, on a task of its own.
    pub fn train_lane_started(self: &Arc<Self>) {
        for repository in self.previewing().lane.due() {
            let fleet = Arc::clone(self);
            tokio::spawn(async move { fleet.lane_line_ran(&repository).await });
        }
    }

    /// Run every car owed, here and now, one repository after another. A test's way to the verdicts.
    pub async fn train_lane_drained(self: &Arc<Self>) {
        for repository in self.previewing().lane.due() {
            self.lane_line_ran(&repository).await;
        }
    }

    async fn lane_line_ran(self: &Arc<Self>, repository: &str) {
        while let Some(car) = self.previewing().lane.next(repository) {
            self.lane_car_ran(repository, &car).await;
        }
    }

    /// One car: what its branch changed since main, the tests suggested for that and the ones chosen, run in the
    /// lane, and the verdict kept and told. A reading git cannot give is said on the console and leaves it waiting.
    async fn lane_car_ran(self: &Arc<Self>, repository: &str, car: &LaneCar) {
        let Some(served) = self.repositories().serving(repository) else { return };
        let id = served.manifest().id().clone();
        let said = |why: String| {
            self.said(Level::Warn, "the test lane did not run a car", &id, [("job", FieldValue::Str(car.job.clone())), ("why", FieldValue::Str(why))])
        };
        // Switched off, withdrawn or moved on while it waited.
        let (offered, note) = {
            let store = self.store().lock().await;
            (store.preview_offered_of(&car.job, &car.branch).ok().flatten(), store.build_note_of(&car.branch, &car.tip).ok().flatten())
        };
        let (Some(offered), Some(note)) = (offered, note) else { return };
        if !self.train_on() || offered.tip != car.tip {
            return;
        }
        let check = served.manifest().check(TEST_CHECK);
        let base = served.manifest().base().unwrap_or("main").to_string();
        let root = PathBuf::from(served.root());
        let (at_root, tip) = (root.clone(), car.tip.clone());
        let read = tokio::task::spawn_blocking(move || {
            let met = adapters::gate_worktree::met_at(&at_root, &base, &tip)?;
            adapters::gate_worktree::changed_between(&at_root, &met, &tip)
        })
        .await;
        let changed = match read {
            Ok(Ok(changed)) => changed,
            Ok(Err(why)) => return said(why.to_string()),
            Err(why) => return said(why.to_string()),
        };
        let _place = self.room_asking(Asking::TrainLane).place().await;
        let (at_root, tip) = (root.clone(), car.tip.clone());
        let at = match tokio::task::spawn_blocking(move || adapters::gate_worktree::lane_checked_out(&at_root, &tip)).await {
            Ok(Ok(at)) => at,
            Ok(Err(why)) => return said(why.to_string()),
            Err(why) => return said(why.to_string()),
        };
        self.lane_kept(car, &KeptLane { state: RUNNING.to_string(), failed: Vec::new(), dropped: Vec::new() }).await;
        let dir = served.manifest().dir().to_string();
        let manifest_dir = at.join(&dir);
        let suggested = match check {
            Some(check) if check.covers(&changed) => self.lane_suggested(&id, check, &manifest_dir, &dir, &changed).await,
            _ => Vec::new(),
        };
        let chosen = note.card.tests.unwrap_or_else(|| suggested.clone());
        let dropped: Vec<String> = suggested.into_iter().filter(|name| !chosen.contains(name)).collect();
        let ran = match chosen.is_empty() {
            true => Ok(()),
            false => self.lane_tests_ran(check, &manifest_dir, &chosen, &said).await,
        };
        let lane = match ran {
            Ok(()) => KeptLane { state: PASSED.to_string(), failed: Vec::new(), dropped },
            Err(failed) => KeptLane { state: FAILED.to_string(), failed, dropped },
        };
        self.lane_kept(car, &lane).await;
        let fresh = self.store().lock().await.keep_build_note_lane_told(&car.branch, &car.tip, &lane.state).unwrap_or(false);
        if !fresh {
            return;
        }
        if let Some(text) = lane_said(&short(&car.tip), &lane) {
            let _ = self.told_by_fleet(&car.job, &text, ipc::Notice::BuildMoved).await;
        }
        // He may have said Looks good before the tests passed: the pass is what lets the Job land it.
        if lane.state == PASSED {
            let held = self.store().lock().await.build_note_of(&car.branch, &car.tip).ok().flatten();
            if let Some(text) = held.as_ref().and_then(crate::build_noting::landing_once_good) {
                let _ = self.told_by_fleet(&car.job, &text, ipc::Notice::BuildMoved).await;
            }
        }
    }

    /// The tests the map and the changed files suggest, as `armada check test --changed` runs them.
    async fn lane_suggested(&self, id: &ManifestId, check: &config::Check, manifest_dir: &Path, dir: &str, changed: &[String]) -> Vec<String> {
        let from_map = match (check.narrow().filter(|narrowing| narrowing.under().is_some()), self.tests_reaching(id, changed).await) {
            (Some(narrowing), Ok(answer)) => {
                let (narrowing, manifest_dir, dir) = (narrowing.clone(), manifest_dir.to_path_buf(), dir.to_string());
                tokio::task::spawn_blocking(move || mapped_tests(&answer, TEST_CHECK, &manifest_dir, &dir, &narrowing)).await.unwrap_or_default()
            }
            _ => Vec::new(),
        };
        match checks_runner::touched_run_with(manifest_dir, check.one_test(), check.narrow(), changed, &from_map) {
            TouchedRun::Tests { said, .. } => names_of(&said),
            TouchedRun::None | TouchedRun::NotApplicable => Vec::new(),
        }
    }

    /// `tests` run in `dir`, by the planted runner or the manifest's `test` Check: the names that failed, where any
    /// did. **A run that cannot start fails every test chosen**, so his Looks good never passes untested work.
    async fn lane_tests_ran(&self, check: Option<&config::Check>, dir: &Path, tests: &[String], said: &(dyn Fn(String) + Sync)) -> Result<(), Vec<String>> {
        if let Some(planted) = self.previewing().lane.planted() {
            let (dir, tests) = (dir.to_path_buf(), tests.to_vec());
            return tokio::task::spawn_blocking(move || planted.ran(&dir, &tests)).await.unwrap_or_else(|_| Err(Vec::new()));
        }
        let Some((check, run)) = check.and_then(|check| Some((check, check.one_test()?))) else {
            said(format!("the manifest's {TEST_CHECK} Check cannot run a test by name"));
            return Err(tests.to_vec());
        };
        let names: Vec<&str> = tests.iter().map(String::as_str).collect();
        let command = match checks_runner::tests_in(dir, run, check.narrow(), &names) {
            Ok(command) => command,
            Err(why) => {
                said(format!("{why:?}"));
                return Err(tests.to_vec());
            }
        };
        let attempt = self.gate_command_ran(check, &command, dir).await;
        match attempt.exit == Exit::Code(0) {
            true => Ok(()),
            false => Err(checks_runner::failing_tests(&attempt.output)),
        }
    }

    /// Keep `lane` on the car's note, and draw its note and card again.
    async fn lane_kept(self: &Arc<Self>, car: &LaneCar, lane: &KeptLane) {
        let _ = self.store().lock().await.keep_build_note_lane(&car.branch, &car.tip, lane);
        self.build_notes_moved().await;
        self.ready_cards_moved(&car.job).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lane(state: &str, failed: &[&str], dropped: &[&str]) -> KeptLane {
        let names = |these: &[&str]| these.iter().map(|one| one.to_string()).collect();
        KeptLane { state: state.to_string(), failed: names(failed), dropped: names(dropped) }
    }

    #[test]
    fn a_touched_runs_names_are_read_before_its_members() {
        assert_eq!(names_of("tests::door::answers tests::session_stop in -p fleet -p ipc"), ["tests::door::answers", "tests::session_stop"]);
    }

    #[test]
    fn the_job_hears_what_failed_and_what_it_dropped_and_nothing_of_a_clean_pass() {
        assert_eq!(lane_said("abc1234", &lane(PASSED, &[], &[])), None);
        assert_eq!(lane_said("abc1234", &lane(FAILED, &["one"], &[])).as_deref(), Some("Tests failed on the train at abc1234: one."));
        assert_eq!(
            lane_said("abc1234", &lane(PASSED, &[], &["two"])).as_deref(),
            Some("Tests passed on the train at abc1234. You left out tests the test map suggested: two.")
        );
    }
}
