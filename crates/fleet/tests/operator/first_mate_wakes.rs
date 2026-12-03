//! **A project's first mate wakes only on events, and the clock is Fleet's**: a reminder it set comes back as its own words, Fleet
//! asks it for a retro once a day, and past its daily token cap its Jobs' asks reach him directly and it is told once.
//! `fleet::project_session::{reminders, wakes}`.

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;

use api::{Admitting, HostedSessions, Projects, Sessions};
use core_model::Timestamp;
use ipc::{FirstMateContract, SessionId, SetReminder, SetWaitingFor, WaitingInput};

use fleet::clock::{day_began, local_offset_secs, rfc3339_utc};
use fleet::Clock;
use fleet_support::peer::Placing;
use fleet_support::session_host::{eventually, rig_fitted, Rig};

use crate::project_gate::{call, job_in, project_holding, session_of, two};

const DAY: i64 = 86_400_000;
const HOUR: i64 = 3_600_000;

/// A clock that moves a millisecond a reading and a whole number of seconds when the test says so, across days, which
/// `planted::Held` does not: it keeps one date.
struct Moving(AtomicI64);

impl Moving {
    fn started() -> Moving {
        Moving(AtomicI64::new(Timestamp::from_rfc3339("2026-12-02T12:00:00.000Z").epoch_millis().expect("reads")))
    }

    fn on(&self, seconds: u64) {
        self.0.fetch_add(i64::try_from(seconds).expect("small") * 1_000, Ordering::SeqCst);
    }
}

impl Clock for Moving {
    fn now(&self) -> Timestamp {
        Timestamp::from_rfc3339(rfc3339_utc(self.0.fetch_add(1, Ordering::SeqCst)))
    }
}

/// One project with its first mate on and running, and a Job in it, on a clock the test moves.
struct Wake {
    rig: Rig,
    clock: Arc<Moving>,
    project: String,
    mate: String,
    job: String,
}

async fn wake(contract: FirstMateContract) -> Wake {
    let (peers, clock) = (Placing::nothing(), Arc::new(Moving::started()));
    let (plant, ticking) = (Arc::clone(&peers), Arc::clone(&clock));
    let rig = rig_fitted(move |fittings| {
        fittings.peers = plant;
        fittings.clock = ticking;
    });
    let project = project_holding(&rig, "Alpha", &[&rig.manifest]).await;
    Projects::save_first_mate(rig.fleet.as_ref(), project.clone(), FirstMateContract { on: true, ..contract }).await.expect("kept");
    let mate = session_of(&rig, &project).await;
    let job = job_in(&rig, &rig.manifest, Some(&project), "Alpha's Job").await;
    Wake { rig, clock, project, mate, job }
}

fn now_of(wake: &Wake) -> i64 {
    wake.rig.fleet.now().epoch_millis().expect("the clock reads")
}

/// The clock moved on to the next local `hour:minute`, and the instant it stands at.
async fn at_local(wake: &Wake, hour: i64, minute: i64) -> i64 {
    let now = now_of(wake);
    let offset = local_offset_secs(now).await;
    let mut at = day_began(now, offset) + (hour * 60 + minute) * 60_000;
    if at <= now {
        at += DAY;
    }
    wake.clock.on(u64::try_from((at - now + 999) / 1_000).expect("forward"));
    at
}

/// What the first mate's agent has been sent.
fn sent_to(wake: &Wake) -> Vec<String> {
    wake.rig.stand_in.process_of(&wake.mate).expect("running").sent.lock().unwrap().clone()
}

fn told(wake: &Wake, words: &str) -> usize {
    sent_to(wake).iter().filter(|one| one.contains(words)).count()
}

async fn reminders(wake: &Wake) -> Vec<ipc::FirstMateReminder> {
    Projects::list_reminders(wake.rig.fleet.as_ref(), wake.project.clone()).await.expect("listed").reminders
}

