//! An agent's word that it has nothing left to work on: kept on the row, and cleared by whatever
//! gives it work again. `docs/concepts/session.md`.

use std::sync::Arc;

use api::{HostedSessions, Sessions};
use ipc::{
    AllDone, GateAnswer, Instant, SessionGate, SessionId, SessionRecord, SessionRow, SessionVoice, SetWaitingFor,
    WaitingAct, WaitingActKind, WaitingInput,
};

use fleet_support::session_host::{eventually, rig_placing};

/// The end of the line `sending.rs` adds for the agent; the whole line is not reachable from here.
const TAKES_DONE_BACK: &str = "call all_done again";

fn done(id: &SessionId) -> AllDone {
    AllDone { session_id: Some(id.clone()), summary: None, sign_off: None }
}

fn owed(id: &SessionId, items: usize) -> SetWaitingFor {
    SetWaitingFor {
        session_id: Some(id.clone()),
        items: (0..items)
            .map(|one| WaitingInput {
                approves: false,
                id: format!("i{one}"),
                text: "Look".into(),
                act: Some(WaitingAct { kind: WaitingActKind::Run, target: "cargo test".into(), on: None }),
                options: Vec::new(),
                steps: Vec::new(),
                artifact: None,
                read: None,
                about_jobs: Vec::new(),
                area: None,
            })
            .collect(),
    }
}

async fn read(rig: &fleet_support::session_host::Rig, id: &SessionId) -> SessionRecord {
    Arc::clone(&rig.fleet).get_session(id.clone()).await.unwrap().session
}

#[tokio::test]
async fn a_done_session_reads_back_and_a_second_call_keeps_the_first_instant() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    assert_eq!(read(&rig, &id).await.done_since, None);

    let said = rig.fleet.all_done(None, done(&id)).await.unwrap();
    let since: Instant = said.done_since.clone().expect("the answer carries when");
    assert_eq!(read(&rig, &id).await.done_since, Some(since.clone()), "read back");

    tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
    let again = rig.fleet.all_done(None, done(&id)).await.unwrap();
    assert_eq!(again.done_since, Some(since), "the callout does not move");

    let nameless = rig.fleet.all_done(None, AllDone { session_id: None, summary: None, sign_off: None }).await;
    assert!(nameless.is_err(), "a call that places no session says nothing");
}

fn done_saying(id: &SessionId, summary: &str) -> AllDone {
    AllDone { session_id: Some(id.clone()), summary: Some(summary.into()), sign_off: None }
}

#[tokio::test]
async fn a_done_with_a_summary_puts_it_on_the_record_trimmed_and_the_persons_message_removes_it() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    assert_eq!(read(&rig, &id).await.done_summary, None);

    let said = rig.fleet.all_done(None, done_saying(&id, "  Shipped the done summary.\n")).await.unwrap();
    assert_eq!(said.done_summary.as_deref(), Some("Shipped the done summary."), "the answer carries it, trimmed");
    assert_eq!(read(&rig, &id).await.done_summary.as_deref(), Some("Shipped the done summary."), "read back");

    let bare = rig.fleet.all_done(None, done(&id)).await.unwrap();
    assert_eq!(bare.done_summary.as_deref(), Some("Shipped the done summary."), "none keeps the kept one");
    let blank = rig.fleet.all_done(None, done_saying(&id, "   ")).await.unwrap();
    assert_eq!(blank.done_summary.as_deref(), Some("Shipped the done summary."), "a blank one is none");
    let later = rig.fleet.all_done(None, done_saying(&id, "Also walked it.")).await.unwrap();
    assert_eq!(later.done_summary.as_deref(), Some("Also walked it."), "a later one replaces");

    rig.send(&id, "one more thing").await;
    let after = read(&rig, &id).await;
    assert_eq!((after.done_since, after.done_summary), (None, None));
}

