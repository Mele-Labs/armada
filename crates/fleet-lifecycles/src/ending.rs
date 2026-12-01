//! What a Job still holds when no end state has taken it, and what that does to the Job.
//! `docs/concepts/session/the-rail.md`, *A live instance holds its Job open*.
//!
//! **A live instance holds its Job open, as an open pull request does.** The agent's `all_done` and
//! `finish_up` are refused while the Job holds one standing in a state its lifecycle knows and does
//! not end on, each named as `Deploy is Rolling out`, and Fleet tells the agent when the last one
//! reaches an end state. **One unread, or in a status nobody could place, holds nothing**: the
//! built-in Ticket lifecycle lists no tracker words but `closed` where its tracker declares none, so a Job
//! holding a ticket under it would be refused with nothing the agent could do to clear it. **A status the
//! tracker declares a word for is placed**, and holds. **So does every Job it started that has not ended**,
//! begun or not: one on its start card, one waiting on another Job, one queued for a place and one paused.
//! The one exception is a Job waiting on this Job's own end, which can only come after it, so holding the parent
//! open for it would hold both for good.
//! **Ending the Job ends its instances**, the unplaced too: each one no end state has taken is kept
//! as ended, standing where it was, and no reader moves it again; the Job it started is not ended
//! with it. Bridge lists the same instances before the person ends the Job. A Job that holds none,
//! which is every Job started before lifecycles, is held by nothing and ends as it always did.

use api::Refusal;
use core_model::{HeldInstances, InstanceRef, Lifecycle, Standing};
use ipc::WireError;
use store::Store;

use super::holding::rebuilt;
use super::kinds::JOB;
use super::serving::label_of;
use super::LifecycleBook;

pub const IN_FLIGHT: &str = "fleet.lifecycles_in_flight";

/// One instance no end state has taken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Flying {
    pub lifecycle: String,
    pub key: String,
    /// What a person calls it: `ARM-42`, `PR #812`, `Deploy`.
    pub label: String,
    /// Where it stands, in the lifecycle's own label for the state or, for a status nobody could place,
    /// the word its source used. **Empty for one not read yet.**
    pub state: String,
    /// It stands in a state its lifecycle knows and does not end on. **Only such an instance holds the
    /// Job open**; one unread or unmapped is listed at End and refuses nothing, and so is a Job started
    /// that waits on this Job's own end ([`LifecycleBook::flying`]).
    pub holds: bool,
}

impl Flying {
    /// `Deploy is Rolling out`.
    pub fn held(&self) -> String {
        format!("{} is {}", self.label, self.state)
    }
}

/// Where something of `subject`'s lifecycle stands, as `Flying::state` says it.
pub fn state_said(lifecycles: &[Lifecycle], subject: &InstanceRef, standing: &Standing) -> String {
    match standing {
        Standing::In(state) => lifecycles
            .iter()
            .find(|lifecycle| lifecycle.id() == subject.lifecycle())
            .and_then(|lifecycle| lifecycle.state(state))
            .map(|state| state.label().as_str().to_string())
            .unwrap_or_default(),
        Standing::Unmapped(said) => said.clone(),
        Standing::Unread => String::new(),
    }
}

/// What `held` still holds, in the order it was taken on. **An unread or unmapped instance is among
/// them**, since only a state ends one and an instance nobody can place must not be let go, and
/// `holds` says which of them keep the Job open.
pub fn flying(held: &HeldInstances, lifecycles: &[Lifecycle], label: &dyn Fn(&InstanceRef) -> String) -> Vec<Flying> {
    held.in_flight(lifecycles)
        .into_iter()
        .map(|one| {
            let subject = one.subject();
            let state = state_said(lifecycles, subject, one.standing());
            // A state its lifecycle does not list has no label to say, and holds nothing either.
            let holds = matches!(one.standing(), Standing::In(_)) && !state.is_empty();
            Flying { lifecycle: subject.lifecycle().as_str().to_string(), key: subject.key().to_string(), label: label(subject), state, holds }
        })
        .collect()
}

/// What the agent is told while `holding` keeps its Job open.
fn in_flight_text(holding: &[Flying]) -> String {
    let listed: Vec<String> = holding.iter().map(|one| format!("- {}", one.held())).collect();
    format!("Still in flight:\n\n{}\n\nEnd your turn. Fleet tells you when the last one reaches an end state.", listed.join("\n"))
}

