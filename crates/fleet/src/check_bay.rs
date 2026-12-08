//! The Check bay: each commit a Job pushes is compiled once, in one Fleet-held worktree per repository
//! whose build output stays warm, and the Job is told what came of it. `docs/concepts/manifest.md`,
//! *The Check bay*.
//!
//! **Only while `features.checkBay` is on**, and only in a repository whose `armada.yml` names
//! `check_bay:` Commands. While it is on, a Job is refused builds in its own slot, except builds of
//! `crates/armada-mac`, a Cargo workspace of its own ([`Fleet::bay_refused`]), so the bay's run is the one compile a change gets before its tests.
//!
//! **One car at a time per repository**, behind every Check a Drone waits on. A newer push of a Job's
//! branch replaces that branch's car still queued, so a Job that works in two slots on two branches has
//! a car for each, and a car is timed from the push it carries to the verdict.
//! The worktree is always at the same path, so a car rebuilds only what differs from the last.
//!
//! **A queued car is written to the store** ([`store::KeptBayCar`]) as it is asked and dropped when its
//! verdict is told, so a Fleet that restarts checks it ([`Fleet::check_bay_restored`]). A car that was
//! being checked when Fleet stopped is still written, so it is checked again.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use adapters::check_blame::CompileError;
use checks_runner::{Priority, Writing};
use core_model::{FieldValue, Level};
use ipc::{GateAnswer, ManifestId, SessionGate};
use store::{KeptBayCar, KeptSession, SessionState, Store};
use tokio::sync::Notify;
use verification::Exit;

use crate::base_moves::tail;
use crate::daemon::Fleet;
use crate::places::Asking;

/// What a car's Commands carry: the Job whose push it checks, so the Vitals page puts its CPU to that Job.
pub const JOB_ENV: &str = "ARMADA_CHECK_FOR";

/// How many errors a red verdict lists before it counts the rest.
const LISTED: usize = 10;

/// A Job's push, waiting for the bay.
#[derive(Clone, Debug)]
pub struct Car {
    pub job: String,
    pub worktree: String,
    pub branch: Option<String>,
    /// When the push was heard: the verdict is timed from here.
    pub heard: Instant,
}

#[derive(Default)]
struct Line {
    running: bool,
    queued: Vec<Car>,
}

/// The cars owed, by repository. This is the queue in memory; `check_bay_cars` in the store is what a
/// restart reads back into it, and [`Fleet`] keeps the two alike.
#[derive(Default)]
pub struct CheckBay {
    lines: Mutex<BTreeMap<String, Line>>,
    woken: Notify,
}

impl CheckBay {
    /// A push of `car.branch` by `car.job` in `repository`. Replaces that branch's car still queued: the
    /// Job's cars on its other branches stay. A push that named no branch is a line of its own.
    pub fn asked(&self, repository: &str, car: Car) {
        let mut lines = self.lines.lock().unwrap_or_else(PoisonError::into_inner);
        let line = lines.entry(repository.to_string()).or_default();
        match line.queued.iter_mut().find(|one| one.job == car.job && one.branch == car.branch) {
            Some(older) => *older = car,
            None => line.queued.push(car),
        }
        drop(lines);
        self.woken.notify_one();
    }

    /// Resolves when a car was asked since the last wake.
    pub async fn woken(&self) {
        self.woken.notified().await;
    }

    /// The repositories with a car owed and none in the bay, each marked as running.
    pub fn due(&self) -> Vec<String> {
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

    /// Whether a car of `job` on `branch` is still queued in `repository`, as a newer push of a branch
    /// the bay is checking is.
    pub fn owes(&self, repository: &str, job: &str, branch: Option<&str>) -> bool {
        let lines = self.lines.lock().unwrap_or_else(PoisonError::into_inner);
        lines.get(repository).is_some_and(|line| line.queued.iter().any(|one| one.job == job && one.branch.as_deref() == branch))
    }

    /// The oldest car owed in `repository`. None ends the repository's run: the next push starts it.
    pub fn next(&self, repository: &str) -> Option<Car> {
        let mut lines = self.lines.lock().unwrap_or_else(PoisonError::into_inner);
        let line = lines.get_mut(repository)?;
        if line.queued.is_empty() {
            line.running = false;
            return None;
        }
        Some(line.queued.remove(0))
    }
}

/// How a car's run came out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    Passed,
    /// Every compile error the logs named, with its file and line.
    Errors(Vec<CompileError>),
    /// A command failed and its log named no error it could place: its name and its last lines.
    Failed { command: String, tail: String },
}

