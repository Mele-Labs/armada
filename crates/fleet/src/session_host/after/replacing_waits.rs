//! The Job that started a waiting Job names the Jobs it waits on again, each with its own condition.
//! `docs/concepts/session/a-job-that-started-jobs.md`, *Waits on several Jobs*.
//!
//! **The new set replaces the old whole.** A Job that stays in it keeps its wait's pull request and is
//! not told again when its condition is the same; one that is new is told, as any wait's Job is, once the
//! row is published; one that left it gets a row saying the Job no longer waits on it.

use std::sync::Arc;

use adapter_traits::{AgentHarness, Delivery, Vcs, WorkProduct};
use api::Refusal;
use ipc::{StartAfter, WaitBy, WaiterSide};
use store::KeptWait;

use super::{base_kept, by_kept, condition_kept, row_label, WAIT_TWICE};
use crate::daemon::Fleet;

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
    /// `starter` names the Jobs `waiting` waits on: `afters`, each its own wait. **Every one is checked before
    /// any is kept**, so a refusal leaves the waits as they were.
    pub(crate) async fn waits_replaced(self: &Arc<Self>, starter: &str, waiting: &str, afters: Vec<StartAfter>) -> Result<(), Refusal> {
        let was = self.open_waits_of(waiting).await?;
        let mut on: Vec<String> = Vec::with_capacity(afters.len());
        for after in &afters {
            self.after_known(waiting, after).await?;
            let now = self.job_now(after.session.as_str()).await;
            if on.contains(&now) {
                return Err(self.hosted_refusal(WAIT_TWICE, &format!("job {waiting} waits on {now} once: name each Job one time, with the condition it waits for")));
            }
            on.push(now);
        }
        let first = was[0].clone();
        let now: Vec<KeptWait> = afters
            .into_iter()
            .zip(on)
            .enumerate()
            .map(|(slot, (after, on))| {
                let (kind, part) = condition_kept(&after.condition);
                let kept = was.iter().find(|old| old.on_session == on && old.condition == kind && old.part == part);
                KeptWait {
                    session_id: waiting.to_string(),
                    on_session: on,
                    condition: kind.to_string(),
                    part,
                    base: base_kept(after.base).to_string(),
                    needs: after.needs.trim().to_string(),
                    brief: first.brief.clone(),
                    held: first.held,
                    // A wait that stays as it was is not told again, and keeps the pull request it picked.
                    told: kept.is_some_and(|old| old.told),
                    by: by_kept(WaitBy::Agent).to_string(),
                    pull_number: kept.and_then(|old| old.pull_number.clone()),
                    pull_branch: kept.and_then(|old| old.pull_branch.clone()),
                    created_at: kept.map_or_else(|| first.created_at.clone(), |old| old.created_at.clone()),
                    started_at: None,
                    slot: slot as u32,
                }
            })
            .collect();
        {
            let mut store = self.store().lock().await;
            store.keep_wait(&now[0]).map_err(|why| self.ledger_fault(why))?;
            store.keep_also_waits(waiting, &now[1..]).map_err(|why| self.ledger_fault(why))?;
        }
        let (waiting_title, starter_title) = (self.waiting_title(&first).await, self.session_title(starter).await);
        // Each Job that was waited on or now is waited on hears what its wait is now.
        let mut told: Vec<&str> = Vec::new();
        for wait in was.iter().chain(now.iter()) {
            let on = wait.on_session.as_str();
            if told.contains(&on) {
                continue;
            }
            told.push(on);
            let (old, new) = (was.iter().find(|one| one.on_session == on), now.iter().find(|one| one.on_session == on));
            let parts = self.plan_parts(on).await;
            let said = (
                old.map_or_else(|| String::from("No wait"), |one| row_label(one, &parts)),
                new.map_or_else(|| String::from("No wait"), |one| row_label(one, &parts)),
            );
            if said.0 == said.1 {
                continue;
            }
            let row = self.changed_row(on, waiting, &waiting_title, WaiterSide::Waited, &said, Some(WaitBy::Agent));
            if on == starter {
                self.row_put(on, row).await;
            } else {
                let text = format!(
                    "Job \"{starter_title}\" ({starter}), which started job \"{waiting_title}\" ({waiting}), changed what it waits on: {} -> {}.",
                    said.0, said.1
                );
                self.told_or_kept(on, &text, row).await;
            }
            let on_title = self.session_title(on).await;
            self.row_put(waiting, self.changed_row(waiting, on, &on_title, WaiterSide::Waiting, &said, Some(WaitBy::Agent))).await;
            let _ = self.published_hosted(on).await;
        }
        // The waiting Job's record carries the waits, so the watcher reads them against what it sees.
        let _ = self.published_hosted(waiting).await;
        Ok(())
    }
}
