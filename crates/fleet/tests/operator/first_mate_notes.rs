//! **A bug in Armada goes to Armada's first mate first**: the first mate of a project that holds Armada's own repository.
//! A report a Job of any project makes while it runs is told to it once and kept off his list until it settles it or the
//! hold passes; with it off, the report is his at once. What it did is kept on the report's own row.
//! `fleet::project_session::notes`.

use std::sync::{Arc, Mutex};

use api::{Caller, Projects};
use ipc::{BugReport, Event, FirstMateContract, ManifestId, NoteOutcome, ReportBug, SessionId, SettleNote};

use fleet::repositories::{Located, SetUp};
use fleet_support::peer::Placing;
use fleet_support::planted::Held;
use fleet_support::projects::a_second_repository;
use fleet_support::session_host::{eventually, rig_fitted, Rig};
use fleet::test_support::tmp::TempDir;

use crate::project_gate::{caller_on, job_in, project_holding, session_of};

/// A project holding Armada's own repository and one holding another, each with its first mate on and running, and a Job
/// in the second, on a clock the test moves.
struct Notes {
    rig: Rig,
    clock: Arc<Held>,
    shipyard: String,
    mate: String,
    caller: Caller,
    theirs: String,
    their_caller: Caller,
    job: String,
    _home: TempDir,
}

/// Serves a repository whose manifest is Armada's own, `armada`.
fn armadas_own_repository(rig: &Rig, home: &TempDir) -> ManifestId {
    let root = home.path().join("armada").to_string_lossy().to_string();
    std::fs::create_dir_all(&root).expect("a folder");
    let manifest = config::Manifest::parse(&std::path::Path::new(&root).join("armada.yml"), "version: 1\nid: armada\n").expect("a Manifest");
    rig.fleet
        .repositories()
        .add(Located { root: root.clone(), records_root: root, set_up: Some(SetUp::of(manifest, Default::default())) })
        .expect("served");
    ManifestId::carried("armada")
}

async fn switched(rig: &Rig, project: &str, on: bool) {
    let contract = FirstMateContract { on, ..FirstMateContract::default() };
    Projects::save_first_mate(rig.fleet.as_ref(), project.to_string(), contract).await.expect("kept");
}

async fn notes() -> Notes {
    let (peers, clock) = (Placing::nothing(), Arc::new(Held::started()));
    let (plant, ticking) = (Arc::clone(&peers), Arc::clone(&clock));
    let rig = rig_fitted(move |fittings| {
        fittings.peers = plant;
        fittings.clock = ticking;
    });
    let home = TempDir::new();
    let armada = armadas_own_repository(&rig, &home);
    let second = a_second_repository(&rig.fleet, &home);
    let (shipyard, beta) = (project_holding(&rig, "Shipyard", &[&armada]).await, project_holding(&rig, "Beta", &[&second]).await);
    switched(&rig, &shipyard, true).await;
    switched(&rig, &beta, true).await;
    let (mate, theirs) = (session_of(&rig, &shipyard).await, session_of(&rig, &beta).await);
    let (caller, their_caller) = (caller_on(&rig, &peers, &mate, 52_400), caller_on(&rig, &peers, &theirs, 52_401));
    let job = job_in(&rig, &second, Some(&beta), "Beta's Job").await;
    Notes { rig, clock, shipyard, mate, caller, theirs, their_caller, job, _home: home }
}

async fn reported(notes: &Notes, title: &str) -> String {
    let report = ReportBug {
        title: title.into(),
        what: "The preview restart dropped the slot's lease.".into(),
        steps: vec!["Press Refresh preview".into()],
        errors: Vec::new(),
        logs: Vec::new(),
        session_id: Some(SessionId::carried(&notes.job)),
    };
    notes.rig.fleet.bug_reported(None, report).await.expect("kept").report_id
}

/// His list of bug reports.
async fn his(notes: &Notes) -> Vec<BugReport> {
    notes.rig.fleet.bug_reports_listed().await.expect("listed").reports
}

fn listed(reports: &[BugReport], id: &str) -> bool {
    reports.iter().any(|one| one.id == id)
}

fn sent_to(rig: &Rig, session: &str) -> Vec<String> {
    rig.stand_in.process_of(session).expect("running").sent.lock().unwrap().clone()
}

async fn settled_by(notes: &Notes, caller: Option<Caller>, note: &str, outcome: NoteOutcome) -> Result<ipc::FirstMateNote, api::Refusal> {
    api::asked_by(caller, Projects::settle_note(notes.rig.fleet.as_ref(), note.to_string(), SettleNote { outcome })).await
}

async fn held_for(notes: &Notes, caller: Caller) -> Vec<String> {
    let listed = api::asked_by(Some(caller), Projects::list_notes(notes.rig.fleet.as_ref())).await.expect("listed");
    listed.notes.into_iter().map(|one| one.id).collect()
}

