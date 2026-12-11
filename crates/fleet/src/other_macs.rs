//! His other Macs, through this Mac's Phone Gateway: what Fleet hands the Gateway to send, always cut by
//! [`crate::share`], and what the Gateway hands in from the other Mac, kept with that Mac's id and served
//! beside this Mac's own. `docs/concepts/pocket.md`, *Another Mac*.
//!
//! **A Job held from another Mac is not one of this Mac's Jobs.** Its rows are kept in their own tables, so
//! every read of this Mac's ledger finds none by its id, and an act on one is sent to the Mac that holds it
//! (`crate::mac_acts`); what is said about it is relayed to Bridge and never told to Fleet's own listeners.

use std::collections::BTreeMap;
use std::sync::Arc;

use api::{ActAnswered, ActBegun, ActTurn, OtherMacs, Refusal, Sessions};
use ipc::{
    BugReport, BugReports, Event, JobAct, JobThread, JobThreadRead, MacAct, MacNamed, OpenOtherMacPage, OtherMacBugReports, OtherMacPageOpened, OtherMacEvent, OtherMacProjects,
    OtherMacSessions, ProjectActFromMac, QueuedList, SessionId, SessionList, SessionRecord, SessionRemoved, SessionState, TakeBack, WireError,
};
use serde::Serialize;
use store::{FromMac, KeptFromMac};

use crate::daemon::Fleet;
use crate::session_host::to_other_mac::MOVED_TO_MAC;

const MAC_UNNAMED: &str = "fleet.other_mac_unnamed";
const EVENT_NOT_KEPT: &str = "fleet.other_mac_event_not_kept";
const JOB_NOT_HELD: &str = "fleet.other_mac_job_not_held";
pub const MAC_UNREACHABLE: &str = "fleet.other_mac_unreachable";
pub const MAC_UNREADABLE: &str = "fleet.other_mac_unreadable";

/// Whether `record` passes `list_sessions`' filters, as the ledger's search reads them.
fn listed(record: &SessionRecord, manifest: Option<&str>, text: Option<&str>, state: Option<SessionState>) -> bool {
    if manifest.is_some_and(|manifest| record.manifest_id.as_ref().map(|id| id.as_str()) != Some(manifest)) {
        return false;
    }
    if state.is_some_and(|state| record.state != state) {
        return false;
    }
    let Some(text) = text.map(str::trim).filter(|text| !text.is_empty()) else {
        return true;
    };
    // `#12` and `slot-3` name a pull request and a slot as often as `12` and `3` do.
    let bare = text.trim_start_matches('#').trim_start_matches("slot-");
    let lower = text.to_lowercase();
    let holds = |within: &str| within.to_lowercase().contains(&lower);
    record.id.as_str() == text
        || record.title.as_deref().is_some_and(holds)
        || record.attachments.iter().any(|one| {
            (matches!(one.kind.as_str(), "pr" | "slot") && one.target == bare) || (one.kind == "branch" && holds(&one.target))
        })
}

/// A row of this Mac's as another Mac is sent it. **Its plan goes without `other_macs`**, which names Jobs as
/// this Mac sees them, the receiver's own among them.
pub fn sent_on(mut record: SessionRecord) -> SessionRecord {
    if let Some(plan) = record.plan.as_mut() {
        plan.other_macs.clear();
    }
    record
}

/// Newest seen first, then by id: the order `list_sessions` already uses.
fn in_list_order(sessions: &mut [SessionRecord]) {
    sessions.sort_by(|a, b| b.last_seen_at.as_str().cmp(a.last_seen_at.as_str()).then_with(|| a.id.as_str().cmp(b.id.as_str())));
}

/// Newest `at` first, ties by id: the order `list_bug_reports` already uses.
pub fn in_report_order(reports: &mut [BugReport]) {
    reports.sort_by(|a, b| b.at.as_str().cmp(a.at.as_str()).then_with(|| a.id.cmp(&b.id)));
}

