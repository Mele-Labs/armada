//! The sessions Fleet hosts for Bridge. Since 23.49.
//! `docs/concepts/session.md`, *A session Fleet hosts*.
//!
//! A hosted session is a ledger
//! row with `origin` `bridge`, and a live process, a thread and a lease taken
//! on its first write besides. `serving` is every command, `hearing` turns what
//! a process says into rows and turns, `gate` is the lease, `activity` is what
//! its tool calls show it doing, `asking` is the permission door and `rows`
//! writes the thread.

internal! {
pub(crate) mod account;
pub(crate) mod activity;
pub(crate) mod after;
mod agent_starting;
mod branch_patch;
mod commanding;
mod started_places;
mod annotating;
mod build_turns;
mod harness_plan;
pub mod pacing;
mod note_resolving;
mod check_marking;
pub(crate) mod asking;
mod backgrounding;
mod tailing;
mod call_rows;
pub(crate) mod check_calls;
pub(crate) mod compacting;
mod cut_off;
mod unstarted;
pub(crate) mod disputing;
pub(crate) mod bug_reports;
pub(crate) mod job_asks;
pub(crate) mod clash_order;
pub(crate) mod block_documents;
pub(crate) mod plugin_blocks;
pub(crate) mod document_answers;
pub(crate) mod design_library;
pub(crate) mod document_page;
pub(crate) mod documents;
pub(crate) mod dispute_review;
pub(crate) mod dispute_reading;
pub(crate) mod ending;
pub(crate) mod asking_in_window;
pub(crate) mod draft_document;
pub(crate) mod draft_page;
mod artifact_for;
pub(crate) mod artifact_parts;
mod prototyping;
pub(crate) mod prototype_pictures;
mod artifacts;
mod archiving;
mod artifact_reading;
mod project_artifacts;
mod project_file_sets;
mod project_asset_links;
mod project_artifact_capture;
mod answering_items;
pub(crate) mod answers_kept;
pub(crate) mod ask_cards;
mod artifact_editing;
pub(crate) mod page_measure;
pub(crate) mod page_words;
mod margin;
mod margin_agent;
mod quiz;
mod quiz_page;
mod margin_plan;
pub(crate) mod margin_rounds;
mod page_actions;
mod page_votes;
mod page_repo_css;
mod page_sealed;
mod artifact_seen;
mod for_you;
/// What a Job needs first: the place and the why of each open ask.
pub(crate) mod needs_first;
/// His one message box to a first mate, sorted into talks.
mod talks;
pub(crate) mod drafting;
pub(crate) mod lapsed_asks;
pub(crate) mod approval_items;
pub(crate) mod look_asks;
pub(crate) mod merge_waits;
pub(crate) mod showing_file;
pub(crate) mod styling;
pub(crate) mod sketching;
pub(crate) mod following;
mod finishing;
pub(crate) mod job_command;
mod later;
mod preview_acts;
mod fork_point;
mod asides;
mod forking;
mod gate;
mod job_of_its_own;
mod job_piece_keeping;
mod handing;
mod carrying;
pub(crate) mod handoff_answers;
pub(crate) mod replacing;
pub(crate) mod linking;
mod message_reach;
mod peers;
mod hearing;
mod reviving;
mod tools_missing;
mod init_kept;
mod mod_moved;
pub mod keeper;
/// A hosted job's MCP servers, read and acted on through control lines: `get_session_mcp`,
/// `act_on_session_mcp`.
mod mcp_added;
pub(crate) mod mcp_servers;
pub(crate) mod kept;
/// `send_session_note` and `send_session_notes`: pinned notes, with the lines of code each was
/// drawn from.
mod naming;
mod noting;
mod modding;
mod auto_landing;
mod project_moving;
pub(crate) mod queue_guard;
mod pausing;
pub(crate) mod live_waits;
/// A project's first mate pausing and resuming its Jobs.
pub(crate) mod first_mate_pausing;
pub(crate) mod to_other_mac;
mod editing;
pub(crate) mod quick;
mod reach_folders;
pub(crate) mod repository_file;
/// A file in any copy, read and saved for the native file viewer: `read_file`, `save_file`, `start_job_with_edit`.
pub(crate) mod file_copies;
pub(crate) mod token_use;
pub(crate) mod delivering;
pub(crate) mod delivery_setting;
pub(crate) mod start_card;
pub(crate) mod fleet_calls;
pub(crate) mod needs_you;
pub(crate) mod to_review;
pub(crate) mod rule_asks;
pub(crate) mod secret_command_asks;
pub(crate) mod account_sign_in_asks;
pub(crate) mod stopping;
pub(crate) mod planning;
mod places;
mod process;
pub(crate) mod processes;
mod running_stop;
mod sending_now;
mod system;
pub(crate) mod proposing;
pub mod queueing;
mod line_keeping;
/// The person's dispatch, started as a Job, and the ideas kept for later.
mod dispatching;
pub(crate) mod slot_asking;
mod slot_holders;
pub(crate) mod releasing;
mod rows;
}
pub use rows::new_id;
#[cfg(any(test, feature = "test-support"))]
pub use rows::mention_line;
internal! {
pub(crate) mod signed_out;
pub(crate) mod serving;
}
pub use serving::NoticeBatches;
pub use plugin_blocks::PluginAnswers;
internal! {
pub(crate) mod asks;
pub(crate) mod asks_model;
pub(crate) mod dedup;
pub(crate) mod extracting;
pub(crate) mod tell_refusal;
pub(crate) mod page_replies;
pub(crate) mod standing;
pub(crate) mod workflow_pick;
mod standing_tick;
mod thread_cache;
}
pub use start_card::FIRST_MESSAGE_ITEM;
pub use serving::{mode_of, Marked, SideStart, RunEnd, NO_SUCH_SESSION};
internal! {
mod terminal;
pub(crate) mod uploads;
pub(crate) mod waiting;
pub(crate) mod sign_off;
pub(crate) mod picture_keeping;
mod picture_shown;
mod ways_checking;
pub(crate) mod readiness;
pub(crate) mod walking;
pub(crate) mod pre_pr;
pub(crate) mod walk_asks;
pub(crate) mod window_port;
pub(crate) mod run_macs;
pub(crate) mod step_skipping;
pub(crate) mod job_copying;
mod viewing;
}

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ipc::{CallInFlight, SessionTurn};

