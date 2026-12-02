//! The one warm build of the base per repository on this Mac: a detached checkout at [`CHECKOUT`]
//! that Fleet moves to each new tip and builds, and every lease clones a slot's build folders from.
//! **Ready only while its marker names a commit**, written once every `setup.seed.warm` command
//! succeeded there, so no lease clones a folder half way to a new commit.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use super::git::{git, is_checkout};

/// Where the warm checkout sits under the repository's root.
pub const CHECKOUT: &str = ".armada/warm";

/// Beside the checkout and not in it, so the checkout's own tree never holds it.
const READY: &str = ".armada/warm.ready";

/// The warm checkout of the repository at `root`.
pub fn checkout(root: &Path) -> PathBuf {
    root.join(CHECKOUT)
}

/// The commit the warm checkout was built at, where its build finished; `None` while it builds,
/// after it failed, and where there is none.
pub fn ready(root: &Path) -> Option<String> {
    let said = fs::read_to_string(root.join(READY)).ok()?;
    let commit = said.trim();
    (!commit.is_empty() && checkout(root).is_dir()).then(|| commit.to_string())
}

/// Unmark the warm checkout, then put it at `commit`, made the first time. Answers where it is.
pub fn moved_to(root: &Path, commit: &str) -> Result<PathBuf, String> {
    let marker = root.join(READY);
    match fs::remove_file(&marker) {
        Ok(()) => {}
        Err(why) if why.kind() == ErrorKind::NotFound => {}
        Err(why) => return Err(format!("{}: {why}", marker.display())),
    }
    let at = checkout(root);
    if is_checkout(&at) {
        git(&at, &["switch", "--detach", "--discard-changes", "--quiet", commit])?;
    } else {
        // `--force`: a warm checkout deleted by hand is still registered, and add refuses it otherwise.
        let path = at.to_string_lossy();
        git(root, &["worktree", "add", "--force", "--detach", "--quiet", &path, commit])?;
    }
    Ok(at)
}

/// Mark the warm checkout built at `commit`. **Only after every warm command succeeded.**
pub fn mark_ready(root: &Path, commit: &str) -> Result<(), String> {
    let marker = root.join(READY);
    fs::write(&marker, commit).map_err(|why| format!("{}: {why}", marker.display()))
}
