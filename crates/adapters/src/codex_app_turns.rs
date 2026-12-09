//! The hosted runner's persistent stdio JSON-RPC connection to Codex App Server.

use std::collections::{BTreeMap, VecDeque};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use super::{
    asked, configured_servers, control_answer, ended, failed_turn, fleet_door_checked, init, mcp_status, plan_updated, written,
    Asked, Change, Failure, Item, Translator, Usage, DOOR_NAME,
};
use crate::codex_setup::{proxy_key_into, CodexProxyKeys};

const DOOR_PROBE: u64 = 0;
const INITIALIZE: &str = r#"{"id":1,"method":"initialize","params":{"clientInfo":{"name":"armada","title":"Armada","version":"0"},"capabilities":{"experimentalApi":true}}}"#;
const INITIALIZED: &str = r#"{"method":"initialized"}"#;

#[derive(Deserialize, Serialize)]
#[serde(untagged)]
enum Id {
    Number(u64),
    Text(String),
}

#[derive(Deserialize)]
struct Frame {
    id: Option<Id>,
    method: Option<String>,
    params: Option<Payload>,
    result: Option<Payload>,
    error: Option<Failure>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Payload {
    thread_id: Option<String>,
    turn_id: Option<String>,
    thread: Option<Named>,
    model: Option<String>,
    turn: Option<Turn>,
    item: Option<AppItem>,
    token_usage: Option<TokenUsage>,
    plan: Option<Vec<PlanStep>>,
    data: Option<Vec<ServerCatalog>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ServerCatalog {
    name: String,
    tools: BTreeMap<String, serde::de::IgnoredAny>,
    tools_error: Option<serde::de::IgnoredAny>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DoorCatalog<'a> {
    thread_id: &'a str,
    server_name: &'static str,
}

#[derive(Deserialize)]
struct PlanStep {
    step: String,
    status: PlanStepStatus,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum PlanStepStatus {
    Pending,
    InProgress,
    Completed,
}

impl From<PlanStepStatus> for ipc::ReportedTaskStatus {
    fn from(status: PlanStepStatus) -> Self {
        match status {
            PlanStepStatus::Pending => Self::Pending,
            PlanStepStatus::InProgress => Self::InProgress,
            PlanStepStatus::Completed => Self::Completed,
        }
    }
}

#[derive(Deserialize)]
struct Named {
    id: String,
}

#[derive(Deserialize)]
struct Turn {
    id: String,
    status: String,
    error: Option<Failure>,
}

#[derive(Deserialize)]
struct TokenUsage {
    total: AppUsage,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AppUsage {
    input_tokens: u64,
    cached_input_tokens: u64,
    output_tokens: u64,
}

#[derive(Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
enum AppItem {
    AgentMessage {
        text: String,
    },
    Reasoning {
        summary: Vec<String>,
    },
    CommandExecution {
        id: String,
        command: String,
        aggregated_output: Option<String>,
        exit_code: Option<i32>,
        status: String,
    },
    FileChange {
        id: String,
        changes: Vec<AppChange>,
        status: String,
    },
    McpToolCall {
        id: String,
        server: String,
        tool: String,
        status: String,
        error: Option<serde::de::IgnoredAny>,
    },
    WebSearch {
        id: String,
        query: String,
    },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
struct AppChange {
    path: String,
    kind: ChangeKind,
}

#[derive(Deserialize)]
struct ChangeKind {
    #[serde(rename = "type")]
    action: String,
}

impl From<AppItem> for Item {
    fn from(item: AppItem) -> Self {
        match item {
            AppItem::AgentMessage { text } => Self::Said { text },
            AppItem::Reasoning { summary } => Self::Reasoned {
                text: summary.join("\n"),
            },
            AppItem::CommandExecution {
                id,
                command,
                aggregated_output,
                exit_code,
                status,
            } => Self::Ran {
                id,
                command,
                aggregated_output: aggregated_output.unwrap_or_default(),
                exit_code,
                status,
            },
            AppItem::FileChange {
                id,
                changes,
                status,
            } => Self::Changed {
                id,
                changes: changes
                    .into_iter()
                    .map(|change| Change {
                        path: change.path,
                        kind: change.kind.action,
                    })
                    .collect(),
                status,
            },
            AppItem::McpToolCall {
                id,
                server,
                tool,
                status,
                error,
            } => Self::Called {
                id,
                server,
                tool,
                status,
                error,
            },
            AppItem::WebSearch { id, query } => Self::Searched { id, query },
            AppItem::Other => Self::Other,
        }
    }
}

#[derive(Serialize)]
struct Request<'a, P> {
    id: u64,
    method: &'a str,
    params: P,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OpenThread<'a> {
    cwd: &'a Path,
    approval_policy: &'static str,
    sandbox: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    thread_id: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    exclude_turns: Option<bool>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Prompt<'a> {
    thread_id: &'a str,
    input: [Text<'a>; 1],
}

#[derive(Serialize)]
struct Text<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    text: &'a str,
    text_elements: [(); 0],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Interrupt<'a> {
    thread_id: &'a str,
    turn_id: &'a str,
}

#[derive(Serialize)]
struct Decline {
    id: Id,
    error: RpcError,
}

#[derive(Serialize)]
struct RpcError {
    code: i32,
    message: &'static str,
}

fn send(stdin: &mut impl Write, line: &str) -> Result<(), String> {
    writeln!(stdin, "{line}")
        .and_then(|()| stdin.flush())
        .map_err(|why| format!("Codex App Server could not be spoken to: {why}"))
}

fn rpc(
    stdin: &mut impl Write,
    id: u64,
    method: &str,
    params: impl Serialize,
) -> Result<(), String> {
    let line = ipc::encode(&Request { id, method, params }).map_err(|why| why.to_string())?;
    send(stdin, &line)
}

enum Heard {
    Fleet(Asked),
    Server(Frame),
    Closed,
    Gone,
}

struct Active {
    id: String,
    translator: Translator,
}

struct Stream<'a> {
    session: &'a str,
    thread: String,
    model: Option<String>,
    active: Option<Active>,
    total: Usage,
    previous: Usage,
    servers: BTreeMap<String, bool>,
    door: &'static str,
}

impl Stream<'_> {
    fn notice(&mut self, method: &str, payload: Payload, prompted: Option<&str>) -> Vec<String> {
        if payload.thread_id.as_deref() != Some(self.thread.as_str()) {
            return Vec::new();
        }
        match method {
            "turn/started" => {
                let Some(turn) = payload.turn else {
                    return Vec::new();
                };
                if self
                    .active
                    .as_ref()
                    .is_some_and(|active| active.id == turn.id)
                {
                    return Vec::new();
                }
                let autonomous = prompted != Some(turn.id.as_str());
                self.active = Some(Active {
                    id: turn.id,
                    translator: Translator::default(),
                });
                vec![init(self.session, autonomous, self.model.as_deref(), self.door)]
            }
            "turn/plan/updated" => {
                if !self.active.as_ref().is_some_and(|turn| {
                    payload.turn_id.as_deref() == Some(turn.id.as_str())
                }) {
                    return Vec::new();
                }
                payload.plan.map(|plan| {
                    plan_updated(plan.into_iter().map(|task| (task.step, task.status.into())).collect())
                }).into_iter().collect()
            }
            "thread/tokenUsage/updated" => {
                if let Some(usage) = payload.token_usage {
                    self.total = Usage {
                        input_tokens: usage.total.input_tokens,
                        cached_input_tokens: usage.total.cached_input_tokens,
                        output_tokens: usage.total.output_tokens,
                    };
                }
                Vec::new()
            }
            "turn/completed" => {
                let Some(turn) = payload.turn else {
                    return Vec::new();
                };
                if !self
                    .active
                    .as_ref()
                    .is_some_and(|active| active.id == turn.id)
                {
                    return Vec::new();
                }
                self.active = None;
                let usage = Usage {
                    input_tokens: self
                        .total
                        .input_tokens
                        .saturating_sub(self.previous.input_tokens),
                    cached_input_tokens: self
                        .total
                        .cached_input_tokens
                        .saturating_sub(self.previous.cached_input_tokens),
                    output_tokens: self
                        .total
                        .output_tokens
                        .saturating_sub(self.previous.output_tokens),
                };
                self.previous = self.total;
                let failed = match turn.status.as_str() {
                    "completed" => None,
                    "interrupted" => Some("The turn was stopped".to_string()),
                    _ => Some(
                        turn.error
                            .map(|error| error.message)
                            .unwrap_or_else(|| "Codex failed the turn".into()),
                    ),
                };
                match failed {
                    Some(why) => failed_turn(why),
                    None => vec![ended(usage, None)],
                }
            }
            "item/started" | "item/completed" => {
                let Some(active) = self
                    .active
                    .as_mut()
                    .filter(|active| payload.turn_id.as_deref() == Some(active.id.as_str()))
                else {
                    return Vec::new();
                };
                let Some(item) = payload.item.map(Item::from) else {
                    return Vec::new();
                };
                let mut lines = Vec::new();
                if method == "item/started" {
                    active.translator.started(item, &mut lines);
                } else {
                    if let Item::Called {
                        server,
                        status,
                        error: None,
                        ..
                    } = &item
                    {
                        if status == "completed" {
                            if let Some(used) = self.servers.get_mut(server) {
                                *used = true;
                            }
                        }
                    }
                    active.translator.completed(item, &mut lines);
                }
                lines
            }
            _ => Vec::new(),
        }
    }
}

pub(super) fn run(session: &str, thread_path: &str, codex: &[String]) -> Result<(), String> {
    let (program, flags) = codex
        .split_first()
        .ok_or("codex-turns: no program was named after --")?;
    let cwd = std::env::current_dir()
        .map_err(|why| format!("The Job directory could not be read: {why}"))?;
    let mut command = Command::new(program);
    command
        .args(flags)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit());
    proxy_key_into(&mut command, flags, || CodexProxyKeys.key())?;
    let mut child = command
        .spawn()
        .map_err(|why| format!("Codex App Server would not start: {why}"))?;
    let result = (|| {
        let stdin = child.stdin.take().ok_or("Codex gave no input pipe")?;
        let stdout = child.stdout.take().ok_or("Codex gave no output pipe")?;
        let (tell, heard) = mpsc::channel();
        let input = tell.clone();
        std::thread::spawn(move || {
            for line in std::io::stdin().lock().lines().map_while(Result::ok) {
                if input.send(Heard::Fleet(asked(&line))).is_err() {
                    return;
                }
            }
            let _ = input.send(Heard::Closed);
        });
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if let Ok(line) = ipc::decode("a Codex App Server frame", line.as_bytes()) {
                    if tell.send(Heard::Server(line)).is_err() {
                        return;
                    }
                }
            }
            let _ = tell.send(Heard::Gone);
        });
        drive(
            session,
            thread_path,
            &cwd,
            configured_servers(flags),
            stdin,
            heard,
            written,
        )
    })();
    let _ = child.kill();
    let _ = child.wait();
    result
}

