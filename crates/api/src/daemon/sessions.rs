//! The session ledger: what a harness reports, and who holds what. Since 23.43.
//! `docs/concepts/session.md`.
//!
//! **Its own surface**, for [`Authoring`](super::Authoring)'s reason: it is whole
//! on its own, and a handler that takes only this cannot reach for a Job. The
//! intake and its two reads share one trait because they share one store of
//! rows.

use std::future::Future;
use std::sync::Arc;

use ipc::{
    ManifestId, Owners, RenameSession, SessionList, SessionRecord, SessionReport, SessionState,
};

use crate::daemon::Refusal;

/// What `get_shown_file` reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShownFile {
    Text(ipc::ShownText),
    Picture { media_type: String, bytes: Vec<u8> },
    /// A video is never read here: its type and its size in bytes, for the Gateway to stream from the disk.
    Video { media_type: String, bytes: u64 },
    /// Over what the phone is sent of its kind: answered 413 with its size.
    TooLarge { bytes: u64 },
}

#[api_twin::twin]
pub trait Sessions: Send + Sync + 'static {
    /// `report_session` — record one fact about a session, creating its row if
    /// this is the first Fleet has heard of it. Answers with the row as it
    /// stands. [`Refusal::Unacceptable`] for a fact that names nothing: a blank
    /// session id or an attachment with no kind or target.
    fn report_session(
        &self,
        report: SessionReport,
    ) -> impl Future<Output = Result<SessionRecord, Refusal>> + Send;

    /// `rename_session` — a person's name for a session, hosted or terminal.
    /// It stands until the next one. [`Refusal::Unacceptable`] for a blank
    /// title or a session Fleet does not know.
    fn rename_session(
        &self,
        rename: RenameSession,
    ) -> impl Future<Output = Result<SessionRecord, Refusal>> + Send;

    /// `name_session` — Armada names a hosted session from its first message, as the
    /// proposer names one at the start. Not kept as the person's rename.
    /// [`Refusal::Unacceptable`] for a session Fleet does not know, one that is not hosted,
    /// one with no message, or a proposer that is missing or failed.
    fn name_session(
        &self,
        name: ipc::NameSession,
    ) -> impl Future<Output = Result<SessionRecord, Refusal>> + Send;

    /// `start_session_run` — run a shell block from a Session's thread, in a terminal of its own.
    /// Answers at once with the run underway. [`Refusal::Unacceptable`] for a blank command, a
    /// Session Fleet has no row for, or one that has ended. **Takes the `Arc`** because the Session
    /// is told how the run ended, long after this call has answered.
    fn start_session_run(
        self: std::sync::Arc<Self>,
        start: ipc::StartSessionRun,
    ) -> impl Future<Output = Result<ipc::SessionRunUnderway, Refusal>> + Send;

    /// `run_session_shell` — run a shell action in the worktree slot a Session holds and answer
    /// when it has ended. [`Refusal::Unacceptable`] for a blank command, a Session Fleet has no row
    /// for, one that has ended, or one that holds no slot. **Takes the `Arc`** for
    /// `start_session_run`'s reason: the Session is told how it ended.
    fn run_session_shell(
        self: std::sync::Arc<Self>,
        run: ipc::RunSessionShell,
    ) -> impl Future<Output = Result<ipc::SessionShellRan, Refusal>> + Send;

    /// `stop_session_run` — end a run's process group. [`Refusal::Unacceptable`] for a run that
    /// is not in flight.
    fn stop_session_run(
        &self,
        stop: ipc::StopSessionRun,
    ) -> impl Future<Output = Result<ipc::SessionRunUnderway, Refusal>> + Send;

    /// `write_session_run` — keys typed into a run's terminal. [`Refusal::Unacceptable`] for a run
    /// that has ended or Fleet does not hold, as a stop is.
    fn write_session_run(
        &self,
        write: ipc::WriteSessionRun,
    ) -> impl Future<Output = Result<ipc::SessionRunUnderway, Refusal>> + Send;

    /// `resize_session_run` — the run's terminal changed size. [`Refusal::Unacceptable`] as
    /// `write_session_run`'s, and for a size of no columns or no rows.
    fn resize_session_run(
        &self,
        resize: ipc::ResizeSessionRun,
    ) -> impl Future<Output = Result<ipc::SessionRunUnderway, Refusal>> + Send;

    /// `observe_session_run` — a run's output on a socket of its own. [`Refusal::Unacceptable`]
    /// for a run Fleet does not hold.
    fn observe_session_run(
        &self,
        run_id: String,
    ) -> impl Future<Output = Result<crate::ObservedSessionRun, Refusal>> + Send;

    /// `open_terminal` — one of the Job's terminals, opened where it is not open: shells shared by
    /// the person and its agent. [`Refusal::Unacceptable`] as `start_session_run`'s, and for a
    /// `terminal` the Job never had and for `new` with `terminal`. **Takes the `Arc`** because the
    /// shell's end is seen long after this call has answered.
    fn open_terminal(
        self: std::sync::Arc<Self>,
        open: ipc::OpenTerminal,
    ) -> impl Future<Output = Result<ipc::SessionRunUnderway, Refusal>> + Send;

    /// `start_side_job` — a Side Job: a hosted Job started with no workflow, no hold and no
    /// proposer, in a served repository or any folder, with its terminal `t1` opened. No agent runs
    /// until the person's first message. [`Refusal::Unacceptable`] for both or neither of
    /// `manifest_id` and `dir`, a `dir` that is not an absolute directory, a size with no cells, and
    /// as `start_session`'s. **Takes the `Arc`** as `open_terminal` does.
    fn start_side_job(
        self: std::sync::Arc<Self>,
        start: ipc::StartSideJob,
    ) -> impl Future<Output = Result<ipc::SideJobStarted, Refusal>> + Send;

    /// `start_terminal_run` — a command run in a directory with no Session behind it. Nobody is
    /// told how it ended. [`Refusal::Unacceptable`] for a blank command, a directory that does not
    /// exist, or a size with no cells.
    fn start_terminal_run(
        self: std::sync::Arc<Self>,
        start: ipc::StartTerminalRun,
    ) -> impl Future<Output = Result<ipc::SessionRunUnderway, Refusal>> + Send;

    /// `type_in_terminal` — the agent types into one of its Job's terminals, opening one where it
    /// asks for `new` or has none, and is answered what it printed once it went quiet. `caller`
    /// places a hosted Job as `show_window`'s does. [`Refusal::Unacceptable`] for a call that
    /// places no Job, for a `terminal` that is not open, and as `open_terminal`'s.
    fn type_in_terminal(
        self: std::sync::Arc<Self>,
        caller: Option<crate::Caller>,
        typed: ipc::TypeInTerminal,
    ) -> impl Future<Output = Result<ipc::TerminalTyped, Refusal>> + Send;

    /// `read_terminal` — the last `lines` of one of the Job's terminals as its screen drew them,
    /// once `until` was printed or its wait ran out. `caller` places the Job as `type_in_terminal`'s
    /// does. [`Refusal::Unacceptable`] for a call that places no Job, a Job with no terminal open or
    /// a `terminal` that is not open, or an `until` that is no regular expression.
    fn read_terminal(
        &self,
        caller: Option<crate::Caller>,
        asked: ipc::ReadTerminal,
    ) -> impl Future<Output = Result<ipc::TerminalScreen, Refusal>> + Send;

    /// `list_terminals` — the Job's open terminals, the first opened first. `caller` places the Job
    /// as `type_in_terminal`'s does. [`Refusal::Unacceptable`] for a call that places no Job.
    fn list_terminals(
        &self,
        caller: Option<crate::Caller>,
        asked: ipc::ListTerminals,
    ) -> impl Future<Output = Result<ipc::JobTerminals, Refusal>> + Send;

    /// `check_before_pr` — runs the Checks the repository declares `runs_at: pre_pr` that the
    /// Job's changes reach, and answers what they came to. `caller` places a hosted Job as
    /// `show_window`'s does. [`Refusal::Unacceptable`] for a call that places no Job.
    fn check_before_pr(
        &self,
        caller: Option<crate::Caller>,
        asked: ipc::CheckBeforePr,
    ) -> impl Future<Output = Result<ipc::PrePrChecked, Refusal>> + Send;

    /// `show_terminal` — publishes `terminal.shown` so Bridge brings the terminal's tab to the
    /// front, and answers the terminal. An unnamed one is `read_terminal`'s default. `caller`
    /// places the Job as `type_in_terminal`'s does. [`Refusal::Unacceptable`] for a call that
    /// places no Job, a Job with no terminal open, or a `terminal` that is not open.
    fn show_terminal(
        &self,
        caller: Option<crate::Caller>,
        asked: ipc::ShowTerminal,
    ) -> impl Future<Output = Result<ipc::ListedTerminal, Refusal>> + Send;

    /// `rename_terminal` — the person names a terminal; a blank name restores `Terminal N`.
    /// [`Refusal::Unacceptable`] for a terminal the Job has not open.
    fn rename_terminal(
        &self,
        rename: ipc::RenameTerminal,
    ) -> impl Future<Output = Result<ipc::ListedTerminal, Refusal>> + Send;

    /// `browser_open` and the six other Job browser acts — `act` held for Bridge and answered with
    /// what Bridge did. `caller` places the Job as `type_in_terminal`'s does. A screenshot's `path`
    /// is the daemon's to set. [`Refusal::IllegalMove`] while Bridge is not open, the owner drives,
    /// or Bridge did not answer in time; [`Refusal::Unacceptable`] for a call that places no Job,
    /// an act that cannot work as asked, and what Bridge could not do.
    fn drive_browser(
        &self,
        caller: Option<crate::Caller>,
        session_id: Option<ipc::SessionId>,
        act: ipc::BrowserAct,
    ) -> impl Future<Output = Result<ipc::BrowserAnswer, Refusal>> + Send;

    /// `answer_browser_request` — Bridge's answer to one `browser.request`, which answers the call
    /// held under its id. [`Refusal::NotFound`] for an id never minted, [`Refusal::IllegalMove`] for
    /// one withdrawn or answered already, [`Refusal::Unacceptable`] for an answer that does not fit
    /// the act, which leaves the call held.
    fn answer_browser_request(
        &self,
        answer: ipc::AnswerBrowserRequest,
    ) -> impl Future<Output = Result<ipc::BrowserRequestAnswered, Refusal>> + Send;

    /// `sign_in` — sign a Requests environment's test account in, in its own browser profile, which
    /// the Job's browser acts run in after. Fleet reads and types its secrets; the agent never reads
    /// one. [`Refusal::NotFound`] for an environment or account the project does not hold,
    /// [`Refusal::Unacceptable`] for a production environment.
    fn sign_in_account(
        &self,
        caller: Option<crate::Caller>,
        asked: ipc::AccountSignIn,
    ) -> impl Future<Output = Result<ipc::AccountSignInAnswer, Refusal>> + Send;

    /// `take_browser_secret` — Bridge takes the value a ticket holds, once. [`Refusal::NotFound`]
    /// for a ticket unknown, taken or stale.
    fn take_browser_secret(
        &self,
        asked: ipc::TakeBrowserSecret,
    ) -> impl Future<Output = Result<ipc::BrowserSecret, Refusal>> + Send;

    /// `get_sign_ins` — the Job's test-account sign-ins, oldest first, for Review.
    fn get_sign_ins(
        &self,
        caller: Option<crate::Caller>,
        asked: ipc::GetAccountSignIns,
    ) -> impl Future<Output = Result<ipc::AccountSignIns, Refusal>> + Send;

    /// `raise_browser_ask` — Bridge says a page asks the owner something. Fleet holds it in memory and
    /// lists it in the Job's Needs you; the agent is told nothing. The same `ask_id` replaces it.
    fn raise_browser_ask(
        &self,
        ask: ipc::RaiseBrowserAsk,
    ) -> impl Future<Output = Result<ipc::BrowserAskNoted, Refusal>> + Send;

    /// `end_browser_ask` — the ask was settled in the tab, or the tab closed. Answers where none is
    /// held, since either side may end first.
    fn end_browser_ask(
        &self,
        ask: ipc::EndBrowserAsk,
    ) -> impl Future<Output = Result<ipc::BrowserAskNoted, Refusal>> + Send;

    /// `show_window` — a session shows the person a page. `caller` is the connection the call
    /// arrived on, where it came through the agent's door: it places a hosted session. Answers with
    /// the row. [`Refusal::Unacceptable`] for an address that is not `http` or `https`, or a call
    /// that places no session.
    fn show_window(
        &self,
        caller: Option<crate::Caller>,
        show: ipc::ShowWindow,
    ) -> impl Future<Output = Result<SessionRecord, Refusal>> + Send;

    /// `withdraw_window` — a session takes back a walk it showed, so he is not asked to walk it and it
    /// holds no plan. `caller` places a hosted session as `show_window`'s does. Answers with the row.
    /// [`Refusal::Unacceptable`] for an address this session never showed a window on, or a call that
    /// places no session.
    fn withdraw_window(
        &self,
        caller: Option<crate::Caller>,
        withdraw: ipc::WithdrawWindow,
    ) -> impl Future<Output = Result<SessionRecord, Refusal>> + Send;

    /// `withdraw_sketch` — a session takes back a sketch it showed, so he is not asked to answer it. `caller`
    /// places a hosted session as `show_window`'s does. Answers with the row. [`Refusal::Unacceptable`] for a
    /// title this session showed no sketch under, or a call that places no session.
    fn withdraw_sketch(
        &self,
        caller: Option<crate::Caller>,
        withdraw: ipc::WithdrawSketch,
    ) -> impl Future<Output = Result<SessionRecord, Refusal>> + Send;

    /// `withdraw_document` — a session takes back a Document it wrote, so he is not asked to answer it. `caller` places
    /// a hosted session as `show_window`'s does. Answers with the row. [`Refusal::Unacceptable`] for a page this session holds no
    /// Document at, or a call that places no session.
    fn withdraw_document(
        &self,
        caller: Option<crate::Caller>,
        withdraw: ipc::WithdrawDocument,
    ) -> impl Future<Output = Result<SessionRecord, Refusal>> + Send;

    /// `write_document` — a session writes a document as blocks, whole or as a patch by block id, kept as its next
    /// revision. `caller` places a hosted session as `show_window`'s does. Answers with the ids alone, never the
    /// document. [`Refusal::Unacceptable`] naming each problem's place, a patch with no document to change, or a call
    /// that places no session.
    fn write_document(
        &self,
        caller: Option<crate::Caller>,
        write: ipc::WriteDocument,
    ) -> impl Future<Output = Result<ipc::DocumentWritten, Refusal>> + Send;

    /// `show_sketch` — a session draws the person a diagram, kept on its ledger. `caller` places a
    /// hosted session as `show_window`'s does. Answers with the row. [`Refusal::Unacceptable`]
    /// with every rule the scene breaks, or for a call that places no session.
    fn show_sketch(
        &self,
        caller: Option<crate::Caller>,
        show: ipc::ShowSketch,
    ) -> impl Future<Output = Result<SessionRecord, Refusal>> + Send;

    /// `answer_sketch` — the person approves a sketch, or sends it back with a note, and the session is
    /// told as his message. Answers with the row. [`Refusal::IllegalMove`] for a sketch drawn again
    /// since he read it, [`Refusal::Unacceptable`] for one not open to an answer or a send-back with no note.
    fn answer_sketch(
        self: std::sync::Arc<Self>,
        answer: ipc::AnswerSketch,
    ) -> impl Future<Output = Result<SessionRecord, Refusal>> + Send;

    /// `answer_document` — the person approves the newest revision of a document the Job wrote, or sends it
    /// back with a note, and the Job is told as his message. Answers with the row. [`Refusal::IllegalMove`] for a
    /// revision that is not the newest, [`Refusal::Unacceptable`] for one not open to an answer or a send-back
    /// with no note.
    fn answer_document(
        self: std::sync::Arc<Self>,
        answer: ipc::AnswerDocument,
    ) -> impl Future<Output = Result<SessionRecord, Refusal>> + Send;

    /// `record_plan` — a session records its plan, as a new version where it has one. `caller` places a hosted
    /// session as `show_window`'s does. `seen` is the agent's word that the person would see the change, so a
    /// walk follows approval; the route reads it beside the plan, and it holds nothing. Answers with the row.
    /// [`Refusal::Unacceptable`] with every rule the plan breaks, or for a call that places no session.
    fn record_plan(
        &self,
        caller: Option<crate::Caller>,
        plan: ipc::RecordPlan,
        seen: bool,
    ) -> impl Future<Output = Result<SessionRecord, Refusal>> + Send;

    /// [`Sessions::record_plan`] with each group's `seen`, in the plan's order, read beside the plan as `seen`
    /// is: whether the Operator may answer a question from a Job working on that group. A daemon that keeps no
    /// mark per group records the plan as `record_plan` does.
    fn record_plan_seen(
        &self,
        caller: Option<crate::Caller>,
        plan: ipc::RecordPlan,
        seen: bool,
        _groups_seen: Vec<bool>,
    ) -> impl Future<Output = Result<SessionRecord, Refusal>> + Send {
        self.record_plan(caller, plan, seen)
    }

    /// `approve_plan` — the person approves the plan at the version he read, and the agent is told once.
    /// [`Refusal::IllegalMove`] for a version that is no longer the current one, or a session with no plan.
    fn approve_plan(
        self: std::sync::Arc<Self>,
        approve: ipc::ApprovePlan,
    ) -> impl Future<Output = Result<SessionRecord, Refusal>> + Send;

    /// `send_plan_changes` — the marks the person made on the plan go to its agent as one message; the plan
    /// itself does not change. [`Refusal::IllegalMove`] for a version that is no longer current,
    /// [`Refusal::Unacceptable`] for a mark that names nothing the plan holds.
    fn send_plan_changes(
        self: std::sync::Arc<Self>,
        changes: ipc::SendPlanChanges,
    ) -> impl Future<Output = Result<SessionRecord, Refusal>> + Send;

    /// `show_file` — a session puts a file in front of the person, kept on its ledger. `caller` places
    /// a hosted session as `show_window`'s does. Answers with the row. [`Refusal::Unacceptable`]
    /// for a path that is not a readable file of the size Bridge opens, or a call that places no session.
    fn show_file(
        &self,
        caller: Option<crate::Caller>,
        show: ipc::ShowFile,
    ) -> impl Future<Output = Result<SessionRecord, Refusal>> + Send;

    /// `get_shown_file` — a file the session showed, read for the phone: text, or a picture's bytes.
    /// [`Refusal::NotFound`] for a session Fleet does not know, a path it never showed, or a file
    /// gone since; [`Refusal::Unacceptable`] for one that is neither text nor a picture.
    fn get_shown_file(
        &self,
        id: ipc::SessionId,
        path: String,
    ) -> impl Future<Output = Result<ShownFile, Refusal>> + Send;

    /// `get_style_sources` — the stylesheets nearest the code a Job works on, for a `mock` node's
    /// `styles`. `caller` places a hosted session; `session_id` names one where the connection places
    /// none; `path` is where to search from, none for the Job's own work.
    fn get_style_sources(
        &self,
        caller: Option<crate::Caller>,
        session_id: Option<ipc::SessionId>,
        path: Option<String>,
    ) -> impl Future<Output = Result<ipc::StyleSources, Refusal>> + Send;

    /// `get_design_catalogue` — the tokens, components, glyphs and patterns a `mock` is drawn with,
    /// for the Job's repository or the served one `asked.repository` names.
    fn get_design_catalogue(
        &self,
        caller: Option<crate::Caller>,
        session_id: Option<ipc::SessionId>,
        asked: ipc::CatalogueAsked,
    ) -> impl Future<Output = Result<ipc::DesignCatalogue, Refusal>> + Send;

    /// `get_kept_styles` — the style set Fleet kept, by content hash. [`Refusal::NotFound`] for a
    /// hash Fleet does not hold.
    fn get_kept_styles(&self, hash: String) -> impl Future<Output = Result<ipc::KeptStyles, Refusal>> + Send;

    /// `get_design_library` — a project's components, the library file's and the proposed ones, with the merged
    /// pull requests that changed each. An empty library for a project Fleet does not know.
    /// [`Refusal::Unacceptable`] for a library file that does not read.
    fn get_design_library(&self, project: String) -> impl Future<Output = Result<ipc::DesignLibrary, Refusal>> + Send;

    /// `propose_component` — a Job puts a component to the person for its project's library. `caller` places a
    /// hosted session as `propose_draft`'s does. Answers with the row, its `component:<project>/<name>` item
    /// waiting. [`Refusal::Unacceptable`] for no name or a Job in no project, [`Refusal::IllegalMove`] for a name
    /// the library holds or another Job proposed.
    fn propose_component(
        &self,
        caller: Option<crate::Caller>,
        proposed: ipc::ProposeComponent,
    ) -> impl Future<Output = Result<SessionRecord, Refusal>> + Send;

    /// `answer_component` — the person approves a proposed component, or asks for changes, and the proposing Job
    /// is told as his message. [`Refusal::Unacceptable`] for a name no Job proposed, or changes asked with no words.
    fn answer_component(
        self: std::sync::Arc<Self>,
        answer: ipc::AnswerComponent,
    ) -> impl Future<Output = Result<(), Refusal>> + Send;

    /// `report_session_check` — `armada check` tells Fleet a run began or ended in a directory.
    /// Answers the run, or none where no Session holds the slot that directory is in.
    /// [`Refusal::Unacceptable`] for a start with no name or an end with no run or outcome.
    fn report_session_check(
        self: Arc<Self>,
        call: ipc::SessionCheckCall,
    ) -> impl Future<Output = Result<ipc::SessionCheckAnswer, Refusal>> + Send;

    /// `ask_for_slot` — a Session's `armada worktree lease` found every slot held. Raises the
    /// Session's `slot_choice` call, or keeps the one it has, and answers where the person's choice
    /// stands. Never a refusal for a Session Fleet does not host: that answers `unasked`.
    fn ask_for_slot(
        &self,
        call: ipc::AskForSlot,
    ) -> impl Future<Output = Result<ipc::SlotAsked, Refusal>> + Send;

    /// `get_session_check_output` — one Session run's log. [`Refusal::Unacceptable`] for a run no
    /// Session kept.
    fn get_session_check_output(
        &self,
        run: u64,
    ) -> impl Future<Output = Result<ipc::CheckOutput, Refusal>> + Send;
    /// `observe_session_check` — one Session run's log as it is written. Resolved before the socket
    /// opens: [`Refusal::Unacceptable`] for a run no Session kept.
    fn observe_session_check(
        &self,
        run: u64,
    ) -> impl Future<Output = Result<crate::SessionCheckLive, Refusal>> + Send;

    /// `stop_session_check` and `force_stop_session_check` — a person asks a running Session Check
    /// to stop: `SIGTERM` to its group, or `SIGKILL` where `force`. Answers the stop now standing.
    /// [`Refusal::Unacceptable`] for a run that is not running.
    fn stop_session_check(
        &self,
        run: u64,
        force: bool,
    ) -> impl Future<Output = Result<ipc::SessionCheckAnswer, Refusal>> + Send;

    /// `ask_in_window` — a session asks the person about a place on the page its walk window shows.
    /// `caller` places a hosted session as `show_window`'s does. Answers with the row at once.
    /// [`Refusal::Unacceptable`] for an address on no window the session showed, a blank question
    /// or selector, or a call that places no session.
    fn ask_in_window(
        &self,
        caller: Option<crate::Caller>,
        ask: ipc::AskInWindow,
    ) -> impl Future<Output = Result<SessionRecord, Refusal>> + Send;

    /// `propose_draft` — a session puts a draft to the person for approval. `caller` places a hosted
    /// session as `show_window`'s does. Answers with the row at once, its `draft:<row id>` item
    /// waiting. [`Refusal::Unacceptable`] for a blank title or text, or a call that places no session.
    fn propose_draft(
        &self,
        caller: Option<crate::Caller>,
        draft: ipc::ProposeDraft,
    ) -> impl Future<Output = Result<SessionRecord, Refusal>> + Send;

    /// `handoff_brief` — a Job past its context limit sends its brief, and Fleet raises the handoff
    /// card. `caller` places a hosted session as `show_window`'s does. Answers with the row at once,
    /// its `handoff:<row id>` item waiting. [`Refusal::Unacceptable`] for a blank brief, a Job Fleet did
    /// not ask for one, or a call that places no session.
    fn handoff_brief(
        &self,
        caller: Option<crate::Caller>,
        brief: ipc::HandoffBrief,
    ) -> impl Future<Output = Result<SessionRecord, Refusal>> + Send;

    /// `withdraw_draft` — a session takes back a draft it proposed, settling its row `withdrawn` so it
    /// waits no more. `caller` places a hosted session as `show_window`'s does. Answers with the row.
    /// [`Refusal::Unacceptable`] for a draft that is not this session's or not open, or a call that
    /// places no session.
    fn withdraw_draft(
        &self,
        caller: Option<crate::Caller>,
        withdraw: ipc::WithdrawDraft,
    ) -> impl Future<Output = Result<SessionRecord, Refusal>> + Send;

    /// `withdraw_quiz` — a session takes back a round of a quiz it opened, so it waits on him no more. `caller` places a
    /// hosted session as `show_window`'s does. Answers with the row. [`Refusal::Unacceptable`] for a round that is not
    /// this session's or not open, or a call that places no session.
    fn withdraw_quiz(
        &self,
        caller: Option<crate::Caller>,
        withdraw: ipc::WithdrawQuiz,
    ) -> impl Future<Output = Result<SessionRecord, Refusal>> + Send;

    /// `window_closed` — the person closed a session's window, which ends its walk. Answers with
    /// the row. [`Refusal::Unacceptable`] for a session Fleet does not know.
    fn window_closed(
        &self,
        closed: ipc::WindowClosed,
    ) -> impl Future<Output = Result<SessionRecord, Refusal>> + Send;

    /// `open_native_walk` — the person pressed Open on a native walk: start the job's own build of the
    /// native app. [`Refusal::Unacceptable`] where there is no open walk on that address or no build.
    fn open_native_walk(
        &self,
        open: ipc::OpenNativeWalk,
    ) -> impl Future<Output = Result<ipc::NativeWalkOpened, Refusal>> + Send;

    /// `take_window_sign_in` — Bridge, opening a session's window, takes the sign-in addresses held for it.
    /// Once: the next take finds none. Answers empty where none are held.
    fn take_window_sign_in(
        &self,
        take: ipc::TakeWindowSignIn,
    ) -> impl Future<Output = Result<ipc::WindowSignIn, Refusal>> + Send;

    /// `window_failed` — a session's window could not show its page, and the session is told in
    /// Fleet's voice. [`Refusal::Unacceptable`] for a session Fleet does not know.
    fn window_failed(
        self: std::sync::Arc<Self>,
        failed: ipc::WindowFailed,
    ) -> impl Future<Output = Result<ipc::WalkTold, Refusal>> + Send;

    /// `claim_pull_request` — the caller takes an open pull request no live Session or Job holds,
    /// or whose holder has ended. [`Refusal::Unacceptable`] with the reason for a pull request
    /// that is not open, a live holder, or a call that places no holder.
    fn claim_pull_request(
        &self,
        caller: Option<crate::Caller>,
        claim: ipc::ClaimPullRequest,
    ) -> impl Future<Output = Result<ipc::PullRequestClaimed, Refusal>> + Send;
    /// `claim_issue` — the caller works an issue, named by the forge's number or a tracker's key,
    /// held as an `issue` row on its ledger with the pull requests that work it.
    /// [`Refusal::Unacceptable`] for a reference that is neither, or a call that places no holder.
    fn claim_issue(
        &self,
        caller: Option<crate::Caller>,
        claim: ipc::ClaimIssue,
    ) -> impl Future<Output = Result<ipc::IssueClaimed, Refusal>> + Send;
    /// `take_main_red` — a Session takes its repository's red main in the central store, so no
    /// Job on another machine is handed it. [`Refusal::Unacceptable`] for a call that places no
    /// Session; [`Refusal::IllegalMove`] with the holder when the red is held elsewhere, main is
    /// not red or a Job here is already working on it; [`Refusal::Fault`] when the store would not answer.
    fn take_main_red(
        &self,
        caller: Option<crate::Caller>,
        take: ipc::TakeMainRed,
    ) -> impl Future<Output = Result<ipc::MainRedTaken, Refusal>> + Send;
    /// `call_test_flaky` — a Job Fleet asked about a failing test says it is flaky, with the log line
    /// that shows it. [`Refusal::Unacceptable`] for a call that places no Session or names no log
    /// line; [`Refusal::IllegalMove`] where Fleet did not ask this Job about that test.
    fn call_test_flaky(
        self: Arc<Self>,
        caller: Option<crate::Caller>,
        call: ipc::CallTestFlaky,
    ) -> impl Future<Output = Result<ipc::TestCalledFlaky, Refusal>> + Send;
    /// `start_another_session` — a hosted Session's agent starts a Session with a first message held for the
    /// person. `caller` places the Session, which the body cannot name. No process starts.
    /// [`Refusal::Unacceptable`] for a call that places no hosted Session, a blank title or message, or
    /// a repository Fleet does not serve.
    fn start_another_session(
        self: Arc<Self>,
        caller: Option<crate::Caller>,
        start: ipc::StartAnotherSession,
    ) -> impl Future<Output = Result<ipc::SessionHeld, Refusal>> + Send;

    /// `start_another_session` with `jobs`: each start made by [`Self::start_another_session`], one
    /// after another in the order given, and each answer in that order. **A refused start leaves the
    /// ones before and after it started.**
    fn start_other_sessions(
        self: Arc<Self>,
        caller: Option<crate::Caller>,
        starts: Vec<ipc::StartAnotherSession>,
    ) -> impl Future<Output = Vec<Result<ipc::SessionHeld, Refusal>>> + Send {
        async move {
            let mut answers = Vec::with_capacity(starts.len());
            for start in starts {
                answers.push(Arc::clone(&self).start_another_session(caller, start).await);
            }
            answers
        }
    }

    /// `list_started_sessions` — every Job below the caller, each as one line with the Job that started it. `caller` places the
    /// Job, which the call cannot name. [`Refusal::Unacceptable`] for a call that places no hosted Job.
    fn list_started_sessions(
        &self,
        caller: Option<crate::Caller>,
    ) -> impl Future<Output = Result<ipc::StartedSessions, Refusal>> + Send;

    /// `get_job_map` — the Jobs below one Job as one card draws them: running, queued, planned and done, with the waits between
    /// them. [`Refusal::NotFound`] (`fleet.no_such_session`).
    fn get_job_map(&self, session_id: ipc::SessionId) -> impl Future<Output = Result<ipc::JobMap, Refusal>> + Send;

    /// `command_started_sessions` — withdraw, end, pause, resume, change or drop the wait of Jobs the
    /// caller started, each as a call of its own would, in order. **A refused command leaves the others
    /// done**, so each answer is its own; the outer [`Refusal::Unacceptable`] is a call that places no
    /// hosted Job, with no command tried.
    fn command_started_sessions(
        self: Arc<Self>,
        caller: Option<crate::Caller>,
        commands: Vec<ipc::StartedCommand>,
    ) -> impl Future<Output = Result<Vec<Result<ipc::StartedJob, Refusal>>, Refusal>> + Send;

    /// `change_waiting` — when a waiting Session starts, or where from. **The agent of the Session
    /// waited on changes a Session that waits on it; the person (no `caller`) changes any.**
    /// [`Refusal::Unacceptable`] for a call that places no Session, a Session that does not wait on the
    /// caller, or a plan part the Session waited on does not hold; [`Refusal::IllegalMove`] where the
    /// Session has started.
    fn change_waiting(
        self: Arc<Self>,
        caller: Option<crate::Caller>,
        change: ipc::ChangeWaiting,
    ) -> impl Future<Output = Result<ipc::SessionWait, Refusal>> + Send;

    /// `change_places` — how many Jobs run at once below a Job. **A Job's agent sets its own; the person
    /// (no `caller`) names the Job and sets any.** [`Refusal::Unacceptable`] for a call that places no Job
    /// and names none, another Job's number, or a number out of 1 to 8; [`Refusal::NotFound`] for a Job
    /// Fleet does not host.
    fn change_places(
        self: Arc<Self>,
        caller: Option<crate::Caller>,
        change: ipc::ChangePlaces,
    ) -> impl Future<Output = Result<ipc::PlacesChanged, Refusal>> + Send;

    /// `fork_this_session` — a hosted Session's agent forks its own conversation, whole or at a message,
    /// with a first message held for the person. [`Refusal::Unacceptable`] as `start_another_session`'s,
    /// and for a message the conversation does not hold.
    fn fork_this_session(
        &self,
        caller: Option<crate::Caller>,
        fork: ipc::ForkThisSession,
    ) -> impl Future<Output = Result<ipc::SessionHeld, Refusal>> + Send;

    /// `waiting_for` — the agent sets the whole list of what it needs from the person. `caller`
    /// places a hosted session as `show_window`'s does. Answers with the row.
    /// [`Refusal::Unacceptable`] for a call that places no session or an item with no id or text.
    fn waiting_for(
        &self,
        caller: Option<crate::Caller>,
        set: ipc::SetWaitingFor,
    ) -> impl Future<Output = Result<SessionRecord, Refusal>> + Send;

    /// `list_closed_waiting` — what the person closed from the Job's list, newest first. `caller` places a
    /// hosted session as `waiting_for`'s does. [`Refusal::Unacceptable`] for a call that places no session.
    fn list_closed_waiting(
        &self,
        caller: Option<crate::Caller>,
        session_id: Option<ipc::SessionId>,
    ) -> impl Future<Output = Result<ipc::ClosedWaitingList, Refusal>> + Send;

    /// `get_needs_you` — what the Job waits on the person for, grouped into the sections the band draws. `caller` places a
    /// hosted session as `waiting_for`'s does. [`Refusal::Unacceptable`] for a call that places no session.
    fn get_needs_you(
        &self,
        caller: Option<crate::Caller>,
        session_id: Option<ipc::SessionId>,
    ) -> impl Future<Output = Result<ipc::NeedsYou, Refusal>> + Send;

    /// `list_to_review` — everything waiting on the person across `project`'s live Jobs, or every project's, each item a
    /// row of its Job's Needs you with the operation that answers it.
    fn list_to_review(&self, project: Option<String>) -> impl Future<Output = Result<ipc::ToReview, Refusal>> + Send;

    /// `answer_fleet_ask` — his pick on one of To review's `fleet` rows, carried out by Fleet. [`Refusal::IllegalMove`]
    /// for a row that does not stand or a pick that could not be carried out, [`Refusal::Unacceptable`] for a choice it
    /// does not offer.
    fn answer_fleet_ask(self: std::sync::Arc<Self>, said: ipc::AnswerFleetAsk) -> impl Future<Output = Result<ipc::FleetAskAnswered, Refusal>> + Send;

    /// `all_done` — the agent says it has nothing left to work on. `caller` places a hosted session as
    /// `waiting_for`'s does. Answers with the row. [`Refusal::Unacceptable`] for a call that places no session.
    fn all_done(
        &self,
        caller: Option<crate::Caller>,
        done: ipc::AllDone,
    ) -> impl Future<Output = Result<SessionRecord, Refusal>> + Send;

    /// `defer_later` — the agent keeps a follow-up for itself, as a sentence. `caller` places a hosted
    /// session as `all_done`'s does. [`Refusal::Unacceptable`] for an empty sentence or a call that places no
    /// session; [`Refusal::IllegalMove`] for a session that has ended.
    fn defer_later(
        &self,
        caller: Option<crate::Caller>,
        defer: ipc::DeferLater,
    ) -> impl Future<Output = Result<ipc::LaterDeferred, Refusal>> + Send;

    /// `offer_preview` — the Job offers a branch for the owner's preview. `caller` places a hosted session as
    /// `all_done`'s does. [`Refusal::Unacceptable`] for a Job with no branch to offer, a branch the repository does
    /// not hold or that is not ahead of main, an `about` missing or too long, a repository with no `scripts/preview`,
    /// or a call that places no session.
    fn offer_preview(
        self: std::sync::Arc<Self>,
        caller: Option<crate::Caller>,
        offer: ipc::OfferPreview,
    ) -> impl Future<Output = Result<ipc::PreviewOffered, Refusal>> + Send;

    /// `withdraw_preview` — the Job takes an offer back. [`Refusal::NotFound`] where it has none for that
    /// branch; [`Refusal::Unacceptable`] where the call names no branch and places none.
    fn withdraw_preview(
        self: std::sync::Arc<Self>,
        caller: Option<crate::Caller>,
        withdraw: ipc::WithdrawPreview,
    ) -> impl Future<Output = Result<ipc::PreviewWithdrawn, Refusal>> + Send;

    /// `settle_later` — a follow-up the session kept for later is settled as done, filed or dropped,
    /// by the agent or by the person. `caller` places a hosted session as `all_done`'s does.
    /// [`Refusal::Unacceptable`] for a filed with no issue, an agent's drop with no reason, or a call
    /// that places no session; [`Refusal::IllegalMove`] for a follow-up not open.
    fn settle_later(
        &self,
        caller: Option<crate::Caller>,
        settle: ipc::SettleLater,
    ) -> impl Future<Output = Result<ipc::LaterSettled, Refusal>> + Send;

    /// `dispute_fleet` — the agent says the session's latest Fleet notice was wrong. `caller` places a
    /// hosted session as `all_done`'s does. [`Refusal::Unacceptable`] for a call that places no hosted
    /// session, an empty `why`, or a session Fleet has told nothing.
    fn dispute_fleet(
        self: std::sync::Arc<Self>,
        caller: Option<crate::Caller>,
        dispute: ipc::DisputeFleet,
    ) -> impl Future<Output = Result<ipc::FleetDisputed, Refusal>> + Send;

    /// `raise_conflict` — the agent says its work and another Job's cannot both stand. `caller` places a hosted
    /// session as `all_done`'s does. [`Refusal::Unacceptable`] for a call that places none, an ended session, a
    /// `with` that is the sender, ended or no Job's address, no `files` and no `wire`, or an empty `mine`,
    /// `theirs` or `breaks`.
    fn raise_conflict(
        self: std::sync::Arc<Self>,
        caller: Option<crate::Caller>,
        conflict: ipc::RaiseConflict,
    ) -> impl Future<Output = Result<ipc::ConflictRaised, Refusal>> + Send;

    /// `ask_held` — the agent asks whether a pull request or a branch should land. `caller` places a hosted
    /// session as `all_done`'s does. [`Refusal::Unacceptable`] for a call that places none, an ended session,
    /// neither or both of `pull` and `branch`, or one the Job's repository does not have.
    fn ask_held(
        self: std::sync::Arc<Self>,
        caller: Option<crate::Caller>,
        asked: ipc::AskHeld,
    ) -> impl Future<Output = Result<ipc::HeldAsked, Refusal>> + Send;

    /// `withdraw_held` — the agent takes back a landing question it asked. `caller` places a hosted session as
    /// `all_done`'s does. [`Refusal::Unacceptable`] for a call that places none, an ended session, neither or
    /// both of `pull` and `branch`, or a question this Job holds none open of.
    fn withdraw_held(
        self: std::sync::Arc<Self>,
        caller: Option<crate::Caller>,
        withdrawn: ipc::WithdrawHeld,
    ) -> impl Future<Output = Result<ipc::HeldWithdrawn, Refusal>> + Send;

    /// `message_job` — the agent writes to another live Job, carried by Fleet whatever runs. `caller` places a
    /// session as `all_done`'s does, a terminal one included. [`Refusal::Unacceptable`] for a call that places none,
    /// an empty `message`, the sender's own address, or a Job that has ended, that no address names, or that Fleet
    /// hosts nothing of.
    fn message_job(
        self: std::sync::Arc<Self>,
        caller: Option<crate::Caller>,
        sent: ipc::MessageJob,
    ) -> impl Future<Output = Result<ipc::JobMessaged, Refusal>> + Send;

    /// `settle_clash` — the agent records the order it and another Job agreed for files both write. `caller` places a
    /// hosted session as `all_done`'s does. [`Refusal::Unacceptable`] for a call that places none, an ended session,
    /// a `with` that is the sender, ended or no Job's address, no `files`, or an empty `why`.
    fn settle_clash(
        self: std::sync::Arc<Self>,
        caller: Option<crate::Caller>,
        settle: ipc::SettleClash,
    ) -> impl Future<Output = Result<ipc::JobClash, Refusal>> + Send;

    /// `report_bug` — the agent says Armada itself got something wrong. `caller` places a session as
    /// `all_done`'s does, a terminal one included. [`Refusal::Unacceptable`] for a call that places none, or an
    /// empty `title` or `what`.
    fn report_bug(
        &self,
        caller: Option<crate::Caller>,
        report: ipc::ReportBug,
    ) -> impl Future<Output = Result<ipc::BugReported, Refusal>> + Send;

    /// `list_bug_reports` — every report on this Mac, newest first.
    fn list_bug_reports(&self) -> impl Future<Output = Result<ipc::BugReports, Refusal>> + Send;

    /// `keep_bug_report` — the owner keeps one. [`Refusal::NotFound`] for an id that names none.
    fn keep_bug_report(&self, report_id: String) -> impl Future<Output = Result<ipc::BugReport, Refusal>> + Send;

    /// `drop_bug_report` — the owner deletes one. [`Refusal::NotFound`] for an id that names none, the second time too.
    fn drop_bug_report(
        &self,
        report_id: String,
    ) -> impl Future<Output = Result<ipc::BugReportDropped, Refusal>> + Send;

    /// `finish_up` — the agent gives back the slots, merged branches and servers it is finished with.
    /// `caller` places a hosted session as `all_done`'s does. [`Refusal::Unacceptable`] for a call that places
    /// no session, and a refusal for a session in a terminal.
    fn finish_up(
        &self,
        caller: Option<crate::Caller>,
        finish: ipc::FinishUp,
    ) -> impl Future<Output = Result<ipc::FinishedUp, Refusal>> + Send;

    /// `mark_annotation_done` — the agent marks done a note Bridge sent it. `caller` places a hosted
    /// session as `finish_up`'s does. [`Refusal::Unacceptable`] for a note id that is not one, a note
    /// not found, or one sent to another session.
    fn mark_annotation_done(
        &self,
        caller: Option<crate::Caller>,
        mark: ipc::MarkAnnotationDone,
    ) -> impl Future<Output = Result<ipc::AnnotationMarked, Refusal>> + Send;

    /// `claim_note` — the agent takes a note Fleet sent it and other Jobs. `caller` places a hosted session as
    /// `finish_up`'s does. [`Refusal::IllegalMove`] where another Job holds it.
    fn claim_note(
        self: Arc<Self>,
        caller: Option<crate::Caller>,
        claim: ipc::ClaimNote,
    ) -> impl Future<Output = Result<ipc::NoteClaimed, Refusal>> + Send;

    /// `resolve_pull_request_note` — the agent marks done a pull request note Bridge sent it.
    /// `caller` places a hosted session as `finish_up`'s does. [`Refusal::Unacceptable`] for a note
    /// not found, not sent to this session, or already resolved.
    fn resolve_pull_request_note(
        &self,
        caller: Option<crate::Caller>,
        resolve: ipc::ResolvePullRequestNote,
    ) -> impl Future<Output = Result<ipc::PullRequestNote, Refusal>> + Send;

    /// `mark_check_finding` — the agent says what it did with a finding of the review tools a rule ran on
    /// its pull request. `caller` places a hosted session as `finish_up`'s does.
    /// [`Refusal::Unacceptable`] for a pull request with no set, an unknown finding, a body that names
    /// not exactly one of `fixed`, `for_owner` and `disputed`, a dispute with no `why`, or a commit not on
    /// the pull request's branch;
    /// [`Refusal::IllegalMove`] while a tool of the set is still going.
    fn mark_check_finding(
        self: Arc<Self>,
        caller: Option<crate::Caller>,
        mark: ipc::MarkCheckFinding,
    ) -> impl Future<Output = Result<ipc::CheckFindingMarked, Refusal>> + Send;

    /// `ready_for_checks` — the agent says its pull request is ready, which starts the review tools its rules run
    /// on `ready`. `caller` places a hosted session as `finish_up`'s does. [`Refusal::Unacceptable`] where the
    /// job holds no pull request.
    fn ready_for_checks(
        self: Arc<Self>,
        caller: Option<crate::Caller>,
        ready: ipc::ReadyForChecks,
    ) -> impl Future<Output = Result<ipc::ChecksStarted, Refusal>> + Send;

    /// `list_sessions` — the most recently seen first. `manifest_id` absent is
    /// every session on the machine, `text` finds one by title, branch, pull
    /// request, Job or slot, and `state` absent is both.
    fn list_sessions(
        &self,
        manifest_id: Option<ManifestId>,
        text: Option<String>,
        state: Option<SessionState>,
    ) -> impl Future<Output = Result<SessionList, Refusal>> + Send;

    /// `who_owns` — every holder of `kind` at `target`, the standing ones first.
    /// [`Refusal::Unacceptable`] for a blank `kind` or `target`.
    fn who_owns(
        &self,
        kind: String,
        target: String,
        manifest_id: Option<ManifestId>,
    ) -> impl Future<Output = Result<Owners, Refusal>> + Send;

    /// `recall` — the Logbook entries for `manifest_id`'s repository (absent is the first served),
    /// the habits and this Mac's that match `query`, faded ones included, best first. `section` is
    /// `repo`, `habits` or `machine`; any other is [`Refusal::Unacceptable`], as is a blank `query`.
    fn recall(
        &self,
        manifest_id: Option<ManifestId>,
        query: String,
        section: Option<String>,
    ) -> impl Future<Output = Result<ipc::Recalled, Refusal>> + Send;

    /// `get_logbook_for_subagent` — what a subagent starting under `session_id` is handed: the
    /// habits and the standing entries whose paths match those `prompt` names. Empty where there
    /// is none, and for a Session Fleet does not know.
    fn get_logbook_for_subagent(
        &self,
        session_id: String,
        prompt: String,
    ) -> impl Future<Output = Result<ipc::ForSubagent, Refusal>> + Send;

    /// `get_session_usage` — a session's turns from `since` to before `until` (RFC3339, either may
    /// be left out), oldest first. [`Refusal::Unacceptable`] for a session Fleet does not know.
    fn get_session_usage(
        &self,
        session_id: ipc::SessionId,
        since: Option<String>,
        until: Option<String>,
    ) -> impl Future<Output = Result<ipc::SessionTurnUsage, Refusal>> + Send;

    /// `get_session_system` — a job's processes, their load, its worktrees and logs.
    /// [`Refusal::Unacceptable`] for a session Fleet does not host.
    fn get_session_system(
        self: std::sync::Arc<Self>,
        session_id: ipc::SessionId,
    ) -> impl Future<Output = Result<ipc::SessionSystem, Refusal>> + Send;

    /// `stop_process` — end one process the job started, by pid or port. `caller` places a hosted
    /// session as `all_done`'s does. [`Refusal::Unacceptable`] for neither or both of pid and port, a
    /// process the job did not start, or a call that places no session; [`Refusal::IllegalMove`] for a
    /// session that has ended.
    fn stop_process(
        self: std::sync::Arc<Self>,
        caller: Option<crate::Caller>,
        stop: ipc::StopProcess,
    ) -> impl Future<Output = Result<ipc::ProcessStopped, Refusal>> + Send;

    /// `stop_running` — stop one subagent or background command of the Job's `running`, by its id:
    /// its process ended where Fleet finds one, else the agent asked. [`Refusal::Unacceptable`] for an
    /// id not running; [`Refusal::IllegalMove`] for a session that has ended.
    fn stop_running(
        self: std::sync::Arc<Self>,
        stop: ipc::StopRunning,
    ) -> impl Future<Output = Result<ipc::RunningStopped, Refusal>> + Send;

    /// `get_usage_summary` — the turns in `[since, until)` summed in cost units. `until` is now and
    /// `since` a week before it where left out; `tz_offset_minutes` cuts the local days.
    /// [`Refusal::Unacceptable`] for a bound that is not a time.
    fn get_usage_summary(
        &self,
        since: Option<String>,
        until: Option<String>,
        tz_offset_minutes: i32,
    ) -> impl Future<Output = Result<ipc::UsageSummary, Refusal>> + Send;

    /// `get_usage_spent` — what the burn of the 24 hours, 7 days and 14 days up to `until` (now where
    /// left out) was spent on, and who spent it. [`Refusal::Unacceptable`] for an end that is not a time.
    fn get_usage_spent(&self, until: Option<String>) -> impl Future<Output = Result<ipc::UsageSpent, Refusal>> + Send;

    /// `get_usage_waste` — the token waste Fleet can name over the last `window` (`day`, `week` or
    /// `fortnight`; `week` where left out), by kind. [`Refusal::Unacceptable`] for any other window.
    fn get_usage_waste(&self, window: Option<String>) -> impl Future<Output = Result<ipc::UsageWaste, Refusal>> + Send;

    /// `get_usage_adjustments` — the settings that change the burn, what a change to each would save over the
    /// last `window` (`day`, `week` or `fortnight`; `week` where left out), and the changes made. [`Refusal::Unacceptable`]
    /// for any other window.
    fn get_usage_adjustments(&self, window: Option<String>) -> impl Future<Output = Result<ipc::UsageAdjustments, Refusal>> + Send;
    /// `get_job_timeline` — one Job's burn over its life: bars by bucket of time, its context, its compactions
    /// and the pauses between its requests. [`Refusal::Unacceptable`] for a session Fleet does not know.
    fn get_job_timeline(&self, session_id: ipc::SessionId) -> impl Future<Output = Result<ipc::JobTimeline, Refusal>> + Send;

    /// `get_job_time` — where one Job's time went, with the usual of its workflow. The answer carries no
    /// time where none is kept for it. [`Refusal::Unacceptable`] for a session Fleet does not know.
    fn get_job_time(&self, session_id: ipc::SessionId) -> impl Future<Output = Result<ipc::JobTime, Refusal>> + Send;

    /// `get_lead_picture` — the picture the Job last showed: a sketch, a window or an image it showed,
    /// the newest by when it was shown, one withdrawn skipped. [`Refusal::NotFound`] where it showed none,
    /// or for a Job Fleet knows nothing of.
    fn get_lead_picture(&self, session_id: ipc::SessionId) -> impl Future<Output = Result<ipc::LeadPicture, Refusal>> + Send;

    /// `get_usage_time` — where the time of the Jobs that ended in `[since, until)` went, the `slowest`
    /// of them (twenty where left out) and the usual of each workflow. `until` is now and `since` a week
    /// before it where left out. [`Refusal::Unacceptable`] for a bound that is not a time.
    fn get_usage_time(
        &self,
        since: Option<String>,
        until: Option<String>,
        slowest: Option<usize>,
    ) -> impl Future<Output = Result<ipc::UsageTime, Refusal>> + Send;

    /// `get_usage_hours` — `hours` hours (48 where left out) from `since`, with the builds that ran in
    /// them. [`Refusal::Unacceptable`] where `since` is not a time.
    fn get_usage_hours(
        &self,
        since: Option<String>,
        hours: Option<u32>,
    ) -> impl Future<Output = Result<ipc::UsageHours, Refusal>> + Send;

    /// `get_usage_rules` — the token rules with their limits and the trips in `[since, until)`.
    /// `until` is now and `since` a week before it where left out. [`Refusal::Unacceptable`] for a
    /// bound that is not a time.
    fn get_usage_rules(
        &self,
        since: Option<String>,
        until: Option<String>,
    ) -> impl Future<Output = Result<ipc::UsageRules, Refusal>> + Send;

    /// `get_session_loadout` — what a session's agent knows, was told and used, the last fifty turns.
    /// [`Refusal::Unacceptable`] for a session Fleet does not know.
    fn get_session_loadout(
        &self,
        session_id: ipc::SessionId,
    ) -> impl Future<Output = Result<ipc::SessionLoadout, Refusal>> + Send;

    /// `get_attachment_history` — every version of everything a session holds, oldest first.
    /// [`Refusal::Unacceptable`] for a session Fleet does not know.
    fn get_attachment_history(
        &self,
        session_id: ipc::SessionId,
    ) -> impl Future<Output = Result<ipc::AttachmentHistory, Refusal>> + Send;

    /// `read_loadout_item` — what one row of a session's Loadout says, read from disk where Fleet
    /// runs. A row the Loadout does not list, or with no file behind it, is `not_read` with why.
    /// [`Refusal::Unacceptable`] for a session Fleet does not know.
    fn read_loadout_item(
        &self,
        asked: ipc::LoadoutItemAsked,
    ) -> impl Future<Output = Result<ipc::LoadoutItemBody, Refusal>> + Send;
}
