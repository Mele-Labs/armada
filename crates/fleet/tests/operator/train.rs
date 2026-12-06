//! The claim, written before the code: **while the train is on, a push to an offered branch that the Check bay
//! passes moves the offer to that commit, a moved branch stays on the list until the bay rules, and the train is
//! built once its cars have stood a couple of minutes.** `docs/concepts/fleet.md`, *The train*. Nothing here
//! compiles: the bay's verdict is handed in, and the preview check is the planted one.
//!
//! **And a boarded car's tests run in the test lane, the Job's choice else the test map's suggestion, and his Looks
//! good and Keep are kept at once and the Job lands once they pass; he switches a car off and the next build leaves it
//! out.** The lane's runner is planted, so no test runs either.

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use api::{Commands, Refusal, Sessions};
use fleet::train::Train;
use fleet::train_lane::LaneRun;
use fleet::test_support::tmp::TempDir;
use fleet_support::main_fix::a_fleet_serving;
use fleet_support::session_host::{Shared, StandIn};
use ipc::{AnswerReadyToTry, LaneState, OfferPreview, ReadyAnswer, SessionId, SwitchOffCar, TrainLane};

use super::build_notices::{commit_on, git, Rig};
use super::preview_offering::{a_job_offering, a_previewable_repository, branch_with, checked, code, holding, offer};
use super::ready_to_try::{closed_gates, planned_on_his_approve};

const WITH_A_BAY: &str = "version: 1\nid: 01FIXTUREMANIFEST\nbase: main\nchecks:\n  test:\n    run: cargo nextest run\n    one_test:\n      run: cargo nextest run -E test(/{}/)\n    narrow:\n      run: cargo nextest run\n      each: \"-p {}\"\n      under: crates\ncommands:\n  bay:\n    run: cargo check --workspace\ncheck_bay: [bay]\n";
const ON: &str = r#"{"features.checkBay": true, "features.train": true}"#;

/// The preview rig, serving a repository with a Check bay, under `settings`.
fn a_rig(settings: &str) -> Rig {
    let home = TempDir::new();
    std::fs::write(fleet_support::settings_json::settings_file_in(&home), settings).expect("settings.json");
    let stand_in = Arc::new(StandIn::default());
    let fleet = a_fleet_serving(&home, WITH_A_BAY).hosting_sessions_on(Arc::new(Shared(stand_in)), Duration::from_secs(600));
    let root = home.path();
    git(root, &["init", "-q", "-b", "main"]);
    git(root, &["commit", "-q", "--allow-empty", "-m", "base"]);
    let base = git(root, &["rev-parse", "HEAD"]);
    git(root, &["update-ref", "refs/remotes/origin/main", &base]);
    let build = commit_on(root, "armada/work", &base, "work");
    let rig = Rig { fleet: Arc::new(fleet), home, build };
    a_previewable_repository(&rig);
    rig
}

async fn kept(rig: &Rig, session: &str) -> Option<store::KeptPreviewOffered> {
    rig.fleet.store().lock().await.preview_offered_of(session, "armada/one").expect("read")
}

#[tokio::test]
async fn a_passed_push_to_an_offered_branch_boards_at_that_commit_keeping_what_the_job_said() {
    let rig = a_rig(ON);
    assert!(rig.fleet.train_on());
    let (session, tip) = a_job_offering(&rig, "armada/one", "crates/x/one.rs", "1").await;
    offer(&rig, &session, None, Some("Keeps one thing")).await.expect("offered");
    checked(&rig).await;
    let moved = branch_with(&rig, "armada/one", "armada/one", "crates/x/more.rs", "2");

    rig.fleet.previews_watched().await;
    checked(&rig).await;
    assert_eq!(kept(&rig, &session).await.map(|one| one.tip), Some(tip), "a moved branch waits for the bay at its last passed commit");

    rig.fleet.train_boarded(&session, None, &moved).await;
    assert_ne!(kept(&rig, &session).await.map(|one| one.tip), Some(moved.clone()), "a push that named no branch boards nothing");

    rig.fleet.train_boarded(&session, Some("armada/one"), &moved).await;
    checked(&rig).await;
    let boarded = kept(&rig, &session).await.expect("still offered");
    assert_eq!((boarded.tip.as_str(), boarded.about.as_str(), boarded.look.as_deref()), (moved.as_str(), "Keeps one thing", Some("Look at it")));
    assert_eq!(boarded.state, "ready");
    let offered = std::fs::read_to_string(rig.support().join("preview-offered")).unwrap_or_default();
    assert!(offered.starts_with(&format!("armada/one\t{moved}\t")), "{offered}");
}

