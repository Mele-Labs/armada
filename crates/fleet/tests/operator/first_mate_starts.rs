//! **A Job's start goes through its project's first mate**: where the first mate runs, `start_another_job` from a Job makes
//! no Job and is held for it, told once with the building cap; it settles the start and the Job is told; a start it leaves
//! for the hold starts as before; and a start of a project with no first mate, or of a plan group marked `own_job`, starts at
//! once. `fleet::project_session::starts`.

use std::sync::Arc;

use api::{Admitting, Caller, HostedSessions, Projects, Refusal, Sessions};
use ipc::{AskKind, FileAsk, FirstMateAct, FirstMateContract, HeldStart, HeldStartState, SessionHeld, SessionId, SettleStart, StartAnotherSession, StartOutcome, UndoFirstMateAct};

use fleet_support::peer::Placing;
use fleet_support::planted::Held;
use fleet_support::projects::a_second_repository;
use fleet_support::session_host::{eventually, rig_fitted, Rig};
use fleet::test_support::tmp::TempDir;

use crate::project_gate::{call, caller_on, job_in, project_holding, session_of, two};

/// Two projects, the first with its first mate on, running and a building cap of 2, and a running Job in each with a
/// caller placed on it, on a clock the test moves.
struct Starts {
    rig: Rig,
    clock: Arc<Held>,
    alpha: String,
    beta: String,
    mate: String,
    for_mate: Caller,
    mine: String,
    for_mine: Caller,
    for_theirs: Caller,
    _home: TempDir,
}

async fn starts() -> Starts {
    let (peers, clock) = (Placing::nothing(), Arc::new(Held::started()));
    let (plant, ticking) = (Arc::clone(&peers), Arc::clone(&clock));
    let rig = rig_fitted(move |fittings| {
        fittings.peers = plant;
        fittings.clock = ticking;
    });
    let home = TempDir::new();
    let second = a_second_repository(&rig.fleet, &home);
    let (alpha, beta) = (project_holding(&rig, "Alpha", &[&rig.manifest]).await, project_holding(&rig, "Beta", &[&second]).await);
    let on = FirstMateContract { on: true, building_cap: Some(2), ..FirstMateContract::default() };
    Projects::save_first_mate(rig.fleet.as_ref(), alpha.clone(), on).await.expect("kept");
    let mate = session_of(&rig, &alpha).await;
    let for_mate = caller_on(&rig, &peers, &mate, 52_400);
    let mine = running(&rig, &rig.manifest, &alpha, "Alpha's Job").await;
    let for_mine = caller_on(&rig, &peers, &mine, 52_401);
    let theirs = running(&rig, &second, &beta, "Beta's Job").await;
    let for_theirs = caller_on(&rig, &peers, &theirs, 52_402);
    Starts { rig, clock, alpha, beta, mate, for_mate, mine, for_mine, for_theirs, _home: home }
}

/// A Job of `project` with its process running.
async fn running(rig: &Rig, manifest: &ipc::ManifestId, project: &str, title: &str) -> String {
    let id = job_in(rig, manifest, Some(project), title).await;
    rig.send(&SessionId::carried(&id), "go").await;
    eventually(|| async { rig.stand_in.process_of(&id).is_some() }).await;
    id
}

fn asked(title: &str) -> StartAnotherSession {
    StartAnotherSession {
        manifest_id: None,
        title: title.into(),
        message: format!("Do {title}."),
        group: None,
        after: None,
        also_after: Vec::new(),
        kind: None,
        workflow: None,
        plan: None,
        yields: false,
        apart: false,
        harness: None,
        model: None,
        effort: None,
    }
}

async fn started(starts: &Starts, caller: Caller, start: StartAnotherSession) -> SessionHeld {
    Arc::clone(&starts.rig.fleet).start_another_session(Some(caller), start).await.expect("answered")
}

async fn held_of(starts: &Starts, project: &str) -> Vec<HeldStart> {
    Projects::list_held_starts(starts.rig.fleet.as_ref(), project.to_string()).await.expect("listed").starts
}