use crate::asks::{AskHold, Asks};

pub use process::{keepers_dir, Heard, Process, ProcessHost, Processes, Sink, Start};
pub use process::{keepers_made, PRIVATE_ROOT};
pub use terminal::Terminals;
pub use terminal::PromptOpen;

/// How long a session's process may sit with no turn before Fleet ends it, and
/// the next message resumes it. **`settings.session-quiet-timeout`**.
pub const SHIPPED_QUIET_TIMEOUT: Duration = Duration::from_secs(10 * 60);

/// Everything Fleet hosts of sessions: the host that starts a process, what is
/// waiting on a person, and each session's runtime state.
pub struct Hosts {
    processes: Arc<dyn Processes>,
    quiet: Duration,
    /// What a test plants in place of `timeouts.turnStuckMinutes`, so it need not outlive a minute.
    #[cfg(any(test, feature = "test-support"))]
    stuck_after: Mutex<Option<Duration>>,
    /// The Sessions last published as stuck, so a Session that goes quiet, or is heard from again, is
    /// published when it does and not only when something else moves. Memory only.
    stuck: Mutex<std::collections::HashSet<String>>,
    /// The watch of every Job's scratch folder, started when the first prototype is shown. See [`prototyping`].
    scene_watch: Mutex<Option<adapters::FolderWatch>>,
    /// The Jobs whose stop is owed a word.
    stops_owed: stopping::Owed,
    /// The Jobs stopped with their agent alive, which a repair is due for.
    stops_silent: stopping::Silent,
    /// The reads of his questions that came back unclear or failed, each tried again on the next passes. Memory only.
    question_tries: crate::story::questions::Tries,
    asks: Asks,
    runtime: Mutex<HashMap<String, Arc<Runtime>>>,
    minted: AtomicU64,
    sweeping: AtomicBool,
    /// The commands the last process to start said it had, for a session whose
    /// own has not started. Since 23.51.
    commands: Mutex<Vec<String>>,
    /// What Fleet holds for sessions run in a terminal. Since 23.53.
    terminals: Terminals,
    /// The newest reading of the account's plan windows, from whichever session reported last.
    /// Each fresh one is kept in the store too, and a restarted Fleet takes the kept one back with
    /// its spent windows dropped, until a session reports a newer.
    plan: Mutex<ipc::PlanUsage>,
    /// Sessions refused a slot because the pool was full, and waiting for one.
    slot_queue: Arc<queueing::SlotQueue>,
    /// The most often a session's row goes out for what it is doing, in milliseconds.
    activity_every: AtomicU64,
    /// The most often a Session's account is written by the model, in milliseconds.
    account_every: AtomicU64,
    /// Waiting items, by session and item, whose answer or removal is being delivered now.
    settling: Arc<Mutex<std::collections::HashSet<(String, String)>>>,
    /// His replies to each page already read for whether they approve it. Memory only.
    page_reads: page_replies::Reads,
    /// The quick bar's answers to each Job's last message, and the lines he sends often.
    pub quick: quick::Kept,
    /// The Jobs' threads a client read, folded, so a change to one is told as `job_thread.tail`.
    pub threads: Arc<crate::thread_keeping::Held>,
    /// The Jobs a client has on screen now, which the row mark reads as viewed now. Memory only.
    pub on_screen: viewing::OnScreen,
    /// What calls the person, which of it he has opened and what was told. Memory only.
    pub calls: crate::standing_calls::Kept,
}

