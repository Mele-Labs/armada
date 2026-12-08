//! The build Fleet runs on, read off the files `scripts/restart` leaves, and the
//! detached restart onto another.
//!
//! **The files are the record, because the Fleet that starts a restart is not the
//! Fleet that reads it back.** `Armada/restart-source` says which tree the
//! running build came from, `Armada/restart-commit` which commit, and
//! `Armada/restart-build.status` what `scripts/restart-build` is doing or why it
//! stopped. Nothing here is held in memory but the time of the last fetch.
//!
//! **The restart outlives Fleet.** `scripts/restart-build` is started with
//! [`Detached`], in a session of its own, and unmarked so the next Fleet's
//! orphan sweep does not end it: it stops this Fleet, installs the next and
//! reopens Bridge, all after the process that asked for it is gone.
//!
//! **Fleet never restarts the preview by itself.** The branches Jobs offer for it are
//! `preview_offering`'s; only the owner's press starts the restart.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use adapters::BuildMerges;
use api::Refusal;
use ipc::{
    BuildPosition, BuildSource, BuildStage, BuildSwitcher, ChangeFleetBuild, FleetBuildChanging, FleetBuildKept, FleetBuildReport,
    FleetBuildReverting, FleetBuildSnapshotting, FleetBuildSwapping, Instant as WireInstant, KeptBuildPrevious,
    HeldBranch, KeptBuildRunning, KeptSnapshot, LeftOutBranch, OriginBranch, PickFleetBuildJob, PickedJob, RestartAct, SnapshotState, WireError,
};
use store::HolderKind;

use crate::build_start;
use crate::daemon::Fleet;
use crate::kept_builds::{self, RevertStatus};
use crate::Detached;

/// No served repository can be restarted from, or the running build came from a tree this does not offer. A 409.
const NOT_OFFERED: &str = "fleet.build_not_offered";
/// A restart is already under way. A 409.
pub const RESTARTING: &str = "fleet.build_restarting";
/// `scripts/restart-build` would not start. A 500.
const NOT_STARTED: &str = "fleet.build_not_started";
/// There is no kept build to revert onto, or Fleet does not run from the kept builds. A 409.
const NOT_REVERTIBLE: &str = "fleet.build_not_revertible";
/// A revert is already under way. A 409.
const REVERTING: &str = "fleet.build_reverting";
/// `builds/previous/armada build revert` would not start. A 500.
const REVERT_NOT_STARTED: &str = "fleet.build_revert_not_started";

/// A snapshot is already being built. A 409.
const SNAPSHOTTING: &str = "fleet.build_snapshotting";
/// A pick named a Job that holds no branch, or named neither. A 409.
const NO_BRANCH: &str = "fleet.build_no_branch";
/// A swap onto the snapshot is already under way. A 409.
const SWAPPING: &str = "fleet.build_swapping";
/// No snapshot is kept to swap onto, or Fleet does not run from the kept builds. A 409.
const NOT_SWAPPABLE: &str = "fleet.build_not_swappable";
/// `builds/current/armada build swap` would not start. A 500.
const SWAP_NOT_STARTED: &str = "fleet.build_swap_not_started";
/// Keep could not be recorded. A 500.
const NOT_KEPT: &str = "fleet.build_not_kept";

/// The script that wraps `scripts/restart` and `scripts/preview --restart`.
const WRAPPER: &str = "scripts/restart-build";
/// Which tree the running build came from. Written by `scripts/restart --from`
/// and removed by a plain restart.
const SOURCE: &str = "restart-source";
/// The commit `scripts/restart` last installed from.
const COMMIT: &str = "restart-commit";
/// The branches `scripts/preview` left out of the preview, each with why.
const LEFT_OUT: &str = "preview-left-out";
/// The rounds of the preview that did not build, and the branches each named, as `scripts/preview` records them.
const BROKE: &str = "preview-broke";
/// The main commit a preview stands on and the branches merged into it, as `scripts/preview` records them.
const HELD: &str = "preview-held";
/// What the wrapper is doing, or why it stopped.
const STATUS: &str = "restart-build.status";
/// What `scripts/restart-build snapshot` is doing, or why it stopped.
const SNAPSHOT_STATUS: &str = "snapshot.status";
/// The preview tree's tail, as `scripts/restart` records it.
const PREVIEW_TREE: &str = ".armada/preview";

/// How often `origin main` is fetched. A read never waits for one.
const FETCH_EVERY: Duration = Duration::from_secs(10 * 60);
/// A fetch still running after this is stopped.
const FETCH_WITHIN: Duration = Duration::from_secs(60);
/// The whole of origin is larger than `main`, so its fetch, which follows main's, is given longer.
const FETCH_ORIGIN_WITHIN: Duration = Duration::from_secs(5 * 60);
/// The set the native rebuild collects its work on, which a Mac with no Job on it picks to try
/// that work: listed first whenever origin has it.
const ORIGIN_FIRST: &str = "native/refresh-set";
/// An origin branch with no commit in this long is not offered to a snapshot.
const ORIGIN_RECENT: Duration = Duration::from_secs(14 * 24 * 60 * 60);
/// Refs on origin that hold no one's work: the merge queue's, beads' sync ref, and the preview
/// each Mac pushes for another to build.
const PLUMBING: [&str; 3] = ["gh-readonly-queue/", "__dolt_remote_info__", "preview/"];

/// Whether the whole of origin waits for a quieter machine: **the gate's own load limit, in its window**, so a fetch
/// and a Check never wait on different rules, and never where that limit is off. Memory pressure holds Checks and
/// not a fetch, and a load that was not read holds nothing, as at the gate.
pub fn origin_fetch_waits(gate: &checks_runner::GateLimits, reading: &checks_runner::Reading) -> bool {
    let load_only = checks_runner::GateLimits { pressure_level: 0, ..*gate };
    load_only.short(reading).is_some()
}

/// Whether `branch` on origin is plumbing, which a snapshot is never offered.
pub fn plumbing(branch: &str) -> bool {
    PLUMBING.iter().any(|prefix| branch.starts_with(prefix))
}
/// A `running` status older than this is a wrapper that died, not one working.
pub const RUNNING_FOR_AT_MOST: Duration = Duration::from_secs(20 * 60);

