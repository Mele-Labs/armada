//! What may leave this Mac for his other Macs, and what an act from one may reach. `docs/concepts/project.md`,
//! *Sharing with his other Macs*.
//!
//! **One gate.** Anything sent to another Mac is a [`Crosses`], and only this module makes one. It reads the
//! Job's project, and that project's switch, at the moment of sending, so a project turned off stops what it
//! held at once and the other Mac is never sent private work to hide.
//!
//! **A Job in an unshared project and a Job in none are one case**: nothing of either leaves, and an act on
//! either is answered as an act on a Job that does not exist.
//!
//! **The phone is ruled here too** (his ruling of 12 Nov, *Two Macs as one Armada*): it sees a Job in
//! a shared project, and a Job held from another Mac, which only a shared one is. `api::phone_share` puts every
//! route the Phone Gateway calls through these.

use api::Refusal;
use core_model::ScopeId;
use ipc::{BugReports, Event, ManifestSummary, ProjectAct, Projects, SessionId, StartSession, WireError};
use store::LOOSE_PROJECT;

use crate::daemon::Fleet;
use crate::projects::{NO_SUCH_PROJECT, NO_SUCH_ROW};
use crate::session_host::NO_SUCH_SESSION;

/// Whether the request being answered came from his phone or another of his Macs, which reach only a Job in a
/// shared project.
pub fn from_phone_or_other_mac() -> bool {
    api::via().is_some_and(|via| [api::PHONE, api::MAC].contains(&via.as_wire()))
}

/// Something the share filter let through to another Mac. **Made only here**, so a link that sends only these
/// cannot send what the filter did not see.
#[derive(Debug)]
pub struct Crosses<T>(T);

impl<T> Crosses<T> {
    /// What crosses.
    pub fn get(&self) -> &T {
        &self.0
    }

    /// What crosses, taken to be sent.
    pub fn sent(self) -> T {
        self.0
    }
}

impl Fleet {
    /// Whether project `id` is shared with his other Macs: its file read, and the switch on.
    pub fn project_shared(&self, id: &str) -> bool {
        ScopeId::new(id).ok().and_then(|scope| self.projects_held().get(&scope).map(|one| one.shared_with_macs())).unwrap_or(false)
    }

    /// Whether Job `job` is in a shared project. A Job in none, and a Job this Fleet does not hold, is not. **A
    /// project held as a copy of another Mac's is shared**, since only a shared one is copied: a Job moved here
    /// in it is still the other Mac's to see.
    pub async fn job_shared(&self, job: &str) -> bool {
        match self.project_of_job(job).await {
            Some(project) if self.project_own(&project) => self.project_shared(&project),
            Some(project) => self.copy_held(&project, None).await,
            None => false,
        }
    }

    /// Whether project `id` is one of this Mac's own, shared or not.
    pub fn project_own(&self, id: &str) -> bool {
        ScopeId::new(id).ok().is_some_and(|scope| self.projects_held().get(&scope).is_some())
    }

    /// Whether this Mac holds a copy of another Mac's project `id`, and where `manifest` is named, one with that
    /// repository among its members.
    pub async fn copy_held(&self, id: &str, manifest: Option<&str>) -> bool {
        self.copies_held().await.unwrap_or_default().iter().any(|copy| {
            copy.id == id && manifest.is_none_or(|manifest| copy.members.iter().any(|member| member.manifest_id.as_str() == manifest))
        })
    }

    /// A Job's row, its thread, its live changes, its documents, sketches and shown files: `item`, where
    /// Job `job` is in a shared project.
    pub async fn of_job_for_other_mac<T>(&self, job: &SessionId, item: T) -> Option<Crosses<T>> {
        self.job_shared(job.as_str()).await.then_some(Crosses(item))
    }