impl Fleet {
    /// Everything of `list` held from his other Macs, read back. **A row a later build cannot read is left
    /// out** rather than failing the list: the next replace from its Mac writes it again.
    pub async fn from_macs<T: serde::de::DeserializeOwned>(&self, list: FromMac, what: &'static str) -> Result<Vec<(KeptFromMac, T)>, Refusal> {
        let kept = self.store().lock().await.held_from_macs(list).map_err(|why| self.ledger_fault(why))?;
        Ok(kept.into_iter().filter_map(|one| ipc::decode(what, one.body.as_bytes()).ok().map(|value| (one, value))).collect())
    }

    /// Every Job row held from his other Macs, each with its Mac.
    pub async fn sessions_from_macs(&self) -> Result<Vec<SessionRecord>, Refusal> {
        let held = self.from_macs::<SessionRecord>(FromMac::Sessions, "a Job row from another Mac").await?;
        Ok(held.into_iter().map(|(kept, mut record)| {
            record.mac = Some(kept.mac);
            record
        }).collect())
    }

    /// Every bug report held from his other Macs, each with its Mac.
    pub async fn bug_reports_from_macs(&self) -> Result<Vec<BugReport>, Refusal> {
        let held = self.from_macs::<BugReport>(FromMac::BugReports, "a bug report from another Mac").await?;
        Ok(held.into_iter().map(|(kept, mut report)| {
            report.mac = Some(kept.mac);
            report
        }).collect())
    }

    /// This Mac's own rows, `list_sessions` built them, with the rows held from his other Macs that pass the
    /// same filters, all in list order.
    pub async fn beside_other_macs(
        &self,
        mut own: Vec<SessionRecord>,
        manifest: Option<&str>,
        text: Option<&str>,
        state: Option<SessionState>,
    ) -> Result<Vec<SessionRecord>, Refusal> {
        let held = self.sessions_from_macs().await?;
        if held.is_empty() {
            return Ok(own);
        }
        // A Job that moved has a row on both Macs: the live one stands, wherever it is.
        let moved = |record: &SessionRecord| record.end_reason.as_deref() == Some(MOVED_TO_MAC);
        own.retain(|mine| !(moved(mine) && held.iter().any(|one| one.id == mine.id)));
        let kept: Vec<SessionId> = own.iter().map(|mine| mine.id.clone()).collect();
        own.extend(held.into_iter().filter(|record| !kept.contains(&record.id) && listed(record, manifest, text, state)));
        in_list_order(&mut own);
        Ok(own)
    }

    /// Whether this Mac holds Job `job` itself: a row of its own that did not move to another Mac.
    pub async fn holds_itself(&self, job: &str) -> bool {
        self.store().lock().await.session(job).ok().flatten().is_some_and(|one| one.end_reason.as_deref() != Some(MOVED_TO_MAC))
    }

    /// The Mac Job `job` is held from. **None where this Mac holds a Job by that id itself**, so another Mac
    /// can never stand in for one of this Mac's Jobs, unless it moved from here to that Mac.
    pub async fn mac_holding(&self, job: &str) -> Option<String> {
        let store = self.store().lock().await;
        if store.session(job).ok().flatten().is_some_and(|one| one.end_reason.as_deref() != Some(MOVED_TO_MAC)) {
            return None;
        }
        let held = store.held_from_macs(FromMac::Sessions).ok()?;
        held.into_iter().find(|one| one.id == job).map(|one| one.mac)
    }

    /// A Job held from Mac `mac`'s thread, read through the link from that Mac's own Fleet. **What it refuses
    /// is passed on as it was said there.**
    pub async fn thread_from_other_mac(&self, mac: &str, read: &JobThreadRead) -> Result<JobThread, Refusal> {
        let mut path = format!("/other_mac/thread?session_id={}", ipc::door::encoded(read.session_id.as_str()));
        for (name, value) in [("before", read.before.clone()), ("limit", read.limit.map(|n| n.to_string())), ("upto", read.upto.clone())] {
            if let Some(value) = value {
                path.push_str(&format!("&{name}={}", ipc::door::encoded(&value)));
            }
        }
        let answered = self.phone_switch()?.read_other_mac(mac, &path).await;
        let (status, bytes) = answered.map_err(|why| Refusal::Fault(WireError::raised(MAC_UNREACHABLE, why, self.run_id())))?;
        if (200..300).contains(&status) {
            return ipc::decode("a Job's thread from another Mac", &bytes).map_err(|why| {
                Refusal::Fault(WireError::raised(MAC_UNREADABLE, format!("Mac {mac} sent a thread this build cannot read: {why}"), self.run_id()))
            });
        }
        Err(self.refusal_passed_on(mac, status, &bytes))
    }