async fn settled(starts: &Starts, start: &str, outcome: StartOutcome) -> Result<HeldStart, Refusal> {
    let settle = Projects::settle_start(Arc::clone(&starts.rig.fleet), starts.alpha.clone(), start.to_string(), SettleStart { outcome });
    api::asked_by(Some(starts.for_mate), settle).await
}

/// What `session`'s agent has been sent, each as the JSON line it was sent as, so a quote in it reads `\"`.
fn sent_to(starts: &Starts, session: &str) -> Vec<String> {
    starts.rig.stand_in.process_of(session).expect("running").sent.lock().unwrap().clone()
}

fn told(starts: &Starts, session: &str, words: &str) -> usize {
    sent_to(starts, session).iter().filter(|one| one.contains(words)).count()
}

/// The Jobs `job` started, as its ledger names them.
async fn started_by(starts: &Starts, job: &str) -> Vec<String> {
    let record = Arc::clone(&starts.rig.fleet).get_session(SessionId::carried(job)).await.expect("read").session;
    record.attachments.into_iter().filter(|one| one.kind == "started_to").map(|one| one.target).collect()
}

#[tokio::test]
async fn a_jobs_start_with_its_first_mate_running_is_held_for_it_and_told_to_it_once_with_the_cap() {
    let starts = starts().await;

    let held = started(&starts, starts.for_mine, asked("Fix the reader")).await;

    let to = held.to_first_mate.expect("it went to the first mate");
    assert!(held.session_id.as_str().is_empty() && held.held, "no Job was made: {:?}", held.session_id);
    assert!(to.said.contains("first mate"), "{}", to.said);
    assert!(started_by(&starts, &starts.mine).await.is_empty(), "nothing was started");
    let listed = held_of(&starts, &starts.alpha).await;
    assert_eq!(listed.len(), 1);
    assert_eq!((listed[0].id.as_str(), listed[0].job.as_str(), listed[0].title.as_str(), listed[0].state), (to.start.as_str(), starts.mine.as_str(), "Fix the reader", HeldStartState::Held));
    eventually(|| async { told(&starts, &starts.mate, &format!("start {}", to.start)) > 0 }).await;
    let said = sent_to(&starts, &starts.mate).into_iter().find(|one| one.contains("asked to start a Job")).expect("told");
    assert!(said.contains("Alpha's Job") && said.contains("Do Fix the reader.") && said.contains("settle_start"), "{said}");
    assert!(said.contains("His building cap for this project is 2 Jobs at once, and 1 of its Jobs are building now."), "{said}");
    assert_eq!(told(&starts, &starts.mate, "asked to start a Job"), 1, "told once");
}

/// What the first mate was told of `title`'s start.
fn start_said_of(starts: &Starts, title: &str) -> String {
    sent_to(starts, &starts.mate).into_iter().find(|one| one.contains("asked to start a Job") && one.contains(&format!("Do {title}."))).expect("told")
}

/// 'Building' means mid-turn: a Job idle on an open pull request fills none of the cap, and one whose turn works does.
#[tokio::test]
async fn idle_jobs_do_not_fill_the_building_cap_and_a_working_one_does() {
    let starts = starts().await;
    let other = running(&starts.rig, &starts.rig.manifest, &starts.alpha, "Alpha's second Job").await;
    let turn = |id: &str, to: ipc::SessionTurn| starts.rig.fleet.hosts().of(id).state().turn = to;
    turn(&starts.mine, ipc::SessionTurn::Idle);
    turn(&other, ipc::SessionTurn::Idle);

    started(&starts, starts.for_mine, asked("First")).await;
    eventually(|| async { told(&starts, &starts.mate, "Do First.") > 0 }).await;
    let said = start_said_of(&starts, "First");
    assert!(said.contains("cap for this project is 2 Jobs at once, and 0 of its Jobs are building now."), "two idle Jobs fill nothing: {said}");

    turn(&starts.mine, ipc::SessionTurn::Working { woken_by: None });
    started(&starts, starts.for_mine, asked("Second")).await;
    eventually(|| async { told(&starts, &starts.mate, "Do Second.") > 0 }).await;
    let said = start_said_of(&starts, "Second");
    assert!(said.contains("and 1 of its Jobs are building now."), "one working Job fills one: {said}");

    turn(&other, ipc::SessionTurn::Working { woken_by: None });
    started(&starts, starts.for_mine, asked("Third")).await;
    eventually(|| async { told(&starts, &starts.mate, "Do Third.") > 0 }).await;
    let said = start_said_of(&starts, "Third");
    assert!(said.contains("and 2 of its Jobs are building now."), "two working Jobs fill the cap: {said}");
}

