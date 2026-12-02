//! The rounds of the quizzes a Job runs through Fleet: each kept whole in one row, so a restart loses none and the
//! Needs you item of an open round is read from here again. The questions, what was left, the answers and how the
//! round ended are JSON Fleet wrote and reads back; this module keeps them as text.

use rusqlite::{params, OptionalExtension};

use crate::error::{fault, WriteError};
use crate::open::Store;

/// One round of a quiz.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptQuizRound {
    pub id: String,
    pub quiz: String,
    /// Its place among the rounds of this quiz in this Job, 1 first.
    pub number: u32,
    pub questions: String,
    pub left: String,
    pub wrap_pick: bool,
    pub summary: Option<String>,
    pub asked_at: String,
    /// Absent while the round waits on him.
    pub answered_at: Option<String>,
    pub answers: Option<String>,
    pub ending: Option<String>,
}

const COLUMNS: &str = "id, quiz, number, questions, left_over, wrap_pick, summary, asked_at, answered_at, answers, ending";

fn round_of(row: &rusqlite::Row<'_>) -> rusqlite::Result<KeptQuizRound> {
    Ok(KeptQuizRound {
        id: row.get(0)?,
        quiz: row.get(1)?,
        number: row.get(2)?,
        questions: row.get(3)?,
        left: row.get(4)?,
        wrap_pick: row.get::<_, i64>(5)? != 0,
        summary: row.get(6)?,
        asked_at: row.get(7)?,
        answered_at: row.get(8)?,
        answers: row.get(9)?,
        ending: row.get(10)?,
    })
}

impl Store {
    /// Keep a new round of `round.quiz`, numbered after that quiz's newest in this Job. Answers the round as kept:
    /// `number` is the store's, whatever the one given says.
    pub fn keep_quiz_round(&mut self, session: &str, round: &KeptQuizRound) -> Result<KeptQuizRound, WriteError> {
        let doing = "keeping a round of a quiz";
        let kept = (|| {
            let transaction = self.conn.transaction()?;
            let number: u32 = transaction.query_row(
                "SELECT COALESCE(MAX(number), 0) + 1 FROM quiz_rounds WHERE session_id = ?1 AND quiz = ?2",
                params![session, round.quiz],
                |row| row.get(0),
            )?;
            transaction.execute(
                &format!("INSERT INTO quiz_rounds (session_id, {COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)"),
                params![
                    session,
                    round.id,
                    round.quiz,
                    number,
                    round.questions,
                    round.left,
                    round.wrap_pick as i64,
                    round.summary,
                    round.asked_at,
                    round.answered_at,
                    round.answers,
                    round.ending,
                ],
            )?;
            transaction.commit()?;
            Ok(KeptQuizRound { number, ..round.clone() })
        })();
        kept.map_err(fault(doing)).map_err(WriteError::Database)
    }

    /// Round `id` of the Job, where there is one.
    pub fn quiz_round(&self, session: &str, id: &str) -> Result<Option<KeptQuizRound>, WriteError> {
        let doing = "reading a round of a quiz";
        self.conn
            .query_row(&format!("SELECT {COLUMNS} FROM quiz_rounds WHERE session_id = ?1 AND id = ?2"), params![session, id], round_of)
            .optional()
            .map_err(fault(doing))
            .map_err(WriteError::Database)
    }

    /// The Job's rounds, oldest first, of the quiz titled `quiz` or of every quiz; only the open ones where `open`.
    pub fn quiz_rounds(&self, session: &str, quiz: Option<&str>, open: bool) -> Result<Vec<KeptQuizRound>, WriteError> {
        let doing = "reading the rounds of a Job's quizzes";
        let read = (|| {
            let mut statement = self.conn.prepare(&format!(
                "SELECT {COLUMNS} FROM quiz_rounds WHERE session_id = ?1 AND (?2 IS NULL OR quiz = ?2) AND (?3 = 0 OR answered_at IS NULL) \
                 ORDER BY asked_at, rowid"
            ))?;
            let rows = statement.query_map(params![session, quiz, open as i64], round_of)?;
            rows.collect::<rusqlite::Result<Vec<_>>>()
        })();
        read.map_err(fault(doing)).map_err(WriteError::Database)
    }

    /// Set round `id`'s summary, for a summary the Job writes once the quiz is answered. `false` where it is not the Job's.
    pub fn sum_up_quiz_round(&mut self, session: &str, id: &str, summary: &str) -> Result<bool, WriteError> {
        let doing = "keeping the summary of a quiz";
        self.conn
            .execute("UPDATE quiz_rounds SET summary = ?3 WHERE session_id = ?1 AND id = ?2", params![session, id, summary])
            .map(|changed| changed > 0)
            .map_err(fault(doing))
            .map_err(WriteError::Database)
    }

    /// Settle round `id` with his answers and how he ended it. `false` where it is not the Job's or is answered already.
    pub fn answer_quiz_round(&mut self, session: &str, id: &str, at: &str, answers: &str, ending: &str) -> Result<bool, WriteError> {
        let doing = "keeping the answers to a round of a quiz";
        self.conn
            .execute(
                "UPDATE quiz_rounds SET answered_at = ?3, answers = ?4, ending = ?5 WHERE session_id = ?1 AND id = ?2 AND answered_at IS NULL",
                params![session, id, at, answers, ending],
            )
            .map(|changed| changed > 0)
            .map_err(fault(doing))
            .map_err(WriteError::Database)
    }
}