#[tokio::test]
async fn with_the_train_off_a_moved_branch_leaves_the_list_and_a_pass_boards_nothing() {
    let rig = a_rig(r#"{"features.checkBay": true}"#);
    assert!(!rig.fleet.train_on());
    let (session, _) = a_job_offering(&rig, "armada/one", "crates/x/one.rs", "1").await;
    offer(&rig, &session, None, Some("Keeps one thing")).await.expect("offered");
    checked(&rig).await;
    let moved = branch_with(&rig, "armada/one", "armada/one", "crates/x/more.rs", "2");

    rig.fleet.train_boarded(&session, Some("armada/one"), &moved).await;
    rig.fleet.previews_watched().await;
    checked(&rig).await;

    assert_eq!(kept(&rig, &session).await, None);
}

#[test]
fn the_train_is_due_once_a_set_after_its_cars_have_stood_quiet() {
    let train = Train::default();
    train.quiet_for(Duration::from_secs(120));
    let start = Instant::now();
    let cars = "armada/one\tabc\ts1\tOne\n";

    assert!(!train.due(cars, start), "cars just seen wait");
    assert!(!train.due(cars, start + Duration::from_secs(119)));
    assert!(train.due(cars, start + Duration::from_secs(120)), "two quiet minutes build them");
    train.started(cars);
    assert!(!train.due(cars, start + Duration::from_secs(600)), "a set is built once");

    let more = "armada/one\tabc\ts1\tOne\narmada/two\tdef\ts2\tTwo\n";
    assert!(!train.due(more, start + Duration::from_secs(600)), "a new car starts the wait again");
    assert!(train.due(more, start + Duration::from_secs(720)));
    assert!(!train.due("# no car\n\n", start + Duration::from_secs(9000)), "no car, no build");
}

/// Runs nothing: fails the tests named in `failing`, and keeps what it was asked to run.
#[derive(Default)]
struct Planted {
    failing: Mutex<Vec<String>>,
    ran: Mutex<Vec<Vec<String>>>,
}

impl LaneRun for Planted {
    fn ran(&self, _tree: &Path, tests: &[String]) -> Result<(), Vec<String>> {
        self.ran.lock().unwrap().push(tests.to_vec());
        let failing = self.failing.lock().unwrap();
        let failed: Vec<String> = tests.iter().filter(|name| failing.contains(name)).cloned().collect();
        if failed.is_empty() { Ok(()) } else { Err(failed) }
    }
}

const ONE: &str = "armada/one";
/// A test file on the branch, so the suggestion for what it changed is `lane_one`.
const A_TEST: (&str, &str) = ("crates/x/tests/lane.rs", "#[test]\nfn lane_one() {}\n");

/// The train on, its lane run by a planted runner, and a Job holding `armada/one` with a test file on it, at its tip.
async fn a_lane(rig: &Rig) -> (Arc<Planted>, String, String) {
    let planted = Arc::new(Planted::default());
    rig.fleet.previewing().lane.running_with(planted.clone());
    let (session, _) = a_job_offering(rig, ONE, "crates/x/one.rs", "1").await;
    let tip = branch_with(rig, ONE, ONE, A_TEST.0, A_TEST.1);
    (planted, session, tip)
}

async fn offer_choosing(rig: &Rig, session: &str, tests: Option<Vec<&str>>) {
    let offer = OfferPreview {
        session_id: Some(SessionId::carried(session)),
        branch: None,
        about: Some("Keeps one thing".into()),
        look: Some("Look at it".into()),
        steps: None,
        approved: None,
        pictures: None,
        words: None,
        feature: None,
        tests: tests.map(|names| names.into_iter().map(str::to_string).collect()),
    };
    Arc::clone(&rig.fleet).offer_preview(None, offer).await.expect("offered");
    checked(rig).await;
}

async fn lane_at(rig: &Rig, tip: &str) -> Option<store::KeptLane> {
    rig.fleet.store().lock().await.build_note_of(ONE, tip).expect("read").expect("a note").lane
}

fn kept_lane(state: &str, failed: &[&str], dropped: &[&str]) -> Option<store::KeptLane> {
    let names = |these: &[&str]| these.iter().map(|one| one.to_string()).collect();
    Some(store::KeptLane { state: state.into(), failed: names(failed), dropped: names(dropped) })
}

async fn looks_good(rig: &Rig, session: &str, tip: &str) -> Result<ipc::ThreadReadyToTry, Refusal> {
    let asked = AnswerReadyToTry { session_id: SessionId::carried(session), branch: ONE.into(), tip: tip.into(), answer: ReadyAnswer::LooksGood };
    Commands::answer_ready_to_try(Arc::clone(&rig.fleet), asked).await
}

#[tokio::test]
async fn a_boarded_car_waits_in_the_lane_and_its_verdict_is_kept_at_its_tip() {
    let rig = a_rig(ON);
    let (planted, session, first) = a_lane(&rig).await;
    offer_choosing(&rig, &session, None).await;
    assert_eq!(lane_at(&rig, &first).await, kept_lane("waiting", &[], &[]), "an offer on the train queues its car");
    let moved = branch_with(&rig, ONE, ONE, "crates/x/more.rs", "2");

    rig.fleet.train_boarded(&session, Some(ONE), &moved).await;
    assert_eq!(lane_at(&rig, &moved).await, kept_lane("waiting", &[], &[]), "a boarded car is queued");
    rig.fleet.train_lane_drained().await;

    assert_eq!(*planted.ran.lock().unwrap(), [vec!["lane_one".to_string()]], "the newer tip replaced the queued one, and ran the map's suggestion");
    assert_eq!(lane_at(&rig, &moved).await, kept_lane("passed", &[], &[]));
    let card = rig.fleet.ready_cards_of(&session).await.into_iter().find(|card| card.tip == moved).expect("its card");
    assert_eq!(card.lane, Some(TrainLane { state: LaneState::Passed, failed: Vec::new(), dropped: Vec::new() }));
    assert!(!rig.thread_of(&session).await.iter().any(|said| said.starts_with("Tests")), "a clean pass tells nothing");
}

#[tokio::test]
async fn a_suggested_test_the_job_left_out_is_noted_on_the_car_and_told_once() {
    let rig = a_rig(ON);
    let (planted, session, tip) = a_lane(&rig).await;
    *planted.failing.lock().unwrap() = vec!["other_one".into()];
    offer_choosing(&rig, &session, Some(vec!["other_one"])).await;

    rig.fleet.train_lane_drained().await;
    offer_choosing(&rig, &session, Some(vec!["other_one"])).await;
    rig.fleet.train_lane_drained().await;

    assert_eq!(lane_at(&rig, &tip).await, kept_lane("failed", &["other_one"], &["lane_one"]));
    let sha7 = &tip[..7];
    let said = format!("Tests failed on the train at {sha7}: other_one. You left out tests the test map suggested: lane_one.");
    let thread = rig.thread_of(&session).await;
    assert_eq!(thread.iter().filter(|one| **one == said).count(), 1, "told once a verdict: {thread:?}");
}

/// How many of the Job's thread messages hold `part`.
async fn told_of(rig: &Rig, session: &str, part: &str) -> usize {
    rig.thread_of(session).await.iter().filter(|said| said.contains(part)).count()
}

const LANDS_AFTER: &str = "It lands once its tests pass at this tip";
const SAYS_LAND: &str = "says it looks good";

#[tokio::test]
async fn looks_good_before_the_tests_pass_is_kept_at_once_and_the_job_lands_when_they_pass() {
    let rig = a_rig(ON);
    let (planted, session, tip) = a_lane(&rig).await;
    *planted.failing.lock().unwrap() = vec!["lane_one".into()];
    planned_on_his_approve(&rig, &session).await;
    offer_choosing(&rig, &session, None).await;
    holding(&rig, &[(ONE, &tip)]);

    let answered = looks_good(&rig, &session, &tip).await.expect("kept before the lane ran");
    assert_eq!(answered.verdict, Some(ipc::NoteVerdict::Good));
    assert!(closed_gates(&rig, &session).await[0].as_deref().is_some_and(|fact| fact.contains("Ready to try")), "his approval is kept at once");
    assert_eq!((told_of(&rig, &session, LANDS_AFTER).await, told_of(&rig, &session, SAYS_LAND).await), (1, 1), "the Job hears it lands after the tests");

    rig.fleet.train_lane_drained().await;
    assert_eq!(told_of(&rig, &session, "Tests failed on the train").await, 1);
    assert_eq!(told_of(&rig, &session, SAYS_LAND).await, 1, "a failed lane tells it nothing to land");

    planted.failing.lock().unwrap().clear();
    offer_choosing(&rig, &session, Some(vec!["lane_one"])).await;
    rig.fleet.train_lane_drained().await;
    assert_eq!(told_of(&rig, &session, SAYS_LAND).await, 2, "the pass tells the Job to land it");
    assert_eq!(told_of(&rig, &session, "Land it.").await, 1);
}

#[tokio::test]
async fn looks_good_after_the_tests_pass_tells_the_job_to_land_at_once_and_the_lane_says_it_no_more() {
    let rig = a_rig(ON);
    let (_, session, tip) = a_lane(&rig).await;
    offer_choosing(&rig, &session, None).await;
    rig.fleet.train_lane_drained().await;
    holding(&rig, &[(ONE, &tip)]);

    looks_good(&rig, &session, &tip).await.expect("kept");

    assert_eq!((told_of(&rig, &session, "Land it.").await, told_of(&rig, &session, LANDS_AFTER).await), (1, 0));
}

#[tokio::test]
async fn keep_on_the_build_is_kept_for_a_car_whose_tests_have_not_passed_and_its_job_lands_when_they_pass() {
    let rig = a_rig(ON);
    let (planted, session, tip) = a_lane(&rig).await;
    *planted.failing.lock().unwrap() = vec!["lane_one".into()];
    planned_on_his_approve(&rig, &session).await;
    offer_choosing(&rig, &session, None).await;
    rig.fleet.train_lane_drained().await;
    holding(&rig, &[(ONE, &tip)]);
    crate::building::kept_in(&rig.support(), &fleet::kept_builds::fleet_label(), &[ONE], &[]);

    rig.fleet.keep_fleet_build_now().await.expect("kept");
    assert!(closed_gates(&rig, &session).await[0].as_deref().is_some_and(|fact| fact.contains("Kept in your build")), "his approval is kept at once");
    assert_eq!((told_of(&rig, &session, "lands once its tests pass").await, told_of(&rig, &session, "Land it").await), (1, 0));

    planted.failing.lock().unwrap().clear();
    offer_choosing(&rig, &session, Some(vec!["lane_one"])).await;
    rig.fleet.train_lane_drained().await;
    assert_eq!(told_of(&rig, &session, "Land it.").await, 1, "the pass tells the Job to land it");
}

#[tokio::test]
async fn a_car_switched_off_leaves_the_train_with_its_tip_withdrawn_and_its_job_told() {
    let rig = a_rig(ON);
    let (_, session, tip) = a_lane(&rig).await;
    offer_choosing(&rig, &session, None).await;

    let switched = Commands::switch_off_car(Arc::clone(&rig.fleet), SwitchOffCar { branch: ONE.into() }).await.expect("switched off");

    assert_eq!((switched.branch.as_str(), switched.session_id.as_str()), (ONE, session.as_str()));
    assert_eq!(kept(&rig, &session).await, None, "its offer is gone");
    let withdrawn = rig.fleet.store().lock().await.preview_withdrawn_all().expect("read");
    assert!(withdrawn.contains(&(ONE.to_string(), tip.clone())), "{withdrawn:?}");
    rig.fleet.train_lane_drained().await;
    assert_eq!(lane_at(&rig, &tip).await, kept_lane("waiting", &[], &[]), "its car left the lane");
    let thread = rig.thread_of(&session).await;
    assert!(thread.iter().any(|said| said == "The owner switched armada/one off the train, so the next build leaves it out."), "{thread:?}");
    assert_eq!(code(Commands::switch_off_car(Arc::clone(&rig.fleet), SwitchOffCar { branch: ONE.into() }).await), "fleet.train_car_unknown");
}
