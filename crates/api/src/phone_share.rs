//! The phone's door: every route the Phone Gateway calls as the phone, ruled on by name, so the phone sees only
//! Jobs in a project he shares or in none. The rulings are the daemon's share filter; this says which route needs which.
//! `docs/concepts/pocket.md`, *What the phone sees*.
//!
//! **A Job the phone does not see is answered as a Job that does not exist, by the route itself**: it is asked
//! with an id no Job has, and the Job's own id put back in what it answered, so no route needs its own wording.
//! **A route not named here is not there for the phone**, so a new one reaches it only once someone rules on it.

use axum::body::{to_bytes, Body};
use axum::extract::{MatchedPath, Request, State};
use axum::http::{header, Method, StatusCode, Uri};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use ipc::{AnswerFleetAsk, AnswerItems, DispatchOn, FirstMateNotes, FleetAsk, JobDispatched, JobMap, ManifestSummary, PreviewOffers, Projects, SessionList, StartSession, SubProjects, ToReview};
use serde::de::DeserializeOwned;
use serde::Deserialize;

use crate::acting::{CALLER_HEADER, PHONE};
use crate::answers::{answer, refused};
use crate::daemon::Refusal;
use crate::served::Served;

/// An id no Job has, asked in place of a Job the phone does not see.
const NO_JOB: &str = "00000000000000000000000000";

/// The most read of a body here: a message's attachments are the largest the phone sends.
const MOST_READ: usize = 64 * 1024 * 1024;

/// What a route needs before the phone has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ruling {
    /// Names no Job of this Mac, or rules on its own through the filter for his other Macs.
    Passes,
    /// The Job is the query's `session_id`.
    JobInQuery,
    /// A Job's map, the query's `session_id`, cut to the Jobs below it that the phone sees.
    JobMap,
    /// The Job is the body's `session_id`, or `waiting_session`.
    JobInBody,
    /// A terminal run of a Job, the body's `run_id`.
    RunInBody,
    /// A terminal run of a Job, the path's `:run_id`.
    RunInPath,
    /// A project's catalog, the query's `project`: one the phone does not see is asked as a project that does not exist.
    ProjectInQuery,
    /// The Jobs list, cut to the Jobs it sees.
    Jobs,
    /// Every Job's asks, cut to the Jobs it sees, and Fleet's own to the projects it sees.
    ToReview,
    /// A pick on one of Fleet's own asks, the body's `id`: one the phone does not see is asked as one that does not stand.
    FleetAskInBody,
    /// The branches offered for the preview, cut to the Jobs it sees, and the Refresh row to what is left.
    Offers,
    /// Verdicts on items of several Jobs, each item's Job its `session_id`.
    ItemsInBody,
    Manifests,
    Projects,
    /// A Job started here.
    Start,
    /// A dispatch, which starts here where it names no other Mac.
    Dispatch,
    /// A project's first mate, the path's `:project`: one the phone does not see is answered as not there.
    ProjectInPath,
    /// A project's page, the path's `:project` in `/projects/:project/pages/:page`.
    PageInPath,
    /// A new idea, the body's `project`, answered with the projects cut as [`Ruling::Projects`] cuts them.
    TaskInBody,
    /// The notes held for the first mates, cut to those of a project it sees or of none.
    Notes,
    /// The sub projects, cut to those of a project it sees.
    SubProjects,
}

/// The acts the phone forwards, each naming its Job in its body.
const ACTS: &[&str] = &[
    "/sessions/ask/answer",
    "/sessions/waiting/answer",
    "/sessions/quiz/answer",
    "/sessions/quiz/discuss",
    "/sessions/plan/approve",
    "/sessions/plan/changes",
    "/sessions/sketch/answer",
    "/sessions/document/answer",
    "/sessions/message",
    "/sessions/begin",
    "/sessions/stop",
    "/sessions/send_now",
    "/sessions/stop_running",
    "/sessions/pause",
    "/sessions/resume",
    "/sessions/close",
    "/sessions/tune",
    "/sessions/run/start",
    "/sessions/waiting/dismiss",
    "/sessions/change_waiting",
    "/sessions/start_waiting",
    "/sessions/change_places",
    "/sessions/artifacts/part/answer",
    "/sessions/artifacts/press",
    "/sessions/artifacts/vote",
    "/sessions/artifacts/seen",
    "/sessions/ready_to_try/answer",
    "/sessions/judge",
    "/sessions/judge/send",
    "/sessions/judge/dismiss",
    "/sessions/judge/read",
    "/sessions/waiting/done",
    "/sessions/waiting/later",
];