    /// What Mac `mac` refused with, `status` and `bytes`, said again as it said it, with the status kept.
    pub fn refusal_passed_on(&self, mac: &str, status: u16, bytes: &[u8]) -> Refusal {
        let said: Option<WireError> = ipc::decode("a refusal from another Mac", bytes).ok();
        let (code, message) = match said {
            Some(said) => (said.code, said.message),
            None => (MAC_UNREADABLE.to_string(), format!("Mac {mac} answered {status}.")),
        };
        let error = WireError::raised(code, message, self.run_id());
        match status {
            404 => Refusal::NotFound(error),
            409 => Refusal::IllegalMove(error),
            422 => Refusal::Unacceptable(error),
            _ => Refusal::Fault(error),
        }
    }

    /// The Mac a call from the Gateway names. A blank one is refused, since every row is kept under it.
    pub fn mac_named(&self, mac: &str) -> Result<String, Refusal> {
        let mac = mac.trim();
        if mac.is_empty() {
            return Err(Refusal::Unacceptable(WireError::raised(MAC_UNNAMED, "A Mac to keep it under is needed.", self.run_id())));
        }
        Ok(mac.to_string())
    }

    pub fn encoded<T: Serialize>(&self, value: &T) -> Result<String, Refusal> {
        ipc::encode(value).map_err(|why| Refusal::Fault(WireError::raised(MAC_UNREADABLE, why.to_string(), self.run_id())))
    }

    /// Every report this Mac and his other Macs hold, to Bridge whole, in list order.
    async fn every_bug_report_relayed(&self) -> Result<(), Refusal> {
        let mut reports = self.bug_reports_listed().await?.reports;
        in_report_order(&mut reports);
        self.events().relay(Event::BugReportsChanged(BugReports { reports }));
        Ok(())
    }

    async fn reports_held(&self, mac: &str, reports: Vec<BugReport>) -> Result<(), Refusal> {
        let rows = reports
            .into_iter()
            .map(|mut report| {
                report.mac = Some(mac.to_string());
                Ok((report.id.clone(), self.encoded(&report)?))
            })
            .collect::<Result<BTreeMap<String, String>, Refusal>>()?;
        // **A list the same as the one held is not relayed**: the relay crosses back to the Mac that sent it, which
        // holds it and relays it again, so the two Macs passed one list between them a thousand times a minute.
        let moved = {
            let mut store = self.store().lock().await;
            let held: BTreeMap<String, String> = store
                .held_from_macs(FromMac::BugReports)
                .map_err(|why| self.ledger_fault(why))?
                .into_iter()
                .filter(|one| one.mac == mac)
                .map(|one| (one.id, one.body))
                .collect();
            let moved = held != rows;
            if moved {
                let rows: Vec<(String, String)> = rows.into_iter().collect();
                store.replace_from_mac(FromMac::BugReports, mac, &rows).map_err(|why| self.ledger_fault(why))?;
            }
            moved
        };
        if moved {
            self.every_bug_report_relayed().await?;
        }
        Ok(())
    }

    /// `session.removed` for each row held from another Mac that went, to Bridge alone.
    fn relay_removed(&self, gone: Vec<String>) {
        self.calls_forgotten(&gone);
        for id in gone {
            self.events().relay(Event::SessionRemoved(SessionRemoved { session_id: SessionId::carried(id) }));
        }
    }

    /// The rows held from Mac `mac`, by id.
    async fn sessions_held_from(&self, mac: &str) -> Result<BTreeMap<String, SessionRecord>, Refusal> {
        let held = self.sessions_from_macs().await?;
        Ok(held.into_iter().filter(|one| one.mac.as_deref() == Some(mac)).map(|one| (one.id.as_str().to_string(), one)).collect())
    }

