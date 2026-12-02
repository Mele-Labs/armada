//! A slot's `setup.seed.paths`, cloned from the warm build of the base at each lease and moved out
//! at each release, so every Job starts from main's build and none from the last Job's.
//! The warm checkout is [`super::warm`]'s.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use super::git::read;
use super::trim::locks;
use super::{warm, Pool, Seed};

/// Where a released slot's build folders wait to be deleted: on the slots' own volume, so the
/// move is a rename.
const TRASH: &str = ".armada/trash";

/// Kept across leases with the rest of `WARM` and never reset, even where a seed names them:
/// they are no build of the base.
const NEVER_RESET: &[&str] = &["node_modules", ".gitnexus"];

/// Tells apart two folders trashed in the same nanosecond.
static TRASHED: AtomicUsize = AtomicUsize::new(0);

impl Pool {
    /// Clone each seed path the slot at `slot` lacks from the ready warm checkout, after its
    /// branch is checked out. The warm commit where anything was cloned; `None` where the slot
    /// builds cold.
    pub(super) fn seeded(&self, slot: &Path, seed: Seed<'_>) -> Option<String> {
        let commit = warm::ready(&self.root)?;
        let from = warm::checkout(&self.root);
        let mut cloned = Vec::new();
        for path in &self.seeds {
            let (source, target) = (from.join(path), slot.join(path));
            if !source.is_dir() || target.exists() {
                continue;
            }
            if target.parent().is_some_and(|parent| fs::create_dir_all(parent).is_err()) {
                continue;
            }
            if seed(&source, &target).is_ok() {
                cloned.push(target);
            }
        }
        if cloned.is_empty() {
            return None;
        }
        // Cargo trusts mtimes: a file the slot has and the warm commit has not, written before the
        // clone was built, would read as built. A slot that cannot be guarded builds cold.
        if touched_since(slot, &commit).is_err() {
            for target in &cloned {
                self.trashed(target);
            }
            emptied(self.root.join(TRASH));
            return None;
        }
        Some(commit)
    }

    /// Move each seed path's folder out of a released slot, where the warm checkout is ready and
    /// holds that folder, so the next lease clones a fresh one. A folder a cargo build holds stays.
    pub(super) fn reset_builds(&self, slot: &Path) {
        if warm::ready(&self.root).is_none() {
            return;
        }
        let from = warm::checkout(&self.root);
        let mut any = false;
        for path in self.seeds.iter().filter(|path| !NEVER_RESET.contains(&path.as_str())) {
            let folder = slot.join(path);
            // A disk short of room may have dropped the warm copy, and then the slot's own is kept.
            if !folder.is_dir() || !from.join(path).is_dir() {
                continue;
            }
            let Some(_held) = locks(&folder) else {
                continue;
            };
            any |= self.trashed(&folder);
        }
        if any {
            emptied(self.root.join(TRASH));
        }
    }

    /// `folder`, renamed into the trash. Whether it went.
    fn trashed(&self, folder: &Path) -> bool {
        let trash = self.root.join(TRASH);
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos());
        let name = format!(
            "{}-{stamp}-{}",
            std::process::id(),
            TRASHED.fetch_add(1, Ordering::Relaxed)
        );
        fs::create_dir_all(&trash).is_ok() && fs::rename(folder, trash.join(name)).is_ok()
    }
}

/// Everything in `trash` deleted on a thread of its own, off the release. What a process that
/// exits first leaves, the next release deletes.
fn emptied(trash: PathBuf) {
    std::thread::spawn(move || {
        for entry in fs::read_dir(&trash).into_iter().flatten().flatten() {
            let _ = fs::remove_dir_all(entry.path());
        }
    });
}

/// Every file in `slot` that differs from `commit`, committed or untracked and not ignored,
/// written now, so cargo rebuilds exactly what the warm build did not see.
fn touched_since(slot: &Path, commit: &str) -> Result<(), String> {
    let differ = read(slot, &["diff", "--name-only", "--no-renames", "-z", commit, "HEAD"])?;
    let untracked = read(slot, &["ls-files", "--others", "--exclude-standard", "-z"])?;
    let now = SystemTime::now();
    for path in differ.split('\0').chain(untracked.split('\0')).filter(|path| !path.is_empty()) {
        let file = slot.join(path);
        // A file the branch deleted is gone, and cargo reads a missing input as changed.
        if !file.is_file() {
            continue;
        }
        fs::File::options()
            .write(true)
            .open(&file)
            .and_then(|written| written.set_modified(now))
            .map_err(|why| format!("{}: {why}", file.display()))?;
    }
    Ok(())
}