fn drive(
    session: &str,
    thread_path: &str,
    cwd: &Path,
    servers: BTreeMap<String, bool>,
    mut stdin: impl Write,
    heard: mpsc::Receiver<Heard>,
    mut emit: impl FnMut(&str),
) -> Result<(), String> {
    send(&mut stdin, INITIALIZE)?;
    let mut next = 2;
    let mut stream = Stream {
        session,
        thread: String::new(),
        model: None,
        active: None,
        total: Usage::default(),
        previous: Usage::default(),
        servers,
        door: "pending",
    };
    let mut waiting = VecDeque::<String>::new();
    let mut opening = true;
    let mut pending = None;
    let mut prompted = None;
    let mut busy_until: Option<Instant> = None;
    let mut deferred = Vec::<(String, Payload)>::new();
    let mut interrupts = BTreeMap::<u64, String>::new();
    let mut interrupt_when_started = Vec::<String>::new();
    loop {
        if let Some(active) = &stream.active {
            for id in interrupt_when_started.drain(..) {
                rpc(
                    &mut stdin,
                    next,
                    "turn/interrupt",
                    Interrupt {
                        thread_id: &stream.thread,
                        turn_id: &active.id,
                    },
                )?;
                interrupts.insert(next, id);
                next += 1;
            }
        }
        if !opening
            && stream.active.is_none()
            && pending.is_none()
            && prompted.is_none()
            && busy_until.is_none()
        {
            if let Some(text) = waiting.front() {
                rpc(
                    &mut stdin,
                    next,
                    "turn/start",
                    Prompt {
                        thread_id: &stream.thread,
                        input: [Text {
                            kind: "text",
                            text,
                            text_elements: [],
                        }],
                    },
                )?;
                pending = Some(next);
                next += 1;
            }
        }
        let event = if opening {
            heard
                .recv_timeout(Duration::from_secs(60))
                .map_err(|_| "Codex App Server did not open the thread in time")?
        } else if let Some(deadline) = busy_until {
            match heard.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                Ok(event) => event,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    busy_until = None;
                    waiting.pop_front();
                    emit(&init(session, false, stream.model.as_deref(), stream.door));
                    failed_turn("Codex was busy and did not report the active turn".into())
                        .iter()
                        .for_each(|line| emit(line));
                    interrupt_when_started
                        .drain(..)
                        .for_each(|id| emit(&control_answer(&id, false)));
                    continue;
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return Err("Codex App Server stopped reporting events".into())
                }
            }
        } else {
            heard
                .recv()
                .map_err(|_| "Codex App Server stopped reporting events")?
        };
        match event {
            Heard::Fleet(Asked::Turn(text)) => waiting.push_back(text),
            Heard::Fleet(Asked::McpStatus { id }) => emit(&mcp_status(&id, &stream.servers)),
            Heard::Fleet(Asked::Control {
                id,
                interrupt: true,
            }) => {
                if stream.active.is_some()
                    || pending.is_some()
                    || prompted.is_some()
                    || busy_until.is_some()
                {
                    interrupt_when_started.push(id);
                } else if opening {
                    emit(&control_answer(&id, true));
                } else {
                    // The backend can already be starting the next goal turn
                    // before its start notification arrives. An empty turn ID
                    // is App Server's interrupt for a turn in startup.
                    rpc(
                        &mut stdin,
                        next,
                        "turn/interrupt",
                        Interrupt {
                            thread_id: &stream.thread,
                            turn_id: "",
                        },
                    )?;
                    interrupts.insert(next, id);
                    next += 1;
                }
            }
            Heard::Fleet(Asked::Control {
                id,
                interrupt: false,
            }) => emit(&control_answer(&id, false)),
            Heard::Fleet(Asked::Nothing) => {}
            Heard::Closed => return Ok(()),
            Heard::Gone => {
                let why = "Codex App Server exited";
                if stream.active.is_some() {
                    failed_turn(why.into()).iter().for_each(|line| emit(line));
                }
                return Err(why.into());
            }
            Heard::Server(Frame {
                id: Some(id),
                method: Some(_),
                ..
            }) => {
                // The policy is set to never. An unexpected server request must
                // not grant an approval or hang the turn waiting for one.
                let line = ipc::encode(&Decline {
                    id,
                    error: RpcError {
                        code: -32601,
                        message: "This Job does not accept that request",
                    },
                })
                .map_err(|why| why.to_string())?;
                send(&mut stdin, &line)?;
            }
            Heard::Server(Frame {
                id: Some(Id::Number(id)),
                result,
                error,
                ..
            }) if opening => {
                if let Some(error) = error {
                    return Err(format!(
                        "Codex App Server could not open the thread: {}",
                        error.message
                    ));
                }
                if id == 1 {
                    send(&mut stdin, INITIALIZED)?;
                    let saved = match std::fs::read_to_string(thread_path) {
                        Ok(saved) => Some(saved.trim().to_string()).filter(|id| !id.is_empty()),
                        Err(why) if why.kind() == std::io::ErrorKind::NotFound => None,
                        Err(why) => {
                            return Err(format!("The Codex thread file could not be read: {why}"))
                        }
                    };
                    let method = if saved.is_some() {
                        "thread/resume"
                    } else {
                        "thread/start"
                    };
                    rpc(
                        &mut stdin,
                        next,
                        method,
                        OpenThread {
                            cwd,
                            approval_policy: "never",
                            sandbox: "danger-full-access",
                            thread_id: saved.as_deref(),
                            exclude_turns: saved.as_ref().map(|_| true),
                        },
                    )?;
                    next += 1;
                } else if id == 2 {
                    let opened = result.ok_or("Codex did not return the opened thread")?;
                    stream.thread = opened.thread.ok_or("Codex did not name the opened thread")?.id;
                    stream.model = opened.model;
                    std::fs::write(thread_path, &stream.thread)
                        .map_err(|why| format!("The Codex thread could not be recorded: {why}"))?;
                    opening = false;
                    rpc(
                        &mut stdin,
                        DOOR_PROBE,
                        "mcpServerStatus/list",
                        DoorCatalog { thread_id: &stream.thread, server_name: DOOR_NAME },
                    )?;
                    for (method, payload) in std::mem::take(&mut deferred) {
                        stream
                            .notice(&method, payload, None)
                            .iter()
                            .for_each(|line| emit(line));
                    }
                }
            }
            Heard::Server(Frame {
                id: Some(Id::Number(id)),
                result,
                error,
                ..
            }) if id == DOOR_PROBE => {
                let ready = error.is_none() && result.and_then(|result| result.data).is_some_and(|servers| {
                    servers.iter().any(|server| server.name == DOOR_NAME && server.tools_error.is_none() && !server.tools.is_empty())
                });
                stream.door = if ready { "connected" } else { "failed" };
                emit(&fleet_door_checked(ready));
            }
            Heard::Server(Frame {
                id: Some(Id::Number(id)),
                result,
                error,
                ..
            }) if pending == Some(id) => {
                pending = None;
                prompted = result.and_then(|result| result.turn).map(|turn| turn.id);
                if prompted.is_some() {
                    waiting.pop_front();
                }
                let accepted = prompted.is_some();
                let mut saw_turn = false;
                for (method, payload) in std::mem::take(&mut deferred) {
                    saw_turn |= turn_boundary(&method, &payload, &stream.thread);
                    let began = is_prompted_start(&method, &payload, prompted.as_deref());
                    stream
                        .notice(&method, payload, prompted.as_deref())
                        .iter()
                        .for_each(|line| emit(line));
                    if began {
                        prompted = None;
                    }
                }
                if !accepted {
                    let why = error
                        .map(|error| error.message)
                        .unwrap_or_else(|| "Codex did not start the turn".into());
                    if is_busy(&why) {
                        // A goal turn won the race. Keep the input and wait for
                        // that turn's start or end before attempting it again.
                        if !saw_turn && stream.active.is_none() {
                            busy_until = Some(Instant::now() + Duration::from_secs(10));
                        }
                    } else if stream.active.is_none() {
                        waiting.pop_front();
                        emit(&init(session, false, stream.model.as_deref(), stream.door));
                        failed_turn(why).iter().for_each(|line| emit(line));
                    }
                }
                if stream.active.is_none() && prompted.is_none() && busy_until.is_none() {
                    interrupt_when_started
                        .drain(..)
                        .for_each(|id| emit(&control_answer(&id, true)));
                }
            }
            Heard::Server(Frame {
                id: Some(Id::Number(id)),
                error,
                ..
            }) => {
                if let Some(request) = interrupts.remove(&id) {
                    emit(&control_answer(&request, error.is_none()));
                }
            }
            Heard::Server(Frame {
                method: Some(method),
                params: Some(payload),
                ..
            }) => {
                if opening || pending.is_some() {
                    deferred.push((method, payload));
                } else {
                    if turn_boundary(&method, &payload, &stream.thread) {
                        busy_until = None;
                    }
                    let began = is_prompted_start(&method, &payload, prompted.as_deref());
                    stream
                        .notice(&method, payload, prompted.as_deref())
                        .iter()
                        .for_each(|line| emit(line));
                    if began {
                        prompted = None;
                    }
                }
            }
            Heard::Server(_) => {}
        }
    }
}