    /// The rows of Jobs this Mac started on Mac `mac` that it has not yet spoken of, taken.
    fn started_there_taken(&self, mac: &str) -> Vec<SessionRecord> {
        let mut started = self.phone_held().started_there.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let ids: Vec<(String, String)> = started.keys().filter(|(on, _)| on == mac).cloned().collect();
        ids.iter().filter_map(|key| started.remove(key)).collect()
    }
}

impl OtherMacs for Fleet {
    async fn share_sessions(&self) -> Result<SessionList, Refusal> {
        let listed = self.list_sessions(None, None, None).await?;
        let mut sessions = Vec::new();
        // A row held from another Mac never goes back out, whatever its project here says, nor one that moved there.
        for record in listed.sessions.into_iter().filter(|one| one.mac.is_none() && one.end_reason.as_deref() != Some(MOVED_TO_MAC)) {
            let job = record.id.clone();
            if let Some(crossing) = self.of_job_for_other_mac(&job, record).await {
                sessions.push(sent_on(crossing.sent()));
            }
        }
        Ok(SessionList { sessions })
    }

    async fn share_preview_offers(&self) -> Result<ipc::PreviewOffers, Refusal> {
        Ok(self.preview_offers_for_other_mac(self.preview_offers_read().await).sent())
    }

    async fn share_projects(&self) -> Result<ipc::Projects, Refusal> {
        let own = api::Projects::list_projects(self).await?;
        Ok(self.with_first_mates(self.projects_for_other_mac(own)).await.sent())
    }

    async fn job_for_phone(&self, job: &str) -> bool {
        Fleet::job_for_phone(self, job).await
    }

    async fn run_for_phone(&self, run_id: &str) -> bool {
        Fleet::run_for_phone(self, run_id).await
    }

    async fn event_for_phone(&self, event: ipc::Event) -> Option<ipc::Event> {
        Fleet::event_for_phone(self, event).await
    }

    async fn start_from_phone(&self, start: &ipc::StartSession) -> Result<(), Refusal> {
        Fleet::start_from_phone(self, start).await
    }

    async fn projects_for_phone(&self, projects: ipc::Projects) -> ipc::Projects {
        Fleet::projects_for_phone(self, projects).await
    }

    async fn project_for_phone(&self, project: &str) -> bool {
        self.project_shared(project)
    }

    async fn manifests_for_phone(&self, manifests: Vec<ipc::ManifestSummary>) -> Vec<ipc::ManifestSummary> {
        Fleet::manifests_for_phone(self, manifests).await
    }

    async fn project_act_from_mac(&self, sent: ProjectActFromMac) -> Result<ipc::Projects, Refusal> {
        self.project_act_run(sent).await
    }

    async fn share_bug_reports(&self) -> Result<BugReports, Refusal> {
        let mut own = self.bug_reports_listed().await?;
        own.reports.retain(|one| one.mac.is_none());
        Ok(self.bug_reports_for_other_mac(own).await.sent())
    }

    async fn begin_act_from_mac(&self, mac: String, sent: &MacAct) -> Result<ActBegun, Refusal> {
        self.act_from_mac_begun(mac, sent).await
    }

    async fn finish_act_from_mac(&self, turn: ActTurn, status: u16, body: &[u8]) {
        self.act_from_mac_ran(turn, status, body).await
    }

    async fn mac_holding_job(&self, job: &str) -> Option<String> {
        self.mac_holding_for_act(job).await
    }

    async fn mac_holding_pull(&self, repository: &str, number: u64) -> Option<(String, SessionId)> {
        self.pull_held_by_other_mac(repository, number).await
    }

    async fn mac_holding_check_card(&self, repository: &str, number: u64) -> Option<(String, SessionId)> {
        self.check_card_held_by_other_mac(repository, number).await
    }

    async fn ready_in_this_build(&self, mac: &str, asked: &ipc::AnswerReadyToTry) -> Result<bool, Refusal> {
        self.ready_in_build_here(mac, asked).await
    }

    async fn ready_tried_in_slot(&self, asked: &ipc::AnswerReadyToTry) -> Result<(), Refusal> {
        self.ready_tried_in_slot_here(asked).await
    }

    async fn act_on_other_mac(self: Arc<Self>, mac: String, act: JobAct) -> Result<ActAnswered, Refusal> {
        self.acted_on_other_mac(mac, act).await
    }

