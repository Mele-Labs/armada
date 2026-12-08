//! **Only the first mate, or his Promote, makes a lead** (the owner, 3 Dec 2026): `start_lead` makes a goal a sub project
//! of the first mate's own project with no Jobs yet and starts its lead, which is told it is one. A goal in another project,
//! or a repository the project does not hold, is held at the door. `fleet::feature_library::sub_projects`.

use std::sync::Arc;

use api::{Admitting, Projects};
use ipc::{ManifestId, SessionId, SessionRow, StartLead};

use crate::project_gate::{call, two};

fn goal(words: &str) -> StartLead {
    StartLead { goal: words.to_string(), name: None, manifest_id: None }
}

#[tokio::test]
async fn the_first_mate_makes_a_goal_a_lead_with_no_jobs_in_the_projects_repository() {
    let two = two().await;
    let kept = Arc::clone(&two.rig.fleet).start_lead(two.a.clone(), goal("  Checkout in one step ")).await.expect("started");

    assert_eq!((kept.goal.as_str(), kept.name.as_str(), kept.project.as_str()), ("Checkout in one step", "Checkout in one step", two.a.as_str()));
    assert!(kept.jobs.is_empty() && kept.features.is_empty(), "a lead starts with no Jobs: {kept:?}");
    let lead = kept.orchestrator.clone().expect("a lead");
    let store = two.rig.fleet.store().lock().await;
    assert_eq!(store.sub_project_orchestrated_by(lead.as_str()).unwrap().map(|one| one.id), Some(kept.id.clone()), "kept with its lead");
    let hosting = store.hosting(lead.as_str()).unwrap().expect("hosted");
    assert_eq!((hosting.manifest_id.as_str(), hosting.project.as_deref()), (two.rig.manifest.as_str(), Some(two.a.as_str())));
    drop(store);

    let rows = two.rig.rows(&SessionId::carried(lead.as_str())).await;
    let brief = rows.iter().find_map(|row| match row {
        SessionRow::Message { text, .. } if text.contains("Checkout in one step") => Some(text.clone()),
        _ => None,
    });
    let brief = brief.expect("the lead is sent its brief");
    assert!(brief.contains("None yet") && brief.contains("lead") && brief.contains("no slot"), "{brief}");
}

#[tokio::test]
async fn a_lead_needs_a_goal_and_a_repository_its_project_holds() {
    let two = two().await;
    let blank = Arc::clone(&two.rig.fleet).start_lead(two.a.clone(), goal("  ")).await.expect_err("refused");
    assert!(format!("{blank:?}").contains("fleet.sub_project_no_goal"), "{blank:?}");

    let elsewhere = StartLead { manifest_id: Some(ManifestId::carried(two.second.as_str())), ..goal("Checkout in one step") };
    let refused = Arc::clone(&two.rig.fleet).start_lead(two.a.clone(), elsewhere).await.expect_err("refused");
    assert!(format!("{refused:?}").contains("fleet.sub_project_no_repository"), "{refused:?}");
    assert!(two.rig.fleet.store().lock().await.sub_projects(None, false).unwrap().is_empty(), "nothing kept on a refusal");
}

#[tokio::test]
async fn the_first_mate_makes_leads_in_its_own_project_and_repositories_only() {
    let two = two().await;
    let lead = |project: &str, body: &str| call("start_lead", "POST", format!("/projects/project/{project}/first_mate/leads"), Some(body.to_string()));
    let plain = r#"{"goal":"Checkout in one step"}"#;

    assert_eq!(two.rig.fleet.call_held(two.caller_a, &lead(&two.a, plain)).await, None, "its own project");
    let held = two.rig.fleet.call_held(two.caller_a, &lead(&two.b, plain)).await.expect("held");
    assert!(held.starts_with("fleet.operator_other_project"), "{held}");
    assert!(held.ends_with("make a lead in Beta: Checkout in one step"), "{held}");

    let theirs = format!(r#"{{"goal":"Checkout in one step","manifest_id":"{}"}}"#, two.second.as_str());
    let held = two.rig.fleet.call_held(two.caller_a, &lead(&two.a, &theirs)).await.expect("held");
    assert!(held.starts_with("fleet.operator_other_project"), "a repository of another project: {held}");
}
