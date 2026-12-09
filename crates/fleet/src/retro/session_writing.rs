//! A Session's retro: gathered from what Fleet keeps of it since the last one,
//! one model call, kept. `docs/concepts/retro.md`, *A Session's retro*.
//!
//! **Written on a person's press, and when a Job claims done** (off the turn,
//! once the claim's turn ends: `crate::done_claims`). Each covers from where the
//! one before ended, so a Session that is pressed twice gets two.

use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant as Clock};

use adapter_traits::{Ask, Model};
use adapters::HostedHarness;
use api::Refusal;
use ipc::{
    ManifestId, PlanLandsInState, RecordLanded, Retro, RetroRecord, RetroStage, RetroState, SessionRow,
    SessionTurn, SessionVoice, WireError,
};
use store::{KeptSession, KeptSessionRetro, RetroLine};

use fleet_retro::live::Live;
use fleet_retro::record::cites;
use fleet_retro::serving::{item_of, session_lesson_id};
use fleet_retro::session_missed::{add, later_lines, Missed};
use fleet_retro::session_question::{question_with, Resolved};
use fleet_retro::session_record::{assembled, has_news, SessionSources};
use fleet_retro::session_writing::{note_asked, session_of};
use super::session_files::transcripts_of;
use crate::clashing::{base_of, Who};
use crate::daemon::Fleet;
use crate::judging::Explaining;
use crate::plan_keeping::pulls_read;
use crate::session_host::replacing::held_healed;

/// A second press, while the first is still writing.
const BEING_WRITTEN: &str = "fleet.session_retro_being_written";
/// No Session by that id: the session host's own code, since one code is one failure.
use crate::session_host::NO_SUCH_SESSION;
/// The retro call failed or its answer would not read.
const RETRO_FAILED: &str = "fleet.session_retro_failed";

/// The most earlier items the model is shown to match friction that came back.
const MOST_RESOLVED: u32 = 40;

/// How long Fleet waits for a live agent to answer what got in its way. A
/// turn that has not ended by then is left, and the retro is written without.
const NOTE_WAIT: Duration = Duration::from_secs(90);

impl Fleet {
    /// Keep that a Session's process came back. **A restart that will not
    /// keep fails nothing**: the process is already back.
    pub async fn kept_restart(&self, session: &str, kind: &str, said: Option<&str>) {
        let at = self.now();
        let _ = self
            .store()
            .lock()
            .await
            .keep_session_restart(session, at.as_str(), kind, said);
    }

    /// Write a Session's retro now, covering what happened since its last.
    /// **Answers when it is written.** Refused while one is being written for
    /// the Session, and where there is nothing new to write about.
    pub async fn write_session_retro(
        self: &Arc<Self>,
        session_id: &str,
    ) -> Result<Retro, Refusal> {
        let runtime = self.hosts().of(session_id);
        if runtime.writing_retro.swap(true, Ordering::AcqRel) {
            return Err(Refusal::IllegalMove(WireError::raised(
                BEING_WRITTEN,
                format!("a retro of job {session_id} is being written"),
                self.run_id(),
            )));
        }
        let _free = FreeOnDrop(Arc::clone(&runtime));
        let (session, last) = self.session_and_last_retro(session_id).await?;
        let since = last.as_ref().map(|kept| kept.covers_to.clone());
        let until = self.now().as_str().to_string();
        let gathered = self
            .session_sources(&session, since.as_deref(), &until, None)
            .await?;
        if !has_news(&gathered.thread, since.as_deref(), &until) {
            return match last {
                Some(kept) => self.session_retro_view(&session, Some(kept)).await,
                None => Err(self.retro_book().nothing_new(session_id)),
            };
        }
        let pending = self.store().lock().await
            .pending_session_retro_note(session_id, since.as_deref())
            .map_err(|why| self.refusal(crate::adrift::Adrift::Reading(store::ReadError::Unreadable(why))))?;
        let asking = if pending.is_none() { self.askable(session_id).await } else { None };
        let first = if asking.is_some() {
            RetroStage::AskingAgent
        } else {
            RetroStage::ReadingRecord
        };
        let mut live = self.retro_opened(session_id, first).await;
        let wrote = async {
            let note = match asking {
                Some(runtime) => {
                    let note = self.agent_note(session_id, since.as_deref(), runtime).await;
                    if let Some((at, said)) = &note {
                        self.store().lock().await
                            .keep_pending_session_retro_note(session_id, since.as_deref(), at, said)
                            .map_err(|why| self.refusal(crate::adrift::Adrift::Writing(why)))?;
                    }
                    note
                }
                None => pending,
            };
            self.retro_staged(&mut live, RetroStage::ReadingRecord)
                .await;
            let until = self.now().as_str().to_string();
            let note = note.filter(|(_, text)| {
                let plain = text.trim_matches(|c: char| !c.is_alphanumeric());
                !plain.is_empty() && !plain.eq_ignore_ascii_case("nothing")
            });
            self.written_for(&session, since.as_deref(), &until, note, &mut live)
                .await
        }
        .await;
        self.retro_closed(&mut live, &wrote, |kept| kept.retro_id)
            .await;
        self.session_retro_view(&session, Some(wrote?)).await
    }

