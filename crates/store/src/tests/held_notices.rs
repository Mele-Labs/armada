//! A notice held for a Job out of usage: kept once, listed by Job, taken in the order it came.

use crate::tests::{open, TempDir};
use crate::KeptHeldNotice;

fn held(text: &str) -> KeptHeldNotice {
    KeptHeldNotice { notice: "watch_saw".into(), text: text.into(), news: false }
}

#[test]
fn a_held_notice_is_kept_once_and_taken_in_the_order_it_came() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    assert!(store.hold_notice("s1", &held("first"), "2026-12-02T10:00:00Z").expect("held"));
    assert!(store.hold_notice("s1", &held("second"), "2026-12-02T10:01:00Z").expect("held"));
    assert!(!store.hold_notice("s1", &held("first"), "2026-12-02T10:02:00Z").expect("held"), "the same words once");
    assert!(store.hold_notice("s2", &held("other"), "2026-12-02T10:03:00Z").expect("held"));
    assert_eq!(store.sessions_holding_notices().expect("listed"), vec!["s1".to_string(), "s2".to_string()]);

    let taken = store.take_held_notices("s1").expect("taken");
    assert_eq!(taken, vec![held("first"), held("second")]);
    assert!(store.take_held_notices("s1").expect("taken").is_empty(), "taken once");
    assert_eq!(store.sessions_holding_notices().expect("listed"), vec!["s2".to_string()]);
}
