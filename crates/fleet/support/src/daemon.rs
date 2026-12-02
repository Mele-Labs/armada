//! A Fleet assembled over fakes: the fixtures the suite's other modules reach through
//! `crate::daemon`.
//!
//! [`mod@workflows`] is what a case is run against and [`mod@fleets`] is what runs
//! it. Two files because the fixtures are the whole suite's — most modules reach
//! them through the re-exports below.

pub mod fleets;
pub mod workflows;

pub use fleets::{a_fleet, agents_ask, fitted_with, fittings};
pub use workflows::{manifest, one, workflow_named, workflow_orchestrating};
