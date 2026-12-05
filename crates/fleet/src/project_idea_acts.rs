//! The acts on an idea that a person makes: a move, a proposal confirmed, a move taken back, a link, and the record of moves.
//! `docs/practices/protocol/projects.md`, *Ideas*.
//!
//! **Each is the holder's to run.** On a copy of another Mac's project the act is sent there as the same `ProjectAct`, and the
//! record of moves is not read from a copy, which carries none of it.

use api::Refusal;
use ipc::{IdeaMoves, LinkIdea, MoveIdea, ProjectAct, ProjectHolder, UndoIdeaMove};
use store::{Edited, KeptRowItem, MoveUndone};

use crate::daemon::Fleet;
use crate::project_ideas::{by_job, by_person, link_kept, move_on_the_wire, stage_kept};
use crate::projects::NO_SUCH_ROW;

/// There is nothing proposed to confirm. A 422.
pub const NOTHING_PROPOSED: &str = "fleet.idea_nothing_proposed";
/// The idea has no move by that id. A 404.
pub const NO_SUCH_MOVE: &str = "fleet.no_such_idea_move";

impl Fleet {
    /// `move_idea` run here, stamped `edited`: the move is his, and it answers any stage a Job proposed.
    pub async fn idea_move_run(&self, row: String, to: MoveIdea, edited: Edited) -> Result<ipc::Projects, Refusal> {
        self.projects_written(|store, kept| {
            self.task_in(kept, &row)?;
            let by = by_person(self.now().as_str());
            store.move_idea(&row, stage_kept(to.stage), &by, edited).map(drop).map_err(|why| self.ledger_fault(why))
        })
        .await
    }

    /// `confirm_idea_proposal` run here: the idea moves to the stage the Job proposed, as that Job's move.
    pub async fn idea_confirm_run(&self, row: String) -> Result<ipc::Projects, Refusal> {
        self.projects_written(|store, kept| {
            let (_, found) = self.row_in(kept, &row)?;
            let KeptRowItem::Task { idea, .. } = &found.item else {
                return Err(self.not_a_task(&row));
            };
            let Some(proposed) = &idea.proposed else {
                return Err(Refusal::Unacceptable(self.project_refusal(NOTHING_PROPOSED, format!("no Job has proposed a stage for row {row}"))));
            };
            let holder = ProjectHolder { session_id: proposed.by.session.clone(), title: proposed.by.title.clone() };
            let by = by_job(&holder, self.now().as_str());
            store.move_idea(&row, proposed.stage, &by, self.edited_now()).map(drop).map_err(|why| self.ledger_fault(why))
        })
        .await
    }

    /// `undo_idea_move` run here.
    pub async fn idea_undo_run(&self, row: String, undo: UndoIdeaMove) -> Result<ipc::Projects, Refusal> {
        self.projects_written(|store, kept| {
            self.task_in(kept, &row)?;
            match store.undo_idea_move(&row, &undo.move_id).map_err(|why| self.ledger_fault(why))? {
                MoveUndone::Done => Ok(()),
                MoveUndone::NoSuchRow => Err(Refusal::NotFound(self.project_refusal(NO_SUCH_ROW, format!("there is no row {row}")))),
                MoveUndone::NoSuchMove => Err(Refusal::NotFound(self.project_refusal(NO_SUCH_MOVE, format!("row {row} has no move {}", undo.move_id)))),
            }
        })
        .await
    }

    /// `link_idea` run here. A link the idea has changes nothing.
    pub async fn idea_link_run(&self, row: String, link: LinkIdea) -> Result<ipc::Projects, Refusal> {
        self.projects_written(|store, kept| {
            self.task_in(kept, &row)?;
            store.link_idea(&row, &link_kept(&link.link)).map(drop).map_err(|why| self.ledger_fault(why))
        })
        .await
    }

    /// `unlink_idea` run here. A link the idea has not changes nothing.
    pub async fn idea_unlink_run(&self, row: String, link: LinkIdea) -> Result<ipc::Projects, Refusal> {
        self.projects_written(|store, kept| {
            self.task_in(kept, &row)?;
            let kept_link = link_kept(&link.link);
            store.unlink_idea(&row, &kept_link.kind, &kept_link.key).map(drop).map_err(|why| self.ledger_fault(why))
        })
        .await
    }

    /// `move_idea`: run here, or sent to the Mac that holds the row.
    pub async fn idea_moved(&self, row: String, to: MoveIdea) -> Result<ipc::Projects, Refusal> {
        match self.copy_of_row(&row).await? {
            Some(mac) => self.act_on_copy(&mac, ProjectAct::MoveIdea { row, to }).await,
            None => self.idea_move_run(row, to, self.edited_now()).await,
        }
    }

    /// `confirm_idea_proposal`: run here, or sent to the Mac that holds the row.
    pub async fn idea_confirmed(&self, row: String) -> Result<ipc::Projects, Refusal> {
        match self.copy_of_row(&row).await? {
            Some(mac) => self.act_on_copy(&mac, ProjectAct::ConfirmIdeaProposal { row }).await,
            None => self.idea_confirm_run(row).await,
        }
    }

    /// `undo_idea_move`: run here, or sent to the Mac that holds the row.
    pub async fn idea_move_undone(&self, row: String, undo: UndoIdeaMove) -> Result<ipc::Projects, Refusal> {
        match self.copy_of_row(&row).await? {
            Some(mac) => self.act_on_copy(&mac, ProjectAct::UndoIdeaMove { row, undo }).await,
            None => self.idea_undo_run(row, undo).await,
        }
    }

    /// `link_idea`: run here, or sent to the Mac that holds the row.
    pub async fn idea_linked(&self, row: String, link: LinkIdea) -> Result<ipc::Projects, Refusal> {
        match self.copy_of_row(&row).await? {
            Some(mac) => self.act_on_copy(&mac, ProjectAct::LinkIdea { row, link }).await,
            None => self.idea_link_run(row, link).await,
        }
    }

    /// `unlink_idea`: run here, or sent to the Mac that holds the row.
    pub async fn idea_unlinked(&self, row: String, link: LinkIdea) -> Result<ipc::Projects, Refusal> {
        match self.copy_of_row(&row).await? {
            Some(mac) => self.act_on_copy(&mac, ProjectAct::UnlinkIdea { row, link }).await,
            None => self.idea_unlink_run(row, link).await,
        }
    }

    /// `get_idea_moves`: the idea's whole record, oldest first. A copy's is the holder's, and is not read from here.
    pub async fn idea_moves_read(&self, row: String) -> Result<IdeaMoves, Refusal> {
        if let Some(mac) = self.copy_of_row(&row).await? {
            return Err(self.copy_read_refused(&mac, "this idea's moves"));
        }
        let store = self.store().lock().await;
        let kept = store.projects().map_err(|why| self.ledger_fault(why))?;
        self.task_in(&kept, &row)?;
        let moves = store.idea_moves(&row).map_err(|why| self.ledger_fault(why))?;
        Ok(IdeaMoves { moves: moves.into_iter().map(move_on_the_wire).collect() })
    }
}
