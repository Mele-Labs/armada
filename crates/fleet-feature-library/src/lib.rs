//! A project's feature library over the store. `docs/concepts/feature-catalog.md` is the concept.
//!
//! **Nothing here moves a Session or reaches an agent, the forge or a model.** What does, filing what
//! a Job wrote, asking the librarian, taking a picture, starting a UAT session, is Fleet's, in its
//! `feature_library` glue, which calls [`Library`] for the store and hands it what else it needs
//! as a value.

pub mod asking_rank;
pub mod asking_reply;
pub mod brief;
pub mod catalog_rules;
pub mod changing;
pub mod committing;
pub mod consulting;
pub mod deciding;
pub mod doc_drift;
pub mod floor_plan;
pub mod gisting;
pub mod glossary;
pub mod handoff;
pub mod health;
pub mod holding;
pub mod measuring;
pub mod of_job;
pub mod pending;
pub mod project_pages;
pub mod reading;
pub mod retiring;
pub mod serving;
pub mod starting;
pub mod staleness;
pub mod uat_rounds;
pub mod upkeep;
pub mod whos_on_what;
pub mod writing;

// Pure reads the system map shares, in a crate of their own since armada-b6yr.3.
pub use fleet_system_map::{floor_files, mapping, modules};

use std::sync::Arc;

use api::Refusal;
use fleet_context::mint::Mint;
use fleet_context::Context;
use ipc::WireError;

/// The feature library as the store keeps it. Fleet holds one over the same [`Context`] it holds.
pub struct Library {
    ctx: Context,
    mint: Arc<dyn Mint>,
}

impl Library {
    /// `mint` makes the ids of the rows the library keeps, as Fleet's does.
    pub fn new(ctx: Context, mint: Arc<dyn Mint>) -> Library {
        Library { ctx, mint }
    }

    /// A fresh id for a row, in the form Fleet keeps them: the ULID, lowercase.
    pub fn minted(&self) -> String {
        self.mint.ulid().as_str().to_lowercase()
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
