//! Fleet's side of a retro's items: `api::Retros`, served from `fleet_retro`'s
//! [`RetroBook`](fleet_retro::RetroBook), and what reaches past the store.
//! `docs/concepts/retro.md`, *Agree and disagree* and *Start Session*.
//!
//! **What stays here reaches another subsystem**: starting a Session on an
//! item and sending it the brief, and whether this Fleet serves Armada's own
//! repository. The item's reads and writes are the book's.

use std::sync::Arc;

use api::{HostedSessions, Refusal, Retros};
use core_model::{LandsIn, LessonState};
use ipc::{
    Lesson, LessonSessionStarted, Lessons, ManifestId, Retro, RetroRecord, SendSessionMessage, SessionId, StartSession, WireError,
};

use fleet_retro::serving::parsed_session;
use fleet_retro::starting::{brief_of, source_of, Item};
use fleet_retro::{ARMADAS_OWN, LESSON_NAMES_NO_PLACE};
use crate::daemon::Fleet;

/// A `kit` item: Kit is no repository, so there is nothing to work on. A 422.
const NOTHING_TO_WORK_ON: &str = "fleet.lesson_session_nothing_to_work_on";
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

    /// Start a Session for an item. [`Fleet::started_from`] has it.
    async fn start_lesson_session(
        self: Arc<Self>,
        lesson_id: String,
    ) -> Result<ipc::LessonSessionStarted, Refusal> {
        self.started_from(&lesson_id).await
    }

    /// Disagree with an item. `fleet_retro::agreeing` has it.
    async fn disagree_lesson(&self, lesson_id: String) -> Result<Lesson, Refusal> {
        self.retro_book().disagreed_with(&lesson_id).await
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
        let Some(place) = held.line.lands_in else {
            return Err(Refusal::Unacceptable(WireError::raised(
                LESSON_NAMES_NO_PLACE,
                format!("{lesson_id} names no place its fix lands, so there is no repository to start a Job in"),
                self.run_id(),
            )));
        };
        // Settled before anything is claimed, so a refusal leaves the item open.
        let manifest = match place {
            LandsIn::Kit => {
                return Err(Refusal::Unacceptable(WireError::raised(
                    NOTHING_TO_WORK_ON,
                    format!(
                        "{lesson_id} is a change to Kit, which is no repository, so there is \
                         nothing to work on. Agree with it instead"
                    ),
                    self.run_id(),
                )));
            }
            LandsIn::Armada => self.armada_served(lesson_id)?,
            LandsIn::Manifest => book.item_repository(lesson_id, &item).await?,
        };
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
                     repository (`{ARMADAS_OWN}`), so there is nowhere to start a Job for it. \
                     Serving it, then agreeing again, starts one"
                ),
                self.run_id(),
            ))
        })
    }
}
