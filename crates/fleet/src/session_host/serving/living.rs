//! A hosted session's process: its facts, its reattachment after a restart, and the quiet sweep.

use std::path::Path;

use config::settings as keys;

use super::super::token_use;
use super::*;

impl Fleet {
    /// What a hosted session carries beyond a terminal's row.
    pub fn hosted_facts_of(
        &self,
        id: &str,
        hosting: KeptHosting,
        start: Option<crate::session_host::start_card::StartReads>,
        values: Vec<store::KeptValue>,
    ) -> HostedFacts {
        let runtime = self.hosts().of(id);
        let state = runtime.state();
        let start = start.map(|reads| self.start_wire(&hosting, reads, state.proposal.queued.is_some()));
        HostedFacts {
            harness: hosting.harness.clone(),
            turn: state.turn.clone(),
            asked: state.asked.clone(),
            model: hosting.model,
            resolved_model: state.resolved_model.clone(),
            effort: hosting.effort,
            mode: mode_of(&hosting.mode),
            running: state.process.is_some(),
            commands: if state.commands.is_empty() {
                self.hosts().commands()
            } else {
                state.commands.clone()
            },
            paused: hosting.paused_at.as_deref().map(|at| ipc::SessionPaused {
                at: ipc::Instant::carried(at),
                resuming: hosting.paused_resuming,
            }),
            moving_to_mac: state.to_mac.clone(),
            start,
            start_failed: state.start_failed.as_ref().map(|failed| ipc::StartFailed {
                cause: failed.cause.clone(),
                log: failed.log.clone(),
            }),
            project: hosting.project,
            values: crate::values::Frozen::of(values).map(|frozen| frozen.wire()),
            talk: state.talk.clone(),
        }
    }

    /// The row as it stands, published whole, and answered.
    pub async fn published_hosted(&self, id: &str) -> Result<SessionRecord, Refusal> {
        let record = {
            let store = self.store().lock().await;
            let session = store
                .session(id)
                .map_err(|why| self.ledger_fault(why))?
                .ok_or_else(|| {
                    self.hosted_refusal(NO_SUCH_SESSION, &format!("no job is named {id}"))
                })?;
            self.ledger_row(&store, &session)?
        };
        self.publish(ipc::Event::SessionChanged(record.clone()));
        Ok(record)
    }

    /// Let a process go: it is ended and its late word is not read as the new
    /// one's. The caller holds the state.
    pub fn let_go(state: &mut super::super::State) {
        if let Some(process) = state.process.take() {
            process.end();
        }
        state.generation += 1;
        // A restart owed is made by any end of the process.
        state.restart_after_turn = false;
        state.resolved_model = None;
        state.queued = 0;
        state.unstarted.clear();
    }

    /// A process runs on what it was started with, so a running one ends once its turn is over
    /// and the next message resumes on what the Job names now. **Not while a subagent or background
    /// task of it works** (armada-kwoz): the restart is owed, and made at the end of the first turn
    /// with nothing working, or by `held_moves_made` if the work ends with no turn after it.
    pub async fn restarts_on_what_it_names(&self, id: &str) {
        let working = self.work_beyond_the_turn(id).await;
        let runtime = self.hosts().of(id);
        let mut state = runtime.state();
        if state.process.is_some() {
            match state.turn {
                SessionTurn::Idle if !working => Self::let_go(&mut state),
                _ => state.restart_after_turn = true,
            }
        }
    }

    /// A Job naming a model that is switched off goes back to the Job model, kept so its row says
    /// what it runs on. Whoever named it, a hand-on, a fork or a Job from before the switch, and a
    /// process that outlived a Fleet on it moves too.
    async fn off_a_model_switched_off(&self, id: &str, mut hosting: KeptHosting) -> KeptHosting {
        // A model the other harness takes is no model of the agent CLI's settings.
        let on_agent = self.harness_of(&hosting) == adapters::HostedHarness::AgentCli;
        if on_agent && hosting.model.as_ref().is_some_and(|model| !self.models_on().contains(model)) {
            hosting.model = None;
            let _ = self.store().lock().await.keep_hosting(&hosting);
            self.restarts_on_what_it_names(id).await;
        }
        hosting
    }

