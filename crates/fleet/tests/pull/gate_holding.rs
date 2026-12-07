//! The claim, written before the code: **a gate closing is told to the agent once, and `all_done` is taken
//! while a gate is open, each open gate a row of the done card** (owner, 1 Dec 2026). A call held before the
//! card asked him is still finished by the last close, and its gate only the person can close reaches Needs
//! you while nothing in the Job runs. `docs/concepts/session/the-plan.md`, *Gates*.

use std::sync::Arc;

use api::{HostedSessions, Sessions};
use ipc::{
    AllDone, AnswerWaiting, AttachmentNamed, AttachmentReport, OpenFactKind, PlanGate, PlanGroupInput, SessionFact, SessionId,
    SessionRecord, SessionReport, WaitingItem, WaitingSource,
};

use fleet_support::session_host::{eventually, rig_placing, Rig};
use fleet_support::session_plan::{group, plan, read, recorded, running, task, tasks, told};
use ipc::ReportedTaskStatus::{Completed, InProgress};
use fleet::gate_checks::Ended;

const SHA: &str = "1b500c4e9a7d3f20c8b1a64d5e7f0392a1c4b8de";

fn gated(title: &str, gate: PlanGate) -> PlanGroupInput {
    PlanGroupInput { gate, ..group(None, title, "rust-engineer", &["crates/fleet"], &[(None, &format!("Do {title}"))]) }
}

async fn report(rig: &Rig, id: &SessionId, fact: SessionFact) {
    let harness = read(rig, id).await.harness;
    rig.fleet.report_session(SessionReport { harness, session_id: id.clone(), fact }).await.expect("reported");
}

async fn pull(rig: &Rig, id: &SessionId, number: &str, state: &str) {
    let detail = [("state".to_string(), state.to_string())].into_iter().collect();
    report(rig, id, SessionFact::Attached { attachment: AttachmentReport { kind: "pr".into(), target: number.into(), detail } }).await;
}

async fn subagent(rig: &Rig, id: &SessionId, working: bool) {
    let named = AttachmentNamed { kind: "subagent".into(), target: "x1".into() };
    let fact = match working {
        true => SessionFact::Attached { attachment: AttachmentReport { kind: "subagent".into(), target: "x1".into(), detail: Default::default() } },
        false => SessionFact::Settled { attachment: named, state: ipc::AttachmentState::Spent },
    };
    report(rig, id, fact).await;
}

async fn done(rig: &Rig, id: &SessionId) -> SessionRecord {
    rig.fleet.all_done(None, AllDone { session_id: Some(id.clone()), summary: Some("It shipped.".into()), sign_off: None }).await.expect("taken")
}

/// A call held at a gate before the done card asked him, as a Fleet of then kept it.
async fn held(rig: &Rig, id: &SessionId) -> SessionRecord {
    rig.fleet.store().lock().await.keep_session_gate_hold(id.as_str(), "2026-11-30T10:00:00.000Z", Some("It shipped.")).expect("kept");
    read(rig, id).await
}

/// The gate rows of the claim, each as `title: what it waits on`.
async fn gate_rows(rig: &Rig, id: &SessionId) -> Vec<String> {
    let claim = fleet_support::done_claims::claim(&rig.fleet, id).await.expect("a claim");
    fleet_support::done_claims::rows(&claim, OpenFactKind::Gate)
}

fn gate_item(record: &SessionRecord) -> Option<&WaitingItem> {
    record.waiting_for.iter().find(|one| one.source == WaitingSource::Gate)
}

async fn pressed(rig: &Rig, id: &SessionId, item: &str, choice: u32) -> SessionRecord {
    let said = AnswerWaiting { session_id: id.clone(), item_id: item.into(), choice: Some(choice), text: None, mode: None, fixed: None, extras: Default::default() };
    Arc::clone(&rig.fleet).answer_waiting(said).await.expect("answered")
}

async fn with_gates(rig: &Rig, gates: &[(&str, PlanGate)]) -> SessionId {
    let id = running(rig).await;
    // The turn's start is heard on a task of its own, and a turn begun clears a call held: let it land.
    eventually(|| async { rig.fleet.hosts().of(id.as_str()).state().resolved_model.is_some() }).await;
    recorded(rig, plan(&id, gates.iter().map(|(title, gate)| gated(title, *gate)).collect())).await;
    id
}