/// One waiting item claimed while its answer or removal is delivered, let go when dropped. **Why
/// it exists**: the item comes off the list only after the send, so a second press inside that
/// send found it still open, and the agent was told the same answer once per press.
pub struct Settling {
    held: Arc<Mutex<std::collections::HashSet<(String, String)>>>,
    key: (String, String),
}

impl Drop for Settling {
    fn drop(&mut self) {
        self.held.lock().expect("held across no panic").remove(&self.key);
    }
}

/// Each window with the band its percent reads as: Fleet's reading, whatever a report named.
pub fn banded(windows: Vec<ipc::PlanWindow>) -> Vec<ipc::PlanWindow> {
    windows.into_iter().map(|window| ipc::PlanWindow { band: ipc::RingBand::of(window.percent_used), ..window }).collect()
}

impl Hosts {
    pub fn hosted_by(processes: Arc<dyn Processes>, quiet: Duration, hold: AskHold, started: &core_model::Timestamp) -> Hosts {
        Hosts {
            processes,
            quiet,
            #[cfg(any(test, feature = "test-support"))]
            stuck_after: Mutex::new(None),
            stuck: Mutex::new(std::collections::HashSet::new()),
            scene_watch: Mutex::new(None),
            stops_owed: stopping::Owed::default(),
            stops_silent: stopping::Silent::default(),
            question_tries: Default::default(),
            asks: Asks::holding_for(hold, started),
            runtime: Mutex::new(HashMap::new()),
            minted: AtomicU64::new(0),
            sweeping: AtomicBool::new(false),
            commands: Mutex::new(Vec::new()),
            terminals: Terminals::default(),
            plan: Mutex::new(ipc::PlanUsage::default()),
            slot_queue: Arc::default(),
            activity_every: AtomicU64::new(activity::PUBLISH_EVERY.as_millis() as u64),
            account_every: AtomicU64::new(account::WRITE_EVERY.as_millis() as u64),
            settling: Arc::default(),
            page_reads: page_replies::Reads::default(),
            quick: quick::Kept::default(),
            threads: Arc::default(),
            on_screen: viewing::OnScreen::default(),
            calls: crate::standing_calls::Kept::default(),
        }
    }

    pub fn page_reads(&self) -> &page_replies::Reads {
        &self.page_reads
    }

