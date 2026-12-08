//! A clash goes with the Job that ended, so the other is left none to settle. A pair keeps an order for each file.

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
    assert!(store.job_clashes_between("j1", "j2").unwrap().is_empty());
    assert!(store.job_clashes_between("j2", "j3").unwrap().is_empty());
    assert_eq!(store.job_clashes_between("j3", "j4").unwrap().len(), 1, "a pair of live Jobs is kept");
}

fn order(first: &str, files: &[&str], at: &str) -> KeptClash {
    KeptClash { first: Some(first.to_string()), files: files.iter().map(|file| file.to_string()).collect(), at: at.to_string(), ..clash("j1", "j2") }
}

/// armada-y9u6: a second order the pair agreed, for other files, leaves the first standing on its own.
#[test]
fn a_pair_keeps_each_order_it_agreed_on_the_files_of_that_order() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    store.put_job_clash(&order("j1", &["armada.md"], "2026-12-04T10:00:00.000Z")).unwrap();
    store.put_job_clash(&order("j2", &["tests/artifacts.rs"], "2026-12-04T10:05:00.000Z")).unwrap();

    let firsts = |store: &crate::Store| -> Vec<(Option<String>, Vec<String>)> {
        store.job_clashes_between("j2", "j1").unwrap().into_iter().map(|clash| (clash.first, clash.files)).collect()
    };
    assert_eq!(firsts(&store), [(Some("j1".into()), vec!["armada.md".into()]), (Some("j2".into()), vec!["tests/artifacts.rs".into()])]);

    // An order agreed again for a file moves it, and joins the files its order holds.
    let kept = store.put_job_clash(&order("j1", &["tests/artifacts.rs", "src/b.rs"], "2026-12-04T10:10:00.000Z")).unwrap();
    assert_eq!(kept.files, ["armada.md", "tests/artifacts.rs", "src/b.rs"]);
    assert_eq!(firsts(&store), [(Some("j1".into()), vec!["armada.md".into(), "tests/artifacts.rs".into(), "src/b.rs".into()])], "j2's order held no file, so it went");
}
