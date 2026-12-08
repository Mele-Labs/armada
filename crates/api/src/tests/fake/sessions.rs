//! The session ledger, as the fake answers it: a report is echoed back as the
//! row it would make, and a read finds nothing. What the ledger keeps and
//! matches is `fleet::sessioning`'s, against a real store.

use std::sync::Arc;

use ipc::{
    ManifestId, Owners, SessionList, SessionOrigin, SessionRecord, SessionReport, SessionState,
    SessionUsage,
};

use super::FakeDaemon;
use crate::{Refusal, Sessions};

impl Sessions for FakeDaemon {
    async fn report_session(&self, report: SessionReport) -> Result<SessionRecord, Refusal> {
        if let Some(row) = self.session_row.lock().expect("session row").clone() {
            return Ok(row);
        }
        let at = ipc::Instant::carried("2026-10-06T09:00:00.000Z");
        Ok(SessionRecord {
            id: report.session_id,
            mac: None,
            harness: report.harness,
            origin: SessionOrigin::Terminal,
            manifest_id: None,
            cwd: String::new(),
            title: None,
            state: SessionState::Live,
            started_at: at.clone(),
            last_seen_at: at,
            last_turn_at: None,
            ended_at: None,
            end_reason: None,
            usage: SessionUsage::default(),
            attachments: Vec::new(),
            hosted: None,
            terminal: None,
            mod_out_of_date: false,
            mod_version: None,
            tools_missing: None,
            running: Vec::new(),
            waiting_for: Vec::new(),
            with_parent: Vec::new(),
            with_first_mate: Vec::new(),
            done_since: None,
            done_summary: None,
            done_sign_off: None,
            so_far: None,
            standing: None,
            held_until: None,
            pace_held: None,
            snoozed_until: None,
            prioritised: false,
            context_breakdown: None,
            loadout_summary: None,
            on_your_words: false,
            r#mod: false,
            from_job: None,
            from_tab: None,
            mod_of_bay: false,
            operator: false,
            side_job: false,
            auto_land: false,
            activity: None,
            build: None,
            workflow: None,
            proposal: None,
            plan: None,
            touches: Vec::new(),
            workflow_step: None,
            judge_readings: Vec::new(),
            closed: Vec::new(),
            answers: Vec::new(),
            waits: None,
            also_waits: Vec::new(),
            queued_for_place: false,
            live_wait: None,
            later: Vec::new(),
            held_open_by: Vec::new(),
            slot_wait: None,
            stopped: None,
            repairing: None,
            stop_told_by: None,
            turn_since: None,
            last_heard_at: None,
            started: None,
            workflow_visits: Vec::new(),
            skipped_steps: Vec::new(),
            workflow_waiting_on: Vec::new(),
            workflow_strip: None,
            workflow_copy: None,
            in_flight: Vec::new(),
            mark: None,
            viewed_at: None,
            compact: None,
            lanes: None,
            pull_request_drafts: Vec::new(),
            claim_waits: Vec::new(),
            clashes: Vec::new(),
            claims_unsent: false,
            answer_unread: false,
            features: Vec::new(),
        })
    }

    async fn rename_session(&self, rename: ipc::RenameSession) -> Result<SessionRecord, Refusal> {
        self.report_session(SessionReport {
            harness: String::new(),
            session_id: rename.session_id,
            fact: ipc::SessionFact::Titled {
                title: rename.title,
                named: true,
            },
        })
        .await
    }

    /// **The fake asks no proposer**, so it refuses as Fleet refuses without one.
    async fn name_session(&self, _name: ipc::NameSession) -> Result<SessionRecord, Refusal> {
        Err(Refusal::Unacceptable(ipc::WireError::raised(
            "fleet.session_not_named",
            "the fake daemon asks no proposer, so this job was not named",
            crate::tests::shapes::run_id(),
        )))
    }

    /// **The fake runs nothing**: what a run is, and its process group, are `fleet::session_running`'s.
    async fn start_session_run(
        self: std::sync::Arc<Self>,
        _start: ipc::StartSessionRun,
    ) -> Result<ipc::SessionRunUnderway, Refusal> {
        self.runs_nothing_here()
    }

    async fn run_session_shell(
        self: std::sync::Arc<Self>,
        _run: ipc::RunSessionShell,
    ) -> Result<ipc::SessionShellRan, Refusal> {
        self.runs_nothing_here()
    }

    async fn stop_session_run(
        &self,
        _stop: ipc::StopSessionRun,
    ) -> Result<ipc::SessionRunUnderway, Refusal> {
        self.runs_nothing_here()
    }

    async fn write_session_run(
        &self,
        _write: ipc::WriteSessionRun,
    ) -> Result<ipc::SessionRunUnderway, Refusal> {
        self.runs_nothing_here()
    }

    async fn resize_session_run(
        &self,
        _resize: ipc::ResizeSessionRun,
    ) -> Result<ipc::SessionRunUnderway, Refusal> {
        self.runs_nothing_here()
    }

    async fn observe_session_run(
        &self,
        _run_id: String,
    ) -> Result<crate::ObservedSessionRun, Refusal> {
        self.runs_nothing_here()
    }

    /// Opens nothing: answers the run id a shell for the Job would have, under the terminal asked for, `t2` where `new` is, else `t1`.
    async fn open_terminal(
        self: std::sync::Arc<Self>,
        open: ipc::OpenTerminal,
    ) -> Result<ipc::SessionRunUnderway, Refusal> {
        let terminal = open.terminal.unwrap_or_else(|| String::from(if open.new { "t2" } else { "t1" }));
        Ok(ipc::SessionRunUnderway {
            run_id: format!("shell-of-{}", open.session_id.as_str()),
            terminal: Some(terminal),
        })
    }

    /// Starts nothing: answers a Job named for the folder or the Manifest, and its `t1`.
    async fn start_side_job(
        self: std::sync::Arc<Self>,
        start: ipc::StartSideJob,
    ) -> Result<ipc::SideJobStarted, Refusal> {
        let named = start.dir.or(start.manifest_id.map(|id| id.as_str().to_string())).unwrap_or_default();
        Ok(ipc::SideJobStarted {
            session_id: ipc::SessionId::carried(&format!("quick-{named}")),
            terminal: String::from("t1"),
            run_id: format!("shell-of-quick-{named}"),
        })
    }

