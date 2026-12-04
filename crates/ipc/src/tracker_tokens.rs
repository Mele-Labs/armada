//! A tracker's token kept in this Mac's keychain from Bridge, and which trackers this Mac holds one for.
//! `docs/practices/protocol/projects.md`, *A tracker's token*.
//!
//! **A token crosses the wire once, inward.** It is in `SaveTrackerToken` and in no answer: what comes back says only
//! whether one is kept.

use serde::{Deserialize, Serialize};

use crate::{ManifestId, TrackerTry};

/// A tracker whose token this Mac's keychain does not hold, and what to make and where.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackerToken {
    /// The tracker, as a Manifest or a project names it: `save_tracker_token`'s `tracker`.
    pub tracker: String,
    /// What to make, in a sentence.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub how: Option<String>,
    /// Where it is made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// A tracker that did not answer `list_ranked_issues` while others did, or in time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnansweredTracker {
    /// The repository whose tracker it is. Absent for the project's own tracker.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manifest_id: Option<ManifestId>,
    pub said: String,
}

/// `save_tracker_token`: a token for one tracker, into this Mac's keychain. **`Debug` leaves the token out**, so a
/// request that is logged or a test that fails does not print it.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveTrackerToken {
    pub tracker: String,
    pub token: String,
}

impl std::fmt::Debug for SaveTrackerToken {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("SaveTrackerToken").field("tracker", &self.tracker).finish_non_exhaustive()
    }
}

/// `save_tracker_token`'s answer: the token is kept, and the tracker tried again with it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackerTokenSaved {
    pub tracker: String,
    /// The try with the token. Absent where Fleet serves no repository to try it against.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tried: Option<TrackerTry>,
}

/// One tracker whose token Fleet can keep, for Settings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackerTokenRow {
    pub tracker: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub how: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Whether this Mac's keychain holds its token. The token itself is never read for this.
    pub kept: bool,
}

/// `list_tracker_tokens`: each tracker whose token Fleet keeps in the keychain, by name.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackerTokens {
    pub trackers: Vec<TrackerTokenRow>,
}
