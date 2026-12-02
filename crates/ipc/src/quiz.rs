//! A quiz a Job runs through Fleet: rounds of questions, each round one Needs you item.

use serde::{Deserialize, Serialize};

use crate::sessions::SessionId;

/// `quiz`: the Job sends one round of a quiz and ends its turn. Fleet keeps the round, writes the quiz's page and
/// messages the Job when the person sends the round back. `crates/ipc/operations/quiz.toml`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SendQuizRound {
    /// Which session sends it. **Read only where the connection places no hosted session**, as `AddPart`'s.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
    /// The quiz's title, such as `First mate`. One page per title per Job.
    pub quiz: String,
    /// One to four questions. None, with a `summary`, only sets the summary of the quiz's newest round.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub questions: Vec<QuizQuestion>,
    /// Topics still to settle, shown at the round's end and, where the quiz ends with some left, on the page.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub left: Vec<String>,
    /// The agent's pick at the round's end: false is *Keep going* first, true is *Wrap up* first.
    #[serde(default, skip_serializing_if = "is_false")]
    pub wrap_pick: bool,
    /// The agent's summary for the top of the page. Replaces the previous one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
}

/// One question of a round: two to four options, the agent's pick first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuizQuestion {
    /// A stable id. **The same id in a later round is the question asked again or reworded.** Fleet fills one where
    /// it is absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Ends with `?`.
    pub question: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub header: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub multi: bool,
    pub options: Vec<QuizOption>,
}

/// One option, and what choosing it costs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuizOption {
    pub label: String,
    pub cost: String,
}

/// What `quiz` answers the Job: the round as Fleet kept it, and what to do next.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuizRoundSent {
    /// The round's id.
    pub round: String,
    /// The round's place in its quiz, 1 first.
    pub number: u32,
    /// What the Job does now: end its turn, and Fleet tells it when he sends the round.
    pub next: String,
}

/// What Bridge reads: a round waiting on the person, carried on its Needs you item (`WaitingItem::quiz`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuizView {
    /// The round's id.
    pub round: String,
    pub quiz: String,
    /// The round's place in its quiz, 1 first.
    pub number: u32,
    /// The quiz's page, its path in the Job's worktree.
    pub page: String,
    pub questions: Vec<QuizQuestionView>,
    pub left: Vec<String>,
    pub wrap_pick: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuizQuestionView {
    pub id: String,
    pub question: String,
    pub header: String,
    pub multi: bool,
    pub options: Vec<QuizOption>,
    /// The Discuss talk so far, oldest first.
    pub talk: Vec<QuizSaid>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuizSaid {
    pub by: QuizSpeaker,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuizSpeaker {
    You,
    Agent,
}

/// `POST /sessions/quiz/answer`: the person presses Send round, after the round-end step.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnswerQuizRound {
    pub session_id: SessionId,
    /// The round's id.
    pub round: String,
    pub answers: Vec<QuizAnswer>,
    pub end: QuizEnd,
}

/// What the person said to one question.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuizAnswer {
    /// The question's id.
    pub question: String,
    /// The labels of the options chosen.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chosen: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub other: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub skipped: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub more_like_this: bool,
}

/// How the person ends a round.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum QuizEnd {
    KeepGoing,
    WrapUp,
    Other { text: String },
    /// Fleet's own, kept when he dismisses the round: the quiz ends with nothing answered. Refused from `answer_quiz_round`.
    Dismissed,
}

/// `POST /sessions/quiz/discuss`: the person's words on one question, from Discuss on the card or on a page row.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscussQuizQuestion {
    pub session_id: SessionId,
    pub round: String,
    /// The question's id.
    pub question: String,
    pub text: String,
}

fn is_false(value: &bool) -> bool {
    !*value
}
