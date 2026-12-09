//! A hosted Job run on the Codex CLI. **The one file that knows how Codex is started and how its
//! events read.** `codex exec` takes one turn and exits, where the Claude CLI stays up between
//! messages, so the keeper runs `armada codex-turns` in its place: it holds the input stream,
//! runs one `codex exec` per turn on the same thread, and writes each turn back as the stream-json
//! lines [`crate::transcript`] already reads. Fleet's reader, the keeper's turn end and the idle
//! detection see one process either way.
//!
//! What Codex has no answer for is left out rather than faked: no write gate (Fleet leases the slot
//! before the first turn), no pictures in a message. The spike page
//! `codex-jobs-spike` holds what was read from the docs and not yet measured.

use std::collections::{BTreeMap, HashSet};
use std::io::{BufRead, Write};
use std::process::{Command, Stdio};
use std::sync::mpsc;

use adapter_traits::{DroneSpawnConfig, Launch, Model, Prompt, Worktree};
use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};

use crate::codex_setup::{proxy_key_into, CodexProxy, CodexProxyKeys};
use crate::hosted_session::{HostedLaunch, HostedRefused};

/// What the ledger calls the harness a Codex Job runs in.
pub const CODEX_HARNESS: &str = "codex";

/// The program the CLI installs as, resolved on the `PATH`.
pub const CODEX_ON_PATH: &str = "codex";

/// The harness as a person picks it in `harness.agent`.
pub const CODEX_HARNESS_NAME: &str = "Codex";

/// The `armada` subcommand that runs a Codex Job's turns.
pub const CODEX_TURNS: &str = "codex-turns";

/// The name the Job's own MCP server is given, as the Claude CLI's door names it.
const DOOR_NAME: &str = "armada-fleet";

/// What the stream calls the model, since Codex does not say which one ran.
const MODEL: &str = CODEX_HARNESS;

/// The Claude CLI's spelling of a line it wrote itself, which [`crate::transcript`] reads as the
/// harness speaking. A failed turn is said that way.
const HARNESS_SPEAKS: &str = "<synthetic>";

/// A string as a TOML basic string, on one line, for a `--config` value.
pub(crate) fn toml_string(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('"');
    for c in text.chars() {
        match c {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            '\n' => quoted.push_str("\\n"),
            '\r' => quoted.push_str("\\r"),
            '\t' => quoted.push_str("\\t"),
            c if c.is_control() => quoted.push_str(&format!("\\u{:04X}", c as u32)),
            c => quoted.push(c),
        }
    }
    quoted.push('"');
    quoted
}

/// The keeper's launch of a Codex Job: `armada codex-turns`, which runs `codex` for each turn.
///
/// `exe` is this binary, which is both the turn runner and the Job's door (`door_args` after it).
/// `thread` is the file the Codex thread id is kept in, so a restarted keeper resumes the thread.
///
/// **Full access and no approvals**: a Job pushes, calls `gh` and `armada job`, and writes the
/// main checkout's git metadata from its slot, all of which the workspace sandbox refuses. Fleet
/// leases the slot before the process starts, so the directory is already the Job's own.
pub fn render_codex(
    hosted: &HostedLaunch,
    codex: &str,
    exe: &str,
    door_args: &[&str],
    thread: &str,
) -> Result<Launch, HostedRefused> {
    render_codex_through(hosted, codex, exe, door_args, thread, None)
}