    async fn start_terminal_run(
        self: std::sync::Arc<Self>,
        _start: ipc::StartTerminalRun,
    ) -> Result<ipc::SessionRunUnderway, Refusal> {
        self.runs_nothing_here()
    }

    /// Types nothing: answers the text back as printed, under the terminal asked for, `t2` where
    /// `new` is, else `t1`.
    async fn type_in_terminal(
        self: std::sync::Arc<Self>,
        _caller: Option<crate::Caller>,
        typed: ipc::TypeInTerminal,
    ) -> Result<ipc::TerminalTyped, Refusal> {
        let terminal = typed.terminal.unwrap_or_else(|| String::from(if typed.new { "t2" } else { "t1" }));
        Ok(ipc::TerminalTyped {
            run_id: format!("shell-{terminal}"),
            terminal,
            printed: typed.text,
            still_printing: false,
            echoed: true,
        })
    }

    /// Reads nothing: answers an empty screen under the terminal asked for, else `t1`.
    async fn read_terminal(
        &self,
        _caller: Option<crate::Caller>,
        asked: ipc::ReadTerminal,
    ) -> Result<ipc::TerminalScreen, Refusal> {
        let terminal = asked.terminal.unwrap_or_else(|| String::from("t1"));
        Ok(ipc::TerminalScreen { run_id: format!("shell-{terminal}"), terminal, screen: String::new(), matched: None })
    }

    /// Two terminals, the second with a program running in it.
    async fn list_terminals(
        &self,
        _caller: Option<crate::Caller>,
        _asked: ipc::ListTerminals,
    ) -> Result<ipc::JobTerminals, Refusal> {
        let row = |terminal: &str, name: &str, running| ipc::ListedTerminal {
            terminal: terminal.into(),
            name: name.into(),
            run_id: format!("shell-{terminal}"),
            running,
        };
        Ok(ipc::JobTerminals { terminals: vec![row("t1", "Terminal 1", false), row("t2", "dev server", true)] })
    }

    /// Every pre-PR Check passes.
    async fn check_before_pr(
        &self,
        _caller: Option<crate::Caller>,
        _asked: ipc::CheckBeforePr,
    ) -> Result<ipc::PrePrChecked, Refusal> {
        Ok(ipc::PrePrChecked { passed: true, ..ipc::PrePrChecked::default() })
    }

    /// The terminal named, else `t1`, as `read_terminal`'s fake reads it.
    async fn show_terminal(
        &self,
        _caller: Option<crate::Caller>,
        asked: ipc::ShowTerminal,
    ) -> Result<ipc::ListedTerminal, Refusal> {
        let terminal = asked.terminal.unwrap_or_else(|| String::from("t1"));
        let name = format!("Terminal {}", terminal.trim_start_matches('t'));
        Ok(ipc::ListedTerminal { run_id: format!("shell-{terminal}"), terminal, name, running: false })
    }

    /// Echoes the terminal back under the name given, `Terminal N` where it is blank.
    async fn rename_terminal(&self, rename: ipc::RenameTerminal) -> Result<ipc::ListedTerminal, Refusal> {
        let name = match rename.name.trim() {
            "" => format!("Terminal {}", rename.terminal.trim_start_matches('t')),
            named => named.to_string(),
        };
        Ok(ipc::ListedTerminal { run_id: format!("shell-{}", rename.terminal), terminal: rename.terminal, name, running: false })
    }

    async fn drive_browser(
        &self,
        _caller: Option<crate::Caller>,
        _session_id: Option<ipc::SessionId>,
        act: ipc::BrowserAct,
    ) -> Result<ipc::BrowserAnswer, Refusal> {
        let url = match act {
            ipc::BrowserAct::Open { url } => url,
            _ => String::from("http://localhost:5173/"),
        };
        Ok(ipc::BrowserAnswer::Page { url, title: String::from("A page"), snapshot: String::new(), truncated: false })
    }

    async fn answer_browser_request(
        &self,
        answer: ipc::AnswerBrowserRequest,
    ) -> Result<ipc::BrowserRequestAnswered, Refusal> {
        Ok(ipc::BrowserRequestAnswered { request_id: answer.request_id, session_id: ipc::SessionId::carried("s1") })
    }

    async fn sign_in_account(
        &self,
        _caller: Option<crate::Caller>,
        asked: ipc::AccountSignIn,
    ) -> Result<ipc::AccountSignInAnswer, Refusal> {
        Ok(ipc::AccountSignInAnswer {
            profile: format!("acme--shop/{}/{}", asked.environment, asked.account),
            environment: asked.environment,
            account: asked.account,
            standing: ipc::AccountSignInStanding::SignedIn,
            said: String::from("Signed in."),
            page: None,
        })
    }

    async fn take_browser_secret(&self, _asked: ipc::TakeBrowserSecret) -> Result<ipc::BrowserSecret, Refusal> {
        Ok(ipc::BrowserSecret { value: String::from("a value") })
    }

    async fn get_sign_ins(
        &self,
        _caller: Option<crate::Caller>,
        _asked: ipc::GetAccountSignIns,
    ) -> Result<ipc::AccountSignIns, Refusal> {
        Ok(ipc::AccountSignIns::default())
    }

    async fn raise_browser_ask(&self, ask: ipc::RaiseBrowserAsk) -> Result<ipc::BrowserAskNoted, Refusal> {
        Ok(ipc::BrowserAskNoted { session_id: ask.session_id, ask_id: ask.ask_id })
    }

    async fn end_browser_ask(&self, ask: ipc::EndBrowserAsk) -> Result<ipc::BrowserAskNoted, Refusal> {
        Ok(ipc::BrowserAskNoted { session_id: ask.session_id, ask_id: ask.ask_id })
    }

    async fn report_session_check(
        self: std::sync::Arc<Self>,
        call: ipc::SessionCheckCall,
    ) -> Result<ipc::SessionCheckAnswer, Refusal> {
        Ok(ipc::SessionCheckAnswer { run: call.run.or(Some(1)), stop: None })
    }

