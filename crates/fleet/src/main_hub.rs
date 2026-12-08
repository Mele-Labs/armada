//! The hub Fleet puts on each repository's merge line: main's CI as slice one
//! kept it, and the open pull requests the forge lists. `docs/concepts/fleet.md`,
//! *What Fleet knows about main's CI*.
//!
//! **One listing a visit.** The pull requests are asked on the same interval and
//! rotation as main's head, so the forge is asked about a repository once per
//! interval whatever is open. **Held in memory only**: a restart reads them
//! again on the repository's next visit, and main's reading is kept anyway.
//!
//! **A pull request waits on main** when its `ci` failed and every check that
//! failed on it also fails on main. A failure on any other job is its own.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use adapter_traits::{
    CiState, OpenPull, PullMergeable, PullReview, QueueEntry, QueueState,
    RecentlyMerged,
};
use core_model::Timestamp;
use ipc::{
    HubMergeable, HubMerged, HubPullCi, HubPullRequest, HubQueue, HubQueueState, HubReview,
    HubSession, MainChecking, MainCiState, MainFailedJob, MainMerge, MainRun, MainRunState, MainStanding, MergeLineHub,
};
use store::{MainCi, MainState};

use crate::daemon::Fleet;
use crate::pull_registry::PullOwner;
use crate::repositories::Served;

/// The branch name a log asked for under when it is main's own run. It is the
/// word the head sends whatever the repository calls its base, and no branch
/// is named for the base, so it names no Job's.
pub const MAIN: &str = "main";

/// A log read off the forge and held, read the way a file is.
pub struct HeldLog(Vec<u8>);

impl api::Follow for HeldLog {
    fn read(&self, from: u64, to_the_end: bool) -> api::Followed {
        let at = usize::try_from(from)
            .unwrap_or(usize::MAX)
            .min(self.0.len());
        crate::following::windowed(&self.0[at..], from, to_the_end)
    }

    /// It was written whole before it was asked for.
    fn writing(&self) -> bool {
        false
    }
}

/// An open pull request as last read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenPulled {
    pub pull: OpenPull,
    /// Who registered it in the central store. Absent where nobody did, the switch is off or
    /// the store did not answer. `crate::pull_registry`.
    pub owner: Option<PullOwner>,
    /// Opened by the person using this Fleet, `crate::my_pulls`.
    pub mine: bool,
}

/// A recently merged pull request as last read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MergedPulled {
    pub pull: RecentlyMerged,
}

/// How many merged pull requests the hub carries.
const MERGED_SHOWN: usize = 5;

/// How many merged pull requests are listed to decide main's state from: **the
/// newest finished commit decides**, and the newest few may all still be running.
/// Their runs are read past [`MERGED_SHOWN`] only until one has finished.
const DECIDING_WINDOW: usize = 30;

/// How long a merge commit with no run on it is asked about again: the forge
/// starts its workflows a moment after a merge.
const RUN_MAY_START: Duration = Duration::from_secs(600);

/// What a commit's jobs add up to, for deciding main's state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reduced {
    Green,
    Running,
    Red,
}

/// The CI run on one commit of main, as last read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MergedRun {
    /// Absent where nothing ran.
    pub run: Option<MainRun>,
    /// Nothing is still going, so it is not asked again.
    pub settled: bool,
    /// The jobs themselves, for the commit that decides main.
    pub runs: Vec<adapter_traits::CiRun>,
}

impl MergedRun {
    /// `None` where nothing ran: a commit that proves nothing either way.
    pub fn class(&self) -> Option<Reduced> {
        Some(match self.run.as_ref()?.state {
            MainRunState::Failed => Reduced::Red,
            MainRunState::Passed => Reduced::Green,
            MainRunState::Running => Reduced::Running,
        })
    }
}

