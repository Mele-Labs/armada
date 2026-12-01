//! UAT rounds: the cases a round pinned, its session Jobs, every run of a case and what a session changed in the
//! environment. `docs/practices/protocol/uat-rounds.md`.
//!
//! **Every run is kept**, never overwritten: the round's result for a case is its newest run, and the older ones are
//! the case's history across rounds. Whether a change is allowed is Fleet's to decide; this keeps what it decided.

use std::collections::BTreeMap;

use rusqlite::{params, OptionalExtension};
use serde_json::Value;

use crate::error::{fault, WriteError};
use crate::open::Store;

/// One round, whole, as [`Store::uat_round`] loads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptRound {
    pub id: String,
    pub project: String,
    /// The feature's id, empty for a sub project's round.
    pub feature_id: String,
    /// The sub project's id, empty for a feature's round.
    pub sub_project: String,
    pub release: String,
    pub expected_version: String,
    pub repository: String,
    pub environment: String,
    pub started_at: String,
    /// The Job that started it, empty where he did from Bridge.
    pub started_by: String,
    pub signed_off_at: Option<String>,
    /// By the order they were kept in.
    pub cases: Vec<KeptRoundCase>,
    /// Oldest first.
    pub sessions: Vec<KeptRoundSession>,
    /// Oldest first.
    pub changes: Vec<KeptEnvironmentChange>,
}

/// One Set up of a round.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptSetUp {
    pub round: String,
    /// The session Job that ran it, empty where he did from Bridge.
    pub session_id: String,
    pub at: String,
    /// Each check, as the wire writes it. Opaque here.
    pub checks: String,
}

/// A case as a round pinned it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptRoundCase {
    pub case_id: String,
    pub number: u32,
    /// The feature's slug, empty for a sub project's own case.
    pub feature: String,
    pub title: String,
    pub version: u32,
    pub trimmed: bool,
    /// His reason, empty until he waives it.
    pub waiver: String,
    pub waived_at: Option<String>,
    /// Its newest run in this round. Read, never written through this.
    pub latest: Option<KeptCaseRun>,
}

/// One session Job of a round.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptRoundSession {
    pub session_id: String,
    /// `full` or `retest`.
    pub kind: String,
    /// The case ids it runs.
    pub cases: Vec<String>,
    pub started_at: String,
}

/// One run of a case in a session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptCaseRun {
    pub round: String,
    pub case_id: String,
    pub session_id: String,
    /// `passed`, `failed` or `blocked`.
    pub result: String,
    pub note: String,
    /// Each step's evidence, as the wire writes it. Opaque here.
    pub steps: String,
    pub at: String,
}

/// A change a session made to the environment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptEnvironmentChange {
    /// The row's id, what a put-back names. Ignored where a change is kept.
    pub id: i64,
    pub session_id: String,
    pub what: String,
    /// The allowed command or saved request Fleet ran, empty otherwise.
    pub ran: String,
    pub put_back: String,
    pub at: String,
}

fn failed(doing: &'static str) -> impl Fn(rusqlite::Error) -> WriteError {
    move |why| WriteError::Database(fault(doing)(why))
}

fn cases_json(cases: &[String]) -> String {
    Value::Array(cases.iter().map(|one| Value::String(one.clone())).collect()).to_string()
}

fn cases_of(raw: &str) -> Vec<String> {
    match serde_json::from_str::<Value>(raw) {
        Ok(Value::Array(cases)) => cases.iter().filter_map(Value::as_str).map(str::to_string).collect(),
        _ => Vec::new(),
    }
}

const ROUND_COLUMNS: &str = "id, project, feature_id, sub_project, release, expected_version, repository, environment, started_at, started_by, signed_off_at";
const RUN_COLUMNS: &str = "round, case_id, session_id, result, note, steps, at";

