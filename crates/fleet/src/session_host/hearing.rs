//! What a hosted session's process says, turned into rows and turns, and what
//! one session says to another. Since 23.49.
//!
//! **A turn that nobody on the person's side started is a wake.** Fleet counts
//! the messages it wrote; a turn that opens with none outstanding was started
//! by another session's `SendMessage`, and the thread says whose.

use std::sync::Arc;

use adapter_traits::{DroneEvent, PlanStatus, Speaker};
use api::Sessions;
use ipc::{SessionRow, SessionTurn, SessionVoice, SessionVoiceNamed};

use super::message_reach::{refused_to, Carrier, Side, Unreachable};
use super::process::Heard;
use super::rows::UserLine;
use super::{address_of, Move, Runtime};
use crate::daemon::Fleet;
use crate::build_keeping::build_heard;
use crate::build_record::Observed;
use crate::session_links::LinkedBy;

use crate::timeline::{Doer, FileAct, Seen};

/// How long after a turn ends a line Fleet wrote may take to begin the next one. A process takes a
/// queued line at once, so a longer wait is a line it folded into the turn that just ended.
const NEXT_TURN_WITHIN: std::time::Duration = if cfg!(any(test, feature = "test-support")) {
    std::time::Duration::from_millis(300)
} else {
    std::time::Duration::from_secs(10)
};

/// Whether `cwd` is `slot` or inside it, read through links, so `/var` and `/private/var` are one place.
fn runs_under(cwd: &str, slot: &str) -> bool {
    let real = |path: &str| std::fs::canonicalize(path).unwrap_or_else(|_| std::path::PathBuf::from(path));
    real(cwd).starts_with(real(slot))
}

impl Fleet {
    /// One thing a process said. `generation` is the process's own: what a
    /// process let go says afterwards is not the session's.
    pub async fn heard(self: &Arc<Self>, id: &str, generation: u64, said: Heard) {
        let runtime = self.hosts().of(id);
        if runtime.state().generation != generation {
            return;
        }
        match said {
            Heard::Gone => {
                let (working, complaint, lost) = {
                    let mut state = runtime.state();
                    let gone = state.process.take();
                    let complaint = gone.as_ref().map(|p| p.complaint()).unwrap_or_default();
                    // Its socket is taken away, so a replacement is not found
                    // at it: the keeper of a gone agent would say so again.
                    if let Some(gone) = &gone {
                        gone.end();
                    }
                    state.queued = 0;
                    state.restart_after_turn = false;
                    let working = matches!(state.turn, SessionTurn::Working { .. });
                    // A move that waited on agents is still owed between turns, and now waits on nothing.
                    if working {
                        state.moving = None;
                    }
                    state.turn = SessionTurn::Idle;
                    // Lines it never took are not lost with it: once.
                    let lost = match state.retried {
                        true => Vec::new(),
                        false => state.unstarted.take(),
                    };
                    state.unstarted.clear();
                    state.retried = !lost.is_empty();
                    // Dropped, so whoever waits hears the process ended rather than waiting it out.
                    state.controls.clear();
                    (working, complaint, lost)
                };
                // The move it was waiting on is not made: `moving` went with the process.
                if runtime.state().moving.is_none() {
                    self.slot_wait_ended(id, Some("move")).await;
                }
                // Fleet letting a process go changes the generation, so one heard here ended on its own.
                self.stop_kept(id).await;
                if working {
                    self.kept_restart(
                        id,
                        "ended",
                        Some("the job's process ended while a turn ran"),
                    )
                    .await;
                }
                // A death that said something is shown even between turns. One in a turn Fleet continues
                // is the `restart` row alone.
                let continued = working && lost.is_empty();
                if !continued && (working || !complaint.is_empty()) {
                    self.fleet_note(id, format!("The job's process ended{complaint}"))
                        .await;
                }
                self.calls_let_go(id).await;
                // Lines it never took are sent again by the branch below; a turn that took them is not lost.
                if continued {
                    self.died_with_a_turn_open(id).await;
                }
                if !lost.is_empty() {
                    self.send_again(id, &runtime, lost).await;
                }
                let _ = self.published_hosted(id).await;
            }
            Heard::Answered(answer) => {
                // None waits on a line answered after its wait ran out, or replayed after a reattach.
                let waiter = runtime.state().controls.remove(&answer.request_id);
                if let Some(waiter) = waiter {
                    let _ = waiter.send(answer.outcome);
                }
            }
            Heard::Attached { busy } => {
                {
                    let mut state = runtime.state();
                    state.last_active = std::time::Instant::now();
                    if busy {
                        state.turn = SessionTurn::Working { woken_by: None };
                        state.reattached_busy = true;
                    }
                }
                let _ = self.published_hosted(id).await;
            }
            Heard::Commands(names) => {
                self.hosts().heard_commands(names.clone());
                runtime.state().commands = names;
                let _ = self.published_hosted(id).await;
            }
            Heard::Events(events) => {
                {
                    let mut state = runtime.state();
                    state.last_active = std::time::Instant::now();
                    state.reattached_busy = false;
                }
                for event in events {
                    self.hear(id, &runtime, event).await;
                }
            }
            Heard::Ran(records) => {
                let came_back = records.iter().any(|record| matches!(record, adapters::session_runs::Record::Done { .. }));
                self.runs_heard(&runtime, records);
                // A command that came back is kept now, so a Job started before this turn ends is
                // told it; the place is written when the turn ends.
                if came_back {
                    let (fleet, id, runtime) = (Arc::clone(self), id.to_string(), Arc::clone(&runtime));
                    tokio::spawn(async move { fleet.runs_kept(&id, &runtime).await });
                }
            }
            Heard::Spawned(calls) => {
                let mut state = runtime.state();
                for one in calls {
                    state.spawns.told(&one.call, &one.kind);
                    state.call_rows.spawned(&one.call, one.background);
                }
            }
            Heard::Subagent { events, call } => {
                {
                    let mut state = runtime.state();
                    state.last_active = std::time::Instant::now();
                    state.reattached_busy = false;
                }
                // A subagent line that names no call is still a subagent's, not the agent's own.
                let call = call.unwrap_or_default();
                for event in &events {
                    self.work_heard(id, event, Some(&call)).await;
                }
                let latest = events.iter().rev().find_map(|event| match event {
                    DroneEvent::Called { tool, detail, .. } => Some(match detail.shown() {
                        "" => tool.clone(),
                        shown => format!("{tool} {shown}"),
                    }),
                    _ => None,
                });
                if let (Some(latest), false) = (latest, call.is_empty()) {
                    self.subagent_called(id, &call, latest).await;
                }
            }
        }
    }

