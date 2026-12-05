//! His doc in a Job: Markdown he types, kept as the Job's [`JOB_DOC`] artifact, which the Job reads when he shares it.
//! **Its words are a file, and its ledger row moves only when he starts it, retitles it or shares it**, so his typing
//! adds no version to the Job's record. `crates/ipc/operations/save_job_doc.toml` is the contract.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use api::{Refusal, Sessions};
use ipc::{AttachmentReport, JobArtifact, SaveJobDoc, SentDoc, SessionFact, SessionId, SessionReport, JOB_DOC};
use store::Holder;

use crate::daemon::Fleet;

/// The `form` his doc's ledger row is kept under.
pub const DOC_FORM: &str = "doc";
/// The title a doc he has typed nothing in reads.
const BLANK_TITLE: &str = "Doc";
/// The first of its revisions: when he started it. Each later one is a Share.
const STARTED: &str = "started";
const DOC_UNKEPT: &str = "fleet.doc_unkept";

/// What the agent reads for a Share: his line, the doc's whole Markdown, then his open notes on it, numbered.
pub fn doc_told(line: &str, doc: &SentDoc) -> String {
    let mut told = format!("{line}\n\n{}", doc.markdown.trim());
    if let Some(notes) = super::answering_items::notes_in_blocks(&doc.notes) {
        told = format!("{told}\n\nHis notes on it:\n{notes}");
    }
    told
}

fn titled(title: &str) -> String {
    match title.trim() {
        "" => BLANK_TITLE.to_string(),
        title => title.to_string(),
    }
}

/// `markdown` written over the file at `file`, staged first so a reader never sees half of it.
fn written(file: &Path, markdown: &str) -> std::io::Result<()> {
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let staged = file.with_extension("writing");
    std::fs::write(&staged, markdown.as_bytes())?;
    std::fs::rename(&staged, file)
}

impl Fleet {
    /// The file his doc's words are kept in.
    pub fn doc_file(&self, id: &str) -> PathBuf {
        Path::new(&self.host().attachments_dir).join("docs").join(id).join("doc.md")
    }

    /// `save_job_doc`: his words kept, and the doc's row started or retitled. Answers with the doc as it now reads.
    pub async fn job_doc_saved(self: Arc<Self>, saved: SaveJobDoc) -> Result<JobArtifact, Refusal> {
        let id = saved.session_id.as_str().trim().to_string();
        self.doc_words_kept(&id, &saved.markdown).await?;
        self.doc_row_kept(&id, &titled(&saved.title), false).await?;
        self.job_artifacts(&id)
            .await?
            .into_iter()
            .find(|one| one.id == JOB_DOC)
            .ok_or_else(|| self.hosted_fault(DOC_UNKEPT, "his doc's words were kept, and its row could not be read back"))
    }

    /// His Share of `doc`: its words kept as he sent them, and a revision added for the Share.
    pub async fn doc_shared(&self, id: &str, doc: &SentDoc) -> Result<(), Refusal> {
        self.doc_words_kept(id, &doc.markdown).await?;
        self.doc_row_kept(id, &titled(&doc.title), true).await
    }

    async fn doc_words_kept(&self, id: &str, markdown: &str) -> Result<(), Refusal> {
        if self.store().lock().await.session(id).map_err(|why| self.ledger_fault(why))?.is_none() {
            return Err(self.ledger_unnamed("a job Fleet knows"));
        }
        let (file, markdown) = (self.doc_file(id), markdown.to_string());
        tokio::task::spawn_blocking(move || written(&file, &markdown))
            .await
            .ok()
            .and_then(Result::ok)
            .ok_or_else(|| self.hosted_fault(DOC_UNKEPT, "his doc's words could not be kept"))
    }

    /// The doc's row, written where it is new, its title moved, or `shared`. A save that changes neither leaves it.
    async fn doc_row_kept(&self, id: &str, title: &str, shared: bool) -> Result<(), Refusal> {
        let (harness, held) = {
            let store = self.store().lock().await;
            let harness = store.session(id).map_err(|why| self.ledger_fault(why))?.map(|session| session.harness).unwrap_or_default();
            let held = store.attachments_of(&Holder::session(id)).map_err(|why| self.ledger_fault(why))?;
            (harness, held.into_iter().find(|one| one.kind == "artifact" && one.target == JOB_DOC))
        };
        let mut revisions: Vec<String> = held
            .as_ref()
            .and_then(|one| one.detail.get("revisions"))
            .and_then(|kept| ipc::decode::<Vec<String>>("his doc's revisions", kept.as_bytes()).ok())
            .unwrap_or_else(|| vec![STARTED.to_string()]);
        let same_title = held.as_ref().and_then(|one| one.detail.get("title")).is_some_and(|kept| kept == title);
        if held.is_some() && same_title && !shared {
            return Ok(());
        }
        if shared {
            revisions.push(self.now().as_str().to_string());
        }
        let revisions = ipc::encode(&revisions).map_err(|_| self.hosted_fault(DOC_UNKEPT, "his doc's revisions could not be named"))?;
        let detail = [
            ("form".to_string(), DOC_FORM.to_string()),
            ("by".to_string(), "owner".to_string()),
            ("title".to_string(), title.to_string()),
            ("revisions".to_string(), revisions),
        ]
        .into();
        let attachment = AttachmentReport { kind: String::from("artifact"), target: JOB_DOC.to_string(), detail };
        self.report_session(SessionReport { harness, session_id: SessionId::carried(id), fact: SessionFact::Attached { attachment } }).await.map(|_| ())
    }
}
