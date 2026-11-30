//! A UAT round's Set up: what its environment answers, read and never changed, since **Armada never deploys**. Each
//! site answers and runs the version the round expects, the log source gives a recent line, each allowed command
//! exists, and each test account's sign-in stands. `docs/practices/protocol/uat-rounds.md`.
//!
//! **A command Set up runs, a version or a log command, runs only once he allowed the environment's commands**, the
//! Allow its command secrets ask; until then that check waits on him and the ask is raised as a send raises it. A
//! site is reached as a send reaches it, through the same sender, its `{{name}}`s filled the same way.

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::Duration;

use adapter_traits::{AgentHarness, Delivery, EnvironmentShell, RequestSecrets, RequestSender, Vcs, WorkProduct};
use api::Refusal;
use ipc::{
    Instant, LogSource, RequestBy, RequestEnvironment, RequestSent, RequestToSend, SendRequest, SessionId, SetUpCheck, SetUpOutcome, SetUpPart, SetUpUatRound, SignInStanding,
    UatSetUp, VersionCheck,
};
use store::KeptSetUp;

use super::test_cases::Writer;
use crate::daemon::Fleet;
use crate::requesting::{commands_of, round_environment, sent, Bounds, Filling, Unsent};
use crate::uat_rounds::RoundRefused;

/// How long a version or a log command may take.
const SET_UP_COMMAND_TIMEOUT: Duration = Duration::from_secs(30);
/// The most of a log file read for its last line, from its end.
const LOG_TAIL: u64 = 64 * 1024;
/// The most of a line a check repeats.
const LINE_MOST: usize = 200;

/// What a Set up reaches through.
struct Reach<'a> {
    sender: &'a dyn RequestSender,
    secrets: &'a dyn RequestSecrets,
    shell: &'a dyn EnvironmentShell,
    filling: &'a Filling,
    environment: &'a RequestEnvironment,
    expected: &'a str,
    /// The round's repository, which a command runs from and a relative log file is read from.
    dir: &'a str,
}

/// What came of a GET.
enum Got {
    Answered(RequestSent),
    /// It needs a command secret he has not allowed.
    Waits,
    Failed(String),
}

fn check(part: SetUpPart, name: &str, outcome: SetUpOutcome, said: String) -> SetUpCheck {
    SetUpCheck { part, name: name.to_string(), outcome, said, sign_in: None }
}

fn line(text: &str) -> String {
    text.trim().chars().take(LINE_MOST).collect()
}

fn waits_words(environment: &str) -> String {
    format!("Waits on your Allow of the commands {environment} runs.")
}

/// A version `pick` found, which is JSON text: a string's quotes taken off.
fn unquoted(text: &str) -> &str {
    let text = text.trim();
    text.strip_prefix('"').and_then(|rest| rest.strip_suffix('"')).unwrap_or(text)
}

fn last_line(text: &str) -> Option<String> {
    text.lines().map(str::trim).filter(|one| !one.is_empty()).next_back().map(line)
}

