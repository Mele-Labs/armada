//! One line of a Drone's output, read.
//!
//! **A deserialiser, not a parser.** Every fact Armada needs is a named key on
//! a typed event — measured, spike 3 — so nothing here regexes prose, infers
//! from ordering, or guesses. The shapes below are that stream's, which is why
//! they are in this crate and nowhere else.
//!
//! **Bytes enter the process here, through the one codec that reads them.**
//! `ipc::decode` does the reading: gate rule five scopes the untyped-JSON entry
//! points to the crates where bytes arrive, and calling through the codec is
//! how this crate reads a stream without becoming a third of them — the same
//! route `fleet` already takes for its runtime file.
//!
//! **Nothing is dropped, in either direction.** A line that does not decode is
//! [`DroneEvent::Unreadable`] and one this vocabulary has no name for is
//! [`DroneEvent::Unrecognised`]. A decoder answering "nothing happened" is the
//! pre-filtered query in another shape, and the caller could not tell a quiet
//! Drone from a stream it stopped reading. **It holds at the block too**: a
//! turn is several lines, each answering for itself.
//!
//! **Four fields are deliberately not read**: `is_error`, `subtype`,
//! `stop_reason` and `terminal_reason` on the terminating event. All four were
//! present, agreeing and wrong on a run that did nothing — so there is no field
//! on [`DroneEvent::Ended`] to put them in, and a gate cannot read one by
//! mistake.

use adapter_traits::{CallDetail, DroneEvent, HarnessReading, PlanStatus, Speaker};
use serde::Deserialize;

use crate::acted::{self, Arguments, Body, Said};

mod tasks;

pub use tasks::{asked_to_stop_task, background_form, writing_task_output};

/// How much of an unreadable line is carried back.
///
/// Enough to recognise, not enough to be a second copy of the stream in a log.
/// A runaway line is still a line, and the reason it is unreadable is usually
/// in the first few characters.
const KEEP: usize = 240;

/// A turn that carried the model's working with no summary of it: the harness
/// withheld it, or wrote it empty. What a reader cannot do without is knowing
/// the turn had reasoning in it at all — a turn that thought for thirty seconds
/// and then made one call rendered as one call, and the removal was invisible.
/// A summary that was written is a [`DroneEvent::Reasoned`].
const REASONED: &str = "the Drone's reasoning, not carried";

/// A block whose `type` this vocabulary has no variant for.
///
/// The spelling is not carried: serde's catch-all variant consumes the tag, and
/// a second read of the block to recover it would cost every ordinary turn.
const UNNAMED_BLOCK: &str = "a block Armada does not name";

/// A turn whose content held nothing at all — which is a different fact from a
/// turn holding blocks this vocabulary does not name, and they say so one row
/// each.
const EMPTY_TURN: &str = "a turn with nothing in it Armada names";

/// The model an assistant line names when the harness wrote it with no model
/// behind it, such as a local command's output: [`Speaker::Harness`]'s line.
const NO_MODEL: &str = "<synthetic>";

/// The top-level `error` of an assistant line the harness wrote because its sign-in ran out and
/// would not renew: [`DroneEvent::SignedOut`]. The harness gives the same `error` to a 403, such as
/// a Cloudflare page or a model the account may not use, so a line whose status is not 401 is no
/// sign-out: see [`MessageLine::api_error_status`].
const SIGNED_OUT: &str = "authentication_failed";

/// The `error` Claude Code 2.1.325 gives the same line, which names many refusals besides, so it is a
/// sign-out only where the harness's own sentence opens with [`LOGIN_EXPIRED`].
const REFUSED: &str = "invalid_request";

/// How the harness's sentence opens on a line under [`REFUSED`] whose sign-in ran out.
const LOGIN_EXPIRED: &str = "Login expired";

/// Read one line.
///
/// Never empty, and never a `Result` — see this module's note.
pub fn read(line: &str) -> Vec<DroneEvent> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return vec![DroneEvent::Unreadable {
            line: String::new(),
            why: String::from("the line is blank"),
        }];
    }

    let read: Line = match ipc::decode("drone transcript line", trimmed.as_bytes()) {
        Ok(read) => read,
        Err(why) => {
            return vec![DroneEvent::Unreadable {
                line: keep(trimmed),
                why: why.why,
            }]
        }
    };

    match read {
        Line::System(system) => vec![system_event(system)],
        // **The one place the speaker is known**, and it is the line's own
        // tag and model rather than anything the text says. See `Speaker`.
        Line::Assistant(mut message) => {
            let by = match message.message.model.as_deref() {
                Some(NO_MODEL) => Speaker::Harness,
                _ => Speaker::Drone,
            };
            let error = message.error.take();
            let status = message.api_error_status.take();
            let mut events = blocks(message, by);
            let signed_out = match error.as_deref() {
                Some(SIGNED_OUT) => status.is_none_or(|status| status.is(401)),
                Some(REFUSED) => events.iter().any(|event| {
                    matches!(event, DroneEvent::Said { text, by: Speaker::Harness } if text.starts_with(LOGIN_EXPIRED))
                }),
                _ => false,
            };
            if signed_out {
                events.push(DroneEvent::SignedOut);
            }
            events
        }
        Line::User(message) => blocks(message, Speaker::Armada),
        Line::Result(result) => vec![DroneEvent::Ended {
            turns: result.num_turns,
            cost_micros: micros(result.total_cost_usd),
            refusals: result.permission_denials.len(),
        }],
        Line::RateLimit(event) => vec![DroneEvent::QuotaMoved {
            window: event.rate_limit_info.rate_limit_type,
            status: event.rate_limit_info.status,
            resets_at: event.rate_limit_info.resets_at,
        }],
        Line::Unnamed => vec![DroneEvent::Unrecognised {
            kind: kind_of(trimmed),
        }],
    }
}

