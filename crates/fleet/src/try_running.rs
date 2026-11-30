//! Try it: the press of a Ready to try card that runs in the Job's own slot, and the steps it runs. `crates/ipc/
//! operations/try_ready_to_try.toml`.
//!
//! **One press runs every step in order and stops at the first that fails**; the next press starts from the
//! failed step, since a step already `done` is not run again. A step with only a `say` is left as it is. Where
//! each stands is kept in memory against the card and drawn as its `step_states`, so a restart of Fleet forgets
//! it and the next press runs the steps from the first.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use adapter_traits::{AgentHarness, Delivery, Vcs, WorkProduct};
use api::{Refusal, Requests, Sessions};
use ipc::{
    PreviewStep, ReadyState, ReadyTryStarted, RequestBy, RequestToSend, SavedRequestNamed, SendRequest, SessionId, ShowFile, ShowWindow, StartedBy,
    ThreadReadyToTry, TryReadyToTry, TryStep, TryStepState, WireError,
};

use crate::daemon::Fleet;
use crate::servers::Holder;
use crate::session_running::job_line::LineEnd;

const CARD_SETTLED: &str = "fleet.ready_to_try_settled";
const NOT_IN_SLOT: &str = "fleet.ready_to_try_not_in_slot";
const RUNNING: &str = "fleet.ready_to_try_running";

/// How long a server is given to report it is serving.
const SERVER_WITHIN: Duration = Duration::from_secs(300);
/// The most of a line the step's why quotes.
const LINE_AT_MOST: usize = 60;

/// A card, by its Job, branch and tip.
type CardKey = (String, String, String);

/// Where each card's steps stand, and which cards' steps are running now. **Cloned handles share one map**, so a
/// run holds its own and writes to it after the press has been answered.
#[derive(Clone, Default)]
pub(crate) struct Tries {
    runs: Arc<Mutex<BTreeMap<CardKey, Run>>>,
    /// Each Job's terminal its presses have run `run` steps in, which a later press uses while its shell lives.
    terminals: Arc<Mutex<BTreeMap<String, u32>>>,
}

struct Run {
    steps: Vec<TryStepState>,
    running: bool,
}

fn waiting() -> TryStepState {
    TryStepState { state: TryStep::Waiting, why: None }
}

impl Tries {
    /// Where the `count` steps of the card stand: waiting, until a press has moved them.
    pub(crate) fn states_of(&self, session: &str, branch: &str, tip: &str, count: usize) -> Vec<TryStepState> {
        let runs = self.runs.lock().expect("not poisoned");
        match runs.get(&(session.to_string(), branch.to_string(), tip.to_string())) {
            Some(run) if run.steps.len() == count => run.steps.clone(),
            _ => vec![waiting(); count],
        }
    }

    /// The terminal an earlier press of one of `session`'s cards opened, if one did.
    fn terminal_of(&self, session: &str) -> Option<u32> {
        self.terminals.lock().expect("not poisoned").get(session).copied()
    }

    fn terminal_opened(&self, session: &str, number: u32) {
        self.terminals.lock().expect("not poisoned").insert(session.to_string(), number);
    }

    /// The card's run, taken for a press: the steps not `done` go back to waiting. `None` where its steps are
    /// running now.
    fn taken(&self, key: CardKey, count: usize) -> Option<Taken> {
        let mut runs = self.runs.lock().expect("not poisoned");
        let run = runs.entry(key.clone()).or_insert_with(|| Run { steps: vec![waiting(); count], running: false });
        if run.running {
            return None;
        }
        if run.steps.len() != count {
            run.steps = vec![waiting(); count];
        }
        for step in run.steps.iter_mut().filter(|step| step.state != TryStep::Done) {
            *step = waiting();
        }
        run.running = true;
        Some(Taken { runs: Arc::clone(&self.runs), key })
    }
}

/// A press's hold on its card's run, **given back when it is dropped**, whatever ended it: a step left running
/// by a task that stopped is a failed one.
struct Taken {
    runs: Arc<Mutex<BTreeMap<CardKey, Run>>>,
    key: CardKey,
}

impl Taken {
    fn state(&self) -> Vec<TryStepState> {
        self.runs.lock().expect("not poisoned").get(&self.key).map(|run| run.steps.clone()).unwrap_or_default()
    }

    /// Every step from `at` on that is not `done` is waiting again: the press stopped before it.
    fn waiting_from(&self, at: usize) {
        if let Some(run) = self.runs.lock().expect("not poisoned").get_mut(&self.key) {
            for step in run.steps.iter_mut().skip(at).filter(|step| step.state != TryStep::Done) {
                *step = waiting();
            }
        }
    }

