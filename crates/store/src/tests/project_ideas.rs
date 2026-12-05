//! A task as an idea: the stage a row reads at, the moves that change it and the undo of one, the proposal, the links, the pages
//! and their revisions, a sub project's release, and what goes with a row that is removed.

use crate::tests::{open, TempDir};
use crate::{
    Edited, KeptHolder, KeptIdeaLink, KeptMoveBy, KeptPageKind, KeptPageWrite, KeptProjectRow, KeptRowItem, KeptStage, KeptTaskState, MoveUndone,
    LOOSE_PROJECT,
};

const AT: &str = "2026-12-04T10:00:00.000Z";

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

fn idea_of(store: &crate::Store, id: &str) -> crate::KeptTaskIdea {
    let kept = store.projects().unwrap();
    let row = kept.projects.into_iter().flat_map(|one| one.rows).chain(kept.loose).find(|row| row.id == id).expect("the row");
    match row.item {
        KeptRowItem::Task { idea, .. } => idea,
        KeptRowItem::Issue { .. } => panic!("an issue"),
    }
}

fn fact(text: &str) -> KeptMoveBy {
    KeptMoveBy::fleet(format!(r#"{{"kind":"merged","number":{text},"manifest_id":"m1"}}"#), AT)
}

#[test]
fn a_row_kept_before_stages_reads_at_the_stage_its_state_says_and_a_stale_stage_heals() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    for id in ["open", "held", "asked", "done", "stale", "shaping"] {
        store.add_project_row(LOOSE_PROJECT, &task(id, id)).unwrap();
    }
    for (id, state, stage) in [("held", "held", ""), ("asked", "asked", ""), ("done", "done", ""), ("stale", "done", "planned"), ("shaping", "open", "shaping")] {
        store.conn.execute("UPDATE project_rows SET state = ?2, stage = ?3 WHERE id = ?1", [id, state, stage]).unwrap();
    }
    let at = |id: &str| idea_of(&store, id).stage;
    assert_eq!(
        ["open", "held", "asked", "done", "stale", "shaping"].map(at),
        [KeptStage::Idea, KeptStage::Building, KeptStage::Landed, KeptStage::Done, KeptStage::Done, KeptStage::Shaping],
        "the stage written is read where its state agrees, and the state's own where it does not"
    );
}

#[test]
fn a_move_is_kept_with_who_made_it_and_its_undo_puts_the_idea_back_and_stays_in_the_record() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    store.add_project_row(LOOSE_PROJECT, &task("a", "Write it")).unwrap();

    assert!(store.move_idea("a", KeptStage::Planned, &KeptMoveBy::person(AT), Edited::Now(1)).unwrap());
    assert!(store.move_idea("a", KeptStage::Building, &fact("7"), Edited::Now(2)).unwrap());
    assert!(!store.move_idea("nobody", KeptStage::Planned, &KeptMoveBy::person(AT), Edited::Now(3)).unwrap(), "no such row");
    let moves = store.idea_moves("a").unwrap();
    assert_eq!(moves.iter().map(|one| (one.id.as_str(), one.from, one.to)).collect::<Vec<_>>(), [("m1", KeptStage::Idea, KeptStage::Planned), ("m2", KeptStage::Planned, KeptStage::Building)]);
    assert_eq!(idea_of(&store, "a").stage, KeptStage::Building);
    assert_eq!(idea_of(&store, "a").last_move.map(|one| one.id), Some("m2".to_string()));

    assert_eq!(store.undo_idea_move("a", "m2").unwrap(), MoveUndone::Done);
    assert_eq!(idea_of(&store, "a").stage, KeptStage::Planned, "back at the move's from");
    assert!(store.idea_moves("a").unwrap()[1].undone, "an undone move stays in the record");
    assert_eq!(store.undo_idea_move("a", "m2").unwrap(), MoveUndone::Done, "undone twice changes nothing");
    assert_eq!(store.undo_idea_move("a", "m9").unwrap(), MoveUndone::NoSuchMove);
    assert_eq!(store.undo_idea_move("nobody", "m1").unwrap(), MoveUndone::NoSuchRow);
}

