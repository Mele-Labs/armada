//! A project's first mate pausing and resuming its Jobs. **Its pause waits for the Job's turn to end**, as a wait's does
//! (`live_waits`): to stop a runaway Job at once it ends the turn first with `stop_session`. **Its Resume lifts only a
//! pause it made**, kept in `first_mate_pauses`; a pause the person made needs his Resume, and any Resume drops the
//! first mate's mark. `.armada/documents/first-mate.html`, *What Fleet does*.

use std::sync::Arc;

use api::Refusal;
use ipc::{PauseSession, ResumeSession, SessionRecord, WireError};
use store::KeptFirstMatePause;

use super::pausing::SESSION_NOT_PAUSABLE;
use crate::daemon::Fleet;

/// The refusal of the first mate's Resume on a pause it did not make.
pub const NOT_ITS_PAUSE: &str = "fleet.not_the_first_mates_pause";

/// What a Job is told when the first mate's pause lands.
const PAUSED: &str = "Paused by the first mate. It resumes you when it is time.";

impl Fleet {
    /// The project's session making this call, where it is one: the first mate acting on a Job, not the person.
    pub(crate) fn first_mate_asking(&self) -> Option<String> {
        api::asking().and_then(|caller| self.session_holding(&caller)).filter(|id| self.session_is_the_operator(id))
    }

    /// `pause_session` as the first mate asks it: kept, and made where the Job's turn is over. **Refused, nothing
    /// changes** for an ended Job, one already paused, or one with a walk open.
    pub(crate) async fn first_mate_paused(&self, asked: PauseSession) -> Result<SessionRecord, Refusal> {
        let id = asked.session_id.as_str().to_string();
        let (session, hosting) = self.session_and_hosting(&id).await?;
        let refused = |said: String| Refusal::IllegalMove(WireError::raised(SESSION_NOT_PAUSABLE, said, self.run_id()));
        if session.state == store::SessionState::Ended {
            return Err(refused(format!("job {id} has ended, and is not paused")));
        }
        if hosting.paused_at.is_some() {
            return Err(refused(format!("job {id} is already paused")));
        }
        if self.walk_open(&id).await.is_some() {
            return Err(refused(format!("a walk of job {id} is open, and he is looking at it. Pause it once the walk ends")));
        }
        let pause = KeptFirstMatePause { session_id: id.clone(), asked_at: self.now().as_str().to_string(), paused_at: None };
        self.store().lock().await.keep_first_mate_pause(&pause).map_err(|why| self.ledger_fault(why))?;
        self.first_mate_pause_due(&id).await;
        self.published_hosted(&id).await
    }

    /// [`Self::first_mate_pause_due`] on a task of its own, so the turn's end goes on.
    pub fn first_mate_pause_due_apart(self: &Arc<Self>, id: &str) {
        let (fleet, id) = (Arc::clone(self), id.to_string());
        tokio::spawn(async move { Box::pin(fleet.first_mate_pause_due(&id)).await });
    }

    /// Pause the Job for the first mate, **where its turn is over** and nothing it started still runs. A walk opened
    /// since the ask holds it until a turn ends after the walk.
    pub async fn first_mate_pause_due(&self, id: &str) {
        let (pause, paused) = {
            let store = self.store().lock().await;
            let Some(pause) = store.first_mate_pause(id).ok().flatten() else { return };
            (pause, store.hosting(id).ok().flatten().is_some_and(|one| one.paused_at.is_some()))
        };
        if paused || pause.paused_at.is_some() {
            return;
        }
        let between = {
            let runtime = self.hosts().of(id);
            let state = runtime.state();
            matches!(state.turn, ipc::SessionTurn::Idle) && state.queued == 0 && state.unstarted.is_empty() && state.asked.is_none() && state.moving.is_none() && state.to_mac.is_none()
        };
        if !between || self.work_beyond_the_turn(id).await || self.walk_open(id).await.is_some() {
            return;
        }
        if let Err(why) = self.session_paused(PauseSession { session_id: ipc::SessionId::carried(id) }).await {
            self.session_warned(id, "the job was not paused for the first mate", format!("{why:?}"));
            return;
        }
        let paused_at = {
            let mut store = self.store().lock().await;
            let paused_at = store.hosting(id).ok().flatten().and_then(|one| one.paused_at);
            // Dropped while the pause was made: the pause is not the first mate's.
            if store.first_mate_pause(id).ok().flatten().is_some_and(|now| now.asked_at == pause.asked_at) {
                let _ = store.keep_first_mate_pause(&KeptFirstMatePause { paused_at: paused_at.clone(), ..pause });
            }
            paused_at
        };
        if paused_at.is_some() {
            self.fleet_note(id, PAUSED.to_string()).await;
        }
        let _ = self.published_hosted(id).await;
    }

    /// `resume_session` as the first mate asks it: a pause still waiting for the turn is called off, and one it made is
    /// lifted. **Refused, nothing changes**, on any other pause: the person's needs his Resume, and a wait's lifts when
    /// the wait is met or cleared.
    pub(crate) async fn first_mate_resumed(self: &Arc<Self>, asked: ResumeSession) -> Result<SessionRecord, Refusal> {
        let id = asked.session_id.as_str().to_string();
        let (_, hosting) = self.session_and_hosting(&id).await?;
        let pause = self.store().lock().await.first_mate_pause(&id).map_err(|why| self.ledger_fault(why))?;
        match (pause, hosting.paused_at) {
            (Some(pause), _) if pause.paused_at.is_none() => {
                self.store().lock().await.drop_first_mate_pause(&id).map_err(|why| self.ledger_fault(why))?;
                self.published_hosted(&id).await
            }
            (Some(pause), Some(now)) if pause.paused_at.as_deref() == Some(now.as_str()) => self.session_resumed(asked).await,
            _ => Err(Refusal::IllegalMove(WireError::raised(
                NOT_ITS_PAUSE,
                format!("job {id} was not paused by you: only the person's Resume lifts a pause he made, and a wait's pause lifts when the wait is met or cleared"),
                self.run_id(),
            ))),
        }
    }

    /// Any Resume of a Job, or its end: the first mate's mark on it goes.
    pub async fn first_mate_pause_let_go(&self, id: &str) {
        let _ = self.store().lock().await.drop_first_mate_pause(id);
    }
}