impl Reach<'_> {
    fn get(&self, url: &str, pick: Option<&str>) -> Got {
        let send = SendRequest {
            session_id: None,
            repository: None,
            request: RequestToSend::Own { method: "GET".to_string(), url: url.to_string(), collection: None },
            environment: Some(self.environment.name.clone()),
            headers: Vec::new(),
            body: None,
            body_file: None,
            body_inline: pick.is_none(),
            pick: pick.map(str::to_string),
        };
        let bounds = Bounds { file: 64 * 1024, ..Bounds::shipped() };
        match sent(self.sender, self.secrets, RequestBy::Agent, &send, self.filling, &bounds) {
            Ok(done) => Got::Answered(done.answer),
            Err(Unsent::Unallowed { .. }) => Got::Waits,
            Err(Unsent::Refused(why) | Unsent::Unkept(why)) => Got::Failed(why),
            Err(Unsent::WriteUnallowed { write, .. }) => Got::Failed(format!("{} is a write", write.what)),
        }
    }

    fn commands_allowed(&self) -> bool {
        self.filling.commands_allowed.contains(&self.environment.name)
    }

    /// What `command` printed on standard output once it exited 0, or why not.
    fn printed(&self, command: &str) -> Result<String, String> {
        let printed = self.shell.run(command, self.dir, SET_UP_COMMAND_TIMEOUT)?;
        match printed.code {
            Some(0) => Ok(printed.out),
            code => {
                let code = code.map_or_else(|| String::from("a signal"), |code| code.to_string());
                Err(match last_line(&printed.err) {
                    Some(said) => format!("`{command}` exited {code}: {said}"),
                    None => format!("`{command}` exited {code}"),
                })
            }
        }
    }

    fn site(&self, name: &str, url: &str) -> SetUpCheck {
        let (outcome, said) = match self.get(url, None) {
            Got::Answered(RequestSent { status: Some(status), .. }) => (SetUpOutcome::Ready, format!("Answered {status}.")),
            Got::Answered(answer) => (SetUpOutcome::NotReady, format!("Did not answer: {}", answer.error.unwrap_or_default())),
            Got::Waits => (SetUpOutcome::Waiting, waits_words(&self.environment.name)),
            Got::Failed(why) => (SetUpOutcome::NotReady, why),
        };
        check(SetUpPart::Site, name, outcome, said)
    }

    fn runs(&self, found: &str) -> (SetUpOutcome, String) {
        match found.trim() == self.expected.trim() {
            true => (SetUpOutcome::Ready, format!("Runs {}.", self.expected.trim())),
            false => (SetUpOutcome::NotReady, format!("Runs `{}`, not {}.", line(found), self.expected.trim())),
        }
    }

    fn version(&self, name: &str, version: &VersionCheck) -> SetUpCheck {
        let (outcome, said) = match version {
            VersionCheck::Url { url, pick } => match self.get(url, pick.as_deref()) {
                Got::Answered(RequestSent { status: Some(_), body, note, .. }) if body.trim().is_empty() => {
                    (SetUpOutcome::NotReady, note.unwrap_or_else(|| String::from("The version address answered nothing.")))
                }
                Got::Answered(RequestSent { status: Some(_), body, .. }) => self.runs(unquoted(&body)),
                Got::Answered(answer) => (SetUpOutcome::NotReady, format!("The version address did not answer: {}", answer.error.unwrap_or_default())),
                Got::Waits => (SetUpOutcome::Waiting, waits_words(&self.environment.name)),
                Got::Failed(why) => (SetUpOutcome::NotReady, why),
            },
            VersionCheck::Command { .. } if !self.commands_allowed() => (SetUpOutcome::Waiting, waits_words(&self.environment.name)),
            VersionCheck::Command { command } => match self.printed(command) {
                Ok(out) => self.runs(out.lines().next().unwrap_or_default()),
                Err(why) => (SetUpOutcome::NotReady, why),
            },
        };
        check(SetUpPart::Version, name, outcome, said)
    }

    fn log(&self, source: &LogSource) -> SetUpCheck {
        let read = match source {
            LogSource::Command { .. } if !self.commands_allowed() => None,
            LogSource::Command { command } => Some(self.printed(command)),
            LogSource::File { file } => Some(tail_of(&self.place_of(file))),
        };
        let (outcome, said) = match read {
            None => (SetUpOutcome::Waiting, waits_words(&self.environment.name)),
            Some(Ok(text)) => match last_line(&text) {
                Some(last) => (SetUpOutcome::Ready, format!("Last line: {last}")),
                None => (SetUpOutcome::NotReady, String::from("The log gave no line.")),
            },
            Some(Err(why)) => (SetUpOutcome::NotReady, why),
        };
        check(SetUpPart::Log, "log", outcome, said)
    }

    fn place_of(&self, file: &str) -> PathBuf {
        match file.strip_prefix("~/") {
            Some(rest) => std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default().join(rest),
            None => Path::new(self.dir).join(file),
        }
    }

    fn command(&self, name: &str, command: &str) -> SetUpCheck {
        let first = command.split_whitespace().next().unwrap_or_default();
        let (outcome, said) = match self.shell.resolves(command, self.dir) {
            Ok(true) => (SetUpOutcome::Ready, format!("`{first}` is there.")),
            Ok(false) => (SetUpOutcome::NotReady, format!("`{first}` is no command in your login shell and no file.")),
            Err(why) => (SetUpOutcome::NotReady, why),
        };
        check(SetUpPart::Command, name, outcome, said)
    }

    /// Every check but the accounts'.
    fn checks(&self) -> Vec<SetUpCheck> {
        let mut checks = Vec::new();
        for site in &self.environment.sites {
            checks.push(self.site(&site.name, &site.url));
            if let Some(version) = &site.version {
                checks.push(self.version(&site.name, version));
            }
        }
        checks.extend(self.environment.log.as_ref().map(|source| self.log(source)));
        checks.extend(self.environment.allowed.iter().map(|one| self.command(&one.name, &one.command)));
        checks
    }
}

