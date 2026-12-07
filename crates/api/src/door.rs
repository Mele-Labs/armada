//! The agent's door: a second MCP path on the listener already bound.
//!
//! **It calls the HTTP surface rather than the daemon.** Every tool is one row
//! of `crates/ipc/operations/` reached at the route [`SERVED`] already
//! names, so there is no second implementation to drift and a route that moves
//! moves for both callers at once.
//!
//! It answers 405 to `GET` and `DELETE`: no server-initiated stream, no session to
//! end, and so nothing added to the unbounded-sink risk on the event socket.
//!
//! Who may open this door is `#698`. What it is scoped to is here: the
//! Manifest its relay names as `?manifest_id=`, which selects and grants
//! nothing. So is the one caller it narrows: a Job on your words the daemon places
//! by its connection (`#941`, [`crate::Admitting`]).

use axum::body::Bytes;
use axum::extract::Query;
use axum::extract::State;
use axum::http::{header, Request, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::Router;
use ipc::door::{self, Answer, Answered, Asked, Reachable, Shape};
use ipc::ManifestId;
use tower::ServiceExt;

use crate::daemon::offerable;
use crate::placed::Placed;
use crate::routes::SERVED;
use crate::scoped::InManifest;
use crate::served::Served;

/// Where an agent reaches Fleet.
///
/// The HTTP surface, as MCP tools: every row the inventory marks reachable.
pub const DOOR_PATH: &str = "/agent/mcp";

/// The most a tool call's own message may weigh: a few fields, never a stream.
/// Stated rather than left to the extractor's default.
const MOST_A_CALL_MAY_BE: usize = 1024 * 1024;

/// The query parameters a route reads, where it reads any.
///
/// **The route table's own fact.** A path segment is
/// visible in the path and a query is not, so this is the one thing about a
/// route the door cannot read off [`SERVED`].
const QUERIES: &[(&str, &[&str])] = &[
    ("search_files", &["q"]),
    ("get_events_since", &["since"]),
    ("list_first_mate_acts", &["since"]),
    ("list_issues", &["state", "q", "limit"]),
    ("list_lessons", &["lands_in", "state", "most"]),
    ("recall", &["query", "section"]),
    ("get_logbook", &["repository", "section", "state"]),
    ("list_word_rules", &["repository", "session_id"]),
    ("list_sessions", &["q", "state"]),
    ("who_owns", &["kind", "target"]),
    ("validate_mod", &["name"]),
    ("get_requests", &["repository", "session_id"]),
    (
        "list_request_runs",
        &["repository", "session_id", "collection", "request", "by", "status", "before", "limit"],
    ),
    ("get_request_run", &["repository", "session_id", "id"]),
    ("get_style_sources", &["path", "session_id"]),
    ("get_design_catalogue", &["area", "match", "repository", "session_id"]),
    ("get_design_library", &["project"]),
    ("get_artifact", &["job", "project", "artifact", "member", "session_id"]),
    ("search_project_artifacts", &["project", "words", "kind", "tags", "inbox", "session_id"]),
    ("get_project_artifact_tree", &["project", "session_id"]),
    ("get_debug_report", &["root"]),
    ("list_watches", &["session_id", "ended"]),
    ("list_closed_waiting", &["session_id"]),
    ("get_job_lifecycles", &["session_id"]),
    ("get_job_copy", &["session_id"]),
    ("get_for_you", &["session_id"]),
    ("list_watch_recipes", &["session_id"]),
    ("read_terminal", &["terminal", "lines", "session_id", "until", "regex", "wait_seconds"]),
    ("list_terminals", &["session_id"]),
    ("get_job_time", &["session_id"]),
    ("get_usage_time", &["since", "until", "slowest"]),
    ("get_usage_waste", &["window"]),
    ("get_vitals", &["span", "summary"]),
    ("get_usage_adjustments", &["window"]),
    ("get_job_timeline", &["session_id"]),
    ("get_workflow", &["workflow_id", "source"]),
    ("get_workflow_steps", &["workflow_id", "source"]),
    ("list_workflow_changes", &["workflow_id", "source"]),
    ("list_features", &["project"]),
    ("get_feature_page", &["feature", "section", "project", "files"]),
    ("get_feature_brief", &["feature", "project"]),
    ("get_features_of_path", &["path", "project"]),
    ("get_glossary", &["project"]),
    ("list_test_cases", &["project", "feature", "sub_project", "runnable"]),
    ("get_test_case", &["case"]),
    ("list_uat_rounds", &["project", "feature", "sub_project"]),
    ("get_uat_round", &["round"]),
    ("get_tests_reaching", &["paths"]),
    ("get_sign_ins", &["session_id"]),
    ("list_models", &["fresh"]),
];

/// The query parameters `operation`'s route reads, none where it reads none.
fn queried(operation: &str) -> &'static [&'static str] {
    QUERIES
        .iter()
        .find(|(one, _)| *one == operation)
        .map(|(_, names)| *names)
        .unwrap_or(&[])
}

