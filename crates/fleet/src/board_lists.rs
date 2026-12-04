//! A project's pinned commands and open decisions between the wire and its file. `docs/practices/protocol/projects.md`,
//! *Pinned commands* and *Open decisions*.
//!
//! **Read as the metrics are**: each with what it needs, no id twice, and text trimmed.

use api::Refusal;
use ipc::{Instant, PinnedAsks, PinnedCommand, PinnedInput, PinnedPlace, ProjectDecision};

use crate::daemon::Fleet;

/// The pinned commands as the wire carries them: **none where the file keeps none**.
pub fn pinned_wire(pinned: &[core_model::PinnedCommand]) -> Option<Vec<PinnedCommand>> {
    (!pinned.is_empty()).then(|| pinned.iter().map(pinned_one).collect())
}

pub fn pinned_one(one: &core_model::PinnedCommand) -> PinnedCommand {
    PinnedCommand {
        id: one.id.clone(),
        title: one.title.clone(),
        repository: one.repository.clone(),
        run: one.run.clone(),
        inputs: one
            .inputs
            .iter()
            .map(|input| PinnedInput { name: input.name.clone(), label: input.label.clone(), choices: input.choices.clone(), default: input.default.clone() })
            .collect(),
        runs_in: one.runs_in.as_ref().map(|place| match place {
            core_model::PinnedPlace::Checkout => PinnedPlace::Checkout,
            core_model::PinnedPlace::BranchCopy { branch_input } => PinnedPlace::BranchCopy { branch_input: branch_input.clone() },
        }),
        asks: one.asks.map(|asks| match asks {
            core_model::PinnedAsks::FirstRun => PinnedAsks::FirstRun,
            core_model::PinnedAsks::EveryRun => PinnedAsks::EveryRun,
        }),
        dry_run: one.dry_run.clone(),
    }
}

/// The pin as written, trimmed, **blank optional text read as absent**.
fn pinned_held(one: &PinnedCommand) -> core_model::PinnedCommand {
    let given = |text: &Option<String>| text.as_deref().map(str::trim).filter(|text| !text.is_empty()).map(str::to_string);
    core_model::PinnedCommand {
        id: trimmed(&one.id),
        title: trimmed(&one.title),
        repository: trimmed(&one.repository),
        run: trimmed(&one.run),
        inputs: one
            .inputs
            .iter()
            .map(|input| core_model::PinnedInput {
                name: trimmed(&input.name),
                label: trimmed(&input.label),
                choices: input.choices.iter().map(|choice| trimmed(choice)).collect(),
                default: given(&input.default),
            })
            .collect(),
        runs_in: one.runs_in.as_ref().map(|place| match place {
            PinnedPlace::Checkout => core_model::PinnedPlace::Checkout,
            PinnedPlace::BranchCopy { branch_input } => core_model::PinnedPlace::BranchCopy { branch_input: trimmed(branch_input) },
        }),
        asks: one.asks.map(|asks| match asks {
            PinnedAsks::FirstRun => core_model::PinnedAsks::FirstRun,
            PinnedAsks::EveryRun => core_model::PinnedAsks::EveryRun,
        }),
        dry_run: given(&one.dry_run),
    }
}

/// The decisions as the wire carries them: **none where the file keeps none**.
pub fn decisions_wire(decisions: &[core_model::ProjectDecision]) -> Option<Vec<ProjectDecision>> {
    (!decisions.is_empty()).then(|| decisions.iter().map(decision_one).collect())
}

pub fn decision_one(one: &core_model::ProjectDecision) -> ProjectDecision {
    ProjectDecision {
        id: one.id.clone(),
        question: one.question.clone(),
        noted_by: one.noted_by.clone(),
        noted_at: Instant::carried(&one.noted_at),
        outcome: one.outcome.clone(),
        settled_by: one.settled_by.clone(),
        settled_at: one.settled_at.as_deref().map(Instant::carried),
    }
}

fn trimmed(text: &str) -> String {
    text.trim().to_string()
}

impl Fleet {
    /// The pinned commands a person or a Job wrote, **each with an id, a title, a repository and a line, no id twice,
    /// and its placeholders and inputs agreeing**.
    pub fn pinned_read(&self, pinned: Option<&[PinnedCommand]>) -> Result<Vec<core_model::PinnedCommand>, Refusal> {
        let Some(pinned) = pinned else { return Ok(Vec::new()) };
        let mut held: Vec<core_model::PinnedCommand> = Vec::with_capacity(pinned.len());
        for one in pinned {
            let one = pinned_held(one);
            if one.id.is_empty() || one.title.is_empty() || one.repository.is_empty() || one.run.is_empty() {
                return Err(self.values_refused("a pinned command names its id, its title, its repository and its run, and one of them is blank".to_string()));
            }
            if let Some(fault) = crate::pinned_runs::pin_fault(&one) {
                return Err(self.values_refused(format!("the pinned command {}: {fault}", one.id)));
            }
            if held.iter().any(|already| already.id == one.id) {
                return Err(self.values_refused(format!("the pinned command {} is written twice, and its id is the project's own", one.id)));
            }
            held.push(one);
        }
        Ok(held)
    }

    /// The decisions as written, **each with an id, a question, who noted it and when, and no id twice**.
    pub fn decisions_read(&self, decisions: Option<&[ProjectDecision]>) -> Result<Vec<core_model::ProjectDecision>, Refusal> {
        let Some(decisions) = decisions else { return Ok(Vec::new()) };
        let mut held: Vec<core_model::ProjectDecision> = Vec::with_capacity(decisions.len());
        for one in decisions {
            let blank = |text: &Option<String>| text.as_deref().map(str::trim).filter(|text| !text.is_empty()).map(str::to_string);
            let one = core_model::ProjectDecision {
                id: trimmed(&one.id),
                question: trimmed(&one.question),
                noted_by: trimmed(&one.noted_by),
                noted_at: trimmed(one.noted_at.as_str()),
                outcome: blank(&one.outcome),
                settled_by: blank(&one.settled_by),
                settled_at: one.settled_at.as_ref().map(|at| trimmed(at.as_str())).filter(|at| !at.is_empty()),
            };
            if one.id.is_empty() || one.question.is_empty() || one.noted_by.is_empty() || one.noted_at.is_empty() {
                return Err(self.values_refused("a decision names its id, its question, who noted it and when, and one of them is blank".to_string()));
            }
            if held.iter().any(|already| already.id == one.id) {
                return Err(self.values_refused(format!("the decision {} is written twice, and its id is the project's own", one.id)));
            }
            held.push(one);
        }
        Ok(held)
    }
}
