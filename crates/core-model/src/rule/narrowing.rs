//! A review tool a rule runs, and what narrows it to some Jobs and some changes.

use alloc::vec;
use alloc::vec::Vec;

use super::ids::Words;

/// One review tool a rule runs, by the id the tool has in the project's review tools, and where it
/// applies. **Config cannot know the tools**, so the id is checked where Fleet knows them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewToolPick {
    pub id: Words,
    pub only: Narrowing,
    /// The moments it runs at. Empty runs it only by hand.
    pub on: Vec<ReviewTrigger>,
    /// An open finding of it holds the merge.
    pub blocking: bool,
    /// Kept with its settings but never run.
    pub off: bool,
    /// Ask me: where a moment of it matches, it waits for the owner's OK instead of running.
    pub ask: bool,
}

impl ReviewToolPick {
    /// A tool as a file that says only its id and narrowing reads: at `opened`, advisory, on.
    pub fn new(id: Words, only: Narrowing) -> ReviewToolPick {
        ReviewToolPick { id, only, on: ReviewTrigger::when_unsaid(), blocking: false, off: false, ask: false }
    }
}

/// A moment a review tool of a rule runs at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReviewTrigger {
    /// The Job opened the pull request.
    Opened,
    /// A push to the pull request that changes a file the tool's `only.paths` admits.
    Push,
    /// The Job said its pull request is ready.
    Ready,
    /// A pull request no Job opened was seen: the tool is offered, never run by itself.
    Others,
}

impl ReviewTrigger {
    pub const ALL: [ReviewTrigger; 4] = [ReviewTrigger::Opened, ReviewTrigger::Push, ReviewTrigger::Ready, ReviewTrigger::Others];

    /// What a tool with no `on` runs at, so a rule saved before triggers reads as it ran.
    pub fn when_unsaid() -> Vec<ReviewTrigger> {
        vec![ReviewTrigger::Opened]
    }

    pub fn as_wire(self) -> &'static str {
        match self {
            ReviewTrigger::Opened => "opened",
            ReviewTrigger::Push => "push",
            ReviewTrigger::Ready => "ready",
            ReviewTrigger::Others => "others",
        }
    }

    pub fn from_wire(word: &str) -> Option<ReviewTrigger> {
        ReviewTrigger::ALL.into_iter().find(|one| one.as_wire() == word)
    }
}

/// Where a review tool applies. **An empty narrowing means always. Within one list any entry
/// matches; across the lists that are not empty, all must.** So `workflows: [feature]` with
/// `paths: [src/billing/**]` is a feature Job that changed something under `src/billing`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Narrowing {
    /// Workflow slugs, as the file of a workflow names them.
    pub workflows: Vec<Words>,
    /// Globs over the paths a Job changed: `*` is within one directory, `**` crosses them.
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
            || changed_paths.iter().any(|path| self.paths.iter().any(|glob| glob_matches(glob.as_str(), path)));
        let features_ok = self.features.is_empty() || features.iter().any(|slug| self.features.iter().any(|one| one.as_str() == *slug));
        workflow_ok && paths_ok && features_ok
    }

    pub fn is_empty(&self) -> bool {
        self.workflows.is_empty() && self.paths.is_empty() && self.features.is_empty()
    }
}

/// `*` matches any run of characters but `/`; `**` matches any run, `/` included, and `**/` also
/// matches no directory at all. Every other character matches itself.
fn glob_matches(glob: &str, path: &str) -> bool {
    matches_from(glob.as_bytes(), path.as_bytes())
}

fn matches_from(glob: &[u8], path: &[u8]) -> bool {
    match glob {
        [] => path.is_empty(),
        [b'*', b'*', b'/', rest @ ..] => (0..=path.len()).any(|at| (at == 0 || path[at - 1] == b'/') && matches_from(rest, &path[at..])),
        [b'*', b'*', rest @ ..] => (0..=path.len()).any(|at| matches_from(rest, &path[at..])),
        [b'*', rest @ ..] => {
            let run = path.iter().position(|byte| *byte == b'/').unwrap_or(path.len());
            (0..=run).any(|at| matches_from(rest, &path[at..]))
        }
        [one, rest @ ..] => path.first() == Some(one) && matches_from(rest, &path[1..]),
    }
}
