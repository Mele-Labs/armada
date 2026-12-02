//! What a plan group must find out, kept with the plan and answered apart from it.
//! `docs/concepts/session.md`, *The plan*.
//!
//! As `session_plan.rs`, **strings, not the wire's types**: a verdict is `yes` or `no`.

use rusqlite::{params, Connection};

use crate::error::{fault, WriteError};
use crate::open::Store;

/// One question of a group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptPlanQuestion {
    /// Fleet's `q<n>`, kept through a rewording as a task's id is.
    pub id: String,
    pub text: String,
    pub proved_when: String,
    /// Absent while it is open.
    pub answer: Option<KeptPlanAnswer>,
}

/// A question's answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptPlanAnswer {
    /// `yes` or `no`.
    pub verdict: String,
    /// Links or commit ids, one each.
    pub evidence: Vec<String>,
    /// The Job that answered. Absent where the plan's own Job did.
    pub by: Option<String>,
    pub at: String,
}

/// Every question of the plan, in order, each with the id of its group.
pub(crate) fn read(conn: &Connection, session_id: &str) -> rusqlite::Result<Vec<(String, KeptPlanQuestion)>> {
    let mut read = conn.prepare(
        "SELECT group_id, question_id, text, proved_when, verdict, evidence, answered_by, answered_at
         FROM session_plan_questions WHERE session_id = ?1 ORDER BY position",
    )?;
    let rows = read.query_map([session_id], |row| {
        let verdict: Option<String> = row.get(4)?;
        let evidence: String = row.get(5)?;
        let by: Option<String> = row.get(6)?;
        let at: Option<String> = row.get(7)?;
        Ok((
            row.get::<_, String>(0)?,
            KeptPlanQuestion {
                id: row.get(1)?,
                text: row.get(2)?,
                proved_when: row.get(3)?,
                answer: verdict.zip(at).map(|(verdict, at)| KeptPlanAnswer {
                    verdict,
                    evidence: evidence.lines().map(str::to_string).collect(),
                    by,
                    at,
                }),
            },
        ))
    })?;
    let questions = rows.collect::<Result<_, _>>()?;
    Ok(questions)
}

/// Keep the questions of `group_id`, after the plan's whole delete. `from` is the plan-wide position the
/// group's first takes, so the plan reads back in order.
pub(crate) fn keep(conn: &Connection, session_id: &str, group_id: &str, from: usize, questions: &[KeptPlanQuestion]) -> rusqlite::Result<()> {
    for (nth, question) in questions.iter().enumerate() {
        let answer = question.answer.as_ref();
        conn.execute(
            "INSERT INTO session_plan_questions
                 (session_id, group_id, position, question_id, text, proved_when, verdict, evidence, answered_by, answered_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                session_id,
                group_id,
                (from + nth) as i64,
                question.id,
                question.text,
                question.proved_when,
                answer.map(|one| &one.verdict),
                answer.map(|one| one.evidence.join("\n")).unwrap_or_default(),
                answer.and_then(|one| one.by.as_ref()),
                answer.map(|one| &one.at),
            ],
        )?;
    }
    Ok(())
}

impl Store {
    /// Keep `answer` on the plan's question `question_id`, over any it had. Whether the question was held.
    pub fn answer_session_plan_question(&mut self, session_id: &str, question_id: &str, answer: &KeptPlanAnswer) -> Result<bool, WriteError> {
        self.conn
            .execute(
                "UPDATE session_plan_questions SET verdict = ?3, evidence = ?4, answered_by = ?5, answered_at = ?6
                 WHERE session_id = ?1 AND question_id = ?2",
                params![session_id, question_id, answer.verdict, answer.evidence.join("\n"), answer.by, answer.at],
            )
            .map(|changed| changed == 1)
            .map_err(|why| WriteError::Database(fault("answering a plan's question")(why)))
    }
}
