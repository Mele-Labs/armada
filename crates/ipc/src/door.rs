//! The agent's door: the HTTP surface, spoken as MCP.
//!
//! **A second path on the listener, not a second surface.** Every tool below
//! is one row of `operations/` reached at the route `api` already serves,
//! so nothing here answers a question the HTTP surface does not.
//!
//! The tool set is [`REACHABLE`], emitted by `build.rs` from the inventory's
//! own `agent_access` column. A list written by hand is how a tool gets added
//! to the file and stays unreachable. [`ON_YOUR_WORDS`] is the `On your words` rows,
//! offered to a Job on your words alone for everything a person may ask it to do
//! (`#1150`). Neither reaches a plain agent door session.

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::codec::{encode, Unencodable};

mod parts;
pub use parts::{Parts, PART_FROM};

/// The JSON-RPC call id, carried back untouched.
///
/// Opaque on purpose: the spec allows a string or a number and a server that
/// re-typed one would answer a call the client cannot match to its request.
/// Nothing outside this module constructs one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallId(Value);

impl CallId {
    /// The id a message arrived with.
    pub(crate) fn of(value: Value) -> CallId {
        CallId(value)
    }
}

/// One operation an agent may reach, as the inventory names it.
pub struct Reachable {
    pub operation: &'static str,
    pub kind: &'static str,
    pub description: &'static str,
    /// The harness loads it at the session's start, not behind a search: `always_loaded = true`.
    pub always_loaded: bool,
}

include!(concat!(env!("OUT_DIR"), "/reachable.rs"));

/// The name this server is registered under in an agent's MCP configuration.
///
pub const SERVER: &str = "armada-fleet";

/// The one tool on this door the CLI calls rather than the model:
/// `--permission-prompt-tool`, which every call a Job's own settings
/// do not cover is put to. `#1389`.
///
/// **Its arguments are the harness's, not this inventory's.** Every other tool
/// here takes path segments and a `body`; this one takes `tool_name`, `input`
/// and `tool_use_id`, which is the shape spike 15 measured the CLI sending. The
/// two places that shape is honoured are [`requested`] and [`tool`], both keyed
/// on this name.
pub const ASKS_A_PERSON: &str = "ask_the_person";

/// The tools an agent knows by a Job name: `(tool, operation)`.
///
/// **The operation keeps its Session name, because that is the wire** (the file in
/// `operations/`, the route and the daemon's method). The door lists a tool by its Job name and
/// answers a call by either, so a running agent that listed its tools before the rename, and a
/// mod that names the old one, keep working.
pub const RENAMED: &[(&str, &str)] = &[
    ("start_another_job", "start_another_session"),
    ("list_started_jobs", "list_started_sessions"),
    ("command_started_jobs", "command_started_sessions"),
    ("fork_this_job", "fork_this_session"),
    ("list_jobs", "list_sessions"),
    ("move_job", "move_session"),
];

/// The name `operation` is listed under: its Job name where it has one.
fn tool_named(operation: &str) -> &str {
    RENAMED
        .iter()
        .find(|(_, one)| *one == operation)
        .map(|(tool, _)| *tool)
        .unwrap_or(operation)
}

/// The operation a called name answers for: the name itself unless it is a Job name in [`RENAMED`].
fn operation_named(called: &str) -> &str {
    RENAMED
        .iter()
        .find(|(tool, _)| *tool == called)
        .map(|(_, operation)| *operation)
        .unwrap_or(called)
}

/// The MCP revision answered when a client names none: the methods have been
/// identical across every revision.
const ASSUMED_REVISION: &str = "2025-06-18";

/// A method this server does not implement.
const NO_SUCH_METHOD: i64 = -32601;
/// Bytes that were not JSON-RPC at all.
const UNREADABLE: i64 = -32700;

