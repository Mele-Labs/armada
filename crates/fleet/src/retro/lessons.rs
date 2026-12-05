//! Fleet's side of a retro's items: `api::Retros`, served from `fleet_retro`'s
//! [`RetroBook`](fleet_retro::RetroBook), and what reaches past the store.
//! `docs/concepts/retro.md`, *Agree and disagree*.
//!
//! **What stays here reaches another subsystem**: starting a Session on an
//! item and sending it the brief, filing an issue in the repository's tracker,
//! keeping a line in the Logbook, settling a Later item, and whether this Fleet
//! serves Armada's own repository. The item's reads and writes are the book's.

use std::sync::Arc;

use api::{HostedSessions, Logbook, Refusal, Retros};
use core_model::{LandsIn, LessonReader, LessonState};
use ipc::{
    LaterHow, Lesson, LessonSessionStarted, Lessons, LogbookKind, LogbookSection, ManifestId, Retro, RetroRecord, SendSessionMessage,
    SessionId, SettleLater, StartSession, TeachLogbookEntry, TeachSource, WireError,
};

use fleet_retro::serving::parsed_session;
use fleet_retro::session_missed::later_named;
use fleet_retro::starting::{brief_of, issue_of, source_of, Held, Item};
use fleet_retro::{ARMADAS_OWN, LESSON_NAMES_NO_PLACE};
use crate::daemon::Fleet;

/// The repository an issue would be filed in has no tracker Fleet can file in. A 422.
const NOT_FILABLE: &str = "fleet.lesson_not_filable";
/// The tracker refused the issue, and the item is open again.
const NOT_FILED: &str = "fleet.lesson_not_filed";
/// An item the owner reads is no line to keep. A 422.
const NOTHING_TO_KEEP: &str = "fleet.lesson_nothing_to_keep";
/// A fix that lands in Armada, and the repository Armada is built in is not
/// one this Fleet serves. A 422.
const ARMADA_NOT_SERVED: &str = "fleet.lesson_armada_not_served";

impl Retros for Fleet {
    /// Every written retro's items, newest first. `fleet_retro::serving` has it.
    async fn list_lessons(
        &self,
        manifest_id: Option<ManifestId>,
        lands_in: Option<ipc::LandsIn>,
        state: Option<ipc::LessonState>,
        most: u32,
    ) -> Result<Lessons, Refusal> {
        self.retro_book().list_lessons(manifest_id, lands_in, state, most).await
    }

    async fn get_session_retro(
        &self,
        session_id: String,
        retro: Option<i64>,
    ) -> Result<Retro, Refusal> {
        self.read_session_retro(&session_id, retro).await
    }

    async fn write_session_retro(
        self: Arc<Self>,
        session_id: String,
    ) -> Result<Retro, Refusal> {
        Fleet::write_session_retro(&self, &session_id).await
    }

    async fn get_retro_worked_with(&self, session_id: String) -> Result<ipc::WorkedWith, Refusal> {
        self.read_worked_with(&session_id).await
    }

    async fn hand_retro_worked_with(
        self: Arc<Self>,
        session_id: String,
        hand: ipc::HandWorked,
    ) -> Result<ipc::WorkedWith, Refusal> {
        self.hand_worked_with(&session_id, hand).await
    }

    /// Start a Session for an item. [`Fleet::started_from`] has it.
    async fn start_lesson_session(
        self: Arc<Self>,
        lesson_id: String,
    ) -> Result<ipc::LessonSessionStarted, Refusal> {
        self.started_from(&lesson_id).await
    }

    /// Disagree with an item. `fleet_retro::agreeing` has it.
    async fn disagree_lesson(&self, lesson_id: String) -> Result<Lesson, Refusal> {
        let lesson = self.retro_book().disagreed_with(&lesson_id).await?;
        if lesson.state.domain() == LessonState::Discarded {
            self.later_answered(&lesson, LaterHow::Dropped, None, None).await;
        }
        Ok(lesson)
    }

    /// File an issue for an item. [`Fleet::filed_from`] has it.
    async fn file_lesson(&self, lesson_id: String) -> Result<Lesson, Refusal> {
        self.filed_from(&lesson_id).await
    }

    /// Keep an item's line. [`Fleet::kept_from`] has it.
    async fn keep_lesson(&self, lesson_id: String) -> Result<Lesson, Refusal> {
        self.kept_from(&lesson_id).await
    }

    /// Read the open items together. `fleet_retro::reviewing` has it.
    async fn review_lessons(
        &self,
        manifest_id: Option<ManifestId>,
    ) -> Result<ipc::LessonReview, Refusal> {
        self.retro_book().reviewed(manifest_id, &self.prompts(), self.writing_retros()).await
    }

