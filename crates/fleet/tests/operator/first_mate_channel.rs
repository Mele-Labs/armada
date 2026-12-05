//! **A project's first mate is the one channel its Jobs' asks go to**: a question of a Job of a project whose first mate runs
//! waits on the first mate and not on the person, it is told once, it settles or passes up what it is told of, it reaches its
//! own project and no other, and what it drops comes to him by itself after the hold. `fleet::project_session::channel`.

use std::sync::{Arc, Mutex};

use api::{Caller, HostedSessions, Projects, Refusal, Sessions};
use core_model::Timestamp;
use ipc::{
    AnswerHow, Event, FirstMateContract, SessionId, SessionRecord, SetWaitingFor, StartedAct, StartedCommand, StartedJob, WaitingInput, WaitingItem,
    WaitingSource,
};

use fleet::started_jobs::{first_mate_first, first_mate_first_since};
use fleet_support::peer::Placing;
use fleet_support::planted::Held;
use fleet_support::projects::a_second_repository;
use fleet_support::session_host::{eventually, rig_fitted, Rig};
use fleet::test_support::tmp::TempDir;

use crate::project_gate::{caller_on, job_in, project_holding, session_of};

/// Two projects, the first with its first mate on and running, and a Job in each, on a clock the test moves.
struct Channel {
    rig: Rig,
    clock: Arc<Held>,
    mate: String,
    caller: Caller,
    mine: String,
    theirs: String,
    _home: TempDir,
}

async fn channel() -> Channel {
    let (peers, clock) = (Placing::nothing(), Arc::new(Held::started()));
    let (plant, ticking) = (Arc::clone(&peers), Arc::clone(&clock));
    let rig = rig_fitted(move |fittings| {
        fittings.peers = plant;
        fittings.clock = ticking;
    });
    let home = TempDir::new();
    let second = a_second_repository(&rig.fleet, &home);
    let (alpha, beta) = (project_holding(&rig, "Alpha", &[&rig.manifest]).await, project_holding(&rig, "Beta", &[&second]).await);
    let on = FirstMateContract { on: true, ..FirstMateContract::default() };
    Projects::save_first_mate(rig.fleet.as_ref(), alpha.clone(), on).await.expect("kept");
    let mate = session_of(&rig, &alpha).await;
    let caller = caller_on(&rig, &peers, &mate, 52_300);
    let mine = job_in(&rig, &rig.manifest, Some(&alpha), "Alpha's Job").await;
    let theirs = job_in(&rig, &second, Some(&beta), "Beta's Job").await;
    Channel { rig, clock, mate, caller, mine, theirs, _home: home }
}

/// A question the Job asks, or a command only he can run.
fn asking(id: &str, run: bool) -> WaitingInput {
    let act = run.then(|| ipc::WaitingAct { kind: ipc::WaitingActKind::Run, target: "scripts/restart".into(), on: None });
    WaitingInput { id: id.into(), text: format!("{id}?"), act, options: Vec::new(), approves: false, steps: Vec::new(), artifact: None, read: None, about_jobs: Vec::new(), area: None }
}

async fn raised(rig: &Rig, job: &str, items: Vec<WaitingInput>) {
    rig.fleet.waiting_for(None, SetWaitingFor { session_id: Some(SessionId::carried(job)), items }).await.expect("raised");
}

async fn record(rig: &Rig, job: &str) -> SessionRecord {
    Arc::clone(&rig.fleet).get_session(SessionId::carried(job)).await.expect("read").session
}

fn ids(items: &[WaitingItem]) -> Vec<&str> {
    items.iter().map(|one| one.id.as_str()).collect()
}

fn command(job: &str, act: StartedAct) -> StartedCommand {
    StartedCommand {
        session_id: SessionId::carried(job),
        act,
        why: None,
        condition: None,
        base: None,
        waits: Vec::new(),
        item_id: None,
        choice: None,
        text: None,
        model: None,
        effort: None,
        workflow: None,
        delivery: None,
    }
}

