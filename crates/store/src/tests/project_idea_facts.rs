//! Fleet's moves on a fact: forward only, held by an undo of the same fact, held by a later move of his, and the lookups
//! that tell which ideas a fact is about.

use crate::tests::{open, TempDir};
use crate::{Edited, KeptIdeaLink, KeptMoveBy, KeptProjectRow, KeptRowItem, KeptStage, KeptTaskState, MoveUndone};

const AT: &str = "2026-12-04T10:00:00.000Z";
const LATER: &str = "2026-12-04T11:00:00.000Z";
const EARLIER: &str = "2026-12-04T09:00:00.000Z";
const QUIZ: &str = r#"{"kind":"quiz","session_id":"s1"}"#;
const PLAN: &str = r#"{"kind":"plan_approved","session_id":"s1"}"#;

fn task(id: &str, title: &str) -> KeptProjectRow {
    KeptProjectRow {
        id: id.to_string(),
        manifest_id: "m1".to_string(),
        item: KeptRowItem::Task {
            title: title.to_string(),
            notes: String::new(),
            state: KeptTaskState::Open,
            parent: None,
            issues: Vec::new(),
            pulls: Vec::new(),
            idea: Default::default(),
        },
    }
}

fn ids(of: &[&str]) -> Vec<String> {
    of.iter().map(|one| one.to_string()).collect()
}

fn setup(names: &[&str]) -> (TempDir, crate::Store) {
    let dir = TempDir::new();
    let mut store = open(&dir);
    store.add_project("p1", "Launch", AT).unwrap();
    for name in names {
        store.add_project_row("p1", &task(name, name)).unwrap();
    }
    (dir, store)
}

