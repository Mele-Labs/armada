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

/// One Session started for several retro items, and the first message Fleet sent it. Since 4 Dec 2026. **Where
/// their repository keeps a cleanup queue, no Session**: each item is filed there, `filed` says how, and
/// `session_id` and `brief` are empty.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LessonsSessionStarted {
    /// The items as they now stand, in the order asked: each `agreed`, with `session_proposed` the one Session, or
    /// with `issue_filed` the issue it was filed in or added to.
    pub lessons: Vec<Lesson>,
    /// The Session that was started. Empty where the items were filed for cleanup.
    pub session_id: String,
    /// The first message, listing every item, **as it was sent**. Empty where the items were filed for cleanup.
    pub brief: String,
    /// Why the brief was not sent, as on [`LessonSessionStarted::send_failed`]. Absent when sent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub send_failed: Option<String>,
    /// What each item came to in the cleanup queue, in the order asked. Absent where a Session was started.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub filed: Vec<LessonFiled>,
}

/// One retro item put in the cleanup queue: the issue it is in now, and whether that issue is new.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LessonFiled {
    /// [`Lesson::id`].
    pub lesson_id: String,
    /// The issue, as the tracker names it.
    pub issue: String,
    pub how: FiledHow,
}

/// How a retro item went into the cleanup queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FiledHow {
    /// A new bug was filed for it.
    Filed,
    /// An open issue already said the same, and the item was added to it as a comment.
    Added,
}
