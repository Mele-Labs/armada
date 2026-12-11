//! A Job's open turn: what a second `turn_opened` keeps, what a death counts, and what closes it.

use crate::tests::{open, TempDir};

#[test]
fn opening_again_keeps_since_and_the_count_and_clears_the_death() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    store.turn_opened("s1", "2026-11-03T10:00:00Z").expect("opened");
    assert_eq!(store.turn_ended_dead("s1", "2026-11-03T10:05:00Z").expect("ended").started_again, 0);
    store.turn_started_again("s1", "2026-11-03T10:05:00Z").expect("counted");
    let dead = store.open_turn("s1").expect("reads").expect("row");
    assert_eq!(dead.ended_at.as_deref(), Some("2026-11-03T10:05:00Z"));

    store.turn_opened("s1", "2026-11-03T10:06:00Z").expect("opened again");
    let alive = store.open_turn("s1").expect("reads").expect("row");
    assert_eq!(alive.since, "2026-11-03T10:00:00Z", "the turn is the same turn");
    assert_eq!(alive.started_again, 1);
    assert_eq!(alive.restarts, ["2026-11-03T10:05:00Z"], "the chain goes on");
    assert_eq!(alive.ended_at, None);
}

#[test]
fn a_death_answers_the_restarts_the_turn_has_had() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    store.turn_opened("s1", "2026-11-03T10:00:00Z").expect("opened");
    assert!(store.turn_ended_dead("s1", "2026-11-03T10:01:00Z").expect("ended").restarts.is_empty());
    store.turn_started_again("s1", "2026-11-03T10:01:00Z").expect("counted");
    store.turn_started_again("s1", "2026-11-03T10:02:00Z").expect("counted");
    let dead = store.turn_ended_dead("s1", "2026-11-03T10:03:00Z").expect("ended");
    assert_eq!((dead.started_again, dead.restarts), (2, vec!["2026-11-03T10:01:00Z".to_string(), "2026-11-03T10:02:00Z".to_string()]));
}

#[test]
fn a_turn_fleet_stopped_starts_its_chain_again_when_it_opens() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    store.turn_opened("s1", "2026-11-03T10:00:00Z").expect("opened");
    store.turn_ended_dead("s1", "2026-11-03T10:01:00Z").expect("ended");
    store.turn_started_again("s1", "2026-11-03T10:01:00Z").expect("counted");
    store.turn_stopped("s1", "2026-11-03T10:02:00Z").expect("stopped");
    assert_eq!(store.open_turn("s1").expect("reads").expect("row").stopped_at.as_deref(), Some("2026-11-03T10:02:00Z"));

    store.turn_opened("s1", "2026-11-03T10:09:00Z").expect("the person started it");
    let alive = store.open_turn("s1").expect("reads").expect("row");
    assert_eq!((alive.started_again, alive.restarts.len(), alive.stopped_at), (0, 0, None));
}

#[test]
fn closing_deletes_the_row_and_says_whether_there_was_one() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    store.turn_opened("s1", "2026-11-03T10:00:00Z").expect("opened");
    assert!(store.turn_closed("s1").expect("closed"));
    assert_eq!(store.open_turn("s1").expect("reads"), None);
    assert!(!store.turn_closed("s1").expect("closed"), "nothing left to close");
}
