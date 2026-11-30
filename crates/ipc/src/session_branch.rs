//! A Job's branch as one patch, for its Changes tab before any pull request exists:
//! `get_session_branch_patch` in `crates/ipc/operations/`.

use serde::{Deserialize, Serialize};

/// Everything the Job's worktree changed since its branch met the base: commits, uncommitted and
/// untracked writes alike, as git prints a unified diff, a `diff --git` header per file. Empty
/// where the worktree is as the base has it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionBranchPatch {
    /// The Job's branch, as its slot holds it.
    pub branch: String,
    pub patch: String,
    /// Set where Fleet cut `patch` short of what git printed, at a line or byte bound. The text is
    /// still whole lines of the start of the change.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cut: bool,
}
