//! The claim, written before the code: **a gate closes once, on a fact Fleet saw, and stays closed
//! whatever a later reading says; each gate is watched on its own, and one fact closes one gate.**
//! `docs/concepts/session/the-plan.md`, *Gates*.

use std::sync::Arc;

use api::Sessions;
use ipc::{
    ApprovePlan, AttachmentReport, PlanGate, PlanGroupInput, RecordPlan, SessionFact, SessionId, SessionRecord, SessionReport,
    ShowWindow, StartAnotherSession, WaitingSource,
};
use store::{KeptGate, KeptPlan};

use fleet_support::session_host::{rig_placing, Rig};
use fleet_support::session_plan::{group, plan, read, recorded, running};
use fleet::gate_keeping::{closing, Seen};
use fleet::plan_record;

fn gated(id: Option<&str>, title: &str, gate: PlanGate) -> PlanGroupInput {
    PlanGroupInput { gate, ..group(id, title, "rust-engineer", &["crates/fleet"], &[(None, &format!("Do {title}"))]) }
}

fn closes(record: &SessionRecord) -> Vec<(String, Option<String>)> {
    let plan = record.plan.as_ref().expect("a plan");
    plan.groups.iter().map(|group| (group.id.clone(), group.gate_closed.as_ref().map(|one| one.fact.clone()))).collect()
}

async fn merged(rig: &Rig, id: &SessionId, number: &str, state: &str) {
    let harness = read(rig, id).await.harness;
    let detail = [("state".to_string(), state.to_string())].into_iter().collect();
    let fact = SessionFact::Attached { attachment: AttachmentReport { kind: "pr".into(), target: number.into(), detail } };
    rig.fleet.report_session(SessionReport { harness, session_id: id.clone(), fact }).await.expect("attached");
}

#[tokio::test]
async fn a_version_after_his_approval_keeps_the_gate_closed_and_asks_again_only_when_the_agent_asks() {
    let rig = rig_placing(None);
    let id = running(&rig).await;
    let first = [gated(None, "Find the cause", PlanGate::PlanApproved), gated(None, "Deliver", PlanGate::Merged)];
    recorded(&rig, plan(&id, first.to_vec())).await;
    assert!(rig.fleet.gates_kept(id.as_str()).await.is_empty(), "nothing has happened yet");

    Arc::clone(&rig.fleet).approve_plan(ApprovePlan { session_id: id.clone(), version: 1 }).await.unwrap();
    let closed = rig.fleet.gates_kept(id.as_str()).await;
    assert_eq!(closed.iter().map(|one| (one.group_id.as_str(), one.version)).collect::<Vec<_>>(), [("g1", 1)]);
    assert_eq!(closes(&read(&rig, &id).await), [("g1".into(), Some("You approved plan v1".into())), ("g2".into(), None)]);
    assert!(rig.fleet.gates_kept(id.as_str()).await.is_empty(), "a close is kept once");

    // No `ask_again`: v2 stands on his approval, so the gate stays closed and nothing waits on him.
    let again = [gated(Some("g1"), "Find the cause", PlanGate::PlanApproved), gated(Some("g2"), "Deliver", PlanGate::Merged)];
    let record = recorded(&rig, plan(&id, again.to_vec())).await;
    assert_eq!(closes(&record), [("g1".into(), Some("You approved plan v1".into())), ("g2".into(), None)], "v2 reopens nothing");
    let held = record.plan.as_ref().expect("a plan");
    assert!(held.approved, "a version that stands reads as approved, so Bridge draws no Approve");
    assert!(!record.waiting_for.iter().any(|one| one.source == WaitingSource::Plan), "v2 is not waiting on him");
    assert!(rig.fleet.gates_kept(id.as_str()).await.is_empty(), "and writes no second row");

    // `ask_again`: v3 is exactly what a new version was before: pending, its gate open, a new row when approved.
    let ask = RecordPlan { ask_again: true, ..plan(&id, again.to_vec()) };
    let record = recorded(&rig, ask).await;
    assert_eq!(closes(&record), [("g1".into(), None), ("g2".into(), None)], "v3 is his to approve again");
    assert!(!record.plan.as_ref().expect("a plan").approved);
    assert!(record.waiting_for.iter().any(|one| one.source == WaitingSource::Plan), "and it waits on him");
    Arc::clone(&rig.fleet).approve_plan(ApprovePlan { session_id: id.clone(), version: 3 }).await.unwrap();
    rig.fleet.gates_kept(id.as_str()).await;
    assert_eq!(closes(&read(&rig, &id).await)[0].1.as_deref(), Some("You approved plan v3"));

    // And v4, recorded without asking, stands on v3's approval.
    let record = recorded(&rig, plan(&id, again.to_vec())).await;
    assert_eq!(closes(&record)[0].1.as_deref(), Some("You approved plan v3"));
}

