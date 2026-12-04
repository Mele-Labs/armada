//! A Session's plan and the files it touched, kept and read back: a recording replaces the plan whole,
//! approval holds to the version read, progress and edits move only what they name, and the touches
//! are a bounded window in which a repeat is one. `docs/concepts/session.md`, *The plan*.

use crate::tests::{open, TempDir};
use crate::{KeptPlan, KeptPlanAnswer, KeptPlanChange, KeptPlanGroup, KeptPlanQuestion, KeptPlanTask, KeptTouch};

fn task(id: &str, text: &str) -> KeptPlanTask {
    KeptPlanTask {
        id: id.to_string(),
        text: text.to_string(),
        listed: None,
        completed_at: None,
        edited: false,
        started_at: None,
        touched_at: None,
        touched_call: 0,
        marked: None,
        marked_why: None,
        told: false,
    }
}

fn plan(version: u32, tasks: &[(&str, &str)]) -> KeptPlan {
    KeptPlan {
        sketches: Vec::new(),
        version,
        headline: Some("You get a page.".to_string()),
        you_see: Some("A page that shows what is next.".to_string()),
        summary: "You get a page that shows what is next.".to_string(),
        recorded_at: format!("2026-10-16T09:0{version}:00.000Z"),
        approved_at: None,
        asked_version: version,
        set_aside_at: None,
        sketch: Some(("sketch:Flow".to_string(), "Flow".to_string())),
        walk: (version == 1).then(|| "http://localhost:5173/?walk=plan".to_string()),
        seen: version == 2,
        changes: (version > 1).then(|| vec![KeptPlanChange { kind: "added".into(), id: "t9".into(), other: String::new() }]),
        next_group: 2,
        next_task: 10,
        next_question: 1,
        calls: 0,
        held: None,
        groups: vec![KeptPlanGroup {
            sketches: Vec::new(),
            id: "g1".to_string(),
            gives: Some("The page itself.".to_string()),
            look: Some("The page, under the title.".to_string()),
            preview: true,
            rounds: 0,
            lands_in: Some("PR 2".to_string()),
            own_job: false,
            gate: Default::default(),
            closed: None,
            checks: None,
            seen: false,
            agent: "rust-engineer".to_string(),
            title: "Store".to_string(),
            paths: vec!["crates/store".to_string(), "docs".to_string()],
            issue: Some("2214".to_string()),
            worked_at: None,
            tasks: tasks.iter().map(|(id, text)| task(id, text)).collect(),
            questions: Vec::new(),
            decisions: Vec::new(),
        }],
    }
}

fn touch(by: Option<(&str, &str)>, path: &str, at: u32) -> KeptTouch {
    KeptTouch {
        by: by.map(|(agent, id)| (agent.to_string(), id.to_string())),
        path: path.to_string(),
        act: "edit".to_string(),
        at: format!("2026-10-16T09:00:{at:02}.000Z"),
    }
}

#[test]
fn a_plan_survives_a_reopen_with_its_order_paths_and_changes() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    assert_eq!(store.session_plan("s1").unwrap(), None);
    let kept = plan(2, &[("t1", "Add the tables"), ("t2", "Add the migration")]);
    assert!(kept.seen, "the plan says the person would see it");
    store.keep_session_plan("s1", &kept).unwrap();
    drop(store);
    assert_eq!(open(&dir).session_plan("s1").unwrap(), Some(kept));
}

#[test]
fn a_group_that_goes_to_its_own_job_is_kept_so_and_the_others_are_not() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    let mut kept = plan(1, &[("t1", "One")]);
    let mut own = kept.groups[0].clone();
    own.id = "g2".to_string();
    own.own_job = true;
    own.tasks = vec![task("t2", "Two")];
    kept.groups.push(own);
    store.keep_session_plan("s1", &kept).unwrap();
    drop(store);
    let read = open(&dir).session_plan("s1").unwrap().expect("a plan");
    assert_eq!(read.groups.iter().map(|one| one.own_job).collect::<Vec<_>>(), [false, true]);
    assert_eq!(read, kept);
}

/// A tracker's key is kept as written, beside the number a forge names its issues by. A group kept
/// before keys, its number in the old column, reads as that number.
#[test]
fn a_groups_issue_is_a_number_or_a_trackers_key_and_one_kept_before_keys_reads_as_its_number() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    let mut kept = plan(1, &[("t1", "One")]);
    let mut keyed = kept.groups[0].clone();
    keyed.id = "g2".to_string();
    keyed.issue = Some("ABC-12".to_string());
    keyed.tasks = vec![task("t2", "Two")];
    kept.groups.push(keyed);
    store.keep_session_plan("s1", &kept).unwrap();
    drop(store);
    let store = open(&dir);
    assert_eq!(store.session_plan("s1").unwrap(), Some(kept));

    store
        .conn
        .execute("UPDATE session_plan_groups SET issue = 31, issue_reference = NULL WHERE group_id = 'g1'", [])
        .unwrap();
    let read = store.session_plan("s1").unwrap().expect("a plan");
    assert_eq!(read.groups[0].issue.as_deref(), Some("31"));
}