/// The most one tool answer may weigh.
///
/// **A cap that says it capped.** Everything an agent pulls in stays in its
/// session for the rest of it, so a whole patch is a real cost — and a door
/// that refused instead would leave an agent unable to read its own work.
pub const MOST_A_TOOL_MAY_ANSWER: usize = 64 * 1024;

/// Where one operation is served, handed in by the crate that holds the route
/// table. **`path` empty is an operation the inventory names and nothing
/// serves**, which the gate refuses and this still answers honestly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape {
    pub operation: &'static str,
    pub method: &'static str,
    pub path: &'static str,
    /// The query parameters the route reads, if any. A handler's fact, so it
    /// comes from the same file the path does.
    pub query: &'static [&'static str],
}

impl Shape {
    /// The `:segment` names in the path, in order.
    pub fn segments(&self) -> impl Iterator<Item = &'static str> {
        self.path
            .split('/')
            .filter_map(|part| part.strip_prefix(':'))
    }

    fn takes_a_body(&self) -> bool {
        self.method == "POST"
    }
}

/// One tool call, as a request on the HTTP surface.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
    pub operation: &'static str,
    pub method: &'static str,
    /// The path with every segment filled and the query appended.
    pub path: String,
    /// The JSON body, on a command. `None` on a read.
    pub body: Option<String>,
    /// The Manifest the call's arguments named, as a segment or not. A door
    /// scoped to one compares it rather than letting a route choose.
    pub manifest_id: Option<String>,
    /// The Drone the call's arguments named, which a scoped door checks the
    /// owner of.
    pub drone_id: Option<String>,
    /// Whether a cut answer can be read on, and the byte the agent asked to start at.
    pub parts: Parts,
}

/// One message read off the door.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    /// A notification, or a message with no id. Acknowledged, never answered.
    Nothing,
    Handshake {
        id: CallId,
        revision: String,
    },
    Ping {
        id: CallId,
    },
    Tools {
        id: CallId,
    },
    Call {
        id: CallId,
        call: Call,
    },
    /// A call this door would not make. **A tool error and never a status
    /// code**: an agent reads the one and can only retry the other.
    NotACall {
        id: CallId,
        why: String,
    },
    NoSuchMethod {
        id: CallId,
        named: String,
    },
    Unreadable {
        why: String,
    },
}

/// What the HTTP surface answered one tool call with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    pub status: u16,
    /// What the response said it was. An `image/*` is answered as an image
    /// block, and everything else as text.
    pub media_type: String,
    pub body: Vec<u8>,
    /// The route that serves this whole, named where an image is too large to
    /// carry. Text is read on in [`Parts`] instead.
    pub whole_at: String,
    /// The query parameters the tool takes, which an agent can set to be
    /// answered less. Named in a capped answer, because a route it is told to
    /// fetch whole is a route it would pull in whole.
    pub narrowed_by: &'static [&'static str],
    /// The call's own [`Call::parts`]: which window of the text to send.
    pub parts: Parts,
}

/// What the door sends back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answered {
    Handshake {
        id: CallId,
        revision: String,
        /// The Manifest every answer to this session is given inside.
        scope: String,
    },
    /// A handshake answered by something standing in front of a Fleet it
    /// cannot reach — `#698`'s relay, where the caller's directory resolves to
    /// no Manifest, or to one this machine's Fleet is not serving, or where no
    /// Fleet is running at all.
    ///
    /// **A handshake that succeeds and offers nothing**, rather than a
    /// connection that fails. A client whose server would not start shows its
    /// person a red line and shows the model nothing; this way the reason is
    /// in the session, in the place the model reads before it asks.
    Unreachable {
        id: CallId,
        revision: String,
        why: String,
    },
    /// A handshake for a hosted session standing in no Manifest: Setup's, in a
    /// root it has not written `armada.yml` in yet. Its own acts are served, and
    /// nothing that is answered inside a Manifest.
    WithoutAManifest {
        id: CallId,
        revision: String,
    },
    Ping {
        id: CallId,
    },
    Tools {
        id: CallId,
        shapes: Vec<Shape>,
        /// The `_meta` key the agent's harness reads as loading a tool at the start, marked on
        /// each row the inventory names `always_loaded`. `None` marks none.
        always_loads: Option<&'static str>,
    },
    Served {
        id: CallId,
        answer: Answer,
    },
    Refused {
        id: CallId,
        why: String,
    },
    NoSuchMethod {
        id: CallId,
        named: String,
    },
    Unreadable {
        why: String,
    },
}