#[tokio::test]
async fn a_jobs_start_with_no_first_mate_starts_as_before() {
    let starts = starts().await;

    let held = started(&starts, starts.for_theirs, asked("Fix the writer")).await;

    assert!(held.to_first_mate.is_none() && !held.session_id.as_str().is_empty(), "{held:?}");
    assert!(held_of(&starts, &starts.beta).await.is_empty() && held_of(&starts, &starts.alpha).await.is_empty());
}

/// **An `apart` start is his own ask a Job relays**, and his starts run at once.
#[tokio::test]
async fn an_apart_start_runs_at_once_with_the_first_mate_running() {
    let starts = starts().await;

    let held = started(&starts, starts.for_mine, StartAnotherSession { apart: true, ..asked("His own ask") }).await;

    assert!(held.to_first_mate.is_none() && !held.session_id.as_str().is_empty(), "{held:?}");
    assert!(held_of(&starts, &starts.alpha).await.is_empty(), "nothing is held for the first mate");
    assert_eq!(told(&starts, &starts.mate, "asked to start a Job"), 0, "and it is told nothing");
}

#[tokio::test]
async fn a_start_of_a_plan_group_marked_own_job_starts_at_once() {
    let starts = starts().await;
    let group = ipc::PlanGroupInput {
        sketches: Vec::new(),
        id: None,
        title: "The store".into(),
        agent: "rust-engineer".into(),
        paths: vec!["crates/store".into()],
        issue: None,
        gives: None,
        look: None,
        preview: false,
        lands_in: None,
        own_job: true,
        gate: Default::default(),
        tasks: vec![ipc::PlanTaskInput { id: None, title: "Add the table".into() }],
    };
    let plan = ipc::RecordPlan {
        headline: None,
        you_see: None,
        sketches: Vec::new(),
        summary: "You get a table.".into(),
        groups: vec![group],
        sketch: None,
        walk: None,
        ask_again: false,
        session_id: Some(SessionId::carried(&starts.mine)),
    };
    starts.rig.fleet.record_plan(None, plan, false).await.expect("recorded");

    let held = started(&starts, starts.for_mine, StartAnotherSession { group: Some("g1".into()), ..asked("Ignored") }).await;

    assert!(held.to_first_mate.is_none() && !held.session_id.as_str().is_empty(), "{held:?}");
    assert!(held_of(&starts, &starts.alpha).await.is_empty());
}

