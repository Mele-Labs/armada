//! The first mate's record: acts kept, listed oldest first by project and since a time, and marked undone across a reopen.

use crate::tests::{open, TempDir};
use crate::KeptFirstMateAct;

fn act(id: &str, project: &str, at: &str) -> KeptFirstMateAct {
    KeptFirstMateAct {
        id: id.into(),
        project: project.into(),
        at: at.into(),
        operation: "pause_session".into(),
        job: Some("job-1".into()),
        words: "{}".into(),
        outcome: "done".into(),
        why: None,
        detail: None,
        undone_at: None,
        start: None,
    }
}

#[test]
fn acts_are_kept_listed_oldest_first_by_project_and_marked_undone() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    for kept in [act("b", "p", "2026-12-02T18:31:00Z"), act("a", "p", "2026-12-02T18:30:00Z"), act("c", "q", "2026-12-02T18:30:30Z")] {
        store.keep_first_mate_act(&kept).expect("kept");
    }
    drop(store);

    let mut store = open(&dir);
    let all: Vec<String> = store.first_mate_acts("p", None).expect("read").into_iter().map(|one| one.id).collect();
    assert_eq!(all, ["a", "b"], "the project's own, the oldest first");
    let later: Vec<String> = store.first_mate_acts("p", Some("2026-12-02T18:30:00Z")).expect("read").into_iter().map(|one| one.id).collect();
    assert_eq!(later, ["b"], "only those after `since`");

    assert!(store.first_mate_act_undone("a", "2026-12-02T19:00:00Z").expect("marked"));
    assert!(!store.first_mate_act_undone("nope", "2026-12-02T19:00:00Z").expect("marked"), "none to mark");
    let marked = store.first_mate_act("a").expect("read").expect("kept");
    assert_eq!(marked.undone_at.as_deref(), Some("2026-12-02T19:00:00Z"));
    assert!(store.first_mate_act("b").expect("read").expect("kept").undone_at.is_none());
    assert!(store.first_mate_act("zzz").expect("read").is_none());
}

#[test]
fn a_settle_keeps_the_start_it_settled_across_a_reopen() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    let settle = KeptFirstMateAct { operation: "settle_start".into(), detail: Some("folded".into()), start: Some("s-1".into()), ..act("a", "p", "2026-12-03T09:00:00Z") };
    store.keep_first_mate_act(&settle).expect("kept");
    drop(store);

    let store = open(&dir);
    assert_eq!(store.first_mate_act("a").expect("read"), Some(settle));
}