    async fn ask_for_slot(&self, _call: ipc::AskForSlot) -> Result<ipc::SlotAsked, Refusal> {
        Ok(ipc::SlotAsked { standing: ipc::SlotAskStanding::Unasked })
    }

    async fn get_session_check_output(&self, run: u64) -> Result<ipc::CheckOutput, Refusal> {
        Ok(ipc::CheckOutput {
            attempt: 1,
            name: String::from("suite"),
            path: format!("session-check/{run}"),
            lines: vec![String::from("ok")],
            from_line: 1,
            total_lines: 1,
            bytes: 3,
            whole: true,
        })
    }

    async fn observe_session_check(&self, _run: u64) -> Result<crate::SessionCheckLive, Refusal> {
        self.runs_nothing_here()
    }

    async fn stop_session_check(&self, run: u64, force: bool) -> Result<ipc::SessionCheckAnswer, Refusal> {
        let stop = if force { ipc::SessionCheckStop::Force } else { ipc::SessionCheckStop::Graceful };
        Ok(ipc::SessionCheckAnswer { run: Some(run), stop: Some(stop) })
    }

    async fn start_another_session(
        self: Arc<Self>,
        caller: Option<crate::Caller>,
        start: ipc::StartAnotherSession,
    ) -> Result<ipc::SessionHeld, Refusal> {
        // Named by its title, so a batch's answers can be told apart. A call from no connection and a blank
        // title are refused as Fleet refuses them.
        if caller.is_none() {
            return Err(Refusal::Unacceptable(ipc::WireError::raised(
                ipc::AGENT_START_UNPLACED,
                "only a Job's own agent starts or forks a Job, and this call comes from none",
                crate::tests::shapes::run_id(),
            )));
        }
        if start.title.trim().is_empty() {
            return Err(Refusal::Unacceptable(ipc::WireError::raised(
                "fleet.agent_start_empty",
                "a Job an agent starts needs a title and a first message",
                crate::tests::shapes::run_id(),
            )));
        }
        Ok(ipc::SessionHeld {
            session_id: ipc::SessionId::carried(format!("session-{}", start.title)),
            title: start.title,
            fork: false,
            held: true,
            to_first_mate: None,
        })
    }

    /// One child, "01KID". A call from no connection is refused as Fleet refuses it.
    async fn list_started_sessions(&self, caller: Option<crate::Caller>) -> Result<ipc::StartedSessions, Refusal> {
        self.started_placed(caller.as_ref())?;
        Ok(ipc::StartedSessions { jobs: vec![self.started_child("01KID").await] })
    }

    /// Below "01PARENT": "01KID", the unshared Job, a grandchild and a plan group under that one, and waits between
    /// them. Below the unshared Job, the grandchild. Below any other, nothing.
    async fn get_job_map(&self, session_id: ipc::SessionId) -> Result<ipc::JobMap, Refusal> {
        use super::THE_UNSHARED_JOB;
        let node = |id: &str, job: bool, parent: &ipc::SessionId| ipc::JobMapNode {
            id: id.into(),
            session_id: job.then(|| ipc::SessionId::carried(id)),
            group: (!job).then(|| "g1".to_string()),
            parent: parent.clone(),
            title: format!("{id}'s title"),
            band: ipc::JobMapBand::Now,
            state: ipc::JobMapState::Working,
            order: None,
            track: None,
            activity: None,
            ask: None,
            pull: None,
        };
        let edge = |from: &str, to: &str| ipc::JobMapEdge { from: ipc::SessionId::carried(from), to: to.into(), condition: ipc::StartCondition::Ends, part: None, met: false, held_on_you: false };
        let unshared = ipc::SessionId::carried(THE_UNSHARED_JOB);
        let (nodes, edges) = match session_id.as_str() {
            "01PARENT" => (
                vec![
                    node("01KID", true, &session_id),
                    node(THE_UNSHARED_JOB, true, &session_id),
                    node("01GRANDKID", true, &unshared),
                    node("plan:01UNSHARED:g1", false, &unshared),
                ],
                vec![edge("01PARENT", "01KID"), edge("01KID", THE_UNSHARED_JOB), edge(THE_UNSHARED_JOB, "01GRANDKID")],
            ),
            THE_UNSHARED_JOB => (vec![node("01GRANDKID", true, &unshared)], Vec::new()),
            _ => (Vec::new(), Vec::new()),
        };
        Ok(ipc::JobMap { session_id, places: 2, nodes, edges })
    }

    /// Done for every Job but one named "01OTHERS", which the caller did not start.
    async fn command_started_sessions(
        self: Arc<Self>,
        caller: Option<crate::Caller>,
        commands: Vec<ipc::StartedCommand>,
    ) -> Result<Vec<Result<ipc::StartedJob, Refusal>>, Refusal> {
        self.started_placed(caller.as_ref())?;
        let mut answers = Vec::new();
        for command in commands {
            answers.push(match command.session_id.as_str() {
                "01OTHERS" => Err(Refusal::Unacceptable(ipc::WireError::raised(
                    "fleet.started_not_yours",
                    "job 01OTHERS is not below this job, so it is not yours to end",
                    crate::tests::shapes::run_id(),
                ))),
                id => Ok(self.started_child(id).await),
            });
        }
        Ok(answers)
    }

    async fn change_places(
        self: Arc<Self>,
        _caller: Option<crate::Caller>,
        change: ipc::ChangePlaces,
    ) -> Result<ipc::PlacesChanged, Refusal> {
        Ok(ipc::PlacesChanged { session_id: change.session_id.unwrap_or_else(|| ipc::SessionId::carried("parent")), places: change.places })
    }

    async fn change_waiting(
        self: Arc<Self>,
        _caller: Option<crate::Caller>,
        change: ipc::ChangeWaiting,
    ) -> Result<ipc::SessionWait, Refusal> {
        Ok(ipc::SessionWait {
            on: ipc::SessionLink { id: ipc::SessionId::carried("on"), title: String::from("On") },
            condition: change.condition.unwrap_or_default(),
            base: change.base.unwrap_or_default(),
            needs: String::new(),
            brief: String::new(),
            pull: None,
            part_title: None,
            by: ipc::WaitBy::You,
            held: change.held.unwrap_or(true),
            workflow: None,
            model: None,
            effort: None,
        })
    }

