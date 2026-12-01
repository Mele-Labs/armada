//! The claim, written before the code: **every revision Fleet keeps of a page a Job wrote under
//! `.armada/documents/` is put to the person, read off the kept page and never off the tool call, and
//! waits in Needs you as `document:<path>` until he answers it. Approve or a note sent back reaches the
//! Job as his message and settles that revision; a new revision asks again, and only the newest revision
//! can be answered.** `crates/ipc/operations/answer_document.toml`.

use std::collections::BTreeMap;
use std::sync::Arc;

use adapter_traits::{CallDetail, DroneEvent};
use api::{HostedSessions, Refusal, Sessions};
use ipc::{AnswerDocument, Attachment, DocumentHow, SessionId, SessionRecord, SessionRow, SessionVoice, WaitingSource};

use crate::session_host::{eventually, rig_placing, Rig};
use fleet::test_support::tmp::TempDir;
use fleet::session_host::document_answers::approved_on_newest;

pub const TITLE: &str = "Lease expiry";
/// The question Fleet words for the page, which titles its item.
pub const ASKED: &str = "Approve \"Lease expiry\"?";

pub fn page(body: &str) -> String {
    format!(r#"<html><head><title>{TITLE}</title><meta name="armada-review" content="approve"></head><body><p>{body}</p></body></html>"#)
}

/// A page written by the Job's Write call, which the tool answered.
pub async fn written(rig: &Rig, file: &std::path::Path, body: &str, call: &str) {
    std::fs::write(file, page(body)).unwrap();
    rig.stand_in.says(
        0,
        vec![
            DroneEvent::Called { tool: "Write".into(), call: call.into(), detail: CallDetail::of(&format!("{} +3", file.display())) },
            DroneEvent::Answered { call: call.into(), failed: false },
        ],
    );
}

pub async fn record_of(rig: &Rig, id: &SessionId) -> SessionRecord {
    let listed = rig.fleet.list_sessions(None, None, None).await.unwrap().sessions;
    listed.into_iter().find(|one| &one.id == id).expect("listed")
}

pub fn the_document<'a>(record: &'a SessionRecord, path: &str) -> Option<&'a Attachment> {
    record.attachments.iter().find(|one| one.kind == "artifact" && one.target == path)
}

pub async fn revision_kept(rig: &Rig, id: &SessionId, path: &str, revision: &str) {
    eventually(|| async {
        the_document(&record_of(rig, id).await, path).and_then(|one| one.detail.get("revision")).map(String::as_str) == Some(revision)
    })
    .await;
}

pub fn waits(record: &SessionRecord) -> Vec<(&str, &str, WaitingSource)> {
    record.waiting_for.iter().map(|one| (one.id.as_str(), one.text.as_str(), one.source)).collect()
}

pub fn sent(rows: &[SessionRow]) -> Vec<String> {
    rows.iter()
        .filter_map(|row| match row {
            SessionRow::Message { from: SessionVoice::You, text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

pub fn answer(id: &SessionId, path: &str, revision: &str, how: DocumentHow, words: Option<&str>) -> AnswerDocument {
    AnswerDocument {
        session_id: id.clone(),
        document: format!("document:{path}"),
        revision: revision.into(),
        how,
        words: words.map(str::to_string),
        extras: Default::default(),
    }
}

/// A Job that wrote one page, kept as its first revision, and the page's file and its id: Fleet's copy.
pub async fn one_page(rig: &Rig) -> (SessionId, TempDir, std::path::PathBuf, String) {
    let id = rig.start().await;
    rig.send(&id, "write it up").await;
    rig.stand_in.init(0);
    let work = TempDir::new();
    let file = work.path().join(".armada/documents/lease.html");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let path = rig.fleet.page_home(id.as_str(), &file.to_string_lossy());
    written(rig, &file, "first", "toolu_1").await;
    revision_kept(rig, &id, &path, "1").await;
    (id, work, file, path)
}

pub async fn plan_of(rig: &Rig, id: &SessionId) -> ipc::SessionPlan {
    Arc::clone(&rig.fleet).get_session(id.clone()).await.unwrap().session.plan.expect("a plan")
}

pub async fn plan_recorded(rig: &Rig, id: &SessionId) {
    let plan = ipc::RecordPlan {
        headline: None,
        you_see: None,
        sketches: Vec::new(),
        summary: "You get a plan.".into(),
        groups: vec![ipc::PlanGroupInput {
            sketches: Vec::new(),
            id: None,
            title: "Store".into(),
            agent: "rust-engineer".into(),
            paths: vec!["crates/store".into()],
            issue: None,
            gives: None,
            look: None,
            preview: false,
            lands_in: None,
            own_job: false,
            gate: Default::default(),
            tasks: vec![ipc::PlanTaskInput { id: None, title: "Add the table".into() }],
        }],
        sketch: None,
        walk: None,
        ask_again: false,
        session_id: Some(id.clone()),
    };
    rig.fleet.record_plan(None, plan, false).await.expect("recorded");
}