    /// Start a replacement for a process that was gone before it took these
    /// lines, which resumes the conversation, and write them to it.
    pub async fn send_again(
        self: &Arc<Self>,
        id: &str,
        runtime: &Arc<Runtime>,
        lines: Vec<String>,
    ) {
        let started = match self.session_and_hosting(id).await {
            Ok((_, hosting)) => self.ensure_process(id, &hosting).await,
            Err(_) => Err(String::from("the job could not be read")),
        };
        match started {
            Ok(()) => {
                let mut state = runtime.state();
                state.turn = SessionTurn::Working { woken_by: None };
                state.last_active = std::time::Instant::now();
                for line in lines {
                    state.send_turn(line);
                }
            }
            Err(why) => {
                self.fleet_note(id, format!("The job's process would not start again: {why}"))
                    .await;
            }
        }
    }

    /// A tool call of the session's, or of a subagent in it: entered on the timeline and heard by the
    /// build record, whichever tool made it.
    async fn work_heard(self: &Arc<Self>, id: &str, event: &DroneEvent, subagent: Option<&str>) {
        self.touch_heard(id, event, subagent).await;
        self.background_heard(id, event).await;
        // A terminal session's own mod tells these; a hosted one is heard here.
        if let Some(done) = crate::timeline::tool_of(&**self.harness(), event) {
            let (doer, cwd) = match self.store().lock().await.session(id) {
                Ok(Some(session)) => (Doer::of_session(&session), Some(session.cwd)),
                _ => (Doer::session(id, None, None), None),
            };
            let edited = matches!(done, Seen::File(FileAct::Edit, _));
            match done {
                Seen::File(act, path) => {
                    let file = self.file_named(cwd.as_deref(), &path);
                    self.timeline().touched(doer, act, 1, Some(file));
                }
                Seen::Ran(command) => self.timeline().ran(doer, command),
                Seen::Called(reach) => self.timeline().called(doer, reach),
            }
            let heard = if edited { Observed::Edited } else { Observed::Worked };
            let now = self.now().as_str().to_string();
            let shown = build_heard(&mut *self.store().lock().await, id, &heard, &now).unwrap_or(false);
            if shown {
                let _ = self.published_hosted(id).await;
            }
        }
    }

