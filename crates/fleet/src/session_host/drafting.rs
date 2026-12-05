//! `propose_draft`: a session puts a draft to the person for approval, kept as a `draft` row that
//! waits as `draft:<row id>` until `answer_waiting`, his Dismiss or `withdraw_draft` settles it.
//!
//! **It does not wait**, as `ask_in_window` does not: the row is kept and the call answers, and the
//! open draft is read back off the thread (`waiting.rs`).
//!
//! **A draft is also an artifact keyed by its title**, `draft:<title>`, whose `revisions` name its texts
//! kept in Fleet's attachments folder, and whose `row` is the newest row. A draft proposed under the title
//! of one still open is its next revision: the earlier row settles `withdrawn` and the Job is sent nothing.
//! A proposal Fleet raises for a workflow change is not one. `docs/concepts/artifact.md`.

use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::sync::Arc;

use api::{Refusal, Sessions};
use ipc::{
    AttachmentReport, DraftHow, DraftSettled, ProposeDraft, SendSessionMessage, SessionFact, SessionId, SessionRecord, SessionReport, SessionRow,
    WithdrawDraft, WorkflowChangeRef,
};
use store::{AttachmentState, Holder, KeptAttachment, KeptSession};

use super::artifact_for::with_for;
use super::sketching::{revisions_kept, titled_folder};
use crate::daemon::Fleet;
use crate::pull_requesting::PR;

const DRAFT_UNNAMED: &str = "fleet.draft_unnamed";
const DRAFT_EMPTY: &str = "fleet.draft_empty";
const DRAFT_REFUSED: &str = "fleet.draft_refused";
const DRAFT_PULL_REQUEST_NOT_HELD: &str = "fleet.draft_pull_request_not_held";

/// The ledger row linking an open draft to the pull request it describes. Its target is the draft's
/// row id and its repository the pull request's; `detail` holds what `PullRequestDraft` serves, so
/// a record is drawn without reading the thread. **Given back when the draft is settled.**
pub const PR_DRAFT: &str = "pr_draft";
/// On a `pr_draft` row: the pull request's number, the draft's text, the text it replaces and its revision.
pub const PR_DRAFT_NUMBER: &str = "pull_request";
pub const PR_DRAFT_TEXT: &str = "text";
pub const PR_DRAFT_BEFORE: &str = "before";
pub const PR_DRAFT_REVISION: &str = "revision";