/// What the Job is told of its car at the commit whose first seven characters are `sha7`, on `branch`
/// where the push named one, `took` after its push was heard.
pub fn bay_said(sha7: &str, branch: Option<&str>, took: Duration, verdict: &Verdict) -> String {
    let took = spoken(took);
    let at = match branch {
        Some(branch) => format!("{sha7} on {branch}"),
        None => sha7.to_string(),
    };
    match verdict {
        Verdict::Passed => format!("Check bay passed at {at}, {took} after the push."),
        Verdict::Errors(errors) => {
            let mut said = format!("Check bay failed at {at}, {took} after the push:");
            for error in errors.iter().take(LISTED) {
                let at = match error.line {
                    Some(line) => format!("{}:{line}", error.path),
                    None => error.path.clone(),
                };
                said.push_str(&format!("\n- {at}: {}", error.message));
            }
            if errors.len() > LISTED {
                said.push_str(&format!("\n- and {} more", errors.len() - LISTED));
            }
            said.push_str("\nFix them, commit and push: the bay checks the new commit.");
            said
        }
        Verdict::Failed { command, tail } => format!(
            "Check bay failed at {at}, {took} after the push: `{command}` named no error with a file and line. \
             Its last lines:\n```\n{}\n```",
            tail.trim_end()
        ),
    }
}

/// What a Job is told when it builds in its slot while the bay is on.
pub const BAY_REFUSAL: &str = "The Check bay compiles this repository's changes, so nothing is built in a \
     Job's slot. Commit and push: Fleet checks the commit you pushed and tells you here what it found, \
     with the file and line of each error. Tests still run with `armada check test`, and builds of \
     `crates/armada-mac` run in the slot.";

fn spoken(took: Duration) -> String {
    let seconds = took.as_secs();
    match seconds {
        0..120 => format!("{seconds} s"),
        _ => format!("{} min {} s", seconds / 60, seconds % 60),
    }
}

fn unix_millis() -> i64 {
    i64::try_from(SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis()).unwrap_or(0)
}

fn short(sha: &str) -> String {
    sha.chars().take(7).collect()
}

impl Fleet {
    /// Whether the bay is on for `repository`: the machine's setting is on and its Manifest names Commands.
    pub(crate) fn bay_on(&self, repository: &str) -> bool {
        self.machine_settings().now().get(config::settings::CHECK_BAY)
            && self.repositories().serving(repository).is_some_and(|served| !served.manifest().check_bay().is_empty())
    }

    /// The Job pushed its branch. Queues a car where the bay is on for its repository, and writes it to
    /// `store` so a restart keeps it. **The caller holds the store's lock**, which is what keeps this
    /// apart from [`Fleet::bay_car_let_go`].
    pub fn check_bay_asked(&self, store: &mut Store, session: &KeptSession, branch: Option<String>) {
        let Some(repository) = session.manifest_id.as_deref() else { return };
        if !self.bay_on(repository) {
            return;
        }
        let worktree = self.slot_on(repository, &session.id, branch.as_deref()).unwrap_or_else(|| self.worktree_of(&session.cwd));
        let kept = KeptBayCar {
            repository: repository.to_string(),
            job: session.id.clone(),
            branch: branch.clone(),
            worktree: worktree.clone(),
            heard_at: unix_millis(),
        };
        if let Err(why) = store.keep_check_bay_car(&kept) {
            self.session_warned(&session.id, "a car for the Check bay was not kept", why);
        }
        self.check_bay().asked(repository, Car { job: session.id.clone(), worktree, branch, heard: Instant::now() });
    }

