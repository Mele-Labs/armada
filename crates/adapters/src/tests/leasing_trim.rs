//! A release trims stale build output and leaves a slot warm: what the
//! pool keeps is what a recent build wrote, and a `target/` past its ceiling
//! loses its incremental caches, and goes whole only if that is not enough.

use std::path::Path;
use std::time::{Duration, SystemTime};

use crate::leasing::{Holder, Leased, Pool, Trim};
use crate::tests::repo::TempRepo;

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

fn a_repository() -> TempRepo {
    let repo = TempRepo::with_a_commit();
    repo.commit_one(".gitignore", "target/\n", "ignore builds");
    repo.with_a_bare_remote();
    repo.git(&["push", "-q", "origin", "main"]);
    repo
}

fn here() -> Holder {
    Holder::of(std::process::id()).expect("this process is running")
}

fn no_seed(_: &Path, _: &Path) -> Result<(), String> {
    Err(String::from("nothing to seed from"))
}

fn lease(pool: &Pool) -> std::path::PathBuf {
    match pool.try_lease("branch", &here(), 0, &no_seed) {
        Ok(Leased::Took(lease)) => lease.path().to_path_buf(),
        other => panic!("took no slot: {other:?}"),
    }
}

/// A file of `bytes` bytes last written `days_ago` days ago.
fn built(at: &Path, bytes: usize, days_ago: u32) {
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(at, vec![0u8; bytes]).unwrap();
    // Cargo tags the build folder it makes, and the sweep finds one by the tag.
    if let Some(target) = at.ancestors().find(|dir| dir.file_name().is_some_and(|name| name == "target")) {
        std::fs::write(target.join("CACHEDIR.TAG"), "Signature: 8a477f597d28d172789f06886806bc55\n").unwrap();
    }
    let then = SystemTime::now() - DAY * days_ago;
    std::fs::File::options()
        .write(true)
        .open(at)
        .unwrap()
        .set_modified(then)
        .unwrap();
}

fn trim() -> Trim {
    Trim {
        older_than: DAY * 14,
        ceiling_bytes: 1_000_000,
    }
}

#[test]
fn a_release_drops_what_no_build_has_touched_in_a_fortnight_and_keeps_the_rest() {
    let repo = a_repository();
    let pool = Pool::at(repo.root(), 1, "main", Vec::new()).trimming(trim());
    let slot = lease(&pool);
    built(&slot.join("target/debug/deps/old-1.rlib"), 10, 30);
    built(&slot.join("target/debug/deps/fresh-1.rlib"), 10, 1);
    built(
        &slot.join("target/debug/incremental/old-sess/dep-graph.bin"),
        10,
        30,
    );
    built(
        &slot.join("target/debug/incremental/new-sess/dep-graph.bin"),
        10,
        1,
    );

    pool.release(&slot).expect("a clean slot is released");

    assert!(!slot.join("target/debug/deps/old-1.rlib").exists());
    assert!(slot.join("target/debug/deps/fresh-1.rlib").exists());
    assert!(
        !slot.join("target/debug/incremental/old-sess").exists(),
        "a stale session directory goes, and not only its files"
    );
    assert!(slot
        .join("target/debug/incremental/new-sess/dep-graph.bin")
        .exists());
}

#[test]
fn a_release_removes_a_target_that_is_still_over_the_ceiling() {
    let repo = a_repository();
    let pool = Pool::at(repo.root(), 1, "main", Vec::new()).trimming(trim());
    let slot = lease(&pool);
    built(&slot.join("target/debug/deps/fresh-1.rlib"), 2_000_000, 1);

    pool.release(&slot).expect("a clean slot is released");

    assert!(!slot.join("target").exists());
}

/// armada-1grm: a release trimmed `target/` alone, and a slot's native build folder reached 162 GB.
#[test]
fn a_release_trims_the_native_apps_build_folder_too() {
    let repo = a_repository();
    let pool = Pool::at(repo.root(), 1, "main", Vec::new()).trimming(trim());
    let slot = lease(&pool);
    let native = slot.join("crates/bridge-native/target");
    built(&native.join("debug/deps/old-1.rlib"), 10, 30);
    built(&native.join("debug/deps/fresh-1.rlib"), 10, 1);
    let over = slot.join("crates/other/target");
    built(&over.join("debug/deps/fresh-1.rlib"), 2_000_000, 1);

    pool.release(&slot).expect("a clean slot is released");

    assert!(!native.join("debug/deps/old-1.rlib").exists());
    assert!(native.join("debug/deps/fresh-1.rlib").exists());
    assert!(!over.exists(), "over the ceiling goes whole");
}