/// The envelope, before anything is known about the method.
#[derive(serde::Deserialize)]
struct Envelope {
    #[serde(default)]
    id: Option<Value>,
    method: String,
    #[serde(default)]
    params: Option<Value>,
}

/// Read one message. **The only place on this door that parses JSON.**
pub fn read(bytes: &[u8], shapes: &[Shape]) -> Asked {
    let envelope: Envelope = match serde_json::from_slice(bytes) {
        Ok(envelope) => envelope,
        Err(why) => {
            return Asked::Unreadable {
                why: why.to_string(),
            }
        }
    };
    if envelope.method.starts_with("notifications/") {
        return Asked::Nothing;
    }
    let Some(id) = envelope.id.map(CallId::of) else {
        return Asked::Nothing;
    };
    match envelope.method.as_str() {
        "initialize" => Asked::Handshake {
            id,
            revision: revision(envelope.params.as_ref()),
        },
        "ping" => Asked::Ping { id },
        "tools/list" => Asked::Tools { id },
        "tools/call" => called(id, envelope.params.as_ref(), shapes),
        other => Asked::NoSuchMethod {
            id,
            named: other.to_string(),
        },
    }
}

fn revision(params: Option<&Value>) -> String {
    params
        .and_then(|params| params.get("protocolVersion"))
        .and_then(|version| version.as_str())
        .unwrap_or(ASSUMED_REVISION)
        .to_string()
}

/// One `tools/call`, turned into a request or refused.
fn called(id: CallId, params: Option<&Value>, shapes: &[Shape]) -> Asked {
    let named = params
        .and_then(|params| params.get("name"))
        .and_then(|name| name.as_str())
        .unwrap_or_default();
    let wanted = operation_named(named);
    let Some(shape) = shapes.iter().find(|shape| shape.operation == wanted) else {
        return Asked::NotACall {
            id,
            why: format!("`{named}` is not a tool this Fleet offers. Call `tools/list`"),
        };
    };
    if shape.path.is_empty() {
        return Asked::NotACall {
            id,
            why: format!(
                "`{named}` is named in this Fleet's operation inventory and is served at no \
                 route, so there is nothing to call"
            ),
        };
    }
    let empty = Map::new();
    let arguments = params
        .and_then(|params| params.get("arguments"))
        .and_then(|arguments| arguments.as_object())
        .unwrap_or(&empty);
    match requested(shape, arguments) {
        Ok(call) => Asked::Call { id, call },
        Err(why) => Asked::NotACall { id, why },
    }
}

