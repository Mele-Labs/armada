//! The refusals, lookups and lines Fleet speaks into a hosted session.

use super::*;

/// What became of a notice Fleet was to send a Session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Told {
    /// The Session was told, and a `call` rule raised it on the Job's Needs you list as well.
    Sent,
    /// A Fleet rule said not to send it now: `quiet`, or `batch`, which sends it later. Or the Job is
    /// out of usage, and it is held until the Job is back. Or the session is a project's first mate, which hears no
    /// word for a Job. Nothing was written to the thread, and the caller has nothing to ask again.
    Withheld,
    /// Nobody to tell, or the person muted the notice. A caller asks again at its next reading.
    Unheard,
    /// A word for Bridge alone: its row is on the thread, and a `call` rule raised it on Needs you, but the
    /// agent was sent nothing and no turn started.
    Noted,
}

/// How far a notice reaches into the Job. **Only [`Reach::Wakes`] starts a turn** for an idle Job, which wakes for
/// the person's words, for its own work, and once after a crash (owner, 10 Dec 2026).
/// `docs/concepts/session/what-fleet-tells-a-job.md`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Reach {
    /// Sent as a turn, as it always was.
    Wakes,
    /// Held for an idle Job and read at the head of its next turn: see [`Fleet::told_informing_by_fleet`].
    Informs,
    /// A row on the thread for the person, and nothing for the agent: see [`Fleet::noted_by_fleet`].
    Bridge,
}

impl Told {
    /// Handled, so the caller marks it done and does not ask again.
    pub fn settled(self) -> bool {
        self != Told::Unheard
    }

    /// The Session has the words now: a caller that waits on its answer, or keeps that it was told,
    /// does so on this alone.
    pub fn sent(self) -> bool {
        self == Told::Sent
    }
}

/// What the person said to do with a notice.
enum Verdict {
    Muted,
    Does(ipc::Does),
    Tell,
}

impl Fleet {
    pub fn hosted_refusal(&self, code: &'static str, why: &str) -> Refusal {
        Refusal::Unacceptable(WireError::raised(code, why, self.run_id()))
    }

    pub fn hosted_fault(&self, code: &'static str, why: &str) -> Refusal {
        Refusal::Fault(WireError::raised(code, why, self.run_id()))
    }

    pub fn closed(&self, id: &str) -> Refusal {
        Refusal::IllegalMove(WireError::raised(
            SESSION_CLOSED,
            format!("job {id} was closed, and a closed job takes nothing more"),
            self.run_id(),
        ))
    }

    pub(super) fn ask_not_waiting(&self) -> Refusal {
        Refusal::IllegalMove(WireError::raised(
            SESSION_ASK_NOT_WAITING,
            "nothing is waiting under that call. It was answered already, or the job \
             stopped waiting",
            self.run_id(),
        ))
    }

    /// The ledger's row for `id` where a person runs it in a terminal and Fleet
    /// hosts nothing of it.
    pub async fn terminal_session(&self, id: &str) -> Result<Option<KeptSession>, Refusal> {
        let store = self.store().lock().await;
        let found = store.session(id).map_err(|why| self.ledger_fault(why))?;
        let hosted = store.hosting(id).map_err(|why| self.ledger_fault(why))?;
        Ok(found.filter(|one| one.origin == "terminal" && hosted.is_none()))
    }

    pub async fn session_and_hosting(
        &self,
        id: &str,
    ) -> Result<(KeptSession, KeptHosting), Refusal> {
        let store = self.store().lock().await;
        let found = store
            .session(id)
            .and_then(|session| Ok((session, store.hosting(id)?)))
            .map_err(|why| self.ledger_fault(why))?;
        match found {
            (Some(session), Some(hosting)) => Ok((session, hosting)),
            _ => Err(self.hosted_refusal(
                NO_SUCH_SESSION,
                &format!("no job Fleet hosts is named {id}"),
            )),
        }
    }

    /// Where Setup's session runs, which has no Manifest and so no slot: the
    /// root it was started in. `None` for any other session.
    pub async fn unset_up_directory(
        &self,
        id: &str,
        hosting: &KeptHosting,
    ) -> Option<String> {
        if !hosting.manifest_id.is_empty() {
            return None;
        }
        let session = self.store().lock().await.session(id).ok().flatten()?;
        Some(session.cwd)
    }

    /// Where a session's process runs: the slot once it has leased one, the
    /// repository's root before.
    pub fn directory_of(served: &Served, hosting: &KeptHosting) -> String {
        match hosting.lease_slot {
            Some(slot) => adapter_traits::slot_path(served.root(), slot),
            None => served.root().to_string(),
        }
    }