/// Every tool this door offers: the inventory's `agent_access` column, joined
/// to the route table.
///
/// **The set is the file's and the route is this crate's.** An operation the
/// inventory marks reachable and nothing serves gets an empty path and is
/// listed as not served — which the gate refuses, and which is answered rather
/// than silently dropped if it ever happens.
pub fn offered() -> Vec<Shape> {
    shaped(door::REACHABLE.iter())
}

/// Set on a call the door makes for a Job on your words it placed, and by nothing
/// else. **An extension, never a header**: bytes on the wire cannot carry one.
#[derive(Clone, Copy, Debug)]
pub(crate) struct WordsCalled;

/// Set on every call the door makes, for a Job on your words or not, so the move it leads to
/// says it came through the door. [`WordsCalled`]'s reason for an extension.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DoorCalled;

fn shaped<'a>(rows: impl Iterator<Item = &'a Reachable>) -> Vec<Shape> {
    rows.map(|row| {
        let route = SERVED.iter().find(|route| route.operation == row.operation);
        Shape {
            operation: row.operation,
            method: route.map(|route| route.method).unwrap_or("GET"),
            path: route.map(|route| route.path).unwrap_or(""),
            query: queried(row.operation),
        }
    })
    .collect()
}

/// The Manifest a session is answered inside.
///
/// **Named by the relay, checked by the daemon.** `armada mcp` names the
/// Manifest it walked to; a caller naming none is answered inside the first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scope(String);

impl Scope {
    pub fn of(manifest_id: impl Into<String>) -> Scope {
        Scope(manifest_id.into())
    }

    pub fn named(&self) -> &str {
        &self.0
    }
}

/// The door path a relay standing in `manifest_id` posts to.
pub fn door_within(manifest_id: &str) -> String {
    format!("{DOOR_PATH}?manifest_id={}", door::encoded(manifest_id))
}

/// The door path a relay standing in no Manifest posts to: a hosted session's,
/// in a root Setup has not written `armada.yml` in yet.
///
/// **Said rather than left absent**, because Fleet refuses an absent
/// `?manifest_id=`.
pub fn door_without_a_manifest() -> String {
    format!("{DOOR_PATH}?{WITHOUT_A_MANIFEST}=true")
}

const WITHOUT_A_MANIFEST: &str = "without_manifest";

/// What a hosted session standing in no Manifest is offered, and a project's first mate (`operator`) beside it.
fn rows_without_a_manifest(operator: bool) -> impl Iterator<Item = &'static Reachable> {
    offerable()
        .filter(move |row| WITHOUT_A_MANIFEST_OFFERS.contains(&row.operation) || (operator && OPERATOR_ALSO_OFFERED.contains(&row.operation)))
        .filter(move |row| !(operator && JOB_ONLY.contains(&row.operation)))
        .chain(crate::daemon::operator_rows().filter(move |_| operator))
}

