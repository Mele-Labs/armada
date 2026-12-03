//! The review tools a rule ran on a Job's pull request, kept as one set, and what the Job said of
//! each finding once the set ended. `docs/concepts/pull-review.md`, *Agent runs*.
//!
//! **A set holds which tools it started, not what they said.** The runs are `review_runs`' rows, so a
//! kept result is read in one place; the set is what lets Fleet find them again after a restart and
//! tell the Job once, when the last has ended.

use rusqlite::{params, OptionalExtension, Row};

use crate::error::{fault, WriteError};
use crate::open::Store;

/// One set of review tools run on one head of a Job's pull request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptCheckSet {
    pub id: i64,
    pub session_id: String,
    pub manifest_id: String,
    pub number: u64,
    pub head: String,
    pub started_at: String,
    /// When the Job was told the set ended. Absent until it was.
    pub told_at: Option<String>,
    /// The ids of the tools it started, in the order they were.
    pub tools: Vec<String>,
}

/// What the Job said of one finding: `fixed` with the commit, or `for_owner`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptCheckMark {
    pub finding: String,
    pub mark: String,
    pub commit: Option<String>,
    pub why: Option<String>,
    pub marked_at: String,
}

const COLUMNS: &str = "id, session_id, manifest_id, number, head, started_at, told_at";

fn failed(doing: &'static str) -> impl Fn(rusqlite::Error) -> WriteError {
    move |why| WriteError::Database(fault(doing)(why))
}

fn set_of(row: &Row<'_>) -> rusqlite::Result<KeptCheckSet> {
    Ok(KeptCheckSet {
        id: row.get(0)?,
        session_id: row.get(1)?,
        manifest_id: row.get(2)?,
        number: row.get::<_, i64>(3)?.try_into().unwrap_or_default(),
        head: row.get(4)?,
        started_at: row.get(5)?,
        told_at: row.get(6)?,
        tools: Vec::new(),
    })
}

impl Store {
    /// Keep a set for a Job's pull request at a head, with `tools` in it. **A set already kept for the
    /// Job, number and head is the one answered**, with any tool it lacked added, so a rule that runs
    /// twice does not make a second set to tell the Job about.
    pub fn keep_check_set(
        &mut self,
        session: &str,
        manifest: &str,
        number: u64,
        head: &str,
        tools: &[String],
        at: &str,
    ) -> Result<KeptCheckSet, WriteError> {
        let doing = "keeping a set of review tools";
        let number = i64::try_from(number).unwrap_or(i64::MAX);
        self.conn
            .execute(
                "INSERT INTO check_sets (session_id, manifest_id, number, head, started_at) VALUES (?1, ?2, ?3, ?4, ?5) \
                 ON CONFLICT (session_id, manifest_id, number, head) DO NOTHING",
                params![session, manifest, number, head, at],
            )
            .map_err(failed(doing))?;
        let id: i64 = self
            .conn
            .query_row(
                "SELECT id FROM check_sets WHERE session_id = ?1 AND manifest_id = ?2 AND number = ?3 AND head = ?4",
                params![session, manifest, number, head],
                |row| row.get(0),
            )
            .map_err(failed(doing))?;
        for tool in tools {
            self.conn
                .execute("INSERT INTO check_set_tools (set_id, tool) VALUES (?1, ?2) ON CONFLICT DO NOTHING", params![id, tool])
                .map_err(failed(doing))?;
        }
        self.check_set(id)?.ok_or_else(|| failed(doing)(rusqlite::Error::QueryReturnedNoRows))
    }

    /// One set, with its tools.
    pub fn check_set(&self, id: i64) -> Result<Option<KeptCheckSet>, WriteError> {
        let found = self
            .conn
            .query_row(&format!("SELECT {COLUMNS} FROM check_sets WHERE id = ?1"), [id], set_of)
            .optional()
            .map_err(failed("reading a set of review tools"))?;
        found.map(|set| self.with_tools(set)).transpose()
    }

    /// Every set kept for a Job, oldest first.
    pub fn check_sets_of(&self, session: &str) -> Result<Vec<KeptCheckSet>, WriteError> {
        self.sets_where("session_id = ?1", params![session])
    }

    /// Every set the Job has not been told the end of, whoever's: what a restart finishes.
    pub fn check_sets_untold(&self) -> Result<Vec<KeptCheckSet>, WriteError> {
        self.sets_where("told_at IS NULL", [])
    }

    /// The sets that started a tool on this head of this pull request.
    pub fn check_sets_over(&self, manifest: &str, number: u64, head: &str, tool: &str) -> Result<Vec<KeptCheckSet>, WriteError> {
        let sets = self.sets_where(
            "manifest_id = ?1 AND number = ?2 AND head = ?3",
            params![manifest, i64::try_from(number).unwrap_or(i64::MAX), head],
        )?;
        Ok(sets.into_iter().filter(|set| set.tools.iter().any(|one| one == tool)).collect())
    }