/// [`render_codex`], sent through `proxy` where there is one: its `--config` values on every turn,
/// and its key put on each turn's environment by the turn runner, so the launch never holds it.
pub fn render_codex_through(
    hosted: &HostedLaunch,
    codex: &str,
    exe: &str,
    door_args: &[&str],
    thread: &str,
    proxy: Option<&CodexProxy>,
) -> Result<Launch, HostedRefused> {
    let door_env: Vec<String> = hosted
        .environment()
        .vars()
        .iter()
        .filter(|(name, _)| name.starts_with("ARMADA_"))
        .map(|(name, value)| format!("{name} = {}", toml_string(value)))
        .collect();
    let door_args: Vec<String> = door_args.iter().map(|arg| toml_string(arg)).collect();
    let mut args: Vec<String> = vec![
        CODEX_TURNS.into(),
        hosted.session().into(),
        thread.into(),
        "--".into(),
        codex.into(),
        "exec".into(),
        "--json".into(),
        "--skip-git-repo-check".into(),
        "-C".into(),
        hosted.directory().into(),
        "--sandbox".into(),
        "danger-full-access".into(),
    ];
    // Named by Fleet only where it is one of Codex's; none is Codex's own default.
    if let Some(model) = hosted.model() {
        args.push("--model".into());
        args.push(model.as_str().into());
    }
    for config in [
        format!("approval_policy={}", toml_string("never")),
        format!("developer_instructions={}", toml_string(&hosted.told())),
        format!("mcp_servers.{DOOR_NAME}.command={}", toml_string(exe)),
        format!("mcp_servers.{DOOR_NAME}.args=[{}]", door_args.join(", ")),
        format!("mcp_servers.{DOOR_NAME}.env={{ {} }}", door_env.join(", ")),
    ]
    .into_iter()
    .chain(proxy.map(CodexProxy::config).unwrap_or_default())
    {
        args.push("--config".into());
        args.push(config);
    }
    for server in &hosted.kit_servers {
        let config = match &server.address {
            ipc::ServerAddress::Stdio { command, args } => {
                let words: Vec<_> = args.iter().map(|word| toml_string(word)).collect();
                format!("command = {}, args = [{}]", toml_string(command), words.join(", "))
            }
            ipc::ServerAddress::Http { url } => {
                let mut config = format!("url = {}", toml_string(url));
                if let Some(command) = &server.headers_helper {
                    config.push_str(&format!(", http_headers_helper = {}", toml_string(command)));
                }
                config
            }
        };
        args.push("--config".into());
        args.push(format!("mcp_servers.{}={{ {config} }}", server.name));
    }
    let borrowed = DroneSpawnConfig::spawn_in(
        &Worktree::at(hosted.directory().to_string(), ""),
        Model::named(MODEL).map_err(HostedRefused::Unassembled)?,
        Prompt::assembled("carried on stdin").map_err(HostedRefused::Unassembled)?,
        hosted.door().clone(),
        hosted.environment().clone(),
    );
    Ok(Launch::rendered(&borrowed, exe, args))
}

