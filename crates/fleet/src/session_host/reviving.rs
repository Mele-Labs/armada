//! The turn a process died in, and the Fleet that starts it again.
//! `docs/concepts/session/a-job-fleet-hosts.md`, *What a restart does to a job*.

use std::sync::Arc;

use core_model::Timestamp;
use ipc::SessionRow;

use crate::daemon::Fleet;

/// What Fleet waits between two Jobs it starts at boot, so the Mac takes no burst.
const BOOT_START_GAP: std::time::Duration = if cfg!(any(test, feature = "test-support")) {
    std::time::Duration::from_millis(1)
} else {
    std::time::Duration::from_secs(5)
};

/// What a Job is told when Fleet starts its process again. Only the agent reads it: the thread
/// keeps a `restart` row in its place.
pub const CONTINUE: &str = "Continue where you left off. Your last turn was cut short, so a command or other action it started may have finished or may still be running. Before you repeat one that changes state, confirm it did not take effect and is not still running; if you cannot tell, say so instead of repeating it.";

/// How many restarts a turn may have inside [`CONTINUATION_LOOP_WINDOW`] before Fleet stops.
pub const MAX_CONTINUATION_CHAIN: u32 = 3;

/// How far back a restart still counts towards [`MAX_CONTINUATION_CHAIN`].
pub const CONTINUATION_LOOP_WINDOW: std::time::Duration = std::time::Duration::from_secs(5 * 60);

/// The restarts in `restarts` that came inside the window before `now`.
fn restarts_in_window(restarts: &[String], now: &Timestamp) -> u32 {
    let Some(now) = now.epoch_millis() else { return 0 };
    let from = now - CONTINUATION_LOOP_WINDOW.as_millis() as i64;
    let recent = restarts
        .iter()
        .filter_map(|at| Timestamp::from_rfc3339(at.as_str()).epoch_millis())
        .filter(|at| *at >= from)
        .count();
    u32::try_from(recent).unwrap_or(u32::MAX)
}

impl Fleet {
    /// A turn began: keep it open until it ends or its process is found dead. A store that will
    /// not keep it fails nothing, as with [`Self::kept_restart`].
    pub async fn turn_opened(&self, id: &str, at: &str) {
        // A repair still running is for a stop this turn ends.
        self.repairs().stop(id);
        let mut store = self.store().lock().await;
        let _ = store.turn_opened(id, at);
        let _ = store.clear_repair(id);
    }

    /// The turn stopped counting as open without a death: it finished, or was stopped, paused or closed.
    pub async fn turn_closed(&self, id: &str) {
        let _ = self.store().lock().await.turn_closed(id);
    }

    /// The process of a Job ended with a turn open. **Started again with a continue the thread does
    /// not show**, up to [`MAX_CONTINUATION_CHAIN`] times inside [`CONTINUATION_LOOP_WINDOW`]; past
    /// that the turn is stopped and the row says so. Whether the process was started.
    pub async fn died_with_a_turn_open(self: &Arc<Self>, id: &str) -> bool {
        if self.kept_from_starting(id).await {
            return false;
        }
        let now = self.now();
        let at = now.as_str().to_string();
        let turn = self.store().lock().await.turn_ended_dead(id, &at);
        let _ = self.published_hosted(id).await;
        let Ok(turn) = turn else { return false };
        let chain = restarts_in_window(&turn.restarts, &now);
        if chain >= MAX_CONTINUATION_CHAIN {
            let _ = self.store().lock().await.turn_stopped(id, &at);
            let row = SessionRow::Restart { id: self.row_id(id), at: self.instant(), stopped_after: Some(chain) };
            self.row_put(id, row).await;
            let _ = self.published_hosted(id).await;
            return false;
        }
        let _ = self.store().lock().await.turn_started_again(id, &at);
        self.kept_restart(id, "started_again", None).await;
        let row = SessionRow::Restart { id: self.row_id(id), at: self.instant(), stopped_after: None };
        let told = self.told_of_a_death(id, CONTINUE, row).await.unwrap_or(false);
        if !told {
            let _ = self.store().lock().await.turn_stopped(id, &at);
            let _ = self.published_hosted(id).await;
        }
        told
    }

    /// Whether nothing may start this Job by itself, in which case its open turn is closed. A limit's
    /// own wake starts a Job held for one, only the person's Resume lifts a pause, and a snoozed Job
    /// or one that claimed done waits for him too.
    async fn kept_from_starting(&self, id: &str) -> bool {
        let Ok((session, hosting)) = self.session_and_hosting(id).await else {
            return true;
        };
        let (held_for_a_limit, snoozed, claimed_done) = {
            let store = self.store().lock().await;
            (
                matches!(store.session_limit(id), Ok(Some(_))),
                matches!(store.session_snooze(id), Ok(Some(_))),
                matches!(store.done_claim(id), Ok(Some(_))),
            )
        };
        let kept = session.state == store::SessionState::Ended
            || hosting.paused_at.is_some()
            || hosting.start_held
            || held_for_a_limit
            || snoozed
            || claimed_done;
        if kept {
            self.turn_closed(id).await;
        }
        kept
    }

    /// Start again the Jobs whose turn was open when their process was lost with Fleet down.
    /// **Called once at boot**, after the loops that move Jobs are running.
    pub async fn open_turns_started(self: &Arc<Self>) {
        // A repair does not outlive the Fleet that read it, so one left open is over, and its slot is back.
        self.open_repair_slots_given_back().await;
        let at = self.now().as_str().to_string();
        let _ = self.store().lock().await.end_open_repairs(&at);
        let rows = self.store().lock().await.open_turns().unwrap_or_default();
        let mut started_one = false;
        for row in rows {
            // Stopped after its chain of restarts: the row has it, and it says nothing twice.
            if super::stopping::restart_spent(&row) {
                continue;
            }
            let id = row.session_id;
            // Reattached: its process is there, and its own events say how the turn ended.
            if self.hosts().of(&id).state().process.is_some() {
                continue;
            }
            if self.kept_from_starting(&id).await {
                continue;
            }
            self.kept_restart(&id, "ended", Some("the job's process was gone when Fleet came back"))
                .await;
            if started_one {
                tokio::time::sleep(BOOT_START_GAP).await;
            }
            started_one = self.died_with_a_turn_open(&id).await;
        }
    }
}