    /// The cars the last Fleet owed, back in the queue for each repository whose bay is on. **A car's
    /// push is timed from when it was heard**, not from the restart: `heard` is the instant that long ago.
    /// One whose Job has ended is dropped. Called once at boot.
    pub async fn check_bay_restored(&self) {
        let mut store = self.store().lock().await;
        let kept = match store.check_bay_cars() {
            Ok(kept) => kept,
            Err(why) => return self.session_warned("", "the cars of the Check bay were not read back", why),
        };
        let now = unix_millis();
        for one in kept {
            match store.session(&one.job) {
                Ok(Some(session)) if session.state != SessionState::Ended => {}
                Ok(_) => {
                    let _ = store.drop_check_bay_car(&one.repository, &one.job, one.branch.as_deref());
                    continue;
                }
                Err(_) => continue,
            }
            if !self.bay_on(&one.repository) {
                continue;
            }
            let ago = Duration::from_millis(u64::try_from(now - one.heard_at).unwrap_or(0));
            let heard = Instant::now().checked_sub(ago).unwrap_or_else(Instant::now);
            self.check_bay().asked(&one.repository, Car { job: one.job, worktree: one.worktree, branch: one.branch, heard });
        }
    }

    /// The car's verdict is told, or it was let go: it is not kept any more. **Not while a newer push of
    /// its branch is queued**, since the written car is that push's.
    async fn bay_car_let_go(&self, repository: &str, car: &Car) {
        let mut store = self.store().lock().await;
        if self.check_bay().owes(repository, &car.job, car.branch.as_deref()) {
            return;
        }
        if let Err(why) = store.drop_check_bay_car(repository, &car.job, car.branch.as_deref()) {
            self.session_warned(&car.job, "a car of the Check bay was not dropped", why);
        }
    }

    /// The slot the Job holds that has `branch` checked out. **A Job holds more than the slot its `cwd`
    /// names**, so a push of a branch worked in another slot is read there and not in the first.
    fn slot_on(&self, repository: &str, job: &str, branch: Option<&str>) -> Option<String> {
        let branch = branch?;
        let served = self.repositories().serving(repository)?;
        let root = served.root().trim_end_matches('/');
        crate::slot_holders::slots_of(&served, job)
            .into_iter()
            .map(|slot| adapter_traits::slot_path(root, slot))
            .find(|at| adapters::leasing::checked_out(Path::new(at)).as_deref() == Some(branch))
    }

    /// A shell line of a Job that builds in place, refused while the bay is on for its repository.
    pub fn bay_refused(&self, gate: &SessionGate, manifest_id: &str) -> Option<GateAnswer> {
        let command = gate.tool_input.get("command").and_then(|said| said.as_str())?;
        if gate.tool_name != "Bash" || manifest_id.is_empty() || !adapters::builds_in_place(command, &gate.cwd) {
            return None;
        }
        let served = self.served_named(Some(&ManifestId::carried(manifest_id))).ok()?;
        self.bay_on(served.manifest().id().as_str()).then(|| GateAnswer::deny(BAY_REFUSAL))
    }

    /// Start each repository's cars owed, on a task of its own.
    pub fn check_bay_started(self: &Arc<Self>) {
        for repository in self.check_bay().due() {
            let fleet = Arc::clone(self);
            tokio::spawn(async move {
                while let Some(car) = fleet.check_bay().next(&repository) {
                    fleet.bay_checked(&repository, &car).await;
                    fleet.bay_car_let_go(&repository, &car).await;
                }
            });
        }
    }