#[tokio::test]
async fn a_gate_closing_tells_the_agent_once() {
    let rig = rig_placing(None);
    let id = with_gates(&rig, &[("Deliver", PlanGate::Merged)]).await;
    pull(&rig, &id, "3360", "merged").await;
    assert_eq!(rig.fleet.gates_kept(id.as_str()).await.len(), 1);
    eventually(|| async { told(&rig, "Pull request #3360 merged.") == 1 }).await;

    assert!(rig.fleet.gates_kept(id.as_str()).await.is_empty());
    pull(&rig, &id, "3360", "merged").await;
    rig.fleet.gates_kept(id.as_str()).await;
    assert_eq!(told(&rig, "Gate closed on"), 1, "a row written once is told once");
}

#[tokio::test]
async fn red_checks_tell_the_agent_what_failed_and_what_was_red_on_main() {
    let rig = rig_placing(None);
    let id = with_gates(&rig, &[("Build it", PlanGate::ChecksGreen)]).await;
    let names = |of: &[&str]| of.iter().map(|name| name.to_string()).collect::<Vec<_>>();
    let ended = Ended::Failed { failed: names(&["tests::a", "tests::b", "tests::c"]), red_at_base: names(&["tests::a"]) };
    rig.fleet.gate_checked(id.as_str(), SHA, &["crates/fleet/src/one.rs".to_string()], ended).await;
    eventually(|| async { told(&rig, "Checks failed at 1b500c4: tests::b, tests::c. Already red on main: tests::a.") == 1 }).await;
}

#[tokio::test]
async fn all_done_is_taken_while_a_gate_is_open_and_each_open_gate_is_a_row_of_the_claim() {
    let rig = rig_placing(None);
    let id = with_gates(&rig, &[("Find the cause", PlanGate::DocumentApproved), ("Deliver", PlanGate::Merged)]).await;
    let record = done(&rig, &id).await;
    assert!(record.done_since.is_some(), "the claim is taken");
    assert!(record.plan.expect("a plan").held.is_none(), "and nothing is held");
    assert_eq!(
        gate_rows(&rig, &id).await,
        ["Find the cause: waits on your approval of a page", "Deliver: waits on a merge, and no pull request for it is open"]
    );
    assert!(gate_item(&read(&rig, &id).await).is_none(), "the gate is a row of the done card, not a card of its own");

    pull(&rig, &id, "3360", "merged").await;
    rig.fleet.gates_kept(id.as_str()).await;
    assert_eq!(gate_rows(&rig, &id).await, ["Find the cause: waits on your approval of a page"], "a closed gate is no row");
}

#[tokio::test]
async fn a_hold_kept_before_the_card_is_finished_by_the_last_close() {
    let rig = rig_placing(None);
    let id = with_gates(&rig, &[("Find the cause", PlanGate::DocumentApproved), ("Deliver", PlanGate::Merged)]).await;
    let on = held(&rig, &id).await.plan.and_then(|plan| plan.held).expect("held");
    assert_eq!(on.group, "g1", "the first group whose gate is open");

    // The last gate closing is not the first: one still open holds it.
    pull(&rig, &id, "3360", "merged").await;
    rig.fleet.gates_kept(id.as_str()).await;
    let after = read(&rig, &id).await;
    assert!(after.done_since.is_none());
    assert_eq!(after.plan.as_ref().and_then(|plan| plan.held.clone()).map(|held| held.group), Some("g1".into()));

    // Skip the first through Needs you, which closes the last.
    let item = gate_item(&after).expect("the person can close a page's approval").id.clone();
    let record = pressed(&rig, &id, &item, 1).await;
    assert!(record.done_since.is_some(), "Fleet finished the Job");
    assert_eq!(record.done_summary.as_deref(), Some("It shipped."), "with the summary the agent gave");
    assert!(record.plan.expect("a plan").held.is_none());
}

/// A call held then is taken by the agent's next `all_done`, as a claim the card asks about.
#[tokio::test]
async fn all_done_takes_a_call_held_before_the_card() {
    let rig = rig_placing(None);
    let id = with_gates(&rig, &[("Draw it", PlanGate::SketchApproved)]).await;
    held(&rig, &id).await;
    let record = done(&rig, &id).await;
    assert!(record.done_since.is_some());
    assert!(record.plan.expect("a plan").held.is_none());
    assert!(gate_item(&read(&rig, &id).await).is_none());
    assert_eq!(gate_rows(&rig, &id).await, ["Draw it: waits on your approval of a sketch"]);
}

