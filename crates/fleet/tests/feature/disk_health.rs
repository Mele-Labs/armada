//! What Fleet says of a short disk: `get_health` carries the floors and the free bytes, and a look that ends under the
//! hold floor is due for the person, which a look over the floor is not. It is asked as Fleet's own row of To review
//! (`fleet::fleet_asks`).

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use adapter_traits::SlotAfterMerge;
use api::Sessions;
use fleet_support::session_host::{rig_fitted, rig_placing, Rig};
use ipc::{AnswerFleetAsk, FleetAsk, FleetAskKind, NeedsYouAct};
use fleet::headroom::{Bytes, InUse, Machine, Reading};
use fleet::sweeping::{Looked, Seen};

const GIB: u64 = 1024 * 1024 * 1024;

/// A machine whose free space a test moves.
struct Planted(Arc<AtomicU64>);

impl Machine for Planted {
    fn read(&self) -> Option<Reading> {
        Some(Reading::of(InUse::percent(10), InUse::percent(20), Bytes::gibibytes(self.0.load(Ordering::SeqCst))))
    }

    fn disk_free_at(&self, _path: &std::path::Path) -> Option<Bytes> {
        Some(Bytes::gibibytes(self.0.load(Ordering::SeqCst)))
    }
}

/// A look that ended with `free_gib` free on the rig's repository, a pass having left `next`.
fn looked(rig: &Rig, free_gib: u64, next: &[&str]) -> Looked {
    let root = PathBuf::from(&rig.root);
    Looked {
        lines: Vec::new(),
        seen: vec![Seen { next: next.iter().map(|one| root.join(one)).collect(), root, free: Some(free_gib * GIB), freed: None }],
    }
}

fn hold_gib(rig: &Rig) -> u64 {
    rig.fleet.headroom().disk_floor().whole_gibibytes()
}

#[tokio::test]
async fn health_carries_the_disk_with_both_floors_and_the_free_bytes_the_machine_reports() {
    let free = Arc::new(AtomicU64::new(25));
    let planted = Arc::clone(&free);
    let rig = rig_fitted(move |fittings| fittings.machine = Arc::new(Planted(planted)));

    let disk = rig.fleet.health().await.expect("health never refuses").disk.expect("a disk was read");

    assert_eq!(disk.free_bytes, 25 * GIB);
    assert_eq!(disk.hold_floor_bytes, rig.fleet.headroom().disk_floor().count());
    assert_eq!(disk.reclaim_floor_bytes, 60 * GIB, "limits.diskReclaimFloorGib as shipped");
    assert_eq!((disk.last_pass, disk.next_to_drop), (None, Vec::new()), "no look has run");

    free.store(7, Ordering::SeqCst);
    assert_eq!(rig.fleet.health().await.expect("health").disk.expect("a disk").free_bytes, 7 * GIB);
}

#[tokio::test]
async fn health_names_the_last_pass_and_what_the_next_would_drop_as_the_last_look_left_them() {
    let rig = rig_placing(None);
    let mut found = looked(&rig, 40, &["a/target", "b/target"]);
    found.seen[0].freed = Some(6 * GIB);

    rig.fleet.disk_looked(&found).await;

    let disk = rig.fleet.health().await.expect("health").disk.expect("a disk");
    let pass = disk.last_pass.expect("a pass");
    assert_eq!(pass.freed_bytes, 6 * GIB);
    assert!(pass.at.ends_with('Z') && pass.at.starts_with("20"), "RFC 3339: {}", pass.at);
    assert_eq!(disk.next_to_drop, vec![format!("{}/a/target", rig.root), format!("{}/b/target", rig.root)]);

    rig.fleet.disk_looked(&looked(&rig, 150, &[])).await;
    let after = rig.fleet.health().await.expect("health").disk.expect("a disk");
    assert!(after.next_to_drop.is_empty(), "over the floor nothing would be dropped");
    assert_eq!(after.last_pass.map(|pass| pass.freed_bytes), Some(6 * GIB), "the last pass is kept");
}

#[tokio::test]
async fn a_look_under_the_hold_floor_is_due_naming_the_first_three_to_drop_and_one_over_it_is_not() {
    let rig = rig_placing(None);
    let next = [".armada/slots/slot-2/crates/x/target", ".armada/slots/slot-5/target", ".armada/slots/slot-1/crates/y/target", ".armada/slots/slot-9/target"];

    let due = rig.fleet.disk_due(&looked(&rig, 1, &next).seen[0]).expect("due");

    assert_eq!(due.manifest, rig.manifest.as_str());
    assert_eq!(
        due.text,
        format!("Disk has 1 GB free, under the {} GB hold. No new Jobs start. Next to drop: slot-2/crates/x/target, slot-5/target, slot-1/crates/y/target.", hold_gib(&rig))
    );
    assert!(due.droppable);
    assert!(rig.fleet.disk_due(&looked(&rig, hold_gib(&rig) + 1, &next).seen[0]).is_none(), "free is back over the floor");
}

#[tokio::test]
async fn a_short_look_with_nothing_to_drop_says_so_by_leaving_the_sentence_out() {
    let rig = rig_placing(None);

    let due = rig.fleet.disk_due(&looked(&rig, 1, &[]).seen[0]).expect("due");

    assert_eq!(due.text, format!("Disk has 1 GB free, under the {} GB hold. No new Jobs start.", hold_gib(&rig)));
    assert!(!due.droppable);
}

