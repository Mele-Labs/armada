//! Writing a turn to a hosted session: ahead of a running one, or after it has been started.

use super::*;
use super::super::start_card::{job_turn, FirstTurn};
use crate::session_links::LinkedBy;

/// How long a person's send waits for its turn to be delivered before it answers and leaves the rest
/// to finish. Under the twenty seconds Bridge waits.
const DELIVERY_GRACE: std::time::Duration = std::time::Duration::from_secs(3);
/// How long a start that failed waits before it is tried the second time.
const START_AGAIN_AFTER: std::time::Duration = std::time::Duration::from_secs(1);

/// The line after the person's words when a done stood as they wrote. The message clears the done
/// and the agent is not otherwise told, so it answered in prose and never called `all_done` again.
/// Only the agent reads it: the person's row keeps their words.
pub const TAKES_DONE_BACK: &str = "You had called all_done, and this message takes that back. If nothing is left once you have dealt with it, call all_done again.";

impl Fleet {
    /// **A paused Job is told nothing**: `Ok(false)`, so the caller asks again, and a notice reaches
    /// it after the person resumes it. Only a person's Resume lifts a pause, and a word is a wake.
    /// **Nor is a Job that still waits on another**: the word would start it with no brief, ahead of
    /// the first message it waits for. A Job handed on to is told before it has run, so this reads the wait.
    pub(super) async fn fleet_word(
        self: &Arc<Self>,
        session: &str,
        text: &str,
        news: bool,
        kept: Option<Written>,
    ) -> Result<bool, Refusal> {
        // A word that wakes a Job clears what it was told of its stop, so the stop after it gets a nudge
        // of its own. **Not the nudge itself, and not a word mid-turn**, or a Job and Fleet could loop.
        let wakes = !news
            && !matches!(kept, Some(Written::Noticed(ipc::Notice::StopNudge)))
            && !matches!(self.hosts().of(session).state().turn, SessionTurn::Working { .. });
        if let Some(terminal) = self.terminal_session(session).await? {
            if terminal.state == store::SessionState::Ended {
                return Ok(false);
            }
            let said = format!("{FLEET_NAME}: {text}");
            let told = self.hosts().terminals().hold(
                session,
                said,
                super::super::terminal::LISTENING_FOR,
            );
            if told && wakes {
                let _ = self.store().lock().await.clear_stop_told(session);
            }
            return Ok(told);
        }
        let (held, hosting) = self.session_and_hosting(session).await?;
        if held.state == store::SessionState::Ended || hosting.paused_at.is_some() {
            return Ok(false);
        }
        let waits = self.store().lock().await.wait_of(session).ok().flatten().is_some_and(|wait| wait.started_at.is_none());
        if waits {
            return Ok(false);
        }
        let sent = SendSessionMessage {
            session_id: SessionId::carried(session),
            text: text.to_string(),
            attachments: Vec::new(),
            mentions: Vec::new(),
            sketches: Vec::new(),
        };
        let written = match kept {
            Some(kept) => kept,
            None => Written::Message(SessionVoice::Session {
                id: FLEET_NAME.to_lowercase(),
                title: FLEET_NAME.to_string(),
                mac: None,
            }),
        };
        // Built here rather than in the send, so a notice that asks something is kept by its row.
        let row = self.written_row(session, &written, text.trim(), &[], &[], &[]);
        let notice = store::KeptNotice {
            session_id: session.to_string(),
            row_id: row.id().to_string(),
            at: self.now().as_str().to_string(),
            text: text.trim().to_string(),
        };
        if news {
            self.hosts().of(session).state().fleet_told += 1;
        }
        Arc::clone(self)
            .send_hosted_written(sent, Written::Row(row), None, None, false)
            .await?;
        if wakes {
            let _ = self.store().lock().await.clear_stop_told(session);
        }
        // News asks nothing, so there is nothing in the agent's replies to read against it. With
        // dispute reviews off nothing is kept, so switching them on reads none sent before.
        if !news && self.dispute_reviews_on() {
            let _ = self.store().lock().await.keep_fleet_notice(&notice);
        }
        Ok(true)
    }

