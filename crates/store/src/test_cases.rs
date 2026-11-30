//! A feature's test cases, and a sub project goal's, each a number in its suite over versions of its words.
//! `docs/concepts/feature-catalog.md`, *Test cases*.
//!
//! **A version is never rewritten**: an edit is a new row, and his confirm is the one column set after the fact.

use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};

use crate::error::{fault, WriteError};
use crate::open::Store;

/// Who wrote a version, as the table names it.
pub mod case_source {
    /// A Job, from the feature's page, the code and his sentences.
    pub const DRAFTED: &str = "drafted";
    /// A Job, from a sheet or a doc that already held it.
    pub const IMPORTED: &str = "imported";
    /// He wrote it, from Bridge.
    pub const WRITTEN: &str = "written";
}

/// One case: where it belongs and its number there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptTestCase {
    pub id: String,
    pub project: String,
    /// The feature's id, empty for a sub project's case.
    pub feature_id: String,
    /// The sub project's id, empty for a feature's case.
    pub sub_project: String,
    /// Within its feature or sub project, from 1. Given by [`Store::add_test_cases`].
    pub number: u32,
    pub made_at: String,
}

/// One step: what is done, and how it is checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptCaseStep {
    pub does: String,
    /// `screen`, `log`, `request` or `command`.
    pub checked_by: String,
    pub check: String,
}

/// One version of a case's words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptCaseVersion {
    pub case_id: String,
    /// From 1. Given by the store as it keeps the row.
    pub version: u32,
    pub title: String,
    pub preconditions: String,
    pub steps: Vec<KeptCaseStep>,
    pub expected: String,
    /// One of [`case_source`].
    pub source: String,
    /// What an import came from, empty otherwise.
    pub from_where: String,
    /// The Job that wrote it, empty for his own.
    pub job: String,
    pub written_at: String,
    /// His confirm. Absent until then.
    pub confirmed_at: Option<String>,
}

fn failed(doing: &'static str) -> impl Fn(rusqlite::Error) -> WriteError {
    move |why| WriteError::Database(fault(doing)(why))
}

fn steps_json(steps: &[KeptCaseStep]) -> String {
    Value::Array(steps.iter().map(|one| json!({ "does": one.does, "checked_by": one.checked_by, "check": one.check })).collect()).to_string()
}

fn steps_of(raw: &str) -> Vec<KeptCaseStep> {
    let text = |step: &Value, key: &str| step.get(key).and_then(Value::as_str).unwrap_or_default().to_string();
    match serde_json::from_str::<Value>(raw) {
        Ok(Value::Array(steps)) => steps.iter().map(|step| KeptCaseStep { does: text(step, "does"), checked_by: text(step, "checked_by"), check: text(step, "check") }).collect(),
        _ => Vec::new(),
    }
}

const CASE_COLUMNS: &str = "id, project, feature_id, sub_project, number, made_at";
const VERSION_COLUMNS: &str = "case_id, version, title, preconditions, steps, expected, source, from_where, job, written_at, confirmed_at";

fn case_of(row: &rusqlite::Row<'_>) -> rusqlite::Result<KeptTestCase> {
    Ok(KeptTestCase { id: row.get(0)?, project: row.get(1)?, feature_id: row.get(2)?, sub_project: row.get(3)?, number: row.get(4)?, made_at: row.get(5)? })
}

fn version_of(row: &rusqlite::Row<'_>) -> rusqlite::Result<KeptCaseVersion> {
    Ok(KeptCaseVersion {
        case_id: row.get(0)?,
        version: row.get(1)?,
        title: row.get(2)?,
        preconditions: row.get(3)?,
        steps: steps_of(&row.get::<_, String>(4)?),
        expected: row.get(5)?,
        source: row.get(6)?,
        from_where: row.get(7)?,
        job: row.get(8)?,
        written_at: row.get(9)?,
        confirmed_at: row.get(10)?,
    })
}

fn insert_version(conn: &rusqlite::Connection, version: &KeptCaseVersion, number: u32) -> rusqlite::Result<usize> {
    conn.execute(
        "INSERT INTO test_case_versions (case_id, version, title, preconditions, steps, expected, source, from_where, job, written_at, confirmed_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            version.case_id,
            number,
            version.title,
            version.preconditions,
            steps_json(&version.steps),
            version.expected,
            version.source,
            version.from_where,
            version.job,
            version.written_at,
            version.confirmed_at,
        ],
    )
}