/// One line of the Job's input, as Fleet writes it for the Claude CLI.
#[derive(Deserialize)]
#[serde(tag = "type")]
enum Incoming {
    #[serde(rename = "user")]
    User { message: InMessage },
    #[serde(rename = "control_request")]
    Control { request_id: String, request: Request },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
struct InMessage {
    content: InContent,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum InContent {
    Prose(String),
    Parts(Vec<InPart>),
}

#[derive(Deserialize)]
struct InPart {
    #[serde(default)]
    text: Option<String>,
}

#[derive(Deserialize)]
struct Request {
    #[serde(default)]
    subtype: String,
}

/// What one input line asks of the runner.
#[derive(Debug, PartialEq, Eq)]
enum Asked {
    /// A turn's words. A picture has none and is dropped: `codex exec` takes images only as files.
    Turn(String),
    /// A control line: its id and whether it asks the turn to stop.
    Control { id: String, interrupt: bool },
    McpStatus { id: String },
    Nothing,
}

fn asked(line: &str) -> Asked {
    match ipc::decode::<Incoming>("a Job's input line", line.trim().as_bytes()) {
        Ok(Incoming::User { message }) => Asked::Turn(match message.content {
            InContent::Prose(text) => text,
            InContent::Parts(parts) => parts.into_iter().filter_map(|part| part.text).collect::<Vec<_>>().join("\n\n"),
        }),
        Ok(Incoming::Control { request_id, request }) if request.subtype == "mcp_status" => {
            Asked::McpStatus { id: request_id }
        }
        Ok(Incoming::Control { request_id, request }) => Asked::Control {
            id: request_id,
            interrupt: request.subtype == "interrupt",
        },
        _ => Asked::Nothing,
    }
}

/// A Codex `--json` event. Only what a Job's thread draws is read.
#[derive(Deserialize)]
#[serde(tag = "type")]
enum Event {
    #[serde(rename = "thread.started")]
    ThreadStarted { thread_id: String },
    #[serde(rename = "turn.completed")]
    TurnCompleted {
        #[serde(default)]
        usage: Usage,
    },
    #[serde(rename = "turn.failed")]
    TurnFailed {
        #[serde(default)]
        error: Option<Failure>,
    },
    #[serde(rename = "item.started")]
    ItemStarted { item: Item },
    #[serde(rename = "item.completed")]
    ItemCompleted { item: Item },
    #[serde(rename = "error")]
    Error { message: String },
    #[serde(other)]
    Other,
}

#[derive(Deserialize, Default)]
struct Usage {
    #[serde(default)]
    input_tokens: u64,
    #[serde(default)]
    cached_input_tokens: u64,
    #[serde(default)]
    output_tokens: u64,
}

#[derive(Deserialize)]
struct Failure {
    #[serde(default)]
    message: String,
}

#[derive(Deserialize)]
#[serde(tag = "type")]
enum Item {
    #[serde(rename = "agent_message")]
    Said { id: String, text: String },
    /// The model's reasoning summary, written as an item of its own (bug armada-01ld).
    #[serde(rename = "reasoning")]
    Reasoned { text: String },
    #[serde(rename = "command_execution")]
    Ran {
        id: String,
        command: String,
        #[serde(default)]
        aggregated_output: String,
        #[serde(default)]
        exit_code: Option<i32>,
        #[serde(default)]
        status: String,
    },
    #[serde(rename = "file_change")]
    Changed {
        id: String,
        #[serde(default)]
        changes: Vec<Change>,
        #[serde(default)]
        status: String,
    },
    #[serde(rename = "mcp_tool_call")]
    Called {
        id: String,
        server: String,
        tool: String,
        #[serde(default)]
        status: String,
        #[serde(default)]
        error: Option<IgnoredAny>,
    },
    #[serde(rename = "web_search")]
    Searched { id: String, query: String },
    #[serde(rename = "error")]
    Failed { id: String, message: String },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
struct Change {
    path: String,
    #[serde(default)]
    kind: String,
}

/// One stream-json line as the Claude CLI writes it, in the fields [`crate::transcript`] reads.
#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Out {
    System {
        subtype: &'static str,
        session_id: String,
        model: &'static str,
        mcp_servers: Vec<Server>,
    },
    Assistant {
        message: Said,
    },
    User {
        message: Said,
    },
    Result {
        subtype: &'static str,
        is_error: bool,
        num_turns: u32,
        total_cost_usd: f64,
        permission_denials: [(); 0],
        result: String,
        usage: OutUsage,
    },
}

#[derive(Serialize)]
struct Server {
    name: &'static str,
    status: &'static str,
}

#[derive(Serialize)]
struct Said {
    role: &'static str,
    model: &'static str,
    content: Vec<Block>,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Block {
    Text { text: String },
    Thinking { thinking: String },
    ToolUse { id: String, name: String, input: Input },
    ToolResult { tool_use_id: String, is_error: bool, content: String },
}

#[derive(Serialize, Default)]
struct Input {
    #[serde(skip_serializing_if = "Option::is_none")]
    command: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    file_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    query: Option<String>,
}

#[derive(Serialize, Default)]
struct OutUsage {
    input_tokens: u64,
    cache_read_input_tokens: u64,
    output_tokens: u64,
}

fn encoded(out: &Out) -> String {
    ipc::encode(out).expect("strings, numbers and flags always encode")
}

fn assistant(model: &'static str, content: Vec<Block>) -> String {
    encoded(&Out::Assistant { message: Said { role: "assistant", model, content } })
}

fn answered(id: String, is_error: bool, content: String) -> String {
    encoded(&Out::User {
        message: Said { role: "user", model: MODEL, content: vec![Block::ToolResult { tool_use_id: id, is_error, content }] },
    })
}

/// The line a turn ends on. `failed` is what went wrong, where something did.
fn ended(usage: Usage, failed: Option<String>) -> String {
    encoded(&Out::Result {
        subtype: if failed.is_some() { "error_during_execution" } else { "success" },
        is_error: failed.is_some(),
        num_turns: 1,
        total_cost_usd: 0.0,
        permission_denials: [],
        result: failed.unwrap_or_default(),
        usage: OutUsage {
            input_tokens: usage.input_tokens,
            cache_read_input_tokens: usage.cached_input_tokens,
            output_tokens: usage.output_tokens,
        },
    })
}

/// The line each turn opens on, as the Claude CLI's `init`: the Job's id and its one server.
fn init(session: &str) -> String {
    encoded(&Out::System {
        subtype: "init",
        session_id: session.to_string(),
        model: MODEL,
        mcp_servers: vec![Server { name: DOOR_NAME, status: "connected" }],
    })
}

/// A failure said by the harness, then the turn's end.
fn failed_turn(why: String) -> Vec<String> {
    vec![assistant(HARNESS_SPEAKS, vec![Block::Text { text: why.clone() }]), ended(Usage::default(), Some(why))]
}

/// What one Codex line becomes.
#[derive(Default, Debug)]
struct Translated {
    lines: Vec<String>,
    /// The thread id, on the line that starts one.
    thread: Option<String>,
    /// Whether the turn ended on this line.
    ended: bool,
    used_server: Option<String>,
}

/// Codex's events as the Claude CLI's lines. Remembers which calls it opened, so a call Codex
/// reports only on completion is opened then.
#[derive(Default)]
struct Translator {
    open: HashSet<String>,
}

impl Translator {
    fn line(&mut self, line: &str) -> Translated {
        let mut out = Translated::default();
        let Ok(event) = ipc::decode::<Event>("a Codex event", line.trim().as_bytes()) else {
            return out;
        };
        match event {
            Event::ThreadStarted { thread_id } => out.thread = Some(thread_id),
            Event::TurnCompleted { usage } => {
                out.lines.push(ended(usage, None));
                out.ended = true;
            }
            Event::TurnFailed { error } => {
                out.lines = failed_turn(error.map(|failure| failure.message).unwrap_or_else(|| "Codex failed the turn".into()));
                out.ended = true;
            }
            Event::Error { message } => out.lines.push(assistant(HARNESS_SPEAKS, vec![Block::Text { text: message }])),
            Event::ItemStarted { item } => self.started(item, &mut out.lines),
            Event::ItemCompleted { item } => {
                if let Item::Called { server, status, error: None, .. } = &item {
                    if status == "completed" {
                        out.used_server = Some(server.clone());
                    }
                }
                self.completed(item, &mut out.lines);
            }
            Event::Other => {}
        }
        out
    }