#[test]
fn a_target_over_the_ceiling_loses_its_incremental_caches_and_keeps_its_builds() {
    use crate::leasing::{trim_target, Trimmed};

    let repo = a_repository();
    let target = repo.root().join("target");
    let build = target.join("debug/deps/libtokio-1.rlib");
    built(&build, 500_000, 1);
    built(&target.join("debug/incremental/fleet-1/s-1/dep-graph.bin"), 2_000_000, 1);
    built(
        &target.join("aarch64-apple-darwin/debug/incremental/fleet-2/s-1/dep-graph.bin"),
        2_000_000,
        1,
    );

    let done = trim_target(&target, trim(), SystemTime::now());

    assert_eq!(done, Trimmed::Swept, "a cold rebuild is the last resort");
    assert!(build.exists());
    assert!(!target.join("debug/incremental").exists());
    assert!(!target.join("aarch64-apple-darwin/debug/incremental").exists());
}

#[test]
fn a_target_still_over_the_ceiling_without_its_incremental_caches_goes_whole() {
    use crate::leasing::{trim_target, Trimmed};

    let repo = a_repository();
    let target = repo.root().join("target");
    built(&target.join("debug/deps/libtokio-1.rlib"), 2_000_000, 1);
    built(&target.join("debug/incremental/fleet-1/s-1/dep-graph.bin"), 500_000, 1);

    let done = trim_target(&target, trim(), SystemTime::now());

    assert_eq!(done, Trimmed::Removed);
    assert!(!target.exists());
}

#[test]
fn a_release_leaves_a_target_under_the_ceiling() {
    let repo = a_repository();
    let pool = Pool::at(repo.root(), 1, "main", Vec::new()).trimming(trim());
    let slot = lease(&pool);
    built(&slot.join("target/debug/deps/fresh-1.rlib"), 500_000, 1);
    pool.release(&slot).expect("a clean slot is released");
    assert!(slot.join("target/debug/deps/fresh-1.rlib").exists());
}

#[test]
fn a_sweep_trims_the_main_checkout_and_a_job_worktree_and_leaves_a_building_one() {
    use crate::leasing::sweep_repository;

    let repo = a_repository();
    let root = repo.root();
    let job = root.join(".armada/worktrees/a-job");
    let agent = root.join(".claude/worktrees/agent-1");
    for checkout in [root, job.as_path(), agent.as_path()] {
        built(&checkout.join("target/debug/deps/old-1.rlib"), 10, 30);
        built(&checkout.join("target/debug/deps/fresh-1.rlib"), 10, 1);
    }
    let over = root.join(".armada/bases/abc");
    built(&over.join("target/debug/deps/fresh-1.rlib"), 2_000_000, 1);

    // A build in `agent` holds cargo's lock on its profile directory.
    let lock = agent.join("target/debug/.cargo-lock");
    std::fs::write(&lock, "").unwrap();
    let building = std::fs::File::options().write(true).open(&lock).unwrap();
    building.lock().unwrap();

    sweep_repository(root, trim(), SystemTime::now(), &[]);

    for checkout in [root, job.as_path()] {
        assert!(!checkout.join("target/debug/deps/old-1.rlib").exists());
        assert!(checkout.join("target/debug/deps/fresh-1.rlib").exists());
    }
    assert!(!over.join("target").exists(), "over the ceiling goes whole");
    assert!(
        agent.join("target/debug/deps/old-1.rlib").exists(),
        "nothing is deleted under a live build"
    );

    drop(building);
    sweep_repository(root, trim(), SystemTime::now(), &[]);
    assert!(!agent.join("target/debug/deps/old-1.rlib").exists());
}

/// armada-nk57: the hourly sweep removed the preview's build output whole for being over the
/// ceiling, so every refresh after it rebuilt from scratch. The preview and the main checkout keep
/// their builds and incremental caches however large; only their stale files go.
#[test]
fn a_sweep_keeps_the_preview_and_main_builds_warm_however_large() {
    use crate::leasing::sweep_repository;

    let repo = a_repository();
    let root = repo.root();
    let preview = root.join(".armada/preview");
    for checkout in [root, preview.as_path()] {
        for target in ["target", "crates/bridge-native/target"] {
            built(&checkout.join(target).join("installed/deps/big-1.rlib"), 2_000_000, 1);
            built(&checkout.join(target).join("installed/incremental/s/dep-graph.bin"), 2_000_000, 1);
            built(&checkout.join(target).join("installed/deps/old-1.rlib"), 10, 30);
        }
    }

    sweep_repository(root, trim(), SystemTime::now(), &[]);

    for checkout in [root, preview.as_path()] {
        for target in ["target", "crates/bridge-native/target"] {
            let target = checkout.join(target);
            assert!(target.join("installed/deps/big-1.rlib").exists(), "{} kept its build", target.display());
            assert!(target.join("installed/incremental/s/dep-graph.bin").exists(), "{} kept its incremental cache", target.display());
            assert!(!target.join("installed/deps/old-1.rlib").exists(), "{} lost its stale files", target.display());
        }
    }
}