#[tokio::test]
async fn a_call_held_stops_standing_when_he_writes() {
    let rig = rig_placing(None);
    let id = with_gates(&rig, &[("Deliver", PlanGate::Merged)]).await;
    pull(&rig, &id, "3360", "open").await;
    held(&rig, &id).await;
    rig.send(&id, "one more thing").await;
    assert!(read(&rig, &id).await.plan.expect("a plan").held.is_none());
}

#[tokio::test]
async fn the_item_waits_for_nothing_to_run_and_goes_with_the_close() {
    let rig = rig_placing(None);
    let id = with_gates(&rig, &[("Deliver", PlanGate::Merged)]).await;
    subagent(&rig, &id, true).await;
    pull(&rig, &id, "3360", "open").await;
    held(&rig, &id).await;
    assert!(gate_item(&read(&rig, &id).await).is_none(), "a subagent runs, and a pull request is open");

    subagent(&rig, &id, false).await;
    assert!(gate_item(&read(&rig, &id).await).is_none(), "nothing runs, but an open pull request is on the way to merging");

    pull(&rig, &id, "3360", "merged").await;
    rig.fleet.gates_kept(id.as_str()).await;
    let record = read(&rig, &id).await;
    assert!(gate_item(&record).is_none(), "gone after the close");
    assert!(record.done_since.is_some());
}

#[tokio::test]
async fn a_gate_only_he_can_close_is_asked_when_nothing_runs() {
    let rig = rig_placing(None);
    let id = with_gates(&rig, &[("Draw it", PlanGate::SketchApproved)]).await;
    subagent(&rig, &id, true).await;
    held(&rig, &id).await;
    assert!(gate_item(&read(&rig, &id).await).is_none(), "a subagent runs");

    subagent(&rig, &id, false).await;
    let record = read(&rig, &id).await;
    let item = gate_item(&record).expect("nothing runs");
    assert_eq!(item.id, "gate:g1");
    assert_eq!(item.text, "\"Draw it\" waits on your approval of a sketch");
    assert_eq!(item.options.iter().map(|one| one.label.as_str()).collect::<Vec<_>>(), ["Approve", "Skip this group"]);
    assert_eq!(item.act.as_ref().map(|act| act.target.as_str()), Some(id.as_str()));
}

#[tokio::test]
async fn a_merged_group_with_a_task_still_open_is_a_row_of_the_claim_and_asks_him_nothing() {
    let rig = rig_placing(None);
    let id = with_gates(&rig, &[("Deliver", PlanGate::Merged)]).await;
    tasks(&rig, &id, vec![task("Do Deliver", InProgress)]).await;
    pull(&rig, &id, "3360", "merged").await;
    assert!(rig.fleet.gates_kept(id.as_str()).await.is_empty(), "a task still open keeps the gate shut");

    assert!(done(&rig, &id).await.done_since.is_some(), "the claim is taken");
    assert_eq!(gate_rows(&rig, &id).await, ["Deliver: waits on a merge, and a task of its own is still open"]);
    let record = read(&rig, &id).await;
    assert!(record.plan.expect("a plan").held.is_none(), "taken, not held");
    assert!(record.waiting_for.iter().all(|one| one.source != WaitingSource::Gate), "no gate card reaches him");

    // Marked done, the merge closes the gate and the row goes.
    tasks(&rig, &id, vec![task("Do Deliver", Completed)]).await;
    assert_eq!(rig.fleet.gates_kept(id.as_str()).await.len(), 1);
    done(&rig, &id).await;
    assert!(gate_rows(&rig, &id).await.is_empty());
}

/// 25 Nov 2026: a group that landed in no pull request of its own asked him "has no open pull request to
/// merge" with Approve and Skip, which only the agent could answer.
#[tokio::test]
async fn a_merge_gate_with_no_pull_request_is_a_row_saying_so_and_asks_him_nothing() {
    let rig = rig_placing(None);
    let id = with_gates(&rig, &[("Deliver", PlanGate::Merged)]).await;
    assert!(done(&rig, &id).await.done_since.is_some(), "the claim is taken");
    assert_eq!(gate_rows(&rig, &id).await, ["Deliver: waits on a merge, and no pull request for it is open"]);
    assert!(gate_item(&read(&rig, &id).await).is_none(), "no gate card reaches him");

    pull(&rig, &id, "3360", "open").await;
    assert_eq!(gate_rows(&rig, &id).await, ["Deliver: waits on a merge"], "a pull request on the way");
    assert!(gate_item(&read(&rig, &id).await).is_none());
}