/// Why a Fleet has no build to offer.
#[derive(Debug, PartialEq, Eq)]
pub enum NotOffered {
    /// No served repository holds `scripts/restart-build`.
    NoWrapper,
    /// `restart-source` names a tree other than the preview.
    OtherTree(String),
}

/// Why a restart was not started.
#[derive(Debug, PartialEq, Eq)]
pub enum NotChanged {
    NotOffered(NotOffered),
    /// One is under way.
    Restarting(BuildSource),
    /// The wrapper would not start.
    NotStarted(String),
}

/// Why a revert was not started.
#[derive(Debug, PartialEq, Eq)]
pub enum NotReverted {
    /// No previous build is kept, or launchd's Fleet is not on `builds/current`: the reason in a line.
    NotRevertible(String),
    /// A restart is under way.
    Restarting(BuildSource),
    /// A revert is under way.
    Reverting,
    /// The undo would not start.
    NotStarted(String),
}

/// Why a snapshot was not started.
#[derive(Debug, PartialEq, Eq)]
pub enum NotSnapshotted {
    NotOffered(NotOffered),
    /// A restart is under way.
    Restarting(BuildSource),
    /// A snapshot is being built.
    Snapshotting,
    /// The wrapper would not start.
    NotStarted(String),
}

/// Why a swap was not started.
#[derive(Debug, PartialEq, Eq)]
pub enum NotSwapped {
    /// A restart is under way.
    Restarting(BuildSource),
    /// A revert is under way.
    Reverting,
    /// A swap is under way.
    Swapping,
    /// No snapshot is kept to swap onto, or launchd's Fleet is not on `builds/current`: the reason in a line.
    NotSwappable(String),
    /// The swap would not start.
    NotStarted(String),
}

/// What the status file says.
#[derive(Debug, PartialEq, Eq)]
pub enum Status {
    Running(BuildSource, Option<BuildStage>),
    /// Stopped, having failed with the build at `commit`.
    Failed { commit: String, message: String },
}

#[derive(Default)]
struct Fetched {
    at: Option<Instant>,
}

/// What Fleet holds of its build: when it last fetched.
#[derive(Clone, Default)]
pub struct Building {
    fetched: Arc<Mutex<Fetched>>,
    /// The Refresh of both Macs this Mac pressed, and the ones other Macs told it of: [`crate::refresh_claim`].
    pub refresh: crate::refresh_claim::Claims,
}

/// The first served root that holds the wrapper: the checkout a restart runs from.
pub fn checkout_of<'a>(roots: impl IntoIterator<Item = &'a str>) -> Option<PathBuf> {
    roots
        .into_iter()
        .map(PathBuf::from)
        .find(|root| root.join(WRAPPER).is_file())
}

pub fn source_in(support: &Path) -> Result<BuildSource, NotOffered> {
    let recorded = std::fs::read_to_string(support.join(SOURCE)).unwrap_or_default();
    let tree = recorded.trim();
    if tree.is_empty() {
        Ok(BuildSource::Main)
    } else if [PREVIEW_TREE, "/.armada/preview-classic", "/.armada/preview-fleet", "/.armada/preview-pocket"]
        .into_iter().any(|suffix| tree.trim_end_matches('/').ends_with(suffix))
    {
        Ok(BuildSource::Preview)
    } else {
        Err(NotOffered::OtherTree(tree.to_string()))
    }
}

/// The recorded commit, if it is a full object name.
pub fn commit_in(support: &Path) -> Option<String> {
    let recorded = std::fs::read_to_string(support.join(COMMIT)).ok()?;
    let commit = recorded.trim();
    (commit.len() == 40 && commit.bytes().all(|b| b.is_ascii_hexdigit())).then(|| commit.to_string())
}

/// A branch `scripts/preview` left out of the build: where its tip stood then, and why.
#[derive(Debug, PartialEq, Eq)]
pub struct LeftOut {
    pub tip: String,
    pub why: String,
}

/// The branches `scripts/preview` left out of the build at `commit`: its first line, then
/// `branch<TAB>tip<TAB>why` lines. **Empty** where the file is missing or was written for another build.
pub fn left_out_in(support: &Path, commit: &str) -> BTreeMap<String, LeftOut> {
    let Ok(recorded) = std::fs::read_to_string(support.join(LEFT_OUT)) else {
        return BTreeMap::new();
    };
    let mut lines = recorded.lines();
    if lines.next().map(str::trim) != Some(commit) {
        return BTreeMap::new();
    }
    lines
        .filter_map(|line| {
            let mut fields = line.splitn(3, '\t').map(str::trim);
            let (branch, tip, why) = (fields.next()?, fields.next()?, fields.next()?);
            (!branch.is_empty() && !tip.is_empty() && !why.is_empty())
                .then(|| (branch.to_string(), LeftOut { tip: tip.to_string(), why: why.to_string() }))
        })
        .collect()
}

/// One preview round that did not build: the commit, the compiler's first error, and the branches it names.
#[derive(Debug, PartialEq, Eq)]
pub struct Broke {
    pub commit: String,
    pub error: String,
    /// Each branch, where its tip stood, and what `scripts/preview` found of it.
    pub branches: Vec<(String, String, String)>,
}

/// The rounds `scripts/preview` recorded as not building: blocks split by a blank line, each the failed
/// commit, the first error, then `branch<TAB>tip<TAB>what` lines. A line that does not parse is skipped, and
/// so is a block that names no commit or error. **Empty** where the file is missing.
pub fn broke_in(support: &Path) -> Vec<Broke> {
    let Ok(recorded) = std::fs::read_to_string(support.join(BROKE)) else {
        return Vec::new();
    };
    let mut rounds = Vec::new();
    let mut block: Vec<&str> = Vec::new();
    for line in recorded.lines().map(|line| line.trim_end_matches('\r')).chain([""]) {
        if !line.trim().is_empty() {
            block.push(line);
            continue;
        }
        if let [commit, error, rest @ ..] = block.as_slice() {
            let commit = commit.trim();
            let branches = rest
                .iter()
                .filter_map(|line| {
                    let mut fields = line.splitn(3, '\t').map(str::trim);
                    let (branch, tip, what) = (fields.next()?, fields.next()?, fields.next()?);
                    (!branch.is_empty() && !tip.is_empty() && !what.is_empty())
                        .then(|| (branch.to_string(), tip.to_string(), what.to_string()))
                })
                .collect();
            if commit.len() == 40 && commit.bytes().all(|b| b.is_ascii_hexdigit()) && !error.trim().is_empty() {
                rounds.push(Broke { commit: commit.to_string(), error: error.trim().to_string(), branches });
            }
        }
        block.clear();
    }
    rounds
}