/// The operations a project's first mate is offered, which a test holds against what its rules name.
pub fn offered_to_a_first_mate() -> Vec<&'static str> {
    rows_without_a_manifest(true).map(|row| row.operation).collect()
}

/// The operations a session at that door is offered, which a test holds against what the rules it
/// is told to follow name.
pub fn offered_without_a_manifest() -> &'static [&'static str] {
    WITHOUT_A_MANIFEST_OFFERS
}

/// What a hosted session standing in no Manifest is offered: the permission
/// tool its `--permission-prompt-tool` names, and its own acts, each placed by
/// its connection and none read inside a Manifest.
const WITHOUT_A_MANIFEST_OFFERS: &[&str] = &[
    door::ASKS_A_PERSON,
    "waiting_for",
    "order_waiting",
    "list_closed_waiting",
    "all_done",
    "show_window",
    "withdraw_window",
    "withdraw_sketch",
    "withdraw_document",
    "write_document",
    // His margin threads on its pages, answered in the thread.
    "answer_thread",
    "suggest_edit",
    "archive_artifact",
    "restore_artifact",
    // Another Job's artifact the person tagged, read inside the Job's project.
    "get_artifact",
    "search_project_artifacts",
    "organise_project_artifact",
    "share_project_file_set",
    "get_project_artifact_tree",
    "place_project_artifact",
    "move_project_artifact",
    "remove_project_artifact_placement",
    "add_part",
    "quiz",
    "show_prototype",
    "show_sketch",
    "show_graph",
    "graph_points",
    "withdraw_graph",
    "show_file",
    "record_plan",
    "ask_in_window",
    "propose_draft",
    "withdraw_draft",
    "withdraw_quiz",
    "propose_component",
    "handoff_brief",
    "save_kit_manifest",
    // What the rules tell every Job to call, which a Job in a repository with no
    // `armada.yml` must be able to: its follow-ups, its preview offer, the end of its work, a wrong
    // notice and a bug. An offer from a repository with no `scripts/preview` is refused by Fleet.
    "defer_later",
    "settle_later",
    "offer_preview",
    "withdraw_preview",
    "finish_up",
    "dispute_fleet",
    "report_bug",
    // The two things a Job may send the Operator.
    "raise_conflict",
    "ask_held",
    "withdraw_held",
    "settle_clash",
    // A message to another Job, which a Job in a repository with no `armada.yml` may send too.
    "message_job",
    // A wait on another Job, set and cleared by the Job on itself.
    "wait_on_job",
    "clear_wait",
    // The feature library a Job reads before it searches and writes into before it ends.
    "get_features_of_path",
    "get_feature_brief",
    "get_glossary",
    "write_feature_sections",
    "add_feature_picture",
    "draft_test_cases",
    "import_test_cases",
    "list_test_cases",
    "get_test_case",
    "write_test_case",
    // The Job is placed by its connection, and the new one is held for its person to start.
    "start_another_session",
    // The Jobs it started are read and commanded the same way.
    "list_started_sessions",
    "command_started_sessions",
    // Its For you tab is its own, placed as `waiting_for` is.
    "get_for_you",
    "withdraw_for_you",
    "order_for_you",
    "line_for_you",
    "add_for_you",
    // A watch is the Job's own, placed as `waiting_for` is.
    "start_watch",
    "try_watch",
    "stop_watch",
    "weigh_watch",
    "delete_watch",
    "list_watches",
    "list_watch_recipes",
    "save_watch_recipe",
    // What a Job names as the repository of a start is read here.
    "list_manifests",
    // A request is sent from the Job, not from a repository.
    "send_request",
    "send_requests",
    "get_requests",
    "list_request_runs",
    "get_request_run",
    "save_request_to_collection",
    // The Job's terminals stand in its own worktree or directory, read inside no Manifest.
    "type_in_terminal",
    "read_terminal",
    "list_terminals",
    "show_terminal",
    // The Job browser is the Job's own, read inside no Manifest.
    "browser_open",
    "browser_click",
    "browser_type",
    "browser_snapshot",
    "browser_screenshot",
    "browser_wait_for",
    "browser_evaluate",
    "sign_in",
    "get_sign_ins",
    // The machine's mods, read inside no Manifest: a Mod Job in the mods folder makes them.
    "list_mods",
    "scaffold_mod",
    "validate_mod",
    "try_tracker_mod",
];

