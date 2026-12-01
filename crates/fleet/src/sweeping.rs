//! The build-output sweep. **Every minute** Fleet reads the free space under each
//! repository it serves, and under `limits.diskReclaimFloorGib` drops build output
//! in a fixed order until there is room; **every interval** it also trims every
//! build folder of every checkout, sheds free slots' builds by age and removes the object files no
//! binary names. The rules
//! are `adapters::leasing::trim_target`'s, the function a release calls, and
//! `adapters::leasing::disk`'s order. The policy is the owner's of 13 Nov 2026,
//! `.armada/documents/disk-reclaim-policy.html`.

use std::path::{Path, PathBuf};
use std::future::Future;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use adapter_traits::{Delivery, Vcs, WorkProduct, AgentHarness};
use adapters::leasing::disk::{inventory, mark_landed, prune_repository, reclaim, reclaim_anyway, shed_free_slots, Policy, PruneMemory, Pruned, Reclaimed};
use adapters::leasing::{sweep_repository, Trim, Trimmed};
use tokio::task::JoinHandle;

use crate::daemon::Fleet;
use crate::headroom::{Bytes, Machine};

/// How often free space is read. It is `df`, and cheap.
const LOOK_EVERY: Duration = Duration::from_secs(60);

/// What one look covers: each served root with the branch its slots lease from, the free
/// space under which to reclaim (zero never reclaims), and the margin and ages a pass is made with.
pub struct Reach {
    pub roots: Vec<(PathBuf, String)>,
    pub floor: u64,
    pub policy: Policy,
}

/// How many build folders a look keeps of what a pass would drop next.
const NEXT_KEPT: usize = 10;

/// What one look did and found.
pub(crate) struct Looked {
    /// What was removed whole, and what a pass came to, each as a line.
    pub lines: Vec<String>,
    /// Each root's disk after the look.
    pub seen: Vec<Seen>,
}

/// One root's disk after a look.
pub(crate) struct Seen {
    pub root: PathBuf,
    /// Free bytes after any reclaim. `None` where the volume would not answer.
    pub free: Option<u64>,
    /// What the volume gained over a pass, where one dropped anything.
    pub freed: Option<u64>,
    /// What a pass would drop next, at most [`NEXT_KEPT`]: empty unless free is still under the
    /// reclaim floor.
    pub next: Vec<PathBuf>,
}

/// What the last looks left for the wire: the last pass that dropped anything, and what the one
/// after it would drop. Set by the sweep, read by `get_health`.
#[derive(Default)]
pub(crate) struct DiskState {
    pub last_pass: Option<(String, u64)>,
    pub next: Vec<PathBuf>,
}

/// One pass under pressure over `root`, whose slots lease from `base`: nothing unless free is
/// under `floor`, and a floor of zero is off. `armada disk reclaim` runs it with no Fleet.
pub fn reclaim_root(root: &Path, base: &str, floor: u64, policy: &Policy, free_at: &dyn Fn(&Path) -> Option<u64>, said: &mut dyn FnMut(&str)) -> Option<Reclaimed> {
    if floor == 0 || !free_at(root).is_some_and(|free| free < floor) {
        return None;
    }
    let mut folders = inventory(root, base, &[]);
    mark_landed(&mut folders, base);
    reclaim(&folders, SystemTime::now(), floor, policy, &mut || free_at(root), said)
}

/// What the Vitals page's Cleanup did over every root.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cleaned {
    pub pruned: Pruned,
    /// Build folders the pass removed whole.
    pub folders_removed: usize,
}

/// One root cleaned by hand: its dead objects removed, then the pass under pressure run **whether
/// or not free is under `floor`**, stopping at the floor plus the margin as any pass does.
pub fn clean_root(root: &Path, base: &str, floor: u64, policy: &Policy, free_at: &dyn Fn(&Path) -> Option<u64>, said: &mut dyn FnMut(&str)) -> Cleaned {
    let pruned = prune_repository(root, None);
    let mut folders = inventory(root, base, &[]);
    mark_landed(&mut folders, base);
    let passed = reclaim_anyway(&folders, SystemTime::now(), floor, policy, &mut || free_at(root), said);
    Cleaned { pruned, folders_removed: passed.map_or(0, |passed| passed.whole) }
}

/// What a prune of a root's dead objects is said as, where it removed any.
pub fn pruned_line(root: &Path, pruned: Pruned) -> Option<String> {
    (pruned.files > 0).then(|| {
        format!(
            "{} dead object files were removed from {}'s build folders, {:.1} GiB freed",
            pruned.files,
            root.display(),
            pruned.freed as f64 / (1024.0 * 1024.0 * 1024.0)
        )
    })
}

