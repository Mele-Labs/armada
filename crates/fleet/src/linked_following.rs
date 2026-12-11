//! What Fleet does when a Session another Session's agent started leaves its start card, ends, or has
//! a pull request merged: it tells the one that started it. **So is each question or approval the child asks its parent
//! first** (`SessionRecord::with_parent`), to the parent's agent only and once for each item, worded to answer it with
//! `command_started_sessions` or pass it up to the person. **The item stays the child's own**: no `linked` row is
//! written for it, and passed up it waits on him on the child's row, never through the parent.
//! `docs/concepts/session.md`, *Linked Sessions*. **What a project's first mate holds first is told here too**, to the first
//! mate, whoever started the Job (`project_session::channel`).
//!
//! **The parent is told in two places at once.** Its agent is sent a message that wakes it, and its
//! thread keeps a `linked` row where it happened, which Bridge draws as the press that opens the
//! child. A notice is news that asks the agent for nothing, so it leaves the agent's `all_done`
//! standing. **Each is told once**: `done` and `merged` are kept in the store, so a restart does not
//! tell them again.
//!
//! **Merged is the forge's word**, read as `after_following` reads it: a `pr` row the mod spent while
//! its detail still says open is not a merge. A `merged` kept off such a row is forgotten at start.
//!
//! Every Session with a `started_by` row is followed, whether or not it was handed a plan group. **A
//! Job handed on for context passes that row to its successor** (`session_host::replacing`), so its
//! end is told as handed on, and the successor is followed from there.

use std::sync::Arc;

use ipc::{Event, LinkedEvent, SessionLink, SessionRecord, SessionRow, WaitingItem};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use crate::daemon::Fleet;

/// The event an item a Job passed up to the person is kept under, keyed by the item's id: it stays his.
pub const PASSED_UP: &str = "passed_up";

/// The parent of a Session, from its `started_by` row, and the group it was handed.
fn followed_by(record: &SessionRecord) -> Option<(String, Option<String>)> {
    let link = record.attachments.iter().find(|one| one.kind == "started_by")?;
    Some((link.target.clone(), link.detail.get(crate::session_host::linking::GROUP).cloned()))
}

/// What the parent's agent is sent: `Linked Job "<title>" (<id>) <what>.`, and the plan group after it.
fn linked_said(title: &str, child: &str, group: Option<&str>, what: &str) -> String {
    let group = group.map(|one| format!(" Plan group: {one}.")).unwrap_or_default();
    format!("Linked Job \"{title}\" ({child}) {what}.{group}")
}

/// What the parent's agent is sent of an item held for it: what the child asks, and the three ways to settle it.
fn ask_said(title: &str, child: &str, item: &WaitingItem) -> String {
    format!(
        "Linked Job \"{title}\" ({child}) asks you first: \"{}\" (item {}). The person does not see it. \
         If your brief or the plan settles it, answer it with command_started_jobs, act `answer`, or `approve` for an approval or a plan, \
         naming this Job and this item. If it is truly the person's to decide, act `pass_up`: the same item waits on him on that Job's row. \
         Do not write to the person about it.",
        item.text.trim(),
        item.id,
    )
}

/// Start telling parents about the Sessions they follow. Production starts it beside the rail's, and a
/// test starts it itself.
pub fn keep_the_linked(fleet: Arc<Fleet>) -> JoinHandle<()> {
    let (tell, mut heard) = mpsc::unbounded_channel::<SessionRecord>();
    fleet.events().tap(move |event| {
        if let Event::SessionChanged(record) = event {
            if followed_by(record).is_some() || !record.with_first_mate.is_empty() {
                let _ = tell.send(record.clone());
            }
        }
    });
    tokio::spawn(async move {
        let _ = fleet.store().lock().await.forget_linked_merged_misread();
        while let Some(record) = heard.recv().await {
            fleet.linked_moved(record).await;
        }
    })
}

impl Fleet {
    async fn linked_moved(self: &Arc<Self>, record: SessionRecord) {
        // What a project's first mate holds is told to it whether or not another Job started this one.
        self.first_mate_told(&record).await;
        let Some((parent, group)) = followed_by(&record) else { return };
        let child = record.id.as_str().to_string();
        let title = record.title.clone().unwrap_or_else(|| child.clone());
        let said = |what: &str| linked_said(&title, &child, group.as_deref(), what);
        if record.state == ipc::SessionState::Ended && self.linked_once(&child, "done", "").await {
            // A Job handed on for context ends with its work carried on: the row opens the successor.
            match record.attachments.iter().find(|one| one.kind == crate::session_host::replacing::REPLACED_BY) {
                Some(next) => {
                    let what = format!("was handed on to a new Job ({}) for context", next.target);
                    self.linked_told(&parent, &next.target, &title, LinkedEvent::Started, said(&what), Some(&child)).await;
                }
                None => self.linked_told(&parent, &child, &title, LinkedEvent::Done, said("ended"), None).await,
            }
        }
        // What the child asks its parent first is told to the parent's agent once for each item: it answers what its brief
        // settles and passes the rest up to the person, on the child's own row.
        if record.state != ipc::SessionState::Ended {
            for item in &record.with_parent {
                if self.linked_once(&child, "asked", &item.id).await {
                    let _ = self.told_of_a_linked_ask(&parent, &ask_said(&title, &child, item)).await;
                }
            }
        }
        for pull in record.attachments.iter().filter(|one| one.kind == "pr" && crate::after_following::merged(one)) {
            if self.linked_once(&child, "merged", &pull.target).await {
                self.linked_told(&parent, &child, &title, LinkedEvent::Merged, said(&format!("had its pull request #{} merged", pull.target)), None).await;
            }
        }
    }

    /// A Job left its start card: a row on its parent's thread once, waking nothing (owner, 10 Dec 2026), off the
    /// begin itself rather than the event tap, and published so its `held_child` item goes.
    pub async fn linked_started(self: &Arc<Self>, record: &SessionRecord) {
        let Some((parent, _)) = followed_by(record) else { return };
        let child = record.id.as_str().to_string();
        let title = record.title.clone().unwrap_or_else(|| child.clone());
        if self.linked_once(&child, "started", "").await {
            self.row_put(&parent, self.linked_row(&parent, &child, &title, LinkedEvent::Started, None)).await;
        }
        let _ = self.published_hosted(&parent).await;
    }

    /// Whether this is the first time `event` under `key` is seen for `child`, and keeps it.
    async fn linked_once(&self, child: &str, event: &str, key: &str) -> bool {
        let now = self.now();
        self.store().lock().await.keep_linked_told(child, event, key, &now).unwrap_or(false)
    }

    async fn linked_told(self: &Arc<Self>, parent: &str, child: &str, title: &str, event: LinkedEvent, text: String, replaces: Option<&str>) {
        let row = self.linked_row(parent, child, title, event, replaces);
        let _ = self.told_news_by_fleet_as(parent, &text, row).await;
    }

    /// `replaces` is the Job `child` took the place of, on the row that tells of a hand.
    fn linked_row(&self, parent: &str, child: &str, title: &str, event: LinkedEvent, replaces: Option<&str>) -> SessionRow {
        SessionRow::Linked {
            id: self.row_id(parent),
            at: self.instant(),
            session: SessionLink { id: ipc::SessionId::carried(child), title: title.to_string() },
            event,
            replaces: replaces.map(ipc::SessionId::carried),
        }
    }
}
