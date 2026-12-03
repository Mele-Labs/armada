//! A project's holds: a rule he gave its first mate that every Job of the project follows until he lifts it. **The first mate
//! sets and lifts one on its own project only**, and a hold reaches a Job by mechanism: its start note, every helper's brief,
//! and one word to each running Job when it is set or lifted. `docs/practices/rust.md`, *a rule reaches an agent by mechanism*.

use std::sync::Arc;

use api::{Admitting, Projects};
use ipc::door::Call;
use ipc::{HoldSetBy, SessionId, SetHold};

use fleet_support::rule_acting::notices_in;
use fleet_support::session_host::eventually;

use crate::project_gate::{call, job_in, two, Two};

const RULE: &str = "no local builds, CI only";
const HEADING: &str = "Holds on this project, set by the owner. Follow each until he lifts it:";

fn holds_path(project: &str) -> String {
    format!("/projects/project/{project}/holds")
}

fn set(project: &str) -> Call {
    call("set_hold", "POST", holds_path(project), Some(format!(r#"{{"rule":"{RULE}"}}"#)))
}

/// A Job of `project` with its process running.
async fn running_in(two: &Two, manifest: &ipc::ManifestId, project: &str, title: &str) -> String {
    let id = job_in(&two.rig, manifest, Some(project), title).await;
    two.rig.send(&SessionId::carried(&id), "go").await;
    eventually(|| async { two.rig.stand_in.process_of(&id).is_some() }).await;
    id
}

fn note_of(two: &Two, job: &str) -> String {
    two.rig.stand_in.starts().into_iter().rfind(|one| one.session == job).expect("started").note.expect("a note")
}

async fn set_by_first_mate(two: &Two, project: &str) -> ipc::ProjectHold {
    api::asked_by(Some(two.caller_a), Projects::set_hold(two.rig.fleet.as_ref(), project.to_string(), SetHold { rule: RULE.into() })).await.expect("set")
}

/// **Its own project's holds pass the gate and another's are held**, with nothing done.
#[tokio::test]
async fn the_first_mate_sets_lists_and_lifts_holds_on_its_own_project_only() {
    let two = two().await;
    let lift = |project: &str| call("lift_hold", "POST", format!("{}/h-1/lift", holds_path(project)), None);
    let list = |project: &str| call("list_holds", "GET", holds_path(project), None);

    for own in [set(&two.a), lift(&two.a), list(&two.a)] {
        assert_eq!(two.rig.fleet.call_held(two.caller_a, &own).await, None, "`{}` on its own project", own.operation);
    }
    for (other, words) in [(set(&two.b), "set a hold on Beta"), (lift(&two.b), "lift a hold on Beta"), (list(&two.b), "read the holds on Beta")] {
        let held = two.rig.fleet.call_held(two.caller_a, &other).await.expect("held");
        assert!(held.starts_with("fleet.operator_other_project"), "{held}");
        assert!(held.ends_with(words), "`{}` is held with what it asked: {held}", other.operation);
    }
    assert_eq!(two.rig.fleet.call_held(two.caller_b, &set(&two.b)).await, None, "Beta's own");
}

/// A hold is kept as the first mate's when it asked, as his when he did, and listed oldest first. **A blank rule is refused
/// with nothing kept**, and a hold lifts only from the project that keeps it.
#[tokio::test]
async fn a_hold_is_kept_listed_and_lifted_and_a_blank_rule_is_refused() {
    let two = two().await;
    let fleet = two.rig.fleet.as_ref();
    let mine = set_by_first_mate(&two, &two.a).await;
    assert_eq!((mine.rule.as_str(), mine.set_by), (RULE, HoldSetBy::FirstMate));
    let his = Projects::set_hold(fleet, two.a.clone(), SetHold { rule: "  nothing merges on Friday ".into() }).await.expect("set by him");
    assert_eq!((his.rule.as_str(), his.set_by), ("nothing merges on Friday", HoldSetBy::You), "trimmed, and his");

    let listed = Projects::list_holds(fleet, two.a.clone()).await.expect("listed");
    assert_eq!(listed.holds, vec![mine.clone(), his.clone()], "the oldest first");
    assert!(Projects::list_holds(fleet, two.b.clone()).await.expect("listed").holds.is_empty(), "Beta keeps none of Alpha's");

    let blank = Projects::set_hold(fleet, two.a.clone(), SetHold { rule: "   ".into() }).await.expect_err("a blank rule");
    assert!(format!("{blank:?}").contains("fleet.hold_refused"), "{blank:?}");
    let unknown = Projects::set_hold(fleet, "nobody".into(), SetHold { rule: RULE.into() }).await.expect_err("no such project");
    assert!(format!("{unknown:?}").contains("fleet.no_such_project"), "{unknown:?}");
    assert_eq!(Projects::list_holds(fleet, two.a.clone()).await.expect("listed").holds.len(), 2, "nothing more kept");

    let elsewhere = Projects::lift_hold(fleet, two.b.clone(), mine.id.clone()).await.expect_err("Beta keeps none");
    assert!(format!("{elsewhere:?}").contains("fleet.no_such_hold"), "{elsewhere:?}");
    let lifted = Projects::lift_hold(fleet, two.a.clone(), mine.id.clone()).await.expect("lifted");
    assert_eq!(lifted.holds, vec![his], "the one left");
    let again = Projects::lift_hold(fleet, two.a.clone(), mine.id).await.expect_err("lifted once");
    assert!(format!("{again:?}").contains("fleet.no_such_hold"), "{again:?}");
}

/// **A running Job of the project is told once when a hold is set and once when it is lifted**, and a Job of another
/// project, and the first mate itself, are not.
#[tokio::test]
async fn a_running_job_of_the_project_is_told_when_a_hold_is_set_or_lifted_once() {
    let two = two().await;
    let mine = running_in(&two, &two.rig.manifest, &two.a, "Alpha's Job").await;
    let theirs = running_in(&two, &two.second, &two.b, "Beta's Job").await;
    let taught = |job: String| {
        let rig = &two.rig;
        async move {
            let job = SessionId::carried(&job);
            notices_in(rig, &job).await.into_iter().filter(|(word, _)| word.as_deref() == Some("taught")).map(|(_, text)| text).collect::<Vec<_>>()
        }
    };
    assert!(!note_of(&two, &mine).contains(HEADING), "a hold none has set is not in its note");

    let hold = set_by_first_mate(&two, &two.a).await;
    Projects::hold_changed(Arc::clone(&two.rig.fleet), hold.project.clone(), hold.rule.clone(), true).await;
    let set_word = format!("He set a hold on this project: {RULE}. Follow it until he lifts it.");
    assert_eq!(taught(mine.clone()).await, [set_word.clone()], "once");
    assert!(taught(theirs.clone()).await.is_empty(), "a Job of Beta is not told");
    let sent = two.rig.stand_in.process_of(&mine).expect("running").sent.lock().unwrap().join("\n");
    assert!(sent.contains(&set_word), "it reached the process: {sent}");
    let first_mate = two.rig.stand_in.process_of(&two.for_a).expect("running").sent.lock().unwrap().join("\n");
    assert!(!first_mate.contains("He set a hold"), "the first mate set it and is not told: {first_mate}");

    Projects::lift_hold(two.rig.fleet.as_ref(), two.a.clone(), hold.id).await.expect("lifted");
    Projects::hold_changed(Arc::clone(&two.rig.fleet), hold.project, hold.rule, false).await;
    let lifted_word = format!("He lifted a hold on this project: {RULE}. It no longer holds.");
    assert_eq!(taught(mine).await, [set_word, lifted_word], "and once more for the lift");
    assert!(taught(theirs).await.is_empty(), "still none for Beta's");
}

/// **A hold is in the start note of a Job started after it, and in a helper's brief**, for that project's Jobs only, and a
/// lifted one is in neither.
#[tokio::test]
async fn a_hold_is_in_the_start_note_and_the_helpers_brief_of_the_projects_jobs_only() {
    let two = two().await;
    let hold = set_by_first_mate(&two, &two.a).await;

    let mine = running_in(&two, &two.rig.manifest, &two.a, "Alpha's Job").await;
    let theirs = running_in(&two, &two.second, &two.b, "Beta's Job").await;
    let told = note_of(&two, &mine);
    assert!(told.contains(&format!("{HEADING}\n- {RULE}")), "{told}");
    assert!(told.contains(&two.rig.fleet.ways_note()), "beside the owner's ways: {told}");
    assert!(!note_of(&two, &theirs).contains(HEADING), "Beta's Job has no hold");

    let brief = two.rig.fleet.logbook_for_subagent(&mine, "work in src").await;
    assert!(brief.contains(&format!("{HEADING}\n- {RULE}")), "{brief}");
    assert!(!two.rig.fleet.logbook_for_subagent(&theirs, "work in src").await.contains(HEADING), "nor its helper");

    Projects::lift_hold(two.rig.fleet.as_ref(), two.a.clone(), hold.id).await.expect("lifted");
    assert!(!two.rig.fleet.logbook_for_subagent(&mine, "work in src").await.contains(HEADING), "a lifted hold is not handed on");
    let after = running_in(&two, &two.rig.manifest, &two.a, "Alpha's next Job").await;
    assert!(!note_of(&two, &after).contains(HEADING), "nor started with");
}