    /// Whether there is a conversation to resume: the agent CLI kept one, or the agent has
    /// left anything in the thread but the person's own messages and Fleet's note that a process
    /// ended. A process that ended before its first turn left nothing else.
    pub(super) async fn has_a_conversation(&self, id: &str) -> bool {
        if adapters::terminal_thread::find(&self.host().home, id).is_some() {
            return true;
        }
        self.rows_of(id).await.is_ok_and(|rows| {
            rows.iter().any(|row| match row {
                // Fleet's own notes, a process that ended among them, are not the agent's.
                SessionRow::Message { from, .. } => *from == ipc::SessionVoice::Agent,
                // Fleet's word about a run, as its message was.
                SessionRow::Ran { .. } => false,
                // The owner's request is told as a run is; the agent's is its own act.
                SessionRow::Requested { by, .. } => *by == ipc::RequestBy::Agent,
                _ => true,
            })
        })
    }

    /// Fleet's own word to a session, started as a turn that wakes it. **Drawn as Fleet's** in a
    /// hosted thread, and held for the mod to submit in a terminal one, whose thread Fleet cannot
    /// write to. `Ok(false)` where there is nobody to tell: the session ended, or a terminal one
    /// that is not listening, or the person muted the notice, and a caller asks again later.
    /// **`Ok(true)` is settled**, which is told or something the person's Fleet rule says to do
    /// instead (see [`Told`]). **The thread's row carries `notice`,** which every caller names, so a
    /// notice with no kind cannot be written.
    pub async fn told_by_fleet(
        self: &Arc<Self>,
        session: &str,
        text: &str,
        notice: ipc::Notice,
    ) -> Result<bool, Refusal> {
        self.noticed_by_fleet(session, text, notice).await.map(Told::settled)
    }

    /// [`Self::told_by_fleet`] answering what happened, for a caller that does more than mark the
    /// notice done: one that waits for the agent's answer, or keeps that it was told.
    pub async fn noticed_by_fleet(
        self: &Arc<Self>,
        session: &str,
        text: &str,
        notice: ipc::Notice,
    ) -> Result<Told, Refusal> {
        self.noticed(session, text, false, notice).await
    }

    /// [`Self::noticed_by_fleet`] for a word that asks the agent nothing of its work, such as what got in its way:
    /// the turn it starts leaves `all_done` standing, as [`Self::told_news_by_fleet`]'s does.
    pub async fn noticed_news_by_fleet(
        self: &Arc<Self>,
        session: &str,
        text: &str,
        notice: ipc::Notice,
    ) -> Result<Told, Refusal> {
        self.noticed(session, text, true, notice).await
    }

    /// **The one check for every word**, so no notice is sent past it: a project's first mate, a Job waiting for a slot, a word switched off for every Job, the person's mute, then
    /// the Fleet mods' rule (the Job's own, else the repository's, else everywhere's, of those whose
    /// pattern finds words in this notice) with the first of its conditions that holds, then the
    /// notice as it has always been sent, or held while the Job is out of usage or the week is ahead of its pace.
    pub(super) async fn noticed(self: &Arc<Self>, session: &str, text: &str, news: bool, notice: ipc::Notice) -> Result<Told, Refusal> {
        self.noticed_as(session, text, news, Reach::Wakes, notice).await
    }

    /// Fleet's word for Bridge alone, past the same check as every word: its row goes on the thread with the notice it
    /// is, and the agent is sent nothing. `Ok(true)` once the row is written or a rule kept it quiet; `Ok(false)` where
    /// the person muted it, or nobody can be told.
    pub async fn noted_by_fleet(self: &Arc<Self>, session: &str, text: &str, notice: ipc::Notice) -> Result<bool, Refusal> {
        self.noted_as_told(session, text, notice).await.map(Told::settled)
    }

    /// [`Self::noted_by_fleet`] answering what happened, for a caller that keeps whether the agent was sent it.
    pub async fn noted_as_told(self: &Arc<Self>, session: &str, text: &str, notice: ipc::Notice) -> Result<Told, Refusal> {
        self.noticed_as(session, text, false, Reach::Bridge, notice).await
    }