    fn opened(&mut self, id: String, name: String, input: Input, lines: &mut Vec<String>) {
        if self.open.insert(id.clone()) {
            lines.push(assistant(MODEL, vec![Block::ToolUse { id, name, input }]));
        }
    }

    fn started(&mut self, item: Item, lines: &mut Vec<String>) {
        match item {
            Item::Ran { id, command, .. } => self.opened(id, "Bash".into(), Input { command: Some(command), ..Input::default() }, lines),
            Item::Called { id, server, tool, .. } => self.opened(id, format!("mcp__{server}__{tool}"), Input::default(), lines),
            _ => {}
        }
    }

    fn completed(&mut self, item: Item, lines: &mut Vec<String>) {
        match item {
            Item::Said { text, .. } => lines.push(assistant(MODEL, vec![Block::Text { text }])),
            Item::Reasoned { text } => lines.push(assistant(MODEL, vec![Block::Thinking { thinking: text }])),
            Item::Ran { id, command, aggregated_output, exit_code, status } => {
                self.opened(id.clone(), "Bash".into(), Input { command: Some(command), ..Input::default() }, lines);
                let failed = status == "failed" || exit_code.is_some_and(|code| code != 0);
                lines.push(answered(id, failed, aggregated_output));
            }
            Item::Changed { id, changes, status } => {
                for (at, change) in changes.into_iter().enumerate() {
                    let call = format!("{id}:{at}");
                    let name = if change.kind == "add" { "Write" } else { "Edit" };
                    self.opened(call.clone(), name.into(), Input { file_path: Some(change.path), ..Input::default() }, lines);
                    lines.push(answered(call, status == "failed", String::new()));
                }
            }
            Item::Called { id, server, tool, status, error } => {
                self.opened(id.clone(), format!("mcp__{server}__{tool}"), Input::default(), lines);
                lines.push(answered(id, status == "failed" || error.is_some(), String::new()));
            }
            Item::Searched { id, query } => {
                self.opened(id.clone(), "WebSearch".into(), Input { query: Some(query), ..Input::default() }, lines);
                lines.push(answered(id, false, String::new()));
            }
            Item::Failed { message, .. } => lines.push(assistant(HARNESS_SPEAKS, vec![Block::Text { text: message }])),
            Item::Other => {}
        }
    }
}

/// What the runner's threads tell its loop.
enum Heard {
    Input(Asked),
    InputClosed,
    UsedServer(String),
    /// The turn's process finished its output; whether a turn's end was written for it.
    TurnOver(bool),
}

fn written(line: &str) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{line}");
    let _ = out.flush();
}

/// Run a Codex Job's turns until its input closes. `codex` is the program and the flags of
/// `codex exec`; `thread` keeps the thread id between turns and between keepers.
pub fn run_turns(session: &str, thread: &str, codex: &[String]) -> i32 {
    let Some((program, flags)) = codex.split_first() else {
        eprintln!("codex-turns: no program was named after --");
        return 2;
    };
    let (tell, heard) = mpsc::channel::<Heard>();
    let input = tell.clone();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            if input.send(Heard::Input(asked(&line))).is_err() {
                return;
            }
        }
        let _ = input.send(Heard::InputClosed);
    });

    let mut servers = configured_servers(flags);
    let mut waiting: Vec<String> = Vec::new();
    let mut running: Option<std::process::Child> = None;
    let mut closed = false;
    let mut stopped = false;
    loop {
        if running.is_none() && !waiting.is_empty() {
            match turn_started(session, thread, program, flags, &waiting.join("\n\n"), tell.clone()) {
                Ok(child) => running = Some(child),
                Err(why) => failed_turn(why).iter().for_each(|line| written(line)),
            }
            waiting.clear();
            stopped = false;
        }
        if running.is_none() && closed {
            return 0;
        }
        let Ok(next) = heard.recv() else { return 0 };
        match next {
            Heard::Input(Asked::Turn(text)) => waiting.push(text),
            Heard::Input(Asked::Control { id, interrupt }) => {
                if interrupt {
                    if let Some(child) = running.as_mut() {
                        let _ = child.kill();
                        stopped = true;
                    }
                }
                written(&control_answer(&id, interrupt));
            }
            Heard::Input(Asked::McpStatus { id }) => written(&mcp_status(&id, &servers)),
            Heard::Input(Asked::Nothing) => {}
            Heard::UsedServer(name) => {
                if let Some(used) = servers.get_mut(&name) {
                    *used = true;
                }
            }
            Heard::InputClosed => closed = true,
            Heard::TurnOver(ended_cleanly) => {
                let status = running.take().and_then(|mut child| child.wait().ok());
                if !ended_cleanly {
                    let why = match (stopped, status) {
                        (true, _) => "The turn was stopped".to_string(),
                        (false, Some(status)) => format!("Codex ended the turn without finishing it ({status})"),
                        (false, None) => "Codex ended the turn without finishing it".to_string(),
                    };
                    failed_turn(why).iter().for_each(|line| written(line));
                }
            }
        }
    }
}