fn ruling(method: &Method, path: &str) -> Option<Ruling> {
    // His other Macs' routes, which the Gateway calls for them: each passes the share filter itself, or hands in
    // what another Mac shared.
    if path.starts_with("/other_mac/") || path.starts_with("/other_macs/") {
        return Some(Ruling::Passes);
    }
    let get = *method == Method::GET;
    let post = *method == Method::POST;
    match path {
        // `/events` is cut to what the phone sees by `crate::sockets`, which knows the door it was asked through.
        "/alerts" | "/events" | "/models" | "/plan_usage" | "/queued" | "/sessions/kept_styles" if get => Some(Ruling::Passes),
        // Only acts waiting for another Mac, which holds nothing but what it shared.
        "/queued/take_back" if post => Some(Ruling::Passes),
        // Refresh preview moves this Mac's build, and the judge types are a repository's: neither names a Job.
        "/fleet/build/change" if post => Some(Ruling::Passes),
        "/judge_types/:repository" if get => Some(Ruling::Passes),
        "/sessions" if get => Some(Ruling::Jobs),
        "/sessions/to_review" if get => Some(Ruling::ToReview),
        "/fleet/build/offers" if get => Some(Ruling::Offers),
        "/sessions/items/answer" if post => Some(Ruling::ItemsInBody),
        "/sessions/fleet_asks/answer" if post => Some(Ruling::FleetAskInBody),
        "/manifests" if get => Some(Ruling::Manifests),
        "/projects" if get => Some(Ruling::Projects),
        "/features" | "/sessions/project_artifacts" if get => Some(Ruling::ProjectInQuery),
        "/sessions/design_catalogue" if get => Some(Ruling::JobInQuery),
        "/sessions/one" | "/sessions/thread" | "/sessions/shown" | "/sessions/terminal/list" | "/sessions/repository_file" if get => Some(Ruling::JobInQuery),
        "/sessions/job_map" if get => Some(Ruling::JobMap),
        "/sessions/artifacts" | "/sessions/artifacts/page" | "/sessions/artifacts/page/source" | "/sessions/artifacts/prototype" | "/sessions/artifacts/prototype/picture" if get => Some(Ruling::JobInQuery),
        "/sessions/run/write" if post => Some(Ruling::RunInBody),
        "/sessions/run/:run_id/observe" if get => Some(Ruling::RunInPath),
        "/sessions/start" if post => Some(Ruling::Start),
        "/sessions/dispatch" if post => Some(Ruling::Dispatch),
        // His reads of a project's first mate, his contract and his Undo. Its own acts are not the phone's.
        "/projects/project/:project/first_mate" if get || post => Some(Ruling::ProjectInPath),
        "/projects/project/:project/first_mate/acts/:act/undo" if post => Some(Ruling::ProjectInPath),
        "/projects/project/:project/first_mate/brings_examples"
        | "/projects/project/:project/first_mate/errands"
        | "/projects/project/:project/first_mate/reminders"
        | "/projects/project/:project/first_mate/acts"
        | "/projects/project/:project/first_mate/starts"
            if get =>
        {
            Some(Ruling::ProjectInPath)
        }
        // A project's ideas: the list rides on `/projects`, an idea's page is read, and a new one added.
        "/projects/:project/pages/:page" if get => Some(Ruling::PageInPath),
        "/projects/tasks" if post => Some(Ruling::TaskInBody),
        "/first_mate/notes" if get => Some(Ruling::Notes),
        "/sub_projects" if get => Some(Ruling::SubProjects),
        act if post && ACTS.contains(&act) => Some(Ruling::JobInBody),
        _ => None,
    }
}

