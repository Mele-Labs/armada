//! The claim, written before the code: **a Job never starts its successor on its own; the owner
//! presses Carry on on Fleet's handoff card, and then a fresh Job, not a copy of the conversation,
//! takes the old one's place.** The Context rule raises one card with the Job's context, the limit and
//! three figures to be reminded at, and tells the Job nothing. One press answers it, and only Carry on
//! reaches the Job, asking it for its brief. The new Job is started first and told the handoff and the
//! brief; the old Job's ledger is handed to it with `release_session_holds` and its
//! target, and only then is the old Job ended. A hand that fails at any step leaves the old Job live
//! as it was and exactly one Job live, records `handoff_failed` with the reason, and the owner's Retry
//! runs it again. `docs/concepts/session/a-handed-off-job.md`.

use std::sync::Arc;
use std::time::Duration;

use api::{HostedSessions, Sessions};
use ipc::{
    AnswerWaiting, AttachmentState, DismissWaiting, HandoffPick, RetryHandoff,
    SessionId, SessionState, StartSession, WaitingSource, HANDOFF_STAY, HANDOFF_YES,
};

use fleet_support::agent_starts::{kind, rig};
use fleet_support::session_host::eventually;
use fleet::session_host::Process;
#[allow(unused_imports)]
use fleet_support::session_handoff::*;


#[tokio::test]
async fn the_owners_yes_starts_a_fresh_job_with_the_brief_hands_it_the_ledger_and_ends_the_old_one() {
    let rig = rig(None);
    let (old, _) = rig.an_agent_that_has_spoken().await;
    holding_a_pull_request(&rig, &old).await;
    // Auto land chosen on the Job (armada-di91: a hand lost it, and a green pull request sat unmerged).
    {
        let mut store = rig.fleet.store().lock().await;
        let mut hosting = store.hosting(old.as_str()).unwrap().expect("hosted");
        hosting.auto_land = true;
        store.keep_hosting(&hosting).unwrap();
        // What the Job froze at its start, which the layers no longer say.
        let frozen = store::KeptValue { key: "pr_mode".into(), value: Some("draft".into()), layer: "project".into() };
        store.keep_job_values(old.as_str(), &[frozen]).unwrap();
    }

    let before = told_to(&rig, &old).len();
    asked_and_answered(&rig, &old, HANDOFF_YES).await;

    assert_eq!(told_to(&rig, &old).len(), before, "the old Job is told nothing: its process is ended");
    assert_eq!(live(&all_of(&rig).await), 1, "exactly one live job");
    let made = others(&rig, &old).await;
    assert_eq!(made.len(), 1, "one successor");
    let new = &made[0];
    assert_eq!(new.state, SessionState::Live);
    let old_record = rig.record(&old).await;
    assert_eq!(old_record.title, new.title, "the title carries");
    assert_eq!(kind(new, "replaces").map(|one| one.target.as_str()), Some(old.as_str()));
    assert_eq!(kind(&old_record, "replaced_by").map(|one| one.target.as_str()), Some(new.id.as_str()));
    assert_eq!(standing(new, "pr"), vec!["2430"], "the ledger moved to the new job");
    assert!(standing(&old_record, "pr").is_empty(), "and the old job keeps none");
    assert!(kind(new, "forked_from").is_none(), "not a fork: the conversation is not carried");
    assert!(new.auto_land, "Auto land carries: to the owner it is the same Job");
    let carried = rig.fleet.store().lock().await.job_values(new.id.as_str()).unwrap();
    assert_eq!(
        carried.iter().find(|one| one.key == "pr_mode").map(|one| (one.value.as_deref(), one.layer.as_str())),
        Some((Some("draft"), "project")),
        "the values it froze carry, and are not frozen again from the layers as they stand now"
    );
    assert_eq!(old_record.state, SessionState::Ended, "the old job is ended last");
    assert!(standing(&old_record, "handoff_starting").is_empty());
    assert!(kind(&old_record, "handoff_failed").is_none());

    // Nobody writes: it starts on its own, told the handoff and the brief, and copies nothing.
    let start = start_of(&rig, &new.id).await;
    assert!(start.forking.is_none() && start.fork_cut.is_none(), "no fork of the old thread");
    let told = start.note.expect("a note");
    assert!(told.contains("You are a new job"), "{told}");
    assert!(told.contains("The fix is on branch fix/reader. The lint run is open."), "the brief: {told}");
    assert!(told.contains("Handoff from The agent") && told.contains("Pull request #2430"), "the composed context: {told}");
    assert!(told.contains("Agent: Fixed."), "the last of the thread: {told}");
    let first = rig.stand_in.process_of(new.id.as_str()).unwrap().sent.lock().unwrap().join("\n");
    assert!(first.contains("Carry on with the work of the job you took the place of"), "its first turn: {first}");
}