/// Fill the path's segments, append the query, and take the body.
fn requested(shape: &Shape, arguments: &Map<String, Value>) -> Result<Call, String> {
    let mut path = String::new();
    for part in shape.path.split('/').skip(1) {
        path.push('/');
        match part.strip_prefix(':') {
            None => path.push_str(part),
            Some(name) => match arguments.get(name).and_then(said) {
                // **Refused rather than defaulted.** A missing segment would
                // otherwise reach a route as the empty string, which resolves
                // to a different Job's worth of nothing.
                None => return Err(format!("`{name}` is required and was not given")),
                Some(value) => path.push_str(&encoded(&value)),
            },
        }
    }
    let asked: Vec<String> = shape
        .query
        .iter()
        .filter_map(|name| {
            let value = arguments.get(*name).and_then(said)?;
            Some(format!("{name}={}", encoded(&value)))
        })
        .collect();
    if !asked.is_empty() {
        path.push('?');
        path.push_str(&asked.join("&"));
    }
    let body = match (shape.takes_a_body(), shape.operation == ASKS_A_PERSON) {
        (false, _) => None,
        // The harness sends its three fields at the top level and knows nothing
        // of this door's `body` convention, so the arguments *are* the body.
        (true, true) => Some(serde_json::to_string(arguments).map_err(|why| why.to_string())?),
        // **An empty object where nothing was sent**, because every command on
        // this seam decodes a body and a request with none is a 400 an agent
        // cannot act on. A command that takes no fields decodes `{}`.
        (true, false) => Some(match arguments.get("body") {
            Some(body) => serde_json::to_string(body).map_err(|why| why.to_string())?,
            None => String::from("{}"),
        }),
    };
    Ok(Call {
        operation: shape.operation,
        method: shape.method,
        path,
        body,
        manifest_id: arguments.get("manifest_id").and_then(said),
        drone_id: arguments.get("drone_id").and_then(said),
        parts: parts_asked(shape, arguments)?,
    })
}

/// The window a read asked for with [`PART_FROM`], from the start where it named none.
fn parts_asked(shape: &Shape, arguments: &Map<String, Value>) -> Result<Parts, String> {
    if shape.method != "GET" {
        return Ok(Parts::Command);
    }
    let from = match arguments.get(PART_FROM) {
        None | Some(Value::Null) => 0,
        Some(given) => said(given).and_then(|from| from.parse().ok()).ok_or_else(|| {
            format!("`{PART_FROM}` is a byte offset, a whole number such as a cut answer names")
        })?,
    };
    Ok(Parts::Read { tool: tool_named(shape.operation), from })
}

/// A proposal's body with its owner set to `manifest_id`, or the sentence
/// refusing one that names another. **The one body this door rewrites.**
pub fn owned_by(body: &str, manifest_id: &str) -> Result<String, String> {
    let mut value: Value =
        serde_json::from_str(body).map_err(|why| format!("that body is not JSON: {why}"))?;
    let Some(fields) = value.as_object_mut() else {
        return Err(String::from("that body is not a JSON object"));
    };
    match fields.get("owner_manifest_id").and_then(Value::as_str) {
        Some(named) if named != manifest_id => {
            return Err(format!(
                "this job is answered only about Manifest `{manifest_id}`, the one it \
                 stands in, and that proposal names `{named}`. Leave `owner_manifest_id` out"
            ))
        }
        _ => {}
    }
    fields.insert(
        "owner_manifest_id".to_string(),
        Value::String(manifest_id.to_string()),
    );
    encode(&value).map_err(|why| why.to_string())
}

/// One top-level field of a JSON body, as text.
pub fn named_in(body: &str, field: &str) -> Option<String> {
    let value: Value = serde_json::from_str(body).ok()?;
    said(value.get(field)?)
}

/// One argument as text. A number or a boolean is taken as written, because a
/// client that sent `since: 12` meant the same thing as `since: "12"`.
fn said(value: &Value) -> Option<String> {
    match value {
        Value::String(said) => Some(said.clone()),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(yes) => Some(yes.to_string()),
        _ => None,
    }
}

/// Percent-encode what cannot ride in a path segment or a query value.
///
/// **By hand, because the gate keeps this crate's dependencies to two.** The
/// unreserved set is RFC 3986's; everything else is escaped, which is safe in
/// both positions even where it need not have been.
pub fn encoded(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(byte as char)
            }
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

