//! Whether the person allows the commands a Requests environment's secrets run, asked on the Needs
//! you list of the Job whose send first named one. `docs/concepts/requests.md`, *Command secrets*.
//!
//! **Kept in the store and derived on every read**, so a restart keeps the ask. `Allow` keeps the
//! commands as they read, so one that changes asks again; `Refuse` takes the ask back, so the next
//! send asks again. The agent is told either answer, and its send was answered at once as not sent.

use std::sync::Arc;

use adapter_traits::{AgentHarness, Delivery, Vcs, WorkProduct};
use api::Refusal;
use ipc::{Instant, SessionRecord, WaitingAct, WaitingActKind, WaitingItem, WaitingOption, WaitingSource};
use store::{secret_command_standing as standing, KeptSecretCommands};

use super::waiting::SESSION_WAITING_EMPTY;
use crate::daemon::Fleet;

/// The id of the item for one environment's commands: `secret_commands:<row id>`.
pub(crate) const SECRET_COMMANDS: &str = "secret_commands:";

/// Choice 0 allows the commands as they read.
pub(crate) const ALLOW: u32 = 0;
/// Choice 1 refuses them, until a later send asks again.
pub(crate) const REFUSE: u32 = 1;

/// The question, naming the environment.
pub(crate) fn asked_text(environment: &str) -> String {
    format!("Allow the commands {environment}'s secrets run?")
}

/// The items for the asks standing on a Job, oldest first.
pub(crate) fn secret_command_items(asks: &[KeptSecretCommands]) -> Vec<WaitingItem> {
    asks.iter().filter(|ask| ask.state == standing::ASKED).map(secret_command_item).collect()
}

fn secret_command_item(ask: &KeptSecretCommands) -> WaitingItem {
    let id = format!("{SECRET_COMMANDS}{}", ask.id);
    let listed = ask.commands.iter().map(|one| format!("`{one}`")).collect::<Vec<_>>().join(", ");
    WaitingItem {
        order: 0,
        why: String::new(),
        approves: false,
        act: Some(WaitingAct { kind: WaitingActKind::Answer, target: id.clone(), on: None }),
        id,
        text: asked_text(&ask.environment),
        since: Instant::carried(&ask.raised_at),
        source: WaitingSource::SecretCommands,
        options: vec![
            WaitingOption {
                label: String::from("Allow"),
                description: Some(format!("Fleet runs {listed} when a send needs its value, until a command changes.")),
                picture: None,
            },
            WaitingOption {
                label: String::from("Refuse"),
                description: Some(String::from("Nothing runs, and the next send naming one asks again.")),
                picture: None,
            },
        ],
        steps: Vec::new(),
        place: None,
        confirmed: false,
        holders: Vec::new(),
        creating_since: None,
        create_refused: None,
        operator_read: None,
        artifact: None,
        goal_met: None,
    }
}

fn row_of(item: &str) -> Option<i64> {
    item.strip_prefix(SECRET_COMMANDS)?.parse().ok()
}

/// What the agent is told of his answer.
pub(crate) fn answered_words(environment: &str, allowed: bool) -> String {
    match allowed {
        true => format!("Fleet: the owner allowed the commands {environment}'s secrets run. Send the request again."),
        false => format!(
            "Fleet: the owner refused the commands {environment}'s secrets run, so a send naming one is not sent. \
             Sending one again asks him again."
        ),
    }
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
    /// Ask the person, on `session`'s Needs you, to allow `commands` for `environment` of the
    /// repository keyed `repository`. **Best effort**: the send is refused whether or not the ask
    /// was kept, and an ask already standing is left where it is.
    pub(crate) async fn secret_commands_asked(&self, session: &str, repository: &str, environment: &str, commands: &[String]) {
        let at = self.now().as_str().to_string();
        let kept = {
            let mut store = self.store().lock().await;
            store.ask_secret_commands(repository, environment, commands, session, &at)
        };
        if kept.unwrap_or(false) {
            self.published_hosted(session).await.ok();
        }
    }

    /// `answer_waiting` on a `secret_commands` item. **Settled in the store first**: a second answer
    /// finds it settled, a 409. The agent is told the answer.
    pub(crate) async fn secret_commands_chosen(
        self: &Arc<Self>,
        session: &str,
        item: &str,
        choice: Option<u32>,
    ) -> Result<SessionRecord, Refusal> {
        let allow = match choice {
            Some(ALLOW) => true,
            Some(REFUSE) => false,
            _ => {
                return Err(self.hosted_refusal(
                    SESSION_WAITING_EMPTY,
                    "the commands a secret runs are answered by choosing Allow or Refuse",
                ))
            }
        };
        let row = row_of(item).ok_or_else(|| self.settled_already())?;
        let at = self.now().as_str().to_string();
        let settled = {
            let mut store = self.store().lock().await;
            // The row must be this Job's: an id from another Job's list settles nothing here.
            let ask = store.secret_command_ask(row).map_err(|why| self.ledger_fault(why))?.filter(|one| one.session_id == session);
            match ask {
                None => None,
                Some(ask) => {
                    let moved = match allow {
                        true => store.allow_secret_commands(row, &at),
                        false => store.refuse_secret_commands(row),
                    }
                    .map_err(|why| self.ledger_fault(why))?;
                    moved.then_some(ask.environment)
                }
            }
        };
        let Some(environment) = settled else { return Err(self.settled_already()) };
        let _ = self.told_by_fleet(session, &answered_words(&environment, allow), ipc::Notice::SecretCommands).await;
        self.published_hosted(session).await
    }

    /// Dismissing the item is Refuse.
    pub(crate) async fn secret_commands_skipped(self: &Arc<Self>, session: &str, item: &str) -> Result<(), Refusal> {
        self.secret_commands_chosen(session, item, Some(REFUSE)).await.map(|_| ())
    }
}