#[tokio::test]
async fn the_new_job_keeps_the_old_ones_plan_and_the_gates_it_closed() {
    let rig = rig(None);
    let (old, _) = rig.an_agent_that_has_spoken().await;
    let first = "2026-11-23T00:56:35.032Z";
    let approved = store::KeptGate {
        group_id: "g1".into(),
        gate: "document_approved".into(),
        version: 0,
        closed_at: "2026-11-23T00:57:20.490Z".into(),
        fact: "You approved the design, revision 13".into(),
        source: "document:design.html@13".into(),
        commit: None,
        already_red: Vec::new(),
        skipped: false,
    };
    {
        let design = ipc::PlanGroupInput {
            gate: ipc::PlanGate::DocumentApproved,
            ..fleet_support::session_plan::group(None, "Draft and present", "docs-writer", &[".armada/documents"], &[(None, "Write the page")])
        };
        let plan = fleet::plan_record::recorded(None, &[design], None, Vec::new(), None, false, "You get a page.".into(), first);
        let mut store = rig.fleet.store().lock().await;
        store.keep_session_plan(old.as_str(), &plan).unwrap();
        store.close_session_gate(old.as_str(), &approved).unwrap();
    }

    asked_and_answered(&rig, &old, HANDOFF_YES).await;

    let new = others(&rig, &old).await.remove(0);
    let store = rig.fleet.store().lock().await;
    let plan = store.session_plan(new.id.as_str()).unwrap().expect("the plan came with it");
    assert_eq!(plan.recorded_at, first, "first recorded when the old Job recorded it, which a gate counts facts from");
    assert_eq!(store.session_gates(new.id.as_str()).unwrap(), [approved], "what he approved stays approved");
}

#[tokio::test]
async fn staying_starts_nothing_changes_nothing_and_sends_the_agent_nothing() {
    let rig = rig(None);
    let (old, _) = rig.an_agent_that_has_spoken().await;
    holding_a_pull_request(&rig, &old).await;
    let before = told_to(&rig, &old).len();

    asked_and_answered(&rig, &old, HANDOFF_STAY).await;

    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(told_to(&rig, &old).len(), before, "no word to the agent, so no prose follows");
    assert!(others(&rig, &old).await.is_empty());
    let old_record = rig.record(&old).await;
    assert_eq!(old_record.state, SessionState::Live);
    assert_eq!(standing(&old_record, "pr"), vec!["2430"]);
    assert!(kind(&old_record, "replaced_by").is_none());
}

#[tokio::test]
async fn a_new_job_that_does_not_start_leaves_the_old_one_as_it_was_and_records_the_failure() {
    let rig = rig(None);
    let (old, _) = rig.an_agent_that_has_spoken().await;
    holding_a_pull_request(&rig, &old).await;
    breaking(Some("start"));

    asked_and_answered(&rig, &old, HANDOFF_YES).await;
    breaking(None);

    assert!(others(&rig, &old).await.is_empty(), "no successor");
    let old_record = rig.record(&old).await;
    assert_eq!(old_record.state, SessionState::Live);
    assert_eq!(standing(&old_record, "pr"), vec!["2430"], "nothing moved");
    assert!(kind(&old_record, "replaced_by").is_none());
    assert_eq!(standing(&old_record, "handoff_failed").len(), 1, "the failure is a fact on the ledger");
    let reason = kind(&old_record, "handoff_failed").unwrap().detail.get("reason").cloned().unwrap();
    assert!(reason.starts_with("new job did not start"), "a bare fact, lowercase: {reason}");
    assert!(standing(&old_record, "handoff_starting").is_empty());
    assert!(old_record.hosted.as_ref().unwrap().asked.is_none(), "no second call is raised");
}

#[tokio::test]
async fn a_failure_after_the_new_job_is_up_leaves_exactly_one_live_job_and_the_ledger_where_it_was() {
    let rig = rig(None);
    let (old, _) = rig.an_agent_that_has_spoken().await;
    holding_a_pull_request(&rig, &old).await;
    breaking(Some("close"));

    asked_and_answered(&rig, &old, HANDOFF_YES).await;
    breaking(None);

    assert_eq!(live(&all_of(&rig).await), 1, "one live job: the old one");
    let old_record = rig.record(&old).await;
    assert_eq!(old_record.state, SessionState::Live);
    assert_eq!(standing(&old_record, "pr"), vec!["2430"], "the ledger came back");
    let made = others(&rig, &old).await;
    assert_eq!(made.len(), 1, "the new job was started");
    assert_eq!(made[0].state, SessionState::Ended, "and closed");
    assert!(standing(&made[0], "pr").is_empty());
    let spent = |record: &ipc::SessionRecord, link: &str| {
        record.attachments.iter().any(|one| one.kind == link && one.state == AttachmentState::Spent)
    };
    assert!(!spent(&old_record, "replaced_by") && !spent(&made[0], "replaces"), "no link stands");
    assert_eq!(standing(&old_record, "handoff_failed").len(), 1);
}

