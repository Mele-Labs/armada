//! The cars the Check bay owes, kept across a restart: one a (job, branch), dropped with its verdict.

use crate::tests::{open, TempDir};
use crate::KeptBayCar;

fn car(job: &str, branch: Option<&str>, heard_at: i64) -> KeptBayCar {
    KeptBayCar { repository: "01REPO".into(), job: job.into(), branch: branch.map(Into::into), worktree: format!("/w/{job}"), heard_at }
}

#[test]
fn a_newer_push_of_a_branch_replaces_its_car_and_a_branchless_push_is_a_line_of_its_own() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    for one in [car("j1", Some("a"), 10), car("j1", None, 20), car("j1", Some("a"), 30), car("j1", None, 40), car("j2", Some("a"), 50)] {
        store.keep_check_bay_car(&one).expect("kept");
    }

    let read: Vec<(String, Option<String>, i64)> = store.check_bay_cars().expect("read").into_iter().map(|one| (one.job, one.branch, one.heard_at)).collect();
    assert_eq!(read, [("j1".into(), Some("a".into()), 30), ("j1".into(), None, 40), ("j2".into(), Some("a".into()), 50)]);
}

#[test]
fn a_car_dropped_is_not_read_back_and_its_neighbours_are() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    for one in [car("j1", Some("a"), 10), car("j1", Some("b"), 20), car("j1", None, 30)] {
        store.keep_check_bay_car(&one).expect("kept");
    }
    store.drop_check_bay_car("01REPO", "j1", Some("a")).expect("dropped");
    store.drop_check_bay_car("01REPO", "j1", None).expect("dropped");

    let read: Vec<Option<String>> = store.check_bay_cars().expect("read").into_iter().map(|one| one.branch).collect();
    assert_eq!(read, [Some("b".to_string())]);
}
