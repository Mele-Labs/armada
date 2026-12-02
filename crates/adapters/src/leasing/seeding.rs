//! A slot's `setup.seed.paths`, cloned from the warm build of the base at each lease and moved out
//! at each release, so every Job starts from main's build and none from the last Job's.
//! The warm checkout is [`super::warm`]'s.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::git::{git, read};
use super::trim::locks;
use super::{warm, Pool, Seed};

/// Where a released slot's build folders wait to be deleted: on the slots' own volume, so the
/// move is a rename.
const TRASH: &str = ".armada/trash";

/// Kept across leases with the rest of `WARM` and never reset, even where a seed names them:
/// they are no build of the base.
const NEVER_RESET: &[&str] = &["node_modules", ".gitnexus"];

/// A day after the epoch: older than any build output, so cargo reads a file stamped with it as
/// already built.
const AS_OLD_AS_THE_WARM_BUILD: Duration = Duration::from_secs(24 * 60 * 60);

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
        // Cargo decides by mtime alone, so the slot's files are stamped against the clone's. A slot
        // that cannot be stamped builds cold.
        if stamped(slot, &commit).is_err() {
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

/// Every file and directory in `slot` stamped against the warm build of `commit`: what differs
/// from it, committed, uncommitted or untracked, now, so cargo rebuilds exactly that; everything
/// else as old as the warm build, so a slot whose checkout was written after it rebuilds nothing more.
fn stamped(slot: &Path, commit: &str) -> Result<(), String> {
    let listed = |args: &[&str]| -> Result<Vec<String>, String> {
        let out = read(slot, args)?;
        Ok(out.split('\0').filter(|path| !path.is_empty()).map(str::to_string).collect())
    };
    let mut differ: HashSet<String> =
        listed(&["diff", "--name-only", "--no-renames", "-z", commit, "HEAD"])?.into_iter().collect();
    differ.extend(listed(&["diff", "--name-only", "--no-renames", "-z", "HEAD"])?);
    differ.extend(listed(&["ls-files", "--others", "--exclude-standard", "-z"])?);
    let tracked = listed(&["ls-files", "-z"])?;
    let (now, old) = (SystemTime::now(), UNIX_EPOCH + AS_OLD_AS_THE_WARM_BUILD);
    // A directory holding anything that differs is new too: cargo reads a watched directory's own
    // time, and that is all a file the branch deleted leaves behind.
    let changed: HashSet<PathBuf> = differ.iter().flat_map(|path| parents(path.as_str())).collect();
    let mut dirs: HashSet<PathBuf> = changed.clone();
    for path in &differ {
        stamp(&slot.join(path), now)?;
    }
    for path in tracked.iter().filter(|path| !differ.contains(*path)) {
        stamp(&slot.join(path), old)?;
        dirs.extend(parents(path.as_str()));
    }
    for dir in &dirs {
        stamp(&slot.join(dir), if changed.contains(dir) { now } else { old })?;
    }
    // The index's own record of each time, so `git status` does not read every file again.
    let _ = git(slot, &["update-index", "-q", "--refresh"]);
    Ok(())
}

/// The directories above the repository-relative `path`, the checkout's own top left out.
fn parents(path: &str) -> Vec<PathBuf> {
    Path::new(path)
        .ancestors()
        .skip(1)
        .filter(|dir| !dir.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .collect()
}

/// `path` last written `at`. Nothing where it is gone, as a file the branch deleted is, and
/// nothing through a link, whose target may be outside the slot.
fn stamp(path: &Path, at: SystemTime) -> Result<(), String> {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return Ok(());
    };
    if meta.file_type().is_symlink() {
        return Ok(());
    }
    fs::File::open(path)
        .and_then(|opened| opened.set_modified(at))
        .map_err(|why| format!("{}: {why}", path.display()))
}
