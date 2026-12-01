//! [`Requests`] for Fleet: a send run on a blocking thread, then written into the Job's thread,
//! and the reads and saves of a repository's collections and environments.
//!
//! **The owner's send is told to the Job's agent**, in place of Fleet's message as a run's end is;
//! **the agent's own send and save are only kept**, since it holds the answer, and its send's whole
//! body is saved in the Job's scratch folder. A send that places no Job writes nothing.

use std::path::Path;
use std::sync::Arc;

use adapter_traits::{AgentHarness, Delivery, Vcs, WorkProduct};
use api::{Refusal, Requests, RunsAsked};
use ipc::{
    DeleteRequestEnvironment, RequestBy, RequestEnvironment, RequestRun, RequestRuns, RequestSaved, RequestSent, RequestVariable, Requests as RequestsRead,
    SaveRequestCollection, SaveRequestEnvironment, RequestsSent, SaveRequestToCollection, SendRequest, SendRequests, ServerPhase,
    SessionId, SessionRow, WireError, SERVER_BASE_VARIABLE, SERVER_ENVIRONMENT_PREFIX,
};

use super::batching;
use super::reading::read_body;
use super::saving::{SavedTo, SECRET_UNKEPT};
use super::{sent, Bounds, Sent, Unsent, REQUEST_BODY_CAP};
use crate::daemon::Fleet;

/// A request that cannot be sent. A 422.
const REQUEST_REFUSED: &str = "fleet.request_refused";
/// The send's own thread failed. A 500.
const REQUEST_UNSENT: &str = "fleet.request_unsent";
/// Nothing names a repository, or a Job for an agent's save. A 422.
const UNPLACED: &str = "fleet.requests_unplaced";
/// The send names a command secret whose environment's commands the person has not allowed. A 409.
const COMMANDS_UNALLOWED: &str = "fleet.request_commands_unallowed";

/// Why a send naming a command secret of `environment` was not sent, `asked` where a Job's Needs you
/// now holds the ask.
pub(super) fn unallowed_words(environment: &str, commands: &[String], asked: bool) -> String {
    let listed = commands.iter().map(|one| format!("`{one}`")).collect::<Vec<_>>().join(", ");
    match asked {
        true => format!(
            "{environment}'s secrets run commands the owner has not allowed: {listed}. Nothing ran and nothing was sent. \
             Fleet asked him on this Job's Needs you, and tells you his answer."
        ),
        false => format!(
            "{environment}'s secrets run commands the owner has not allowed: {listed}. Nothing ran and nothing was sent. \
             A send from a Job asks him to allow them."
        ),
    }
}