/// One look. `free_at` reads the free bytes on the volume holding a path. **Dead object files are
/// removed first** where the trim is due or the disk is under the floor, before the pass under
/// pressure, since it may be all the room that was needed. `pruned` is what the last prune saw.
pub(crate) fn look(reach: &Reach, trim_due: bool, trim: Trim, pruned: &mut PruneMemory, free_at: &dyn Fn(&Path) -> Option<u64>) -> Looked {
    let mut lines = Vec::new();
    let mut seen = Vec::new();
    for (root, base) in &reach.roots {
        let short = reach.floor > 0 && free_at(root).is_some_and(|free| free < reach.floor);
        let dead = if trim_due || short { prune_repository(root, Some(pruned)) } else { Pruned::default() };
        lines.extend(pruned_line(root, dead));
        let passed = reclaim_root(root, base, reach.floor, &reach.policy, free_at, &mut |line| lines.push(line.to_string()));
        if trim_due {
            shed_free_slots(&inventory(root, base, &[]), SystemTime::now(), &reach.policy, &mut |line| {
                lines.push(line.to_string());
            });
            lines.extend(
                sweep_repository(root, trim, SystemTime::now(), &[])
                    .into_iter()
                    .filter(|(_, done)| *done == Trimmed::Removed)
                    .map(|(target, _)| {
                        format!("{} was over its size ceiling and was removed", target.display())
                    }),
            );
        }
        let free = free_at(root);
        let next = match &passed {
            Some(passed) if free.is_some_and(|free| free < reach.floor) => passed.left.iter().take(NEXT_KEPT).cloned().collect(),
            _ => Vec::new(),
        };
        let reclaimed = passed.as_ref().filter(|passed| passed.acts > 0).map(|passed| passed.freed);
        let freed = (reclaimed.is_some() || dead.files > 0).then(|| reclaimed.unwrap_or(0) + dead.freed);
        seen.push(Seen { root: root.clone(), free, freed, next });
    }
    Looked { lines, seen }
}

/// Look every minute, trim every interval `tuned` says (to the nearest minute) by the rules it says, and hand
/// `looked` what each look did, whose lines say what was removed whole, since each costs a cold rebuild. **The first
/// look is at start**, so a Fleet started on a short disk reclaims before its admission floor holds every Job a minute.
fn keep_sweeping<F: Future<Output = ()> + Send>(
    reach: impl Fn() -> Reach + Send + 'static,
    machine: Arc<dyn Machine>,
    tuned: impl Fn() -> (Duration, Trim) + Send + 'static,
    looked: impl Fn(Looked) -> F + Send + 'static,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(LOOK_EVERY);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        let mut trimmed = Instant::now();
        let pruned = Arc::new(Mutex::new(PruneMemory::default()));
        loop {
            ticker.tick().await;
            let (every, trim) = tuned();
            let trim_due = trimmed.elapsed() >= every;
            if trim_due {
                trimmed = Instant::now();
            }
            let reach = reach();
            let machine = Arc::clone(&machine);
            let pruned = Arc::clone(&pruned);
            let Ok(done) = tokio::task::spawn_blocking(move || {
                let mut pruned = pruned.lock().expect("the prune memory is not poisoned");
                look(&reach, trim_due, trim, &mut pruned, &|path| machine.disk_free_at(path).map(|free| free.count()))
            })
            .await
            else {
                return;
            };
            looked(done).await;
        }
    })
}

