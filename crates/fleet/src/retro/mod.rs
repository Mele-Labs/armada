//! A Session's retro: once it has run, what got in the way while it ran, and
//! whose way. `docs/concepts/retro.md` is the concept.
//!
//! **Fleet's half.** The record, the questions and a person's answers to the
//! items are `fleet_retro`'s, over the store; what is left here reaches a
//! hosted Session or starts one. [`session_writing`] asks a model once per
//! Session, off the turn, and asks its live agent first; [`session_files`]
//! reads what the agent CLI kept of it; [`live_rows`] draws the retro's row
//! on the Session's thread while it is written; [`lessons`] serves
//! `api::Retros` and starts a Session on an item a person agrees with; [`worked`]
//! serves the retro's *What it worked with* part and hands its updates to the Job.

internal! {
mod lessons;
mod live_rows;
mod session_files;
mod session_writing;
mod worked;
}

pub use fleet_retro::record;
pub use fleet_retro::{has_news, ARMADAS_OWN, ASK, LANDS_IN, REVIEW, SESSION_QUESTION, TEXTS};
