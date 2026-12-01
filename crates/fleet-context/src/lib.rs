//! What a Fleet subsystem in a crate of its own is handed: the store, the clock and this
//! process's run id, as one [`Context`]. armada-b6yr.3.
//!
//! **Narrow on purpose.** A subsystem that took `Fleet` could reach anything, and `Fleet` cannot
//! leave its crate, so neither could the subsystem. What else one needs from Fleet, such as the
//! prompts in force or a model to ask, it is handed per call, by Fleet, as a value.
//!
//! Below the context sit the pieces every subsystem shares and Fleet re-exports where they used
//! to live: the [`store_lock`], the [`clock`], the model-call runner in [`judging`], the
//! [`prompts`] table, and reading a model's [`answer`].

pub mod answer;
pub mod clock;
pub mod judging;
pub mod mint;
pub mod mine;
pub mod prompts;
pub mod store_lock;
pub mod transcript;

pub use mine::Mine;

use std::sync::Arc;

use api::Refusal;
use core_model::Timestamp;
use ipc::{RunId, WireError};
use store::{ReadError, WriteError};

use crate::clock::Clock;
use crate::store_lock::StoreLock;

/// A failure of Fleet's own ground: a read or a write that did not land. A 500.
pub const FAULT: &str = "fleet.fault";

/// What another session addresses this one by. **Derived from the id and
/// nothing else**, so it is the same after a restart of Fleet and of the
/// session. Here so a subsystem names a Session as the session host does.
pub fn address_of(session: &str) -> String {
    format!("s-{}", &session[..session.len().min(8)])
}

/// The store, the clock and the run id, shared with Fleet. Cheap to clone.
#[derive(Clone)]
pub struct Context {
    store: Arc<StoreLock>,
    clock: Arc<dyn Clock>,
    run: RunId,
}

impl Context {
    pub fn new(store: Arc<StoreLock>, clock: Arc<dyn Clock>, run: RunId) -> Context {
        Context { store, clock, run }
    }

    pub fn store(&self) -> &StoreLock {
        &self.store
    }

    pub fn now(&self) -> Timestamp {
        self.clock.now()
    }

    pub fn clock(&self) -> &Arc<dyn Clock> {
        &self.clock
    }

    /// This process's run id, which every refusal it raises carries.
    pub fn run_id(&self) -> RunId {
        self.run.clone()
    }

    /// A read that did not land, refused as Fleet refuses one.
    pub fn unread(&self, cause: ReadError) -> Refusal {
        Refusal::Fault(WireError::raised(FAULT, format!("a read did not land: {cause}"), self.run_id()))
    }

    /// A write that did not land, refused as Fleet refuses one.
    pub fn unwritten(&self, cause: WriteError) -> Refusal {
        Refusal::Fault(WireError::raised(FAULT, format!("a write did not land: {cause}"), self.run_id()))
    }
}
