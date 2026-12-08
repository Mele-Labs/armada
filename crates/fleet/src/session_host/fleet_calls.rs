//! A notice a Fleet mod's rule says to call: told to the Session as it always is, and raised on the
//! Job's Needs you list for the person. `docs/concepts/mods.md`, *fleet.toml*.
//!
//! **Derived from the store's call on every read**, so a restart keeps it; dismissing it keeps its id
//! among the dismissed, as for every item Fleet derives, and tells the agent nothing.

use ipc::{Instant, WaitingAct, WaitingActKind, WaitingItem, WaitingSource};

use crate::daemon::Fleet;

/// The item a call is on the Needs you list: the words the Session was told, and the Job to open. A stuck
/// merge queue's names its repository instead, so the row offers what main's merge card does.
pub fn call_item(call: &store::KeptCall) -> WaitingItem {
    let act = match call.notice.strip_prefix(crate::queue_watch::NOTICE) {
        Some(root) => WaitingAct { kind: WaitingActKind::QueueStuck, target: root.to_string(), on: None },
        None => WaitingAct { kind: WaitingActKind::Message, target: call.session_id.clone(), on: None },
    };
    WaitingItem {
        order: 0,
        why: String::new(),
        approves: false,
        id: call.id.clone(),
        text: call.text.clone(),
        since: Instant::carried(&call.raised_at),
        source: WaitingSource::FleetCall,
        act: Some(act),
        options: Vec::new(),
        steps: Vec::new(),
        place: None,
        confirmed: false,
        holders: Vec::new(),
        creating_since: None,
        create_refused: None,
        artifact: None,
        goal_met: None,
        done: None,
        quiz: None,
        read: None,
        about_jobs: Vec::new(),
        area: None,
        check_leftovers: None,
        check_ask: None,
        first_mate: None,
    }
}

impl Fleet {
    /// Raise `notice`, as the Session was told it in `text`, on the Session's Needs you list.
    pub async fn call_raised(&self, session: &str, notice: ipc::Notice, text: &str) {
        let at = self.now().as_str().to_string();
        let kept = self.store().lock().await.keep_call(session, notice.word(), text.trim(), &at);
        if kept.is_ok() {
            let _ = self.published_hosted(session).await;
        }
    }
}
