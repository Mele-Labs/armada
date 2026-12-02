//! What a Job holds, standing in the states of its lifecycles. The design is "Workspaces,
//! lifecycles and rules", *Lifecycles*.
//!
//! **Nothing here publishes, starts a Session or reaches a tracker, the forge or a repository.**
//! [`reading`] turns what a source says into the vocabulary `core_model` reads a state from,
//! [`holding`] hands it to the instance through `observe`, [`ruling`] plans what a Job's rules do
//! about it and [`writing`] says whether a repository can do it. Fleet's `lifecycles` is the glue:
//! it hears the events, asks the sources and publishes, and calls [`LifecycleBook`] for the store.

pub mod acting;
pub mod copying;
pub mod ending;
pub mod holding;
pub mod kinds;
pub mod looking;
pub mod polling;
pub mod reading;
pub mod ruling;
pub mod saying;
pub mod serving;
pub mod wire;
pub mod writing;

use adapter_traits::TicketState;
use fleet_context::Context;

/// What a Job holds, as the store keeps it. Fleet holds one over the same [`Context`] it holds.
pub struct LifecycleBook {
    ctx: Context,
}

impl LifecycleBook {
    pub fn new(ctx: Context) -> LifecycleBook {
        LifecycleBook { ctx }
    }
}

/// The state of the ticket Armada carries that a tracker's `state` is. **The one place the two
/// vocabularies meet**: the match has no wildcard, so a state added to either fails to build here.
pub fn ticket_state_id(state: TicketState) -> &'static str {
    match state {
        TicketState::ToDo => "todo",
        TicketState::InProgress => "in_progress",
        TicketState::InReview => "in_review",
        TicketState::Closed => "closed",
    }
}

pub fn ticket_state_ids() -> [&'static str; 4] {
    TicketState::ALL.map(ticket_state_id)
}
