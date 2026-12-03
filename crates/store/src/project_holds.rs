//! The holds a project keeps: a rule each, set on the person's word and in force until he lifts it. Fleet reads them into
//! every Job's start note of the project and every helper's brief.

use rusqlite::params;

use crate::error::{fault, WriteError};
use crate::open::Store;

/// One hold on a project.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptProjectHold {
    pub id: String,
    pub project: String,
    pub rule: String,
    pub set_at: String,
    /// `first_mate` where its session set it on his word, `you` where he did.
    pub set_by: String,
}

fn kept(row: &rusqlite::Row<'_>) -> rusqlite::Result<KeptProjectHold> {
    Ok(KeptProjectHold { id: row.get(0)?, project: row.get(1)?, rule: row.get(2)?, set_at: row.get(3)?, set_by: row.get(4)? })
}

impl Store {
    /// Keep a hold, replacing the one of its id.
    pub fn keep_project_hold(&mut self, hold: &KeptProjectHold) -> Result<(), WriteError> {
        self.conn
            .execute(
                "INSERT OR REPLACE INTO project_holds (id, project, rule, set_at, set_by) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![hold.id, hold.project, hold.rule, hold.set_at, hold.set_by],
            )
            .map(|_| ())
            .map_err(fault("keeping a project's hold"))
            .map_err(WriteError::Database)
    }

    /// The holds on `project`, the oldest first.
    pub fn project_holds(&self, project: &str) -> Result<Vec<KeptProjectHold>, WriteError> {
        let doing = "reading a project's holds";
        let mut statement = self
            .conn
            .prepare("SELECT id, project, rule, set_at, set_by FROM project_holds WHERE project = ?1 ORDER BY set_at, id")
            .map_err(fault(doing))
            .map_err(WriteError::Database)?;
        let rows = statement.query_map([project], kept).map_err(fault(doing)).map_err(WriteError::Database)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(fault(doing)).map_err(WriteError::Database)
    }

    /// Drop the hold `id` of `project`. Whether it held one: a hold of another project is not dropped.
    pub fn drop_project_hold(&mut self, project: &str, id: &str) -> Result<bool, WriteError> {
        self.conn
            .execute("DELETE FROM project_holds WHERE project = ?1 AND id = ?2", params![project, id])
            .map(|dropped| dropped > 0)
            .map_err(fault("dropping a project's hold"))
            .map_err(WriteError::Database)
    }
}
