//! What the forge-reading loops keep between their passes.
//!
//! [`Sweep`] is one struct behind one lock, so the pull-request notices, main's
//! hub, the build notices and the catch-up each find their own cursor in the
//! same place. Nothing here is written down: what each loop decides is
//! re-derived from the forge and the store every time.

use std::collections::BTreeMap;
use std::time::Duration;

use core_model::Timestamp;

/// How often the forge is asked about one pull request.
///
/// A newtype rather than a bare `Duration`, like [`Polling`](crate::Polling), so the value cannot
/// be handed to something measuring a different quantity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Noticing(Duration);

impl Noticing {
    pub const fn every(interval: Duration) -> Noticing {
        Noticing(interval)
    }

    pub const fn interval(&self) -> Duration {
        self.0
    }
}

/// What the forge-reading loops last saw, and where each one stands.
///
/// **In memory and never written down.** A cursor that outlived the process
/// would name a position in a list that has since changed, and losing it costs
/// one restart of a rotation over a set that is small by construction.
#[derive(Clone, Debug, Default)]
pub struct Sweep {
    /// When main's CI was last read, and which served repository is next. Their
    /// own, for `crate::issue_noticing`'s reason: `crate::main_ci` reads a
    /// repository and this rotation reads a pull request.
    pub main_last: Option<Timestamp>,
    /// When pull requests were last read to tell their owners, `crate::pull_notices`.
    pub pulls_told_last: Option<Timestamp>,
    /// When the last reading of each Manifest's pull requests that finished began, by Manifest id.
    pub pulls_read: BTreeMap<String, Timestamp>,
    /// The login the forge's command line is signed in as, once it has answered. `crate::my_pulls`.
    pub local_login: Option<String>,
    /// When the build on file was last read to tell sessions, and the commit this process has
    /// told every session of. `crate::build_notices`.
    pub builds_told_last: Option<Timestamp>,
    pub build_told: Option<String>,
    pub main_next: usize,
    /// How the forge answered each repository's last visit, by root. `crate::main_hub`.
    pub forge_visits: BTreeMap<String, ForgeVisit>,
    /// The commits whose merging pull request was asked about, as `repository@commit`.
    pub culprit_asked: std::collections::BTreeSet<String>,
    /// Each repository's open pull requests as last listed, by root. `crate::main_hub`.
    pub pulls: BTreeMap<String, Vec<crate::main_hub::OpenPulled>>,
    /// Each repository's merge queue as last read, by root. `crate::main_hub`.
    pub queues: BTreeMap<String, Vec<adapter_traits::QueueEntry>>,
    /// Each repository's newest merged pull requests as last listed, by root.
    pub merged: BTreeMap<String, Vec<crate::main_hub::MergedPulled>>,
    /// Whether each repository's merge queue is stuck, by root. `crate::queue_watch`.
    pub queue_watch: BTreeMap<String, crate::queue_watch::QueueWatch>,
    /// The CI run on main for each of those merge commits, by root and commit.
    /// A settled one is kept and never asked again.
    pub main_runs: BTreeMap<String, BTreeMap<String, crate::main_hub::MergedRun>>,
    /// Another machine's claim on each repository's red, as last read from the
    /// store, by root. `crate::red_claim`. Never holds this machine's own.
    pub elsewhere: BTreeMap<String, adapter_traits::Holder>,
    /// Each served checkout main moved past and that could not be caught up,
    /// by root, and why. `crate::catching_up`.
    pub held_back: BTreeMap<String, adapter_traits::HeldBack>,
    /// The pull request each held checkout's uncommitted files went up as, by
    /// root, on a person's press. Kept with the hold and dropped with it, so a
    /// later hold starts without one. `crate::catching_up`.
    pub checkout_sent: BTreeMap<String, ipc::CheckoutPullRequest>,
    /// One pull request reading at a time in each repository, by root: the watch's or a
    /// refresh's. `crate::pull_notices`.
    pub pull_readings: BTreeMap<String, std::sync::Arc<tokio::sync::Mutex<()>>>,
    /// The wire types a pull request changes, by repository, number and commit, so a reading costs
    /// the forge one ask. `crate::wire_notices`.
    pub wire_types: BTreeMap<String, Vec<crate::wire_types::TypeChange>>,
    /// The pull requests whose event stream is attached, which the pull reading leaves to their
    /// events. `crate::pull_hearing`.
    pub heard_live: crate::pull_hearing::Live,
}

/// When the forge last answered a repository's whole visit, and when it first stopped answering.
#[derive(Clone, Debug, Default)]
pub struct ForgeVisit {
    pub read_at: Option<Timestamp>,
    pub quiet_since: Option<Timestamp>,
    /// Why, as of the latest unanswered visit.
    pub quiet_reason: Option<ipc::QuietReason>,
}