#[tokio::test]
async fn retry_after_a_failure_succeeds_and_gives_back_the_failed_row() {
    let rig = rig(None);
    let (old, _) = rig.an_agent_that_has_spoken().await;
    holding_a_pull_request(&rig, &old).await;
    breaking(Some("close"));
    asked_and_answered(&rig, &old, HANDOFF_YES).await;

    // Retry while it still fails: a fresh row replaces the old one, and one job is live.
    let again = Arc::clone(&rig.fleet).retry_handoff(RetryHandoff { session_id: old.clone() }).await;
    assert!(again.is_err(), "still failing");
    assert_eq!(standing(&rig.record(&old).await, "handoff_failed").len(), 1, "a fresh row replaces it");
    assert_eq!(live(&all_of(&rig).await), 1);

    breaking(None);
    let new = Arc::clone(&rig.fleet).retry_handoff(RetryHandoff { session_id: old.clone() }).await.expect("retried");
    assert_eq!(new.state, SessionState::Live);
    assert_ne!(new.id, old);
    let old_record = rig.record(&old).await;
    assert_eq!(old_record.state, SessionState::Ended);
    assert!(standing(&old_record, "handoff_failed").is_empty(), "the failed row is given back");
    assert_eq!(standing(&rig.record(&new.id).await, "pr"), vec!["2430"]);
    assert_eq!(kind(&old_record, "replaced_by").map(|one| one.target.as_str()), Some(new.id.as_str()));
    assert_eq!(live(&all_of(&rig).await), 1, "one live job: the new one");

    // The brief the card carried survived the failures and reached the retried job.
    let told = start_of(&rig, &new.id).await.note.expect("a note");
    assert!(told.contains("The fix is on branch fix/reader."), "{told}");
}

#[tokio::test]
async fn retry_where_no_hand_off_failed_is_refused() {
    let rig = rig(None);
    let (old, _) = rig.an_agent_that_has_spoken().await;

    let refused = Arc::clone(&rig.fleet).retry_handoff(RetryHandoff { session_id: old.clone() }).await;

    assert!(matches!(refused, Err(api::Refusal::IllegalMove(_))), "{refused:?}");
    assert!(others(&rig, &old).await.is_empty());
}

#[tokio::test]
async fn a_hand_left_standing_at_boot_is_rolled_back_to_one_live_job_with_handoff_failed() {
    rolled_back_at_boot(true).await;
}

#[tokio::test]
async fn a_hand_an_older_fleet_left_standing_at_boot_finds_its_new_job_and_is_rolled_back() {
    rolled_back_at_boot(false).await;
}

#[tokio::test]
async fn the_trip_raises_one_card_with_no_brief_and_tells_the_job_nothing() {
    let rig = rig(None);
    let (old, _) = rig.an_agent_that_has_spoken().await;
    let before = told_to(&rig, &old).len();

    told_at_312k(&rig, &old).await;

    let rows = cards(&rig, &old).await;
    let [ipc::SessionRow::Handoff { id, tokens, limit, brief, remind_at, answer, .. }] = rows.as_slice() else { panic!("one card: {rows:?}") };
    assert_eq!((*tokens, *limit), (312_000, 300_000));
    assert!(brief.is_empty(), "the Job wrote no brief: {brief}");
    assert_eq!(remind_at, &[400_000, 450_000, 500_000]);
    assert!(answer.is_none());
    let card = card_of(&rig, &old).await;
    assert_eq!(card.id, format!("handoff:{id}"));
    assert_eq!(card.text, "Carry on in a new Job?");
    assert!(fleet_said(&rig, &old, "Context is").await.is_empty(), "no line in the thread");
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(told_to(&rig, &old).len(), before, "the agent is sent nothing: {:?}", told_to(&rig, &old));
    assert!(rig.record(&old).await.hosted.unwrap().asked.is_none(), "no question card");
    let refused = brief_sent(&rig, &old, BRIEF).await;
    assert!(format!("{refused:?}").contains("fleet.handoff_not_asked"), "and no brief is asked for: {refused:?}");
}

#[tokio::test]
async fn carry_on_on_a_card_with_no_brief_asks_the_job_for_one_and_hands_on_with_its_reply() {
    let rig = rig(None);
    let (old, _) = rig.an_agent_that_has_spoken().await;
    holding_a_pull_request(&rig, &old).await;
    told_at_312k(&rig, &old).await;
    assert!(fleet_said(&rig, &old, "Reply with your brief").await.is_empty(), "nothing asked before his press");

    pressed(&rig, &old, HANDOFF_YES).await;

    eventually(|| async { !fleet_said(&rig, &old, "Reply with your brief").await.is_empty() }).await;
    rig.stand_in.finishes(0, BRIEF);
    eventually(|| async { rig.record(&old).await.state == SessionState::Ended }).await;
    eventually(|| async { standing(&rig.record(&old).await, "handoff_starting").is_empty() }).await;
    let made = others(&rig, &old).await;
    assert_eq!(made.len(), 1, "one successor");
    assert_eq!(live(&all_of(&rig).await), 1, "exactly one live job");
    let told = start_of(&rig, &made[0].id).await.note.expect("a note");
    assert!(told.contains(BRIEF), "the brief it replied: {told}");
}

#[tokio::test]
async fn a_brief_raises_one_card_with_the_figure_the_limit_and_the_ladder() {
    let rig = rig(None);
    let (old, _) = rig.an_agent_that_has_spoken().await;
    asked_at_312k(&rig, &old).await;

    let record = brief_sent(&rig, &old, &format!("  {BRIEF}\n")).await.expect("the card");

    let rows: Vec<ipc::SessionRow> = rig.rows(&old).await.into_iter().filter(|row| matches!(row, ipc::SessionRow::Handoff { .. })).collect();
    let [ipc::SessionRow::Handoff { id, tokens, limit, brief, remind_at, answer, .. }] = rows.as_slice() else { panic!("one card: {rows:?}") };
    assert_eq!((*tokens, *limit), (312_000, 300_000));
    assert_eq!(brief, BRIEF, "trimmed");
    assert_eq!(remind_at, &[400_000, 450_000, 500_000]);
    assert!(answer.is_none());
    let card = card_of(&rig, &old).await;
    assert_eq!(card.id, format!("handoff:{id}"));
    assert_eq!(card.text, "Carry on in a new Job?");
    assert_eq!(card.act.as_ref().map(|act| act.kind), Some(ipc::WaitingActKind::Answer));
    let labels: Vec<&str> = card.options.iter().map(|one| one.label.as_str()).collect();
    assert_eq!(labels, ["Carry on in a new Job", "Stay here", "Don't ask again", "Remind at 400k", "Remind at 450k", "Remind at 500k"]);
    assert_eq!(record.waiting_for.iter().filter(|one| one.source == WaitingSource::Handoff).count(), 1);
    assert!(record.hosted.unwrap().asked.is_none(), "no question card");

    let again = brief_sent(&rig, &old, BRIEF).await;
    assert!(again.is_err(), "one brief for one telling: {again:?}");
}

