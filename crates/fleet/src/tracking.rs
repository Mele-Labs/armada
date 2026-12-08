//! A repository's open issues, read from its tracker for Bridge to choose
//! from. #91, `docs/concepts/tracker.md`.
//!
//! **Read on ask and held five minutes, never polled.** Nobody reads the list
//! while Bridge is not showing it, so a timer would spend the forge's rate
//! limit on nothing; a person who wants it newer presses refresh.
//!
//! **A view.** Listing makes no Session and writes nothing; the owner's call of
//! 11 Oct 2026. What is written back on an issue is `crate::writing_back`.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use adapter_traits::{
    LinkLookup, LinkedPullRequestState, OpenIssue, ReadIssue, Tracker, TrackerChoice,
};
use api::{Issues, Refusal};
use core_model::Timestamp;
use ipc::{
    InstallTool, InstalledTool, Instant, IssueComment, IssueField, IssueList, IssueQueries, IssueRead, IssueReference, IssueState,
    LinkedPullRequest, ManifestId, SaveIssueQuery, SavedIssueQuery, SearchIssues, TrackedIssue, WireError,
    WriteIssueQuery, WrittenIssueQuery,
};
use store::HolderKind;

use crate::clock::elapsed;
use crate::daemon::Fleet;

/// How long a list read from the tracker is answered again without asking.
pub const HELD_FOR: Duration = Duration::from_secs(5 * 60);

/// The tracker would not answer and nothing is held. A 500: asking again is reasonable.
pub const UNREADABLE: &str = "fleet.issues_unreadable";

/// What the tracker said it could not do, as an error. **A missing program is also a field**,
/// `missing_tool`, so Bridge offers the install without reading a sentence. **A program with no
/// project to work on is `needs_setup`**, and offers the setup the same way.
pub fn not_tracked(run_id: ipc::RunId, code: &'static str, not: &adapter_traits::NotTracked) -> WireError {
    let error = WireError::raised(code, format!("{} did not happen: {}", not.doing, not.said), run_id);
    let error = match &not.missing {
        Some(tool) => error.with_field("missing_tool", ipc::WireValue::Str(tool.clone())),
        None => error,
    };
    match &not.needs_setup {
        Some(tool) => error.with_field("needs_setup", ipc::WireValue::Str(tool.clone())),
        None => error,
    }
}

/// The tracker has no issue by that reference, or the number is a pull request's. A 404.
pub const NO_SUCH_ISSUE: &str = "fleet.no_such_issue";

/// What was last read from each repository's tracker. **In memory**: a list is the tracker's, and is read again after
/// a restart; what was *said* on an issue is the store's.
pub struct Tracking {
    lists: std::sync::Mutex<BTreeMap<String, Held>>,
    /// What Autopilot's pass remembers about these lists between intervals. #2092.
    pub autopilot: crate::autopilot::Remembered,
    /// Each backlog Fleet syncs, by root — `crate::backlog_syncing`.
    pub keepings: crate::backlog_syncing::Keepings,
    /// Issues linked in a project and read one by one, being off the open list — `crate::projects`.
    pub reads: crate::projects::IssueReads,
    /// Pull requests linked to a task in a project and read one by one — `crate::projects`.
    pub pulls: crate::projects::PullReads,
}

#[derive(Clone)]
pub struct Held {
    pub fetched_at: Timestamp,
    pub issues: Vec<OpenIssue>,
}

impl Tracking {
    pub fn new() -> Tracking {
        Tracking {
            lists: std::sync::Mutex::new(BTreeMap::new()),
            autopilot: crate::autopilot::Remembered::default(),
            keepings: crate::backlog_syncing::Keepings::new(),
            reads: crate::projects::IssueReads::default(),
            pulls: crate::projects::PullReads::default(),
        }
    }

    /// Drop the list held for `manifest`, so the next one is read again: a sync moved its copy.
    pub fn forget(&self, manifest: &str) {
        self.lists.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(manifest);
    }

    pub fn held(&self, manifest: &str) -> Option<Held> {
        self.lists
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(manifest)
            .cloned()
    }

    pub fn keep(&self, manifest: &str, held: Held) {
        self.lists
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(manifest.to_string(), held);
    }
}

/// What a Manifest chose, as the seam takes it. **No `tracker:` is the forge's own**, which is
/// what every repository had before the key existed.
pub fn choice_of(manifest: &config::Manifest) -> TrackerChoice {
    match manifest.tracker() {
        Some(block) => TrackerChoice::named(block.provider(), block.keys()),
        None => TrackerChoice::of_the_forge(),
    }
}

