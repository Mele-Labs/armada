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

use super::agent_starts::{caller, rigged_fitted, Rig};
use super::daemon::workflow_named;
use super::feature_library::VOTING;
use super::feature_reads::a_job;

/// Staging, as the repository commits it: two sites, a log file, two allowed commands and an account.
pub(super) const REQUESTS: &str = r#"version = 1

[[environment]]
name = "staging"
variables = [{ name = "path", value = "health" }, { name = "password", secret = true }]

[[environment.site]]
name = "shop"
url = "https://shop.staging.test/{{path}}"
version = { url = "https://shop.staging.test/version", pick = "$.version" }

[[environment.site]]
name = "admin"
url = "https://admin.staging.test/"
version = { command = "print-admin-version" }

[[environment.account]]
name = "tester-a"
username = "tester-a@staging.test"
password = "password"

[environment.log]
file = "logs/app.log"

[[environment.allowed]]
name = "reset-db"
command = "./scripts/reset-db --staging"

[[environment.allowed]]
name = "flush-cache"
command = "flush-cache --all"
"#;

/// A shell that runs nothing it was not given: each line it prints for, each first word it finds, and each line run.
#[derive(Default)]
pub(crate) struct Shell {
    pub(super) prints: Mutex<BTreeMap<String, Printed>>,
    pub(super) found: Mutex<Vec<String>>,
    pub(super) ran: Mutex<Vec<String>>,
}

impl EnvironmentShell for Shell {
    fn run(&self, line: &str, _dir: &str, _within: Duration) -> Result<Printed, String> {
        self.ran.lock().unwrap().push(line.to_string());
        self.prints.lock().unwrap().get(line).cloned().ok_or_else(|| String::from("this test's shell runs nothing else"))
    }

    fn resolves(&self, line: &str, _dir: &str) -> Result<bool, String> {
        let first = line.split_whitespace().next().unwrap_or_default();
        Ok(self.found.lock().unwrap().iter().any(|one| one == first))
    }
}

pub(super) fn printed(out: &str) -> Printed {
    Printed { code: Some(0), out: out.to_string(), err: String::new() }
}

/// Staging's servers: the shop answers and runs 0.8.9, the admin site does not answer, and anything else answers 201.
/// Keeps each method and address it was sent.
#[derive(Default)]
pub(super) struct Sites(pub(super) Mutex<Vec<String>>);

impl RequestSender for Sites {
    fn send(&self, request: Outgoing, _most: usize) -> Result<Incoming, RequestFailure> {
        self.0.lock().unwrap().push(format!("{} {}", request.method, request.url));
        let answered = |status: u16, body: &str| Ok(Incoming { status, headers: Vec::new(), body: body.as_bytes().to_vec(), truncated: false });
        match request.url.as_str() {
            "https://shop.staging.test/health" => answered(200, "ok"),
            "https://shop.staging.test/version" => answered(200, r#"{"version":"0.8.9"}"#),
            "https://admin.staging.test/" => Err(RequestFailure::Unreachable(String::from("connection refused"))),
            _ => answered(201, "{}"),
        }
    }
}

pub(super) struct Uat {
    pub(super) rig: Rig,
    pub(super) root: String,
    pub(super) shell: Arc<Shell>,
    pub(super) sites: Arc<Sites>,
}

/// A rig on the `uat` workflow whose repository commits [`REQUESTS`], its sender and shell planted.
pub(super) fn uat() -> Uat {
    let (shell, sites) = (Arc::new(Shell::default()), Arc::new(Sites::default()));
    let (planted_shell, planted_sites) = (Arc::clone(&shell), Arc::clone(&sites));
    let rig = rigged_fitted(None, None, Some(workflow_named("uat")), move |fittings| {
        fittings.requests.shell = planted_shell;
        fittings.requests.sender = planted_sites;
    });
    let root = rig.fleet.served_named(Some(&rig.manifest)).expect("served").root().to_string();
    std::fs::create_dir_all(PathBuf::from(&root).join(".armada")).unwrap();
    std::fs::write(PathBuf::from(&root).join(".armada/requests.toml"), REQUESTS).unwrap();
    Uat { rig, root, shell, sites }
}

fn words(title: &str) -> TestCaseWords {
    TestCaseWords {
        title: title.to_string(),
        preconditions: String::new(),
        steps: vec![TestStep { does: "Press Vote".to_string(), checked_by: CheckedBy::Screen, check: "The count goes up".to_string() }],
        expected: "The vote counts once".to_string(),
    }
}

/// A round on staging of one confirmed case, its session started: the round, the session Job, and the Job that is no
/// session of it.
pub(super) async fn a_session(uat: &Uat) -> (UatRound, SessionId, SessionId) {
    let (project, other) = a_job(&uat.rig).await;
    let draft = DraftTestCases { feature: Some(VOTING.to_string()), sub_project: None, project: None, cases: vec![words("One")], session_id: Some(other.clone()) };
    let drafted = uat.rig.fleet.draft_test_cases(caller(), draft).await.expect("drafted").cases;
    uat.rig.fleet.confirm_test_case(None, ConfirmTestCase { case: drafted[0].id.clone(), version: 1 }).await.expect("confirmed");
    let start = StartUatRound {
        feature: Some(VOTING.to_string()),
        sub_project: None,
        project: Some(project),
        release: "0.9".to_string(),
        expected_version: "0.9.0".to_string(),
        repository: Some(uat.root.clone()),
        environment: "staging".to_string(),
        session_id: None,
    };
    let round = uat.rig.fleet.start_uat_round(None, start).await.expect("started");
    let session = Arc::clone(&uat.rig.fleet).start_uat_session(None, StartUatSession { round: round.id.clone(), session_id: None }).await.expect("a session");
    (round, session.session.session, other)
}

pub(super) async fn items(rig: &Rig, job: &SessionId, source: WaitingSource) -> Vec<WaitingItem> {
    let items = rig.fleet.published_hosted(job.as_str()).await.expect("a session").waiting_for;
    items.into_iter().filter(|one| one.source == source).collect()
}

pub(super) async fn pressed(rig: &Rig, job: &SessionId, item: &str, choice: u32) -> Result<(), api::Refusal> {
    let said = AnswerWaiting { session_id: job.clone(), item_id: item.to_string(), choice: Some(choice), text: None, mode: None, fixed: None, extras: Default::default() };
    Arc::clone(&rig.fleet).answer_waiting(said).await.map(|_| ())
}

fn found<'a>(checks: &'a [SetUpCheck], part: SetUpPart, name: &str) -> &'a SetUpCheck {
    checks.iter().find(|one| one.part == part && one.name == name).unwrap_or_else(|| panic!("no {part:?} check of {name}: {checks:?}"))
}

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