/// A `system` line, told apart by its own subtype.
///
/// Seven of them matter and the rest are noise from the harness's own
/// machinery. `init` is where the confinement is observable from inside the
/// session: `mcp_servers` is what the Drone actually came up holding, which is
/// the only reading that can contradict the flag Armada passed.
///
/// **`background_tasks_changed` is the third and it is read as a level.** The
/// harness spells the same fact four ways. This one carries the whole
/// outstanding set rather than one task's move, which is what lets
/// `DroneEvent::BackgroundWork` be a level instead of a fold that has to know
/// every terminal status the harness can send. **The other three are read for
/// what they alone carry** — which call a task belongs to, how it ended, where
/// its output went (`tasks.rs`) — and a task this one stops naming has ended,
/// whether or not they were heard.
///
/// **`thinking_tokens` is the last**, read for how much the model thought and
/// never for what: the reasoning text is a separate block, not carried.
fn system_event(system: SystemLine) -> DroneEvent {
    match system.subtype.as_str() {
        "init" => {
            let harness = harness_read(&system);
            DroneEvent::Started {
                autonomous: system.autonomous,
                session: system.session_id.unwrap_or_default(),
                model: system.model.unwrap_or_default(),
                mcp_servers: system.mcp_servers.len(),
                harness,
            }
        }
        "fleet_door_checked" => match system.ready {
            Some(ready) => DroneEvent::FleetDoorChecked { ready },
            None => DroneEvent::Unrecognised { kind: String::from("system/fleet_door_checked") },
        },
        "plan_updated" => DroneEvent::PlanUpdated {
            tasks: system.plan.into_iter().map(|(text, status)| {
                let status = match status {
                    ipc::ReportedTaskStatus::Pending => PlanStatus::Pending,
                    ipc::ReportedTaskStatus::InProgress => PlanStatus::InProgress,
                    ipc::ReportedTaskStatus::Completed => PlanStatus::Completed,
                };
                (text, status)
            }).collect(),
        },
        "permission_denied" => DroneEvent::Refused {
            tool: system.tool_name.unwrap_or_default(),
            call: system.tool_use_id.unwrap_or_default(),
            because: system.decision_reason.unwrap_or_default(),
        },
        "background_tasks_changed" => DroneEvent::BackgroundWork {
            outstanding: system.tasks.into_iter().filter_map(|task| task.task_id).collect(),
        },
        "task_started" => tasks::started(system),
        "task_updated" => tasks::updated(system),
        "task_notification" => tasks::notified(system),
        // The estimate `crate::watching` already reads for the proposer. A
        // line without its figure stays unrecognised rather than reading as a
        // call that thought nothing.
        "thinking_tokens" => match system.estimated_tokens {
            Some(estimated_tokens) => DroneEvent::Thinking { estimated_tokens },
            None => DroneEvent::Unrecognised {
                kind: String::from("system/thinking_tokens"),
            },
        },
        other => DroneEvent::Unrecognised {
            kind: format!("system/{other}"),
        },
    }
}

/// The name of the mod's plugin in the `plugins` list. A plugin loaded by `--plugin-dir` may be
/// listed as `armada@<where from>`.
const MOD_PLUGIN: &str = "armada";

/// The tools a session keeps a task list with: the harness's task tools, or the one an older harness
/// served instead.
const TASK_TOOLS: [&str; 2] = ["TaskCreate", "TodoWrite"];

/// What `init` says the session came up holding, as [`HarnessReading`]. A list entry that is not a
/// name, or has no status, is read as absent: it cannot show a piece is there.
fn harness_read(system: &SystemLine) -> HarnessReading {
    HarnessReading {
        name: crate::harness::HeadlessAgent::harness_name().to_string(),
        update: crate::harness::HeadlessAgent::update_command(),
        version: system.claude_code_version.clone().unwrap_or_default(),
        mod_loaded: system.plugins.iter().filter_map(Entry::name).any(|name| name.split('@').next() == Some(MOD_PLUGIN)),
        // Claude lists its tools at startup, so an empty Fleet tool list means its door is
        // unusable. The Codex turn runner's synthetic init has no startup tool list.
        door_connected: system.mcp_servers.iter().any(|one| {
            one.name() == Some(ipc::door::SERVER) && one.status() == Some("connected")
        }) && (system.autonomous.is_some() || system.model.as_deref() == Some(crate::codex_turns::CODEX_HARNESS)
            || system.tools.iter().filter_map(Entry::name).any(|name| name.starts_with("mcp__") && kept_tool(name))),
        task_tools: system.tools.iter().filter_map(Entry::name).any(|name| TASK_TOOLS.contains(&name)),
        door: door_state(system),
        tools: kept_names(system.tools.iter(), kept_tool),
        skills: kept_names(system.skills.iter(), |name| name.starts_with(MOD_SKILLS)),
        cwd: system.cwd.clone().unwrap_or_default(),
    }
}

