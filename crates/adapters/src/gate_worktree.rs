//! The one detached worktree per repository that Fleet runs a plan gate's Checks in, and the git
//! readings that choose what to run there. `docs/concepts/session/the-plan.md`, *Gates*.
//!
//! **Kept between runs**, so its `target/` stays warm: a run checks out the commit it is for and
//! nothing is cleaned, ignored files included.

use std::path::{Path, PathBuf};

use crate::territory::{git, NotRead};

/// Where the worktree stands, below the repository root.
const AT: &str = ".armada/gate-check";

/// The commit `sha` and the base branch last met at. The remote's copy of `base` is read first, since
/// the local branch may be behind it.
pub fn met_at(dir: &Path, base: &str, sha: &str) -> Result<String, NotRead> {
    git(dir, &["merge-base", &format!("origin/{base}"), sha])
        .or_else(|_| git(dir, &["merge-base", base, sha]))
        .map(|met| met.trim().to_string())
}

/// The paths changed between `met` and `sha`, repository-relative and sorted. A rename is both its paths.
pub fn changed_between(dir: &Path, met: &str, sha: &str) -> Result<Vec<String>, NotRead> {
    let listed = git(dir, &["--no-optional-locks", "diff", "--name-only", "--no-renames", "-z", &format!("{met}...{sha}")])?;
    let mut paths: Vec<String> = listed.split('\0').filter(|name| !name.is_empty()).map(str::to_string).collect();
    paths.sort();
    paths.dedup();
    Ok(paths)
}

/// Where the Check bay's worktree stands, below the repository root. Apart from the gate's, so a
/// bay run and a gate run never move one tree under each other. `docs/concepts/manifest.md`, *The Check bay*.
const BAY: &str = ".armada/check-bay";

/// The repository's gate-check worktree, made on first use and left at `sha`. `root` is the
/// repository's own checkout.
pub fn checked_out(root: &Path, sha: &str) -> Result<PathBuf, NotRead> {
    checked_out_at(root, AT, sha)
}

/// The repository's Check bay worktree, made on first use and left at `sha`. **Always the same path**,
/// so its build output stays warm from one commit to the next.
pub fn bay_checked_out(root: &Path, sha: &str) -> Result<PathBuf, NotRead> {
    checked_out_at(root, BAY, sha)
}

/// Where the train's test lane's worktree stands, below the repository root. Apart from the bay's and the gate's,
/// so a lane run never moves either tree. `docs/concepts/fleet.md`, *The train*.
const LANE: &str = ".armada/test-lane";

/// The repository's test lane worktree, made on first use and left at `sha`. Always the same path, as the bay's is.
pub fn lane_checked_out(root: &Path, sha: &str) -> Result<PathBuf, NotRead> {
    checked_out_at(root, LANE, sha)
}

fn checked_out_at(root: &Path, below: &str, sha: &str) -> Result<PathBuf, NotRead> {
    let at = root.join(below);
    if !at.join(".git").exists() {
        // A folder left from a worktree git no longer lists would be refused.
        git(root, &["worktree", "prune"])?;
        git(root, &["worktree", "add", "--detach", "--force", &at.to_string_lossy(), sha])?;
    }
    git(&at, &["checkout", "--detach", "--force", sha])?;
    Ok(at)
}
