//! Reading the settings a person confirmed, which a start and a change share. #2105.
//!
//! **A change never resumes one.** A cap that paused it stays named on it until a person's Resume,
//! and raising that cap is what lets the Resume through: the owner's *fix the gaps*, 12 Oct 2026.

use api::Refusal;
use core_model::Timestamp;
use ipc::AutopilotSettings;

use super::acts::UNSETTABLE;
use super::bounds::{Caps, Settings};
use super::sentence::utc;
use super::AutopilotBook;

impl AutopilotBook {
    /// `settings` as a person confirmed them, or the 422 that says what nothing could run under.
    pub fn confirmed(
        &self,
        settings: &AutopilotSettings,
        now: &Timestamp,
        weekly_percent: Option<u32>,
    ) -> Result<Settings, Refusal> {
        let unsettable = |said: String| Refusal::Unacceptable(self.refused_as(UNSETTABLE, said));
        let until = match settings.until.as_ref() {
            None => None,
            Some(said) => Some(
                utc(said.as_str())
                    .ok_or_else(|| unsettable(format!("`{}` is not a time", said.as_str())))?,
            ),
        };
        let caps = Caps {
            until,
            spend_cap_micros: settings.spend_cap_micros,
            session_cap: settings.session_cap,
            weekly_cap_percent: settings.weekly_cap_percent,
        };
        Settings::confirmed(&settings.instruction, settings.at_once, caps, now, weekly_percent)
            .map_err(|why| unsettable(why.to_string()))
    }
}
