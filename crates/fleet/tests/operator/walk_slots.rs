//! **Which of a Job's slots a native walk is built from**, when it holds more than one.
//! `Fleet::walk_place` in `crates/fleet/src/walk_builds.rs`.

use std::path::{Path, PathBuf};

use fleet_support::native_walk::{git, leased, walking_slot};

/// A commit of `files` dated `at`, so which slot touched them last is not left to the clock.
fn committed_at(slot: &Path, at: u64, files: &[(&str, &str)]) {
    for (path, text) in files {
        let path = slot.join(path);
        std::fs::create_dir_all(path.parent().expect("inside the slot")).expect("a folder");
        std::fs::write(path, text).expect("a file");
    }
    let date = format!("{at} +0000");
    git(slot, &["add", "."]);
    let done = std::process::Command::new("git")
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null"])
        .args(["commit", "--quiet", "-m", "work"])
        .env("GIT_AUTHOR_DATE", &date)
        .env("GIT_COMMITTER_DATE", &date)
        .current_dir(slot)
        .status()
        .expect("git runs");
    assert!(done.success());
}

/// The Job's second slot, an empty repository.
fn second_slot(rig: &fleet_support::session_host::Rig, id: &ipc::SessionId) -> PathBuf {
    let second = adapter_traits::slot_path(&rig.root, 2);
    std::fs::create_dir_all(&second).expect("a slot");
    std::fs::write(format!("{second}.lease"), format!("branch sessions/walk\nholder job {}\nsince 1\n", id.as_str())).expect("a lease record");
    let second = PathBuf::from(second);
    git(&second, &["init", "--quiet"]);
    second
}

const REGISTERED: &str = "Walk {\n    name: \"native-blocks-document\",\n}\n";

/// 5 Dec 2026: the walk file was in every slot of a Job, a new step was committed in its slot-11, and the walk
/// was built from slot-18, which the lease slot's name held too and was tried first.
#[tokio::test]
async fn a_walk_in_every_slot_is_built_from_the_slot_whose_commit_to_it_is_the_newest() {
    let (rig, id) = walking_slot().await;
    let first = leased(&rig, &id).await;
    let second = second_slot(&rig, &id);
    let names = vec!["native-blocks-document".to_string()];
    committed_at(&first, 1_000_000_000, &[("walks.rs", REGISTERED)]);
    committed_at(&second, 1_000_000_100, &[("walks.rs", &format!("{REGISTERED}// a new step\n"))]);
    committed_at(&first, 1_000_000_200, &[("elsewhere.rs", "// unrelated\n")]);

    let (place, commit) = rig.fleet.walk_place(id.as_str(), &names).await.expect("a place");

    assert_eq!(place.slot, second, "the slot that last committed to the walk, not the lease slot");
    assert_eq!(commit, git(&second, &["rev-parse", "HEAD"]));
}

/// Where the lease slot committed to the walk last it stays the one: it is the slot a Job works in.
#[tokio::test]
async fn the_lease_slot_stays_where_its_commit_to_the_walk_is_the_newest() {
    let (rig, id) = walking_slot().await;
    let first = leased(&rig, &id).await;
    let second = second_slot(&rig, &id);
    let names = vec!["native-blocks-document".to_string()];
    committed_at(&second, 1_000_000_000, &[("walks.rs", REGISTERED)]);
    committed_at(&first, 1_000_000_100, &[("walks.rs", &format!("{REGISTERED}// a new step\n"))]);

    let (place, _) = rig.fleet.walk_place(id.as_str(), &names).await.expect("a place");

    assert_eq!(place.slot, first);
}

/// 7 Dec 2026: a Codex Job held slot-5 by its lease, the ledger named no slot, and its walk was refused as
/// holding none (armada-nbki).
#[tokio::test]
async fn a_slot_the_pool_leases_the_job_is_its_own_though_the_ledger_names_none() {
    let (rig, id) = walking_slot().await;
    std::fs::remove_file(format!("{}.lease", adapter_traits::slot_path(&rig.root, 1))).expect("the rig's own lease");
    let mut hosting = rig.fleet.store().lock().await.hosting(id.as_str()).expect("read").expect("hosted");
    hosting.lease_slot = None;
    rig.fleet.store().lock().await.keep_hosting(&hosting).expect("kept");
    let second = second_slot(&rig, &id);
    let names = vec!["native-blocks-document".to_string()];
    committed_at(&second, 1_000_000_000, &[("walks.rs", REGISTERED)]);

    let (place, commit) = rig.fleet.walk_place(id.as_str(), &names).await.expect("the leased slot");

    assert_eq!(place.slot, second);
    assert_eq!(commit, git(&second, &["rev-parse", "HEAD"]));
}

/// 5 Dec 2026: `native-job-doc` lived on armada/job-doc in slot-7 only, and slot-18's branch named it in a comment.
/// When slot-18 moved, the walk was rebuilt from it, and the build said to add the walk to the app.
#[tokio::test]
async fn a_slot_that_only_names_the_walk_in_a_comment_does_not_hold_it() {
    let (rig, id) = walking_slot().await;
    let first = leased(&rig, &id).await;
    let second = second_slot(&rig, &id);
    let names = vec!["native-job-doc".to_string()];
    committed_at(&second, 1_000_000_000, &[("walks.rs", "Walk {\n    name: \"native-job-doc\",\n}\n")]);
    committed_at(&first, 1_000_000_100, &[("blocks.rs", "/// The walk `native-job-doc` panicked here.\n")]);

    let (place, _) = rig.fleet.walk_place(id.as_str(), &names).await.expect("a place");

    assert_eq!(place.slot, second, "the slot that registers the walk, though the lease slot is newer and names it");
}