/// A Job `key` names, started by the Job `session` asking, that waits on `session` itself to end. **The one Job it
/// started that holds nothing**: what it waits for comes after `session` ends, so a hold on it would never lift.
pub fn waits_on_its_end(store: &Store, session: &str, lifecycle: &str, key: &str) -> bool {
    lifecycle == JOB
        && store
            .waits_of(key)
            .unwrap_or_default()
            .iter()
            .any(|wait| wait.started_at.is_none() && wait.on_session == session && wait.condition == "ends")
}

/// What the agent is told when nothing holds it now: `last`, the instance that held it, reached an
/// end state, and `waiting` names the Jobs it started that wait on its own end. `None` where no end was
/// reached: it was refused for a Job that had not begun, before those held nothing.
pub fn clear_text(last: Option<&Flying>, waiting: &[String]) -> String {
    let over = last.map(|one| format!("{}. ", one.held())).unwrap_or_default();
    match waiting {
        [] => format!("{over}Nothing holds this Job open."),
        [one] => format!("{over}Nothing holds this Job open: {one} waits for this Job to end, so you may finish."),
        many => format!("{over}Nothing holds this Job open: {} wait for this Job to end, so you may finish.", many.join(", ")),
    }
}

impl LifecycleBook {
    /// What `session` holds that no end state has taken, read against the lifecycles it was read
    /// with. **Nothing for a Job that holds nothing**, and for an instance ending the Job ended. **A
    /// Job it started that waits on this Job's own end is listed and holds nothing**, whatever its
    /// instance reads. Every other Job it started holds until it ends, since this asks each time.
    /// `lifecycles_of` is Fleet's `lifecycles_of_job`, passed in because the pieces it reads are
    /// Fleet's and not the store's.
    pub fn flying(&self, store: &Store, session: &str, lifecycles_of: &dyn Fn(&Store, &str, &str) -> Vec<Lifecycle>) -> Vec<Flying> {
        let mut kept = store.lifecycle_instances_of(session).unwrap_or_default();
        kept.retain(|one| one.ended_at.is_empty());
        let Some(manifest) = store.session(session).ok().flatten().and_then(|one| one.manifest_id).filter(|_| !kept.is_empty()) else {
            return Vec::new();
        };
        let lifecycles = lifecycles_of(store, session, &manifest);
        let mut listed = flying(&rebuilt(&lifecycles, &kept), &lifecycles, &|subject| label_of(store, subject));
        for one in &mut listed {
            one.holds &= !waits_on_its_end(store, session, &one.lifecycle, &one.key);
        }
        listed
    }

    /// What of `flying` keeps `session` open: the instances standing in a state their
    /// lifecycle knows and does not end on, other than a Job it started that waits on this Job's own end.
    pub fn holding(&self, store: &Store, session: &str, lifecycles_of: &dyn Fn(&Store, &str, &str) -> Vec<Lifecycle>) -> Vec<Flying> {
        let mut flying = self.flying(store, session, lifecycles_of);
        flying.retain(|one| one.holds);
        flying
    }

    /// The agent's `call` (`all_done` or `finish_up`) is refused while the Job holds an instance
    /// standing in a state that is not an end, and **kept as told to wait**, which is what lets the
    /// last instance's end tell it so. Only the agent's call asks: the person's End job is `close_session`.
    pub fn hold(
        &self,
        store: &mut Store,
        session: &str,
        call: &str,
        lifecycles_of: &dyn Fn(&Store, &str, &str) -> Vec<Lifecycle>,
    ) -> Result<(), Refusal> {
        match self.hold_text(store, session, lifecycles_of) {
            None => Ok(()),
            Some(text) => Err(Refusal::IllegalMove(WireError::raised(IN_FLIGHT, format!("{call} refused. {text}"), self.ctx.run_id()))),
        }
    }

    /// What `hold` refuses with, for a call that names every reason at once. Kept as told
    /// to wait when there is one.
    pub fn hold_text(&self, store: &mut Store, session: &str, lifecycles_of: &dyn Fn(&Store, &str, &str) -> Vec<Lifecycle>) -> Option<String> {
        let holding = self.holding(store, session, lifecycles_of);
        if holding.is_empty() {
            return None;
        }
        let _ = store.hold_lifecycle_job(session, self.ctx.now().as_str());
        Some(in_flight_text(&holding))
    }
}