    /// The newest retro of a Session as the wire has it, `pending` where it
    /// has none.
    pub async fn read_session_retro(
        &self,
        session_id: &str,
        retro: Option<i64>,
    ) -> Result<Retro, Refusal> {
        let (session, last) = self.session_and_last_retro(session_id).await?;
        let kept = match retro {
            None => last,
            Some(n) => Some(
                self.store()
                    .lock()
                    .await
                    .session_retro(session_id, n)
                    .map_err(|why| {
                        self.refusal(crate::adrift::Adrift::Reading(
                            store::ReadError::Unreadable(why),
                        ))
                    })?
                    .ok_or_else(|| {
                        Refusal::NotFound(WireError::raised(
                            NO_SUCH_SESSION,
                            format!("job {session_id} has no retro numbered {n}"),
                            self.run_id(),
                        ))
                    })?,
            ),
        };
        self.session_retro_view(&session, kept).await
    }

    pub(super) async fn session_and_last_retro(
        &self,
        id: &str,
    ) -> Result<(KeptSession, Option<KeptSessionRetro>), Refusal> {
        let store = self.store().lock().await;
        let session = store.session(id).map_err(|why| self.ledger_fault(why))?;
        let Some(session) = session else {
            return Err(Refusal::NotFound(WireError::raised(
                NO_SUCH_SESSION,
                format!("no job is named {id}"),
                self.run_id(),
            )));
        };
        let last = store.latest_session_retro(id).map_err(|why| {
            self.refusal(crate::adrift::Adrift::Reading(
                store::ReadError::Unreadable(why),
            ))
        })?;
        Ok((session, last))
    }

    /// Retros use the harness in the Job's ledger and the model from its last turn.
    async fn writing_for_job(&self, session: &KeptSession) -> Result<Explaining, String> {
        let harness = HostedHarness::named(&session.harness)
            .ok_or_else(|| format!("the Job's harness is unknown: {}", session.harness))?;
        let (hosting, reported) = {
            let store = self.store().lock().await;
            let hosting = store.hosting(&session.id)
                .map_err(|why| format!("the Job's hosting could not be read: {why}"))?;
            let reported = store.effective_session_model(&session.id, harness.ledger())
                .map_err(|why| format!("the Job's effective model could not be read: {why}"))?;
            (hosting, reported)
        };
        let reported = reported.or_else(|| self.hosts().terminals().facts_of(&session.id).and_then(|facts| facts.model));
        let named = reported.or_else(|| {
            let hosting = hosting.as_ref()?;
            match hosting.turn_model.as_ref() {
                Some(model) => (!model.trim().is_empty()).then(|| model.clone()),
                None => self.model_for(harness, hosting),
            }
        });
        let mut explaining = self.explaining()
            .map_err(|_| String::from("the call could not be put together on this machine"))?;
        let model = match harness {
            HostedHarness::AgentCli => named.unwrap_or_else(|| self.session_model()),
            HostedHarness::Codex => {
                let codex = self.hosts().processes().codex_path()
                    .ok_or_else(|| String::from("Codex is not installed on this Mac"))?;
                let model = named.or_else(|| self.codex_models_held(Some(&codex)).0.into_iter().next().map(|model| model.name))
                    .ok_or_else(|| String::from("Codex offers no model to write the retro"))?;
                explaining.client = Arc::new(adapters::CodexAsk::at(codex).through(self.harness_setup().proxy()));
                model
            }
        };
        explaining.model = Model::named(&model)
            .map_err(|_| format!("the Job's model could not be used: {model}"))?;
        Ok(explaining)
    }