/// The field a keystroke names its run in.
#[derive(Deserialize)]
struct NamesARun {
    run_id: String,
}

/// The field a catalog read names its project in.
#[derive(Deserialize)]
struct NamesAProject {
    #[serde(default)]
    project: Option<String>,
}

/// The fields a phone's act names its Job in.
#[derive(Deserialize)]
struct NamesAJob {
    #[serde(default)]
    session_id: Option<String>,
    #[serde(default)]
    waiting_session: Option<String>,
}

impl NamesAJob {
    fn job(self) -> Option<String> {
        self.session_id.or(self.waiting_session)
    }
}

/// Fleet's own asks the phone sees: those of a repository in a project he shares, or in none.
async fn fleet_for_phone(served: &Served, asks: Vec<FleetAsk>) -> Vec<FleetAsk> {
    let mut seen = Vec::with_capacity(asks.len());
    for ask in asks {
        let shared = match &ask.project {
            Some(project) => served.other_macs().project_for_phone(project).await,
            None => true,
        };
        if shared {
            seen.push(ask);
        }
    }
    seen
}

/// A Job's map cut to the Jobs the phone sees: a Job it does not see goes, with every node nested below it, so its
/// title and state reach the phone through no child of a Job it does see, and every edge to or from a node that went.
async fn map_for_phone(served: &Served, mut map: JobMap) -> JobMap {
    let mut gone: Vec<String> = Vec::new();
    for node in &map.nodes {
        if let Some(job) = &node.session_id {
            if !served.other_macs().job_for_phone(job.as_str()).await {
                gone.push(node.id.clone());
            }
        }
    }
    // A node nests under its `parent`, a Job's id, which is its node's id; a grandchild under a hidden child goes too.
    loop {
        let below: Vec<String> = map
            .nodes
            .iter()
            .filter(|node| !gone.contains(&node.id) && gone.iter().any(|one| one == node.parent.as_str()))
            .map(|node| node.id.clone())
            .collect();
        if below.is_empty() {
            break;
        }
        gone.extend(below);
    }
    map.nodes.retain(|node| !gone.contains(&node.id));
    map.edges.retain(|edge| !gone.iter().any(|one| one == edge.from.as_str() || *one == edge.to));
    map
}

