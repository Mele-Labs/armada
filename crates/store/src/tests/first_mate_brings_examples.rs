//! A first mate's brings examples: kept per project and line, read across a reopen, and replaced where written again.

use crate::tests::{open, TempDir};
use crate::KeptBringsExample;

fn example(project: &str, line: &str, would_bring: &str, written_at: &str) -> KeptBringsExample {
    KeptBringsExample { project: project.into(), line: line.into(), would_bring: would_bring.into(), would_not: "a rename".into(), written_at: written_at.into() }
}

#[test]
fn examples_are_kept_per_project_and_line_and_written_again_over_the_old() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    let ui = example("alpha", "ui", "a new screen", "2026-12-03T09:00:00Z");
    let database = example("alpha", "database", "a new column", "2026-12-03T09:05:00Z");
    let other = example("beta", "ui", "a new tab", "2026-12-03T09:10:00Z");
    for one in [&database, &ui, &other] {
        store.keep_brings_example(one).expect("kept");
    }
    drop(store);

    let mut store = open(&dir);
    assert_eq!(store.brings_examples("alpha").expect("read"), vec![ui, database.clone()], "the oldest first, and none of Beta's");
    let again = example("alpha", "database", "a dropped table", "2026-12-03T10:00:00Z");
    store.keep_brings_example(&again).expect("kept again");
    let kept = store.brings_examples("alpha").expect("read");
    assert_eq!(kept.len(), 2, "one row a line");
    assert!(kept.contains(&again) && !kept.contains(&database), "the line's examples are replaced");
    assert_eq!(store.brings_examples("beta").expect("read"), vec![other]);
}