/// One `codex exec` for `text`, resuming the thread in `thread` where there is one.
fn turn_started(
    session: &str,
    thread: &str,
    program: &str,
    flags: &[String],
    text: &str,
    tell: mpsc::Sender<Heard>,
) -> Result<std::process::Child, String> {
    let resuming = std::fs::read_to_string(thread).ok().map(|id| id.trim().to_string()).filter(|id| !id.is_empty());
    let mut command = Command::new(program);
    command.args(flags);
    proxy_key_into(&mut command, flags, || CodexProxyKeys.key())?;
    if let Some(id) = &resuming {
        command.arg("resume").arg(id);
    }
    command.arg("-").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::inherit());
    let mut child = command.spawn().map_err(|why| format!("Codex would not start: {why}"))?;
    written(&init(session));
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(text.as_bytes());
    }
    let stdout = child.stdout.take().ok_or("Codex gave no output to read")?;
    let thread = thread.to_string();
    std::thread::spawn(move || {
        let mut translator = Translator::default();
        let mut ended_cleanly = false;
        for line in std::io::BufReader::new(stdout).lines() {
            let Ok(line) = line else { break };
            let translated = translator.line(&line);
            if let Some(id) = translated.thread {
                let _ = std::fs::write(&thread, id);
            }
            if let Some(server) = translated.used_server {
                let _ = tell.send(Heard::UsedServer(server));
            }
            translated.lines.iter().for_each(|line| written(line));
            ended_cleanly |= translated.ended;
        }
        let _ = tell.send(Heard::TurnOver(ended_cleanly));
    });
    Ok(child)
}