impl<H, V, W> Fleet<H, V, W>
where
    H: AgentHarness + Send + Sync + 'static,
    H::Error: std::error::Error + Send + Sync + 'static,
    V: Vcs + Delivery + Send + Sync + 'static,
    V::Error: std::error::Error + Send + Sync + 'static,
    V::CommitError: std::error::Error + Send + Sync + 'static,
    W: WorkProduct + Send + Sync + 'static,
    W::Error: std::error::Error + Send + Sync + 'static,
{
    /// The Job a call is about: the hosted one holding the connection, else the one named.
    pub(super) fn requesting_job(&self, caller: Option<api::Caller>, named: Option<&SessionId>) -> Option<String> {
        caller
            .and_then(|caller| self.session_holding(&caller))
            .or_else(|| named.map(|named| named.as_str().trim().to_string()))
            .filter(|id| !id.is_empty())
    }

    /// The refusal of a send whose environment's commands are not allowed, asking the person on
    /// `job`'s Needs you where there is a Job and a repository.
    async fn unallowed(&self, job: Option<&str>, repository: Option<&str>, environment: &str, commands: &[String]) -> Refusal {
        let asked = match (job, repository) {
            (Some(job), Some(repository)) => {
                self.secret_commands_asked(job, repository, environment, commands).await;
                true
            }
            _ => false,
        };
        Refusal::IllegalMove(WireError::raised(COMMANDS_UNALLOWED, unallowed_words(environment, commands, asked), self.run_id()))
    }

    /// The refusal a send that was not sent is answered with.
    pub(super) async fn unsent(&self, unsent: Unsent, job: Option<&str>, repository: Option<&str>) -> Refusal {
        match unsent {
            Unsent::Refused(why) => Refusal::Unacceptable(WireError::raised(REQUEST_REFUSED, why, self.run_id())),
            Unsent::Unkept(why) => Refusal::Fault(WireError::raised(SECRET_UNKEPT, why, self.run_id())),
            Unsent::Unallowed { environment, commands } => self.unallowed(job, repository, &environment, &commands).await,
            Unsent::WriteUnallowed { round, environment, write } => self.uat_write_asked(job, &round, &environment, &write).await,
        }
    }

    pub(super) fn unplaced(&self, why: &str) -> Refusal {
        Refusal::Unacceptable(WireError::raised(UNPLACED, why.to_string(), self.run_id()))
    }

    /// The repository `repository` names, else the one `job` stands in.
    pub(super) async fn requests_root(&self, repository: Option<&str>, job: Option<&str>) -> Result<Option<String>, Refusal> {
        match repository.map(str::trim).filter(|named| !named.is_empty()) {
            Some(named) => self.run_repository(named).map(Some),
            None => match job {
                Some(job) => Ok(self.job_repository(job).await),
                None => Ok(None),
            },
        }
    }

    /// The repository and Job a read or a save is about. **Some repository must be placed.**
    async fn requests_placed(
        &self,
        caller: Option<api::Caller>,
        repository: Option<&str>,
        session_id: Option<&SessionId>,
    ) -> Result<(String, Option<String>), Refusal> {
        let job = self.requesting_job(caller, session_id);
        match self.requests_root(repository, job.as_deref()).await? {
            Some(root) => Ok((root, job)),
            None => Err(self.unplaced("Nothing names a repository: name one, or a Job that stands in one.")),
        }
    }

    /// One environment for each server running in `job`'s slot, at the first port it serves on.
    pub(super) async fn server_environments(&self, job: Option<&str>) -> Vec<RequestEnvironment> {
        let Some(job) = job else { return Vec::new() };
        let Ok((_, hosting)) = self.session_and_hosting(job).await else { return Vec::new() };
        if hosting.lease_slot.is_none() {
            return Vec::new();
        }
        let Ok(served) = self.served_named(Some(&ipc::ManifestId::carried(&hosting.manifest_id))) else {
            return Vec::new();
        };
        let slot = Self::directory_of(&served, &hosting);
        self.server_list()
            .servers
            .into_iter()
            .filter(|server| server.checkout.path == slot && server.phase != ServerPhase::Exited)
            .filter_map(|server| {
                let port = server.ports.first()?.port;
                Some(RequestEnvironment {
                    name: format!("{SERVER_ENVIRONMENT_PREFIX}{}", server.name),
                    variables: vec![RequestVariable::Plain {
                        name: SERVER_BASE_VARIABLE.to_string(),
                        value: format!("http://localhost:{port}"),
                    }],
                    ..RequestEnvironment::default()
                })
            })
            .collect()
    }

    /// Where a `body_file` may be read from: `job`'s scratch folder, and its slot once it holds one.
    pub(super) async fn body_places(&self, job: Option<&str>) -> Vec<std::path::PathBuf> {
        let Some(job) = job else { return Vec::new() };
        let mut places = vec![self.scratch_of(job)];
        if let Ok((_, hosting)) = self.session_and_hosting(job).await {
            if hosting.lease_slot.is_some() {
                if let Ok(served) = self.served_named(Some(&ipc::ManifestId::carried(&hosting.manifest_id))) {
                    places.push(std::path::PathBuf::from(Self::directory_of(&served, &hosting)));
                }
            }
        }
        places
    }

    /// Whether `job` is a Job whose thread is still written.
    async fn thread_open(&self, job: &str) -> bool {
        let hosted = self.session_and_hosting(job).await;
        hosted.is_ok_and(|(session, _)| session.state != store::SessionState::Ended)
    }

    /// Where `job` is a Job Fleet knows, its thread keeps the row under `id` and an owner's send
    /// is told. **Best effort**: the answer is the caller's whether or not the thread took it.
    async fn request_kept(self: &Arc<Self>, job: &str, id: String, done: &Sent) {
        let row = done.row(id, self.instant());
        match done.by {
            RequestBy::Owner => {
                let _ = self.told_by_fleet_as(job, &done.told(), row).await;
            }
            RequestBy::Agent => {
                if self.thread_open(job).await {
                    self.row_put(job, row).await;
                }
            }
        }
    }
}