    async fn fork_this_session(
        &self,
        _caller: Option<crate::Caller>,
        fork: ipc::ForkThisSession,
    ) -> Result<ipc::SessionHeld, Refusal> {
        Ok(ipc::SessionHeld {
            session_id: ipc::SessionId::carried("session"),
            title: fork.title,
            fork: true,
            held: true,
            to_first_mate: None,
        })
    }

    async fn claim_pull_request(
        &self,
        _caller: Option<crate::Caller>,
        claim: ipc::ClaimPullRequest,
    ) -> Result<ipc::PullRequestClaimed, Refusal> {
        Ok(ipc::PullRequestClaimed {
            number: claim.number,
            branch: String::new(),
            url: String::new(),
            holder_id: String::from("session"),
            auto_merge_refused: None,
        })
    }

    async fn claim_issue(
        &self,
        _caller: Option<crate::Caller>,
        claim: ipc::ClaimIssue,
    ) -> Result<ipc::IssueClaimed, Refusal> {
        Ok(ipc::IssueClaimed {
            issue: claim.issue,
            holder_id: String::from("session"),
            pull_requests: claim.pull_requests,
        })
    }

    async fn take_main_red(
        &self,
        _caller: Option<crate::Caller>,
        _take: ipc::TakeMainRed,
    ) -> Result<ipc::MainRedTaken, Refusal> {
        Ok(ipc::MainRedTaken {
            root: String::from("/srv/shop"),
            claimed: true,
        })
    }

    async fn call_test_flaky(
        self: std::sync::Arc<Self>,
        _caller: Option<crate::Caller>,
        _call: ipc::CallTestFlaky,
    ) -> Result<ipc::TestCalledFlaky, Refusal> {
        Ok(ipc::TestCalledFlaky { pull: 12, said: String::new() })
    }

    async fn show_window(
        &self,
        _caller: Option<crate::Caller>,
        show: ipc::ShowWindow,
    ) -> Result<SessionRecord, Refusal> {
        self.report_session(SessionReport {
            harness: String::new(),
            session_id: show.session_id.unwrap_or_else(|| ipc::SessionId::carried("session")),
            fact: ipc::SessionFact::Attached {
                attachment: ipc::AttachmentReport {
                    kind: String::from("artifact"),
                    target: show.url,
                    detail: Default::default(),
                },
            },
        })
        .await
    }

    async fn withdraw_window(
        &self,
        _caller: Option<crate::Caller>,
        withdraw: ipc::WithdrawWindow,
    ) -> Result<SessionRecord, Refusal> {
        self.report_session(SessionReport {
            harness: String::new(),
            session_id: withdraw.session_id.unwrap_or_else(|| ipc::SessionId::carried("session")),
            fact: ipc::SessionFact::TurnCompleted { said: None },
        })
        .await
    }

    async fn withdraw_sketch(
        &self,
        _caller: Option<crate::Caller>,
        withdraw: ipc::WithdrawSketch,
    ) -> Result<SessionRecord, Refusal> {
        self.report_session(SessionReport {
            harness: String::new(),
            session_id: withdraw.session_id.unwrap_or_else(|| ipc::SessionId::carried("session")),
            fact: ipc::SessionFact::TurnCompleted { said: None },
        })
        .await
    }

    async fn withdraw_document(
        &self,
        _caller: Option<crate::Caller>,
        withdraw: ipc::WithdrawDocument,
    ) -> Result<SessionRecord, Refusal> {
        self.report_session(SessionReport {
            harness: String::new(),
            session_id: withdraw.session_id.unwrap_or_else(|| ipc::SessionId::carried("session")),
            fact: ipc::SessionFact::TurnCompleted { said: None },
        })
        .await
    }

    async fn write_document(&self, _caller: Option<crate::Caller>, write: ipc::WriteDocument) -> Result<ipc::DocumentWritten, Refusal> {
        Ok(ipc::DocumentWritten { path: format!("/r/.armada/documents/{}.json", write.name), revision: 1, ids: vec![String::from("b1")] })
    }

    async fn show_sketch(
        &self,
        _caller: Option<crate::Caller>,
        show: ipc::ShowSketch,
    ) -> Result<SessionRecord, Refusal> {
        self.report_session(SessionReport {
            harness: String::new(),
            session_id: show.session_id.unwrap_or_else(|| ipc::SessionId::carried("session")),
            fact: ipc::SessionFact::TurnCompleted { said: None },
        })
        .await
    }

    async fn record_plan(&self, _caller: Option<crate::Caller>, plan: ipc::RecordPlan, seen: bool) -> Result<SessionRecord, Refusal> {
        self.plans_seen.lock().expect("plans seen").push(seen);
        self.report_session(SessionReport {
            harness: String::new(),
            session_id: plan.session_id.unwrap_or_else(|| ipc::SessionId::carried("session")),
            fact: ipc::SessionFact::TurnCompleted { said: None },
        })
        .await
    }

    async fn record_plan_seen(
        &self,
        caller: Option<crate::Caller>,
        plan: ipc::RecordPlan,
        seen: bool,
        groups_seen: Vec<bool>,
    ) -> Result<SessionRecord, Refusal> {
        self.groups_seen.lock().expect("groups seen").push(groups_seen);
        self.record_plan(caller, plan, seen).await
    }

    async fn answer_sketch(self: std::sync::Arc<Self>, answer: ipc::AnswerSketch) -> Result<SessionRecord, Refusal> {
        self.report_session(SessionReport {
            harness: String::new(),
            session_id: answer.session_id,
            fact: ipc::SessionFact::TurnCompleted { said: None },
        })
        .await
    }

    async fn answer_document(self: std::sync::Arc<Self>, answer: ipc::AnswerDocument) -> Result<SessionRecord, Refusal> {
        self.report_session(SessionReport {
            harness: String::new(),
            session_id: answer.session_id,
            fact: ipc::SessionFact::TurnCompleted { said: None },
        })
        .await
    }

    async fn approve_plan(self: std::sync::Arc<Self>, approve: ipc::ApprovePlan) -> Result<SessionRecord, Refusal> {
        self.report_session(SessionReport {
            harness: String::new(),
            session_id: approve.session_id,
            fact: ipc::SessionFact::TurnCompleted { said: None },
        })
        .await
    }