    /// The files a tool call changed, kept for the Field and the plan: who made the edit is the
    /// subagent whose call the line sat under, else the Session's own agent. Throttled as a call is.
    async fn touch_heard(self: &Arc<Self>, id: &str, event: &DroneEvent, subagent: Option<&str>) {
        let touched = crate::file_touching::touches_of(&**self.harness(), event);
        if touched.is_empty() {
            return;
        }
        let by = subagent.map(|call| {
            let kind = self.hosts().of(id).state().spawns.kind_of(call).unwrap_or("subagent").to_string();
            (kind, call.to_string())
        });
        let now = self.now().as_str().to_string();
        let home = self.host().home.clone();
        let shown = {
            let mut store = self.store().lock().await;
            let Ok(Some(session)) = store.session(id) else { return };
            let mut shown = false;
            for (path, act) in touched {
                let worktree = self.worktree_of_touch(&session.cwd, &path);
                let Some(path) = crate::file_touching::rooted(&worktree, &session.cwd, &home, &path) else { continue };
                shown |= crate::plan_keeping::touch_kept(&mut store, id, by.clone(), &path, act, &now).unwrap_or(false);
            }
            shown
        };
        if shown {
            let step = self.hosts().of(id).state().activity.changed(self.hosts().activity_every());
            self.publish_step(id.to_string(), step);
        }
    }

