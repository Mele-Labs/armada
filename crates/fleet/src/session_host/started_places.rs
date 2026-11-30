//! How many of the Jobs a Job started run at once, and who begins the next when a place frees.
//! `docs/concepts/session/a-job-that-started-jobs.md`, *Places*.
//!
//! **Only a begun Job takes a place**: [`crate::job_map::takes_a_place`] is the one rule, so a node the map
//! draws as running is a Job Fleet counts. A Job on its start card, one still waiting and one paused take
//! none. **Fleet does not begin a Job whose waits all hold while every place below its starter is taken**:
//! it stays queued, and is read again whenever a Job below the same starter moves, in the order the Jobs
//! were started. The number is the starter's own where it set one with `change_places`, else the machine's
//! `limits.startedJobsAtOnce`.

use std::sync::Arc;

use adapter_traits::{AgentHarness, Delivery, Vcs, WorkProduct};
use api::{Caller, Refusal};
use ipc::{ChangePlaces, Event, JobMapChanged, PlacesChanged, SessionId};

use crate::daemon::Fleet;
use crate::job_map::takes_a_place;
use crate::started_jobs::STARTED_BY;

const PLACES_UNPLACED: &str = "fleet.places_unplaced";
const PLACES_NOT_YOURS: &str = "fleet.places_not_yours";
const PLACES_RANGE: &str = "fleet.places_out_of_range";

/// The fewest and the most places a Job may be given: the bounds of `limits.startedJobsAtOnce`.
const FEWEST: u8 = 1;
const MOST: u8 = 8;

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
    /// How many Jobs run at once below `parent`: its own number, else the machine's.
    pub(crate) async fn places_of(&self, parent: &str) -> u8 {
        let own = self.store().lock().await.started_places(parent).ok().flatten();
        own.unwrap_or_else(|| {
            let shipped = self.machine_settings().now().get(config::settings::STARTED_JOBS_AT_ONCE);
            u8::try_from(shipped).unwrap_or(FEWEST).clamp(FEWEST, MOST)
        })
    }

    /// The Job that started `child`, as its `started_by` row names it, followed to the Job that took its
    /// place where it was handed on.
    pub(crate) async fn started_by_of(&self, child: &str) -> Option<String> {
        let store = self.store().lock().await;
        let held = store.attachments_of(&store::Holder::session(child)).unwrap_or_default();
        let parent = held.into_iter().find(|one| one.kind == STARTED_BY && one.state != store::AttachmentState::GivenBack)?;
        Some(crate::session_host::replacing::handed_to(&store, &parent.target).unwrap_or(parent.target))
    }

    /// How many Jobs below `parent` hold a place now.
    async fn places_taken(&self, parent: &str) -> usize {
        let Ok(ids) = self.started_ids(parent).await else { return 0 };
        let store = self.store().lock().await;
        ids.iter()
            .filter_map(|id| store.session(id).ok().flatten())
            .filter(|session| session.state == store::SessionState::Live)
            .filter_map(|session| self.ledger_row(&store, &session).ok())
            .filter(takes_a_place)
            .count()
    }

    /// A Job `waiting` may begin: it was started by no Job, or a place is free below the Job that started it.
    pub(crate) async fn place_free_for(&self, waiting: &str) -> bool {
        match self.started_by_of(waiting).await {
            Some(parent) => self.places_taken(&parent).await < usize::from(self.places_of(&parent).await),
            None => true,
        }
    }

    /// A place may have freed below `parent`: read the Jobs it started that still wait, oldest first, and
    /// let each begin that has its waits and a place, until none is free. **Called by the watcher alone**,
    /// so two readings never count the same free place.
    pub(crate) async fn queue_advanced(self: &Arc<Self>, parent: &str) {
        // The links alone say who it started, so a Job below a parent that holds none waiting costs two reads.
        let queued: Vec<String> = {
            let store = self.store().lock().await;
            let mut held: Vec<store::KeptAttachment> = store
                .attachments_of(&store::Holder::session(parent))
                .unwrap_or_default()
                .into_iter()
                .filter(|one| one.kind == crate::started_jobs::STARTED_TO && one.state != store::AttachmentState::GivenBack)
                .collect();
            held.sort_by(|a, b| a.since.cmp(&b.since));
            let mut ids: Vec<String> = Vec::new();
            for one in held {
                if !ids.contains(&one.target) {
                    ids.push(one.target);
                }
            }
            ids.into_iter().filter(|id| store.wait_of(id).ok().flatten().is_some_and(|one| one.started_at.is_none())).collect()
        };
        for id in queued {
            if !self.place_free_for(&id).await {
                return;
            }
            self.session_waits_judged(&id).await;
        }
    }

    /// `change_places`.
    pub(crate) async fn places_changed(self: &Arc<Self>, caller: Option<Caller>, change: ChangePlaces) -> Result<PlacesChanged, Refusal> {
        let named = change.session_id.as_ref().map(|one| one.as_str().trim().to_string()).filter(|one| !one.is_empty());
        let id = match caller.as_ref() {
            Some(caller) => {
                let me = self.session_holding(caller).ok_or_else(|| {
                    self.hosted_refusal(PLACES_UNPLACED, "only a Job's own agent sets the places below it, and this call comes from none")
                })?;
                if named.as_deref().is_some_and(|named| named != me) {
                    return Err(self.hosted_refusal(PLACES_NOT_YOURS, "the places below another Job are its own to set"));
                }
                me
            }
            None => named.ok_or_else(|| self.hosted_refusal(PLACES_UNPLACED, "name the Job whose places change"))?,
        };
        if !(FEWEST..=MOST).contains(&change.places) {
            return Err(self.hosted_refusal(PLACES_RANGE, &format!("places run from {FEWEST} to {MOST}, and {} is not one", change.places)));
        }
        let at = self.now().as_str().to_string();
        {
            let mut store = self.store().lock().await;
            store
                .session(&id)
                .map_err(|why| self.ledger_fault(why))?
                .ok_or_else(|| {
                    Refusal::NotFound(ipc::WireError::raised(super::serving::NO_SUCH_SESSION, format!("no Job Fleet hosts is named {id}"), self.run_id()))
                })?;
            store.keep_started_places(&id, change.places, &at).map_err(|why| self.ledger_fault(why))?;
        }
        // The row is published, which the watcher reads as the places having moved: it begins what a raised number lets begin.
        self.published_hosted(&id).await?;
        self.publish(Event::JobMapChanged(JobMapChanged { session_id: SessionId::carried(&id) }));
        Ok(PlacesChanged { session_id: SessionId::carried(&id), places: change.places })
    }
}