#[tokio::test]
async fn the_first_mates_settle_is_kept_and_the_asking_job_is_told_once() {
    let starts = starts().await;
    let first = started(&starts, starts.for_mine, asked("Fix the reader")).await.to_first_mate.expect("held").start;
    let second = started(&starts, starts.for_mine, asked("Fix the logger")).await.to_first_mate.expect("held").start;
    let its_job = job_in(&starts.rig, &starts.rig.manifest, Some(&starts.alpha), "The reader").await;

    let done = settled(&starts, &first, StartOutcome::Started { session_id: its_job.clone() }).await.expect("settled");
    assert_eq!((done.state, done.outcome), (HeldStartState::Settled, Some(StartOutcome::Started { session_id: its_job.clone() })));
    eventually(|| async { told(&starts, &starts.mine, &format!("started Job {its_job} for your start")) == 1 }).await;

    let elsewhere = settled(&starts, &second, StartOutcome::Filed { reference: "armada-a3f2".into() }).await.expect_err("no such ask");
    assert!(format!("{elsewhere:?}").contains("fleet.start_refused") && format!("{elsewhere:?}").contains("file_ask"), "{elsewhere:?}");
    let filing = |project: &str| FileAsk { project: project.to_string(), kind: AskKind::Idea, words: "Fix the logger".into(), title: None, features: Vec::new(), note: None };
    let theirs = starts.rig.fleet.ask_kept(filing(&starts.beta)).await.expect("filed in Beta").ask_id;
    let other = settled(&starts, &second, StartOutcome::Filed { reference: theirs }).await.expect_err("an ask of another project");
    assert!(format!("{other:?}").contains("fleet.start_refused"), "{other:?}");
    let ask = starts.rig.fleet.ask_kept(filing(&starts.alpha)).await.expect("filed").ask_id;
    settled(&starts, &second, StartOutcome::Filed { reference: ask.clone() }).await.expect("filed");
    eventually(|| async { told(&starts, &starts.mine, &format!("as ask {ask} and started no Job")) == 1 }).await;

    let twice = settled(&starts, &first, StartOutcome::Dropped { reason: "done".into() }).await.expect_err("settled already");
    assert!(format!("{twice:?}").contains("fleet.start_settled"), "{twice:?}");
    let blank = settled(&starts, &second, StartOutcome::Filed { reference: " ".into() }).await.expect_err("blank");
    assert!(format!("{blank:?}").contains("fleet.start_refused"), "{blank:?}");
    let unknown = settled(&starts, "nope", StartOutcome::Queued).await.expect_err("no such start");
    assert!(format!("{unknown:?}").contains("fleet.no_such_start"), "{unknown:?}");
    assert_eq!(told(&starts, &starts.mine, "started Job"), 1, "told once");
    assert!(started_by(&starts, &starts.mine).await.is_empty(), "Fleet started nothing itself");
}

/// **Nothing waits on the first mate alone**: a start it leaves for 15 minutes starts in the asking Job's name, and the
/// Job is told.
#[tokio::test]
async fn a_start_the_first_mate_leaves_past_the_hold_starts_as_before_and_stays_listed_as_lapsed() {
    let starts = starts().await;
    let start = started(&starts, starts.for_mine, asked("Fix the reader")).await.to_first_mate.expect("held").start;

    starts.rig.fleet.first_mate_starts_lapsed().await;
    assert!(started_by(&starts, &starts.mine).await.is_empty(), "held: nothing started");
    assert_eq!(held_of(&starts, &starts.alpha).await[0].state, HeldStartState::Held);

    starts.clock.on(15 * 60);
    starts.rig.fleet.first_mate_starts_lapsed().await;

    let begun = started_by(&starts, &starts.mine).await;
    assert_eq!(begun.len(), 1, "it started below the Job that asked");
    let listed = held_of(&starts, &starts.alpha).await;
    assert_eq!((listed[0].id.as_str(), listed[0].state), (start.as_str(), HeldStartState::Lapsed));
    eventually(|| async { told(&starts, &starts.mine, "did not settle your start in 15 minutes") == 1 }).await;
    starts.rig.fleet.first_mate_starts_lapsed().await;
    assert_eq!(started_by(&starts, &starts.mine).await.len(), 1, "once");
    let late = settled(&starts, &start, StartOutcome::Queued).await.expect_err("lapsed");
    assert!(format!("{late:?}").contains("fleet.start_settled"), "{late:?}");
}

