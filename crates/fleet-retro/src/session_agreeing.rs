//! A person's answer to an item of a Session's retro. `agreeing` has the
//! rules, and these are they, for an item named by a Session, its retro's
//! number and its place. **Where the Job goes** differs: a `manifest` fix is
//! proposed on the repository the Session was started in.

use api::Refusal;
use core_model::LessonState;
use ipc::{Lesson, WireError};
use store::KeptSessionLesson;

use crate::agreeing::NO_SUCH_LESSON;
use crate::serving::session_lesson_of;
use crate::session_writing::session_of;
use crate::RetroBook;

/// A `manifest` fix, and the Session was started in no repository Fleet knows.
pub const SESSION_NAMES_NO_REPOSITORY: &str = "fleet.lesson_session_names_no_repository";

impl RetroBook {

    pub async fn disagreed_with_session(
        &self,
        lesson_id: &str,
        (session, retro, ordinal): (String, i64, u32),
    ) -> Result<Lesson, Refusal> {
        self.session_lesson_held(lesson_id, &session, retro, ordinal).await?;
        self.ctx
            .store()
            .lock()
            .await
            .answer_session_lesson(retro, ordinal, LessonState::Discarded)
            .map_err(|why| self.ctx.unwritten(why))?;
        let held = self.session_lesson_held(lesson_id, &session, retro, ordinal).await?;
        self.session_lesson_standing(held).await
    }

    /// The item, only if the retro it names is the Session's.
    pub async fn session_lesson_held(
        &self,
        lesson_id: &str,
        session: &str,
        retro: i64,
        ordinal: u32,
    ) -> Result<KeptSessionLesson, Refusal> {
        self.ctx
            .store()
            .lock()
            .await
            .session_lesson(retro, ordinal)
            .map_err(|cause| self.ctx.unread(store::ReadError::Unreadable(cause)))?
            .filter(|held| held.session_id == session)
            .ok_or_else(|| {
                Refusal::NotFound(WireError::raised(
                    NO_SUCH_LESSON,
                    format!("no retro item is named {lesson_id}"),
                    self.ctx.run_id(),
                ))
            })
    }

    pub async fn session_lesson_standing(&self, held: KeptSessionLesson) -> Result<Lesson, Refusal> {
        let kept = self
            .ctx
            .store()
            .lock()
            .await
            .session(&held.session_id)
            .map_err(|why| self.ctx.unwritten(why))?;
        let named = kept.as_ref().map(session_of).unwrap_or_else(|| ipc::RetroSession {
            id: held.session_id.clone(),
            title: None,
        });
        Ok(session_lesson_of(held, named))
    }
}