#[test]
fn recording_again_replaces_the_plan_whole_and_leaves_another_sessions_alone() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    store.keep_session_plan("s1", &plan(1, &[("t1", "One"), ("t2", "Two")])).unwrap();
    store.keep_session_plan("s2", &plan(1, &[("t1", "Other")])).unwrap();
    store.keep_session_plan("s1", &plan(2, &[("t2", "Two")])).unwrap();

    let held = store.session_plan("s1").unwrap().expect("a plan");
    assert_eq!(held.version, 2);
    assert_eq!(held.groups[0].tasks.iter().map(|one| one.id.as_str()).collect::<Vec<_>>(), ["t2"]);
    assert_eq!(store.session_plan("s2").unwrap().unwrap().groups[0].tasks[0].text, "Other");
}

#[test]
fn approval_holds_to_the_version_read_and_is_given_once() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    store.keep_session_plan("s1", &plan(2, &[("t1", "One")])).unwrap();
    assert!(!store.approve_session_plan("s1", 1, "2026-10-16T10:00:00.000Z").unwrap(), "not the version held");
    assert!(store.approve_session_plan("s1", 2, "2026-10-16T10:00:00.000Z").unwrap());
    assert!(!store.approve_session_plan("s1", 2, "2026-10-16T10:05:00.000Z").unwrap(), "already approved");
    assert_eq!(store.session_plan("s1").unwrap().unwrap().approved_at.as_deref(), Some("2026-10-16T10:00:00.000Z"));
    // A new recording is pending again.
    store.keep_session_plan("s1", &plan(3, &[("t1", "One")])).unwrap();
    assert_eq!(store.session_plan("s1").unwrap().unwrap().approved_at, None);
}

#[test]
fn progress_moves_only_what_it_names_with_fleets_marks_and_touches() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    store.keep_session_plan("s1", &plan(1, &[("t1", "One"), ("t2", "Two")])).unwrap();
    let mut moved = store.session_plan("s1").unwrap().unwrap();
    moved.groups[0].worked_at = Some("2026-10-16T09:30:00.000Z".to_string());
    moved.groups[0].tasks[0].listed = Some("completed".to_string());
    moved.groups[0].tasks[0].completed_at = Some("2026-10-16T09:40:00.000Z".to_string());
    let two = &mut moved.groups[0].tasks[1];
    two.edited = true;
    two.marked = Some("in_progress".to_string());
    two.marked_why = Some("edits in src/a.rs".to_string());
    two.touched_at = Some("2026-10-16T09:30:00.000Z".to_string());
    two.touched_call = 7;
    two.told = true;
    store.keep_session_plan_progress("s1", &moved).unwrap();

    let held = store.session_plan("s1").unwrap().unwrap();
    assert_eq!(held.groups, moved.groups);
    assert_eq!(held.version, 1, "the head is not touched");
}

#[test]
fn touches_are_a_bounded_window_oldest_first_and_a_repeat_by_the_same_hand_is_one() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    assert!(store.keep_session_touch("s1", &touch(None, "src/a.rs", 1), 3).unwrap());
    assert!(!store.keep_session_touch("s1", &touch(None, "src/a.rs", 2), 3).unwrap(), "the same file by the same hand");
    assert!(store.keep_session_touch("s1", &touch(Some(("rust-engineer", "toolu_1")), "src/a.rs", 3), 3).unwrap(), "another hand");
    let held = store.session_touches("s1").unwrap();
    assert_eq!(held.len(), 2);
    assert_eq!(held[0].at, "2026-10-16T09:00:02.000Z", "the repeat moved the instant");

    for (nth, path) in ["b", "c", "d"].iter().enumerate() {
        store.keep_session_touch("s1", &touch(None, &format!("src/{path}.rs"), 10 + nth as u32), 3).unwrap();
    }
    let held = store.session_touches("s1").unwrap();
    assert_eq!(held.iter().map(|one| one.path.as_str()).collect::<Vec<_>>(), ["src/b.rs", "src/c.rs", "src/d.rs"]);
    assert!(store.session_touches("s2").unwrap().is_empty(), "another session's window is its own");
}

