//! A live Job's wait: kept, replaced, listed by the Job waited on, dropped, and read across a reopen.

use crate::tests::{open, TempDir};
use crate::KeptLiveWait;

fn wait(id: &str, on: &str) -> KeptLiveWait {
    KeptLiveWait {
        session_id: id.into(),
        on_session: on.into(),
        condition: "pr_lands".into(),
        part: String::new(),
        by: "you".into(),
        pull_number: None,
        pull_branch: None,
        created_at: "2026-12-01T10:00:00Z".into(),
        paused_at: None,
        held_for_walk: false,
    }
}

#[test]
fn a_live_wait_is_kept_replaced_listed_and_dropped() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    store.keep_live_wait(&wait("a", "b")).expect("kept");
    store.keep_live_wait(&wait("c", "b")).expect("kept");
    let mut paused = wait("a", "b");
    paused.paused_at = Some("2026-12-01T10:05:00Z".into());
    paused.held_for_walk = true;
    store.keep_live_wait(&paused).expect("replaced");
    drop(store);

    let mut store = open(&dir);
    assert_eq!(store.live_wait("a").expect("read"), Some(paused), "one wait a Job, the newest kept");
    assert_eq!(store.live_waits_on("b").expect("read").len(), 2);
    assert!(store.live_waits_on("a").expect("read").is_empty());
    assert!(store.drop_live_wait("a").expect("dropped"));
    assert!(!store.drop_live_wait("a").expect("dropped once"), "a second drop finds none");
    assert_eq!(store.live_waits().expect("read").iter().map(|one| one.session_id.as_str()).collect::<Vec<_>>(), ["c"]);
}
