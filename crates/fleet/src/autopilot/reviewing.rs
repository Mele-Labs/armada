//! What a running Autopilot answered, as the person reviews it: the answers not yet kept, a press
//! that keeps one, and a correction, which is sent to the Job as `Re: <asked>` and then the words.

use std::sync::Arc;

use api::{HostedSessions, Refusal};
use ipc::{AutopilotDecisions, OverrideAutopilotDecision, ReviewAutopilotDecision, SendSessionMessage};

use crate::daemon::Fleet;
use fleet_autopilot::reviewing::EMPTY;

impl Fleet {
    /// `get_autopilot_decisions`.
    pub(super) async fn autopilot_decisions_state(&self) -> Result<AutopilotDecisions, Refusal> {
        self.autopilot_book().decisions_state().await.map_err(|why| self.ledger_fault(why))
    }

    /// Publish the answers to review as they stand now.
    pub(super) async fn autopilot_decisions_published(&self) -> Result<AutopilotDecisions, Refusal> {
        let state = self.autopilot_decisions_state().await?;
        self.publish(ipc::Event::AutopilotDecisionsChanged(state.clone()));
        Ok(state)
    }

    fn no_decision(&self) -> Refusal {
        self.autopilot_book().no_decision()
    }

    /// `review_autopilot_decision`: the person kept one, so it leaves the review.
    pub(super) async fn autopilot_decision_reviewed(&self, review: ReviewAutopilotDecision) -> Result<AutopilotDecisions, Refusal> {
        let kept = self.autopilot_book().reviewed(&review.id).await.map_err(|why| self.ledger_fault(why))?;
        if !kept {
            return Err(self.no_decision());
        }
        self.autopilot_decisions_published().await
    }

    /// `override_autopilot_decision`: the correction goes to the Job first, so a send that fails leaves
    /// the answer in the review to correct again.
    pub(super) async fn autopilot_decision_overridden(
        self: Arc<Self>,
        over: OverrideAutopilotDecision,
    ) -> Result<AutopilotDecisions, Refusal> {
        let words = over.text.trim().to_string();
        if words.is_empty() {
            return Err(self.hosted_refusal(EMPTY, "a correction needs words"));
        }
        let held = self.autopilot_book().held_to_correct(&over.id).await.map_err(|why| self.ledger_fault(why))?;
        let Some((held, session)) = held else {
            return Err(self.no_decision());
        };
        Arc::clone(&self)
            .send_session_message(SendSessionMessage {
                session_id: ipc::SessionId::carried(session),
                text: format!("Re: {}\n{}", held.asked, words),
                attachments: Vec::new(),
                mentions: Vec::new(),
                sketches: Vec::new(),
            })
            .await?;
        self.autopilot_book().corrected(&over.id, &words).await.map_err(|why| self.ledger_fault(why))?;
        self.autopilot_decisions_published().await
    }
}