    /// Claim a waiting item for one answer or removal. `None` where another is being delivered.
    pub fn settling(&self, session: &str, item: &str) -> Option<Settling> {
        let key = (session.to_string(), item.to_string());
        let fresh = self.settling.lock().expect("held across no panic").insert(key.clone());
        fresh.then(|| Settling { held: Arc::clone(&self.settling), key })
    }

    pub fn activity_every(&self) -> Duration {
        Duration::from_millis(self.activity_every.load(Ordering::Relaxed))
    }

    pub fn account_every(&self) -> Duration {
        Duration::from_millis(self.account_every.load(Ordering::Relaxed))
    }

    /// A shorter wait between model calls than the shipped one, so a test does not sit through it.
    #[cfg(any(test, feature = "test-support"))]
    pub fn write_account_every(&self, every: Duration) {
        self.account_every.store(every.as_millis() as u64, Ordering::Relaxed);
    }

    /// A shorter wait than the shipped one, so a test does not sit through it.
    #[cfg(any(test, feature = "test-support"))]
    pub fn publish_activity_every(&self, every: Duration) {
        self.activity_every.store(every.as_millis() as u64, Ordering::Relaxed);
    }

    /// Where a test plants the bound a running turn is stuck past, so it need not outlive ten minutes.
    #[cfg(any(test, feature = "test-support"))]
    pub fn plant_stuck_after(&self, stuck_after: Duration) {
        *self.stuck_after.lock().expect("held across no panic") = Some(stuck_after);
    }

    /// The bound a test planted, if one did. Without it `Fleet::stuck_after` reads the setting.
    #[cfg(any(test, feature = "test-support"))]
    pub fn planted_stuck_after(&self) -> Option<Duration> {
        *self.stuck_after.lock().expect("held across no panic")
    }

    /// Every Session with a turn running and how long nothing has been heard from it. A turn held on
    /// a question or a permission is left out: it waits on the person, which is not stuck.
    pub fn turns_quiet(&self) -> Vec<(String, Duration)> {
        let hosted: Vec<(String, Arc<Runtime>)> = self
            .runtime
            .lock()
            .expect("held across no panic")
            .iter()
            .map(|(id, runtime)| (id.clone(), Arc::clone(runtime)))
            .collect();
        let mut quiet: Vec<(String, Duration)> = hosted
            .into_iter()
            .filter_map(|(id, runtime)| {
                let state = runtime.state();
                (matches!(state.turn, SessionTurn::Working { .. }) && state.asked.is_none())
                    .then(|| (id, state.last_active.elapsed()))
            })
            .collect();
        let asking: Vec<String> = self
            .terminals
            .running_quiet()
            .into_iter()
            .map(|(id, _)| id)
            .filter(|id| self.of(id).state().asked.is_some() || self.terminals.prompt_of(id).is_some())
            .collect();
        quiet.extend(self.terminals.running_quiet().into_iter().filter(|(id, _)| !asking.contains(id)));
        quiet
    }

    /// The Sessions whose stuck standing moved since the last look, given the ones stuck now: those
    /// that went quiet past the bound and those that were heard from again.
    pub fn stuck_moved(&self, now: std::collections::HashSet<String>) -> Vec<String> {
        let mut was = self.stuck.lock().expect("held across no panic");
        let moved = was.symmetric_difference(&now).cloned().collect();
        *was = now;
        moved
    }

    pub fn stops_owed(&self) -> &stopping::Owed {
        &self.stops_owed
    }

    pub fn stops_silent(&self) -> &stopping::Silent {
        &self.stops_silent
    }

    pub fn question_tries(&self) -> &crate::story::questions::Tries {
        &self.question_tries
    }

    pub fn slot_queue(&self) -> &Arc<queueing::SlotQueue> {
        &self.slot_queue
    }

    /// A slot was given back, or the pool grew: the sessions waiting for one are served.
    pub fn slot_freed(&self) {
        self.slot_queue.freed();
    }

    /// The reading held.
    pub fn plan_usage(&self) -> ipc::PlanUsage {
        self.plan.lock().expect("the reading is not held across a panic").clone()
    }