    /// [`Self::fleet_word`] for a word the Job has to hear whenever it can. **A paused Job's is on the thread
    /// and kept for its Resume**, as a person's turn is, and goes as its next turn once it holds a slot
    /// again. `Ok(false)` until then, since it is not told yet; an ended Job is told nothing.
    pub(super) async fn fleet_word_kept_for_resume(self: &Arc<Self>, session: &str, text: &str) -> Result<bool, Refusal> {
        if self.terminal_session(session).await?.is_some() {
            return self.fleet_word(session, text, false, None).await;
        }
        let (held, hosting) = self.session_and_hosting(session).await?;
        if held.state == store::SessionState::Ended || hosting.paused_at.is_none() {
            return self.fleet_word(session, text, false, None).await;
        }
        let from = SessionVoice::Session { id: FLEET_NAME.to_lowercase(), title: FLEET_NAME.to_string(), mac: None };
        let row = self.written_row(session, &Written::Message(from), text.trim(), &[], &[], &[]);
        self.row_put(session, row).await;
        let turn = job_turn(text, text.to_string());
        // Read under the lock a Resume clears the pause in: a Resume that came in meanwhile finds the turn sent.
        if self.turn_kept_while_paused(session, &turn).await? {
            return Ok(false);
        }
        self.deliver_turn(session, turn).await?;
        Ok(true)
    }

    /// The row a thread keeps of `written`.
    fn written_row(
        &self,
        session: &str,
        written: &Written,
        text: &str,
        files: &[ipc::SentFile],
        tags: &[ipc::SessionTag],
        sketches: &[ipc::SentSketch],
    ) -> SessionRow {
        let aside = match written {
            Written::Told(aside) => Some(aside.clone()),
            _ => None,
        };
        match written {
            Written::Message(_) | Written::Told(_) => SessionRow::Message {
                id: self.row_id(session),
                at: self.instant(),
                from: match written {
                    Written::Message(from) => from.clone(),
                    _ => SessionVoice::You,
                },
                text: text.to_string(),
                files: files.to_vec(),
                tags: tags.to_vec(),
                sketches: sketches.to_vec(),
                notice: None,
                queued: false,
                edited_at: None,
                aside,
                talk: None,
            },
            Written::Noticed(notice) => SessionRow::Message {
                id: self.row_id(session),
                at: self.instant(),
                from: SessionVoice::Session {
                    id: FLEET_NAME.to_lowercase(),
                    title: FLEET_NAME.to_string(),
                    mac: None,
                },
                text: text.to_string(),
                files: files.to_vec(),
                tags: tags.to_vec(),
                sketches: sketches.to_vec(),
                notice: Some(notice.word().to_string()),
                queued: false,
                edited_at: None,
                aside: None,
                talk: None,
            },
            Written::Row(row) => row.clone(),
            Written::Ran(ran) => SessionRow::Ran {
                id: self.row_id(session),
                at: self.instant(),
                command: ran.command.clone(),
                code: ran.code,
                tail: ran.tail.clone(),
            },
        }
    }

    /// A message to a session Fleet hosts, written to its thread as `from` and started as a turn,
    /// with a line of Fleet's own ahead of the words in the turn. **`You` is a person's; Fleet's
    /// own notices come through [`Self::told_by_fleet`].** **The thread's row keeps the words as
    /// typed**, so the line is the agent's and never drawn: a line saying where they are is the one
    /// caller that sets it.
    pub(super) async fn send_hosted_ahead(
        self: Arc<Self>,
        sent: SendSessionMessage,
        from: SessionVoice,
        ahead: Option<String>,
        instead: Option<String>,
    ) -> Result<SessionRecord, Refusal> {
        self.send_hosted_written(sent, Written::Message(from), ahead, instead, false)
            .await
    }

