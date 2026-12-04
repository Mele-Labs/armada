//! One hosted session per project, kept for the first mate that replaces the Operator
//! (`.armada/documents/first-mate.html`, *What goes first*). The Operator that ran on it was deleted on 1 Dec 2026.
//!
//! What stays is what the first mate is built on: the session itself, with no repository, no slot and no Manifest
//! (`session`), its hand-on at the context limit (`session_host::replacing`), the wake on a Job's end or merge
//! (`hearing`, written to `journal`), and the gate that keeps its calls inside its own project (`gate`, read at the
//! door by `api::door`'s `operator_held`).
//!
//! **A project's session runs while its first mate contract is on** (`contract`), which only the person's own route
//! writes.

internal! {
mod brings;
pub(crate) mod channel;
mod contract;
mod defaults;
mod errands;
mod gate;
mod hearing;
mod holds;
pub(crate) mod item_reading;
mod journal;
mod notes;
mod notes_across;
mod reminders;
mod session;
pub mod skills;
mod starts;
mod record;
mod undo;
mod wakes;
}

pub use gate::OTHER_PROJECT;
pub use hearing::keep_the_ends_told;
pub use brings::BRINGS_EXAMPLE_REFUSED;
pub use contract::{contract_checked, DEFAULT_NAME, FIRST_MATE_REFUSED};
pub use errands::{ERRAND_ENDED, ERRAND_REFUSED, NO_SUCH_ERRAND};
pub use holds::{HOLD_REFUSED, NO_SUCH_HOLD};
pub use item_reading::{ITEM_READING_CLOSED, ITEM_READING_ELSEWHERE, ITEM_READING_REFUSED};
pub use notes::{NOTE_NOT_YOURS, NOTE_SETTLE_REFUSED, NO_SUCH_HELD_NOTE};
pub(crate) use notes::NotesNow;
pub use reminders::{NO_SUCH_REMINDER, REMINDER_REFUSED};
pub use starts::{NO_SUCH_START, START_REFUSED, START_SETTLED};
pub use wakes::EVERY as WAKES_EVERY;
pub use undo::{NOT_UNDONE, NO_SUCH_ACT};
pub use session::NOT_THE_OPERATOR;

/// What a running Fleet holds for the sessions: one writer of the journal and one start or end at a time. In memory.
#[derive(Default)]
pub struct Seat {
    journal: tokio::sync::Mutex<()>,
    session: tokio::sync::Mutex<()>,
    /// Each project's contract as its running session was last told it.
    told: std::sync::Mutex<std::collections::HashMap<String, String>>,
    /// The projects whose first mate was past its daily token cap when the last tick read it (`wakes`), each with the
    /// instant a tick first read it past, RFC 3339. Lost on a restart, so the first tick after reads it past from then.
    capped: std::sync::Mutex<std::collections::HashMap<String, String>>,
}