/// An issue's fields on the wire.
fn fields_of(fields: &[adapter_traits::IssueField]) -> Vec<IssueField> {
    fields
        .iter()
        .map(|field| IssueField {
            name: field.name.clone(),
            values: field.values.iter().map(|one| one.as_written().to_string()).collect(),
        })
        .collect()
}

/// The Jobs holding each issue of one repository and their open pull requests, by the ledger's target for it.
#[derive(Clone, Debug, Default)]
pub struct Holders {
    /// The Jobs holding each issue, by its reference.
    pub jobs: BTreeMap<String, Vec<String>>,
    /// The open pull requests working each issue, by its reference: those its row names, and the holding
    /// Job's own where it claimed the issue. **Fleet's own record of who works what**, so a tracker that
    /// keeps no pull requests, as beads, still shows the one working an issue.
    pub pulls: BTreeMap<String, Vec<LinkedPullRequest>>,
}

impl Holders {
    /// `other`'s holders and pull requests added to these, each list sorted and without repeats.
    pub fn joined(&mut self, other: Holders) {
        for (issue, jobs) in other.jobs {
            let held = self.jobs.entry(issue).or_default();
            held.extend(jobs);
            held.sort_unstable();
            held.dedup();
        }
        for (issue, pulls) in other.pulls {
            let held = self.pulls.entry(issue).or_default();
            held.extend(pulls);
            held.sort_by_key(|one| one.number);
            held.dedup_by_key(|one| one.number);
        }
    }
}

fn holders_at(holders: &Holders, reference: &str) -> Vec<String> {
    IssueReference::read(reference)
        .and_then(|issue| holders.jobs.get(issue.as_str()).cloned())
        .unwrap_or_default()
}

fn pulls_at(holders: &Holders, reference: &str) -> Vec<LinkedPullRequest> {
    IssueReference::read(reference)
        .and_then(|issue| holders.pulls.get(issue.as_str()).cloned())
        .unwrap_or_default()
}

/// A Job's `pr` row as a linked pull request, where the forge said it is still open.
fn held_pull(row: &store::KeptAttachment) -> Option<LinkedPullRequest> {
    let detail = |key: &str| row.detail.get(key).cloned().unwrap_or_default();
    if !matches!(row.detail.get("state").map(String::as_str), Some("open" | "draft")) {
        return None;
    }
    Some(LinkedPullRequest {
        number: row.target.parse().ok()?,
        title: detail("title"),
        url: detail("address"),
        state: ipc::LinkedPullRequestState::Open,
    })
}

/// One issue on the wire.
pub fn tracked(issue: &OpenIssue, holders: &Holders) -> TrackedIssue {
    let url = issue.url.as_written().to_string();
    let author = issue.author.as_written().trim();
    TrackedIssue {
        reference: issue.reference.clone(),
        title: issue.title.as_written().to_string(),
        url,
        labels: issue.labels.iter().map(|one| one.as_written().to_string()).collect(),
        assignees: issue
            .assignees
            .iter()
            .map(|one| one.as_written().to_string())
            .collect(),
        updated_at: Instant::carried(issue.updated_at.clone()),
        excerpt: issue.excerpt.as_written().to_string(),
        linked_pull_request: issue.linked_pull_request || !pulls_at(holders, &issue.reference).is_empty(),
        author: (!author.is_empty()).then(|| author.to_string()),
        state: if issue.closed { IssueState::Closed } else { IssueState::Open },
        fields: fields_of(&issue.fields),
        holders: holders_at(holders, &issue.reference),
    }
}