/// What the Operator's session is offered beside [`WITHOUT_A_MANIFEST_OFFERS`] and its own rows: the reads
/// and acts that reach every repository Fleet serves, where a call names its repository itself. The
/// Operator stands in no Manifest, so nothing here is narrowed to one. **No merge**: the first mate orders and
/// holds, and never merges.
const OPERATOR_ALSO_OFFERED: &[&str] = &[
    "list_sessions",
    "list_worktrees",
    "get_pull_request",
    "get_pull_request_detail",
    "tell_session",
    // A pause that lands where a turn ends. `stop_session`, which ends a runaway turn at once, is an `Operator` row.
    "pause_session",
    // The machine's load and memory, which a start held for it past the building cap is judged against.
    "get_vitals",
];

/// The acts a Job has and the Operator does not: the end of its work, its plan, its preview, its Later
/// items and its feature sections, and the asks a Job sends the Operator. **Its Needs you list is its
/// own**: a first mate asks him with `waiting_for` and ends its turn, so his box reaches it while he
/// thinks it over, which AskUserQuestion, parking its turn, would not.
/// **Refused by leaving them out**, so the Operator is never told to call one and a call is not a
/// tool this Fleet offers it.
pub(crate) const JOB_ONLY: &[&str] = &[
    "all_done",
    "finish_up",
    "record_plan",
    "offer_preview",
    "withdraw_preview",
    "defer_later",
    "settle_later",
    "raise_conflict",
    "ask_held",
    "withdraw_held",
    "settle_clash",
    "write_feature_sections",
    "add_feature_picture",
    "propose_component",
];

/// The routes that read `?manifest_id=` and, absent it, answer about every
/// repository or the first. The door always names its scope on these.
const NAMES_ITS_SCOPE: &[&str] = &[
    "get_events_since",
    "list_worktrees",
    "list_sessions",
    "who_owns",
    "change_slot_pool",
    "rescue_slot",
    "list_servers",
    "get_manifest_reading",
    "get_manifest_drift",
    "start_server",
    "list_studios",
    // The main checkout's runs, which a Job on your words starts and reads (#1288).
    // Absent a name they answer about the first repository served, so a
    // session standing in another would start and read runs in that one.
    "get_checkout_run_sheet",
    "list_checkout_runs",
    "get_checkout_run_output",
    "start_checkout_run",
    "stop_checkout_run",
    "undo_checkout_run",
    "start_checkout_verify",
    "list_lessons",
    // The Logbook searched is the caller's repository's.
    "recall",
    // The thread that keeps where the words went is the session's own repository's.
    "tell_session",
];

/// Set on every call the door makes, so a `:job_id` resolves inside the
/// session's Manifest. **An extension, never a header**, for [`WordsCalled`]'s
/// reason: Bridge's own `/jobs/:job_id` requests cannot carry one.
#[derive(Clone, Debug)]
pub(crate) struct Scoped(ManifestId);

impl Scoped {
    pub(crate) fn manifest_id(&self) -> ManifestId {
        self.0.clone()
    }
}

/// What a door handler holds: the daemon, for the scope, and the surface every
/// tool call is made against.
///
/// **The surface is a second `Router` over the same state**, not the one this
/// is merged into — a router holding itself is not a value that exists. It is
/// the same table built twice, which costs a clone of a route list at start
/// and nothing afterwards.
pub struct Doorway {
    served: Served,
    surface: Router,
}

