//! Changing a running or paused Autopilot's settings. #2105.
//!
//! **A change never resumes one.** A cap that paused it stays named on it until a person's Resume,
//! and raising that cap is what lets the Resume through: the owner's *fix the gaps*, 12 Oct 2026.
//! Reading the settings a person confirmed, which a start and a change share, is
//! `fleet_autopilot::editing`.

use api::Refusal;
use core_model::Timestamp;
use ipc::{Autopilot, AutopilotSettings, ManifestId};
use store::KeptAutopilot;

use super::bounds::{Settings, State};
use crate::daemon::Fleet;
use fleet_autopilot::acts::STOPPED;

impl Fleet {
    /// `settings` as a person confirmed them, or the 422 that says what nothing could run under.
    pub(super) fn confirmed(
        &self,
        settings: &AutopilotSettings,
        now: &Timestamp,
        weekly_percent: Option<u32>,
    ) -> Result<Settings, Refusal> {
        self.autopilot_book().confirmed(settings, now, weekly_percent)
    }

    /// `update_autopilot`: the new settings on the run, its state, `capped_by` and picks kept.
    pub(super) async fn autopilot_updated(
        &self,
        manifest_id: &ManifestId,
        settings: &AutopilotSettings,
    ) -> Result<Autopilot, Refusal> {
        let kept = self.kept_autopilot(manifest_id).await?;
        if State::from_stored(&kept.state).unwrap_or(State::Stopped) == State::Stopped {
            return Err(Refusal::IllegalMove(self.refused_as(
                STOPPED,
                "Autopilot is stopped. Start it again with these settings instead",
            )));
        }
        let confirmed = self.confirmed(settings, &self.now(), self.weekly_reading().await)?;
        let changed = KeptAutopilot {
            instruction: confirmed.instruction().to_string(),
            at_once: confirmed.at_once(),
            until: confirmed
                .caps()
                .until
                .as_ref()
                .map(|at| at.as_str().to_string()),
            spend_cap_micros: confirmed.caps().spend_cap_micros,
            session_cap: confirmed.caps().session_cap,
            weekly_cap_percent: confirmed.caps().weekly_cap_percent,
            ..kept
        };
        self.store()
            .lock()
            .await
            .update_autopilot(&changed)
            .map_err(|why| self.faulted(why))?;
        // A new instruction may cover what the picker turned down under the old one.
        self.tracking().autopilot.forget(manifest_id.as_str());
        self.answered(self.kept_autopilot(manifest_id).await?).await
    }
}
