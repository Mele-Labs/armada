//! Which build this Fleet process is, for `get_health` and the debug report.
//!
//! **The commit is what the process saw when it started.** `scripts/restart` writes `restart-commit`
//! only after the new Fleet answers, so at start the file still names the build before this one,
//! and a restart then rewrites it. A file whose modified time moved since start was therefore
//! written by the restart that began this process, and is read again; a file that did not move is
//! the start's reading, kept even if something later edits its text in place.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use ipc::FleetBuild;

const COMMIT: &str = "restart-commit";

/// What `restart-commit` held at start, and when this process started.
#[derive(Clone, Debug, Default)]
pub struct RunningBuild {
    commit: Option<String>,
    stamp: Option<SystemTime>,
    started_at: String,
}

fn stamp_of(support: &Path) -> Option<SystemTime> {
    std::fs::metadata(support.join(COMMIT)).ok()?.modified().ok()
}

fn at(time: SystemTime) -> Option<String> {
    let millis = time.duration_since(UNIX_EPOCH).ok()?.as_millis();
    Some(crate::clock::rfc3339_utc(i64::try_from(millis).ok()?))
}

impl RunningBuild {
    /// Read `restart-commit` in `support` now, as the process starts at `started_at`.
    pub fn at_start(support: &Path, started_at: String) -> Self {
        Self { commit: crate::building::commit_in(support), stamp: stamp_of(support), started_at }
    }

    /// The build as it stands: the start's commit unless the file was rewritten since, and the
    /// running executable's modified time read now, so a binary replaced under the process shows.
    pub fn report(&self, support: &Path) -> FleetBuild {
        let commit = if stamp_of(support) == self.stamp { self.commit.clone() } else { crate::building::commit_in(support) };
        let binary_built_at = std::env::current_exe().ok().and_then(|exe| std::fs::metadata(exe).ok()?.modified().ok()).and_then(at);
        FleetBuild { commit, started_at: self.started_at.clone(), binary_built_at }
    }
}
