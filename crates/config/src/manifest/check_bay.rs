//! `check_bay:`, the Commands Fleet's Check bay runs on each commit a Job pushes.
//!
//! **Commands, resolved as `setup.requires` resolves them**, so what may run is
//! what the registry declares, and a destructive one or a server is refused for
//! that key's reasons. **Read from the root only**: the bay is one worktree per
//! repository, so a workspace's list would be one nothing reads.

use std::collections::{BTreeMap, BTreeSet};

use super::declared::{Command, Preparation};
use super::referring::named_commands;
use super::{texts, Manifest};
use crate::error::{Fault, Refusal};
use crate::yaml::{self, Table};

/// The Commands the file names, in its order. Empty where it names none.
pub(super) fn read(
    top: &mut Table<'_>,
    declares: &BTreeSet<String>,
    commands: &BTreeMap<String, Command>,
    serves: &BTreeSet<String>,
    in_a_workspace: bool,
    out: &mut Vec<Refusal>,
) -> Vec<Preparation> {
    let Some(value) = top.optional("check_bay") else {
        return Vec::new();
    };
    if in_a_workspace {
        out.push(Refusal::new("check_bay", Fault::RootOnly));
        return Vec::new();
    }
    let Some(items) = yaml::list("check_bay", value, out) else {
        return Vec::new();
    };
    named_commands(texts(items, out), declares, commands, serves, out)
        .into_iter()
        .map(|(name, run)| Preparation { name, run })
        .collect()
}

impl Manifest {
    /// What Fleet's Check bay runs, in order, on each commit a Job pushes, in
    /// one Fleet-held worktree per repository whose build output stays warm. A
    /// repository that names none has no Check bay. Read only while the
    /// `features.checkBay` machine setting is on, and from the Manifest Fleet
    /// started with, not live.
    pub fn check_bay(&self) -> &[Preparation] {
        &self.check_bay
    }
}
