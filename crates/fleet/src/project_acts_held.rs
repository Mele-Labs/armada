//! An act another Mac made on its copy of one of this Mac's shared projects, on a task or the project itself, run here. `docs/concepts/project.md`,
//! *Sharing with his other Macs*.
//!
//! **Run by the code that runs the same act for the person here**, so every refusal, every stamp and every
//! `projects.changed` is the one he would have had. What this adds is the gate (the project is shared, or the
//! act is refused as one on a row or project that does not exist) and `at`: an act made earlier than a field was
//! last edited here leaves that field as it is. **A tick is only ever `tick_project_task`**, the person's own.

use api::{Projects, Refusal};
use ipc::{ProjectAct, ProjectActFromMac, SetSubProjectRelease};
use store::Edited;

use crate::daemon::Fleet;

impl Fleet {
    /// `sent`, run here where its project is shared, and this Mac's shared projects as they are after.
    pub async fn project_act_run(&self, sent: ProjectActFromMac) -> Result<ipc::Projects, Refusal> {
        self.act_on_project_from_other_mac(&sent.act).await?;
        let edited = match sent.at {
            Some(at) => Edited::Replayed(at),
            None => self.edited_now(),
        };
        let answered = match sent.act {
            ProjectAct::AddProjectTask { task, id } => self.add_project_task_as(id, task).await,
            ProjectAct::AddProjectSubtask { row, task, id } => self.add_project_subtask_as(id, row, task).await,
            ProjectAct::EditProjectTask { row, task, fields } => self.edit_project_task_edited(row, task, edited, fields).await,
            ProjectAct::TickProjectTask { row, tick } => self.tick_project_task_edited(row, tick, edited).await,
            ProjectAct::LinkTaskIssue { row, link } => Projects::link_task_issue(self, row, link).await,
            ProjectAct::UnlinkTaskIssue { row, link } => Projects::unlink_task_issue(self, row, link).await,
            ProjectAct::LinkTaskPull { row, link } => Projects::link_task_pull(self, row, link).await,
            ProjectAct::UnlinkTaskPull { row, link } => Projects::unlink_task_pull(self, row, link).await,
            ProjectAct::LinkProjectIssue { link } => Projects::link_project_issue(self, link).await,
            ProjectAct::MoveProjectRow { row, to } => self.move_project_row_edited(row, to, edited).await,
            ProjectAct::RemoveProjectRow { row } => Projects::remove_project_row(self, row).await,
            ProjectAct::Absorb { kept, gone, from_gone } => self.absorb_run(&kept, gone, &from_gone).await,
            ProjectAct::GiveUp { gone, into, absorbed } => self.give_up_run(&gone, &into, &absorbed, None).await,
            ProjectAct::EditProject { project, edit } => self.edit_project_edited(project, edit, edited).await,
            ProjectAct::DeleteProject { project } => Projects::delete_project(self, project).await,
            ProjectAct::SaveFirstMate { project, contract } => self.first_mate_saved_from_mac(project, *contract, sent.at).await,
            ProjectAct::MoveIdea { row, to } => self.idea_move_run(row, to, edited).await,
            ProjectAct::ConfirmIdeaProposal { row } => self.idea_confirm_run(row).await,
            ProjectAct::UndoIdeaMove { row, undo } => self.idea_undo_run(row, undo).await,
            ProjectAct::LinkIdea { row, link } => self.idea_link_run(row, link).await,
            ProjectAct::UnlinkIdea { row, link } => self.idea_unlink_run(row, link).await,
            ProjectAct::WriteProjectPage { project, page, write } => self.project_page_put(project, page, write, edited).await.map(|(projects, _)| projects),
            ProjectAct::AddProjectNote { note, id } => self.project_note_put(note, id, edited).await.map(|(projects, _)| projects),
            ProjectAct::RemoveProjectPage { project, page } => self.project_page_removed_here(project, page).await,
            ProjectAct::SetSubProjectRelease { id, set } => self.sub_project_release_run(id, set).await,
        }?;
        Ok(self.with_first_mates(self.projects_for_other_mac(answered)).await.sent())
    }
}

impl Fleet {
    /// `set_sub_project_release` run here, where the sub project's project is kept: this Mac's projects as they are after.
    pub async fn sub_project_release_run(&self, id: String, set: SetSubProjectRelease) -> Result<ipc::Projects, Refusal> {
        self.feature_library().sub_project_released(&id, set).await?;
        Projects::list_projects(self).await
    }

    /// The Mac that holds the project of sub project `id`, where this Mac keeps no sub project by it and a copy's pages name
    /// it. A sub project is kept only where its project is.
    pub async fn copy_of_sub_project(&self, id: &str) -> Result<Option<String>, Refusal> {
        if self.store().lock().await.sub_project(id).map_err(|why| self.ledger_fault(why))?.is_some() {
            return Ok(None);
        }
        let copies = self.project_copies().await?;
        Ok(copies.into_iter().find(|one| one.pages.iter().any(|page| page.sub_project.as_deref() == Some(id))).and_then(|one| one.mac))
    }
}