#[tokio::test]
async fn a_blank_summary_on_a_first_done_leaves_none_and_a_turn_starting_again_removes_a_kept_one() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    let blank = rig.fleet.all_done(None, done_saying(&id, " \n ")).await.unwrap();
    assert_eq!(blank.done_summary, None);
    assert!(blank.done_since.is_some());

    rig.send(&id, "do the thing").await;
    rig.stand_in.init(0);
    rig.stand_in.finishes(0, "done");
    eventually(|| async { rig.turn(&id).await == ipc::SessionTurn::Idle }).await;

    rig.fleet.all_done(None, done_saying(&id, "Shipped it.")).await.unwrap();
    assert_eq!(read(&rig, &id).await.done_summary.as_deref(), Some("Shipped it."));
    rig.stand_in.init(0);
    eventually(|| async { read(&rig, &id).await.done_summary.is_none() }).await;
    assert_eq!(read(&rig, &id).await.done_since, None);
}

#[tokio::test]
async fn the_persons_message_clears_it() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    rig.fleet.all_done(None, done(&id)).await.unwrap();
    rig.send(&id, "one more thing").await;
    assert_eq!(read(&rig, &id).await.done_since, None);
}

#[tokio::test]
async fn the_persons_message_tells_the_agent_it_took_the_done_back() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    rig.send(&id, "do the thing").await;
    rig.stand_in.init(0);
    let sent = || rig.stand_in.process(0).sent.lock().unwrap().clone();
    eventually(|| async { !sent().is_empty() }).await;
    assert!(
        sent().iter().all(|line| !line.contains(TAKES_DONE_BACK)),
        "no done stood, so there is nothing to take back"
    );

    rig.fleet.all_done(None, done(&id)).await.unwrap();
    rig.send(&id, "one more thing").await;
    eventually(|| async { sent().len() == 2 }).await;
    let last = sent().pop().unwrap();
    assert!(last.contains("one more thing") && last.contains(TAKES_DONE_BACK), "{last}");

    // The line is for the agent: the person's row keeps their words.
    let said: Vec<String> = rig
        .rows(&id)
        .await
        .into_iter()
        .filter_map(|row| match row {
            SessionRow::Message { from: SessionVoice::You, text, .. } => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(said, ["do the thing", "one more thing"]);
}

#[tokio::test]
async fn a_non_empty_waiting_list_clears_it_and_an_empty_one_does_not() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    rig.fleet.all_done(None, done(&id)).await.unwrap();
    let empty = rig.fleet.waiting_for(None, owed(&id, 0)).await.unwrap();
    assert!(empty.done_since.is_some(), "clearing the list is what comes before saying done");
    let stated = rig.fleet.waiting_for(None, owed(&id, 1)).await.unwrap();
    assert_eq!(stated.done_since, None);
    assert_eq!(read(&rig, &id).await.done_since, None);
}

#[tokio::test]
async fn a_hosted_turn_starting_again_clears_it() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    rig.send(&id, "do the thing").await;
    rig.stand_in.init(0);
    rig.stand_in.finishes(0, "done");
    eventually(|| async { rig.turn(&id).await == ipc::SessionTurn::Idle }).await;

    rig.fleet.all_done(None, done(&id)).await.unwrap();
    assert!(read(&rig, &id).await.done_since.is_some());
    // A background task woke it: a turn begins with nobody having spoken.
    rig.stand_in.init(0);
    eventually(|| async { read(&rig, &id).await.done_since.is_none() }).await;
}

#[tokio::test]
async fn a_turn_fleets_news_starts_leaves_it_standing_and_a_request_clears_it() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    rig.send(&id, "do the thing").await;
    rig.stand_in.init(0);
    rig.stand_in.finishes(0, "done");
    eventually(|| async { rig.turn(&id).await == ipc::SessionTurn::Idle }).await;

    rig.fleet.all_done(None, done(&id)).await.unwrap();
    Arc::clone(&rig.fleet).told_news_by_fleet(id.as_str(), "#1 merged into main.", ipc::Notice::PrMerged).await.unwrap();
    rig.stand_in.init(0);
    eventually(|| async { rig.fleet.hosts().of(id.as_str()).state().fleet_told == 0 }).await;
    assert!(read(&rig, &id).await.done_since.is_some(), "the notice gave the agent nothing to do");

    // A word that asks for work is a turn like any other.
    Arc::clone(&rig.fleet).told_by_fleet(id.as_str(), "Commit and push slot 3.", ipc::Notice::SlotStranded).await.unwrap();
    rig.stand_in.init(0);
    eventually(|| async { read(&rig, &id).await.done_since.is_none() }).await;
}

