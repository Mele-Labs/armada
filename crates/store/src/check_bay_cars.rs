//! The cars Fleet's Check bay owes a Job's push, as Fleet keeps them across a restart. Written by
//! `fleet`'s `check_bay` as a push queues a car and as its verdict is told; read once, as Fleet starts.
//! `docs/concepts/manifest.md`, *The Check bay*.

use rusqlite::params;

use crate::error::{fault, WriteError};
use crate::open::Store;

/// One car owed in a repository's bay.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptBayCar {
    pub repository: String,
    pub job: String,
    /// None where the push named no branch.
    pub branch: Option<String>,
    pub worktree: String,
    /// When the push was heard, in unix milliseconds.
    pub heard_at: i64,
}

fn failed(doing: &'static str) -> impl FnOnce(rusqlite::Error) -> WriteError {
    move |cause| WriteError::Database(fault(doing)(cause))
}

impl Store {
    /// Keep `car`, replacing the one the Job still has queued for that branch in that repository.
    pub fn keep_check_bay_car(&mut self, car: &KeptBayCar) -> Result<(), WriteError> {
        let doing = "keeping a car for the Check bay";
        let tx = self.conn.transaction().map_err(failed(doing))?;
        tx.execute(
            "DELETE FROM check_bay_cars WHERE repository = ?1 AND job = ?2 AND branch IS ?3",
            params![car.repository, car.job, car.branch],
        )
        .map_err(failed(doing))?;
        tx.execute(
            "INSERT INTO check_bay_cars (repository, job, branch, worktree, heard_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![car.repository, car.job, car.branch, car.worktree, car.heard_at],
        )
        .map_err(failed(doing))?;
        tx.commit().map_err(failed(doing))
    }

    /// The car of `job` on `branch` in `repository` has had its verdict told, or is let go.
    pub fn drop_check_bay_car(&mut self, repository: &str, job: &str, branch: Option<&str>) -> Result<(), WriteError> {
        self.conn
            .execute(
                "DELETE FROM check_bay_cars WHERE repository = ?1 AND job = ?2 AND branch IS ?3",
                params![repository, job, branch],
            )
            .map(|_| ())
            .map_err(failed("dropping a car of the Check bay"))
    }

    /// Every car owed, oldest push first.
    pub fn check_bay_cars(&self) -> Result<Vec<KeptBayCar>, WriteError> {
        let doing = "reading the cars of the Check bay";
        let mut statement = self
            .conn
            .prepare("SELECT repository, job, branch, worktree, heard_at FROM check_bay_cars ORDER BY heard_at, rowid")
            .map_err(failed(doing))?;
        let rows = statement
            .query_map([], |row| {
                Ok(KeptBayCar { repository: row.get(0)?, job: row.get(1)?, branch: row.get(2)?, worktree: row.get(3)?, heard_at: row.get(4)? })
            })
            .map_err(failed(doing))?;
        rows.collect::<Result<_, _>>().map_err(failed(doing))
    }
}
