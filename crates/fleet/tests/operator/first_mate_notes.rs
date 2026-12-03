//! **A bug in Armada goes to Armada's first mate first**: the first mate of a project that holds Armada's own repository.
//! A report a Job of any project makes while it runs is told to it once and kept off his list until it settles it or the
//! hold passes; with it off, the report is his at once. What it did is kept on the report's own row. **His notes on a
//! screen of Armada wait on it the same way**, and take the path they took before once the hold passes unsettled or it
//! stops running. He reads every note, with what was done with it.
//! `fleet::project_session::notes`.

use std::sync::{Arc, Mutex};

use api::{Caller, Features, HostedSessions, Projects, Story};
use ipc::{BugReport, Event, FirstMateContract, ManifestId, NoteElement, NoteOutcome, NotePlace, NoteState, ReportBug, SendNotesToFeatures, SessionId, SessionNote, SettleNote};

use fleet::repositories::{Located, SetUp};
use fleet_support::peer::Placing;
use fleet_support::planted::Held;
use fleet_support::feature_library::{seeded, SOMEWHERE};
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
    armada: std::path::PathBuf,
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
    notes_sorted_by(None).await
}

/// [`notes`], its sorter answering what `judge` says where it is given.
async fn notes_sorted_by(judge: Option<Arc<testkit::FakeJudge>>) -> Notes {
    let (peers, clock) = (Placing::nothing(), Arc::new(Held::started()));
    let (plant, ticking) = (Arc::clone(&peers), Arc::clone(&clock));
    let rig = rig_fitted(move |fittings| {
        fittings.peers = plant;
        fittings.clock = ticking;
        if let Some(judge) = judge {
            fittings.judge = judge;
        }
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
    let armada = home.path().join("armada");
    Notes { rig, clock, shipyard, mate, caller, theirs, their_caller, job, armada, _home: home }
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

// His notes on a screen of Armada.

/// The Job that holds note `id`, where Fleet sent it to one.
async fn claimed(notes: &Notes, id: &str) -> Option<store::KeptNoteClaim> {
    notes.rig.fleet.store().lock().await.note_claim(id).expect("read")
}

fn on_screen(id: &str, said: &str) -> SessionNote {
    SessionNote {
        said: said.to_string(),
        address: "armada://native/Jobs".to_string(),
        note_id: Some(id.to_string()),
        place: NotePlace { selector: "button \"Rank\"".into(), element: NoteElement { tag: "button".into(), text: "Rank".into(), label: None }, location: "/".into(), ..NotePlace::default() },
        state: NoteState::default(),
        crop: None,
        job: Vec::new(),
    }
}

/// **Notes on Armada that no Job is on wait on Armada's first mate** in place of the Job Fleet would start, and those it
/// leaves unsettled past the hold get that Job then.
#[tokio::test]
async fn notes_on_armada_no_job_is_on_wait_on_its_first_mate_and_a_job_is_started_for_those_it_leaves() {
    let notes = notes().await;
    notes.rig.fleet.upsert_features(None, seeded(&notes.shipyard)).await.expect("seeded");
    let sent = SendNotesToFeatures {
        manifest_id: ManifestId::carried("armada"),
        project: Some(notes.shipyard.clone()),
        paths: vec![SOMEWHERE.to_string()],
        features: Vec::new(),
        words: "The rank chip clips".into(),
        notes: vec![on_screen("n-chip", "The rank chip clips"), on_screen("n-tab", "The tab is cut off")],
    };

    let routed = Arc::clone(&notes.rig.fleet).send_notes_to_features(sent).await.expect("routed");

    assert!(routed.started.is_none() && routed.offered.is_empty(), "no Job is started: {routed:?}");
    notes.rig.fleet.first_mate_notes_moved().await;
    eventually(|| async { sent_to(&notes.rig, &notes.mate).iter().any(|one| one.contains("(note n-chip)")) && sent_to(&notes.rig, &notes.mate).iter().any(|one| one.contains("(note n-tab)")) }).await;
    let told = sent_to(&notes.rig, &notes.mate).into_iter().find(|one| one.contains("(note n-chip)")).expect("told");
    assert!(told.contains("The rank chip clips") && told.contains("settle_note") && told.contains("one Job per feature area"), "{told}");
    assert_eq!(held_for(&notes, notes.caller).await, ["n-chip".to_string(), "n-tab".to_string()]);
    settled_by(&notes, Some(notes.caller), "n-tab", NoteOutcome::Dropped { reason: "the tab is fixed already".into() }).await.expect("settled");
    assert!(claimed(&notes, "n-chip").await.is_none(), "no Job holds it while it waits");

    notes.clock.on(15 * 60);
    notes.rig.fleet.first_mate_notes_moved().await;

    let started = claimed(&notes, "n-chip").await.expect("a Job was started for the note it left");
    assert!(!started.claimed_by.is_empty());
    assert!(claimed(&notes, "n-tab").await.is_none(), "the note it settled is not sent to it");
}

/// **A note left unsent on Armada waits on Armada's first mate** in place of the ask Fleet would file, and is filed once
/// the hold passes unsettled.
#[tokio::test]
async fn a_note_left_unsent_on_armada_waits_on_its_first_mate_and_is_filed_after_the_hold() {
    let judge = Arc::new(testkit::FakeJudge::saying("kind: new_ask\nask_kind: bug\nask: none\ntitle: Rank bar is too tight"));
    let notes = notes_sorted_by(Some(judge)).await;
    notes.rig.fleet.upsert_features(None, seeded(&notes.shipyard)).await.expect("seeded");
    notes.rig.fleet.notes_watch().note_wait_is(std::time::Duration::ZERO);
    notes.rig.fleet.sources_handed().await;
    let dir = notes.armada.join(".armada/annotations");
    std::fs::create_dir_all(&dir).expect("made");
    let body = "{\n  \"id\": \"n-rank\",\n  \"status\": \"open\",\n  \"text\": \"The rank bar is too tight\",\n  \"source\": { \"file\": \"crates/pages/voting/ranks.rs\" },\n  \"element\": { \"tag\": \"div\" },\n  \"screen\": \"takes\"\n}\n";
    std::fs::write(dir.join("n-rank.json"), body).expect("written");
    let asks = || async { notes.rig.fleet.list_feature_asks(notes.shipyard.clone(), None).await.expect("listed").asks };

    notes.rig.fleet.sources_handed().await;

    assert!(asks().await.is_empty(), "not filed while it waits");
    let held = notes.rig.fleet.store().lock().await.first_mate_note("n-rank").expect("read").expect("held");
    assert_eq!(held.kind, "annotation");
    notes.rig.fleet.first_mate_notes_moved().await;
    eventually(|| async { sent_to(&notes.rig, &notes.mate).iter().any(|one| one.contains("(note n-rank)")) }).await;

    notes.clock.on(15 * 60);
    notes.rig.fleet.first_mate_notes_moved().await;

    let filed = asks().await;
    assert_eq!(filed.iter().map(|one| one.first_row.as_str()).collect::<Vec<_>>(), ["note:n-rank"], "filed as before");
}

/// The notes as the person reads them, from Bridge: no caller.
async fn his_notes(notes: &Notes) -> Vec<ipc::FirstMateNote> {
    api::asked_by(None, Projects::list_notes(notes.rig.fleet.as_ref())).await.expect("listed").notes
}

/// The notes of two screens of Armada, sent while no Job is on them.
fn sent_on_armada(notes: &Notes) -> SendNotesToFeatures {
    SendNotesToFeatures {
        manifest_id: ManifestId::carried("armada"),
        project: Some(notes.shipyard.clone()),
        paths: vec![SOMEWHERE.to_string()],
        features: Vec::new(),
        words: "The rank chip clips".into(),
        notes: vec![on_screen("n-chip", "The rank chip clips"), on_screen("n-tab", "The tab is cut off")],
    }
}

/// **The person reads every note held for a first mate**, settled ones too, each by its own id with what was done with
/// it, while the first mate reads only what it still owes.
#[tokio::test]
async fn he_reads_every_note_with_what_was_done_with_it() {
    let notes = notes().await;
    notes.rig.fleet.upsert_features(None, seeded(&notes.shipyard)).await.expect("seeded");
    let bug = reported(&notes, "Preview restart drops the lease").await;
    Arc::clone(&notes.rig.fleet).send_notes_to_features(sent_on_armada(&notes)).await.expect("routed");
    let dropped = NoteOutcome::Dropped { reason: "the tab is fixed already".into() };
    settled_by(&notes, Some(notes.caller), "n-tab", dropped.clone()).await.expect("settled");

    let read = his_notes(&notes).await;

    let mut ids: Vec<&str> = read.iter().map(|one| one.id.as_str()).collect();
    ids.sort_unstable();
    let mut expected = vec![bug.as_str(), "n-chip", "n-tab"];
    expected.sort_unstable();
    assert_eq!(ids, expected, "every note, the settled one too");
    let note = |id: &str| read.iter().find(|one| one.id == id).expect("listed").clone();
    assert_eq!(note(bug.as_str()).kind, ipc::NoteKind::Bug);
    assert_eq!(note("n-chip").kind, ipc::NoteKind::Annotation);
    assert!(note("n-chip").settled.is_none() && note("n-chip").lapsed_at.is_none(), "it still waits");
    let tab = note("n-tab").settled.expect("what was done with it");
    assert_eq!((tab.outcome, tab.by.as_str()), (dropped, notes.mate.as_str()));
    let mut owed = held_for(&notes, notes.caller).await;
    owed.sort_unstable();
    let mut unsettled = vec![bug.clone(), "n-chip".to_string()];
    unsettled.sort_unstable();
    assert_eq!(owed, unsettled, "the first mate reads only what it still owes");

    notes.clock.on(15 * 60);
    notes.rig.fleet.first_mate_notes_moved().await;

    let read = his_notes(&notes).await;
    let chip = read.iter().find(|one| one.id == "n-chip").expect("still listed");
    assert!(chip.lapsed_at.is_some() && chip.settled.is_none(), "it lapsed unsettled: {chip:?}");
}

/// **Nothing waits on a first mate that is not running**: once Armada's first mate stops, the next tick sends what was
/// held for it down the path it takes without one, before the hold passes.
#[tokio::test]
async fn what_waits_on_a_first_mate_that_stops_is_his_on_the_next_tick() {
    let notes = notes().await;
    notes.rig.fleet.upsert_features(None, seeded(&notes.shipyard)).await.expect("seeded");
    let bug = reported(&notes, "Preview restart drops the lease").await;
    Arc::clone(&notes.rig.fleet).send_notes_to_features(sent_on_armada(&notes)).await.expect("routed");
    notes.rig.fleet.first_mate_notes_moved().await;
    assert!(claimed(&notes, "n-chip").await.is_none(), "held while it runs");
    let seen: Arc<Mutex<Vec<ipc::BugReports>>> = Arc::default();
    let heard = Arc::clone(&seen);
    notes.rig.fleet.events().tap(move |event| {
        if let Event::BugReportsChanged(reports) = event {
            heard.lock().unwrap().push(reports.clone());
        }
    });

    switched(&notes.rig, &notes.shipyard, false).await;
    notes.rig.fleet.first_mate_notes_moved().await;

    assert!(claimed(&notes, "n-chip").await.is_some(), "a Job was started for the notes at once");
    assert!(claimed(&notes, "n-tab").await.is_some());
    assert!(seen.lock().unwrap().iter().any(|one| listed(&one.reports, &bug)), "the bug is published as his");
    let kept = notes.rig.fleet.store().lock().await.first_mate_note(&bug).expect("read").expect("kept");
    assert!(kept.lapsed_at.is_some() && kept.outcome.is_none(), "lapsed unsettled");
}