/// Write one answer. The JSON shapes live here and nowhere else.
pub fn answer(answered: Answered) -> Result<String, Unencodable> {
    let value = match answered {
        Answered::Handshake {
            id,
            revision,
            scope,
        } => result(
            id,
            json!({
                "protocolVersion": revision,
                "capabilities": { "tools": {} },
                "serverInfo": { "name": SERVER, "version": env!("CARGO_PKG_VERSION") },
                "instructions": instructions(&scope),
            }),
        ),
        Answered::Unreachable { id, revision, why } => result(
            id,
            json!({
                "protocolVersion": revision,
                "capabilities": { "tools": {} },
                "serverInfo": { "name": SERVER, "version": env!("CARGO_PKG_VERSION") },
                "instructions": why,
            }),
        ),
        Answered::WithoutAManifest { id, revision } => result(
            id,
            json!({
                "protocolVersion": revision,
                "capabilities": { "tools": {} },
                "serverInfo": { "name": SERVER, "version": env!("CARGO_PKG_VERSION") },
                "instructions": WITHOUT_A_MANIFEST,
            }),
        ),
        Answered::Ping { id } => result(id, json!({})),
        Answered::Tools { id, shapes, always_loads } => {
            result(id, json!({ "tools": listed(&shapes, always_loads) }))
        }
        Answered::Served { id, answer } => result(id, served(&answer)),
        Answered::Refused { id, why } => result(id, said_as(&why, true)),
        Answered::NoSuchMethod { id, named } => {
            failed(Some(id), NO_SUCH_METHOD, format!("no such method: {named}"))
        }
        Answered::Unreadable { why } => failed(None, UNREADABLE, format!("not JSON-RPC: {why}")),
    };
    encode(&value)
}

/// What the session is told at the handshake.
///
/// **The scope and the polling obligation**, which `docs/contracts/agent-prompt.md`
/// says an agent is told at session start. Said here as well as in a prompt so
/// a client that reaches this door with no prompt behind it still learns both.
fn instructions(scope: &str) -> String {
    format!(
        "Every answer is inside Manifest {scope}; nothing outside it is reachable through this \
         server. There is no event stream here — call `get_events_since` with the `upto` cursor \
         from your last call at the start of each turn, and fetch detail through the other tools \
         only where it bears on what was asked. An answer larger than {MOST_A_TOOL_MAY_ANSWER} \
         bytes is cut and says so; a read's cut names the `{PART_FROM}` to call the same tool \
         with for the next part."
    )
}

/// What a session standing in no Manifest is told at the handshake.
const WITHOUT_A_MANIFEST: &str = "No armada.yml is served here, so nothing here is \
     answered inside a Manifest: no other Jobs, Drones, runs or servers. This job's own acts are \
     served — what it is waiting for, its follow-ups and watches, that it is finished and done, a \
     bug or a wrong notice reported, a page shown or asked about in the window, a sketch drawn, a \
     Job started in a repository, the Manifests Fleet holds, and the mods on this machine — and \
     those are the only tools listed.";

/// One sentence added to an answer a relay is carrying through.
///
/// **For `#698`'s one disclosure**: a session resolved upward from a
/// subdirectory is answered about a repository its person may not have thought
/// they were standing in, and the handshake is where a model reads what its
/// session is. A relay cannot write it — the JSON on this door is this module's
/// — and the answer it is adding to is Fleet's, not its own.
///
/// `None` where the bytes are not a handshake carrying instructions, so the
/// caller writes what it was given through unchanged.
pub fn also_saying(answer: &[u8], note: &str) -> Option<String> {
    let mut message: Value = serde_json::from_slice(answer).ok()?;
    let instructions = message.get_mut("result")?.get_mut("instructions")?;
    let said = instructions.as_str()?;
    *instructions = Value::String(format!("{note} {said}"));
    encode(&message).ok()
}

/// Whether a `tools/list` answer offers [`ASKS_A_PERSON`]. A hosted Job's door does; a list
/// asked before Fleet placed the caller as a Job's does not.
pub fn offers_asking(answer: &[u8]) -> bool {
    serde_json::from_slice::<Value>(answer)
        .ok()
        .and_then(|message| message.pointer("/result/tools").and_then(Value::as_array).cloned())
        .is_some_and(|tools| tools.iter().any(|tool| tool.get("name").and_then(Value::as_str) == Some(ASKS_A_PERSON)))
}