/// What a preview holds: the main commit under it and the branches merged into it.
#[derive(Debug, PartialEq, Eq)]
pub struct Held {
    pub main_commit: String,
    pub branches: Vec<String>,
    /// Where each branch stood when it was merged.
    pub tips: BTreeMap<String, String>,
}

/// What `scripts/preview` recorded the build at `commit` holds: its first line, then the main commit,
/// then `branch<TAB>tip` lines. **`None`** where the file is missing or was written for another build.
pub fn held_in(support: &Path, commit: &str) -> Option<Held> {
    let recorded = std::fs::read_to_string(support.join(HELD)).ok()?;
    let mut lines = recorded.lines();
    if lines.next().map(str::trim) != Some(commit) {
        return None;
    }
    let main_commit = lines.next()?.trim().to_string();
    let held: Vec<(String, String)> = lines
        .filter_map(|line| {
            let mut fields = line.split('\t').map(str::trim);
            Some((fields.next()?.to_string(), fields.next().unwrap_or_default().to_string()))
        })
        .filter(|(branch, _)| !branch.is_empty())
        .collect();
    let branches = held.iter().map(|(branch, _)| branch.clone()).collect();
    let tips = held.into_iter().filter(|(_, tip)| !tip.is_empty()).collect();
    (!main_commit.is_empty()).then_some(Held { main_commit, branches, tips })
}

/// What a preview holds, the commit's own merges first: the branches and tips `walk` found in it, and the
/// main commit the file recorded for this build, else the one under the merges. **The file alone** where
/// the walk found none.
pub fn held_by_merges(file: Option<Held>, walk: Option<BuildMerges>) -> Option<Held> {
    let Some(walk) = walk else {
        return file;
    };
    let mut branches: Vec<String> = Vec::new();
    let mut tips = BTreeMap::new();
    for (branch, tip) in walk.merges {
        if !branches.contains(&branch) {
            branches.push(branch.clone());
        }
        tips.insert(branch, tip);
    }
    let main_commit = file.map_or(walk.main_commit, |held| held.main_commit);
    Some(Held { main_commit, branches, tips })
}

/// When the restart wrote `restart-commit`, in milliseconds since the epoch: when the build began.
pub fn commit_written_in(support: &Path) -> Option<i64> {
    let written = std::fs::metadata(support.join(COMMIT)).ok()?.modified().ok()?;
    i64::try_from(written.duration_since(SystemTime::UNIX_EPOCH).ok()?.as_millis()).ok()
}

fn build_named(word: &str) -> Option<BuildSource> {
    match word.trim() {
        "main" => Some(BuildSource::Main),
        "preview" => Some(BuildSource::Preview),
        _ => None,
    }
}

fn stage_named(word: &str) -> Option<BuildStage> {
    match word.trim() {
        "merging" => Some(BuildStage::Merging),
        "fetching_main" => Some(BuildStage::FetchingMain),
        "building_fleet" => Some(BuildStage::BuildingFleet),
        "building_bridge" => Some(BuildStage::BuildingBridge),
        "restarting_fleet" => Some(BuildStage::RestartingFleet),
        "reopening_bridge" => Some(BuildStage::ReopeningBridge),
        "retrying" => Some(BuildStage::Retrying),
        _ => None,
    }
}

pub fn status_in(support: &Path, now: SystemTime) -> Option<Status> {
    let path = support.join(STATUS);
    let text = std::fs::read_to_string(&path).ok()?;
    let mut lines = text.lines();
    match lines.next()?.trim() {
        "running" => {
            let build = build_named(lines.next()?)?;
            let written = std::fs::metadata(&path).ok()?.modified().ok()?;
            let age = now.duration_since(written).unwrap_or_default();
            // A third line is the stage; a file without one, or with one this does not know, has none.
            let stage = lines.next().and_then(stage_named);
            (age <= RUNNING_FOR_AT_MOST).then_some(Status::Running(build, stage))
        }
        "failed" => {
            let _build = lines.next()?;
            let commit = lines.next()?.trim().to_string();
            let message = lines.next()?.trim().to_string();
            (!message.is_empty()).then_some(Status::Failed { commit, message })
        }
        _ => None,
    }
}

/// What the snapshot's status file says.
#[derive(Debug, PartialEq, Eq)]
enum SnapshotStatus {
    Running(Option<BuildStage>),
    /// Stopped, in one line of plain facts.
    Failed(String),
}

/// `snapshot.status`: `running`, the build word and the stage, for as long as it is young enough to
/// be working, or `failed`, the build, the commit and the message.
fn snapshot_status_in(support: &Path, now: SystemTime) -> Option<SnapshotStatus> {
    let path = support.join(SNAPSHOT_STATUS);
    let text = std::fs::read_to_string(&path).ok()?;
    let mut lines = text.lines();
    match lines.next()?.trim() {
        "running" => {
            let _build = lines.next();
            let stage = lines.next().and_then(stage_named);
            let written = std::fs::metadata(&path).ok()?.modified().ok()?;
            let age = now.duration_since(written).unwrap_or_default();
            (age <= RUNNING_FOR_AT_MOST).then_some(SnapshotStatus::Running(stage))
        }
        "failed" => {
            let _build = lines.next()?;
            let _commit = lines.next()?;
            let message = lines.next()?.trim().to_string();
            (!message.is_empty()).then_some(SnapshotStatus::Failed(message))
        }
        _ => None,
    }
}

/// Whether `scripts/restart-build` is working now, so the commit on file is not yet the build.
pub fn restarting_in(support: &Path, now: SystemTime) -> bool {
    matches!(status_in(support, now), Some(Status::Running(..)))
}

pub fn build_word(build: BuildSource) -> &'static str {
    match build {
        BuildSource::Main => "main",
        BuildSource::Preview => "preview",
    }
}