/// The skills the mod brings, `armada:<name>`. Another plugin's name a person's own setup.
const MOD_SKILLS: &str = "armada:";

/// Whether a tool is the harness's own or Fleet's door's. **Another MCP server's tools are dropped**:
/// their names are a person's private connectors, and nothing downstream may be able to leak them.
fn kept_tool(name: &str) -> bool {
    !name.starts_with("mcp__") || name.strip_prefix("mcp__").and_then(|rest| rest.strip_prefix(ipc::door::SERVER)).is_some_and(|rest| rest.starts_with("__"))
}

/// The names in a list that `keep` allows, sorted and without repeats.
fn kept_names<'a>(list: impl Iterator<Item = &'a Entry>, keep: impl Fn(&str) -> bool) -> Vec<String> {
    let names: std::collections::BTreeSet<&str> = list.filter_map(Entry::name).filter(|name| keep(name)).collect();
    names.into_iter().map(str::to_string).collect()
}

/// What the line says of Fleet's door: its status where it is a word, `absent` where it is not listed.
fn door_state(system: &SystemLine) -> String {
    let Some(door) = system.mcp_servers.iter().find(|one| one.name() == Some(ipc::door::SERVER)) else {
        return String::from("absent");
    };
    match door.status() {
        Some(status) if status.len() <= 24 && status.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-')) => status.to_string(),
        _ => String::from("unknown"),
    }
}

/// The content blocks of one turn.
///
/// **No block leaves without a row.** A block this vocabulary has no variant
/// for is a [`DroneEvent::Unrecognised`] carrying what it was — the same answer
/// [`system_event`] gives a subtype it does not name, and the rule the whole
/// module follows, applied one level down.
///
/// What shipped applied it only to a turn that had nothing else, so a turn that
/// reasoned and then made a call rendered as the call alone and a reader could
/// not tell that anything had been taken out.
fn blocks(message: MessageLine, by: Speaker) -> Vec<DroneEvent> {
    let blocks = match message.message.content {
        // An injected turn is replayed with its content as a plain string.
        // Carried as prose, because that is what it is: Fleet's own words
        // coming back as the acknowledgement that they landed — stamped with
        // whose, which is #110.
        Content::Prose(text) => {
            return vec![DroneEvent::Said { text, by }];
        }
        Content::Blocks(blocks) => blocks,
    };

    let mut reasoned = false;
    let located = blocks.iter().filter_map(output_located);
    let located: Vec<DroneEvent> = located.collect();
    let mut events: Vec<DroneEvent> = blocks
        .into_iter()
        .filter_map(|block| match block {
            Block::ToolUse { id, name, input } => Some(DroneEvent::Called {
                detail: detail(&name, &input)
                    .described(input.description.as_deref())
                    .summarised(input.summary.as_deref().filter(|_| name == "SendMessage")),
                tool: name,
                call: id,
            }),
            Block::ToolResult {
                tool_use_id,
                is_error,
                ..
            } => Some(DroneEvent::Answered {
                call: tool_use_id,
                failed: is_error,
            }),
            // **A block list is not the Drone's by construction**: an
            // injected turn arrives as one wherever the caller wrote blocks.
            Block::Text { text } => Some(DroneEvent::Said { text, by }),
            // **One row per turn, not one per block.** What a reader is owed is
            // that the turn reasoned, which is a fact about the turn; a turn's
            // working arrives as several blocks, and a row each would put
            // volume into the fold that already reads as noise.
            Block::Thinking { thinking } if !thinking.trim().is_empty() => {
                reasoned = true;
                Some(DroneEvent::Reasoned {
                    text: thinking.trim().to_string(),
                })
            }
            Block::Thinking { .. } => match reasoned {
                true => None,
                false => {
                    reasoned = true;
                    Some(DroneEvent::Unrecognised {
                        kind: String::from(REASONED),
                    })
                }
            },
            Block::Unnamed => Some(DroneEvent::Unrecognised {
                kind: String::from(UNNAMED_BLOCK),
            }),
        })
        .collect();
    events.extend(located);

    if events.is_empty() {
        events.push(DroneEvent::Unrecognised {
            kind: String::from(EMPTY_TURN),
        });
    }
    events
}