    async fn send_plan_changes(self: std::sync::Arc<Self>, changes: ipc::SendPlanChanges) -> Result<SessionRecord, Refusal> {
        self.report_session(SessionReport {
            harness: String::new(),
            session_id: changes.session_id,
            fact: ipc::SessionFact::TurnCompleted { said: None },
        })
        .await
    }

    async fn get_style_sources(
        &self,
        _caller: Option<crate::Caller>,
        _session_id: Option<ipc::SessionId>,
        path: Option<String>,
    ) -> Result<ipc::StyleSources, Refusal> {
        Ok(ipc::StyleSources { sources: Vec::new(), start: path, packages: Vec::new() })
    }

    async fn get_design_catalogue(
        &self,
        _caller: Option<crate::Caller>,
        _session_id: Option<ipc::SessionId>,
        _asked: ipc::CatalogueAsked,
    ) -> Result<ipc::DesignCatalogue, Refusal> {
        Ok(ipc::DesignCatalogue::default())
    }

    async fn get_design_library(&self, _project: String) -> Result<ipc::DesignLibrary, Refusal> {
        Ok(ipc::DesignLibrary::default())
    }

    /// Places no Job: Fleet's tests read what proposing does.
    async fn propose_component(&self, _caller: Option<crate::Caller>, _proposed: ipc::ProposeComponent) -> Result<SessionRecord, Refusal> {
        Err(Refusal::Unacceptable(ipc::WireError::raised(
            "fleet.component_unplaced",
            "a component is proposed by a Job, and this call names none",
            crate::tests::shapes::run_id(),
        )))
    }

    async fn answer_component(self: Arc<Self>, answer: ipc::AnswerComponent) -> Result<(), Refusal> {
        Err(Refusal::Unacceptable(ipc::WireError::raised(
            "fleet.component_not_proposed",
            format!("no component {} waits on an answer in this project", answer.name),
            crate::tests::shapes::run_id(),
        )))
    }

    async fn get_kept_styles(&self, hash: String) -> Result<ipc::KeptStyles, Refusal> {
        Err(Refusal::NotFound(ipc::WireError::raised(
            "fleet.no_such_kept_styles",
            format!("No kept styles {hash}."),
            crate::tests::shapes::run_id(),
        )))
    }

    async fn get_shown_file(&self, _id: ipc::SessionId, path: String) -> Result<crate::ShownFile, Refusal> {
        Ok(match path.rsplit('.').next() {
            Some("mp4") => crate::ShownFile::Video { media_type: String::from("video/mp4"), bytes: 300_000_000 },
            Some("big") => crate::ShownFile::TooLarge { bytes: 9_437_184 },
            _ => crate::ShownFile::Text(ipc::ShownText { path, text: String::from("shown") }),
        })
    }

    async fn show_file(
        &self,
        _caller: Option<crate::Caller>,
        show: ipc::ShowFile,
    ) -> Result<SessionRecord, Refusal> {
        self.report_session(SessionReport {
            harness: String::new(),
            session_id: show.session_id.unwrap_or_else(|| ipc::SessionId::carried("session")),
            fact: ipc::SessionFact::TurnCompleted { said: None },
        })
        .await
    }

    async fn ask_in_window(
        &self,
        _caller: Option<crate::Caller>,
        ask: ipc::AskInWindow,
    ) -> Result<SessionRecord, Refusal> {
        self.report_session(SessionReport {
            harness: String::new(),
            session_id: ask.session_id.unwrap_or_else(|| ipc::SessionId::carried("session")),
            fact: ipc::SessionFact::TurnCompleted { said: None },
        })
        .await
    }

    async fn propose_draft(
        &self,
        _caller: Option<crate::Caller>,
        draft: ipc::ProposeDraft,
    ) -> Result<SessionRecord, Refusal> {
        self.report_session(SessionReport {
            harness: String::new(),
            session_id: draft.session_id.unwrap_or_else(|| ipc::SessionId::carried("session")),
            fact: ipc::SessionFact::TurnCompleted { said: None },
        })
        .await
    }

    async fn handoff_brief(
        &self,
        _caller: Option<crate::Caller>,
        brief: ipc::HandoffBrief,
    ) -> Result<SessionRecord, Refusal> {
        self.report_session(SessionReport {
            harness: String::new(),
            session_id: brief.session_id.unwrap_or_else(|| ipc::SessionId::carried("session")),
            fact: ipc::SessionFact::TurnCompleted { said: None },
        })
        .await
    }

    async fn withdraw_draft(
        &self,
        _caller: Option<crate::Caller>,
        withdraw: ipc::WithdrawDraft,
    ) -> Result<SessionRecord, Refusal> {
        self.report_session(SessionReport {
            harness: String::new(),
            session_id: withdraw.session_id.unwrap_or_else(|| ipc::SessionId::carried("session")),
            fact: ipc::SessionFact::TurnCompleted { said: None },
        })
        .await
    }

    async fn withdraw_quiz(
        &self,
        _caller: Option<crate::Caller>,
        withdraw: ipc::WithdrawQuiz,
    ) -> Result<SessionRecord, Refusal> {
        self.report_session(SessionReport {
            harness: String::new(),
            session_id: withdraw.session_id.unwrap_or_else(|| ipc::SessionId::carried("session")),
            fact: ipc::SessionFact::TurnCompleted { said: None },
        })
        .await
    }

    async fn window_closed(&self, closed: ipc::WindowClosed) -> Result<SessionRecord, Refusal> {
        self.report_session(SessionReport {
            harness: String::new(),
            session_id: closed.session_id,
            fact: ipc::SessionFact::Attached {
                attachment: ipc::AttachmentReport {
                    kind: String::from("artifact"),
                    target: closed.url,
                    detail: Default::default(),
                },
            },
        })
        .await
    }

    async fn open_native_walk(&self, _open: ipc::OpenNativeWalk) -> Result<ipc::NativeWalkOpened, Refusal> {
        Ok(ipc::NativeWalkOpened { started: true })
    }