    /// `event`, where it may be sent to another Mac whole or cut to what is shared. **Every kind is ruled on
    /// here by name**, so a new kind does not build until someone says whether it crosses. A kind that is
    /// not about one Job, or is about this Mac (its servers, repositories, settings, mods, plan
    /// and terminals), stays.
    pub async fn event_for_other_mac(&self, event: Event) -> Option<Crosses<Event>> {
        let job = match &event {
            Event::SessionChanged(record) => record.id.clone(),
            Event::SessionRow(row) => row.session_id.clone(),
            Event::SessionSubagent(subagent) => subagent.session_id.clone(),
            Event::JobThreadTail(tail) => tail.session_id.clone(),
            Event::JobThreadChanged(changed) => changed.session_id.clone(),
            Event::ProjectsChanged(projects) => {
                let shared = self.with_first_mates(self.projects_for_other_mac(projects.clone())).await;
                return Some(Crosses(Event::ProjectsChanged(shared.sent())));
            }
            Event::PreviewOffersChanged(offers) => {
                return Some(Crosses(Event::PreviewOffersChanged(self.preview_offers_cut(offers.clone()))));
            }
            // Carries nothing: a linked Mac reads `share_kit` again, which is cut by `kit_for_other_mac`.
            Event::KitChanged(_) => return Some(Crosses(event)),
            // Carries nothing: a linked Mac reads `share_home_layout` again.
            Event::HomeLayoutChanged(_) => return Some(Crosses(event)),
            Event::BugReportsChanged(reports) => {
                return Some(Crosses(Event::BugReportsChanged(self.bug_reports_for_other_mac(reports.clone()).await.sent())));
            }
            // Only ever says a row held from another Mac went, and what another Mac shared never goes back out.
            Event::SessionRemoved(_) => return None,
            // For you is read off this Mac's own store, by `get_for_you`, which no other Mac relays.
            Event::SessionForYou(_) => return None,
            Event::ManifestReread(_)
            | Event::CheckoutRunFinished(_)
            | Event::ServerStarting(_)
            | Event::ServerServing(_)
            | Event::ServerExited(_)
            | Event::AppRunChanged(_)
            | Event::RepositoriesChanged(_)
            | Event::MergeLinesChanged(_)
            | Event::MergeLineViewChanged(_)
            | Event::WriteClashesChanged(_)
            | Event::BuildNotesChanged(_)
            | Event::SessionAside(_)
            | Event::SessionStory(_)
            | Event::JobMapChanged(_)
            | Event::CallsChanged(_)
            | Event::ModsChanged(_)
            | Event::SettingsChanged(_)
            | Event::VitalsChanged(_)
            | Event::StudioChanged(_)
            | Event::StudioDeleted(_)
            | Event::StudioJobActed(_)
            | Event::WordsSent(_)
            | Event::TerminalOpened(_)
            | Event::TerminalExited(_)
            | Event::TerminalShown(_)
            | Event::BrowserRequest(_)
            | Event::BrowserAskAnswered(_)
            | Event::AutopilotChanged(_)
            | Event::AutopilotDecisionsChanged(_)
            | Event::PlanUsageChanged(_)
            | Event::ModelDownshiftChanged(_)
            | Event::AgentSignInChanged(_)
            | Event::HarnessSetupChanged(_)
            | Event::ReviewRunChanged { .. }
            | Event::ReviewListsChanged(_)
            | Event::ReviewWalkChanged { .. }
            | Event::WatchesChanged(_)
            | Event::GraphsChanged(_)
            | Event::JobLifecyclesChanged(_)
            | Event::KeepDraftsChanged(_)
            | Event::FleetAsksChanged
            | Event::TimelineAppended(_)
            | Event::LibrarianStep(_)
            | Event::NoteClaimed(_)
            | Event::QueuedChanged(_)
            | Event::ActFailed(_) => return None,
        };
        // A Job that moved away is still in its shared project here, but what is relayed of it now is the other
        // Mac's own news: sent back, the two Macs echo it, and every old row stands over the new for good.
        if !self.holds_itself(job.as_str()).await {
            return None;
        }
        self.of_job_for_other_mac(&job, event).await
    }

