//! Telling the owner of a pull request what happened to it, so nobody has to ask a session to
//! watch. `docs/concepts/fleet.md`, *Telling the owner of a pull request*.
//!
//! **Each notice is told once.** The key is (pull request, commit, cause, recipient) in the
//! store, so a restart reads what was already told. **A failure is told twice a commit at most**:
//! once while its run goes on, as a check fails, and once when the run ends failed. A run again at
//! the same commit that fails the same checks says nothing. **A job that hung is not a failure**: one
//! cancelled after about the whole time a job is given is started again once, through the forge
//! adapter, and nothing is said.
//!
//! A Session is sent a message from Fleet that wakes it. A merge is a note in an old Job's log, and
//! a failure is told to no Job. **A recipient that cannot be told now is asked again next
//! reading**, with nothing kept. Who owns a pull request is `crate::pull_owners`.
//!
//! **A merge takes off the Session's `approve_pr` waits that name the pull request**, a fact. Auto-merge
//! on or a place in the merge queue takes nothing off: Fleet refuses such a wait when the agent writes
//! it (`session_host/merge_waits.rs`) and leaves one already kept.

use std::sync::Arc;

use adapter_traits::{
    CiState, PullQueue, FollowedCheck, FollowedPull,
};

use crate::clock::elapsed;
use crate::daemon::Fleet;
use crate::my_pulls::Mine;
use crate::pull_owners::Owner;
use crate::repositories::Served;

/// How many lines of a failing job's log go in the message.
/// The wait before each by-number read after the first in a sweep, so a repository with many
/// followed pull requests does not send its reads to the forge in one second.
const BY_NUMBER_GAP: std::time::Duration = std::time::Duration::from_millis(250);

/// How long to wait before the `asked`th by-number read of a sweep: none before the first.
pub fn by_number_gap(asked: usize) -> std::time::Duration {
    if asked == 0 {
        std::time::Duration::ZERO
    } else {
        BY_NUMBER_GAP
    }
}

const TAIL_LINES: usize = 15;

/// How many failing jobs' logs are read for it.
const LOGS_READ: usize = 2;

/// A merge older than this is history, not news: the newest few are listed on every reading.
const MERGE_IS_NEWS: std::time::Duration = std::time::Duration::from_secs(6 * 60 * 60);

/// The key a hung job's single rerun is kept under.
const RERUN: &str = "rerun";

/// Kept beside a failure whose checks' names are kept with it, which one kept before 2 Dec 2026 is not.
const NAMED: &str = "checks_failed_named";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cause {
    /// A check failed and a deciding one is still running: told once a commit.
    ChecksFailing,
    ChecksFailed,
    Conflicts,
    Dropped,
    Unmergeable,
    Merged,
    AutoMerge,
    ReadyToMerge,
}

impl Cause {
    const ALL: [Cause; 8] = [
        Cause::ChecksFailing,
        Cause::ChecksFailed,
        Cause::Conflicts,
        Cause::Dropped,
        Cause::Unmergeable,
        Cause::Merged,
        Cause::AutoMerge,
        Cause::ReadyToMerge,
    ];

    fn key(self) -> &'static str {
        match self {
            Cause::ChecksFailing => "checks_failing",
            Cause::ChecksFailed => "checks_failed",
            Cause::Conflicts => "conflicts",
            Cause::Dropped => "dropped",
            Cause::Unmergeable => "unmergeable",
            Cause::Merged => "merged",
            Cause::AutoMerge => "auto_merge",
            Cause::ReadyToMerge => "ready_to_merge",
        }
    }
}

impl Cause {
    /// The rows a notice is kept under. **A failure is kept under each check that failed too**, so
    /// a run again at the same commit that fails the same checks is told nothing, and one that
    /// fails another check is told.
    /// The second of a failure's is [`NAMED`].
    fn keys(self, failed: &[String]) -> Vec<String> {
        let mut keys = vec![self.key().to_string()];
        if self == Cause::ChecksFailed {
            keys.push(NAMED.to_string());
            keys.extend(failed.iter().map(|name| format!("{}:{name}", self.key())));
        }
        keys
    }

