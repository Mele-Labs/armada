//! A project's hosted session as the tests drive it. **Nothing in Fleet starts one now** (`fleet::project_session`), so
//! a test starts it itself, in a project it makes.

use ipc::NewProject;

use crate::session_host::Rig;

/// A project named `name` holding no repository, and its session started. The project's id.
pub async fn project_started(rig: &Rig, name: &str) -> String {
    let added = api::Projects::add_project(rig.fleet.as_ref(), NewProject { name: name.into(), members: None, place: None, values: None }).await.expect("added");
    let project = added.projects.into_iter().find(|one| one.name == name).expect("the project").id;
    rig.fleet.project_session_started(&project).await.expect("started");
    project
}

/// How the owner takes things in, saved as his Settings save it.
pub async fn saved(rig: &Rig, name: &str, word: &str) {
    rig.fleet
        .save_preference_now(ipc::SavePreference { name: name.into(), value: false, text: Some(word.into()) })
        .await
        .unwrap_or_else(|why| panic!("{name} {word}: {why:?}"));
}

/// The one live session of a project, in a rig that started at most one.
pub async fn live(rig: &Rig) -> Option<String> {
    let all = rig.fleet.operator_sessions().await;
    assert!(all.len() <= 1, "one session at most: {all:?}");
    all.into_iter().next().map(|(_, id)| id)
}