    /// Answer a question about an item. `fleet_retro::asking` has it, and the
    /// record it cites is read here.
    async fn ask_lesson(
        &self,
        lesson_id: String,
        ask: ipc::LessonAsk,
    ) -> Result<ipc::AskLessonAnswer, Refusal> {
        self.retro_book()
            .asked_about(&lesson_id, ask, &self.prompts(), self.writing_retros(), |session, retro| {
                self.retro_record(session, retro)
            })
            .await
    }
}

impl Fleet {
    /// Start a Session for an item and send it the brief.
    pub async fn started_from(
        self: &Arc<Self>,
        lesson_id: &str,
    ) -> Result<LessonSessionStarted, Refusal> {
        let book = self.retro_book();
        let (session, retro, ordinal) =
            parsed_session(lesson_id).ok_or_else(|| book.no_such_lesson(lesson_id))?;
        let item = Item::Session(session, retro, ordinal);
        let held = book.held_item(lesson_id, &item).await?;
        if held.state != LessonState::Open {
            return book.standing_session(held).await;
        }
        // Settled before anything is claimed, so a refusal leaves the item open.
        let manifest = self.lesson_repository(lesson_id, &item, &held).await?;
        if !book.claim_lesson_item(&item).await? {
            // Somebody pressed first. Their answer stands.
            let held = book.held_item(lesson_id, &item).await?;
            return book.standing_session(held).await;
        }
        let start = StartSession {
            project: None,
            manifest_id: manifest,
            title: held.line.title.clone(),
            model: None,
            effort: None,
            mode: None,
            root: None,
            fork: None,
            request: None,
            after: None,
            held: false,
            project_rows: Vec::new(),
            on_your_words: None,
            workflow: None,
        };
        let started = match HostedSessions::start_session(self.as_ref(), start).await {
            Ok(record) => record.id.as_str().to_string(),
            Err(refused) => {
                // No Session came of it, so the item is as it was.
                book.reopen_lesson_item(&item).await;
                return Err(refused);
            }
        };
        // **Kept before it is sent**, so a refused send leaves the item agreed
        // with a Session that exists. A started Session cannot be taken back
        // cleanly (it has a row and may be opened), so the item is not reopened.
        book.keep_lesson_item_session(&item, &started).await?;
        let held = book.held_item(lesson_id, &item).await?;
        self.later_answered(&held.lesson, LaterHow::Dropped, None, Some(format!("Job {started} was started for it."))).await;
        let brief = brief_of(&held.line, &source_of(&held.lesson));
        let sent = Arc::clone(self)
            .send_session_message(SendSessionMessage {
                session_id: SessionId::carried(started.clone()),
                text: brief.clone(),
                attachments: Vec::new(),
                mentions: Vec::new(),
                sketches: Vec::new(),
            })
            .await;
        // **Not an error**: the Session exists and the item is agreed with it, so
        // the answer is 200 and `send_failed` says why nothing was sent.
        let send_failed = sent.err().map(|refused| refused.error().message.clone());
        if let Some(why) = &send_failed {
            book.keep_lesson_item_send_failed(&item, why).await?;
        }
        Ok(LessonSessionStarted { brief, session_id: started, lesson: held.lesson, send_failed })
    }

    /// File an issue for an item. **The first press wins**, as it does for a Job started on one.
    pub async fn filed_from(&self, lesson_id: &str) -> Result<Lesson, Refusal> {
        let book = self.retro_book();
        let (session, retro, ordinal) =
            parsed_session(lesson_id).ok_or_else(|| book.no_such_lesson(lesson_id))?;
        let item = Item::Session(session.clone(), retro, ordinal);
        let held = book.held_item(lesson_id, &item).await?;
        if held.state != LessonState::Open {
            let filed = held.lesson.issue_filed.is_some();
            return book.standing_answer(held, filed);
        }
        let manifest = self.lesson_repository(lesson_id, &item, &held).await?;
        let served = self.served_named(Some(&manifest))?;
        // A fix in Armada is filed where Armada's are, whatever project the Job is in.
        let project = match held.line.lands_in {
            Some(LandsIn::Armada) => None,
            _ => self.project_of_job(&session).await,
        };
        let Some(backlog) = self.backlog_for_job(&served, project.as_deref()) else {
            return Err(Refusal::Unacceptable(WireError::raised(
                NOT_FILABLE,
                format!("{} has no tracker Fleet can file an issue in", manifest.as_str()),
                self.run_id(),
            )));
        };
        if !book.claim_lesson_item(&item).await? {
            let held = book.held_item(lesson_id, &item).await?;
            let filed = held.lesson.issue_filed.is_some();
            return book.standing_answer(held, filed);
        }
        let (title, body) = issue_of(&held.line, &source_of(&held.lesson));
        let root = served.root().to_string();
        let filed = crate::plan_mirroring::writing(&backlog, move |door| door.file(&root, &title, &body)).await;
        let issue = match filed {
            Ok(issue) => issue,
            Err(why) => {
                book.reopen_lesson_item(&item).await;
                return Err(Refusal::Fault(WireError::raised(
                    NOT_FILED,
                    format!("no issue was filed for {lesson_id}: {}", why.said),
                    self.run_id(),
                )));
            }
        };
        book.keep_lesson_item_issue(&item, &issue).await?;
        let lesson = book.held_item(lesson_id, &item).await?.lesson;
        self.later_answered(&lesson, LaterHow::Filed, Some(issue), None).await;
        Ok(lesson)
    }