/// Every tool, as a client is shown it.
fn listed(shapes: &[Shape], always_loads: Option<&str>) -> Vec<Value> {
    shapes.iter().map(|shape| tool(shape, always_loads)).collect()
}

fn tool(shape: &Shape, always_loads: Option<&str>) -> Value {
    let row = REACHABLE
        .iter()
        .chain(ON_YOUR_WORDS.iter())
        .chain(OPERATOR.iter())
        .find(|row| row.operation == shape.operation);
    let described = row.map(|row| row.description).unwrap_or_default();
    let mut properties = Map::new();
    let mut required = Vec::new();
    for segment in shape.segments() {
        properties.insert(
            segment.to_string(),
            json!({ "type": "string", "description": describe(segment) }),
        );
        required.push(Value::String(segment.to_string()));
    }
    for name in shape.query {
        properties.insert(
            (*name).to_string(),
            json!({ "type": "string", "description": describe_in(shape.operation, name) }),
        );
    }
    if shape.method == "GET" {
        properties.insert(
            PART_FROM.to_string(),
            json!({
                "type": "integer",
                "minimum": 0,
                "description": "Only for the rest of a cut answer: the byte its cut note names. \
                     Absent is the start",
            }),
        );
    }
    if shape.operation == ASKS_A_PERSON {
        properties.insert(
            "tool_name".to_string(),
            json!({ "type": "string", "description": "The tool being asked about" }),
        );
        properties.insert(
            "input".to_string(),
            json!({ "type": "object", "description": "That tool's whole input" }),
        );
        properties.insert(
            "tool_use_id".to_string(),
            json!({ "type": "string", "description": "The harness's id for the call" }),
        );
        required.push(Value::String("tool_name".to_string()));
        required.push(Value::String("input".to_string()));
    } else if shape.takes_a_body() {
        properties.insert(
            "body".to_string(),
            json!({
                "type": "object",
                "description":
                    "The command's own fields, as JSON. Send it empty where the act takes \
                     none. The tool's description names the fields, and a body Fleet cannot \
                     read is refused with its whole shape.",
            }),
        );
    }
    let mut listed = json!({
        "name": tool_named(shape.operation),
        "description": match shape.path.is_empty() {
            true => format!("{described}. NOT SERVED by this Fleet."),
            false => format!("{described}. {} {}", shape.method, shape.path),
        },
        "inputSchema": {
            "type": "object",
            "properties": properties,
            "required": required,
            "additionalProperties": false,
        },
    });
    if let (Some(key), Some(true)) = (always_loads, row.map(|row| row.always_loaded)) {
        listed["_meta"] = json!({ key: true });
    }
    listed
}

