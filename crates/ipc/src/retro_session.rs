//! What `start_lesson_session` answers, since 23.77, and `start_lessons_session` takes and answers.
//! `docs/concepts/retro.md`, *Start Session*.

use serde::{Deserialize, Serialize};

use crate::Lesson;

/// A Session started for a retro item, and the first message Fleet sent it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LessonSessionStarted {
    /// The item as it now stands: `agreed`, with `session_proposed` set.
    pub lesson: Lesson,
    /// The Session that was started. It holds no process until a message is
    /// sent.
    pub session_id: String,
    /// The first message, written for the agent who will do the work, **as it
    /// was sent**. The Session runs on it at once.
    pub brief: String,
    /// Why the brief was not sent, in Fleet's words, where the Session started
    /// and the send was refused. **The item is still `agreed` with the Session
    /// on it**; Bridge opens it and the person sends by hand. Absent when sent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub send_failed: Option<String>,
}

/// The body of `start_lessons_session`: the open items one Job takes. Since 4 Dec 2026.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartLessonsSession {
    /// `Lesson::id`s, in the order the brief lists them. At least one, each open and in one repository.
    pub lesson_ids: Vec<String>,
}

/// One Session started for several retro items, and the first message Fleet sent it. Since 4 Dec 2026.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LessonsSessionStarted {
    /// The items as they now stand, in the order asked: each `agreed`, with `session_proposed` the one Session.
    pub lessons: Vec<Lesson>,
    /// The Session that was started.
    pub session_id: String,
    /// The first message, listing every item, **as it was sent**.
    pub brief: String,
    /// Why the brief was not sent, as on [`LessonSessionStarted::send_failed`]. Absent when sent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub send_failed: Option<String>,
}