/// Cloned per request like every other state on this listener. **Written out
/// rather than derived**, because `#[derive(Clone)]` would demand `D: Clone`
/// and the daemon is held by `Arc` precisely so it is not.
impl Clone for Doorway {
    fn clone(&self) -> Doorway {
        Doorway {
            served: self.served.clone(),
            surface: self.surface.clone(),
        }
    }
}

pub fn mounted(served: Served, surface: Router) -> Router {
    Router::new()
        .route(
            DOOR_PATH,
            post(called).get(no_stream).delete(no_stream),
        )
        .layer(axum::extract::DefaultBodyLimit::max(MOST_A_CALL_MAY_BE))
        .with_state(Doorway { served, surface })
}

/// One JSON-RPC message in, at most one out.
///
/// A notification is acknowledged with 202 and no body, for
/// JSON-RPC forbids answering one.
async fn called(
    State(doorway): State<Doorway>,
    request: axum::extract::Request,
) -> Response {
    let (parts, body) = request.into_parts();
    let named = Query::<InManifest>::try_from_uri(&parts.uri)
        .ok()
        .and_then(|Query(scope)| scope.manifest());
    let caller = crate::mcp::who_called(&parts);
    let placed = Placed::of(doorway.served.admitting(), caller).await;
    let body = match axum::body::to_bytes(body, MOST_A_CALL_MAY_BE).await {
        Ok(body) => body,
        // Answered as unreadable bytes.
        Err(_) => Bytes::new(),
    };
    if Query::<Relayed>::try_from_uri(&parts.uri)
        .is_ok_and(|Query(relayed)| relayed.without_manifest)
    {
        return match without_a_manifest(&doorway, &body, &placed, caller).await {
            Some(answered) => answering(answered),
            None => StatusCode::ACCEPTED.into_response(),
        };
    }
    // **A Job on your words reads against everything it could be
    // offered**, so a call outside its reach is refused by name below rather
    // than answered as a tool that does not exist.
    let shapes = match placed.is_narrowed() {
        false => offered(),
        true => shaped(offerable()),
    };
    let answered = match door::read(&body, &shapes) {
        Asked::Nothing => return StatusCode::ACCEPTED.into_response(),
        Asked::Ping { id } => Answered::Ping { id },
        Asked::Tools { id } => Answered::Tools {
            id,
            shapes: within(shapes, &placed),
            always_loads: doorway.served.admitting().always_loads(),
        },
        Asked::NoSuchMethod { id, named } => Answered::NoSuchMethod { id, named },
        Asked::Unreadable { why } => Answered::Unreadable { why },
        // Refused as a tool error and never a status code, for the reason the
        // Drone's endpoint refuses that way: an agent reads the one and can
        // only retry the other.
        Asked::NotACall { id, why } => Answered::Refused { id, why },
        Asked::Handshake { id, revision } => match doorway.scope(named).await {
            Ok(scope) => Answered::Handshake {
                id,
                revision,
                scope: scope.named().to_string(),
            },
            Err(why) => Answered::Refused { id, why },
        },
        Asked::Call { id, call } => match doorway.scope(named).await {
            Err(why) => Answered::Refused { id, why },
            Ok(_) if !placed.may(call.operation) => Answered::Refused {
                id,
                why: placed.refusing(call.operation),
            },
            Ok(scope) => match within_scope(&call, &scope) {
                Ok(call) => {
                    operator_served(&doorway, &placed, id, &call, caller, Some(&scope)).await
                }
                Err(why) => Answered::Refused { id, why },
            },
        },
    };
    answering(answered)
}

/// `?without_manifest=` on the door, which [`door_without_a_manifest`] sets.
#[derive(serde::Deserialize)]
struct Relayed {
    #[serde(default)]
    without_manifest: bool,
}

