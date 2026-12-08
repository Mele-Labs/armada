//! A notice to a Job the plan's limit stopped is held, and told when the Job is back.
//! `docs/concepts/session/a-job-that-hit-the-plans-limit.md`.
//!
//! **Held in the store**, so a Fleet that restarts while a Job waits out its limit still tells it.
//! **Back is the hold let go**: Fleet woke it, it took a turn, or it ended.

use super::*;

impl Fleet {
    /// Whether `session` is held for the plan's limit and not yet back.
    pub(super) async fn out_of_usage(&self, session: &str) -> bool {
        matches!(self.store().lock().await.session_limit(session), Ok(Some(_)))
    }

    /// Whether `notice` waits for `session` to be back. **The wake is the one that does not**: it is
    /// what brings the Job back.
    pub(super) async fn limit_holds(&self, session: &str, notice: ipc::Notice) -> bool {
        notice != ipc::Notice::LimitWake && self.out_of_usage(session).await
    }

    /// Hold `text` for `session` until it is back.
    pub(super) async fn held_for_limit(&self, session: &str, text: &str, news: bool, notice: ipc::Notice) {
        let held = store::KeptHeldNotice { notice: notice.word().to_string(), text: text.to_string(), news };
        let now = self.now();
        let _ = self.store().lock().await.hold_notice(session, &held, now.as_str());
    }

    /// Tell each Job that is back what was held for it, the first held first, through the gate every
    /// notice passes. **A tick of the notice loop calls it**, after the wakes. A Job that cannot be told
    /// then loses what was held, as a batch's does: its caller was told it was handled.
    pub async fn held_notices_told(self: &Arc<Self>) {
        let Ok(sessions) = self.store().lock().await.sessions_holding_notices() else {
            return;
        };
        for session in sessions {
            if self.out_of_usage(&session).await {
                continue;
            }
            // A notice that waits for the week to come back on pace is told when it has, not before.
            if self.hosts().pace_ahead().is_some() && self.pace_lowest(&session).await {
                continue;
            }
            let Ok(held) = self.store().lock().await.take_held_notices(&session) else {
                continue;
            };
            for one in held {
                let Some(notice) = ipc::Notice::of_word(&one.notice) else {
                    continue;
                };
                let _ = self.noticed(&session, &one.text, one.news, notice).await;
            }
        }
    }
}
