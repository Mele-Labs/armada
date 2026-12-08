//! A project's first mate contract: kept, replaced, read across a reopen, and listed only while it is on.

use crate::tests::{open, TempDir};
use crate::KeptFirstMate;

fn contract(project: &str, on: bool, text: &str) -> KeptFirstMate {
    KeptFirstMate { project: project.into(), on, contract: text.into(), saved_at: "2026-12-02T18:00:00Z".into() }
}

#[test]
fn a_contract_is_kept_replaced_and_listed_only_while_on() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    store.keep_first_mate(&contract("p1", true, "{\"a\":1}")).expect("kept");
    store.keep_first_mate(&contract("p2", false, "{}")).expect("kept");
    assert_eq!(store.first_mates_on().expect("read"), ["p1"]);

    store.keep_first_mate(&contract("p1", false, "{\"a\":2}")).expect("replaced");
    drop(store);

    let store = open(&dir);
    assert_eq!(store.first_mate("p1").expect("read"), Some(contract("p1", false, "{\"a\":2}")), "one a project, the newest kept");
    assert!(store.first_mates_on().expect("read").is_empty(), "switched off");
    assert!(store.first_mate("p3").expect("read").is_none());
}
