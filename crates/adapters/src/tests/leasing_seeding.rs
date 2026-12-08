//! A slot's build folders against the warm build of the base: cloned at a lease only from a ready
//! one, dropped at a release, and never trusted for a file the branch has and the warm commit has
//! not.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::leasing::{warm, Holder, Lease, Leased, Pool};
use crate::tests::repo::TempRepo;

const HOUR: Duration = Duration::from_secs(60 * 60);

/// A repository with a remote that has `main`, ignoring build folders at any depth.
fn a_repository() -> TempRepo {
    let repo = TempRepo::with_a_commit();
    repo.commit_one(".gitignore", "target/\n", "ignore builds");
    repo.commit_one("src/lib.rs", "one", "a source file");
    repo.with_a_bare_remote();
    repo.git(&["push", "-q", "origin", "main"]);
    repo
}

fn pool(repo: &TempRepo) -> Pool {
    Pool::at(
        repo.root(),
        1,
        "main",
        vec![String::from("target"), String::from("crates/native/target")],
    )
}

fn here() -> Holder {
    Holder::of(std::process::id()).expect("this process is running")
}

fn written_at(file: &Path, at: SystemTime) {
    std::fs::File::options()
        .write(true)
        .open(file)
        .and_then(|written| written.set_modified(at))
        .expect("the time written");
}

fn modified(file: &Path) -> SystemTime {
    std::fs::metadata(file).and_then(|meta| meta.modified()).expect("a time")
}

/// A warm checkout whose two build folders were built an hour ago. `ready` marks it built at `commit`.
fn warm_build(repo: &TempRepo, commit: &str, ready: bool) -> PathBuf {
    let at = warm::checkout(repo.root());
    for folder in ["target", "crates/native/target"] {
        let built = at.join(folder).join("debug/built");
        std::fs::create_dir_all(built.parent().unwrap()).unwrap();
        std::fs::write(&built, "warm").unwrap();
        written_at(&built, SystemTime::now() - HOUR);
    }
    if ready {
        warm::mark_ready(repo.root(), commit).expect("marked");
    }
    at
}

/// The volume's clone, as a copy that keeps each file's time.
fn copied(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|why| why.to_string())?;
    for entry in std::fs::read_dir(from).map_err(|why| why.to_string())?.flatten() {
        let (source, target) = (entry.path(), to.join(entry.file_name()));
        if source.is_dir() {
            copied(&source, &target)?;
            continue;
        }
        std::fs::copy(&source, &target).map_err(|why| why.to_string())?;
        written_at(&target, modified(&source));
    }
    Ok(())
}

fn no_seed(_: &Path, _: &Path) -> Result<(), String> {
    Err(String::from("nothing to seed from"))
}

fn took(leased: Result<Leased, crate::leasing::LeaseRefused>) -> Lease {
    match leased {
        Ok(Leased::Took(lease)) => lease,
        other => panic!("took no slot: {other:?}"),
    }
}

#[test]
fn a_lease_clones_each_seed_path_from_the_ready_warm_build() {
    let repo = a_repository();
    let commit = repo.head_str();
    warm_build(&repo, &commit, true);

    let lease = took(pool(&repo).try_lease("topic", &here(), 0, &copied));

    for folder in ["target", "crates/native/target"] {
        let built = lease.path().join(folder).join("debug/built");
        assert_eq!(std::fs::read_to_string(&built).unwrap(), "warm", "{folder}");
    }
    assert_eq!(lease.seeded_from(), Some(commit.as_str()));
}

#[test]
fn a_lease_with_no_ready_warm_build_clones_nothing() {
    let repo = a_repository();
    let commit = repo.head_str();
    warm_build(&repo, &commit, false);

    let lease = took(pool(&repo).try_lease("topic", &here(), 0, &copied));

    assert!(!lease.path().join("target").exists());
    assert!(!lease.path().join("crates/native/target").exists());
    assert_eq!(lease.seeded_from(), None);
}

#[test]
fn a_release_leaves_no_build_folder_of_the_last_job_and_the_next_lease_clones_afresh() {
    let repo = a_repository();
    let commit = repo.head_str();
    warm_build(&repo, &commit, true);
    let pool = pool(&repo);
    let slot = took(pool.try_lease("first", &here(), 0, &copied)).path().to_path_buf();
    for folder in ["target", "crates/native/target"] {
        std::fs::write(slot.join(folder).join("debug/mine"), "the first job's").unwrap();
    }

    pool.release(&slot).expect("a clean slot is released");

    assert!(!slot.join("target").exists());
    assert!(!slot.join("crates/native/target").exists());
    let again = took(pool.try_lease("second", &here(), 0, &copied));
    assert_eq!(again.path(), slot);
    assert!(slot.join("target/debug/built").exists());
    assert!(!slot.join("target/debug/mine").exists());
}

/// The slot's copy of `src/lib.rs` differs from the warm commit's and was written before the warm
/// build, so cargo would take the warm build's for it unless the lease writes it again.
#[test]
fn a_file_that_differs_from_the_warm_commit_is_newer_than_the_clone_after_a_lease() {
    let repo = a_repository();
    let commit = repo.head_str();
    repo.git(&["switch", "-q", "-c", "topic"]);
    repo.commit_one("src/lib.rs", "two", "the branch's change");
    repo.git(&["switch", "-q", "main"]);
    let pool = pool(&repo);
    let slot = took(pool.try_lease_existing("topic", &here(), 0, &no_seed)).path().to_path_buf();
    written_at(&slot.join("src/lib.rs"), SystemTime::now() - 2 * 24 * HOUR);
    pool.release(&slot).expect("a clean slot is released");
    warm_build(&repo, &commit, true);

    let lease = took(pool.try_lease_existing("topic", &here(), 0, &copied));

    assert_eq!(lease.path(), slot);
    assert_eq!(std::fs::read_to_string(slot.join("src/lib.rs")).unwrap(), "two");
    assert_eq!(lease.seeded_from(), Some(commit.as_str()));
    assert!(modified(&slot.join("src/lib.rs")) > modified(&slot.join("target/debug/built")));
}

/// A new slot's checkout is written after the warm build, so without its stamp every crate in the
/// workspace would read as changed and rebuild.
#[test]
fn a_file_identical_to_the_warm_commit_is_older_than_the_clone_after_a_lease() {
    let repo = a_repository();
    let commit = repo.head_str();
    warm_build(&repo, &commit, true);
    let pool = pool(&repo);

    let lease = took(pool.try_lease("topic", &here(), 0, &copied));
    let slot = lease.path().to_path_buf();

    let cloned = modified(&slot.join("target/debug/built"));
    assert!(modified(&slot.join("src/lib.rs")) < cloned);
    assert!(modified(&slot.join("src")) < cloned, "and the directory holding it");
    pool.release(&slot).expect("the stamps leave the slot clean");
}
