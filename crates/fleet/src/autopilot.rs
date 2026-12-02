//! Autopilot: a repository works its own backlog from one instruction until a person pauses or
//! stops it. #2092, `docs/concepts/autopilot.md`, which has the parts and the rules.
//!
//! **A Fleet record that starts Sessions, and neither a Session nor a Job.** Fleet does what is
//! deterministic: the room, the caps, Pause and Stop. The judgement is two model calls made the
//! way the Session proposer's is, each of which ends, so neither holds a place a Session needs.
//!
//! **Only a sure pick starts unasked.** [`picking::SurePick`] has no public constructor: only
//! reading the picker's answer makes one, and only a sure pick starts a Session with no person
//! pressing. The owner's call of 11 Oct 2026, `2026-10-11-autopilots-clear-picks-start-unasked.md`.
//!
//! **The pure half is `fleet_autopilot`**: the caps, the three questions and how each answer is read,
//! and the book over the store. What is here passes, publishes and starts Sessions, and every old path
//! is re-exported so no caller changes.

internal! {
mod acts;
mod decisions;
mod editing;
mod landing;
mod pass;
mod red;
mod reviewing;
mod set_aside;
mod starting;
pub(crate) mod wire;
}

pub use fleet_autopilot::{bounds, deciding, destructive, picking, sentence, sorting};
pub use fleet_autopilot::{Asking, Remembered};

pub use bounds::{room, Cap, Caps, NotResumed, Settings, Spent, Standing, State, Unsettable};
pub use decisions::keep_deciding;
pub use pass::keep_autopiloting;
pub use picking::{candidates, picked, read_pick, Candidate, NotPicked, Pick, SetAside, SurePick};
pub use sentence::{read_settings, settings_from, NotRead, ProposedSettings, Quoted};
