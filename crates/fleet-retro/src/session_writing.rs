//! How a Session is named in its retro and in its items, and what its agent is
//! asked. Writing the retro is Fleet's (`retro::session_writing` in `fleet`):
//! it reads the Session's thread and asks its live agent.

use api::Refusal;
use ipc::{RetroSession, WireError};
use store::KeptSession;

use crate::RetroBook;

/// A Session with nothing since its last retro, or nothing yet.
pub const NOTHING_NEW: &str = "fleet.session_retro_nothing_new";

/// What the agent is asked. **One fixed message**, so no model writes to it.
pub fn note_asked(since: Option<&str>) -> String {
    format!(
        "What got in your way since {}? One line per thing, or 'nothing'.",
        since.unwrap_or("this job began")
    )
}

/// The Session a retro or an item names.
pub fn session_of(session: &KeptSession) -> RetroSession {
    RetroSession {
        id: session.id.clone(),
        title: session.title.clone(),
    }
}

/// How a Session's address reads: its handle.
pub fn handle_of(session: &str) -> String {
    fleet_context::address_of(session)
}

impl RetroBook {
    /// A press to write a retro of a Session with nothing new since its last.
    pub fn nothing_new(&self, id: &str) -> Refusal {
        Refusal::Unacceptable(WireError::raised(
            NOTHING_NEW,
            format!("job {id} has nothing since its last retro to write about"),
            self.ctx.run_id(),
        ))
    }
}