#[tokio::test]
async fn handoff_brief_is_refused_when_fleet_did_not_ask_and_when_it_is_empty() {
    let rig = rig(None);
    let (old, _) = rig.an_agent_that_has_spoken().await;

    let refused = brief_sent(&rig, &old, BRIEF).await;
    assert!(format!("{refused:?}").contains("fleet.handoff_not_asked"), "{refused:?}");
    assert!(rig.rows(&old).await.iter().all(|row| !matches!(row, ipc::SessionRow::Handoff { .. })), "nothing kept");

    asked_at_312k(&rig, &old).await;
    let empty = brief_sent(&rig, &old, "  \n ").await;
    assert!(format!("{empty:?}").contains("fleet.handoff_brief_empty"), "{empty:?}");
    brief_sent(&rig, &old, BRIEF).await.expect("an empty brief spends nothing");
}

#[tokio::test]
async fn carry_on_on_the_card_starts_a_successor_carrying_the_brief() {
    let rig = rig(None);
    let (old, _) = rig.an_agent_that_has_spoken().await;
    holding_a_pull_request(&rig, &old).await;
    asked_at_312k(&rig, &old).await;
    brief_sent(&rig, &old, BRIEF).await.expect("the card");

    pressed(&rig, &old, HANDOFF_YES).await;

    eventually(|| async { rig.record(&old).await.state == SessionState::Ended }).await;
    eventually(|| async { standing(&rig.record(&old).await, "handoff_starting").is_empty() }).await;
    let made = others(&rig, &old).await;
    assert_eq!(made.len(), 1, "one successor");
    assert_eq!(live(&all_of(&rig).await), 1, "exactly one live job");
    assert_eq!(standing(&made[0], "pr"), vec!["2430"], "the ledger moved");
    let told = start_of(&rig, &made[0].id).await.note.expect("a note");
    assert!(told.contains(BRIEF), "the card's brief: {told}");
    let answered = rig.rows(&old).await.into_iter().find_map(|row| match row {
        ipc::SessionRow::Handoff { answer, .. } => answer,
        _ => None,
    });
    assert_eq!(answered, Some(HandoffPick::CarryOn));
}

#[tokio::test]
async fn dont_ask_again_is_kept_and_the_next_trip_raises_nothing() {
    let rig = rig(None);
    let (old, _) = rig.an_agent_that_has_spoken().await;
    told_at_312k(&rig, &old).await;
    let before = told_to(&rig, &old).len();

    let record = pressed(&rig, &old, ipc::HANDOFF_QUIET).await;

    assert!(kind(&record, "handoff_quiet").is_some(), "the owner's answer is a fact on the Job's ledger");
    assert!(record.waiting_for.iter().all(|one| one.source != WaitingSource::Handoff), "the card is answered");
    assert!(others(&rig, &old).await.is_empty(), "nothing started");
    assert_eq!(told_to(&rig, &old).len(), before, "the agent is sent nothing");
    // Under the line, then over it again: his answer keeps it quiet.
    turn_heard(&rig, &old, 1, 80_000).await;
    turn_heard(&rig, &old, 45, 340_000).await;
    turn_heard(&rig, &old, 46, 700_000).await;
    assert_eq!(cards(&rig, &old).await.len(), 1, "never raised again");

    // Another Job is told as before: the answer was this Job's alone.
    let other = rig
        .fleet
        .start_session(StartSession {
            harness: None,
            project: None,
            manifest_id: rig.manifest.clone(),
            title: Some("Another".into()),
            model: None,
            effort: None,
            mode: None,
            root: None,
            fork: None,
            request: None,
            after: None,
            held: false,
            project_rows: Vec::new(),
            on_your_words: None,
            workflow: None,
        })
        .await
        .expect("started")
        .id;
    turn_heard(&rig, &other, 0, 312_000).await;
    assert_eq!(cards(&rig, &other).await.len(), 1);
}