#[tokio::test]
async fn a_held_call_whose_next_gate_waits_on_a_merge_nothing_is_on_the_way_to_goes_back_to_the_agent() {
    let rig = rig_placing(None);
    let id = with_gates(&rig, &[("Draw it", PlanGate::SketchApproved), ("Deliver", PlanGate::Merged)]).await;
    assert!(held(&rig, &id).await.plan.expect("a plan").held.is_some(), "the sketch is first, and his");
    let record = pressed(&rig, &id, "gate:g1", 0).await;
    assert!(record.plan.as_ref().expect("a plan").held.is_none(), "the hold is cleared");
    assert!(gate_item(&record).is_none(), "and nothing reaches him");
    eventually(|| async { told(&rig, "waits on a merge, and no pull request for it is open") == 1 }).await;
}

#[tokio::test]
async fn checks_nobody_has_started_are_asked_and_a_run_that_has_begun_is_not() {
    let rig = rig_placing(None);
    let id = with_gates(&rig, &[("Build it", PlanGate::ChecksGreen)]).await;
    held(&rig, &id).await;
    assert_eq!(gate_item(&read(&rig, &id).await).map(|one| one.text.as_str()), Some("\"Build it\" waits on Checks at a pushed commit"));
    assert!(rig.fleet.gate_check_began(id.as_str(), SHA).await);
    assert!(gate_item(&read(&rig, &id).await).is_none(), "its own Checks are running");
}

/// 17 Nov 2026: a run began, Fleet restarted, and the Job's held `all_done` sat silent for good under a
/// `running` the new Fleet was not running.
#[tokio::test]
async fn a_run_a_restart_cut_off_is_not_running_and_the_held_call_is_asked() {
    let rig = rig_placing(None);
    let id = with_gates(&rig, &[("Build it", PlanGate::ChecksGreen)]).await;
    assert!(rig.fleet.gate_check_began(id.as_str(), SHA).await);
    held(&rig, &id).await;
    assert!(gate_item(&read(&rig, &id).await).is_none(), "its own Checks are running");
    let rig = rig.restarted_keeping_processes().await;
    assert_eq!(gate_item(&read(&rig, &id).await).map(|one| one.text.as_str()), Some("\"Build it\" waits on Checks at a pushed commit"));
}

#[tokio::test]
async fn approve_closes_the_gate_on_his_word_and_skip_closes_it_skipped() {
    let rig = rig_placing(None);
    let id = with_gates(&rig, &[("Draw it", PlanGate::SketchApproved)]).await;
    held(&rig, &id).await;
    let record = pressed(&rig, &id, "gate:g1", 0).await;
    let close = record.plan.as_ref().expect("a plan").groups[0].gate_closed.clone().expect("closed");
    assert_eq!((close.fact.as_str(), close.skipped), ("You approved it in Needs you", false));
    assert!(record.done_since.is_some());
    eventually(|| async { told(&rig, "Gate closed on") == 1 && told(&rig, "You approved it in Needs you.") == 1 }).await;

    let rig = rig_placing(None);
    let id = with_gates(&rig, &[("Draw it", PlanGate::SketchApproved)]).await;
    held(&rig, &id).await;
    let record = pressed(&rig, &id, "gate:g1", 1).await;
    let close = record.plan.as_ref().expect("a plan").groups[0].gate_closed.clone().expect("closed");
    assert_eq!((close.fact.as_str(), close.skipped), ("You skipped this group", true));
    assert!(record.done_since.is_some());
}

#[tokio::test]
async fn approve_on_the_plan_gate_approves_the_plan() {
    let rig = rig_placing(None);
    let id = with_gates(&rig, &[("Find the cause", PlanGate::PlanApproved)]).await;
    held(&rig, &id).await;
    let record = pressed(&rig, &id, "gate:g1", 0).await;
    let plan = record.plan.expect("a plan");
    assert!(plan.approved, "the plan was approved");
    assert_eq!(plan.groups[0].gate_closed.as_ref().map(|one| one.fact.as_str()), Some("You approved plan v1"));
    assert!(record.done_since.is_some());
    eventually(|| async { told(&rig, "approved plan v1") == 2 }).await;
    assert_eq!(told(&rig, "Gate closed on"), 1, "the plan's approval and the gate's close are two lines");
}