fn on_item(job: &str, act: StartedAct, item: &str) -> StartedCommand {
    StartedCommand { item_id: Some(item.into()), text: Some("Yes".into()), ..command(job, act) }
}

async fn commanded(channel: &Channel, commands: Vec<StartedCommand>) -> Vec<Result<StartedJob, Refusal>> {
    Arc::clone(&channel.rig.fleet).command_started_sessions(Some(channel.caller), commands).await.expect("placed")
}

fn code(refused: &Result<StartedJob, Refusal>) -> String {
    format!("{:?}", refused.as_ref().expect_err("refused"))
}

/// What the first mate's agent has been sent.
fn sent_to(channel: &Channel) -> Vec<String> {
    channel.rig.stand_in.process_of(&channel.mate).expect("running").sent.lock().unwrap().clone()
}

#[tokio::test]
async fn a_question_of_a_job_in_a_project_whose_first_mate_runs_waits_on_it_and_a_command_only_he_can_run_does_not() {
    let channel = channel().await;
    raised(&channel.rig, &channel.mine, vec![asking("which", false), asking("restart", true)]).await;
    raised(&channel.rig, &channel.theirs, vec![asking("which", false)]).await;

    let job = record(&channel.rig, &channel.mine).await;
    assert_eq!(ids(&job.with_first_mate), ["which"], "a question waits on the first mate");
    assert!(ids(&job.waiting_for).contains(&"restart") && !ids(&job.waiting_for).contains(&"which"), "a command he runs is his at once: {:?}", ids(&job.waiting_for));
    let listed = Arc::clone(&channel.rig.fleet).list_started_sessions(Some(channel.caller)).await.expect("placed");
    let read = listed.jobs.iter().find(|one| one.summary.id.as_str() == channel.mine).expect("the first mate reads its project's Job");
    assert_eq!(ids(&read.with_first_mate), ["which"]);
    assert!(!listed.jobs.iter().any(|one| one.summary.id.as_str() == channel.theirs), "and no other project's");

    let other = record(&channel.rig, &channel.theirs).await;
    assert!(other.with_first_mate.is_empty() && ids(&other.waiting_for).contains(&"which"), "a project whose first mate is off holds nothing");
}

#[tokio::test]
async fn a_first_mate_that_has_no_live_session_holds_nothing() {
    let channel = channel().await;
    raised(&channel.rig, &channel.mine, vec![asking("which", false)]).await;
    assert_eq!(ids(&record(&channel.rig, &channel.mine).await.with_first_mate), ["which"]);

    let closed = ipc::CloseSession { session_id: SessionId::carried(&channel.mate) };
    channel.rig.fleet.closed_and_parked(closed).await.expect("ended");

    let job = record(&channel.rig, &channel.mine).await;
    assert!(job.with_first_mate.is_empty() && ids(&job.waiting_for).contains(&"which"), "it is his: {:?}", ids(&job.waiting_for));
}

#[tokio::test]
async fn the_first_mate_is_told_of_each_item_once() {
    let channel = channel().await;
    fleet::linked_following::keep_the_linked(Arc::clone(&channel.rig.fleet));
    eventually(|| async { channel.rig.stand_in.process_of(&channel.mate).is_some() }).await;

    raised(&channel.rig, &channel.mine, vec![asking("which", false)]).await;
    eventually(|| async { sent_to(&channel).iter().any(|one| one.contains("(item which)")) }).await;
    channel.rig.fleet.published_hosted(&channel.mine).await.expect("published again");
    raised(&channel.rig, &channel.mine, vec![asking("which", false), asking("next", false)]).await;
    eventually(|| async { sent_to(&channel).iter().any(|one| one.contains("(item next)")) }).await;

    let told: Vec<String> = sent_to(&channel).into_iter().filter(|one| one.contains("asks you first")).collect();
    assert_eq!(told.iter().filter(|one| one.contains("(item which)")).count(), 1, "{told:?}");
    assert!(told[0].contains("Alpha's Job") && told[0].contains(&channel.mine) && told[0].contains("pass_up") && told[0].contains("15 minutes"), "{}", told[0]);
}