/// One issue read whole, on the wire.
fn read_whole(issue: ReadIssue, holders: &Holders) -> IssueRead {
    let written = |one: &adapter_traits::FromOutside| one.as_written().to_string();
    let held_pulls = pulls_at(holders, &issue.reference);
    let holders = holders_at(holders, &issue.reference);
    IssueRead {
        reference: issue.reference,
        title: written(&issue.title),
        url: written(&issue.url),
        state: match issue.closed {
            true => IssueState::Closed,
            false => IssueState::Open,
        },
        body: written(&issue.body),
        author: written(&issue.author),
        opened_at: Instant::carried(issue.opened_at),
        labels: issue.labels.iter().map(written).collect(),
        assignees: issue.assignees.iter().map(written).collect(),
        comments: issue
            .comments
            .iter()
            .map(|one| IssueComment {
                author: written(&one.author),
                at: Instant::carried(one.at.clone()),
                body: written(&one.body),
            })
            .collect(),
        linked_pull_requests: issue
            .linked_pull_requests
            .iter()
            .map(|one| LinkedPullRequest {
                number: one.number,
                title: written(&one.title),
                url: written(&one.url),
                state: match one.state {
                    LinkedPullRequestState::Open => ipc::LinkedPullRequestState::Open,
                    LinkedPullRequestState::Merged => ipc::LinkedPullRequestState::Merged,
                    LinkedPullRequestState::Closed => ipc::LinkedPullRequestState::Closed,
                },
            })
            .chain(held_pulls.into_iter().filter(|held| !issue.linked_pull_requests.iter().any(|one| one.number == held.number)))
            .collect(),
        fields: fields_of(&issue.fields),
        holders,
    }
}

impl Fleet {
    /// The tracker `served`'s Manifest chose. Cloned, because every call to it
    /// runs off the async thread.
    pub fn tracker_of(&self, served: &crate::repositories::Served) -> Arc<dyn Tracker + Send + Sync> {
        self.trackers().tracker(&choice_of(served.manifest()))
    }

    /// What writes to the tracker `served`'s Manifest chose, where it is one Fleet writes to.
    pub fn backlog_of(&self, served: &crate::repositories::Served) -> Option<Arc<dyn adapter_traits::Backlog + Send + Sync>> {
        self.trackers().backlog(&choice_of(served.manifest()))
    }

    /// What reads a link into the tracker `served`'s Manifest chose.
    pub fn links_of(&self, served: &crate::repositories::Served) -> Arc<dyn LinkLookup + Send + Sync> {
        self.trackers().links(&choice_of(served.manifest()))
    }

    /// The list as the wire carries it.
    pub async fn issue_list(
        &self,
        manifest_id: ManifestId,
        held: Held,
        stale: Option<String>,
    ) -> Result<IssueList, Refusal> {
        let holders = self.issue_holders(&manifest_id).await?;
        Ok(IssueList {
            manifest_id,
            fetched_at: Instant::carried(held.fetched_at.as_str()),
            issues: held.issues.iter().map(|one| tracked(one, &holders)).collect(),
            stale,
            left_out: None,
        })
    }

    /// The Jobs holding each issue of the repository, and the open pull requests working it, read off the
    /// ledger once, whichever tracker the issues are on. **Standing rows only**: a Job that gave an issue
    /// back no longer works it, and a pull request that merged or closed no longer works one.
    pub async fn issue_holders(&self, manifest_id: &ManifestId) -> Result<Holders, Refusal> {
        let (issues, pulls) = {
            let store = self.store().lock().await;
            let rows = |kind| store.standing_of_kind(kind, manifest_id.as_str()).map_err(|why| self.ledger_fault(why));
            (rows(crate::session_issues::ISSUE)?, rows(crate::pull_requesting::PR)?)
        };
        let of_jobs = |row: &store::KeptAttachment| row.holder.kind == HolderKind::Session;
        let open: Vec<(&str, LinkedPullRequest)> =
            pulls.iter().filter(|row| of_jobs(row)).filter_map(|row| Some((row.holder.id.as_str(), held_pull(row)?))).collect();
        let mut found = Holders::default();
        for row in issues.iter().filter(|row| of_jobs(row)) {
            // The pull requests its row names, and the Job's own where it claimed the issue: one it only
            // filed is not what its pull requests work.
            let named = crate::session_issues::pull_requests_named(row.detail.get(crate::session_issues::PULL_REQUESTS));
            let claimed = row.detail.contains_key(crate::session_issues::CLAIMED);
            let working = open
                .iter()
                .filter(|(job, pull)| named.contains(&pull.number) || (claimed && *job == row.holder.id))
                .map(|(_, pull)| pull.clone());
            found.pulls.entry(row.target.clone()).or_default().extend(working);
            found.jobs.entry(row.target.clone()).or_default().push(row.holder.id.clone());
        }
        let mut holders = Holders::default();
        holders.joined(found);
        holders.pulls.retain(|_, pulls| !pulls.is_empty());
        Ok(holders)
    }
}