    /// The models on were `was_on` before settings.json changed. Every open Job on one that is now
    /// off moves as a change in its model picker moves it: when its turn is over.
    pub async fn models_switched_off(&self, was_on: &[String]) {
        let on = self.models_on();
        if was_on.iter().all(|model| on.contains(model)) {
            return;
        }
        let moved: Vec<String> = {
            let mut store = self.store().lock().await;
            let Ok(hostings) = store.hostings() else { return };
            let mut moved = Vec::new();
            for mut hosting in hostings {
                // A Job naming none runs on what the Job model was when its process started.
                let Some(runs_on) = hosting.model.as_ref().or(hosting.turn_model.as_ref()) else { continue };
                if on.contains(runs_on) || self.harness_of(&hosting) != adapters::HostedHarness::AgentCli {
                    continue;
                }
                let open = store.session(&hosting.session_id).ok().flatten().is_some_and(|session| session.state != store::SessionState::Ended);
                if !open {
                    continue;
                }
                if hosting.model.as_ref().is_some_and(|model| !on.contains(model)) {
                    hosting.model = None;
                    if store.keep_hosting(&hosting).is_err() {
                        continue;
                    }
                }
                moved.push(hosting.session_id);
            }
            moved
        };
        for id in moved {
            self.restarts_on_what_it_names(&id).await;
            let _ = self.published_hosted(&id).await;
        }
    }

