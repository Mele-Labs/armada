//! A first mate's errands: kept per project, read across a reopen, the open ones first and the ended ones after them, newest
//! ended first, and ended once.

use crate::tests::{open, TempDir};
use crate::KeptErrand;

fn errand(id: &str, project: &str, set_at: &str) -> KeptErrand {
    KeptErrand {
        id: id.into(),
        project: project.into(),
        words: "pause all Jobs until the migration lands".into(),
        until: Some("the migration lands".into()),
        every: None,
        state: "open".into(),
        set_at: set_at.into(),
        ended_at: None,
        ended_why: None,
    }
}

#[test]
fn errands_are_kept_listed_open_first_and_ended_once() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    for one in [errand("e-1", "alpha", "2026-12-03T09:00:00Z"), errand("e-2", "alpha", "2026-12-03T09:10:00Z"), errand("e-3", "alpha", "2026-12-03T09:20:00Z"), errand("e-4", "beta", "2026-12-03T09:05:00Z")] {
        store.keep_errand(&one).expect("kept");
    }
    assert!(store.end_errand("alpha", "e-2", "2026-12-03T10:00:00Z", "the migration landed").expect("ended"));
    assert!(store.end_errand("alpha", "e-1", "2026-12-03T11:00:00Z", "he took it back").expect("ended"));
    drop(store);

    let mut store = open(&dir);
    let listed: Vec<(String, String)> = store.errands("alpha").expect("read").into_iter().map(|one| (one.id, one.state)).collect();
    assert_eq!(
        listed,
        [("e-3", "open"), ("e-1", "ended"), ("e-2", "ended")].map(|(id, state)| (id.to_string(), state.to_string())),
        "the open one first, then the ended ones, the newest ended first"
    );
    let ended = store.errand("alpha", "e-2").expect("read").expect("kept");
    assert_eq!((ended.ended_at.as_deref(), ended.ended_why.as_deref()), (Some("2026-12-03T10:00:00Z"), Some("the migration landed")));
    assert!(!store.end_errand("alpha", "e-2", "2026-12-03T12:00:00Z", "again").expect("ended once"), "an ended errand is left as it is");
    assert_eq!(store.errand("alpha", "e-2").expect("read").expect("kept").ended_why.as_deref(), Some("the migration landed"));
    assert!(!store.end_errand("beta", "e-3", "2026-12-03T12:00:00Z", "not his").expect("ended"), "an errand of another project is not ended");
    assert!(store.errand("beta", "e-3").expect("read").is_none(), "nor found");
    assert_eq!(store.errands("beta").expect("read").len(), 1);
}
