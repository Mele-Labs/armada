//! `send_now`: the person's messages queued behind a running turn go as the next turn, by cutting
//! the turn off with the agent's interrupt line. `docs/concepts/session.md`, *Send now*.
//!
//! **An interrupt, not a stop.** The process, its background subagents and its commands keep
//! running, and the words already written to its input are the next turn, so nothing is resent.

use api::Refusal;
use ipc::{SendNow, SessionRecord, SessionTurn};

use super::serving::SESSION_COMMAND_REFUSED;
use super::State;
use crate::daemon::Fleet;

impl Fleet {
    pub(super) async fn sent_now(&self, asked: SendNow) -> Result<SessionRecord, Refusal> {
        let id = asked.session_id.as_str().to_string();
        if self.terminal_session(&id).await?.is_some() {
            return Err(self.hosted_refusal(
                SESSION_COMMAND_REFUSED,
                &format!("job {id} runs in a terminal, and only a hosted job's turn is cut off from here"),
            ));
        }
        let (session, _) = self.session_and_hosting(&id).await?;
        if session.state == store::SessionState::Ended {
            return self.published_hosted(&id).await;
        }
        {
            let runtime = self.hosts().of(&id);
            let mut state = runtime.state();
            if cut_off_due(&state) {
                // A question the turn waits on goes with the turn.
                if let Some(asked) = state.asked.take() {
                    self.hosts().asks().withdraw(&asked.call);
                }
                if let Some(process) = state.process.clone() {
                    process.send(adapters::interrupt_request(&self.hosts().next_control()));
                }
                state.interrupted = state.turn_began.clone();
            }
        }
        self.published_hosted(&id).await
    }
}

/// A turn has begun, no interrupt was written to it yet, and a message of his is held behind it.
/// Otherwise his message went as a plain send.
fn cut_off_due(state: &State) -> bool {
    state.process.is_some()
        && matches!(state.turn, SessionTurn::Working { .. })
        && state.turn_began.is_some()
        && state.interrupted != state.turn_began
        && state.call_rows.holds_his_words()
}
