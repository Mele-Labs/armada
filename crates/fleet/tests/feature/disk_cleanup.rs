//! `clean_disk`, the Vitals page's Cleanup: it runs the pass under pressure whatever the free
//! space, where the sweep does nothing over the floor, and answers what the volume gained.

use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, SystemTime};

use api::Settings;

use fleet_support::session_host::{rig_fitted, Rig};
use fleet::headroom::{Bytes, InUse, Machine, Reading};
use fleet::sweeping::reclaim_root;

const GIB: u64 = 1024 * 1024 * 1024;

/// A machine with `before` GiB free while a folder is there and `after` once it is gone, as a
/// volume gains the room a removal frees.
struct Gaining {
    folder: Arc<OnceLock<PathBuf>>,
    before: u64,
    after: u64,
}

impl Machine for Gaining {
    fn read(&self) -> Option<Reading> {
        Some(Reading::of(InUse::percent(10), InUse::percent(20), Bytes::gibibytes(self.before)))
    }

    fn disk_free_at(&self, _path: &Path) -> Option<Bytes> {
        let there = self.folder.get().is_some_and(|folder| folder.exists());
        Some(Bytes::gibibytes(if there { self.before } else { self.after }))
    }
}

/// A rig whose repository holds a build folder with an incremental cache last built two days
/// ago, with `before` GiB free until the cache goes and `after` then. The shipped floor is 60 GiB.
fn rig_with_a_cache(before: u64, after: u64) -> (Rig, PathBuf) {
    let folder = Arc::new(OnceLock::new());
    let machine = Gaining { folder: Arc::clone(&folder), before, after };
    let rig = rig_fitted(move |fittings| fittings.machine = Arc::new(machine));
    let target = PathBuf::from(&rig.root).join("target");
    let incremental = target.join("debug/incremental");
    std::fs::create_dir_all(&incremental).unwrap();
    std::fs::create_dir_all(target.join("debug/deps")).unwrap();
    std::fs::write(target.join("CACHEDIR.TAG"), "Signature: 8a477f597d28d172789f06886806bc55\n").unwrap();
    std::fs::write(incremental.join("part"), vec![0u8; 4096]).unwrap();
    let old = SystemTime::now() - Duration::from_secs(2 * 24 * 60 * 60);
    for path in [target.join("debug/deps"), incremental.join("part"), incremental.clone(), target.clone()] {
        std::fs::File::open(&path).unwrap().set_modified(old).unwrap();
    }
    folder.set(incremental.clone()).unwrap();
    (rig, incremental)
}

#[tokio::test]
async fn a_cleanup_runs_over_the_floor_and_answers_what_the_volume_gained() {
    let (rig, cache) = rig_with_a_cache(70, 75);
    let free_at = |_: &Path| Some(if cache.exists() { 70 * GIB } else { 75 * GIB });

    // Over the 60 GiB floor, the sweep's pass has nothing to do.
    assert!(reclaim_root(Path::new(&rig.root), "main", 60 * GIB, &adapters::leasing::disk::Policy::default(), &free_at, &mut |_| {}).is_none());
    assert!(cache.exists(), "the sweep left it");

    let cleaned = rig.fleet.clean_disk().await.expect("a cleanup does not refuse");

    assert!(!cache.exists(), "the cleanup dropped the cache though free space was over the floor");
    assert_eq!(cleaned.freed_bytes, 5 * GIB);
    assert_eq!(cleaned.free_after_bytes, Some(75 * GIB));
    assert_eq!((cleaned.dead_files, cleaned.folders_removed), (0, 0));
    assert!(cleaned.at.starts_with("20") && cleaned.at.ends_with('Z'), "RFC 3339: {}", cleaned.at);
    let disk = rig.fleet.health().await.expect("health").disk.expect("a disk");
    assert_eq!(disk.last_pass.map(|pass| pass.freed_bytes), Some(5 * GIB), "a cleanup is a pass");
}

#[tokio::test]
async fn a_cleanup_stops_at_the_floor_plus_the_margin_and_drops_nothing_over_it() {
    // 85 GiB free is over the floor (60) plus the margin (20).
    let (rig, cache) = rig_with_a_cache(85, 95);

    let cleaned = rig.fleet.clean_disk().await.expect("a cleanup does not refuse");

    assert!(cache.exists(), "there was room already");
    assert_eq!((cleaned.freed_bytes, cleaned.free_after_bytes), (0, Some(85 * GIB)));
}