    async fn hear(self: &Arc<Self>, id: &str, runtime: &Arc<Runtime>, event: DroneEvent) {
        self.work_heard(id, &event, None).await;
        if matches!(event, DroneEvent::Said { by: Speaker::Drone, .. } | DroneEvent::Called { .. }) {
            self.signed_in_heard(id).await;
        }
        match event {
            DroneEvent::FleetDoorChecked { ready } => {
                self.codex_door_checked(id, runtime, ready).await;
            }
            DroneEvent::Started { model, harness, autonomous, .. } => {
                let one_prompt_per_turn = autonomous.is_some();
                let autonomous = autonomous.unwrap_or(false);
                self.init_kept(id, &harness).await;
                let arriving = runtime.state().arriving.take();
                if let Some(slot) = arriving.filter(|slot| !harness.cwd.is_empty() && !runs_under(&harness.cwd, slot)) {
                    let text = format!(
                        "Your process runs in {}, not in your slot {slot}. Make every write in {slot} by its \
                         absolute path, and start each command there.",
                        harness.cwd
                    );
                    let _ = self.told_where_it_runs(id, &text).await;
                }
                // Before a mend reads them: what was written before the turn before this one is read by now.
                {
                    let mut state = runtime.state();
                    if !one_prompt_per_turn {
                        state.unstarted.turn_began();
                    }
                }
                // A process mended on this line has not started the turn: it is sent again to the next.
                if self.tools_healed(id, runtime, &harness, one_prompt_per_turn).await {
                    return;
                }
                self.limit_cleared(id).await;
                let began = self.now().as_str().to_string();
                let began_at = began.clone();
                let noticed = {
                    let mut state = runtime.state();
                    let noticed = !autonomous && state.fleet_told > 0;
                    if !autonomous {
                        state.fleet_told = state.fleet_told.saturating_sub(1);
                    }
                    noticed
                };
                // A turn begun again is work the agent had said was over. Fleet's own notice
                // is not: the agent has nothing new to do, and does not call `all_done` again.
                if !noticed {
                    self.done_cleared(id).await;
                    // And it ends the reply the turn before left.
                    self.turn_end_cleared(id).await;
                }
                if !model.trim().is_empty() {
                    let _ = self.store().lock().await.keep_effective_session_model(id, &model);
                }
                {
                    let mut state = runtime.state();
                    // A turn Fleet's own notice began is a new turn all the same.
                    state.activity.turn_began();
                    state.turn_began = Some(began);
                    state.said = None;
                    state.carded = false;
                    state.resolved_model = (!model.is_empty()).then_some(model);
                    state.last_active = std::time::Instant::now();
                    let counted = !autonomous && state.queued > 0;
                    if !autonomous {
                        if one_prompt_per_turn {
                            if counted {
                                state.unstarted.consume_one();
                            }
                        } else {
                            state.unstarted.began_with_a_line(counted);
                        }
                    }
                    if counted {
                        state.queued -= 1;
                        state.retried = false;
                        state.turn = SessionTurn::Working { woken_by: None };
                    } else {
                        let by = (!autonomous && !state.woken_by.is_empty()).then(|| state.woken_by.remove(0));
                        state.turn = SessionTurn::Working { woken_by: by };
                    }
                }
                // Kept where the first line of every turn is heard, a replayed one after a reattach too.
                self.turn_opened(id, &began_at).await;
                let _ = self.published_hosted(id).await;
            }
            DroneEvent::Said {
                text,
                by: by @ (Speaker::Drone | Speaker::Harness),
            } => {
                // What is said between the lease and the move is the agent
                // standing down, and the person is not shown it. A later turn, while
                // the move waits on agents, is said to them.
                let text = adapters::terminal_thread::agent_said(&text);
                let standing_down = runtime.state().moving.as_ref().is_some_and(|moving| !moving.held);
                if standing_down || text.trim().is_empty() {
                    return;
                }
                // The harness's words are shown but are not the agent's reply, so a turn
                // ending on them asks the person nothing.
                if by == Speaker::Drone {
                    runtime.state().said = Some(text.clone());
                    self.said_seen(id, &text);
                    self.links_seen(id, &text, LinkedBy::Agent).await;
                }
                // A first mate's reply joins the talk it named last with `join_talk`; the harness's words join none.
                let talk = (by == Speaker::Drone).then(|| runtime.state().talk.clone()).flatten();
                self.row_put(
                    id,
                    SessionRow::Message {
                        id: self.row_id(id),
                        at: self.instant(),
                        from: SessionVoice::Agent,
                        text,
                        files: Vec::new(),
                        tags: Vec::new(),
                        notice: None,
                        queued: false,
                        edited_at: None,
                        aside: None,
                        sketches: Vec::new(),
                        talk,
                    },
                )
                .await;
            }
            DroneEvent::PlanUpdated { tasks } => {
                let tasks = tasks.into_iter().enumerate().map(|(index, (text, status))| {
                    let status = match status {
                        PlanStatus::Pending => ipc::ReportedTaskStatus::Pending,
                        PlanStatus::InProgress => ipc::ReportedTaskStatus::InProgress,
                        PlanStatus::Completed => ipc::ReportedTaskStatus::Completed,
                    };
                    ipc::ReportedTask { id: index.to_string(), text, status, by: None }
                }).collect();
                let _ = self.report_session(ipc::SessionReport {
                    harness: adapters::CODEX_HARNESS.into(),
                    session_id: ipc::SessionId::carried(id),
                    fact: ipc::SessionFact::Tasks { tasks },
                }).await;
            }
            DroneEvent::Reasoned { text } => {
                // Drawn as the words around it are: not while the agent stands down for a move.
                if runtime.state().moving.as_ref().is_some_and(|moving| !moving.held) {
                    return;
                }
                self.row_put(id, SessionRow::Reasoning { id: self.row_id(id), at: self.instant(), text }).await;
            }
            DroneEvent::Called { tool, detail, call } => {
                let shown = detail.whole().unwrap_or(detail.shown()).to_string();
                // Sent once the sender's thread holds the call: a Job on his other Mac is a round trip away.
                let sent = adapters::sent_message(&tool, &shown).map(|(to, message)| (to.to_string(), message.to_string()));
                let home = std::env::var("HOME").unwrap_or_default();
                if let Some(path) = adapters::written_document(&tool, &shown, &home) {
                    self.artifact_made(id, path, "file").await;
                }
                if let Some(path) = adapters::written_job_page(&tool, &shown, &home) {
                    runtime.state().pages.insert(call.clone(), path);
                }
                let image = adapters::viewed_image(&tool, &shown, &home);
                if let Some(path) = &image {
                    self.artifact_made(id, path.clone(), "image").await;
                }
                let message = adapters::message_sent(&tool, &detail);
                let checks = adapters::background_form(&tool) == Some("command")
                    && super::check_calls::runs_armada_check(&shown);
                let text = if shown.is_empty() {
                    tool
                } else {
                    format!("{tool} {shown}")
                };
                let (row, at) = (self.row_id(id), self.instant());
                // A subagent call's row is put again as the subagent works, so it is remembered by its call.
                let description = detail.description().map(str::to_string);
                let drawn = runtime.state().call_rows.drawn(&call, &row, &at, &text, description.as_deref());
                let row = drawn.unwrap_or(SessionRow::Tool { id: row, at, text, description, subagent: None, image, message });
                if checks {
                    runtime.state().check_calls.called(&call, row.id());
                }
                self.row_put(id, row).await;
                if let Some((to, message)) = sent {
                    self.delivered(id, &to, &message).await;
                }
            }
            // A page is read off the disk once the tool that wrote it has answered, and not when it was reached for.
            DroneEvent::Answered { call, failed } => {
                runtime.state().check_calls.answered(&call);
                let page = runtime.state().pages.remove(&call);
                if let (Some(path), false) = (page, failed) {
                    self.page_written(id, path).await;
                }
                // The CLI hands the person's held words over with the round of results that frees the turn.
                let (read, reads_now) = {
                    let mut state = runtime.state();
                    let takes_words = !state.words_wait_for_turn_end;
                    (state.call_rows.answered(&call, takes_words), state.call_rows.reads_now(takes_words))
                };
                for row in &read {
                    self.row_put(id, row.clone()).await;
                }
                if reads_now {
                    self.forgotten_words_read(id, &read).await;
                }
            }
            DroneEvent::Ended { cost_micros, .. } => {
                let read = runtime.state().call_rows.read();
                for row in &read {
                    self.row_put(id, row.clone()).await;
                }
                self.forgotten_words_read(id, &read).await;
                self.turn_ended(id, runtime, cost_micros).await;
            }
            // The harness's words for it were shown as a row; this signs the Fleet out.
            // The process keeps the sign-in it started on, renewed or not, so it is let go when the
            // turn is over and the next one, a wake or his word, starts on the sign-in as it is then.
            DroneEvent::SignedOut => {
                self.signed_out_heard(runtime);
                self.restarts_on_what_it_names(id).await;
            }
            _ => {}
        }
    }