impl<H, V, W> Requests for Fleet<H, V, W>
where
    H: AgentHarness + Send + Sync + 'static,
    H::Error: std::error::Error + Send + Sync + 'static,
    V: Vcs + Delivery + Send + Sync + 'static,
    V::Error: std::error::Error + Send + Sync + 'static,
    V::CommitError: std::error::Error + Send + Sync + 'static,
    W: WorkProduct + Send + Sync + 'static,
    W::Error: std::error::Error + Send + Sync + 'static,
{
    async fn send_request(
        self: Arc<Self>,
        caller: Option<api::Caller>,
        by: RequestBy,
        mut send: SendRequest,
    ) -> Result<RequestSent, Refusal> {
        let job = self.requesting_job(caller, send.session_id.as_ref());
        let root = self.requests_root(send.repository.as_deref(), job.as_deref()).await?;
        let filling = self.filling_for(root.as_deref(), job.as_deref()).await?;
        let repository = filling.repository.clone();
        let places = match send.body_file {
            Some(_) => self.body_places(job.as_deref()).await,
            None => Vec::new(),
        };
        let requests = self.requests().clone();
        let id = job.as_deref().map(|job| self.row_id(job));
        // The file is named for the row, and only a Job still open has a scratch folder to keep it.
        let save_in = match (by, job.as_deref(), id.clone()) {
            (RequestBy::Agent, Some(job), Some(id)) if self.thread_open(job).await => Some((self.scratch_of(job), id)),
            _ => None,
        };
        let done = tokio::task::spawn_blocking(move || {
            if let Some(file) = send.body_file.take() {
                send.body = Some(read_body(&file, &places, REQUEST_BODY_CAP).map_err(Unsent::Refused)?);
            }
            let mut done = sent(&*requests.sender, &*requests.secrets, by, &send, &filling, &Bounds::shipped())?;
            if let Some((folder, id)) = save_in {
                done.save_body(&folder, &id);
            }
            Ok::<Sent, Unsent>(done)
        })
        .await
        .map_err(|why| Refusal::Fault(WireError::raised(REQUEST_UNSENT, why.to_string(), self.run_id())))?;
        let mut done = match done {
            Ok(done) => done,
            Err(unsent) => return Err(self.unsent(unsent, job.as_deref(), repository.as_deref()).await),
        };
        if let Some(why) = self.run_kept(root.as_deref(), job.as_deref(), &done).await {
            done.noted(&why);
        }
        if let (Some(job), Some((round, write))) = (job.as_deref(), done.write.take()) {
            if let Some(said) = self.uat_write_kept(job, &round, &write).await {
                done.noted(&said);
            }
        }
        if let (Some(job), Some(id)) = (job, id) {
            self.request_kept(&job, id, &done).await;
        }
        Ok(done.answer)
    }

    async fn send_requests(&self, caller: Option<api::Caller>, send: SendRequests) -> Result<RequestsSent, Refusal> {
        let job = self
            .requesting_job(caller, send.session_id.as_ref())
            .ok_or_else(|| self.unplaced("Name a Job: requests are sent from a Job, and this call gave no Job id."))?;
        if !self.thread_open(&job).await {
            return Err(self.unplaced("The Job's thread is closed, and its scratch folder holds the answers."));
        }
        let root = self.requests_root(send.repository.as_deref(), Some(&job)).await?;
        let filling = self.filling_for(root.as_deref(), Some(&job)).await?;
        let repository = filling.repository.clone();
        let places = self.body_places(Some(&job)).await;
        let folder = self.scratch_of(&job);
        let requests = self.requests().clone();
        let sent = tokio::task::spawn_blocking(move || {
            let mut files = Vec::with_capacity(send.body_files.len());
            for named in &send.body_files {
                let text = read_body(named, &places, REQUEST_BODY_CAP).map_err(Unsent::Refused)?;
                let stem = Path::new(named).file_stem().map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
                files.push((stem, text));
            }
            let items = batching::expanded(&send, &files).map_err(Unsent::Refused)?;
            Ok(batching::run_writing(&items, &*requests.sender, &*requests.secrets, &filling, &Bounds::shipped(), &send, &folder))
        })
        .await
        .map_err(|why| Refusal::Fault(WireError::raised(REQUEST_UNSENT, why.to_string(), self.run_id())))?;
        let sent = match sent {
            Ok((sent, writes)) => {
                for (round, write) in writes {
                    self.uat_write_kept(&job, &round, &write).await;
                }
                sent
            }
            Err(unsent) => Err(unsent),
        };
        match sent {
            Ok(sent) => Ok(sent),
            Err(unsent) => Err(self.unsent(unsent, Some(&job), repository.as_deref()).await),
        }
    }

    async fn get_requests(
        &self,
        caller: Option<api::Caller>,
        reader: RequestBy,
        repository: Option<String>,
        session_id: Option<SessionId>,
    ) -> Result<RequestsRead, Refusal> {
        let (root, job) = self.requests_placed(caller, repository.as_deref(), session_id.as_ref()).await?;
        self.requests_answer(&root, job.as_deref(), reader).await
    }

    async fn list_request_runs(
        &self,
        caller: Option<api::Caller>,
        asked: RunsAsked,
    ) -> Result<RequestRuns, Refusal> {
        let (root, _) = self.requests_placed(caller, asked.repository.as_deref(), asked.session_id.as_ref()).await?;
        self.request_runs_page(&root, &asked).await
    }

    async fn get_request_run(
        &self,
        caller: Option<api::Caller>,
        reader: RequestBy,
        repository: Option<String>,
        session_id: Option<SessionId>,
        id: String,
    ) -> Result<RequestRun, Refusal> {
        let (root, _) = self.requests_placed(caller, repository.as_deref(), session_id.as_ref()).await?;
        self.request_run_whole(&root, &id, reader).await
    }

    async fn save_request_collection(
        &self,
        caller: Option<api::Caller>,
        save: SaveRequestCollection,
    ) -> Result<RequestsRead, Refusal> {
        let (root, job) = self.requests_placed(caller, save.repository.as_deref(), save.session_id.as_ref()).await?;
        self.request_collection_saved(&root, job.as_deref(), save.collection).await
    }

    async fn save_request_environment(
        &self,
        caller: Option<api::Caller>,
        save: SaveRequestEnvironment,
    ) -> Result<RequestsRead, Refusal> {
        let (root, job) = self.requests_placed(caller, save.repository.as_deref(), save.session_id.as_ref()).await?;
        self.request_environment_saved(&root, job.as_deref(), save.environment).await
    }

    async fn delete_request_environment(
        &self,
        caller: Option<api::Caller>,
        delete: DeleteRequestEnvironment,
    ) -> Result<RequestsRead, Refusal> {
        let (root, job) = self.requests_placed(caller, delete.repository.as_deref(), delete.session_id.as_ref()).await?;
        self.request_environment_deleted(&root, job.as_deref(), &delete.name).await
    }

    async fn save_request_to_collection(
        &self,
        caller: Option<api::Caller>,
        save: SaveRequestToCollection,
    ) -> Result<RequestSaved, Refusal> {
        let job = self
            .requesting_job(caller, save.session_id.as_ref())
            .ok_or_else(|| self.unplaced("Name a Job: a request is saved from a Job, and this call gave no Job id."))?;
        let root = self
            .job_repository(&job)
            .await
            .ok_or_else(|| self.unplaced("The Job stands in no repository Fleet serves."))?;
        let SavedTo { saved, name, collection } =
            self.request_saved_to_collection(&root, &job, &save.collection, save.request).await?;
        if self.thread_open(&job).await {
            let row = SessionRow::Saved {
                id: self.row_id(&job),
                at: self.instant(),
                name,
                collection,
                collection_id: saved.collection_id.clone(),
                request: saved.request_id.clone(),
            };
            self.row_put(&job, row).await;
        }
        Ok(saved)
    }
}
