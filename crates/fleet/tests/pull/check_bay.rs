//! The claim, written before the code: **while the Check bay is on, a Job's push is compiled once in the
//! bay and the Job is told what came of it, with the file and line of each error; and a Job building in
//! its own slot is refused.** `docs/concepts/manifest.md`, *The Check bay*.

use std::path::Path;
use std::time::{Duration, Instant};

use adapters::check_blame::CompileError;
use ipc::SessionId;

use fleet::check_bay::{bay_said, Car, CheckBay, Verdict, BAY_REFUSAL};
use fleet::test_support::tmp::TempDir;
use fleet_support::session_host::{denied, reason, rig_over, Rig};

const WITH_A_BAY: &str = "version: 1\nid: 01FIXTUREMANIFEST\ncommands:\n  bay:\n    run: cargo check --workspace\ncheck_bay: [bay]\n";
const WITHOUT: &str = "version: 1\nid: 01FIXTUREMANIFEST\n";

fn error(path: &str, line: u32, message: &str) -> CompileError {
    CompileError { path: path.into(), line: Some(line), message: message.into() }
}

#[test]
fn a_car_that_compiles_is_told_it_passed_and_how_long_after_its_push() {
    assert_eq!(bay_said("1b500c4", None, Duration::from_secs(48), &Verdict::Passed), "Check bay passed at 1b500c4, 48 s after the push.");
    assert_eq!(
        bay_said("1b500c4", None, Duration::from_secs(192), &Verdict::Passed),
        "Check bay passed at 1b500c4, 3 min 12 s after the push."
    );
}

#[test]
fn a_red_car_is_told_each_error_with_its_file_and_line() {
    let errors = vec![error("crates/fleet/src/daemon.rs", 212, "mismatched types"), error("crates/store/src/lib.rs", 9, "cannot find macro `nope`")];
    assert_eq!(
        bay_said("1b500c4", None, Duration::from_secs(61), &Verdict::Errors(errors)),
        "Check bay failed at 1b500c4, 61 s after the push:\n\
         - crates/fleet/src/daemon.rs:212: mismatched types\n\
         - crates/store/src/lib.rs:9: cannot find macro `nope`\n\
         Fix them, commit and push: the bay checks the new commit."
    );
}

#[test]
fn a_long_list_of_errors_is_cut_at_ten_and_the_rest_counted() {
    let errors: Vec<CompileError> = (1..=13).map(|line| error("crates/x/src/lib.rs", line, "e")).collect();
    let said = bay_said("1b500c4", None, Duration::from_secs(5), &Verdict::Errors(errors));
    assert!(said.contains("crates/x/src/lib.rs:10: e"), "{said}");
    assert!(!said.contains("crates/x/src/lib.rs:11: e"), "{said}");
    assert!(said.contains("- and 3 more"), "{said}");
}

#[test]
fn a_failure_with_no_error_to_place_is_told_with_its_last_lines() {
    let failed = Verdict::Failed { command: "bay".into(), tail: "error: the lock file needs to be updated\n".into() };
    let said = bay_said("1b500c4", None, Duration::from_secs(3), &failed);
    assert!(said.starts_with("Check bay failed at 1b500c4, 3 s after the push: `bay` named no error"), "{said}");
    assert!(said.contains("```\nerror: the lock file needs to be updated\n```"), "{said}");
}

#[test]
fn a_verdict_names_the_branch_it_checked_where_the_push_named_one() {
    assert_eq!(
        bay_said("1b500c4", Some("armada/file-viewer-wire"), Duration::from_secs(48), &Verdict::Passed),
        "Check bay passed at 1b500c4 on armada/file-viewer-wire, 48 s after the push."
    );
    let failed = Verdict::Failed { command: "bay".into(), tail: "boom\n".into() };
    let said = bay_said("1b500c4", Some("armada/file-viewer"), Duration::from_secs(3), &failed);
    assert!(said.starts_with("Check bay failed at 1b500c4 on armada/file-viewer, 3 s after the push: `bay`"), "{said}");
}