/// One message from a relay standing in no Manifest.
///
/// **Only a hosted session is answered**, because what is offered is that
/// session's own acts and nothing else here has any. Anyone else is told so at
/// the handshake and listed nothing.
async fn without_a_manifest(
    doorway: &Doorway,
    body: &[u8],
    placed: &Placed,
    caller: crate::mcp::Caller,
) -> Option<Answered> {
    let session = placed.is_a_hosted_session();
    let operator = placed.is_the_operator();
    let shapes = match session {
        true => shaped(rows_without_a_manifest(operator)),
        false => Vec::new(),
    };
    Some(match door::read(body, &shapes) {
        Asked::Nothing => return None,
        Asked::Ping { id } => Answered::Ping { id },
        Asked::Tools { id } => Answered::Tools { id, shapes: shapes.into_iter().filter(|shape| !placed.is_withheld(shape.operation)).collect(), always_loads: doorway.served.admitting().always_loads() },
        Asked::NoSuchMethod { id, named } => Answered::NoSuchMethod { id, named },
        Asked::Unreadable { why } => Answered::Unreadable { why },
        Asked::Handshake { id, revision } if session => {
            Answered::WithoutAManifest { id, revision }
        }
        Asked::Handshake { id, revision } => Answered::Unreachable {
            id,
            revision,
            why: String::from(NO_SESSION_HERE),
        },
        Asked::NotACall { id, why } if session => Answered::Refused {
            id,
            why: format!(
                "{why}. This repository has no armada.yml yet, so only this job's own acts \
                 are served here"
            ),
        },
        Asked::NotACall { id, .. } => Answered::Refused {
            id,
            why: String::from(NO_SESSION_HERE),
        },
        // **The Operator's reach is read here too**, against every row it could be offered, so an act its project
        // switched off is refused by the switch's name and not as a tool that does not exist.
        Asked::Call { id, call } => operator_served(doorway, placed, id, &call, caller, None).await,
    })
}

/// A call through the door: refused where the Operator's gate holds it, and served otherwise.
///
/// **The first mate's every call that is not a read is kept by Fleet** (`Admitting::first_mate_acted`), done or
/// refused, so what it did is in a record and not in what it says it did. A read is not kept.
async fn operator_served(
    doorway: &Doorway,
    placed: &Placed,
    id: door::CallId,
    call: &door::Call,
    caller: crate::mcp::Caller,
    scope: Option<&Scope>,
) -> Answered {
    let kept = placed.is_the_operator() && call.method != "GET";
    let admitting = doorway.served.admitting();
    // Its own project named by name is read as its id, before the gate asks whose project the call names, and its reads
    // are narrowed where it named nothing narrower.
    let resolved = match placed.is_the_operator() {
        true => admitting.call_resolved(caller, call).await,
        false => None,
    };
    let call = resolved.as_ref().unwrap_or(call);
    if let Some(why) = operator_held(doorway, placed, call, caller).await {
        if kept {
            admitting.first_mate_acted(caller, call, None, Err(&why)).await;
        }
        return Answered::Refused { id, why };
    }
    let foreseen = match kept {
        true => admitting.first_mate_foresees(caller, call).await,
        false => None,
    };
    let answer = doorway.through(call, placed, scope, caller).await;
    if kept {
        let failed = (answer.status >= 300).then(|| String::from_utf8_lossy(&answer.body).into_owned());
        let outcome = match &failed {
            None => Ok(answer.body.as_slice()),
            Some(said) => Err(said.as_str()),
        };
        admitting.first_mate_acted(caller, call, foreseen, outcome).await;
    }
    Answered::Served { id, answer }
}

/// Why the Operator's call is refused before the surface sees it: its project switched the act off, it is open only
/// while he has said so lately, or it names something outside its project. `None` for any other caller.
async fn operator_held(
    doorway: &Doorway,
    placed: &Placed,
    call: &door::Call,
    caller: crate::mcp::Caller,
) -> Option<String> {
    if !placed.is_the_operator() {
        return None;
    }
    if let Some(why) = placed.held_back(call.operation) {
        return Some(why);
    }
    doorway.served.admitting().call_held(caller, call).await
}

const NO_SESSION_HERE: &str = "this directory has no armada.yml, and this connection is not a \
     job Armada is hosting, so nothing here is answered";