#[tokio::test]
async fn a_bug_a_job_reports_while_armadas_first_mate_runs_is_told_to_it_once_and_kept_off_his_list() {
    let notes = notes().await;
    let id = reported(&notes, "Preview restart drops the lease").await;

    assert!(!listed(&his(&notes).await, &id), "it waits on Armada's first mate");
    notes.rig.fleet.first_mate_notes_moved().await;
    notes.rig.fleet.first_mate_notes_moved().await;
    let marker = format!("(note {id})");
    eventually(|| async { sent_to(&notes.rig, &notes.mate).iter().any(|one| one.contains(&marker)) }).await;
    let told: Vec<String> = sent_to(&notes.rig, &notes.mate).into_iter().filter(|one| one.contains(&marker)).collect();
    assert_eq!(told.len(), 1, "told once: {told:?}");
    assert!(told[0].contains("Preview restart drops the lease") && told[0].contains("Beta's Job") && told[0].contains("settle_note") && told[0].contains("15 minutes"), "{}", told[0]);
    assert!(!sent_to(&notes.rig, &notes.theirs).iter().any(|one| one.contains(&marker)), "another project's first mate is told nothing");

    assert_eq!(held_for(&notes, notes.caller).await, [id.clone()], "Armada's first mate reads it");
    assert!(held_for(&notes, notes.their_caller).await.is_empty(), "and no other first mate does");
}

#[tokio::test]
async fn with_armadas_first_mate_off_a_bug_is_his_at_once() {
    let notes = notes().await;
    switched(&notes.rig, &notes.shipyard, false).await;

    let id = reported(&notes, "Preview restart drops the lease").await;

    assert!(listed(&his(&notes).await, &id), "it is his, as before");
    assert!(notes.rig.fleet.store().lock().await.first_mate_note(&id).expect("read").is_none(), "nothing is held");
}

#[tokio::test]
async fn a_settle_needs_what_it_names_and_only_the_first_mate_it_was_held_for_makes_it() {
    let notes = notes().await;
    let id = reported(&notes, "Preview restart drops the lease").await;
    let code = |refused: Result<ipc::FirstMateNote, api::Refusal>| format!("{:?}", refused.expect_err("refused"));

    let blank = code(settled_by(&notes, Some(notes.caller), &id, NoteOutcome::Dropped { reason: "  ".into() }).await);
    assert!(blank.contains("fleet.note_settle_refused"), "a drop needs its reason: {blank}");
    let theirs = code(settled_by(&notes, Some(notes.their_caller), &id, NoteOutcome::Dropped { reason: "a repeat".into() }).await);
    assert!(theirs.contains("fleet.note_not_yours"), "{theirs}");
    let nobody = code(settled_by(&notes, None, &id, NoteOutcome::Held).await);
    assert!(nobody.contains("fleet.not_the_operator"), "{nobody}");
    let unknown = code(settled_by(&notes, Some(notes.caller), "nothing-held", NoteOutcome::Held).await);
    assert!(unknown.contains("fleet.no_such_held_note"), "{unknown}");
    let itself = code(settled_by(&notes, Some(notes.caller), &id, NoteOutcome::MergedInto { note: id.clone() }).await);
    assert!(itself.contains("fleet.note_settle_refused"), "{itself}");

    assert!(!listed(&his(&notes).await, &id), "nothing was settled, so it still waits");
}

#[tokio::test]
async fn what_the_first_mate_did_is_on_the_reports_own_row() {
    let notes = notes().await;
    let id = reported(&notes, "Preview restart drops the lease").await;
    let seen: Arc<Mutex<Vec<ipc::BugReports>>> = Arc::default();
    let heard = Arc::clone(&seen);
    notes.rig.fleet.events().tap(move |event| {
        if let Event::BugReportsChanged(reports) = event {
            heard.lock().unwrap().push(reports.clone());
        }
    });

    let dropped = NoteOutcome::Dropped { reason: "a repeat of the lease bug".into() };
    let settled = settled_by(&notes, Some(notes.caller), &id, dropped.clone()).await.expect("settled");

    assert_eq!(settled.settled.as_ref().map(|one| (&one.outcome, one.by.as_str())), Some((&dropped, notes.mate.as_str())));
    let row = his(&notes).await.into_iter().find(|one| one.id == id).expect("his row carries it");
    assert_eq!(row.settled.map(|one| one.outcome), Some(dropped.clone()));
    let published = seen.lock().unwrap().last().cloned().expect("his list was published");
    assert!(published.reports.iter().any(|one| one.id == id && one.settled.as_ref().is_some_and(|settled| settled.outcome == dropped)));
    assert!(held_for(&notes, notes.caller).await.is_empty(), "a settled note is no longer held");
}

#[tokio::test]
async fn a_bug_its_first_mate_leaves_reaches_him_unsettled_after_the_hold() {
    let notes = notes().await;
    let id = reported(&notes, "Preview restart drops the lease").await;
    let seen: Arc<Mutex<Vec<ipc::BugReports>>> = Arc::default();
    let heard = Arc::clone(&seen);
    notes.rig.fleet.events().tap(move |event| {
        if let Event::BugReportsChanged(reports) = event {
            heard.lock().unwrap().push(reports.clone());
        }
    });

    notes.rig.fleet.first_mate_notes_moved().await;
    assert!(seen.lock().unwrap().is_empty(), "held: nothing is published");
    notes.clock.on(15 * 60);
    notes.rig.fleet.first_mate_notes_moved().await;
    notes.rig.fleet.first_mate_notes_moved().await;

    let published = seen.lock().unwrap().clone();
    assert_eq!(published.len(), 1, "published once for it");
    let row = published[0].reports.iter().find(|one| one.id == id).expect("his now");
    assert!(row.settled.is_none(), "unsettled");
    assert!(listed(&his(&notes).await, &id));
    assert!(held_for(&notes, notes.caller).await.is_empty(), "no longer held for the first mate");
}