#[tokio::test]
async fn a_merge_closes_its_gate_while_an_earlier_gate_is_open_and_stays_closed_when_the_ledger_reads_otherwise() {
    let rig = rig_placing(None);
    let id = running(&rig).await;
    let groups = [gated(None, "Find the cause", PlanGate::DocumentApproved), gated(None, "Deliver", PlanGate::Merged)];
    recorded(&rig, plan(&id, groups.to_vec())).await;

    merged(&rig, &id, "3360", "merged").await;
    rig.fleet.gates_kept(id.as_str()).await;
    let after = closes(&read(&rig, &id).await);
    assert_eq!(after, [("g1".into(), None), ("g2".into(), Some("Pull request #3360 merged".into()))]);

    // The rail fell back when a fact dropped out of its reading; a row does not.
    merged(&rig, &id, "3360", "open").await;
    rig.fleet.gates_kept(id.as_str()).await;
    assert_eq!(closes(&read(&rig, &id).await), after);
}

fn kept(groups: &[PlanGroupInput]) -> KeptPlan {
    let mut plan = plan_record::recorded(None, groups, None, Vec::new(), None, false, "You get it.".into(), "2026-11-08T10:00:00.000Z");
    plan.approved_at = None;
    plan
}

fn seen(gate: PlanGate, source: &str, at: &str) -> Seen {
    Seen { gate, source: source.into(), group: None, at: at.into(), raised: None, fact: format!("{source} at {at}"), commit: None }
}

#[test]
fn one_fact_closes_the_first_open_gate_of_its_kind_and_no_other() {
    let plan = kept(&[
        gated(None, "Design", PlanGate::DocumentApproved),
        gated(None, "Build", PlanGate::None),
        gated(None, "Write up", PlanGate::DocumentApproved),
    ]);
    let first = seen(PlanGate::DocumentApproved, "document:design.html@1", "2026-11-08T11:00:00.000Z");
    let closed = closing(&plan, &[], std::slice::from_ref(&first));
    assert_eq!(closed.iter().map(|one| one.group_id.as_str()).collect::<Vec<_>>(), ["g1"]);

    assert!(closing(&plan, &closed, &[first.clone()]).is_empty(), "a fact a row names closes nothing more");
    let second = seen(PlanGate::DocumentApproved, "document:report.html@2", "2026-11-08T12:00:00.000Z");
    let later = closing(&plan, &closed, &[first, second]);
    assert_eq!(later.iter().map(|one| one.group_id.as_str()).collect::<Vec<_>>(), ["g3"]);
}

#[test]
fn a_keep_given_before_a_version_closes_none_of_the_groups_that_version_added() {
    let v7 = kept(&[gated(None, "Build", PlanGate::None)]);
    let groups = [
        gated(Some("g1"), "Build", PlanGate::None),
        gated(None, "Try the first", PlanGate::YouApproved),
        gated(None, "Try the second", PlanGate::YouApproved),
    ];
    let v8 = plan_record::recorded(Some(&v7), &groups, None, Vec::new(), None, false, "You get it.".into(), "2026-12-05T20:00:00.000Z");
    // His Keep of another branch, under v7, when no you_approved gate was open.
    let keep = seen(PlanGate::YouApproved, "approval:kept:armada/design-place@2026-12-05T19:00:00.000Z", "2026-12-05T19:00:00.000Z");
    assert!(closing(&v8, &[], std::slice::from_ref(&keep)).is_empty(), "a gate not open when he kept closes on nothing he kept");

    let looks_good = seen(PlanGate::YouApproved, "approval:kept:armada/try-first@2026-12-05T21:00:00.000Z", "2026-12-05T21:00:00.000Z");
    let closed = closing(&v8, &[], &[keep, looks_good]);
    assert_eq!(closed.iter().map(|one| one.group_id.as_str()).collect::<Vec<_>>(), ["g2"], "one given after closes the first");
}

#[test]
fn one_pull_request_that_lands_two_groups_closes_both_their_merge_gates() {
    let plan = kept(&[gated(None, "Move what native borrows", PlanGate::Merged), gated(None, "Delete Classic", PlanGate::Merged)]);
    let tied = |group: &str| Seen { group: Some(group.into()), ..seen(PlanGate::Merged, "pr:4036", "2026-11-25T18:15:50.420Z") };
    let closed = closing(&plan, &[], &[tied("g1"), tied("g2")]);
    assert_eq!(closed.iter().map(|one| one.group_id.as_str()).collect::<Vec<_>>(), ["g1", "g2"]);
    assert!(closing(&plan, &closed, &[tied("g1"), tied("g2")]).is_empty(), "and each is kept once");
}