fn round_of(row: &rusqlite::Row<'_>) -> rusqlite::Result<KeptRound> {
    Ok(KeptRound {
        id: row.get(0)?,
        project: row.get(1)?,
        feature_id: row.get(2)?,
        sub_project: row.get(3)?,
        release: row.get(4)?,
        expected_version: row.get(5)?,
        repository: row.get(6)?,
        environment: row.get(7)?,
        started_at: row.get(8)?,
        started_by: row.get(9)?,
        signed_off_at: row.get(10)?,
        cases: Vec::new(),
        sessions: Vec::new(),
        changes: Vec::new(),
    })
}

fn run_of(row: &rusqlite::Row<'_>) -> rusqlite::Result<KeptCaseRun> {
    Ok(KeptCaseRun { round: row.get(0)?, case_id: row.get(1)?, session_id: row.get(2)?, result: row.get(3)?, note: row.get(4)?, steps: row.get(5)?, at: row.get(6)? })
}

impl Store {
    /// Keep a new round and the cases it pinned, in one transaction. Its sessions and changes are kept as they come.
    pub fn keep_uat_round(&mut self, round: &KeptRound) -> Result<(), WriteError> {
        let doing = "keeping a UAT round";
        let transaction = self.conn.transaction().map_err(failed(doing))?;
        transaction
            .execute(
                &format!("INSERT INTO uat_rounds ({ROUND_COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)"),
                params![
                    round.id,
                    round.project,
                    round.feature_id,
                    round.sub_project,
                    round.release,
                    round.expected_version,
                    round.repository,
                    round.environment,
                    round.started_at,
                    round.started_by,
                    round.signed_off_at,
                ],
            )
            .map_err(failed(doing))?;
        for case in &round.cases {
            transaction
                .execute(
                    "INSERT INTO uat_round_cases (round, case_id, number, feature, title, version, trimmed, waiver, waived_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                    params![round.id, case.case_id, case.number, case.feature, case.title, case.version, case.trimmed, case.waiver, case.waived_at],
                )
                .map_err(failed(doing))?;
        }
        transaction.commit().map_err(failed(doing))
    }

    /// One round, whole: its cases each with its newest run, its sessions and its changes.
    pub fn uat_round(&self, id: &str) -> Result<Option<KeptRound>, WriteError> {
        let doing = "reading a UAT round";
        let Some(round) = self.conn.query_row(&format!("SELECT {ROUND_COLUMNS} FROM uat_rounds WHERE id = ?1"), [id], round_of).optional().map_err(failed(doing))? else {
            return Ok(None);
        };
        self.round_filled(round).map(Some)
    }

    /// The rounds of `project`, newest first, and only one suite's where `feature_id` or `sub_project` is given.
    pub fn uat_rounds_of(&self, project: &str, feature_id: Option<&str>, sub_project: Option<&str>) -> Result<Vec<KeptRound>, WriteError> {
        let doing = "reading UAT rounds";
        let mut statement = self
            .conn
            .prepare(&format!(
                "SELECT {ROUND_COLUMNS} FROM uat_rounds WHERE project = ?1 AND (?2 IS NULL OR feature_id = ?2) AND (?3 IS NULL OR sub_project = ?3)
                 ORDER BY started_at DESC, rowid DESC"
            ))
            .map_err(failed(doing))?;
        let rounds: Vec<KeptRound> = statement.query_map(params![project, feature_id, sub_project], round_of).map_err(failed(doing))?.collect::<Result<_, _>>().map_err(failed(doing))?;
        rounds.into_iter().map(|round| self.round_filled(round)).collect()
    }