async fn set(wake: &Wake, words: &str, at: Option<String>, daily_at: Option<&str>) -> Result<ipc::FirstMateReminder, api::Refusal> {
    Projects::set_reminder(wake.rig.fleet.as_ref(), wake.project.clone(), SetReminder { words: words.into(), at, daily_at: daily_at.map(str::to_string), for_him: false }).await
}

fn asking(id: &str) -> WaitingInput {
    WaitingInput { id: id.into(), text: format!("{id}?"), act: None, options: Vec::new(), approves: false, steps: Vec::new(), artifact: None, read: None, about_jobs: Vec::new(), area: None }
}

async fn raised(wake: &Wake, id: &str) {
    wake.rig.fleet.waiting_for(None, SetWaitingFor { session_id: Some(SessionId::carried(&wake.job)), items: vec![asking(id)] }).await.expect("raised");
}

async fn waiting_of_job(wake: &Wake) -> (Vec<String>, Vec<String>) {
    let record = Arc::clone(&wake.rig.fleet).get_session(SessionId::carried(&wake.job)).await.expect("read").session;
    let ids = |items: &[ipc::WaitingItem]| items.iter().map(|one| one.id.clone()).collect();
    (ids(&record.waiting_for), ids(&record.with_first_mate))
}

#[tokio::test]
async fn a_reminder_wakes_the_first_mate_with_its_words_when_it_is_due_and_a_once_reminder_is_dropped() {
    let wake = wake(FirstMateContract::default()).await;
    let kept = set(&wake, "  look at the deploy ", Some(rfc3339_utc(now_of(&wake) + HOUR)), None).await.expect("kept");
    assert_eq!((kept.words.as_str(), kept.daily), ("look at the deploy", false), "its words, trimmed, once");

    wake.rig.fleet.first_mate_reminders_due().await;
    assert_eq!(told(&wake, "Reminder you set"), 0, "not yet");
    assert_eq!(reminders(&wake).await.len(), 1);

    wake.clock.on(2 * 3_600);
    wake.rig.fleet.first_mate_reminders_due().await;
    eventually(|| async { told(&wake, "Reminder you set: look at the deploy") == 1 }).await;
    assert!(reminders(&wake).await.is_empty(), "a once reminder is dropped after it wakes the first mate");
    wake.rig.fleet.first_mate_reminders_due().await;
    assert_eq!(told(&wake, "Reminder you set"), 1, "and does not wake it again");
}

#[tokio::test]
async fn a_daily_reminder_moves_to_the_next_day_and_wakes_the_first_mate_each_day() {
    let wake = wake(FirstMateContract::default()).await;
    let kept = set(&wake, "read the week's merges", None, Some("09:30")).await.expect("kept");
    assert_eq!((kept.daily, kept.daily_at.as_deref()), (true, Some("09:30")));
    let first = Timestamp::from_rfc3339(kept.next_at.clone()).epoch_millis().expect("reads");
    assert!(first > now_of(&wake) && first <= now_of(&wake) + DAY + HOUR, "the next 09:30 local: {}", kept.next_at);

    wake.clock.on(u64::try_from((first - now_of(&wake)) / 1_000 + 5).expect("forward"));
    wake.rig.fleet.first_mate_reminders_due().await;
    eventually(|| async { told(&wake, "Reminder you set: read the week's merges") == 1 }).await;
    let kept = reminders(&wake).await;
    assert_eq!(kept.len(), 1, "a daily reminder stays");
    let next = Timestamp::from_rfc3339(kept[0].next_at.clone()).epoch_millis().expect("reads");
    assert!(next - first >= DAY - HOUR && next - first <= DAY + HOUR, "tomorrow's 09:30: {}", kept[0].next_at);

    wake.rig.fleet.first_mate_reminders_due().await;
    assert_eq!(told(&wake, "Reminder you set"), 1, "once a day");
    wake.clock.on(u64::try_from((next - now_of(&wake)) / 1_000 + 5).expect("forward"));
    wake.rig.fleet.first_mate_reminders_due().await;
    eventually(|| async { told(&wake, "Reminder you set") == 2 }).await;
}

