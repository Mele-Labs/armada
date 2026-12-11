//! A notice that only informs starts no turn for an idle Job. **A turn re-reads the whole context**, which
//! for a long-lived Job is the dearest thing Fleet does, and "a standing rule was set" asks nothing of it now.
//! The words go on the thread now and are read at the head of the Job's next turn, whatever starts it.

use super::telling::Reach;
use super::*;

impl Fleet {
    /// [`Self::told_news_by_fleet`] for a word the Job needs but that asks nothing of it now: a standing rule, a
    /// hold, how he works, its builds held, how its work is delivered, a wire change in the queue, a write clash,
    /// a claim. **While the Job is idle the thread keeps it and no turn starts**; while a turn runs it is written
    /// ahead of it as any news is, which costs nothing more. A person's `call` rule raises it on Needs you as well.
    pub async fn told_informing_by_fleet(
        self: &Arc<Self>,
        session: &str,
        text: &str,
        notice: ipc::Notice,
    ) -> Result<bool, Refusal> {
        self.noticed_as(session, text, true, Reach::Informs, notice).await.map(Told::settled)
    }

    /// Keep `text` for the Job's next turn where the Job is idle and Fleet hosts it. `Ok(false)` where a turn
    /// is running, or the Job cannot be written to now, and the caller sends it as it always did.
    pub(super) async fn informing_held(&self, session: &str, text: &str, notice: ipc::Notice) -> Result<bool, Refusal> {
        if self.terminal_session(session).await?.is_some() {
            return Ok(false);
        }
        let (held, hosting) = self.session_and_hosting(session).await?;
        let waits = self.store().lock().await.wait_of(session).ok().flatten().is_some_and(|wait| wait.started_at.is_none());
        if held.state == store::SessionState::Ended || hosting.paused_at.is_some() || waits {
            return Ok(false);
        }
        let row = self.written_row(session, &Written::Noticed(notice), text.trim(), &[], &[], &[]);
        {
            let runtime = self.hosts().of(session);
            let mut state = runtime.state();
            if matches!(state.turn, SessionTurn::Working { .. }) {
                return Ok(false);
            }
            state.news_held.push(text.trim().to_string());
        }
        self.row_put(session, row).await;
        Ok(true)
    }

    /// What was held for `session` while it was idle, as the lines that open its turn.
    pub(super) fn informing_taken(&self, session: &str) -> Option<String> {
        let held = std::mem::take(&mut self.hosts().of(session).state().news_held);
        (!held.is_empty()).then(|| format!("Fleet's news while you were idle, which asks nothing of you:\n{}", held.join("\n")))
    }
}