#[derive(Serialize)]
struct ControlResponse<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    response: ControlReply<'a>,
}

#[derive(Serialize)]
struct ControlReply<'a> {
    subtype: &'static str,
    request_id: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    response: Option<McpStatus<'a>>,
}

#[derive(Serialize)]
struct McpStatus<'a> {
    #[serde(rename = "mcpServers")]
    servers: Vec<ReportedServer<'a>>,
}

#[derive(Serialize)]
struct ReportedServer<'a> {
    name: &'a str,
    status: &'static str,
    scope: &'static str,
}

/// Only Kit's whole-entry overrides use this shape. Codex may also read the operator's local
/// config, which this runner cannot enumerate without asking the CLI.
fn configured_servers(flags: &[String]) -> BTreeMap<String, bool> {
    flags.windows(2)
        .filter_map(|pair| {
            if pair[0] != "--config" {
                return None;
            }
            let (name, config) = pair[1].strip_prefix("mcp_servers.")?.split_once('=')?;
            (!name.is_empty() && !name.contains('.') && config.starts_with('{'))
                .then(|| (name.to_string(), false))
        })
        .collect()
}

/// Each exec opens its own connection. A successful tool call establishes that a server worked
/// during a turn, and the exec event stream provides no complete list of its tools.
fn mcp_status(id: &str, configured: &BTreeMap<String, bool>) -> String {
    let servers = configured.iter().map(|(name, used)| ReportedServer {
        name,
        status: if *used { "connected" } else { "pending" },
        scope: "kit-codex",
    }).collect();
    ipc::encode(&ControlResponse {
        kind: "control_response",
        response: ControlReply {
            subtype: "success",
            request_id: id,
            error: None,
            response: Some(McpStatus { servers }),
        },
    })
    .expect("strings always encode")
}

