//! What each harness besides the agent CLI has used, kept in the plan reading's rows.
//! `docs/practices/protocol/each-harness-in-the-plan-reading.md`.
//!
//! **Read, never polled in a loop.** Codex's account windows and a Job's context are read from the
//! rollout its turn just wrote, when that turn ends. The proxy's spend is asked of it at sign-in,
//! when Fleet starts, and after a Codex turn at most once every [`SPEND_EVERY`].

use std::sync::Arc;
use std::time::{Duration, Instant};

use adapters::HostedHarness;
use ipc::{HarnessMark, HarnessSignedIn};

use super::PROXY_WITHIN;
use crate::daemon::Fleet;

/// The least time between two asks of the proxy for its spend after a turn.
pub(super) const SPEND_EVERY: Duration = Duration::from_secs(3 * 60);

impl Fleet {
    /// The rows Codex's sign-in makes: its account's plan, or the proxy's budget, never both.
    fn harness_rows_now(&self) -> Vec<(HarnessMark, String, String, String)> {
        let codex = HostedHarness::Codex;
        if !self.hosts().processes().installed(codex) {
            return Vec::new();
        }
        let jobs_on = codex.name().to_string();
        match self.harness_setup().held().signed_in {
            Some(HarnessSignedIn::Account) => vec![(HarnessMark::SecondAgent, adapters::CODEX_HARNESS_NAME.to_string(), codex.icon().to_string(), jobs_on)],
            Some(HarnessSignedIn::Proxy) => vec![(HarnessMark::SpendProxy, adapters::CODEX_PROXY_NAME.to_string(), adapters::CODEX_PROXY_ICON.to_string(), jobs_on)],
            None => Vec::new(),
        }
    }

    /// The reading's rows made the sign-in's, said on the stream where they moved.
    pub(super) fn harness_rows_moved(&self) {
        if let Some(usage) = self.hosts().harnesses_signed_in(self.harness_rows_now()) {
            self.publish(ipc::Event::PlanUsageChanged(usage));
        }
    }

    /// A Codex Job's turn ended: its context and Codex's windows read from the thread's rollout, and
    /// the proxy's spend where it is due.
    pub async fn codex_turn_read(self: &Arc<Self>, id: &str) {
        let (processes, session) = (Arc::clone(self.hosts().processes()), id.to_string());
        let reading = tokio::task::spawn_blocking(move || processes.codex_reading(&session)).await.ok().flatten();
        if let Some(reading) = reading {
            if let Some((tokens, window)) = reading.context {
                self.context_measured(id, tokens, window).await;
            }
            self.harness_kept(HarnessMark::SecondAgent, reading.windows, None).await;
        }
        self.proxy_spend_read(false).await;
    }

    /// Codex's account windows read once from the newest rollout, where no turn of ours has ended:
    /// after the account's sign-in. No rollout yet publishes nothing.
    pub(super) async fn codex_windows_read(&self) {
        let processes = Arc::clone(self.hosts().processes());
        // No Job is named, so no thread is: the newest rollout's windows, which are the account's.
        let reading = tokio::task::spawn_blocking(move || processes.codex_reading("")).await.ok().flatten();
        if let Some(reading) = reading {
            self.harness_kept(HarnessMark::SecondAgent, reading.windows, None).await;
        }
    }

    /// A Codex Job's context, which no `Measured` row carries, on its figures.
    async fn context_measured(&self, id: &str, tokens: u64, window: u64) {
        let record = {
            let mut store = self.store().lock().await;
            let Ok(Some(mut session)) = store.session(id) else { return };
            let figures = store::SessionFigures { context_tokens: Some(tokens), context_window: Some(window), ..session.figures };
            if figures == session.figures {
                return;
            }
            session.figures = figures;
            if store.keep_session(&session).is_err() {
                return;
            }
            self.ledger_row(&store, &session)
        };
        if let Ok(record) = record {
            self.publish(ipc::Event::SessionChanged(record));
        }
    }

    /// A harness's read kept, in the store too, and said on the stream where it moved the reading.
    async fn harness_kept(&self, mark: HarnessMark, windows: Vec<ipc::PlanWindow>, spend: Option<ipc::PlanSpend>) {
        let now = self.now().as_str().to_string();
        let Some(usage) = self.hosts().harness_read(mark, windows, spend, &now) else { return };
        if let Ok(kept) = ipc::encode(&usage) {
            let _ = self.store().lock().await.keep_plan_reading(&kept);
        }
        self.publish(ipc::Event::PlanUsageChanged(usage));
    }

    /// The proxy's spend asked of it, where Codex is signed in through one: `now` at sign-in and at
    /// start, else only once [`SPEND_EVERY`] has passed. A refusal keeps the last spend read; its
    /// words, which never carry the key, go to the log.
    pub(super) async fn proxy_spend_read(&self, now: bool) {
        let Some(proxy) = self.harness_setup().proxy() else { return };
        let Some(keys) = self.harness_setup().keys.get().cloned() else { return };
        {
            let mut asked = self.harness_setup().spend_asked.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if !now && asked.is_some_and(|at| at.elapsed() < SPEND_EVERY) {
                return;
            }
            *asked = Some(Instant::now());
        }
        let read = tokio::task::spawn_blocking(move || {
            let key = keys.key()?.ok_or_else(|| format!("{}'s key is not in the Keychain.", adapters::CODEX_PROXY_NAME))?;
            adapters::ask_proxy_spend(&proxy, &key, PROXY_WITHIN)
        })
        .await
        .unwrap_or_else(|_| Err(String::from("The read was cut short.")));
        match read {
            Ok((spend, window)) => self.harness_kept(HarnessMark::SpendProxy, window.into_iter().collect(), Some(spend)).await,
            Err(why) => eprintln!("the proxy's spend was not read: {why}"),
        }
    }
}