    fn set(&self, at: usize, state: TryStep, why: Option<String>) {
        if let Some(step) = self.runs.lock().expect("not poisoned").get_mut(&self.key).and_then(|run| run.steps.get_mut(at)) {
            *step = TryStepState { state, why };
        }
    }
}

impl Drop for Taken {
    fn drop(&mut self) {
        let mut runs = self.runs.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(run) = runs.get_mut(&self.key) {
            run.running = false;
            for step in run.steps.iter_mut().filter(|step| step.state == TryStep::Running) {
                *step = TryStepState { state: TryStep::Failed, why: Some("Fleet stopped before it finished".to_string()) };
            }
        }
    }
}

/// What a step does, where it does anything Fleet runs.
enum Does<'a> {
    Run(&'a str),
    Open(&'a str),
    Server(&'a str),
    Request(&'a str),
}

fn does(step: &PreviewStep) -> Option<Does<'_>> {
    match (&step.run, &step.open, &step.server, &step.request) {
        (Some(line), None, None, None) => Some(Does::Run(line)),
        (None, Some(target), None, None) => Some(Does::Open(target)),
        (None, None, Some(name), None) => Some(Does::Server(name)),
        (None, None, None, Some(named)) => Some(Does::Request(named)),
        _ => None,
    }
}

/// Whether a step that was `done` on an earlier press is left as it is: **every step but a `server` is**, and a server is
/// where it still serves.
fn done_stays_done(does: &Does<'_>, serving: bool) -> bool {
    !matches!(does, Does::Server(_)) || serving
}

/// The environment a `request` at `at` sends with: `server:<name>` of the last `server` step above it, whether it was
/// done on an earlier press or is run on this one, and none where there is no `server` step above it.
fn environment_above(steps: &[PreviewStep], at: usize) -> Option<String> {
    steps[..at].iter().rev().find_map(|step| step.server.as_deref()).map(|name| format!("{}{name}", ipc::SERVER_ENVIRONMENT_PREFIX))
}

/// `line`, cut to its start where it is long, so a why stays one line.
fn short_line(line: &str) -> String {
    match line.char_indices().nth(LINE_AT_MOST) {
        Some((end, _)) => format!("{}...", &line[..end]),
        None => line.to_string(),
    }
}

/// The one line a refusal says.
fn said(refusal: &Refusal) -> String {
    refusal.error().message.lines().next().unwrap_or_default().to_string()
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
    /// Where the Job works, which is where a try in its slot is read and run: the slot it leased, else its repository's
    /// root, else the folder it was started in.
    pub(crate) async fn job_dir(&self, id: &str) -> Option<String> {
        let (session, hosting) = {
            let store = self.store().lock().await;
            (store.session(id).ok().flatten()?, store.hosting(id).ok().flatten())
        };
        let served = hosting.as_ref().filter(|held| !held.manifest_id.is_empty()).and_then(|held| self.served_named(Some(&ipc::ManifestId::carried(&held.manifest_id))).ok());
        match (served, hosting) {
            (Some(served), Some(hosting)) => Some(Self::directory_of(&served, &hosting)),
            _ => Some(session.cwd),
        }
    }

    /// `try_ready_to_try`: begin the card's steps, and answer that they have begun. Refused where the card is
    /// not an open one that runs in the Job's slot, or its steps are running. **Nothing changes on a refusal.**
    pub(crate) async fn ready_to_try_tried(self: Arc<Self>, asked: TryReadyToTry) -> Result<ReadyTryStarted, Refusal> {
        let session = asked.session_id.as_str().to_string();
        let card = self.ready_card(&session, &asked.branch, &asked.tip).await?;
        let how = match card.state {
            ReadyState::Open => None,
            ReadyState::Later => Some("waiting on a reminder"),
            ReadyState::Answered => Some("answered"),
            ReadyState::Withdrawn => Some("withdrawn"),
            ReadyState::Replaced => Some("replaced by a newer offer"),
        };
        if let Some(how) = how {
            return Err(Refusal::IllegalMove(WireError::raised(CARD_SETTLED, format!("that card is {how}"), self.run_id())));
        }
        if !card.in_slot {
            let said = "that card runs in a preview build, not in the job's slot, so there is nothing to try here";
            return Err(Refusal::IllegalMove(WireError::raised(NOT_IN_SLOT, said, self.run_id())));
        }
        let live = self.store().lock().await.session(&session).ok().flatten().is_some_and(|row| row.state != store::SessionState::Ended);
        if !live {
            return Err(self.closed(&session));
        }
        let key = (session.clone(), card.branch.clone(), card.tip.clone());
        let Some(taken) = self.previewing().tries.taken(key, card.steps.len()) else {
            return Err(Refusal::IllegalMove(WireError::raised(RUNNING, "that card's steps are running now", self.run_id())));
        };
        let fleet = Arc::clone(&self);
        tokio::spawn(async move { fleet.try_steps(session, card, taken).await });
        Ok(ReadyTryStarted { started: true })
    }

    /// Run the card's steps in order from the first not `done`, each moving the card as it begins and as it ends,
    /// and stop at the first that fails.
    async fn try_steps(self: Arc<Self>, session: String, card: ThreadReadyToTry, taken: Taken) {
        // The terminal an earlier press opened, while its shell is alive: a new one opens only where it has ended.
        let mut terminal = self.previewing().tries.terminal_of(&session).filter(|number| self.terminal_shell_lives(&session, *number));
        self.ready_cards_moved(&session).await;
        for (at, step) in card.steps.iter().enumerate() {
            let Some(does) = does(step) else { continue };
            // **The card is read again before each step**: one answered, withdrawn or replaced since the press stops here,
            // the steps that ran stay as they are and the rest wait.
            if !self.card_is_open(&session, &card).await {
                taken.waiting_from(at);
                self.ready_cards_moved(&session).await;
                return;
            }
            if taken.state().get(at).is_some_and(|one| one.state == TryStep::Done) {
                // A server that stopped since is started again; one still serving is left.
                let serving = match does {
                    Does::Server(name) => self.server_is_serving(&session, name).await,
                    _ => true,
                };
                if done_stays_done(&does, serving) {
                    continue;
                }
            }
            taken.set(at, TryStep::Running, None);
            self.ready_cards_moved(&session).await;
            let ended = self.try_step(&session, does, &mut terminal, environment_above(&card.steps, at).as_deref()).await;
            let failed = ended.is_err();
            match ended {
                Ok(()) => taken.set(at, TryStep::Done, None),
                Err(why) => taken.set(at, TryStep::Failed, Some(why)),
            }
            self.ready_cards_moved(&session).await;
            if failed {
                break;
            }
        }
    }

    /// Whether the card is still open at its branch and tip.
    async fn card_is_open(&self, session: &str, card: &ThreadReadyToTry) -> bool {
        self.ready_card(session, &card.branch, &card.tip).await.is_ok_and(|now| now.state == ReadyState::Open)
    }

    /// Whether the Manifest's server `name` serves on the Job's slot now.
    async fn server_is_serving(&self, session: &str, name: &str) -> bool {
        let Ok(Some(checkout)) = self.slot_of_caller(Some(session)).await else {
            return false;
        };
        let holder = Holder::Checkout(checkout.path().to_string());
        self.servers().instance(&holder, name).is_some_and(|one| one.phase == ipc::ServerPhase::Serving)
    }

    /// One step, done or the one line on why it is not. `terminal` is the Job's terminal this press has
    /// opened or took up from an earlier press, shared by its `run` steps. `environment` is the `server:<name>` of the last `server` step above it.
    async fn try_step(self: &Arc<Self>, session: &str, does: Does<'_>, terminal: &mut Option<u32>, environment: Option<&str>) -> Result<(), String> {
        match does {
            Does::Run(line) => {
                let number = match *terminal {
                    Some(number) => number,
                    None => {
                        let number = Arc::clone(self).terminal_opened_for_try(session).await.map_err(|why| said(&why))?;
                        self.previewing().tries.terminal_opened(session, number);
                        *terminal = Some(number);
                        number
                    }
                };
                match self.terminal_line_run(session, number, line).await {
                    LineEnd::Exited { code: 0, .. } => Ok(()),
                    LineEnd::Exited { code, last } if last.is_empty() => Err(format!("{} exited {code}", short_line(line))),
                    LineEnd::Exited { code, last } => Err(format!("{} exited {code}: {last}", short_line(line))),
                    LineEnd::Unfinished(why) => Err(format!("{}: {why}", short_line(line))),
                }
            }
            Does::Server(name) => self.try_server(session, name).await,
            Does::Request(named) => self.try_request(session, named, environment).await,
            Does::Open(target) => self.try_open(session, target).await,
        }
    }

    /// Start the Manifest's server `name` on the Job's slot, and wait until it serves or ends.
    async fn try_server(self: &Arc<Self>, session: &str, name: &str) -> Result<(), String> {
        let checkout = match self.slot_of_caller(Some(session)).await {
            Ok(Some(checkout)) => checkout,
            Ok(None) => return Err(format!("{name}: the job holds no slot to serve")),
            Err(why) => return Err(said(&why)),
        };
        let holder = Holder::Checkout(checkout.path().to_string());
        let (state, _) = Fleet::hold_server(Arc::clone(self), checkout, name, StartedBy::Person, Some(session.to_string())).await.map_err(|why| why.to_string())?;
        let mut state = state;
        if state.phase == ipc::ServerPhase::Starting {
            if let Some(mut now) = self.servers().running(&holder, name) {
                let ended = tokio::time::timeout(SERVER_WITHIN, now.wait_for(|one| one.phase != ipc::ServerPhase::Starting)).await;
                match ended {
                    Ok(Ok(one)) => state = one.clone(),
                    Ok(Err(_)) => {}
                    Err(_) => return Err(format!("{name} was not serving after {} minutes", SERVER_WITHIN.as_secs() / 60)),
                }
            }
            if let Some(last) = self.servers().instance(&holder, name).filter(|one| one.id == state.id) {
                state = last;
            }
        }
        match state.phase {
            ipc::ServerPhase::Serving => Ok(()),
            _ => Err(format!("{name} {}", state.ended.as_deref().unwrap_or("ended before it served"))),
        }
    }

    /// Send the saved request `Collection / Name` from the Job as `send_request` sends one: done once it has an
    /// answer, **whatever the HTTP status**. **With `environment`**, the `server:<name>` of the last `server` step
    /// above it on the card, so `{{base}}` is that server's address; with none, no environment.
    async fn try_request(self: &Arc<Self>, session: &str, named: &str, environment: Option<&str>) -> Result<(), String> {
        let Some((collection, request)) = named.split_once(" / ") else {
            return Err(format!("{named} is not named `Collection / Name`"));
        };
        let send = SendRequest {
            session_id: Some(SessionId::carried(session)),
            repository: None,
            request: RequestToSend::Saved(SavedRequestNamed { collection: collection.trim().to_string(), request: request.trim().to_string() }),
            environment: environment.map(str::to_string),
            headers: Vec::new(),
            body: None,
            body_file: None,
            body_inline: true,
            pick: None,
        };
        Requests::send_request(Arc::clone(self), None, RequestBy::Owner, send).await.map(|_| ()).map_err(|why| format!("{named} was not sent: {}", said(&why)))
    }

    /// Put the address or the file in front of him as a tab of the Job: `show_window` and `show_file`'s.
    async fn try_open(self: &Arc<Self>, session: &str, target: &str) -> Result<(), String> {
        let job = Some(SessionId::carried(session));
        if target.starts_with("http://") || target.starts_with("https://") {
            let show = ShowWindow { url: target.to_string(), session_id: job, ..Default::default() };
            return Sessions::show_window(&**self, None, show).await.map(|_| ()).map_err(|why| format!("{target} was not opened: {}", said(&why)));
        }
        // A file is the slot's, where `show_file` would read a relative path against the Job's first folder.
        let path = match (std::path::Path::new(target).is_absolute(), self.job_dir(session).await) {
            (false, Some(dir)) => std::path::Path::new(&dir).join(target).to_string_lossy().into_owned(),
            _ => target.to_string(),
        };
        let show = ShowFile { path, session_id: job };
        self.file_shown(None, show).await.map(|_| ()).map_err(|why| format!("{target} was not opened: {}", said(&why)))
    }
}

#[cfg(test)]
mod environment_tests {
    use super::*;

    fn step(change: impl FnOnce(&mut PreviewStep)) -> PreviewStep {
        let mut one = PreviewStep { say: "Do it".into(), act: None, run: None, open: None, server: None, request: None };
        change(&mut one);
        one
    }

    #[test]
    fn a_done_server_step_runs_again_where_it_serves_no_more_and_every_other_done_step_is_left() {
        assert!(done_stays_done(&Does::Server("api"), true), "still serving");
        assert!(!done_stays_done(&Does::Server("api"), false), "it ended since");
        assert!(done_stays_done(&Does::Run("true"), false), "a line is not run again");
        assert!(done_stays_done(&Does::Request("Shop / Health"), false));
        assert!(done_stays_done(&Does::Open("docs/a.md"), false));
    }

    #[test]
    fn a_request_sends_with_the_environment_of_the_last_server_step_above_it_and_with_none_where_there_is_none() {
        let steps = vec![
            step(|one| one.request = Some("Shop / Health".into())),
            step(|one| one.server = Some("api".into())),
            step(|one| one.request = Some("Shop / Health".into())),
            step(|one| one.server = Some("web".into())),
            step(|one| one.run = Some("true".into())),
            step(|one| one.request = Some("Shop / Home".into())),
        ];

        assert_eq!(environment_above(&steps, 0), None, "no server above the first");
        assert_eq!(environment_above(&steps, 2).as_deref(), Some("server:api"));
        assert_eq!(environment_above(&steps, 5).as_deref(), Some("server:web"), "the last one above, not the first");
    }
}