#[tokio::test]
async fn a_session_goes_idle_after_a_turn_fleets_news_started() {
    for news in [true, false] {
        let rig = rig_placing(None);
        let id = rig.start().await;
        rig.send(&id, "do the thing").await;
        rig.stand_in.init(0);
        rig.stand_in.finishes(0, "done");
        eventually(|| async { rig.turn(&id).await == ipc::SessionTurn::Idle }).await;

        let told = if news {
            Arc::clone(&rig.fleet).told_news_by_fleet(id.as_str(), "#1 merged into main.", ipc::Notice::PrMerged).await
        } else {
            Arc::clone(&rig.fleet).told_by_fleet(id.as_str(), "#1 merged into main.", ipc::Notice::PrMerged).await
        };
        assert!(told.unwrap());
        rig.stand_in.init(0);
        rig.stand_in.finishes(0, "noted");
        eventually(|| async { rig.turn(&id).await == ipc::SessionTurn::Idle }).await;
    }
}

/// Two lines reach the process together and it answers them in one turn.
#[tokio::test]
async fn a_session_whose_two_lines_ran_as_one_turn_does_not_stay_working() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    rig.send(&id, "first").await;
    rig.send(&id, "second").await;
    rig.stand_in.init(0);
    rig.stand_in.finishes(0, "both");
    eventually(|| async { rig.turn(&id).await == ipc::SessionTurn::Idle }).await;
}

#[tokio::test]
async fn an_ended_session_is_refused() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    Arc::clone(&rig.fleet)
        .close_session(ipc::CloseSession { session_id: id.clone() })
        .await
        .unwrap();
    assert!(rig.fleet.all_done(None, done(&id)).await.is_err());
}

fn signed(id: &SessionId, line: &str) -> AllDone {
    AllDone { session_id: Some(id.clone()), summary: Some("Shipped it.".into()), sign_off: Some(line.into()) }
}

#[tokio::test]
async fn a_sign_off_is_kept_on_the_record_and_one_that_breaks_a_rule_is_refused_by_name() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    let refused = |line: &'static str| {
        let fleet = Arc::clone(&rig.fleet);
        let id = id.clone();
        async move { fleet.all_done(None, signed(&id, line)).await.expect_err(line) }
    };
    for (line, rule) in [
        ("Fixed it.\nShipped it.", "one line"),
        ("Two flickers fixed, zero ships sunk, and a third one found hiding under the bridge's carpet.", "at most 90 characters"),
        ("Two flickers fixed \u{2014} zero ships sunk.", "em or en dash"),
        ("Pages 3\u{2013}5 read again.", "em or en dash"),
        ("Two flickers fixed \u{1F680}", "emoji"),
    ] {
        let refusal = refused(line).await;
        assert_eq!(refusal.status(), 422, "{line}");
        assert_eq!(refusal.error().code, "fleet.sign_off_refused", "{line}");
        assert!(refusal.error().message.contains(rule), "{line}: {}", refusal.error().message);
    }
    assert_eq!(read(&rig, &id).await.done_since, None, "a refused line keeps no claim");

    let said = rig.fleet.all_done(None, signed(&id, "  Two flickers fixed, zero ships sunk. ")).await.unwrap();
    assert_eq!(said.done_sign_off.as_deref(), Some("Two flickers fixed, zero ships sunk."), "the answer carries it, trimmed");
    assert_eq!(read(&rig, &id).await.done_sign_off.as_deref(), Some("Two flickers fixed, zero ships sunk."), "read back");
    let bare = rig.fleet.all_done(None, done(&id)).await.unwrap();
    assert_eq!(bare.done_sign_off.as_deref(), Some("Two flickers fixed, zero ships sunk."), "none keeps the kept one");

    rig.send(&id, "one more thing").await;
    assert_eq!(read(&rig, &id).await.done_sign_off, None, "it goes with the claim");
}

