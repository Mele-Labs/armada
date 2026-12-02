//! A repository Fleet serves that no project holds is asked once ever, as Fleet's own row of To review: `Add to` each
//! of his projects, `New project` and `Keep it alone`. Whatever he picks, or a project taking it first, it is never asked
//! again, across a restart (`fleet::fleet_asks`).

use std::sync::Arc;

use api::{Projects, Sessions};
use ipc::{AnswerFleetAsk, EditProject, FleetAsk, FleetAskKind, ManifestId, NeedsYouAct, NewProject, ProjectMember, RunPlace};
use testkit::FakeTracker;

use fleet::test_support::tmp::TempDir;
#[allow(unused_imports)]
use fleet_support::projects::*;

fn started(home: &TempDir) -> Arc<Hosted> {
    Arc::new(a_fleet(home, &Arc::new(FakeTracker::empty())))
}

fn whole(manifest: &ManifestId) -> ProjectMember {
    ProjectMember { manifest_id: manifest.clone(), folder: None }
}

/// A project of his named `named` holding `members` whole, and its id.
async fn holding(fleet: &Hosted, named: &str, members: &[&ManifestId]) -> String {
    let new = NewProject { name: named.to_string(), members: Some(members.iter().map(|one| whole(one)).collect()), place: None, values: None };
    let projects = fleet.add_project(new).await.expect("added");
    projects.projects.iter().find(|one| one.name == named).expect("the project").id.clone()
}

async fn asked(fleet: &Hosted) -> Vec<FleetAsk> {
    fleet.list_to_review(None).await.expect("listed").fleet
}

fn labels(ask: &FleetAsk) -> Vec<&str> {
    match &ask.row.act {
        NeedsYouAct::Answer { options, other: false } => options.iter().map(|one| one.label.as_str()).collect(),
        other => panic!("a row with choices and no words: {other:?}"),
    }
}

/// The one ask standing, and the index of `label` among its choices.
async fn the_ask(fleet: &Hosted, label: &str) -> (FleetAsk, u32) {
    let listed = asked(fleet).await;
    assert_eq!(listed.len(), 1, "one ask stands: {listed:?}");
    let ask = listed.into_iter().next().unwrap();
    let at = labels(&ask).iter().position(|one| *one == label).unwrap_or_else(|| panic!("{label} is offered: {:?}", labels(&ask)));
    (ask, u32::try_from(at).unwrap())
}

async fn members_of(fleet: &Hosted, project: &str) -> Vec<String> {
    let projects = fleet.list_projects().await.expect("listed");
    let one = projects.projects.into_iter().find(|one| one.id == project).expect("the project");
    one.members.into_iter().map(|member| member.manifest_id.as_str().to_string()).collect()
}

#[tokio::test]
async fn a_repository_in_no_project_is_asked_once_with_his_projects_and_one_a_project_holds_is_not() {
    let home = TempDir::new();
    let fleet = started(&home);
    let first = manifest(&fleet);
    let second = a_second_repository(&fleet, &home);
    holding(&fleet, "Launch", &[&first]).await;

    fleet.lone_asks_kept().await;
    fleet.lone_asks_kept().await;

    let listed = asked(&fleet).await;
    assert_eq!(listed.len(), 1, "the lone one, once, and not the member: {listed:?}");
    let ask = &listed[0];
    assert_eq!((ask.kind, ask.manifest.as_str(), ask.row.text.as_str()), (FleetAskKind::RepositoryInNoProject, second.as_str(), "second is in no project"));
    assert_eq!(labels(ask), ["Add to Launch", "New project", "Keep it alone"]);
    assert_eq!(ask.why, "Add it to a project, make it one, or keep it alone.");
}

#[tokio::test]
async fn a_repository_asked_of_is_asked_once_across_a_restart_and_never_again_after_keep_it_alone() {
    let home = TempDir::new();
    let fleet = started(&home);
    fleet.lone_asks_kept().await;
    assert_eq!(asked(&fleet).await.len(), 1, "asked");
    drop(fleet);

    let fleet = started(&home);
    fleet.lone_asks_kept().await;
    let (ask, keep) = the_ask(&fleet, "Keep it alone").await;
    fleet.fleet_ask_answered(AnswerFleetAsk { id: ask.row.id.clone(), choice: keep }).await.expect("pressed");
    assert!(asked(&fleet).await.is_empty(), "his pick puts it away");
    fleet.lone_asks_kept().await;
    assert!(asked(&fleet).await.is_empty(), "and it is not asked again");
    drop(fleet);

    let fleet = started(&home);
    fleet.lone_asks_kept().await;
    assert!(asked(&fleet).await.is_empty(), "nor after a restart");
}

