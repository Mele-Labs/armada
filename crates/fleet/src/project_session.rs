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
pub(crate) mod channel;
mod contract;
mod gate;
mod hearing;
mod holds;
mod journal;
mod notes;
mod record;
mod session;
mod undo;
}

pub use gate::OTHER_PROJECT;
pub use hearing::keep_the_ends_told;
pub use contract::{DEFAULT_NAME, FIRST_MATE_REFUSED};
pub use holds::{HOLD_REFUSED, NO_SUCH_HOLD};
pub use notes::{NOTE_NOT_YOURS, NOTE_SETTLE_REFUSED, NO_SUCH_HELD_NOTE};
pub(crate) use notes::NotesNow;
pub use undo::{NOT_UNDONE, NO_SUCH_ACT};
pub use session::NOT_THE_OPERATOR;

/// What a running Fleet holds for the sessions: one writer of the journal and one start or end at a time. In memory.
#[derive(Default)]
pub struct Seat {
    journal: tokio::sync::Mutex<()>,
    session: tokio::sync::Mutex<()>,
    /// Each project's contract as its running session was last told it.
    told: std::sync::Mutex<std::collections::HashMap<String, String>>,
}
