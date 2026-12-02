//! What a running Autopilot answered, as the person reviews it: the answers not yet kept, a press
//! that keeps one, and a correction, which is sent to the Job as `Re: <asked>` and then the words.
//! Publishing the review and sending the correction to the Job are Fleet's.

use api::Refusal;
use ipc::{AutopilotDecided, AutopilotDecisions};
use store::{KeptDecision, WriteError};

use super::wire::decision_from_word;
use super::AutopilotBook;

const NO_DECISION: &str = "fleet.autopilot_no_decision";
pub const EMPTY: &str = "fleet.autopilot_decision_empty";

/// An answer on the wire. **One of a kind this build does not know is left off** rather than guessed.
fn decided(row: KeptDecision) -> Option<AutopilotDecided> {
    Some(AutopilotDecided {
        kind: decision_from_word(&row.kind)?,
        id: row.id,
        manifest_id: ipc::ManifestId::carried(row.manifest_id),
        session_id: row.session_id.map(ipc::SessionId::carried),
        who: row.who,
        asked: row.asked,
        chose: row.chose,
        because: row.because,
        at: ipc::Instant::carried(row.at),
    })
}

impl AutopilotBook {
    /// The answers to review as they stand now.
    pub async fn decisions_state(&self) -> Result<AutopilotDecisions, WriteError> {
        let rows = self.ctx.store().lock().await.autopilot_decisions_to_review()?;
        Ok(AutopilotDecisions { to_review: rows.into_iter().filter_map(decided).collect() })
    }

    pub fn no_decision(&self) -> Refusal {
        Refusal::IllegalMove(self.refused_as(NO_DECISION, "no answer of Autopilot's holds that id"))
    }

    /// The person kept the answer `id`, so it leaves the review. Whether there was one.
    pub async fn reviewed(&self, id: &str) -> Result<bool, WriteError> {
        self.ctx.store().lock().await.review_autopilot_decision(id)
    }

    /// The answer `id` and the Job it was given to, where it has one to correct it in.
    pub async fn held_to_correct(&self, id: &str) -> Result<Option<(KeptDecision, String)>, WriteError> {
        let held = self.ctx.store().lock().await.autopilot_decision(id)?;
        Ok(held.and_then(|one| {
            let session = one.session_id.clone()?;
            Some((one, session))
        }))
    }

    pub async fn corrected(&self, id: &str, words: &str) -> Result<bool, WriteError> {
        self.ctx.store().lock().await.correct_autopilot_decision(id, words)
    }
}
