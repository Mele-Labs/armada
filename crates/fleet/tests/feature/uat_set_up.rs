//! A UAT round's Set up: **it reads the round's environment and changes nothing**. A site that answers is ready and one
//! that does not is not; a site's version is compared with the round's; a version command waits on his Allow of the
//! environment's commands and runs once he gave it; an allowed command is looked up, never run; an account answers
//! the sign-in seam armada-90r5.4 fills. The newest Set up is kept on the round. armada-90r5.3.
//!
//! Hermetic: the sender, the shell and the secrets are planted, so no socket opens and no process starts.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use adapter_traits::{EnvironmentShell, Incoming, Outgoing, Printed, RequestFailure, RequestSender};
use api::{Features, HostedSessions};
use ipc::{
    AnswerWaiting, CheckedBy, ConfirmTestCase, DraftTestCases, SessionId, SetUpCheck, SetUpOutcome, SetUpPart, SetUpUatRound, SignInStanding, StartUatRound, StartUatSession, TestCaseWords,
    TestStep, UatRound, WaitingItem, WaitingSource,
};

use fleet_support::agent_starts::{caller, rigged_fitted, Rig};
use fleet_support::daemon::workflow_named;
use fleet_support::feature_library::VOTING;
use fleet_support::feature_reads::a_job;
#[allow(unused_imports)]
use fleet_support::uat_set_up::*;


#[tokio::test]
async fn set_up_reads_each_part_of_the_environment_and_runs_nothing_he_has_not_allowed() {
    let uat = uat();
    let (round, job, _) = a_session(&uat).await;
    std::fs::create_dir_all(PathBuf::from(&uat.root).join("logs")).unwrap();
    std::fs::write(PathBuf::from(&uat.root).join("logs/app.log"), "09:00 booted\n09:01 order 7 placed\n\n").unwrap();
    uat.shell.found.lock().unwrap().push("./scripts/reset-db".to_string());

    let set = SetUpUatRound { round: round.id.clone(), session_id: Some(job.clone()) };
    let set_up = uat.rig.fleet.set_up_uat_round(None, set).await.expect("set up");
    let checks = &set_up.checks;
    let outcome = |part, name| (found(checks, part, name).outcome, found(checks, part, name).said.clone());

    assert_eq!(outcome(SetUpPart::Site, "shop"), (SetUpOutcome::Ready, "Answered 200.".to_string()), "a {{{{name}}}} is filled as a send fills it");
    assert_eq!(outcome(SetUpPart::Version, "shop"), (SetUpOutcome::NotReady, "Runs `0.8.9`, not 0.9.0.".to_string()));
    let admin = outcome(SetUpPart::Site, "admin");
    assert_eq!(admin.0, SetUpOutcome::NotReady, "a site that does not connect does not answer");
    assert!(admin.1.contains("connection refused"), "{}", admin.1);
    assert_eq!(outcome(SetUpPart::Version, "admin"), (SetUpOutcome::Waiting, "Waits on your Allow of the commands staging runs.".to_string()));
    assert_eq!(outcome(SetUpPart::Log, "log"), (SetUpOutcome::Ready, "Last line: 09:01 order 7 placed".to_string()));
    assert_eq!(outcome(SetUpPart::Command, "reset-db").0, SetUpOutcome::Ready);
    assert_eq!(outcome(SetUpPart::Command, "flush-cache"), (SetUpOutcome::NotReady, "`flush-cache` is no command in your login shell and no file.".to_string()));
    let account = found(checks, SetUpPart::Account, "tester-a");
    assert_eq!(account.outcome, SetUpOutcome::Waiting, "an account naming no way to sign in is his to sign in once");
    assert!(matches!(account.sign_in, Some(SignInStanding::Yours { .. })), "{:?}", account.sign_in);
    assert_eq!(items(&uat.rig, &job, WaitingSource::AccountSignIn).await.len(), 1, "and he is asked on the session's Needs you");

    assert!(uat.shell.ran.lock().unwrap().is_empty(), "nothing ran: the version command waits on him, and an allowed command is only looked up");
    let sent = uat.sites.0.lock().unwrap().clone();
    assert!(sent.iter().all(|one| one.starts_with("GET ")), "Set up only reads: {sent:?}");

    let asks = items(&uat.rig, &job, WaitingSource::SecretCommands).await;
    let [ask] = &asks[..] else { panic!("one ask: {asks:?}") };
    let allow = ask.options[0].description.clone().unwrap_or_default();
    assert!(allow.contains("`print-admin-version`"), "the Allow names the version command: {allow}");

    let read = uat.rig.fleet.get_uat_round(None, round.id.clone()).await.expect("read");
    assert_eq!(read.set_up, Some(set_up), "the newest Set up is the round's");
}

#[tokio::test]
async fn a_version_command_runs_once_he_allowed_the_environments_commands() {
    let uat = uat();
    let (round, job, other) = a_session(&uat).await;
    uat.shell.prints.lock().unwrap().insert("print-admin-version".to_string(), printed("0.9.0\nbuilt at 09:00\n"));
    let set = SetUpUatRound { round: round.id.clone(), session_id: Some(job.clone()) };
    uat.rig.fleet.set_up_uat_round(None, set.clone()).await.expect("set up");
    let ask = items(&uat.rig, &job, WaitingSource::SecretCommands).await.remove(0);

    pressed(&uat.rig, &job, &ask.id, 0).await.expect("allowed");
    let set_up = uat.rig.fleet.set_up_uat_round(None, set).await.expect("set up again");
    let version = found(&set_up.checks, SetUpPart::Version, "admin");
    assert_eq!((version.outcome, version.said.as_str()), (SetUpOutcome::Ready, "Runs 0.9.0."), "its first line is the version");
    assert_eq!(*uat.shell.ran.lock().unwrap(), ["print-admin-version".to_string()]);

    let by_other = uat.rig.fleet.set_up_uat_round(None, SetUpUatRound { round: round.id.clone(), session_id: Some(other) }).await.expect_err("refused");
    assert_eq!(by_other.error().code, "fleet.uat_session_not_running", "a Job that is no session of the round");
}