#[tokio::test]
async fn remind_at_keeps_the_figure_in_one_press_and_the_card_is_raised_again_past_it() {
    let rig = rig(None);
    let (old, _) = rig.an_agent_that_has_spoken().await;
    told_at_312k(&rig, &old).await;
    let before = told_to(&rig, &old).len();

    let record = pressed(&rig, &old, "Remind at 450k").await;

    assert_eq!(standing(&record, "handoff_remind_at"), vec!["450000"], "the figure is kept on the ledger");
    assert!(record.waiting_for.iter().all(|one| one.source != WaitingSource::Handoff), "no second question");
    assert!(record.hosted.as_ref().unwrap().asked.is_none(), "no question card either");
    assert_eq!(told_to(&rig, &old).len(), before, "the agent is sent nothing");

    turn_heard(&rig, &old, 1, 440_000).await;
    assert_eq!(cards(&rig, &old).await.len(), 1, "under the figure: not raised");
    turn_heard(&rig, &old, 2, 462_000).await;
    let raised = cards(&rig, &old).await;
    assert_eq!(raised.len(), 2, "past it: raised again {raised:?}");
    assert!(matches!(&raised[1], ipc::SessionRow::Handoff { tokens: 462_000, answer: None, .. }), "{:?}", raised[1]);
    assert!(standing(&rig.record(&old).await, "handoff_remind_at").is_empty(), "the reminder is spent");
    assert_eq!(told_to(&rig, &old).len(), before, "the agent is still sent nothing");
    let card = card_of(&rig, &old).await;
    let labels: Vec<&str> = card.options[3..].iter().map(|one| one.label.as_str()).collect();
    assert_eq!(labels, ["Remind at 500k", "Remind at 550k", "Remind at 600k"]);
}

#[tokio::test]
async fn dismissing_the_card_is_stay() {
    let rig = rig(None);
    let (old, _) = rig.an_agent_that_has_spoken().await;
    told_at_312k(&rig, &old).await;
    let before = told_to(&rig, &old).len();
    let card = card_of(&rig, &old).await;

    let record = Arc::clone(&rig.fleet)
        .dismiss_waiting(DismissWaiting { session_id: old.clone(), item_id: card.id, reason: None, misread: false })
        .await
        .expect("dismissed");

    assert!(record.waiting_for.iter().all(|one| one.source != WaitingSource::Handoff), "{:?}", record.waiting_for);
    assert!(kind(&record, "handoff_quiet").is_none() && kind(&record, "handoff_remind_at").is_none(), "nothing kept");
    assert_eq!(record.state, SessionState::Live);
    assert!(others(&rig, &old).await.is_empty(), "nothing started");
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(told_to(&rig, &old).len(), before, "the agent is sent nothing");
    let answered = rig.rows(&old).await.into_iter().find_map(|row| match row {
        ipc::SessionRow::Handoff { answer, .. } => answer,
        _ => None,
    });
    assert_eq!(answered, Some(HandoffPick::Stay));
}

#[tokio::test]
async fn set_to_never_no_job_is_told() {
    let rig = rig(None);
    let (old, _) = rig.an_agent_that_has_spoken().await;
    handoff_set(&rig, "never").await;

    turn_heard(&rig, &old, 0, 312_000).await;

    assert!(cards(&rig, &old).await.is_empty(), "no card");
    assert!(fleet_said(&rig, &old, "Reply with your brief").await.is_empty());
    assert!(others(&rig, &old).await.is_empty());
}

#[tokio::test]
async fn set_to_carry_on_automatically_the_job_is_asked_its_brief_and_handed_on_once_with_no_card() {
    let rig = rig(None);
    let (old, _) = rig.an_agent_that_has_spoken().await;
    holding_a_pull_request(&rig, &old).await;
    handoff_set(&rig, "carry on automatically").await;

    turn_heard(&rig, &old, 0, 312_000).await;

    assert!(cards(&rig, &old).await.is_empty(), "no card is raised");
    eventually(|| async { !fleet_said(&rig, &old, "Reply with your brief").await.is_empty() }).await;
    assert!(rig.record(&old).await.hosted.unwrap().asked.is_none(), "no card");
    rig.stand_in.finishes(0, "The fix is on branch fix/reader. The lint run is open.");

    eventually(|| async { rig.record(&old).await.state == SessionState::Ended }).await;
    eventually(|| async { standing(&rig.record(&old).await, "handoff_starting").is_empty() }).await;
    let made = others(&rig, &old).await;
    assert_eq!(made.len(), 1, "one successor");
    assert_eq!(live(&all_of(&rig).await), 1, "exactly one live job");
    assert_eq!(standing(&made[0], "pr"), vec!["2430"], "the ledger moved");
    let told = start_of(&rig, &made[0].id).await.note.expect("a note");
    assert!(told.contains("The fix is on branch fix/reader. The lint run is open."), "the brief it replied: {told}");

    // The old Job's later turns start nothing more.
    turn_heard(&rig, &old, 45, 340_000).await;
    turn_heard(&rig, &old, 46, 360_000).await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(others(&rig, &old).await.len(), 1, "handed on once");
    assert_eq!(live(&all_of(&rig).await), 1);
}

#[tokio::test]
async fn every_kept_question_stays_open_after_a_later_one_is_kept_and_the_owner_types() {
    let rig = rig(None);
    let (id, _) = rig.an_agent_that_has_spoken().await;
    kept_for_a_walk(&rig, &id).await;
    kept_ask(&rig, &id, OTHER_ASK, "Which night?").await;
    rig.send(&id, "There is no question waiting for me").await;

    let open = fleet::session_host::handoff_answers::lapsed_question(&rig.rows(&id).await).expect("both stay open");
    let asked: Vec<&str> = open.iter().map(|one| one.question.as_str()).collect();
    assert_eq!(asked, ["Carry on in a new Job?", "Which night?"]);
}