    /// Take the reading the store kept as the one held, where none is. What is held after, which is a
    /// fresher one where a session reported first.
    /// The other harnesses' kept rows fill only those signed in now that nothing has read yet.
    pub fn plan_restored(&self, kept: ipc::PlanUsage) -> ipc::PlanUsage {
        let mut held = self.plan.lock().expect("the reading is not held across a panic");
        if held.windows.is_empty() && !kept.windows.is_empty() {
            held.windows = banded(kept.windows);
            held.read_at = kept.read_at;
        }
        harness_plan::restored(&mut held.harnesses, kept.harnesses);
        held.clone()
    }

    /// Keep a session's reading as the newest. `Some` of the reading now where it differs from the
    /// one held. An empty report is a session off a subscription: the reading where none was taken,
    /// so Bridge stops waiting for one, and nothing where windows are held.
    pub fn plan_read(&self, windows: Vec<ipc::PlanWindow>, at: &str) -> Option<ipc::PlanUsage> {
        let windows = banded(windows);
        let mut held = self.plan.lock().expect("the reading is not held across a panic");
        if windows.is_empty() && (!held.windows.is_empty() || held.read_at.is_some()) {
            return None;
        }
        if !windows.is_empty() && held.windows == windows {
            return None;
        }
        held.windows = windows;
        held.read_at = Some(ipc::Instant::carried(at));
        Some(held.clone())
    }

    pub fn terminals(&self) -> &Terminals {
        &self.terminals
    }

    /// Remember what a process said it has.
    pub fn heard_commands(&self, names: Vec<String>) {
        *self
            .commands
            .lock()
            .expect("the commands are not held across a panic") = names;
    }

    /// The commands the last process said it had.
    pub fn commands(&self) -> Vec<String> {
        self.commands
            .lock()
            .expect("the commands are not held across a panic")
            .clone()
    }

    pub fn quiet(&self) -> Duration {
        self.quiet
    }

    pub fn asks(&self) -> &Asks {
        &self.asks
    }

    pub fn processes(&self) -> &Arc<dyn Processes> {
        &self.processes
    }

    /// The runtime state of one session, made on first ask.
    pub fn of(&self, session: &str) -> Arc<Runtime> {
        let mut held = self
            .runtime
            .lock()
            .expect("the runtime table is not held across a panic");
        Arc::clone(held.entry(session.to_string()).or_insert_with(|| {
            Arc::new(Runtime {
                lease: tokio::sync::Mutex::new(()),
                delivery: tokio::sync::Mutex::new(()),
                starting: tokio::sync::Mutex::new(()),
                messaging: tokio::sync::Mutex::new(()),
                writing_retro: AtomicBool::new(false),
                state: Mutex::new(State::new()),
            })
        }))
    }

    /// The thread row of the one shell call of `session` running `armada check` now. None where the
    /// session is not hosted here, or none or several are running.
    pub fn check_call_row(&self, session: &str) -> Option<String> {
        let runtime = self
            .runtime
            .lock()
            .expect("the runtime table is not held across a panic")
            .get(session)
            .map(Arc::clone)?;
        let row = runtime.state().check_calls.running_row();
        row
    }

    /// Every session with a runtime, by id.
    pub fn all(&self) -> Vec<(String, Arc<Runtime>)> {
        self.runtime
            .lock()
            .expect("the runtime table is not held across a panic")
            .iter()
            .map(|(id, runtime)| (id.clone(), Arc::clone(runtime)))
            .collect()
    }

    /// A row id no other row of the session has had.
    pub fn next_row(&self, session: &str, at: &str) -> String {
        let n = self.minted.fetch_add(1, Ordering::SeqCst);
        format!("{}-{at}-{n}", &session[..session.len().min(8)])
    }

    pub fn start_sweeping(&self) -> bool {
        !self.sweeping.swap(true, Ordering::SeqCst)
    }
}

/// What another session addresses this one by: `fleet_context`'s, so a subsystem crate names a
/// Session the same way.
pub use fleet_context::address_of;

/// The lease a session is waiting to be moved into.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Move {
    pub slot: u32,
    pub branch: String,
    pub directory: String,
    /// No turn is standing down for it: it waits on agents still working, so what the Job says
    /// meanwhile is said to the person.
    pub held: bool,
}