    fn notice(self) -> ipc::Notice {
        match self {
            Cause::ChecksFailing | Cause::ChecksFailed => ipc::Notice::PrChecksFailed,
            Cause::Conflicts => ipc::Notice::PrConflicts,
            Cause::Dropped => ipc::Notice::PrDropped,
            Cause::Unmergeable => ipc::Notice::PrUnmergeable,
            Cause::Merged => ipc::Notice::PrMerged,
            Cause::AutoMerge => ipc::Notice::PrAutoMerge,
            Cause::ReadyToMerge => ipc::Notice::PrReadyToMerge,
        }
    }
}

/// The pull request a notice is about.
struct About<'a> {
    number: u64,
    url: &'a str,
    branch: &'a str,
    head: &'a str,
    base: &'a str,
    /// The names of the checks that failed at `head`.
    failed: &'a [String],
}

/// What is said, in bare facts. `detail` is the failing checks and a log's tail.
fn said(about: &About<'_>, cause: Cause, detail: &str) -> String {
    let mut out = match cause {
        Cause::ChecksFailing => format!(
            "#{} has a failed check at {}, and its run is still going. Look now, or wait: \
             Fleet tells you again when the run ends.",
            about.number,
            short(about.head)
        ),
        Cause::ChecksFailed => format!(
            "#{} failed its checks at {}.",
            about.number,
            short(about.head)
        ),
        Cause::Conflicts => format!("#{} conflicts with {}.", about.number, about.base),
        Cause::Dropped => format!("#{} left the merge queue.", about.number),
        Cause::Unmergeable => format!("#{} is unmergeable in the merge queue.", about.number),
        Cause::Merged => format!(
            "#{} merged into {}. all_done releases its slot and deletes its branch. \
             Never delete the branch by hand or ask the owner to: a job's \
             slot is parked when it ends, and its branch is kept.",
            about.number, about.base
        ),
        Cause::AutoMerge => format!(
            "Auto-merge is on for #{}: it merges into {} once its checks pass.",
            about.number, about.base
        ),
        Cause::ReadyToMerge => format!(
            "#{} is approved and its checks passed at {}: it is ready to merge into {}.",
            about.number,
            short(about.head),
            about.base
        ),
    };
    out.push_str(&format!("\n{}\nBranch: {}", about.url, about.branch));
    if !detail.is_empty() {
        out.push_str("\n\n");
        out.push_str(detail);
    }
    out
}

/// The row a notice a Job disputed is kept under, at no commit: it is not told that Job again for
/// that pull request, whatever commit it is at.
fn disputed_key(notice: ipc::Notice) -> String {
    format!("disputed:{}", notice.word())
}

/// The pull request a notice names: the first `#` and its number.
fn pull_named(text: &str) -> Option<u64> {
    text.split('#').skip(1).find_map(|rest| {
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        digits.parse().ok()
    })
}

pub fn short(commit: &str) -> &str {
    &commit[..commit.len().min(7)]
}