    async fn take_window_sign_in(&self, _take: ipc::TakeWindowSignIn) -> Result<ipc::WindowSignIn, Refusal> {
        Ok(ipc::WindowSignIn { sign_in: ipc::SignIn::default() })
    }

    async fn window_failed(self: std::sync::Arc<Self>, _failed: ipc::WindowFailed) -> Result<ipc::WalkTold, Refusal> {
        Ok(ipc::WalkTold { told: true })
    }

    async fn waiting_for(
        &self,
        _caller: Option<crate::Caller>,
        set: ipc::SetWaitingFor,
    ) -> Result<SessionRecord, Refusal> {
        self.report_session(SessionReport {
            harness: String::new(),
            session_id: set.session_id.unwrap_or_else(|| ipc::SessionId::carried("session")),
            fact: ipc::SessionFact::Attached {
                attachment: ipc::AttachmentReport {
                    kind: String::from("waiting"),
                    target: String::new(),
                    detail: Default::default(),
                },
            },
        })
        .await
    }

    async fn finish_up(
        &self,
        _caller: Option<crate::Caller>,
        _finish: ipc::FinishUp,
    ) -> Result<ipc::FinishedUp, Refusal> {
        Ok(ipc::FinishedUp::default())
    }

    async fn mark_annotation_done(
        &self,
        _caller: Option<crate::Caller>,
        mark: ipc::MarkAnnotationDone,
    ) -> Result<ipc::AnnotationMarked, Refusal> {
        Ok(ipc::AnnotationMarked { path: format!("/repo/.armada/annotations/{}.json", mark.note_id) })
    }

    async fn claim_note(self: Arc<Self>, _caller: Option<crate::Caller>, claim: ipc::ClaimNote) -> Result<ipc::NoteClaimed, Refusal> {
        Ok(ipc::NoteClaimed { note_id: claim.note_id, session_id: ipc::SessionId::carried("s-1"), title: "A Job".to_string(), given: false })
    }

    async fn ready_for_checks(self: Arc<Self>, _caller: Option<crate::Caller>, _ready: ipc::ReadyForChecks) -> Result<ipc::ChecksStarted, Refusal> {
        Ok(ipc::ChecksStarted { number: 12, head: Some("9a8b7c6".into()), tools: vec!["risks".into()], refused: Vec::new() })
    }

    async fn mark_check_finding(self: Arc<Self>, _caller: Option<crate::Caller>, mark: ipc::MarkCheckFinding) -> Result<ipc::CheckFindingMarked, Refusal> {
        let mark_of = match mark.fixed {
            Some(commit) => ipc::FindingMark::Fixed { commit },
            None => ipc::FindingMark::ForOwner,
        };
        Ok(ipc::CheckFindingMarked { number: mark.number, finding: mark.finding, mark: mark_of })
    }

    async fn resolve_pull_request_note(
        &self,
        _caller: Option<crate::Caller>,
        resolve: ipc::ResolvePullRequestNote,
    ) -> Result<ipc::PullRequestNote, Refusal> {
        Ok(ipc::PullRequestNote {
            id: resolve.note_id,
            repository: "armada/armada".into(),
            number: 7,
            path: "src/lib.rs".into(),
            line: 1,
            side: ipc::NoteSide::Right,
            body: "Too tight".into(),
            status: ipc::NoteStatus::Done,
            sent_to: None,
            sent_title: None,
            sent_at: None,
            created_at: "2026-10-27T09:00:00Z".into(),
        })
    }

    async fn dispute_fleet(
        self: std::sync::Arc<Self>,
        _caller: Option<crate::Caller>,
        _dispute: ipc::DisputeFleet,
    ) -> Result<ipc::FleetDisputed, Refusal> {
        Ok(ipc::FleetDisputed { dispute_id: String::from("dispute"), review_session_id: None, joined: false })
    }

    async fn raise_conflict(
        self: std::sync::Arc<Self>,
        _caller: Option<crate::Caller>,
        _conflict: ipc::RaiseConflict,
    ) -> Result<ipc::ConflictRaised, Refusal> {
        Ok(ipc::ConflictRaised { id: String::from("conflict:s-a:s-b"), folded: false })
    }

    async fn ask_held(
        self: std::sync::Arc<Self>,
        _caller: Option<crate::Caller>,
        _asked: ipc::AskHeld,
    ) -> Result<ipc::HeldAsked, Refusal> {
        Ok(ipc::HeldAsked { id: String::from("held:repo:1"), answer: None })
    }

    async fn withdraw_held(
        self: std::sync::Arc<Self>,
        _caller: Option<crate::Caller>,
        _withdrawn: ipc::WithdrawHeld,
    ) -> Result<ipc::HeldWithdrawn, Refusal> {
        Ok(ipc::HeldWithdrawn { id: String::from("held:repo:1") })
    }

    async fn message_job(
        self: std::sync::Arc<Self>,
        _caller: Option<crate::Caller>,
        sent: ipc::MessageJob,
    ) -> Result<ipc::JobMessaged, Refusal> {
        Ok(ipc::JobMessaged { message: format!("Sent to job {}.", sent.to) })
    }

    async fn settle_clash(
        self: std::sync::Arc<Self>,
        _caller: Option<crate::Caller>,
        settle: ipc::SettleClash,
    ) -> Result<ipc::JobClash, Refusal> {
        Ok(ipc::JobClash { id: String::from("clash:s-a:s-b"), jobs: Vec::new(), files: settle.files, standing: ipc::ClashStanding::Agreed, first: None, why: settle.why, at: String::new() })
    }

    async fn report_bug(
        &self,
        _caller: Option<crate::Caller>,
        _report: ipc::ReportBug,
    ) -> Result<ipc::BugReported, Refusal> {
        Ok(ipc::BugReported { report_id: String::from("report") })
    }

    async fn list_bug_reports(&self) -> Result<ipc::BugReports, Refusal> {
        Ok(ipc::BugReports { reports: Vec::new() })
    }

    async fn keep_bug_report(&self, report_id: String) -> Result<ipc::BugReport, Refusal> {
        Ok(ipc::BugReport {
            id: report_id,
            mac: None,
            session_id: String::from("session"),
            job_title: String::new(),
            title: String::from("Title"),
            what: String::from("What"),
            steps: Vec::new(),
            errors: Vec::new(),
            logs: Vec::new(),
            at: ipc::Instant::carried("2026-10-29T09:00:00Z"),
            kept: None,
            fixed: None,
            settled: None,
        })
    }