#[tokio::test]
async fn a_reminder_that_comes_due_while_the_first_mate_is_not_running_waits_until_it_is() {
    let wake = wake(FirstMateContract::default()).await;
    set(&wake, "check the queue", Some(rfc3339_utc(now_of(&wake) + HOUR)), None).await.expect("kept");
    wake.rig.fleet.closed_and_parked(ipc::CloseSession { session_id: SessionId::carried(&wake.mate) }).await.expect("ended");

    wake.clock.on(2 * 3_600);
    wake.rig.fleet.first_mate_reminders_due().await;
    assert_eq!(reminders(&wake).await.len(), 1, "not lost");

    wake.rig.fleet.project_sessions_kept().await;
    let again = fleet_support::project_session::live(&wake.rig).await.expect("started again");
    eventually(|| async { wake.rig.stand_in.process_of(&again).is_some() }).await;
    wake.rig.fleet.first_mate_reminders_due().await;
    eventually(|| async { wake.rig.stand_in.process_of(&again).is_some_and(|one| one.sent.lock().unwrap().iter().any(|said| said.contains("Reminder you set: check the queue"))) }).await;
    assert!(reminders(&wake).await.is_empty());
}

/// **A reminder he asked for is kept as his**, and one the first mate set for itself is not.
#[tokio::test]
async fn a_reminder_he_asked_for_is_kept_as_his_and_the_first_mates_own_is_not() {
    let wake = wake(FirstMateContract::default()).await;
    let his = SetReminder { words: "remind him after lunch".into(), at: Some(rfc3339_utc(now_of(&wake) + HOUR)), daily_at: None, for_him: true };
    let kept = Projects::set_reminder(wake.rig.fleet.as_ref(), wake.project.clone(), his).await.expect("kept");
    assert!(kept.for_him, "{kept:?}");
    set(&wake, "look at the deploy", None, Some("09:00")).await.expect("kept");

    let listed: Vec<_> = reminders(&wake).await.into_iter().map(|one| (one.words, one.for_him)).collect();
    assert!(listed.contains(&("remind him after lunch".to_string(), true)), "{listed:?}");
    assert!(listed.contains(&("look at the deploy".to_string(), false)), "{listed:?}");
}

#[tokio::test]
async fn a_reminder_with_blank_words_no_future_time_or_not_exactly_one_time_is_refused_with_nothing_kept() {
    let wake = wake(FirstMateContract::default()).await;
    let future = rfc3339_utc(now_of(&wake) + HOUR);
    let past = rfc3339_utc(now_of(&wake) - HOUR);
    for (why, refused) in [
        ("blank words", set(&wake, "   ", Some(future.clone()), None).await),
        ("a time past", set(&wake, "x", Some(past), None).await),
        ("a time that does not read", set(&wake, "x", Some("tomorrow morning".into()), None).await),
        ("no time", set(&wake, "x", None, None).await),
        ("both times", set(&wake, "x", Some(future), Some("09:00")).await),
        ("a daily time that is not a time", set(&wake, "x", None, Some("9am")).await),
    ] {
        let refused = format!("{:?}", refused.expect_err(why));
        assert!(refused.contains("fleet.reminder_refused"), "{why}: {refused}");
    }
    assert!(reminders(&wake).await.is_empty(), "nothing was kept");
    let unknown = Projects::set_reminder(wake.rig.fleet.as_ref(), "nobody".into(), SetReminder { words: "x".into(), at: None, daily_at: Some("09:00".into()), for_him: false }).await;
    assert!(format!("{:?}", unknown.expect_err("no such project")).contains("fleet.no_such_project"));
    let gone = Projects::drop_reminder(wake.rig.fleet.as_ref(), wake.project.clone(), "nope".into()).await;
    assert!(format!("{:?}", gone.expect_err("none to drop")).contains("fleet.no_such_reminder"));
}

