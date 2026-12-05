//! A Session's retro: once it has run, what got in the way while it ran, and
//! whose way. `docs/concepts/retro.md` is the concept.
//!
//! [`record`] holds the helpers a record is cited with; [`session_record`]
//! assembles it and does no I/O; [`serving`] answers `list_lessons`;
//! [`agreeing`] and [`starting`] answer a person's disagree and start. **Nothing
//! here moves a Session or reaches an agent**: writing a retro, which asks a
//! live agent and draws a row on its thread, and starting a Session on an item
//! are Fleet's, in its `retro` glue, which calls [`RetroBook`] for the store.

pub mod agreeing;
pub mod asking;
pub mod live;
pub mod record;
pub mod reviewing;
pub mod serving;
pub mod session_agreeing;
pub mod session_missed;
pub mod session_question;
pub mod session_record;
pub mod session_time;
pub mod session_writing;
pub mod starting;
pub mod streamed;
pub mod timing_read;
pub mod worked;
pub mod writing;

use fleet_context::Context;

pub use agreeing::{ARMADAS_OWN, LESSON_NAMES_NO_PLACE, NO_SUCH_LESSON};
pub use asking::ASK;
pub use reviewing::REVIEW;
pub use session_agreeing::SESSION_NAMES_NO_REPOSITORY;
pub use session_question::SESSION_QUESTION;
pub use session_record::has_news;
pub use writing::{LANDS_IN, TEXTS};

/// The retros as the store keeps them, and a person's answers to their items.
/// Fleet holds one over the same [`Context`] it holds.
pub struct RetroBook {
    ctx: Context,
}

impl RetroBook {
    pub fn new(ctx: Context) -> RetroBook {
        RetroBook { ctx }
    }
}
