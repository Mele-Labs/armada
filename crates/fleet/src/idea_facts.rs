//! What Fleet sees that moves an idea. `docs/practices/protocol/projects.md`, *Ideas*.
//!
//! Each fact is one hook at the place Fleet learns it: a quiz round answered, a plan approved, a pull request a Job holds
//! read as open, a merge found in the build he runs, a UAT round signed off. The store does the moving, and does it
//! **forward only**: it never moves an idea back, past a stage he set by hand later than the fact, or on a fact he took
//! back. The three facts the Job's own run makes (started, finished, let go) and a merge are in `project_holds`.

use ipc::{CaseOwner, CaseResult, IdeaLink, IdeaStage, ManifestId, SessionId, StageFact, UatRound};
use store::{AttachmentState, Holder, HolderKind};

use crate::daemon::Fleet;
use crate::project_ideas::{link_kept, stage_kept};

/// The owner of a case link, and the case, from the key a link is kept by.
fn case_of(key: &str) -> Option<(CaseOwner, String)> {
    match ipc::decode::<IdeaLink>("an idea link", key.as_bytes()).ok()? {
        IdeaLink::Case { owner, case, .. } => Some((owner, case)),
        _ => None,
    }
}

/// Whether the round has the case `owner` names run and passed.
fn passed_in(round: &UatRound, owner: &CaseOwner, case: &str) -> bool {
    round.cases.iter().any(|one| {
        let owned = match owner {
            CaseOwner::Feature { slug } => one.feature.as_deref() == Some(slug.as_str()),
            CaseOwner::SubProject { id } => one.feature.is_none() && round.sub_project.as_deref() == Some(id.as_str()),
        };
        owned && one.case == case && !one.trimmed && one.latest.as_ref().is_some_and(|run| run.result == CaseResult::Passed)
    })
}

impl Fleet {
    /// Each of `ids` the `fact` moves to `to`, and his projects published where any moved. The ids that moved.
    pub(crate) async fn ideas_moved_on(&self, ids: Vec<String>, to: IdeaStage, fact: &StageFact) -> Vec<String> {
        if ids.is_empty() {
            return ids;
        }
        let text = ipc::encode(fact).unwrap_or_default();
        let at = self.now().as_str().to_string();
        let edited = self.edited_now();
        let moved = self.store().lock().await.move_ideas_on_fact(&ids, stage_kept(to), &text, &at, edited);
        let moved = match moved {
            Ok(moved) => moved,
            Err(why) => {
                self.warned("ideas were not moved on a fact", format!("{why:?}"));
                return Vec::new();
            }
        };
        if !moved.is_empty() {
            self.projects_published().await;
        }
        moved
    }

    /// The ideas a Job is about: those it holds and those linked to it.
    async fn ideas_of_job(&self, session: &str) -> Vec<String> {
        let key = link_kept(&IdeaLink::Job { session_id: SessionId::carried(session), title: None }).key;
        self.store().lock().await.ideas_of_job(session, &key).unwrap_or_default()
    }

    /// A quiz round of `session` was answered: the ideas it is about are being shaped.
    pub async fn ideas_shaped_by_quiz(&self, session: &str) {
        let ids = self.ideas_of_job(session).await;
        self.ideas_moved_on(ids, IdeaStage::Shaping, &StageFact::Quiz { session_id: SessionId::carried(session) }).await;
    }

    /// Keep `version` of the plan of `session` approved at `at`, and move the ideas it is about to planned. **Every place a
    /// plan is approved comes here**, so the fact is seen once however it was approved.
    pub(crate) async fn plan_kept_approved(&self, session: &str, version: u32, at: &str) -> Result<(), api::Refusal> {
        self.store().lock().await.approve_session_plan(session, version, at).map_err(|why| self.ledger_fault(why))?;
        self.ideas_planned_by_plan(session).await;
        Ok(())
    }

    /// The plan of `session` was approved: the ideas it is about are planned.
    pub async fn ideas_planned_by_plan(&self, session: &str) {
        let ids = self.ideas_of_job(session).await;
        self.ideas_moved_on(ids, IdeaStage::Planned, &StageFact::PlanApproved { session_id: SessionId::carried(session) }).await;
    }