#[test]
fn a_sweep_leaves_the_target_of_a_checkout_it_was_told_a_person_holds() {
    use crate::leasing::sweep_repository;

    let repo = a_repository();
    let root = repo.root();
    let piloted = root.join(".armada/worktrees/a-piloted-job");
    let other = root.join(".armada/worktrees/another-job");
    for checkout in [piloted.as_path(), other.as_path()] {
        built(&checkout.join("target/debug/deps/old-1.rlib"), 10, 30);
    }

    sweep_repository(root, trim(), SystemTime::now(), &[piloted.clone()]);

    assert!(
        piloted.join("target/debug/deps/old-1.rlib").exists(),
        "a person's build output is theirs"
    );
    assert!(!other.join("target/debug/deps/old-1.rlib").exists());
}

#[test]
fn a_build_scripts_output_is_kept_however_old_it_is() {
    let repo = TempRepo::with_a_commit();
    let target = repo.root().join("target");
    let generated = target.join("debug/build/libsqlite3-sys-f64d4d36/out/bindgen.rs");
    let stale_lib = target.join("debug/deps/libold.rlib");
    built(&generated, 10, 30);
    built(&stale_lib, 10, 30);
    crate::leasing::trim_target(&target, trim(), SystemTime::now());
    assert!(generated.exists(), "cargo does not rebuild what a build script wrote");
    assert!(!stale_lib.exists(), "a stale library still goes");
}

/// A file of `bytes` bytes under a folder nobody tagged: cargo writes `CACHEDIR.TAG` only into a
/// target it creates itself.
fn untagged(at: &Path, bytes: usize) {
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(at, vec![0u8; bytes]).unwrap();
}

/// A cargo workspace of its own at `dir`, as `crates/bridge-native` is.
fn a_workspace(dir: &Path) {
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join("Cargo.toml"), "[package]\nname = \"bridge-native\"\n\n[workspace]\n").unwrap();
}

/// armada-1grm: a slot's `crates/bridge-native/target` reached 162 GB, and a release trimmed only
/// the slot's root `target/`.
#[test]
fn a_release_trims_a_nested_workspaces_target_over_the_ceiling() {
    let repo = a_repository();
    let pool = Pool::at(repo.root(), 1, "main", Vec::new()).trimming(trim());
    let slot = lease(&pool);
    built(&slot.join("crates/bridge-native/target/debug/deps/fresh-1.rlib"), 2_000_000, 1);

    pool.release(&slot).expect("a clean slot is released");

    assert!(!slot.join("crates/bridge-native/target").exists());
}

/// armada-1grm: a target whose directory existed before cargo first built in it carries no tag,
/// and the hourly sweep never found it, however large it grew. A workspace's target is found from
/// the workspace, and a build running in it is still left alone.
#[test]
fn a_sweep_trims_a_workspaces_target_cargo_left_untagged_and_skips_a_building_one() {
    use crate::leasing::sweep_repository;

    let repo = a_repository();
    let root = repo.root();
    let job = root.join(".armada/worktrees/a-job/crates/bridge-native");
    let busy = root.join(".armada/worktrees/a-busy-job/crates/bridge-native");
    for workspace in [&job, &busy] {
        a_workspace(workspace);
        untagged(&workspace.join("target/debug/deps/fresh-1.rlib"), 2_000_000);
    }
    let lock = busy.join("target/debug/.cargo-lock");
    std::fs::write(&lock, "").unwrap();
    let building = std::fs::File::options().write(true).open(&lock).unwrap();
    building.lock().unwrap();

    sweep_repository(root, trim(), SystemTime::now(), &[]);

    assert!(!job.join("target").exists(), "over the ceiling goes whole");
    assert!(busy.join("target/debug/deps/fresh-1.rlib").exists(), "nothing is deleted under a live build");
}