    async fn list_queued(&self, mac: Option<String>) -> Result<QueuedList, Refusal> {
        self.queued_listed(mac.as_deref()).await
    }

    async fn take_back_queued(&self, take: TakeBack) -> Result<QueuedList, Refusal> {
        self.queued_taken_back(take).await
    }

    async fn share_event(&self, event: Event) -> Option<Event> {
        match self.event_for_other_mac(event).await?.sent() {
            // The Mac it moved to holds it live, and this row ending it here would stand over that one.
            Event::SessionChanged(record) if record.end_reason.as_deref() == Some(MOVED_TO_MAC) => None,
            Event::SessionChanged(record) => Some(Event::SessionChanged(sent_on(record))),
            other => Some(other),
        }
    }

    async fn share_first_mate_acts(&self, project: String, since: Option<String>) -> Result<ipc::FirstMateActs, Refusal> {
        self.first_mate_record_shared(&project)?;
        self.first_mate_acts_listed(project, since).await
    }

    async fn undo_first_mate_act_from_mac(self: Arc<Self>, sent: ipc::FirstMateUndoFromMac) -> Result<ipc::FirstMateAct, Refusal> {
        self.first_mate_record_shared(&sent.project)?;
        self.first_mate_act_reversed(sent.project, sent.act, sent.undo).await
    }

    async fn share_job_thread(self: Arc<Self>, read: JobThreadRead) -> Result<JobThread, Refusal> {
        self.act_from_other_mac(&read.session_id).await?;
        self.job_thread_served(read).await
    }

    async fn share_job_session(self: Arc<Self>, job: SessionId, window: Option<ipc::SessionWindow>) -> Result<ipc::SessionThread, Refusal> {
        self.job_session_shared(job, window).await
    }

    async fn share_job_artifacts(&self, job: SessionId) -> Result<Vec<ipc::JobArtifact>, Refusal> {
        self.job_artifacts_shared(&job).await
    }

    async fn share_job_artifact_page(&self, job: SessionId, artifact: String, revision: Option<u32>, host_kit: bool) -> Result<ipc::ArtifactPageShared, Refusal> {
        self.job_artifact_page_shared(&job, &artifact, revision, host_kit).await
    }

    async fn share_job_margin(&self, get: ipc::GetMarginThreads) -> Result<ipc::MarginThreads, Refusal> {
        self.job_margin_shared(get).await
    }

    async fn share_job_page(&self, job: SessionId, port: u16) -> Result<(), Refusal> {
        self.job_page_shared(job, port).await
    }

    async fn open_other_mac_page(&self, open: OpenOtherMacPage) -> Result<OtherMacPageOpened, Refusal> {
        self.other_mac_page_opened(open).await
    }

    async fn share_job_terminal(self: Arc<Self>, asked: ipc::TerminalFromMac) -> Result<api::TerminalShared, Refusal> {
        self.job_terminal_shared(asked).await
    }

    async fn share_job_terminal_output(&self, which: ipc::TerminalOfJob) -> Result<api::ObservedSessionRun, Refusal> {
        self.job_terminal_output_shared(which).await
    }

    async fn hold_other_mac_sessions(&self, held: OtherMacSessions) -> Result<MacNamed, Refusal> {
        let mac = self.mac_named(&held.mac)?;
        let before = self.sessions_held_from(&mac).await?;
        let mut rows: Vec<SessionRecord> = held
            .sessions
            .into_iter()
            .map(|mut record| {
                record.mac = Some(mac.clone());
                record
            })
            .collect();
        let mut store = self.store().lock().await;
        // A Job this Mac just started there outlasts one list that leaves it out, which may have been read before
        // the start. Any list after this one was read after it.
        let ahead: Vec<SessionRecord> =
            self.started_there_taken(&mac).into_iter().filter(|one| !rows.iter().any(|row| row.id == one.id)).collect();
        rows.extend(ahead);
        let kept = rows.iter().map(|one| Ok((one.id.as_str().to_string(), self.encoded(one)?))).collect::<Result<Vec<_>, Refusal>>()?;
        store.replace_from_mac(FromMac::Sessions, &mac, &kept).map_err(|why| self.ledger_fault(why))?;
        drop(store);
        let mut left_out = Vec::new();
        for id in before.keys().filter(|id| !rows.iter().any(|one| one.id.as_str() == id.as_str())) {
            // An echo of this Mac's own Job, kept before echoes were turned away, goes quietly: Bridge's row is ours.
            if !self.holds_itself(id).await {
                left_out.push(id.clone());
            }
        }
        self.relay_removed(left_out);
        // A row that is as it was is no news, so a Mac waking after a sleep rings for what changed while it slept.
        let changed: Vec<SessionRecord> = rows.into_iter().filter(|record| before.get(record.id.as_str()) != Some(record)).collect();
        self.calls_heard_from_mac(&changed, before.is_empty());
        for record in changed {
            self.events().relay(Event::SessionChanged(record));
        }
        Ok(MacNamed { mac })
    }