    /// [`Self::send_hosted_ahead`] with what the thread keeps of the words chosen: a message from
    /// someone, or the `ran` row of a command that ended. `instead` is what the agent reads in place
    /// of the words, Fleet's lines with them, as pinned notes' are, and is no more the thread's than
    /// `ahead` is. `followed` makes the row the one the Session's artifacts follow, as a person's is.
    pub(super) async fn send_hosted_written(
        self: Arc<Self>,
        sent: SendSessionMessage,
        written: Written,
        ahead: Option<String>,
        instead: Option<String>,
        followed: bool,
    ) -> Result<SessionRecord, Refusal> {
        let id = sent.session_id.as_str().to_string();
        let (session, hosting) = self.session_and_hosting(&id).await?;
        if session.state == store::SessionState::Ended {
            return Err(self.closed(&id));
        }
        let text = sent.text.trim().to_string();
        if text.is_empty() && sent.attachments.is_empty() {
            return Err(self.hosted_refusal(
                MESSAGE_EMPTY,
                "a message needs words or something sent with it",
            ));
        }
        // Before this message is written, so a Job held across a restart does not read it back as an old one.
        self.start_hold_restored(&id, &hosting).await?;
        let kept = self.keep_uploads(&self.uploads_of(&id), &id, &sent.attachments)?;
        let addressed = self.addressed(&sent.mentions).await?;
        // A person's first message to a Session that was started without a request is read as a request is.
        // Fleet's words and a Session's brief (`first_message_from`) are not the person's to be read.
        if written.yours() {
            self.reading_begun(&session, &hosting, &text);
        }
        // A held Job's turns are kept off the thread, whole: the first for him to edit, and Start writes and sends them all.
        let first = match &written {
            Written::Message(_) | Written::Told(_) => Some(FirstTurn {
                from: match &written {
                    Written::Message(from) => from.clone(),
                    _ => SessionVoice::You,
                },
                text: text.clone(),
                files: kept.files.clone(),
                tags: sent.mentions.clone(),
                sketches: sent.sketches.clone(),
                instead: instead.clone(),
                ahead: ahead.clone(),
                row: None,
                aside: match &written {
                    Written::Told(aside) => Some(aside.clone()),
                    _ => None,
                },
            }),
            _ => None,
        };
        if let Some(first) = first {
            if self.turn_kept_while_held(&id, &first).await? {
                if written.yours() {
                    self.noted_on_the_ledger(&session, &text).await?;
                    self.issues_named(&id, &text, &sent.mentions).await;
                    self.links_seen(&id, &text, LinkedBy::You).await;
                    self.handoff_failure_cleared(&id).await;
                }
                return self.published_hosted(&id).await;
            }
        }
        let mut row = self.written_row(&id, &written, &text, &kept.files, &sent.mentions, &sent.sketches);
        let row_id = row.id().to_string();
        if written.yours() {
            let runtime = self.hosts().of(&id);
            let mut state = runtime.state();
            state.activity.writing.person_said(row.id(), &text);
            // The CLI holds what is written while a foreground subagent call has the turn.
            if state.call_rows.holds_the_turn() {
                if let SessionRow::Message { queued, .. } = &mut row {
                    *queued = true;
                }
                state.call_rows.queued(row.clone());
            }
        }
        self.row_put(&id, row).await;
        // Sorted after it is delivered, off this path: one row is written, and the model is read on the notice loop.
        match &written {
            Written::Message(SessionVoice::You) => self.message_arrived(&id, &row_id, &text).await,
            Written::Message(SessionVoice::Session { id: from, .. }) if *from != FLEET_NAME.to_lowercase() && *from != id => {
                self.handing_begun(from, &id, &text);
            }
            _ => {}
        }
        // Before the early returns below. A waiting Session's brief is the person's too, though it is
        // written in the voice of the Job it waited on.
        if followed || written.yours() {
            // The artifacts drawn from here on follow this message, until the next one.
            if let Err(why) = self.store().lock().await.keep_session_message(&id, &row_id) {
                self.session_warned(&id, "a job's latest message was not kept", format!("{why:?}"));
            }
        }
        if written.yours() {
            self.noted_on_the_ledger(&session, &text).await?;
            self.issues_named(&id, &text, &sent.mentions).await;
            self.links_seen(&id, &text, LinkedBy::You).await;
            self.handoff_failure_cleared(&id).await;
        }

        let held = super::super::proposing::Held {
            text,
            kept,
            addressed,
            ahead,
            instead,
            row: Some(row_id.clone()),
        };
        // A Session whose request is still being read starts on the answer, and this turn with it.
        let runtime = self.hosts().of(&id);
        let held = {
            let mut state = runtime.state();
            match state.proposal.holds_back() {
                true => {
                    state.proposal.held.push_back(held);
                    None
                }
                false => Some(held),
            }
        };
        match held {
            // **Not for as long as the start takes.** A Job with no process leases its slot and starts one
            // here, which has no bound but Bridge's own and read as `bridge.not_sent`. A start that runs
            // past `DELIVERY_GRACE` goes on behind the answer: one that fails keeps its turn in
            // `start_failed`, and the thread shows the message already.
            Some(held) if written.yours() => {
                self.delivered_in_order(&id, held).await;
            }
            Some(held) => self.deliver_turn(&id, held).await?,
            None => {}
        }
        self.published_hosted(&id).await
    }