/// The failing checks, one line each with its log address.
fn failing_lines(checks: &[&FollowedCheck]) -> String {
    checks
        .iter()
        .map(|check| match &check.log_url {
            Some(url) => format!("{}: {}", check.name.as_written(), url.as_written()),
            None => check.name.as_written().to_string(),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

impl Fleet {
    /// Every served repository's pull requests, once an interval. Its own gate, beside main's.
    pub async fn pulls_told_when_due(self: &Arc<Self>) {
        let now = self.now();
        {
            let mut sweep = self.sweeping().lock().await;
            if let Some(last) = sweep.pulls_told_last.as_ref() {
                if elapsed(last, &now) < self.noticing().interval() {
                    return;
                }
            }
            sweep.pulls_told_last = Some(now);
        }
        for served in self.repositories().served() {
            self.pulls_told(&served).await;
        }
    }

    /// Read one repository's pull requests and tell each owner what changed. **Nothing here fails
    /// the turn**, and a forge that will not answer leaves everything as it was.
    pub async fn pulls_told(self: &Arc<Self>, served: &Served) {
        let began = self.now();
        let base = served.manifest().base().unwrap_or("the base").to_string();
        let root = served.root().to_string();
        // Before the forge is asked, which may not answer: the pool is local.
        self.slot_rows_followed(served).await;
        let gate = served.manifest().ci_gate().to_string();
        let list_gate = gate.clone();
        let listed = self
            .forge_asked(&root, move |vcs: &dyn crate::VersionControl, root: &str| {
                vcs.pull_list(root, &list_gate)
            })
            .await;
        let manifest_id = ipc::ManifestId::carried(served.manifest().id().as_str());
        let mut followed = match listed {
            Ok(followed) => followed,
            Err(why) => {
                // **The rows a Job holds are still read, one by one**: a list the forge times out on
                // would otherwise hold every row at its last reading, a red one through a push that
                // fixed it.
                let why = why.unwrap_or_else(|| "the forge did not answer".to_string());
                self.pull_reading_warned("the open pull requests were not listed", manifest_id.as_str(), why);
                self.pull_ledger_kept_current(&manifest_id, &root).await;
                return;
            }
        };
        // **The list carries no checks**, which a repository with hundreds open timed the forge out
        // on. The person's own by a known login, and those a Job holds, are read by number, checks
        // and all; the rest are told nothing that needs a check.
        let mine = self.mine_in(&root).await;
        let held = self.held_pulls(served).await;
        // **One heard live is its events' to read**, and the engine's every ten minutes besides: left
        // unread here, its queue last seen and its comments stay as its own reads left them.
        let live = self.heard_live().await;
        let mut read = Vec::new();
        let mut asked = 0;
        for pull in followed.iter_mut() {
            let author = pull.author.as_ref().map(|it| it.as_written());
            if (!held.contains(&pull.number) && !mine.knows(author)) || live.contains(&root, pull.number) {
                continue;
            }
            tokio::time::sleep(by_number_gap(asked)).await;
            asked += 1;
            let (gate, number) = (gate.clone(), pull.number);
            let one = self
                .forge_asked(&root, move |vcs: &dyn crate::VersionControl, root: &str| {
                    vcs.followed_pull(root, &gate, number)
                })
                .await;
            if let Some(one) = one {
                *pull = one;
                read.push(number);
            }
        }
        // The list stops at 100: a pull request someone holds that it left out is read by number.
        let listed: Vec<u64> = followed.iter().map(|pull| pull.number).collect();
        for number in held.into_iter().filter(|number| !listed.contains(number) && !live.contains(&root, *number)) {
            tokio::time::sleep(by_number_gap(asked)).await;
            asked += 1;
            let gate = gate.clone();
            let one = self
                .forge_asked(&root, move |vcs: &dyn crate::VersionControl, root: &str| {
                    vcs.followed_pull(root, &gate, number)
                })
                .await;
            read.extend(one.as_ref().map(|pull| pull.number));
            followed.extend(one);
        }
        let reading = self.pulls_reading(&root).await;
        let before = self
            .store()
            .lock()
            .await
            .pulls_seen_queued(&root)
            .unwrap_or_default();
        // **Only the person's own**: another author's pull request is nobody here's to tell.
        let mut queued = Vec::new();
        for pull in followed
            .iter()
            .filter(|pull| mine.owns(pull.author.as_ref().map(|it| it.as_written())))
        {
            // Unread, it has no checks to tell of, and the queue last seen keeps it as it was.
            let stays = if read.contains(&pull.number) {
                self.followed_told(served, &base, &before, pull).await
            } else {
                before.contains(&pull.number)
            };
            if stays {
                queued.push(pull.number);
            }
            if pull.queue != PullQueue::Outside {
                self.wire_told(served, pull).await;
            }
            if !live.contains(&root, pull.number) {
                self.comments_told(served, pull, &mine).await;
            }
        }
        let _ = self.store().lock().await.keep_pulls_queued(&root, &queued);
        self.merges_told(served, &base, &mine).await;
        self.pulls_attached(served, &followed).await;
        drop(reading);
        // A push to a Job's pull request runs the review tools its rule sets `on` `push`: `crate::check_triggers`.
        for pull in &followed {
            if let Some(head) = pull.head.as_deref() {
                self.check_head_seen(manifest_id.as_str(), pull.number, head).await;
            }
        }
        self.pull_ledger_kept_current(&manifest_id, &root).await;
        self.sweeping().lock().await.pulls_read.insert(manifest_id.as_str().to_string(), began);
        // **The merge line agrees with the rows just written**: its own visit comes round one
        // repository at a time, a minute or more behind them.
        self.notice_queue(served).await;
    }

    /// One repository's pull request reading, held while it reads and writes the queue last seen
    /// (`pulls_seen_queued`), **so a refresh and the pull reading never read it at once**.
    pub async fn pulls_reading(&self, root: &str) -> tokio::sync::OwnedMutexGuard<()> {
        let one = Arc::clone(self.sweeping().lock().await.pull_readings.entry(root.to_string()).or_default());
        one.lock_owned().await
    }

    /// One followed pull request of the person's own: the queue's bookkeeping, then its owners
    /// told. `before` is the queue last seen. **True where it stays in the queue last seen**:
    /// queued now, or a drop not yet told to everyone, looked at again next reading.
    pub async fn followed_told(
        self: &Arc<Self>,
        served: &Served,
        base: &str,
        before: &[u64],
        pull: &FollowedPull,
    ) -> bool {
        let queued = pull.queue != PullQueue::Outside;
        // Queued again: its next drop is news, though no commit was pushed between.
        if queued && !before.contains(&pull.number) {
            let key = Cause::Dropped.key();
            let root = served.root();
            let _ = self.store().lock().await.forget_pull_notices(root, pull.number, key);
        }
        let dropped = !queued && before.contains(&pull.number);
        let everyone = self.pull_told(served, base, pull, dropped).await;
        queued || (dropped && !everyone)
    }

    /// Tell the owners of one open pull request. **False where a drop out of the queue was not
    /// told to everyone.**
    async fn pull_told(
        self: &Arc<Self>,
        served: &Served,
        base: &str,
        pull: &FollowedPull,
        dropped: bool,
    ) -> bool {
        let Some(head) = pull.head.as_deref() else {
            return true;
        };
        let (url, branch) = (pull.url.as_written(), pull.branch.as_written());
        let failed: Vec<String> = pull
            .checks
            .iter()
            .filter(|check| check.state == CiState::Failed)
            .map(|check| check.name.as_written().to_string())
            .collect();
        let about = About {
            number: pull.number,
            url,
            branch,
            head,
            base,
            failed: &failed,
        };
        // Before anything is told at this commit: a notice sent below is at the commit kept here, and a
        // push is the commit moving, which is how a Job told of a red pull request is read to have fixed it.
        let _ = self.store().lock().await.keep_pull_head(served.root(), pull.number, head);
        // A push to a pull request that is open: the looks its Job kept are checked at the new head.
        self.pull_looks_told(served, pull.number, branch, head).await;
        // Auto-merge is told once a pull request, whatever commit it is at when it is turned on. A wait
        // the agent stated stays in his Needs you: Fleet refuses the one it writes, never takes one off.
        if pull.auto_merge {
            let once = About { head: "", ..about };
            for owner in self.holders_told_of(served, pull.number, branch, false).await {
                let mut none = None;
                self.told(served, &once, Cause::AutoMerge, &owner, || async { String::new() }, &mut none)
                    .await;
            }
        }
        self.auto_land_followed(served, pull, head).await;
        self.ready_told(served, &about, pull).await;
        // A conflict that cleared with no push: the base moved, and it is news if it returns.
        if !pull.conflicting {
            let key = Cause::Conflicts.key();
            let _ = self.store().lock().await.forget_pull_notices(served.root(), pull.number, key);
        }
        let mut causes = Vec::new();
        // **A run still going is told of a failure once, and told again when it ends.** A check
        // that hung is started again, which is no failure to look at.
        if pull.running() {
            if pull.checks.iter().any(|check| check.state == CiState::Failed && !check.hung) {
                causes.push(Cause::ChecksFailing);
            }
        } else if pull.failed() && !self.hung_started_again(served, pull, head).await {
            causes.push(Cause::ChecksFailed);
        }
        if pull.conflicting {
            causes.push(Cause::Conflicts);
        }
        if pull.queue == PullQueue::Unmergeable {
            causes.push(Cause::Unmergeable);
        }
        // A drop for want of a runner is put right, or called stuck, and told to nobody.
        if dropped && self.drop_judged(served, pull, head).await == crate::queue_watch::DropSaid::Tell {
            causes.push(Cause::Dropped);
        }
        let mut everyone = true;
        for cause in causes {
            let owners = self.owners_of(served, pull.number, branch, false).await;
            let ids: Vec<String> = owners.iter().map(|Owner::Session(id)| id.clone()).collect();
            let mut detail = None;
            for owner in &owners {
                if self
                    .told(
                        served,
                        &about,
                        cause,
                        owner,
                        || self.failure_detail(served, pull, head, cause, &ids),
                        &mut detail,
                    )
                    .await
                    == false
                    && cause == Cause::Dropped
                {
                    everyone = false;
                }
            }
        }
        everyone
    }

    /// A pull request that is approved, green and clear to merge is told to each owner whose Auto
    /// land is off, once a commit. With it on, Fleet merges the pull request and has nothing to wait for.
    async fn ready_told(self: &Arc<Self>, served: &Served, about: &About<'_>, pull: &FollowedPull) {
        if !pull.ready_to_merge() {
            return;
        }
        for owner in self.owners_of(served, pull.number, about.branch, false).await {
            let Owner::Session(id) = &owner;
            if self.auto_land_on(id).await {
                continue;
            }
            let mut none = None;
            self.told(served, about, Cause::ReadyToMerge, &owner, || async { String::new() }, &mut none).await;
        }
    }

    /// Whether this failure is a job that hung and was started again, so nothing is said. **Once
    /// a commit**: a second hang is a failure.
    async fn hung_started_again(&self, served: &Served, pull: &FollowedPull, head: &str) -> bool {
        let deciding: Vec<&FollowedCheck> = pull
            .checks
            .iter()
            .filter(|check| check.required && check.state == CiState::Failed)
            .collect();
        if deciding.is_empty() || !deciding.iter().all(|check| check.hung) {
            return false;
        }
        let root = served.root().to_string();
        let kept = self
            .store()
            .lock()
            .await
            .pull_notice_kept(&root, pull.number, head, RERUN, "fleet")
            .unwrap_or(true);
        if kept {
            return false;
        }
        let number = pull.number.to_string();
        let started = self
            .forge_asked(&root, move |vcs: &dyn crate::VersionControl, root: &str| {
                vcs.rerun_failed(root, &number)
            })
            .await
            .is_ok();
        if started {
            let now = self.now();
            let _ = self.store().lock().await.keep_pull_notice(
                &root,
                pull.number,
                head,
                RERUN,
                "fleet",
                &now,
            );
        }
        started
    }

    /// The failing checks and the tail of the first few logs, for a failure, and for a drop the
    /// queue's own: its run is on a commit of its own, and can fail what the pull request's skips.
    /// **A drop's failing tests are judged for `owners`** (`crate::flaky_tests`): each is waited on,
    /// claimed and fixed, or asked of the Job. Empty otherwise.
    async fn failure_detail(
        self: &Arc<Self>,
        served: &Served,
        pull: &FollowedPull,
        head: &str,
        cause: Cause,
        owners: &[String],
    ) -> String {
        match cause {
            Cause::ChecksFailing | Cause::ChecksFailed => {
                let failing: Vec<&FollowedCheck> = pull
                    .checks
                    .iter()
                    .filter(|check| check.state == CiState::Failed)
                    .collect();
                let (root, commit) = (served.root().to_string(), head.to_string());
                let runs = self
                    .forge_asked(&root, move |vcs: &dyn crate::VersionControl, root: &str| {
                        vcs.ci_runs_on(root, &commit)
                    })
                    .await
                    .unwrap_or_default();
                self.logs_told(served, failing_lines(&failing), &failing, &runs).await.0
            }
            Cause::Dropped => {
                let (detail, tests) = self.queue_failure_detail(served, pull.number).await;
                let judged = self.ejection_judged(served, pull.number, owners, &tests, &detail).await;
                [detail, judged].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join("\n\n")
            }
            _ => String::new(),
        }
    }

    /// What the queue's newest run for `number` failed, and the tests its logs name. Empty where it
    /// failed nothing or the forge would not say: a drop by hand is told bare.
    async fn queue_failure_detail(&self, served: &Served, number: u64) -> (String, Vec<String>) {
        let Some(base) = served.manifest().base().map(str::to_string) else {
            return (String::new(), Vec::new());
        };
        let root = served.root().to_string();
        let Some(tested) = self
            .forge_asked(&root, move |vcs: &dyn crate::VersionControl, root: &str| vcs.queue_commit_of(root, &base, number))
            .await
        else {
            return (String::new(), Vec::new());
        };
        let asked = tested.clone();
        let runs = self
            .forge_asked(&root, move |vcs: &dyn crate::VersionControl, root: &str| vcs.ci_runs_on(root, &asked))
            .await
            .unwrap_or_default();
        let failing: Vec<FollowedCheck> = runs
            .iter()
            .filter(|run| run.state == CiState::Failed)
            .map(|run| FollowedCheck {
                name: run.name.clone(),
                state: run.state,
                required: false,
                hung: false,
                log_url: run.log_url.clone(),
            })
            .collect();
        let failing: Vec<&FollowedCheck> = failing.iter().collect();
        if failing.is_empty() {
            return (String::new(), Vec::new());
        }
        let named = format!("The merge queue failed, at {}:\n{}", short(&tested), failing_lines(&failing));
        self.logs_told(served, named, &failing, &runs).await
    }

    /// `out`, then the tail of the first few failing checks' logs, from `runs`, and the tests those
    /// logs name as failing.
    async fn logs_told(
        &self,
        served: &Served,
        mut out: String,
        failing: &[&FollowedCheck],
        runs: &[adapter_traits::CiRun],
    ) -> (String, Vec<String>) {
        let root = served.root().to_string();
        let mut tests: Vec<String> = Vec::new();
        for check in failing.iter().take(LOGS_READ) {
            let Some(run) = runs.iter().find(|run| {
                run.state == CiState::Failed && run.name.as_written() == check.name.as_written()
            }) else {
                continue;
            };
            let run = run.clone();
            let Some(log) = self
                .forge_asked(&root, move |vcs: &dyn crate::VersionControl, root: &str| vcs.ci_log(root, &run))
                .await
            else {
                continue;
            };
            for test in checks_runner::failing_tests_in(log.as_written()) {
                if !tests.contains(&test) {
                    tests.push(test);
                }
            }
            let lines: Vec<&str> = log.as_written().lines().collect();
            let tail = &lines[lines.len().saturating_sub(TAIL_LINES)..];
            out.push_str(&format!(
                "\n\n{}:\n{}",
                check.name.as_written(),
                tail.join("\n")
            ));
        }
        (out, tests)
    }

    /// Pull requests that merged lately, told to the Sessions and Jobs that held them.
    pub async fn merges_told(self: &Arc<Self>, served: &Served, base: &str, mine: &Mine) {
        let root = served.root().to_string();
        let merged = self
            .sweeping()
            .lock()
            .await
            .merged
            .get(&root)
            .cloned()
            .unwrap_or_default();
        let now = self.now();
        for one in merged {
            let at = core_model::Timestamp::from_rfc3339(one.pull.merged_at.as_written());
            // A task a person linked this to is asked about, whoever opened the pull request.
            self.tasks_asked_by_linked_pull(served.manifest().id().as_str(), one.pull.number, one.pull.title.as_written()).await;
            // Whoever opened it, a merge is kept with its files: it is what makes a written section of the library stale.
            self.feature_pull_filed(served, one.pull.number, Some((one.pull.merged_at.as_written(), one.pull.commit.as_ref().map(|it| it.as_written()), one.pull.title.as_written()))).await;
            if !mine.owns(one.pull.author.as_ref().map(|it| it.as_written())) {
                continue;
            }
            // And the reports they were started on, in any repository, whether or not it has a backlog.
            self.reports_fixed_by_merge(
                served,
                one.pull.number,
                one.pull.title.as_written(),
                one.pull.url.as_written(),
                one.pull.merged_at.as_written(),
            )
            .await;
            // The same merge asks whether the project tasks the Job held are done.
            self.tasks_asked_by_merge(served, one.pull.number).await;
            // And may finish a sub project, whose orchestrator then asks Goal met?.
            self.orchestrators_told_of_merge(served, one.pull.number).await;
            if elapsed(&at, &now) > MERGE_IS_NEWS {
                continue;
            }
            let (url, branch) = (one.pull.url.as_written(), one.pull.branch.as_written());
            let about = About {
                number: one.pull.number,
                url,
                branch,
                head: "",
                base,
                failed: &[],
            };
            let owners = self.holders_told_of(served, one.pull.number, branch, true).await;
            for owner in owners {
                let mut none = None;
                self.told(
                    served,
                    &about,
                    Cause::Merged,
                    &owner,
                    || async { String::new() },
                    &mut none,
                )
                .await;
            }
            self.slots_told_of_merge(served, one.pull.number, branch).await;
            let commit = one.pull.commit.as_ref().map(|it| it.as_written());
            self.wire_told_of_merge(served, one.pull.number, branch, commit).await;
        }
    }

    /// A Job disputed Fleet's notice `text`, sent as the notice `word`. **Where it was a pull
    /// request's, that notice is not told the Job again for that pull request.** Anything else is
    /// the dispute's alone.
    pub async fn pull_notice_disputed(&self, session: &str, word: &str, text: &str) {
        let Some(cause) = Cause::ALL.into_iter().find(|cause| cause.notice().word() == word) else {
            return;
        };
        let Some(number) = pull_named(text) else {
            return;
        };
        let manifest = self.store().lock().await.hosting(session).ok().flatten().map(|it| it.manifest_id);
        let Some(served) = manifest.and_then(|id| self.repositories().serving(&id)) else {
            return;
        };
        let (now, recipient) = (self.now(), Owner::Session(session.to_string()).key());
        let key = disputed_key(cause.notice());
        let _ = self.store().lock().await.keep_pull_notice(served.root(), number, "", &key, &recipient, &now);
    }

    /// Tell one owner, unless it was told. **True where it is settled**: told now, told before,
    /// or nothing to be done for it. `detail` is read once for all the owners of a pull request.
    async fn told<F, Fut>(
        self: &Arc<Self>,
        served: &Served,
        about: &About<'_>,
        cause: Cause,
        owner: &Owner,
        detail: F,
        read: &mut Option<String>,
    ) -> bool
    where
        F: FnOnce() -> Fut,
        Fut: std::future::Future<Output = String>,
    {
        let root = served.root().to_string();
        let (keys, recipient) = (cause.keys(about.failed), owner.key());
        let kept = {
            let mut store = self.store().lock().await;
            let disputed = disputed_key(cause.notice());
            if store.pull_notice_kept(&root, about.number, "", &disputed, &recipient).unwrap_or(false) {
                return true;
            }
            let held: Vec<bool> = keys
                .iter()
                .map(|key| store.pull_notice_kept(&root, about.number, about.head, key, &recipient).unwrap_or(true))
                .collect();
            // A failure kept before its checks' names were: told, and its names kept now.
            let unnamed = cause == Cause::ChecksFailed && held[0] && !held[1];
            if unnamed {
                let now = self.now();
                for key in &keys[1..] {
                    let _ = store.keep_pull_notice(&root, about.number, about.head, key, &recipient, &now);
                }
            }
            unnamed || held.iter().all(|it| *it)
        };
        if kept {
            return true;
        }
        if read.is_none() {
            *read = Some(detail().await);
        }
        let text = said(about, cause, read.as_deref().unwrap_or_default());
        // Only a merge is a fact that settles an item whose act approves that pull request.
        let settling = cause == Cause::Merged;
        let done = match owner {
            Owner::Session(id) if settling => {
                let mut text = text.clone();
                for taken in self.waits_taken_off(id, about.number).await {
                    text.push_str(&format!("\nTaken off Needs you: {taken}"));
                }
                matches!(self.told_news_by_fleet(id, &text, cause.notice()).await, Ok(true))
            }
            Owner::Session(id) => {
                matches!(self.told_by_fleet(id, &text, cause.notice()).await, Ok(true))
            }
        };
        if done {
            let now = self.now();
            let mut store = self.store().lock().await;
            for key in &keys {
                let _ = store.keep_pull_notice(&root, about.number, about.head, key, &recipient, &now);
            }
        }
        done
    }
}
