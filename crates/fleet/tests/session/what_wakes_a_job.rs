//! The claim: **a Job wakes for his word, for work it started itself, and once after a crash. Everything else Fleet
//! says is a row for Bridge, and nine of those reach the Job at the head of its next turn.** The owner's page,
//! *What wakes a Job*, 10 Dec 2026. `docs/concepts/session/what-fleet-tells-a-job.md`.
//!
//! The quiet stop is `session_stops.rs`, the step stall `workflow/step_stalls.rs` and the write clash
//! `pull/clashing.rs`, beside the rigs each needs.

use std::sync::Arc;

use adapter_traits::{CallDetail, DroneEvent};
use api::{HostedSessions, Sessions, StandingRulesKept};
use ipc::{
    AddStandingRule, CloseSession, LiveWaitStanding, SessionId, SessionRow, SessionTurn, ShowWindow, SlotHolding, StartCondition, WaitOnJob,
    WorktreeSlot, WorktreesHeld,
};

use crate::session_pause::pause;
use fleet_support::session_host::{denied, eventually, rig_placing, Rig};

/// A Job whose one turn has ended, its process alive and idle.
async fn idle(rig: &Rig) -> SessionId {
    let id = rig.start().await;
    rig.send(&id, "go").await;
    rig.stand_in.init(0);
    rig.stand_in.finishes(0, "It is written.");
    eventually(|| async { rig.turn(&id).await == SessionTurn::Idle }).await;
    id
}

fn sent(rig: &Rig, index: usize) -> Vec<String> {
    rig.stand_in.process(index).sent.lock().unwrap().clone()
}

fn notices(rows: &[SessionRow], notice: &str) -> Vec<String> {
    rows.iter()
        .filter_map(|row| match row {
            SessionRow::Message { notice: Some(word), text, .. } if word == notice => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// Main moving is not the Job's work: the row is written, and no line reaches its agent.
#[tokio::test]
async fn an_idle_job_whose_slot_falls_behind_main_gets_a_row_and_is_not_woken() {
    let rig = rig_placing(None);
    let id = idle(&rig).await;
    let before = sent(&rig, 0).len();
    let slot = WorktreeSlot {
        manifest_id: rig.manifest.clone(),
        slot: 3,
        path: format!("{}/.armada/slots/slot-3", rig.root),
        held: SlotHolding::HostedSession { session_id: id.as_str().to_string(), session_title: None },
        base: "main".into(),
        branch: Some("armada/x".into()),
        since: None,
        warm: false,
        behind: Some(684),
        ahead: Some(1),
        closed: false,
        stranded: None,
        rescue: None,
    };

    rig.fleet.behind_bays_told(&WorktreesHeld { slots: vec![slot] }).await;

    let rows = notices(&rig.rows(&id).await, "behind_base");
    assert_eq!(rows, ["slot-3 (branch armada/x) is 684 commits behind main."], "the row is written");
    assert_eq!(sent(&rig, 0).len(), before, "no line reached the agent: {:?}", sent(&rig, 0));
    assert_eq!(rig.stand_in.starts().len(), 1, "and no process was started for it");
    assert_eq!(rig.turn(&id).await, SessionTurn::Idle);
}

/// A standing rule is one of the nine: a row now, and the head of the turn his next message starts.
#[tokio::test]
async fn a_standing_rule_reaches_an_idle_job_at_the_head_of_its_next_turn_and_starts_none() {
    let rig = rig_placing(None);
    let id = idle(&rig).await;
    let before = sent(&rig, 0).len();
    rig.fleet.add_standing_rule(AddStandingRule { text: "Say what you decided.".into(), added_by: None }).await.expect("kept");

    rig.fleet.standing_rules_told().await;

    assert_eq!(notices(&rig.rows(&id).await, "standing_rule").len(), 1, "the row is written");
    assert_eq!(sent(&rig, 0).len(), before, "no turn was started for it: {:?}", sent(&rig, 0));
    assert_eq!(rig.turn(&id).await, SessionTurn::Idle);

    rig.send(&id, "Now the tests.").await;
    eventually(|| async { sent(&rig, 0).len() == before + 1 }).await;
    let turn = sent(&rig, 0).pop().expect("his message");
    for part in ["while you were idle", "Say what you decided.", "Now the tests."] {
        assert!(turn.contains(part), "{part}: {turn}");
    }
    let lead = turn.find("Say what you decided.").expect("the rule");
    assert!(lead < turn.find("Now the tests.").expect("his words"), "the rule rides the head of the turn: {turn}");
}

/// A wait the Job set is its own work, so the wait failing wakes it.
#[tokio::test]
async fn a_wait_that_can_no_longer_be_met_wakes_the_job_that_set_it() {
    let rig = rig_placing(None);
    fleet::after_following::keep_the_waiting(Arc::clone(&rig.fleet));
    let a = rig.start().await;
    rig.send(&a, "go").await;
    rig.stand_in.init(0);
    let b = rig.start().await;
    let wait = WaitOnJob { session_id: Some(a.clone()), on: b.as_str().to_string(), condition: StartCondition::PrPushed };
    Arc::clone(&rig.fleet).wait_on_job(None, wait).await.expect("set");
    let walk = ShowWindow { url: "http://localhost:5173/walk".into(), title: None, session_id: Some(a.clone()), variations: Vec::new(), ..Default::default() };
    rig.fleet.show_window(None, walk).await.expect("shown");
    rig.stand_in.finishes(0, "Look at this.");
    eventually(|| async {
        let row = Arc::clone(&rig.fleet).get_session(a.clone()).await.expect("read").session;
        row.live_wait.as_ref().map(|wait| wait.standing) == Some(LiveWaitStanding::HeldForWalk)
    })
    .await;
    let before = sent(&rig, 0).len();

    Arc::clone(&rig.fleet).close_session(CloseSession { session_id: b.clone() }).await.expect("closed");

    eventually(|| async { sent(&rig, 0).iter().skip(before).any(|line| line.contains("Its wait can no longer be met")) }).await;
}

/// A message the Job sent another Job is its own work, so its refusal wakes the sender.
#[tokio::test]
async fn a_message_to_a_paused_job_that_is_refused_wakes_its_sender() {
    let rig = rig_placing(None);
    let sender = rig.start().await;
    rig.send(&sender, "hello").await;
    rig.stand_in.init(0);
    let id = rig.start().await;
    rig.started_from(&sender, &id).await;
    rig.send(&id, "change a file").await;
    rig.stand_in.init(1);
    let path = format!("{}/src/lib.rs", rig.root);
    assert!(denied(&rig.gate(&id, "Edit", &format!(r#"{{"file_path":"{path}"}}"#)).await));
    rig.fleet.pause_session(pause(&id)).await.expect("paused");
    let before = sent(&rig, 0).len();

    rig.stand_in.says(
        0,
        vec![DroneEvent::Called {
            tool: "SendMessage".into(),
            call: "toolu_1".into(),
            detail: CallDetail::of(&format!("to {}: please review", fleet::session_host::address_of(id.as_str()))),
        }],
    );

    eventually(|| async { sent(&rig, 0).iter().skip(before).any(|line| line.contains("that Job is paused")) }).await;
}