    /// [`Self::deliver_turn`] behind the turns being delivered already, answering after
    /// `DELIVERY_GRACE` however the delivery goes. One that is not done by then finishes behind the answer.
    pub async fn delivered_in_order(self: &Arc<Self>, id: &str, held: super::super::proposing::Held) {
        let (fleet, id) = (Arc::clone(self), id.to_string());
        let mut delivery = tokio::spawn(async move {
            let runtime = fleet.hosts().of(&id);
            let _in_order = runtime.delivery.lock().await;
            if let Err(why) = fleet.deliver_turn(&id, held).await {
                fleet.session_warned(&id, "a job's message was not delivered", format!("{why:?}"));
            }
        });
        let _ = tokio::time::timeout(DELIVERY_GRACE, &mut delivery).await;
    }

    /// Start the process if it has none, and write the turn to it. A Job whose process would not
    /// start keeps the turn behind the ones that waited already, and tries them all again.
    pub async fn deliver_turn(
        self: &Arc<Self>,
        id: &str,
        held: super::super::proposing::Held,
    ) -> Result<(), Refusal> {
        let held = {
            let runtime = self.hosts().of(id);
            let mut state = runtime.state();
            match state.start_failed.as_mut() {
                Some(failed) => {
                    failed.held.push(held);
                    None
                }
                None => Some(held),
            }
        };
        match held {
            Some(held) => self.delivered_one(id, held).await,
            None => self.started_again(id).await.map(|_| ()),
        }
    }

    /// `start_again`: the turns a Job's process would not start for, sent again in order. One that
    /// fails again keeps itself and those after it.
    pub async fn started_again(self: &Arc<Self>, id: &str) -> Result<SessionRecord, Refusal> {
        let held = self.hosts().of(id).state().start_failed.take().map(|failed| failed.held);
        let mut held = held.unwrap_or_default().into_iter();
        while let Some(one) = held.next() {
            self.delivered_one(id, one).await?;
            let runtime = self.hosts().of(id);
            let mut state = runtime.state();
            if let Some(failed) = state.start_failed.as_mut() {
                failed.held.extend(held);
                break;
            }
        }
        self.published_hosted(id).await
    }

    /// Where the keeper of `id` writes the agent's error output: `ProcessHost::start`'s log.
    fn keeper_log(&self, id: &str) -> std::path::PathBuf {
        std::path::Path::new(&self.host().keepers_dir).join(format!("{id}.log"))
    }

