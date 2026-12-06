//! A Job's claim that it met its goal, as the `done` waiting item carries it: Fleet takes the claim and asks
//! the person, where it used to refuse `all_done`. `docs/concepts/session/waiting-on-the-person.md`.

use serde::{Deserialize, Serialize};

/// On a `done` waiting item only: what the card asks him about. Its two options are *Yes*, which ends the
/// Job (once its open pull requests merge, where it has any), and *No*, whose words go to the Job.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DoneClaim {
    /// What the Job set out to do: its plan's headline where it recorded one, else its title.
    pub goal: String,
    /// What is still open, one row each, read again on every read. Absent where nothing is.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub open: Vec<OpenFact>,
    /// Where the retro the claim started stands. Absent on a claim made before a claim wrote one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retro: Option<ClaimRetro>,
    /// Fleet's words for why the retro was not kept, on a `failed` retro alone: `the call failed: …`. Absent on
    /// one that failed before Fleet kept them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retro_why: Option<String>,
}

/// One thing still open as the Job claims done.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenFact {
    pub kind: OpenFactKind,
    /// The thing, in a line: a Later sentence, `PR #812`, a group's title, a feature's slug.
    pub text: String,
    /// Where it stands, where it has a state: `Rolling out`, `waits on a merge`, the sections owed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
}

/// What an open fact is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OpenFactKind {
    /// A follow-up the agent kept with `defer_later` and has not settled.
    Later,
    /// A pull request its lifecycle has not ended.
    PullRequest,
    /// A live watch.
    Watch,
    /// A Job it started that has not ended.
    Job,
    /// A ticket its lifecycle has not ended.
    Ticket,
    /// A deploy its lifecycle has not ended.
    Deploy,
    /// Something of a lifecycle the project defines, not ended.
    Other,
    /// A group of the plan whose gate is open.
    Gate,
    /// A feature its commits named whose sections it has not written.
    FeatureSections,
    /// No picture was shown, where he looks at results.
    Picture,
}

/// Where the retro a done claim started stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClaimRetro {
    /// Being written, or waiting for the Job's turn to end first.
    Pending,
    /// Kept: `get_session_retro` reads it.
    Written,
    /// Not kept. Not tried again for this claim.
    Failed,
}

impl ClaimRetro {
    /// The word the store keeps.
    pub fn word(self) -> &'static str {
        match self {
            ClaimRetro::Pending => "pending",
            ClaimRetro::Written => "written",
            ClaimRetro::Failed => "failed",
        }
    }

    /// The state a kept word names. A word none has reads as none.
    pub fn from_word(word: &str) -> Option<ClaimRetro> {
        [ClaimRetro::Pending, ClaimRetro::Written, ClaimRetro::Failed].into_iter().find(|one| one.word() == word)
    }
}
