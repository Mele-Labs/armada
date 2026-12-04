//! The issues he might pick up and the pull requests he might be interested in: each mapped to the features it touches
//! and ranked by how many of the owner's Jobs worked on those features lately. `docs/concepts/feature-catalog.md`,
//! *Ranking the issues he might pick up*.
//!
//! **No model and no forge call of its own.** The issue lists are the ones the tracker was last read for, the pull
//! requests are the ones the review lists left with their files, and the Jobs are what the library recorded. The first
//! half of this file needs no Fleet: what a row matches, which Jobs count, and the order the rows go in.
//!
//! **Fleet's half.** `fleet_feature_library::ranking` has what needs only the store; what stays here reaches a hosted Session, a model, the forge,
//! a repository or a project's session.

use std::time::Duration;

use adapter_traits::NotTracked;
use api::Refusal;
use ipc::{ManifestId, RankedIssue, RankedIssues, RankedPull, TrackerToken, UnansweredTracker, WireError};
use crate::daemon::Fleet;
use crate::tracking::UNREADABLE;

pub use fleet_feature_library::ranking::*;

/// The longest one tracker's read is waited for before the lists are answered without it. **Well inside the thirty
/// seconds Bridge waits**, so one slow repository leaves a partial answer and not an empty block.
pub const TRACKER_WITHIN: Duration = Duration::from_secs(12);

/// What the issue lists were read as: the issues by repository, the oldest read, and each tracker that did not answer.
#[derive(Default)]
struct Listed {
    issues: Vec<(Option<ManifestId>, ipc::TrackedIssue)>,
    fetched: Option<ipc::Instant>,
    needs_token: Vec<TrackerToken>,
    unanswered: Vec<UnansweredTracker>,
    /// Whether any tracker answered.
    answered: bool,
    /// Fleet's own refusal of the first read it refused.
    refused: Option<Refusal>,
}

impl Listed {
    fn add(&mut self, manifest_id: Option<ManifestId>, fetched_at: ipc::Instant, issues: Vec<ipc::TrackedIssue>) {
        self.answered = true;
        if self.fetched.as_ref().is_none_or(|one| fetched_at.as_str() < one.as_str()) {
            self.fetched = Some(fetched_at);
        }
        self.issues.extend(issues.into_iter().map(|issue| (manifest_id.clone(), issue)));
    }

    /// What `tracker` said, as a token to keep where that is why and as a tracker that did not answer where not.
    fn not(&mut self, manifest_id: Option<ManifestId>, tracker: Option<&str>, not: NotTracked) {
        match (not.needs_token, tracker) {
            (Some(needed), Some(tracker)) => {
                if !self.needs_token.iter().any(|one| one.tracker == tracker) {
                    self.needs_token.push(TrackerToken { tracker: tracker.to_string(), how: needed.how, url: needed.url });
                }
            }
            _ => self.unanswered.push(UnansweredTracker { manifest_id, said: format!("{} did not happen: {}", not.doing, not.said) }),
        }
    }

    fn late(&mut self, manifest_id: Option<ManifestId>, within: Duration) {
        let said = format!("The tracker did not answer within {} seconds", within.as_secs());
        self.unanswered.push(UnansweredTracker { manifest_id, said });
    }
}

impl Fleet {
    /// `list_ranked_issues`: by features, then in the librarian's order where it ranked them.
    pub async fn ranked_issues_read(&self, project: String) -> Result<RankedIssues, Refusal> {
        self.ranked_issues_within(project, TRACKER_WITHIN).await
    }

    /// [`Fleet::ranked_issues_read`], each tracker waited for `within`: a test's own bound.
    pub async fn ranked_issues_within(&self, project: String, within: Duration) -> Result<RankedIssues, Refusal> {
        let mut ranked = self.ranked_by_features(project, within).await?;
        if let Some(ranking) = self.feature_library().asks().ranking(&ranked.project) {
            super::asking_rank::apply(&ranking, &mut ranked.might_pick_up, &mut ranked.might_be_interested);
            ranked.by_librarian = Some(ranking.at);
        }
        Ok(ranked)
    }