#[test]
fn a_gate_kept_closed_names_its_group_its_kind_and_for_a_plan_its_version() {
    let row = |gate: &str, version: u32| KeptGate {
        group_id: "g1".into(),
        gate: gate.into(),
        version,
        closed_at: "2026-11-08T11:00:00.000Z".into(),
        fact: "f".into(),
        source: "s".into(),
        commit: None,
        already_red: Vec::new(),
        skipped: false,
    };
    assert!(row("merged", 0).closes("g1", "merged", 4), "a merge holds for every version");
    assert!(!row("merged", 0).closes("g1", "checks_green", 4), "a group whose gate changed is open");
    assert!(!row("merged", 0).closes("g2", "merged", 4));
    assert!(row("plan_approved", 3).closes("g1", "plan_approved", 3));
    assert!(!row("plan_approved", 3).closes("g1", "plan_approved", 4), "a new version is asked again");
}

#[test]
fn a_sketch_he_approved_before_there_was_a_plan_closes_nothing_and_one_after_does() {
    use ipc::{Instant, SessionRow, SessionVoice};
    let plan = kept(&[gated(None, "Sketch it", PlanGate::SketchApproved)]);
    let approved = |id: &str, at: &str| SessionRow::Message {
        id: id.into(),
        at: Instant::carried(at),
        from: SessionVoice::You,
        text: "Approved sketch: The flow\nGo on from it as drawn.".into(),
        files: Vec::new(),
        tags: Vec::new(),
        notice: None,
        queued: false,
        edited_at: None,
        aside: None,
        sketches: Vec::new(),
        talk: None,
    };
    let recorded = SessionRow::Plan { id: "p1".into(), at: Instant::carried("2026-11-08T10:00:00.000Z"), version: 1 };
    let before = [approved("m1", "2026-11-08T09:00:00.000Z"), recorded.clone()];
    assert!(fleet::gate_keeping::facts_seen(&plan, &before, &[], &[], &[], &[], &[]).is_empty());
    let after = [recorded, approved("m2", "2026-11-08T11:00:00.000Z")];
    let facts = fleet::gate_keeping::facts_seen(&plan, &after, &[], &[], &[], &[], &[]);
    assert_eq!(facts.iter().map(|one| (one.source.as_str(), one.fact.as_str())).collect::<Vec<_>>(), [("sketch:m2", "You approved the sketch The flow")]);
    assert_eq!(closing(&plan, &[], &facts).len(), 1);
}

/// A sketch held with one takes part in `state`, answered at `at`.
fn sketch_with_takes(state: ipc::PartState, at: &str) -> store::KeptAttachment {
    use ipc::{ArtifactPart, Instant, PartAnswer, PartContent, PartTake, VoteForm};
    let take = |id: &str| PartTake { id: id.into(), title: format!("Take {id}"), scene: None };
    let part = ArtifactPart {
        id: "layout".into(),
        content: PartContent::Takes { question: Some("Which layout reads better?".into()), form: VoteForm::Pick, takes: vec![take("a"), take("b")], parts: Vec::new() },
        asks: true,
        state,
        revision: 1,
        drawn: "d1".into(),
        added: Instant::carried("2026-11-08T09:30:00.000Z"),
        answer: (state == ipc::PartState::Picked).then(|| PartAnswer { take: Some("b".into()), at: Some(Instant::carried(at)), ..PartAnswer::default() }),
        question: None,
    };
    let detail = [
        ("form".to_string(), "sketch".to_string()),
        ("title".to_string(), "The layout".to_string()),
        (ipc::ARTIFACT_PARTS.to_string(), ipc::encode(&vec![part]).expect("encodes")),
    ];
    store::KeptAttachment {
        holder: store::Holder::session("s1"),
        kind: "artifact".to_string(),
        manifest_id: String::new(),
        target: "sketch:The layout".to_string(),
        state: store::AttachmentState::Standing,
        detail: detail.into_iter().collect(),
        since: "2026-11-08T09:30:00.000Z".to_string(),
        changed_at: at.to_string(),
    }
}

/// A sketch that holds takes asks nothing of its drawing: his pick is its one answer, so the pick closes a
/// `sketch_approved` gate, as an Approve does for a sketch with none (armada-vio3).
#[test]
fn a_pick_on_a_sketchs_takes_closes_its_sketch_approved_gate() {
    use ipc::{Instant, PartState, SessionRow};
    let plan = kept(&[gated(None, "Sketch it", PlanGate::SketchApproved)]);
    let recorded = [SessionRow::Plan { id: "p1".into(), at: Instant::carried("2026-11-08T10:00:00.000Z"), version: 1 }];
    let facts_of = |held: &[store::KeptAttachment]| fleet::gate_keeping::facts_seen(&plan, &recorded, held, &[], &[], &[], &[]);

    assert!(facts_of(&[sketch_with_takes(PartState::Open, "2026-11-08T11:00:00.000Z")]).is_empty(), "an open pick closes nothing");
    assert!(facts_of(&[sketch_with_takes(PartState::Picked, "2026-11-08T09:45:00.000Z")]).is_empty(), "nor one picked before the plan");

    let facts = facts_of(&[sketch_with_takes(PartState::Picked, "2026-11-08T11:00:00.000Z")]);
    assert_eq!(facts.iter().map(|one| one.fact.as_str()).collect::<Vec<_>>(), ["You picked a take on the sketch The layout"]);
    assert_eq!(closing(&plan, &[], &facts).len(), 1);
}

