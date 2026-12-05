//! The commit `get_health` names is the one `restart-commit` held when Fleet started.

use std::fs;
use std::time::{Duration, SystemTime};

use fleet::running_build::RunningBuild;
use fleet::test_support::tmp::TempDir;

const OLD: &str = "0123456789abcdef0123456789abcdef01234567";
const NEW: &str = "fedcba9876543210fedcba9876543210fedcba98";

fn started() -> String {
    "2026-12-05T10:00:00.000Z".to_string()
}

#[test]
fn the_commit_is_the_one_read_at_start_while_the_file_has_not_moved() {
    let support = TempDir::new();
    let file = support.path().join("restart-commit");
    fs::write(&file, format!("{OLD}\n")).unwrap();
    let stamp = fs::metadata(&file).unwrap().modified().unwrap();
    let running = RunningBuild::at_start(support.path(), started());

    // Same text swapped in place, modified time put back: not a rewrite by a restart.
    fs::write(&file, format!("{NEW}\n")).unwrap();
    fs::File::options().write(true).open(&file).unwrap().set_modified(stamp).unwrap();

    let build = running.report(support.path());
    assert_eq!(build.commit.as_deref(), Some(OLD));
    assert_eq!(build.started_at, started());
    assert!(build.binary_built_at.is_some());
}

#[test]
fn a_file_the_restart_wrote_after_start_names_the_build_that_started() {
    let support = TempDir::new();
    let file = support.path().join("restart-commit");
    fs::write(&file, format!("{OLD}\n")).unwrap();
    let running = RunningBuild::at_start(support.path(), started());

    fs::write(&file, format!("{NEW}\n")).unwrap();
    let later = SystemTime::now() + Duration::from_secs(5);
    fs::File::options().write(true).open(&file).unwrap().set_modified(later).unwrap();

    assert_eq!(running.report(support.path()).commit.as_deref(), Some(NEW));
}

#[test]
fn no_file_means_no_commit() {
    let support = TempDir::new();
    let running = RunningBuild::at_start(support.path(), started());
    assert_eq!(running.report(support.path()).commit, None);
}
