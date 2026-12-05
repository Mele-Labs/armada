//! What a project's task is as an idea: its stage, the record of who moved it, the stage a Job proposed, and what it links
//! to. `docs/practices/protocol/projects.md`, *Ideas*.
//!
//! **The stage is the truth and `state` is written beside it**, so the queries that read only the state go on working.
//! A task kept before ideas has no stage written, and one an older build ticked has a stage its state no longer says: both
//! read as the state says ([`KeptStage::effective`]). **Every change of stage is a move**, kept with who made it. A move's
//! `by_detail` is the JSON of the fact Fleet saw or of the Job's holder, written and read by Fleet through `ipc`; the store
//! keeps it as text, which is also how an undone fact is remembered.

use std::collections::HashMap;

use rusqlite::{params, OptionalExtension};

use crate::error::WriteError;
use crate::open::Store;
use crate::projects::{database, Edited, KeptHolder, KeptProjectRow, KeptRowItem};

/// Where an idea stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KeptStage {
    #[default]
    Idea,
    Shaping,
    Planned,
    Building,
    Landed,
    InYourBuild,
    Done,
}

impl KeptStage {
    pub fn as_str(self) -> &'static str {
        match self {
            KeptStage::Idea => "idea",
            KeptStage::Shaping => "shaping",
            KeptStage::Planned => "planned",
            KeptStage::Building => "building",
            KeptStage::Landed => "landed",
            KeptStage::InYourBuild => "in_your_build",
            KeptStage::Done => "done",
        }
    }

    /// How far along the stage is: Fleet moves an idea only to a stage with a higher rank than the one it is at.
    pub fn rank(self) -> u8 {
        match self {
            KeptStage::Idea => 0,
            KeptStage::Shaping => 1,
            KeptStage::Planned => 2,
            KeptStage::Building => 3,
            KeptStage::Landed => 4,
            KeptStage::InYourBuild => 5,
            KeptStage::Done => 6,
        }
    }

    /// A stage as written; `None` for one this build has no word for.
    pub fn read(written: &str) -> Option<KeptStage> {
        Some(match written {
            "idea" => KeptStage::Idea,
            "shaping" => KeptStage::Shaping,
            "planned" => KeptStage::Planned,
            "building" => KeptStage::Building,
            "landed" => KeptStage::Landed,
            "in_your_build" => KeptStage::InYourBuild,
            "done" => KeptStage::Done,
            _ => return None,
        })
    }

    /// The `state` column of a task at this stage.
    pub fn state(self) -> &'static str {
        match self {
            KeptStage::Idea | KeptStage::Shaping | KeptStage::Planned => "open",
            KeptStage::Building => "held",
            KeptStage::Landed | KeptStage::InYourBuild => "asked",
            KeptStage::Done => "done",
        }
    }

    /// The stage a task of this `state` is at where none was written: open is `idea`, held is `building`, asked is
    /// `landed` and done is `done`.
    pub fn for_state(state: &str) -> KeptStage {
        match state {
            "held" => KeptStage::Building,
            "asked" => KeptStage::Landed,
            "done" => KeptStage::Done,
            _ => KeptStage::Idea,
        }
    }

    /// The stage a row reads at: the one written where its state still says the same, else the state's own.
    pub fn effective(written: &str, state: &str) -> KeptStage {
        match KeptStage::read(written) {
            Some(stage) if stage.state() == state => stage,
            _ => KeptStage::for_state(state),
        }
    }
}

/// Who moved an idea.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeptMoveKind {
    /// Fleet, on a fact it saw.
    Fleet,
    /// A Job proposed it and he confirmed it.
    Job,
    Person,
}

impl KeptMoveKind {
    fn as_str(self) -> &'static str {
        match self {
            KeptMoveKind::Fleet => "fleet",
            KeptMoveKind::Job => "job",
            KeptMoveKind::Person => "person",
        }
    }

    fn read(written: &str) -> KeptMoveKind {
        match written {
            "fleet" => KeptMoveKind::Fleet,
            "job" => KeptMoveKind::Job,
            _ => KeptMoveKind::Person,
        }
    }
}

/// Who makes a change of stage, and when: `at` is an instant as the rest of the store keeps one. `detail` is the JSON of
/// the fact (`Fleet`) or the holder (`Job`), empty for `Person`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptMoveBy {
    pub kind: KeptMoveKind,
    pub detail: String,
    pub at: String,
}