/// What the call was on, in the words a person would use — a path, a command,
/// a pattern.
///
/// The keys are the tools' own and the order is first-present-wins rather than
/// one arm per tool: a tool the list does not name still shows its path or its
/// command, and a tool that grows an argument does not need an arm here.
///
/// **What is deliberately not kept is content.** `Write`'s `content` arrives
/// as [`LinesIn`], a count taken as it is decoded, so the largest argument in
/// the stream has nowhere to be held.
fn detail(name: &str, input: &ToolInput) -> CallDetail {
    // A Commander's act is named by its figure, before any key the generic
    // reading below would take from the same call (`job_id`, say).
    let operation = name.rsplit("__").next().unwrap_or(name);
    let call = Arguments {
        task_id: input.task_id.as_ref(),
        drone_id: input.drone_id.as_ref(),
        body: input.body.as_ref(),
    };
    if let Some(sketch) = acted::sketch_call(operation, &call) {
        return CallDetail::of(&sketch);
    }
    if let Some(figure) = acted::figure(operation, &call) {
        return CallDetail::of(&figure);
    }
    if let Some(file_path) = &input.file_path {
        let path = under_home(file_path);
        return match edited(input) {
            Some(size) => CallDetail::of(&format!("{path} {size}")),
            None => CallDetail::of(&path),
        };
    }
    if let Some(command) = &input.command {
        return CallDetail::of(command);
    }
    if let Some(pattern) = &input.pattern {
        return match &input.path {
            Some(path) => CallDetail::of(&format!("{pattern} in {}", under_home(path))),
            None => CallDetail::of(pattern),
        };
    }
    // `leave_note`: who it was for, then what it said. #1000.
    if let (Some(to), Some(note)) = (&input.to, &input.note) {
        return CallDetail::of(&format!("to {to}: {note}"));
    }
    // `SendMessage`: who it went to, then what it said.
    if let (Some(to), Some(message)) = (&input.to, &input.message) {
        return CallDetail::of(&format!("to {to}: {message}"));
    }
    // `draft_fix`: which test the Drone said is broken on main. Both keys, so a
    // stray `test` on another tool leaves that tool's row alone. #999.
    if let (Some(check), Some(test)) = (&input.check, &input.test) {
        return CallDetail::of(&format!("{test} under {check}, broken on main"));
    }
    if let Some(declared) = &input.context_paths {
        return CallDetail::of(&declared_as(declared));
    }
    // `run_checks`'s one argument, as a word: the only key here that is not
    // text, so it is spelled out rather than fallen through to.
    if let Some(narrowed) = input.only_what_changed {
        return CallDetail::of(match narrowed {
            true => "only what changed",
            false => "the whole repository",
        });
    }
    if let Some(job_id) = &input.job_id {
        return CallDetail::of(job_id);
    }
    match [&input.query, &input.url, &input.description, &input.claimed]
        .into_iter()
        .flatten()
        .next()
    {
        Some(text) => CallDetail::of(text),
        None => CallDetail::none(),
    }
}

/// A declared scope on one line.
///
/// **An empty declaration reads as `[]`, not as nothing.** A step that will
/// change nothing has declared that, and it is a different fact from a step
/// that never called — which is what a blank detail looks like. Each path goes
/// through [`under_home`] even though the tool asks for repository-relative
/// ones: what a Drone types is what a Drone types, and a row is read by people.
///
/// The join is assembled before it is bounded, unlike a command. A path list
/// is many short strings rather than one that could be the size of a file, so
/// what [`CallDetail`] throws away here is bytes serde already materialised.
fn declared_as(paths: &[String]) -> String {
    if paths.is_empty() {
        return String::from("[]");
    }
    paths
        .iter()
        .map(|path| under_home(path))
        .collect::<Vec<String>>()
        .join(", ")
}

/// An edit's size, the way a diff states it.
///
/// The two strings are read for their line counts and **neither is carried** —
/// what an edit changed a line to is the work, not the row.
///
/// **A `Write` is `+N`, the lines it wrote**, and never a `-`: what the file
/// held before is not in the call, so a Write over an existing file is not
/// claimed to have removed anything. Like an Edit's, it is the size of what the
/// call sent and not a diff. #1187.
fn edited(input: &ToolInput) -> Option<String> {
    if let Some(new) = input.new_string.as_deref() {
        let old = input.old_string.as_deref().unwrap_or_default();
        return Some(format!("+{} -{}", counted(new), counted(old)));
    }
    input
        .content
        .as_ref()
        .map(|written| format!("+{}", written.0))
}

fn counted(text: &str) -> usize {
    text.lines().count()
}

/// A path with the operator's home elided to `~`.
///
/// Spike 3 measured the concrete leak: the session's opening event carried the
/// home path and had to be scrubbed by hand before this repository could hold
/// the capture. A row naming a file the Drone read would carry it again on
/// every call, so the two leading components of a home-shaped path are replaced
/// rather than sent.
pub(crate) fn under_home(path: &str) -> String {
    let mut parts = path.split('/');
    match (parts.next(), parts.next(), parts.next()) {
        (Some(""), Some("Users") | Some("home"), Some(_)) => {
            format!("~/{}", parts.collect::<Vec<&str>>().join("/"))
        }
        _ => String::from(path),
    }
}

/// The `type` of a line this vocabulary has no variant for.
///
/// A second, deliberately tiny read, taken only on the branch that needs it —
/// so the ordinary line costs one decode and the unrecognised one costs the
/// name it is reported under.
fn kind_of(line: &str) -> String {
    match ipc::decode::<Tag>("drone transcript line", line.as_bytes()) {
        Ok(tag) => tag.kind,
        Err(_) => String::from("a line with no type"),
    }
}

/// Millionths of a dollar, from the fraction the harness reports.
///
/// A negative or non-finite cost is nought rather than an error: a budget is
/// what this feeds, and a budget that cannot be read is not a reason to end a
/// Job. It cannot silently overstate, which is the direction that would matter.
fn micros(usd: f64) -> u64 {
    if !usd.is_finite() || usd <= 0.0 {
        return 0;
    }
    (usd * 1_000_000.0).round() as u64
}