/// What the harness does with a call: asks the gate, and runs it on the Job's connection unless the gate denied it.
async fn called(rig: &fleet_support::session_host::Rig, id: &SessionId, agent: Option<&str>) {
    let by = agent.map(|agent| format!(r#","agent_id":"{agent}""#)).unwrap_or_default();
    let tool = format!("mcp__{}__all_done", ipc::door::SERVER);
    let call = format!(r#"{{"session_id":"{}","cwd":"/work","tool_name":"{tool}","tool_input":{{"body":{{}}}}{by}}}"#, id.as_str());
    let gate: SessionGate = ipc::decode("a gate", call.as_bytes()).expect("a gate");
    let answer = Arc::clone(&rig.fleet).gate_session_call(gate).await.unwrap();
    if !matches!(answer, GateAnswer::Hold { ref held } if held.decision == "deny") {
        rig.fleet.all_done(None, done(id)).await.unwrap();
    }
}

/// armada-fa6n: a subagent's `all_done` reached the door on its Job's connection and was taken as the Job's claim,
/// so the person was shown a done card and the Job asked its retro while it still had work running.
#[tokio::test]
async fn a_subagents_all_done_claims_nothing_for_its_job() {
    let rig = rig_placing(None);
    let id = rig.start().await;

    called(&rig, &id, Some("a1b7f5b804af3381e")).await;
    assert_eq!(read(&rig, &id).await.done_since, None, "a subagent's call is no claim of the Job's");

    called(&rig, &id, None).await;
    assert!(read(&rig, &id).await.done_since.is_some(), "the Job's own call is still taken");
}

/// The answer the gate gives a call, made by `agent` where one is named.
async fn gated(rig: &fleet_support::session_host::Rig, id: &SessionId, agent: Option<&str>, tool: &str, input: &str) -> GateAnswer {
    let by = agent.map(|agent| format!(r#","agent_id":"{agent}""#)).unwrap_or_default();
    let call = format!(r#"{{"session_id":"{}","cwd":"/work","tool_name":"{tool}","tool_input":{input}{by}}}"#, id.as_str());
    let gate: SessionGate = ipc::decode("a gate", call.as_bytes()).expect("a gate");
    Arc::clone(&rig.fleet).gate_session_call(gate).await.unwrap()
}

fn denied(answer: &GateAnswer) -> bool {
    matches!(answer, GateAnswer::Hold { held } if held.decision == "deny")
}

/// armada-fa6n's sibling acts: giving back the Job's slots and setting its list speak for the whole Job too, through
/// the door or as `armada job <act>` from a shell, so a subagent is refused them and the Job is not.
#[tokio::test]
async fn a_subagent_is_refused_the_jobs_own_acts_by_door_or_by_shell() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    let door = |act: &str| format!("mcp__{}__{act}", ipc::door::SERVER);
    let sub = Some("a1b7f5b804af3381e");

    for act in ["all_done", "finish_up", "waiting_for"] {
        let answer = gated(&rig, &id, sub, &door(act), r#"{"body":{}}"#).await;
        assert!(denied(&answer), "{act} by a subagent: {answer:?}");
        let GateAnswer::Hold { held } = answer else { unreachable!() };
        assert!(held.reason.contains("final message"), "{act} says what to do instead: {}", held.reason);
        assert!(!denied(&gated(&rig, &id, None, &door(act), r#"{"body":{}}"#).await), "{act} by the Job itself");
    }
    for line in [
        "armada job all_done",
        "armada job finish_up",
        r#"armada job waiting_for '{"items":[]}'"#,
        "cd /work && armada job all_done - <<'EOF'",
        "/usr/local/bin/armada job finish_up",
    ] {
        let input = format!(r#"{{"command":{}}}"#, ipc::encode(&line).unwrap());
        assert!(denied(&gated(&rig, &id, sub, "Bash", &input).await), "a subagent's `{line}`");
    }
    assert!(!denied(&gated(&rig, &id, sub, &door("show_sketch"), r#"{"body":{}}"#).await), "a subagent's other door calls run");
}