impl KeptMoveBy {
    pub fn person(at: &str) -> KeptMoveBy {
        KeptMoveBy { kind: KeptMoveKind::Person, detail: String::new(), at: at.to_string() }
    }

    pub fn fleet(fact: String, at: &str) -> KeptMoveBy {
        KeptMoveBy { kind: KeptMoveKind::Fleet, detail: fact, at: at.to_string() }
    }

    pub fn job(holder: String, at: &str) -> KeptMoveBy {
        KeptMoveBy { kind: KeptMoveKind::Job, detail: holder, at: at.to_string() }
    }
}

/// One move of an idea, as kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptIdeaMove {
    pub id: String,
    pub from: KeptStage,
    pub to: KeptStage,
    pub by: KeptMoveKind,
    pub detail: String,
    pub at: String,
    pub undone: bool,
}

/// A stage a Job proposed and nobody confirmed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptIdeaProposal {
    pub stage: KeptStage,
    pub by: KeptHolder,
    pub at: String,
}

/// A link of an idea besides issues and pull requests. `key` is the JSON of the link without its title: two links are the
/// same where `kind` and `key` are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptIdeaLink {
    pub kind: String,
    pub key: String,
    pub title: String,
}

/// What a task is as an idea.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptTaskIdea {
    pub stage: KeptStage,
    pub proposed: Option<KeptIdeaProposal>,
    /// The newest move, undone or not.
    pub last_move: Option<KeptIdeaMove>,
    pub links: Vec<KeptIdeaLink>,
    pub folded_into: Vec<String>,
    pub page: bool,
    pub added_by: Option<KeptHolder>,
}

impl Default for KeptTaskIdea {
    fn default() -> KeptTaskIdea {
        KeptTaskIdea { stage: KeptStage::Idea, proposed: None, last_move: None, links: Vec::new(), folded_into: Vec::new(), page: false, added_by: None }
    }
}

/// What undoing a move came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveUndone {
    NoSuchRow,
    NoSuchMove,
    /// The idea is at the move's `from`. A move undone before changes nothing.
    Done,
}