impl Fleet {
    /// Read one repository's open pull requests. **A forge that will not answer
    /// keeps the last reading**, rather than drawing every pull request as gone.
    /// Says whether the forge answered, as the next two do.
    pub async fn notice_pulls(&self, served: &Served) -> bool {
        // A held checkout's pull request sent before this listing began is on it while it is open.
        let sent_before = self.sweeping().lock().await.checkout_sent.get(served.root()).copied();
        let gate = served.manifest().ci_gate().to_string();
        let listed = self
            .forge_asked(served.root(), move |vcs: &dyn crate::VersionControl, root: &str| {
                vcs.open_pull_requests(root, &gate)
            })
            .await;
        let Some(mut listed) = listed else { return false };
        // **The list is the newest 100, or 25**, and a busy repository's can all be other people's:
        // the person's own are asked for by their login, and one someone holds by its number.
        let mine = self.mine_in(served.root()).await;
        let logins = mine.logins();
        for (at, login) in logins.iter().enumerate() {
            if logins[..at].iter().any(|asked| asked.eq_ignore_ascii_case(login)) {
                continue;
            }
            let (gate, author) = (served.manifest().ci_gate().to_string(), login.clone());
            let theirs = self
                .forge_asked(served.root(), move |vcs: &dyn crate::VersionControl, root: &str| {
                    vcs.open_pull_requests_by(root, &gate, &author)
                })
                .await;
            // A forge silent on this keeps what the listing gave. **One both name is drawn as this
            // reads it**, with the review decision the listing leaves out.
            for pull in theirs.into_iter().flatten() {
                match listed.iter_mut().find(|it| it.number == pull.number) {
                    Some(shown) => *shown = pull,
                    None => listed.push(pull),
                }
            }
        }
        let shown: Vec<u64> = listed.iter().map(|pull| pull.number).collect();
        for number in self.held_beyond(served, &shown).await {
            let gate = served.manifest().ci_gate().to_string();
            let one = self
                .forge_asked(served.root(), move |vcs: &dyn crate::VersionControl, root: &str| {
                    vcs.open_pull_request(root, &gate, number)
                })
                .await;
            listed.extend(one);
        }
        // **The same visit, not a call of its own**: one `owners` for the repository, and the
        // rows of what has left the list deleted.
        let numbers: Vec<u64> = listed.iter().map(|pull| pull.number).collect();
        let left = self.pulls_that_left(served.root(), &numbers).await;
        self.owners_deleted(served.root(), left).await;
        self.review_asks_kept(served, &numbers).await;
        let mut owners = self.owners_read(served.root(), numbers).await;
        let read: Vec<OpenPulled> = listed
            .into_iter()
            .map(|pull| OpenPulled {
                owner: owners.remove(&pull.number),
                mine: mine.owns(pull.author.as_ref().map(|it| it.as_written())),
                pull,
            })
            .collect();
        let mut sweep = self.sweeping().lock().await;
        // **Closed without merging, it leaves the card**, which offers the press again. One sent
        // while this listing was read is kept, and so is a merge: the hold clears by itself.
        if let Some(sent) = sent_before.filter(|sent| !read.iter().any(|open| u64::from(sent.number) == open.pull.number)) {
            let merged = sweep.merged.get(served.root()).is_some_and(|merged| merged.iter().any(|it| it.pull.number == u64::from(sent.number)));
            if !merged && sweep.checkout_sent.get(served.root()) == Some(&sent) {
                sweep.checkout_sent.remove(served.root());
            }
        }
        sweep.pulls.insert(served.root().to_string(), read);
        true
    }

    /// The base branch's merge queue, **a forge call on the same visit** as
    /// the open pull requests, which it marks. A forge that will not answer
    /// keeps the last reading.
    pub async fn notice_queue(&self, served: &Served) -> bool {
        let Some(base) = served.manifest().base().map(str::to_string) else {
            return true;
        };
        // **Listed before the queue is read**, so an entry made since is never a run's missing entry.
        let runs = {
            let base = base.clone();
            self.forge_asked(served.root(), move |vcs: &dyn crate::VersionControl, root: &str| vcs.queue_runs(root, &base)).await
        };
        let listed = self
            .forge_asked(served.root(), move |vcs: &dyn crate::VersionControl, root: &str| {
                vcs.merge_queue(root, &base)
            })
            .await;
        let Some(listed) = listed else { return false };
        self.sweeping()
            .lock()
            .await
            .queues
            .insert(served.root().to_string(), listed.clone());
        // Never on a queue that would not answer, nor on runs that would not be listed.
        if let Some(runs) = runs {
            self.orphans_stopped(served, &runs, &listed).await;
        }
        true
    }