/// The layer: a call the Gateway makes as the phone goes on as its route's ruling says, and every other passes.
pub(crate) async fn to_the_phone(State(served): State<Served>, request: Request, next: Next) -> Response {
    let phone = request.headers().get(CALLER_HEADER).is_some_and(|said| said.as_bytes() == PHONE.as_bytes());
    if !phone {
        return next.run(request).await;
    }
    let path = request.extensions().get::<MatchedPath>().map(|matched| matched.as_str().to_string());
    let Some(ruling) = path.and_then(|path| ruling(request.method(), &path)) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    match ruling {
        Ruling::Passes => next.run(request).await,
        Ruling::JobInQuery => {
            let job = query_job(request.uri());
            match job {
                Some(job) if !served.other_macs().job_for_phone(&job).await => {
                    let (mut parts, body) = request.into_parts();
                    parts.uri = without_job(&parts.uri);
                    as_no_job(next.run(Request::from_parts(parts, body)).await, &job).await
                }
                _ => next.run(request).await,
            }
        }
        Ruling::JobMap => {
            if let Some(job) = query_job(request.uri()) {
                if !served.other_macs().job_for_phone(&job).await {
                    let (mut parts, body) = request.into_parts();
                    parts.uri = without_job(&parts.uri);
                    return as_no_job(next.run(Request::from_parts(parts, body)).await, &job).await;
                }
            }
            match read::<JobMap>(next.run(request).await).await {
                Some(Ok(map)) => answer(StatusCode::OK, &map_for_phone(&served, map).await, served.run_id()),
                Some(Err(as_said)) => as_said,
                None => StatusCode::BAD_GATEWAY.into_response(),
            }
        }
        Ruling::ProjectInQuery => {
            let project = axum::extract::Query::<NamesAProject>::try_from_uri(request.uri()).ok().and_then(|query| query.0.project);
            let seen = match &project {
                Some(project) => served.other_macs().project_for_phone(project).await,
                // Without a project the route reads the caller's Job's, and the phone is no Job.
                None => false,
            };
            if seen {
                return next.run(request).await;
            }
            let (mut parts, body) = request.into_parts();
            parts.uri = asking_project(&parts.uri, NO_JOB);
            next.run(Request::from_parts(parts, body)).await
        }
        Ruling::JobInBody => {
            let (parts, body) = request.into_parts();
            let Ok(bytes) = to_bytes(body, MOST_READ).await else {
                return StatusCode::PAYLOAD_TOO_LARGE.into_response();
            };
            let job = ipc::decode::<NamesAJob>("an act's Job", &bytes).ok().and_then(NamesAJob::job);
            match job {
                Some(job) if !served.other_macs().job_for_phone(&job).await => {
                    let asked = String::from_utf8_lossy(&bytes).replace(&format!("\"{job}\""), &format!("\"{NO_JOB}\""));
                    // A Job named some other way than the text replaced is not asked about at all.
                    if ipc::decode::<NamesAJob>("an act's Job", asked.as_bytes()).ok().and_then(NamesAJob::job).as_deref() != Some(NO_JOB) {
                        return StatusCode::NOT_FOUND.into_response();
                    }
                    as_no_job(next.run(Request::from_parts(parts, Body::from(asked))).await, &job).await
                }
                _ => next.run(Request::from_parts(parts, Body::from(bytes))).await,
            }
        }
        Ruling::FleetAskInBody => {
            let (parts, body) = request.into_parts();
            let Ok(bytes) = to_bytes(body, MOST_READ).await else {
                return StatusCode::PAYLOAD_TOO_LARGE.into_response();
            };
            // A body that does not read goes on, and the route refuses it as it refuses anyone's.
            let Ok(mut said) = ipc::decode_body::<AnswerFleetAsk>("a pick on one of Fleet's asks", &bytes) else {
                return next.run(Request::from_parts(parts, Body::from(bytes))).await;
            };
            let listed = served.sessions().list_to_review(None).await.map(|list| list.fleet).unwrap_or_default();
            if !fleet_for_phone(&served, listed).await.iter().any(|ask| ask.row.id == said.id) {
                said.id = String::new();
            }
            let Ok(asked) = ipc::encode(&said) else { return StatusCode::INTERNAL_SERVER_ERROR.into_response() };
            next.run(Request::from_parts(parts, Body::from(asked))).await
        }
        Ruling::RunInPath => {
            // `/sessions/run/<run>/observe`: the run is the third segment.
            let run = request.uri().path().split('/').nth(3).unwrap_or_default().to_string();
            if run.is_empty() || served.other_macs().run_for_phone(&run).await {
                return next.run(request).await;
            }
            // The route has read the run from the path already, so a new path would not reach it: the run is
            // answered here, as the route answers one Fleet does not hold.
            let answered = match served.sessions().observe_session_run(NO_JOB.to_string()).await {
                Err(refusal) => refused(refusal),
                Ok(_) => StatusCode::NOT_FOUND.into_response(),
            };
            as_no_job(answered, &run).await
        }
        Ruling::RunInBody => {
            let (parts, body) = request.into_parts();
            let Ok(bytes) = to_bytes(body, MOST_READ).await else {
                return StatusCode::PAYLOAD_TOO_LARGE.into_response();
            };
            let run = ipc::decode::<NamesARun>("a keystroke's run", &bytes).ok().map(|named| named.run_id);
            match run {
                Some(run) if !served.other_macs().run_for_phone(&run).await => {
                    let asked = String::from_utf8_lossy(&bytes).replace(&format!("\"{run}\""), &format!("\"{NO_JOB}\""));
                    if ipc::decode::<NamesARun>("a keystroke's run", asked.as_bytes()).ok().map(|named| named.run_id).as_deref() != Some(NO_JOB) {
                        return StatusCode::NOT_FOUND.into_response();
                    }
                    as_no_job(next.run(Request::from_parts(parts, Body::from(asked))).await, &run).await
                }
                _ => next.run(Request::from_parts(parts, Body::from(bytes))).await,
            }
        }
        Ruling::Jobs => {
            let answered = next.run(request).await;
            let Some(list) = read::<SessionList>(answered).await else {
                return StatusCode::BAD_GATEWAY.into_response();
            };
            let list = match list {
                Ok(list) => list,
                Err(as_said) => return as_said,
            };
            let mut sessions = Vec::with_capacity(list.sessions.len());
            for record in list.sessions {
                if served.other_macs().job_for_phone(record.id.as_str()).await {
                    sessions.push(record);
                }
            }
            answer(StatusCode::OK, &SessionList { sessions }, served.run_id())
        }
        Ruling::ToReview => match read::<ToReview>(next.run(request).await).await {
            Some(Ok(mut list)) => {
                for group in &mut list.groups {
                    let mut items = Vec::with_capacity(group.items.len());
                    for item in std::mem::take(&mut group.items) {
                        if served.other_macs().job_for_phone(item.job.id.as_str()).await {
                            items.push(item);
                        }
                    }
                    group.items = items;
                }
                list.groups.retain(|group| !group.items.is_empty());
                list.fleet = fleet_for_phone(&served, std::mem::take(&mut list.fleet)).await;
                answer(StatusCode::OK, &list, served.run_id())
            }
            Some(Err(as_said)) => as_said,
            None => StatusCode::BAD_GATEWAY.into_response(),
        },
        Ruling::Offers => match read::<PreviewOffers>(next.run(request).await).await {
            Some(Ok(mut list)) => {
                let mut offers = Vec::with_capacity(list.offers.len());
                // Another Mac's offer is what that Mac shared, so it stays.
                for offer in std::mem::take(&mut list.offers) {
                    if offer.mac.is_some() || served.other_macs().job_for_phone(offer.session_id.as_str()).await {
                        offers.push(offer);
                    }
                }
                let seen = |branch: &str| offers.iter().any(|offer| offer.branch == branch);
                for branches in list.app_branches.values_mut() {
                    branches.retain(|branch| seen(branch));
                }
                list.fleet_branches.retain(|branch| seen(branch));
                list.mac_view_only.retain(|branch| seen(branch));
                for tips in list.app_installed.values_mut() {
                    tips.retain(|branch, _| seen(branch));
                }
                list.refresh = list.refresh.take().and_then(|mut refresh| {
                    refresh.branches.retain(|branch| seen(branch));
                    refresh.keeps.retain(|kept| seen(&kept.branch));
                    (!refresh.branches.is_empty()).then_some(refresh)
                });
                list.offers = offers;
                answer(StatusCode::OK, &list, served.run_id())
            }
            Some(Err(as_said)) => as_said,
            None => StatusCode::BAD_GATEWAY.into_response(),
        },
        Ruling::ItemsInBody => {
            let (parts, body) = request.into_parts();
            let Ok(bytes) = to_bytes(body, MOST_READ).await else {
                return StatusCode::PAYLOAD_TOO_LARGE.into_response();
            };
            // A body that does not read goes on, and the route refuses it as it refuses anyone's.
            let Ok(said) = ipc::decode::<AnswerItems>("verdicts on items", &bytes) else {
                return next.run(Request::from_parts(parts, Body::from(bytes))).await;
            };
            // Each Job it does not see is asked as a Job of its own that does not exist, so each item is refused as the
            // route refuses an item of no Job, and the Job's own id put back.
            let mut hidden: Vec<String> = Vec::new();
            for one in &said.items {
                let job = one.session_id.as_str().to_string();
                if !hidden.contains(&job) && !served.other_macs().job_for_phone(&job).await {
                    hidden.push(job);
                }
            }
            if hidden.is_empty() {
                return next.run(Request::from_parts(parts, Body::from(bytes))).await;
            }
            let stand_in = |at: usize| format!("{:0>26}", at + 1);
            let mut asked = String::from_utf8_lossy(&bytes).into_owned();
            for (at, job) in hidden.iter().enumerate() {
                asked = asked.replace(&format!("\"{job}\""), &format!("\"{}\"", stand_in(at)));
            }
            // A Job named some other way than the text replaced is not asked about at all.
            let still = ipc::decode::<AnswerItems>("verdicts on items", asked.as_bytes())
                .map(|said| said.items.iter().any(|one| hidden.iter().any(|job| job == one.session_id.as_str())))
                .unwrap_or(true);
            if still {
                return StatusCode::NOT_FOUND.into_response();
            }
            let mut answered = next.run(Request::from_parts(parts, Body::from(asked))).await;
            for (at, job) in hidden.iter().enumerate() {
                answered = as_stand_in(answered, &stand_in(at), job).await;
            }
            answered
        }
        Ruling::Manifests => match read::<Vec<ManifestSummary>>(next.run(request).await).await {
            Some(Ok(list)) => answer(StatusCode::OK, &served.other_macs().manifests_for_phone(list).await, served.run_id()),
            Some(Err(as_said)) => as_said,
            None => StatusCode::BAD_GATEWAY.into_response(),
        },
        Ruling::Projects => match read::<Projects>(next.run(request).await).await {
            Some(Ok(projects)) => answer(StatusCode::OK, &served.other_macs().projects_for_phone(projects).await, served.run_id()),
            Some(Err(as_said)) => as_said,
            None => StatusCode::BAD_GATEWAY.into_response(),
        },
        Ruling::ProjectInPath => {
            // `/projects/project/<project>/…`: the project is the fourth segment. The route has read it from the path
            // already, so one the phone does not see is answered here, as a route answers a project Fleet does not hold.
            let project = request.uri().path().split('/').nth(3).unwrap_or_default().to_string();
            if !project.is_empty() && served.other_macs().project_for_phone(&project).await {
                return next.run(request).await;
            }
            refused(Refusal::NotFound(ipc::WireError::raised("fleet.no_such_project", format!("there is no project {project}"), served.run_id().clone())))
        }
        Ruling::PageInPath => {
            // `/projects/<project>/pages/<page>`: the project is the third segment.
            let project = request.uri().path().split('/').nth(2).unwrap_or_default().to_string();
            if !project.is_empty() && served.other_macs().project_for_phone(&project).await {
                return next.run(request).await;
            }
            refused(Refusal::NotFound(ipc::WireError::raised("fleet.no_such_project", format!("there is no project {project}"), served.run_id().clone())))
        }
        Ruling::TaskInBody => {
            let (parts, body) = request.into_parts();
            let Ok(bytes) = to_bytes(body, MOST_READ).await else {
                return StatusCode::PAYLOAD_TOO_LARGE.into_response();
            };
            let project = ipc::decode::<NamesAProject>("a new idea's project", &bytes).ok().and_then(|named| named.project).unwrap_or_default();
            if project.is_empty() || !served.other_macs().project_for_phone(&project).await {
                return refused(Refusal::NotFound(ipc::WireError::raised("fleet.no_such_project", format!("there is no project {project}"), served.run_id().clone())));
            }
            match read::<Projects>(next.run(Request::from_parts(parts, Body::from(bytes))).await).await {
                Some(Ok(projects)) => answer(StatusCode::OK, &served.other_macs().projects_for_phone(projects).await, served.run_id()),
                Some(Err(as_said)) => as_said,
                None => StatusCode::BAD_GATEWAY.into_response(),
            }
        }
        Ruling::Notes => match read::<FirstMateNotes>(next.run(request).await).await {
            Some(Ok(mut list)) => {
                let mut notes = Vec::with_capacity(list.notes.len());
                for note in std::mem::take(&mut list.notes) {
                    let seen = match &note.project {
                        Some(project) => served.other_macs().project_for_phone(project).await,
                        None => true,
                    };
                    if seen {
                        notes.push(note);
                    }
                }
                list.notes = notes;
                answer(StatusCode::OK, &list, served.run_id())
            }
            Some(Err(as_said)) => as_said,
            None => StatusCode::BAD_GATEWAY.into_response(),
        },
        Ruling::SubProjects => match read::<SubProjects>(next.run(request).await).await {
            Some(Ok(mut list)) => {
                let mut subs = Vec::with_capacity(list.sub_projects.len());
                for sub in std::mem::take(&mut list.sub_projects) {
                    if served.other_macs().project_for_phone(&sub.project).await {
                        subs.push(sub);
                    }
                }
                list.sub_projects = subs;
                answer(StatusCode::OK, &list, served.run_id())
            }
            Some(Err(as_said)) => as_said,
            None => StatusCode::BAD_GATEWAY.into_response(),
        },
        Ruling::Start | Ruling::Dispatch => {
            let (parts, body) = request.into_parts();
            let Ok(bytes) = to_bytes(body, MOST_READ).await else {
                return StatusCode::PAYLOAD_TOO_LARGE.into_response();
            };
            // A body that does not read goes on, and its route refuses it as it refuses anyone's.
            let start = match ruling {
                Ruling::Start => ipc::decode_body::<StartSession>("a Job to start", &bytes).ok(),
                _ => ipc::decode_body::<DispatchOn>("a dispatch", &bytes).ok().filter(|on| on.mac.is_none()).map(|on| on.job.start),
            };
            if let Some(start) = start {
                if let Err(refusal) = served.other_macs().start_from_phone(&start).await {
                    return refused(refusal);
                }
            }
            let answered = next.run(Request::from_parts(parts, Body::from(bytes))).await;
            if ruling == Ruling::Start || answered.status() != StatusCode::OK {
                return answered;
            }
            match read::<JobDispatched>(answered).await {
                Some(Ok(mut done)) => {
                    // A Job the phone does not see is told nothing of.
                    if let Some(job) = done.session.as_ref().map(|record| record.id.as_str().to_string()) {
                        if !served.other_macs().job_for_phone(&job).await {
                            done.session = None;
                        }
                    }
                    answer(StatusCode::OK, &done, served.run_id())
                }
                Some(Err(as_said)) => as_said,
                None => StatusCode::BAD_GATEWAY.into_response(),
            }
        }
    }
}