/// What the build switcher draws, off the running build, where it stands against main and the restart
/// under way. A port of `FleetBuildSection` in `FleetBuild.tsx`: the act follows the build being
/// restarted onto (`working ?? on`), and with nothing restarting on an aligned main there is nothing
/// to restart onto.
pub fn switcher_of(on: BuildSource, position: Option<BuildPosition>, restarting: Option<BuildSource>) -> BuildSwitcher {
    let aligned = position.is_some_and(|one| one.ahead == 0 && one.behind == 0);
    let restart = match restarting.unwrap_or(on) {
        BuildSource::Preview => RestartAct::RefreshPreview,
        BuildSource::Main => RestartAct::UpdateToMain,
    };
    BuildSwitcher { aligned, idle_on_main: restarting.is_none() && on == BuildSource::Main && aligned, restart }
}

impl Fetched {
    /// Whether `origin main` is due, and if it is, now counted as started.
    fn take_if_due(&mut self, now: Instant) -> bool {
        let due = self.at.is_none_or(|last| now.duration_since(last) >= FETCH_EVERY);
        if due {
            self.at = Some(now);
        }
        due
    }
}

impl Building {
    /// The build as the files and the repository say it is. **Never waits on the
    /// network**: a fetch that is due runs in the background, and this answers
    /// with the refs as they stand.
    pub async fn report(
        &self,
        checkout: Option<&Path>,
        support: &Path,
        now: SystemTime,
        gate: checks_runner::GateLimits,
    ) -> Result<FleetBuildReport, NotOffered> {
        let Some(checkout) = checkout else {
            return Err(NotOffered::NoWrapper);
        };
        let on = source_in(support)?;
        let commit = commit_in(support);
        let root = checkout.to_string_lossy().into_owned();
        // A restart or a snapshot under way is a build, which the whole of origin is not fetched beside.
        let building = matches!(status_in(support, now), Some(Status::Running(..)))
            || matches!(snapshot_status_in(support, now), Some(SnapshotStatus::Running(_)));
        if self.fetched.lock().unwrap_or_else(PoisonError::into_inner).take_if_due(Instant::now()) {
            let root = root.clone();
            drop(tokio::task::spawn_blocking(move || {
                // A fetch that fails leaves the counts as they were.
                let _ = adapters::fetch_main(&root, FETCH_WITHIN);
                // Then every branch, so one no Job here holds can be picked for a snapshot. Skipped until the
                // next fetch is due where a build runs or the machine is over the gate's load limit.
                if !building && !origin_fetch_waits(&gate, &checks_runner::machine_reading()) {
                    let _ = adapters::fetch_origin(&root, FETCH_ORIGIN_WITHIN);
                }
            }));
        }
        let since = now.duration_since(UNIX_EPOCH).unwrap_or_default().saturating_sub(ORIGIN_RECENT).as_secs();
        let origin = {
            let root = root.clone();
            tokio::task::spawn_blocking(move || adapters::origin_branches(&root, since)).await.unwrap_or_default()
        };
        let position = match commit.clone() {
            None => None,
            Some(commit) => {
                let root = root.clone();
                tokio::task::spawn_blocking(move || adapters::position_against_main(&root, &commit))
                    .await
                    .ok()
                    .flatten()
                    .map(|(ahead, behind)| BuildPosition { ahead, behind })
            }
        };
        let (restarting, stage, mut failed) = match status_in(support, now) {
            Some(Status::Running(build, stage)) => (Some(build), stage, None),
            // A failure belongs to the build it failed on; once that has moved, it is history.
            Some(Status::Failed { commit: at, message })
                if (!at.is_empty()).then_some(at.as_str()) == commit.as_deref() =>
            {
                (None, None, Some(message))
            }
            _ => (None, None, None),
        };
        let left_out = match (on, commit.as_deref()) {
            (BuildSource::Preview, Some(commit)) => {
                let left = left_out_in(support, commit);
                let branches: Vec<String> = left.keys().cloned().collect();
                // Local refs only, so the report never waits on a fetch. A branch git cannot find has not moved.
                let tips: Vec<Option<String>> = tokio::task::spawn_blocking(move || {
                    branches.iter().map(|branch| adapters::branch_tip(&root, branch)).collect()
                })
                .await
                .unwrap_or_default();
                left.into_iter()
                    .zip(tips.into_iter().chain(std::iter::repeat(None)))
                    .map(|((branch, left), tip)| {
                        let moved = tip.is_some_and(|tip| tip != left.tip);
                        LeftOutBranch { branch, why: left.why, moved }
                    })
                    .collect()
            }
            _ => Vec::new(),
        };
        let revert = kept_builds::revert_status_in(support, now);
        // A restart's failure is the one the panel already follows; a revert's shows where it has none.
        if failed.is_none() {
            if let Some(RevertStatus::Failed(line)) = &revert {
                failed = Some(line.clone());
            }
        }
        let swap = kept_builds::swap_status_in(support, now);
        if failed.is_none() {
            if let Some(RevertStatus::Failed(line)) = &swap {
                failed = Some(line.clone());
            }
        }
        let label = kept_builds::fleet_label();
        let snapshot = match snapshot_status_in(support, now) {
            Some(SnapshotStatus::Running(stage)) => Some(KeptSnapshot {
                state: SnapshotState::Building,
                stage,
                built_at: None,
                commit: None,
                jobs: Vec::new(),
                bridge_reopens: false,
                failed: None,
            }),
            Some(SnapshotStatus::Failed(message)) => Some(KeptSnapshot {
                state: SnapshotState::Failed,
                stage: None,
                built_at: None,
                commit: None,
                jobs: Vec::new(),
                bridge_reopens: false,
                failed: Some(message),
            }),
            None => kept_builds::swappable(support, &label).ok().map(|(from, to)| {
                let undo = kept_builds::undoing(&from, &to);
                KeptSnapshot {
                    state: SnapshotState::Ready,
                    stage: None,
                    built_at: Some(WireInstant::carried(to.built_at)),
                    commit: Some(to.commit),
                    // **Branches here**, as `previous`'s are; `Fleet::fleet_build` names them.
                    jobs: to.jobs,
                    bridge_reopens: undo.bridge_reopens,
                    failed: None,
                }
            }),
        };
        let picked: Vec<PickedJob> =
            kept_builds::picked_in(support).into_iter().map(|branch| PickedJob { branch, title: None }).collect();
        let mut origin: Vec<OriginBranch> = origin
            .into_iter()
            .filter(|(branch, _)| !plumbing(branch) && picked.iter().all(|one| one.branch != *branch))
            .map(|(branch, at)| OriginBranch { branch, committed_at: WireInstant::carried(at), title: None })
            .collect();
        origin.sort_by_key(|one| one.branch != ORIGIN_FIRST);
        // Off the recorded tip, so a branch deleted once it landed still reads landed.
        let holds = {
            let held = kept_builds::held_in(support);
            let root = checkout.to_string_lossy().into_owned();
            tokio::task::spawn_blocking(move || {
                held.into_iter()
                    .map(|(branch, tip)| {
                        let landed = tip.or_else(|| adapters::branch_tip(&root, &branch)).is_some_and(|tip| adapters::on_main(&root, &tip));
                        HeldBranch { branch, title: None, landed }
                    })
                    .collect()
            })
            .await
            .unwrap_or_default()
        };
        let running = kept_builds::kept_at(&support.join(kept_builds::BUILDS), kept_builds::CURRENT).map(|kept| KeptBuildRunning {
            built_at: WireInstant::carried(kept.built_at),
            commit: kept.commit,
        });
        // **Branches here**; `Fleet::fleet_build` names them by the Job that holds each.
        let previous = kept_builds::revertible(support, &label).ok().map(|(from, to)| {
            let undo = kept_builds::undoing(&from, &to);
            KeptBuildPrevious {
                built_at: WireInstant::carried(undo.built_at),
                commit: undo.commit,
                bridge_reopens: undo.bridge_reopens,
                takes_out: undo.takes_out,
                brings_back: undo.brings_back,
            }
        });
        let switcher = Some(switcher_of(on, position, restarting));
        let blocked = {
            let root = checkout.to_string_lossy().into_owned();
            tokio::task::spawn_blocking(move || build_start::blocked_in(&root)).await.ok().flatten()
        };
        Ok(FleetBuildReport {
            on,
            commit,
            position,
            restarting,
            stage,
            failed,
            left_out,
            running,
            previous,
            carried: Vec::new(),
            reverting: matches!(revert, Some(RevertStatus::Running)),
            picked,
            snapshot,
            trying: kept_builds::trying_in(support),
            swapping: matches!(swap, Some(RevertStatus::Running)),
            switcher,
            origin,
            holds,
            blocked,
            refresh: self.refresh_shown(support, now),
        })
    }