#[tokio::test]
async fn the_first_mates_answer_settles_the_item_and_is_kept_as_its_own() {
    let channel = channel().await;
    raised(&channel.rig, &channel.mine, vec![asking("which", false)]).await;

    let answers = commanded(&channel, vec![on_item(&channel.mine, StartedAct::Answer, "which")]).await;

    let done = answers[0].as_ref().expect("answered");
    assert!(done.with_first_mate.is_empty() && !ids(&done.waiting_for).contains(&"which"), "it is settled");
    let job = record(&channel.rig, &channel.mine).await;
    let kept = job.answers.iter().find(|one| one.item == "which").expect("kept");
    assert_eq!((kept.how, kept.by_job.as_ref().map(SessionId::as_str)), (AnswerHow::Answered, Some(channel.mate.as_str())));
}

#[tokio::test]
async fn the_first_mates_pass_up_puts_the_item_on_his_list_and_it_stays_there() {
    let channel = channel().await;
    raised(&channel.rig, &channel.mine, vec![asking("which", false)]).await;

    let answers = commanded(&channel, vec![command_item(&channel.mine, StartedAct::PassUp, "which")]).await;

    let done = answers[0].as_ref().expect("passed up");
    assert!(done.with_first_mate.is_empty(), "{:?}", ids(&done.with_first_mate));
    assert!(ids(&record(&channel.rig, &channel.mine).await.waiting_for).contains(&"which"), "the same item waits on him");
    raised(&channel.rig, &channel.mine, vec![asking("which", false)]).await;
    let again = record(&channel.rig, &channel.mine).await;
    assert!(again.with_first_mate.is_empty() && ids(&again.waiting_for).contains(&"which"), "raised again, it stays his");
    let twice = commanded(&channel, vec![command_item(&channel.mine, StartedAct::PassUp, "which")]).await;
    assert!(code(&twice[0]).contains("fleet.started_not_held"), "{}", code(&twice[0]));
}

fn command_item(job: &str, act: StartedAct, item: &str) -> StartedCommand {
    StartedCommand { item_id: Some(item.into()), ..command(job, act) }
}

#[tokio::test]
async fn the_first_mate_is_refused_a_job_of_another_project_and_any_act_beyond_settling_and_pausing() {
    let channel = channel().await;
    raised(&channel.rig, &channel.theirs, vec![asking("which", false)]).await;

    for refused in [
        on_item(&channel.theirs, StartedAct::Answer, "which"),
        command_item(&channel.theirs, StartedAct::PassUp, "which"),
        command(&channel.theirs, StartedAct::Pause),
        StartedCommand { why: Some("because".into()), ..command(&channel.mine, StartedAct::End) },
        command(&channel.mine, StartedAct::Stop),
    ] {
        let act = refused.act;
        let answers = commanded(&channel, vec![refused]).await;
        assert!(code(&answers[0]).contains("fleet.started_not_yours"), "{act:?}: {}", code(&answers[0]));
    }
    assert!(ids(&record(&channel.rig, &channel.theirs).await.waiting_for).contains(&"which"), "nothing was settled");
}

