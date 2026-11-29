//! How the machine's Check slots stand, read by whoever watches them without taking one: the slots in use and the asks
//! waiting. `docs/concepts/vitals.md`.
//!
//! **A waiting ask holds a file of its own**, `waiting-<pid>-<n>`, locked for as long as it waits, so a reader counts
//! every process's waits the way it counts every process's slots, and a file left by an ask that died is unlocked and
//! swept.

use std::fs::{File, OpenOptions, TryLockError};
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use super::CheckSlots;

/// What a waiting ask's file is named after.
const WAITING: &str = "waiting-";

/// Told apart within one process, so two asks of one `armada check` hold two files.
static NEXT: AtomicU64 = AtomicU64::new(0);

/// The slots as a reader found them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Standing {
    /// Slots some ask holds.
    pub in_use: usize,
    /// Slots there are.
    pub of: usize,
    /// Asks waiting for one, in every process.
    pub waiting: usize,
    /// How long the ask waiting longest has waited.
    pub longest: Option<Duration>,
}

/// An ask's file while it waits. Dropping it lets the lock go and removes it.
pub(super) struct Waiting {
    _file: File,
    path: PathBuf,
}

impl Drop for Waiting {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

impl CheckSlots {
    /// Mark this ask as waiting until the answer is dropped. `None` where the directory refuses, which only costs
    /// the reader a count.
    pub(super) fn waiting_marked(&self) -> Option<Waiting> {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = self.dir.join(format!("{WAITING}{}-{n}", std::process::id()));
        let file = OpenOptions::new().create(true).truncate(true).write(true).open(&path).ok()?;
        file.try_lock().ok()?;
        Some(Waiting { _file: file, path })
    }

    /// How the slots stand now. **A slot is only looked at**: a shared lock taken and let go at once, so an ask
    /// that meets it in that instant waits one look.
    pub fn standing(&self) -> io::Result<Standing> {
        let of = self.count();
        let mut in_use = 0;
        for slot in 0..of {
            if held(&self.open(&format!("slot-{slot}"))?)? {
                in_use += 1;
            }
        }
        let (mut waiting, mut longest) = (0, None::<Duration>);
        let now = SystemTime::now();
        for entry in std::fs::read_dir(&self.dir)?.flatten() {
            if !entry.file_name().to_string_lossy().starts_with(WAITING) {
                continue;
            }
            let Ok(file) = File::open(entry.path()) else { continue };
            if !held(&file)? {
                // The ask that held it died without removing it.
                let _ = std::fs::remove_file(entry.path());
                continue;
            }
            waiting += 1;
            let since = file.metadata().and_then(|meta| meta.modified()).ok().and_then(|at| now.duration_since(at).ok());
            longest = longest.max(since);
        }
        Ok(Standing { in_use, of, waiting, longest })
    }
}

/// Whether another process holds `file` locked.
fn held(file: &File) -> io::Result<bool> {
    match file.try_lock_shared() {
        Ok(()) => Ok(false),
        Err(TryLockError::WouldBlock) => Ok(true),
        Err(TryLockError::Error(why)) => Err(why),
    }
}
