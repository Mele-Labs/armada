//! A project's hosted session, kept for the first mate: **no project wants one, so a tick starts none and ends one an
//! earlier Fleet left running.** Started, it runs in a folder of its own with no repository, and a hand on keeps its
//! successor the project's session. `fleet::project_session`.

use fleet_support::project_session::{live, project_started, saved};
use fleet_support::session_host::{eventually, rig_placing};

#[tokio::test]
async fn a_tick_starts_no_session_and_ends_one_left_running() {
    let rig = rig_placing(None);
    rig.fleet.project_sessions_kept().await;
    assert!(live(&rig).await.is_none(), "no project wants one");

    project_started(&rig, "Home").await;
    let id = live(&rig).await.expect("started");
    rig.fleet.project_sessions_kept().await;
    assert!(live(&rig).await.is_none(), "a session no project wants is ended: {id}");
}

#[tokio::test]
async fn a_started_session_runs_in_a_folder_of_its_own_with_no_repository() {
    let rig = rig_placing(None);
    let project = project_started(&rig, "Home").await;
    let id = live(&rig).await.expect("started");

    let kept = rig.fleet.store().lock().await.session(&id).expect("read").expect("a row");
    assert!(kept.manifest_id.is_none(), "no repository: {kept:?}");
    let hosting = rig.fleet.store().lock().await.hosting(&id).expect("read").expect("hosted");
    assert!(hosting.operator && hosting.lease_slot.is_none() && hosting.manifest_id.is_empty(), "{hosting:?}");
    assert_eq!(hosting.project.as_deref(), Some(project.as_str()));
    assert!(kept.cwd.ends_with(&format!("session/{project}")), "a folder of its own under the project's id: {}", kept.cwd);
    assert_eq!(rig.fleet.operator_project_of(&id).await.as_deref(), Some(project.as_str()));

    let record = api::Sessions::list_sessions(rig.fleet.as_ref(), None, None, None).await.expect("listed").sessions.into_iter().find(|one| one.id.as_str() == id).expect("on the ledger");
    assert!(record.operator, "the record says so");
}

/// **A project's session is not a Job**, so its start note carries how the owner takes things in, from his Settings, and
/// neither the Jobs' Logbook nor a Job's own acts, `all_done` and `waiting_for`.
#[tokio::test]
async fn its_start_note_carries_how_he_takes_things_in_and_no_jobs_acts() {
    let rig = rig_placing(None);
    saved(&rig, "take_in", "look").await;
    saved(&rig, "answer_with", "buttons").await;
    project_started(&rig, "Home").await;
    let id = live(&rig).await.expect("started");
    eventually(|| async { rig.stand_in.starts().iter().any(|one| one.session == id) }).await;

    let start = rig.stand_in.starts().into_iter().find(|one| one.session == id).expect("its process");
    let told = start.note.unwrap_or_default();
    assert!(told.contains("lead every answer and result with a picture through show_sketch"), "{told}");
    assert!(told.contains("ask every question with two to four options, your pick first, a cost on each"), "{told}");
    for word in ["all_done", "waiting_for", "AskUserQuestion", "How the owner works with Jobs", "The Logbook"] {
        assert!(!told.contains(word), "{word}: {told}");
    }
}

/// A change to how he takes things in reaches the running session, in its own words, as it reaches a Job.
#[tokio::test]
async fn a_saved_change_to_how_he_takes_things_in_is_told_to_the_running_session() {
    let rig = rig_placing(None);
    project_started(&rig, "Home").await;
    let id = live(&rig).await.expect("started");
    eventually(|| async { rig.stand_in.process_of(&id).is_some() }).await;

    let before = api::Settings::get_preferences(rig.fleet.as_ref()).await.expect("read");
    saved(&rig, "answer_with", "talk").await;
    let now = api::Settings::get_preferences(rig.fleet.as_ref()).await.expect("read");
    api::Settings::preferences_saved(std::sync::Arc::clone(&rig.fleet), before, now).await;

    let sent = rig.stand_in.process_of(&id).expect("running").sent.lock().unwrap().join("\n");
    assert!(sent.contains("he answers by voice"), "{sent}");
    assert!(!sent.contains("How the owner works with Jobs"), "a Job's note is not the session's: {sent}");
}

#[tokio::test]
async fn a_hand_on_keeps_the_successor_the_projects_session() {
    let rig = rig_placing(None);
    project_started(&rig, "Home").await;
    let old = live(&rig).await.expect("started");
    eventually(|| async { rig.stand_in.starts().iter().any(|one| one.session == old) }).await;

    rig.fleet.handed_on(&old, None).await;
    eventually(|| async { live(&rig).await.is_some_and(|now| now != old) }).await;
    let new = live(&rig).await.expect("a successor");
    let hosting = rig.fleet.store().lock().await.hosting(&new).expect("read").expect("hosted");
    assert!(hosting.operator && hosting.manifest_id.is_empty(), "{hosting:?}");
    assert_eq!(rig.fleet.job_now(&old).await, new, "the hand is one Job to him");
}

#[tokio::test]
async fn an_act_only_a_projects_session_may_make_is_refused_to_any_other_caller() {
    let rig = rig_placing(None);
    let refused = rig.fleet.operator_called(None).expect_err("no session placed");
    assert!(format!("{refused:?}").contains("fleet.not_the_operator"), "{refused:?}");
}