    /// The model call over the record, and the retro kept.
    async fn written_for(
        &self,
        session: &KeptSession,
        since: Option<&str>,
        until: &str,
        note: Option<(String, String)>,
        live: &mut Live,
    ) -> Result<KeptSessionRetro, Refusal> {
        let note_ref = note.as_ref().map(|(at, said)| (at.as_str(), said.as_str()));
        let mut gathered = self
            .session_sources(session, since, until, note_ref)
            .await?;
        self.missed_in(&mut gathered, session, since, until).await?;
        let resolved = self.resolved_items(session).await?;
        let failed =
            |why: &str| Refusal::Fault(WireError::raised(RETRO_FAILED, why, self.run_id()));
        let explaining = self
            .writing_for_job(session)
            .await
            .map_err(|why| failed(&why))?;
        // A store that will not say what the Job worked with costs that part, never the retro.
        let worked = fleet_retro::worked::listed(&*self.store().lock().await, &session.id, &gathered.thread).unwrap_or_default();
        let question = question_with(&self.prompts(), &gathered.record, session.title.as_deref(), &resolved, &worked)
            .ok_or_else(|| failed("its record would not encode"))?;
        let ask = Ask::put(
            explaining.model.clone(),
            &question,
            explaining.environment.clone(),
        )
        .map_err(|_| failed("the call could not be put together"))?;
        self.retro_staged(live, RetroStage::Writing).await;
        let said = self
            .retro_said(live, &explaining, &ask)
            .await
            .map_err(|why| failed(&format!("the call failed: {why}")))?;
        let known = cites(&gathered.record);
        let handed = resolved.into_iter().map(|one| one.id).collect();
        let mut items: Vec<RetroLine> = fleet_retro::writing::read(&said, &known, &handed)
            .map_err(|why| failed(&format!("the answer would not read: {why}")))?;
        items.extend(later_lines(&gathered.record));
        let at = self.now();
        let model = ask.model().as_str().to_string();
        let mut store = self.store().lock().await;
        let retro_id = store
            .record_session_retro(
                &session.id,
                since,
                until,
                &model,
                note.as_ref().map(|(_, said)| said.as_str()),
                &items,
                &at,
            )
            .map_err(|why| self.refusal(crate::adrift::Adrift::Writing(why)))?;
        let kept = fleet_retro::worked::kept(&said, &worked);
        store
            .keep_session_retro_worked(retro_id, &kept, &fleet_retro::worked::nothing_to_add(&worked, &kept))
            .map_err(|why| self.refusal(crate::adrift::Adrift::Writing(why)))?;
        Ok(KeptSessionRetro {
            retro_id,
            session_id: session.id.clone(),
            covers_from: since.map(str::to_string),
            covers_to: until.to_string(),
            model,
            note: note.map(|(_, said)| said),
            at,
            items,
        })
    }

