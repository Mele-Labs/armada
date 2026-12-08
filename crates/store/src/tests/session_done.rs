//! The agent's `all_done` is kept with when it said so, and with what it said the Job achieved: the
//! first instant stands, a later summary replaces the kept one, and none or an empty one leaves it.

use crate::tests::{open, TempDir};

const FIRST: &str = "2026-10-30T10:00:00.000Z";
const SECOND: &str = "2026-10-30T10:05:00.000Z";

#[test]
fn a_done_kept_with_a_summary_reads_back_and_a_second_call_keeps_the_first_instant() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    assert_eq!(store.done_summary("s1").unwrap(), None);
    store.keep_done("s1", FIRST, Some("Shipped the done summary.")).unwrap();
    store.keep_done("s1", SECOND, Some("Shipped it, and walked it.")).unwrap();
    assert_eq!(store.done_since("s1").unwrap().as_deref(), Some(FIRST));
    assert_eq!(store.done_summary("s1").unwrap().as_deref(), Some("Shipped it, and walked it."), "a later one replaces");
}

#[test]
fn a_done_said_again_without_a_summary_keeps_the_one_it_has() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    store.keep_done("s1", FIRST, Some("Shipped the done summary.")).unwrap();
    store.keep_done("s1", SECOND, None).unwrap();
    assert_eq!(store.done_summary("s1").unwrap().as_deref(), Some("Shipped the done summary."));
    assert_eq!(store.done_since("s1").unwrap().as_deref(), Some(FIRST));

    store.keep_done("s2", FIRST, None).unwrap();
    assert_eq!(store.done_summary("s2").unwrap(), None, "a done kept bare has no summary");
    assert!(store.done_since("s2").unwrap().is_some());
}

#[test]
fn clearing_the_done_takes_the_summary_with_it_and_a_new_done_starts_bare() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    store.keep_done("s1", FIRST, Some("Shipped the done summary.")).unwrap();
    assert!(store.clear_done("s1").unwrap());
    assert_eq!(store.done_summary("s1").unwrap(), None);
    store.keep_done("s1", SECOND, None).unwrap();
    assert_eq!(store.done_summary("s1").unwrap(), None, "the old summary does not come back");
    assert_eq!(store.done_since("s1").unwrap().as_deref(), Some(SECOND));
}

#[test]
fn a_claims_retro_and_ending_are_kept_on_that_claim_alone_and_go_with_it() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    store.keep_done("s1", FIRST, None).unwrap();
    let bare = store.done_claim("s1").unwrap().expect("standing");
    assert_eq!((bare.retro, bare.ending), (None, None), "a claim starts with neither");

    assert!(store.keep_done_retro("s1", FIRST, "pending", None).unwrap());
    assert!(store.keep_done_ending("s1", FIRST, SECOND).unwrap());
    let kept = store.done_claim("s1").unwrap().expect("standing");
    assert_eq!((kept.retro.as_deref(), kept.ending.as_deref()), (Some("pending"), Some(SECOND)));
    assert_eq!(store.done_claims().unwrap(), [kept]);

    // A retro that ends after the claim was taken back and made again marks nothing of the new one.
    assert!(store.clear_done("s1").unwrap());
    store.keep_done("s1", SECOND, None).unwrap();
    assert!(!store.keep_done_retro("s1", FIRST, "written", None).unwrap());
    let again = store.done_claim("s1").unwrap().expect("standing");
    assert_eq!((again.retro, again.ending), (None, None));
}

#[test]
fn a_failed_retro_keeps_fleets_words_for_why_on_its_claim_and_a_new_claim_starts_without() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    store.keep_done("s1", FIRST, None).unwrap();
    assert!(store.keep_done_retro("s1", FIRST, "pending", None).unwrap());
    assert_eq!(store.done_claim("s1").unwrap().expect("standing").retro_why, None, "a pending retro has no why");

    let why = "the answer would not read: trailing characters at line 3 column 1";
    assert!(store.keep_done_retro("s1", FIRST, "failed", Some(why)).unwrap());
    let failed = store.done_claim("s1").unwrap().expect("standing");
    assert_eq!((failed.retro.as_deref(), failed.retro_why.as_deref()), (Some("failed"), Some(why)));
    assert_eq!(store.done_claims().unwrap(), [failed]);

    assert!(store.clear_done("s1").unwrap());
    store.keep_done("s1", SECOND, None).unwrap();
    assert_eq!(store.done_claim("s1").unwrap().expect("standing").retro_why, None, "the old why does not come back");
}

#[test]
fn a_sign_off_kept_on_the_claim_reads_back_and_goes_with_it() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    assert!(!store.keep_done_sign_off("s1", "Nothing to sign.").unwrap(), "no claim stands to keep it on");
    store.keep_done("s1", FIRST, Some("Shipped it.")).unwrap();
    assert_eq!(store.done_sign_off("s1").unwrap(), None);
    assert!(store.keep_done_sign_off("s1", "Two flickers fixed, zero ships sunk.").unwrap());
    store.keep_done("s1", SECOND, None).unwrap();
    assert_eq!(store.done_sign_off("s1").unwrap().as_deref(), Some("Two flickers fixed, zero ships sunk."), "a bare second call keeps it");
    assert!(store.clear_done("s1").unwrap());
    assert_eq!(store.done_sign_off("s1").unwrap(), None);
}
