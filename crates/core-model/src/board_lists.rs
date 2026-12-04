//! A project's pinned commands and open decisions, as its file keeps them under `look.pinned` and `look.decisions`.
//! `docs/practices/protocol/projects.md`, *Pinned commands* and *Open decisions*.
//!
//! **Plain words, kept as written**, as a metric recipe is. Whether a pinned command may run on this Mac is Fleet's,
//! read against what he confirmed here, and never a flag in the file.

use alloc::string::String;
use alloc::vec::Vec;

/// A command pinned to the Checks block: one shell line run in a member repository's main checkout, or in Fleet's copy of
/// one of its branches. **None of the optional parts is the pin as it always was.**
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PinnedCommand {
    /// Unique in the project, lower case with dashes.
    pub id: String,
    pub title: String,
    /// The member repository it runs in, by its Manifest id.
    pub repository: String,
    /// The shell line, as written, `{name}` standing for an input.
    pub run: String,
    pub inputs: Vec<PinnedInput>,
    /// Absent is the main checkout.
    pub runs_in: Option<PinnedPlace>,
    /// Absent is before the first run.
    pub asks: Option<PinnedAsks>,
    pub dry_run: Option<String>,
}

impl PinnedCommand {
    /// Whether it uses any part a pin did not have at first: a pin with none runs exactly as those did.
    pub fn is_plain(&self) -> bool {
        self.inputs.is_empty() && self.runs_in.is_none() && self.asks.is_none() && self.dry_run.is_none()
    }
}

/// A value asked for at each run.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PinnedInput {
    pub name: String,
    pub label: String,
    /// Empty takes any text.
    pub choices: Vec<String>,
    pub default: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PinnedPlace {
    Checkout,
    /// Fleet's copy of the branch the input of this name gives.
    BranchCopy { branch_input: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinnedAsks {
    FirstRun,
    EveryRun,
}

/// A question the project waits on him for, noted by a Job or by him, and the outcome once it is settled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectDecision {
    pub id: String,
    /// The question in plain words.
    pub question: String,
    /// Who noted it: a Job's title, or `you`.
    pub noted_by: String,
    pub noted_at: String,
    /// Absent while it is open.
    pub outcome: Option<String>,
    pub settled_by: Option<String>,
    pub settled_at: Option<String>,
}
