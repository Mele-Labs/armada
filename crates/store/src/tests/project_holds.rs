//! A project's holds: kept, listed oldest first and only for the project, read across a reopen, and dropped by id.

use crate::tests::{open, TempDir};
use crate::KeptProjectHold;

fn hold(id: &str, project: &str, rule: &str, set_at: &str) -> KeptProjectHold {
    KeptProjectHold { id: id.into(), project: project.into(), rule: rule.into(), set_at: set_at.into(), set_by: "first_mate".into() }
}

#[test]
fn holds_are_kept_listed_oldest_first_and_dropped() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    let later = hold("h-2", "alpha", "no local builds, CI only", "2026-12-02T18:30:00Z");
    let first = hold("h-1", "alpha", "no merges today", "2026-12-02T18:20:00Z");
    let other = hold("h-3", "beta", "no pushes", "2026-12-02T18:25:00Z");
    for one in [&later, &first, &other] {
        store.keep_project_hold(one).expect("kept");
    }
    drop(store);

    let mut store = open(&dir);
    assert_eq!(store.project_holds("alpha").expect("read"), vec![first.clone(), later.clone()], "the oldest first, and none of Beta's");
    assert!(!store.drop_project_hold("beta", "h-1").expect("dropped"), "a hold of another project is not dropped");
    assert!(store.drop_project_hold("alpha", "h-1").expect("dropped"));
    assert!(!store.drop_project_hold("alpha", "h-1").expect("dropped once"), "a second drop finds none");
    assert_eq!(store.project_holds("alpha").expect("read"), vec![later]);
    assert_eq!(store.project_holds("beta").expect("read"), vec![other]);
}