/// What one argument names on one tool, where that tool means something other than the
/// other routes that take the same name.
fn describe_in(operation: &str, name: &str) -> String {
    match (operation, name) {
        ("recall", "query") => String::from(
            "Words to look for in the text of every Logbook entry. An entry matching more of them \
             comes first",
        ),
        ("recall", "section") => String::from(
            "`repo`, `habits` or `machine`. Absent, all three",
        ),
        ("list_sessions", "q") => String::from(
            "Finds a Job by its title, a branch, a pull request number or a slot",
        ),
        ("list_sessions", "state") => String::from(
            "`live` (the default) or `ended`. Ended Jobs are never listed unless asked for",
        ),
        ("get_requests", "session_id") => String::from(
            "Your Job's id, only where you run in a terminal. A Job Armada hosts is known by its \
             connection and needs none",
        ),
        ("get_requests", "repository") => String::from(
            "A repository root, as `list_repositories` names it. Absent, your Job's repository",
        ),
        ("list_request_runs" | "get_request_run", "session_id") => String::from(
            "Your Job's id, only where you run in a terminal. A Job Armada hosts is known by its \
             connection and needs none",
        ),
        ("list_request_runs" | "get_request_run", "repository") => String::from(
            "A repository root, as `list_repositories` names it. Absent, your Job's repository",
        ),
        ("list_request_runs", "collection") => String::from(
            "The id of the request's collection, as `get_requests` lists it. A name is not looked up",
        ),
        ("list_request_runs", "request") => String::from(
            "The request's own id, as `get_requests` lists it. A name is not looked up",
        ),
        ("list_request_runs", "by") => String::from(
            "`owner` for the person's sends or `agent` for a Job's. Absent is both",
        ),
        ("list_request_runs", "status") => String::from(
            "`2xx`, `3xx`, `4xx`, `5xx`, or `failed` for a run nothing answered. Absent is every run",
        ),
        ("list_request_runs", "before") => String::from(
            "A run's `id`: only runs older than it, which is how the next page is read from `next`",
        ),
        ("list_request_runs", "limit") => String::from("How many runs to list. Absent is 50; at most 200"),
        ("get_request_run", "id") => String::from("The run, as `list_request_runs` names it"),
        ("read_terminal", "terminal") => String::from(
            "The terminal to read: an ID such as `t2`, as the person hands it to you or `list_terminals` \
             names it. Absent, the one you last typed into or read, else the Job's first open one",
        ),
        ("read_terminal", "until") => String::from(
            "Text to wait for in what the terminal printed since your last `type_in_terminal`, your own \
             text's echo included. Absent, the read does not wait",
        ),
        ("read_terminal", "regex") => String::from(
            "`true` reads `until` as a regular expression. Absent is `false`",
        ),
        ("read_terminal", "wait_seconds") => String::from(
            "How long to wait for `until`. Absent is 10; at most 60. Read only with `until`",
        ),
        ("read_terminal", "lines") => String::from("How many of the last lines to read. Absent is 60; at most 500"),
        ("read_terminal" | "list_terminals", "session_id") => String::from(
            "Your Job's id, only where you run in a terminal. A Job Armada hosts is known by its \
             connection and needs none",
        ),
        ("get_logbook", "repository") => String::from(
            "A repository root, as `list_repositories` names it. Absent, only the habits and this Mac's entries",
        ),
        ("get_logbook", "section") => String::from("`repo`, `habits` or `machine`. Absent is all three"),
        ("list_watches", "ended") => String::from(
            "`true` lists your ended watches too. Absent, only the live ones",
        ),
        ("get_logbook", "state") => String::from("`candidate`, `standing` or `faded`. Absent is every state"),
        ("list_workflow_changes", "source") => String::from("`armada`, `kit` or `repository`: the place whose changes are listed"),
        ("get_vitals", "summary") => String::from(
            "`true` answers the newest reading and the gate alone, with no limits and no change log. A project's \
             first mate gets that unless it passes `false`",
        ),
        ("list_first_mate_acts", "since") => String::from(
            "An RFC 3339 time: only the acts after it. Absent, a project's first mate reads today's, from local midnight",
        ),
        ("list_issues", "state") => String::from("`open` or `closed`. Absent, a project's first mate reads `open`"),
        ("list_issues", "q") => String::from("Words to find in an issue's reference, title, excerpt or labels, any case"),
        ("list_issues", "limit") => String::from(
            "How many issues to answer, newest edit first, with `left_out` saying how many more matched. Absent, a \
             project's first mate reads 30",
        ),
        _ => describe(name),
    }
}

