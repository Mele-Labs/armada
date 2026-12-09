//! Which CLI a hosted Job runs on. **Chosen per Job**, as its model is: a Job that names none runs on
//! the machine's `harness.agent`. The one place both harnesses are named side by side, so Fleet asks
//! here and spells neither.

use std::time::Duration;

use crate::codex_turns::{CODEX_HARNESS, CODEX_HARNESS_NAME};
use crate::hosted_session::HOSTED_HARNESS;
use crate::models_offered::HarnessModel;
use crate::HeadlessAgent;

/// A harness a hosted Job may run on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostedHarness {
    /// The agent CLI Drones run on, and every hosted Job before a Job could pick.
    AgentCli,
    /// Codex, where it is installed.
    Codex,
}

impl HostedHarness {
    /// Every one, in the order a picker offers them: the default agent first.
    pub const ALL: [HostedHarness; 2] = [HostedHarness::AgentCli, HostedHarness::Codex];

    /// As a person picks it, in `harness.agent` and on the wire.
    pub fn name(self) -> &'static str {
        match self {
            HostedHarness::AgentCli => HeadlessAgent::harness_name(),
            HostedHarness::Codex => CODEX_HARNESS_NAME,
        }
    }

    /// The command that updates its CLI, for a person to run in a terminal. Codex has no update verb of
    /// its own, so it is the Homebrew cask's, which is the install Fleet offers first.
    pub fn update_command(self) -> String {
        match self {
            HostedHarness::AgentCli => HeadlessAgent::update_command(),
            HostedHarness::Codex => format!("brew upgrade --cask {}", crate::codex_setup::BREW_CASK),
        }
    }

    /// The mark a picker and the usage rings draw it in, by the id `packages/icons` serves it under. **The
    /// one place the ids are spelled**, so the wire carries them and Bridge names no vendor.
    pub fn icon(self) -> &'static str {
        match self {
            HostedHarness::AgentCli => "claude",
            HostedHarness::Codex => "openai",
        }
    }

    /// What the ledger calls it.
    pub fn ledger(self) -> &'static str {
        match self {
            HostedHarness::AgentCli => HOSTED_HARNESS,
            HostedHarness::Codex => CODEX_HARNESS,
        }
    }

    /// The harness `name` names, by its picked name or its ledger name. `None` for any other.
    pub fn named(name: &str) -> Option<HostedHarness> {
        let name = name.trim();
        HostedHarness::ALL.into_iter().find(|one| one.name() == name || one.ledger() == name)
    }

    /// Whether a Job on it is expected to come up with the agent CLI's own mod and task tools. Codex
    /// has neither: Fleet gives it the door and its Kit servers through `mcp_servers`.
    pub fn has_mod_and_task_tools(self) -> bool {
        self == HostedHarness::AgentCli
    }

    /// Whether a Job on it is leased its slot before every start. Codex has no write gate, so
    /// nothing would move it into a slot on its first write.
    pub fn leases_before_start(self) -> bool {
        self == HostedHarness::Codex
    }
}

/// The models Codex takes on `--model`, offered where the CLI could not be asked. Strongest first.
pub const CODEX_MODELS: &[&str] = &["gpt-5-codex", "gpt-5"];

/// How long Codex has to list its models before they are the built-in names.
const CODEX_MODELS_WITHIN: Duration = Duration::from_secs(10);

/// Ask the Codex CLI at `codex` which models the account it is signed in with offers, **its default
/// first**. Blocking: it starts `codex app-server` and ends it once it has answered.
pub fn ask_codex_models(codex: &str) -> Result<Vec<HarnessModel>, String> {
    crate::codex_model_list::ask(codex, CODEX_MODELS_WITHIN)
}

/// Codex's models: what `ask` read of the CLI at `codex`, or [`CODEX_MODELS`] where it is not
/// installed, could not answer or answered none. The second half is why they were not read.
pub fn codex_models(
    codex: Option<&str>,
    ask: impl FnOnce(&str) -> Result<Vec<HarnessModel>, String>,
) -> (Vec<HarnessModel>, Option<String>) {
    let Some(codex) = codex else {
        return (built_in_models(), Some(String::from("Codex is not installed on this Mac.")));
    };
    match ask(codex) {
        Ok(models) if !models.is_empty() => (models, None),
        Ok(_) => (built_in_models(), Some(String::from("Codex named no models."))),
        Err(why) => (built_in_models(), Some(why)),
    }
}

/// [`CODEX_MODELS`], each as a name alone: nothing is known of them but what a Job passes.
fn built_in_models() -> Vec<HarnessModel> {
    CODEX_MODELS
        .iter()
        .map(|name| HarnessModel { name: name.to_string(), display: String::new(), version: String::new(), description: String::new(), efforts: Vec::new() })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_harness_is_named_by_its_picked_name_or_its_ledger_name() {
        for one in HostedHarness::ALL {
            assert_eq!(HostedHarness::named(one.name()), Some(one));
            assert_eq!(HostedHarness::named(one.ledger()), Some(one));
        }
        assert_eq!(HostedHarness::named("another"), None);
        assert!(HostedHarness::AgentCli.has_mod_and_task_tools());
        assert!(!HostedHarness::Codex.has_mod_and_task_tools());
        assert!(HostedHarness::Codex.leases_before_start());
        assert!(!HostedHarness::AgentCli.leases_before_start());
    }

    fn named(name: &str) -> HarnessModel {
        HarnessModel { name: name.to_string(), display: String::new(), version: String::new(), description: String::new(), efforts: Vec::new() }
    }

    #[test]
    fn codex_models_fall_back_to_the_built_in_names() {
        let built_in = built_in_models();
        assert_eq!(built_in.iter().map(|model| model.name.as_str()).collect::<Vec<_>>(), CODEX_MODELS);

        let (models, why) = codex_models(None, |_| Ok(vec![named("never-asked")]));
        assert_eq!(models, built_in);
        assert!(why.is_some_and(|why| why.contains("not installed")));

        let (models, why) = codex_models(Some("/bin/codex"), |_| Err(String::from("it did not answer")));
        assert_eq!(models, built_in);
        assert_eq!(why.as_deref(), Some("it did not answer"));

        let (models, why) = codex_models(Some("/bin/codex"), |_| Ok(Vec::new()));
        assert_eq!(models, built_in);
        assert!(why.is_some());

        let (models, why) = codex_models(Some("/bin/codex"), |at| Ok(vec![named(&format!("read-from-{}", at.len()))]));
        assert_eq!(models, vec![named("read-from-10")]);
        assert_eq!(why, None);
    }
}
