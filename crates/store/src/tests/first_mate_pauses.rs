//! A first mate's pause of a Job: kept when asked, marked when made, read across a reopen and dropped.

use crate::tests::{open, TempDir};
use crate::KeptFirstMatePause;

#[test]
fn a_pause_is_kept_marked_and_dropped() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    let asked = KeptFirstMatePause { session_id: "a".into(), asked_at: "2026-12-02T18:10:00Z".into(), paused_at: None };
    store.keep_first_mate_pause(&asked).expect("kept");
    let made = KeptFirstMatePause { paused_at: Some("2026-12-02T18:12:00Z".into()), ..asked };
    store.keep_first_mate_pause(&made).expect("marked");
    drop(store);

    let mut store = open(&dir);
    assert_eq!(store.first_mate_pause("a").expect("read"), Some(made), "one a Job, the newest kept");
    assert!(store.drop_first_mate_pause("a").expect("dropped"));
    assert!(!store.drop_first_mate_pause("a").expect("dropped once"), "a second drop finds none");
    assert!(store.first_mate_pause("a").expect("read").is_none());
}
