//! The components Jobs proposed for a project's design library and he has not settled, each kept as its wire entry.
//! `docs/concepts/design-library.md`.

use rusqlite::params;

use crate::error::{fault, WriteError};
use crate::open::Store;

/// One proposed component.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptComponentProposal {
    pub project: String,
    pub name: String,
    pub session_id: String,
    pub entry: String,
    pub proposed_at: String,
    pub changes_asked: bool,
    pub approved_at: Option<String>,
}

fn failed(doing: &'static str) -> impl Fn(rusqlite::Error) -> WriteError {
    move |why| WriteError::Database(fault(doing)(why))
}

impl Store {
    /// Keep a proposal, replacing the one of that name in the project: it waits on him again.
    pub fn keep_component_proposal(&mut self, project: &str, name: &str, session: &str, entry: &str, at: &str) -> Result<(), WriteError> {
        self.conn
            .execute(
                "INSERT INTO component_proposals (project, name, session_id, entry, proposed_at, changes_asked, approved_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, 0, NULL) \
                 ON CONFLICT (project, name) DO UPDATE SET session_id = excluded.session_id, entry = excluded.entry, \
                 proposed_at = excluded.proposed_at, changes_asked = 0, approved_at = NULL",
                params![project, name, session, entry, at],
            )
            .map(drop)
            .map_err(failed("keeping a proposed component"))
    }

    /// His answer on a proposal: changes asked, or approved at `approved_at`.
    pub fn settle_component_proposal(&mut self, project: &str, name: &str, changes_asked: bool, approved_at: Option<&str>) -> Result<(), WriteError> {
        self.conn
            .execute(
                "UPDATE component_proposals SET changes_asked = ?3, approved_at = ?4 WHERE project = ?1 AND name = ?2",
                params![project, name, changes_asked, approved_at],
            )
            .map(drop)
            .map_err(failed("settling a proposed component"))
    }

    /// Drop a proposal: the library file on main holds it.
    pub fn drop_component_proposal(&mut self, project: &str, name: &str) -> Result<(), WriteError> {
        self.conn
            .execute("DELETE FROM component_proposals WHERE project = ?1 AND name = ?2", params![project, name])
            .map(drop)
            .map_err(failed("dropping a proposed component"))
    }

    /// The proposals of one project, oldest first.
    pub fn component_proposals_of(&self, project: &str) -> Result<Vec<KeptComponentProposal>, WriteError> {
        self.component_proposals_where("project = ?1", params![project])
    }

    /// The proposals one Job made, oldest first.
    pub fn component_proposals_by(&self, session: &str) -> Result<Vec<KeptComponentProposal>, WriteError> {
        self.component_proposals_where("session_id = ?1", params![session])
    }

    fn component_proposals_where(&self, filter: &str, values: impl rusqlite::Params) -> Result<Vec<KeptComponentProposal>, WriteError> {
        let doing = "reading the proposed components";
        let sql = format!(
            "SELECT project, name, session_id, entry, proposed_at, changes_asked, approved_at FROM component_proposals \
             WHERE {filter} ORDER BY proposed_at, name"
        );
        let mut statement = self.conn.prepare(&sql).map_err(failed(doing))?;
        let rows = statement
            .query_map(values, |row| {
                Ok(KeptComponentProposal {
                    project: row.get(0)?,
                    name: row.get(1)?,
                    session_id: row.get(2)?,
                    entry: row.get(3)?,
                    proposed_at: row.get(4)?,
                    changes_asked: row.get(5)?,
                    approved_at: row.get(6)?,
                })
            })
            .map_err(failed(doing))?;
        rows.collect::<Result<_, _>>().map_err(failed(doing))
    }
}