const BROWSER: &str = "http://localhost:5391/?walk=browser-tab";
const PROMPT: &str = "http://localhost:5391/?walk=permissions-prompt";

async fn walk(rig: &Rig, id: &SessionId, url: &str, group: Option<&str>) {
    let show = ShowWindow { url: url.into(), session_id: Some(id.clone()), group: group.map(str::to_string), ..Default::default() };
    Arc::clone(&rig.fleet).show_window(None, show).await.expect("shown");
}

async fn approve(rig: &Rig, id: &SessionId, url: &str) {
    // The clock reads milliseconds: let the next row land after the last.
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    rig.send(id, &format!("Approved: {url}")).await;
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
}

async fn two_parts(rig: &Rig) -> SessionId {
    let id = running(rig).await;
    let parts = [gated(None, "Browser tab", PlanGate::WalkApproved), gated(None, "Permissions prompt", PlanGate::WalkApproved)];
    recorded(rig, plan(&id, parts.to_vec())).await;
    id
}

fn closed_groups(record: &SessionRecord) -> Vec<bool> {
    record.plan.as_ref().expect("a plan").groups.iter().map(|group| group.gate_closed.is_some()).collect()
}

#[tokio::test]
async fn approving_the_walk_of_one_part_closes_that_groups_gate_while_the_other_part_still_waits() {
    let rig = rig_placing(None);
    let id = two_parts(&rig).await;
    walk(&rig, &id, BROWSER, Some("g1")).await;
    walk(&rig, &id, PROMPT, Some("g2")).await;
    assert!(rig.fleet.gates_kept(id.as_str()).await.is_empty(), "nothing is approved yet");

    approve(&rig, &id, BROWSER).await;
    let closed = rig.fleet.gates_kept(id.as_str()).await;
    assert_eq!(closed.iter().map(|one| one.group_id.as_str()).collect::<Vec<_>>(), ["g1"]);
    assert_eq!(closed_groups(&read(&rig, &id).await), [true, false], "the permissions prompt still waits");

    approve(&rig, &id, PROMPT).await;
    let closed = rig.fleet.gates_kept(id.as_str()).await;
    assert_eq!(closed.iter().map(|one| one.group_id.as_str()).collect::<Vec<_>>(), ["g2"]);
    assert_eq!(closed_groups(&read(&rig, &id).await), [true, true]);
}

#[tokio::test]
async fn a_group_the_plan_does_not_have_is_refused_with_the_ids_it_does() {
    let rig = rig_placing(None);
    let id = two_parts(&rig).await;
    let show = ShowWindow { url: BROWSER.into(), session_id: Some(id.clone()), group: Some("nope".into()), ..Default::default() };
    let refused = Arc::clone(&rig.fleet).show_window(None, show).await.expect_err("refused");
    let said = refused.error().message.clone();
    assert!(said.contains("`nope`") && said.contains("`g1`") && said.contains("`g2`"), "{said}");
    assert!(rig.fleet.gates_kept(id.as_str()).await.is_empty());
}

#[tokio::test]
async fn walks_shown_with_no_group_still_close_the_first_open_walk_gate_once_every_one_is_approved() {
    let rig = rig_placing(None);
    let id = two_parts(&rig).await;
    walk(&rig, &id, BROWSER, None).await;
    walk(&rig, &id, PROMPT, None).await;
    approve(&rig, &id, BROWSER).await;
    assert!(rig.fleet.gates_kept(id.as_str()).await.is_empty(), "one walk still waits");
    approve(&rig, &id, PROMPT).await;
    let closed = rig.fleet.gates_kept(id.as_str()).await;
    assert_eq!(closed.iter().map(|one| one.group_id.as_str()).collect::<Vec<_>>(), ["g1"], "the first open gate, as before");
}

#[tokio::test]
async fn a_walk_approved_before_a_group_was_recorded_closes_its_gate_in_no_version_after() {
    let rig = rig_placing(None);
    let id = running(&rig).await;
    recorded(&rig, plan(&id, vec![gated(None, "Build", PlanGate::None)])).await;
    // Shown with no group, for other work, and approved while no walk gate stood.
    walk(&rig, &id, BROWSER, None).await;
    approve(&rig, &id, BROWSER).await;

    // v2 adds a group gated on a walk, and the agent records the plan again, as it does as work goes on.
    let with_walk = |id: Option<&str>| [gated(Some("g1"), "Build", PlanGate::None), gated(id, "Each window", PlanGate::WalkApproved)];
    for (version, groups) in [(2, with_walk(None)), (3, with_walk(Some("g2")))] {
        recorded(&rig, plan(&id, groups.to_vec())).await;
        assert!(rig.fleet.gates_kept(id.as_str()).await.is_empty(), "v{version}: the walk he approved came before this gate");
    }
    assert_eq!(closed_groups(&read(&rig, &id).await), [false, false]);

    // A walk shown for the group, and approved, closes it.
    walk(&rig, &id, PROMPT, Some("g2")).await;
    approve(&rig, &id, PROMPT).await;
    let closed = rig.fleet.gates_kept(id.as_str()).await;
    assert_eq!(closed.iter().map(|one| one.group_id.as_str()).collect::<Vec<_>>(), ["g2"]);
}