    async fn turn_ended(self: &Arc<Self>, id: &str, runtime: &Arc<Runtime>, cost_micros: u64) {
        self.so_far_wanted(id);
        let now = self.now().as_str().to_string();
        let mut named = (None, None);
        let mut cwd = None;
        let mut on_codex = false;
        {
            let mut store = self.store().lock().await;
            if let Ok(Some(mut session)) = store.session(id) {
                named = (session.title.clone(), session.manifest_id.clone());
                cwd = Some(session.cwd.clone());
                on_codex = adapters::HostedHarness::named(&session.harness) == Some(adapters::HostedHarness::Codex);
                session.last_turn_at = Some(now.clone());
                session.last_seen_at = now.clone();
                let before = session.figures.cost_micros.unwrap_or(0);
                session.figures.cost_micros = Some(before.max(cost_micros));
                let _ = store.keep_session(&session);
            }
        }
        // Setup's session may have written its root's armada.yml this turn: load it, as Write does.
        if let (None, Some(cwd)) = (&named.1, &cwd) {
            if let Some(repository) = self.repositories().at(cwd) {
                self.set_up_after_write(&repository);
            }
        }
        // Ending the process for a move would take them with it, so the move waits and this turn ends as any other.
        let working = self.work_beyond_the_turn(id).await;
        let (moving, restart, began, said, carded, pages_since, left) = {
            let mut state = runtime.state();
            state.last_active = std::time::Instant::now();
            let moving = match state.moving.take() {
                Some(moving) if working || moving.held => {
                    state.moving = Some(Move { held: true, ..moving });
                    None
                }
                moving => moving,
            };
            (
                moving,
                state.restart_after_turn,
                state.turn_began.take(),
                state.said.take(),
                std::mem::take(&mut state.carded),
                std::mem::replace(&mut state.pages_since, std::time::SystemTime::now()),
                state.left.take(),
            )
        };
        // What the Job ran this far is remembered, off the turn so the board is not held for a file.
        {
            let (fleet, id, runtime) = (Arc::clone(self), id.to_string(), Arc::clone(runtime));
            tokio::spawn(async move { fleet.runs_learnt(&id, &runtime).await });
        }
        // Codex says its windows and the Job's context only in the rollout the turn wrote.
        if on_codex {
            let (fleet, id) = (Arc::clone(self), id.to_string());
            tokio::spawn(async move { fleet.codex_turn_read(&id).await });
        }
        // A page changed by anything but Write or Edit is heard nowhere else, so it is read where the turn ends,
        // and where the Job worked before a lease this turn moved it.
        for cwd in left.into_iter().chain(cwd) {
            let (fleet, id) = (Arc::clone(self), id.to_string());
            tokio::spawn(async move { fleet.pages_reread(&id, &cwd, pages_since).await });
        }
        // How the turn ended, read off what the agent said and never off a tool it called. A turn held
        // for a slot and resumed in it is one turn to the person, so that move's end is not entered.
        if moving.is_none() {
            self.turn_end_kept(id, &now, said.as_deref(), carded).await;
            // His open questions are read against the reply on the notice loop, off this turn.
            self.questions_due_at(id).await;
            // A turn held for a slot stays open: the same turn carries on in it.
            self.turn_closed(id).await;
        }
        // **Once, where the turn ends**, never on the rows between. A turn held for a slot and
        // resumed in it is one turn to the person, so that move's end is not entered.
        if moving.is_none() {
            self.session_turn(id, named, began.as_deref(), &now);
            // A walk built from a commit the Job has moved past is built again, with no one asking.
            Box::pin(self.walk_builds_moved(id, true, began.as_deref())).await;
        }
        if let Some(moving) = moving {
            self.moved_into(id, moving).await;
            return;
        }
        let late = {
            let mut state = runtime.state();
            state.reattached_busy = false;
            // A move about to be made or waiting on agents starts on what the Job names itself, and a
            // restart owed waits for the agents the turn left working, as the move does.
            state.restart_after_turn = restart && working && state.moving.is_none();
            if restart && !working && state.moving.is_none() {
                Self::let_go(&mut state);
            }
            state.turn = if state.queued > 0 {
                SessionTurn::Working { woken_by: None }
            } else {
                SessionTurn::Idle
            };
            // A slot granted to a queued session while this turn was ending, or a move whose agents have ended.
            match state.turn {
                SessionTurn::Idle if !working => state.moving.take(),
                _ => None,
            }
        };
        if let Some(late) = late {
            self.moved_into(id, late).await;
            return;
        }
        // A move to another Mac waits for the same: the turn over and the agents it started ended.
        if !working {
            let taken = runtime.state().mac_move_taken();
            if let Some(mac) = taken {
                self.carried_to_mac_apart(id, mac);
                return;
            }
        }
        // A wait on another Job pauses the Job here, where its turn is over and nothing it started runs on.
        if !working && runtime.state().queued == 0 {
            self.live_wait_due_apart(id);
            // So does a pause the first mate asked for.
            self.first_mate_pause_due_apart(id);
        }
        let _ = self.published_hosted(id).await;
        if runtime.state().queued > 0 {
            self.next_turn_awaited(id, runtime);
        } else {
            let (fleet, id) = (Arc::clone(self), id.to_string());
            tokio::spawn(async move { fleet.slots_reclaimed(&id).await });
        }
    }

