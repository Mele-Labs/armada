//! A set of review tools and what a Job said of its findings, kept across the store being opened
//! again, as a Fleet restart opens it.

use crate::tests::{open, TempDir};

fn tools(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

#[test]
fn a_set_is_kept_across_an_open_and_told_once() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    let set = store.keep_check_set("j1", "m1", 12, "abc123", &tools(&["risks", "style"]), "2026-11-30T03:00:00Z").unwrap();
    assert_eq!((set.number, set.told_at.as_deref(), set.tools.clone()), (12, None, tools(&["risks", "style"])));
    drop(store);

    let mut store = open(&dir);
    assert_eq!(store.check_sets_untold().unwrap(), [set.clone()], "a restart finds the set it owes");
    assert!(store.tell_check_set(set.id, "2026-11-30T03:05:00Z").unwrap());
    assert!(!store.tell_check_set(set.id, "2026-11-30T03:06:00Z").unwrap(), "the second telling is not one");
    assert!(store.check_sets_untold().unwrap().is_empty());
    assert_eq!(store.check_set(set.id).unwrap().unwrap().told_at.as_deref(), Some("2026-11-30T03:05:00Z"));
}

#[test]
fn a_set_kept_twice_for_one_head_is_one_set_with_every_tool() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    let first = store.keep_check_set("j1", "m1", 12, "abc123", &tools(&["risks"]), "2026-11-30T03:00:00Z").unwrap();
    let again = store.keep_check_set("j1", "m1", 12, "abc123", &tools(&["risks", "style"]), "2026-11-30T03:01:00Z").unwrap();
    assert_eq!(first.id, again.id);
    assert_eq!(again.tools, tools(&["risks", "style"]));
    assert_eq!(again.started_at, "2026-11-30T03:00:00Z", "it began when it began");
    let other_head = store.keep_check_set("j1", "m1", 12, "def456", &tools(&["risks"]), "2026-11-30T03:02:00Z").unwrap();
    assert_ne!(first.id, other_head.id, "a new head is a set of its own");
}

#[test]
fn the_sets_a_run_belongs_to_are_found_by_pull_request_head_and_tool() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    let one = store.keep_check_set("j1", "m1", 12, "abc123", &tools(&["risks"]), "2026-11-30T03:00:00Z").unwrap();
    store.keep_check_set("j2", "m1", 12, "abc123", &tools(&["style"]), "2026-11-30T03:00:00Z").unwrap();
    assert_eq!(store.check_sets_over("m1", 12, "abc123", "risks").unwrap(), [one]);
    assert!(store.check_sets_over("m1", 12, "abc123", "nonesuch").unwrap().is_empty());
    assert!(store.check_sets_over("m1", 13, "abc123", "risks").unwrap().is_empty());
}

#[test]
fn a_mark_is_kept_and_a_second_one_replaces_it() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    let set = store.keep_check_set("j1", "m1", 12, "abc123", &tools(&["risks"]), "2026-11-30T03:00:00Z").unwrap();
    store.keep_check_mark(set.id, "risks-1", "for_owner", None, Some("a design choice"), "2026-11-30T03:10:00Z").unwrap();
    store.keep_check_mark(set.id, "risks-1", "fixed", Some("9a8b7c6"), None, "2026-11-30T03:11:00Z").unwrap();
    drop(store);

    let store = open(&dir);
    let marks = store.check_marks(set.id).unwrap();
    assert_eq!(marks.len(), 1);
    assert_eq!((marks[0].mark.as_str(), marks[0].commit.as_deref(), marks[0].why.as_deref()), ("fixed", Some("9a8b7c6"), None));
}