#[tokio::test]
async fn a_new_walk_for_a_group_opens_its_gate_again_and_its_approval_writes_a_new_row_beside_the_old() {
    let rig = rig_placing(None);
    let id = two_parts(&rig).await;
    walk(&rig, &id, BROWSER, Some("g1")).await;
    approve(&rig, &id, BROWSER).await;
    let first = rig.fleet.gates_kept(id.as_str()).await;
    assert_eq!(first.len(), 1);
    assert_eq!(closed_groups(&read(&rig, &id).await), [true, false]);

    // The look changed: the agent shows a new walk for the same part.
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    let newer = "http://localhost:5391/?walk=browser-tab-again";
    walk(&rig, &id, newer, Some("g1")).await;
    assert_eq!(closed_groups(&read(&rig, &id).await), [false, false], "the gate is open again");
    assert!(rig.fleet.gates_kept(id.as_str()).await.is_empty(), "and the old approval closes nothing");

    approve(&rig, &id, newer).await;
    let again = rig.fleet.gates_kept(id.as_str()).await;
    assert_eq!(again.iter().map(|one| (one.group_id.as_str(), one.version)).collect::<Vec<_>>(), [("g1", 1)]);
    assert_eq!(closed_groups(&read(&rig, &id).await), [true, false]);

    let rows = rig.fleet.store().lock().await.session_gates(id.as_str()).unwrap();
    assert_eq!(rows.len(), 2, "the old row stands beside the new one");
    assert_eq!(rows[0], first[0], "and is not edited");
}

/// A walk taken back before he approved it was never looked at, so it closes no gate: the part waits for a
/// new walk, and that walk's approval closes it (armada-8t04).
#[tokio::test]
async fn a_walk_taken_back_unapproved_keeps_its_groups_gate_open_until_a_new_walk_is_approved() {
    let rig = rig_placing(None);
    let id = two_parts(&rig).await;
    walk(&rig, &id, BROWSER, Some("g1")).await;
    rig.fleet.withdraw_window(None, ipc::WithdrawWindow { session_id: Some(id.clone()), url: BROWSER.into() }).await.expect("taken back");
    assert!(rig.fleet.gates_kept(id.as_str()).await.is_empty(), "a walk nobody approved closes nothing");
    assert_eq!(closed_groups(&read(&rig, &id).await), [false, false]);

    let newer = "http://localhost:5391/?walk=browser-tab-again";
    walk(&rig, &id, newer, Some("g1")).await;
    approve(&rig, &id, newer).await;
    let closed = rig.fleet.gates_kept(id.as_str()).await;
    assert_eq!(closed.iter().map(|one| one.group_id.as_str()).collect::<Vec<_>>(), ["g1"]);
    assert_eq!(closed[0].fact, format!("You approved the walk of {newer}"));
}

#[test]
fn a_walk_gate_closed_again_tells_the_rules_the_gate_closed_and_ends_no_step_twice() {
    let plan = kept(&[gated(None, "Browser tab", PlanGate::WalkApproved), gated(None, "Tests", PlanGate::None)]);
    let row = |version: u32| KeptGate {
        group_id: "g1".into(),
        gate: "walk_approved".into(),
        version,
        closed_at: "2026-11-08T11:00:00.000Z".into(),
        fact: "f".into(),
        source: format!("walk:{version}"),
        commit: None,
        already_red: Vec::new(),
        skipped: false,
    };
    let first = fleet::lifecycles::ruling::gate_moments(&plan.groups, &row(0));
    let again = fleet::lifecycles::ruling::gate_moments(&plan.groups, &row(1));
    assert!(first.len() > 1, "the first close ends the stretch, closes the gate and starts the next");
    assert_eq!(again.len(), 1, "a close again says only that the gate closed");
}

/// The agent's own connection is pid 1000, as `started_jobs`'s rig places it.
fn a_rig_with_children() -> fleet_support::agent_starts::Rig {
    let peers = fleet_support::peer::Placing::nothing();
    peers.holding(1000, 50999, 12345);
    fleet_support::agent_starts::rig(Some(peers))
}

async fn child_of(rig: &fleet_support::agent_starts::Rig, title: &str) -> SessionId {
    let start = fleet_support::agent_starts::begins(rig, title, "Read crates/reader.");
    Arc::clone(&rig.fleet).start_another_session(fleet_support::agent_starts::caller(), start).await.expect("held").session_id
}