/// A description as it is compared with a draft's `before`: whitespace runs as one space, none at either end.
fn normalised(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The pull request a draft describes, of the `pr` rows a Job has not given back: the one it names,
/// else the newest whose body is its `before`. **`Err` with the number where it names one not held.**
fn described(held: &[KeptAttachment], named: Option<u64>, before: Option<&str>) -> Result<Option<KeptAttachment>, u64> {
    let mut pulls = held.iter().filter(|one| one.kind == PR && one.state != AttachmentState::GivenBack);
    if let Some(number) = named {
        return pulls
            .find(|one| one.target.trim_start_matches('#').parse::<u64>() == Ok(number))
            .cloned()
            .map(Some)
            .ok_or(number);
    }
    let Some(before) = before.map(normalised).filter(|said| !said.is_empty()) else {
        return Ok(None);
    };
    Ok(pulls.find(|one| one.detail.get("body").is_some_and(|body| normalised(body) == before)).cloned())
}

/// The `pr_draft` row for draft `row` on `pull`: its revision one more than the Job's earlier
/// drafts for the same pull request, settled ones too.
fn link_of(session: &str, row: &str, pull: &KeptAttachment, held: &[KeptAttachment], draft: (&str, Option<&str>), now: &str) -> KeptAttachment {
    let number = pull.target.trim_start_matches('#').to_string();
    let earlier = held
        .iter()
        .filter(|one| one.kind == PR_DRAFT && one.manifest_id == pull.manifest_id)
        .filter(|one| one.detail.get(PR_DRAFT_NUMBER) == Some(&number))
        .count();
    let mut detail = std::collections::BTreeMap::from([
        (PR_DRAFT_NUMBER.to_string(), number),
        (PR_DRAFT_TEXT.to_string(), draft.0.to_string()),
        (PR_DRAFT_REVISION.to_string(), (earlier + 1).to_string()),
    ]);
    if let Some(before) = draft.1 {
        detail.insert(PR_DRAFT_BEFORE.to_string(), before.to_string());
    }
    KeptAttachment {
        holder: Holder::session(session),
        kind: PR_DRAFT.to_string(),
        manifest_id: pull.manifest_id.clone(),
        target: row.to_string(),
        state: AttachmentState::Standing,
        detail,
        since: now.to_string(),
        changed_at: now.to_string(),
    }
}

/// A `pr_draft` row as the wire carries it. None where it names no pull request.
pub fn pull_request_draft(one: &KeptAttachment) -> Option<ipc::PullRequestDraft> {
    let detail = |key: &str| one.detail.get(key);
    Some(ipc::PullRequestDraft {
        manifest_id: ipc::ManifestId::carried(&one.manifest_id),
        number: detail(PR_DRAFT_NUMBER)?.parse().ok()?,
        draft: one.target.clone(),
        text: detail(PR_DRAFT_TEXT).cloned().unwrap_or_default(),
        before: detail(PR_DRAFT_BEFORE).cloned(),
        revision: detail(PR_DRAFT_REVISION).and_then(|said| said.parse().ok()).unwrap_or(1),
    })
}
const DRAFT_WITHDRAW_UNNAMED: &str = "fleet.draft_withdraw_unnamed";
const DRAFT_WITHDRAW_NOT_OPEN: &str = "fleet.draft_withdraw_not_open";
pub const FIXED_NOT_A_DRAFT: &str = "fleet.fixed_not_a_draft";

/// The id a draft's waiting item goes by, from its row's. A draft's artifact is keyed by it before its title.
pub const DRAFT_PREFIX: &str = "draft:";
/// On a draft's artifact: the newest row's id.
pub const DRAFT_ROW: &str = "row";

/// The person's message for each way a draft is settled. `title` is the item's text.
pub fn approved(title: &str, words: Option<&str>) -> String {
    let mut body = format!("Approved: {title}\nApply it as written.");
    if let Some(words) = words {
        body.push('\n');
        body.push_str(words);
    }
    body
}

/// His Approve of a draft the Job wrote as blocks: their Markdown, the text it applies, with any words he gave after it.
pub fn approved_blocks(title: &str, text: &str, words: Option<&str>) -> String {
    let mut body = format!("Approved: {title}\nApply it as written. Use exactly this text, the Markdown of your blocks:\n\n{text}");
    if let Some(words) = words {
        body.push_str("\n\n");
        body.push_str(words);
    }
    body
}

pub fn fixed(title: &str, text: &str) -> String {
    format!("Approved with my fixes: {title}\nUse exactly this text, as written:\n\n{text}")
}

/// His Approve of a draft whose newest revision is his Edit: his words, with any he gave after them.
pub fn approved_his(title: &str, text: &str, words: Option<&str>) -> String {
    let mut body = format!("Approved with his edit: {title}\nApply his text, exactly as written:\n\n{text}");
    if let Some(words) = words {
        body.push_str("\n\n");
        body.push_str(words);
    }
    body
}

pub fn sent_back(title: &str, note: &str) -> String {
    format!("Sent back: {title}\n{note}\nRewrite it and propose it again with propose_draft.")
}

/// His notes on a proposed workflow: it is proposed again with `propose_new_workflow`.
pub fn workflow_sent_back(title: &str, note: &str) -> String {
    format!("Sent back: {title}\n{note}\nRewrite it and propose it again with propose_new_workflow.")
}

/// The person's Dismiss on a draft. A blank reason adds no line.
pub fn withdrawn(title: &str, reason: Option<&str>) -> String {
    let mut body = format!("Withdrawn: {title}\nDo not propose it again.");
    if let Some(reason) = reason.map(str::trim).filter(|why| !why.is_empty()) {
        body.push('\n');
        body.push_str(reason);
    }
    body
}

impl Fleet {
    pub async fn draft_proposed(
        &self,
        caller: Option<api::Caller>,
        draft: ProposeDraft,
    ) -> Result<SessionRecord, Refusal> {
        let title = draft.title.trim().to_string();
        if title.is_empty() {
            return Err(self.hosted_refusal(DRAFT_EMPTY, "a draft needs a title, one line naming what it is"));
        }
        // A draft sent as blocks is handed back, and compared, as their Markdown.
        let (text, blocks) = match &draft.blocks {
            Some(_) if !draft.text.trim().is_empty() => {
                return Err(self.hosted_refusal(DRAFT_REFUSED, "a draft is one of text, its Markdown, and blocks. Send one"));
            }
            Some(sent) => {
                let blocks = ipc::blocks::markdown::draft_blocks(sent).map_err(|problems| {
                    self.hosted_refusal(DRAFT_REFUSED, &format!("the draft was not kept: {}. Fix these and call propose_draft again", problems.0.join("; ")))
                })?;
                (ipc::blocks::markdown::markdown_of(&blocks).trim().to_string(), Some(ipc::blocks::markdown::DraftBlocks::of(&blocks)))
            }
            None => (draft.text.trim().to_string(), None),
        };
        if text.is_empty() {
            return Err(self.hosted_refusal(DRAFT_EMPTY, "a draft needs its text, or its blocks"));
        }
        let said = ipc::ArtifactFor::checked(draft.for_line.as_deref(), &draft.links).map_err(|why| self.hosted_refusal(DRAFT_REFUSED, &why))?;
        let before = draft
            .before
            .map(|said| said.trim().to_string())
            .filter(|said| !said.is_empty());
        let id = caller
            .and_then(|caller| self.session_holding(&caller))
            .or_else(|| draft.session_id.map(|named| named.as_str().trim().to_string()))
            .filter(|id| !id.is_empty())
            .ok_or_else(|| self.hosted_refusal(DRAFT_UNNAMED, "a job to propose it for"))?;
        let (harness, held) = {
            let store = self.store().lock().await;
            let Some(session) = store.session(&id).map_err(|why| self.ledger_fault(why))? else {
                return Err(self.hosted_refusal(DRAFT_UNNAMED, "a job Fleet knows"));
            };
            (session.harness, store.attachments_of(&Holder::session(&id)).map_err(|why| self.ledger_fault(why))?)
        };
        let pull = described(&held, draft.pull_request, before.as_deref()).map_err(|number| {
            self.hosted_refusal(
                DRAFT_PULL_REQUEST_NOT_HELD,
                &format!("this job holds no pull request #{number}. Name one it opened or claimed, or leave pull_request out"),
            )
        })?;
        let row = self.row_id(&id);
        // A draft that joined an artifact before each ask was its own item keeps it across its revisions.
        let own = format!("{DRAFT_PREFIX}{title}");
        let joins = held.iter().find(|one| one.kind == "artifact" && one.target == own).and_then(|one| one.detail.get(ipc::ARTIFACT_IN).cloned());
        let link = pull.map(|pull| link_of(&id, &row, &pull, &held, (&text, before.as_deref()), self.instant().as_str()));
        // His ruling of 13 Nov: a draft under the title of one still open is its next revision, so his list
        // holds one item. The Job replaced it itself, so it is sent nothing. One he is answering stands.
        let earlier: Vec<String> = self
            .rows_of(&id)
            .await?
            .into_iter()
            .filter_map(|one| match one {
                SessionRow::Draft { id, title: said, settled: None, change: None, .. } if said == title => Some(id),
                _ => None,
            })
            .collect();
        for earlier in earlier {
            if let Some(_settling) = self.hosts().settling(&id, &format!("{DRAFT_PREFIX}{earlier}")) {
                self.row_settled(&id, &earlier, DraftHow::Withdrawn, None).await?;
            }
        }
        let folder = Path::new(&self.host().attachments_dir).join("drafts").join(&id).join(titled_folder(&title));
        let revisions = revisions_kept(folder, text.clone().into_bytes(), "md").await;
        let mut detail: std::collections::BTreeMap<String, String> = [
            ("form".to_string(), "draft".to_string()),
            ("by".to_string(), "agent".to_string()),
            ("title".to_string(), title.clone()),
            (DRAFT_ROW.to_string(), row.clone()),
        ]
        .into();
        detail.extend(revisions.map(|revisions| ("revisions".to_string(), revisions)));
        detail.extend(joins.map(|root| (ipc::ARTIFACT_IN.to_string(), root)));
        let for_line = self.for_line(&id, said).await;
        with_for(&mut detail, for_line.as_ref());
        ipc::feature_in_detail(&mut detail, draft.feature.as_ref());
        let artifact = AttachmentReport { kind: String::from("artifact"), target: format!("{DRAFT_PREFIX}{title}"), detail };
        self.row_put(
            &id,
            SessionRow::Draft {
                id: row,
                at: self.instant(),
                title,
                text,
                blocks,
                before,
                settled: None,
                change: None,
                for_line,
            },
        )
        .await;
        if let Some(link) = link {
            let _ = self.store().lock().await.attach(&link, false);
        }
        self.report_session(SessionReport { harness, session_id: SessionId::carried(&id), fact: SessionFact::Attached { attachment: artifact } }).await
    }

    /// `withdraw_draft`: the session takes back an open draft of its own. The row settles `withdrawn`
    /// with no words and the session is sent nothing, since it withdrew it. **Only an open draft on
    /// this job's thread**, placed by the connection as `propose_draft` places it.
    pub async fn draft_withdrawn(
        &self,
        caller: Option<api::Caller>,
        withdraw: WithdrawDraft,
    ) -> Result<SessionRecord, Refusal> {
        let named = withdraw.draft.trim();
        let row = named.strip_prefix(DRAFT_PREFIX).unwrap_or(named).trim().to_string();
        let id = caller
            .and_then(|caller| self.session_holding(&caller))
            .or_else(|| withdraw.session_id.map(|named| named.as_str().trim().to_string()))
            .filter(|id| !id.is_empty())
            .ok_or_else(|| self.hosted_refusal(DRAFT_WITHDRAW_UNNAMED, "a job to withdraw it for"))?;
        if self.store().lock().await.session(&id).map_err(|why| self.ledger_fault(why))?.is_none() {
            return Err(self.hosted_refusal(DRAFT_WITHDRAW_UNNAMED, "a job Fleet knows"));
        }
        let not_open = || {
            self.hosted_refusal(
                DRAFT_WITHDRAW_NOT_OPEN,
                &format!("this job has no open draft {named}. Name the draft id propose_draft gave you, for a draft not yet settled"),
            )
        };
        // Held as an answer holds it, so his answer and this cannot both settle the row.
        let _settling = self.hosts().settling(&id, &format!("{DRAFT_PREFIX}{row}")).ok_or_else(not_open)?;
        let open = self
            .rows_of(&id)
            .await?
            .iter()
            .any(|one| matches!(one, SessionRow::Draft { id, settled: None, .. } if *id == row));
        if row.is_empty() || !open {
            return Err(not_open());
        }
        self.draft_settled(&id, &row, DraftHow::Withdrawn, None).await
    }

    /// Keep how a draft was settled on its row, and publish the session so the item leaves the list.
    /// Called only once the person's message is sent, so a failed send leaves the draft standing.
    pub async fn draft_settled(
        &self,
        session: &str,
        row_id: &str,
        how: DraftHow,
        words: Option<String>,
    ) -> Result<SessionRecord, Refusal> {
        self.row_settled(session, row_id, how, words).await?;
        self.draft_record(session).await
    }

    /// [`Self::draft_settled`] without publishing the Job, for a caller that publishes it once after.
    async fn row_settled(&self, session: &str, row_id: &str, how: DraftHow, words: Option<String>) -> Result<(), Refusal> {
        let found = self.rows_of(session).await?.into_iter().find_map(|row| match row {
            SessionRow::Draft { id, at, title, text, blocks, before, change, for_line, .. } if id == row_id => Some(SessionRow::Draft {
                id,
                at,
                title,
                text,
                blocks,
                before,
                change,
                for_line,
                settled: Some(DraftSettled { how, words: words.clone(), at: self.instant() }),
            }),
            _ => None,
        });
        if let Some(row) = found {
            // A workflow proposal carries a change and is no decision about a feature.
            if let SessionRow::Draft { title, change: None, .. } = &row {
                self.feature_library().draft_decided(session, row_id, title, how, words.as_deref(), &format!("{DRAFT_PREFIX}{title}")).await;
            }
            self.row_put(session, row).await;
        }
        // A settled draft waits on nobody, so it is no longer any pull request's.
        {
            let mut store = self.store().lock().await;
            let link = store.attachments_of(&Holder::session(session)).ok().and_then(|held| {
                held.into_iter()
                    .find(|one| one.kind == PR_DRAFT && one.target == row_id && one.state == AttachmentState::Standing)
            });
            if let Some(link) = link {
                let now = self.instant().as_str().to_string();
                let _ = store.attach(&KeptAttachment { state: AttachmentState::GivenBack, changed_at: now, ..link }, false);
            }
        }
        Ok(())
    }

    /// A workflow a Job proposed waits on the owner as a draft that names its change. The item
    /// leaves the list when the change is no longer ready, whoever settled it.
    pub async fn proposal_waits(&self, session: &str, change: i64, workflow: &str, definition: &str, before: Option<String>) {
        self.proposal_titled(session, change, format!("Workflow {workflow}"), definition, before).await;
    }

    /// A proposal that waits as a draft named `title`: a rule or a lifecycle is named for what it is, as a
    /// workflow is.
    pub async fn proposal_titled(&self, session: &str, change: i64, title: String, definition: &str, before: Option<String>) {
        self.row_put(
            session,
            SessionRow::Draft {
                id: self.row_id(session),
                at: self.instant(),
                title,
                text: definition.to_string(),
                blocks: None,
                before,
                settled: None,
                change: Some(change),
                for_line: None,
            },
        )
        .await;
        let _ = self.draft_record(session).await;
    }

    /// His answer on a proposed workflow: the change saved where `how` approves it, put aside otherwise, then the Job told.
    /// Boxed here: built inline, its futures put `settle_answer`'s debug frame past a test thread's 2 MiB stack.
    pub fn proposal_answered<'a>(
        self: Arc<Self>,
        session: &'a str,
        row: &'a str,
        change: i64,
        how: DraftHow,
        words: Option<String>,
        (terminal, sent): (Option<KeptSession>, SendSessionMessage),
    ) -> Pin<Box<impl Future<Output = Result<SessionRecord, Refusal>> + 'a>> {
        Box::pin(async move {
            let change = WorkflowChangeRef { change };
            match how {
                DraftHow::Approved => self.proposal_approved(change).await?,
                _ => self.proposal_dismissed(change).await?,
            }
            Arc::clone(&self).send_known(terminal, sent).await?;
            self.draft_settled(session, row, how, words).await
        })
    }

    /// His Approve's message on draft `row` that his Edit did not make: its Markdown where the Job wrote it as blocks.
    pub async fn draft_approved(&self, id: &str, row: &str, title: &str, words: Option<&str>) -> String {
        let markdown = self.rows_of(id).await.ok().and_then(|rows| {
            rows.into_iter().find_map(|one| match one {
                SessionRow::Draft { id, text, blocks: Some(_), .. } if id == row => Some(text),
                _ => None,
            })
        });
        match markdown {
            Some(text) => approved_blocks(title, &text, words),
            None => approved(title, words),
        }
    }

    /// The change an open draft is the say on, where it is one.
    pub async fn draft_change(&self, session: &str, row: &str) -> Option<i64> {
        self.rows_of(session).await.ok()?.into_iter().find_map(|one| match one {
            SessionRow::Draft { id, change, .. } if id == row => change,
            _ => None,
        })
    }

    async fn draft_record(&self, id: &str) -> Result<SessionRecord, Refusal> {
        let record = {
            let store = self.store().lock().await;
            let session = store
                .session(id)
                .map_err(|why| self.ledger_fault(why))?
                .ok_or_else(|| self.hosted_refusal(DRAFT_UNNAMED, "a job Fleet knows"))?;
            self.ledger_row(&store, &session)?
        };
        self.publish(ipc::Event::SessionChanged(record.clone()));
        Ok(record)
    }
}
