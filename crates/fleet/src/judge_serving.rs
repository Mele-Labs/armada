//! Fleet's side of the Judge's four operations: the one read-only call over the checkout Fleet serves,
//! the reading kept for the artifact it read, and the person's acts on what it found.
//! `docs/concepts/judge.md`; what the call is shown and how its answer is read is `judge`, and what each
//! kind of artifact is read into is `judge_content`.
//!
//! **No bay**: an artifact is read against the repository as it stands, which is the served checkout, or
//! the Job's own folder where it names no Manifest, so nothing is leased and nothing is given back.
//! Read-only by construction all the same: `Reading::checkout` gives the call the three read tools and no
//! other.
//!
//! **A press starts one, or a rule the person saved** (`run_judges`, `crate::lifecycles`), through the one
//! door [`Fleet::judge_started`]. An ask answers at once with the reading `reading`; the call goes on a
//! task of its own, and the Job's `session.changed` is published when it starts, when it ends, when a
//! note is settled and when the notes are opened.
//!
//! **One reading a judge type an artifact**, so two judges on one pull request keep a reading each, and
//! a press with a judge answers or replaces that judge's reading alone.

use std::num::NonZeroU8;
use std::path::Path;
use std::sync::Arc;

use adapter_traits::{Ask, Reading};
use adapters::HostedHarness;
use api::{JudgeReadings, Refusal};
use config::judge_types::ADVERSARIAL;
use core_model::{Component, Envelope, FieldValue, Level};
use ipc::{
    AskJudge, DeleteJudgeType, DismissJudgeNote, JudgeNoteHow, JudgeReading, JudgeTypes, ManifestId, MarkJudgeRead, SaveJudgeType,
    SendJudgeNote, SendSessionMessage, SessionId, SessionRow, SessionVoice, WireError,
};
use store::{KeptHosting, KeptJudgeNote, KeptJudgeReading, KeptSession};

use crate::daemon::Fleet;
use crate::judge::{brief, notes_read, Shown};
use crate::judge_keeping::{how_word, kind_of, kind_word, message, note_kept, reading_of, DIED, DONE, FAILED, READING};
use crate::review_runs::asked_and_costed;
use crate::session_host::NO_SUCH_SESSION;

/// The Job holds no reading of that id: it was never asked, or asked again for the same artifact. A 404.
const NO_SUCH_JUDGE_READING: &str = "fleet.no_such_judge_reading";
/// The reading holds no note of that id. A 404.
const NO_SUCH_JUDGE_NOTE: &str = "fleet.no_such_judge_note";

/// Turns the call may take, its reads and its answer together: a pull request run's forty, since an
/// artifact is checked against as many files as a change is.
const READ_TURNS: NonZeroU8 = NonZeroU8::new(40).expect("forty is not zero");

/// What marks a reading going in this process, in the set an agent run's keys share.
fn going_key(session: &str, kind: &str, artifact: &str, judge: &str) -> String {
    format!("judge:{session}:{kind}:{artifact}:{judge}")
}

/// What a start found: a reading it started, or the judge's reading of the artifact already going.
pub enum Judged {
    Started(JudgeReading),
    Going(JudgeReading),
}

impl Judged {
    pub fn reading(self) -> JudgeReading {
        match self {
            Judged::Started(reading) | Judged::Going(reading) => reading,
        }
    }
}

/// What the call answered, or why it did not, and what it cost either way.
type Read = Result<(Vec<KeptJudgeNote>, Option<u64>), (String, Option<u64>)>;

impl Fleet {
    /// `ask_judge`.
    pub async fn judge_asked(self: Arc<Self>, ask: AskJudge) -> Result<JudgeReading, Refusal> {
        self.judge_started(ask).await.map(Judged::reading)
    }