fn answering(answered: Answered) -> Response {
    match door::answer(answered) {
        Ok(body) => (
            StatusCode::OK,
            [(header::CONTENT_TYPE, "application/json")],
            body,
        )
            .into_response(),
        // Unreachable for plain data, and answered rather than panicked: a
        // panic here drops the connection an agent's whole session runs on.
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// The tools a caller is listed: every shape for any agent, and only what the
/// reach decided for a Job on your words.
fn within(shapes: Vec<Shape>, placed: &Placed) -> Vec<Shape> {
    shapes
        .into_iter()
        .filter(|shape| placed.listed(shape.operation))
        .collect()
}

impl Doorway {
    /// The Manifest this session is answered inside.
    ///
    /// **Asked per call rather than held.** A session that outlived a
    /// Manifest reload would be answering inside one Fleet no longer serves,
    /// and the read is a field on a struct.
    async fn scope(&self, named: Option<ManifestId>) -> Result<Scope, String> {
        match self.served.queries().scope(named).await {
            Ok(manifest_id) => Ok(Scope::of(manifest_id.as_str())),
            Err(refusal) => Err(format!(
                "this Fleet could not say which Manifest your job is inside, so nothing \
                 can be answered within one: {}",
                refusal.error().message
            )),
        }
    }

    /// One tool call, made against the surface inside `scope`. `placed`
    /// marks it for the route that records who acted.
    async fn through(
        &self,
        call: &door::Call,
        placed: &Placed,
        scope: Option<&Scope>,
        caller: crate::mcp::Caller,
    ) -> Answer {
        if let Some(scope) = scope {
            if let Some(why) = self.elsewhere(call, scope).await {
                return refused_here(call, &why);
            }
        }
        let path = match scope {
            Some(scope) => as_an_agent_reads(call, scoped_path(call, scope)),
            None => as_an_agent_reads(call, call.path.clone()),
        };
        let request = Request::builder()
            .method(call.method)
            .uri(&path)
            .header(header::CONTENT_TYPE, "application/json")
            .body(axum::body::Body::from(
                call.body.clone().unwrap_or_default(),
            ));
        let Ok(mut request) = request else {
            return unanswerable(call, "that call did not make a request");
        };
        placed.mark(&mut request);
        request.extensions_mut().insert(DoorCalled);
        request
            .extensions_mut()
            .insert(crate::acting::DoorCaller(caller));
        if let Some(scope) = scope {
            request
                .extensions_mut()
                .insert(Scoped(ManifestId::carried(scope.named())));
        }
        // Infallible: the surface's error type is `Infallible`, so a failure
        // here is a request that was never made rather than a route that
        // refused — and a refusal comes back as a status like any other.
        let response = match self.surface.clone().oneshot(request).await {
            Ok(response) => response,
            Err(_) => return unanswerable(call, "the surface did not answer"),
        };
        let status = response.status().as_u16();
        let media_type = response
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or("application/json")
            .to_string();
        let body = axum::body::to_bytes(response.into_body(), MOST_A_RESPONSE_MAY_BE)
            .await
            .map(|bytes| bytes.to_vec())
            .unwrap_or_default();
        Answer {
            status,
            media_type,
            body,
            whole_at: path,
            narrowed_by: queried(call.operation),
            parts: call.parts,
        }
    }
}

/// The call as the session's scope allows it: refused where it names another
/// Manifest.
fn within_scope(call: &door::Call, scope: &Scope) -> Result<door::Call, String> {
    if let Some(named) = call
        .manifest_id
        .as_deref()
        .filter(|named| *named != scope.named())
    {
        return Err(format!(
            "this job is answered only about Manifest `{}`, the one it stands in, and \
             `{}` named `{named}`",
            scope.named(),
            call.operation
        ));
    }
    Ok(call.clone())
}

impl Doorway {
    /// Why a call naming a server by id is not the session's to make:
    /// another repository owns it. `None` lets the route answer, a miss included.
    async fn elsewhere(&self, call: &door::Call, scope: &Scope) -> Option<String> {
        let daemon = self.served.queries();
        let within = ManifestId::carried(scope.named());
        let (what, id) = match call.operation {
            "stop_server" => {
                let id = door::named_in(call.body.as_deref()?, "id")?;
                let every = daemon.list_servers(None).await.ok()?;
                let mine = daemon.list_servers(Some(within)).await.ok()?;
                let held = |list: &ipc::ServerList| list.servers.iter().any(|one| one.id == id);
                if !held(&every) || held(&mine) {
                    return None;
                }
                ("server", id)
            }
            _ => return None,
        };
        Some(format!(
            "{what} `{id}` belongs to another repository, and this job is answered only \
             about Manifest `{}`, the one it stands in",
            scope.named()
        ))
    }
}

/// A call the door refused before the surface saw it, answered as a tool error.
fn refused_here(call: &door::Call, why: &str) -> Answer {
    Answer {
        status: 403,
        media_type: "text/plain".to_string(),
        body: why.as_bytes().to_vec(),
        whole_at: call.path.clone(),
        narrowed_by: &[],
        parts: call.parts,
    }
}

/// The call's path, with the session's Manifest named where the route reads
/// one. **Replaced, never appended beside another.**
fn scoped_path(call: &door::Call, scope: &Scope) -> String {
    if !NAMES_ITS_SCOPE.contains(&call.operation) {
        return call.path.clone();
    }
    let (path, query) = call.path.split_once('?').unwrap_or((&call.path, ""));
    let mut pairs: Vec<String> = query
        .split('&')
        .filter(|pair| !pair.is_empty() && !pair.starts_with("manifest_id="))
        .map(str::to_string)
        .collect();
    pairs.push(format!("manifest_id={}", door::encoded(scope.named())));
    format!("{path}?{}", pairs.join("&"))
}

/// `list_sessions` answers an agent a line a Session and only the live ones: whole, the ledger
/// is 696 KB against this door's 64 KiB. `list_features` answers a line a feature: whole, with
/// what Bridge draws beside each, 95 features were 65,755 bytes (armada-7oxr). The view is forced
/// and is not among [`QUERIES`], so an agent cannot ask for the wide one; a Session's state is a
/// default it can set to `ended`.
fn as_an_agent_reads(call: &door::Call, path: String) -> String {
    if call.operation != "list_sessions" && call.operation != "list_features" {
        return path;
    }
    let (route, query) = path.split_once('?').unwrap_or((&path, ""));
    let mut pairs: Vec<&str> = query
        .split('&')
        .filter(|pair| !pair.is_empty() && !pair.starts_with("view="))
        .collect();
    if call.operation == "list_sessions" && !pairs.iter().any(|pair| pair.starts_with("state=")) {
        pairs.push("state=live");
    }
    pairs.push("view=summary");
    format!("{route}?{}", pairs.join("&"))
}

/// The most a surface answer may weigh before the door stops reading it.
///
/// **Far above the cap the answer is cut to**, so what an agent is told is
/// *cut at 65536 of 900000* rather than a body that silently ended. A diff
/// larger than this is one no session was going to hold either way.
const MOST_A_RESPONSE_MAY_BE: usize = 16 * 1024 * 1024;

/// A call the transport could not make or could not read back. **A 500 in the
/// answer, never a dropped connection**, so the agent reads a sentence.
fn unanswerable(call: &door::Call, why: &str) -> Answer {
    Answer {
        status: 500,
        media_type: "text/plain".to_string(),
        body: format!("{why}: {} {}", call.method, call.path).into_bytes(),
        whole_at: call.path.clone(),
        narrowed_by: &[],
        parts: call.parts,
    }
}

/// There is no server-initiated stream and no session to end.
async fn no_stream() -> Response {
    StatusCode::METHOD_NOT_ALLOWED.into_response()
}