/// The answer to a control line: an interrupt is done, and anything else is one Codex has no
/// equivalent of.
fn control_answer(id: &str, interrupt: bool) -> String {
    ipc::encode(&ControlResponse {
        kind: "control_response",
        response: ControlReply {
            subtype: if interrupt { "success" } else { "error" },
            request_id: id,
            error: (!interrupt).then_some("a Codex Job does not take this"),
            response: None,
        },
    })
    .expect("strings always encode")
}

#[cfg(test)]
mod tests {
    use adapter_traits::DroneEvent;

    use super::*;

    /// A turn as `codex exec --json` writes it, in the shapes its docs give.
    const TURN: &[&str] = &[
        r#"{"type":"thread.started","thread_id":"0199a213-81c0-7800-8aa1-bbab2a035a53"}"#,
        r#"{"type":"turn.started"}"#,
        r#"{"type":"item.completed","item":{"id":"item_0","type":"reasoning","text":"Looking at the repo"}}"#,
        r#"{"type":"item.started","item":{"id":"item_1","type":"command_execution","command":"bash -lc ls","aggregated_output":"","exit_code":null,"status":"in_progress"}}"#,
        r#"{"type":"item.completed","item":{"id":"item_1","type":"command_execution","command":"bash -lc ls","aggregated_output":"README.md\n","exit_code":0,"status":"completed"}}"#,
        r#"{"type":"item.completed","item":{"id":"item_2","type":"file_change","changes":[{"path":"/slot/README.md","kind":"update"}],"status":"completed"}}"#,
        r#"{"type":"item.started","item":{"id":"item_3","type":"mcp_tool_call","server":"armada-fleet","tool":"waiting_for","arguments":{},"status":"in_progress"}}"#,
        r#"{"type":"item.completed","item":{"id":"item_3","type":"mcp_tool_call","server":"armada-fleet","tool":"waiting_for","arguments":{},"result":{},"status":"completed"}}"#,
        r#"{"type":"item.completed","item":{"id":"item_4","type":"agent_message","text":"Done."}}"#,
        r#"{"type":"turn.completed","usage":{"input_tokens":24763,"cached_input_tokens":24448,"output_tokens":122}}"#,
    ];

    fn events_of(lines: &[&str]) -> (Vec<DroneEvent>, Option<String>, bool) {
        let mut translator = Translator::default();
        let mut events = Vec::new();
        let mut thread = None;
        let mut ended = false;
        for line in lines {
            let translated = translator.line(line);
            thread = thread.or(translated.thread);
            ended |= translated.ended;
            for out in translated.lines {
                events.extend(crate::transcript::read(&out));
            }
        }
        (events, thread, ended)
    }

