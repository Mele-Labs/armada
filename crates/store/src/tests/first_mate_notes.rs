//! The notes held for Armada's first mate: held once, told once, lapsed only while unsettled, and settled across a reopen.

use crate::tests::{open, TempDir};
use crate::KeptFirstMateNote;

fn note(id: &str, held_at: &str) -> KeptFirstMateNote {
    KeptFirstMateNote {
        note: id.into(),
        kind: "bug".into(),
        project: "armada".into(),
        held_at: held_at.into(),
        told_at: None,
        lapsed_at: None,
        outcome: None,
        detail: None,
        settled_at: None,
        settled_by: None,
        manifest: None,
        batch: None,
        title: None,
        words: None,
        payload: None,
        from_mac: None,
        to_mac: None,
    }
}

#[test]
fn a_note_is_held_once_told_once_and_lapses_only_while_unsettled() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    assert!(store.hold_first_mate_note(&note("b-2", "2026-12-03T01:10:00Z")).expect("held"));
    assert!(store.hold_first_mate_note(&note("b-1", "2026-12-03T01:00:00Z")).expect("held"));
    assert!(!store.hold_first_mate_note(&note("b-1", "2026-12-03T01:20:00Z")).expect("held once"), "a second hold keeps the first");

    assert!(store.first_mate_note_told("b-1", "2026-12-03T01:00:05Z").expect("told"));
    assert!(!store.first_mate_note_told("b-1", "2026-12-03T01:00:09Z").expect("told once"));
    assert!(store.settle_first_mate_note("b-2", "dropped", Some("a repeat"), "2026-12-03T01:12:00Z", "mate").expect("settled"));
    assert!(!store.settle_first_mate_note("b-9", "held", None, "2026-12-03T01:12:00Z", "mate").expect("none held"), "a note never held is not settled");
    assert!(!store.first_mate_note_lapsed("b-2", "2026-12-03T01:30:00Z").expect("read"), "a settled note does not lapse");
    assert!(store.first_mate_note_lapsed("b-1", "2026-12-03T01:30:00Z").expect("lapsed"));
    drop(store);

    let store = open(&dir);
    let all = store.first_mate_notes().expect("read");
    assert_eq!(all.iter().map(|one| one.note.as_str()).collect::<Vec<_>>(), ["b-1", "b-2"], "the oldest first");
    assert_eq!((all[0].held_at.as_str(), all[0].told_at.as_deref(), all[0].lapsed_at.as_deref()), ("2026-12-03T01:00:00Z", Some("2026-12-03T01:00:05Z"), Some("2026-12-03T01:30:00Z")));
    let settled = store.first_mate_note("b-2").expect("read").expect("held");
    assert_eq!((settled.outcome.as_deref(), settled.detail.as_deref(), settled.settled_by.as_deref()), (Some("dropped"), Some("a repeat"), Some("mate")));
    assert!(store.first_mate_note("b-9").expect("read").is_none());
}

#[test]
fn an_annotation_keeps_its_words_its_send_and_what_its_lapse_needs() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    let left = KeptFirstMateNote {
        kind: "annotation".into(),
        manifest: Some("armada".into()),
        batch: Some("send-1".into()),
        title: Some("The tab is cut off".into()),
        words: Some("The tab is cut off\nOn http://localhost:5373".into()),
        payload: Some("{\"words\":\"fix\"}".into()),
        ..note("n-1", "2026-12-03T01:00:00Z")
    };
    assert!(store.hold_first_mate_note(&left).expect("held"));
    drop(store);
    assert_eq!(open(&dir).first_mate_note("n-1").expect("read"), Some(left));
}