async fn withdrawn(rig: &fleet_support::agent_starts::Rig, child: &SessionId) {
    let command = ipc::StartedCommand { session_id: child.clone(), act: ipc::StartedAct::Withdraw, why: None, condition: None, base: None, waits: Vec::new(), item_id: None, choice: None, text: None, model: None, effort: None, workflow: None, delivery: None };
    let answers = Arc::clone(&rig.fleet).command_started_sessions(fleet_support::agent_starts::caller(), vec![command]).await.expect("placed");
    answers[0].as_ref().expect("withdrawn");
}

#[tokio::test]
async fn a_jobs_ended_group_stays_open_while_a_started_job_is_live_and_closes_when_the_last_one_ends() {
    let rig = a_rig_with_children();
    let agent = rig.an_agent().await;
    let groups = [gated(None, "Wait for the children", PlanGate::JobsEnded)];
    rig.fleet.record_plan(None, plan(&agent, groups.to_vec()), false).await.expect("recorded");
    assert!(rig.fleet.gates_kept(agent.as_str()).await.is_empty(), "no Job started: nothing has ended");

    let first = child_of(&rig, "Reader").await;
    let second = child_of(&rig, "Writer").await;
    assert!(rig.fleet.gates_kept(agent.as_str()).await.is_empty(), "both are live");

    withdrawn(&rig, &first).await;
    assert!(rig.fleet.gates_kept(agent.as_str()).await.is_empty(), "one is live still");
    assert_eq!(closes(&read_agent(&rig, &agent).await)[0].1, None);

    withdrawn(&rig, &second).await;
    let closed = rig.fleet.gates_kept(agent.as_str()).await;
    assert_eq!(closed.iter().map(|one| one.group_id.as_str()).collect::<Vec<_>>(), ["g1"]);
    assert_eq!(closes(&read_agent(&rig, &agent).await)[0].1.as_deref(), Some("Every Job it started has ended: Reader, Writer"));
    assert!(rig.fleet.gates_kept(agent.as_str()).await.is_empty(), "a close is kept once");
}

/// armada-kwfq. The rail reads `jobs_ended` when the parent's record is built, so a parent with no open gated
/// group, which nothing else draws again, would keep its step until its next unrelated redraw.
#[tokio::test]
async fn a_started_job_that_lands_draws_its_parent_again_though_the_parent_has_no_gate_to_close() {
    let rig = a_rig_with_children();
    let agent = rig.an_agent().await;
    let _keeping = fleet::gate_keeping::keep_the_gates(Arc::clone(&rig.fleet));
    let mut watching = rig.fleet.events().subscribe();
    let child = child_of(&rig, "Reader").await;
    // Whatever drew the parent for the start is over before the child ends.
    while tokio::time::timeout(std::time::Duration::from_millis(500), watching.next()).await.is_ok() {}
    let detail = [("state".to_string(), "merged".to_string())].into_iter().collect();
    rig.report(&child, SessionFact::Attached { attachment: AttachmentReport { kind: "pr".into(), target: "2412".into(), detail } }).await;

    let drawn = tokio::time::timeout(std::time::Duration::from_secs(5), async {
        loop {
            match watching.next().await {
                Some(api::Next::Send(delivered)) => {
                    if let ipc::Event::SessionChanged(record) = delivered.event {
                        if record.id == agent {
                            return;
                        }
                    }
                }
                other => panic!("the stream ended or dropped: {other:?}"),
            }
        }
    })
    .await;
    assert!(drawn.is_ok(), "the parent was not drawn again when the Job it started landed");
}

/// A started Job Fleet cannot find is not live: it counts as ended, at the time it was started when nothing
/// else is known of it, so the group it would hold open closes.
#[test]
fn a_started_job_fleet_cannot_find_counts_as_ended_at_the_time_it_was_started() {
    use ipc::{Instant, SessionRow};
    let dir = fleet::test_support::tmp::TempDir::new();
    let store = store::Store::open(&dir.path().join("armada.db")).expect("opens");
    let started_at = "2026-11-08T11:00:00.000Z";
    let link = store::KeptAttachment {
        holder: store::Holder::session("parent"),
        kind: fleet::started_jobs::STARTED_TO.to_string(),
        manifest_id: String::new(),
        target: "gone".to_string(),
        state: store::AttachmentState::Standing,
        detail: Default::default(),
        since: started_at.to_string(),
        changed_at: started_at.to_string(),
    };
    let started = fleet::gate_keeping::started_of(&store, &[link]);
    assert_eq!(started.len(), 1);
    assert_eq!(started[0].done_at.as_deref(), Some(started_at));

    let plan = kept(&[gated(None, "Wait for the children", PlanGate::JobsEnded)]);
    let recorded = SessionRow::Plan { id: "p1".into(), at: Instant::carried("2026-11-08T10:00:00.000Z"), version: 1 };
    let facts = fleet::gate_keeping::facts_seen(&plan, &[recorded], &[], &[], &[], &started, &[]);
    assert_eq!(facts.len(), 1, "{facts:?}");
    assert_eq!(facts[0].at, started_at);
    assert_eq!(closing(&plan, &[], &facts).len(), 1);
}