    /// The newest merged pull requests, **a second forge call on the same
    /// visit**. A forge that will not answer keeps the last reading.
    pub async fn notice_merged(&self, served: &Served) -> bool {
        let Some(base) = served.manifest().base().map(str::to_string) else {
            return true;
        };
        let listed = self
            .forge_asked(served.root(), move |vcs: &dyn crate::VersionControl, root: &str| {
                vcs.recently_merged_pull_requests(root, &base, DECIDING_WINDOW)
            })
            .await;
        let Some(listed) = listed else { return false };
        let read: Vec<MergedPulled> = listed.into_iter().map(|pull| MergedPulled { pull }).collect();
        self.sweeping()
            .lock()
            .await
            .merged
            .insert(served.root().to_string(), read);
        true
    }

    /// Note how the forge answered a repository's visit. **One call unanswered makes it quiet**,
    /// from the first such visit until a visit is answered whole. **The first unanswered visit of a
    /// spell is logged**, naming the repository and the latest call GitHub did not answer, and that
    /// line is returned; the rest of the spell logs nothing.
    pub async fn forge_visited(&self, root: &str, answered: bool) -> Option<String> {
        let now = self.now();
        let failed = (!answered).then(adapters::forge_tally::latest_failure).flatten();
        let reason = (!answered).then(|| quiet_reason(failed.clone(), &now));
        let mut sweep = self.sweeping().lock().await;
        let visit = sweep.forge_visits.entry(root.to_string()).or_default();
        match answered {
            true => {
                visit.read_at = Some(now);
                visit.quiet_since = None;
                visit.quiet_reason = None;
                None
            }
            false => {
                let began = visit.quiet_since.is_none();
                visit.quiet_since.get_or_insert(now.clone());
                visit.quiet_reason = reason;
                let line = began.then(|| went_quiet(root, failed.as_ref(), &now))?;
                let envelope = core_model::Envelope::new(now, core_model::Level::Warn, core_model::Component::Fleet, self.run().clone(), line.as_str());
                crate::transcript::note_aloud(&envelope);
                Some(line)
            }
        }
    }

    /// The CI run on main's head and on each merged pull request's commit, newest
    /// first: **the commits main's state is decided from**, returned with what
    /// was read. **One `ci_runs_on` a commit, then again only while a job is
    /// unfinished** (or nothing ran yet and the merge is minutes old), and a
    /// settled reading is kept. A forge that will not answer keeps what was read.
    /// The head and the newest [`MERGED_SHOWN`] are always read; older merges
    /// only while none of the newer has finished, up to [`DECIDING_WINDOW`]. Usually
    /// none after the first visit. Also says whether every ask was answered.
    pub async fn notice_merged_runs(
        &self,
        served: &Served,
        head: &str,
    ) -> (Vec<(String, Option<MergedRun>)>, bool) {
        let root = served.root().to_string();
        let (listed, kept) = {
            let sweep = self.sweeping().lock().await;
            (
                sweep.merged.get(&root).cloned().unwrap_or_default(),
                sweep.main_runs.get(&root).cloned().unwrap_or_default(),
            )
        };
        let now = self.now();
        let mut asked: Vec<(String, Option<String>)> = vec![(head.to_string(), None)];
        for one in &listed {
            let Some(commit) = one
                .pull
                .commit
                .as_ref()
                .map(|it| it.as_written().to_string())
            else {
                continue;
            };
            let merged_at = Some(one.pull.merged_at.as_written().to_string());
            match asked.iter_mut().find(|(seen, _)| *seen == commit) {
                Some(seen) => seen.1 = merged_at,
                None => asked.push((commit, merged_at)),
            }
        }
        let mut read = BTreeMap::new();
        let mut answered = true;
        let mut candidates: Vec<(String, Option<MergedRun>)> = Vec::new();
        for (at, (commit, merged_at)) in asked.into_iter().enumerate() {
            let decided = candidates.iter().any(|(_, run)| {
                run.as_ref()
                    .and_then(MergedRun::class)
                    .is_some_and(|it| it != Reduced::Running)
            });
            if at > MERGED_SHOWN && decided {
                break;
            }
            if let Some(settled) = kept.get(&commit).filter(|it| it.settled) {
                read.insert(commit.clone(), settled.clone());
                candidates.push((commit, Some(settled.clone())));
                continue;
            }
            let asking = commit.clone();
            let answer = self
                .forge_asked(&root, move |vcs: &dyn crate::VersionControl, root: &str| {
                    vcs.ci_runs_on(root, &asking)
                })
                .await;
            let Some(runs) = answer else {
                answered = false;
                let old = kept.get(&commit).cloned();
                if let Some(old) = &old {
                    read.insert(commit.clone(), old.clone());
                }
                candidates.push((commit, old));
                continue;
            };
            let unfinished = runs.iter().any(|run| run.state == CiState::Pending);
            let failed: Vec<String> = runs
                .iter()
                .filter(|run| run.state == CiState::Failed)
                .map(|run| run.name.as_written().to_string())
                .collect();
            let may_start = runs.is_empty()
                && merged_at.is_some_and(|at| {
                    crate::clock::elapsed(&Timestamp::from_rfc3339(at), &now) < RUN_MAY_START
                });
            let run = match (failed.is_empty(), unfinished, runs.is_empty()) {
                (_, _, true) => None,
                (false, _, _) => Some(MainRun {
                    state: MainRunState::Failed,
                    failed,
                }),
                (true, true, _) => Some(MainRun {
                    state: MainRunState::Running,
                    failed: Vec::new(),
                }),
                (true, false, _) => Some(MainRun {
                    state: MainRunState::Passed,
                    failed: Vec::new(),
                }),
            };
            let reading = MergedRun {
                run,
                settled: !unfinished && !may_start,
                runs,
            };
            read.insert(commit.clone(), reading.clone());
            candidates.push((commit, Some(reading)));
        }
        self.sweeping().lock().await.main_runs.insert(root, read);
        (candidates, answered)
    }

