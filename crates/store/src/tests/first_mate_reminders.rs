//! A first mate's reminders: kept, listed for the project, found due across projects, moved and dropped; and its day, the
//! marks done once a day and the tokens it spent.

use crate::session_turn_usage::KeptTurnUsage;
use crate::tests::{open, TempDir};
use crate::KeptFirstMateReminder;

fn reminder(id: &str, project: &str, next_at: &str, daily: bool) -> KeptFirstMateReminder {
    KeptFirstMateReminder {
        id: id.into(),
        project: project.into(),
        words: format!("{id} words"),
        next_at: next_at.into(),
        daily,
        at_time: daily.then(|| "09:30".to_string()),
        set_at: "2026-12-02T08:00:00.000Z".into(),
        for_him: false,
    }
}

#[test]
fn reminders_are_listed_for_the_project_found_due_across_projects_moved_and_dropped() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    let soon = reminder("r-1", "alpha", "2026-12-03T09:00:00.000Z", false);
    let later = reminder("r-2", "alpha", "2026-12-04T09:30:00.000Z", true);
    let other = KeptFirstMateReminder { for_him: true, ..reminder("r-3", "beta", "2026-12-03T10:00:00.000Z", false) };
    for one in [&later, &other, &soon] {
        store.keep_first_mate_reminder(one).expect("kept");
    }
    drop(store);

    let mut store = open(&dir);
    assert_eq!(store.first_mate_reminders_of("alpha").expect("read"), vec![soon.clone(), later.clone()], "the soonest first, none of Beta's");
    let due = store.first_mate_reminders_due("2026-12-03T10:00:00.000Z").expect("read");
    assert_eq!(due, vec![soon.clone(), other.clone()], "every project's, as late as now and no later");
    assert_eq!(due.iter().map(|one| one.for_him).collect::<Vec<_>>(), [false, true], "his kept as his across a reopen");
    assert!(store.first_mate_reminders_due("2026-12-03T08:59:59.999Z").expect("read").is_empty());

    assert!(store.move_first_mate_reminder("r-1", "2026-12-04T09:00:00.000Z").expect("moved"));
    assert!(!store.move_first_mate_reminder("nope", "2026-12-04T09:00:00.000Z").expect("moved"), "none to move");
    assert_eq!(store.first_mate_reminders_due("2026-12-03T10:00:00.000Z").expect("read"), vec![other]);
    assert!(!store.drop_first_mate_reminder("beta", "r-1").expect("dropped"), "a reminder of another project is not dropped");
    assert!(store.drop_first_mate_reminder("alpha", "r-1").expect("dropped"));
    assert!(!store.drop_first_mate_reminder("alpha", "r-1").expect("dropped once"), "a second drop finds none");
}

fn turn(message_id: &str, at: &str) -> KeptTurnUsage {
    KeptTurnUsage {
        message_id: message_id.into(),
        at: at.into(),
        model: "model-a".into(),
        input_tokens: 1,
        cache_creation_tokens: 20,
        cache_creation_1h_tokens: 0,
        cache_read_tokens: 10_000,
        output_tokens: 300,
        tools: Vec::new(),
        subagent: false,
        bash_use: None,
    }
}

#[test]
fn a_mark_is_a_day_and_the_first_mates_tokens_are_its_own_sessions_from_the_time_given() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    assert_eq!(store.first_mate_day_marked("alpha", "retro").expect("read"), None);
    store.mark_first_mate_day("alpha", "retro", "2026-12-02").expect("marked");
    store.mark_first_mate_day("alpha", "retro", "2026-12-03").expect("marked again");
    assert_eq!(store.first_mate_day_marked("alpha", "retro").expect("read").as_deref(), Some("2026-12-03"), "the day it was last done");
    assert_eq!(store.first_mate_day_marked("alpha", "cap").expect("read"), None, "a mark for each kind");
    assert_eq!(store.first_mate_day_marked("beta", "retro").expect("read"), None, "and each project");

    let mate = crate::KeptHosting { project: Some("alpha".into()), operator: true, ..crate::tests::session_ledger::hosting("mate", "", false) };
    let job = crate::KeptHosting { project: Some("alpha".into()), ..crate::tests::session_ledger::hosting("job", "armada", false) };
    let theirs = crate::KeptHosting { project: Some("beta".into()), operator: true, ..crate::tests::session_ledger::hosting("theirs", "", false) };
    for one in [&mate, &job, &theirs] {
        store.keep_hosting(one).expect("kept");
    }
    store.keep_turn_usage("mate", &turn("m1", "2026-12-02T08:00:00.000Z")).expect("kept");
    store.keep_turn_usage("mate", &turn("m2", "2026-12-02T10:00:00.000Z")).expect("kept");
    store.keep_turn_usage("job", &turn("m1", "2026-12-02T10:00:00.000Z")).expect("kept");
    store.keep_turn_usage("theirs", &turn("m1", "2026-12-02T10:00:00.000Z")).expect("kept");

    // Input, cache writes and output of each turn, and no cache read.
    assert_eq!(store.first_mate_tokens_since("alpha", "2026-12-02T00:00:00.000Z").expect("sum"), 2 * 321, "its own two turns, not its Job's or Beta's");
    assert_eq!(store.first_mate_tokens_since("alpha", "2026-12-02T09:00:00.000Z").expect("sum"), 321, "from the time given");
    assert_eq!(store.first_mate_tokens_since("alpha", "2026-12-03T00:00:00.000Z").expect("sum"), 0);
}