    /// The record of a Session between two moments, with what it is read from.
    pub async fn session_sources(
        &self,
        session: &KeptSession,
        since: Option<&str>,
        until: &str,
        note: Option<(&str, &str)>,
    ) -> Result<Gathered, Refusal> {
        let hosted = self
            .store()
            .lock()
            .await
            .hosting(&session.id)
            .map_err(|why| self.ledger_fault(why))?
            .is_some();
        let restarts = self
            .store()
            .lock()
            .await
            .session_restarts(&session.id)
            .map_err(|why| {
                self.refusal(crate::adrift::Adrift::Reading(
                    store::ReadError::Unreadable(why),
                ))
            })?;
        let home = self.host().home.clone();
        let id = session.id.clone();
        let files = tokio::task::spawn_blocking(move || transcripts_of(&home, &id))
            .await
            .unwrap_or_default();
        let thread: Vec<SessionRow> = if hosted {
            self.rows_of(&session.id).await?
        } else {
            files.drawn.clone()
        };
        let timing = self.retro_book().timing_of(&session.id).await?;
        let record = assembled(&SessionSources {
            since,
            until,
            thread: &thread,
            transcript: &files.main,
            subagents: &files.subagents,
            restarts: &restarts,
            note,
            timing: timing.as_ref(),
        });
        Ok(Gathered { record, thread })
    }

    /// Add what the Job may have missed to its record: the Logbook's distil reads the record without it.
    async fn missed_in(
        &self,
        gathered: &mut Gathered,
        session: &KeptSession,
        since: Option<&str>,
        until: &str,
    ) -> Result<(), Refusal> {
        let (pulls, laters) = {
            let store = self.store().lock().await;
            let held = held_healed(&store, &session.id).map_err(|why| self.ledger_fault(why))?;
            let pulls = pulls_read(&store, &session.id, &held).map_err(|why| self.ledger_fault(why))?;
            (pulls, store.laters_said(&session.id).map_err(|why| self.ledger_fault(why))?)
        };
        let mut landed: Vec<RecordLanded> = pulls
            .into_iter()
            .map(|pull| RecordLanded {
                cite: format!("pr:{}", pull.number),
                what: pull.title,
                state: Some(
                    match pull.state {
                        PlanLandsInState::Open => "open",
                        PlanLandsInState::Draft => "draft",
                        PlanLandsInState::Merged => "merged",
                        PlanLandsInState::Closed => "closed",
                    }
                    .to_string(),
                ),
            })
            .collect();
        landed.extend(self.commits_made(&session.id).await);
        add(&mut gathered.record, Missed { since, until, thread: &gathered.thread, landed, laters: &laters });
        Ok(())
    }

    /// The commits in a Job's checkouts that are on no base. **None where git will not say**: the pull requests stand.
    async fn commits_made(&self, id: &str) -> Vec<RecordLanded> {
        let Some(standing) = self.writing_in(&Who::Session(id.to_string())).await else {
            return Vec::new();
        };
        let Ok(served) = self.served_named(Some(&ManifestId::carried(standing.manifest))) else {
            return Vec::new();
        };
        let base = base_of(&served);
        let read = move || {
            let listed = standing.worktrees.iter().flat_map(|at| adapters::feature_commits::commits_since(at, &base).unwrap_or_default());
            listed.map(|(sha, what)| RecordLanded { cite: format!("commit:{sha}"), what, state: None }).collect()
        };
        tokio::task::spawn_blocking(read).await.unwrap_or_default()
    }

    /// The items of other Jobs' retros the person resolved before this Job started. **Friction that comes back is matched by the model
    /// that writes the retro**: the same trouble has other words and cites in another Job, so no key holds it.
    async fn resolved_items(&self, session: &KeptSession) -> Result<Vec<Resolved>, Refusal> {
        let kept = self
            .store()
            .lock()
            .await
            .resolved_session_lessons(&session.id, session.manifest_id.as_deref(), &session.started_at, MOST_RESOLVED)
            .map_err(|why| {
                self.refusal(crate::adrift::Adrift::Reading(
                    store::ReadError::Unreadable(why),
                ))
            })?;
        let shown = |one: store::KeptSessionLesson| Resolved {
            id: session_lesson_id(&one.session_id, one.retro_id, one.ordinal as usize),
            title: one.line.title,
            what: one.line.what,
            fix: one.line.fix,
        };
        Ok(kept.into_iter().map(shown).collect())
    }