/// The claim of armada-3903: **a Job handed on for context takes over the original's links.** The Job
/// that started the original is told it was handed on and to which Job, follows the successor under
/// the same plan group, and hears the successor's merge and its end. 30 Oct 2026: a parent heard only
/// that its child ended, started a duplicate, and watched the successor's pull request itself.
#[tokio::test]
async fn a_linked_job_handed_on_passes_its_link_and_the_parent_follows_the_successor() {
    let rig = rig(None);
    // The child asks from process 0, as every hand here does; its parent is started after it.
    let (child, _) = rig.an_agent_that_has_spoken().await;
    fleet::linked_following::keep_the_linked(Arc::clone(&rig.fleet));
    let parent = rig
        .fleet
        .start_session(StartSession {
            harness: None,
            project: None,
            manifest_id: rig.manifest.clone(),
            title: Some("The planner".into()),
            model: None,
            effort: None,
            mode: None,
            root: None,
            fork: None,
            request: None,
            after: None,
            held: false,
            project_rows: Vec::new(),
            on_your_words: None,
            workflow: None,
        })
        .await
        .expect("started")
        .id;
    linked_under(&rig, &parent, &child, "g1").await;

    asked_and_answered(&rig, &child, HANDOFF_YES).await;

    let old = rig.record(&child).await;
    assert_eq!(old.state, SessionState::Ended);
    let new = SessionId::carried(&kind(&old, "replaced_by").expect("a successor").target);
    // Closing the old Job gives back the hand's mark, so the hand's last steps may still be running.
    until("the successor names the parent", || async { kind(&rig.record(&new).await, "started_by").is_some() }).await;
    let by = kind(&rig.record(&new).await, "started_by").cloned().unwrap();
    assert_eq!((by.target.as_str(), by.detail.get("group").map(String::as_str)), (parent.as_str(), Some("g1")));
    let to = rig
        .record(&parent)
        .await
        .attachments
        .into_iter()
        .find(|one| one.kind == "started_to" && one.state != AttachmentState::GivenBack)
        .expect("the parent names a child");
    assert_eq!(
        (to.target.as_str(), to.detail.get("group").map(String::as_str)),
        (new.as_str(), Some("g1")),
        "the successor is the group's newest link, which the group's row draws"
    );
    // **One child, not two**: the link to the old Job is given back, so every list of what the parent
    // started names the successor alone.
    until("the old link given back", || async {
        rig.record(&parent).await.attachments.iter().any(|one| one.kind == "started_to" && one.target == child.as_str() && one.state == AttachmentState::GivenBack)
    })
    .await;
    let links: Vec<(String, AttachmentState)> = rig
        .record(&parent)
        .await
        .attachments
        .iter()
        .filter(|one| one.kind == "started_to")
        .map(|one| (one.target.clone(), one.state))
        .collect();
    assert!(links.contains(&(child.as_str().to_string(), AttachmentState::GivenBack)), "{links:?}");
    assert_eq!(fleet::started_jobs::children_in(&rig.record(&parent).await.attachments), vec![new.as_str().to_string()]);

    let handed = format!("was handed on to a new Job ({}) for context. Plan group: g1.", new.as_str());
    until("told it was handed on", || async { parent_told(&rig, &parent, &handed) == 1 }).await;
    let row_of = |rows: Vec<(String, ipc::LinkedEvent)>, id: &SessionId| rows.into_iter().filter(|(one, _)| one == id.as_str()).map(|(_, event)| event).collect::<Vec<_>>();
    assert!(!row_of(rig.linked_rows(&parent, 1).await, &child).contains(&ipc::LinkedEvent::Done), "not told as a bare end");
    // The row names the Job it took the place of, so a reader draws the one row that started it.
    let replaced: Vec<Option<SessionId>> = rig
        .rows(&parent)
        .await
        .into_iter()
        .filter_map(|row| match row {
            ipc::SessionRow::Linked { session, replaces, .. } if session.id == new => Some(replaces),
            _ => None,
        })
        .collect();
    assert_eq!(replaced, vec![Some(child.clone())]);

    let merged = [("state".to_string(), "merged".to_string())].into();
    rig.report(&new, ipc::SessionFact::Attached { attachment: ipc::AttachmentReport { kind: "pr".into(), target: "3084".into(), detail: merged } }).await;
    rig.report(&new, ipc::SessionFact::Settled { attachment: ipc::AttachmentNamed { kind: "pr".into(), target: "3084".into() }, state: AttachmentState::Spent }).await;
    until("told the successor's merge", || async { parent_told(&rig, &parent, "had its pull request #3084 merged") == 1 }).await;

    Arc::clone(&rig.fleet).close_session(ipc::CloseSession { session_id: new.clone() }).await.expect("closed");
    let ended = format!("({}) ended.", new.as_str());
    until("told the successor's end", || async { parent_told(&rig, &parent, &ended) == 1 }).await;
    let events = row_of(rig.linked_rows(&parent, 3).await, &new);
    assert!(events.contains(&ipc::LinkedEvent::Merged) && events.contains(&ipc::LinkedEvent::Done), "{events:?}");
}

