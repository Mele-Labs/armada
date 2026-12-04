//! A project's pinned commands and open decisions, as its file keeps them under `look.pinned` and `look.decisions`.
//! `docs/practices/protocol/projects.md`, *Pinned commands* and *Open decisions*.
//!
//! **Plain words, kept as written**, as a metric recipe is. Whether a pinned command may run on this Mac is Fleet's,
//! read against what he confirmed here, and never a flag in the file.

use alloc::string::String;

/// A command pinned to the Checks block: one shell line run in a member repository's main checkout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PinnedCommand {
    /// Unique in the project, lower case with dashes.
    pub id: String,
    pub title: String,
    /// The member repository it runs in, by its Manifest id.
    pub repository: String,
    /// The shell line, as written.
    pub run: String,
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