    /// The log of one job that failed on a merged commit's run on main, for
    /// `observe_land_check` under `main@<commit>`. **`None` unless that run is
    /// one the hub shows as failed for that job.**
    pub async fn main_run_log(
        &self,
        root: String,
        commit: String,
        job: String,
    ) -> Option<api::LandOutput> {
        let shown = self
            .sweeping()
            .lock()
            .await
            .main_runs
            .get(&root)
            .and_then(|runs| runs.get(&commit))
            .and_then(|it| it.run.as_ref())
            .is_some_and(|run| run.failed.contains(&job));
        shown.then_some(())?;
        let asked = commit.clone();
        let runs = self
            .forge_asked(&root, move |vcs: &dyn crate::VersionControl, root: &str| {
                vcs.ci_runs_on(root, &asked)
            })
            .await?;
        let wanted = job.clone();
        let run = runs
            .into_iter()
            .find(|run| run.state == CiState::Failed && run.name.as_written() == wanted)?;
        let text = self
            .forge_asked(&root, move |vcs: &dyn crate::VersionControl, root: &str| vcs.ci_log(root, &run))
            .await?;
        Some(api::LandOutput {
            root,
            branch: format!("{MAIN}@{commit}"),
            name: job,
            follow: Arc::new(HeldLog(text.as_written().as_bytes().to_vec())),
        })
    }

    /// The log of one job that failed on a served repository's main, for
    /// `observe_land_check` under [`MAIN`]. `check` is the Check a failed job
    /// maps to, or the job's own name. **`None` unless main is red for that
    /// job**; the forge is asked for the job's log now, bounded.
    pub async fn main_log(&self, root: String, check: String) -> Option<api::LandOutput> {
        self.repositories()
            .served()
            .iter()
            .any(|served| served.root() == root)
            .then_some(())?;
        let reading = self.store().lock().await.main_ci(&root).ok().flatten()?;
        let job = reading
            .failed
            .iter()
            .find(|job| job.name == check || job.check.as_deref() == Some(check.as_str()))?;
        let (name, commit) = (job.name.clone(), reading.red_commit().to_string());
        let runs = self
            .forge_asked(&root, move |vcs: &dyn crate::VersionControl, root: &str| {
                vcs.ci_runs_on(root, &commit)
            })
            .await?;
        let run = runs
            .into_iter()
            .find(|run| run.state == CiState::Failed && run.name.as_written() == name)?;
        let text = self
            .forge_asked(&root, move |vcs: &dyn crate::VersionControl, root: &str| vcs.ci_log(root, &run))
            .await?;
        Some(api::LandOutput {
            root,
            branch: MAIN.to_string(),
            name: check,
            follow: Arc::new(HeldLog(text.as_written().as_bytes().to_vec())),
        })
    }

