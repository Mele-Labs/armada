//! One hosted session per project, kept for the first mate that replaces the Operator
//! (`.armada/documents/first-mate.html`, *What goes first*). The Operator that ran on it was deleted on 1 Dec 2026.
//!
//! What stays is what the first mate is built on: the session itself, with no repository, no slot and no Manifest
//! (`session`), its hand-on at the context limit (`session_host::replacing`), the wake on a Job's end or merge
//! (`hearing`, written to `journal`), and the gate that keeps its calls inside its own project (`gate`, read at the
//! door by `api::door`'s `operator_held`).
//!
//! **Nothing starts a session until the first mate brings its contract**: no project wants one (`session`).

internal! {
mod gate;
mod hearing;
mod journal;
mod session;
}

pub use gate::OTHER_PROJECT;
pub use hearing::keep_the_ends_told;
pub use session::{NOT_THE_OPERATOR, TITLE};

/// What a running Fleet holds for the sessions: one writer of the journal and one start or end at a time. In memory.
#[derive(Default)]
pub struct Seat {
    journal: tokio::sync::Mutex<()>,
    session: tokio::sync::Mutex<()>,
}