#[test]
fn a_newer_push_replaces_the_jobs_queued_car_and_a_repository_checks_one_at_a_time() {
    let bay = CheckBay::default();
    let push = |job: &str, branch: &str| Car { job: job.into(), worktree: format!("/w/{job}"), branch: Some(branch.into()), heard: Instant::now() };
    let branch = |car: Option<Car>| car.map(|car| (car.job, car.branch.unwrap_or_default()));
    bay.asked("armada", push("j1", "second"));
    bay.asked("armada", push("j2", "other"));
    bay.asked("armada", push("j1", "second"));
    assert_eq!(bay.due(), ["armada"]);
    assert!(bay.due().is_empty(), "the bay is busy already");
    assert_eq!(branch(bay.next("armada")), Some(("j1".into(), "second".into())), "the newer push of a branch takes the older one's place");
    assert_eq!(branch(bay.next("armada")), Some(("j2".into(), "other".into())));
    assert_eq!(branch(bay.next("armada")), None);
    bay.asked("armada", push("j3", "again"));
    assert_eq!(bay.due(), ["armada"], "a push after it emptied starts it again");
}

#[test]
fn a_job_pushing_from_two_slots_on_two_branches_has_a_car_for_each() {
    let bay = CheckBay::default();
    let push = |slot: u32, branch: &str| Car { job: "j1".into(), worktree: format!("/slots/slot-{slot}"), branch: Some(branch.into()), heard: Instant::now() };
    bay.asked("armada", push(23, "armada/file-viewer"));
    bay.asked("armada", push(13, "armada/file-viewer-wire"));
    bay.asked("armada", push(13, "armada/file-viewer-wire"));
    assert_eq!(bay.due(), ["armada"]);
    let first = bay.next("armada").expect("the first slot's car");
    assert_eq!((first.worktree.as_str(), first.branch.as_deref()), ("/slots/slot-23", Some("armada/file-viewer")));
    let second = bay.next("armada").expect("the second slot's car");
    assert_eq!((second.worktree.as_str(), second.branch.as_deref()), ("/slots/slot-13", Some("armada/file-viewer-wire")));
    assert!(bay.next("armada").is_none(), "a repeat push of a branch is one car");
}

/// A rig whose Manifest is `manifest` and whose settings.json says `settings`.
fn rig(manifest: &str, settings: &str) -> Rig {
    let home = TempDir::new();
    std::fs::write(fleet_support::settings_json::settings_file_in(&home), settings).expect("settings.json");
    let manifest = config::Manifest::parse(Path::new("armada.yml"), manifest).expect("parses");
    rig_over(home, |fittings| fittings.starting().manifest = manifest)
}

async fn bash(rig: &Rig, id: &SessionId, command: &str) -> ipc::GateAnswer {
    rig.gate(id, "Bash", &format!(r#"{{"command":"{command}"}}"#)).await
}

#[tokio::test]
async fn while_the_bay_is_on_a_build_in_the_slot_is_refused_and_a_test_is_not() {
    let rig = rig(WITH_A_BAY, r#"{"features.checkBay": true}"#);
    let id = rig.start().await;

    for build in ["cargo build --workspace", "cargo check -p fleet", "armada check build"] {
        let answer = bash(&rig, &id, build).await;
        assert!(denied(&answer), "{build}: {answer:?}");
        assert_eq!(reason(&answer), BAY_REFUSAL, "{build}");
    }
    let test = bash(&rig, &id, "armada check test x").await;
    assert_ne!(reason(&test), BAY_REFUSAL);
}

#[tokio::test]
async fn with_the_setting_off_or_no_bay_named_a_build_is_left_to_the_slot() {
    for (manifest, settings) in [(WITH_A_BAY, "{}"), (WITH_A_BAY, r#"{"features.checkBay": false}"#), (WITHOUT, r#"{"features.checkBay": true}"#)] {
        let rig = rig(manifest, settings);
        let id = rig.start().await;
        let answer = bash(&rig, &id, "cargo build --workspace").await;
        assert_ne!(reason(&answer), BAY_REFUSAL, "{settings} over {manifest}");
    }
}

#[tokio::test]
async fn a_push_queues_a_car_only_while_the_bay_is_on() {
    for (settings, queued) in [(r#"{"features.checkBay": true}"#, true), ("{}", false)] {
        let rig = rig(WITH_A_BAY, settings);
        let id = rig.start().await;
        let session = rig.fleet.store().lock().await.session(id.as_str()).expect("read").expect("kept");

        rig.fleet.check_bay_asked(&session, Some("armada/job".into()));

        assert_eq!(!rig.fleet.check_bay().due().is_empty(), queued, "{settings}");
    }
}