#[tokio::test]
async fn an_item_the_first_mate_dropped_is_his_after_the_hold_and_the_row_says_so_without_a_write() {
    let channel = channel().await;
    fleet::linked_following::keep_the_linked(Arc::clone(&channel.rig.fleet));
    eventually(|| async { channel.rig.stand_in.process_of(&channel.mate).is_some() }).await;
    raised(&channel.rig, &channel.mine, vec![asking("which", false)]).await;
    eventually(|| async { sent_to(&channel).iter().any(|one| one.contains("(item which)")) }).await;
    let seen: Arc<Mutex<Vec<SessionRecord>>> = Arc::default();
    let heard = Arc::clone(&seen);
    channel.rig.fleet.events().tap(move |event| {
        if let Event::SessionChanged(record) = event {
            heard.lock().unwrap().push(record.clone());
        }
    });

    channel.rig.fleet.first_mate_holds_lapsed().await;
    assert!(seen.lock().unwrap().iter().all(|one| one.with_first_mate.iter().any(|item| item.id == "which")), "held: nothing is drawn again");

    channel.clock.on(15 * 60);
    channel.rig.fleet.first_mate_holds_lapsed().await;
    let published = seen.lock().unwrap().iter().rev().find(|one| one.id.as_str() == channel.mine).cloned().expect("its row was published");
    assert!(published.with_first_mate.is_empty() && ids(&published.waiting_for).contains(&"which"), "his now: {:?}", ids(&published.waiting_for));
    let drawn = seen.lock().unwrap().len();
    channel.rig.fleet.first_mate_holds_lapsed().await;
    assert_eq!(seen.lock().unwrap().len(), drawn, "once for the item");
}

#[test]
fn what_a_job_asks_waits_on_the_first_mate_unless_it_is_his_by_kind_by_time_by_words_or_by_a_pass() {
    let item = |id: &str, source: WaitingSource, since: &str| WaitingItem {
        order: 0,
        why: String::new(),
        approves: false,
        id: id.into(),
        text: "Which?".into(),
        since: ipc::Instant::carried(since),
        source,
        act: None,
        options: Vec::new(),
        steps: Vec::new(),
        place: None,
        confirmed: false,
        holders: Vec::new(),
        creating_since: None,
        create_refused: None,
        artifact: None,
        goal_met: None,
        done: None,
        quiz: None,
        read: None,
        about_jobs: Vec::new(),
        area: None,
        check_leftovers: None,
        check_ask: None,
        first_mate: None,
    };
    let now = Timestamp::from_rfc3339("2026-12-02T10:30:00.000Z");
    let incoming = [("2026-12-02T10:00:00.000Z".to_string(), false), ("2026-12-02T10:10:00.000Z".to_string(), true), ("2026-12-02T10:20:00.000Z".to_string(), false)];
    let held = |one: &WaitingItem, passed: &[String]| !first_mate_first(vec![one.clone()], passed, &incoming, &now).1.is_empty();
    let fresh = "2026-12-02T10:25:00.000Z";

    for source in [
        WaitingSource::Agent,
        WaitingSource::AskCard,
        WaitingSource::LapsedAsk,
        WaitingSource::Plan,
        WaitingSource::Walk,
        WaitingSource::Draft,
        WaitingSource::Sketch,
        WaitingSource::Document,
        WaitingSource::ReadyToTry,
        WaitingSource::GoalMet,
    ] {
        assert!(held(&item("x", source, fresh), &[]), "{source:?} waits on the first mate");
    }
    for source in [
        WaitingSource::Permission,
        WaitingSource::AccountSignIn,
        WaitingSource::SecretCommands,
        WaitingSource::UatCommand,
        WaitingSource::UatWrite,
        WaitingSource::Done,
        WaitingSource::FirstMessage,
        WaitingSource::Delivery,
    ] {
        assert!(!held(&item("x", source, fresh), &[]), "{source:?} is his");
    }
    let run = WaitingItem { act: Some(ipc::WaitingAct { kind: ipc::WaitingActKind::Run, target: "scripts/restart".into(), on: None }), ..item("x", WaitingSource::Agent, fresh) };
    assert!(!held(&run, &[]), "a command to run is his");

    assert!(!held(&item("x", WaitingSource::Walk, fresh), &["x".to_string()]), "passed up by the first mate, it is his");
    assert!(held(&item("x", WaitingSource::Walk, fresh), &["y".to_string()]), "another item passed up changes nothing");
    assert!(!held(&item("x", WaitingSource::Agent, "2026-12-02T10:15:00.000Z"), &[]), "raised in reply to his own words");
    assert!(!held(&item("x", WaitingSource::Walk, "2026-12-02T10:15:00.000Z"), &[]), "a walk raised in reply to his own words");
    // 15 minutes before 10:30:00.000 is 10:15:00.000: at that moment it is his, a millisecond later it is not.
    let late = Timestamp::from_rfc3339("2026-12-02T10:30:00.000Z");
    let at = |since: &str| !first_mate_first(vec![item("x", WaitingSource::Sketch, since)], &[], &[], &late).1.is_empty();
    assert!(!at("2026-12-02T10:15:00.000Z"), "15 minutes old is his");
    assert!(at("2026-12-02T10:15:00.001Z"), "a moment under is the first mate's");
    assert!(!at("not a time"), "a time nothing reads leaves nothing hidden");

    // What a lead could not settle and passed up is the first mate's for its whole hold from then.
    let old = item("x", WaitingSource::AskCard, "2026-12-02T10:00:00.000Z");
    assert!(first_mate_first(vec![old.clone()], &[], &[], &late).1.is_empty(), "raised half an hour ago, it is his");
    let passed = [("x".to_string(), "2026-12-02T10:20:00.000Z".to_string())];
    assert_eq!(first_mate_first_since(vec![old.clone()], &[], &[], &late, &passed).1.len(), 1, "passed up ten minutes ago, the first mate's");
    let long = [("x".to_string(), "2026-12-02T10:10:00.000Z".to_string())];
    assert!(first_mate_first_since(vec![old.clone()], &[], &[], &late, &long).1.is_empty(), "passed up twenty minutes ago, his");
    let other = [("y".to_string(), "2026-12-02T10:20:00.000Z".to_string())];
    assert!(first_mate_first_since(vec![old], &[], &[], &late, &other).1.is_empty(), "another item passed up changes nothing");
}