#[test]
fn a_fact_moves_an_idea_forward_and_keeps_the_move_with_the_fact() {
    let (_dir, mut store) = setup(&["a"]);
    let moved = store.move_ideas_on_fact(&ids(&["a", "nobody"]), KeptStage::Shaping, QUIZ, AT, Edited::Now(1)).unwrap();
    assert_eq!(moved, ids(&["a"]), "a row that is not there is passed over");
    assert_eq!(store.idea_stage("a").unwrap(), Some(KeptStage::Shaping));
    let record = store.idea_moves("a").unwrap();
    assert_eq!((record[0].from, record[0].to, record[0].detail.as_str()), (KeptStage::Idea, KeptStage::Shaping, QUIZ));

    let moved = store.move_ideas_on_fact(&ids(&["a"]), KeptStage::Building, r#"{"kind":"pull_opened","number":7,"manifest_id":"m1"}"#, AT, Edited::Now(2)).unwrap();
    assert_eq!(moved, ids(&["a"]));
    let state: String = store.conn.query_row("SELECT state FROM project_rows WHERE id = 'a'", [], |row| row.get(0)).unwrap();
    assert_eq!(state, "held", "the state follows the stage");
}

#[test]
fn a_fact_never_moves_an_idea_back_or_sideways() {
    let (_dir, mut store) = setup(&["a"]);
    store.move_idea("a", KeptStage::Planned, &KeptMoveBy::person(AT), Edited::Now(1)).unwrap();
    assert!(store.move_ideas_on_fact(&ids(&["a"]), KeptStage::Shaping, QUIZ, LATER, Edited::Now(2)).unwrap().is_empty(), "behind the stage it is at");
    assert!(store.move_ideas_on_fact(&ids(&["a"]), KeptStage::Planned, PLAN, LATER, Edited::Now(2)).unwrap().is_empty(), "at the stage it is at");
    assert_eq!(store.idea_stage("a").unwrap(), Some(KeptStage::Planned));
    assert_eq!(store.idea_moves("a").unwrap().len(), 1, "no move was kept");
}

#[test]
fn an_undone_fact_holds_the_idea_against_that_fact_and_a_later_fact_moves_it() {
    let (_dir, mut store) = setup(&["a"]);
    store.move_ideas_on_fact(&ids(&["a"]), KeptStage::Shaping, QUIZ, AT, Edited::Now(1)).unwrap();
    assert_eq!(store.undo_idea_move("a", "m1").unwrap(), MoveUndone::Done);
    assert_eq!(store.idea_stage("a").unwrap(), Some(KeptStage::Idea));

    assert!(store.move_ideas_on_fact(&ids(&["a"]), KeptStage::Shaping, QUIZ, LATER, Edited::Now(2)).unwrap().is_empty(), "the same fact is held");
    let moved = store.move_ideas_on_fact(&ids(&["a"]), KeptStage::Planned, PLAN, LATER, Edited::Now(3)).unwrap();
    assert_eq!(moved, ids(&["a"]), "a different fact moves it");
}

#[test]
fn a_fact_older_than_his_own_move_leaves_the_idea_where_he_put_it() {
    let (_dir, mut store) = setup(&["a"]);
    store.move_idea("a", KeptStage::Shaping, &KeptMoveBy::person(AT), Edited::Now(1)).unwrap();
    assert!(store.move_ideas_on_fact(&ids(&["a"]), KeptStage::Planned, PLAN, EARLIER, Edited::Replayed(1)).unwrap().is_empty());
    assert_eq!(store.move_ideas_on_fact(&ids(&["a"]), KeptStage::Planned, PLAN, LATER, Edited::Now(3)).unwrap(), ids(&["a"]));
}

#[test]
fn a_fact_that_finishes_an_idea_lets_go_of_the_job_holding_it() {
    let (_dir, mut store) = setup(&["a"]);
    store.hold_project_tasks("s1", &ids(&["a"]), &KeptMoveBy::fleet(r#"{"kind":"job_started","session_id":"s1"}"#.to_string(), AT)).unwrap();
    assert!(store.move_ideas_on_fact(&ids(&["a"]), KeptStage::Building, r#"{"kind":"pull_opened","number":1,"manifest_id":"m1"}"#, AT, Edited::Now(1)).unwrap().is_empty());
    assert_eq!(store.ideas_of_job("s1", "{}").unwrap(), ids(&["a"]), "still the Job's");
    store.move_ideas_on_fact(&ids(&["a"]), KeptStage::Done, r#"{"kind":"round_signed_off","round":"r1"}"#, AT, Edited::Now(2)).unwrap();
    assert!(store.ideas_of_job("s1", "{}").unwrap().is_empty(), "done is nobody's to hold");
}

#[test]
fn the_ideas_of_a_job_are_those_it_holds_and_those_linked_to_it() {
    let (_dir, mut store) = setup(&["held", "linked", "other"]);
    store.hold_project_tasks("s1", &ids(&["held"]), &KeptMoveBy::person(AT)).unwrap();
    let key = r#"{"kind":"job","session_id":"s1"}"#;
    store.link_idea("linked", &KeptIdeaLink { kind: "job".into(), key: key.into(), title: String::new() }).unwrap();
    assert_eq!(store.ideas_of_job("s1", key).unwrap(), ids(&["held", "linked"]));
}

#[test]
fn the_ideas_of_a_pull_are_those_linked_to_it_in_its_repository() {
    let (_dir, mut store) = setup(&["a", "b"]);
    store.link_task_pull("a", 42).unwrap();
    store.link_task_pull("b", 43).unwrap();
    assert_eq!(store.ideas_of_pull("m1", 42).unwrap(), ids(&["a"]));
    assert!(store.ideas_of_pull("m2", 42).unwrap().is_empty());
}

#[test]
fn the_ideas_that_link_cases_come_with_each_case_in_order() {
    let (_dir, mut store) = setup(&["a", "b", "c"]);
    let case = |key: &str| KeptIdeaLink { kind: "case".into(), key: key.into(), title: String::new() };
    store.link_idea("a", &case("k1")).unwrap();
    store.link_idea("b", &case("k3")).unwrap();
    store.link_idea("a", &case("k2")).unwrap();
    store.link_idea("c", &KeptIdeaLink { kind: "feature".into(), key: "f".into(), title: String::new() }).unwrap();
    assert_eq!(store.ideas_with_cases("p1").unwrap(), vec![("a".to_string(), ids(&["k1", "k2"])), ("b".to_string(), ids(&["k3"]))]);
    assert!(store.ideas_with_cases("p2").unwrap().is_empty(), "another project's ideas are not these");
}

#[test]
fn the_landed_ideas_come_with_who_finished_them_and_their_linked_pulls() {
    let (_dir, mut store) = setup(&["a", "b", "c"]);
    store.link_task_pull("a", 42).unwrap();
    store.hold_project_tasks("s1", &ids(&["b"]), &KeptMoveBy::person(AT)).unwrap();
    store.ask_held_project_tasks("s1", AT, &KeptMoveBy::person(AT)).unwrap();
    store.move_idea("a", KeptStage::Landed, &KeptMoveBy::person(AT), Edited::Now(1)).unwrap();
    store.move_idea("c", KeptStage::InYourBuild, &KeptMoveBy::person(AT), Edited::Now(1)).unwrap();
    let landed = store.landed_ideas().unwrap();
    assert_eq!(
        landed,
        vec![
            crate::KeptLanded { id: "a".into(), session: String::new(), pulls: vec![("m1".into(), 42)] },
            crate::KeptLanded { id: "b".into(), session: "s1".into(), pulls: Vec::new() },
        ],
        "one in the build already is not landed"
    );
}