/// The query's `session_id`, as the route reads it.
fn query_job(uri: &Uri) -> Option<String> {
    axum::extract::Query::<NamesAJob>::try_from_uri(uri).ok().and_then(|query| query.0.session_id)
}

/// `uri` asking for [`NO_JOB`] wherever its query names a Job.
fn without_job(uri: &Uri) -> Uri {
    let query = uri.query().unwrap_or_default();
    let asked: Vec<String> = query
        .split('&')
        .map(|pair| match pair.split_once('=') {
            Some(("session_id", _)) => format!("session_id={NO_JOB}"),
            _ => pair.to_string(),
        })
        .collect();
    format!("{}?{}", uri.path(), asked.join("&")).parse().unwrap_or_else(|_| Uri::from_static("/"))
}

/// `uri` asking for project `project` in place of the one its query names, or with it where it names none.
fn asking_project(uri: &Uri, project: &str) -> Uri {
    let mut asked: Vec<String> = uri.query().unwrap_or_default().split('&').filter(|pair| !pair.is_empty() && pair.split_once('=').map_or(*pair, |(name, _)| name) != "project").map(str::to_string).collect();
    asked.push(format!("project={project}"));
    format!("{}?{}", uri.path(), asked.join("&")).parse().unwrap_or_else(|_| Uri::from_static("/"))
}