fn is_busy(why: &str) -> bool {
    why == "failed to submit turn input: NotIdle"
        || why.starts_with("failed to submit turn input: ActiveTurnNotSteerable")
}

fn turn_boundary(method: &str, payload: &Payload, thread: &str) -> bool {
    matches!(method, "turn/started" | "turn/completed")
        && payload.thread_id.as_deref() == Some(thread)
}

fn is_prompted_start(method: &str, payload: &Payload, prompted: Option<&str>) -> bool {
    method == "turn/started"
        && payload
            .turn
            .as_ref()
            .is_some_and(|turn| Some(turn.id.as_str()) == prompted)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codex_plan_updates_follow_the_active_turn() {
        use adapter_traits::{DroneEvent, PlanStatus};

        let mut stream = Stream {
            session: "job",
            thread: "thread".into(),
            model: None,
            active: None,
            total: Usage::default(),
            previous: Usage::default(),
            servers: BTreeMap::new(),
            door: "pending",
        };
        let mut notice = |method, json: &str| {
            stream.notice(method, ipc::decode("fixture", json.as_bytes()).unwrap(), Some("turn"))
        };
        notice("turn/started", r#"{"threadId":"thread","turn":{"id":"turn","status":"inProgress"}}"#);
        let lines = notice("turn/plan/updated", r#"{
            "threadId":"thread","turnId":"turn","plan":[
                {"step":"Write code","status":"completed"},
                {"step":"Verify behavior","status":"inProgress"},
                {"step":"Land change","status":"pending"}
            ]
        }"#);
        let events: Vec<_> = lines.iter().flat_map(|line| crate::transcript::read(line)).collect();
        assert_eq!(events, vec![DroneEvent::PlanUpdated { tasks: vec![
            ("Write code".into(), PlanStatus::Completed),
            ("Verify behavior".into(), PlanStatus::InProgress),
            ("Land change".into(), PlanStatus::Pending),
        ] }]);
        assert!(notice("turn/plan/updated", r#"{"threadId":"thread","turnId":"old","plan":[]}"#).is_empty());
        assert!(notice("turn/plan/updated", r#"{"threadId":"other","turnId":"turn","plan":[]}"#).is_empty());
        let cleared = notice("turn/plan/updated", r#"{"threadId":"thread","turnId":"turn","plan":[]}"#);
        assert_eq!(crate::transcript::read(&cleared[0]), vec![DroneEvent::PlanUpdated { tasks: vec![] }]);
    }

    #[test]
    fn a_goal_turn_reaches_fleet_after_the_prompted_turn_completes() {
        let dir = std::env::temp_dir().join(format!("armada-codex-goal-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let thread = dir.join("thread");
        let (input, heard) = mpsc::channel();
        let server = |json: &str| Heard::Server(ipc::decode("fixture", json.as_bytes()).unwrap());
        for event in [
            Heard::Fleet(Asked::Turn("Begin".into())),
            server(r#"{"id":1,"result":{}}"#),
            server(r#"{"id":2,"result":{"thread":{"id":"thread"},"model":"codex-fixture-model"}}"#),
            // App Server may publish the notification before answering turn/start.
            server(
                r#"{"method":"turn/started","params":{"threadId":"thread","turn":{"id":"prompted","status":"inProgress"}}}"#,
            ),
            server(r#"{"id":3,"result":{"turn":{"id":"prompted","status":"inProgress"}}}"#),
            server(
                r#"{"method":"turn/completed","params":{"threadId":"thread","turn":{"id":"prompted","status":"completed"}}}"#,
            ),
            server(
                r#"{"method":"turn/started","params":{"threadId":"thread","turn":{"id":"goal","status":"inProgress"}}}"#,
            ),
            server(
                r#"{"method":"item/completed","params":{"threadId":"thread","turnId":"goal","item":{"type":"agentMessage","id":"msg","text":"Goal continued."}}}"#,
            ),
            server(
                r#"{"method":"turn/completed","params":{"threadId":"thread","turn":{"id":"goal","status":"completed"}}}"#,
            ),
            Heard::Closed,
        ] {
            input.send(event).unwrap();
        }
        let mut requested = Vec::new();
        let mut lines = Vec::new();
        let result = drive(
            "job",
            thread.to_str().unwrap(),
            Path::new("/new-slot"),
            BTreeMap::new(),
            &mut requested,
            heard,
            |line| lines.push(line.to_string()),
        );
        let saved = std::fs::read_to_string(thread).unwrap();
        std::fs::remove_dir_all(dir).unwrap();
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(saved, "thread");
        let requested = String::from_utf8(requested).unwrap();
        assert_eq!(requested.matches(r#""method":"turn/start""#).count(), 1);
        assert!(requested.contains(r#""cwd":"/new-slot""#));
        assert!(requested.contains(r#""approvalPolicy":"never""#));
        assert_eq!(lines.len(), 5);
        assert!(lines[0].contains("\"autonomous\":false"));
        assert!(lines[2].contains("\"autonomous\":true"));
        assert!(lines[0].contains("\"model\":\"codex-fixture-model\""));
        assert!(lines[2].contains("\"model\":\"codex-fixture-model\""));
        assert!(lines[3].contains("Goal continued."));
    }
    #[test]
    fn resuming_a_codex_goal_uses_the_new_directory_and_can_interrupt_it() {
        let dir =
            std::env::temp_dir().join(format!("armada-codex-goal-resume-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let thread = dir.join("thread");
        std::fs::write(&thread, "kept-thread").unwrap();
        let (input, heard) = mpsc::channel();
        let server = |json: &str| Heard::Server(ipc::decode("fixture", json.as_bytes()).unwrap());
        for event in [
            server(r#"{"id":1,"result":{}}"#),
            server(
                r#"{"method":"turn/started","params":{"threadId":"kept-thread","turn":{"id":"goal","status":"inProgress"}}}"#,
            ),
            server(r#"{"id":2,"result":{"thread":{"id":"kept-thread"},"model":"codex-resumed-model"}}"#),
            Heard::Fleet(Asked::Control {
                id: "fleet-stop".into(),
                interrupt: true,
            }),
            server(r#"{"id":3,"result":{}}"#),
            server(
                r#"{"method":"turn/completed","params":{"threadId":"kept-thread","turn":{"id":"goal","status":"interrupted"}}}"#,
            ),
            Heard::Closed,
        ] {
            input.send(event).unwrap();
        }
        let mut requested = Vec::new();
        let mut lines = Vec::new();
        let result = drive(
            "job",
            thread.to_str().unwrap(),
            Path::new("/moved-slot"),
            BTreeMap::new(),
            &mut requested,
            heard,
            |line| lines.push(line.to_string()),
        );
        std::fs::remove_dir_all(dir).unwrap();
        assert!(result.is_ok(), "{result:?}");
        let requested = String::from_utf8(requested).unwrap();
        assert!(requested.contains(r#""method":"thread/resume""#));
        assert!(requested.contains(r#""cwd":"/moved-slot""#));
        assert!(requested.contains(r#""method":"turn/interrupt""#));
        assert!(requested.contains(r#""turnId":"goal""#));
        assert!(lines[0].contains(r#""autonomous":true"#));
        assert!(lines[0].contains(r#""model":"codex-resumed-model""#));
        assert!(lines[1].contains(r#""request_id":"fleet-stop""#));
        assert!(lines[2].contains("The turn was stopped"));
    }
    #[test]
    fn a_prompt_survives_the_busy_reply_before_a_goal_start() {
        let dir =
            std::env::temp_dir().join(format!("armada-codex-goal-race-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let thread = dir.join("thread");
        let (input, heard) = mpsc::channel();
        let server = |json: &str| Heard::Server(ipc::decode("fixture", json.as_bytes()).unwrap());
        for event in [
            Heard::Fleet(Asked::Turn("Keep this prompt".into())),
            server(r#"{"id":1,"result":{}}"#),
            server(r#"{"id":2,"result":{"thread":{"id":"thread"}}}"#),
            server(
                r#"{"id":3,"error":{"message":"failed to submit turn input: ActiveTurnNotSteerable { turn_kind: Review }"}}"#,
            ),
            server(
                r#"{"method":"turn/started","params":{"threadId":"thread","turn":{"id":"goal","status":"inProgress"}}}"#,
            ),
            server(
                r#"{"method":"turn/completed","params":{"threadId":"thread","turn":{"id":"goal","status":"completed"}}}"#,
            ),
            server(r#"{"id":4,"result":{"turn":{"id":"prompted","status":"inProgress"}}}"#),
            server(
                r#"{"method":"turn/started","params":{"threadId":"thread","turn":{"id":"prompted","status":"inProgress"}}}"#,
            ),
            server(
                r#"{"method":"turn/completed","params":{"threadId":"thread","turn":{"id":"prompted","status":"completed"}}}"#,
            ),
            Heard::Closed,
        ] {
            input.send(event).unwrap();
        }
        let mut requested = Vec::new();
        let mut lines = Vec::new();
        let result = drive(
            "job",
            thread.to_str().unwrap(),
            Path::new("/slot"),
            BTreeMap::new(),
            &mut requested,
            heard,
            |line| lines.push(line.to_string()),
        );
        std::fs::remove_dir_all(dir).unwrap();
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(
            String::from_utf8(requested)
                .unwrap()
                .matches("Keep this prompt")
                .count(),
            2
        );
        assert_eq!(lines.len(), 4);
        assert!(lines[0].contains(r#""autonomous":true"#));
        assert!(lines[2].contains(r#""autonomous":false"#));
    }
    #[test]
    fn codex_checks_the_resumed_threads_fleet_tool_catalog() {
        use adapter_traits::DroneEvent;

        let dir = std::env::temp_dir().join(format!("armada-codex-door-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let thread = dir.join("thread");
        std::fs::write(&thread, "kept-thread").unwrap();
        let server = |json: &str| Heard::Server(ipc::decode("fixture", json.as_bytes()).unwrap());
        for (catalog, ready) in [
            (r#"{"id":0,"result":{"data":[{"name":"armada-fleet","tools":{},"toolsError":"not reachable"}]}}"#, false),
            (r#"{"id":0,"result":{"data":[{"name":"armada-fleet","tools":{"waiting_for":{}},"toolsError":null}]}}"#, true),
        ] {
            let (send, heard) = mpsc::channel();
            for event in [
                server(r#"{"id":1,"result":{}}"#),
                server(r#"{"id":2,"result":{"thread":{"id":"kept-thread"},"model":"a-model"}}"#),
                server(catalog),
                Heard::Closed,
            ] {
                send.send(event).unwrap();
            }
            let mut requested = Vec::new();
            let mut events = Vec::new();
            drive("job", thread.to_str().unwrap(), &dir, BTreeMap::new(),
                &mut requested, heard, |line| events.extend(crate::transcript::read(line))).unwrap();
            let requested = String::from_utf8(requested).unwrap();
            assert!(requested.contains(r#""method":"thread/resume""#));
            assert!(requested.contains(r#""method":"mcpServerStatus/list","params":{"threadId":"kept-thread","serverName":"armada-fleet"}"#));
            assert_eq!(events, [DroneEvent::FleetDoorChecked { ready }]);
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn codex_status_is_unverified_until_a_successful_call() {
        use crate::{Answered, McpState};

        let flags = [
            "--config",
            "mcp_servers.armada-fleet.command=1",
            "--config",
            "mcp_servers.stitch={ url = \"https://example.test/mcp\" }",
        ]
        .map(String::from);
        let servers = configured_servers(&flags);
        let status = |servers: &BTreeMap<String, bool>| {
            let answer =
                crate::control_answer(&mcp_status("status", servers)).expect("control answer");
            let Ok(Answered::Servers(rows)) = answer.outcome else {
                panic!("MCP rows expected")
            };
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0].name, "stitch");
            assert_eq!(rows[0].scope.as_deref(), Some("kit-codex"));
            rows[0].state
        };
        assert_eq!(status(&servers), McpState::Connecting);
        let mut stream = Stream {
            session: "job",
            thread: "thread".into(),
            model: None,
            active: Some(Active {
                id: "turn".into(),
                translator: Translator::default(),
            }),
            total: Usage::default(),
            previous: Usage::default(),
            servers,
            door: "pending",
        };
        for (json, expected) in [
            (
                r#"{"threadId":"thread","turnId":"turn","item":{"id":"call","type":"mcpToolCall","server":"stitch","tool":"list_projects","status":"failed","error":{"message":"auth"}}}"#,
                McpState::Connecting,
            ),
            (
                r#"{"threadId":"thread","turnId":"turn","item":{"id":"call-2","type":"mcpToolCall","server":"stitch","tool":"list_projects","status":"completed"}}"#,
                McpState::Connected,
            ),
        ] {
            stream.notice(
                "item/completed",
                ipc::decode("fixture", json.as_bytes()).unwrap(),
                None,
            );
            assert_eq!(status(&stream.servers), expected);
        }
    }
}
