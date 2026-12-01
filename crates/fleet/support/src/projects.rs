//! Projects through a real Fleet, its store and a scripted tracker: an issue row's state and title
//! are the tracker's and never kept, a task's state is its own, every write publishes the
//! projects whole, and each refusal is the status its neighbours use.

use std::sync::Arc;
use std::time::Duration;

use api::{Next, Projects, Refusal};
use ipc::{
    EditProject, Event, IssueState, LinkProjectIssue, LinkTaskPull, ManifestId, MoveProjectRow, NewProject, NewProjectIssue, NewProjectTask,
    ProjectRow, ProjectTask, ProjectTaskState, TickProjectTask,
};
use testkit::{FakeTracker, FakeTrackers, FakeWorkProduct};

use fleet::daemon::Fleet;
use fleet::repositories::{Located, SetUp};
use crate::daemon::fittings;
use fleet::test_support::tmp::TempDir;

pub type Hosted = Fleet;

pub fn manifest(fleet: &Hosted) -> ManifestId {
    let served = fleet.repositories().first().expect("a served repository");
    ManifestId::carried(served.manifest().id().as_str())
}

pub fn a_fleet(home: &TempDir, tracker: &Arc<FakeTracker>) -> Hosted {
    let mut fittings = fittings(home, FakeWorkProduct::changed(&[]));
    fittings.trackers = Arc::new(FakeTrackers::empty().tracker(Arc::clone(tracker)));
    Fleet::assembled(fittings)
}

pub fn name(name: &str) -> NewProject {
    NewProject { name: name.to_string(), members: None, place: None, values: None }
}

pub fn edit_name(name: &str) -> EditProject {
    EditProject { name: Some(name.to_string()), ..Default::default() }
}

pub fn task(title: &str) -> ProjectTask {
    ProjectTask { title: title.to_string(), notes: String::new() }
}

pub fn link(issue: &str) -> LinkProjectIssue {
    LinkProjectIssue { issue: issue.to_string() }
}

/// A task in `manifest`, in `project` or, with none, loose.
pub fn new_task(manifest: ManifestId, project: Option<String>, title: &str) -> NewProjectTask {
    NewProjectTask { manifest_id: manifest, project, title: title.to_string(), notes: String::new() }
}

/// An issue of `manifest`, a row of `project` or, with none, a loose one.
pub fn new_issue(manifest: ManifestId, project: Option<String>, issue: &str) -> NewProjectIssue {
    NewProjectIssue { manifest_id: manifest, project, issue: issue.to_string() }
}

/// One project, `Launch`, and its id.
pub async fn launched(fleet: &Hosted) -> String {
    let projects = fleet.add_project(name("Launch")).await.expect("added");
    projects.projects.last().expect("the project").id.clone()
}

pub fn row_ids(projects: &ipc::Projects) -> Vec<String> {
    projects.projects[0]
        .rows
        .iter()
        .map(|row| match row {
            ProjectRow::Task { id, .. } | ProjectRow::Issue { id, .. } => id.clone(),
        })
        .collect()
}

/// What each issue row of the first project says: reference, state, title.
pub fn issues_of(projects: &ipc::Projects) -> Vec<(String, Option<IssueState>, Option<String>)> {
    projects.projects[0]
        .rows
        .iter()
        .filter_map(|row| match row {
            ProjectRow::Issue { issue, state, title, .. } => Some((issue.clone(), *state, title.clone())),
            ProjectRow::Task { .. } => None,
        })
        .collect()
}

pub fn code_of(refusal: Refusal) -> (u16, String) {
    (refusal.status(), refusal.error().code.as_str().to_string())
}

/// Serves a second repository beside the first, and its id.
pub fn a_second_repository(fleet: &Hosted, home: &TempDir) -> ManifestId {
    let root = home.path().join("second").to_string_lossy().to_string();
    std::fs::create_dir_all(&root).expect("a folder");
    let text = "version: 1\nid: 01SECONDMANIFEST\n";
    let manifest = config::Manifest::parse(&std::path::Path::new(&root).join("armada.yml"), text).expect("a Manifest");
    fleet
        .repositories()
        .add(Located { root: root.clone(), records_root: root, set_up: Some(SetUp::of(manifest, Default::default())) })
        .expect("served");
    ManifestId::carried("01SECONDMANIFEST")
}

pub fn named_in(rows: &[ProjectRow], title: &str) -> Option<String> {
    rows.iter().find_map(|row| match row {
        ProjectRow::Task { title: one, manifest_id, .. } if one == title => Some(manifest_id.as_str().to_string()),
        _ => None,
    })
}

/// The repositories the store keeps for task `row`'s issue links and pull request links, in the order linked.
pub async fn link_repositories(fleet: &Hosted, row: &str) -> (Vec<String>, Vec<String>) {
    let kept = fleet.store().lock().await.projects().expect("read");
    let found = kept.projects.into_iter().flat_map(|one| one.rows).chain(kept.loose).find(|one| one.id == row).expect("the row");
    match found.item {
        store::KeptRowItem::Task { issues, pulls, .. } => {
            (issues.into_iter().map(|one| one.manifest_id).collect(), pulls.into_iter().map(|one| one.manifest_id).collect())
        }
        store::KeptRowItem::Issue { .. } => panic!("a task"),
    }
}

pub fn state_in(rows: &[ProjectRow], title: &str) -> Option<ProjectTaskState> {
    rows.iter().find_map(|row| match row {
        ProjectRow::Task { title: one, state, .. } if one == title => Some(*state),
        _ => None,
    })
}