/// What a route answered for [`NO_JOB`], with `job` in its place.
async fn as_no_job(answered: Response, job: &str) -> Response {
    as_stand_in(answered, NO_JOB, job).await
}

/// What a route answered for `stand_in`, an id no Job has, with `job` in its place.
async fn as_stand_in(answered: Response, stand_in: &str, job: &str) -> Response {
    let (mut parts, body) = answered.into_parts();
    let Ok(bytes) = to_bytes(body, MOST_READ).await else {
        return StatusCode::BAD_GATEWAY.into_response();
    };
    let said = String::from_utf8_lossy(&bytes).replace(stand_in, job);
    parts.headers.remove(header::CONTENT_LENGTH);
    Response::from_parts(parts, Body::from(said))
}

/// A route's answer read as `T` where it is 200, or handed back as it was said. `None` for a 200 that will not read.
async fn read<T: DeserializeOwned>(answered: Response) -> Option<Result<T, Response>> {
    if answered.status() != StatusCode::OK {
        return Some(Err(answered));
    }
    let bytes = to_bytes(answered.into_body(), MOST_READ).await.ok()?;
    ipc::decode::<T>("an answer for the phone", &bytes).ok().map(Ok)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_route_the_gateway_forwards_is_ruled() {
        for act in ACTS {
            assert_eq!(ruling(&Method::POST, act), Some(Ruling::JobInBody), "{act}");
        }
        assert_eq!(ruling(&Method::GET, "/sessions/one"), Some(Ruling::JobInQuery));
        assert_eq!(ruling(&Method::GET, "/sessions/terminal/list"), Some(Ruling::JobInQuery));
        assert_eq!(ruling(&Method::POST, "/sessions/run/write"), Some(Ruling::RunInBody));
        assert_eq!(ruling(&Method::GET, "/sessions/to_review"), Some(Ruling::ToReview));
        assert_eq!(ruling(&Method::GET, "/fleet/build/offers"), Some(Ruling::Offers));
        assert_eq!(ruling(&Method::POST, "/sessions/items/answer"), Some(Ruling::ItemsInBody));
        assert_eq!(ruling(&Method::POST, "/sessions/fleet_asks/answer"), Some(Ruling::FleetAskInBody));
        assert_eq!(ruling(&Method::GET, "/sessions/run/:run_id/observe"), Some(Ruling::RunInPath));
        assert_eq!(ruling(&Method::GET, "/features"), Some(Ruling::ProjectInQuery));
        assert_eq!(ruling(&Method::GET, "/projects/project/:project/first_mate"), Some(Ruling::ProjectInPath));
        assert_eq!(ruling(&Method::POST, "/projects/project/:project/first_mate/acts/:act/undo"), Some(Ruling::ProjectInPath));
        assert_eq!(ruling(&Method::GET, "/projects/:project/pages/:page"), Some(Ruling::PageInPath));
        assert_eq!(ruling(&Method::POST, "/projects/tasks"), Some(Ruling::TaskInBody));
        assert_eq!(ruling(&Method::POST, "/projects/:project/pages/:page"), None, "the phone reads a page and writes none");
        assert_eq!(ruling(&Method::GET, "/first_mate/notes"), Some(Ruling::Notes));
        assert_eq!(ruling(&Method::GET, "/sub_projects"), Some(Ruling::SubProjects));
        assert_eq!(ruling(&Method::POST, "/sessions/waiting/later"), Some(Ruling::JobInBody));
        assert_eq!(ruling(&Method::POST, "/first_mate/notes/:note/settle"), None, "the first mate's own acts are not the phone's");
        assert_eq!(ruling(&Method::POST, "/projects/project/:project/first_mate/starts/:start/settle"), None);
        assert_eq!(ruling(&Method::POST, "/projects/project/:project/first_mate/leads"), None);
        assert_eq!(ruling(&Method::GET, "/settings"), None, "a route the phone has no use for is not there");
        assert_eq!(ruling(&Method::POST, "/sessions"), None);
    }

    #[test]
    fn a_hidden_job_is_asked_as_no_job_with_the_rest_of_the_query_kept() {
        let uri: Uri = "/sessions/shown?session_id=01SECRET&path=a.png".parse().unwrap();
        assert_eq!(query_job(&uri).as_deref(), Some("01SECRET"));
        assert_eq!(without_job(&uri).to_string(), format!("/sessions/shown?session_id={NO_JOB}&path=a.png"));
    }

    #[test]
    fn a_hidden_project_is_asked_as_no_project_and_a_missing_one_is_added() {
        let named: Uri = "/features?project=01SECRET&area=x".parse().unwrap();
        assert_eq!(asking_project(&named, NO_JOB).to_string(), format!("/features?area=x&project={NO_JOB}"));
        let bare: Uri = "/features".parse().unwrap();
        assert_eq!(asking_project(&bare, NO_JOB).to_string(), format!("/features?project={NO_JOB}"));
    }
}