    /// The Job was told the set ended, at `at`. **True only the first time**, so two runs ending at once
    /// tell it once.
    pub fn tell_check_set(&mut self, id: i64, at: &str) -> Result<bool, WriteError> {
        self.conn
            .execute("UPDATE check_sets SET told_at = ?2 WHERE id = ?1 AND told_at IS NULL", params![id, at])
            .map(|changed| changed > 0)
            .map_err(failed("keeping that a Job was told its review tools ended"))
    }

    /// Give the claim of telling back, for a word nobody heard: the next start tells it.
    pub fn untell_check_set(&mut self, id: i64) -> Result<(), WriteError> {
        self.conn
            .execute("UPDATE check_sets SET told_at = NULL WHERE id = ?1", [id])
            .map(drop)
            .map_err(failed("giving back that a Job was told its review tools ended"))
    }

    /// Keep what the Job said of a finding, replacing what it said before.
    pub fn keep_check_mark(&mut self, set: i64, finding: &str, mark: &str, commit: Option<&str>, why: Option<&str>, at: &str) -> Result<(), WriteError> {
        self.conn
            .execute(
                "INSERT OR REPLACE INTO check_set_marks (set_id, finding, mark, commit_id, why, marked_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![set, finding, mark, commit, why, at],
            )
            .map(drop)
            .map_err(failed("keeping what a Job said of a finding"))
    }

    /// What the Job said of each finding of a set, oldest first.
    pub fn check_marks(&self, set: i64) -> Result<Vec<KeptCheckMark>, WriteError> {
        let doing = "reading what a Job said of its findings";
        let mut statement = self
            .conn
            .prepare("SELECT finding, mark, commit_id, why, marked_at FROM check_set_marks WHERE set_id = ?1 ORDER BY marked_at, finding")
            .map_err(failed(doing))?;
        let rows = statement
            .query_map([set], |row| {
                Ok(KeptCheckMark { finding: row.get(0)?, mark: row.get(1)?, commit: row.get(2)?, why: row.get(3)?, marked_at: row.get(4)? })
            })
            .map_err(failed(doing))?;
        rows.collect::<Result<_, _>>().map_err(failed(doing))
    }

    /// Every set of one pull request, whichever Job's, oldest first.
    pub fn check_sets_of_pull(&self, manifest: &str, number: u64) -> Result<Vec<KeptCheckSet>, WriteError> {
        self.sets_where("manifest_id = ?1 AND number = ?2", params![manifest, i64::try_from(number).unwrap_or(i64::MAX)])
    }

    /// The head Fleet last read of a pull request for its review tools' push trigger. `None` before the first.
    pub fn check_pull_head(&self, manifest: &str, number: u64) -> Result<Option<String>, WriteError> {
        self.conn
            .query_row(
                "SELECT head FROM check_pull_heads WHERE manifest_id = ?1 AND number = ?2",
                params![manifest, i64::try_from(number).unwrap_or(i64::MAX)],
                |row| row.get(0),
            )
            .optional()
            .map_err(failed("reading the head the review tools last read"))
    }

    /// Keep `head` as the one Fleet last read of a pull request. **True only where it differs from the one kept**,
    /// so two readings of one push run its tools once.
    pub fn keep_check_pull_head(&mut self, manifest: &str, number: u64, head: &str) -> Result<bool, WriteError> {
        self.conn
            .execute(
                "INSERT INTO check_pull_heads (manifest_id, number, head) VALUES (?1, ?2, ?3) \
                 ON CONFLICT (manifest_id, number) DO UPDATE SET head = excluded.head WHERE head != excluded.head",
                params![manifest, i64::try_from(number).unwrap_or(i64::MAX), head],
            )
            .map(|changed| changed > 0)
            .map_err(failed("keeping the head the review tools last read"))
    }

    fn sets_where(&self, condition: &str, parameters: impl rusqlite::Params) -> Result<Vec<KeptCheckSet>, WriteError> {
        let doing = "reading sets of review tools";
        let mut statement = self.conn.prepare(&format!("SELECT {COLUMNS} FROM check_sets WHERE {condition} ORDER BY id")).map_err(failed(doing))?;
        let sets: Vec<KeptCheckSet> = statement.query_map(parameters, set_of).map_err(failed(doing))?.collect::<Result<_, _>>().map_err(failed(doing))?;
        sets.into_iter().map(|set| self.with_tools(set)).collect()
    }

    fn with_tools(&self, mut set: KeptCheckSet) -> Result<KeptCheckSet, WriteError> {
        let doing = "reading the tools of a set";
        let mut statement = self.conn.prepare("SELECT tool FROM check_set_tools WHERE set_id = ?1 ORDER BY rowid").map_err(failed(doing))?;
        set.tools = statement.query_map([set.id], |row| row.get(0)).map_err(failed(doing))?.collect::<Result<_, _>>().map_err(failed(doing))?;
        Ok(set)
    }
}