/// **Its own project's reminders pass the gate and another's are held**, with nothing done.
#[tokio::test]
async fn the_first_mate_keeps_reminders_on_its_own_project_only() {
    let two = two().await;
    let path = |project: &str| format!("/projects/project/{project}/first_mate/reminders");
    let body = Some(r#"{"words":"look","daily_at":"09:00"}"#.to_string());
    let set = |project: &str| call("set_reminder", "POST", path(project), body.clone());
    let list = |project: &str| call("list_reminders", "GET", path(project), None);
    let drop = |project: &str| call("drop_reminder", "POST", format!("{}/r-1/drop", path(project)), None);

    for own in [set(&two.a), list(&two.a), drop(&two.a)] {
        assert_eq!(two.rig.fleet.call_held(two.caller_a, &own).await, None, "`{}` on its own project", own.operation);
    }
    for (other, words) in [(set(&two.b), "set a reminder for Beta"), (list(&two.b), "read the reminders of Beta"), (drop(&two.b), "drop a reminder of Beta")] {
        let held = two.rig.fleet.call_held(two.caller_a, &other).await.expect("held");
        assert!(held.starts_with("fleet.operator_other_project"), "{held}");
        assert!(held.ends_with(words), "`{}` is held with what it asked: {held}", other.operation);
    }
    assert_eq!(two.rig.fleet.call_held(two.caller_b, &set(&two.b)).await, None, "Beta's own");
}

#[tokio::test]
async fn the_retro_wakes_the_first_mate_once_a_day_from_six_in_the_evening() {
    let wake = wake(FirstMateContract::default()).await;
    let retro = "Time for today's retro";

    at_local(&wake, 17, 0).await;
    wake.rig.fleet.first_mate_reminders_due().await;
    assert_eq!(told(&wake, retro), 0, "not before six");

    at_local(&wake, 18, 30).await;
    wake.rig.fleet.first_mate_reminders_due().await;
    wake.rig.fleet.first_mate_reminders_due().await;
    assert_eq!(told(&wake, retro), 1, "{:?}", sent_to(&wake));
    wake.rig.fleet.first_mate_reminders_due().await;
    assert_eq!(told(&wake, retro), 1, "once, however many ticks");
    let said = sent_to(&wake).into_iter().find(|one| one.contains(retro)).expect("sent");
    assert!(said.contains("list_first_mate_acts") && said.contains(".armada/documents/") && said.contains("what he undid"), "{said}");
    assert!(reminders(&wake).await.is_empty(), "a retro is no reminder he can drop");

    at_local(&wake, 18, 30).await;
    wake.rig.fleet.first_mate_reminders_due().await;
    assert_eq!(told(&wake, retro), 2, "{:?}", sent_to(&wake));
}

fn turn(message: &str, at: &str, tokens: u64) -> store::KeptTurnUsage {
    store::KeptTurnUsage {
        message_id: message.into(),
        at: at.into(),
        model: "opus".into(),
        input_tokens: 0,
        cache_creation_tokens: 0,
        cache_creation_1h_tokens: 0,
        cache_read_tokens: 1_000_000,
        output_tokens: tokens,
        tools: Vec::new(),
        subagent: false,
        bash_use: None,
    }
}

#[tokio::test]
async fn past_its_daily_cap_a_jobs_ask_is_not_held_for_the_first_mate_and_it_is_told_once() {
    let wake = wake(FirstMateContract { daily_tokens: Some(1_000), ..FirstMateContract::default() }).await;
    raised(&wake, "which").await;
    wake.rig.fleet.first_mate_reminders_due().await;
    assert_eq!(waiting_of_job(&wake).await, (Vec::new(), vec!["which".to_string()]), "under the cap it waits on the first mate");

    let at = wake.rig.fleet.now().as_str().to_string();
    wake.rig.fleet.store().lock().await.keep_turn_usage(&wake.mate, &turn("m1", &at, 600)).expect("kept");
    wake.rig.fleet.first_mate_reminders_due().await;
    assert!(!wake.rig.fleet.first_mate_past_cap(&wake.project), "600 of 1000 tokens, and the cache read counts for nothing");
    assert_eq!(waiting_of_job(&wake).await.1, vec!["which".to_string()]);

    wake.rig.fleet.store().lock().await.keep_turn_usage(&wake.mate, &turn("m2", &at, 500)).expect("kept");
    wake.rig.fleet.first_mate_reminders_due().await;
    wake.rig.fleet.first_mate_reminders_due().await;
    assert!(wake.rig.fleet.first_mate_past_cap(&wake.project));
    assert_eq!(waiting_of_job(&wake).await, (vec!["which".to_string()], Vec::new()), "past the cap the ask is in the Job's own waiting");
    eventually(|| async { told(&wake, "You are past his daily cap of 1000 tokens") == 1 }).await;
    wake.rig.fleet.first_mate_reminders_due().await;
    assert_eq!(told(&wake, "You are past his daily cap of 1000 tokens"), 1, "told once");
    let said = sent_to(&wake).into_iter().find(|one| one.contains("past his daily cap")).expect("sent");
    assert!(said.contains("Stop acting and wait for his words"), "{said}");

    // Another day, the spend of yesterday is not today's.
    wake.clock.on(26 * 3_600);
    wake.rig.fleet.first_mate_reminders_due().await;
    assert!(!wake.rig.fleet.first_mate_past_cap(&wake.project), "a new day");
    raised(&wake, "next").await;
    assert!(waiting_of_job(&wake).await.1.contains(&"next".to_string()), "held for the first mate again");
}

#[tokio::test]
async fn a_first_mate_with_no_cap_is_never_past_one() {
    let wake = wake(FirstMateContract::default()).await;
    let at = wake.rig.fleet.now().as_str().to_string();
    wake.rig.fleet.store().lock().await.keep_turn_usage(&wake.mate, &turn("m1", &at, 50_000_000)).expect("kept");
    raised(&wake, "which").await;
    wake.rig.fleet.first_mate_reminders_due().await;
    assert!(!wake.rig.fleet.first_mate_past_cap(&wake.project));
    assert_eq!(waiting_of_job(&wake).await.1, vec!["which".to_string()]);
}

/// **His contract says since when the first mate is past today's cap**: the tick that first read it past, kept as later
/// ticks read it, never kept from a save, and gone the next day.
#[tokio::test]
async fn past_its_daily_cap_the_contract_says_since_when_until_the_day_turns() {
    let wake = wake(FirstMateContract { daily_tokens: Some(1_000), ..FirstMateContract::default() }).await;
    let read = || async { Projects::get_first_mate(wake.rig.fleet.as_ref(), wake.project.clone()).await.expect("read") };
    wake.rig.fleet.first_mate_reminders_due().await;
    assert_eq!(read().await.past_cap_since, None, "under the cap");

    let at = wake.rig.fleet.now().as_str().to_string();
    wake.rig.fleet.store().lock().await.keep_turn_usage(&wake.mate, &turn("m1", &at, 1_100)).expect("kept");
    let before = now_of(&wake);
    wake.rig.fleet.first_mate_reminders_due().await;
    let after = now_of(&wake);
    let since = read().await.past_cap_since.expect("past the cap");
    let instant = Timestamp::from_rfc3339(&since).epoch_millis().expect("RFC 3339");
    assert!(before < instant && instant < after, "the tick that read it past: {since}");

    wake.clock.on(60);
    wake.rig.fleet.first_mate_reminders_due().await;
    assert_eq!(read().await.past_cap_since.as_deref(), Some(since.as_str()), "the first instant, however many ticks");
    let saved = FirstMateContract { on: true, daily_tokens: Some(1_000), past_cap_since: Some("2020-01-01T00:00:00Z".into()), ..FirstMateContract::default() };
    let answered = Projects::save_first_mate(wake.rig.fleet.as_ref(), wake.project.clone(), saved).await.expect("kept");
    assert_eq!(answered.past_cap_since, None, "a save answers none");
    assert_eq!(read().await.past_cap_since.as_deref(), Some(since.as_str()), "and keeps none it was sent");

    wake.clock.on(26 * 3_600);
    wake.rig.fleet.first_mate_reminders_due().await;
    assert_eq!(read().await.past_cap_since, None, "a new day");
}
