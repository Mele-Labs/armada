//! What Fleet does when a Session another Session's agent started leaves its start card, ends, or has
//! a pull request merged: it tells the one that started it. **So is an open question or approval of the child's**,
//! to the parent's agent only and once for each item, worded to answer it with `command_started_sessions` or to
//! leave it and say nothing to the person. **The item stays the child's own** for the person: no `linked` row
//! is written for it, and nothing reaches him through the parent.
//! `docs/concepts/session.md`, *Linked Sessions*.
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

use adapter_traits::{AgentHarness, Delivery, Vcs, WorkProduct};
use ipc::{Event, LinkedEvent, SessionLink, SessionRecord, SessionRow, WaitingItem, WaitingSource};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use crate::daemon::Fleet;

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

/// Whether an open item of a Job it started is one the parent may answer: a question the agent asked, or a
/// permission, a lapsed question or a plan awaiting approval. **The rest are the person's to look at**: his
/// start card, a walk, a sketch, a document, a choice of slot or of delivery, a reply that happens to end in a question.
fn asks_its_parent(source: WaitingSource) -> bool {
    matches!(source, WaitingSource::Agent | WaitingSource::AskCard | WaitingSource::LapsedAsk | WaitingSource::Permission | WaitingSource::Plan)
}

/// What the parent's agent is sent of an item: what the child asks, how to answer it, and that the person is
/// not written to about it.
fn ask_said(title: &str, child: &str, item: &WaitingItem) -> String {
    format!(
        "Linked Job \"{title}\" ({child}) is waiting on the person: \"{}\" (item {}). \
         If your brief or the plan already settles it, answer it with command_started_sessions, act `answer` or `approve`, \
         naming this Job and this item. If not, leave it: the person sees it on that Job's own row. \
         Do not write to the person about it, and do not send it to them again.",
        item.text.trim(),
        item.id,
    )
}

/// Start telling parents about the Sessions they follow. Production starts it beside the rail's, and a
/// test starts it itself.
pub fn keep_the_linked<H, V, W>(fleet: Arc<Fleet<H, V, W>>) -> JoinHandle<()>
where
    H: AgentHarness + Send + Sync + 'static,
    H::Error: std::error::Error + Send + Sync + 'static,
    V: Vcs + Delivery + Send + Sync + 'static,
    V::Error: std::error::Error + Send + Sync + 'static,
    V::CommitError: std::error::Error + Send + Sync + 'static,
    W: WorkProduct + Send + Sync + 'static,
    W::Error: std::error::Error + Send + Sync + 'static,
{
    let (tell, mut heard) = mpsc::unbounded_channel::<SessionRecord>();
    fleet.events().tap(move |event| {
        if let Event::SessionChanged(record) = event {
            if followed_by(record).is_some() {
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

impl<H, V, W> Fleet<H, V, W>
where
    H: AgentHarness + Send + Sync + 'static,
    H::Error: std::error::Error + Send + Sync + 'static,
    V: Vcs + Delivery + Send + Sync + 'static,
    V::Error: std::error::Error + Send + Sync + 'static,
    V::CommitError: std::error::Error + Send + Sync + 'static,
    W: WorkProduct + Send + Sync + 'static,
    W::Error: std::error::Error + Send + Sync + 'static,
{
    async fn linked_moved(self: &Arc<Self>, record: SessionRecord) {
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
        // What the child asks the person is told to the parent's agent once for each item: it answers what its brief
        // settles and leaves the rest, and the item stays the child's own for the person.
        if record.state != ipc::SessionState::Ended {
            for item in record.waiting_for.iter().filter(|item| asks_its_parent(item.source)) {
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

    /// A Job left its start card: its parent is told once, off the begin itself rather than the event
    /// tap, and published so its `held_child` item goes.
    pub(crate) async fn linked_started(self: &Arc<Self>, record: &SessionRecord) {
        let Some((parent, group)) = followed_by(record) else { return };
        let child = record.id.as_str().to_string();
        let title = record.title.clone().unwrap_or_else(|| child.clone());
        if self.linked_once(&child, "started", "").await {
            let said = linked_said(&title, &child, group.as_deref(), "started");
            self.linked_told(&parent, &child, &title, LinkedEvent::Started, said, None).await;
        }
        let _ = self.published_hosted(&parent).await;
    }

    /// Whether this is the first time `event` under `key` is seen for `child`, and keeps it.
    async fn linked_once(&self, child: &str, event: &str, key: &str) -> bool {
        let now = self.now();
        self.store().lock().await.keep_linked_told(child, event, key, &now).unwrap_or(false)
    }

    /// `replaces` is the Job `child` took the place of, on the row that tells of a hand.
    async fn linked_told(self: &Arc<Self>, parent: &str, child: &str, title: &str, event: LinkedEvent, text: String, replaces: Option<&str>) {
        let row = SessionRow::Linked {
            id: self.row_id(parent),
            at: self.instant(),
            session: SessionLink { id: ipc::SessionId::carried(child), title: title.to_string() },
            event,
            replaces: replaces.map(ipc::SessionId::carried),
        };
        let _ = self.told_news_by_fleet_as(parent, &text, row).await;
    }
}
