//! A Job's harness: the agent CLI it runs on, picked per Job as its model is, and the switch from
//! one to the other. **A switch is a fresh start**: neither CLI can resume the other's
//! conversation, so the new process is handed on a summary of the Job, as a Job handed work is.

use adapters::HostedHarness;

use super::super::process::not_installed;
use super::*;

/// A start or a tune naming a harness that is no agent CLI Fleet knows. A 422, and nothing written.
const SESSION_HARNESS_UNKNOWN: &str = "fleet.session_harness_unknown";
/// A start or a tune naming a harness this machine has not installed. A 422, and nothing written.
const SESSION_HARNESS_NOT_INSTALLED: &str = "fleet.session_harness_not_installed";

impl Fleet {
    /// The harness a start or a tune names, checked: blank is none, the machine's own. Kept by its
    /// picked name, however it was spelled.
    pub(crate) fn harness_checked(&self, picked: Option<String>) -> Result<Option<String>, Refusal> {
        let Some(picked) = picked.filter(|one| !one.trim().is_empty()) else {
            return Ok(None);
        };
        let Some(harness) = HostedHarness::named(&picked) else {
            let known: Vec<&str> = HostedHarness::ALL.iter().map(|one| one.name()).collect();
            return Err(self.hosted_refusal(
                SESSION_HARNESS_UNKNOWN,
                &format!("{} is not an agent a Job runs on. Pick one of {}.", picked.trim(), known.join(", ")),
            ));
        };
        if !self.hosts().processes().installed(harness) {
            return Err(self.hosted_refusal(SESSION_HARNESS_NOT_INSTALLED, &not_installed(harness)));
        }
        Ok(Some(harness.name().to_string()))
    }

    /// What the Job runs on: its pick, or the machine's own where it picked none.
    pub(crate) fn harness_of(&self, hosting: &KeptHosting) -> HostedHarness {
        self.harness_picked(hosting.harness.as_deref())
    }

    /// The harness `picked` names, or the machine's own where it names none.
    pub(crate) fn harness_picked(&self, picked: Option<&str>) -> HostedHarness {
        picked.and_then(HostedHarness::named).unwrap_or_else(|| self.hosts().processes().default_harness())
    }

    /// The model a process on `harness` is given: the Job's where that harness takes it, else the
    /// Session model on the agent CLI, or nothing, its own default, on the other. A model is one
    /// harness's, so a Job moved from one to the other leaves the old one's behind.
    pub(super) fn model_for(&self, harness: HostedHarness, hosting: &KeptHosting) -> Option<String> {
        let on_agent_cli = self.models_on();
        let named = hosting.model.clone().filter(|model| !model.trim().is_empty());
        match harness {
            HostedHarness::AgentCli => named.filter(|model| on_agent_cli.contains(model)).or_else(|| Some(self.session_model())),
            HostedHarness::Codex => named.filter(|model| !on_agent_cli.contains(model)),
        }
    }

    /// Where the Job last ran on another harness than `harness`: the harness it ran on, and the
    /// summary the new process starts knowing. `None` where it has not changed, or never ran, and
    /// a Job that never ran is moved at once, having no conversation to lose.
    /// **The ledger moves only once the new process starts**, by [`Self::harness_moved`], so a
    /// start that fails is a switch still owed and the next one hands on again.
    pub(super) async fn harness_switched(&self, id: &str, harness: HostedHarness, ran: bool) -> Option<(HostedHarness, String)> {
        let session = self.store().lock().await.session(id).ok().flatten()?;
        let was = HostedHarness::named(&session.harness)?;
        if was == harness {
            return None;
        }
        if !ran {
            self.harness_moved(id, was, harness, false).await;
            return None;
        }
        // The agent CLI refuses a fresh start under an id it holds a conversation for, and that
        // one is from before the switch.
        if harness == HostedHarness::AgentCli {
            let _ = adapters::terminal_thread::set_aside(&self.host().home, id);
        }
        let handoff = self.handoff_of(id).await.ok()?;
        let note = format!(
            "This Job ran on {} until now, and the person moved it to {}. You start without its \
             conversation: what follows is what it had come to.\n\n{handoff}",
            was.name(),
            harness.name(),
        );
        Some((was, note))
    }

    /// The ledger says the Job runs on `harness` now, and where it `ran`, the change is kept
    /// among its restarts.
    pub(super) async fn harness_moved(&self, id: &str, was: HostedHarness, harness: HostedHarness, ran: bool) {
        let Ok(Some(mut session)) = self.store().lock().await.session(id) else { return };
        session.harness = harness.ledger().to_string();
        let _ = self.store().lock().await.keep_session(&session);
        if ran {
            self.kept_restart(id, "harness", Some(&format!("{} to {}", was.name(), harness.name()))).await;
        }
    }
}
