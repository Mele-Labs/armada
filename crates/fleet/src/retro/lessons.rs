//! Fleet's side of a retro's items: `api::Retros`, served from `fleet_retro`'s
//! [`RetroBook`](fleet_retro::RetroBook), and what reaches past the store.
//! `docs/concepts/retro.md`, *Agree and disagree*.
//!
//! **What stays here reaches another subsystem**: starting a Session on an
//! item and sending it the brief, filing an issue in the repository's tracker,
//! keeping a line in the Logbook, settling a Later item, and whether this Fleet
//! serves Armada's own repository. The item's reads and writes are the book's.

use std::sync::Arc;

use adapter_traits::{CleanupQueue, NotTracked};
use api::{HostedSessions, Logbook, Refusal, Retros};
use core_model::{LandsIn, LessonReader, LessonState};
use ipc::{
    FiledHow, LaterHow, Lesson, LessonFiled, LessonSessionStarted, Lessons, LessonsSessionStarted, LogbookKind, LogbookSection, ManifestId, Retro, RetroRecord, SendSessionMessage,
    SessionId, SettleLater, StartSession, TeachLogbookEntry, TeachSource, WireError,
};

use fleet_retro::serving::parsed_session;
use fleet_retro::session_missed::later_named;
use fleet_retro::starting::{brief_of, brief_of_many, issue_of, put_in_queue, source_of, Held, Item};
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