    /// Pull request `number` of `manifest` is open, held by `sessions`: the ideas those Jobs are about, and those a person
    /// linked it to, are being built.
    pub async fn ideas_built_by_pull(&self, sessions: &[String], manifest: &ManifestId, number: u64) {
        let mut ids = Vec::new();
        for session in sessions {
            ids.extend(self.ideas_of_job(session).await);
        }
        ids.extend(self.store().lock().await.ideas_of_pull(manifest.as_str(), number).unwrap_or_default());
        ids.sort_unstable();
        ids.dedup();
        self.ideas_moved_on(ids, IdeaStage::Building, &StageFact::PullOpened { number, manifest_id: manifest.clone() }).await;
    }

    /// The build `commit`, named `name`, is the one he runs: each landed idea whose merge it holds is in his build. **A
    /// merge is found as a Job's pull request or one a person linked.**
    pub async fn ideas_in_build(&self, commit: &str, name: &str) {
        let landed = self.store().lock().await.landed_ideas().unwrap_or_default();
        if landed.is_empty() {
            return;
        }
        let mut wanted: Vec<(String, String, u64)> = Vec::new();
        {
            let store = self.store().lock().await;
            for one in &landed {
                for (manifest, number) in &one.pulls {
                    wanted.push((one.id.clone(), manifest.clone(), *number));
                }
                if one.session.is_empty() {
                    continue;
                }
                for row in store.attachments_of(&Holder::session(&one.session)).unwrap_or_default() {
                    let merged = crate::pull_requesting::pull_merged(&row.detail, row.state == AttachmentState::Spent);
                    if row.kind == crate::pull_requesting::PR && row.holder.kind == HolderKind::Session && merged {
                        if let Ok(number) = row.target.parse::<u64>() {
                            wanted.push((one.id.clone(), row.manifest_id.clone(), number));
                        }
                    }
                }
            }
        }
        let mut found = Vec::new();
        for served in self.repositories().served() {
            let manifest = served.manifest().id().as_str().to_string();
            let numbers: Vec<(String, u64)> = wanted.iter().filter(|(_, of, _)| *of == manifest).map(|(id, _, number)| (id.clone(), *number)).collect();
            if numbers.is_empty() {
                continue;
            }
            let (root, commit) = (served.root().to_string(), commit.to_string());
            let held = tokio::task::spawn_blocking(move || {
                numbers.into_iter().filter(|(_, number)| adapters::pull_merged_in_build(&root, &commit, *number)).map(|(id, _)| id).collect::<Vec<_>>()
            })
            .await
            .unwrap_or_default();
            found.extend(held);
        }
        found.sort_unstable();
        found.dedup();
        self.ideas_moved_on(found, IdeaStage::InYourBuild, &StageFact::InBuild { build: name.to_string() }).await;
    }

    /// `round` was signed off. **An idea is done where every test case it links passed in the round**, and Fleet then
    /// folds it into the features those cases belong to. An idea that links no case is moved to done by him alone.
    pub async fn ideas_done_by_round(&self, round: &UatRound) {
        let linking = self.store().lock().await.ideas_with_cases(&round.project).unwrap_or_default();
        let mut passing = Vec::new();
        let mut folds: Vec<(String, Vec<String>)> = Vec::new();
        for (id, keys) in linking {
            let cases: Vec<(CaseOwner, String)> = keys.iter().filter_map(|key| case_of(key)).collect();
            if cases.is_empty() || cases.len() != keys.len() || !cases.iter().all(|(owner, case)| passed_in(round, owner, case)) {
                continue;
            }
            let mut slugs: Vec<String> = Vec::new();
            for (owner, _) in &cases {
                if let CaseOwner::Feature { slug } = owner {
                    if !slugs.contains(slug) {
                        slugs.push(slug.clone());
                    }
                }
            }
            passing.push(id.clone());
            folds.push((id, slugs));
        }
        let moved = self.ideas_moved_on(passing, IdeaStage::Done, &StageFact::RoundSignedOff { round: round.id.clone() }).await;
        if moved.is_empty() {
            return;
        }
        {
            let mut store = self.store().lock().await;
            for (id, slugs) in folds.iter().filter(|(id, _)| moved.contains(id)) {
                let written = ipc::encode(slugs).unwrap_or_else(|_| String::from("[]"));
                if let Err(why) = store.set_idea_folded_into(id, &written) {
                    self.warned("what an idea folded into was not kept", format!("{why:?}"));
                }
            }
        }
        self.projects_published().await;
    }
}
