//! `write_document`: a Job writes a document as blocks, whole or as a patch of its newest revision by block id.
//! `crates/ipc/operations/write_document.toml` is the contract.
//!
//! **Kept as a page under `.armada/documents/` is**: each revision in Fleet's folder, `r1.json` on, and one artifact
//! row of form `document`, so Needs you, answers, margin threads and votes read it as they read a page. Nothing is
//! written in the Job's checkout, and none of a page's HTML steps runs on it. Checked in `ipc` (`blocks/check.rs`),
//! and the answer is the block ids alone, so a write costs the Job no tokens back.

use std::path::PathBuf;

use api::{Refusal, Sessions};
use ipc::blocks::{is_block_document, read_kept, BlockBody, BlockDocument};
use ipc::{AttachmentReport, DocumentWritten, PlanGate, SessionFact, SessionId, SessionReport, WriteDocument, DOCUMENT_ASKED, DOCUMENT_ITEM_PREFIX, DOCUMENT_KEPT_AT, DOCUMENT_REVISION};

use super::document_answers::DOCUMENT_READS;
use super::document_page::{PageTake, PageVote};
use super::documents::{folder_of, keep, revisions_named};
use super::page_words::{edit_applied, passage_in};
use crate::daemon::Fleet;
use crate::rail_ends;

const DOCUMENT_REFUSED: &str = "fleet.document_refused";
const DOCUMENT_UNKNOWN: &str = "fleet.document_unknown";
const DOCUMENT_UNNAMED: &str = "fleet.document_unnamed";
const DOCUMENT_UNKEPT: &str = "fleet.document_unkept";

impl Fleet {
    /// `write_document`: the document checked, kept as the next revision where it changed, and the ids answered.
    pub async fn document_written(&self, caller: Option<api::Caller>, write: WriteDocument) -> Result<DocumentWritten, Refusal> {
        if let Some(why) = write.name_problem() {
            return Err(self.hosted_refusal(DOCUMENT_REFUSED, &format!("the document was not kept: {why}")));
        }
        if write.document.is_some() == write.patch.is_some() {
            return Err(self.hosted_refusal(
                DOCUMENT_REFUSED,
                "the document was not kept: give one of `document`, the whole document, and `patch`, ops on the newest revision",
            ));
        }
        let id = caller
            .and_then(|caller| self.session_holding(&caller))
            .or_else(|| write.session_id.as_ref().map(|named| named.as_str().trim().to_string()))
            .filter(|id| !id.is_empty())
            .ok_or_else(|| self.hosted_refusal(DOCUMENT_UNNAMED, "a document needs a job to write it for, and this call places none"))?;
        if self.store().lock().await.session(&id).map_err(|why| self.ledger_fault(why))?.is_none() {
            return Err(self.hosted_refusal(DOCUMENT_UNNAMED, &format!("Fleet knows no job `{id}`")));
        }
        let home = self.page_home(&id, &format!("{}{}", write.name, ipc::blocks::BLOCKS_SUFFIX));
        let (_, held) = self.document_held(&id, &home).await?;
        let kept_before = held.as_ref().map(|row| revisions_named(&row.detail)).unwrap_or_default();
        let newest = match (&write.patch, kept_before.last()) {
            (Some(_), None) => {
                return Err(self.hosted_refusal(
                    DOCUMENT_UNKNOWN,
                    &format!("this job holds no document `{}` to patch. Write it whole first, with `document`", write.name),
                ))
            }
            (Some(_), Some(file)) => Some(self.kept_blocks(PathBuf::from(file)).await?),
            (None, _) => None,
        };
        let document = write.written(newest.as_ref()).map_err(|problems| self.hosted_refusal(DOCUMENT_REFUSED, &problems.refusal()))?;
        let ids = document.ids();
        let kept = self.blocks_revision_kept(&id, &home, &document).await?;
        let revision = match kept {
            // The newest revision holds this document already: nothing new to keep or ask.
            None => kept_before.len(),
            Some(revisions) => {
                let asks = write.review || self.approval_gate_waits(&id, PlanGate::DocumentApproved, rail_ends::End::DocumentApproved).await;
                self.blocks_kept(&id, &home, &document, &revisions, asks, true).await?;
                revisions.len()
            }
        };
        Ok(DocumentWritten { path: home, revision: revision as u32, ids })
    }