    async fn hold_other_mac_projects(self: Arc<Self>, held: OtherMacProjects) -> Result<MacNamed, Refusal> {
        let mac = self.mac_named(&held.mac)?;
        self.copies_replaced(&mac, held.projects).await?;
        self.project_acts_flushing(&mac).await;
        Ok(MacNamed { mac })
    }

    async fn share_kit(&self, mac: Option<String>) -> Result<ipc::KitOffer, Refusal> {
        self.kit_offered(mac.as_deref()).await
    }

    async fn hold_other_mac_kit(self: Arc<Self>, held: ipc::OtherMacKit) -> Result<MacNamed, Refusal> {
        self.kit_held(held).await
    }

    async fn share_home_layout(&self) -> Result<ipc::HomeLayout, Refusal> {
        Ok(self.home_layout_shared())
    }

    async fn hold_other_mac_home_layout(&self, held: ipc::OtherMacHomeLayout) -> Result<MacNamed, Refusal> {
        self.home_layout_held(held).await
    }

    async fn kit_settle_from_mac(&self, mac: String, settled: ipc::KitSettled) -> Result<(), Refusal> {
        self.kit_settle_held(mac, settled).await
    }

    async fn hold_other_mac_bug_reports(&self, held: OtherMacBugReports) -> Result<MacNamed, Refusal> {
        let mac = self.mac_named(&held.mac)?;
        self.reports_held(&mac, held.reports).await?;
        Ok(MacNamed { mac })
    }

    async fn hold_other_mac_preview_offers(self: Arc<Self>, held: ipc::OtherMacPreviewOffers) -> Result<MacNamed, Refusal> {
        let mac = self.mac_named(&held.mac)?;
        self.preview_offers_held(&mac, held.offers).await?;
        Ok(MacNamed { mac })
    }

    async fn hold_other_mac_event(self: Arc<Self>, crossed: OtherMacEvent) -> Result<MacNamed, Refusal> {
        let mac = self.mac_named(&crossed.mac)?;
        let job = match &crossed.event {
            // A row that Mac holds from another, this one among them, is not its to share: a build from before
            // `share_event` turned them away echoes them back. Taken, and nothing done.
            Event::SessionChanged(record) if record.mac.is_some() => return Ok(MacNamed { mac }),
            Event::SessionChanged(record) => {
                let mut record = record.clone();
                record.mac = Some(mac.clone());
                self.phone_held()
                    .started_there
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .remove(&(mac.clone(), record.id.as_str().to_string()));
                let before = self.sessions_held_from(&mac).await?;
                if before.get(record.id.as_str()) != Some(&record) {
                    let body = self.encoded(&record)?;
                    let kept = self.store().lock().await.keep_from_mac(FromMac::Sessions, &mac, record.id.as_str(), &body);
                    kept.map_err(|why| self.ledger_fault(why))?;
                    self.calls_heard_from_mac(std::slice::from_ref(&record), false);
                    self.events().relay(Event::SessionChanged(record));
                }
                return Ok(MacNamed { mac });
            }
            Event::BugReportsChanged(reports) => {
                self.reports_held(&mac, reports.reports.clone()).await?;
                return Ok(MacNamed { mac });
            }
            // The list it carries is what that Mac shares now, so it is the copy. A Mac that has spoken is awake,
            // so what was queued for it goes now.
            Event::ProjectsChanged(projects) => {
                self.copies_replaced(&mac, projects.projects.clone()).await?;
                self.project_acts_flushing(&mac).await;
                return Ok(MacNamed { mac });
            }
            // The ready offers it shares now. **Held, and never sent on to a third Mac or to Bridge as they came**:
            // `preview_offers_held` publishes what this Mac makes of them beside its own.
            Event::PreviewOffersChanged(offers) => {
                self.preview_offers_held(&mac, offers.offers.clone()).await?;
                return Ok(MacNamed { mac });
            }
            Event::SessionRow(row) => row.session_id.clone(),
            Event::SessionSubagent(subagent) => subagent.session_id.clone(),
            Event::JobThreadTail(tail) => tail.session_id.clone(),
            Event::JobThreadChanged(changed) => changed.session_id.clone(),
            other => {
                return Err(Refusal::Unacceptable(WireError::raised(
                    EVENT_NOT_KEPT,
                    format!("A {} event is not kept from another Mac.", other.kind()),
                    self.run_id(),
                )));
            }
        };
        if !self.sessions_held_from(&mac).await?.contains_key(job.as_str()) {
            return Err(Refusal::NotFound(WireError::raised(
                JOB_NOT_HELD,
                format!("Mac {mac} shares no Job named {}.", job.as_str()),
                self.run_id(),
            )));
        }
        let mut event = crossed.event;
        if let Event::JobThreadTail(tail) = &mut event {
            self.ready_cards_restamped(&mut tail.items);
        }
        self.events().relay(event);
        Ok(MacNamed { mac })
    }

