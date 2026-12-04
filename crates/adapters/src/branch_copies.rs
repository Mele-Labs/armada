//! Fleet's own copy of one branch of a repository, for a pinned command that must not run in the main checkout:
//! `<repo>/.armada/branch-copies/<branch>`, a git worktree on that branch. `docs/practices/protocol/projects.md`,
//! *Pinned commands*.
//!
//! **Made the first time and used again after**, as [`crate::basing`]'s base checkouts are: nothing a person keeps work in
//! lives there, so a copy already on the branch is the answer rather than a collision. **Never a Job's slot**, and never
//! the main checkout, whose unstaged work a checkout of another branch would take.

use std::path::{Path, PathBuf};
use std::process::Command;

const COPIES: &str = ".armada/branch-copies";

/// The copy of `branch` in the repository at `root`, made where it is not there. `Err` is a sentence a person reads.
pub fn branch_copy(root: &Path, branch: &str) -> Result<PathBuf, String> {
    if branch.is_empty() || branch.starts_with('-') || branch.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(format!("{branch:?} is not a branch name."));
    }
    git(root, &["check-ref-format", "--branch", branch]).map_err(|_| format!("{branch} is not a branch name."))?;
    let path = root.join(COPIES).join(folder(branch));
    if std::fs::read_dir(&path).is_ok_and(|mut entries| entries.next().is_some()) {
        let on = git(&path, &["rev-parse", "--abbrev-ref", "HEAD"])?;
        return if on == branch { Ok(path) } else { Err(format!("The copy at {} is on {on}, not {branch}.", path.display())) };
    }
    // A record git kept for a copy whose folder was removed would refuse the add.
    let _ = git(root, &["worktree", "prune"]);
    std::fs::create_dir_all(root.join(COPIES)).map_err(|why| format!("{} was not made: {why}", root.join(COPIES).display()))?;
    let target = path.to_string_lossy().into_owned();
    git(root, &["worktree", "add", "--quiet", &target, branch])?;
    Ok(path)
}

/// One folder a branch, readable and never two branches' alike: `/` cannot stand in a folder name, so the name is
/// tidied and a hash of the branch keeps `a/b` and `a-b` apart.
fn folder(branch: &str) -> String {
    let tidy: String = branch.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') { c } else { '-' }).collect();
    let hash = branch.bytes().fold(0x811c_9dc5_u32, |hash, byte| (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193));
    format!("{}-{hash:08x}", tidy.trim_start_matches('.'))
}

/// What git printed, trimmed, or the sentence it refused with.
fn git(at: &Path, args: &[&str]) -> Result<String, String> {
    let ran = Command::new("git").arg("-C").arg(at).args(args).env("GIT_TERMINAL_PROMPT", "0").output().map_err(|why| format!("git did not start: {why}"))?;
    if ran.status.success() {
        Ok(String::from_utf8_lossy(&ran.stdout).trim().to_string())
    } else {
        let said = String::from_utf8_lossy(&ran.stderr).trim().to_string();
        Err(if said.is_empty() { format!("git {} failed.", args.join(" ")) } else { said })
    }
}

#[cfg(test)]
mod tests {
    use super::folder;

    #[test]
    fn two_branches_never_share_a_folder() {
        assert_ne!(folder("a/b"), folder("a-b"));
        assert!(folder("feature/qa").starts_with("feature-qa-"));
    }
}