    /// Start the judge type `ask.judge` reading the artifact. That judge's reading going for the artifact
    /// is answered whatever the ask said; a finished one is replaced by a fresh reading with a fresh `id`,
    /// and another judge's reading of the artifact is left as it is.
    pub(crate) async fn judge_started(self: Arc<Self>, ask: AskJudge) -> Result<Judged, Refusal> {
        let id = ask.session_id.as_str().trim().to_string();
        let (session, hosting) = self.judged_job(&id).await?;
        if session.state == store::SessionState::Ended {
            return Err(self.closed(&id));
        }
        // The type the press reads as, named and worded now, so an id nobody defines refuses the ask and a type
        // edited while the call runs changes nothing it was asked.
        // A Job in a folder with no Manifest has no repository, so only Armada's and Kit's answer for it.
        let root = match hosting.manifest_id.is_empty() {
            true => None,
            false => Some(self.served_named(Some(&ManifestId::carried(&hosting.manifest_id)))?.root().to_string()),
        };
        let project = self.project_of_job(&id).await;
        let chosen = self.judge_type_chosen(root.as_deref(), project.as_deref(), ask.judge.as_deref())?;
        // `models.judgeHarness`, refused here where it is not installed, so a press spends nothing.
        let harness = self.judge_harness()?;
        let (kind, artifact) = (kind_word(ask.artifact.kind), ask.artifact.id.trim().to_string());
        let key = going_key(&id, kind, &artifact, &chosen.id);
        let kept = self.store().lock().await.judge_reading_of(&id, kind, &artifact, &chosen.id).map_err(|why| self.ledger_fault(why))?;
        if let Some(mut kept) = kept.filter(|kept| kept.state == READING) {
            if self.review_going().lock().await.contains(&key) {
                return Ok(Judged::Going(reading_of(&kept)));
            }
            kept = self.died(kept);
            self.judge_kept(&id, &kept).await;
        }
        if !self.review_going().lock().await.insert(key.clone()) {
            // Another press started it between the read and here.
            let kept = self.store().lock().await.judge_reading_of(&id, kind, &artifact, &chosen.id).ok().flatten();
            if let Some(kept) = kept {
                return Ok(Judged::Going(reading_of(&kept)));
            }
        }
        let reading = KeptJudgeReading {
            id: self.mint().ulid().as_str().to_lowercase(),
            kind: kind.to_string(),
            artifact_id: artifact,
            title: ask.artifact.title.trim().to_string(),
            prompt: ask.prompt.trim().to_string(),
            judge: Some(chosen.id.clone()),
            judge_name: Some(chosen.name.clone()),
            state: READING.to_string(),
            asked_at: self.now().as_str().to_string(),
            finished_at: None,
            failed: None,
            read: false,
            cost_micros: None,
            notes: Vec::new(),
        };
        self.judge_kept(&id, &reading).await;
        let answer = reading_of(&reading);
        tokio::spawn(async move { self.judge_driven(id, reading, key, chosen.prompt, harness).await });
        Ok(Judged::Started(answer))
    }

    /// `send_judge_note`: the note goes to the agent as the person's message, then it is settled. **Sent
    /// before it is settled**, so a send that fails leaves it waiting.
    pub async fn judge_note_sent(self: Arc<Self>, send: SendJudgeNote) -> Result<JudgeReading, Refusal> {
        let (id, kept, at) = self.judge_note_held(&send.session_id, &send.reading, &send.note).await?;
        let note = &kept.notes[at];
        let settling = self.hosts().settling(&id, &format!("judge:{}:{}", kept.id, note.id));
        if note.settled.is_some() || settling.is_none() {
            return Ok(reading_of(&kept));
        }
        let sent = SendSessionMessage {
            session_id: SessionId::carried(&id),
            text: message(&kept, note),
            attachments: Vec::new(),
            mentions: Vec::new(),
            sketches: Vec::new(),
        };
        Arc::clone(&self).send_known(None, sent).await?;
        self.judge_note_settled(&id, &kept, at, JudgeNoteHow::Sent).await
    }

    /// `dismiss_judge_note`: the note is settled and the agent is told nothing.
    pub async fn judge_note_dismissed(self: Arc<Self>, dismiss: DismissJudgeNote) -> Result<JudgeReading, Refusal> {
        let (id, kept, at) = self.judge_note_held(&dismiss.session_id, &dismiss.reading, &dismiss.note).await?;
        let settling = self.hosts().settling(&id, &format!("judge:{}:{}", kept.id, kept.notes[at].id));
        if kept.notes[at].settled.is_some() || settling.is_none() {
            return Ok(reading_of(&kept));
        }
        self.judge_note_settled(&id, &kept, at, JudgeNoteHow::Dismissed).await
    }

    /// `mark_judge_read`: the person opened the notes. The agent is told nothing.
    pub async fn judge_marked_read(self: Arc<Self>, read: MarkJudgeRead) -> Result<JudgeReading, Refusal> {
        let id = read.session_id.as_str().trim().to_string();
        self.judged_job(&id).await?;
        let kept = {
            let mut store = self.store().lock().await;
            let held = store.mark_judge_read(&id, &read.reading).map_err(|why| self.ledger_fault(why))?;
            match held {
                true => store.judge_reading(&id, &read.reading).map_err(|why| self.ledger_fault(why))?,
                false => None,
            }
        };
        let kept = kept.ok_or_else(|| self.judge_refused(NO_SUCH_JUDGE_READING, &format!("no reading {} in this Job", read.reading)))?;
        let _ = self.published_hosted(&id).await;
        Ok(reading_of(&kept))
    }

