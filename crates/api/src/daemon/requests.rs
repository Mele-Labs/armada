//! Requests: collections of saved requests and environments of variables for a repository, and
//! an HTTP request sent filled from them.
//!
//! **Its own surface**, for [`Sessions`](super::Sessions)' reason: whole on its own.

use std::future::Future;

use ipc::{
    DeleteRequestEnvironment, RequestBy, RequestRun, RequestRunStatus, RequestRuns, RequestSaved, RequestSent,
    Requests as RequestsRead, SaveRequestCollection, RequestsSent, SaveRequestEnvironment, SaveRequestToCollection,
    SendRequest, SendRequests, SessionId,
};

use crate::daemon::Refusal;

/// What `list_request_runs` is asked, as the route read it: nothing here is checked yet beyond
/// the spelling of `by` and `status`.
#[derive(Clone, Debug, Default)]
pub struct RunsAsked {
    pub repository: Option<String>,
    pub session_id: Option<SessionId>,
    /// The collection's id.
    pub collection: String,
    /// The request's own id.
    pub request: String,
    pub by: Option<RequestBy>,
    pub status: Option<RequestRunStatus>,
    /// A run's id: only older runs.
    pub before: Option<String>,
    pub limit: Option<usize>,
}

#[api_twin::twin]
pub trait Requests: Send + Sync + 'static {
    /// `send_request` — send it and answer how it went. `caller` places a hosted Job as
    /// `waiting_for`'s does; `by` is who sent it, which decides what the answer may carry and
    /// whether the Job is told. **Takes the `Arc`**: the owner's send is told to the Job.
    /// [`Refusal::Unacceptable`] for a request that cannot be sent; a request nothing answered is
    /// an answer.
    fn send_request(
        self: std::sync::Arc<Self>,
        caller: Option<crate::Caller>,
        by: RequestBy,
        send: SendRequest,
    ) -> impl Future<Output = Result<RequestSent, Refusal>> + Send;

    /// `send_requests` — one template sent for each body file and each value, with a few in
    /// flight and a stop after a run of failures; one line each, never a body. `caller` places
    /// the Job, which must have an open thread to hold the saved answers.
    /// [`Refusal::Unacceptable`] for a batch that cannot be sent.
    fn send_requests(
        &self,
        caller: Option<crate::Caller>,
        send: SendRequests,
    ) -> impl Future<Output = Result<RequestsSent, Refusal>> + Send;

    /// `get_requests` — both files for the repository `repository` names, or the Job `caller` or
    /// `session_id` places, and the Job's servers. **`reader` is the door**: through the agent's, a
    /// command secret's command is left out.
    fn get_requests(
        &self,
        caller: Option<crate::Caller>,
        reader: RequestBy,
        repository: Option<String>,
        session_id: Option<SessionId>,
    ) -> impl Future<Output = Result<RequestsRead, Refusal>> + Send;

    /// `save_request_collection` — one collection whole into the person's own file.
    fn save_request_collection(
        &self,
        caller: Option<crate::Caller>,
        save: SaveRequestCollection,
    ) -> impl Future<Output = Result<RequestsRead, Refusal>> + Send;

    /// `save_request_environment` — one environment whole into the person's own file, its
    /// secrets into the Keychain.
    fn save_request_environment(
        &self,
        caller: Option<crate::Caller>,
        save: SaveRequestEnvironment,
    ) -> impl Future<Output = Result<RequestsRead, Refusal>> + Send;

    /// `delete_request_environment` — one environment out of the person's own file, its
    /// secrets forgotten in the Keychain first.
    fn delete_request_environment(
        &self,
        caller: Option<crate::Caller>,
        delete: DeleteRequestEnvironment,
    ) -> impl Future<Output = Result<RequestsRead, Refusal>> + Send;

    /// `save_request_to_collection` — the agent keeps one request in a collection. `caller`
    /// places the Job as `send_request`'s does.
    fn save_request_to_collection(
        &self,
        caller: Option<crate::Caller>,
        save: SaveRequestToCollection,
    ) -> impl Future<Output = Result<RequestSaved, Refusal>> + Send;

    /// `list_request_runs` — one saved request's runs, newest first.
    fn list_request_runs(
        &self,
        caller: Option<crate::Caller>,
        asked: RunsAsked,
    ) -> impl Future<Output = Result<RequestRuns, Refusal>> + Send;

    /// `get_request_run` — one run in full. A run of another repository is not found. `reader` is
    /// the door the read came through: an agent's is answered as an agent's own send is, with no
    /// `set-cookie` and a shorter body.
    fn get_request_run(
        &self,
        caller: Option<crate::Caller>,
        reader: RequestBy,
        repository: Option<String>,
        session_id: Option<SessionId>,
        id: String,
    ) -> impl Future<Output = Result<RequestRun, Refusal>> + Send;
}