#[tokio::test]
async fn the_first_mate_settles_and_lists_starts_of_its_own_project_only() {
    let two = two().await;
    let path = |project: &str| format!("/projects/project/{project}/first_mate/starts");
    let settle = |project: &str| call("settle_start", "POST", format!("{}/s-1/settle", path(project)), Some(r#"{"outcome":{"kind":"queued"}}"#.to_string()));
    let list = |project: &str| call("list_held_starts", "GET", path(project), None);

    for own in [settle(&two.a), list(&two.a)] {
        assert_eq!(two.rig.fleet.call_held(two.caller_a, &own).await, None, "`{}` on its own project", own.operation);
    }
    for (other, words) in [(settle(&two.b), "settle a start a Job of Beta asked for"), (list(&two.b), "read the starts held for the first mate of Beta")] {
        let held = two.rig.fleet.call_held(two.caller_a, &other).await.expect("held");
        assert!(held.starts_with("fleet.operator_other_project"), "{held}");
        assert!(held.ends_with(words), "`{}` is held with what it asked: {held}", other.operation);
    }
}

/// **The first mate files an ask in its own project only**: `file_ask` names its project in its body, and another's is held.
#[tokio::test]
async fn the_first_mate_files_an_ask_in_its_own_project_only() {
    let two = two().await;
    let file = |project: &str| call("file_ask", "POST", "/asks/file".to_string(), Some(format!(r#"{{"project":"{project}","kind":"idea","words":"Fix the logger"}}"#)));

    assert_eq!(two.rig.fleet.call_held(two.caller_a, &file(&two.a)).await, None, "its own project");
    let held = two.rig.fleet.call_held(two.caller_a, &file(&two.b)).await.expect("held");
    assert!(held.starts_with("fleet.operator_other_project"), "{held}");
    assert!(held.ends_with("file an ask in Beta: Fix the logger"), "{held}");
    assert_eq!(two.rig.fleet.call_held(two.caller_b, &file(&two.b)).await, None, "Beta's own");
}

#[tokio::test]
async fn a_building_cap_of_0_is_refused_and_one_kept_is_read_back() {
    let two = two().await;
    let none = FirstMateContract { building_cap: Some(0), ..FirstMateContract::default() };
    let refused = Projects::save_first_mate(two.rig.fleet.as_ref(), two.a.clone(), none).await.expect_err("refused");
    assert!(format!("{refused:?}").contains("fleet.first_mate_refused") && format!("{refused:?}").contains("building cap of 0"), "{refused:?}");

    let three = FirstMateContract { building_cap: Some(3), ..FirstMateContract::default() };
    Projects::save_first_mate(two.rig.fleet.as_ref(), two.a.clone(), three).await.expect("kept");
    assert_eq!(Projects::get_first_mate(two.rig.fleet.as_ref(), two.a.clone()).await.expect("read").building_cap, Some(3));
}

/// The settle made as the first mate makes it through the door: settled, then kept in its record. Its act.
async fn settled_and_kept(starts: &Starts, start: &str, outcome: StartOutcome) -> FirstMateAct {
    let settle = SettleStart { outcome };
    let answer = settled(starts, start, settle.outcome.clone()).await.expect("settled");
    let path = format!("/projects/project/{}/first_mate/starts/{start}/settle", starts.alpha);
    let made = call("settle_start", "POST", path, Some(ipc::encode(&settle).expect("encodes")));
    starts.rig.fleet.first_mate_acted(starts.for_mate, &made, None, Ok(ipc::encode(&answer).expect("encodes").as_bytes())).await;
    acts_of(starts).await.pop().expect("kept")
}

async fn acts_of(starts: &Starts) -> Vec<FirstMateAct> {
    Projects::list_first_mate_acts(starts.rig.fleet.as_ref(), starts.alpha.clone(), None).await.expect("listed").acts
}

async fn undone(starts: &Starts, act: &str) -> Result<FirstMateAct, Refusal> {
    Projects::undo_first_mate_act(Arc::clone(&starts.rig.fleet), starts.alpha.clone(), act.to_string(), UndoFirstMateAct::default()).await
}

/// **A settle is kept in the record with the Job that asked, the start's title and its outcome's kind**, and a start
/// queued with as many of the project's Jobs building as the cap allows says so.
#[tokio::test]
async fn a_settle_is_kept_with_the_asking_job_the_title_and_the_outcome() {
    let starts = starts().await;
    let first = started(&starts, starts.for_mine, asked("Fix the reader")).await.to_first_mate.expect("held").start;
    let second = started(&starts, starts.for_mine, asked("Fix the logger")).await.to_first_mate.expect("held").start;
    let third = started(&starts, starts.for_mine, asked("Fix the writer")).await.to_first_mate.expect("held").start;

    let folded = settled_and_kept(&starts, &first, StartOutcome::Folded { session_id: starts.mine.clone() }).await;
    assert_eq!((folded.job.as_deref(), folded.words.as_str(), folded.detail.as_deref()), (Some(starts.mine.as_str()), "Fix the reader", Some("folded")));
    let under = settled_and_kept(&starts, &second, StartOutcome::Queued).await;
    assert_eq!((under.words.as_str(), under.detail.as_deref()), ("Fix the logger", Some("queued")), "1 of 2 building is under the cap");

    running(&starts.rig, &starts.rig.manifest, &starts.alpha, "Alpha's second Job").await;
    let past = settled_and_kept(&starts, &third, StartOutcome::Queued).await;
    assert_eq!((past.job.as_deref(), past.words.as_str()), (Some(starts.mine.as_str()), "Queued past the cap of 2, Fix the writer"));
    let dropped = settled_and_kept(&starts, &second, StartOutcome::Dropped { reason: "done already".into() }).await;
    assert_eq!((dropped.words.as_str(), dropped.detail.as_deref()), ("Fix the logger", Some("dropped")));
}

/// **He undoes a fold, a drop or a queue and the start is held for the first mate again**, its fifteen minutes from now,
/// and the first mate is told once each. A start that moved on since, and a start or a filing, are refused.
#[tokio::test]
async fn undoing_a_fold_a_drop_or_a_queue_holds_the_start_again_and_tells_the_first_mate_once() {
    let starts = starts().await;
    let start = started(&starts, starts.for_mine, asked("Fix the reader")).await.to_first_mate.expect("held").start;
    let again = format!("He undid how you settled start {start}");

    let folded = settled_and_kept(&starts, &start, StartOutcome::Folded { session_id: starts.mine.clone() }).await;
    starts.clock.on(20 * 60);
    assert!(undone(&starts, &folded.id).await.expect("undone").undone_at.is_some());
    let held = held_of(&starts, &starts.alpha).await.remove(0);
    assert_eq!((held.state, held.outcome, held.settled_at), (HeldStartState::Held, None, None));
    eventually(|| async { told(&starts, &starts.mate, &again) == 1 }).await;
    let said = sent_to(&starts, &starts.mate).into_iter().find(|one| one.contains(&again)).expect("told");
    assert!(said.contains("which you had folded") && said.contains("settle_start"), "{said}");
    starts.rig.fleet.first_mate_starts_lapsed().await;
    assert_eq!(held_of(&starts, &starts.alpha).await[0].state, HeldStartState::Held, "held from the undo, so not lapsed");
    let twice = format!("{:?}", undone(&starts, &folded.id).await.expect_err("once"));
    assert!(twice.contains("already undone"), "{twice}");

    let dropped = settled_and_kept(&starts, &start, StartOutcome::Dropped { reason: "done already".into() }).await;
    undone(&starts, &dropped.id).await.expect("undone");
    let queued = settled_and_kept(&starts, &start, StartOutcome::Queued).await;
    undone(&starts, &queued.id).await.expect("undone");
    assert_eq!(held_of(&starts, &starts.alpha).await[0].state, HeldStartState::Held);
    eventually(|| async { told(&starts, &starts.mate, &again) == 3 }).await;

    let queued = settled_and_kept(&starts, &start, StartOutcome::Queued).await;
    let its_job = job_in(&starts.rig, &starts.rig.manifest, Some(&starts.alpha), "The reader").await;
    let begun = settled_and_kept(&starts, &start, StartOutcome::Started { session_id: its_job }).await;
    let moved = format!("{:?}", undone(&starts, &queued.id).await.expect_err("moved on"));
    assert!(moved.contains("fleet.first_mate_act_not_undone") && moved.contains("settled as started"), "{moved}");
    let refused = format!("{:?}", undone(&starts, &begun.id).await.expect_err("a start stays"));
    assert!(refused.contains("fleet.first_mate_act_not_undone") && refused.contains("`started` settle_start"), "{refused}");
    assert_eq!(held_of(&starts, &starts.alpha).await[0].state, HeldStartState::Settled, "nothing changed");
    assert_eq!(told(&starts, &starts.mate, &again), 3, "told once an undo");
}

/// `session` made the lead of an open sub project of `project`.
async fn leading(starts: &Starts, session: &str) -> String {
    let sub = store::KeptSubProject {
        id: "sub-checkout".to_string(),
        project: starts.alpha.clone(),
        name: "Checkout".to_string(),
        goal: "A buyer pays in one step".to_string(),
        jobs: Vec::new(),
        features: Vec::new(),
        orchestrator: Some(session.to_string()),
        started_at: "2026-12-03T10:00:00Z".to_string(),
        not_yet_at: None,
        ended_at: None,
        release: None,
    };
    starts.rig.fleet.store().lock().await.put_sub_project(&sub).expect("kept");
    sub.id
}

/// **A lead's start goes through the first mate like any Job's**, which is told it is a lead's; its `allowed` starts it in
/// the lead's name, so the Job is the lead's own and one of its sub project's.
#[tokio::test]
async fn a_leads_start_goes_to_the_first_mate_and_allowed_makes_it_the_leads_own_job() {
    let starts = starts().await;
    let sub = leading(&starts, &starts.mine).await;

    let held = started(&starts, starts.for_mine, asked("Build the pay button")).await;
    let to = held.to_first_mate.expect("it went to the first mate");
    eventually(|| async { told(&starts, &starts.mate, &format!("start {}", to.start)) > 0 }).await;
    let said = sent_to(&starts, &starts.mate).into_iter().find(|one| one.contains("asked to start a Job")).expect("told");
    assert!(said.contains("This Job is a lead") && said.contains("allowed"), "{said}");

    let done = settled(&starts, &to.start, StartOutcome::Allowed).await.expect("settled");
    assert_eq!((done.state, done.outcome), (HeldStartState::Settled, Some(StartOutcome::Allowed)));
    let made = started_by(&starts, &starts.mine).await;
    assert_eq!(made.len(), 1, "started in the lead's name");
    let kept = starts.rig.fleet.store().lock().await.sub_project(&sub).unwrap().expect("kept");
    assert_eq!(kept.jobs, made, "one of its sub project's Jobs");
    eventually(|| async { told(&starts, &starts.mine, "let your start") > 0 }).await;
}

/// **A lead runs its Jobs two at a time**, whatever its project sets, and only the person changes that.
#[tokio::test]
async fn a_lead_runs_two_jobs_at_once_and_only_the_person_changes_it() {
    let starts = starts().await;
    leading(&starts, &starts.mine).await;
    assert_eq!(starts.rig.fleet.places_of(&starts.mine).await, 2);

    let own = ipc::ChangePlaces { session_id: None, places: 4 };
    let refused = Arc::clone(&starts.rig.fleet).places_changed(Some(starts.for_mine), own).await.expect_err("refused");
    assert!(format!("{refused:?}").contains("fleet.places_of_a_lead"), "{refused:?}");
    assert_eq!(starts.rig.fleet.places_of(&starts.mine).await, 2);

    let his = ipc::ChangePlaces { session_id: Some(SessionId::carried(&starts.mine)), places: 3 };
    Arc::clone(&starts.rig.fleet).places_changed(None, his).await.expect("his");
    assert_eq!(starts.rig.fleet.places_of(&starts.mine).await, 3, "his number wins");
}