    /// A kept revision read back by the rules it was written by.
    pub(super) async fn kept_blocks(&self, file: PathBuf) -> Result<BlockDocument, Refusal> {
        let read = tokio::task::spawn_blocking(move || std::fs::read(file)).await.ok().and_then(Result::ok);
        let bytes = read.ok_or_else(|| self.hosted_fault(DOCUMENT_UNKEPT, "the document's newest revision could not be read"))?;
        read_kept(&bytes).map_err(|problems| self.hosted_fault(DOCUMENT_UNKEPT, &format!("the document's newest revision does not read: {problems}")))
    }

    /// `document` kept as the next revision of the document at `home` and copied there, unless the newest holds
    /// exactly it. The revisions, oldest first, where one was kept.
    pub(super) async fn blocks_revision_kept(&self, id: &str, home: &str, document: &BlockDocument) -> Result<Option<Vec<PathBuf>>, Refusal> {
        let bytes = ipc::encode(document).map_err(|why| self.hosted_fault(DOCUMENT_UNKEPT, &why.to_string()))?.into_bytes();
        let (folder, copy) = (self.documents_of(id).join(folder_of(home)), PathBuf::from(home));
        let kept = tokio::task::spawn_blocking(move || {
            let kept = keep(&folder, &bytes, "json")?;
            if kept.is_some() {
                std::fs::create_dir_all(copy.parent().unwrap_or(&copy))?;
                std::fs::write(&copy, &bytes)?;
            }
            Ok::<_, std::io::Error>(kept)
        })
        .await;
        match kept {
            Ok(Ok(kept)) => Ok(kept),
            _ => Err(self.hosted_fault(DOCUMENT_UNKEPT, "the document could not be kept")),
        }
    }

    /// His Accept of a suggested edit on the document at `path`: `text` kept as its next revision, his, asking him as
    /// the revision before did.
    pub(super) async fn blocks_accepted(&self, id: &str, path: &str, text: &str) -> Result<(), Refusal> {
        let document = read_kept(text.as_bytes()).map_err(|problems| self.hosted_fault(DOCUMENT_UNKEPT, &problems.to_string()))?;
        let (_, held) = self.document_held(id, path).await?;
        let asks = held.is_some_and(|row| row.detail.get(DOCUMENT_ASKED).map(String::as_str) == Some("true"));
        let Some(revisions) = self.blocks_revision_kept(id, path, &document).await? else { return Ok(()) };
        self.blocks_kept(id, path, &document, &revisions, asks, false).await
    }

    /// The document's row says its newest revision is `revisions`' last, asking him where `asks`. `by_job` is false for
    /// a revision of his, such as an accepted edit, which he has read. As `page_kept` writes a page's row, with none of
    /// its HTML steps.
    pub(super) async fn blocks_kept(&self, id: &str, home: &str, document: &BlockDocument, revisions: &[PathBuf], asks: bool, by_job: bool) -> Result<(), Refusal> {
        let names: Vec<String> = revisions.iter().map(|one| one.to_string_lossy().into_owned()).collect();
        let encoded = ipc::encode(&names).map_err(|why| self.hosted_fault(DOCUMENT_UNKEPT, &why.to_string()))?;
        let votes = document.every_block().iter().any(|block| matches!(block.body, BlockBody::Takes { .. }));
        // The store replaces a row's detail whole, so leaving his answer out asks him again about the new revision.
        let mut detail: std::collections::BTreeMap<String, String> = [
            ("form".to_string(), "document".to_string()),
            ("title".to_string(), document.title.trim().to_string()),
            ("revisions".to_string(), encoded),
            (DOCUMENT_ASKED.to_string(), asks.to_string()),
            (DOCUMENT_REVISION.to_string(), names.len().to_string()),
            (DOCUMENT_KEPT_AT.to_string(), self.instant().as_str().to_string()),
        ]
        .into();
        // A vote asks him too, so only a document that asks nothing waits on him to read it.
        if by_job && !asks && !votes {
            detail.insert(DOCUMENT_READS.to_string(), String::from("true"));
        }
        let joins = {
            let store = self.store().lock().await;
            store
                .attachments_of(&store::Holder::session(id))
                .ok()
                .and_then(|held| held.into_iter().find(|one| one.kind == "artifact" && one.target == home))
                .and_then(|one| one.detail.get(ipc::ARTIFACT_IN).cloned())
        };
        detail.extend(joins.map(|root| (ipc::ARTIFACT_IN.to_string(), root)));
        let _ = self.store().lock().await.restore_waiting(id, &format!("{DOCUMENT_ITEM_PREFIX}{home}"));
        if let Ok(text) = ipc::encode(document) {
            self.margins_found_again(id, home, &text).await;
        }
        self.report_session(SessionReport {
            harness: String::from(adapters::HOSTED_HARNESS),
            session_id: SessionId::carried(id),
            fact: SessionFact::Attached { attachment: AttachmentReport { kind: String::from("artifact"), target: home.to_string(), detail } },
        })
        .await?;
        Ok(())
    }
}

