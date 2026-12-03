//! How many of the Jobs a Job started run at once, and who begins the next when a place frees.
//! `docs/concepts/session/a-job-that-started-jobs.md`, *Places* and *The queue*.
//!
//! **Only a begun Job takes a place**: [`crate::job_map::takes_a_place`] is the one rule, so a node the map
//! draws as running is a Job Fleet counts. A Job on its start card, one still waiting and one paused take
//! none. **Fleet does not begin a Job while every place below its starter is taken**, whether it waits
//! on other Jobs or on none: it stays queued, and is read again whenever a Job below the same starter moves,
//! in the order the Jobs were started. The number is the starter's own where it set one with `change_places`,
//! else the value its project or Kit sets, else the machine's `limits.startedJobsAtOnce`.

use std::sync::Arc;

use api::{Caller, Refusal};
use core_model::{FEWEST_JOBS_AT_ONCE, MOST_JOBS_AT_ONCE};
use ipc::{ChangePlaces, Event, JobMapChanged, ManifestId, PlacesChanged, SessionId};

use crate::daemon::Fleet;
use crate::job_map::takes_a_place;
use crate::started_jobs::STARTED_BY;

const PLACES_UNPLACED: &str = "fleet.places_unplaced";
const PLACES_NOT_YOURS: &str = "fleet.places_not_yours";
const PLACES_RANGE: &str = "fleet.places_out_of_range";
const PLACES_LEAD: &str = "fleet.places_of_a_lead";

const FEWEST: u8 = FEWEST_JOBS_AT_ONCE;
/// How many of a lead's Jobs run at once.
pub const LEADS_PLACES: u8 = 2;
const MOST: u8 = MOST_JOBS_AT_ONCE;

impl Fleet {
    /// How many Jobs run at once below `parent`: its own number, else two for a lead, else the one its project or Kit sets,
    /// else the machine's.
    pub async fn places_of(&self, parent: &str) -> u8 {
        let own = self.store().lock().await.started_places(parent).ok().flatten();
        if let Some(own) = own {
            return own;
        }
        // A lead runs its Jobs two at a time, whatever its project sets (the owner, 2 Dec 2026). Only his own number
        // above changes it: a lead may not set one.
        if self.store().lock().await.sub_project_orchestrated_by(parent).ok().flatten().is_some() {
            return LEADS_PLACES;
        }
        if let Ok((_, hosting)) = self.session_and_hosting(parent).await {
            if let Some(laid) = self.jobs_at_once_laid(hosting.project.as_deref(), &hosting.manifest_id).await {
                return laid;
            }
        }
        let shipped = self.machine_settings().now().get(config::settings::STARTED_JOBS_AT_ONCE);
        u8::try_from(shipped).unwrap_or(FEWEST).clamp(FEWEST, MOST)
    }

    /// What the layers say of how many Jobs run at once for `project` and `repository`, the nearest winning: the
    /// project's `values:`, Kit's `values.yml`, the machine's saved setting, then 2. `None` where they cannot be read.
    async fn jobs_at_once_laid(&self, project: Option<&str>, repository: &str) -> Option<u8> {
        let repository = ManifestId::carried(repository);
        let resolved = match self.values_resolved(project, Some(&repository)).await {
            Ok(resolved) => Ok(resolved),
            Err(_) if project.is_some() => self.values_resolved(None, Some(&repository)).await,
            Err(why) => Err(why),
        };
        resolved.ok().and_then(|resolved| resolved.jobs_at_once.value).map(|places| places.clamp(FEWEST, MOST))
    }

    /// The Job that started `child`, as its `started_by` row names it, followed to the Job that took its
    /// place where it was handed on.
    pub async fn started_by_of(&self, child: &str) -> Option<String> {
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
    pub async fn place_free_for(&self, waiting: &str) -> bool {
        match self.started_by_of(waiting).await {
            Some(parent) => self.places_taken(&parent).await < usize::from(self.places_of(&parent).await),
            None => true,
        }
    }

    /// A place may have freed below `parent`: read the Jobs it started that still wait, oldest first, and
    /// let each begin that has its waits and a place, until none is free. **Called by the watcher alone**,
    /// so two readings never count the same free place.
    pub async fn queue_advanced(self: &Arc<Self>, parent: &str) {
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
            ids.into_iter()
                .filter(|id| store.session(id).ok().flatten().is_some_and(|one| one.state == store::SessionState::Live))
                .filter(|id| {
                    store.wait_of(id).ok().flatten().is_some_and(|one| one.started_at.is_none()) || store.started_queued(id).ok().flatten().is_some()
                })
                .collect()
        };
        for id in queued {
            if !self.place_free_for(&id).await {
                return;
            }
            if self.store().lock().await.started_queued(&id).ok().flatten().is_some() {
                self.place_begun(&id).await;
            } else {
                self.session_waits_judged(&id).await;
            }
        }
    }

    /// A Job started with no wait that was queued for a place begins now, with the brief it was started with.
    /// **Once**: the call that takes it off the queue begins it.
    async fn place_begun(self: &Arc<Self>, id: &str) {
        let brief = {
            let mut store = self.store().lock().await;
            let Some(brief) = store.started_queued(id).ok().flatten() else { return };
            if !matches!(store.claim_started_queued(id), Ok(true)) {
                return;
            }
            brief
        };
        let Some(starter) = self.started_by_of(id).await else { return };
        self.agent_start_begun(&starter, id, &brief).await;
        let _ = self.published_hosted(id).await;
    }

    /// `change_places`.
    pub async fn places_changed(self: &Arc<Self>, caller: Option<Caller>, change: ChangePlaces) -> Result<PlacesChanged, Refusal> {
        let named = change.session_id.as_ref().map(|one| one.as_str().trim().to_string()).filter(|one| !one.is_empty());
        let id = match caller.as_ref() {
            Some(caller) => {
                let me = self.session_holding(caller).ok_or_else(|| {
                    self.hosted_refusal(PLACES_UNPLACED, "only a Job's own agent sets the places below it, and this call comes from none")
                })?;
                if named.as_deref().is_some_and(|named| named != me) {
                    return Err(self.hosted_refusal(PLACES_NOT_YOURS, "the places below another Job are its own to set"));
                }
                if self.store().lock().await.sub_project_orchestrated_by(&me).ok().flatten().is_some() {
                    return Err(self.hosted_refusal(PLACES_LEAD, "a lead runs its Jobs two at a time, and only the person changes that"));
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