impl Issues for Fleet {
    async fn list_issues(
        &self,
        manifest_id: ManifestId,
        refresh: bool,
    ) -> Result<IssueList, Refusal> {
        let (held, stale) = self.held_or_read(&manifest_id, refresh).await?;
        self.issue_list(manifest_id, held, stale).await
    }

    async fn search_issues(&self, manifest_id: ManifestId, search: SearchIssues) -> Result<IssueList, Refusal> {
        self.issues_searched(manifest_id, search).await
    }

    async fn list_issue_queries(&self, manifest_id: ManifestId) -> Result<IssueQueries, Refusal> {
        self.issue_queries_read(manifest_id).await
    }

    async fn write_issue_query(
        &self,
        manifest_id: ManifestId,
        write: WriteIssueQuery,
    ) -> Result<WrittenIssueQuery, Refusal> {
        self.issue_query_written(manifest_id, write).await
    }

    async fn save_issue_query(
        &self,
        manifest_id: ManifestId,
        save: SaveIssueQuery,
    ) -> Result<SavedIssueQuery, Refusal> {
        self.issue_query_saved(manifest_id, save).await
    }

    async fn install_tool(&self, manifest_id: ManifestId, install: InstallTool) -> Result<InstalledTool, Refusal> {
        self.tool_installed(manifest_id, install).await
    }

    async fn forget_issue_query(&self, manifest_id: ManifestId, id: String) -> Result<IssueQueries, Refusal> {
        self.issue_query_forgotten(manifest_id, id).await
    }

    /// **Read from the tracker each time**: it is for an issue the held list does not have, which
    /// is closed or not an issue, and a person pressing it wants what is there now.
    async fn get_issue(&self, manifest_id: ManifestId, reference: String) -> Result<IssueRead, Refusal> {
        let served = self.served_named(Some(&manifest_id))?;
        let tracker = self.tracker_of(&served);
        let root = served.root().to_string();
        let asked = reference.clone();
        let read = tokio::task::spawn_blocking(move || tracker.read_issue(&root, &asked))
            .await
            .unwrap_or_else(|panicked| {
                Err(adapter_traits::NotTracked::of(
                    "reading the issue",
                    panicked.to_string(),
                ))
            });
        match read {
            Ok(Some(issue)) => Ok(read_whole(issue, &self.issue_holders(&manifest_id).await?)),
            Ok(None) => Err(Refusal::NotFound(WireError::raised(
                NO_SUCH_ISSUE,
                format!("The tracker has no issue {reference}"),
                self.run_id(),
            ))),
            Err(not) => Err(Refusal::Fault(not_tracked(self.run_id(), UNREADABLE, &not))),
        }
    }
}

impl Fleet {
    /// The open issues as Fleet holds them, read again where they are old: Autopilot picks from
    /// the same list Bridge shows, and with the same five minutes. #2092.
    pub async fn open_issues(&self, manifest_id: &ManifestId) -> Result<Vec<OpenIssue>, Refusal> {
        Ok(self.held_or_read(manifest_id, false).await?.0.issues)
    }

    /// What is held, or a fresh read, and why an older list was answered where one was.
    async fn held_or_read(
        &self,
        manifest_id: &ManifestId,
        refresh: bool,
    ) -> Result<(Held, Option<String>), Refusal> {
        let served = self.served_named(Some(manifest_id))?;
        let now = self.now();
        let held = self.tracking().held(manifest_id.as_str());
        if let Some(held) = held.as_ref().filter(|_| !refresh) {
            if elapsed(&held.fetched_at, &now) < HELD_FOR {
                return Ok((held.clone(), None));
            }
        }
        let tracker = self.tracker_of(&served);
        let root = served.root().to_string();
        let read = tokio::task::spawn_blocking(move || tracker.open_issues(&root))
            .await
            .unwrap_or_else(|panicked| {
                Err(adapter_traits::NotTracked::of(
                    "listing the open issues",
                    panicked.to_string(),
                ))
            });
        match (read, held) {
            (Ok(issues), _) => {
                let fresh = Held {
                    fetched_at: now,
                    issues,
                };
                self.tracking().keep(manifest_id.as_str(), fresh.clone());
                Ok((fresh, None))
            }
            (Err(not), Some(held)) => {
                let said = format!("{} did not happen: {}", not.doing, not.said);
                Ok((held, Some(said)))
            }
            (Err(not), None) => Err(Refusal::Fault(not_tracked(self.run_id(), UNREADABLE, &not))),
        }
    }
}