    async fn delivered_one(
        self: &Arc<Self>,
        id: &str,
        held: super::super::proposing::Held,
    ) -> Result<(), Refusal> {
        let (session, _) = self.session_and_hosting(id).await?;
        // A session closed while its turn was held takes nothing more.
        if session.state == store::SessionState::Ended {
            return Err(self.closed(id));
        }
        // **A paused Job starts nothing.** Its turn is on the thread already and is kept for Resume.
        if self.turn_kept_while_paused(id, &held).await? {
            return Ok(());
        }
        // Read after the keep above, which found the Job resumed if a Resume came in meanwhile.
        let (_, hosting) = self.session_and_hosting(id).await?;
        let runtime = self.hosts().of(id);
        // Before the process starts, so the rail sees a Job that has run only with its step already kept.
        let stepped = self.first_step_kept(id, &hosting, &held.text).await;
        // The step may have turned the Job's auto land on, which the process start would write back off from the copy read above.
        let (_, hosting) = self.session_and_hosting(id).await?;
        // Tried once more after a moment, since a start that fails once often comes up the second time.
        let started = match self.ensure_process(id, &hosting).await {
            Err(_) => {
                tokio::time::sleep(START_AGAIN_AFTER).await;
                self.ensure_process(id, &hosting).await
            }
            started => started,
        };
        if let Err(cause) = started {
            let log = super::super::kept::tail_of(&self.keeper_log(id)).lines().filter(|line| !line.is_empty()).map(String::from).collect();
            runtime.state().start_failed = Some(super::super::StartFailed { cause, log, held: vec![held] });
            let _ = self.published_hosted(id).await;
            return Ok(());
        }
        let super::super::proposing::Held {
            text,
            kept,
            addressed,
            ahead,
            instead,
            row,
        } = held;
        let mut turn = String::new();
        if let Some(line) = &ahead {
            turn.push_str(line);
            turn.push_str("\n\n");
        }
        if let Some(line) = self.turn_told(id, &hosting).await {
            turn.push_str(&line);
            turn.push_str("\n\n");
        }
        if let Some(words) = &stepped {
            turn.push_str(words);
            turn.push_str("\n\n");
        }
        if let Some(line) = mention_line(&addressed) {
            turn.push_str(&line);
            turn.push_str("\n\n");
        }
        // **A Side Job's agent reads the terminals first**: what they show rides ahead of each
        // message of the person's, so nothing waits on the agent choosing to call read_terminal.
        if hosting.side_job && row.is_some() {
            if let Some(shown) = self.terminals_shown(id).await {
                turn.push_str(&shown);
                turn.push_str("\n\n");
            }
        }
        turn.push_str(instead.as_deref().unwrap_or(&text));
        for path in &kept.paths {
            turn.push_str(&format!("\n\n{}", super::super::uploads::attached_line(path)));
        }
        let turn = super::super::cut_off::told(&mut runtime.state(), turn);
        let line = ipc::encode(&UserLine::of(turn, kept.pictures))
            .map_err(|why| self.hosted_refusal(SESSION_UNSTARTED, &why.to_string()))?;

        {
            let mut state = runtime.state();
            state.turn = SessionTurn::Working { woken_by: None };
            state.last_active = std::time::Instant::now();
            state.send_turn(line);
        }
        // The process said it was gone before the line was written to it.
        let lost = {
            let mut state = runtime.state();
            match (state.process.is_none(), state.retried) {
                (true, false) if !state.unstarted.is_empty() => {
                    state.retried = true;
                    std::mem::take(&mut state.unstarted)
                }
                _ => Vec::new(),
            }
        };
        if !lost.is_empty() {
            self.send_again(id, &runtime, lost).await;
        }
        Ok(())
    }

    /// Each session a message names, with the address another session writes
    /// to where Fleet hosts it, and each artifact with its Job's title where it has one.
    pub async fn addressed(
        &self,
        tags: &[ipc::SessionTag],
    ) -> Result<Vec<(ipc::SessionTag, Option<String>)>, Refusal> {
        let store = self.store().lock().await;
        tags.iter()
            .map(|tag| {
                let address = match tag.kind {
                    ipc::TagKind::Session => store
                        .hosting(&tag.id)
                        .map_err(|why| self.ledger_fault(why))?
                        .map(|_| address_of(&tag.id)),
                    ipc::TagKind::Artifact => match tag.id.split_once('/') {
                        Some((job, _)) if !job.is_empty() => store.session(job).map_err(|why| self.ledger_fault(why))?.and_then(|job| job.title),
                        _ => None,
                    },
                    _ => None,
                };
                Ok((tag.clone(), address))
            })
            .collect()
    }