    fn round_filled(&self, mut round: KeptRound) -> Result<KeptRound, WriteError> {
        let doing = "reading a UAT round's cases";
        let mut latest: BTreeMap<String, KeptCaseRun> = BTreeMap::new();
        let mut statement = self.conn.prepare(&format!("SELECT {RUN_COLUMNS} FROM uat_case_runs WHERE round = ?1 ORDER BY id")).map_err(failed(doing))?;
        for run in statement.query_map([&round.id], run_of).map_err(failed(doing))? {
            let run = run.map_err(failed(doing))?;
            latest.insert(run.case_id.clone(), run);
        }
        let mut statement = self
            .conn
            .prepare("SELECT case_id, number, feature, title, version, trimmed, waiver, waived_at FROM uat_round_cases WHERE round = ?1 ORDER BY rowid")
            .map_err(failed(doing))?;
        let cases = statement.query_map([&round.id], |row| {
            let case_id: String = row.get(0)?;
            Ok(KeptRoundCase {
                latest: latest.remove(&case_id),
                case_id,
                number: row.get(1)?,
                feature: row.get(2)?,
                title: row.get(3)?,
                version: row.get(4)?,
                trimmed: row.get(5)?,
                waiver: row.get(6)?,
                waived_at: row.get(7)?,
            })
        });
        round.cases = cases.map_err(failed(doing))?.collect::<Result<_, _>>().map_err(failed(doing))?;
        let mut statement = self.conn.prepare("SELECT session_id, kind, cases, started_at FROM uat_round_sessions WHERE round = ?1 ORDER BY rowid").map_err(failed(doing))?;
        let sessions = statement.query_map([&round.id], |row| {
            Ok(KeptRoundSession { session_id: row.get(0)?, kind: row.get(1)?, cases: cases_of(&row.get::<_, String>(2)?), started_at: row.get(3)? })
        });
        round.sessions = sessions.map_err(failed(doing))?.collect::<Result<_, _>>().map_err(failed(doing))?;
        let mut statement = self.conn.prepare("SELECT id, session_id, what, ran, put_back, at FROM uat_environment_changes WHERE round = ?1 ORDER BY id").map_err(failed(doing))?;
        let changes = statement.query_map([&round.id], |row| {
            Ok(KeptEnvironmentChange { id: row.get(0)?, session_id: row.get(1)?, what: row.get(2)?, ran: row.get(3)?, put_back: row.get(4)?, at: row.get(5)? })
        });
        round.changes = changes.map_err(failed(doing))?.collect::<Result<_, _>>().map_err(failed(doing))?;
        Ok(round)
    }

    /// Keep a round's next session.
    pub fn keep_uat_session(&mut self, round: &str, session: &KeptRoundSession) -> Result<(), WriteError> {
        self.conn
            .execute(
                "INSERT INTO uat_round_sessions (round, session_id, kind, cases, started_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![round, session.session_id, session.kind, cases_json(&session.cases), session.started_at],
            )
            .map(|_| ())
            .map_err(failed("keeping a UAT session"))
    }

    /// Keep a run of a case. It is the round's newest for that case from now.
    pub fn keep_case_run(&mut self, run: &KeptCaseRun) -> Result<(), WriteError> {
        self.conn
            .execute(
                &format!("INSERT INTO uat_case_runs ({RUN_COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)"),
                params![run.round, run.case_id, run.session_id, run.result, run.note, run.steps, run.at],
            )
            .map(|_| ())
            .map_err(failed("keeping a case's run"))
    }

    /// Keep a change a session made to the round's environment. Answers its id.
    pub fn keep_environment_change(&mut self, round: &str, change: &KeptEnvironmentChange) -> Result<i64, WriteError> {
        self.conn
            .execute(
                "INSERT INTO uat_environment_changes (round, session_id, what, ran, put_back, at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![round, change.session_id, change.what, change.ran, change.put_back, change.at],
            )
            .map(|_| self.conn.last_insert_rowid())
            .map_err(failed("keeping an environment change"))
    }

    /// How change `id` of `round` was put back. Whether the round holds the change.
    pub fn put_back_environment_change(&mut self, round: &str, id: i64, put_back: &str) -> Result<bool, WriteError> {
        self.conn
            .execute("UPDATE uat_environment_changes SET put_back = ?3 WHERE round = ?1 AND id = ?2", params![round, id, put_back])
            .map(|changed| changed > 0)
            .map_err(failed("keeping how a change was put back"))
    }

