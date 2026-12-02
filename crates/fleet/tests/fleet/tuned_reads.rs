//! Each number a setting now says is read where it is used. A value other than the shipped one, saved to
//! settings.json, moves the behaviour; a read that still used the constant it replaced would not move.
//! The families that already have a suite of their own carry their test there.

use std::sync::Arc;
use std::time::Duration;

use adapters::leasing::disk::Policy;
use ipc::AutopilotDecision;
use testkit::FakeJudge;

use fleet_support::autopilot_decisions::{item, keep, started, SURE_OF_THE_FIRST};
use fleet_support::session_host::{rig_fitted, Rig};
use fleet_support::subagent_cache_ttl::rig_with;
use fleet::test_support::tmp::TempDir;
use fleet::headroom::Bytes;

/// A rig whose call answers `answer` and whose settings.json holds `contents`.
fn rig_calling_under(answer: &str, contents: &str) -> (Rig, Arc<FakeJudge>, TempDir) {
    let judge = Arc::new(FakeJudge::saying(answer));
    let held = Arc::clone(&judge);
    let home = TempDir::new();
    let file = fleet_support::settings_json::settings_file_in(&home);
    std::fs::write(&file, contents).unwrap();
    let rig = rig_fitted(move |fittings| {
        fittings.judge = held;
        fittings.settings =
            fleet::settings::MachineSettings::at(file, fleet_support::settings_json::supplied(), config::settings::Env::none());
    });
    (rig, judge, home)
}

#[tokio::test]
async fn a_running_turn_is_stuck_after_the_minutes_the_setting_says() {
    let (rig, _home) = rig_with("{}");
    assert_eq!(rig.fleet.stuck_after(), Duration::from_secs(10 * 60), "nothing saved ships ten minutes");
    let (rig, _home) = rig_with(r#"{"timeouts.turnStuckMinutes": 3}"#);
    assert_eq!(rig.fleet.stuck_after(), Duration::from_secs(3 * 60));
}

#[tokio::test]
async fn a_repair_and_a_quiet_step_run_to_the_minutes_the_settings_say() {
    let (rig, _home) = rig_with("{}");
    assert_eq!((rig.fleet.repair_limit(), rig.fleet.step_quiet_secs()), (Duration::from_secs(20 * 60), 30 * 60));
    let (rig, _home) = rig_with(r#"{"timeouts.repairMinutes": 45, "timeouts.stepQuietMinutes": 10}"#);
    assert_eq!((rig.fleet.repair_limit(), rig.fleet.step_quiet_secs()), (Duration::from_secs(45 * 60), 10 * 60));
}

/// With no grace the item is answered the moment it is raised. The grace it replaced was two minutes,
/// which leaves a fresh item for the agent.
#[tokio::test]
async fn autopilot_answers_an_item_once_it_has_waited_the_grace_the_setting_says() {
    let (rig, judge, _home) = rig_calling_under(SURE_OF_THE_FIRST, r#"{"timeouts.autopilotGraceSeconds": 0}"#);
    let id = rig.start().await;
    started(&rig, &[AutopilotDecision::Recommended]).await;
    let mut fresh = [item("a", "Which clock?", &["Frozen (Recommended)", "Fake"])];
    fresh[0].since = rig.fleet.now().as_str().to_string();
    keep(&rig, &id, &fresh).await;

    assert_eq!(rig.fleet.decision_pass().await.expect("passed"), 1);
    assert_eq!(judge.asked().len(), 1);
}

/// One call a pass, where four was the constant: the second of two questions waits for the next pass.
#[tokio::test]
async fn autopilot_makes_the_calls_a_pass_the_setting_says() {
    let (rig, judge, _home) = rig_calling_under(SURE_OF_THE_FIRST, r#"{"limits.autopilotCallsPerPass": 1}"#);
    let id = rig.start().await;
    started(&rig, &[AutopilotDecision::Recommended]).await;
    keep(
        &rig,
        &id,
        &[item("a", "Which clock?", &["Frozen (Recommended)", "Fake"]), item("b", "Which zone?", &["UTC (Recommended)", "Local"])],
    )
    .await;

    assert_eq!(rig.fleet.decision_pass().await.expect("passed"), 1);
    assert_eq!(judge.asked().len(), 1, "the second question was not asked about");
}

#[tokio::test]
async fn the_disk_policy_is_the_margin_and_ages_the_settings_say() {
    let (rig, _home) = rig_with("{}");
    assert_eq!(rig.fleet.disk_policy(), Policy::default(), "nothing saved ships the values the adapter's default holds");
    let (rig, _home) = rig_with(
        r#"{"limits.diskReclaimMarginGib": 50, "retention.freeSlotCacheHours": 5, "retention.freeSlotFolderHours": 48, "retention.heldSlotIdleHours": 12}"#,
    );
    let hours = |hours: u64| Duration::from_secs(hours * 60 * 60);
    assert_eq!(
        rig.fleet.disk_policy(),
        Policy { margin: Bytes::gibibytes(50).count(), incremental_after: hours(5), whole_after: hours(48), held_idle: hours(12) }
    );
}