    #[test]
    fn a_codex_turn_reads_as_fleets_events() {
        let (events, thread, ended) = events_of(TURN);
        assert_eq!(thread.as_deref(), Some("0199a213-81c0-7800-8aa1-bbab2a035a53"));
        assert!(ended);
        let called: Vec<&str> = events
            .iter()
            .filter_map(|event| match event {
                DroneEvent::Called { tool, .. } => Some(tool.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(called, ["Bash", "Edit", "mcp__armada-fleet__waiting_for"]);
        let answered = events.iter().filter(|event| matches!(event, DroneEvent::Answered { failed: false, .. })).count();
        assert_eq!(answered, 3);
        assert!(events.iter().any(|event| matches!(event, DroneEvent::Said { text, .. } if text == "Done.")));
        assert!(matches!(events.last(), Some(DroneEvent::Ended { turns: 1, refusals: 0, .. })));
        assert!(!events.iter().any(|event| matches!(event, DroneEvent::Unreadable { .. })));
    }

    /// Codex writes its reasoning summary as an item of its own (bug armada-01ld).
    #[test]
    fn a_codex_reasoning_summary_reads_as_the_turns_reasoning() {
        let (events, _, _) = events_of(TURN);
        let reasoned: Vec<&str> = events
            .iter()
            .filter_map(|event| match event {
                DroneEvent::Reasoned { text } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(reasoned, ["Looking at the repo"]);
    }

    #[test]
    fn a_failed_command_and_a_failed_turn_read_as_failures() {
        let (events, _, ended) = events_of(&[
            r#"{"type":"item.completed","item":{"id":"c","type":"command_execution","command":"false","aggregated_output":"","exit_code":1,"status":"failed"}}"#,
            r#"{"type":"turn.failed","error":{"message":"stream disconnected"}}"#,
        ]);
        assert!(ended);
        assert!(events.iter().any(|event| matches!(event, DroneEvent::Answered { failed: true, .. })));
        assert!(events.iter().any(|event| matches!(event, DroneEvent::Said { text, .. } if text == "stream disconnected")));
        assert!(matches!(events.last(), Some(DroneEvent::Ended { .. })));
    }

    #[test]
    fn the_init_line_names_the_job_and_its_door() {
        let events = crate::transcript::read(&init("job-1"));
        assert!(matches!(
            &events[..],
            [DroneEvent::Started { session, mcp_servers: 1, harness, .. }]
                if session == "job-1" && harness.door_connected && harness.tools.is_empty()
        ));
    }

    #[test]
    fn fleets_input_lines_read_as_turns_and_controls() {
        assert_eq!(
            asked(r#"{"type":"user","message":{"role":"user","content":[{"type":"text","text":"hello"},{"type":"image","source":{}}]}}"#),
            Asked::Turn("hello".into())
        );
        assert_eq!(asked(r#"{"type":"user","message":{"role":"user","content":"hi"}}"#), Asked::Turn("hi".into()));
        assert_eq!(
            asked(r#"{"type":"control_request","request_id":"r1","request":{"subtype":"interrupt"}}"#),
            Asked::Control { id: "r1".into(), interrupt: true }
        );
    }

    #[test]
    fn codex_status_is_unverified_until_a_successful_call() {
        use crate::{Answered, McpState};

        let flags = ["--config", "mcp_servers.armada-fleet.command=1", "--config", "mcp_servers.stitch={ url = \"https://example.test/mcp\" }"]
            .map(String::from);
        let mut servers = configured_servers(&flags);
        let status = |servers: &BTreeMap<String, bool>| {
            let answer = crate::control_answer(&mcp_status("status", servers)).expect("control answer");
            let Ok(Answered::Servers(rows)) = answer.outcome else { panic!("MCP rows expected") };
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0].name, "stitch");
            assert_eq!(rows[0].scope.as_deref(), Some("kit-codex"));
            rows[0].state
        };
        assert_eq!(status(&servers), McpState::Connecting);
        let mut out = Translator::default();
        assert!(out.line(r#"{"type":"item.completed","item":{"id":"call","type":"mcp_tool_call","server":"stitch","tool":"list_projects","status":"failed","error":{"message":"auth"}}}"#).used_server.is_none());
        let called = out.line(r#"{"type":"item.completed","item":{"id":"call-2","type":"mcp_tool_call","server":"stitch","tool":"list_projects","status":"completed"}}"#).used_server.expect("completed call");
        *servers.get_mut(&called).expect("configured server") = true;
        assert_eq!(status(&servers), McpState::Connected);
    }

    #[test]
    fn a_config_value_is_quoted_as_toml() {
        let text = "say \"hi\" \\ now\nthen\ttab";
        let read: toml::Table = toml::from_str(&format!("v = {}", toml_string(text))).expect("it is TOML");
        assert_eq!(read["v"].as_str(), Some(text));
    }
}