/// **The Jobs a parent started follow it when it hands on.** The links to its children stay on the Job that
/// ended, so the successor read none of them, could not end one, and the children showed as Jobs of nobody.
/// Read, not moved: the same holds for a hand made before this.
#[tokio::test]
async fn the_jobs_a_parent_started_follow_it_when_it_hands_on() {
    let peers = fleet_support::peer::Placing::nothing();
    peers.holding(1000, 50999, 12345);
    let rig = rig(Some(Arc::clone(&peers)));
    let (parent, _) = rig.an_agent_that_has_spoken().await;
    let mut children = Vec::new();
    for title in ["First", "Second"] {
        let held = Arc::clone(&rig.fleet).start_another_session(fleet_support::agent_starts::caller(), fleet_support::agent_starts::begins(&rig, title, "Read crates/reader.")).await.expect("held");
        children.push(held.session_id);
    }

    asked_and_answered(&rig, &parent, HANDOFF_YES).await;
    let new = SessionId::carried(&kind(&rig.record(&parent).await, "replaced_by").expect("a successor").target);
    until("the successor's process", || async { rig.stand_in.process_of(new.as_str()).is_some() }).await;
    // The successor's process holds the connection the successor's agent calls from.
    peers.holding(rig.stand_in.process_of(new.as_str()).expect("the successor's process").pid().expect("a pid"), 50998, 12345);
    let successor = Some(api::Caller::at("127.0.0.1:50998".parse().unwrap()));

    let read = Arc::clone(&rig.fleet).list_started_sessions(successor.clone()).await.expect("placed");
    let seen: Vec<(&str, &str)> = read.jobs.iter().map(|one| (one.summary.id.as_str(), one.started_by.as_str())).collect();
    assert_eq!(seen, [(children[0].as_str(), new.as_str()), (children[1].as_str(), new.as_str())], "both, started by the successor");

    let map = Arc::clone(&rig.fleet).get_job_map(new.clone()).await.expect("a map");
    assert!(map.nodes.len() == 2 && map.nodes.iter().all(|one| one.parent == new), "the successor's map holds both: {:?}", map.nodes);

    let ending = ipc::StartedCommand { session_id: children[0].clone(), act: ipc::StartedAct::End, why: Some("not needed".into()), condition: None, base: None, waits: Vec::new(), item_id: None, choice: None, text: None, model: None, effort: None, workflow: None, delivery: None };
    let answers = Arc::clone(&rig.fleet).command_started_sessions(successor, vec![ending]).await.expect("placed");
    assert!(answers[0].is_ok(), "an end on a child of the old Job is the successor's to give: {:?}", answers[0]);

    assert!(rig.fleet.started_tree(parent.as_str()).await.expect("read").is_empty(), "the Job that ended lists nothing");
    let by: Vec<String> = rig.record(&children[1]).await.attachments.iter().filter(|one| one.kind == "started_by").map(|one| one.target.clone()).collect();
    assert_eq!(by, [new.as_str().to_string()], "the child's own row names the Job that carries on");
}

/// The claim of armada-g7ql: **to him a hand is one Job, so the sketches he was deciding on go with it.**
/// A sketch he approved stays approved and stops asking; one still open keeps asking on the new Job; and
/// each sketch's revisions are copied under the new Job's own folder, where the next one follows them.
#[tokio::test]
async fn a_handed_on_job_keeps_an_answered_sketch_answered_and_an_open_one_asking() {
    let rig = rig(None);
    let (old, _) = rig.an_agent_that_has_spoken().await;
    let (settled, open) = ("Request flow", "Data path");
    let shown = rig.fleet.show_sketch(None, sketch_shown(&old, settled, "Does the flow read right?")).await.unwrap();
    rig.fleet.show_sketch(None, sketch_shown(&old, open, "Is the path the right one?")).await.unwrap();
    let drawn = shown.attachments.iter().find(|one| one.target == format!("sketch:{settled}")).unwrap().detail.get("drawn").cloned().expect("a drawing");
    let answer = ipc::AnswerSketch {
        session_id: old.clone(),
        sketch: format!("sketch:{settled}"),
        drawn,
        how: ipc::SketchHow::Approved,
        words: None,
        extras: Default::default(),
    };
    Arc::clone(&rig.fleet).answer_sketch(answer).await.unwrap();
    let before = rig.record(&old).await;
    assert_eq!(waiting_ids(&before), [format!("sketch:{open}")], "only the open sketch asks on the old Job");

    asked_and_answered(&rig, &old, HANDOFF_YES).await;

    let new = others(&rig, &old).await.remove(0);
    let new = rig.record(&new.id).await;
    let held = |title: &str| {
        new.attachments.iter().find(|one| one.kind == "artifact" && one.target == format!("sketch:{title}")).unwrap_or_else(|| panic!("no sketch {title} on the new Job: {:?}", new.attachments))
    };
    assert_eq!(held(settled).detail.get("settled").map(String::as_str), Some("approved"), "{:?}", held(settled).detail);
    assert!(!held(open).detail.contains_key("settled"), "{:?}", held(open).detail);
    assert_eq!(waiting_ids(&new), [format!("sketch:{open}")], "the open sketch asks on the new Job, the approved one does not");
    for title in [settled, open] {
        let said = held(title).detail.get("revisions").unwrap_or_else(|| panic!("{title} kept no revisions"));
        let revisions: Vec<String> = ipc::decode("revisions", said.as_bytes()).unwrap();
        assert!(!revisions.is_empty(), "{title}: {said}");
        for path in revisions {
            assert!(path.contains(new.id.as_str()) && !path.contains(old.as_str()), "{title}: under the new Job's folder: {path}");
            assert!(std::path::Path::new(&path).exists(), "{title}: copied: {path}");
        }
    }
    let old_record = rig.record(&old).await;
    assert!(old_record.attachments.iter().any(|one| one.target == format!("sketch:{settled}")), "the old Job keeps its own");
}