    /// [`Self::noticed`] as far as `reach` goes. **A word that wakes nothing is never held** for the limit or the
    /// week's pace, since it spends no turn, and a batch rule has no turn to gather it into.
    pub(super) async fn noticed_as(self: &Arc<Self>, session: &str, text: &str, news: bool, reach: Reach, notice: ipc::Notice) -> Result<Told, Refusal> {
        let sent = |told: bool| if told { Told::Sent } else { Told::Unheard };
        // A project's first mate waits on its own events, so a word for a Job is settled unsent and never asked again.
        if !notice.heard_by_a_first_mate() && self.is_a_first_mate(session).await {
            return Ok(Told::Withheld);
        }
        // A Job on a workflow that carries no code has no branch, slot or pull request, so a word
        // about one is not its to hear, and it is settled rather than asked again later.
        if notice.about_code_delivery() && self.job_carries_no_code(session).await {
            return Ok(Told::Withheld);
        }
        // A Job waiting for a slot hears nothing until it is moved in, and the caller tells it then.
        if self.hosts().slot_queue().waits(session) {
            return Ok(Told::Unheard);
        }
        // A word switched off in Settings is held as a mute holds it, so switching it on resumes it.
        if self.notice_switched_off(notice) {
            return Ok(Told::Unheard);
        }
        match self.verdict_on(session, text, notice).await {
            Verdict::Muted => Ok(Told::Unheard),
            Verdict::Does(ipc::Does::Quiet) => Ok(Told::Withheld),
            // A `call` rule raises the item on Needs you, and still wakes nothing.
            verdict if reach == Reach::Bridge => {
                self.fleet_note_as(session, text.trim().to_string(), Some(notice)).await;
                if matches!(verdict, Verdict::Does(ipc::Does::Call)) {
                    self.call_raised(session, notice, text).await;
                }
                Ok(Told::Noted)
            }
            verdict if reach == Reach::Informs => {
                let told = self.informing_held(session, text, notice).await?
                    || self.fleet_word(session, text, news, Some(Written::Noticed(notice))).await?;
                if told && matches!(verdict, Verdict::Does(ipc::Does::Call)) {
                    self.call_raised(session, notice, text).await;
                }
                Ok(sent(told))
            }
            Verdict::Does(ipc::Does::Batch) => {
                self.batch_held(session, text, news, notice);
                Ok(Told::Withheld)
            }
            // After the rules, so a muted or quiet notice is not held to be told later.
            Verdict::Does(ipc::Does::Call | ipc::Does::Tell) | Verdict::Tell
                if self.limit_holds(session, notice).await =>
            {
                self.held_for_limit(session, text, news, notice).await;
                Ok(Told::Withheld)
            }
            // While the week is ahead of its pace, Fleet's own word waits for the lowest Jobs.
            Verdict::Does(ipc::Does::Call | ipc::Does::Tell) | Verdict::Tell if self.pace_holds(session, notice).await => {
                self.held_for_pace(session, text, news, notice).await;
                Ok(Told::Withheld)
            }
            Verdict::Does(ipc::Does::Call) => {
                let told = self.fleet_word(session, text, news, Some(Written::Noticed(notice))).await?;
                if told {
                    self.call_raised(session, notice, text).await;
                }
                Ok(sent(told))
            }
            Verdict::Does(ipc::Does::Tell) | Verdict::Tell => {
                self.fleet_word(session, text, news, Some(Written::Noticed(notice))).await.map(sent)
            }
        }
    }

    /// Whether `session` is a project's first mate, as its hosting row says. A store that cannot say reads as a Job.
    async fn is_a_first_mate(&self, session: &str) -> bool {
        self.store().lock().await.hosting(session).ok().flatten().is_some_and(|hosting| hosting.operator)
    }

    /// What the person has said to do with `notice` for `session`. **A mute is not a rule**: it
    /// answers "not now", and a store that cannot say reads as one, since it is not a licence to speak.
    async fn verdict_on(&self, session: &str, text: &str, notice: ipc::Notice) -> Verdict {
        let (manifest, muted) = {
            let store = self.store().lock().await;
            let hosted = store.hosting(session).ok().flatten().map(|one| one.manifest_id).filter(|id| !id.is_empty());
            let kept = hosted.or_else(|| store.session(session).ok().flatten().and_then(|one| one.manifest_id));
            let now = self.now();
            let Ok(mutes) = store.live_mutes(notice.word(), now.as_str()) else { return Verdict::Muted };
            let muted = mutes.covers(session, kept.as_deref().unwrap_or(""));
            (kept, muted)
        };
        if muted {
            return Verdict::Muted;
        }
        match self.fleet_rule_for(notice.word(), text, session, manifest.as_deref().unwrap_or("")).await {
            Some(rule) => Verdict::Does(self.does_now(&rule, session, manifest.as_deref().unwrap_or("")).await),
            None => Verdict::Tell,
        }
    }

