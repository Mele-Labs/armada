//! The claim, written before the code: **his Share of his doc reaches the agent whole, and the thread keeps his one
//! line.** `crates/ipc/operations/send_session_message.toml`, `crates/ipc/operations/save_job_doc.toml`.

use std::sync::Arc;

use api::HostedSessions;
use ipc::{ArtifactForm, ItemNote, NoteOn, PartContent, SendSessionMessage, SentDoc, SessionRow, SessionVoice, JOB_DOC};

use fleet_support::session_host::{eventually, rig_placing};

const LINE: &str = "Shared the doc: Launch notes";
const MARKDOWN: &str = "# Launch notes\n\nShip on Tuesday.\n\n- Tell support\n- Post the changelog";

#[tokio::test]
async fn a_shared_doc_reaches_the_agent_whole_and_the_thread_keeps_the_line() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    rig.send(&id, "start the launch").await;
    let note = ItemNote { text: "Say which Tuesday".into(), on: Some(NoteOn { quote: "Ship on Tuesday.".into(), block: "b2".into() }), request: true };
    let doc = SentDoc { title: "Launch notes".into(), markdown: MARKDOWN.into(), notes: vec![note] };
    let sent = SendSessionMessage { session_id: id.clone(), text: LINE.into(), attachments: Vec::new(), mentions: Vec::new(), sketches: Vec::new() };
    Arc::clone(&rig.fleet).send_session_message_on_screen(sent, None, None, Some(doc)).await.expect("shared");

    let read = || rig.stand_in.process(0).sent.lock().unwrap().join("\n");
    eventually(|| async { read().contains(LINE) }).await;
    let told = read();
    let whole = format!("{LINE}\n\n{MARKDOWN}\n\nHis notes on it:\n1. Request change in block `b2`, on \"Ship on Tuesday.\": Say which Tuesday");
    // The stand-in holds each message as the line of JSON the agent was written.
    let quoted = whole.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n");
    assert!(told.contains(&format!("\"text\":\"{quoted}\"")), "the agent reads the line, the doc whole and his notes, as one message: {told}");

    let his: Vec<String> = rig
        .rows(&id)
        .await
        .into_iter()
        .filter_map(|row| match row {
            SessionRow::Message { from: SessionVoice::You, text, .. } => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(his.last().map(String::as_str), Some(LINE), "the thread keeps the line alone");

    let artifacts = rig.fleet.job_artifacts(id.as_str()).await.expect("read");
    let kept = artifacts.iter().find(|one| one.id == JOB_DOC).expect("the doc is the Job's artifact");
    assert_eq!(kept.form, ArtifactForm::Doc);
    assert_eq!(kept.title, "Launch notes");
    assert_eq!(kept.revisions.len(), 2, "started, then shared");
    assert!(matches!(kept.parts.first().map(|part| &part.content), Some(PartContent::Words { text }) if text == MARKDOWN), "its words are the Markdown he shared");
}
