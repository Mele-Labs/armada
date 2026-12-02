//! The decision pass's own state and what it reads and keeps: what one repository's pass carries,
//! asking the helper, and putting an answer on record. `docs/concepts/autopilot.md`.
//!
//! **A kind that is checked is answered, a kind that is not waits, and destructive always waits.**
//! Each answer is one fresh call ([`super::deciding`]) that names a way and says it is sure; anything
//! else leaves the item with the person, and an item already left is not asked about again until it
//! changes. Only while the Autopilot is running: paused or stopped answers nothing. The pass itself,
//! which reads the Jobs and answers them, is Fleet's.

use std::collections::BTreeSet;

use ipc::{AutopilotDecision, WaitingItem};
use store::{KeptAutopilot, KeptDecision, WriteError};

use super::bounds::State;
use super::deciding::{decided, Deciding, NotDecided, Reading};
use super::destructive::destructive_text;
use super::wire::decision_word;
use super::{Asking, AutopilotBook, Remembered};

/// What one repository's pass carries.
pub struct Helping {
    pub kept: KeptAutopilot,
    pub kinds: BTreeSet<AutopilotDecision>,
    pub asking: Asking,
    pub earlier: Vec<KeptDecision>,
    pub calls: usize,
}

/// One Job's waiting items, with its name.
pub struct Job {
    pub id: String,
    pub who: String,
    pub items: Vec<WaitingItem>,
}

impl AutopilotBook {
    /// Ask the helper, unless this decision was left as it stands or it is resting after a failure.
    /// **A way is returned only where it was sure**, and it is read for destructive words again.
    /// `memory` is what the passes remember, which Fleet holds beside its issue lists.
    pub async fn helper_says(
        &self,
        memory: &Remembered,
        helping: &mut Helping,
        id: &str,
        deciding: &Deciding,
    ) -> Option<(usize, String)> {
        let what = format!("{}\n{:?}\n{:?}", deciding.subject, deciding.detail, deciding.ways);
        let key = format!("decisions:{}", helping.kept.manifest_id);
        let now_ms = self.ctx.now().epoch_millis().unwrap_or_default();
        if helping.calls == 0 || memory.left_as_it_is(id, &what) || memory.picker_resting(&key, now_ms) {
            return None;
        }
        helping.calls -= 1;
        let read = decided(&helping.kept.instruction, deciding, &helping.earlier, &helping.asking).await;
        // A Pause or a Stop pressed while the call was out wins over its answer.
        if !self.still_running(&helping.kept).await.unwrap_or(false) {
            return None;
        }
        match read {
            Ok(Reading::Answer { way, because }) if !destructive_text(&deciding.ways[way]) => {
                memory.picker_answered(&key);
                Some((way, because))
            }
            Ok(_) | Err(NotDecided::Unreadable { .. }) => {
                memory.picker_answered(&key);
                memory.leave(id, what);
                None
            }
            Err(NotDecided::Call(_)) => {
                memory.picker_failed(&key, now_ms);
                None
            }
        }
    }

    /// Whether the run `kept` names is still the repository's, and running.
    pub async fn still_running(&self, kept: &KeptAutopilot) -> Result<bool, WriteError> {
        let now = self.ctx.store().lock().await.autopilot(&kept.manifest_id)?;
        Ok(now.is_some_and(|now| {
            now.run_id == kept.run_id && State::from_stored(&now.state) == Some(State::Running)
        }))
    }

    pub async fn decision_kept(&self, id: &str) -> bool {
        self.ctx.store().lock().await.autopilot_decision(id).ok().flatten().is_some()
    }

    /// Put an answer on record. **Left once**: an id already there changes nothing. Answers whether
    /// it was new, for Fleet to tell the people who review them.
    pub async fn decision_kept_as(
        &self,
        helping: &Helping,
        id: &str,
        session: Option<&str>,
        who: &str,
        kind: AutopilotDecision,
        asked: String,
        chose: &str,
        because: String,
    ) -> bool {
        let one = KeptDecision {
            id: id.to_string(),
            manifest_id: helping.kept.manifest_id.clone(),
            session_id: session.map(str::to_string),
            who: who.to_string(),
            kind: decision_word(kind).to_string(),
            asked,
            chose: chose.to_string(),
            because,
            at: self.ctx.now().as_str().to_string(),
            reviewed: false,
            corrected: None,
        };
        self.ctx.store().lock().await.add_autopilot_decision(&one).unwrap_or(false)
    }
}

/// Whether the item has waited out `grace`, so an agent could carry on by itself first.
pub fn waited_out(item: &WaitingItem, now: Option<i64>, grace: std::time::Duration) -> bool {
    let since = core_model::Timestamp::from_rfc3339(item.since.as_str()).epoch_millis();
    now.zip(since).is_some_and(|(now, since)| now.saturating_sub(since) >= grace.as_millis() as i64)
}