    /// Start the undo, `builds/previous/armada build revert`, detached and answer. **Run by the build
    /// reverted to**, so a broken build never has to run its own undo; **the status is written first**,
    /// as `change` writes its own.
    pub fn revert(&self, support: &Path, label: &str, now: SystemTime) -> Result<FleetBuildReverting, NotReverted> {
        if self.refresh_held(now) {
            return Err(NotReverted::Restarting(BuildSource::Preview));
        }
        if let Some(Status::Running(build, _)) = status_in(support, now) {
            return Err(NotReverted::Restarting(build));
        }
        if kept_builds::revert_status_in(support, now) == Some(RevertStatus::Running) {
            return Err(NotReverted::Reverting);
        }
        let (_, to) = kept_builds::revertible(support, label).map_err(NotReverted::NotRevertible)?;
        kept_builds::revert_begun(support).map_err(|why| NotReverted::NotStarted(why.to_string()))?;
        let undo = support.join(kept_builds::BUILDS).join(kept_builds::PREVIOUS).join("armada");
        let started = Detached::program(undo)
            .arg("build")
            .arg("revert")
            .in_directory(support)
            .outliving_fleet()
            .ignoring_output();
        if let Err(why) = started.spawn() {
            let _ = std::fs::remove_file(support.join(kept_builds::STATUS));
            return Err(NotReverted::NotStarted(why.to_string()));
        }
        Ok(FleetBuildReverting { commit: to.commit })
    }

    /// Pick `branch` for the next snapshot, or take it out, and start `scripts/restart-build snapshot`
    /// detached. **Offered on `main` too**, so the tree the running build came from is not asked; the
    /// status is written first and the old `snapshot` is removed, so a read between the answer and
    /// the wrapper's first line says one is being built and offers no stale one.
    pub fn snapshot(
        &self,
        checkout: Option<&Path>,
        support: &Path,
        branch: &str,
        picked: bool,
        now: SystemTime,
    ) -> Result<FleetBuildSnapshotting, NotSnapshotted> {
        let Some(checkout) = checkout else {
            return Err(NotSnapshotted::NotOffered(NotOffered::NoWrapper));
        };
        if let Some(Status::Running(build, _)) = status_in(support, now) {
            return Err(NotSnapshotted::Restarting(build));
        }
        if matches!(snapshot_status_in(support, now), Some(SnapshotStatus::Running(_))) {
            return Err(NotSnapshotted::Snapshotting);
        }
        let branches = kept_builds::picked_changed(support, branch, picked).map_err(|why| NotSnapshotted::NotStarted(why.to_string()))?;
        let status = support.join(SNAPSHOT_STATUS);
        std::fs::write(&status, "running\nsnapshot\n").map_err(|why| NotSnapshotted::NotStarted(why.to_string()))?;
        let _ = std::fs::remove_file(support.join(kept_builds::SNAPSHOT));
        let started = Detached::program(checkout.join(WRAPPER))
            .arg("snapshot")
            .in_directory(checkout)
            .outliving_fleet()
            .ignoring_output();
        if let Err(why) = started.spawn() {
            let _ = std::fs::remove_file(&status);
            return Err(NotSnapshotted::NotStarted(why.to_string()));
        }
        Ok(FleetBuildSnapshotting { picked: branches })
    }

    /// Start the train's build, `scripts/restart-build train`, detached at utility priority: the offered branches
    /// kept as the snapshot, swapping nothing. Refused as [`Building::snapshot`] is, and while a swap is under way,
    /// since a swap moves onto the snapshot this replaces.
    pub fn train(&self, checkout: Option<&Path>, support: &Path, now: SystemTime) -> Result<(), NotSnapshotted> {
        let Some(checkout) = checkout else {
            return Err(NotSnapshotted::NotOffered(NotOffered::NoWrapper));
        };
        if let Some(Status::Running(build, _)) = status_in(support, now) {
            return Err(NotSnapshotted::Restarting(build));
        }
        if matches!(snapshot_status_in(support, now), Some(SnapshotStatus::Running(_)))
            || kept_builds::swap_status_in(support, now) == Some(RevertStatus::Running)
        {
            return Err(NotSnapshotted::Snapshotting);
        }
        let status = support.join(SNAPSHOT_STATUS);
        std::fs::write(&status, "running\ntrain\n").map_err(|why| NotSnapshotted::NotStarted(why.to_string()))?;
        let _ = std::fs::remove_file(support.join(kept_builds::SNAPSHOT));
        let (program, args) = checks_runner::Priority::Low.command(
            checkout.join(WRAPPER).to_string_lossy().into_owned(),
            vec!["train".to_string()],
            checkout,
        );
        let started = Detached::program(program).args(args).in_directory(checkout).outliving_fleet().ignoring_output();
        if let Err(why) = started.spawn() {
            let _ = std::fs::remove_file(&status);
            return Err(NotSnapshotted::NotStarted(why.to_string()));
        }
        Ok(())
    }