#[test]
fn each_groups_gate_is_kept_and_a_group_with_none_reads_none() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    let mut kept = plan(1, &[("t1", "One")]);
    let mut gated = kept.groups[0].clone();
    gated.id = "g2".to_string();
    gated.gate = Some("checks_green".to_string());
    gated.tasks = vec![task("t2", "Two")];
    kept.groups.push(gated);
    store.keep_session_plan("s1", &kept).unwrap();
    drop(store);
    let read = open(&dir).session_plan("s1").unwrap().expect("a plan");
    assert_eq!(read.groups.iter().map(|one| one.gate.as_deref()).collect::<Vec<_>>(), [None, Some("checks_green")]);
    assert_eq!(read, kept);
}

#[test]
fn a_gate_check_run_reads_with_the_first_open_checks_green_group() {
    use crate::{KeptGate, KeptGateChecks};
    let dir = TempDir::new();
    let mut store = open(&dir);
    let mut kept = plan(1, &[("t1", "One")]);
    for id in ["g2", "g3"] {
        let mut gated = kept.groups[0].clone();
        gated.id = id.to_string();
        gated.gate = Some("checks_green".to_string());
        gated.tasks = vec![task(&format!("t-{id}"), "Two")];
        kept.groups.push(gated);
    }
    store.keep_session_plan("s1", &kept).unwrap();
    let run = KeptGateChecks {
        commit: "1b500c4".into(),
        state: "red".into(),
        failed: vec!["fleet tests::a".into()],
        already_red: Vec::new(),
        at: "2026-11-08T23:00:00.000Z".into(),
    };
    store.keep_session_gate_checks("s1", &run).unwrap();
    let on = |store: &crate::Store| store.session_plan("s1").unwrap().unwrap().groups.iter().map(|one| one.checks.clone()).collect::<Vec<_>>();
    assert_eq!(on(&store), [None, Some(run.clone()), None]);

    let closed = KeptGate {
        group_id: "g2".into(),
        gate: "checks_green".into(),
        version: 0,
        closed_at: "2026-11-08T23:30:00.000Z".into(),
        fact: "Checks passed at 2c611d5".into(),
        source: "checks:2c611d5".into(),
        commit: Some("2c611d5".into()),
        already_red: Vec::new(),
        skipped: false,
    };
    store.close_session_gate("s1", &closed).unwrap();
    assert_eq!(on(&store), [None, None, Some(run)], "the next open group of the kind reads the row until it is cleared");
    store.clear_session_gate_checks("s1").unwrap();
    assert_eq!(on(&store), [None, None, None]);
}

#[test]
fn an_offer_for_the_preview_is_counted_against_its_group() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    store.keep_session_plan("s1", &plan(1, &[("t1", "One")])).unwrap();
    assert!(store.add_session_plan_round("s1", "g1").unwrap());
    assert!(store.add_session_plan_round("s1", "g1").unwrap());
    assert!(!store.add_session_plan_round("s1", "g9").unwrap(), "no such group");
    assert!(!store.add_session_plan_round("s2", "g1").unwrap(), "no such job");
    assert_eq!(store.session_plan("s1").unwrap().unwrap().groups[0].rounds, 2);
}

#[test]
fn a_plan_kept_before_the_headline_reads_without_it() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    store.keep_session_plan("s1", &plan(1, &[("t1", "One")])).unwrap();
    store.conn.execute("UPDATE session_plan SET headline = NULL, you_see = NULL", []).unwrap();
    store.conn.execute("UPDATE session_plan_groups SET look = NULL, preview = 0, rounds = 0", []).unwrap();
    let read = store.session_plan("s1").unwrap().expect("a plan");
    assert_eq!((read.headline, read.you_see), (None, None));
    let group = &read.groups[0];
    assert_eq!((group.look.as_deref(), group.preview, group.rounds), (None, false, 0));
}

#[test]
fn a_groups_questions_and_decisions_survive_a_reopen_and_an_answer_is_kept_on_its_question() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    let mut kept = plan(1, &[("t1", "One")]);
    kept.next_question = 3;
    let question = |id: &str, text: &str| KeptPlanQuestion { id: id.into(), text: text.into(), proved_when: format!("{text} is shown"), answer: None };
    kept.groups[0].questions = vec![question("q2", "Does it keep?"), question("q1", "Does it read?")];
    kept.groups[0].decisions = vec!["Ids are Fleet's".into(), "No new tool".into()];
    store.keep_session_plan("s1", &kept).unwrap();
    let answer = KeptPlanAnswer {
        verdict: "yes".into(),
        evidence: vec!["abc123".into(), "https://example.test/7".into()],
        by: Some("s2".into()),
        at: "2026-12-01T09:00:00.000Z".into(),
    };
    assert!(store.answer_session_plan_question("s1", "q1", &answer).unwrap());
    assert!(!store.answer_session_plan_question("s1", "q9", &answer).unwrap(), "a question the plan does not hold");
    drop(store);
    kept.groups[0].questions[1].answer = Some(answer);
    assert_eq!(open(&dir).session_plan("s1").unwrap(), Some(kept));
}