    /// One car: the commit pushed, each of the Manifest's `check_bay:` Commands run on it in the bay,
    /// and the Job told. A reading git cannot give is said on the console and ends the car.
    async fn bay_checked(self: &Arc<Self>, repository: &str, car: &Car) {
        let Some(served) = self.repositories().serving(repository) else { return };
        let id = served.manifest().id().clone();
        let commands = served.manifest().check_bay().to_vec();
        let said = |why: String| {
            self.said(Level::Warn, "the Check bay did not check a car", &id, [
                ("job", FieldValue::Str(car.job.clone())),
                ("why", FieldValue::Str(why)),
            ])
        };
        // Switched off, or the Job ended, while the car waited.
        if commands.is_empty() || !self.bay_on(repository) || !self.job_open(&car.job).await {
            return;
        }
        let (worktree, branch) = (car.worktree.clone(), car.branch.clone());
        let read = tokio::task::spawn_blocking(move || {
            adapters::territory::head_of(Path::new(&worktree), branch.as_deref().unwrap_or("HEAD"))
        })
        .await;
        let sha = match read {
            Ok(Ok(sha)) => sha,
            Ok(Err(why)) => return said(why.to_string()),
            Err(why) => return said(why.to_string()),
        };
        let _place = self.room_asking(Asking::BayChecked).place().await;
        let waited = car.heard.elapsed();
        let at = match bay_checked_out(PathBuf::from(served.root()), &sha).await {
            Ok(at) => at,
            Err(why) => return said(why),
        };
        // A walk build's budget, as a warm-up has: the bay's first car compiles the workspace whole.
        let minutes = self.machine_settings().now().get(config::settings::WALK_BUILD_MINUTES);
        let budget = Duration::from_secs(60 * u64::try_from(minutes).unwrap_or(0));
        let width = self.places_width();
        let mut env = vec![(checks_runner::HELD_ENV.to_string(), "1".to_string()), (JOB_ENV.to_string(), car.job.clone())];
        env.extend(checks_runner::build_cap(width));
        let mut errors: Vec<CompileError> = Vec::new();
        let mut unplaced = None;
        for command in &commands {
            let run = checks_runner::resolve_width(command.run(), width);
            let attempt =
                checks_runner::run_until(&run, &at, budget, Writing::Nowhere, &env, std::future::pending(), Priority::Low).await;
            if attempt.exit == Exit::Code(0) {
                continue;
            }
            let log = format!("{}{}", attempt.output.stdout, attempt.output.stderr);
            let found = adapters::check_blame::compile_errors(&log, &at, command.run());
            if found.is_empty() && unplaced.is_none() {
                unplaced = Some(Verdict::Failed { command: command.name().to_string(), tail: tail(&log).to_string() });
            }
            errors.extend(found);
        }
        let verdict = match (errors.is_empty(), unplaced) {
            (false, _) => Verdict::Errors(errors),
            (true, Some(failed)) => failed,
            (true, None) => Verdict::Passed,
        };
        let took = car.heard.elapsed();
        self.said(Level::Info, "the Check bay checked a car", &id, [
            ("job", FieldValue::Str(car.job.clone())),
            ("branch", FieldValue::Str(car.branch.clone().unwrap_or_default())),
            ("commit", FieldValue::Str(short(&sha))),
            ("passed", FieldValue::Bool(verdict == Verdict::Passed)),
            ("waited_ms", FieldValue::Int(i64::try_from(waited.as_millis()).unwrap_or(i64::MAX))),
            ("took_ms", FieldValue::Int(i64::try_from(took.as_millis()).unwrap_or(i64::MAX))),
        ]);
        let said = bay_said(&short(&sha), car.branch.as_deref(), took, &verdict);
        // A pass asks nothing of the Job; errors do.
        let _ = if verdict == Verdict::Passed {
            self.told_informing_by_fleet(&car.job, &said, ipc::Notice::CheckBay).await
        } else {
            self.told_by_fleet(&car.job, &said, ipc::Notice::CheckBay).await
        };
        if verdict == Verdict::Passed {
            self.train_boarded(&car.job, car.branch.as_deref(), &sha).await;
        }
    }

    /// Whether the Job is still open, so a verdict reaches someone.
    async fn job_open(&self, job: &str) -> bool {
        let store = self.store().lock().await;
        store.session(job).ok().flatten().is_some_and(|session| session.state != SessionState::Ended)
    }
}

/// The repository's Check bay worktree at `sha`.
async fn bay_checked_out(root: PathBuf, sha: &str) -> Result<PathBuf, String> {
    let sha = sha.to_string();
    tokio::task::spawn_blocking(move || adapters::gate_worktree::bay_checked_out(&root, &sha).map_err(|why| why.to_string()))
        .await
        .map_err(|why| why.to_string())?
}
