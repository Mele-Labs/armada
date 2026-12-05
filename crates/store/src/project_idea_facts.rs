//! The moves Fleet makes on a fact it saw, and the lookups that tell which ideas a fact is about.
//! `docs/practices/protocol/projects.md`, *Ideas*.
//!
//! **Fleet moves an idea forward only**: to a stage further along than the one it is at, never past a stage he set by hand
//! after the fact, and never on a fact he took back before. The fact is the JSON of a `StageFact`, kept as text like every
//! move's `by_detail`.

use rusqlite::params;

use crate::error::WriteError;
use crate::open::Store;
use crate::project_ideas::{KeptMoveBy, KeptStage};
use crate::projects::{database, Edited};

/// An idea at `landed`: the Job that finished with it, and the pull requests linked to it as `(repository, number)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptLanded {
    pub id: String,
    pub session: String,
    pub pulls: Vec<(String, u64)>,
}

impl Store {
    /// Each of `ids` the fact `fact`, seen at `at`, moves to `to`, and the ids that moved. **Not an idea** that is at `to` or
    /// further along, whose move on the same fact he took back, or that he moved by hand at a later instant than `at`.
    pub fn move_ideas_on_fact(&mut self, ids: &[String], to: KeptStage, fact: &str, at: &str, edited: Edited) -> Result<Vec<String>, WriteError> {
        let doing = "moving ideas on a fact";
        let tx = self.conn.transaction().map_err(database(doing))?;
        let by = KeptMoveBy::fleet(fact.to_string(), at);
        let mut moved = Vec::new();
        for id in ids {
            let Some(from) = Self::stage_in(&tx, id, doing)? else { continue };
            if from.rank() >= to.rank() {
                continue;
            }
            let held: i64 = tx
                .query_row(
                    "SELECT COUNT(*) FROM idea_moves WHERE row_id = ?1 AND undone = 0 AND by_kind = 'person' AND at > ?3
                       OR row_id = ?1 AND undone = 1 AND by_kind = 'fleet' AND by_detail = ?2",
                    params![id, fact, at],
                    |row| row.get(0),
                )
                .map_err(database(doing))?;
            if held > 0 {
                continue;
            }
            Self::state_follows(&tx, id, to, edited, at)?;
            Self::stage_written(&tx, id, from, to, &by)?;
            moved.push(id.clone());
        }
        tx.commit().map_err(database(doing))?;
        Ok(moved)
    }

    /// The tasks a Job is about: those it holds, and those linked to it by `link_key`, the key of the link to that Job.
    pub fn ideas_of_job(&self, session: &str, link_key: &str) -> Result<Vec<String>, WriteError> {
        let doing = "reading the ideas of a job";
        let mut statement = self
            .conn
            .prepare(
                "SELECT id FROM project_rows WHERE kind = 'task' AND held_by = ?1
                 UNION SELECT row_id FROM idea_links WHERE kind = 'job' AND link_key = ?2 ORDER BY 1",
            )
            .map_err(database(doing))?;
        let ids = statement.query_map(params![session, link_key], |row| row.get(0)).and_then(|rows| rows.collect::<Result<Vec<String>, _>>()).map_err(database(doing))?;
        Ok(ids)
    }

    /// The tasks linked to pull request `number` of `manifest_id`.
    pub fn ideas_of_pull(&self, manifest_id: &str, number: u64) -> Result<Vec<String>, WriteError> {
        let doing = "reading the ideas of a pull request";
        let mut statement = self
            .conn
            .prepare(
                "SELECT t.task_id FROM project_task_pulls t JOIN project_rows r ON r.id = t.task_id
                 WHERE COALESCE(NULLIF(t.manifest_id, ''), r.manifest_id, '') = ?1 AND t.pull = ?2 ORDER BY t.task_id",
            )
            .map_err(database(doing))?;
        let ids = statement.query_map(params![manifest_id, number as i64], |row| row.get(0)).and_then(|rows| rows.collect::<Result<Vec<String>, _>>()).map_err(database(doing))?;
        Ok(ids)
    }

    /// Each task of `project` that links test cases, with the key of each case link, in the order they were linked.
    pub fn ideas_with_cases(&self, project: &str) -> Result<Vec<(String, Vec<String>)>, WriteError> {
        let doing = "reading the ideas that link test cases";
        let mut statement = self
            .conn
            .prepare(
                "SELECT l.row_id, l.link_key FROM idea_links l JOIN project_rows r ON r.id = l.row_id
                 WHERE l.kind = 'case' AND r.kind = 'task' AND r.project_id = ?1 ORDER BY l.row_id, l.position",
            )
            .map_err(database(doing))?;
        let links = statement
            .query_map(params![project], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))
            .and_then(|rows| rows.collect::<Result<Vec<_>, _>>())
            .map_err(database(doing))?;
        let mut grouped: Vec<(String, Vec<String>)> = Vec::new();
        for (id, key) in links {
            match grouped.last_mut() {
                Some((last, keys)) if *last == id => keys.push(key),
                _ => grouped.push((id, vec![key])),
            }
        }
        Ok(grouped)
    }

    /// Every idea at `landed`, with who finished it and the pulls linked to it, for what a build now holds to be told.
    pub fn landed_ideas(&self) -> Result<Vec<KeptLanded>, WriteError> {
        let doing = "reading the ideas that landed";
        let mut statement = self
            .conn
            .prepare("SELECT id, held_by FROM project_rows WHERE kind = 'task' AND state = 'asked' AND stage != 'in_your_build' ORDER BY id")
            .map_err(database(doing))?;
        let mut landed = statement
            .query_map([], |row| Ok(KeptLanded { id: row.get(0)?, session: row.get(1)?, pulls: Vec::new() }))
            .and_then(|rows| rows.collect::<Result<Vec<_>, _>>())
            .map_err(database(doing))?;
        let mut statement = self
            .conn
            .prepare(
                "SELECT t.task_id, COALESCE(NULLIF(t.manifest_id, ''), r.manifest_id, ''), t.pull FROM project_task_pulls t
                 JOIN project_rows r ON r.id = t.task_id WHERE r.kind = 'task' AND r.state = 'asked' AND r.stage != 'in_your_build' ORDER BY t.position",
            )
            .map_err(database(doing))?;
        let pulls = statement
            .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, i64>(2)? as u64)))
            .and_then(|rows| rows.collect::<Result<Vec<_>, _>>())
            .map_err(database(doing))?;
        for (id, manifest, number) in pulls {
            if let Some(one) = landed.iter_mut().find(|one| one.id == id) {
                one.pulls.push((manifest, number));
            }
        }
        Ok(landed)
    }
}