#[test]
fn a_fact_of_fleets_that_was_undone_moves_the_idea_no_more_and_a_later_fact_does() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    store.add_project_row(LOOSE_PROJECT, &task("a", "Write it")).unwrap();
    store.add_project_row(LOOSE_PROJECT, &task("b", "Write it too")).unwrap();
    for row in ["a", "b"] {
        store.conn.execute("INSERT INTO project_task_pulls (task_id, pull, position) VALUES (?1, 42, 0)", [row]).unwrap();
    }
    assert_eq!(store.ask_pulled_project_tasks("m1", 42, AT, &fact("42")).unwrap().len(), 2);
    assert_eq!(idea_of(&store, "a").stage, KeptStage::Landed);

    assert_eq!(store.undo_idea_move("a", "m1").unwrap(), MoveUndone::Done);
    assert!(store.fact_was_undone("a", &fact("42").detail).unwrap());
    assert!(!store.fact_was_undone("b", &fact("42").detail).unwrap(), "the other idea's move was not taken back");
    store.conn.execute("UPDATE project_task_pulls SET asked = 0", []).unwrap();
    store.ask_pulled_project_tasks("m1", 42, AT, &fact("42")).unwrap();
    assert_eq!(idea_of(&store, "a").stage, KeptStage::Idea, "the same fact does not move it again");

    store.ask_pulled_project_tasks("m1", 42, AT, &fact("43")).unwrap();
    store.conn.execute("UPDATE project_task_pulls SET asked = 0", []).unwrap();
    store.ask_pulled_project_tasks("m1", 42, AT, &fact("43")).unwrap();
    assert_eq!(idea_of(&store, "a").stage, KeptStage::Landed, "a later fact does");
}

#[test]
fn a_hold_and_its_letting_go_are_moves_and_the_job_gives_the_task_back_at_the_stage_it_was_at() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    store.add_project_row(LOOSE_PROJECT, &task("a", "Write it")).unwrap();
    store.move_idea("a", KeptStage::Planned, &KeptMoveBy::person(AT), Edited::Now(1)).unwrap();

    store.hold_project_tasks("s1", &["a".to_string()], &fact("1")).unwrap();
    assert_eq!(idea_of(&store, "a").stage, KeptStage::Building);
    store.free_held_project_tasks("s1", &fact("2")).unwrap();
    assert_eq!(idea_of(&store, "a").stage, KeptStage::Planned, "planned again, not idea");
    assert_eq!(store.idea_moves("a").unwrap().len(), 3);
}

#[test]
fn a_move_to_building_by_him_holds_no_job_and_a_move_out_of_it_lets_a_job_go() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    store.add_project_row(LOOSE_PROJECT, &task("a", "Write it")).unwrap();
    store.hold_project_tasks("s1", &["a".to_string()], &fact("1")).unwrap();
    store.move_idea("a", KeptStage::Shaping, &KeptMoveBy::person(AT), Edited::Now(1)).unwrap();
    assert_eq!(store.free_held_project_tasks("s1", &fact("2")).unwrap(), 0, "the Job holds nothing now");
    store.move_idea("a", KeptStage::Building, &KeptMoveBy::person(AT), Edited::Now(2)).unwrap();
    assert_eq!(idea_of(&store, "a").stage, KeptStage::Building);
    assert_eq!(store.free_held_project_tasks("s1", &fact("3")).unwrap(), 0, "and no Job holds it for moving it there");
}

#[test]
fn a_proposal_moves_nothing_and_goes_when_the_idea_arrives_at_it() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    store.add_project_row(LOOSE_PROJECT, &task("a", "Write it")).unwrap();
    assert!(store.propose_idea_stage("a", KeptStage::Planned, "s1", AT).unwrap());
    assert!(!store.propose_idea_stage("nobody", KeptStage::Planned, "s1", AT).unwrap());
    let idea = idea_of(&store, "a");
    assert_eq!((idea.stage, idea.proposed.map(|one| (one.stage, one.by.session))), (KeptStage::Idea, Some((KeptStage::Planned, "s1".to_string()))));
    store.move_idea("a", KeptStage::Planned, &KeptMoveBy::person(AT), Edited::Now(1)).unwrap();
    assert_eq!(idea_of(&store, "a").proposed, None);
    // His own move to another stage answers the proposal too.
    store.propose_idea_stage("a", KeptStage::Landed, "s1", AT).unwrap();
    store.move_idea("a", KeptStage::Shaping, &KeptMoveBy::person(AT), Edited::Now(2)).unwrap();
    assert_eq!(idea_of(&store, "a").proposed, None);
}

