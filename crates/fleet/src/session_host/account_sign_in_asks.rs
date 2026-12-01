//! The person signing a test account in once, when its Requests environment names no way for Fleet
//! to: asked on the Job's Needs you, while only that account's cases wait. `docs/concepts/requests.md`,
//! *Signing in*.
//!
//! **Kept in the store, as a sign-in `asked`, and derived on every read**, so a restart keeps the ask.
//! `Signed in` keeps the person's sign-in for Review; `Skip` leaves the account signed out. The agent
//! is told either answer.

use std::sync::Arc;

use adapter_traits::{AgentHarness, Delivery, Vcs, WorkProduct};
use api::Refusal;
use ipc::{Instant, SessionRecord, WaitingAct, WaitingActKind, WaitingItem, WaitingOption, WaitingSource};
use store::KeptSignIn;

use super::waiting::SESSION_WAITING_EMPTY;
use crate::daemon::Fleet;

/// The id of the item for one ask: `account_sign_in:<row id>`.
pub(crate) const ACCOUNT_SIGN_IN: &str = "account_sign_in:";

/// Choice 0: the person signed it in.
pub(crate) const SIGNED_IN: u32 = 0;
/// Choice 1: they will not now.
pub(crate) const SKIP: u32 = 1;

/// The question, naming the account and its environment.
pub(crate) fn asked_text(account: &str, environment: &str) -> String {
    format!("Sign {account} in on {environment}?")
}

/// The items for the asks standing on a Job, oldest first.
pub(crate) fn account_sign_in_items(asks: &[KeptSignIn]) -> Vec<WaitingItem> {
    asks.iter().map(account_sign_in_item).collect()
}

fn account_sign_in_item(ask: &KeptSignIn) -> WaitingItem {
    let id = format!("{ACCOUNT_SIGN_IN}{}", ask.id);
    WaitingItem {
        order: 0,
        why: String::new(),
        approves: false,
        act: Some(WaitingAct { kind: WaitingActKind::Answer, target: id.clone(), on: None }),
        id,
        text: asked_text(&ask.account, &ask.environment),
        since: Instant::carried(&ask.at),
        source: WaitingSource::AccountSignIn,
        options: vec![
            WaitingOption {
                label: String::from("Signed in"),
                description: Some(format!(
                    "You signed {} in, in the Job's browser tab Fleet opened for it. Its cases run.",
                    ask.account
                )),
                picture: None,
            },
            WaitingOption {
                label: String::from("Skip"),
                description: Some(format!("{}'s cases wait, and the others carry on.", ask.account)),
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
    item.strip_prefix(ACCOUNT_SIGN_IN)?.parse().ok()
}

/// What the agent is told of the person's answer.
pub(crate) fn answered_words(account: &str, environment: &str, signed: bool) -> String {
    match signed {
        true => format!("Fleet: the owner signed {account} in on {environment}. Run its cases."),
        false => format!(
            "Fleet: the owner skipped signing {account} in on {environment}, so its cases wait. Carry on with the others."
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
    /// `answer_waiting` on an `account_sign_in` item. **Settled in the store first**: a second answer
    /// finds it settled, a 409. A `Signed in` is kept for Review as the person's sign-in.
    pub(crate) async fn account_sign_in_chosen(
        self: &Arc<Self>,
        session: &str,
        item: &str,
        choice: Option<u32>,
    ) -> Result<SessionRecord, Refusal> {
        let signed = match choice {
            Some(SIGNED_IN) => true,
            Some(SKIP) => false,
            _ => {
                return Err(self.hosted_refusal(
                    SESSION_WAITING_EMPTY,
                    "a test account's sign-in is answered by choosing Signed in or Skip",
                ))
            }
        };
        let row = row_of(item).ok_or_else(|| self.settled_already())?;
        let at = self.now().as_str().to_string();
        let ask = {
            let mut store = self.store().lock().await;
            let ask = store.settle_sign_in_ask(session, row, &at).map_err(|why| self.ledger_fault(why))?;
            if let (Some(ask), true) = (&ask, signed) {
                let kept = KeptSignIn {
                    id: 0,
                    by: String::from("person"),
                    outcome: String::from("signed_in"),
                    again: false,
                    why: String::new(),
                    at: at.clone(),
                    ..ask.clone()
                };
                store.keep_sign_in(&kept).map_err(|why| self.ledger_fault(why))?;
            }
            ask
        };
        let Some(ask) = ask else { return Err(self.settled_already()) };
        let words = answered_words(&ask.account, &ask.environment, signed);
        let _ = self.told_by_fleet(session, &words, ipc::Notice::AccountSignIn).await;
        self.published_hosted(session).await
    }

    /// Dismissing the item is Skip.
    pub(crate) async fn account_sign_in_skipped(self: &Arc<Self>, session: &str, item: &str) -> Result<(), Refusal> {
        self.account_sign_in_chosen(session, item, Some(SKIP)).await.map(|_| ())
    }
}