/// Where `quote` stands in `text`, a kept revision of the document at `path`, as [`passage_in`] answers for a page. On a
/// block document a note on a card or a chart, `block`, stands while the block does: a card's title is Fleet's, not the
/// document's, and a chart has no words, so a note on the whole chart quotes none.
pub(super) fn passage_found(path: &str, text: &str, block: Option<&str>, quote: &str) -> Option<Option<String>> {
    if !is_block_document(path) {
        return passage_in(text, quote);
    }
    let document = read_kept(text.as_bytes()).ok()?;
    document.passage(quote).or_else(|| block.and_then(|block| wordless_found(&document, block)))
}

/// The section a card or chart `block` of `document` comes under, as [`BlockDocument::passage`] names one: `None` where
/// the document holds no such block.
fn wordless_found(document: &BlockDocument, block: &str) -> Option<Option<String>> {
    let mut section = None;
    for one in document.every_block() {
        if let BlockBody::Heading { text, level: 2 } = &one.body {
            section = Some(text.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|text| !text.is_empty());
        }
        if one.id.as_deref() == Some(block) && matches!(one.body, BlockBody::Pr { .. } | BlockBody::Job { .. } | BlockBody::Chart { .. }) {
            return Some(section);
        }
    }
    None
}

/// Whether `block` is a chart of `text`, a kept revision of a block document: a note on a chart may quote nothing.
pub(super) fn is_chart(text: &str, block: &str) -> bool {
    read_kept(text.as_bytes()).is_ok_and(|document| document.every_block().into_iter().any(|one| one.id.as_deref() == Some(block) && matches!(one.body, BlockBody::Chart { .. })))
}

/// `text`, a kept revision of the document at `path`, with a suggested edit applied, as [`edit_applied`] does on a page:
/// on a block document, in the block the thread is on.
pub(super) fn edit_found(path: &str, text: &str, block: Option<&str>, quote: &str, struck: &str, added: &str) -> Result<String, String> {
    if !is_block_document(path) {
        return edit_applied(text, quote, struck, added);
    }
    let document = read_kept(text.as_bytes()).map_err(|problems| problems.to_string())?;
    let edited = document.edited(block, quote, struck, added)?;
    let text = ipc::encode(&edited).map_err(|why| why.to_string())?;
    read_kept(text.as_bytes()).map_err(|problems| format!("the edit leaves a document that is not kept: {problems}"))?;
    Ok(text)
}

/// The votes a kept revision of a block document declares: each takes block a `pick`, by its id.
pub(super) fn block_votes(text: &str) -> Vec<PageVote> {
    let Ok(document) = read_kept(text.as_bytes()) else { return Vec::new() };
    document
        .every_block()
        .into_iter()
        .filter_map(|block| match &block.body {
            BlockBody::Takes { question, takes } => Some(PageVote {
                id: block.id.clone().unwrap_or_default(),
                form: String::from("pick"),
                question: question.clone(),
                parts: Vec::new(),
                takes: takes.iter().map(|take| PageTake { id: take.id.clone(), title: take.title.clone() }).collect(),
            }),
            _ => None,
        })
        .collect()
}