    /// Start the swap onto the snapshot, `builds/current/armada build swap`, detached and answer.
    /// **Run by the build running now**, since it settles the swap and swaps back from a Fleet that
    /// does not answer; the status is written first, as `revert` writes its own.
    pub fn swap(&self, support: &Path, label: &str, now: SystemTime) -> Result<FleetBuildSwapping, NotSwapped> {
        if self.refresh_held(now) {
            return Err(NotSwapped::Restarting(BuildSource::Preview));
        }
        if let Some(Status::Running(build, _)) = status_in(support, now) {
            return Err(NotSwapped::Restarting(build));
        }
        if kept_builds::revert_status_in(support, now) == Some(RevertStatus::Running) {
            return Err(NotSwapped::Reverting);
        }
        if kept_builds::swap_status_in(support, now) == Some(RevertStatus::Running) {
            return Err(NotSwapped::Swapping);
        }
        let (_, to) = kept_builds::swappable(support, label).map_err(NotSwapped::NotSwappable)?;
        kept_builds::swap_begun(support).map_err(|why| NotSwapped::NotStarted(why.to_string()))?;
        let swap = support.join(kept_builds::BUILDS).join(kept_builds::CURRENT).join("armada");
        let started = Detached::program(swap)
            .arg("build")
            .arg("swap")
            .in_directory(support)
            .outliving_fleet()
            .ignoring_output();
        if let Err(why) = started.spawn() {
            let _ = std::fs::remove_file(support.join(kept_builds::SWAP_STATUS));
            return Err(NotSwapped::NotStarted(why.to_string()));
        }
        Ok(FleetBuildSwapping { commit: to.commit })
    }

    /// Start the wrapper detached and answer. **The status is written first**,
    /// so a read between the answer and the wrapper's first line already says a
    /// restart is under way. `extra` follows the wrapper's own arguments: the preview's
    /// `--push-as`, `--tell` and `--at`, which [`crate::mac_update`] sends. `asked.clear`
    /// moves the files blocking `main` aside and fast-forwards it first; a failure there starts
    /// nothing. The wrapper is watched until it exits: [`build_start::watch`].
    pub async fn change(
        &self,
        checkout: Option<&Path>,
        support: &Path,
        asked: &ChangeFleetBuild,
        extra: &[String],
        now: SystemTime,
    ) -> Result<FleetBuildChanging, NotChanged> {
        let Some(checkout) = checkout else {
            return Err(NotChanged::NotOffered(NotOffered::NoWrapper));
        };
        source_in(support).map_err(NotChanged::NotOffered)?;
        if let Some(Status::Running(build, _)) = status_in(support, now) {
            return Err(NotChanged::Restarting(build));
        }
        if let Some(how) = asked.clear {
            let root = checkout.to_path_buf();
            tokio::task::spawn_blocking(move || build_start::cleared(&root, how, now))
                .await
                .map_err(|why| NotChanged::NotStarted(why.to_string()))?
                .map_err(NotChanged::NotStarted)?;
        }
        let status = support.join(STATUS);
        std::fs::create_dir_all(support).map_err(|why| NotChanged::NotStarted(why.to_string()))?;
        let log = std::fs::File::create(support.join(build_start::START_LOG)).map_err(|why| NotChanged::NotStarted(why.to_string()))?;
        let mark = format!("running\n{}\n", build_word(asked.build));
        std::fs::write(&status, &mark).map_err(|why| NotChanged::NotStarted(why.to_string()))?;
        let wrapper_path = if asked.app.is_some() {
            std::fs::read_to_string(support.join(SOURCE)).ok()
                .map(|source| Path::new(source.trim()).join(WRAPPER))
                .filter(|wrapper| wrapper.is_file())
                .unwrap_or_else(|| checkout.join(WRAPPER))
        } else {
            checkout.join(WRAPPER)
        };
        let mut wrapper = Detached::program(wrapper_path)
            .arg(build_word(asked.build))
            .in_directory(checkout)
            .outliving_fleet()
            .writing_output_to(&log)
            .map_err(|why| NotChanged::NotStarted(why.to_string()))?;
        if asked.adopt {
            wrapper = wrapper.arg("--adopt");
        }
        for one in extra {
            wrapper = wrapper.arg(one);
        }
        match wrapper.spawn() {
            Ok(child) => build_start::watch(child, support.to_path_buf(), status, mark, build_word(asked.build)),
            Err(why) => {
                let _ = std::fs::remove_file(&status);
                return Err(NotChanged::NotStarted(why.to_string()));
            }
        }
        Ok(FleetBuildChanging { build: asked.build })
    }
}

impl Fleet {
    pub fn build_checkout(&self) -> Option<PathBuf> {
        let roots = self.ledger_roots();
        checkout_of(roots.iter().map(|(_, root)| root.as_str()))
    }