    /// The might-lists ranked by features. **Each repository's tracker is read at once and waited for `within`**, and one
    /// that did not answer is left out and named in `unanswered` while another did. **A tracker that lacks this Mac's
    /// token is `needs_token`**, never a failure. The first refusal is the answer only where nothing answered and no
    /// token is wanted.
    pub(super) async fn ranked_by_features(&self, project: String, within: Duration) -> Result<RankedIssues, Refusal> {
        let held = self.project_held(&project).await?;
        let members: Vec<String> = held.repositories().into_iter().map(|member| member.as_str().to_string()).collect();
        let mut listed = Listed::default();
        if let Some(named) = held.values().tracker.as_ref() {
            match tokio::time::timeout(within, self.project_issues_or_not(project.clone(), false)).await {
                Ok(Ok(Ok(list))) => listed.add(None, list.fetched_at, list.issues),
                Ok(Ok(Err(not))) => listed.not(None, named.provider.as_deref(), not),
                Ok(Err(refusal)) => return Err(refusal),
                Err(_) => listed.late(None, within),
            }
        } else {
            let mut seen = std::collections::BTreeSet::new();
            let reads = members.iter().filter(|member| seen.insert(member.as_str())).filter_map(|member| {
                let served = self.repositories().serving(member)?;
                let tracker = crate::tracking::choice_of(served.manifest()).provider().map(str::to_string);
                let manifest = ManifestId::carried(member);
                Some(async move {
                    let read = tokio::time::timeout(within, self.issues_or_not(manifest.clone())).await;
                    (manifest, tracker, read)
                })
            });
            for (manifest, tracker, read) in futures_util::future::join_all(reads).await {
                match read {
                    Ok(Ok(Ok(list))) => listed.add(Some(manifest), list.fetched_at, list.issues),
                    Ok(Ok(Err(not))) => listed.not(Some(manifest), tracker.as_deref(), not),
                    Ok(Err(refusal)) => listed.refused = listed.refused.take().or(Some(refusal)),
                    Err(_) => listed.late(Some(manifest), within),
                }
            }
        }
        if !listed.answered && listed.needs_token.is_empty() {
            if let Some(refusal) = listed.refused.take() {
                return Err(refusal);
            }
            if let Some(first) = listed.unanswered.first() {
                return Err(Refusal::Fault(WireError::raised(UNREADABLE, first.said.clone(), self.run_id())));
            }
        }
        let Listed { issues: listed, fetched, needs_token, unanswered, .. } = listed;
        let mine = self.owner_logins().await;
        let now = self.now().epoch_millis().unwrap_or(0);
        let (loaded, pulls, times) = {
            let store = self.store().lock().await;
            let loaded = super::reading::Loaded::read(&store, &project).map_err(|why| self.ledger_fault(why))?;
            let mut pulls = store.open_pulls_kept().map_err(|why| self.ledger_fault(why))?;
            pulls.retain(|pull| members.contains(&pull.manifest_id));
            let times = store.feature_job_times(&project).map_err(|why| self.ledger_fault(why))?;
            (loaded, pulls, times)
        };
        let recent = recent_jobs(&times, now);
        let ground = Ground { map: &loaded.map, recent: &recent, pulls: &pulls };
        let mut might_pick_up: Vec<RankedIssue> = listed
            .into_iter()
            .filter(|(_, issue)| pickable(issue))
            .map(|(manifest_id, issue)| {
                let (features, jobs) = ground.issue(manifest_id.as_ref().map(ManifestId::as_str), &issue);
                RankedIssue { manifest_id, issue, features, jobs, why: None }
            })
            .collect();
        order_issues(&mut might_pick_up);
        // Nobody can be called somebody else without knowing who he is.
        let mut might_be_interested: Vec<RankedPull> = match mine.login() {
            None => Vec::new(),
            Some(_) => pulls
                .iter()
                .filter(|pull| !mine.knows(Some(&pull.author)))
                .map(|pull| {
                    let (features, jobs) = ground.pull(pull);
                    RankedPull {
                        manifest_id: ManifestId::carried(&pull.manifest_id),
                        repository: pull.repository.clone(),
                        number: pull.number,
                        title: pull.title.clone(),
                        author: pull.author.clone(),
                        draft: pull.draft,
                        features,
                        jobs,
                        why: None,
                    }
                })
                .collect(),
        };
        order_pulls(&mut might_be_interested);
        Ok(RankedIssues { project, days: DAYS, fetched_at: fetched, might_pick_up, might_be_interested, by_librarian: None, needs_token, unanswered })
    }
}