/// The end of the file at `path`, at most [`LOG_TAIL`] bytes.
fn tail_of(path: &Path) -> Result<String, String> {
    let mut file = std::fs::File::open(path).map_err(|why| format!("{}: {why}", path.display()))?;
    let length = file.metadata().map(|meta| meta.len()).unwrap_or(0);
    file.seek(SeekFrom::Start(length.saturating_sub(LOG_TAIL))).map_err(|why| format!("{}: {why}", path.display()))?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).map_err(|why| format!("{}: {why}", path.display()))?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn account_check(name: &str, standing: SignInStanding) -> SetUpCheck {
    let (outcome, said) = match &standing {
        SignInStanding::SignedIn { .. } => (SetUpOutcome::Ready, String::from("Fleet signed it in.")),
        SignInStanding::ByHand => (SetUpOutcome::Waiting, String::from("Its sign-in page is open for the session to finish.")),
        SignInStanding::Yours { why } => (SetUpOutcome::Waiting, why.clone()),
    };
    SetUpCheck { part: SetUpPart::Account, name: name.to_string(), outcome, said, sign_in: Some(standing) }
}

impl<H, V, W> Fleet<H, V, W>
where
    H: AgentHarness + Send + Sync + 'static,
    H::Error: std::error::Error + Send + Sync + 'static,
    V: Vcs + Delivery + Send + Sync + 'static,
    V::Error: std::error::Error + Send + Sync + 'static,
    V::CommitError: std::error::Error + Send + Sync + 'static,
    W: WorkProduct + Send + Sync + 'static,
    W::Error: std::error::Error + Send + Sync + 'static,
{
    /// `set_up_uat_round`: from Bridge, or from a session Job of the round. Kept on the round; the newest is the round's.
    pub(super) async fn uat_round_set_up(&self, caller: Option<api::Caller>, set: SetUpUatRound) -> Result<UatSetUp, Refusal> {
        let (job, round, live) = {
            let store = self.store().lock().await;
            let writer = self.case_writer(&store, caller, set.session_id.as_ref())?;
            let round = self.round_read(&store, &set.round)?;
            if round.signed_off_at.is_some() {
                return Err(self.round_refused(RoundRefused::Frozen));
            }
            let job = match writer {
                Writer::Job(job) if !round.sessions.iter().any(|one| one.session.as_str() == job) => {
                    return Err(self.round_refused(RoundRefused::SessionUnknown(job)));
                }
                Writer::Job(job) => Some(job),
                Writer::Him => None,
            };
            let live = self.session_live(&store, &round)?;
            (job, round, live)
        };
        // The Job a waiting check asks on: the caller, or from Bridge the round's live session.
        let asker = job.clone().or(live);
        let filling = self.filling_for(Some(&round.repository), asker.as_deref()).await?;
        let environment = round_environment(&filling.environments, &round.environment).map_err(|why| self.round_refused(RoundRefused::Environment(why)))?.clone();
        let repository = filling.repository.clone();
        let requests = self.requests().clone();
        let (reached, expected, dir) = (environment.clone(), round.expected_version.clone(), round.repository.clone());
        let mut checks = tokio::task::spawn_blocking(move || {
            let reach = Reach {
                sender: &*requests.sender,
                secrets: &*requests.secrets,
                shell: &*requests.shell,
                filling: &filling,
                environment: &reached,
                expected: &expected,
                dir: &dir,
            };
            reach.checks()
        })
        .await
        .map_err(|why| self.hosted_fault("fleet.uat_set_up_failed", &why.to_string()))?;
        if checks.iter().any(|one| one.outcome == SetUpOutcome::Waiting) {
            if let (Some(asker), Some(repository)) = (&asker, &repository) {
                self.secret_commands_asked(asker, repository, &environment.name, &commands_of(&environment)).await;
            }
        }
        for account in &environment.accounts {
            let standing = self.account_sign_in(asker.as_deref(), &environment, account).await;
            checks.push(account_check(&account.name, standing));
        }
        let set_up = UatSetUp { at: Instant::carried(self.now().as_str()), session: job.map(SessionId::carried), checks };
        let written = ipc::encode(&set_up.checks).map_err(|why| self.hosted_fault("fleet.uat_set_up_failed", &why.to_string()))?;
        let kept = KeptSetUp {
            round: round.id.clone(),
            session_id: set_up.session.as_ref().map(|one| one.as_str().to_string()).unwrap_or_default(),
            at: set_up.at.as_str().to_string(),
            checks: written,
        };
        self.store().lock().await.keep_uat_set_up(&kept).map_err(|why| self.ledger_fault(why))?;
        Ok(set_up)
    }
}