    async fn message_from_mac(self: Arc<Self>, mac: String, message: ipc::JobMessage) -> Result<(), Refusal> {
        let mac = self.mac_named(&mac)?;
        self.message_from_mac_delivered(mac, message).await
    }

    async fn hold_refresh_claim(&self, mac: String, sent: ipc::RefreshClaimSent) -> Result<(), Refusal> {
        self.refresh_claim_held(mac, sent).await
    }

    async fn forget_other_mac(&self, named: MacNamed) -> Result<MacNamed, Refusal> {
        let mac = self.mac_named(&named.mac)?;
        let before = self.sessions_held_from(&mac).await?;
        self.store().lock().await.forget_mac(&mac).map_err(|why| self.ledger_fault(why))?;
        self.started_there_taken(&mac);
        self.relay_removed(before.into_keys().collect());
        self.every_bug_report_relayed().await?;
        self.projects_relayed().await?;
        // Its offers are gone with it: the file and the answer drop them now, and the sweep asks for the check.
        self.preview_moved().await;
        Ok(MacNamed { mac })
    }

    async fn hold_mac_claims(&self, claims: ipc::MacClaimsWaiting) -> Result<ipc::MacClaimsWaiting, Refusal> {
        self.calls_claimed(claims.claims.clone());
        Ok(claims)
    }

    async fn move_job_to_mac(self: Arc<Self>, asked: ipc::MoveJobToMac) -> Result<SessionRecord, Refusal> {
        self.job_moved_to_mac(asked).await
    }

    async fn move_from_mac(self: Arc<Self>, mac: String, job: SessionId) -> Result<SessionRecord, Refusal> {
        self.job_moved_from_mac(mac, job).await
    }

    async fn arrive_from_mac(self: Arc<Self>, mac: String, job: ipc::ArrivingJob) -> Result<SessionRecord, Refusal> {
        self.arrived_from(mac, job).await
    }

    async fn move_settled_from_mac(self: Arc<Self>, mac: String, settled: ipc::MoveSettled) -> Result<(), Refusal> {
        self.move_settled_from(mac, settled).await
    }

    async fn note_from_mac(self: Arc<Self>, mac: String, note: ipc::NoteFromMac) -> Result<ipc::NoteTaken, Refusal> {
        self.note_from_mac_held(mac, note).await
    }

    async fn note_back_from_mac(self: Arc<Self>, mac: String, back: ipc::NoteBack) -> Result<(), Refusal> {
        self.note_back_held(mac, back).await
    }

    async fn share_job_conversation(&self, mac: String, job: SessionId, from: u64) -> Result<Vec<u8>, Refusal> {
        self.conversation_shared(mac, job, from).await
    }
}
