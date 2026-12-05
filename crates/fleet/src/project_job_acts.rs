//! A Job's acts on a project's ideas and pages: `add_idea`, `propose_idea_stage` and a page write that can be a Job's.
//! `docs/practices/protocol/projects.md`, *Ideas*.
//!
//! **The Job is the one holding the connection** (`session_holding`), and no body names one. A call nothing can place is
//! refused for the two acts that are a Job's alone, and is the person's for a page write.
//! **A Job's acts are the holder's**: a Job runs on the Mac that holds it, so a copy of another Mac's project refuses them.

use api::{Caller, Refusal};
use ipc::{AddIdea, ManifestId, ProjectPageRef, ProposeIdeaStage, WriteProjectPage};
use store::{KeptHolder, KeptProjectRow, KeptRowItem, KeptTaskIdea, KeptTaskState};

use crate::daemon::Fleet;
use crate::project_ideas::stage_kept;
use crate::projects::{put_in, NO_SUCH_ROW};

/// An idea he removed from the project is not added again by a Job. A 422.
pub const IDEA_REMOVED_BY_HIM: &str = "fleet.idea_removed_by_him";
/// The act is a Job's, and the caller is not one Fleet holds. A 422.
pub const NOT_A_JOB: &str = "fleet.idea_act_not_a_jobs";
/// A Job writes an idea's page or a note, and a sub project's only where it leads that sub project. A 422.
pub const SUB_PROJECT_PAGE_NOT_LED: &str = "fleet.sub_project_page_not_led";

impl Fleet {
    /// The Job holding `caller`'s connection, or a refusal where there is none.
    fn idea_job(&self, caller: Option<Caller>) -> Result<String, Refusal> {
        caller
            .and_then(|caller| self.session_holding(&caller))
            .ok_or_else(|| Refusal::Unacceptable(self.project_refusal(NOT_A_JOB, "only a Job Fleet holds may call this")))
    }

    /// `add_idea`: an idea at stage `idea`, added by the Job, in the project named or the one the Job is in. A title he removed
    /// from the project is refused, whoever added it.
    pub async fn idea_added_by_job(&self, caller: Option<Caller>, idea: AddIdea) -> Result<ipc::Projects, Refusal> {
        let job = self.idea_job(caller)?;
        let title = idea.title.trim().to_string();
        if title.is_empty() {
            return Err(self.blank("an idea needs a title"));
        }
        let hosting = self.store().lock().await.hosting(&job).map_err(|why| self.ledger_fault(why))?;
        let project = idea.project.clone().filter(|one| !one.is_empty()).or_else(|| hosting.as_ref().and_then(|one| one.project.clone()));
        if let Some(mac) = self.copy_of_project(project.as_deref()).await? {
            return Err(self.copy_refused(&mac));
        }
        let manifest = hosting.map(|one| one.manifest_id).filter(|one| !one.is_empty());
        let Some(manifest) = manifest else {
            return Err(self.blank("the Job has no repository, so an idea has none to be kept in"));
        };
        self.served_named(Some(&ManifestId::carried(manifest.clone())))?;
        let id = self.minted();
        let notes = idea.words.as_deref().map(str::trim).unwrap_or_default().to_string();
        self.projects_written_following(
            |store, kept| {
                let project = match project.as_deref() {
                    Some(one) => self.project_in(kept, one).map(|found| found.id.clone())?,
                    None => store::LOOSE_PROJECT.to_string(),
                };
                if store.idea_was_removed(&project, &title).map_err(|why| self.ledger_fault(why))? {
                    return Err(Refusal::Unacceptable(self.project_refusal(
                        IDEA_REMOVED_BY_HIM,
                        format!("he removed \"{title}\" from this project, so it is not added again"),
                    )));
                }
                let item = KeptRowItem::Task {
                    title: title.clone(),
                    notes,
                    state: KeptTaskState::Open,
                    parent: None,
                    issues: Vec::new(),
                    pulls: Vec::new(),
                    idea: KeptTaskIdea { added_by: Some(KeptHolder::of(&job)), ..KeptTaskIdea::default() },
                };
                let row = KeptProjectRow { id, manifest_id: manifest.clone(), item };
                store.add_project_row(&project, &row).map_err(|why| self.ledger_fault(why))?;
                Ok(put_in(&project, vec![manifest.clone()]))
            },
            false,
        )
        .await
    }

    /// `propose_idea_stage`: the stage the Job thinks the idea is at, kept as the idea's one proposal. **Nothing moves** until he
    /// confirms it.
    pub async fn idea_proposed_by_job(&self, caller: Option<Caller>, row: String, to: ProposeIdeaStage) -> Result<ipc::Projects, Refusal> {
        let job = self.idea_job(caller)?;
        if let Some(mac) = self.copy_of_row(&row).await? {
            return Err(self.copy_refused(&mac));
        }
        self.projects_written(|store, kept| {
            self.task_in(kept, &row)?;
            let at = self.now().as_str().to_string();
            match store.propose_idea_stage(&row, stage_kept(to.stage), &job, &at).map_err(|why| self.ledger_fault(why))? {
                true => Ok(()),
                false => Err(Refusal::NotFound(self.project_refusal(NO_SUCH_ROW, format!("there is no row {row}")))),
            }
        })
        .await
    }

    /// `write_project_page` by `caller`: the person's where nothing places a Job, else a Job's, which writes an idea's page or a
    /// note and a sub project's only where it leads that sub project.
    pub async fn project_page_written_by(&self, caller: Option<Caller>, project: String, page: String, write: WriteProjectPage) -> Result<ProjectPageRef, Refusal> {
        let Some(job) = caller.and_then(|caller| self.session_holding(&caller)) else {
            return self.project_page_written(project, page, write).await;
        };
        if let Some(mac) = self.copy_of_project(Some(&project)).await? {
            return Err(self.copy_refused(&mac));
        }
        let led = {
            let store = self.store().lock().await;
            let sub = store.sub_project(&page).map_err(|why| self.ledger_fault(why))?;
            sub.filter(|sub| sub.project == project).map(|sub| sub.orchestrator.as_deref() == Some(job.as_str()))
        };
        if led == Some(false) {
            return Err(Refusal::Unacceptable(self.project_refusal(SUB_PROJECT_PAGE_NOT_LED, "a Job writes a sub project's page only where it leads the sub project")));
        }
        self.project_page_put(project, page, write, self.edited_now()).await.map(|(_, one)| one)
    }
}
