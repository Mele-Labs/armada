//! A project can find an ended Job's work after reopening the Store, using
//! the same link even after a repeated import or an automatic archive.

use super::{ProjectArtifactSource, Store};

#[test]
fn project_artifact_survives_reopen_backfill_and_archive() {
    let dir = crate::tests::TempDir::new();
    let path = dir.db();
    let source = ProjectArtifactSource {
        project: "project",
        job: "ended-job",
        key: "page:notes",
        kind: "page",
        title: "Field notes",
        revision: "1",
        at: 10,
        text: "heron by the river",
        payload: b"retained page",
    };
    let id = {
        let mut store = Store::open(&path).unwrap();
        let id = store.import_project_artifact(&source).unwrap();
        assert_eq!(store.import_project_artifact(&source).unwrap(), id);
        id
    };
    let store = Store::open(&path).unwrap();
    assert_eq!(store.search_project_artifacts("project", "heron river", Some("page"), &[]).unwrap().len(), 1);
    assert!(store.project_artifact("other", &id).unwrap().is_none());
    assert_eq!(store.archive_unreferenced_project_artifacts(11, 42).unwrap(), 1);
    assert!(store.search_project_artifacts("project", "heron", None, &[]).unwrap().is_empty());
    let kept = store.project_artifact("project", &id).unwrap().unwrap();
    assert_eq!(kept.entry.archived_at, Some(42));
    assert_eq!(kept.payload, b"retained page");
}

#[test]
fn project_artifact_tree_search_and_retention_keep_references() {
    let dir = crate::tests::TempDir::new();
    let mut store = Store::open(&dir.db()).unwrap();
    let base = ProjectArtifactSource {
        project: "project", job: "ended", key: "root", kind: "page", title: "Root",
        revision: "1", at: 10, text: "root", payload: b"root",
    };
    let root = store.import_project_artifact(&base).unwrap();
    let child = store.import_project_artifact(&ProjectArtifactSource {
        key: "child", title: "Child", text: "water heron", payload: b"child", ..base
    }).unwrap();
    assert!(store.place_project_artifact("project", &root, None, 0).unwrap());
    assert!(store.place_project_artifact("project", &child, Some(&root), 0).unwrap());
    assert!(!store.place_project_artifact("project", &root, Some(&child), 0).unwrap());
    assert_eq!(store.archive_unreferenced_project_artifacts(11, 20).unwrap(), 0);
    assert!(store.remove_project_artifact_placement("project", &root, 20).unwrap());
    assert!(store.project_artifact_tree("project").unwrap().is_empty());

    store.add_project_artifact_tag("project", &child, "feature:wetlands").unwrap();
    let tags = vec!["feature:wetlands".to_string(), "job:ended".to_string()];
    let found = store.search_project_artifacts("project", "heron water", Some("page"), &tags).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].id, child);
    assert!(store.search_project_artifacts("project", "heron", Some("draft"), &tags).unwrap().is_empty());
    assert_eq!(store.archive_unreferenced_project_artifacts(11, 25).unwrap(), 0);
    assert_eq!(store.archive_unreferenced_project_artifacts(21, 30).unwrap(), 1);
    assert!(store.project_artifact("project", &child).unwrap().unwrap().entry.archived_at.is_none());
}

#[test]
fn project_artifact_backup_keeps_current_payload_and_thinned_revision_markers() {
    let dir = crate::tests::TempDir::new();
    let mut store = Store::open(&dir.db()).unwrap();
    let source = ProjectArtifactSource {
        project: "project", job: "ended", key: "notes", kind: "page", title: "Notes",
        revision: "1", at: 10, text: "first", payload: b"first",
    };
    let id = store.import_project_artifact(&source).unwrap();
    store.save_project_artifact_revision("project", &id, "Notes", "second", b"second", 20).unwrap();
    assert_eq!(store.thin_project_artifact_revisions(30).unwrap(), 1);
    assert_eq!(store.import_project_artifact(&source).unwrap(), id);
    assert_eq!(store.thin_project_artifact_revisions(30).unwrap(), 0);
    let path = dir.db().with_file_name("backup.sqlite");
    store.backup_project_artifacts(&path).unwrap();
    let copy = rusqlite::Connection::open(path).unwrap();
    let rows: (i64, i64) = copy.query_row(
        "SELECT count(*), sum(thinned) FROM project_artifact_revisions", [], |row| Ok((row.get(0)?, row.get(1)?)),
    ).unwrap();
    assert_eq!(rows, (2, 1));
    let bytes: Vec<u8> = copy.query_row(
        "SELECT payload FROM project_artifact_revisions WHERE thinned = 0", [], |row| row.get(0),
    ).unwrap();
    assert_eq!(bytes, b"second");
}