fn keep(line: &str) -> String {
    let cut = line
        .char_indices()
        .nth(KEEP)
        .map(|(at, _)| at)
        .unwrap_or(line.len());
    String::from(&line[..cut])
}

// ------------------------------------------------------- the stream's shapes

/// The `type` alone, for a line nothing else matched.
#[derive(Deserialize)]
struct Tag {
    #[serde(rename = "type")]
    kind: String,
}

#[derive(Deserialize)]
#[serde(tag = "type")]
enum Line {
    #[serde(rename = "system")]
    System(SystemLine),
    #[serde(rename = "assistant")]
    Assistant(MessageLine),
    #[serde(rename = "user")]
    User(MessageLine),
    #[serde(rename = "result")]
    Result(ResultLine),
    #[serde(rename = "rate_limit_event")]
    RateLimit(RateLimitLine),
    /// Anything else the stream carries. Named rather than skipped.
    #[serde(other)]
    Unnamed,
}

#[derive(Deserialize)]
struct SystemLine {
    subtype: String,
    ready: Option<bool>,
    #[serde(default)]
    plan: Vec<(String, ipc::ReportedTaskStatus)>,
    autonomous: Option<bool>,
    session_id: Option<String>,
    model: Option<String>,
    /// Present on `init`: the directory the process runs in.
    cwd: Option<String>,
    #[serde(default)]
    mcp_servers: Vec<Entry>,
    /// Present on `init`: the plugins the session loaded, and the tools it was served. Read for the
    /// names only.
    #[serde(default)]
    plugins: Vec<Entry>,
    #[serde(default)]
    tools: Vec<Entry>,
    #[serde(default)]
    skills: Vec<Entry>,
    claude_code_version: Option<String>,
    tool_name: Option<String>,
    tool_use_id: Option<String>,
    decision_reason: Option<String>,
    /// Present on `background_tasks_changed` and nowhere else: the whole
    /// outstanding set, re-stated each time it changes. Only each task's id is
    /// read: what a Drone put in the background is its own, and which of it is
    /// still there is the whole of what Fleet needs.
    #[serde(default)]
    tasks: Vec<Outstanding>,
    /// The task lines (`tasks.rs`) and no other: which task, the call that asked for it, and what
    /// each of the three says of it.
    task_id: Option<String>,
    description: Option<String>,
    is_backgrounded: Option<bool>,
    patch: Option<TaskPatch>,
    status: Option<String>,
    output_file: Option<String>,
    summary: Option<String>,
    /// Present on `thinking_tokens` and nowhere else: the harness's estimate
    /// of how much the model has thought so far in this call. The
    /// `estimated_tokens_delta` beside it is not read; the running figure
    /// already holds it.
    estimated_tokens: Option<u64>,
}

/// A task of a `background_tasks_changed` set. Only its id is read.
#[derive(Deserialize)]
struct Outstanding {
    task_id: Option<String>,
}

/// What a `task_updated` changed. Only the status is read.
#[derive(Deserialize)]
struct TaskPatch {
    status: Option<String>,
}

/// An entry of an `init` list: a bare name, or an object with a name and perhaps a status. Anything
/// else is kept as present and nameless, so the list still counts. **Only the name and the
/// status are read**, for [`Counted`]'s reason: the rest is the operator's own inventory.
#[derive(Deserialize)]
#[serde(untagged)]
enum Entry {
    Bare(String),
    Described { name: String, status: Option<String> },
    Other(Counted),
}

impl Entry {
    fn name(&self) -> Option<&str> {
        match self {
            Entry::Bare(name) | Entry::Described { name, .. } => Some(name),
            Entry::Other(_) => None,
        }
    }

    fn status(&self) -> Option<&str> {
        match self {
            Entry::Described { status, .. } => status.as_deref(),
            _ => None,
        }
    }
}

/// An entry that is counted and never read, whatever shape it arrives in.
///
/// **Deliberately opaque.** What is in the operator's own inventory is not
/// Armada's business and is not something to copy into a log; how many there
/// are is the whole of what the confinement claim rests on. The refusal list on
/// the terminating event is counted the same way and for the same reason — the
/// inputs it carries are the Drone's own, and Fleet needs the count.
///
/// `IgnoredAny` rather than an empty struct, because an empty struct only
/// accepts a map: the checked-in captures carry these entries as strings, and a
/// decoder that insisted on objects would read a whole line as unreadable over
/// a field it had already decided not to look at.
type Counted = serde::de::IgnoredAny;

#[derive(Deserialize)]
struct MessageLine {
    message: Message,
    /// Set by the harness on a line it wrote in place of a turn it could not take. Read only for
    /// [`SIGNED_OUT`] and [`REFUSED`].
    #[serde(default)]
    error: Option<String>,
    /// The HTTP status behind [`Self::error`], which the stream and the transcript spell apart.
    #[serde(default, alias = "apiErrorStatus")]
    api_error_status: Option<Status>,
}