    /// The Session that held a pull request, else its branch, in any state, **given back and spent
    /// included**: the question is who made it, and a Session that has finished still did. The
    /// newest hold stands where several do.
    pub fn session_of_pull(
        &self,
        store: &store::Store,
        served: &Served,
        number: u64,
        branch: Option<&str>,
    ) -> Option<String> {
        let manifest = served.manifest().id().as_str().to_string();
        let held = |kind: &str, target: &str| {
            store
                .attachments_at(kind, target, Some(&manifest))
                .unwrap_or_default()
                .into_iter()
                .find(|row| row.holder.kind == store::HolderKind::Session)
                .map(|row| row.holder.id)
        };
        held(crate::pull_requesting::PR, &number.to_string())
            .or_else(|| branch.and_then(|branch| held("branch", branch)))
    }

    /// The Job that holds each open pull request of each served repository, by root and number: the
    /// one [`Self::session_of_pull`] finds, with its ledger title. A pull request no Job holds is
    /// left out.
    pub async fn pull_holders(&self) -> Vec<(String, u64, HubSession)> {
        let served = self.repositories().served();
        let pulls = self.sweeping().lock().await.pulls.clone();
        let store = self.store().lock().await;
        let mut held = Vec::new();
        for one in &served {
            for open in pulls.get(one.root()).into_iter().flatten() {
                let branch = Some(open.pull.branch.as_written());
                if let Some(id) = self.session_of_pull(&store, one, open.pull.number, branch) {
                    let title = store.session(&id).ok().flatten().and_then(|found| found.title);
                    held.push((one.root().to_string(), open.pull.number, HubSession { id, title }));
                }
            }
        }
        held
    }

    /// Each served repository's hub, by root. A repository Fleet has read
    /// nothing for is left out.
    pub async fn merge_hubs(&self) -> Vec<(String, MergeLineHub)> {
        // The pull request each repository's pending form edit waits on a person for.
        let (roots, by_hand): (Vec<String>, BTreeMap<String, u64>) = {
            let served = self.repositories().served();
            let roots = served.iter().map(|it| it.root().to_string()).collect();
            let by_hand = served
                .iter()
                .filter_map(|it| {
                    let number = it.repository().pending_edit().standing()?.merge_by_hand()?;
                    Some((it.root().to_string(), number))
                })
                .collect();
            (roots, by_hand)
        };
        let (pulls, merged, runs, queues, elsewhere, held_back, checkout_sent, visits, stuck) = {
            let sweep = self.sweeping().lock().await;
            (
                sweep.pulls.clone(),
                sweep.merged.clone(),
                sweep.main_runs.clone(),
                sweep.queues.clone(),
                sweep.elsewhere.clone(),
                sweep.held_back.clone(),
                sweep.checkout_sent.clone(),
                sweep.forge_visits.clone(),
                sweep.queue_watch.iter().filter_map(|(root, watch)| Some((root.clone(), watch.stuck.as_ref()?.wire()))).collect::<BTreeMap<_, _>>(),
            )
        };
        let store = self.store().lock().await;
        let session_titled = |id: &str| HubSession {
            id: id.to_string(),
            title: store
                .session(id)
                .ok()
                .flatten()
                .and_then(|found| found.title),
        };
        roots
            .into_iter()
            .filter_map(|root| {
                let main = store.main_ci(&root).ok().flatten();
                let mut hub = hub_of(
                    main.as_ref(),
                    pulls.get(&root),
                    merged.get(&root),
                    runs.get(&root),
                    queues.get(&root),
                    &session_titled,
                )
                // A held checkout, and a forge that has never answered, are said before main's CI was ever read.
                .or_else(|| {
                    let quiet = visits.get(&root).is_some_and(|it| it.quiet_since.is_some());
                    (held_back.contains_key(&root) || quiet).then(MergeLineHub::default)
                })?;
                let fixing = main.as_ref().and_then(|main| self.fixing_of(&store, main));
                hub.fixing_session = fixing.as_ref().map(|by| session_titled(by.session()));
                hub.fixing_elsewhere = elsewhere.get(&root).map(fixing_elsewhere);
                hub.checkout = held_back.get(&root).map(|held| {
                    // Only a hold with files on the base has a pull request, as `catching_up` keeps it.
                    let sendable = held.on.is_none() && !held.uncommitted.is_empty();
                    let sent = checkout_sent
                        .get(&root)
                        .copied()
                        .or_else(|| sendable.then(|| crate::sending_checkout::sent_on_the_forge(pulls.get(&root))).flatten());
                    held_checkout(held, sent)
                });
                let instant = |at: &core_model::Timestamp| ipc::Instant::carried(at.as_str());
                hub.forge_read_at = visits.get(&root).and_then(|it| it.read_at.as_ref()).map(instant);
                hub.quiet_since = visits.get(&root).and_then(|it| it.quiet_since.as_ref()).map(instant);
                hub.quiet_reason = visits.get(&root).and_then(|it| it.quiet_reason.clone());
                hub.queue_stuck = stuck.get(&root).cloned();
                if let Some(number) = by_hand.get(&root) {
                    for pull in hub.pull_requests.iter_mut().filter(|it| it.number == *number) {
                        pull.merge_by_hand = true;
                    }
                }
                // A switch turned off since the reading shows none, another machine's rows included.
                if !self.registers_owners(&root) {
                    hub.pull_requests.iter_mut().for_each(|pull| pull.owner = None);
                }
                Some((root, hub))
            })
            .collect()
    }
}