    /// An act from another Mac on Job `job` (a message, an answer, an approval, a stop, a merge) goes on only
    /// where the Job is in a shared project. **Otherwise it is refused exactly as an act on a Job this Fleet
    /// does not hold**, so the refusal does not say the Job is here.
    pub async fn act_from_other_mac(&self, job: &SessionId) -> Result<(), Refusal> {
        if self.job_shared(job.as_str()).await {
            return Ok(());
        }
        Err(Refusal::NotFound(WireError::raised(NO_SUCH_SESSION, format!("No Job has the id {}.", job.as_str()), self.run_id())))
    }

    /// A Job started from another Mac goes only into a shared project. An unshared project, one he does not
    /// have, and none at all are refused alike, so the refusal names no project of this Mac.
    pub fn start_from_other_mac(&self, project: Option<&str>) -> Result<(), Refusal> {
        self.start_in_shared(project, "a Job started from another Mac needs a project")
    }

    fn start_in_shared(&self, project: Option<&str>, none_said: &str) -> Result<(), Refusal> {
        match project {
            Some(id) if self.project_shared(id) => Ok(()),
            Some(id) => Err(Refusal::NotFound(WireError::raised(NO_SUCH_PROJECT, format!("there is no project {id}"), self.run_id()))),
            None => Err(Refusal::NotFound(WireError::raised(NO_SUCH_PROJECT, none_said, self.run_id()))),
        }
    }

    /// Whether the phone sees Job `job`: one of this Mac's in a shared project or in none, or one held from another
    /// Mac. **A Job in no project shows under All** (15 Nov): almost every Job starts in none, so without it the
    /// phone listed nothing. Another Mac still sees only [`Fleet::job_shared`].
    pub async fn job_for_phone(&self, job: &str) -> bool {
        self.mac_holding(job).await.is_some() || self.project_of_job(job).await.is_none() || self.job_shared(job).await
    }

    /// Whether the phone sees terminal run `run_id`: one of a Job it sees. A run of no Job, and one this Fleet does
    /// not hold, is not.
    pub async fn run_for_phone(&self, run_id: &str) -> bool {
        if self.run_held_from_other_mac(run_id) {
            return true;
        }
        match self.session_runs().job_of(run_id) {
            Some(job) => self.job_for_phone(&job).await,
            None => false,
        }
    }

    /// `event`, where the phone is sent it. **Only the kinds the phone reads are ruled on**, and every other kind
    /// stays, so a new kind reaches the phone only once someone names it here.
    pub async fn event_for_phone(&self, event: Event) -> Option<Event> {
        let seen = match &event {
            Event::SessionChanged(record) => self.job_for_phone(record.id.as_str()).await,
            // Only acts waiting for another Mac, which holds nothing but what it shared.
            Event::QueuedChanged(_) => true,
            // Names no Job: the phone reads To review again, which is cut to what it sees.
            Event::FleetAsksChanged => true,
            _ => false,
        };
        seen.then_some(event)
    }

    /// A Job the phone starts here goes only into a shared project, and a fork only from a Job it sees. Refused
    /// as [`Fleet::start_from_other_mac`] and [`Fleet::act_from_other_mac`] refuse, so nothing private is named.
    pub async fn start_from_phone(&self, start: &StartSession) -> Result<(), Refusal> {
        if let Some(fork) = &start.fork {
            if !self.job_for_phone(fork.session_id.as_str()).await {
                let said = format!("No Job has the id {}.", fork.session_id.as_str());
                return Err(Refusal::NotFound(WireError::raised(NO_SUCH_SESSION, said, self.run_id())));
            }
        }
        self.start_in_shared(start.project.as_deref(), "a Job started from the phone needs a project")
    }

    /// The projects the phone is named: this Mac's shared ones and the copies held from another Mac.
    pub async fn projects_for_phone(&self, projects: Projects) -> Projects {
        let seen = projects
            .projects
            .into_iter()
            .filter(|one| one.mac.is_some() || (one.unread.is_none() && self.project_shared(&one.id)))
            .collect();
        Projects { projects: seen, loose: Vec::new(), left_out: Vec::new(), left_behind: Vec::new() }
    }