/// A build folder of an idle worktree under the rig's repository, with caches to drop.
fn a_build_folder(rig: &Rig, name: &str) -> PathBuf {
    let target = PathBuf::from(&rig.root).join(".armada/worktrees").join(name).join("target");
    for file in ["debug/deps/a.rlib", "debug/.fingerprint/a/lib-a", "debug/incremental/a/s-1/dep-graph.bin"] {
        let file = target.join(file);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, [0u8; 64]).unwrap();
    }
    std::fs::write(target.join("CACHEDIR.TAG"), "Signature: 8a477f597d28d172789f06886806bc55\n").unwrap();
    let long_ago = std::time::SystemTime::now() - Duration::from_secs(10 * 3600);
    touch_all(&target.join("debug"), long_ago);
    target
}

fn touch_all(at: &std::path::Path, then: std::time::SystemTime) {
    if at.is_dir() {
        for entry in std::fs::read_dir(at).unwrap().flatten() {
            touch_all(&entry.path(), then);
        }
    }
    std::fs::File::open(at).unwrap().set_modified(then).unwrap();
}

#[tokio::test]
async fn a_drop_removes_build_output_the_way_a_pass_would() {
    let rig = rig_placing(None);
    let target = a_build_folder(&rig, "idle");

    rig.fleet.disk_dropped(rig.manifest.as_str()).await.expect("dropped");

    assert!(!target.join("debug/incremental").exists(), "the drop takes the caches a pass would");
    assert!(target.join("debug/deps").exists(), "and nothing a pass would not");
}

/// Fleet's own asks in To review.
async fn asked(rig: &Rig) -> Vec<FleetAsk> {
    rig.fleet.list_to_review(None).await.expect("listed").fleet
}

fn labels(ask: &FleetAsk) -> Vec<&str> {
    match &ask.row.act {
        NeedsYouAct::Answer { options, other: false } => options.iter().map(|one| one.label.as_str()).collect(),
        other => panic!("a row with choices and no words: {other:?}"),
    }
}

#[tokio::test]
async fn a_short_disk_is_a_row_of_to_review_whose_drop_them_drops_and_that_is_asked_again_only_after_it_was_over_the_hold() {
    let rig = rig_placing(None);
    let target = a_build_folder(&rig, "idle");
    let short = looked(&rig, 1, &[".armada/worktrees/idle/target"]);
    rig.fleet.disk_looked(&short).await;
    rig.fleet.disk_looked(&short).await;

    let listed = asked(&rig).await;
    assert_eq!(listed.len(), 1, "asked once while short");
    let ask = &listed[0];
    assert_eq!((ask.kind, ask.row.text.as_str(), ask.manifest.as_str()), (FleetAskKind::ShortDisk, "The disk is short", rig.manifest.as_str()));
    assert_eq!(labels(ask), ["Drop them", "Leave them"]);
    assert!(ask.why.starts_with("Disk has 1 GB free"), "{}", ask.why);

    rig.fleet.fleet_ask_answered(AnswerFleetAsk { id: ask.row.id.clone(), choice: 0 }).await.expect("pressed");
    assert!(!target.join("debug/incremental").exists(), "Drop them drops what a pass would");
    assert!(asked(&rig).await.is_empty(), "his pick puts it away");

    rig.fleet.disk_looked(&short).await;
    assert!(asked(&rig).await.is_empty(), "the same shortage is not asked again");
    rig.fleet.disk_looked(&looked(&rig, hold_gib(&rig) + 1, &[])).await;
    rig.fleet.disk_looked(&short).await;
    assert_eq!(asked(&rig).await.len(), 1, "a new shortage is");
}

/// What every turn of the rig's stand-in was sent that names the short disk.
fn told_disk_short(rig: &Rig) -> Vec<String> {
    (0..rig.stand_in.starts().len())
        .flat_map(|at| rig.stand_in.process(at).sent.lock().unwrap().clone())
        .filter(|line| line.contains("The disk is short"))
        .collect()
}

/// The disk-short rows on `job`'s thread.
async fn noted_disk_short(rig: &Rig, job: &ipc::SessionId) -> Vec<String> {
    fleet_support::rule_acting::notices_in(rig, job).await.into_iter().map(|(_, text)| text).filter(|text| text.contains("The disk is short")).collect()
}

/// 6 Dec 2026: one Job held 17 of 24 slots, about 440 GB, the disk went short, and nothing told it which it could give
/// back (armada-mo5v). Since 10 Dec 2026 that is a row on its thread for the person, and wakes nothing: disk short is
/// Row only in `docs/concepts/session/what-fleet-tells-a-job.md`.
#[tokio::test]
async fn a_short_disk_notes_on_the_job_holding_the_most_slots_which_are_clean_and_pushed_once_a_shortage() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    rig.send(&id, "do the thing").await;
    rig.stand_in.init(0);
    rig.stand_in.finishes(0, "done");
    fleet_support::session_host::eventually(|| async { rig.turn(&id).await == ipc::SessionTurn::Idle }).await;
    let vcs = rig.fleet.fake_vcs();
    for slot in [2, 3, 4] {
        vcs.hold_slot(&rig.root, slot, id.as_str());
    }
    vcs.hold_slot(&rig.root, 5, "another-job");
    vcs.slot_holds_after_merge(3, SlotAfterMerge::Dirty(vec!["src/a.rs".into()]));
    vcs.slot_holds_after_merge(4, SlotAfterMerge::Unpushed(2));
    let short = looked(&rig, 1, &[]);

    rig.fleet.disk_looked(&short).await;
    rig.fleet.disk_looked(&short).await;

    let noted = noted_disk_short(&rig, &id).await;
    let [line] = noted.as_slice() else { panic!("noted once while short: {noted:?}") };
    assert!(line.contains("You hold the most slots, and slot-2 is clean and pushed."), "{line}");
    assert!(!line.contains("slot-3") && !line.contains("slot-4") && !line.contains("slot-5"), "{line}");
    assert!(told_disk_short(&rig).is_empty(), "the agent is sent nothing of it");
}