    /// A turn ended with lines Fleet wrote still uncounted by a start. The process folds lines that
    /// reach it together into one turn, so Fleet's count can sit above its turns for good, and the
    /// session would read as working with nothing running. **If no turn has begun within
    /// [`NEXT_TURN_WITHIN`], the count is wrong and the session is idle.**
    fn next_turn_awaited(self: &Arc<Self>, id: &str, runtime: &Arc<Runtime>) {
        let (fleet, id, runtime) = (Arc::clone(self), id.to_string(), Arc::clone(runtime));
        tokio::spawn(async move {
            tokio::time::sleep(NEXT_TURN_WITHIN).await;
            let missed = {
                let mut state = runtime.state();
                let missed = state.queued > 0
                    && state.turn_began.is_none()
                    && matches!(state.turn, SessionTurn::Working { .. });
                if missed {
                    state.queued = 0;
                    state.unstarted.clear();
                    state.turn = SessionTurn::Idle;
                }
                missed
            };
            if missed {
                fleet.turn_closed(&id).await;
                let _ = fleet.published_hosted(&id).await;
            }
        });
    }

    /// The turn that held a write is over: end the process and resume the
    /// session with the slot as its directory, then tell it where it is.
    /// **What was written to the old process and not started goes to the new one after**, as Fleet's
    /// notices told while the write was held: `let_go` clears them with the process.
    pub(super) async fn moved_into(self: &Arc<Self>, id: &str, moving: Move) {
        let runtime = self.hosts().of(id);
        let unstarted = {
            let mut state = runtime.state();
            let unstarted = state.unstarted.take();
            Self::let_go(&mut state);
            unstarted
        };
        let Ok((_, hosting)) = self.session_and_hosting(id).await else {
            self.slot_wait_ended(id, Some("move")).await;
            return;
        };
        let arrived = format!(
            "You are now in {}, a worktree leased for you on branch {}. Carry on with what you \
             were doing, including the write that was held.",
            moving.directory, moving.branch
        );
        let started = self.ensure_process(id, &hosting).await;
        let arrived = super::cut_off::told(&mut runtime.state(), arrived);
        let line = ipc::encode(&UserLine::of(arrived, Vec::new()));
        match (started, line) {
            (Ok(()), Ok(line)) => {
                let mut state = runtime.state();
                state.arriving = Some(moving.directory.clone());
                state.turn = SessionTurn::Working { woken_by: None };
                state.send_turn(line);
                for line in unstarted {
                    state.send_turn(line);
                }
            }
            (started, _) => {
                runtime.state().turn = SessionTurn::Idle;
                self.turn_closed(id).await;
                self.fleet_note(
                    id,
                    format!(
                        "Could not move the job into its slot: {}",
                        started.err().unwrap_or_default()
                    ),
                )
                .await;
            }
        }
        // The wait ends where the Job is told, not where its process starts.
        self.slot_wait_ended(id, Some("move")).await;
        let _ = self.published_hosted(id).await;
    }

