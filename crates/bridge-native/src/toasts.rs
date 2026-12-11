//! Toasts: what is raised during the day, in the window's bottom trailing corner (`floating-layers.md`,
//! Toast): Fleet's states, the presses Fleet did not take, Jobs started, ideas kept and reviews asked of him.
//! Each stays until he presses it or closes it, and the sitting's history keeps it either way.

mod view;

#[cfg(test)]
pub use view::told_so_far;
pub use view::{at_rest, bind, fleet, job_started, kept_for_later, reading, ready_asked, refused_too_large, tell, tell_refused, BellSlot, Tell, Toasts, READY_TAG};

/// A state of Fleet the app reads for itself, raised as a toast for as long as it lasts: Fleet alive
/// and not answering. Bridge raises it, since Fleet is not there to send it; the
/// title bar reads it (`titlebar::fleet_down`). Fleet stopped or on another build is the centred panel's.
#[derive(Clone, Debug, PartialEq)]
pub struct FleetNotice {
    pub id: &'static str,
    pub headline: gpui::SharedString,
    pub next: gpui::SharedString,
    pub code: &'static str,
    /// A fault draws the red edge; a degraded state the degraded one.
    pub fault: bool,
    /// What the toast offers, where it is a state he can end himself.
    pub act: Option<NoticeAct>,
    /// A state he may leave as it is, such as two Macs on different builds: it draws a close, and once closed
    /// stays gone until its words change.
    pub closable: bool,
}

/// A press a held state's toast offers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoticeAct {
    /// The agents' account is signed out for every Job: Sign in, or the ring while `running`. `account`
    /// is its name as Fleet sends it, empty where Fleet does not say.
    SignIn { running: bool, account: gpui::SharedString },
}
