//! A review tool a rule runs, and what narrows it to some Jobs and some changes.

use alloc::vec::Vec;

use super::ids::Words;
use super::patterns::Patterns;

/// One review tool a rule runs, by the id the tool has in the project's review tools, and where it
/// applies. **Config cannot know the tools**, so the id is checked where Fleet knows them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewToolPick {
    pub id: Words,
    pub only: Narrowing,
}

/// Where a review tool applies. **An empty narrowing means always. Within one list any entry
/// matches; across the lists that are not empty, all must.** So `workflows: [feature]` with
/// `paths: [src/billing/**]` is a feature Job that changed something under `src/billing`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Narrowing {
    /// Workflow slugs, as the file of a workflow names them.
    pub workflows: Vec<Words>,
    /// Lines in `.gitignore` form over the paths a Job changed ([`Patterns`]).
    pub paths: Vec<Words>,
    /// Feature-library slugs the Job's changes touch.
    pub features: Vec<Words>,
}

impl Narrowing {
    /// Whether the tool applies to a Job on `workflow` that changed `changed_paths` and touches
    /// `features`. A Job on no workflow is on none a list can name.
    pub fn admits(&self, workflow: Option<&str>, changed_paths: &[&str], features: &[&str]) -> bool {
        let workflow_ok = self.workflows.is_empty() || workflow.is_some_and(|found| self.workflows.iter().any(|one| one.as_str() == found));
        let paths_ok = self.paths.is_empty()
            || Patterns::new(self.paths.iter().map(Words::as_str)).selects_any(changed_paths);
        let features_ok = self.features.is_empty() || features.iter().any(|slug| self.features.iter().any(|one| one.as_str() == *slug));
        workflow_ok && paths_ok && features_ok
    }

    pub fn is_empty(&self) -> bool {
        self.workflows.is_empty() && self.paths.is_empty() && self.features.is_empty()
    }
}
