//! A person's answer to a retro item: agree or disagree.
//! `docs/concepts/retro.md`, *Agree and disagree*.
//!
//! **Agreeing is the one place a retro acts**, and it acts by starting a
//! Session on the item: that is `starting`. Disagreeing keeps the row and
//! lists it nowhere a person has not asked for.

use api::Refusal;
use ipc::{Lesson, WireError};

use crate::RetroBook;

/// No item answers to that id. A 404.
pub const NO_SUCH_LESSON: &str = "fleet.no_such_lesson";
/// An item written before 23.15, which names no place its fix lands. A 422:
/// where its Session would go is not Fleet's to guess.
pub const LESSON_NAMES_NO_PLACE: &str = "fleet.lesson_names_no_place";
/// The Manifest id of the repository Armada itself is built in. **A name and
/// not a probe**: Fleet holds no marker for which repository it is, and a
/// machine that serves Armada serves it under this id.
pub const ARMADAS_OWN: &str = "armada";

impl RetroBook {

    /// Disagree with an item. The row stays, `discarded`. **An item already
    /// answered answers with where it stands**: a Session started is never
    /// taken back by pressing this.
    pub async fn disagreed_with(&self, lesson_id: &str) -> Result<Lesson, Refusal> {
        let session = crate::serving::parsed_session(lesson_id)
            .ok_or_else(|| self.no_such_lesson(lesson_id))?;
        self.disagreed_with_session(lesson_id, session).await
    }

    pub fn no_such_lesson(&self, lesson_id: &str) -> Refusal {
        Refusal::NotFound(WireError::raised(
            NO_SUCH_LESSON,
            format!("no retro item is named {lesson_id}"),
            self.ctx.run_id(),
        ))
    }
}