    /// The title a first message gives.
    pub(super) async fn noted_on_the_ledger(
        &self,
        session: &KeptSession,
        text: &str,
    ) -> Result<(), Refusal> {
        let mut store = self.store().lock().await;
        let mut changed = false;
        // A title the proposer is about to give is not made from the first message first.
        let reading = self.hosts().of(&session.id).state().proposal.reading.is_some();
        if session.title.is_none() && !reading {
            if let Some(title) = title_of(text) {
                let mut row = session.clone();
                row.title = Some(title);
                store
                    .keep_session(&row)
                    .map_err(|why| self.ledger_fault(why))?;
                changed = true;
            }
        }
        drop(store);
        if changed {
            self.published_hosted(&session.id).await?;
        }
        Ok(())
    }

    /// A message to a session whose kind the caller has already read: `terminal` is the session
    /// where it is a terminal one.
    pub async fn send_known(
        self: Arc<Self>,
        terminal: Option<KeptSession>,
        sent: SendSessionMessage,
    ) -> Result<SessionRecord, Refusal> {
        // Boxed: a caller awaiting it in several arms, as answering a waiting item does, held a copy of the send's
        // future for each and overflowed a test thread's stack.
        Box::pin(self.send_known_ahead(terminal, sent, None)).await
    }

    /// [`Self::send_known`] with the line [`Self::send_hosted_ahead`] puts ahead of the words.
    /// Read only for a hosted session.
    pub async fn send_known_ahead(
        self: Arc<Self>,
        terminal: Option<KeptSession>,
        sent: SendSessionMessage,
        ahead: Option<String>,
    ) -> Result<SessionRecord, Refusal> {
        self.send_known_added(terminal, sent, ahead, None).await
    }

    /// [`Self::send_known_ahead`] with what the agent reads in place of the words as well, for a
    /// terminal session too: pinned notes', the words with Fleet's lines.
    pub async fn send_known_added(
        self: Arc<Self>,
        terminal: Option<KeptSession>,
        sent: SendSessionMessage,
        ahead: Option<String>,
        instead: Option<String>,
    ) -> Result<SessionRecord, Refusal> {
        self.send_known_marked(terminal, sent, ahead, instead, None).await
    }

    /// [`Self::send_known`] for the person's words telling the Job the answer of `aside`, which the
    /// thread's row is marked with.
    pub async fn send_known_told(
        self: Arc<Self>,
        terminal: Option<KeptSession>,
        sent: SendSessionMessage,
        aside: String,
    ) -> Result<SessionRecord, Refusal> {
        Box::pin(self.send_known_marked(terminal, sent, None, None, Some(aside))).await
    }