    /// The Job's readings on its record. One the store says is reading that no task of this process holds
    /// died with the Fleet that ran it, and reads as failed until a press keeps it so.
    pub fn judge_readings_on_record(&self, id: &str, kept: &[KeptJudgeReading]) -> Vec<JudgeReading> {
        kept.iter()
            .map(|one| {
                // A set held this instant is a reading being started or ended, so it counts as going.
                let going = || {
                    let judge = one.judge.as_deref().unwrap_or(ADVERSARIAL);
                    self.review_going().try_lock().map_or(true, |going| going.contains(&going_key(id, &one.kind, &one.artifact_id, judge)))
                };
                match one.state == READING && !going() {
                    true => reading_of(&self.died(one.clone())),
                    false => reading_of(one),
                }
            })
            .collect()
    }

    /// The call, from the brief to the kept answer. **Whatever happens the reading ends**, so nothing is
    /// left reading.
    async fn judge_driven(self: Arc<Self>, id: String, mut reading: KeptJudgeReading, key: String, looks_for: String, harness: HostedHarness) {
        match self.judge_read(&id, &reading, &looks_for, harness).await {
            Ok((notes, cost)) => {
                reading.state = DONE.to_string();
                reading.notes = notes;
                reading.cost_micros = cost;
            }
            Err((said, cost)) => {
                reading.state = FAILED.to_string();
                reading.failed = Some(said);
                reading.cost_micros = cost;
            }
        }
        reading.finished_at = Some(self.now().as_str().to_string());
        self.judge_kept(&id, &reading).await;
        self.review_going().lock().await.remove(&key);
    }

    /// One call on `models.review`, on `harness`, shown the person's words, the artifact's and the repository's rules.
    async fn judge_read(&self, id: &str, reading: &KeptJudgeReading, looks_for: &str, harness: HostedHarness) -> Read {
        let spent = |said: &str| (said.to_string(), None);
        let reviewing = self.reviewing_on(harness).map_err(|why| (why, None))?;
        let (session, hosting) = self.judged_job(id).await.map_err(|_| spent("the Job is gone"))?;
        // A Job in a folder with no Manifest is read in that folder, with no base and no standing rules.
        let served = match hosting.manifest_id.is_empty() {
            true => None,
            false => Some(
                self.served_named(Some(&ManifestId::carried(&hosting.manifest_id))).map_err(|_| spent("the repository is not served"))?,
            ),
        };
        let root = served.as_ref().map_or(session.cwd.as_str(), |served| served.root()).to_string();
        let base = served.as_ref().and_then(|served| served.manifest().base());
        let rows = self.rows_of(id).await.map_err(|_| spent("the thread would not read"))?;
        let mut his = rows.iter().filter_map(|row| match row {
            SessionRow::Message { from: SessionVoice::You, text, .. } => Some(text.clone()),
            _ => None,
        });
        let request = his.next().unwrap_or_default();
        let later: Vec<String> = his.collect();
        let artifact = ipc::JudgeArtifact {
            kind: kind_of(&reading.kind),
            id: reading.artifact_id.clone(),
            title: reading.title.clone(),
        };
        let content = self.judge_content(id, &session, &hosting, (&root, base), &rows, &artifact).await.map_err(|why| spent(&why))?;
        let cap = self.tuned(|dials| dials.standing_rules_bytes);
        let standing = match &served {
            Some(served) => crate::judging::standing(served.manifest(), served.root(), cap),
            None => verification::Standing::unstated(),
        };
        let standing = standing.told(&crate::prompts::wording(&self.prompts()));
        let asked = brief(&Shown { request: &request, later: &later, artifact: &content, looks_for, prompt: &reading.prompt, standing: &standing });

        // The model the Job froze for a review where the harness takes it, else the harness's own.
        let frozen = self.review_model_of_job(id).await;
        let model = match crate::review_harness::model_on(harness, frozen, &self.models_on()) {
            Some(frozen) => adapter_traits::Model::named(&frozen).map_err(|why| (format!("the Job's review model is not one: {why:?}"), None))?,
            None => reviewing.model.clone(),
        };
        let ask = Ask::put(model, &asked, reviewing.environment.clone())
            .and_then(|ask| Ok(ask.reading(Reading::checkout(&root, READ_TURNS)?)))
            .map_err(|why| (format!("the question could not be put: {why:?}"), None))?;
        let (answered, micros) = asked_and_costed(&reviewing, &ask).await;
        let answer = answered.map_err(|why| {
            // The full output is Fleet's to keep, and the card gets one line of it.
            let envelope = Envelope::new(self.now(), Level::Warn, Component::Fleet, self.run().clone(), "a Judge's call did not answer")
                .with_field("job", FieldValue::Str(id.to_string()))
                .with_field("artifact", FieldValue::Str(format!("{} {}", reading.kind, reading.artifact_id)))
                .with_field("why", FieldValue::Str(why.to_string()));
            crate::transcript::note_aloud(&envelope);
            (why.in_a_line("judge"), micros)
        })?;
        let file = move |path: &str| std::fs::read_to_string(Path::new(&root).join(path)).ok();
        let notes = notes_read(&answer, &asked, &content, &file).map_err(|why| (format!("the answer was refused: {why}"), micros))?;
        Ok((notes.iter().map(note_kept).collect(), micros))
    }