/// One session's state that lives only as long as Fleet.
pub struct Runtime {
    /// Held while a lease is taken, so two writes in one turn lease one slot.
    pub lease: tokio::sync::Mutex<()>,
    /// Held while a turn is delivered, so turns sent one after another reach the process in order.
    pub delivery: tokio::sync::Mutex<()>,
    /// Held while the process is found or started, so two senders at once start one process.
    pub starting: tokio::sync::Mutex<()>,
    /// Held while who carries one of this Job's `SendMessage`s is settled, so the mod's ask and
    /// Fleet's reading of the call agree on one. `message_reach`.
    pub messaging: tokio::sync::Mutex<()>,
    /// Whether this session's retro is being written, so a second press waits.
    pub writing_retro: AtomicBool,
    state: Mutex<State>,
}

/// Why a Job's process would not start, and what it was to be told.
pub struct StartFailed {
    pub cause: String,
    /// The last lines the agent wrote to its log.
    pub log: Vec<String>,
    pub held: Vec<proposing::Held>,
}

pub struct State {
    pub process: Option<Arc<dyn Process>>,
    pub turn: SessionTurn,
    /// Messages Fleet wrote whose turn has not started.
    pub queued: u32,
    /// The slot the session was leased, waiting for its turn to end and its agents to finish so
    /// the process can be resumed there.
    pub moving: Option<Move>,
    /// The slot a moved Job was told it is now in, until its process's opening line says where it
    /// really runs (armada-pjn2). In memory, taken on that line.
    pub arriving: Option<String>,
    /// The directory the session worked in before its lease moved it, so the turn's end reads the
    /// pages it changed there too (armada-yof). In memory, taken when a turn ends.
    pub left: Option<String>,
    /// The Mac the person moved the Job to, while its turn finishes and it is handed over. In memory: a
    /// Fleet that stops mid-wait leaves the Job where it is. `to_other_mac`.
    pub to_mac: Option<String>,
    /// The hand-over to `to_mac` has begun, so it is not begun twice.
    pub carrying_to_mac: bool,
    /// Sessions that wrote to this one and whose message has not yet started a
    /// turn.
    pub woken_by: Vec<ipc::SessionVoiceNamed>,
    /// Fleet's own notices whose turn has not started. A turn one of them begins leaves the agent's
    /// `all_done` standing.
    pub fleet_told: u32,
    /// News Fleet wrote to the thread while the Job was idle, held so it starts no turn: it is read at the head of the
    /// Job's next turn. In memory, as a batch's is: it informs, so a Fleet that restarts loses only what the Job can do without.
    pub news_held: Vec<String>,
    pub asked: Option<CallInFlight>,
    /// What he picked so far on a card of several questions, under the call it answers: each question is its own
    /// item, and the call is answered once every one is. In memory, as `asked` is.
    pub ask_picks: Option<(String, Vec<ipc::QuestionAnswer>)>,
    /// The door the answer to `asked` came through, set by the request that
    /// answers and taken by the ask that was waiting, which is another task.
    pub answered_via: Option<ipc::Via>,
    /// Folders past its slots the owner allowed for this session alone. In memory, never written,
    /// and cleared when the session is closed.
    pub allowed_folders: Vec<String>,
    /// Kinds of call the owner allowed for this session alone, held and cleared as
    /// `allowed_folders` are.
    pub allowed_kinds: Vec<crate::auto_gate::KindAllowed>,
    /// The owner trusted this session: every call past its slots he would be asked about runs, held
    /// and cleared as `allowed_folders` are. His block list and the guard's refusals still apply.
    pub trusted: bool,
    pub last_active: Instant,
    /// A restart onto what the Job names is owed: end the process once its turn is over and nothing
    /// it left running works.
    pub restart_after_turn: bool,
    /// Where the process runs, so a lease is told from the main checkout.
    pub directory: String,
    /// Which process of the session is the live one, so the late word of one
    /// that was let go is not read as the new one's.
    pub generation: u64,
    /// What this session's own process said it has. Empty until it starts.
    pub commands: Vec<String>,
    /// The model the process's `init` line said the CLI resolved. Absent until it
    /// starts, and again once the process is let go. Since 23.85.
    pub resolved_model: Option<String>,
    /// The lines written whose turn has not started, kept so a process that
    /// is gone before it took them is replaced and they are sent again.
    pub unstarted: unstarted::Unstarted,
    /// Those lines have been sent to a replacement once already.
    pub retried: bool,
    /// The process would not start, tried twice, with the turns that waited on it. Start again,
    /// or a message from him, sends them.
    pub start_failed: Option<StartFailed>,
    /// The subagents the last restart cut off, told to the agent with its next turn.
    pub cut_off: Vec<String>,
    /// The keeper said busy on reattach and nothing has been heard since, so
    /// a long silence is a turn end that was missed.
    pub reattached_busy: bool,
    /// When the turn running now began, by Fleet's clock, for the timeline's account of how long it
    /// took. Set when the process says a turn started and taken when one ends.
    pub turn_began: Option<String>,
    /// When the last turn ended, or this was made where none has, by the wall clock files are stamped with:
    /// a turn's end claims a page no Job kept only where it changed since (armada-0lbi). In memory.
    pub pages_since: std::time::SystemTime,
    /// The `turn_began` of the turn Send now wrote an interrupt to, so a second press before it ends
    /// does not cut off the turn his message starts. In memory.
    pub interrupted: Option<String>,
    /// The last thing the agent said to the person in the turn running now, so the turn's end can say
    /// how it ended. Cleared when a turn starts. In memory.
    pub said: Option<String>,
    /// The turn running now put a question card to the person: the card is its ask, so what it says
    /// before the card or after his answer raises no ask of its own. Cleared when a turn starts.
    pub carded: bool,
    /// The calls of the stream that wrote a page of the Job's document, by call id, to be kept once the
    /// tool has answered and the file is on disk. In memory.
    pub pages: HashMap<String, String>,
    /// The Job was started on your words: its door is the placed one, which narrows its calls.
    pub on_your_words: bool,
    /// The Operator's own session, set when its process is placed.
    pub operator: bool,
    /// Its process reads words written mid-turn only as its next turn, so his rows stay queued until the
    /// turn ends. Set when its process is placed.
    pub words_wait_for_turn_end: bool,
    /// What its tool calls show it doing. In memory.
    pub activity: activity::Activity,
    /// Whether the proposer is reading the request it was dispatched with, and the turns that
    /// wait for the answer. In memory.
    pub proposal: proposing::ProposalState,
    /// The type each subagent call of the stream asked for, to name who made an edit. In memory.
    pub spawns: crate::file_touching::Spawns,
    /// The agent's own subagent calls, whose rows carry their subagent, and the person's rows held behind one. In memory.
    pub call_rows: call_rows::CallRows,
    /// The shell and watch calls of the stream, to pair with the task each starts. In memory.
    pub background: backgrounding::Calls,
    /// The output files of the session's background commands, to tail while they run. In memory.
    pub tailing: tailing::Tailing,
    /// The agent's own shell calls running `armada check`, while they run. In memory.
    pub check_calls: check_calls::CheckCalls,
    /// The commands the session ran and what came back, for `crate::run_memory`. In memory.
    pub runs: crate::run_memory::RunLog,
    /// Who waits on each control line written to the process, by its request id. In memory.
    pub controls: HashMap<String, mcp_servers::Waiter>,
    /// The servers Fleet loaded into the live process after it started. In memory.
    pub mcp_added: mcp_added::Added,
    /// The harness said its sign-in ran out and the Job stopped, until the account works again. In
    /// memory: `signed_out`.
    pub signed_out: bool,
    /// What the live process's `init` said the agent lacks of Armada's own. Replaced at each `init`, and
    /// kept past the process, so the last one to come up is what the record says. In memory.
    pub tools_missing: Option<ipc::ToolsMissing>,
    /// The generation of the process Fleet restarted because its `init` lacked a piece it can mend. A
    /// process with this generation that lacks it again is not restarted. In memory.
    pub healed_into: Option<u64>,
    /// The version of the mod's copy Fleet last restarted this process onto, because the mod it had
    /// reported was older. A replacement that still reports an older one is not restarted for the same
    /// copy again. In memory.
    pub moved_onto: Option<String>,
    /// This Job's `SendMessage`s whose carrier one side settled and the other has not yet followed.
    /// In memory. `message_reach`.
    pub messages_settled: Vec<message_reach::Settled>,
    /// A project's first mate's talk in force (`join_talk`): an item id of its waiting list, or empty for the plain
    /// conversation. Stamped on each reply it writes after. In memory: a restart starts with none.
    pub talk: Option<String>,
}