/// A checkout Fleet would not catch up, as the hub draws it, with the pull
/// request its uncommitted files went up as where a person sent them.
fn held_checkout(held: &adapter_traits::HeldBack, pull_request: Option<ipc::CheckoutPullRequest>) -> ipc::HeldCheckout {
    let counted = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    ipc::HeldCheckout {
        base: held.base.clone(),
        on: held.on.clone(),
        uncommitted: held.uncommitted.clone(),
        clashing: held.clashing.clone(),
        behind: counted(held.behind),
        ahead: counted(held.ahead),
        pull_request,
    }
}

/// Another machine's claim as the hub draws it.
fn fixing_elsewhere(holder: &adapter_traits::Holder) -> ipc::FixingElsewhere {
    let kind = match holder.kind {
        adapter_traits::HolderKind::Session => ipc::HolderKind::Session,
    };
    ipc::FixingElsewhere {
        machine: holder.machine.clone(),
        holder: ipc::ClaimHolder { kind, id: holder.id.clone() },
        since: ipc::Instant::carried(crate::clock::rfc3339_utc(holder.since * 1000)),
    }
}

/// The hub for one repository, or `None` where there is nothing to say.
pub fn hub_of(
    main: Option<&MainCi>,
    pulls: Option<&Vec<OpenPulled>>,
    merged: Option<&Vec<MergedPulled>>,
    runs: Option<&BTreeMap<String, MergedRun>>,
    queue: Option<&Vec<QueueEntry>>,
    session_titled: &dyn Fn(&str) -> HubSession,
) -> Option<MergeLineHub> {
    let no_runs = BTreeMap::new();
    let runs = runs.unwrap_or(&no_runs);
    if main.is_none() && pulls.is_none() && merged.is_none() {
        return None;
    }
    // A red stays red until a green, so a fix still running does not clear it.
    let red = main.is_some_and(|it| it.red_at.is_some() || it.state == MainState::Red);
    let failing_on_main: Vec<&str> = match main {
        Some(it) if red => it.failed.iter().map(|job| job.name.as_str()).collect(),
        _ => Vec::new(),
    };
    Some(MergeLineHub {
        main: main.map(|it| {
            standing(
                it,
                red,
                merged.map_or(&[][..], Vec::as_slice),
                runs,
                session_titled,
            )
        }),
        pull_requests: pulls
            .map(|read| {
                read.iter()
                    .map(|one| {
                        request(
                            one,
                            &failing_on_main,
                            queue.map_or(&[][..], Vec::as_slice),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default(),
        merged: merged
            .map(|read| {
                read.iter()
                    .take(MERGED_SHOWN)
                    .map(|one| merged_of(one, runs))
                    .collect()
            })
            .unwrap_or_default(),
        fixing_session: None,
        fixing_elsewhere: None,
        checkout: None,
        forge_read_at: None,
        quiet_since: None,
        quiet_reason: None,
        queue_stuck: None,
    })
}

/// The log line for a repository whose visit the forge stopped answering: the call and GitHub's
/// words, where a failure was counted.
pub fn went_quiet(root: &str, failed: Option<&adapters::forge_tally::Failed>, now: &Timestamp) -> String {
    match failed {
        Some(failed) if !failed.caller.is_empty() => format!(
            "{} the forge did not answer {root}'s visit; quiet until one is answered. Latest unanswered call: {}: {}",
            now.as_str(),
            failed.caller,
            if failed.said.is_empty() { "no words" } else { failed.said.as_str() },
        ),
        _ => format!(
            "{} the forge did not answer {root}'s visit; quiet until one is answered. No failed call was counted",
            now.as_str()
        ),
    }
}

/// Why a visit went unanswered, from the latest call GitHub did not answer: **the rate limit, until
/// when GitHub said**, its `Retry-After` from when it was refused, else a spent window's reset, else no
/// time. Anything else, or no call counted, is not answering.
pub fn quiet_reason(failed: Option<adapters::forge_tally::Failed>, now: &Timestamp) -> ipc::QuietReason {
    let Some(failed) = failed.filter(|it| it.rate_limited) else {
        return ipc::QuietReason::NotAnswering;
    };
    let refused_at = Timestamp::from_rfc3339(failed.at.clone()).epoch_millis().or_else(|| now.epoch_millis());
    let until_millis = match (failed.retry_after, failed.spent_until, refused_at) {
        (Some(seconds), _, Some(at)) => Some(at + seconds as i64 * 1_000),
        (_, Some(reset), _) => Some(reset as i64 * 1_000),
        _ => None,
    };
    ipc::QuietReason::RateLimited {
        until: until_millis.map(|millis| ipc::Instant::carried(crate::clock::rfc3339_utc(millis))),
    }
}

fn standing(
    main: &MainCi,
    red: bool,
    merged: &[MergedPulled],
    runs: &BTreeMap<String, MergedRun>,
    session_titled: &dyn Fn(&str) -> HubSession,
) -> MainStanding {
    MainStanding {
        state: match (red, main.state) {
            (true, _) => MainCiState::Red,
            (false, MainState::Green) => MainCiState::Green,
            (false, MainState::Running) => MainCiState::Running,
            (false, MainState::NothingRan | MainState::Red) => MainCiState::NothingRan,
        },
        commit: main.commit.clone(),
        read_at: ipc::Instant::carried(main.read_at.as_str()),
        red_since: main
            .red_at
            .as_ref()
            .filter(|_| red)
            .map(|at| ipc::Instant::carried(at.as_str())),
        failed: main
            .failed
            .iter()
            .filter(|_| red)
            .map(|job| MainFailedJob {
                name: job.name.clone(),
                check: job.check.clone(),
                log_url: job.log_url.clone(),
                tests: job.tests.clone(),
            })
            .collect(),
        merge: main.merge.as_ref().filter(|_| red).map(|merge| MainMerge {
            number: merge.number,
            url: merge.url.clone(),
            branch: merge.branch.clone(),
            session: merge.session.as_deref().map(session_titled),
        }),
        red_commit: main
            .red_commit
            .clone()
            .or_else(|| (red && main.state == MainState::Red).then(|| main.commit.clone())),
        checking: match main.newer_running > 0 && (red || main.state == MainState::Green) {
            true => checking(main, merged, runs),
            false => Vec::new(),
        },
    }
}

/// The commits newer than the one that decided main whose run is going, newest
/// first: main's head, then any newest merge still running, each with the pull
/// request that merged it.
fn checking(
    main: &MainCi,
    merged: &[MergedPulled],
    runs: &BTreeMap<String, MergedRun>,
) -> Vec<MainChecking> {
    fn commit_of(one: &MergedPulled) -> Option<&str> {
        one.pull.commit.as_ref().map(|it| it.as_written())
    }
    let decided = main.decided();
    let running = |commit: &str| {
        runs.get(commit)
            .and_then(|it| it.run.as_ref())
            .is_some_and(|run| run.state == MainRunState::Running)
    };
    let pull_of = |one: &MergedPulled| MainMerge {
        number: one.pull.number,
        url: Some(one.pull.url.as_written().to_string()),
        branch: Some(one.pull.branch.as_written().to_string()),
        session: None,
    };
    let head = (main.commit != decided && running(&main.commit)).then(|| MainChecking {
        commit: main.commit.clone(),
        pull_request: merged
            .iter()
            .find(|one| commit_of(one) == Some(main.commit.as_str()))
            .map(pull_of),
    });
    let newer = merged
        .iter()
        .take_while(|one| commit_of(one) != Some(decided))
        .filter_map(|one| Some((one, commit_of(one)?)))
        .filter(|(_, commit)| *commit != main.commit && running(commit))
        .map(|(one, commit)| MainChecking {
            commit: commit.to_string(),
            pull_request: Some(pull_of(one)),
        });
    head.into_iter().chain(newer).collect()
}

fn request(
    one: &OpenPulled,
    failing_on_main: &[&str],
    queue: &[QueueEntry],
) -> HubPullRequest {
    let pull = &one.pull;
    let own_failure = pull
        .failing
        .iter()
        .any(|name| !failing_on_main.contains(&name.as_written()));
    HubPullRequest {
        number: pull.number,
        title: pull.title.as_written().to_string(),
        branch: pull.branch.as_written().to_string(),
        url: pull.url.as_written().to_string(),
        author: pull.author.as_ref().map(|it| it.as_written().to_string()),
        ci: pull.ci.map(|state| match state {
            CiState::Passed => HubPullCi::Passed,
            CiState::Pending => HubPullCi::Running,
            CiState::Failed if !pull.failing.is_empty() && !own_failure => HubPullCi::WaitingOnMain,
            CiState::Failed => HubPullCi::Failed,
        }),
        queue: queue_of(pull, queue),
        opened_at: pull
            .facts
            .opened_at
            .as_ref()
            .map(|it| ipc::Instant::carried(it.as_written())),
        updated_at: pull
            .facts
            .updated_at
            .as_ref()
            .map(|it| ipc::Instant::carried(it.as_written())),
        draft: pull.facts.draft,
        mergeable: pull.facts.mergeable.map(|it| match it {
            PullMergeable::Clean => HubMergeable::Clean,
            PullMergeable::Conflicting => HubMergeable::Conflicting,
            PullMergeable::Unknown => HubMergeable::Unknown,
        }),
        review: pull.facts.review.map(|it| match it {
            PullReview::Approved => HubReview::Approved,
            PullReview::ChangesRequested => HubReview::ChangesRequested,
            PullReview::ReviewRequired => HubReview::ReviewRequired,
            PullReview::None => HubReview::None,
        }),
        additions: pull.facts.additions,
        deletions: pull.facts.deletions,
        owner: one.owner.as_ref().map(PullOwner::on_the_wire),
        merge_by_hand: false,
        mine: one.mine,
    }
}

/// Where the queue holds a pull request. **One with auto-merge on and its `ci`
/// still running has no entry yet**, and is said to be waiting for it.
fn queue_of(pull: &OpenPull, queue: &[QueueEntry]) -> Option<HubQueue> {
    if let Some(entry) = queue.iter().find(|entry| entry.number == pull.number) {
        return Some(HubQueue {
            state: match entry.state {
                QueueState::InQueue => HubQueueState::InQueue,
                QueueState::Queued => HubQueueState::Queued,
                QueueState::AwaitingChecks => HubQueueState::AwaitingChecks,
                QueueState::Mergeable => HubQueueState::Mergeable,
                QueueState::Unmergeable => HubQueueState::Unmergeable,
            },
            position: Some(entry.position),
            enqueued_at: entry.enqueued_at.as_ref().map(|it| ipc::Instant::carried(it.as_written())),
        });
    }
    (pull.auto_merge && pull.ci == Some(CiState::Pending)).then_some(HubQueue {
        state: HubQueueState::WaitingForCi,
        position: None,
        enqueued_at: None,
    })
}

fn merged_of(
    one: &MergedPulled,
    runs: &BTreeMap<String, MergedRun>,
) -> HubMerged {
    let pull = &one.pull;
    HubMerged {
        number: pull.number,
        title: pull.title.as_written().to_string(),
        branch: pull.branch.as_written().to_string(),
        url: pull.url.as_written().to_string(),
        author: pull.author.as_ref().map(|it| it.as_written().to_string()),
        merged_at: ipc::Instant::carried(pull.merged_at.as_written()),
        commit: pull.commit.as_ref().map(|it| it.as_written().to_string()),
        main_run: pull
            .commit
            .as_ref()
            .and_then(|it| runs.get(it.as_written()))
            .and_then(|it| it.run.clone()),
    }
}