impl Store {
    /// Keep new cases, each with its first version, all in one suite, numbered after the suite's last in the order given.
    /// **All or none.** The cases as kept, with their numbers.
    pub fn add_test_cases(&mut self, cases: Vec<(KeptTestCase, KeptCaseVersion)>) -> Result<Vec<KeptTestCase>, WriteError> {
        let doing = "keeping test cases";
        let transaction = self.conn.transaction().map_err(failed(doing))?;
        let mut kept = Vec::new();
        for (mut case, first) in cases {
            let last: u32 = transaction
                .query_row(
                    "SELECT COALESCE(MAX(number), 0) FROM test_cases WHERE project = ?1 AND feature_id = ?2 AND sub_project = ?3",
                    params![case.project, case.feature_id, case.sub_project],
                    |row| row.get(0),
                )
                .map_err(failed(doing))?;
            case.number = last + 1;
            transaction
                .execute(
                    "INSERT INTO test_cases (id, project, feature_id, sub_project, number, made_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![case.id, case.project, case.feature_id, case.sub_project, case.number, case.made_at],
                )
                .map_err(failed(doing))?;
            insert_version(&transaction, &KeptCaseVersion { case_id: case.id.clone(), ..first }, 1).map_err(failed(doing))?;
            kept.push(case);
        }
        transaction.commit().map_err(failed(doing))?;
        Ok(kept)
    }

    /// Keep a new version of a case's words, after its last. The version's number.
    pub fn add_test_case_version(&mut self, version: &KeptCaseVersion) -> Result<u32, WriteError> {
        let doing = "keeping a version of a test case";
        let transaction = self.conn.transaction().map_err(failed(doing))?;
        let last: u32 = transaction
            .query_row("SELECT COALESCE(MAX(version), 0) FROM test_case_versions WHERE case_id = ?1", [&version.case_id], |row| row.get(0))
            .map_err(failed(doing))?;
        insert_version(&transaction, version, last + 1).map_err(failed(doing))?;
        transaction.commit().map_err(failed(doing))?;
        Ok(last + 1)
    }

    /// His confirm of one version, at `at`. A version confirmed before keeps its first confirm. Whether the version is held.
    pub fn confirm_test_case_version(&mut self, case_id: &str, version: u32, at: &str) -> Result<bool, WriteError> {
        self.conn
            .execute("UPDATE test_case_versions SET confirmed_at = COALESCE(confirmed_at, ?3) WHERE case_id = ?1 AND version = ?2", params![case_id, version, at])
            .map(|changed| changed > 0)
            .map_err(failed("confirming a test case"))
    }

    /// One case by its id.
    pub fn test_case(&self, id: &str) -> Result<Option<KeptTestCase>, WriteError> {
        self.conn
            .query_row(&format!("SELECT {CASE_COLUMNS} FROM test_cases WHERE id = ?1"), [id], case_of)
            .optional()
            .map_err(failed("reading a test case"))
    }

    /// The cases of one suite of `project`, a feature's or a sub project's with the other empty, by number.
    pub fn test_cases_of(&self, project: &str, feature_id: &str, sub_project: &str) -> Result<Vec<KeptTestCase>, WriteError> {
        let doing = "reading a suite's test cases";
        let mut statement = self
            .conn
            .prepare(&format!("SELECT {CASE_COLUMNS} FROM test_cases WHERE project = ?1 AND feature_id = ?2 AND sub_project = ?3 ORDER BY number"))
            .map_err(failed(doing))?;
        let rows = statement.query_map(params![project, feature_id, sub_project], case_of).map_err(failed(doing))?;
        rows.collect::<Result<_, _>>().map_err(failed(doing))
    }

    /// Every version of a case, oldest first.
    pub fn test_case_versions(&self, case_id: &str) -> Result<Vec<KeptCaseVersion>, WriteError> {
        let doing = "reading the versions of a test case";
        let mut statement =
            self.conn.prepare(&format!("SELECT {VERSION_COLUMNS} FROM test_case_versions WHERE case_id = ?1 ORDER BY version")).map_err(failed(doing))?;
        let rows = statement.query_map([case_id], version_of).map_err(failed(doing))?;
        rows.collect::<Result<_, _>>().map_err(failed(doing))
    }
}