    /// [`Self::told_by_fleet`] where a hosted thread keeps `row` in place of Fleet's message, so what the
    /// person did is drawn once, as itself.
    pub async fn told_by_fleet_as(
        self: &Arc<Self>,
        session: &str,
        text: &str,
        row: SessionRow,
    ) -> Result<bool, Refusal> {
        self.fleet_word(session, text, false, Some(Written::Row(row))).await
    }

    /// Fleet's word to a Job moved into its slot whose process came up somewhere else, so it does not
    /// take "You are now in" at its word (armada-pjn2). Kept from no mute or rule, as the move's own word is.
    pub async fn told_where_it_runs(self: &Arc<Self>, session: &str, text: &str) -> Result<bool, Refusal> {
        self.fleet_word(session, text, false, None).await
    }

    /// Fleet's word to a Job the person has just resumed, kept from no mute or rule: it is the answer
    /// to his own press, and a Job that missed it would not carry on.
    pub async fn told_of_a_resume(self: &Arc<Self>, session: &str, text: &str) -> Result<bool, Refusal> {
        self.fleet_word(session, text, false, None).await
    }

    /// Fleet's word to a Job a repair put right: carry on. Kept from no mute or rule, since Fleet
    /// started the repair itself and a Job that missed the word would stay where it stopped.
    pub async fn told_of_a_repair(self: &Arc<Self>, session: &str, text: &str) -> Result<bool, Refusal> {
        self.fleet_word(session, text, false, None).await
    }

    /// Fleet's word to a Job of what the person just did on something of his. Kept from no mute or rule,
    /// since it answers his own press and the Job can only act on it by being told.
    pub async fn told_of_his_act(self: &Arc<Self>, session: &str, text: &str) -> Result<bool, Refusal> {
        self.fleet_word(session, text, false, None).await
    }

    /// Fleet's word to a Job that work it started failed: its wait can no longer be met, or its message to another
    /// Job was refused. **It wakes the Job**, as its own work failing does (owner, 10 Dec 2026), kept from no mute or
    /// rule. **A paused Job's is kept for its Resume**, since only his Resume lifts a pause; an ended one keeps it as a row.
    pub async fn told_of_its_failure(self: &Arc<Self>, session: &str, text: String) {
        let told = self.fleet_word_kept_for_resume(session, &text).await;
        let kept = || async { self.store().lock().await.hosting(session).ok().flatten().is_some_and(|one| one.paused_at.is_some()) };
        if !matches!(told, Ok(true)) && !kept().await {
            self.fleet_note(session, text).await;
        }
    }

    /// Fleet's word to a Job that a Job it started has an item open for the person, which its agent may answer
    /// or leave. Kept from no mute or rule, since it is the only way the parent learns of the ask. **Fleet's message
    /// to the agent and no `linked` row**: the item stays on the child's own row, and the person is shown nothing of it
    /// through the parent.
    pub async fn told_of_a_linked_ask(self: &Arc<Self>, session: &str, text: &str) -> Result<bool, Refusal> {
        self.fleet_word(session, text, false, None).await
    }

    /// Fleet's word to a project's first mate by the clock: a reminder it set, its retro, or that it is past its daily cap;
    /// and a start a Job of its project asked for.
    /// Kept from no mute or rule, since the first mate asked for the time or it is Fleet's own, and it can act on it only by
    /// being told. `Ok(false)` for a first mate that is paused or ended.
    pub async fn told_the_first_mate(self: &Arc<Self>, session: &str, text: &str) -> Result<bool, Refusal> {
        self.fleet_word(session, text, false, None).await
    }

    /// Fleet's word to a Job whose start went to its project's first mate: what the first mate did with it, or that it
    /// started by itself. News that asks nothing, kept from no mute or rule, since it is the only way the Job learns it.
    pub async fn told_of_its_start(self: &Arc<Self>, session: &str, text: &str) -> Result<bool, Refusal> {
        self.fleet_word(session, text, true, None).await
    }

    /// Fleet's word to a Job whose subagent or command the person asked stopped from its row. Kept
    /// from no mute or rule, since it answers his own press, and sent mid-turn as any word is.
    pub async fn told_to_stop_one(self: &Arc<Self>, session: &str, text: &str) -> Result<bool, Refusal> {
        self.fleet_word(session, text, false, None).await
    }