#[test]
fn links_keep_their_order_and_the_same_link_is_kept_once() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    store.add_project_row(LOOSE_PROJECT, &task("a", "Write it")).unwrap();
    let link = |kind: &str, key: &str, title: &str| KeptIdeaLink { kind: kind.into(), key: key.into(), title: title.into() };
    assert!(store.link_idea("a", &link("feature", r#"{"kind":"feature","slug":"x"}"#, "X")).unwrap());
    assert!(store.link_idea("a", &link("design", r#"{"kind":"design","entry":"d"}"#, "")).unwrap());
    store.link_idea("a", &link("feature", r#"{"kind":"feature","slug":"x"}"#, "Renamed")).unwrap();
    assert!(!store.link_idea("nobody", &link("feature", "{}", "")).unwrap());
    assert_eq!(idea_of(&store, "a").links.iter().map(|one| one.kind.as_str()).collect::<Vec<_>>(), ["feature", "design"]);
    assert!(store.unlink_idea("a", "feature", r#"{"kind":"feature","slug":"x"}"#).unwrap());
    assert_eq!(idea_of(&store, "a").links.len(), 1);
}

fn write(id: &str, kind: KeptPageKind, project: &str, title: Option<&str>, document: Option<&str>) -> KeptPageWrite {
    KeptPageWrite {
        id: id.to_string(),
        project: project.to_string(),
        kind,
        title: title.map(str::to_string),
        row: if kind == KeptPageKind::Idea { id.to_string() } else { String::new() },
        sub_project: String::new(),
        document: document.map(str::to_string),
        at: AT.to_string(),
    }
}

#[test]
fn a_page_counts_its_revisions_only_where_a_write_changes_it_and_an_ideas_page_follows_its_row() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    store.add_project("p1", "Launch", AT).unwrap();
    store.add_project("p2", "Later", AT).unwrap();
    store.add_project_row("p1", &task("a", "Write it")).unwrap();

    let first = store.put_project_page(&write("a", KeptPageKind::Idea, "", Some("Write it"), Some(r#"{"blocks":[]}"#)), Edited::Now(1)).unwrap();
    assert_eq!((first.revision, first.project.as_str(), first.row.as_str()), (1, "p1", "a"));
    assert!(idea_of(&store, "a").page, "the row says it has a page");
    let same = store.put_project_page(&write("a", KeptPageKind::Idea, "", Some("Write it"), Some(r#"{"blocks":[]}"#)), Edited::Now(2)).unwrap();
    assert_eq!(same.revision, 1, "a write that changes nothing keeps no revision");
    let changed = store.put_project_page(&write("a", KeptPageKind::Idea, "", None, Some(r#"{"blocks":[1]}"#)), Edited::Now(3)).unwrap();
    assert_eq!(changed.revision, 2);
    assert_eq!(store.project_page("a").unwrap().map(|one| one.document), Some(r#"{"blocks":[1]}"#.to_string()));
    let stale = store.put_project_page(&write("a", KeptPageKind::Idea, "", Some("Older title"), None), Edited::Replayed(0)).unwrap();
    assert_eq!(stale.title, "Write it", "a replayed title older than the one kept leaves it");

    store.put_project_page(&write("n1", KeptPageKind::Note, "p1", Some("Notes"), Some("{}")), Edited::Now(4)).unwrap();
    assert_eq!(store.project_pages("p1").unwrap().iter().map(|one| one.id.as_str()).collect::<Vec<_>>(), ["a", "n1"]);
    assert!(store.project_pages("p2").unwrap().is_empty());
    assert!(store.remove_project_page("n1").unwrap());
    assert!(!store.remove_project_page("n1").unwrap());
}

#[test]
fn removing_a_row_takes_its_moves_links_and_page_and_remembers_its_title() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    store.add_project("p1", "Launch", AT).unwrap();
    let mut added = task("a", "  Write   IT ");
    if let KeptRowItem::Task { idea, .. } = &mut added.item {
        idea.added_by = Some(KeptHolder { session: "s1".into(), title: None });
    }
    store.add_project_row("p1", &added).unwrap();
    store.move_idea("a", KeptStage::Planned, &KeptMoveBy::person(AT), Edited::Now(1)).unwrap();
    store.put_project_page(&write("a", KeptPageKind::Idea, "", Some("Write it"), Some("{}")), Edited::Now(2)).unwrap();
    assert!(!store.idea_was_removed("p1", "write it").unwrap());

    assert!(store.remove_project_row("a").unwrap());
    assert!(store.idea_moves("a").unwrap().is_empty());
    assert!(store.project_page("a").unwrap().is_none());
    assert!(store.idea_was_removed("p1", "WRITE it").unwrap(), "the title is matched without case or extra spaces");
    assert!(!store.idea_was_removed("p2", "write it").unwrap(), "another project may have it");
    store.add_project_row("p1", &task("b", "His own")).unwrap();
    assert!(store.remove_project_row("b").unwrap());
    assert!(store.idea_was_removed("p1", "his own").unwrap(), "a title he wrote himself is remembered too");
}

#[test]
fn a_sub_projects_release_is_kept_and_cleared() {
    let dir = TempDir::new();
    let mut store = open(&dir);
    assert!(!store.set_sub_project_release("nobody", Some("2026-12-24")).unwrap());
    let sub = crate::KeptSubProject {
        id: "s".into(),
        project: "p1".into(),
        name: "Sub".into(),
        goal: "Goal".into(),
        jobs: Vec::new(),
        features: Vec::new(),
        orchestrator: None,
        started_at: AT.into(),
        not_yet_at: None,
        ended_at: None,
        release: None,
    };
    store.put_sub_project(&sub).unwrap();
    assert!(store.set_sub_project_release("s", Some("2026-12-24")).unwrap());
    assert_eq!(store.sub_project("s").unwrap().and_then(|one| one.release), Some("2026-12-24".to_string()));
    assert!(store.set_sub_project_release("s", None).unwrap());
    assert_eq!(store.sub_project("s").unwrap().and_then(|one| one.release), None);
}
