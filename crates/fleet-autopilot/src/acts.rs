//! What a person's act on an Autopilot reads and writes in the store, and the codes its refusals
//! carry. The acts themselves, `api::Autopilots`, are Fleet's: they publish and start Sessions.
//!
//! **Pause and Stop never stop a Session that is working.** Pause stops the picks; Stop also
//! withdraws a pick whose Session has never run, closing it, and ends Autopilot.
//! The owner's call of 11 Oct 2026, `2026-10-11-pause-drains-stop-withdraws.md`.

use api::Refusal;
use ipc::{ManifestId, WireError};
use store::{KeptAutopilot, KeptPick};

use super::bounds::{Cap, NotNow, PickState, State};
use super::AutopilotBook;

const NO_AUTOPILOT: &str = "fleet.no_autopilot";
const RUNNING: &str = "fleet.autopilot_running";
pub const NOT_RUNNING: &str = "fleet.autopilot_not_running";
pub const NOT_PAUSED: &str = "fleet.autopilot_not_paused";
pub const CAPPED: &str = "fleet.autopilot_capped";
pub const STOPPED: &str = "fleet.autopilot_stopped";
pub const UNSETTABLE: &str = "fleet.autopilot_unsettable";
pub const NOT_READ: &str = "fleet.autopilot_not_read";
pub const NOT_SET_ASIDE: &str = "fleet.pick_not_set_aside";

impl AutopilotBook {
    pub fn refused_as(&self, code: &str, said: impl Into<String>) -> WireError {
        WireError::raised(code, said.into(), self.ctx.run_id())
    }

    pub fn faulted(&self, why: impl std::fmt::Debug) -> Refusal {
        Refusal::Fault(self.refused_as("fleet.autopilot_unreadable", format!("{why:?}")))
    }

    /// The Autopilot of `manifest_id`, or the refusal that this repository has none. **Whether the
    /// repository is served is the caller's to ask first.**
    pub async fn kept(&self, manifest_id: &ManifestId) -> Result<KeptAutopilot, Refusal> {
        let kept = self
            .ctx
            .store()
            .lock()
            .await
            .autopilot(manifest_id.as_str())
            .map_err(|why| self.faulted(why))?;
        kept.ok_or_else(|| {
            Refusal::IllegalMove(self.refused_as(NO_AUTOPILOT, "this repository has no Autopilot"))
        })
    }

    pub fn not_now(&self, refused: NotNow) -> Refusal {
        let (code, said) = match refused.from {
            State::Running => (RUNNING, "Autopilot is running"),
            State::Paused => (NOT_RUNNING, "Autopilot is paused"),
            State::Stopped => (STOPPED, "Autopilot is stopped"),
        };
        Refusal::IllegalMove(self.refused_as(code, said))
    }

    /// Move the run to `to`, which clears what capped it. A stop is stamped with the moment.
    pub async fn moved_to(&self, kept: &KeptAutopilot, to: State) -> Result<(), Refusal> {
        let ended = (to == State::Stopped).then(|| self.ctx.now());
        self.ctx
            .store()
            .lock()
            .await
            .move_autopilot(
                &kept.run_id,
                to.as_stored(),
                ended.as_ref().map(|at| at.as_str()),
                None,
            )
            .map(|_| ())
            .map_err(|why| self.faulted(why))
    }

    /// The pick `pick_id` of this run, where it is set aside.
    pub async fn set_aside_pick(
        &self,
        kept: &KeptAutopilot,
        pick_id: &str,
    ) -> Result<KeptPick, Refusal> {
        let picks = self
            .ctx
            .store()
            .lock()
            .await
            .autopilot_picks(&kept.run_id)
            .map_err(|why| self.faulted(why))?;
        picks
            .into_iter()
            .find(|one| one.pick_id == pick_id && one.state == PickState::SetAside.as_stored())
            .ok_or_else(|| {
                Refusal::IllegalMove(self.refused_as(
                    NOT_SET_ASIDE,
                    "no pick of this Autopilot is set aside under that id",
                ))
            })
    }
}

/// What a person does to lift `cap`, said after it.
pub fn lifted_by(cap: Cap) -> &'static str {
    match cap {
        Cap::Until => "Move it later, then resume",
        Cap::Spend | Cap::Sessions => "Raise it, then resume",
        Cap::Weekly => "Raise it or wait for the week to reset, then resume",
    }
}
