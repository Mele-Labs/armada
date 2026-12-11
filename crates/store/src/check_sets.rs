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
    /// It re-ran the tools a fix round touched: it ends that round, and is told to nobody.
    pub rerun: bool,
    /// When the Job's fix round on this set ended. Absent while it is open, and on a set never told.
    pub round_ended_at: Option<String>,
}

/// What the Job said of one finding, `fixed` with the commit, `for_owner` or `disputed`, or the owner after it,
/// `waived` or `sent_back`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptCheckMark {
    pub finding: String,
    pub mark: String,
    pub commit: Option<String>,
    pub why: Option<String>,
    pub marked_at: String,
    /// The owner's line, where he waived it.
    pub reason: Option<String>,
    /// When he sent it back, while its one more round is owed.
    pub sent_back_at: Option<String>,
}

/// The Needs you card of one pull request, as its wire body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptCheckCard {
    pub manifest_id: String,
    pub number: u64,
    pub card: String,
    pub raised_at: String,
}

const COLUMNS: &str = "id, session_id, manifest_id, number, head, started_at, told_at, rerun, round_ended_at";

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
        rerun: row.get::<_, i64>(7)? != 0,
        round_ended_at: row.get(8)?,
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

    /// Keep what the Job said of a finding, replacing what it said before. **What the owner said stays**: his
    /// waive's line, and that he sent it back.
    pub fn keep_check_mark(&mut self, set: i64, finding: &str, mark: &str, commit: Option<&str>, why: Option<&str>, at: &str) -> Result<(), WriteError> {
        self.conn
            .execute(
                "INSERT INTO check_set_marks (set_id, finding, mark, commit_id, why, marked_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6) \
                 ON CONFLICT (set_id, finding) DO UPDATE SET mark = excluded.mark, commit_id = excluded.commit_id, why = excluded.why, \
                 marked_at = excluded.marked_at",
                params![set, finding, mark, commit, why, at],
            )
            .map(drop)
            .map_err(failed("keeping what a Job said of a finding"))
    }

    /// The owner waived a finding with `reason`. The Job's `why`, a dispute's reason among them, stays beside it.
    pub fn waive_check_mark(&mut self, set: i64, finding: &str, reason: &str, at: &str) -> Result<(), WriteError> {
        self.conn
            .execute(
                "INSERT INTO check_set_marks (set_id, finding, mark, reason, marked_at) VALUES (?1, ?2, 'waived', ?3, ?4) \
                 ON CONFLICT (set_id, finding) DO UPDATE SET mark = 'waived', reason = excluded.reason, sent_back_at = NULL, \
                 marked_at = excluded.marked_at",
                params![set, finding, reason, at],
            )
            .map(drop)
            .map_err(failed("keeping that the owner waived a finding"))
    }

    /// The owner sent a finding back to the Job for one more round, which stands until its tool runs again.
    pub fn send_back_check_mark(&mut self, set: i64, finding: &str, at: &str) -> Result<(), WriteError> {
        self.conn
            .execute(
                "INSERT INTO check_set_marks (set_id, finding, mark, sent_back_at, marked_at) VALUES (?1, ?2, 'sent_back', ?3, ?3) \
                 ON CONFLICT (set_id, finding) DO UPDATE SET mark = 'sent_back', commit_id = NULL, sent_back_at = excluded.sent_back_at, \
                 marked_at = excluded.marked_at",
                params![set, finding, at],
            )
            .map(drop)
            .map_err(failed("keeping that the owner sent a finding back"))
    }

    /// The round a sent-back finding was owed is under way: its tool runs again.
    pub fn end_send_back(&mut self, set: i64, finding: &str) -> Result<(), WriteError> {
        self.conn
            .execute("UPDATE check_set_marks SET sent_back_at = NULL WHERE set_id = ?1 AND finding = ?2", params![set, finding])
            .map(drop)
            .map_err(failed("keeping that a sent-back finding's round began"))
    }

    /// The owner dismissed a finding from his card, in the set it stands in. Dismissing it twice keeps the first.
    pub fn dismiss_check_finding(&mut self, set: i64, finding: &str, at: &str) -> Result<(), WriteError> {
        self.conn
            .execute(
                "INSERT INTO check_finding_dismissals (set_id, finding, dismissed_at) VALUES (?1, ?2, ?3) ON CONFLICT DO NOTHING",
                params![set, finding, at],
            )
            .map(drop)
            .map_err(failed("keeping that the owner dismissed a finding"))
    }

    /// The findings of a set the owner dismissed from his card.
    pub fn check_findings_dismissed(&self, set: i64) -> Result<Vec<String>, WriteError> {
        let doing = "reading the findings the owner dismissed";
        let mut statement = self
            .conn
            .prepare("SELECT finding FROM check_finding_dismissals WHERE set_id = ?1 ORDER BY finding")
            .map_err(failed(doing))?;
        let rows = statement.query_map([set], |row| row.get(0)).map_err(failed(doing))?;
        rows.collect::<Result<_, _>>().map_err(failed(doing))
    }

    /// The set re-ran the tools of a fix round, so it ends the round and is told to nobody.
    pub fn mark_check_set_rerun(&mut self, id: i64) -> Result<(), WriteError> {
        self.conn
            .execute("UPDATE check_sets SET rerun = 1 WHERE id = ?1", [id])
            .map(drop)
            .map_err(failed("keeping that a set re-ran a fix round"))
    }

    /// The Job's fix round on a set ended at `at`. **True only the first time**, so two ends of it start one re-run.
    pub fn end_check_round(&mut self, id: i64, at: &str) -> Result<bool, WriteError> {
        self.conn
            .execute("UPDATE check_sets SET round_ended_at = ?2 WHERE id = ?1 AND round_ended_at IS NULL", params![id, at])
            .map(|changed| changed > 0)
            .map_err(failed("keeping that a fix round ended"))
    }

    /// A told set the Job is told again opens its round again.
    pub fn reopen_check_round(&mut self, id: i64) -> Result<(), WriteError> {
        self.conn
            .execute("UPDATE check_sets SET round_ended_at = NULL WHERE id = ?1", [id])
            .map(drop)
            .map_err(failed("opening a fix round again"))
    }

    /// Keep the card of a pull request, raised at `at` the first time and replaced after.
    pub fn keep_check_card(&mut self, session: &str, manifest: &str, number: u64, card: &str, at: &str) -> Result<(), WriteError> {
        self.conn
            .execute(
                "INSERT INTO check_cards (session_id, manifest_id, number, card, raised_at) VALUES (?1, ?2, ?3, ?4, ?5) \
                 ON CONFLICT (session_id, manifest_id, number) DO UPDATE SET card = excluded.card",
                params![session, manifest, i64::try_from(number).unwrap_or(i64::MAX), card, at],
            )
            .map(drop)
            .map_err(failed("keeping a card of what the review tools left"))
    }

    /// Take a pull request's card down: nothing is left on it.
    pub fn drop_check_card(&mut self, session: &str, manifest: &str, number: u64) -> Result<(), WriteError> {
        self.conn
            .execute(
                "DELETE FROM check_cards WHERE session_id = ?1 AND manifest_id = ?2 AND number = ?3",
                params![session, manifest, i64::try_from(number).unwrap_or(i64::MAX)],
            )
            .map(drop)
            .map_err(failed("taking down a card of what the review tools left"))
    }

    /// The cards a Job holds, oldest raised first.
    pub fn check_cards_of(&self, session: &str) -> Result<Vec<KeptCheckCard>, WriteError> {
        let doing = "reading the cards of what the review tools left";
        let mut statement = self
            .conn
            .prepare("SELECT manifest_id, number, card, raised_at FROM check_cards WHERE session_id = ?1 ORDER BY raised_at, number")
            .map_err(failed(doing))?;
        let rows = statement
            .query_map([session], |row| {
                Ok(KeptCheckCard {
                    manifest_id: row.get(0)?,
                    number: row.get::<_, i64>(1)?.try_into().unwrap_or_default(),
                    card: row.get(2)?,
                    raised_at: row.get(3)?,
                })
            })
            .map_err(failed(doing))?;
        rows.collect::<Result<_, _>>().map_err(failed(doing))
    }

    /// What the Job said of each finding of a set, oldest first.
    pub fn check_marks(&self, set: i64) -> Result<Vec<KeptCheckMark>, WriteError> {
        let doing = "reading what a Job said of its findings";
        let mut statement = self
            .conn
            .prepare(
                "SELECT finding, mark, commit_id, why, marked_at, reason, sent_back_at FROM check_set_marks WHERE set_id = ?1 \
                 ORDER BY marked_at, finding",
            )
            .map_err(failed(doing))?;
        let rows = statement
            .query_map([set], |row| {
                Ok(KeptCheckMark {
                    finding: row.get(0)?,
                    mark: row.get(1)?,
                    commit: row.get(2)?,
                    why: row.get(3)?,
                    marked_at: row.get(4)?,
                    reason: row.get(5)?,
                    sent_back_at: row.get(6)?,
                })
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

    /// Keep `tools` of a set held at the cap, with no run.
    pub fn hold_check_tools(&mut self, set: i64, tools: &[String]) -> Result<(), WriteError> {
        for tool in tools {
            self.conn
                .execute("INSERT INTO check_set_held (set_id, tool) VALUES (?1, ?2) ON CONFLICT DO NOTHING", params![set, tool])
                .map_err(failed("holding a review tool at the cap"))?;
        }
        Ok(())
    }

    /// The tools of a set held at the cap, in the order they were held.
    pub fn check_tools_held(&self, set: i64) -> Result<Vec<String>, WriteError> {
        let doing = "reading the review tools held at the cap";
        let mut statement = self.conn.prepare("SELECT tool FROM check_set_held WHERE set_id = ?1 ORDER BY rowid").map_err(failed(doing))?;
        let tools: Vec<String> = statement.query_map([set], |row| row.get(0)).map_err(failed(doing))?.collect::<Result<_, _>>().map_err(failed(doing))?;
        Ok(tools)
    }

    /// Let a set's held tools go: they start, or are held again, as a new start decides.
    pub fn release_check_tools(&mut self, set: i64) -> Result<(), WriteError> {
        self.conn.execute("DELETE FROM check_set_held WHERE set_id = ?1", [set]).map(drop).map_err(failed("letting held review tools go"))
    }

    /// The head at which the owner last let a pull request's runs go past its cap. `None` where he never did.
    pub fn check_cap_released(&self, manifest: &str, number: u64) -> Result<Option<String>, WriteError> {
        self.conn
            .query_row(
                "SELECT head FROM check_cap_releases WHERE manifest_id = ?1 AND number = ?2",
                params![manifest, i64::try_from(number).unwrap_or(i64::MAX)],
                |row| row.get(0),
            )
            .optional()
            .map_err(failed("reading where the review cap was let go"))
    }

    /// Keep `head` as where the owner let a pull request's runs go past its cap.
    pub fn release_check_cap(&mut self, manifest: &str, number: u64, head: &str) -> Result<(), WriteError> {
        self.conn
            .execute(
                "INSERT INTO check_cap_releases (manifest_id, number, head) VALUES (?1, ?2, ?3) \
                 ON CONFLICT (manifest_id, number) DO UPDATE SET head = excluded.head",
                params![manifest, i64::try_from(number).unwrap_or(i64::MAX), head],
            )
            .map(drop)
            .map_err(failed("keeping where the review cap was let go"))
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