async fn read_agent(rig: &fleet_support::agent_starts::Rig, id: &SessionId) -> SessionRecord {
    rig.record(id).await
}

#[tokio::test]
async fn a_jobs_ended_gate_raises_no_needs_you_item_and_is_a_row_of_the_claim() {
    let rig = rig_placing(None);
    let id = running(&rig).await;
    fleet_support::session_plan::recorded(&rig, plan(&id, vec![gated(None, "Wait for the children", PlanGate::JobsEnded)])).await;

    let taken = rig.fleet.all_done(None, ipc::AllDone { session_id: Some(id.clone()), summary: Some("It shipped.".into()), sign_off: None }).await.expect("taken");
    assert!(taken.done_since.is_some(), "the claim is taken while the gate is open");
    assert!(taken.plan.as_ref().and_then(|plan| plan.held.as_ref()).is_none());
    assert!(taken.waiting_for.iter().all(|one| one.source != WaitingSource::Gate), "it is not his to approve: {:?}", taken.waiting_for);
    let claim = fleet_support::done_claims::claim(&rig.fleet, &id).await.expect("a claim");
    assert_eq!(fleet_support::done_claims::rows(&claim, ipc::OpenFactKind::Gate), ["Wait for the children: waits on the Jobs it started to end"]);
}

// ---- armada-u25a: a gate closes only on a fact about its own group's work, given after the group opened ----

const WHEN_G1: &str = "2026-12-06T10:00:00.000Z";
const WHEN_G2: &str = "2026-12-06T12:00:00.000Z";

/// v1 holds a plain group, recorded at 10:00. v2, recorded at 12:00, adds `g2` gated as `gate`.
fn with_a_gate_added(gate: PlanGate) -> KeptPlan {
    let v1 = plan_record::recorded(None, &[gated(None, "Build", PlanGate::None)], None, Vec::new(), None, false, "You get it.".into(), WHEN_G1);
    let groups = [gated(Some("g1"), "Build", PlanGate::None), gated(None, "Try it", gate)];
    plan_record::recorded(Some(&v1), &groups, None, Vec::new(), None, false, "You get it.".into(), WHEN_G2)
}

fn approval(item_id: &str, at: &str, raised_at: Option<&str>) -> store::KeptApproval {
    store::KeptApproval { item_id: item_id.into(), text: format!("Approved {item_id}"), at: at.into(), raised_at: raised_at.map(str::to_string) }
}

fn closed_by(plan: &KeptPlan, approvals: &[store::KeptApproval]) -> Vec<String> {
    // The plan's first recording, as a Job's rows hold it, so a later version does not move what counts as since.
    let first = ipc::SessionRow::Plan { id: "p1".into(), at: ipc::Instant::carried(WHEN_G1), version: 1 };
    let facts = fleet::gate_keeping::facts_seen(plan, &[first], &[], &[], &[], &[], approvals);
    closing(plan, &[], &facts).iter().map(|one| one.group_id.clone()).collect()
}

/// Case 2. A Looks good given before the group was recorded is no gate's (armada-4oty, already held); one given
/// after, on a Ready to try card the Job raised before the group, is about other work.
#[test]
fn a_looks_good_on_a_card_raised_before_the_group_opened_closes_none_of_its_you_approved_gate() {
    let plan = with_a_gate_added(PlanGate::YouApproved);
    let before = approval("try:armada/earlier@aaa", "2026-12-06T11:00:00.000Z", Some("2026-12-06T09:00:00.000Z"));
    assert!(closed_by(&plan, &[before]).is_empty(), "given before the group opened");
    let unrelated = approval("try:armada/earlier@bbb", "2026-12-06T13:00:00.000Z", Some("2026-12-06T09:30:00.000Z"));
    assert!(closed_by(&plan, &[unrelated]).is_empty(), "a card raised before the group opened is other work");
    let about_it = approval("try:armada/this@ccc", "2026-12-06T14:00:00.000Z", Some("2026-12-06T13:00:00.000Z"));
    assert_eq!(closed_by(&plan, &[about_it]), ["g2"], "a card raised after the group opened closes it");
}

/// Case 4. His Keep of a build whose card the Job raised before the group opened closes none of it.
#[test]
fn a_keep_of_a_build_raised_before_the_group_opened_closes_none_of_its_you_approved_gate() {
    let plan = with_a_gate_added(PlanGate::YouApproved);
    let keep = approval("kept:armada/look-codex", "2026-12-06T13:00:00.000Z", Some("2026-12-06T09:00:00.000Z"));
    assert!(closed_by(&plan, &[keep]).is_empty(), "a Keep of an unrelated build");
    let keep = approval("kept:armada/this", "2026-12-06T14:00:00.000Z", Some("2026-12-06T13:00:00.000Z"));
    assert_eq!(closed_by(&plan, &[keep]), ["g2"], "a Keep of a build raised after the group opened closes it");
}