#[tokio::test]
async fn add_to_makes_the_repository_a_whole_member_of_that_project_and_it_is_not_asked_again_once_it_leaves() {
    let home = TempDir::new();
    let fleet = started(&home);
    let first = manifest(&fleet);
    let second = a_second_repository(&fleet, &home);
    let launch = holding(&fleet, "Launch", &[&first]).await;
    fleet.lone_asks_kept().await;

    let (ask, add) = the_ask(&fleet, "Add to Launch").await;
    fleet.fleet_ask_answered(AnswerFleetAsk { id: ask.row.id.clone(), choice: add }).await.expect("pressed");

    assert_eq!(members_of(&fleet, &launch).await, [first.as_str(), second.as_str()], "a whole member beside the first");
    assert!(asked(&fleet).await.is_empty(), "his pick puts it away");
    let edit = EditProject { members: Some(vec![whole(&first)]), ..Default::default() };
    fleet.edit_project(launch, edit).await.expect("taken out again");
    fleet.lone_asks_kept().await;
    assert!(asked(&fleet).await.is_empty(), "a repository asked of once is not asked again");
}

#[tokio::test]
async fn add_to_a_project_renamed_since_is_refused_with_why_and_the_ask_stands() {
    let home = TempDir::new();
    let fleet = started(&home);
    let first = manifest(&fleet);
    a_second_repository(&fleet, &home);
    let launch = holding(&fleet, "Launch", &[&first]).await;
    fleet.lone_asks_kept().await;
    let (ask, add) = the_ask(&fleet, "Add to Launch").await;
    fleet.edit_project(launch, edit_name("Ship")).await.expect("renamed");

    let refused = fleet.fleet_ask_answered(AnswerFleetAsk { id: ask.row.id.clone(), choice: add }).await.expect_err("refused");

    assert_eq!(refused.error().message, "Launch is not a project of yours now");
    assert_eq!(code_of(refused), (409, "fleet.fleet_ask_not_done".to_string()));
    assert_eq!(asked(&fleet).await.len(), 1, "the ask stands");
}

#[tokio::test]
async fn new_project_makes_one_named_after_the_repository_with_it_alone_kept_on_this_mac() {
    let home = TempDir::new();
    let fleet = started(&home);
    let first = manifest(&fleet);
    let named = std::path::Path::new(fleet.repositories().first().expect("served").root()).file_name().unwrap().to_string_lossy().to_string();
    fleet.lone_asks_kept().await;

    let (ask, new) = the_ask(&fleet, "New project").await;
    assert_eq!(labels(&ask), ["New project", "Keep it alone"], "with no project of his there is none to add to");
    fleet.fleet_ask_answered(AnswerFleetAsk { id: ask.row.id.clone(), choice: new }).await.expect("pressed");

    let projects = fleet.list_projects().await.expect("listed").projects;
    assert_eq!(projects.len(), 1, "one project made: {projects:?}");
    let made = &projects[0];
    assert_eq!(made.name, named);
    assert_eq!(members_of(&fleet, &made.id).await, [first.as_str()]);
    assert_eq!(made.place.place, RunPlace::ThisMac);
    assert!(asked(&fleet).await.is_empty(), "his pick puts it away");
}

#[tokio::test]
async fn an_ask_closes_unanswered_when_a_project_takes_the_repository_first_and_is_not_asked_again() {
    let home = TempDir::new();
    let fleet = started(&home);
    let first = manifest(&fleet);
    fleet.lone_asks_kept().await;
    assert_eq!(asked(&fleet).await.len(), 1, "asked");

    let launch = holding(&fleet, "Launch", &[&first]).await;
    fleet.lone_asks_kept().await;
    assert!(asked(&fleet).await.is_empty(), "closed, since a project holds it now");

    fleet.delete_project(launch).await.expect("deleted");
    fleet.lone_asks_kept().await;
    assert!(asked(&fleet).await.is_empty(), "and never asked again");
}