    /// One session's `SendMessage` to another that Fleet hosts, read off the sender's stream. **Not carried
    /// twice**: where the mod's ask settled first that Fleet carries it, it already has (`message_reach`).
    async fn delivered(self: &Arc<Self>, from: &str, to: &str, message: &str) {
        let agreed = self.carrier_settled(from, to, Side::Relay).await;
        let fleet_carries = matches!(agreed.map(|one| one.carrier), Some(Carrier::Fleet(_)));
        if fleet_carries && agreed.is_some_and(|one| !one.first) {
            return;
        }
        self.carried(from, to, message, fleet_carries).await;
    }

    /// One session's `SendMessage` to another that Fleet hosts: the receiving
    /// thread draws it as that session's, the timeline enters it, and a receiver whose process was ended is started with it, unless it is paused
    /// or the Job itself has ended (`message_reach`). **One his other Mac holds and shares is sent there** (`delivered_across`).
    /// `as_turn`: Fleet carries it, so a process that started since it was settled is sent it too.
    pub(super) async fn carried(self: &Arc<Self>, from: &str, to: &str, message: &str, as_turn: bool) {
        let (found, named) = {
            let store = self.store().lock().await;
            let Ok(hostings) = store.hostings() else {
                return;
            };
            let found = hostings.into_iter().find(|hosting| address_of(&hosting.session_id) == to);
            let sender = store.session(from).ok().flatten();
            (found, sender.map(|session| (session.title, session.manifest_id)).unwrap_or_default())
        };
        // A Job that moved to another Mac is written to there, not started here.
        let found = match found {
            Some(hosting) if !self.has_moved_to_mac(&hosting.session_id).await => Some(hosting),
            _ => None,
        };
        let title = named.0.clone().unwrap_or_else(|| address_of(from));
        let Some(hosting) = found else {
            self.delivered_across(from, to, (title, named), message).await;
            return;
        };
        let target = hosting.session_id.clone();
        if target == from {
            return;
        }
        // An ended or paused Job is not written to, for where the mod's hooks are skipped and nothing refused it before it was sent.
        if let Ok(Some(why)) = self.unmessageable(to).await {
            self.told_of_its_failure(from, refused_to(to, why)).await;
            return;
        }
        let voice = SessionVoice::Session { id: from.to_string(), title, mac: None };
        if self.message_written(&target, &hosting, voice, message, as_turn).await {
            self.session_messaged(from, named, &target, message);
        }
    }

    /// Job `from`'s `SendMessage` to `to`, a Job his other Mac holds and shares, sent there through the door every
    /// act on that Mac takes, or kept in its queue while it sleeps. **A private writer's words never leave**, and
    /// it is told as for an address no Job has.
    async fn delivered_across(self: &Arc<Self>, from: &str, to: &str, (title, named): (String, (Option<String>, Option<String>)), message: &str) {
        let record = match self.unreachable_across(from, to).await {
            Ok(record) => record,
            // As for a name no Job of this Mac has: the hook refused it before it was sent.
            Err(Unreachable::Unknown) => return,
            Err(why) => {
                self.told_of_its_failure(from, refused_to(to, why)).await;
                return;
            }
        };
        let Some(mac) = record.mac.clone() else {
            return;
        };
        let sent = ipc::JobMessage { from: ipc::SessionId::carried(from), title, to: record.id.clone(), text: message.to_string() };
        let Some(sent) = self.message_to_other_mac(&ipc::SessionId::carried(from), sent).await else {
            return;
        };
        let answered = self.acted_on_other_mac(mac.clone(), ipc::JobAct::JobMessage(sent.sent())).await;
        match answered {
            Ok(answered) if (200..300).contains(&answered.status) => {
                self.session_messaged(from, named, record.id.as_str(), message);
            }
            Ok(answered) if answered.status == 404 => {
                self.told_of_its_failure(from, refused_to(to, Unreachable::Unknown)).await;
            }
            Ok(answered) => {
                let why = self.refusal_passed_on(&mac, answered.status, &answered.body).error().message.clone();
                self.told_of_its_failure(from, why).await;
            }
            Err(_) => {
                self.told_of_its_failure(from, refused_to(to, Unreachable::Unknown)).await;
            }
        }
    }

