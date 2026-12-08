//! One question put to Codex and answered once: a review or a Judge reading run on Codex rather
//! than on the agent CLI. **The one-shot half of Codex**, beside `crate::codex_turns`, which keeps a
//! Job's thread going turn after turn.
//!
//! `codex exec` with the question on stdin (`-`), read-only. Plain, it prints the final message on
//! stdout and its progress on stderr; with `--json` every event is a line of stdout, and the last
//! `agent_message` is the answer, as the agent CLI's `assistant` line is in `crate::watching`.
//!
//! # What it cannot hold the call to
//!
//! | The agent CLI's fence | Codex |
//! |---|---|
//! | `--tools Read,Grep,Glob` | `--sandbox read-only`: it runs commands, and none may write |
//! | `--restricted` to the working directory | none: a read-only sandbox reads the whole disk |
//! | `Read(./.armada/**)` refused | none |
//! | `--max-turns` | none: the runner's budget ends it |
//! | `--strict-mcp-config` | `mcp_servers={}` over the operator's own |
//!
//! Read from Codex's own documentation and not yet measured: Codex is not installed where this was
//! written. The spike page `codex-jobs-spike` holds what is known.

use adapter_traits::{Ask, CallProgress, Effort, Heard, JudgeCall, ModelClient};
use serde::Deserialize;

use crate::codex_setup::{keyed_through_proxy, CodexProxy};
use crate::codex_turns::CODEX_ON_PATH;
use crate::mac_keys::SECURITY;

/// Codex, at a path somebody resolved: the one-shot client for reviews and the Judge.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodexAsk {
    program: String,
    /// The proxy Codex is signed in through, whose key the call's own shell reads.
    proxy: Option<CodexProxy>,
    /// What reads that key: `security`, or a test's stand-in.
    security: String,
}

impl CodexAsk {
    /// The CLI at `program`.
    pub fn at(program: impl Into<String>) -> CodexAsk {
        CodexAsk { program: program.into(), proxy: None, security: SECURITY.to_string() }
    }

    /// The same, asked through `proxy` where Codex is signed in through one.
    pub fn through(self, proxy: Option<CodexProxy>) -> CodexAsk {
        CodexAsk { proxy, ..self }
    }

    #[cfg(test)]
    pub(crate) fn reading_keys_with(self, security: &str) -> CodexAsk {
        CodexAsk { security: security.to_string(), ..self }
    }

    /// The process a render starts: Codex itself, or through a proxy the shell that puts its key
    /// on Codex's environment first.
    fn started(&self, args: Vec<String>) -> (String, Vec<String>) {
        match &self.proxy {
            None => (self.program.clone(), args),
            Some(_) => keyed_through_proxy(&self.security, &self.program, args),
        }
    }

    /// The CLI as it installs, resolved on the `PATH`.
    pub fn on_path() -> CodexAsk {
        CodexAsk::at(CODEX_ON_PATH)
    }

    pub fn program(&self) -> &str {
        &self.program
    }
}

impl ModelClient for CodexAsk {
    fn render(&self, ask: &Ask) -> JudgeCall {
        let (program, args) = self.started(asking(ask, false, self.proxy.as_ref()));
        JudgeCall::rendered(ask, &program, args).unattended()
    }

    /// The same call, every event a line of stdout. **The one flag that differs**, for
    /// `crate::judge`'s reason: a watched call is not a call with a longer leash.
    fn render_watched(&self, ask: &Ask) -> JudgeCall {
        let (program, args) = self.started(asking(ask, true, self.proxy.as_ref()));
        JudgeCall::rendered(ask, &program, args).unattended()
    }

    fn heard(&self, line: &str) -> Heard {
        heard(line)
    }
}

/// The argument list both renders use. Nothing readable in it: the question is on stdin.
/// Through a proxy, its `--config` values too, as a Job's turns have them.
fn asking(ask: &Ask, watched: bool, proxy: Option<&CodexProxy>) -> Vec<String> {
    let mut args: Vec<String> = vec!["exec".into()];
    if watched {
        args.push("--json".into());
    }
    args.extend([
        "--sandbox".into(),
        "read-only".into(),
        // A reading runs in a checkout, and an ask with none in a directory with no repository.
        "--skip-git-repo-check".into(),
        "--model".into(),
        ask.model().as_str().into(),
        "--config".into(),
        "approval_policy=\"never\"".into(),
        // No server reachable, as `--strict-mcp-config` with no `--mcp-config` is on the agent CLI.
        "--config".into(),
        "mcp_servers={}".into(),
    ]);
    if let Some(effort) = ask.model().effort() {
        args.push("--config".into());
        args.push(format!("model_reasoning_effort=\"{}\"", reasoning(effort)));
    }
    for config in proxy.map(CodexProxy::config).unwrap_or_default() {
        args.push("--config".into());
        args.push(config);
    }
    if let Some(reading) = ask.reads() {
        args.push("-C".into());
        args.push(reading.directory().into());
    }
    args.push("-".into());
    args
}

/// Codex's word for an effort. It has no `max`, so the top two are its highest.
fn reasoning(effort: Effort) -> &'static str {
    match effort {
        Effort::Low => "low",
        Effort::Medium => "medium",
        Effort::High => "high",
        Effort::XHigh | Effort::Max => "xhigh",
    }
}

/// A `--json` event, in what a one-shot call reads of it.
#[derive(Deserialize)]
#[serde(tag = "type")]
enum Line {
    #[serde(rename = "thread.started")]
    ThreadStarted {},
    #[serde(rename = "turn.started")]
    TurnStarted {},
    #[serde(rename = "turn.completed")]
    TurnCompleted {},
    #[serde(rename = "turn.failed")]
    TurnFailed {
        #[serde(default)]
        error: Option<Failure>,
    },
    #[serde(rename = "error")]
    Error {
        #[serde(default)]
        message: String,
    },
    #[serde(rename = "item.started")]
    ItemStarted { item: Item },
    #[serde(rename = "item.completed")]
    ItemCompleted { item: Item },
    #[serde(other)]
    Other,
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
    Said {
        #[serde(default)]
        text: String,
    },
    #[serde(rename = "command_execution")]
    Ran {
        #[serde(default)]
        command: String,
    },
    #[serde(other)]
    Other,
}

/// One line of a watched call. Total, as [`ModelClient::heard`] must be: a line that does not
/// decode is [`Heard::Nothing`].
pub fn heard(line: &str) -> Heard {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return Heard::Nothing;
    }
    let Ok(read) = ipc::decode::<Line>("a Codex call's line", trimmed.as_bytes()) else {
        return Heard::Nothing;
    };
    let ended = |failure: Option<String>| Heard::Moved(CallProgress::Ended { cost_usd: None, api_ms: None, failure });
    match read {
        Line::ThreadStarted {} => Heard::Moved(CallProgress::Started),
        Line::TurnStarted {} => Heard::Moved(CallProgress::Requesting),
        // Codex reports tokens and no price, so the cost is unsaid rather than zero.
        Line::TurnCompleted {} => ended(None),
        Line::TurnFailed { error } => ended(Some(error.map(|error| error.message).unwrap_or_default())),
        Line::Error { message } => ended(Some(message)),
        // Every message is taken and the runner keeps the last: Codex says what it is about to do
        // before it reads, and the answer comes after.
        Line::ItemCompleted { item: Item::Said { text } } if !text.trim().is_empty() => Heard::Answer(text),
        Line::ItemStarted { item: Item::Ran { command } } => {
            Heard::Moved(CallProgress::Reading { tool: "command".into(), target: command })
        }
        _ => Heard::Nothing,
    }
}