    /// [`Self::send_known_added`], the hosted row marked with `aside` where it is one's answer.
    async fn send_known_marked(
        self: Arc<Self>,
        terminal: Option<KeptSession>,
        sent: SendSessionMessage,
        ahead: Option<String>,
        instead: Option<String>,
        aside: Option<String>,
    ) -> Result<SessionRecord, Refusal> {
        let id = sent.session_id.as_str().to_string();
        let pressed = super::super::walking::walk_pressed(&sent.text).map(|(pressed, address)| (pressed, address.to_string()));
        let approved = pressed.as_ref().map(|(_, address)| address.clone());
        let press_text = approved.as_ref().map(|_| sent.text.clone());
        // What his press means for the Job's next step goes beside his words, which the thread keeps as they are.
        let instead = match pressed.as_ref().and_then(|(pressed, address)| super::super::walking::pressed_told(*pressed, address)) {
            Some(line) => Some(format!("{}\n{line}", instead.unwrap_or_else(|| sent.text.clone()))),
            None => instead,
        };
        let noted = super::super::readiness::note_address(&sent.text).map(str::to_string);
        if let Some(address) = &approved {
            self.plan_settled_by_walk(&id, address).await?;
        }
        // A pinned note keeps its own; a plain message may carry window-scope notes by name.
        let window_notes = match instead {
            None => super::super::annotating::window_notes_named(&sent),
            Some(_) => Vec::new(),
        };
        // His Ask for changes on a native walk's card holds the walk, and the Job reads so beside his note.
        let asked_walk = match super::super::walking::changes_asked_address(&sent.text) {
            Some(url) if self.walk_row_of(&id, url).await.is_some() => Some(url.to_string()),
            _ => None,
        };
        let instead = match &asked_walk {
            Some(url) => Some(format!("{}\n\n{}", instead.unwrap_or_else(|| sent.text.clone()), super::super::walking::held_told(url))),
            None => instead,
        };
        // His Skip on a walk's card ends the walk with no answer, and the Job reads so beside it.
        let skipped_walk = match super::super::walking::skipped_address(&sent.text) {
            Some(url) if super::super::walking::walk_shown_at(&self.rows_of(&id).await.unwrap_or_default(), url).is_some() => Some(url.to_string()),
            _ => None,
        };
        let instead = match &skipped_walk {
            Some(url) => Some(format!("{}\n{}", instead.unwrap_or_else(|| sent.text.clone()), super::super::walking::skipped_told(url))),
            None => instead,
        };
        // Read before the send: the clear below runs after it, and the agent has to be told.
        let standing = self.store().lock().await.done_since(&id).ok().flatten().is_some();
        let instead = if standing {
            let words = instead.unwrap_or_else(|| sent.text.clone());
            Some(format!("{words}\n{TAKES_DONE_BACK}"))
        } else {
            instead
        };
        let record = if let Some(session) = terminal {
            let addressed = self.addressed(&sent.mentions).await?;
            let kept = self.keep_uploads(&self.uploads_of(&id), &id, &sent.attachments)?;
            let mut paths = kept.paths;
            paths.extend(kept.picture_paths);
            self.send_to_terminal(&session, sent, addressed, paths, instead)
                .await?
        } else {
            let written = match aside {
                Some(aside) => Written::Told(aside),
                None => Written::Message(SessionVoice::You),
            };
            Arc::clone(&self).send_hosted_written(sent, written, ahead, instead, false).await?
        };
        if let Some(url) = approved {
            // Before the row ends: the pictures are of the build the row carries, and they are taken off this send.
            self.look_kept(&id, press_text.as_deref().unwrap_or_default()).await;
            self.walk_ended(&id, &url).await;
        }
        // Ship it is his Approve of the plan's walk gate too: it closes the Job's first open `you_approved` gate.
        if let Some((super::super::walking::Pressed::ShipIt, address)) = &pressed {
            let approval = store::KeptApproval { item_id: format!("shipped:{address}"), text: format!("Shipped: {address}"), at: self.now().as_str().to_string() };
            if self.store().lock().await.keep_approval(&id, &approval).is_ok() {
                Box::pin(self.gates_kept(&id)).await;
            }
        }
        if noted.is_some() {
            self.window_noted(&id).await;
        }
        if let Some(url) = &asked_walk {
            self.walk_notes_reached(&id, url).await;
        }
        if let Some(url) = &skipped_walk {
            self.walk_skipped(&id, url).await;
        }
        self.window_notes_kept(&id, window_notes).await;
        // The person spoke, so the agent's word that nothing was left no longer stands.
        let done = self.done_cleared(&id).await;
        // And so does the reply the last turn left: he has answered it.
        let replied = self.turn_end_cleared(&id).await;
        // And the person has taken the session back from the limit: Fleet does not wake it as well.
        let limited = self.limit_cleared(&id).await;
        if done || replied || limited {
            return self.published_hosted(&id).await;
        }
        Ok(record)
    }
}
