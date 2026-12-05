//! The acts a person makes on an idea and on a project's pages, through a real Fleet and its store: a move is kept with who
//! made it and an undo puts the idea back, a link comes and goes by its key, a note takes a document on the revision it was
//! made on, and each refusal is the status its neighbours use. `docs/practices/protocol/projects.md`, *Ideas*.

use std::sync::Arc;

use api::Projects;
use ipc::{IdeaLink, IdeaStage, LinkIdea, MoveBy, MoveIdea, NewProjectNote, ProjectRow, UndoIdeaMove, WriteProjectPage};
use testkit::FakeTracker;

use fleet::test_support::tmp::TempDir;
use fleet_support::projects::*;

fn stage_of(projects: &ipc::Projects, row: &str) -> IdeaStage {
    for found in projects.projects.iter().flat_map(|project| project.rows.iter()).chain(projects.loose.iter()) {
        if let ProjectRow::Task { id, stage, .. } = found {
            if id == row {
                return *stage;
            }
        }
    }
    panic!("no task {row}");
}

fn page_write(fields: &str) -> WriteProjectPage {
    ipc::decode("a page to write", fields.as_bytes()).expect("a body that reads")
}

#[tokio::test]
async fn an_idea_moves_is_undone_and_links_through_fleet_and_each_refusal_is_its_status() {
    let home = TempDir::new();
    let fleet = a_fleet(&home, &Arc::new(FakeTracker::empty()));
    let project = launched(&fleet).await;
    let added = fleet.add_project_task(new_task(manifest(&fleet), Some(project), "Shape the page")).await.expect("added");
    let row = row_ids(&added)[0].clone();

    let moved = fleet.move_idea(row.clone(), MoveIdea { stage: IdeaStage::Shaping }).await.expect("moved");
    assert_eq!(stage_of(&moved, &row), IdeaStage::Shaping);
    let record = fleet.get_idea_moves(row.clone()).await.expect("read").moves;
    assert_eq!((record.len(), record[0].from, record[0].to, record[0].by.clone()), (1, IdeaStage::Idea, IdeaStage::Shaping, MoveBy::Person));

    let nothing = fleet.confirm_idea_proposal(row.clone()).await.expect_err("nothing proposed");
    assert_eq!(code_of(nothing), (422, "fleet.idea_nothing_proposed".to_string()));

    let undone = fleet.undo_idea_move(row.clone(), UndoIdeaMove { move_id: record[0].id.clone() }).await.expect("undone");
    assert_eq!(stage_of(&undone, &row), IdeaStage::Idea, "the idea is where it was");
    assert!(fleet.get_idea_moves(row.clone()).await.expect("read").moves[0].undone, "and the move stays in the record, undone");
    let missing = fleet.undo_idea_move(row.clone(), UndoIdeaMove { move_id: "nope".to_string() }).await.expect_err("no such move");
    assert_eq!(code_of(missing), (404, "fleet.no_such_idea_move".to_string()));

    let link = LinkIdea { link: IdeaLink::Feature { slug: "projects".to_string(), title: Some("Projects".to_string()) } };
    fleet.link_idea(row.clone(), link.clone()).await.expect("linked");
    let again = fleet.link_idea(row.clone(), link.clone()).await.expect("linked twice");
    let kept = again.projects[0].rows.iter().find_map(|found| match found {
        ProjectRow::Task { links, .. } => Some(links.clone()),
        ProjectRow::Issue { .. } => None,
    });
    assert_eq!(kept.expect("a task").len(), 1, "the same link is kept once");
    let bare = LinkIdea { link: IdeaLink::Feature { slug: "projects".to_string(), title: None } };
    let gone = fleet.unlink_idea(row.clone(), bare).await.expect("unlinked");
    assert!(gone.projects[0].rows.iter().all(|found| !matches!(found, ProjectRow::Task { links, .. } if !links.is_empty())));

    let none = fleet.move_idea("no-such-row".to_string(), MoveIdea { stage: IdeaStage::Done }).await.expect_err("no row");
    assert_eq!(none.status(), 404);
}

#[tokio::test]
async fn a_note_takes_a_document_on_its_revision_and_a_save_on_an_old_one_is_refused() {
    let home = TempDir::new();
    let fleet = a_fleet(&home, &Arc::new(FakeTracker::empty()));
    let project = launched(&fleet).await;

    let note = fleet.add_project_note(NewProjectNote { project: project.clone(), title: "Ordering".to_string() }).await.expect("added");
    let opened = note.revision;

    let first = page_write(r#"{"document":{"title":"Ordering","kind":"notes","blocks":[{"id":"a","type":"prose","text":"First."}]},"base":1}"#);
    let written = fleet.write_project_page(None, project.clone(), note.id.clone(), first).await.expect("written");
    assert_eq!(written.revision, opened + 1);
    let read = fleet.get_project_page(project.clone(), note.id.clone()).await.expect("read");
    assert_eq!(read.page.revision, opened + 1);

    let old = page_write(r#"{"document":{"title":"Ordering","kind":"notes","blocks":[{"id":"a","type":"prose","text":"Second."}]},"base":1}"#);
    let stale = fleet.write_project_page(None, project.clone(), note.id.clone(), old).await.expect_err("moved on");
    assert_eq!(code_of(stale), (409, "fleet.page_moved_on".to_string()));

    let listed = fleet.list_projects().await.expect("listed");
    assert_eq!(listed.projects[0].pages.iter().map(|page| page.id.clone()).collect::<Vec<_>>(), [note.id.clone()]);
    let removed = fleet.remove_project_page(project, note.id).await.expect("removed");
    assert!(removed.projects[0].pages.is_empty());
}