    async fn drop_bug_report(&self, report_id: String) -> Result<ipc::BugReportDropped, Refusal> {
        Ok(ipc::BugReportDropped { id: report_id })
    }

    async fn defer_later(
        &self,
        _caller: Option<crate::Caller>,
        defer: ipc::DeferLater,
    ) -> Result<ipc::LaterDeferred, Refusal> {
        Ok(ipc::LaterDeferred { id: String::from("later-1"), sentence: defer.sentence, open: Vec::new() })
    }

    async fn offer_preview(
        self: std::sync::Arc<Self>,
        _caller: Option<crate::Caller>,
        offer: ipc::OfferPreview,
    ) -> Result<ipc::PreviewOffered, Refusal> {
        Ok(ipc::PreviewOffered {
            branch: offer.branch.unwrap_or_else(|| String::from("armada/work")),
            tip: "a".repeat(40),
            state: ipc::PreviewState::Checking,
        })
    }

    async fn withdraw_preview(
        self: std::sync::Arc<Self>,
        _caller: Option<crate::Caller>,
        withdraw: ipc::WithdrawPreview,
    ) -> Result<ipc::PreviewWithdrawn, Refusal> {
        Ok(ipc::PreviewWithdrawn { branch: withdraw.branch.unwrap_or_else(|| String::from("armada/work")) })
    }

    async fn settle_later(
        &self,
        _caller: Option<crate::Caller>,
        settle: ipc::SettleLater,
    ) -> Result<ipc::LaterSettled, Refusal> {
        Ok(ipc::LaterSettled { id: settle.id, sentence: String::new(), open: Vec::new() })
    }

    async fn list_closed_waiting(
        &self,
        _caller: Option<crate::Caller>,
        session_id: Option<ipc::SessionId>,
    ) -> Result<ipc::ClosedWaitingList, Refusal> {
        Ok(ipc::ClosedWaitingList {
            session_id: session_id.unwrap_or_else(|| ipc::SessionId::carried("session")),
            closed: Vec::new(),
        })
    }

    async fn get_needs_you(
        &self,
        _caller: Option<crate::Caller>,
        session_id: Option<ipc::SessionId>,
    ) -> Result<ipc::NeedsYou, Refusal> {
        Ok(ipc::NeedsYou {
            session_id: session_id.unwrap_or_else(|| ipc::SessionId::carried("session")),
            sections: Vec::new(),
            fold: false,
            review_in_band: false,
            glyphs: Vec::new(),
            started: Vec::new(),
        })
    }

    async fn list_to_review(&self, project: Option<String>) -> Result<ipc::ToReview, Refusal> {
        Ok(ipc::ToReview { project, groups: Vec::new(), fleet: Vec::new() })
    }

    async fn answer_fleet_ask(self: std::sync::Arc<Self>, _said: ipc::AnswerFleetAsk) -> Result<ipc::FleetAskAnswered, Refusal> {
        Ok(ipc::FleetAskAnswered::default())
    }

    async fn all_done(
        &self,
        _caller: Option<crate::Caller>,
        done: ipc::AllDone,
    ) -> Result<SessionRecord, Refusal> {
        self.report_session(SessionReport {
            harness: String::new(),
            session_id: done.session_id.unwrap_or_else(|| ipc::SessionId::carried("session")),
            fact: ipc::SessionFact::TurnCompleted { said: None },
        })
        .await
    }

    async fn list_sessions(
        &self,
        _manifest_id: Option<ManifestId>,
        _text: Option<String>,
        state: Option<SessionState>,
    ) -> Result<SessionList, Refusal> {
        self.sessions_asked.lock().expect("sessions asked").push(state);
        let held = self.sessions_held.lock().expect("sessions held");
        Ok(SessionList {
            sessions: held
                .iter()
                .filter(|one| state.is_none_or(|state| one.state == state))
                .cloned()
                .collect(),
        })
    }

    async fn recall(
        &self,
        _manifest_id: Option<ManifestId>,
        _query: String,
        _section: Option<String>,
    ) -> Result<ipc::Recalled, Refusal> {
        Ok(ipc::Recalled { entries: Vec::new() })
    }

    async fn get_logbook_for_subagent(&self, _session_id: String, _prompt: String) -> Result<ipc::ForSubagent, Refusal> {
        Ok(ipc::ForSubagent { text: String::new() })
    }

    async fn who_owns(
        &self,
        _kind: String,
        _target: String,
        _manifest_id: Option<ManifestId>,
    ) -> Result<Owners, Refusal> {
        Ok(Owners {
            holders: Vec::new(),
        })
    }

    async fn get_session_system(self: std::sync::Arc<Self>, session_id: ipc::SessionId) -> Result<ipc::SessionSystem, Refusal> {
        Ok(ipc::SessionSystem {
            session_id,
            processes: Vec::new(),
            cpu_percent: None,
            memory_bytes: None,
            memory_of_bytes: None,
            disk_bytes: None,
            disk_of_bytes: None,
            worktrees: Vec::new(),
            logs: Vec::new(),
        })
    }

    async fn stop_process(
        self: std::sync::Arc<Self>,
        _caller: Option<crate::Caller>,
        stop: ipc::StopProcess,
    ) -> Result<ipc::ProcessStopped, Refusal> {
        Ok(ipc::ProcessStopped { pid: stop.pid.unwrap_or(0), command: String::new() })
    }

    async fn stop_running(self: std::sync::Arc<Self>, _stop: ipc::StopRunning) -> Result<ipc::RunningStopped, Refusal> {
        Ok(ipc::RunningStopped::Asked {})
    }

    async fn get_session_usage(
        &self,
        _session_id: ipc::SessionId,
        _since: Option<String>,
        _until: Option<String>,
    ) -> Result<ipc::SessionTurnUsage, Refusal> {
        Ok(ipc::SessionTurnUsage::default())
    }

