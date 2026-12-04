//! The claim, written before the code: **while the train is on, a push to an offered branch that the Check bay
//! passes moves the offer to that commit, a moved branch stays on the list until the bay rules, and the train is
//! built once its cars have stood a couple of minutes.** `docs/concepts/fleet.md`, *The train*. Nothing here
//! compiles: the bay's verdict is handed in, and the preview check is the planted one.

use std::sync::Arc;
use std::time::{Duration, Instant};

use fleet::train::Train;
use fleet::test_support::tmp::TempDir;
use fleet_support::main_fix::a_fleet_serving;
use fleet_support::session_host::{Shared, StandIn};

use super::build_notices::{commit_on, git, Rig};
use super::preview_offering::{a_job_offering, a_previewable_repository, branch_with, checked, offer};

const WITH_A_BAY: &str = "version: 1\nid: 01FIXTUREMANIFEST\nbase: main\ncommands:\n  bay:\n    run: cargo check --workspace\ncheck_bay: [bay]\n";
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
