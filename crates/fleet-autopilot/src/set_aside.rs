//! The picks set aside that the helper may start, as the store keeps them. Starting one is Fleet's.

use store::KeptPick;

use super::bounds::PickState;
use super::AutopilotBook;

impl AutopilotBook {
    /// Each set-aside pick of the run `run`.
    pub async fn set_aside_of(&self, run: &str) -> Vec<KeptPick> {
        self.ctx
            .store()
            .lock()
            .await
            .autopilot_picks(run)
            .unwrap_or_default()
            .into_iter()
            .filter(|pick| pick.state == PickState::SetAside.as_stored())
            .collect()
    }

    /// The Session the pick `pick_id` of the run `run` started, once it has.
    pub async fn started_session_of(&self, run: &str, pick_id: &str) -> Option<String> {
        self.ctx
            .store()
            .lock()
            .await
            .autopilot_picks(run)
            .unwrap_or_default()
            .into_iter()
            .find(|one| one.pick_id == pick_id)
            .and_then(|one| one.started_session)
    }
}