    /// Fleet's word to a Job whose draft the person turned into a Document. Kept from no mute or rule,
    /// since it answers his own press and the Job's next revision depends on it. **A paused Job's is kept
    /// for its Resume** and `Ok(false)` until then; an ended Job is told nothing.
    pub async fn told_of_a_conversion(self: &Arc<Self>, session: &str, text: &str) -> Result<bool, Refusal> {
        self.fleet_word_kept_for_resume(session, text).await
    }

    /// Fleet's word to a Job whose process the person restarted from its tools band: news that asks
    /// nothing, kept from no mute or rule since it answers his own press. `Ok(false)` for a paused Job.
    pub async fn told_of_a_mend(self: &Arc<Self>, session: &str, text: &str) -> Result<bool, Refusal> {
        self.fleet_word(session, text, true, None).await
    }

    /// `/compact` to a Job waiting on the owner, as the harness's own command. News that asks nothing,
    /// kept from no mute or rule since the switch is the owner's. `Ok(false)` for a paused or ended Job.
    pub async fn told_to_compact(self: &Arc<Self>, session: &str) -> Result<bool, Refusal> {
        self.fleet_word(session, super::super::compacting::COMPACT, true, None).await
    }

    /// Fleet's word to a Job whose process it started again after the process ended in a turn.
    /// News that asks nothing. **The thread keeps `row` in place of the words**, which only the
    /// agent reads. `Ok(false)` for a paused or ended Job.
    pub async fn told_of_a_death(self: &Arc<Self>, session: &str, text: &str, row: SessionRow) -> Result<bool, Refusal> {
        self.fleet_word(session, text, true, Some(Written::Row(row))).await
    }

    /// [`Self::told_by_fleet`] for a run that ended. **A hosted thread keeps a `ran` row** in place
    /// of Fleet's message, and the agent is sent the same words; a terminal Session's thread is
    /// not Fleet's to write, so it holds the words as it holds any other.
    pub async fn told_of_a_run(
        self: &Arc<Self>,
        session: &str,
        text: &str,
        ran: RunEnd,
    ) -> Result<bool, Refusal> {
        self.fleet_word(session, text, false, Some(Written::Ran(ran))).await
    }

    /// [`Self::told_by_fleet`] for news that asks the agent for nothing: a pull request merged, a
    /// build moved. **The turn it starts leaves the agent's `all_done` standing**, since the agent
    /// has no work to find in it and would not call `all_done` again.
    pub async fn told_news_by_fleet(
        self: &Arc<Self>,
        session: &str,
        text: &str,
        notice: ipc::Notice,
    ) -> Result<bool, Refusal> {
        self.noticed(session, text, true, notice).await.map(Told::settled)
    }

    /// [`Self::told_news_by_fleet`] where a hosted thread keeps `row` in place of Fleet's message.
    pub async fn told_news_by_fleet_as(
        self: &Arc<Self>,
        session: &str,
        text: &str,
        row: SessionRow,
    ) -> Result<bool, Refusal> {
        self.fleet_word(session, text, true, Some(Written::Row(row))).await
    }

    /// The first message of a Session that waited on another, written to its thread as the voice of the
    /// Session it waited on and started as a turn.
    pub async fn first_message_from(
        self: &Arc<Self>,
        session: &str,
        from: SessionVoice,
        text: &str,
    ) -> Result<(), Refusal> {
        self.first_message(session, from, text, false).await
    }

    /// [`Self::first_message_from`] for the brief a waiting Session is sent when its wait is met. **It is
    /// the person's brief in the waited Job's voice**, so the Session's first artifacts follow it as they
    /// follow a message of his.
    pub async fn waited_brief_from(
        self: &Arc<Self>,
        session: &str,
        from: SessionVoice,
        text: &str,
    ) -> Result<(), Refusal> {
        self.first_message(session, from, text, true).await
    }

    /// A message in `from`'s voice with what it carries, files and tags kept as a Job's message keeps them.
    pub async fn message_from(self: &Arc<Self>, sent: SendSessionMessage, from: SessionVoice) -> Result<(), Refusal> {
        Arc::clone(self).send_hosted_written(sent, Written::Message(from), None, None, false).await.map(|_| ())
    }

    async fn first_message(
        self: &Arc<Self>,
        session: &str,
        from: SessionVoice,
        text: &str,
        followed: bool,
    ) -> Result<(), Refusal> {
        let sent = SendSessionMessage {
            session_id: SessionId::carried(session),
            text: text.to_string(),
            attachments: Vec::new(),
            mentions: Vec::new(),
            sketches: Vec::new(),
        };
        Arc::clone(self).send_hosted_written(sent, Written::Message(from), None, None, followed).await.map(|_| ())
    }
}
