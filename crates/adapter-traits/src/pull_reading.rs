//! What Fleet reads of each open pull request to tell its owner when it fails: the checks on
//! its newest commit, whether it conflicts with the base, and where the forge's merge queue holds
//! it. `docs/concepts/fleet.md`, *Telling the owner of a pull request*.
//!
//! **The forge's facts and nothing else**, `crate::main_ci`'s rule: a check is named as the forge
//! names it, and which owner to tell is Fleet's question. Every word a forge wrote arrives as
//! [`FromOutside`].

use alloc::string::String;
use alloc::vec::Vec;

use crate::{CiState, FromOutside};

/// One check on a pull request's newest commit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FollowedCheck {
    pub name: FromOutside,
    pub state: CiState,
    /// The ruleset gates the pull request on this one: the check named `ci` where there is one,
    /// else every check.
    pub required: bool,
    /// It ended cancelled after about the whole time a job is given, which is a runner that hung
    /// and not a failure of the change.
    pub hung: bool,
    /// Where a person reads its log, where the forge named one.
    pub log_url: Option<FromOutside>,
}

/// Where the forge's merge queue holds a pull request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PullQueue {
    /// Not in the queue.
    Outside,
    /// In the queue and going on.
    Waiting,
    /// In the queue, and the forge marked it unmergeable.
    Unmergeable,
}

/// One open pull request, as followed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FollowedPull {
    pub number: u64,
    pub branch: FromOutside,
    pub url: FromOutside,
    /// The login of whoever opened it, where the forge named one.
    pub author: Option<FromOutside>,
    /// The commit its branch is at, where the forge named one.
    pub head: Option<String>,
    /// The forge says it cannot merge into the base as it stands. An answer not yet computed is
    /// not a conflict.
    pub conflicting: bool,
    pub queue: PullQueue,
    pub checks: Vec<FollowedCheck>,
    /// Its title, where the forge said one.
    pub title: Option<FromOutside>,
    /// Someone asked the forge to merge it once its checks pass.
    pub auto_merge: bool,
    /// It is a draft.
    pub draft: bool,
    /// The forge's review rule is met: the reviews it needs are in and none asks for changes.
    pub approved: bool,
}

impl FollowedPull {
    /// Approved, its deciding checks passed, and nothing stands between it and a merge: not a
    /// draft, no conflict, not queued, no auto-merge asked. What a person with the merge button
    /// is waiting to be told.
    pub fn ready_to_merge(&self) -> bool {
        self.approved
            && !self.draft
            && !self.conflicting
            && !self.auto_merge
            && self.queue == PullQueue::Outside
            && self.passed()
    }

    /// A check that decides the pull request has failed.
    pub fn failed(&self) -> bool {
        self.checks
            .iter()
            .any(|check| check.required && check.state == CiState::Failed)
    }

    /// A check that decides the pull request has not ended: its run is still going.
    pub fn running(&self) -> bool {
        self.checks
            .iter()
            .any(|check| check.required && check.state == CiState::Pending)
    }

    /// Every check that decides the pull request passed, and there is at least one.
    pub fn passed(&self) -> bool {
        let mut deciding = self.checks.iter().filter(|check| check.required).peekable();
        deciding.peek().is_some() && deciding.all(|check| check.state == CiState::Passed)
    }
}

/// The open pull requests, followed. `None` from the call that returns it is a forge that would
/// not answer.
pub type FollowedPulls = Vec<FollowedPull>;