/// An HTTP status as a line gives it. Anything but a number is kept as unknown, so an odd value
/// never makes the whole line unreadable.
#[derive(Deserialize)]
#[serde(untagged)]
enum Status {
    Code(u16),
    Other(serde::de::IgnoredAny),
}

impl Status {
    fn is(&self, code: u16) -> bool {
        matches!(self, Status::Code(own) if *own == code)
    }
}

#[derive(Deserialize)]
struct Message {
    #[serde(default = "Content::none")]
    content: Content,
    /// Read only to tell the harness's own lines apart: [`NO_MODEL`].
    #[serde(default)]
    model: Option<String>,
}

/// A tool result's content: one string, or a list of parts of which only the text is read.
#[derive(Deserialize)]
#[serde(untagged)]
enum ResultContent {
    Prose(String),
    Parts(Vec<ResultPart>),
}

#[derive(Deserialize)]
struct ResultPart {
    #[serde(default)]
    text: Option<String>,
}

/// What the harness says to a call it moved to the background, up to the path.
const OUTPUT_AT: &str = "Output is being written to: ";

/// Where a backgrounded command's output goes, from the call's result: `Command running in
/// background with ID: <task>. Output is being written to: <path>. You will be notified ...`.
/// **Read out of prose, as the exit code is**: a result that does not say so has no path, and a
/// miss is an absent line and never a wrong one.
fn output_located(block: &Block) -> Option<DroneEvent> {
    let Block::ToolResult { tool_use_id, content: Some(content), .. } = block else { return None };
    let text = match content {
        ResultContent::Prose(text) => text.as_str(),
        ResultContent::Parts(parts) => parts.iter().find_map(|part| part.text.as_deref().filter(|text| text.contains(OUTPUT_AT)))?,
    };
    let after = &text[text.find(OUTPUT_AT)? + OUTPUT_AT.len()..];
    let line = after.lines().next()?;
    let file = line.split(". You will be notified").next()?.trim().trim_end_matches('.');
    file.starts_with('/').then(|| DroneEvent::OutputAt { call: tool_use_id.clone(), file: file.to_string() })
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Content {
    Prose(String),
    Blocks(Vec<Block>),
}

impl Content {
    fn none() -> Content {
        Content::Blocks(Vec::new())
    }
}

#[derive(Deserialize)]
#[serde(tag = "type")]
enum Block {
    #[serde(rename = "tool_use")]
    ToolUse {
        id: String,
        name: String,
        /// Boxed: this is the one block with more than two fields, and an enum
        /// is as large as its largest variant.
        #[serde(default)]
        input: Box<ToolInput>,
    },
    #[serde(rename = "tool_result")]
    ToolResult {
        tool_use_id: String,
        #[serde(default)]
        is_error: bool,
        /// Read only for where a backgrounded command writes its output.
        #[serde(default)]
        content: Option<ResultContent>,
    },
    #[serde(rename = "text")]
    Text { text: String },
    /// The model's working, as the harness's short summary of it. **Its
    /// `signature` has no field here**: that is the working itself, encrypted,
    /// and the largest field in an ordinary turn.
    ///
    /// The redacted spelling is the same fact with the summary withheld
    /// upstream, and reads as a turn that reasoned.
    #[serde(rename = "thinking", alias = "redacted_thinking")]
    Thinking {
        #[serde(default)]
        thinking: String,
    },
    #[serde(other)]
    Unnamed,
}

/// The argument keys the tools a Drone can reach use, and no others.
///
/// **A struct rather than a map**, so what a row can carry is the list below
/// rather than whatever the tool was given — a `Write` argument is a whole file
/// and `content` is deliberately not a field here.
///
/// **Most keys are one vendor's and the last two are `ipc::mcp`'s.** Leaving
/// those out is the whole of why every `mcp__armada__*` call recorded an empty
/// detail: a key with no field is a key serde drops, so Armada's own surface
/// was the one place a call said nothing about itself. A fall-through rather
/// than a missing mechanism — `fleet::transcript::row` already carries
/// `detail` and `truncated`, and would have written whatever arrived. The two
/// names are asserted against [`ipc::mcp::SCOPE_FIELDS`],
/// [`ipc::mcp::EVIDENCE_FIELDS`] and [`ipc::mcp::CHECKS_FIELDS`] in this
/// crate's tests, so a rename there fails here rather than emptying a row
/// again.
#[derive(Deserialize, Default)]
struct ToolInput {
    /// Read, Write, Edit.
    file_path: Option<String>,
    /// Bash.
    command: Option<String>,
    /// Glob, Grep.
    pattern: Option<String>,
    /// The path a pattern is searched under.
    path: Option<String>,
    /// A search.
    query: Option<String>,
    /// A fetch.
    url: Option<String>,
    /// Bash's own summary, and a subagent's task.
    description: Option<String>,
    /// Edit. Read for its line count and never carried.
    old_string: Option<String>,
    /// Edit. Read for its line count and never carried.
    new_string: Option<String>,
    /// Write. Counted as it is decoded, and never held.
    content: Option<LinesIn>,
    /// `declare_scope`. **The one argument in the stream that is recoverable
    /// nowhere else** — no route, no log line and no store field holds what a
    /// step declared, so a drift refusal could not be read against the claim it
    /// refused.
    context_paths: Option<Vec<String>>,
    /// `submit_evidence`, and the only one of its three carried.
    ///
    /// `shown_by` and `not_claimed` are recorded in full as `StepEvidence`, so
    /// what the row is for is saying which submission this call was; three
    /// prose fields joined would be one truncated field and two elisions.
    claimed: Option<String>,
    /// `run_checks`, and the only argument it takes. **Carried because the two
    /// runs cost very different amounts of a machine**, and a row that named
    /// neither could not tell them apart.
    only_what_changed: Option<bool>,
    /// `leave_note`: which Job it was left for. #1000.
    to: Option<String>,
    /// `leave_note`: what it said. Carried because nothing else keeps a note
    /// once it has been delivered, so this row is the sender's record of it.
    note: Option<String>,
    /// `SendMessage`: what one session said to another. Carried because
    /// the receiving session's thread draws it, and nothing else shows it.
    message: Option<String>,
    /// `SendMessage`: the one line it gave the message. Read for the call's row and never joined
    /// into the detail.
    summary: Option<String>,
    /// `draft_fix`: the Check a test failed under. #999.
    check: Option<String>,
    /// `draft_fix`: the test the Drone said is broken on main. With `check`,
    /// the row is the Drone's own record of what it claimed.
    test: Option<String>,
    /// Every door operation scoped to one Job — `examine_job`,
    /// `raise_cost_cap`, `ask_person_to_approve` among them — sends this, the
    /// segment `:job_id` names in its own path. `#1041` is the first of these
    /// a viewer folds by it; the argument was already on the wire for the
    /// rest, unread until now.
    job_id: Option<String>,
    /// `restart_task` and `edit_task`: the task, a segment of their path.
    task_id: Option<Said>,
    /// `redirect_one_drone`: the Drone, a segment of its path.
    drone_id: Option<Said>,
    /// A door call's own fields. Only what [`acted::figure`] and [`acted::sketch_call`] read is kept.
    body: Option<Body>,
}

/// How many lines a string argument had, counted by the decoder.
///
/// **The string is never a `String` here.** A Write's `content` is a whole
/// file, and the visitor sees it once, borrowed, and keeps only the number.
struct LinesIn(usize);

impl<'de> Deserialize<'de> for LinesIn {
    fn deserialize<D: serde::Deserializer<'de>>(decoder: D) -> Result<LinesIn, D::Error> {
        struct Tally;
        impl serde::de::Visitor<'_> for Tally {
            type Value = LinesIn;
            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("a string")
            }
            fn visit_str<E: serde::de::Error>(self, text: &str) -> Result<LinesIn, E> {
                Ok(LinesIn(counted(text)))
            }
        }
        decoder.deserialize_str(Tally)
    }
}

