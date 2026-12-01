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

use crate::agent_starts::{caller, rigged_fitted, Rig};
use crate::daemon::workflow_named;
use crate::feature_library::VOTING;
use crate::feature_reads::a_job;

/// Staging, as the repository commits it: two sites, a log file, two allowed commands and an account.
pub const REQUESTS: &str = r#"version = 1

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
pub struct Shell {
    pub prints: Mutex<BTreeMap<String, Printed>>,
    pub found: Mutex<Vec<String>>,
    pub ran: Mutex<Vec<String>>,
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

pub fn printed(out: &str) -> Printed {
    Printed { code: Some(0), out: out.to_string(), err: String::new() }
}

/// Staging's servers: the shop answers and runs 0.8.9, the admin site does not answer, and anything else answers 201.
/// Keeps each method and address it was sent.
#[derive(Default)]
pub struct Sites(pub Mutex<Vec<String>>);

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

pub struct Uat {
    pub rig: Rig,
    pub root: String,
    pub shell: Arc<Shell>,
    pub sites: Arc<Sites>,
}

/// A rig on the `uat` workflow whose repository commits [`REQUESTS`], its sender and shell planted.
pub fn uat() -> Uat {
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

pub fn words(title: &str) -> TestCaseWords {
    TestCaseWords {
        title: title.to_string(),
        preconditions: String::new(),
        steps: vec![TestStep { does: "Press Vote".to_string(), checked_by: CheckedBy::Screen, check: "The count goes up".to_string() }],
        expected: "The vote counts once".to_string(),
    }
}

/// A round on staging of one confirmed case, its session started: the round, the session Job, and the Job that is no
/// session of it.
pub async fn a_session(uat: &Uat) -> (UatRound, SessionId, SessionId) {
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

pub async fn items(rig: &Rig, job: &SessionId, source: WaitingSource) -> Vec<WaitingItem> {
    let items = rig.fleet.published_hosted(job.as_str()).await.expect("a session").waiting_for;
    items.into_iter().filter(|one| one.source == source).collect()
}

pub async fn pressed(rig: &Rig, job: &SessionId, item: &str, choice: u32) -> Result<(), api::Refusal> {
    let said = AnswerWaiting { session_id: job.clone(), item_id: item.to_string(), choice: Some(choice), text: None, mode: None, fixed: None, extras: Default::default() };
    Arc::clone(&rig.fleet).answer_waiting(said).await.map(|_| ())
}

pub fn found<'a>(checks: &'a [SetUpCheck], part: SetUpPart, name: &str) -> &'a SetUpCheck {
    checks.iter().find(|one| one.part == part && one.name == name).unwrap_or_else(|| panic!("no {part:?} check of {name}: {checks:?}"))
}