    /// The runtime of a Session whose live, idle agent can be asked what got in its way.
    /// **Never mid-turn, and never to wake a process that is asleep**: those are written without.
    async fn askable(&self, id: &str) -> Option<Arc<crate::session_host::Runtime>> {
        let kept = {
            let store = self.store().lock().await;
            (store.session(id).ok()??, store.hosting(id).ok()??)
        };
        if kept.0.state == store::SessionState::Ended {
            return None;
        }
        let runtime = self.hosts().of(id);
        {
            let state = runtime.state();
            if state.process.is_none()
                || !matches!(state.turn, SessionTurn::Idle)
                || state.asked.is_some()
            {
                return None;
            }
        }
        Some(runtime)
    }

    /// Ask the agent and wait for the answer.
    async fn agent_note(
        self: &Arc<Self>,
        id: &str,
        since: Option<&str>,
        runtime: Arc<crate::session_host::Runtime>,
    ) -> Option<(String, String)> {
        let asked_at = self.instant();
        // The note is waited for, so only a Session that has the ask is waited on. It asks nothing of the work, so
        // a done claim the retro was written for still stands.
        if !matches!(self.noticed_news_by_fleet(id, &note_asked(since), ipc::Notice::RetroNote).await, Ok(told) if told.sent()) {
            return None;
        }
        let began = Clock::now();
        let mut saw_working = false;
        loop {
            tokio::time::sleep(Duration::from_millis(250)).await;
            let (idle, working) = {
                let state = runtime.state();
                (
                    matches!(state.turn, SessionTurn::Idle),
                    matches!(state.turn, SessionTurn::Working { .. }),
                )
            };
            saw_working |= working;
            if idle && (saw_working || began.elapsed() > Duration::from_secs(5)) {
                break;
            }
            if began.elapsed() > NOTE_WAIT {
                return None;
            }
        }
        let rows = self.rows_of(id).await.ok()?;
        rows.iter().rev().find_map(|row| match row {
            SessionRow::Message {
                at,
                from: SessionVoice::Agent,
                text,
                ..
            } if at.as_str() >= asked_at.as_str() => {
                Some((at.as_str().to_string(), text.trim().to_string()))
            }
            _ => None,
        })
    }

    /// The wire's retro of a Session: the record the retro was written from,
    /// and its items with where each stands.
    async fn session_retro_view(
        &self,
        session: &KeptSession,
        kept: Option<KeptSessionRetro>,
    ) -> Result<Retro, Refusal> {
        let (since, until, note) = match &kept {
            Some(kept) => (
                kept.covers_from.clone(),
                kept.covers_to.clone(),
                kept.note.clone().map(|said| (kept.covers_to.clone(), said)),
            ),
            None => (None, self.now().as_str().to_string(), None),
        };
        let mut gathered = self
            .session_sources(
                session,
                since.as_deref(),
                &until,
                note.as_ref().map(|(at, said)| (at.as_str(), said.as_str())),
            )
            .await?;
        self.missed_in(&mut gathered, session, since.as_deref(), &until).await?;
        let mut retro = Retro {
            state: RetroState::Pending,
            at: None,
            model: None,
            why: None,
            items: Vec::new(),
            record: gathered.record,
            session: session_of(session),
        };
        if let Some(kept) = kept {
            retro.state = RetroState::Written;
            retro.at = Some((&kept.at).into());
            retro.model = Some(kept.model.clone());
            let answers = self
                .store()
                .lock()
                .await
                .session_retro_lessons(kept.retro_id)
                .map_err(|why| {
                    self.refusal(crate::adrift::Adrift::Reading(
                        store::ReadError::Unreadable(why),
                    ))
                })?;
            retro.items = answers.into_iter().map(item_of).collect();
            self.mark_for_cleanup(&mut retro.items, session.manifest_id.as_deref());
        }
        Ok(retro)
    }
}

pub struct Gathered {
    pub record: RetroRecord,
    pub thread: Vec<SessionRow>,
}

struct FreeOnDrop(Arc<crate::session_host::Runtime>);

impl Drop for FreeOnDrop {
    fn drop(&mut self) {
        self.0.writing_retro.store(false, Ordering::Release);
    }
}