    /// `get_fleet_build`. **Names the Jobs a revert moves** and lists the Jobs a restart would carry,
    /// which the files cannot: both are read off the store and the host.
    pub async fn fleet_build(&self) -> Result<FleetBuildReport, Refusal> {
        let support = crate::runtime::support_dir(&self.host().home);
        let checkout = self.build_checkout();
        self.refresh_forget_rebuilt().await;
        let mut report = self
            .building()
            .report(checkout.as_deref(), &support, SystemTime::now(), crate::limits::gate_limits(&self.machine_settings().now()))
            .await
            .map_err(|why| self.build_refusal(why))?;
        let titles = self.titles_of_held(checkout.as_deref()).await;
        let named = |branches: &mut Vec<String>| {
            for one in branches.iter_mut() {
                if let Some(title) = titles.get(one.as_str()) {
                    *one = title.clone();
                }
            }
        };
        for one in report.picked.iter_mut() {
            one.title = titles.get(one.branch.as_str()).cloned();
        }
        if let Some(snapshot) = report.snapshot.as_mut() {
            named(&mut snapshot.jobs);
        }
        named(&mut report.trying);
        // A branch a Job here holds is picked from its Job; the origin list is for the rest.
        report.origin.retain(|one| !titles.contains_key(one.branch.as_str()));
        if let Some(previous) = report.previous.as_mut() {
            named(&mut previous.takes_out);
            named(&mut previous.brings_back);
        }
        let asked: Vec<&str> = report.holds.iter().map(|one| one.branch.as_str()).chain(report.origin.iter().map(|one| one.branch.as_str())).collect();
        let last = self.titles_of_last(checkout.as_deref(), &asked).await;
        let title_of = |branch: &str| titles.get(branch).or_else(|| last.get(branch)).cloned();
        for one in report.holds.iter_mut() {
            one.title = title_of(&one.branch);
        }
        for one in report.origin.iter_mut() {
            one.title = title_of(&one.branch);
        }
        report.carried = self.carried_titles().await;
        Ok(report)
    }

    /// The title of the Job that held each of `branches` last, ended Jobs included, off the ledger's
    /// `branch` rows, which outlive the Job: one standing first, else the latest settled. A branch no
    /// Job here ever held is not here.
    pub async fn titles_of_last(&self, checkout: Option<&Path>, branches: &[&str]) -> BTreeMap<String, String> {
        let Some(root) = checkout.map(|one| one.to_string_lossy().into_owned()) else {
            return BTreeMap::new();
        };
        let Some(served) = self.repositories().served().into_iter().find(|one| one.root() == root) else {
            return BTreeMap::new();
        };
        let manifest = served.manifest().id().as_str();
        let store = self.store().lock().await;
        let mut titles = BTreeMap::new();
        for branch in branches {
            let rows = store.attachments_at("branch", branch, Some(manifest)).unwrap_or_default();
            let Some(row) = rows.into_iter().find(|row| row.holder.kind == HolderKind::Session) else {
                continue;
            };
            let title = store.session(&row.holder.id).ok().flatten().and_then(|one| one.title).unwrap_or(row.holder.id);
            titles.insert(branch.to_string(), title);
        }
        titles
    }

    /// The title of the live Job that holds each branch of the repository `checkout` is in. **A Job
    /// without a title is its id**; a branch no Job holds is not here.
    async fn titles_of_held(&self, checkout: Option<&Path>) -> BTreeMap<String, String> {
        self.holders_of_held(checkout).await.into_iter().map(|(branch, (_, title))| (branch, title)).collect()
    }

    /// The live Job that holds each branch of the repository `checkout` is in, as its id and title.
    /// **The first to hold a branch is the one named.**
    async fn holders_of_held(&self, checkout: Option<&Path>) -> BTreeMap<String, (String, String)> {
        let Some(root) = checkout.map(|one| one.to_string_lossy().into_owned()) else {
            return BTreeMap::new();
        };
        let Some(served) = self.repositories().served().into_iter().find(|one| one.root() == root) else {
            return BTreeMap::new();
        };
        let store = self.store().lock().await;
        let mut holders = BTreeMap::new();
        for (session, branches) in crate::build_notices::branches_held(&store, &served) {
            let title = store.session(&session).ok().flatten().and_then(|one| one.title).unwrap_or_else(|| session.clone());
            for branch in branches {
                holders.entry(branch).or_insert_with(|| (session.clone(), title.clone()));
            }
        }
        holders
    }

    /// The titles of the hosted Jobs with a turn under way, sorted. **The narrowest reading of "at
    /// work"**: `SessionTurn::Working`, which is a turn the agent is taking. A live process between
    /// turns, a subagent or a background task after the turn has ended is not counted.
    async fn carried_titles(&self) -> Vec<String> {
        let working: Vec<String> = self
            .hosts()
            .all()
            .into_iter()
            .filter(|(_, runtime)| matches!(runtime.state().turn, ipc::SessionTurn::Working { .. }))
            .map(|(id, _)| id)
            .collect();
        let store = self.store().lock().await;
        let mut titles: Vec<String> = working
            .into_iter()
            .map(|id| store.session(&id).ok().flatten().and_then(|one| one.title).unwrap_or(id))
            .collect();
        titles.sort();
        titles
    }

    /// `revert_fleet_build`.
    pub fn revert_fleet_build_now(&self) -> Result<FleetBuildReverting, Refusal> {
        let support = crate::runtime::support_dir(&self.host().home);
        self.building()
            .revert(&support, &kept_builds::fleet_label(), SystemTime::now())
            .map_err(|why| match why {
                NotReverted::NotRevertible(said) => Refusal::IllegalMove(WireError::raised(NOT_REVERTIBLE, said, self.run_id())),
                NotReverted::Restarting(build) => Refusal::IllegalMove(WireError::raised(
                    RESTARTING,
                    format!("restarting onto {}", build_word(build)),
                    self.run_id(),
                )),
                NotReverted::Reverting => {
                    Refusal::IllegalMove(WireError::raised(REVERTING, "a revert is under way", self.run_id()))
                }
                NotReverted::NotStarted(said) => Refusal::Fault(WireError::raised(REVERT_NOT_STARTED, said, self.run_id())),
            })
    }

    /// `pick_fleet_build_job`.
    pub async fn pick_fleet_build_job_now(&self, asked: &PickFleetBuildJob) -> Result<FleetBuildSnapshotting, Refusal> {
        let support = crate::runtime::support_dir(&self.host().home);
        let checkout = self.build_checkout();
        let branch = match (&asked.branch, &asked.session_id) {
            (Some(branch), _) => branch.clone(),
            (None, Some(session)) => self
                .holders_of_held(checkout.as_deref())
                .await
                .into_iter()
                .find_map(|(branch, (holder, _))| (holder == *session).then_some(branch))
                .ok_or_else(|| Refusal::IllegalMove(WireError::raised(NO_BRANCH, "that Job holds no branch", self.run_id())))?,
            (None, None) => {
                return Err(Refusal::IllegalMove(WireError::raised(NO_BRANCH, "name a branch or the Job holding one", self.run_id())))
            }
        };
        self.building()
            .snapshot(checkout.as_deref(), &support, &branch, asked.picked, SystemTime::now())
            .map_err(|why| match why {
                NotSnapshotted::NotOffered(why) => self.build_refusal(why),
                NotSnapshotted::Restarting(build) => Refusal::IllegalMove(WireError::raised(
                    RESTARTING,
                    format!("restarting onto {}", build_word(build)),
                    self.run_id(),
                )),
                NotSnapshotted::Snapshotting => {
                    Refusal::IllegalMove(WireError::raised(SNAPSHOTTING, "a snapshot is being built", self.run_id()))
                }
                NotSnapshotted::NotStarted(said) => Refusal::Fault(WireError::raised(NOT_STARTED, said, self.run_id())),
            })
    }