    async fn get_usage_summary(
        &self,
        _since: Option<String>,
        _until: Option<String>,
        _tz_offset_minutes: i32,
    ) -> Result<ipc::UsageSummary, Refusal> {
        Err(Refusal::Unacceptable(ipc::WireError::raised("fleet.session_unnamed", "a fake sums nothing", crate::tests::shapes::run_id())))
    }

    async fn get_usage_spent(&self, _until: Option<String>) -> Result<ipc::UsageSpent, Refusal> {
        Err(Refusal::Unacceptable(ipc::WireError::raised("fleet.session_unnamed", "a fake sums nothing", crate::tests::shapes::run_id())))
    }

    async fn get_usage_waste(&self, window: Option<String>) -> Result<ipc::UsageWaste, Refusal> {
        // The window the route read comes back as the window's id, so a route test can see what reached the daemon.
        let id = window.unwrap_or_default();
        let window = ipc::WasteWindow { id, since: String::new(), until: String::new() };
        Ok(ipc::UsageWaste { until: String::new(), window, total_units: 0.0, waste_units: 0.0, kinds: Vec::new() })
    }

    async fn get_usage_adjustments(&self, window: Option<String>) -> Result<ipc::UsageAdjustments, Refusal> {
        // The window the route read comes back as the one setting's key, so a route test can see what reached the daemon.
        let key = window.unwrap_or_default();
        let setting = ipc::AdjustSetting {
            key,
            label: String::new(),
            now: ipc::SettingValue::Null,
            choices: Vec::new(),
            suggested: None,
            cuts: String::new(),
            saves_share: None,
        };
        Ok(ipc::UsageAdjustments { settings: vec![setting], changes: Vec::new() })
    }

    async fn get_job_timeline(&self, session_id: ipc::SessionId) -> Result<ipc::JobTimeline, Refusal> {
        // The session the route read comes back as the timeline's, so a route test can see what reached the daemon.
        Ok(ipc::JobTimeline {
            session_id: session_id.as_str().to_string(),
            started: String::new(),
            ended: None,
            bucket_seconds: 60,
            total_units: 0.0,
            week_units: 0.0,
            buckets: Vec::new(),
            context: Vec::new(),
            compactions: Vec::new(),
            pauses: Vec::new(),
            peak_context: 0,
            cold_wakes: 0,
            subagent_share: 0.0,
        })
    }

    async fn get_job_time(&self, session_id: ipc::SessionId) -> Result<ipc::JobTime, Refusal> {
        Ok(ipc::JobTime { session_id: session_id.as_str().to_string(), time: None })
    }

    async fn get_lead_picture(&self, _session_id: ipc::SessionId) -> Result<ipc::LeadPicture, Refusal> {
        Err(Refusal::NotFound(ipc::WireError::raised("fleet.no_lead_picture", "a fake shows nothing", crate::tests::shapes::run_id())))
    }

    async fn get_usage_time(
        &self,
        since: Option<String>,
        until: Option<String>,
        slowest: Option<usize>,
    ) -> Result<ipc::UsageTime, Refusal> {
        // The window the route read comes back in the answer, so a route test can see what reached the daemon.
        let said = format!("{}|{}|{}", since.unwrap_or_default(), until.unwrap_or_default(), slowest.map_or(String::new(), |n| n.to_string()));
        Ok(ipc::UsageTime { since: said, until: String::new(), jobs: 0, total: Default::default(), slowest: Vec::new(), usual: Vec::new() })
    }

    async fn get_usage_hours(&self, since: Option<String>, hours: Option<u32>) -> Result<ipc::UsageHours, Refusal> {
        let said = format!("{}|{}", since.unwrap_or_default(), hours.map_or(String::new(), |n| n.to_string()));
        Ok(ipc::UsageHours { since: said, until: String::new(), hours: Vec::new(), builds: Vec::new() })
    }

    async fn get_usage_rules(&self, _since: Option<String>, _until: Option<String>) -> Result<ipc::UsageRules, Refusal> {
        Err(Refusal::Unacceptable(ipc::WireError::raised("fleet.session_unnamed", "a fake watches nothing", crate::tests::shapes::run_id())))
    }

    async fn get_session_loadout(&self, _session_id: ipc::SessionId) -> Result<ipc::SessionLoadout, Refusal> {
        Ok(ipc::SessionLoadout::default())
    }

    async fn get_attachment_history(&self, session_id: ipc::SessionId) -> Result<ipc::AttachmentHistory, Refusal> {
        // One Job's history says where its versions came from, so a route test can read it off the wire.
        if session_id.as_str() != "followed" {
            return Ok(ipc::AttachmentHistory::default());
        }
        let version = |from_message: &str, from_task: Option<&str>| ipc::AttachmentVersion {
            kind: "artifact".into(),
            manifest_id: None,
            target: "sketch:Flow".into(),
            state: ipc::AttachmentState::Standing,
            detail: Default::default(),
            at: ipc::Instant::carried("2026-10-22T09:00:00.000Z"),
            from_message: Some(from_message.into()),
            from_task: from_task.map(str::to_string),
        };
        Ok(ipc::AttachmentHistory { versions: vec![version("m1", Some("t3")), version("m2", None)] })
    }

    async fn read_loadout_item(&self, _asked: ipc::LoadoutItemAsked) -> Result<ipc::LoadoutItemBody, Refusal> {
        Ok(ipc::LoadoutItemBody::NotRead { why: String::from("A fake reads nothing.") })
    }
}

impl FakeDaemon {
    fn started_placed(&self, caller: Option<&crate::Caller>) -> Result<(), Refusal> {
        match caller {
            Some(_) => Ok(()),
            None => Err(Refusal::Unacceptable(ipc::WireError::raised(
                ipc::STARTED_UNPLACED,
                "only a Job's own agent reads or commands the Jobs it started, and this call comes from none",
                crate::tests::shapes::run_id(),
            ))),
        }
    }

    async fn started_child(&self, id: &str) -> ipc::StartedJob {
        let record = self
            .report_session(SessionReport {
                harness: "a-harness".into(),
                session_id: ipc::SessionId::carried(id),
                fact: ipc::SessionFact::TurnCompleted { said: None },
            })
            .await
            .expect("a record");
        ipc::StartedJob::of(&record, ipc::SessionId::carried("a-parent"), None, None)
    }
}
