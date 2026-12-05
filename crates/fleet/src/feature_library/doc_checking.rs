//! The model's check of a feature's docs against its code, and the owner's two answers to a doc that disagrees.
//! `docs/concepts/feature-catalog.md`, *Librarian*.
//!
//! **Only his press of Check runs it**: no librarian run and no tick does, and the free drift part goes on beside it. Each
//! doc of the feature that is a file of a repository at `HEAD` is put to the small model with the lines of the feature's code
//! its names point at, one call a doc, each spent from the night's share (`features.librarianModelShare`). **Nothing is
//! written back**: a disagreement waits on his Start a Job, which asks him which is right, or his Dismiss.
//!
//! **Fleet's half.** `fleet_feature_library::doc_checking` has what needs only the store; what stays here reaches a hosted Session, a model, the forge,
//! a repository or a project's session.

use std::path::PathBuf;
use std::sync::Arc;
use api::{HostedSessions, Refusal};
use ipc::{CheckDocs, CheckedDoc, DocFlag, DocJobStarted, DocsChecked, ManifestId, SendSessionMessage, SessionId, StartSession, WireError};
use store::KeptDocCheck;
use super::reading::Loaded;
use crate::daemon::Fleet;

pub use fleet_feature_library::doc_checking::*;

impl Fleet {
    /// The served repositories of `project`, by Manifest id and root, in served order. `None` for a project Fleet does not hold.
    pub(super) fn served_members(&self, project: &str) -> Option<Vec<(String, PathBuf)>> {
        let held = self.projects_held();
        let one = held.running().find(|one| one.id().as_str() == project)?;
        let served = self.repositories().served();
        Some(served.iter().filter(|repository| one.holds(repository.manifest().id())).map(|repository| (repository.manifest().id().as_str().to_string(), PathBuf::from(repository.root()))).collect())
    }

    /// The repositories of `project`, refused where Fleet holds no such project or serves none of its repositories.
    fn checked_repositories(&self, project: &str) -> Result<Vec<(String, PathBuf)>, Refusal> {
        let Some(repositories) = self.served_members(project) else {
            return Err(self.hosted_refusal(super::seeding::PROJECT, &format!("no project is named `{project}`")));
        };
        if repositories.is_empty() {
            return Err(self.hosted_refusal(NO_REPOSITORY, &format!("No repository of project `{project}` is served here, so there is no code to check against.")));
        }
        Ok(repositories)
    }

