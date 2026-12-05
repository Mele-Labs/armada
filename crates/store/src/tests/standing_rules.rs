//! Standing rules: kept across an open, retired ones left out, told once per Job.

use core_model::Timestamp;

use crate::tests::{open, TempDir};

fn at(second: u8) -> Timestamp {
    Timestamp::from_rfc3339(format!("2026-12-05T09:00:0{second}.000Z"))
}

#[test]
fn an_active_rule_is_listed_and_a_retired_one_is_not() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    assert!(store.add_standing_rule("r1", "Say what you decided.", "owner", &at(1)).unwrap());
    assert!(!store.add_standing_rule("r1", "again", "owner", &at(2)).unwrap(), "an id is kept once");
    store.add_standing_rule("r2", "Commit often.", "j1", &at(3)).unwrap();
    let ids = |s: &crate::open::Store| s.list_active_standing_rules().unwrap().into_iter().map(|r| r.id).collect::<Vec<_>>();
    assert_eq!(ids(&store), ["r1", "r2"]);
    assert!(store.retire_standing_rule("r1", &at(4)).unwrap());
    assert!(!store.retire_standing_rule("r1", &at(5)).unwrap(), "retired once");
    assert!(!store.retire_standing_rule("nope", &at(5)).unwrap());
    drop(store);
    assert_eq!(ids(&open(&dir)), ["r2"], "kept across an open");
}

#[test]
fn a_rule_is_untold_to_a_job_until_kept_told_and_a_retired_rule_never_is() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    store.add_standing_rule("r1", "one", "owner", &at(1)).unwrap();
    store.add_standing_rule("r2", "two", "owner", &at(2)).unwrap();
    assert_eq!(store.standing_rules_untold("j1").unwrap().len(), 2);
    store.keep_standing_rule_told("j1", "r1", &at(3)).unwrap();
    store.keep_standing_rule_told("j1", "r1", &at(4)).unwrap();
    assert!(store.standing_rule_told("j1", "r1").unwrap());
    assert!(!store.standing_rule_told("j2", "r1").unwrap(), "another Job is news");
    let left = store.standing_rules_untold("j1").unwrap();
    assert_eq!(left.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["r2"]);
    store.retire_standing_rule("r2", &at(5)).unwrap();
    assert!(store.standing_rules_untold("j1").unwrap().is_empty());
}