    /// The repositories the phone is named: those in a project it sees.
    pub async fn manifests_for_phone(&self, manifests: Vec<ManifestSummary>) -> Vec<ManifestSummary> {
        let mut seen = Vec::with_capacity(manifests.len());
        for manifest in manifests {
            if self.manifest_for_phone(manifest.id.as_str()).await {
                seen.push(manifest);
            }
        }
        seen
    }

    async fn manifest_for_phone(&self, manifest: &str) -> bool {
        let held = self.projects_held();
        let own = held.running().any(|one| one.shared_with_macs() && one.members().iter().any(|member| member.repository().as_str() == manifest));
        own || self.copies_held().await.unwrap_or_default().iter().any(|copy| copy.members.iter().any(|member| member.manifest_id.as_str() == manifest))
    }

    /// A message from Job `from` to a Job on another Mac leaves only where `from` is in a shared project. The
    /// receiving Mac answers for its own Job as [`Fleet::act_from_other_mac`] does, so both must be shared.
    pub async fn message_to_other_mac<T>(&self, from: &SessionId, message: T) -> Option<Crosses<T>> {
        self.of_job_for_other_mac(from, message).await
    }

    /// The bug reports filed by Jobs in shared projects. **A report's text can quote private work**, so it
    /// follows its Job, and one filed by no Job stays.
    pub async fn bug_reports_for_other_mac(&self, reports: BugReports) -> Crosses<BugReports> {
        let mut kept = Vec::with_capacity(reports.reports.len());
        for report in reports.reports {
            // One held from another Mac is that Mac's to share, and never goes back out.
            if report.mac.is_none() && self.job_shared(&report.session_id).await {
                kept.push(report);
            }
        }
        Crosses(BugReports { reports: kept })
    }

    /// This Mac's own ready offers, pushed to origin, which another Mac's preview may merge.
    pub fn preview_offers_for_other_mac(&self, offers: ipc::PreviewOffers) -> Crosses<ipc::PreviewOffers> {
        Crosses(self.preview_offers_cut(offers))
    }

    /// The projects named to another Mac: the shared ones, with their tasks. Tasks in no project and files that
    /// would not read stay, **and so does a copy held from another Mac**, which never goes on to a third.
    /// This Mac's Kit as it leaves: `crate::kit_link` offers only the kinds and items switched on, and **a piece
    /// whose name or text carries a credential is taken out here** whatever it was offered with.
    pub fn kit_for_other_mac(&self, mut offer: ipc::KitOffer) -> Crosses<ipc::KitOffer> {
        offer.pieces.retain(|piece| {
            std::iter::once(piece.name.as_str()).chain(piece.files.values().map(String::as_str)).all(|text| crate::home::secrets::leak(text).is_none())
        });
        Crosses(offer)
    }

    /// `shared` with each project's first mate contract on it, where one is saved: one contract per project, read on the
    /// other Mac from its copy (*Two Macs*, 3 Dec). Only a project the filter let through carries one.
    pub async fn with_first_mates(&self, shared: Crosses<Projects>) -> Crosses<Projects> {
        let mut projects = shared.sent();
        for project in &mut projects.projects {
            let saved = self.store().lock().await.first_mate(&project.id).ok().flatten().is_some();
            if saved {
                project.first_mate = self.first_mate_of(&project.id).await.ok().map(Box::new);
            }
        }
        Crosses(projects)
    }

    pub fn projects_for_other_mac(&self, projects: Projects) -> Crosses<Projects> {
        let shared = projects
            .projects
            .into_iter()
            .filter(|one| one.mac.is_none() && one.unread.is_none() && self.project_shared(&one.id))
            .collect();
        Crosses(Projects { projects: shared, loose: Vec::new(), left_out: Vec::new(), left_behind: Vec::new() })
    }

    /// A read of a project's first mate Record, or an Undo on it, from another Mac goes on only where the project is
    /// this Mac's own and shared. **Otherwise it is refused exactly as for a project that does not exist.**
    pub fn first_mate_record_shared(&self, project: &str) -> Result<(), Refusal> {
        match self.project_shared(project) {
            true => Ok(()),
            false => Err(Refusal::NotFound(WireError::raised(NO_SUCH_PROJECT, format!("there is no project {project}"), self.run_id()))),
        }
    }