impl State {
    /// Write one line to the process as a turn of its own.
    pub fn send_turn(&mut self, line: String) {
        self.queued += 1;
        self.reattached_busy = false;
        self.unstarted.push(line.clone());
        if let Some(process) = &self.process {
            process.send(line);
        }
    }

    /// A live process with no turn running, none on its way and no question waiting: the only time
    /// Fleet restarts one for a reason of its own.
    pub fn between_turns(&self) -> bool {
        self.process.is_some()
            && matches!(self.turn, SessionTurn::Idle)
            && self.queued == 0
            && self.unstarted.is_empty()
            && self.asked.is_none()
            && self.moving.is_none()
            && self.to_mac.is_none()
            && !self.reattached_busy
            && !self.proposal.holds_back()
    }

    /// The Mac to hand the Job to now, where a move to one waits on nothing but the agents still
    /// working, marked begun so it is taken once.
    pub fn mac_move_taken(&mut self) -> Option<String> {
        let due = self.to_mac.is_some()
            && !self.carrying_to_mac
            && self.moving.is_none()
            && matches!(self.turn, SessionTurn::Idle)
            && self.queued == 0
            && self.unstarted.is_empty()
            && self.asked.is_none();
        self.carrying_to_mac |= due;
        due.then(|| self.to_mac.clone()).flatten()
    }