/// An item that asks for his Approve is raised by the agent, and the group it belongs to opens after it or before.
#[test]
fn an_approve_of_an_item_raised_before_the_group_opened_closes_none_of_it() {
    let plan = with_a_gate_added(PlanGate::YouApproved);
    let old = approval("sign-off", "2026-12-06T13:00:00.000Z", Some("2026-12-06T09:00:00.000Z"));
    assert!(closed_by(&plan, &[old]).is_empty());
    let new = approval("go-ahead", "2026-12-06T14:00:00.000Z", Some("2026-12-06T12:30:00.000Z"));
    assert_eq!(closed_by(&plan, &[new]), ["g2"]);
}

/// A gate put on a group the plan already held opens when it is put there, not when the group was first recorded.
#[test]
fn a_gate_put_on_an_older_group_opens_when_it_is_put_there_and_closes_on_nothing_from_before() {
    let v1 = plan_record::recorded(None, &[gated(None, "Try it", PlanGate::None)], None, Vec::new(), None, false, "You get it.".into(), WHEN_G1);
    let v2 = plan_record::recorded(Some(&v1), &[gated(Some("g1"), "Try it", PlanGate::YouApproved)], None, Vec::new(), None, false, "You get it.".into(), WHEN_G2);
    let keep = approval("kept:armada/look-codex", "2026-12-06T11:00:00.000Z", Some("2026-12-06T11:00:00.000Z"));
    assert!(closed_by(&v2, &[keep]).is_empty(), "his Keep came before the gate was there");
    let after = approval("kept:armada/this", "2026-12-06T13:00:00.000Z", Some("2026-12-06T13:00:00.000Z"));
    assert_eq!(closed_by(&v2, &[after]), ["g1"]);
    // A version that keeps the gate keeps the time it opened.
    let v3 = plan_record::recorded(Some(&v2), &[gated(Some("g1"), "Try it", PlanGate::YouApproved)], None, Vec::new(), None, false, "You get it.".into(), "2026-12-06T15:00:00.000Z");
    assert_eq!(closed_by(&v3, &[approval("kept:armada/x", "2026-12-06T13:00:00.000Z", Some("2026-12-06T13:00:00.000Z"))]), ["g1"]);
}

/// Case 3. A walk shown with no group before the gate's group was recorded, approved after, is not that group's walk.
#[tokio::test]
async fn a_walk_shown_before_a_group_opened_closes_none_of_its_gate_when_approved_after() {
    let rig = rig_placing(None);
    let id = running(&rig).await;
    recorded(&rig, plan(&id, vec![gated(None, "Build", PlanGate::None)])).await;
    walk(&rig, &id, BROWSER, None).await;
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    // v2 adds the group; the walk is approved after it, with no walk shown since.
    let groups = [gated(Some("g1"), "Build", PlanGate::None), gated(None, "The shell", PlanGate::WalkApproved)];
    recorded(&rig, plan(&id, groups.to_vec())).await;
    approve(&rig, &id, BROWSER).await;
    assert!(rig.fleet.gates_kept(id.as_str()).await.is_empty(), "the walk was shown before the group opened");
    assert_eq!(closed_groups(&read(&rig, &id).await), [false, false]);

    // A walk shown after it, with no group, is its.
    walk(&rig, &id, PROMPT, None).await;
    approve(&rig, &id, PROMPT).await;
    let closed = rig.fleet.gates_kept(id.as_str()).await;
    assert_eq!(closed.iter().map(|one| one.group_id.as_str()).collect::<Vec<_>>(), ["g2"]);
}

/// Case 1. A group handed to a Job of its own closes on that Job's end, never on another's, and never with none started.
#[tokio::test]
async fn a_jobs_ended_gate_of_a_group_needs_a_job_started_for_that_group() {
    let rig = a_rig_with_children();
    let agent = rig.an_agent().await;
    let own = |title: &str| PlanGroupInput { own_job: true, ..gated(None, title, PlanGate::JobsEnded) };
    let groups = [own("Pocket on the new design"), own("Retire the old Bridge")];
    rig.fleet.record_plan(None, plan(&agent, groups.to_vec()), false).await.expect("recorded");
    assert!(rig.fleet.gates_kept(agent.as_str()).await.is_empty(), "no Job started: nothing has ended");

    // The Job of the second group starts and ends. The first has no Job, so it has nothing that ended.
    let start = StartAnotherSession { group: Some("g2".into()), ..fleet_support::agent_starts::begins(&rig, "Retire", "Read crates/reader.") };
    let child = Arc::clone(&rig.fleet).start_another_session(fleet_support::agent_starts::caller(), start).await.expect("held").session_id;
    withdrawn(&rig, &child).await;
    let closed = rig.fleet.gates_kept(agent.as_str()).await;
    assert_eq!(closed.iter().map(|one| one.group_id.as_str()).collect::<Vec<_>>(), ["g2"]);
    assert_eq!(closes(&read_agent(&rig, &agent).await)[0].1, None, "no Job was started for the first group");
}