    /// A task act from another Mac goes on only where its row, or its project, is in a shared project of this
    /// Mac. **Otherwise it is refused exactly as the act is on a row or a project that does not exist**, so the
    /// refusal does not say the row is here. A row moves only into another shared project.
    pub async fn act_on_project_from_other_mac(&self, act: &ProjectAct) -> Result<(), Refusal> {
        let no_project = |said: String| Refusal::NotFound(WireError::raised(NO_SUCH_PROJECT, said, self.run_id()));
        let project_shared = |project: Option<&str>| match project.filter(|one| !one.is_empty()) {
            Some(id) if self.project_shared(id) => Ok(()),
            Some(id) => Err(no_project(format!("there is no project {id}"))),
            None => Err(no_project(String::from("a task added from another Mac needs a project"))),
        };
        let kept = self.store().lock().await.projects().map_err(|why| self.ledger_fault(why))?;
        let row_shared = |row: &str| {
            let (project, _) = self.row_in(&kept, row)?;
            match project != LOOSE_PROJECT && self.project_shared(project) {
                true => Ok(()),
                false => Err(Refusal::NotFound(WireError::raised(NO_SUCH_ROW, format!("there is no row {row}"), self.run_id()))),
            }
        };
        match act {
            ProjectAct::AddProjectTask { task, .. } => project_shared(task.project.as_deref()),
            ProjectAct::LinkProjectIssue { link } => project_shared(link.project.as_deref()),
            // A merge is for projects this Mac shares: the one it keeps, and the one it gives up.
            ProjectAct::Absorb { kept, .. } => project_shared(Some(kept)),
            ProjectAct::GiveUp { gone, .. } => project_shared(Some(gone)),
            ProjectAct::DeleteProject { project }
            | ProjectAct::SaveFirstMate { project, .. }
            | ProjectAct::WriteProjectPage { project, .. }
            | ProjectAct::RemoveProjectPage { project, .. } => project_shared(Some(project)),
            ProjectAct::SetSubProjectRelease { id, .. } => {
                let project = self.store().lock().await.sub_project(id).map_err(|why| self.ledger_fault(why))?.map(|one| one.project);
                match project {
                    Some(project) => project_shared(Some(&project)),
                    None => Err(Refusal::NotFound(WireError::raised(fleet_feature_library::sub_projects::NO_SUCH_SUB_PROJECT, format!("no sub project is kept under {id}"), self.run_id()))),
                }
            }
            ProjectAct::AddProjectNote { note, .. } => project_shared(Some(&note.project)),
            // Where the file is kept is chosen only here, so an edit that names a place is refused whole.
            ProjectAct::EditProject { project, edit } => {
                project_shared(Some(project))?;
                match edit.place {
                    Some(_) => Err(Refusal::Unacceptable(WireError::raised(
                        crate::project_files::PLACE_REFUSED,
                        "A project's file is moved only on the Mac that keeps it.",
                        self.run_id(),
                    ))),
                    None => Ok(()),
                }
            }
            ProjectAct::MoveProjectRow { row, to } => {
                row_shared(row)?;
                match &to.project {
                    Some(project) => project_shared(Some(project)),
                    None => Ok(()),
                }
            }
            ProjectAct::AddProjectSubtask { row, .. }
            | ProjectAct::EditProjectTask { row, .. }
            | ProjectAct::TickProjectTask { row, .. }
            | ProjectAct::LinkTaskIssue { row, .. }
            | ProjectAct::UnlinkTaskIssue { row, .. }
            | ProjectAct::LinkTaskPull { row, .. }
            | ProjectAct::UnlinkTaskPull { row, .. }
            | ProjectAct::MoveIdea { row, .. }
            | ProjectAct::ConfirmIdeaProposal { row }
            | ProjectAct::UndoIdeaMove { row, .. }
            | ProjectAct::LinkIdea { row, .. }
            | ProjectAct::UnlinkIdea { row, .. }
            | ProjectAct::RemoveProjectRow { row } => row_shared(row),
        }
    }
}