#[derive(Deserialize)]
struct ResultLine {
    #[serde(default)]
    num_turns: u32,
    #[serde(default)]
    total_cost_usd: f64,
    #[serde(default)]
    permission_denials: Vec<Counted>,
}

#[derive(Deserialize)]
struct RateLimitLine {
    rate_limit_info: RateLimitInfo,
}

#[derive(Deserialize)]
struct RateLimitInfo {
    #[serde(default)]
    status: String,
    #[serde(rename = "rateLimitType", default)]
    rate_limit_type: String,
    #[serde(rename = "resetsAt", default)]
    resets_at: Option<i64>,
}

/// Who a `SendMessage` call went to and what it said, out of the detail
/// [`detail`] composed for it. **Read here, beside the line that writes it**,
/// so the two ends of that spelling cannot drift.
pub fn sent_message<'a>(tool: &str, detail: &'a str) -> Option<(&'a str, &'a str)> {
    if tool != "SendMessage" {
        return None;
    }
    let (to, message) = detail.strip_prefix("to ")?.split_once(": ")?;
    Some((to, message))
}

/// What a `SendMessage` call said and to whom, for its row. **The name is the call's own `to`**, and
/// Fleet resolves it to a Job where it can: adapters keep no ledger. The summary is the one the call's
/// input carried, kept on the detail beside the words [`sent_message`] reads.
pub fn message_sent(tool: &str, detail: &CallDetail) -> Option<ipc::ToolMessage> {
    let (to, text) = sent_message(tool, detail.whole().unwrap_or(detail.shown()))?;
    Some(ipc::ToolMessage {
        to: ipc::MessagePeer { name: to.to_string(), session_id: None, title: None },
        summary: detail.summary().map(str::to_string),
        text: text.to_string(),
    })
}

