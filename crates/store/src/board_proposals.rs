//! The changes Jobs proposed for their projects' boards, each kept as its wire body until the owner answers it, and the
//! pinned command lines he confirmed a run of here. `docs/practices/protocol/projects.md`, *What a Job proposes*.

use rusqlite::params;

use crate::error::{fault, WriteError};
use crate::open::Store;

/// One held proposal. `slot` is what a later proposal of the same Job replaces it by: `layout`, `metric:<id>` or
/// `pinned:<id>`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptBoardProposal {
    pub id: String,
    pub project: String,
    pub session_id: String,
    pub slot: String,
    pub proposal: String,
    pub proposed_at: String,
}

fn failed(doing: &'static str) -> impl Fn(rusqlite::Error) -> WriteError {
    move |why| WriteError::Database(fault(doing)(why))
}

const COLUMNS: &str = "id, project, session_id, slot, proposal, proposed_at";

impl Store {
    /// Keep `proposal`, replacing the one its Job holds in the same slot of the project. **The id of the one it
    /// replaced, where it replaced one.**
    pub fn keep_board_proposal(&mut self, proposal: &KeptBoardProposal) -> Result<Option<String>, WriteError> {
        let doing = "keeping a board proposal";
        let tx = self.conn.transaction().map_err(failed(doing))?;
        let replaced: Option<String> = tx
            .query_row(
                "SELECT id FROM board_proposals WHERE project = ?1 AND session_id = ?2 AND slot = ?3",
                params![proposal.project, proposal.session_id, proposal.slot],
                |row| row.get(0),
            )
            .map(Some)
            .or_else(|why| if why == rusqlite::Error::QueryReturnedNoRows { Ok(None) } else { Err(why) })
            .map_err(failed(doing))?;
        tx.execute(
            "DELETE FROM board_proposals WHERE project = ?1 AND session_id = ?2 AND slot = ?3",
            params![proposal.project, proposal.session_id, proposal.slot],
        )
        .map_err(failed(doing))?;
        tx.execute(
            &format!("INSERT INTO board_proposals ({COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6)"),
            params![proposal.id, proposal.project, proposal.session_id, proposal.slot, proposal.proposal, proposal.proposed_at],
        )
        .map_err(failed(doing))?;
        tx.commit().map_err(failed(doing))?;
        Ok(replaced)
    }

    /// Take the proposal `id` down. **The one taken**, so two answers never both land.
    pub fn take_board_proposal(&mut self, id: &str) -> Result<Option<KeptBoardProposal>, WriteError> {
        let doing = "taking a board proposal down";
        let held = self.board_proposals_where("id = ?1", params![id])?.into_iter().next();
        if held.is_some() {
            let gone = self.conn.execute("DELETE FROM board_proposals WHERE id = ?1", params![id]).map_err(failed(doing))?;
            if gone == 0 {
                return Ok(None);
            }
        }
        Ok(held)
    }

    /// The proposal `id`, where one is held.
    pub fn board_proposal(&self, id: &str) -> Result<Option<KeptBoardProposal>, WriteError> {
        Ok(self.board_proposals_where("id = ?1", params![id])?.into_iter().next())
    }

    /// Every proposal held for `project`, the oldest first.
    pub fn board_proposals_of_project(&self, project: &str) -> Result<Vec<KeptBoardProposal>, WriteError> {
        self.board_proposals_where("project = ?1", params![project])
    }

    /// Every proposal `session` holds, the oldest first.
    pub fn board_proposals_of_session(&self, session: &str) -> Result<Vec<KeptBoardProposal>, WriteError> {
        self.board_proposals_where("session_id = ?1", params![session])
    }

    fn board_proposals_where(&self, filter: &str, values: impl rusqlite::Params) -> Result<Vec<KeptBoardProposal>, WriteError> {
        let doing = "reading board proposals";
        let sql = format!("SELECT {COLUMNS} FROM board_proposals WHERE {filter} ORDER BY proposed_at, id");
        let mut statement = self.conn.prepare(&sql).map_err(failed(doing))?;
        let rows = statement
            .query_map(values, |row| {
                Ok(KeptBoardProposal {
                    id: row.get(0)?,
                    project: row.get(1)?,
                    session_id: row.get(2)?,
                    slot: row.get(3)?,
                    proposal: row.get(4)?,
                    proposed_at: row.get(5)?,
                })
            })
            .map_err(failed(doing))?;
        rows.collect::<Result<_, _>>().map_err(failed(doing))
    }

    /// Keep `run` as the line of pinned command `command` he confirmed a run of on this Mac.
    pub fn keep_pinned_confirmed(&mut self, project: &str, command: &str, run: &str, at: &str) -> Result<(), WriteError> {
        self.conn
            .execute(
                "INSERT INTO pinned_confirmed (project, command_id, run, confirmed_at) VALUES (?1, ?2, ?3, ?4) \
                 ON CONFLICT (project, command_id) DO UPDATE SET run = excluded.run, confirmed_at = excluded.confirmed_at",
                params![project, command, run, at],
            )
            .map(drop)
            .map_err(failed("keeping a pinned command confirmed"))
    }

    /// The line of pinned command `command` he last confirmed a run of here, where he confirmed one.
    pub fn pinned_confirmed(&self, project: &str, command: &str) -> Result<Option<String>, WriteError> {
        self.conn
            .query_row(
                "SELECT run FROM pinned_confirmed WHERE project = ?1 AND command_id = ?2",
                params![project, command],
                |row| row.get(0),
            )
            .map(Some)
            .or_else(|why| if why == rusqlite::Error::QueryReturnedNoRows { Ok(None) } else { Err(why) })
            .map_err(failed("reading a pinned command confirmed"))
    }
}
