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

use api::{Issues, Refusal};
use ipc::{ManifestId, RankedIssue, RankedIssues, RankedPull};
use crate::daemon::Fleet;

pub use fleet_feature_library::ranking::*;

impl Fleet {
    /// `list_ranked_issues`: by features, then in the librarian's order where it ranked them.
    pub async fn ranked_issues_read(&self, project: String) -> Result<RankedIssues, Refusal> {
        let mut ranked = self.ranked_by_features(project).await?;
        if let Some(ranking) = self.feature_library().asks().ranking(&ranked.project) {
            super::asking_rank::apply(&ranking, &mut ranked.might_pick_up, &mut ranked.might_be_interested);
            ranked.by_librarian = Some(ranking.at);
        }
        Ok(ranked)
    }

    /// The might-lists ranked by features. **A repository whose tracker would not answer is left out** while another did,
    /// and the first refusal is the answer only where none did.
    pub(super) async fn ranked_by_features(&self, project: String) -> Result<RankedIssues, Refusal> {
        let held = self.project_held(&project).await?;
        let members: Vec<String> = held.repositories().into_iter().map(|member| member.as_str().to_string()).collect();
        let mut listed: Vec<(Option<ManifestId>, ipc::TrackedIssue)> = Vec::new();
        let mut fetched: Option<ipc::Instant> = None;
        let mut oldest = |at: ipc::Instant| {
            if fetched.as_ref().is_none_or(|one| at.as_str() < one.as_str()) {
                fetched = Some(at);
            }
        };
        if held.values().tracker.is_some() {
            let list = self.project_issues_listed(project.clone(), false).await?;
            oldest(list.fetched_at);
            listed.extend(list.issues.into_iter().map(|issue| (None, issue)));
        } else {
            let mut refused: Option<Refusal> = None;
            let mut answered = false;
            for member in members.iter().filter(|member| self.repositories().serving(member).is_some()) {
                let manifest = ManifestId::carried(member);
                match self.list_issues(manifest.clone(), false).await {
                    Ok(list) => {
                        answered = true;
                        oldest(list.fetched_at);
                        listed.extend(list.issues.into_iter().map(|issue| (Some(manifest.clone()), issue)));
                    }
                    Err(refusal) => refused = refused.or(Some(refusal)),
                }
            }
            if let (false, Some(refusal)) = (answered, refused) {
                return Err(refusal);
            }
        }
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
        Ok(RankedIssues { project, days: DAYS, fetched_at: fetched, might_pick_up, might_be_interested, by_librarian: None })
    }
}