    /// `message_from_mac`: Job `from` on Mac `mac` wrote to Job `to` of this Mac, which the share filter let through.
    pub async fn message_from_mac_delivered(self: &Arc<Self>, mac: String, message: ipc::JobMessage) -> Result<(), api::Refusal> {
        let to = message.to.as_str();
        let hosting = {
            let store = self.store().lock().await;
            let hostings = store.hostings().map_err(|why| self.ledger_fault(why))?;
            hostings.into_iter().find(|hosting| hosting.session_id == to)
        };
        let not_found = || {
            api::Refusal::NotFound(ipc::WireError::raised(super::NO_SUCH_SESSION, format!("No Job has the id {to}."), self.run_id()))
        };
        let Some(hosting) = hosting else {
            return Err(not_found());
        };
        let address = address_of(to);
        match self.unmessageable(&address).await? {
            Some(Unreachable::Ended) => {
                let said = refused_to(&address, Unreachable::Ended);
                return Err(api::Refusal::IllegalMove(ipc::WireError::raised(MESSAGE_JOB_ENDED, said, self.run_id())));
            }
            Some(Unreachable::Paused) => {
                let said = refused_to(&address, Unreachable::Paused);
                return Err(api::Refusal::IllegalMove(ipc::WireError::raised(MESSAGE_JOB_PAUSED, said, self.run_id())));
            }
            Some(Unreachable::Unknown) => return Err(not_found()),
            None => {}
        }
        let voice = SessionVoice::Session { id: message.from.as_str().to_string(), title: message.title, mac: Some(mac) };
        // As a turn: the CLI's own delivery reaches no process on another Mac (armada-sozb).
        self.message_written(to, &hosting, voice, &message.text, true).await;
        Ok(())
    }

    /// Another Job's message written into `target`'s thread in `voice`, and `target` woken by it: held on its start
    /// card, kept while paused, or sent to its agent, started for it where it had ended. False where it could not be.
    /// **A live process is left to the CLI's own delivery** unless `as_turn`.
    async fn message_written(self: &Arc<Self>, target: &str, hosting: &store::KeptHosting, voice: SessionVoice, message: &str, as_turn: bool) -> bool {
        let SessionVoice::Session { id: from, title, mac } = &voice else {
            return false;
        };
        let (from, title) = (from.clone(), title.clone());
        let said = match mac {
            None => from_job(&from, &title, message),
            Some(_) => from_other_mac(&from, &title, message),
        };
        // Before the row is written, so a Job held across a restart does not read it back as an old one.
        if self.start_hold_restored(target, hosting).await.is_err() {
            return false;
        }
        // A held Job keeps every word to reach it off the thread, for Start to write and send in order.
        let first = super::start_card::FirstTurn { instead: Some(said.clone()), ..super::start_card::FirstTurn::said(voice.clone(), message) };
        if self.turn_kept_while_held(target, &first).await.unwrap_or(false) {
            let _ = self.published_hosted(target).await;
            return true;
        }
        self.row_put(
            target,
            SessionRow::Message {
                id: self.row_id(target),
                at: self.instant(),
                from: voice,
                text: message.to_string(),
                files: Vec::new(),
                tags: Vec::new(),
                notice: None,
                queued: false,
                edited_at: None,
                aside: None,
                sketches: Vec::new(),
                talk: None,
            },
        )
        .await;
        let runtime = self.hosts().of(target);
        runtime.state().woken_by.push(SessionVoiceNamed { id: from.clone(), title: title.clone() });
        if runtime.state().process.is_some() {
            if as_turn {
                let said = super::cut_off::told(&mut runtime.state(), said);
                if let Ok(line) = ipc::encode(&UserLine::of(said, Vec::new())) {
                    if let Some(process) = &runtime.state().process {
                        process.send(line);
                    }
                }
            }
            return true;
        }
        // A Job on its start card keeps it with the turns that wait, and Begin sends it after them.
        {
            let mut state = runtime.state();
            if state.proposal.start_held {
                state.proposal.held.push_back(super::start_card::job_turn(message, said));
                return true;
            }
        }
        // A paused Job is not woken by it: its row is on the thread, and Resume sends it.
        if self.turn_kept_while_paused(target, &super::start_card::job_turn(message, said.clone())).await.unwrap_or(false) {
            return true;
        }
        if self.ensure_process(target, hosting).await.is_err() {
            return true;
        }
        let said = super::cut_off::told(&mut runtime.state(), said);
        if let Ok(line) = ipc::encode(&UserLine::of(said, Vec::new())) {
            if let Some(process) = &runtime.state().process {
                process.send(line);
            }
        }
        true
    }
}

/// A Job message from another Mac whose holder refused it: that Job has ended. A 409.
const MESSAGE_JOB_ENDED: &str = "fleet.message_job_ended";
/// A Job's message from his other Mac to a Job the person paused here.
const MESSAGE_JOB_PAUSED: &str = "fleet.message_job_paused";

/// What the agent reads of another Job's message.
pub fn from_job(from: &str, title: &str, message: &str) -> String {
    format!("A message from job \"{title}\" (address {}): {message}", address_of(from))
}

/// What the agent reads of a message from a Job on his other Mac. Its address answers it across.
fn from_other_mac(from: &str, title: &str, message: &str) -> String {
    format!("A message from job \"{title}\" on his other Mac (address {}): {message}", address_of(from))
}