    /// Whether a move waits on nothing but the agents still working.
    pub fn move_due(&self) -> bool {
        self.moving.is_some()
            && matches!(self.turn, SessionTurn::Idle)
            && self.queued == 0
            && self.unstarted.is_empty()
            && self.asked.is_none()
    }

    fn new() -> State {
        State {
            process: None,
            turn: SessionTurn::Idle,
            queued: 0,
            moving: None,
            arriving: None,
            to_mac: None,
            carrying_to_mac: false,
            woken_by: Vec::new(),
            fleet_told: 0,
            news_held: Vec::new(),
            asked: None,
            ask_picks: None,
            answered_via: None,
            allowed_folders: Vec::new(),
            allowed_kinds: Vec::new(),
            trusted: false,
            last_active: Instant::now(),
            restart_after_turn: false,
            directory: String::new(),
            generation: 0,
            commands: Vec::new(),
            resolved_model: None,
            unstarted: unstarted::Unstarted::default(),
            retried: false,
            start_failed: None,
            cut_off: Vec::new(),
            reattached_busy: false,
            turn_began: None,
            pages_since: std::time::SystemTime::now(),
            left: None,
            interrupted: None,
            said: None,
            carded: false,
            pages: HashMap::new(),
            on_your_words: false,
            operator: false,
            words_wait_for_turn_end: false,
            activity: activity::Activity::default(),
            proposal: proposing::ProposalState::default(),
            spawns: crate::file_touching::Spawns::default(),
            call_rows: call_rows::CallRows::default(),
            background: backgrounding::Calls::default(),
            tailing: tailing::Tailing::default(),
            check_calls: check_calls::CheckCalls::default(),
            runs: crate::run_memory::RunLog::default(),
            controls: HashMap::new(),
            mcp_added: mcp_added::Added::default(),
            signed_out: false,
            tools_missing: None,
            healed_into: None,
            moved_onto: None,
            messages_settled: Vec::new(),
            talk: None,
        }
    }
}

impl Runtime {
    pub fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state
            .lock()
            .expect("a session's state is not held across a panic")
    }
}