/// What one argument names. The three that appear on more than one route are
/// worth a sentence; the rest are their own name.
fn describe(name: &str) -> String {
    match name {
        "job_id" => String::from(
            "The Job: its id, the handle a person reads, or the number that handle starts with",
        ),
        "manifest_id" => {
            String::from("The Manifest. Your job is scoped to the one you are standing in")
        }
        "drone_id" => String::from("The Drone, as `list_drones` names it"),
        "pid" => String::from("A process the Job holds, as `get_job_resources` lists it"),
        "since" => String::from(
            "The cursor your last call answered with, as `upto`. Nought is the whole stream",
        ),
        "q" => String::from("What a person has typed so far. Empty matches everything"),
        "lands_in" => {
            String::from("Where each fix lands: `armada`, `kit` or `manifest`. Absent is all three")
        }
        "state" => {
            String::from("Which items: `open` (the default), `agreed`, `accepted` or `discarded`")
        }
        "lesson_id" => String::from("The retro item, as `list_lessons` names it"),
        "workflow_id" => String::from("The workflow, as `list_workflows` names it, such as `feature`"),
        "source" => String::from(
            "`armada`, `kit` or `repository`. Absent, the one that runs; present, one it replaced",
        ),
        "feature" => String::from("The feature's slug, as `list_features` names it"),
        "project" => String::from("The project's id. Absent, the project your Job is in"),
        "paths" => String::from("Repository-relative paths, one a line"),
        other => format!("The `{other}` this route names"),
    }
}

/// One answer, capped, with the cut said out loud.
fn served(answer: &Answer) -> Value {
    let failed = answer.status >= 400;
    if answer.media_type.starts_with("image/") {
        return match answer.body.len() <= MOST_A_TOOL_MAY_ANSWER {
            true => json!({
                "content": [{
                    "type": "image",
                    "data": base64(&answer.body),
                    "mimeType": answer.media_type,
                }],
                "isError": failed,
            }),
            // **An image has no window.** A truncated PNG is not a shorter
            // PNG, so there is nothing partial to send and the route is the
            // answer.
            false => said_as(
                &format!(
                    "that image is {} bytes, over the {MOST_A_TOOL_MAY_ANSWER} a tool answer \
                     may carry, and an image cannot be cut. It is at `GET {}` on this Fleet's \
                     HTTP surface",
                    answer.body.len(),
                    answer.whole_at
                ),
                true,
            ),
        };
    }
    let whole = String::from_utf8_lossy(&answer.body);
    // A refusal shorter than the window asked for is read whole: it is not the answer the
    // earlier parts came from, and "past its end" would hide why.
    let window = match answer.parts {
        Parts::Read { tool, from } if failed && from >= whole.len() => Parts::Read { tool, from: 0 },
        asked => asked,
    };
    said_as(&parts::windowed(&whole, window, &asking_for_less(answer.narrowed_by)), failed)
}

/// How to be answered less: the parameters this tool takes, or the plain advice where it takes none.
fn asking_for_less(narrowed_by: &[&str]) -> String {
    match narrowed_by {
        [] => String::from("Ask a narrower question if you can."),
        names => format!(
            "To be answered less, call this tool again with {} set.",
            names
                .iter()
                .map(|name| format!("`{name}`"))
                .collect::<Vec<_>>()
                .join(" or ")
        ),
    }
}

fn result(id: CallId, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn failed(id: Option<CallId>, code: i64, message: String) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": message },
    })
}

/// A tool result. `isError` is what makes a refusal something the model on the
/// other end reads and acts on rather than something its client swallows.
fn said_as(text: &str, is_error: bool) -> Value {
    json!({
        "content": [{ "type": "text", "text": text }],
        "isError": is_error,
    })
}

/// Standard base64, for the one answer that is bytes.
///
/// **Twenty lines rather than a dependency.** This crate is held to two, and
/// an encoder has one shape with a test beneath it.
fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let packed = chunk.iter().enumerate().fold(0u32, |packed, (at, byte)| {
            packed | (*byte as u32) << (16 - 8 * at)
        });
        for at in 0..4 {
            match at <= chunk.len() {
                true => out.push(ALPHABET[(packed >> (18 - 6 * at)) as usize & 0x3F] as char),
                false => out.push('='),
            }
        }
    }
    out
}
