//! A project's feature library, served from Fleet's store. `docs/concepts/feature-catalog.md`.
//!
//! **Fleet files what it sees and a Job writes what only it knows.** The files a Job wrote, the pull requests it held,
//! the merges and the artifacts made for a feature are detected here (`filing`); the four sections, how to test it,
//! how it runs, how to observe it and its debt, are written by the Job that did the work (`writing`) and `all_done` is
//! held until it has (`holding`). `mapping` says which features own a file, `staleness` when a section no longer
//! matches the code, `floor_plan` which modules it lights, `brief` what an agent is handed first, `measuring` how the library is judged. The library lives on
//! this Mac; nothing here is shared with teammates.

internal! {
pub(crate) mod asking;
pub(crate) mod catalog_rules;
mod changing;
mod consulting;
pub(crate) mod committing;
pub(crate) mod deciding;
mod filing;
mod doc_checking;
mod floor_plan;
mod handoff;
pub(crate) mod librarian;
pub(crate) mod librarian_steps;
mod measuring;
pub(crate) mod note_claims;
pub(crate) mod meaning;
mod of_job;
mod pending;
mod pictures;
mod picture_taking;
mod test_cases;
pub(crate) mod uat_asks;
mod uat_rounds;
mod uat_sessions;
mod uat_set_up;
mod uat_sign_in;
mod project_pages;
pub(crate) mod ranking;
mod reading;
mod retiring;
mod seeding;
mod serving;
mod starting;
pub(crate) mod sub_projects;
mod writing;
mod glossary;
mod librarian_gists;
pub(crate) mod since_paragraph;
mod whos_on_what;
}

// Moved whole into the feature library's crate, kept at the paths callers name them by.
pub use fleet_feature_library::{asking_rank, asking_reply, doc_drift, gisting, health, holding, upkeep};
#[cfg(any(test, feature = "test-support"))]
pub use fleet_feature_library::{brief, staleness};

// Pure reads the system map shares, in a crate of their own since armada-b6yr.3.
pub use fleet_system_map::{floor_files, mapping, modules};
pub use holding::{sections_owed_text, OWED};
pub use reading::{features_of_note, slug_held};
pub use pending::pending_facts;
#[cfg(any(test, feature = "test-support"))]
pub use picture_taking::route_of;
#[cfg(any(test, feature = "test-support"))]
pub use seeding::Seed;
pub use seeding::PROJECT as PROJECT_UNKNOWN;
#[cfg(any(test, feature = "test-support"))]
pub use floor_plan::{is_contract, plan as floor_plan_of_layouts, read as read_floor};
#[cfg(any(test, feature = "test-support"))]
pub use modules::read as read_modules;
pub use floor_plan::read as layout_with_files;
pub use modules::{json_scan, Dep as ModuleDep, Kind as ModuleKind, Layout as ModuleLayout, Module, SKIPPED as SKIPPED_FOLDERS};
#[cfg(any(test, feature = "test-support"))]
pub use project_pages::first_sentence;