    /// Keep the reading and publish the Job. **A store that will not take it does not stop the reading**:
    /// the Job is published from what the store holds, and a press reads it again.
    async fn judge_kept(&self, id: &str, kept: &KeptJudgeReading) {
        let _ = self.store().lock().await.keep_judge_reading(id, kept);
        let _ = self.published_hosted(id).await;
    }

    fn died(&self, mut kept: KeptJudgeReading) -> KeptJudgeReading {
        kept.state = FAILED.to_string();
        kept.failed = Some(DIED.to_string());
        kept.finished_at = Some(self.now().as_str().to_string());
        kept
    }

    /// The Job a Judge is asked about: one Fleet hosts, or it is unknown.
    async fn judged_job(&self, id: &str) -> Result<(KeptSession, KeptHosting), Refusal> {
        let store = self.store().lock().await;
        let found = store.session(id).and_then(|session| Ok((session, store.hosting(id)?))).map_err(|why| self.ledger_fault(why))?;
        match found {
            (Some(session), Some(hosting)) => Ok((session, hosting)),
            _ => Err(self.judge_refused(NO_SUCH_SESSION, &format!("no Job Fleet hosts is named {id}"))),
        }
    }

    /// The reading the Job holds, and where in it the note is.
    async fn judge_note_held(&self, session: &SessionId, reading: &str, note: &str) -> Result<(String, KeptJudgeReading, usize), Refusal> {
        let id = session.as_str().trim().to_string();
        self.judged_job(&id).await?;
        let kept = self.store().lock().await.judge_reading(&id, reading).map_err(|why| self.ledger_fault(why))?;
        let kept = kept.ok_or_else(|| self.judge_refused(NO_SUCH_JUDGE_READING, &format!("no reading {reading} in this Job")))?;
        let at = kept
            .notes
            .iter()
            .position(|one| one.id == note)
            .ok_or_else(|| self.judge_refused(NO_SUCH_JUDGE_NOTE, &format!("no note {note} in this reading")))?;
        Ok((id, kept, at))
    }

    async fn judge_note_settled(&self, id: &str, kept: &KeptJudgeReading, at: usize, how: JudgeNoteHow) -> Result<JudgeReading, Refusal> {
        let now = self.now().as_str().to_string();
        let settled = {
            let mut store = self.store().lock().await;
            store.settle_judge_note(id, &kept.id, &kept.notes[at].id, how_word(how), &now).map_err(|why| self.ledger_fault(why))?;
            store.judge_reading(id, &kept.id).map_err(|why| self.ledger_fault(why))?
        };
        let _ = self.published_hosted(id).await;
        Ok(reading_of(settled.as_ref().unwrap_or(kept)))
    }

    fn judge_refused(&self, code: &'static str, said: &str) -> Refusal {
        Refusal::NotFound(WireError::raised(code, said, self.run_id()))
    }
}

impl JudgeReadings for Fleet {
    async fn ask_judge(self: Arc<Self>, ask: AskJudge) -> Result<JudgeReading, Refusal> {
        self.judge_asked(ask).await
    }

    async fn send_judge_note(self: Arc<Self>, send: SendJudgeNote) -> Result<JudgeReading, Refusal> {
        self.judge_note_sent(send).await
    }

    async fn dismiss_judge_note(self: Arc<Self>, dismiss: DismissJudgeNote) -> Result<JudgeReading, Refusal> {
        self.judge_note_dismissed(dismiss).await
    }

    async fn mark_judge_read(self: Arc<Self>, read: MarkJudgeRead) -> Result<JudgeReading, Refusal> {
        self.judge_marked_read(read).await
    }

    async fn list_judge_types(self: Arc<Self>, manifest_id: Option<ManifestId>, project: Option<String>) -> Result<JudgeTypes, Refusal> {
        self.judge_types_read(manifest_id, project).await
    }

    async fn save_judge_type(self: Arc<Self>, manifest_id: ManifestId, save: SaveJudgeType) -> Result<JudgeTypes, Refusal> {
        self.judge_type_saved(manifest_id, save).await
    }

    async fn delete_judge_type(self: Arc<Self>, manifest_id: ManifestId, delete: DeleteJudgeType) -> Result<JudgeTypes, Refusal> {
        self.judge_type_deleted(manifest_id, delete).await
    }
}