    /// Keep a Set up of a round. The newest is the round's.
    pub fn keep_uat_set_up(&mut self, set_up: &KeptSetUp) -> Result<(), WriteError> {
        self.conn
            .execute(
                "INSERT INTO uat_set_ups (round, session_id, at, checks) VALUES (?1, ?2, ?3, ?4)",
                params![set_up.round, set_up.session_id, set_up.at, set_up.checks],
            )
            .map(|_| ())
            .map_err(failed("keeping a UAT round's Set up"))
    }

    /// The round's newest Set up.
    pub fn uat_set_up(&self, round: &str) -> Result<Option<KeptSetUp>, WriteError> {
        self.conn
            .query_row(
                "SELECT round, session_id, at, checks FROM uat_set_ups WHERE round = ?1 ORDER BY id DESC LIMIT 1",
                [round],
                |row| Ok(KeptSetUp { round: row.get(0)?, session_id: row.get(1)?, at: row.get(2)?, checks: row.get(3)? }),
            )
            .optional()
            .map_err(failed("reading a UAT round's Set up"))
    }

    /// The round `session` is the newest session of, where that round is not signed off.
    pub fn uat_round_of_newest_session(&self, session: &str) -> Result<Option<String>, WriteError> {
        self.conn
            .query_row(
                "SELECT s.round FROM uat_round_sessions s JOIN uat_rounds r ON r.id = s.round
                 WHERE s.session_id = ?1 AND r.signed_off_at IS NULL
                   AND s.rowid = (SELECT MAX(rowid) FROM uat_round_sessions WHERE round = s.round)
                 ORDER BY s.rowid DESC LIMIT 1",
                [session],
                |row| row.get(0),
            )
            .optional()
            .map_err(failed("reading the round of a session"))
    }

    /// Every run of a case, in every round, oldest first.
    pub fn case_runs(&self, case_id: &str) -> Result<Vec<KeptCaseRun>, WriteError> {
        let doing = "reading a case's runs";
        let mut statement = self.conn.prepare(&format!("SELECT {RUN_COLUMNS} FROM uat_case_runs WHERE case_id = ?1 ORDER BY id")).map_err(failed(doing))?;
        let rows = statement.query_map([case_id], run_of).map_err(failed(doing))?;
        rows.collect::<Result<_, _>>().map_err(failed(doing))
    }

    /// Leave a case out of a round, or put it back. Whether the round holds the case.
    pub fn trim_round_case(&mut self, round: &str, case_id: &str, trimmed: bool) -> Result<bool, WriteError> {
        self.conn
            .execute("UPDATE uat_round_cases SET trimmed = ?3 WHERE round = ?1 AND case_id = ?2", params![round, case_id, trimmed])
            .map(|changed| changed > 0)
            .map_err(failed("trimming a round's case"))
    }

    /// His waiver of a case, with its reason. Whether the round holds the case.
    pub fn waive_round_case(&mut self, round: &str, case_id: &str, reason: &str, at: &str) -> Result<bool, WriteError> {
        self.conn
            .execute("UPDATE uat_round_cases SET waiver = ?3, waived_at = ?4 WHERE round = ?1 AND case_id = ?2", params![round, case_id, reason, at])
            .map(|changed| changed > 0)
            .map_err(failed("waiving a round's case"))
    }

    /// His sign-off. A round signed off before keeps its first. Whether the round is held.
    pub fn sign_off_uat_round(&mut self, round: &str, at: &str) -> Result<bool, WriteError> {
        self.conn
            .execute("UPDATE uat_rounds SET signed_off_at = COALESCE(signed_off_at, ?2) WHERE id = ?1", params![round, at])
            .map(|changed| changed > 0)
            .map_err(failed("signing off a UAT round"))
    }
}
