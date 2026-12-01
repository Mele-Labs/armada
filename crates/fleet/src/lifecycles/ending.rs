//! What a Job still holds when no end state has taken it, and what that does to the Job.
//! `docs/concepts/session/the-rail.md`, *A live instance holds its Job open*.
//!
//! **Fleet's half.** What a Job holds, and the refusal and the lines it is told, are
//! `fleet_lifecycles`', over the store; what is left here reads the lifecycles with the pieces
//! Fleet holds, tells the agent, and publishes.

use std::sync::Arc;

use api::Refusal;
use core_model::{InstanceRef, Standing};
use store::Store;

use super::serving::label_of;
use crate::daemon::Fleet;

pub use fleet_lifecycles::ending::{clear_text, flying, state_said, waits_on_its_end, Flying, IN_FLIGHT};

impl Fleet {
    /// What `session` holds that no end state has taken. `LifecycleBook::flying`, read against the
    /// lifecycles Fleet reads the Job with.
    pub fn lifecycles_flying(&self, store: &Store, session: &str) -> Vec<Flying> {
        self.lifecycle_book().flying(store, session, &|store, job, manifest| self.lifecycles_of_job(store, job, manifest))
    }

    /// What of `lifecycles_flying` keeps `session` open. `LifecycleBook::holding`.
    pub fn lifecycles_holding(&self, store: &Store, session: &str) -> Vec<Flying> {
        self.lifecycle_book().holding(store, session, &|store, job, manifest| self.lifecycles_of_job(store, job, manifest))
    }

    /// The agent's `call` is refused while the Job holds an instance in a state that is not an end.
    /// `LifecycleBook::hold`.
    pub fn lifecycles_hold(&self, store: &mut Store, session: &str, call: &str) -> Result<(), Refusal> {
        self.lifecycle_book().hold(store, session, call, &|store, job, manifest| self.lifecycles_of_job(store, job, manifest))
    }

    /// What `lifecycles_hold` refuses with, for a call that names every reason at once.
    /// `LifecycleBook::hold_text`.
    pub fn lifecycles_hold_text(&self, store: &mut Store, session: &str) -> Option<String> {
        self.lifecycle_book().hold_text(store, session, &|store, job, manifest| self.lifecycles_of_job(store, job, manifest))
    }

    /// Nothing holds `session` open now, and its agent had been refused for what did: it is told so
    /// once, and **kept as told only when it was heard**, since a Job not listening is told again at
    /// the next move. A Job whose agent was never refused is not told, and neither is one still held.
    /// **The move of a Job that waits on this Job's end is no end**, so the line is about the last that was,
    /// and names what waits on it.
    pub async fn lifecycles_clear_told(self: &Arc<Self>, session: &str) {
        let text = {
            let store = self.store().lock().await;
            if !store.lifecycle_job_held(session).unwrap_or(false) {
                return;
            }
            let Some(manifest) = store.session(session).ok().flatten().and_then(|one| one.manifest_id) else { return };
            if !self.lifecycles_holding(&store, session).is_empty() {
                return;
            }
            let mut waiting = self.lifecycles_flying(&store, session);
            waiting.retain(|one| waits_on_its_end(&store, session, &one.lifecycle, &one.key));
            let lifecycles = self.lifecycles_of_job(&store, session, &manifest);
            let moves = store.lifecycle_moves_of(session).unwrap_or_default();
            let last = moves.iter().rev().find(|one| !waiting.iter().any(|not_yet| not_yet.lifecycle == one.lifecycle && not_yet.key == one.key)).and_then(|last| {
                let standing = Standing::from_wire(&last.to)?;
                let lifecycle = lifecycles.iter().find(|one| one.id().as_str() == last.lifecycle)?;
                let subject = InstanceRef::of(lifecycle, &last.key).ok()?;
                let (state, label) = (state_said(&lifecycles, &subject, &standing), label_of(&store, &subject));
                Some(Flying { lifecycle: last.lifecycle.clone(), key: last.key.clone(), label, state, holds: false })
            });
            let waiting: Vec<String> = waiting.into_iter().map(|one| one.label).collect();
            if last.is_none() && waiting.is_empty() {
                return;
            }
            clear_text(last.as_ref(), &waiting)
        };
        if matches!(self.told_by_fleet(session, &text, ipc::Notice::LifecyclesClear).await, Ok(true)) {
            let _ = self.store().lock().await.release_lifecycle_job(session);
        }
    }

    /// Ending the Job ends its instances: each one still in flight is kept as ended. A Job that holds
    /// none changes nothing and publishes nothing.
    pub async fn lifecycles_ended_with(&self, session: &str) {
        let at = self.now().as_str().to_string();
        let ended = {
            let mut store = self.store().lock().await;
            let holding = self.lifecycles_flying(&store, session);
            let keys: Vec<(&str, &str)> = holding.iter().map(|one| (one.lifecycle.as_str(), one.key.as_str())).collect();
            !keys.is_empty() && store.end_lifecycle_instances(session, &keys, &at).unwrap_or(0) > 0
        };
        if ended {
            self.job_lifecycles_published(session).await;
        }
    }
}