    /// `check_docs`. **Nothing is written back**, and nothing is asked where the share is spent.
    pub(super) async fn docs_checked(&self, caller: Option<api::Caller>, check: CheckDocs) -> Result<DocsChecked, Refusal> {
        self.owner_or_operator_called(caller)?;
        let project = check.project.trim().to_string();
        let repositories = self.checked_repositories(&project)?;
        let night = self.feature_library().librarian_night().await;
        let (feature, targets, kept, spent) = {
            let store = self.store().lock().await;
            let loaded = Loaded::read(&store, &project).map_err(|why| self.ledger_fault(why))?;
            let feature = loaded.feature_named(check.slug.trim()).cloned().ok_or_else(|| self.feature_unknown(&check.slug))?;
            let targets = docs_of(&store, &feature).map_err(|why| self.ledger_fault(why))?;
            let kept = store.doc_checks_of(&feature.id).map_err(|why| self.ledger_fault(why))?;
            let spent = night_spent(&store, &project, &night).map_err(|why| self.ledger_fault(why))?;
            (feature, targets, kept, spent)
        };
        // The feature's own repository first, where it names one.
        let mut roots: Vec<PathBuf> = repositories.iter().filter(|(id, _)| *id == feature.manifest_id).map(|(_, root)| root.clone()).collect();
        roots.extend(repositories.iter().filter(|(id, _)| *id != feature.manifest_id).map(|(_, root)| root.clone()));
        let (paths, points, reading) = (feature.paths.clone(), feature.entry_points.clone(), targets);
        let read = tokio::task::spawn_blocking(move || read_docs(&roots, &reading, &paths, &points)).await.unwrap_or_default();
        if read.is_empty() {
            return Err(self.hosted_refusal(NO_DOC, "No doc of this feature is a file of the repository, so there is nothing to check."));
        }
        // A dismissed doc whose text and code read as they did is quiet, and not asked again.
        let asking: Vec<DocRead> = read.into_iter().filter(|one| !kept.iter().any(|held| held.target == one.target && held.disagrees() && held.dismissed.as_deref() == Some(one.stamp.as_str()))).collect();
        let share = self.librarian_set().model_share;
        let left = share.saturating_sub(spent);
        if left == 0 && !asking.is_empty() {
            return Err(Refusal::IllegalMove(WireError::raised(SHARE_SPENT, format!("The librarian's share is spent tonight: {spent} of {share} calls."), self.run_id())));
        }
        let at = self.now().as_str().to_string();
        let mut calls: u32 = 0;
        let mut checked = Vec::new();
        let mut unchecked = Vec::new();
        for one in &asking {
            if calls >= left {
                unchecked.push(one.target.clone());
                continue;
            }
            calls += 1;
            let reply = match self.story_asked(&question(&feature.title, one)).await {
                Ok(reply) => reply,
                Err(why) => {
                    eprintln!("fleet: the check of {} for feature {} was not made: {why}", one.target, feature.slug);
                    continue;
                }
            };
            let Some(Verdict(found)) = verdict_of(&reply) else { continue };
            let (doc_quote, code_at, code_quote) = found.map(|one| (one.doc_quote, one.code_at, one.code_quote)).unwrap_or_default();
            let row = KeptDocCheck { feature_id: feature.id.clone(), target: one.target.clone(), checked_at: at.clone(), doc_quote, code_at, code_quote, stamp: one.stamp.clone(), dismissed: None };
            self.store().lock().await.keep_doc_check(&row).map_err(|why| self.ledger_fault(why))?;
            checked.push(one.target.clone());
        }
        let mut store = self.store().lock().await;
        if calls > 0 {
            store.keep_librarian_check_calls(&project, &night, &at, calls).map_err(|why| self.ledger_fault(why))?;
        }
        if calls > 0 && checked.is_empty() {
            let used = spent + calls;
            return Err(Refusal::Fault(WireError::raised(CHECK_FAILED, format!("The model gave no answer Fleet could read, {used} of {share} calls tonight."), self.run_id())));
        }
        let kept = store.doc_checks_of(&feature.id).map_err(|why| self.ledger_fault(why))?;
        let checked = kept.iter().filter(|held| checked.contains(&held.target)).map(|held| CheckedDoc { target: held.target.clone(), check: check_of(held) }).collect();
        Ok(DocsChecked { project, slug: feature.slug, checked, unchecked, calls })
    }

    /// `dismiss_doc_flag`. **Nothing is kept on a refusal.**
    pub(super) async fn doc_flag_dismissed(&self, caller: Option<api::Caller>, flag: DocFlag) -> Result<DocFlag, Refusal> {
        self.owner_or_operator_called(caller)?;
        let (project, feature, kept) = self.feature_library().flag_held(&flag).await?;
        self.store().lock().await.dismiss_doc_check(&feature.id, &kept.target).map_err(|why| self.ledger_fault(why))?;
        Ok(DocFlag { project, slug: feature.slug, target: kept.target })
    }

    /// `start_doc_job`: a Job in the project, sent the brief Fleet writes from what it kept.
    pub(super) async fn doc_job_started(self: &Arc<Self>, caller: Option<api::Caller>, flag: DocFlag) -> Result<DocJobStarted, Refusal> {
        self.owner_or_operator_called(caller)?;
        let (project, feature, kept) = self.feature_library().flag_held(&flag).await?;
        let repositories = self.checked_repositories(&project)?;
        let manifest = repositories.iter().find(|(id, _)| *id == feature.manifest_id).or_else(|| repositories.first()).map(|(id, _)| id.clone()).unwrap_or_default();
        let title = format!("Doc or code: {}", feature.title);
        let start = StartSession {
            harness: None,
            project: Some(project.clone()),
            manifest_id: ManifestId::carried(manifest),
            title: Some(title.clone()),
            model: None,
            effort: None,
            mode: None,
            root: None,
            fork: None,
            request: None,
            after: None,
            held: false,
            project_rows: Vec::new(),
            on_your_words: None,
            workflow: None,
        };
        let started = HostedSessions::start_session(self.as_ref(), start).await?.id.as_str().to_string();
        let brief = brief_of(&feature, &kept.target, &kept);
        let sent = Arc::clone(self)
            .send_session_message(SendSessionMessage { session_id: SessionId::carried(started.clone()), text: brief.clone(), attachments: Vec::new(), mentions: Vec::new(), sketches: Vec::new() })
            .await;
        // **Not an error**: the Job exists, so the answer is 200 and `send_failed` says why nothing was sent.
        let send_failed = sent.err().map(|refused| refused.error().message.clone());
        Ok(DocJobStarted { project, slug: feature.slug, target: kept.target, session_id: SessionId::carried(started), title, brief, send_failed })
    }
}