/// A walk he approved and a draft he answered stay settled on the Job that took over; a walk and a draft
/// still open keep asking. Both are read from the thread, so their rows come with the artifacts.
#[tokio::test]
async fn an_approved_walk_and_an_answered_draft_stay_settled_and_open_ones_still_ask() {
    let rig = rig(None);
    let (old, _) = rig.an_agent_that_has_spoken().await;
    for url in [WALK_DONE, WALK_OPEN] {
        let shown = ipc::ShowWindow { url: url.into(), title: None, session_id: Some(old.clone()), variations: Vec::new(), ..Default::default() };
        rig.fleet.show_window(None, shown).await.expect("shown");
    }
    rig.send(&old, &format!("Approved: {WALK_DONE}")).await;
    let mut items = Vec::new();
    for title in ["Description for #41", "Title for #41"] {
        let draft = ipc::ProposeDraft { title: title.into(), text: format!("{title}, as written."), session_id: Some(old.clone()), ..Default::default() };
        let record = rig.fleet.propose_draft(None, draft).await.expect("proposed");
        items.push(record.waiting_for.iter().find(|one| one.source == WaitingSource::Draft && one.text.contains(title)).unwrap_or_else(|| panic!("{title} waits: {:?}", record.waiting_for)).id.clone());
    }
    let [answered, open] = &items[..] else { unreachable!() };
    let said = AnswerWaiting { session_id: old.clone(), item_id: answered.clone(), choice: Some(0), text: None, mode: None, fixed: None, extras: Default::default() };
    Arc::clone(&rig.fleet).answer_waiting(said).await.expect("answered");
    let before = rig.record(&old).await;
    let asks = waiting_ids(&before);
    assert!(asks.contains(&format!("walk:{WALK_OPEN}").as_str()) && asks.contains(&open.as_str()), "open ones ask on the old Job: {asks:?}");
    assert!(!asks.contains(&format!("walk:{WALK_DONE}").as_str()) && !asks.contains(&answered.as_str()), "settled ones do not: {asks:?}");

    asked_and_answered(&rig, &old, HANDOFF_YES).await;

    let new = others(&rig, &old).await.remove(0);
    let new = rig.record(&new.id).await;
    let asks = waiting_ids(&new);
    assert!(asks.contains(&format!("walk:{WALK_OPEN}").as_str()), "the open walk asks on the new Job: {asks:?}");
    assert!(asks.contains(&open.as_str()), "the open draft asks on the new Job: {asks:?}");
    assert!(!asks.contains(&format!("walk:{WALK_DONE}").as_str()), "the approved walk does not ask again: {asks:?}");
    assert!(!asks.contains(&answered.as_str()), "the answered draft does not ask again: {asks:?}");
    let rows = rig.rows(&new.id).await;
    for url in [WALK_DONE, WALK_OPEN] {
        assert!(rows.iter().any(|row| matches!(row, ipc::SessionRow::Window { url: shown, .. } if shown == url)), "the window row of {url}: {rows:?}");
    }
    for item in &items {
        let row = item.strip_prefix("draft:").unwrap();
        assert!(rows.iter().any(|one| matches!(one, ipc::SessionRow::Draft { id, .. } if id == row)), "the draft row {row}: {rows:?}");
    }
}

#[tokio::test]
async fn a_lead_handed_on_leaves_its_sub_project_to_its_successor_and_is_told_its_goal() {
    let rig = rig(None);
    let (old, _) = rig.an_agent_that_has_spoken().await;
    let sub = store::KeptSubProject {
        id: "sub-checkout".to_string(),
        project: "armada".to_string(),
        name: "Checkout".to_string(),
        goal: "A buyer pays in one step".to_string(),
        jobs: Vec::new(),
        features: Vec::new(),
        orchestrator: Some(old.as_str().to_string()),
        started_at: "2026-11-29T10:00:00Z".to_string(),
        not_yet_at: None,
        ended_at: None,
        release: None,
    };
    rig.fleet.store().lock().await.put_sub_project(&sub).expect("kept");

    asked_and_answered(&rig, &old, HANDOFF_YES).await;

    let new = others(&rig, &old).await.remove(0);
    // The mark settles as the old Job ends, a step before the sub project moves.
    eventually(|| async { rig.fleet.store().lock().await.sub_project_orchestrated_by(new.id.as_str()).unwrap().is_some() }).await;
    let store = rig.fleet.store().lock().await;
    assert_eq!(store.sub_project_orchestrated_by(new.id.as_str()).unwrap().map(|one| one.id), Some("sub-checkout".to_string()));
    assert!(store.sub_project_orchestrated_by(old.as_str()).unwrap().is_none(), "the ended Job leads none");
    drop(store);
    let told = start_of(&rig, &new.id).await.note.expect("a note");
    assert!(told.contains("You now lead this sub project in place of the Job you carry on from"), "{told}");
    assert!(told.contains("A buyer pays in one step"), "the goal: {told}");
}