/// **His words to a lead reach its first mate**, so where they disagree with his words to the first mate it brings him the
/// clash and neither stands (the owner, 3 Dec 2026). Words to a Job that leads nothing are not sent on.
#[tokio::test]
async fn his_words_to_a_lead_are_told_to_its_first_mate() {
    let channel = channel().await;
    let said = |text: &str| ipc::SendSessionMessage {
        session_id: SessionId::carried(&channel.mine),
        text: text.to_string(),
        attachments: Vec::new(),
        mentions: Vec::new(),
        sketches: Vec::new(),
    };
    Arc::clone(&channel.rig.fleet).send_session_message_on_screen(said("Keep the old button"), None, None, None).await.expect("sent");

    let sub = store::KeptSubProject {
        id: "sub-checkout".to_string(),
        project: "alpha".to_string(),
        name: "Checkout".to_string(),
        goal: "A buyer pays in one step".to_string(),
        jobs: Vec::new(),
        features: Vec::new(),
        orchestrator: Some(channel.mine.clone()),
        started_at: "2026-12-03T10:00:00Z".to_string(),
        not_yet_at: None,
        ended_at: None,
        release: None,
    };
    channel.rig.fleet.store().lock().await.put_sub_project(&sub).expect("kept");
    Arc::clone(&channel.rig.fleet).send_session_message_on_screen(said("Make the pay button blue"), None, None, None).await.expect("sent");

    eventually(|| async { sent_to(&channel).iter().any(|one| one.contains("Make the pay button blue")) }).await;
    let told = sent_to(&channel).into_iter().find(|one| one.contains("Make the pay button blue")).expect("told");
    assert!(told.contains("He wrote to the lead") && told.contains("A buyer pays in one step") && told.contains("clash"), "{told}");
    assert!(!sent_to(&channel).iter().any(|one| one.contains("Keep the old button")), "words to a Job that leads nothing stay its own");
}
