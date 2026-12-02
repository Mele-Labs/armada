//! With two Macs paired and a Job running in a shared project on one, **a plan on the other meeting that Job's plan carries
//! it as `other_macs`, which never goes back out.** Rows from a Mac asleep more than 2 hours are left out.
//! `armada-hu76.2`.

use std::sync::Arc;

use api::{HostedSessions, OtherMacs};
use ipc::{OtherMacSessions, SessionId, SessionPlan, SessionPlanGroup, SessionRecord};
use store::{MacState, PairedMac};

use fleet_support::document_answers::plan_recorded;
use fleet_support::session_host::{rig_placing, Rig};
use fleet_support::share::{job_in, project, shared};

const WORK: &str = "mac-work";
const THEIR_JOB: &str = "01WORKJOB";
const THEIRS: &str = "Move the store tables";
/// A path the other Mac's plan works, and this Mac's `plan_recorded` names.
const PLACE: &str = "crates/store";

/// Mac `WORK`, named Work, paired and asleep since `asleep_since` where given.
async fn paired(rig: &Rig, asleep_since: Option<i64>) {
    let mac = PairedMac {
        id: WORK.into(),
        name: "Work".into(),
        colour: "teal".into(),
        address: "https://work.example".into(),
        public_key: Some(vec![1]),
        build: None,
        paired_at: 1,
        state: MacState::Linked,
        back_code: None,
        last_heard_at: None,
        asleep_since,
        why: asleep_since.map(|_| "Work stopped answering".into()),
        wire: None,
        built_at: None,
        source: None,
        pin: None,
    };
    rig.fleet.store().lock().await.keep_mac(&mac).expect("paired");
}

/// Work's live Job in this repository, its plan working `PLACE`, shaped as this Mac's `template`.
fn theirs(template: &SessionRecord) -> SessionRecord {
    let mut record = template.clone();
    record.id = SessionId::carried(THEIR_JOB);
    record.title = Some(THEIRS.into());
    record.plan = Some(SessionPlan {
        sketches: Vec::new(),
        version: 1,
        headline: None,
        you_see: None,
        summary: "The store keeps the Mac rows.".into(),
        recorded_at: template.started_at.clone(),
        approved: true,
        approved_at: None,
        set_aside_at: None,
        scope: vec![PLACE.into()],
        groups: vec![SessionPlanGroup {
            sketches: Vec::new(),
            id: "g1".into(),
            agent: "rust-engineer".into(),
            title: "Store".into(),
            gives: None,
            look: None,
            preview: false,
            rounds: 0,
            paths: vec![PLACE.into()],
            tasks: Vec::new(),
            issue: None,
            worked_at: None,
            lands_in: Default::default(),
            own_job: false,
            gate: Default::default(),
            gate_closed: None,
            gate_checks: None,
            questions: Vec::new(),
            decisions: Vec::new(),
        }],
        changes: None,
        sketch: None,
        held_by: Vec::new(),
        held: None,
        other_macs: Vec::new(),
    });
    record
}

/// Work's Job held here, as its Gateway hands it in, and this Mac's own Job in a shared project.
async fn held_from_work(rig: &Rig) -> SessionId {
    let shop = project(rig, "Shop").await;
    shared(rig, &shop, true).await;
    let mine = job_in(rig, Some(&shop)).await;
    let template = Arc::clone(&rig.fleet).get_session(mine.clone()).await.expect("the Job").session;
    rig.fleet.hold_other_mac_sessions(OtherMacSessions { mac: WORK.into(), sessions: vec![theirs(&template)] }).await.expect("held");
    mine
}

#[tokio::test]
async fn a_plan_meeting_another_macs_plan_carries_it_and_never_sends_it_back_out() {
    let rig = rig_placing(None);
    paired(&rig, None).await;
    let mine = held_from_work(&rig).await;

    plan_recorded(&rig, &mine).await;

    let plan = Arc::clone(&rig.fleet).get_session(mine.clone()).await.expect("the Job").session.plan.expect("a plan");
    let met: Vec<(&str, &str, &str, Vec<&str>)> =
        plan.other_macs.iter().map(|one| (one.mac.as_str(), one.session_id.as_str(), one.title.as_str(), one.paths.iter().map(String::as_str).collect())).collect();
    assert_eq!(met, [(WORK, THEIR_JOB, THEIRS, vec![PLACE])]);
    let sent = rig.fleet.share_sessions().await.expect("shared").sessions;
    assert!(sent.iter().any(|one| one.id == mine && one.plan.is_some()), "this Mac's Job and its plan go out");
    assert!(sent.iter().filter_map(|one| one.plan.as_ref()).all(|plan| plan.other_macs.is_empty()), "it names Jobs as this Mac sees them");
}

/// Work's Job with only what a plan is weighed on. Every other field of a whole row is left out, as a Mac on another
/// build may send.
fn weighed_alone(manifest: &str) -> String {
    format!(r#"{{"id":"{THEIR_JOB}","title":"{THEIRS}","state":"live","manifest_id":"{manifest}","plan":{{"groups":[{{"paths":["{PLACE}"]}}]}}}}"#)
}

/// Each row this Mac draws read every row Work shares, whole, so the store lock was held for seconds.
/// The overlap now reads only its own fields.
#[tokio::test]
async fn a_plan_meets_another_macs_row_read_for_its_plan_alone() {
    let rig = rig_placing(None);
    paired(&rig, None).await;
    let mine = held_from_work(&rig).await;
    {
        let mut store = rig.fleet.store().lock().await;
        let manifest = store.session(mine.as_str()).expect("read").expect("kept").manifest_id.expect("a project");
        store.keep_from_mac(store::FromMac::Sessions, WORK, THEIR_JOB, &weighed_alone(&manifest)).expect("kept");
    }

    plan_recorded(&rig, &mine).await;

    let plan = Arc::clone(&rig.fleet).get_session(mine).await.expect("the Job").session.plan.expect("a plan");
    let met: Vec<(&str, &str, &str, Vec<&str>)> =
        plan.other_macs.iter().map(|one| (one.mac.as_str(), one.session_id.as_str(), one.title.as_str(), one.paths.iter().map(String::as_str).collect())).collect();
    assert_eq!(met, [(WORK, THEIR_JOB, THEIRS, vec![PLACE])]);
}

#[tokio::test]
async fn a_plan_meets_nothing_from_a_mac_asleep_past_two_hours() {
    let rig = rig_placing(None);
    paired(&rig, Some(rig.fleet.unix_seconds() - 3 * 60 * 60)).await;
    let mine = held_from_work(&rig).await;

    plan_recorded(&rig, &mine).await;

    let plan = Arc::clone(&rig.fleet).get_session(mine).await.expect("the Job").session.plan.expect("a plan");
    assert!(plan.other_macs.is_empty(), "{:?}", plan.other_macs);
}