    /// Start the session's process if none is running. A keeper a Fleet before
    /// this one started is reattached to rather than replaced.
    /// Boxed here: built inline, its future (`process_of`'s) took a stack slot of its size in each sender's debug frame,
    /// and grew with every start step added, until a test thread's 2 MiB stack ran out.
    pub fn ensure_process<'a>(
        self: &'a Arc<Self>,
        id: &'a str,
        hosting: &'a KeptHosting,
    ) -> std::pin::Pin<Box<impl std::future::Future<Output = Result<(), String>> + 'a>> {
        Box::pin(async move {
            let hosting = self.off_a_model_switched_off(id, hosting.clone()).await;
            self.process_of(id, &hosting, true).await.map(|_| ())
        })
    }

    /// Reattach to every hosted session whose keeper still answers, at boot.
    /// Nothing is started. How many were taken back.
    pub async fn reattached_sessions(self: &Arc<Self>) -> usize {
        let hostings = self.store().lock().await.hostings();
        let Ok(hostings) = hostings else { return 0 };
        let mut taken = 0;
        for hosting in hostings {
            if let Ok(true) = self.process_of(&hosting.session_id, &hosting, false).await {
                taken += 1;
                let _ = self.published_hosted(&hosting.session_id).await;
            }
        }
        taken
    }

    /// A process reattached with its move into the slot still standing is the one from before the
    /// move, in the checkout, while its hosting names the slot: a relative write would land in main.
    /// **The move is owed again**, held until its agents end, as it was (`armada-f7s3`).
    async fn move_owed_again(&self, id: &str, hosting: &KeptHosting, directory: &str) {
        let (Some(slot), Some(branch)) = (hosting.lease_slot, hosting.lease_branch.clone()) else {
            return;
        };
        let waits = self.store().lock().await.slot_waits_of(id).unwrap_or_default();
        if waits.iter().any(|wait| wait.phase == "move" && wait.ended_at.is_none()) {
            let directory = directory.to_string();
            self.hosts().of(id).state().moving =
                Some(crate::session_host::Move { slot, branch, directory, held: true });
        }
    }

    /// Every slot wait the last Fleet left standing ended, but the moves owed again: the line is
    /// read back after, and its waits begin again. Called once, after the reattach at boot.
    pub async fn slot_waits_ended_at_boot(&self) {
        let at = self.now().as_str().to_string();
        let owed: Vec<String> = self
            .hosts()
            .all()
            .into_iter()
            .filter(|(_, runtime)| runtime.state().moving.is_some())
            .map(|(id, _)| id)
            .collect();
        let _ = self.store().lock().await.end_all_slot_waits(&at, &owed);
    }

    /// The session's process, reattached or (where `may_start`) started.
    /// Whether it has one.
    pub(super) async fn process_of(
        self: &Arc<Self>,
        id: &str,
        hosting: &KeptHosting,
        may_start: bool,
    ) -> Result<bool, String> {
        let runtime = self.hosts().of(id);
        // **One start at a time.** The awaits below let a second sender past the check, and its
        // keeper took the first one's socket: the first agent was killed and read as the Job dying.
        let _starting = runtime.starting.lock().await;
        if runtime.state().process.is_some() {
            return Ok(true);
        }
        let served = self.served_named(Some(&ManifestId::carried(&hosting.manifest_id)));
        let (sink, heard) = tokio::sync::mpsc::unbounded_channel::<Heard>();
        let (process, directory, resumed) = match self.hosts().processes().reattach(id, sink.clone()) {
            Some(process) => {
                self.kept_restart(
                    id,
                    "reattached",
                    Some("Fleet came back and took the job's process again"),
                )
                .await;
                let directory = match &served {
                    Ok(served) => Self::directory_of(served, hosting),
                    Err(_) => self
                        .unset_up_directory(id, hosting)
                        .await
                        .unwrap_or_default(),
                };
                self.move_owed_again(id, hosting, &directory).await;
                (process, directory, false)
            }
            None if !may_start => return Ok(false),
            // **The one place a paused Job's agent is kept from starting**, whoever wrote to it:
            // only the person's Resume lifts a pause, and it starts nothing itself.
            None if hosting.paused_at.is_some() => {
                return Err(String::from("the job is paused, and only the person resumes it"));
            }
            None => {
                let harness = self.harness_of(hosting);
                if !self.hosts().processes().installed(harness) {
                    return Err(super::super::process::not_installed(harness));
                }
                // A Job moved to another harness starts afresh on it, handed what it had come to.
                let switched = self.harness_switched(id, harness, hosting.ran).await;
                let (directory, resuming, resumed, served) = match served {
                    Ok(served) => {
                        // **A session that has run is leased its slot before its process starts**, so no
                        // tool call of the first turn is the one that moves it. A harness with no
                        // write gate is leased before every start, and never starts without one.
                        let resuming = switched.is_none() && hosting.ran && self.has_a_conversation(id).await;
                        let gateless = harness.leases_before_start();
                        let resumed = match resuming || switched.is_some() || gateless {
                            true => self.leased_for_resume(&served, hosting).await,
                            false => hosting.clone(),
                        };
                        if gateless
                            && resumed.lease_slot.is_none()
                            && mode_of(&resumed.mode) != SessionMode::Plan
                            && !self.job_carries_no_code(id).await
                        {
                            return Err(format!(
                                "every slot is in use, and a {} job starts only in a slot of its own",
                                harness.name(),
                            ));
                        }
                        let directory = Self::directory_of(&served, &resumed);
                        (directory, resuming, resumed, Some(served))
                    }
                    // Setup's session has no Manifest and so no slot: it runs in the root it started in.
                    Err(_) => {
                        let directory = self.unset_up_directory(id, hosting).await.ok_or_else(|| {
                            format!("the repository {} is no longer served", hosting.manifest_id)
                        })?;
                        let resuming = switched.is_none() && hosting.ran && self.has_a_conversation(id).await;
                        (directory, resuming, hosting.clone(), None)
                    }
                };
                let hosting = &resumed;
                self.mod_filled_for_launch().await;
                let (compaction_window, subagent_cache_ttl, connectors, skills_off, thinking_summaries) = {
                    let now = self.machine_settings().now();
                    (
                        now.get(keys::COMPACTION_WINDOW),
                        now.get(keys::SUBAGENT_CACHE_TTL),
                        token_use::connectors_on(
                            now.get(keys::CONNECTORS_OFF),
                            &hosting.manifest_id,
                            served.as_ref().is_none_or(|served| served.manifest().connectors()),
                        ),
                        token_use::skills_off(
                            now.get(keys::SKILLS_OFF),
                            &hosting.manifest_id,
                            |name| {
                                served
                                    .as_ref()
                                    .is_some_and(|served| adapters::has_own_skill(Path::new(served.root()), name))
                            },
                        ),
                        now.get(keys::HARNESS_THINKING_SUMMARIES),
                    )
                };
                let start = Start {
                    directory: directory.clone(),
                    session: id.to_string(),
                    // **Resumed only where there is a conversation to resume.** A process that
                    // started and ended before its first turn wrote none, and `--resume` on it
                    // exits at once ("No conversation found"), so every later message was lost
                    // (s-c271bfe5, 8 Oct 2026). Started fresh under the same id instead.
                    resuming,
                    forking: hosting.fork_of.clone(),
                    fork_note: match &hosting.fork_of {
                        Some(old) => self.fork_note_of(id, old).await,
                        None => None,
                    },
                    fork_cut: match hosting.fork_of {
                        Some(_) => self.fork_cut_of(id).await,
                        None => None,
                    },
                    // Read at each start, so an edit to the note reaches the next process. The
                    // Logbook and a Job's own acts are a Job's, and the Operator is not one: it is told
                    // how he takes things in, without them.
                    note: match hosting.operator {
                        true => {
                            let first = switched.as_ref().map(|(_, note)| note.clone()).into_iter().chain(self.successor_note_of(id).await);
                            let told: Vec<String> = first.into_iter().chain(Some(self.operator_ways_note())).collect();
                            Some(told.join("\n\n"))
                        }
                        false => {
                            let first = switched.as_ref().map(|(_, note)| note.clone()).into_iter().chain(self.successor_note_of(id).await);
                            let logbook = self.logbook_note_of(served.as_ref().map(|one| one.root())).await;
                            // The holds on its project, which he has not lifted, then the owner's ways.
                            let holds = match hosting.project.as_deref() {
                                Some(project) => self.holds_note(project).await,
                                None => None,
                            };
                            // Every active standing rule, kept as told to this Job.
                            let rules = self.standing_rules_note(id).await;
                            let told: Vec<String> = first.into_iter().chain(logbook).chain(holds).chain(rules).chain(Some(self.ways_note())).collect();
                            Some(told.join("\n\n"))
                        }
                    },
                    name: address_of(id),
                    harness,
                    // None chosen is the Session default at the time the process starts, not when it was made.
                    model: self.model_for(harness, hosting),
                    models: self.models_on(),
                    effort: hosting.effort.clone(),
                    mode: mode_of(&hosting.mode),
                    readable: vec![self.uploads_of(id).to_string_lossy().into_owned()],
                    connectors,
                    compaction_window,
                    subagent_cache_ttl,
                    skills_off,
                    thinking_summaries,
                    operator: match (hosting.operator, hosting.project.as_deref()) {
                        (true, project) => {
                            // Its project's skills, linked into its folder again at each start.
                            self.first_mate_skills_kept(project.unwrap_or_default()).await;
                            Some(self.operator_prompt_of(project.unwrap_or_default()).await)
                        }
                        (false, _) => None,
                    },
                    // A Job's alone: the Operator is not one.
                    kit_servers: match served.as_ref().filter(|_| !hosting.operator) {
                        Some(served) => self.kit_here(served).await.into_iter()
                            .filter(|(server, reach)| core_model::a_drone_resolves(server, *reach))
                            .map(|(server, _)| (server.name.as_str().to_string(), (&server.address).into()))
                            .collect(),
                        None => Vec::new(),
                    },
                    plugins: match hosting.operator {
                        true => Vec::new(),
                        false => self.plugin_servers(hosting.project.as_deref()).await,
                    },
                };
                let process = self.hosts().processes().start(&start, sink)?;
                if let Some((was, _)) = switched {
                    self.harness_moved(id, was, harness, true).await;
                }
                (process, directory, hosting.ran)
            }
        };
        // **Placed before anything awaits.** The agent's relay asks the door for its tools as it
        // boots, and a pid not yet recorded reads as no Job's: it came up without the permission
        // tool and exited at its first command, and its restart did the same.
        let generation = {
            let mut state = runtime.state();
            state.process = Some(process);
            state.on_your_words = hosting.on_your_words;
            state.operator = hosting.operator;
            // Codex reads none of his words mid-turn: `codex_turns` gives them the next turn.
            state.words_wait_for_turn_end = self.harness_of(hosting) == adapters::HostedHarness::Codex;
            state.directory = directory;
            state.last_active = std::time::Instant::now();
            state.generation
        };
        if resumed {
            let mut cut = self.cut_off_subagents(id).await;
            cut.extend(self.cut_off_background(id).await);
            self.calls_let_go(id).await;
            self.kept_restart(id, "resumed", super::super::cut_off::cut_off_said(&cut).as_deref())
                .await;
            runtime.state().cut_off = cut;
        }
        if !hosting.ran {
            // Read again: a lease taken before the start was kept on the row since `hosting` was read (armada-lvmn).
            {
                let mut store = self.store().lock().await;
                if let Ok(Some(mut kept)) = store.hosting(id) {
                    kept.ran = true;
                    let _ = store.keep_hosting(&kept);
                }
            }
            self.started_kept(id, hosting).await;
        }
        tokio::spawn(Self::listening(
            Arc::clone(self),
            id.to_string(),
            generation,
            heard,
        ));
        if self.hosts().start_sweeping() {
            let fleet = Arc::clone(self);
            let every =
                (self.hosts().quiet() / 4).clamp(Duration::from_secs(1), Duration::from_secs(30));
            tokio::spawn(async move {
                loop {
                    tokio::time::sleep(every).await;
                    fleet.sweep_quiet().await;
                    fleet.held_moves_made().await;
                    fleet.processes_moved_onto_mod().await;
                }
            });
        }
        Ok(true)
    }

    /// Everything one process says, in order. **Boxed**, because hearing a
    /// message from one session can start another's process, which listens
    /// again, and a future that contains itself cannot be proved `Send`.
    pub(super) fn listening(
        fleet: Arc<Self>,
        id: String,
        generation: u64,
        mut heard: tokio::sync::mpsc::UnboundedReceiver<Heard>,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>> {
        Box::pin(async move {
            while let Some(said) = heard.recv().await {
                fleet.heard(&id, generation, said).await;
            }
        })
    }

    /// End every process that has been quiet for longer than the setting, unless an agent of it is
    /// still working, then compact the Jobs waiting on the owner whose cache is nearly out. **Called
    /// on a timer, and by a test**, which would not wait for one.
    pub async fn sweep_quiet(self: &Arc<Self>) {
        let quiet = self.hosts().quiet();
        let is_quiet = |state: &super::super::State| {
            state.process.is_some()
                && matches!(state.turn, SessionTurn::Idle)
                && state.asked.is_none()
                // A move ends this process itself, and tells the Job.
                && state.moving.is_none()
                && state.last_active.elapsed() >= quiet
        };
        let mut ended = Vec::new();
        let mut closed = Vec::new();
        let mut gone_quiet = Vec::new();
        for (id, runtime) in self.hosts().all() {
            let mut state = runtime.state();
            if state.reattached_busy
                && matches!(state.turn, SessionTurn::Working { .. })
                && state.last_active.elapsed() >= REATTACH_QUIET
            {
                state.reattached_busy = false;
                state.turn = SessionTurn::Idle;
                ended.push(id.clone());
                closed.push(id.clone());
                continue;
            }
            if is_quiet(&state) {
                gone_quiet.push((id, Arc::clone(&runtime)));
            }
        }
        for (id, runtime) in gone_quiet {
            if self.work_beyond_the_turn(&id).await {
                continue;
            }
            // Read again under the lock: a turn may have begun while the ledger was read.
            let mut state = runtime.state();
            if is_quiet(&state) {
                Self::let_go(&mut state);
                ended.push(id);
            }
        }
        // After the state locks are dropped: a reattached turn that went quiet is over, not dead.
        for id in closed {
            self.turn_closed(&id).await;
        }
        for id in ended {
            let _ = self.published_hosted(&id).await;
        }
        self.compacted_while_waiting().await;
    }
}
