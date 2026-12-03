//! The starts held for a first mate: kept, listed for the project, found open across projects, and settled once.

use crate::tests::{open, TempDir};
use crate::KeptFirstMateStart;

fn start(id: &str, project: &str, held_at: &str) -> KeptFirstMateStart {
    KeptFirstMateStart {
        id: id.into(),
        project: project.into(),
        job: "job-1".into(),
        title: format!("{id} title"),
        message: format!("{id} message"),
        start: r#"{"title":"t","message":"m"}"#.into(),
        held_at: held_at.into(),
        state: "held".into(),
        outcome: None,
        settled_at: None,
    }
}

#[test]
fn starts_are_listed_for_the_project_found_open_across_projects_and_settled_once() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    let first = start("s-1", "alpha", "2026-12-03T09:00:00.000Z");
    let second = start("s-2", "alpha", "2026-12-03T09:05:00.000Z");
    let other = start("s-3", "beta", "2026-12-03T09:01:00.000Z");
    for one in [&second, &other, &first] {
        store.keep_first_mate_start(one).expect("kept");
    }
    drop(store);

    let mut store = open(&dir);
    assert_eq!(store.first_mate_starts_of("alpha").expect("read"), vec![first.clone(), second.clone()], "the oldest first, none of Beta's");
    assert_eq!(store.first_mate_start("s-3").expect("read"), Some(other.clone()));
    assert_eq!(store.first_mate_start("nope").expect("read"), None);

    assert!(store.move_first_mate_start("s-1", "queued", Some(r#"{"kind":"queued"}"#), "2026-12-03T09:10:00.000Z").expect("moved"));
    assert_eq!(store.first_mate_starts_open().expect("read").len(), 3, "a queued start is still open");
    assert!(store.move_first_mate_start("s-1", "settled", Some(r#"{"kind":"filed","reference":"x-1"}"#), "2026-12-03T09:11:00.000Z").expect("moved"));
    assert!(!store.move_first_mate_start("s-1", "lapsed", None, "2026-12-03T09:20:00.000Z").expect("read"), "a settled start does not move again");
    let settled = store.first_mate_start("s-1").expect("read").expect("kept");
    assert_eq!((settled.state.as_str(), settled.outcome.as_deref()), ("settled", Some(r#"{"kind":"filed","reference":"x-1"}"#)));
    assert!(store.move_first_mate_start("s-2", "lapsed", None, "2026-12-03T09:20:00.000Z").expect("moved"));
    assert_eq!(store.first_mate_start("s-2").expect("read").expect("kept").outcome, None, "a lapse writes no outcome");
    assert_eq!(store.first_mate_starts_open().expect("read"), vec![other]);
}