/// The title as `removed_ideas` keeps it: lowercased, its spaces collapsed.
pub fn normalised_title(title: &str) -> String {
    title.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// The slugs a `folded_into` column holds.
pub(crate) fn slugs_of(written: &str) -> Vec<String> {
    serde_json::from_str(written).unwrap_or_default()
}

/// The text a list of slugs is kept as.
pub(crate) fn slugs_json(slugs: &[String]) -> String {
    serde_json::to_string(slugs).unwrap_or_else(|_| String::from("[]"))
}

fn read_move(row: &rusqlite::Row<'_>, from: usize) -> rusqlite::Result<(String, KeptIdeaMove)> {
    let stage = |at: usize| row.get::<_, String>(at).map(|written| KeptStage::read(&written).unwrap_or_default());
    Ok((
        row.get(from)?,
        KeptIdeaMove {
            id: row.get(from + 1)?,
            from: stage(from + 2)?,
            to: stage(from + 3)?,
            by: KeptMoveKind::read(&row.get::<_, String>(from + 4)?),
            detail: row.get(from + 5)?,
            at: row.get(from + 6)?,
            undone: row.get::<_, i64>(from + 7)? != 0,
        },
    ))
}

const MOVE_COLUMNS: &str = "row_id, id, from_stage, to_stage, by_kind, by_detail, at, undone";

impl Store {
    /// The stage task `id` reads at, `None` where there is no task by that id.
    pub(crate) fn stage_in(tx: &rusqlite::Transaction<'_>, id: &str, doing: &'static str) -> Result<Option<KeptStage>, WriteError> {
        tx.query_row("SELECT stage, state FROM project_rows WHERE id = ?1 AND kind = 'task'", params![id], |row| {
            Ok(KeptStage::effective(&row.get::<_, String>(0)?, &row.get::<_, String>(1)?))
        })
        .optional()
        .map_err(database(doing))
    }

    /// The stage of task `id`; `None` where there is no task by that id.
    pub fn idea_stage(&self, id: &str) -> Result<Option<KeptStage>, WriteError> {
        self.conn
            .query_row("SELECT stage, state FROM project_rows WHERE id = ?1 AND kind = 'task'", params![id], |row| {
                Ok(KeptStage::effective(&row.get::<_, String>(0)?, &row.get::<_, String>(1)?))
            })
            .optional()
            .map_err(database("reading an idea's stage"))
    }

    /// Whether row `id` is a task: `None` where there is no row by that id, and `Some(false)` for an issue row.
    pub fn project_row_is_task(&self, id: &str) -> Result<Option<bool>, WriteError> {
        self.conn
            .query_row("SELECT kind = 'task' FROM project_rows WHERE id = ?1", params![id], |row| row.get(0))
            .optional()
            .map_err(database("reading a project row's kind"))
    }

    /// Write `to` as the stage of `id`, which was at `from`, and keep the move. Nothing where they are the same. A proposal
    /// of the stage it arrives at is answered, so it goes.
    pub(crate) fn stage_written(tx: &rusqlite::Transaction<'_>, id: &str, from: KeptStage, to: KeptStage, by: &KeptMoveBy) -> Result<(), WriteError> {
        let doing = "moving an idea";
        if from == to {
            return Ok(());
        }
        let made: i64 = tx.query_row("SELECT COUNT(*) FROM idea_moves WHERE row_id = ?1", params![id], |row| row.get(0)).map_err(database(doing))?;
        tx.execute(
            "INSERT INTO idea_moves (row_id, id, from_stage, to_stage, by_kind, by_detail, at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![id, format!("m{}", made + 1), from.as_str(), to.as_str(), by.kind.as_str(), by.detail, by.at],
        )
        .map_err(database(doing))?;
        tx.execute("UPDATE project_rows SET stage = ?2 WHERE id = ?1", params![id, to.as_str()]).map_err(database(doing))?;
        tx.execute("DELETE FROM idea_proposals WHERE row_id = ?1 AND stage = ?2", params![id, to.as_str()]).map_err(database(doing))?;
        Ok(())
    }

    /// The stage a task let go by its Job goes back to: the one it was at when the Job took it, where that was open.
    fn released_stage(tx: &rusqlite::Transaction<'_>, id: &str, doing: &'static str) -> Result<KeptStage, WriteError> {
        let before: Option<String> = tx
            .query_row(
                "SELECT from_stage FROM idea_moves WHERE row_id = ?1 AND to_stage = 'building' AND undone = 0 ORDER BY rowid DESC LIMIT 1",
                params![id],
                |row| row.get(0),
            )
            .optional()
            .map_err(database(doing))?;
        Ok(before.and_then(|written| KeptStage::read(&written)).filter(|stage| stage.state() == "open").unwrap_or_default())
    }

    /// The stage of each of `ids` now, for [`Self::synced`] to compare once the state has been written.
    pub(crate) fn stages_before(tx: &rusqlite::Transaction<'_>, ids: &[String], doing: &'static str) -> Result<Vec<(String, KeptStage)>, WriteError> {
        let mut stages = Vec::with_capacity(ids.len());
        for id in ids {
            if let Some(stage) = Self::stage_in(tx, id, doing)? {
                stages.push((id.clone(), stage));
            }
        }
        Ok(stages)
    }

    /// The ids of the tasks `filter` (a `WHERE` of `project_rows`) names.
    pub(crate) fn task_ids_where(
        tx: &rusqlite::Transaction<'_>,
        filter: &str,
        values: &[&dyn rusqlite::ToSql],
        doing: &'static str,
    ) -> Result<Vec<String>, WriteError> {
        let mut statement = tx.prepare(&format!("SELECT id FROM project_rows WHERE kind = 'task' AND {filter}")).map_err(database(doing))?;
        let ids = statement.query_map(values, |row| row.get(0)).and_then(|rows| rows.collect::<Result<Vec<String>, _>>()).map_err(database(doing))?;
        Ok(ids)
    }

    /// Bring the stage of each task in `before` to what its state, written since, says, and keep a move by `by` for each that
    /// changed. A task whose stage still says the state keeps it, so `shaping` stays `shaping` through a tick to open.
    pub(crate) fn synced(tx: &rusqlite::Transaction<'_>, before: &[(String, KeptStage)], by: &KeptMoveBy, doing: &'static str) -> Result<(), WriteError> {
        for (id, was) in before {
            let state: String = tx.query_row("SELECT state FROM project_rows WHERE id = ?1", params![id], |row| row.get(0)).map_err(database(doing))?;
            let to = match (was.state() == state, state.as_str()) {
                (true, _) => *was,
                (false, "open") if *was == KeptStage::Building => Self::released_stage(tx, id, doing)?,
                (false, other) => KeptStage::for_state(other),
            };
            Self::stage_written(tx, id, *was, to, by)?;
        }
        Ok(())
    }

    /// Write the state of `to` on task `id`: a Job that held it is let go of unless the stage is still a held one.
    pub(crate) fn state_follows(tx: &rusqlite::Transaction<'_>, id: &str, to: KeptStage, edited: Edited, at: &str) -> Result<(), WriteError> {
        tx.execute(
            "UPDATE project_rows SET
               state_at = CASE WHEN ?2 != state THEN ?3 ELSE state_at END,
               held_by = CASE WHEN ?2 = 'held' AND state = 'held' THEN held_by ELSE '' END,
               asked_at = CASE WHEN ?2 = 'asked' AND state != 'asked' THEN ?4 WHEN ?2 = 'asked' THEN asked_at ELSE '' END,
               state = ?2
             WHERE id = ?1",
            params![id, to.state(), edited.at(), at],
        )
        .map_err(database("moving an idea"))?;
        Ok(())
    }

    /// Move task `id` to `to`, whichever stage it is at, and keep the move. **The state follows the stage**; a Job that held
    /// the task is let go of unless the stage is still a held one. A replayed move leaves a state edited here since. Whether
    /// there was a task by that id.
    pub fn move_idea(&mut self, id: &str, to: KeptStage, by: &KeptMoveBy, edited: Edited) -> Result<bool, WriteError> {
        let doing = "moving an idea";
        let tx = self.conn.transaction().map_err(database(doing))?;
        let Some(from) = Self::stage_in(&tx, id, doing)? else { return Ok(false) };
        let stamped: Option<i64> = tx.query_row("SELECT state_at FROM project_rows WHERE id = ?1", params![id], |row| row.get(0)).map_err(database(doing))?;
        if edited.guarded() == 1 && stamped.unwrap_or(0) > edited.at() {
            return Ok(true);
        }
        Self::state_follows(&tx, id, to, edited, &by.at)?;
        Self::stage_written(&tx, id, from, to, by)?;
        // His own move answers any proposal, whichever stage it named, and his confirming one is the move it proposed.
        if by.kind != KeptMoveKind::Fleet {
            tx.execute("DELETE FROM idea_proposals WHERE row_id = ?1", params![id]).map_err(database(doing))?;
        }
        tx.commit().map_err(database(doing))?;
        Ok(true)
    }

    /// Take the move `move_id` of task `id` back: the idea is at the move's `from` again, and the move stays in the record as
    /// undone. **An undone move of Fleet's is remembered by its fact** ([`Self::fact_was_undone`]).
    pub fn undo_idea_move(&mut self, id: &str, move_id: &str) -> Result<MoveUndone, WriteError> {
        let doing = "undoing a move of an idea";
        let tx = self.conn.transaction().map_err(database(doing))?;
        if Self::stage_in(&tx, id, doing)?.is_none() {
            return Ok(MoveUndone::NoSuchRow);
        }
        let found: Option<(String, i64)> = tx
            .query_row("SELECT from_stage, undone FROM idea_moves WHERE row_id = ?1 AND id = ?2", params![id, move_id], |row| Ok((row.get(0)?, row.get(1)?)))
            .optional()
            .map_err(database(doing))?;
        let Some((from, undone)) = found else { return Ok(MoveUndone::NoSuchMove) };
        if undone != 0 {
            return Ok(MoveUndone::Done);
        }
        let from = KeptStage::read(&from).unwrap_or_default();
        tx.execute("UPDATE idea_moves SET undone = 1 WHERE row_id = ?1 AND id = ?2", params![id, move_id]).map_err(database(doing))?;
        tx.execute(
            "UPDATE project_rows SET
               state_at = CASE WHEN ?2 != state THEN (CAST(strftime('%s', 'now') AS INTEGER) * 1000) ELSE state_at END,
               held_by = CASE WHEN ?2 = 'held' AND state = 'held' THEN held_by ELSE '' END,
               asked_at = CASE WHEN ?2 = 'asked' THEN asked_at ELSE '' END,
               state = ?2, stage = ?3
             WHERE id = ?1",
            params![id, from.state(), from.as_str()],
        )
        .map_err(database(doing))?;
        tx.commit().map_err(database(doing))?;
        Ok(MoveUndone::Done)
    }

    /// Whether Fleet's move of task `id` on `fact` (the JSON a move was kept with) was taken back, so that fact moves it no more.
    pub fn fact_was_undone(&self, id: &str, fact: &str) -> Result<bool, WriteError> {
        self.conn
            .query_row(
                "SELECT COUNT(*) FROM idea_moves WHERE row_id = ?1 AND by_kind = 'fleet' AND by_detail = ?2 AND undone = 1",
                params![id, fact],
                |row| row.get::<_, i64>(0),
            )
            .map(|found| found > 0)
            .map_err(database("reading the facts taken back"))
    }

    /// Every move of task `id`, oldest first.
    pub fn idea_moves(&self, id: &str) -> Result<Vec<KeptIdeaMove>, WriteError> {
        let doing = "reading an idea's moves";
        let mut statement = self.conn.prepare(&format!("SELECT {MOVE_COLUMNS} FROM idea_moves WHERE row_id = ?1 ORDER BY rowid")).map_err(database(doing))?;
        let moves = statement
            .query_map(params![id], |row| read_move(row, 0).map(|(_, one)| one))
            .and_then(|rows| rows.collect::<Result<Vec<_>, _>>())
            .map_err(database(doing))?;
        Ok(moves)
    }

    /// The stage `session` proposed for task `id` at `at`, replacing an earlier proposal. The idea does not move. Whether there
    /// was a task by that id.
    pub fn propose_idea_stage(&mut self, id: &str, stage: KeptStage, session: &str, at: &str) -> Result<bool, WriteError> {
        let doing = "keeping a proposed stage";
        let tx = self.conn.transaction().map_err(database(doing))?;
        let Some(now) = Self::stage_in(&tx, id, doing)? else { return Ok(false) };
        if now == stage {
            return Ok(true);
        }
        tx.execute(
            "INSERT OR REPLACE INTO idea_proposals (row_id, stage, by_session, at) VALUES (?1, ?2, ?3, ?4)",
            params![id, stage.as_str(), session, at],
        )
        .map_err(database(doing))?;
        tx.commit().map_err(database(doing))?;
        Ok(true)
    }

    /// Link task `id` to `link`, at the end of its links; linking what is linked changes nothing. Whether there was a task by
    /// that id.
    pub fn link_idea(&mut self, id: &str, link: &KeptIdeaLink) -> Result<bool, WriteError> {
        let doing = "linking an idea";
        let tx = self.conn.transaction().map_err(database(doing))?;
        if Self::stage_in(&tx, id, doing)?.is_none() {
            return Ok(false);
        }
        tx.execute(
            "INSERT OR IGNORE INTO idea_links (row_id, kind, link_key, title, position)
             VALUES (?1, ?2, ?3, ?4, (SELECT COALESCE(MAX(position) + 1, 0) FROM idea_links WHERE row_id = ?1))",
            params![id, link.kind, link.key, link.title],
        )
        .map_err(database(doing))?;
        tx.commit().map_err(database(doing))?;
        Ok(true)
    }

    /// Take the link of that `kind` and `key` off task `id`; one it did not have changes nothing. Whether there was a task by
    /// that id.
    pub fn unlink_idea(&mut self, id: &str, kind: &str, key: &str) -> Result<bool, WriteError> {
        let doing = "unlinking an idea";
        let tx = self.conn.transaction().map_err(database(doing))?;
        if Self::stage_in(&tx, id, doing)?.is_none() {
            return Ok(false);
        }
        tx.execute("DELETE FROM idea_links WHERE row_id = ?1 AND kind = ?2 AND link_key = ?3", params![id, kind, key]).map_err(database(doing))?;
        tx.commit().map_err(database(doing))?;
        Ok(true)
    }

    /// The features a `done` idea folded into, as slugs. Whether there was a task by that id.
    pub fn set_idea_folded_into(&mut self, id: &str, slugs_json: &str) -> Result<bool, WriteError> {
        self.conn
            .execute("UPDATE project_rows SET folded_into = ?2 WHERE id = ?1 AND kind = 'task'", params![id, slugs_json])
            .map(|changed| changed > 0)
            .map_err(database("keeping what an idea folded into"))
    }

    /// Whether he removed an idea of that title from `project`, whoever added it.
    pub fn idea_was_removed(&self, project: &str, title: &str) -> Result<bool, WriteError> {
        self.conn
            .query_row(
                "SELECT COUNT(*) FROM removed_ideas WHERE project = ?1 AND title = ?2",
                params![project, normalised_title(title)],
                |row| row.get::<_, i64>(0),
            )
            .map(|found| found > 0)
            .map_err(database("reading the ideas he removed"))
    }

    /// Everything an idea keeps besides its row, gone with the rows `gone`: its moves, proposal, links and page, and its
    /// title is remembered per project so no Job writes it back. Run before the rows are deleted.
    pub(crate) fn idea_records_dropped(tx: &rusqlite::Transaction<'_>, gone: &[String]) -> Result<(), WriteError> {
        let doing = "removing what an idea keeps";
        for id in gone {
            let added: Option<(String, String, String)> = tx
                .query_row("SELECT project_id, added_by, title FROM project_rows WHERE id = ?1 AND kind = 'task'", params![id], |row| {
                    Ok((row.get(0)?, row.get(1)?, row.get(2)?))
                })
                .optional()
                .map_err(database(doing))?;
            if let Some((project, by, title)) = added {
                tx.execute(
                    "INSERT OR IGNORE INTO removed_ideas (project, added_by, title) VALUES (?1, ?2, ?3)",
                    params![project, by, normalised_title(&title)],
                )
                .map_err(database(doing))?;
            }
            for table in ["idea_moves", "idea_proposals", "idea_links"] {
                tx.execute(&format!("DELETE FROM {table} WHERE row_id = ?1"), params![id]).map_err(database(doing))?;
            }
            tx.execute("DELETE FROM project_pages WHERE kind = 'idea' AND id = ?1", params![id]).map_err(database(doing))?;
        }
        Ok(())
    }

    /// The idea fields of the rows `rows` read: each proposal, newest move and link, and who added it.
    pub(crate) fn fill_ideas(&self, rows: &mut [(String, KeptProjectRow)], at: &HashMap<String, usize>) -> Result<(), WriteError> {
        let doing = "reading the ideas";
        let mut statement = self
            .conn
            .prepare(&format!("SELECT {MOVE_COLUMNS} FROM idea_moves WHERE rowid IN (SELECT MAX(rowid) FROM idea_moves GROUP BY row_id)"))
            .map_err(database(doing))?;
        let moves = statement
            .query_map([], |row| read_move(row, 0))
            .and_then(|rows| rows.collect::<Result<Vec<_>, _>>())
            .map_err(database(doing))?;
        for (task, last) in moves {
            if let Some(idea) = at.get(&task).and_then(|at| idea_of(&mut rows[*at].1)) {
                idea.last_move = Some(last);
            }
        }
        let mut statement = self
            .conn
            .prepare(
                "SELECT p.row_id, p.stage, p.by_session, s.title, p.at FROM idea_proposals p
                 LEFT JOIN sessions s ON s.id = p.by_session",
            )
            .map_err(database(doing))?;
        let proposals = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    KeptIdeaProposal {
                        stage: KeptStage::read(&row.get::<_, String>(1)?).unwrap_or_default(),
                        by: KeptHolder { session: row.get(2)?, title: row.get(3)? },
                        at: row.get(4)?,
                    },
                ))
            })
            .and_then(|rows| rows.collect::<Result<Vec<_>, _>>())
            .map_err(database(doing))?;
        for (task, proposal) in proposals {
            if let Some(idea) = at.get(&task).and_then(|at| idea_of(&mut rows[*at].1)) {
                idea.proposed = Some(proposal).filter(|proposal| proposal.stage != idea.stage);
            }
        }
        let mut statement = self.conn.prepare("SELECT row_id, kind, link_key, title FROM idea_links ORDER BY position").map_err(database(doing))?;
        let links = statement
            .query_map([], |row| Ok((row.get::<_, String>(0)?, KeptIdeaLink { kind: row.get(1)?, key: row.get(2)?, title: row.get(3)? })))
            .and_then(|rows| rows.collect::<Result<Vec<_>, _>>())
            .map_err(database(doing))?;
        for (task, link) in links {
            if let Some(idea) = at.get(&task).and_then(|at| idea_of(&mut rows[*at].1)) {
                idea.links.push(link);
            }
        }
        Ok(())
    }
}

fn idea_of(row: &mut KeptProjectRow) -> Option<&mut KeptTaskIdea> {
    match &mut row.item {
        KeptRowItem::Task { idea, .. } => Some(idea),
        KeptRowItem::Issue { .. } => None,
    }
}