    /// Keep an item's line: in the Logbook of the repository its Job worked in where later Jobs read it, and
    /// as `accepted` alone where the first mate does, since there is none yet to be told.
    pub async fn kept_from(&self, lesson_id: &str) -> Result<Lesson, Refusal> {
        let book = self.retro_book();
        let (session, retro, ordinal) =
            parsed_session(lesson_id).ok_or_else(|| book.no_such_lesson(lesson_id))?;
        let item = Item::Session(session.clone(), retro, ordinal);
        let held = book.held_item(lesson_id, &item).await?;
        if held.state != LessonState::Open {
            let kept = held.state == LessonState::Accepted;
            return book.standing_answer(held, kept);
        }
        let entry = match held.line.reader {
            Some(LessonReader::FutureJobs) => {
                let manifest = book.item_repository(lesson_id, &item).await?;
                let repository = self.served_named(Some(&manifest))?.root().to_string();
                let teach = TeachLogbookEntry {
                    section: LogbookSection::Repo,
                    repository: Some(repository),
                    project: None,
                    kind: LogbookKind::Gotcha,
                    text: held.line.fix.clone().unwrap_or_else(|| held.line.said.clone()),
                    paths: Vec::new(),
                    source: held.line.evidence.first().map(|cite| TeachSource { session_id: session, cite: cite.clone() }),
                };
                Some(self.teach_logbook_entry(teach).await?.id)
            }
            Some(LessonReader::FirstMate) => None,
            Some(LessonReader::Owner) | None => {
                return Err(Refusal::Unacceptable(WireError::raised(
                    NOTHING_TO_KEEP,
                    format!("{lesson_id} is yours to resolve or file, so there is no line to keep"),
                    self.run_id(),
                )));
            }
        };
        book.accept_lesson_item(&item, entry.as_deref()).await?;
        Ok(book.held_item(lesson_id, &item).await?.lesson)
    }

    /// The repository an item's fix is worked and filed in. **Kit is no repository**, so a fix in it is worked
    /// where the retro's own Job was.
    async fn lesson_repository(&self, lesson_id: &str, item: &Item, held: &Held) -> Result<ManifestId, Refusal> {
        match held.line.lands_in {
            Some(LandsIn::Armada) => self.armada_served(lesson_id),
            Some(LandsIn::Kit | LandsIn::Manifest) => self.retro_book().item_repository(lesson_id, item).await,
            None => Err(Refusal::Unacceptable(WireError::raised(
                LESSON_NAMES_NO_PLACE,
                format!("{lesson_id} names no place its fix lands, so there is no repository to work in"),
                self.run_id(),
            ))),
        }
    }

    /// Settle the Later item `lesson` is, where it is one. **One settled already, or an ended Job's, stays as it is.**
    async fn later_answered(&self, lesson: &Lesson, how: LaterHow, issue: Option<String>, reason: Option<String>) {
        let (Some(id), Some((session, _, _))) = (later_named(&lesson.evidence), parsed_session(&lesson.id)) else {
            return;
        };
        let settle = SettleLater { id, how, issue, reason, session_id: Some(SessionId::carried(session)), misread: false };
        let _ = self.later_settled(None, settle).await;
    }

    /// The record a Session's numbered retro was written from, as it reads now.
    /// **A record that will not read is empty**, and an ask then has no rows to show.
    async fn retro_record(&self, session: String, retro: i64) -> RetroRecord {
        self.read_session_retro(&session, Some(retro))
            .await
            .map(|retro| retro.record)
            .unwrap_or_default()
    }

    /// Armada's own repository, where this Fleet serves it.
    pub fn armadas_own(&self) -> Option<ManifestId> {
        let own = ManifestId::carried(ARMADAS_OWN);
        self.served_named(Some(&own)).is_ok().then_some(own)
    }

    /// [`Self::armadas_own`], or the refusal for a fix in Armada.
    fn armada_served(&self, lesson_id: &str) -> Result<ManifestId, Refusal> {
        self.armadas_own().ok_or_else(|| {
            Refusal::Unacceptable(WireError::raised(
                ARMADA_NOT_SERVED,
                format!(
                    "{lesson_id} is a fix in Armada, and this Fleet does not serve Armada's own \
                     repository (`{ARMADAS_OWN}`), so there is nowhere to work on it. \
                     Serving it, then pressing again, does"
                ),
                self.run_id(),
            ))
        })
    }
}
