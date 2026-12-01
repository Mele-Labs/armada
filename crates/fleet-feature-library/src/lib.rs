//! A project's feature library over the store. `docs/concepts/feature-catalog.md` is the concept.
//!
//! **Nothing here moves a Session or reaches an agent, the forge or a model.** What does, filing what
//! a Job wrote, asking the librarian, taking a picture, starting a UAT session, is Fleet's, in its
//! `feature_library` glue, which calls [`Library`] for the store and hands it what else it needs
//! as a value.

pub mod asking_rank;
pub mod asking_reply;
pub mod brief;
pub mod consulting;
pub mod doc_drift;
pub mod gisting;
pub mod health;
pub mod holding;
pub mod reading;
pub mod staleness;
pub mod upkeep;
pub mod whos_on_what;

// Pure reads the system map shares, in a crate of their own since armada-b6yr.3.
pub use fleet_system_map::{floor_files, mapping, modules};

use api::Refusal;
use fleet_context::Context;
use ipc::WireError;

/// The feature library as the store keeps it. Fleet holds one over the same [`Context`] it holds.
pub struct Library {
    ctx: Context,
}

impl Library {
    pub fn new(ctx: Context) -> Library {
        Library { ctx }
    }

    pub fn context(&self) -> &Context {
        &self.ctx
    }

    /// A request refused under `code`, as Fleet's `hosted_refusal` refuses one.
    pub fn refused(&self, code: &'static str, why: &str) -> Refusal {
        Refusal::Unacceptable(WireError::raised(code, why, self.ctx.run_id()))
    }

    /// Fleet's own ground failing under `code`, as Fleet's `hosted_fault` says it.
    pub fn fault(&self, code: &'static str, why: &str) -> Refusal {
        Refusal::Fault(WireError::raised(code, why, self.ctx.run_id()))
    }
}
