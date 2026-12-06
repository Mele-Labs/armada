//! Which agent a review run or a Judge reading is asked on: the agent CLI, or Codex where it is
//! installed, so a change one agent wrote can be read by the other. `models.reviewHarness` and
//! `models.judgeHarness`; a run from the Reviews tab may name its own. `docs/concepts/pull-review.md`.
//!
//! **Only the client and the model move.** The bay, the brief, the budget and the reading of the
//! answer are the same whichever agent answers, so a finding is read the same way from both.

use std::sync::Arc;

use adapters::HostedHarness;
use api::Refusal;
use core_model::ManifestId;

use crate::daemon::Fleet;
use crate::review_runs::Reviewing;

/// A review run naming an agent Fleet does not know. A 422, and nothing spent.
pub const REVIEW_HARNESS_UNKNOWN: &str = "fleet.review_harness_unknown";
/// A review run or a Judge press on an agent this machine has not installed. A 422, and nothing spent.
pub const REVIEW_HARNESS_NOT_INSTALLED: &str = "fleet.review_harness_not_installed";

/// The agent a setting names. One Fleet does not know is the agent CLI: a setting is not a
/// request, and a review the person pressed should not fail on a word in settings.json.
pub fn harness_set(value: &str) -> HostedHarness {
    HostedHarness::named(value).unwrap_or(HostedHarness::AgentCli)
}

/// The model a call on `harness` is put on, where `named` names one: kept on the agent CLI as a
/// tool's model always was, and on Codex only where it is not one of the agent CLI's, whose names
/// Codex does not take. `None` is the harness's own: `models.review`, or Codex's first.
pub fn model_on(harness: HostedHarness, named: Option<String>, agent_models: &[String]) -> Option<String> {
    let named = named.filter(|model| !model.trim().is_empty());
    match harness {
        HostedHarness::AgentCli => named,
        HostedHarness::Codex => named.filter(|model| !agent_models.contains(model)),
    }
}

impl Fleet {
    /// The agent a review run in `repository` is asked on: the one the run names, else its tool's,
    /// else its project's `review_harness`, else `models.reviewHarness`. **Refused before anything
    /// is spent** where the run names an agent Fleet does not know, or the one picked is not
    /// installed. A tool's own word was already checked against the roster, so one this module
    /// does not name runs on the agent CLI.
    pub(crate) fn review_harness(&self, asked: Option<&str>, tool: Option<&str>, repository: &ManifestId) -> Result<HostedHarness, Refusal> {
        let named = |one: Option<&str>| one.map(str::trim).filter(|one| !one.is_empty()).map(str::to_string);
        let harness = match (named(asked), named(tool)) {
            (Some(picked), _) => HostedHarness::named(&picked).ok_or_else(|| {
                let known: Vec<&str> = HostedHarness::ALL.iter().map(|one| one.name()).collect();
                self.hosted_refusal(
                    REVIEW_HARNESS_UNKNOWN,
                    &format!("{picked} is not an agent a review runs on. Pick one of {}.", known.join(", ")),
                )
            })?,
            (None, Some(tool)) => harness_set(&tool),
            (None, None) => match self.project_review_harness(repository) {
                Some(project) => harness_set(&project),
                None => harness_set(&self.machine_settings().now().get(config::settings::MODELS_REVIEW_HARNESS)),
            },
        };
        self.review_harness_installed(harness)
    }

    /// The agent the projects holding `repository` name for its reviews. **`None` where none names
    /// one, or two name different ones**: a repository in two projects that disagree is read as the
    /// machine's, as neither project's word is the repository's.
    fn project_review_harness(&self, repository: &ManifestId) -> Option<String> {
        let held = self.projects_held();
        let mut named = held.running().filter(|project| project.holds(repository)).filter_map(|project| project.values().review_harness.clone());
        let first = named.next()?;
        named.all(|other| other == first).then_some(first)
    }

    /// The agent the Judge reads on when pressed: `models.judgeHarness`, refused where it is not installed.
    pub(crate) fn judge_harness(&self) -> Result<HostedHarness, Refusal> {
        self.review_harness_installed(harness_set(&self.machine_settings().now().get(config::settings::MODELS_JUDGE_HARNESS)))
    }

    fn review_harness_installed(&self, harness: HostedHarness) -> Result<HostedHarness, Refusal> {
        match self.hosts().processes().installed(harness) {
            true => Ok(harness),
            false => Err(self.hosted_refusal(REVIEW_HARNESS_NOT_INSTALLED, &not_installed(harness))),
        }
    }

    /// [`Fleet::reviewing`] on `harness`: its client, and its own model where `models.review` is
    /// the agent CLI's. The agent CLI's is `reviewing` as it was.
    pub(crate) fn reviewing_on(&self, harness: HostedHarness) -> Result<Reviewing, String> {
        let reviewing = self.reviewing().map_err(|why| format!("no agent could be asked: {why:?}"))?;
        match harness {
            HostedHarness::AgentCli => Ok(reviewing),
            HostedHarness::Codex => {
                // Asked again here, since Codex may have gone between the press and the run.
                let codex = self.hosts().processes().codex_path().ok_or_else(|| not_installed(harness))?;
                let models: Vec<String> = self.codex_models_held(Some(&codex)).0.into_iter().map(|model| model.name).collect();
                let review = self.review_model();
                let model = model_on(harness, Some(review), &self.models_on())
                    .or_else(|| models.into_iter().next())
                    .ok_or_else(|| format!("{} offers no model to ask", harness.name()))?;
                Ok(Reviewing {
                    client: Arc::new(adapters::CodexAsk::at(codex).through(self.harness_setup().proxy())),
                    model: adapter_traits::Model::named(&model).map_err(|why| format!("`{model}` is not a model: {why:?}"))?,
                    ..reviewing
                })
            }
        }
    }
}

/// Why a review or a Judge press on `harness` was not run, as the person reads it.
fn not_installed(harness: HostedHarness) -> String {
    format!("{} is not installed on this Mac, so a review cannot run on it. Install it, or pick another.", harness.name())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_setting_naming_no_known_agent_is_the_agent_cli() {
        assert_eq!(harness_set(HostedHarness::Codex.name()), HostedHarness::Codex);
        assert_eq!(harness_set(HostedHarness::AgentCli.name()), HostedHarness::AgentCli);
        assert_eq!(harness_set("another"), HostedHarness::AgentCli);
        assert_eq!(harness_set(""), HostedHarness::AgentCli);
    }

    #[test]
    fn codex_is_given_no_model_of_the_agent_clis() {
        let roster = vec!["big".to_string(), "small".to_string()];
        let named = |name: &str| Some(name.to_string());
        assert_eq!(model_on(HostedHarness::AgentCli, named("big"), &roster), named("big"));
        assert_eq!(model_on(HostedHarness::Codex, named("big"), &roster), None);
        assert_eq!(model_on(HostedHarness::Codex, named("its-own"), &roster), named("its-own"));
        assert_eq!(model_on(HostedHarness::Codex, named(" "), &roster), None);
        assert_eq!(model_on(HostedHarness::AgentCli, None, &roster), None);
    }
}
