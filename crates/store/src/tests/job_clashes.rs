//! A clash goes with the Job that ended, so the other is left none to settle.

use crate::tests::{open, TempDir};
use crate::{job_clash_standing as standing, KeptClash};

fn clash(one: &str, other: &str) -> KeptClash {
    KeptClash {
        pair: KeptClash::pair_of(one, other),
        recorded_by: one.to_string(),
        titles: [String::from("A"), String::from("B")],
        files: vec![String::from("src/a.rs")],
        standing: standing::AGREED.to_string(),
        first: None,
        why: String::from("agreed"),
        at: String::from("2026-12-03T10:00:00.000Z"),
    }
}

#[test]
fn an_ended_jobs_clashes_are_dropped_and_the_others_stay() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    store.put_job_clash(&clash("j1", "j2")).unwrap();
    store.put_job_clash(&clash("j3", "j2")).unwrap();
    store.put_job_clash(&clash("j3", "j4")).unwrap();
    assert_eq!(store.forget_job_clashes_of("j2").unwrap(), 2);
    assert!(store.job_clash("j1", "j2").unwrap().is_none());
    assert!(store.job_clash("j2", "j3").unwrap().is_none());
    assert!(store.job_clash("j3", "j4").unwrap().is_some(), "a pair of live Jobs is kept");
}