/// The file a `Write` call wrote, when it is a document, picture or prose a
/// person would open and not code: the same rule `plugins/armada/hooks/facts.ts`
/// applies to a terminal session's own `Write`. Read here, beside the line that
/// composes `{path} +{lines}`, with the elided home put back as `home`.
/// **A stream does not say whether the file was new**, so a rewrite counts.
pub fn written_document(tool: &str, detail: &str, home: &str) -> Option<String> {
    if tool != "Write" {
        return None;
    }
    let (shown, lines) = detail.rsplit_once(" +")?;
    if lines.is_empty() || !lines.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let path = match shown.strip_prefix("~/") {
        Some(rest) => format!("{}/{rest}", home.trim_end_matches('/')),
        None => shown.to_string(),
    };
    let lower = path.to_lowercase();
    let document = [
        ".md", ".mdx", ".txt", ".pdf", ".png", ".jpg", ".jpeg", ".gif", ".webp", ".svg", ".csv",
        ".doc", ".docx", ".xls", ".xlsx", ".ppt", ".pptx",
    ]
    .iter()
    .any(|extension| lower.ends_with(extension));
    let scratch = [
        "/node_modules/",
        "/.git/",
        "/.claude/",
        "/.armada/",
        "/target/",
        "/dist/",
        "/build/",
    ]
    .iter()
    .any(|part| path.contains(part))
        || ["/tmp/", "/private/tmp/", "/var/folders/"]
            .iter()
            .any(|root| path.starts_with(root));
    (document && !scratch).then_some(path)
}

/// The page of a Job's own document a `Write`, `Edit` or `MultiEdit` call wrote: an `.html` file under
/// `.armada/documents/`, with the elided home put back as `home`. **Read here, beside the lines that
/// compose the detail**: a `Write` carries `{path} +{lines}`, an `Edit` `{path} +{added} -{removed}`, and a
/// `MultiEdit` its bare path, since the stream's `edits` list is not read. [`written_document`] leaves
/// `/.armada/` out, so this is the one place such a page is told apart.
pub fn written_job_page(tool: &str, detail: &str, home: &str) -> Option<String> {
    if !matches!(tool, "Write" | "Edit" | "MultiEdit") {
        return None;
    }
    let counted = |tail: &str| !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_digit());
    let mut shown = detail;
    for mark in [" -", " +"] {
        if let Some((head, tail)) = shown.rsplit_once(mark) {
            if counted(tail) {
                shown = head;
            }
        }
    }
    let path = match shown.strip_prefix("~/") {
        Some(rest) => format!("{}/{rest}", home.trim_end_matches('/')),
        None => shown.to_string(),
    };
    (path.contains("/.armada/documents/") && path.to_lowercase().ends_with(".html")).then_some(path)
}

/// The picture a `Read` call looked at, with the elided home put back as
/// `home`. **Scratch is kept**: a screenshot an agent looks at is usually in
/// `/tmp`, and that is the one a person wants on the ledger. The same rule
/// `plugins/armada/hooks/facts.ts` applies to a terminal session's `Read`.
pub fn viewed_image(tool: &str, detail: &str, home: &str) -> Option<String> {
    if tool != "Read" {
        return None;
    }
    let path = match detail.strip_prefix("~/") {
        Some(rest) => format!("{}/{rest}", home.trim_end_matches('/')),
        None => detail.to_string(),
    };
    let lower = path.to_lowercase();
    [".png", ".jpg", ".jpeg", ".gif", ".webp"]
        .iter()
        .any(|extension| lower.ends_with(extension))
        .then_some(path)
}

#[derive(Deserialize)]
struct Parented {
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    parent_tool_use_id: Option<String>,
}

/// Whether a line is a subagent's own message rather than the agent's.
///
/// **The stream marks it and `read` does not carry it.** Claude Code sets
/// `parent_tool_use_id` on every `assistant` and `user` line produced inside a
/// subagent — a background one included — to the call that started it, and
/// `null` on the agent's own. Measured against a haiku run with
/// `run_in_background`: the subagent's text arrived as an ordinary `assistant`
/// text block, indistinguishable from the agent's by `read` alone.
///
/// **Read beside `read`, not inside it**, because a Drone wants those lines: a
/// subagent's edits are the Job's edits, and its calls are the Drone's liveness.
/// Only a hosted session's thread, which draws what the agent said, must not
/// show them as its own. `tool_progress` also carries the key, naming a Bash
/// call; it is not a message, so it is not this.
pub fn inside_a_subagent(line: &str) -> bool {
    // Every line of a turn passes here, and few carry the key set.
    if !line.contains("\"parent_tool_use_id\"") {
        return false;
    }
    ipc::decode::<Parented>("a transcript line", line.trim().as_bytes())
        .is_ok_and(|one| matches!(one.kind.as_str(), "assistant" | "user") && one.parent_tool_use_id.is_some())
}

#[derive(Deserialize)]
struct InitLine {
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    subtype: String,
    #[serde(default)]
    slash_commands: Vec<String>,
    #[serde(default)]
    skills: Vec<String>,
}

/// The commands a session's `init` line says the agent has: its slash commands,
/// then its skills that are not among them, by name. **`None` on every line
/// but that one**, so a caller may offer every line it hears. Read here and not
/// in [`read`] because only a hosted session offers them, and a Drone's events
/// are not the place to carry a list of seventy-five names.
pub fn init_commands(line: &str) -> Option<Vec<String>> {
    // Every line of a turn passes here, and only one is this one.
    if !line.contains("\"slash_commands\"") {
        return None;
    }
    let init: InitLine = ipc::decode("an init line", line.trim().as_bytes()).ok()?;
    if init.kind != "system" || init.subtype != "init" {
        return None;
    }
    let mut names = init.slash_commands;
    for skill in init.skills {
        if !names.contains(&skill) {
            names.push(skill);
        }
    }
    names.retain(|name| !name.trim().is_empty());
    Some(names)
}
