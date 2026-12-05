//! A Session's retro and the Lessons listing. `docs/concepts/retro.md`.
//!
//! **A seventh surface, for [`Studios`](super::Studios)' reason.** Both reads
//! are about what a Session's thread says once it is over.

use std::future::Future;
use std::sync::Arc;

use ipc::{
    AskLessonAnswer, Retro, LandsIn, Lesson, LessonAsk, LessonReview, LessonSessionStarted,
    LessonState, LessonsSessionStarted,
    Lessons, ManifestId, HandWorked, WorkedWith,
};

use crate::daemon::Refusal;

#[api_twin::twin]
pub trait Retros: Send + Sync + 'static {

    /// `get_session_retro`: retro number `retro` of a Session, or its newest, `pending` with its
    /// record so far where it has none. [`Refusal::NotFound`] where no
    /// Session is `session_id`.
    fn get_session_retro(
        &self,
        session_id: String,
        retro: Option<i64>,
    ) -> impl Future<Output = Result<Retro, Refusal>> + Send;

    /// `write_session_retro`: write one now, covering what happened since the
    /// last, and answer when it is written. [`Refusal::IllegalMove`] while one
    /// is being written; [`Refusal::Unacceptable`] where there is nothing new
    /// and no retro to answer with.
    fn write_session_retro(
        self: Arc<Self>,
        session_id: String,
    ) -> impl Future<Output = Result<Retro, Refusal>> + Send;

    /// `get_retro_worked_with`: the newest retro's *What it worked with* part, each entry with its suggestion.
    /// Empty where no retro is written; [`Refusal::NotFound`] where no Session is `session_id`.
    fn get_retro_worked_with(
        &self,
        session_id: String,
    ) -> impl Future<Output = Result<WorkedWith, Refusal>> + Send;

    /// `hand_retro_worked_with`: one message of the person's to the Session naming each update, kept handed.
    /// [`Refusal::Unacceptable`] for no ids or one the newest retro does not hold.
    fn hand_retro_worked_with(
        self: Arc<Self>,
        session_id: String,
        hand: HandWorked,
    ) -> impl Future<Output = Result<WorkedWith, Refusal>> + Send;

    /// `list_lessons` — up to `most` items in `state`, newest retro first, and
    /// `state` absent is `open`.
    /// `manifest_id` absent is every repository served, and `lands_in` absent
    /// is every place a fix lands.
    fn list_lessons(
        &self,
        manifest_id: Option<ManifestId>,
        lands_in: Option<LandsIn>,
        state: Option<LessonState>,
        most: u32,
    ) -> impl Future<Output = Result<Lessons, Refusal>> + Send;


    /// `start_lesson_session`: agreeing by starting a hosted Session on the
    /// item's repository, and its first message sent at once, so the Session
    /// runs. A `kit` item's starts where the retro's own Job worked. An item already answered answers with the
    /// Session started for it, and an answered item with none is
    /// [`Refusal::IllegalMove`]. A send that is refused leaves the item agreed
    /// with the Session, and is [`Refusal::Unacceptable`] naming it.
    fn start_lesson_session(
        self: Arc<Self>,
        lesson_id: String,
    ) -> impl Future<Output = Result<LessonSessionStarted, Refusal>> + Send;

    /// `start_lessons_session`: one hosted Session for several items, each
    /// `open` and in one repository, sent one brief listing them all. Pressed
    /// again on items that stand with the one Session, it answers with that
    /// Session and starts nothing. Any other item not `open`, or items in two
    /// repositories, is [`Refusal::Unacceptable`] and claims none.
    fn start_lessons_session(
        self: Arc<Self>,
        lesson_ids: Vec<String>,
    ) -> impl Future<Output = Result<LessonsSessionStarted, Refusal>> + Send;

    /// `disagree_lesson`. The item is kept, `discarded`.
    fn disagree_lesson(
        &self,
        lesson_id: String,
    ) -> impl Future<Output = Result<Lesson, Refusal>> + Send;

    /// `file_lesson`: file an issue for an item in its repository's tracker. An item
    /// already filed answers as it stands, and one answered another way is
    /// [`Refusal::IllegalMove`]. [`Refusal::Unacceptable`] where the repository has
    /// no tracker; [`Refusal::Fault`] where the tracker refused, and the item is open.
    fn file_lesson(
        &self,
        lesson_id: String,
    ) -> impl Future<Output = Result<Lesson, Refusal>> + Send;

    /// `keep_lesson`: keep a `future_jobs` item's line in the Logbook, or a
    /// `first_mate` item. [`Refusal::Unacceptable`] for an `owner` item.
    fn keep_lesson(
        &self,
        lesson_id: String,
    ) -> impl Future<Output = Result<Lesson, Refusal>> + Send;

    /// `review_lessons`: one model call over the open items, read together.
    /// Nothing is stored. [`Refusal::Unacceptable`] where the Manifest is not
    /// one Fleet serves; an empty open set answers empty and makes no call.
    fn review_lessons(
        &self,
        manifest_id: Option<ManifestId>,
    ) -> impl Future<Output = Result<LessonReview, Refusal>> + Send;

    /// `ask_lesson`: one model call about one item, answered from its record.
    /// [`Refusal::NotFound`] where no item has the id; [`Refusal::Unacceptable`]
    /// for an empty or over-long question or history.
    fn ask_lesson(
        &self,
        lesson_id: String,
        ask: LessonAsk,
    ) -> impl Future<Output = Result<AskLessonAnswer, Refusal>> + Send;
}