    /// `swap_fleet_build`.
    pub fn swap_fleet_build_now(&self) -> Result<FleetBuildSwapping, Refusal> {
        let support = crate::runtime::support_dir(&self.host().home);
        self.building()
            .swap(&support, &kept_builds::fleet_label(), SystemTime::now())
            .map_err(|why| match why {
                NotSwapped::NotSwappable(said) => Refusal::IllegalMove(WireError::raised(NOT_SWAPPABLE, said, self.run_id())),
                NotSwapped::Restarting(build) => Refusal::IllegalMove(WireError::raised(
                    RESTARTING,
                    format!("restarting onto {}", build_word(build)),
                    self.run_id(),
                )),
                NotSwapped::Reverting => Refusal::IllegalMove(WireError::raised(REVERTING, "a revert is under way", self.run_id())),
                NotSwapped::Swapping => Refusal::IllegalMove(WireError::raised(SWAPPING, "a swap is under way", self.run_id())),
                NotSwapped::NotStarted(said) => Refusal::Fault(WireError::raised(SWAP_NOT_STARTED, said, self.run_id())),
            })
    }

    /// `keep_fleet_build`. **Marks Keep first**, so `trying` empties even where no Job can be told,
    /// then tells the live Job holding each branch that was being tried. A branch no live Job holds,
    /// and a Job that could not be told, are skipped; each Job named once. **His Keep is his Looks good**
    /// on each branch kept: it closes the holding Job's first open `you_approved` gate, as the Ready to try
    /// card's does. Keep alone left finished Jobs asking him to approve what he had kept (23 Nov 2026). **While the
    /// train runs, a branch whose tests have not passed at the tip the build holds is kept all the same**, and its Job
    /// is told it lands once they pass, as with his Looks good.
    pub async fn keep_fleet_build_now(self: &Arc<Self>) -> Result<FleetBuildKept, Refusal> {
        let support = crate::runtime::support_dir(&self.host().home);
        let branches = kept_builds::kept_tried(&support)
            .map_err(|why| Refusal::Fault(WireError::raised(NOT_KEPT, why.to_string(), self.run_id())))?;
        let holders = self.holders_of_held(self.build_checkout().as_deref()).await;
        let at = self.now().as_str().to_string();
        let mut told = Vec::new();
        // On the train a branch is kept at once, and its Job lands it only where its car's tests passed at the tip the
        // running build holds. Where they have not, the verdict is kept on the car's note, so the lane's pass tells the Job.
        let lanes = self.train_on().then(|| self.preview_build().map(|(_, tips)| tips).unwrap_or_default());
        for branch in branches {
            let Some((session, title)) = holders.get(&branch) else {
                continue;
            };
            let mut waits = false;
            if let Some(tips) = &lanes {
                let tip = tips.get(&branch);
                let note = match tip {
                    Some(tip) => self.store().lock().await.build_note_of(&branch, tip).ok().flatten(),
                    None => None,
                };
                waits = crate::train_lane::not_passed(note.as_ref().and_then(|note| note.lane.as_ref())).is_some();
                if let (true, Some(tip), Some(_)) = (waits, tip, &note) {
                    let good = crate::build_noting::verdict_kept(ipc::NoteVerdict::Good);
                    let _ = self.store().lock().await.keep_build_note_looked_at(&branch, tip, &at, Some(good));
                    self.build_notes_moved().await;
                    self.ready_cards_moved(session).await;
                }
            }
            // What he kept is the card its Job offered of the branch, so that is when the thing he approved was raised.
            let raised_at = self.store().lock().await.build_note_newest(session, &branch).ok().flatten().map(|note| note.offered_at);
            let approval = store::KeptApproval { item_id: format!("kept:{branch}"), text: format!("Kept in your build: {branch}"), at: at.clone(), raised_at };
            if self.store().lock().await.keep_approval(session, &approval).is_ok() {
                self.gates_kept(session).await;
            }
            let text = if waits {
                format!("The person kept {branch} in the app they use. It lands once its tests pass at this tip. Fix any that failed. Fleet tells you to land when they pass.")
            } else {
                format!("The person kept {branch} in the app they use. Land it: finish its pull request and let it merge.")
            };
            if matches!(self.told_news_by_fleet(session, &text, ipc::Notice::BuildMoved).await, Ok(true)) && !told.contains(title) {
                told.push(title.clone());
            }
        }
        Ok(FleetBuildKept { told })
    }

    /// `change_fleet_build`, with `extra` after the wrapper's own arguments.
    pub async fn change_fleet_build_now(
        &self,
        asked: &ChangeFleetBuild,
        extra: &[String],
    ) -> Result<FleetBuildChanging, Refusal> {
        self.refresh_unclaimed()?;
        let support = crate::runtime::support_dir(&self.host().home);
        self.building()
            .change(self.build_checkout().as_deref(), &support, asked, extra, SystemTime::now())
            .await
            .map_err(|why| match why {
                NotChanged::NotOffered(why) => self.build_refusal(why),
                NotChanged::Restarting(build) => Refusal::IllegalMove(WireError::raised(
                    RESTARTING,
                    format!("restarting onto {}", build_word(build)),
                    self.run_id(),
                )),
                NotChanged::NotStarted(said) => {
                    Refusal::Fault(WireError::raised(NOT_STARTED, said, self.run_id()))
                }
            })
    }

    fn build_refusal(&self, why: NotOffered) -> Refusal {
        let said = match why {
            NotOffered::NoWrapper => String::from("no served repository holds scripts/restart-build"),
            NotOffered::OtherTree(tree) => format!("built from {tree}"),
        };
        Refusal::IllegalMove(WireError::raised(NOT_OFFERED, said, self.run_id()))
    }
}
