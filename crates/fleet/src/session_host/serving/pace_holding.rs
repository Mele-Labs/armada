//! While the week runs ahead of its pace, the lowest Jobs are not started by Fleet. A word Fleet
//! would start a turn with is held for each of them, the way a Job the plan's limit stopped is, and
//! told when the week is back on pace or at its reset. `docs/concepts/machine.md`, *Fleet paces the week*.
//!
//! **Only what Fleet starts is held.** A turn the person starts, by a message, a press or an answer,
//! never passes through here (`Notice::answers_a_person` names the words that answer one), and a
//! turn already running is never cut: holding is not telling, so a running Job reads on.

use config::settings::{self as keys};

use super::*;
use crate::session_host::pacing::Terms;

impl Fleet {
    /// The settings the pace reads, as they are now.
    fn pace_terms(&self) -> Terms {
        let settings = self.machine_settings().now();
        Terms {
            share: u32::try_from(settings.get(keys::PLAN_PACE_SHARE)).unwrap_or(100),
            margin: u32::try_from(settings.get(keys::PLAN_PACE_MARGIN)).unwrap_or(0),
        }
    }

    /// Work the pace out again from the window held, the settings and the clock. `Some` of the reading
    /// where it moved. **Time passing moves it**, so the notice loop asks on every tick.
    pub fn pace_judged(&self) -> Option<ipc::PlanUsage> {
        self.hosts().pace_judged(self.now().epoch_millis(), self.pace_terms())
    }

    /// Whether `session` is one of the lowest Jobs: every one but the prioritised Job and the Job he
    /// has on screen, and only a Job on the machine's own agent, whose turns spend this window.
    pub(super) async fn pace_lowest(&self, session: &str) -> bool {
        if self.hosts().on_screen.now(session) || self.prioritised_session_id().await.as_deref() == Some(session) {
            return false;
        }
        let hosting = self.store().lock().await.hosting(session).ok().flatten();
        hosting.is_none_or(|hosting| hosting.harness.as_deref().is_none_or(str::is_empty))
    }

    /// Whether `notice` waits for `session` while the week is ahead of its pace.
    pub(super) async fn pace_holds(&self, session: &str, notice: ipc::Notice) -> bool {
        !notice.answers_a_person() && self.hosts().pace_ahead().is_some() && self.pace_lowest(session).await
    }

    /// Hold `text` for `session` until the week is back on pace, and draw its row held.
    pub(super) async fn held_for_pace(&self, session: &str, text: &str, news: bool, notice: ipc::Notice) {
        self.held_for_limit(session, text, news, notice).await;
        let _ = self.published_hosted(session).await;
    }

    /// What a Job's row says it is held for: the week is ahead and a notice waits for it, with when
    /// the week is back on pace. Read with the store the row is built from.
    pub fn pace_held_of(&self, store: &store::Store, session: &str) -> Option<ipc::PaceHeld> {
        let pace = self.hosts().pace_ahead()?;
        store.holds_notices(session).ok()?.then_some(ipc::PaceHeld { resumes_at: pace.back_on_pace_at, at_reset: pace.at_reset })
    }

    /// Judge the pace on a tick: publish the reading where it moved, and draw again the rows of the Jobs
    /// a notice is held for where the week went ahead or came back, since their rows say so.
    pub async fn pace_ticked(self: &Arc<Self>) {
        let was_ahead = self.hosts().pace_ahead().is_some();
        let Some(usage) = self.pace_judged() else {
            return;
        };
        let ahead = usage.pace.as_ref().is_some_and(|pace| pace.ahead);
        self.publish(ipc::Event::PlanUsageChanged(usage));
        let Ok(held) = self.store().lock().await.sessions_holding_notices() else {
            return;
        };
        if ahead || was_ahead {
            for session in held {
                let _ = self.published_hosted(&session).await;
            }
        }
    }
}