impl<H, V, W> Fleet<H, V, W>
where
    H: AgentHarness + Send + Sync + 'static,
    H::Error: std::error::Error + Send + Sync + 'static,
    V: Vcs + Delivery + Send + Sync + 'static,
    V::Error: std::error::Error + Send + Sync + 'static,
    V::CommitError: std::error::Error + Send + Sync + 'static,
    W: WorkProduct + Send + Sync + 'static,
    W::Error: std::error::Error + Send + Sync + 'static,
{
    /// Sweep every served repository, as the module says. **The floor, the interval and the trim's age and ceiling
    /// are read live**, each look, from settings.json as Fleet holds it, so a save applies within a minute.
    pub fn keep_sweeping(self: &Arc<Self>, said: impl Fn(&str) + Send + 'static) -> JoinHandle<()> {
        let fleet = Arc::clone(self);
        let tuning = Arc::clone(self);
        let machine = Arc::clone(self.machine());
        let after = Arc::clone(self);
        keep_sweeping(move || fleet.sweep_reach(), machine, move || tuning.sweep_tuned(), move |done| {
            for line in &done.lines {
                said(line);
            }
            let fleet = Arc::clone(&after);
            async move { fleet.disk_looked(&done).await }
        })
    }

    /// `clean_disk`: every served repository's dead object files removed, then the pass under pressure
    /// run whatever the free space, as [`clean_root`] says. What it freed is the first served
    /// repository's volume, before and after, the one `get_health` reads.
    pub(crate) async fn disk_cleaned(&self) -> Result<ipc::DiskCleanup, api::Refusal> {
        let reach = self.sweep_reach();
        let machine = Arc::clone(self.machine());
        let first = reach.roots.first().map(|(root, _)| root.clone());
        let (before, after, done) = tokio::task::spawn_blocking(move || {
            let free_at = |path: &Path| machine.disk_free_at(path).map(|free| free.count());
            let before = first.as_deref().and_then(free_at);
            let mut done = Cleaned::default();
            for (root, base) in &reach.roots {
                let one = clean_root(root, base, reach.floor, &reach.policy, &free_at, &mut |_| {});
                done.pruned += one.pruned;
                done.folders_removed += one.folders_removed;
            }
            (before, first.as_deref().and_then(free_at), done)
        })
        .await
        .map_err(|why| api::Refusal::Fault(ipc::WireError::raised("fleet.disk_cleanup_stopped", format!("the cleanup stopped: {why}"), self.run_id())))?;
        let freed_bytes = before.zip(after).map_or(0, |(before, after)| after.saturating_sub(before));
        let at = self.now().as_str().to_string();
        if freed_bytes > 0 {
            self.disk_state().lock().expect("the disk lock is not poisoned").last_pass = Some((at.clone(), freed_bytes));
        }
        Ok(ipc::DiskCleanup {
            freed_bytes,
            free_after_bytes: after,
            dead_files: done.pruned.files,
            folders_removed: u32::try_from(done.folders_removed).unwrap_or(u32::MAX),
            at,
        })
    }

    /// What a look found: kept for `get_health`, and, where a repository's disk is under the hold
    /// floor, said once in Your turn (`crate::operator`'s disk card).
    pub(crate) async fn disk_looked(self: &Arc<Self>, looked: &Looked) {
        let first = self.repositories().served().first().map(|served| PathBuf::from(served.root()));
        if let Some(seen) = first.and_then(|root| looked.seen.iter().find(|seen| seen.root == root)) {
            let mut state = self.disk_state().lock().expect("the disk lock is not poisoned");
            if let Some(freed) = seen.freed {
                state.last_pass = Some((self.now().as_str().to_string(), freed));
            }
            state.next = seen.next.clone();
        }
        for seen in &looked.seen {
            self.disk_card_for(seen).await;
        }
    }

    /// `limits.diskReclaimFloorGib` in bytes, as settings.json holds it now. Zero is off.
    pub(crate) fn reclaim_floor(&self) -> u64 {
        let floor = self.machine_settings().now().get(config::settings::DISK_RECLAIM_FLOOR_GIB);
        Bytes::gibibytes(u64::try_from(floor).unwrap_or(0)).count()
    }

    /// The margin a pass stops at and the ages a free or held slot's build goes at, as settings.json holds
    /// them now: `limits.diskReclaimMarginGib` and the three `retention` hours.
    pub(crate) fn disk_policy(&self) -> Policy {
        let settings = self.machine_settings().now();
        let whole = |n: i64| u64::try_from(n).unwrap_or(0);
        let hours = |key: config::settings::Integer| Duration::from_secs(whole(settings.get(key)) * 60 * 60);
        Policy {
            margin: Bytes::gibibytes(whole(settings.get(config::settings::DISK_RECLAIM_MARGIN_GIB))).count(),
            incremental_after: hours(config::settings::FREE_SLOT_CACHE_HOURS),
            whole_after: hours(config::settings::FREE_SLOT_FOLDER_HOURS),
            held_idle: hours(config::settings::HELD_SLOT_IDLE_HOURS),
        }
    }

    /// How often the sweep trims, and the age and size it trims to, as settings.json holds them now.
    pub(crate) fn sweep_tuned(&self) -> (Duration, Trim) {
        let settings = self.machine_settings().now();
        let whole = |n: i64| u64::try_from(n).unwrap_or(0);
        let trim = Trim {
            older_than: Duration::from_secs(whole(settings.get(config::settings::SLOT_BUILD_TRIM_AFTER_DAYS)) * 24 * 60 * 60),
            ceiling_bytes: Bytes::gibibytes(whole(settings.get(config::settings::SLOT_BUILD_CEILING_GIB))).count(),
        };
        (settings.get(config::settings::BUILD_SWEEP_SECONDS), trim)
    }

    fn sweep_reach(&self) -> Reach {
        Reach {
            floor: self.reclaim_floor(),
            policy: self.disk_policy(),
            roots: self
                .repositories()
                .every()
                .iter()
                .map(|repository| {
                    let base = repository.manifest().and_then(|manifest| manifest.base()).unwrap_or("main");
                    (PathBuf::from(repository.root()), base.to_string())
                })
                .collect(),
        }
    }
}