/// One Job asked for with no item named. A 422.
const LESSONS_NONE_NAMED: &str = "fleet.lessons_none_named";
/// One Job asked for an item that is not open, where the items do not all stand with one Job already. A 422.
const LESSONS_NOT_OPEN: &str = "fleet.lessons_not_open";
/// One Job asked for items whose fixes are worked in two repositories. A 422.
const LESSONS_IN_TWO_REPOSITORIES: &str = "fleet.lessons_in_two_repositories";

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

    /// Start one Session for several items. [`Fleet::started_from_many`] has it.
    async fn start_lessons_session(
        self: Arc<Self>,
        lesson_ids: Vec<String>,
    ) -> Result<LessonsSessionStarted, Refusal> {
        self.started_from_many(&lesson_ids).await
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
            harness: None,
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

    /// Start one Session for several items and send it one brief listing them all. `started_from`'s rules, held
    /// for the set: **every item is claimed, or none is**, and a set that stands with one Job answers with it.
    pub async fn started_from_many(
        self: &Arc<Self>,
        lesson_ids: &[String],
    ) -> Result<LessonsSessionStarted, Refusal> {
        let book = self.retro_book();
        let mut ids: Vec<&str> = Vec::new();
        for id in lesson_ids {
            if !ids.contains(&id.as_str()) {
                ids.push(id);
            }
        }
        if ids.is_empty() {
            return Err(Refusal::Unacceptable(WireError::raised(
                LESSONS_NONE_NAMED,
                "no retro item was named, so there is nothing to start a Job on".to_string(),
                self.run_id(),
            )));
        }
        let mut asked = Vec::new();
        for id in &ids {
            let (session, retro, ordinal) = parsed_session(id).ok_or_else(|| book.no_such_lesson(id))?;
            let item = Item::Session(session, retro, ordinal);
            let held = book.held_item(id, &item).await?;
            asked.push((item, held));
        }
        if let Some(standing) = standing_together(asked.iter().map(|(_, held)| held)) {
            return Ok(standing);
        }
        if let Some((_, held)) = asked.iter().find(|(_, held)| held.state != LessonState::Open) {
            return Err(self.not_all_open(held));
        }
        // Settled before anything is claimed, so a refusal leaves every item open.
        let mut manifest: Option<ManifestId> = None;
        for (id, (item, held)) in ids.iter().zip(&asked) {
            let here = self.lesson_repository(id, item, held).await?;
            match &manifest {
                Some(first) if *first != here => {
                    return Err(Refusal::Unacceptable(WireError::raised(
                        LESSONS_IN_TWO_REPOSITORIES,
                        format!(
                            "{id} is worked in {}, and {} in {}, so one Job cannot take them both",
                            here.as_str(),
                            ids[0],
                            first.as_str()
                        ),
                        self.run_id(),
                    )));
                }
                Some(_) => {}
                None => manifest = Some(here),
            }
        }
        let Some(manifest) = manifest else { unreachable!("one item at least was named") };
        let root = self.served_named(Some(&manifest)).ok().map(|served| served.root().to_string());
        if let Some((queue, root)) = root.and_then(|root| Some((self.trackers().cleanup_queue(&root)?, root))) {
            return self.filed_for_cleanup(&ids, &asked, queue, root).await;
        }
        if let Some(standing) = self.claimed_every(&ids, &asked).await? {
            return Ok(standing);
        }
        let one_retro = asked.iter().all(|(_, held)| held.lesson.session.id == asked[0].1.lesson.session.id);
        let title = match (asked.as_slice(), one_retro.then(|| asked[0].1.lesson.session.title.clone()).flatten()) {
            ([(_, held)], _) => held.line.title.clone(),
            (_, Some(job)) => Some(format!("Retro fixes for {job}")),
            ([(_, held), ..], None) => held.line.title.clone(),
            ([], None) => None,
        };
        let start = StartSession {
            harness: None,
            project: None,
            manifest_id: manifest,
            title,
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
                // No Session came of it, so every item is as it was.
                for (item, _) in &asked {
                    book.reopen_lesson_item(item).await;
                }
                return Err(refused);
            }
        };
        // Kept before it is sent, as `started_from` keeps it.
        let mut lessons = Vec::new();
        let mut lines = Vec::new();
        for (id, (item, _)) in ids.iter().zip(&asked) {
            book.keep_lesson_item_session(item, &started).await?;
            let held = book.held_item(id, item).await?;
            self.later_answered(&held.lesson, LaterHow::Dropped, None, Some(format!("Job {started} was started for it."))).await;
            lines.push((held.line.clone(), source_of(&held.lesson)));
            lessons.push(held.lesson);
        }
        let brief = brief_of_many(&lines.iter().map(|(line, source)| (line, source.clone())).collect::<Vec<_>>());
        let sent = Arc::clone(self)
            .send_session_message(SendSessionMessage {
                session_id: SessionId::carried(started.clone()),
                text: brief.clone(),
                attachments: Vec::new(),
                mentions: Vec::new(),
                sketches: Vec::new(),
            })
            .await;
        let send_failed = sent.err().map(|refused| refused.error().message.clone());
        if let Some(why) = &send_failed {
            for (item, _) in &asked {
                book.keep_lesson_item_send_failed(item, why).await?;
            }
        }
        Ok(LessonsSessionStarted { lessons, session_id: started, brief, send_failed, filed: Vec::new() })
    }

    /// Claim every item, or none: `Some` with the answer that stands where another press took one first.
    async fn claimed_every(&self, ids: &[&str], asked: &[(Item, Held)]) -> Result<Option<LessonsSessionStarted>, Refusal> {
        let book = self.retro_book();
        for (claimed, (item, _)) in asked.iter().enumerate() {
            let took = book.claim_lesson_item(item).await;
            if took.as_ref().is_ok_and(|took| *took) {
                continue;
            }
            for (item, _) in &asked[..claimed] {
                book.reopen_lesson_item(item).await;
            }
            took?;
            // Somebody pressed first. Their answer stands where it is one Job for the set.
            let mut again = Vec::new();
            for (id, (item, _)) in ids.iter().zip(asked) {
                again.push(book.held_item(id, item).await?);
            }
            return match standing_together(again.iter()) {
                Some(standing) => Ok(Some(standing)),
                None => Err(self.not_all_open(again.iter().find(|held| held.state != LessonState::Open).unwrap_or(&again[0]))),
            };
        }
        Ok(None)
    }

    /// The ticked items of a repository that keeps a cleanup queue, **answered at once**: each claimed as one Job's
    /// would be and `filing`, then filed there for the Cleanup Job one by one, or added to the open issue that already
    /// says it. No Job starts. Each one's `bd` runs for seconds, and Bridge reads where each stands by reading the
    /// retro again.
    async fn filed_for_cleanup(
        self: &Arc<Self>,
        ids: &[&str],
        asked: &[(Item, Held)],
        queue: Arc<dyn CleanupQueue + Send + Sync>,
        root: String,
    ) -> Result<LessonsSessionStarted, Refusal> {
        let book = self.retro_book();
        if let Some(standing) = self.claimed_every(ids, asked).await? {
            return Ok(standing);
        }
        let mut lessons = Vec::new();
        let mut filed = Vec::new();
        let mut work = Vec::new();
        for (id, (item, held)) in ids.iter().zip(asked) {
            let filing = LessonFiled { lesson_id: id.to_string(), how: FiledHow::Filing, issue: None, why: None };
            book.note_filing(filing.clone());
            filed.push(filing);
            lessons.push(book.held_item(id, item).await?.lesson);
            work.push((id.to_string(), issue_of(&held.line, &source_of(&held.lesson))));
        }
        let fleet = Arc::clone(self);
        tokio::spawn(async move { fleet.filed_one_by_one(work, queue, root).await });
        Ok(LessonsSessionStarted { lessons, session_id: String::new(), brief: String::new(), send_failed: None, filed })
    }

    /// Put each item in the cleanup queue in turn, keeping where each lands. **One the tracker refuses is open
    /// again with its reason, and the rest carry on.**
    async fn filed_one_by_one(&self, work: Vec<(String, (String, String))>, queue: Arc<dyn CleanupQueue + Send + Sync>, root: String) {
        let book = self.retro_book();
        for (id, (title, body)) in work {
            let Some((session, retro, ordinal)) = parsed_session(&id) else { continue };
            let item = Item::Session(session, retro, ordinal);
            let (queue, root) = (Arc::clone(&queue), root.clone());
            let put = tokio::task::spawn_blocking(move || put_in_queue(queue.as_ref(), &root, &title, &body))
                .await
                .unwrap_or_else(|why| Err(NotTracked::of("filing a cleanup issue", why.to_string())));
            let landed = match put {
                Ok((issue, how)) => book.keep_lesson_item_issue(&item, &issue).await.map(|()| (issue, how)).map_err(|refused| refused.error().message.clone()),
                Err(why) => Err(why.said),
            };
            match landed {
                Ok((issue, how)) => {
                    book.note_filing(LessonFiled { lesson_id: id.clone(), how, issue: Some(issue.clone()), why: None });
                    if let Ok(held) = book.held_item(&id, &item).await {
                        self.later_answered(&held.lesson, LaterHow::Filed, Some(issue), None).await;
                    }
                }
                Err(why) => {
                    book.reopen_lesson_item(&item).await;
                    book.note_filing(LessonFiled { lesson_id: id, how: FiledHow::Refused, issue: None, why: Some(why) });
                }
            }
        }
    }

    /// Mark each item whose fix is worked in a repository that keeps a cleanup queue, as Start then files it there,
    /// and where one a press sent there stands. `job_manifest` is the repository the retro's own Job worked in.
    pub fn mark_for_cleanup(&self, items: &mut [ipc::RetroItem], job_manifest: Option<&str>) {
        let keeps = |manifest: Option<ManifestId>| {
            let root = manifest.and_then(|manifest| self.served_named(Some(&manifest)).ok()).map(|served| served.root().to_string());
            root.is_some_and(|root| self.trackers().cleanup_queue(&root).is_some())
        };
        let job = keeps(job_manifest.filter(|id| !id.is_empty()).map(ManifestId::carried));
        let armada = keeps(self.armadas_own());
        for item in items {
            item.for_cleanup = match item.lands_in.map(|place| place.as_wire()) {
                Some("armada") => armada,
                Some(_) => job,
                None => false,
            };
            item.cleanup_filing = self.retro_book().filing_of(&item.id);
        }
    }

    fn not_all_open(&self, held: &Held) -> Refusal {
        Refusal::Unacceptable(WireError::raised(
            LESSONS_NOT_OPEN,
            format!("{} is {}, so it is not one to start a Job on", held.lesson.id, held.state.as_wire()),
            self.run_id(),
        ))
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

/// Where every item already stands with one and the same Job, that Job, as a second press reads it: **nothing is
/// started or sent**, and the brief is rebuilt.
fn standing_together<'a>(held: impl Iterator<Item = &'a Held>) -> Option<LessonsSessionStarted> {
    let held: Vec<&Held> = held.collect();
    let session_id = held.first()?.lesson.session_proposed.clone()?;
    if held.iter().any(|one| one.state == LessonState::Open || one.lesson.session_proposed.as_deref() != Some(session_id.as_str())) {
        return None;
    }
    let lines: Vec<_> = held.iter().map(|one| (&one.line, source_of(&one.lesson))).collect();
    Some(LessonsSessionStarted {
        brief: brief_of_many(&lines),
        send_failed: held.iter().find_map(|one| one.send_failed.clone()),
        session_id,
        lessons: held.into_iter().map(|one| one.lesson.clone()).collect(),
        filed: Vec::new(),
    })
}
