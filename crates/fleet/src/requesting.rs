//! Requests: an HTTP request the owner or a Job's agent sends, every `{{name}}` in it filled from
//! an environment's variables, and the files its collections and environments are kept in.
//! `docs/practices/protocol.md`, *Requests*.
//!
//! [`sent`] is the whole of a send over the two ports, a function of values, so the claim that a
//! secret goes out and is read nowhere is proved without a socket or a Keychain
//! (`crates/acceptance/tests/requests.rs`). Fleet runs it on a blocking thread and writes what it
//! answers into the Job's thread (`serving`).
//!
//! **A secret's value is taken out of everything that leaves here**, put back as `{{name}}`: the
//! answer's address, headers and body, the file an agent's body is saved to, the error, the row
//! and the words a Job is told. A server
//! that echoes what it was sent would otherwise hand it to the agent. A value shorter than six
//! characters is left, since replacing every `dark` in a body would wreck the body and hide
//! nothing worth hiding. An encoded echo (percent, base64) is not caught.

internal! {
pub(crate) mod batching;
mod copying;
mod files;
mod filling;
mod kept;
mod reading;
mod running;
mod saving;
mod serving;
mod signing;
}

use std::path::Path;
use std::time::Duration;

use adapter_traits::{Incoming, Outgoing, RequestSecrets, RequestSender};
use ipc::{Instant, RequestBodySaved, RequestBy, RequestHeader, RequestSent, SendRequest, SessionRow};

pub use copying::{copied, NotCopied};
pub use files::{
    check, check_collection, check_environment, environment_written, parse, written, SecretChange,
};
pub use fleet_feature_library::uat_rounds::round_environment;
pub use filling::{commands_of, hidden, site_hosts, Filling, RoundWrite, RoundWrites};
pub use filling::Values;
pub use kept::{read_file, IN_REPOSITORY};
pub use signing::{epoch_seconds, SignedAccount};

/// `settings.request-timeout`: how long a request may take, connecting included.
pub const TIMEOUT: Duration = Duration::from_secs(30);
/// `settings.request-answer-cap`: the most of an answer's body the owner is answered.
pub const ANSWER_CAP: usize = 256 * 1024;
/// `settings.request-answer-cap`, through the agent's door: under the door's own 64 KiB, so the
/// JSON around the body is never cut.
pub const AGENT_ANSWER_CAP: usize = 32 * 1024;
/// `settings.request-row-cap`: the most of an answer's body a thread's row and a Job's words keep.
pub const ROW_CAP: usize = 16 * 1024;
/// The most a request's own body may be. Its row keeps it whole, so it is bounded where it is sent.
pub const REQUEST_BODY_CAP: usize = 64 * 1024;
/// `settings.request-file-cap`: the most of an answer's body an agent's send saves to a file.
pub const FILE_CAP: usize = 16 * 1024 * 1024;

/// The methods a request may use.
pub const METHODS: &[&str] = &["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"];

/// What sends a request, what holds the secrets, and the shell a UAT environment's commands run in. **A seam so a
/// test plants all three**: the shipped ones open sockets, ask the Keychain and start processes.
#[derive(Clone)]
pub struct Requesting {
    pub sender: std::sync::Arc<dyn RequestSender + Send + Sync>,
    pub secrets: std::sync::Arc<dyn RequestSecrets + Send + Sync>,
    pub shell: std::sync::Arc<dyn adapter_traits::EnvironmentShell + Send + Sync>,
}

/// How much of what is sent and answered is kept, in bytes.
#[derive(Clone, Copy, Debug)]
pub struct Bounds {
    pub answer: usize,
    pub agent_answer: usize,
    pub row: usize,
    pub request_body: usize,
    pub file: usize,
}

impl Bounds {
    pub fn shipped() -> Bounds {
        Bounds {
            answer: ANSWER_CAP,
            agent_answer: AGENT_ANSWER_CAP,
            row: ROW_CAP,
            request_body: REQUEST_BODY_CAP,
            file: FILE_CAP,
        }
    }
}

/// Why a request was not sent. **Neither carries a secret's value.**
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unsent {
    /// The request itself: a method, an address, a saved request, an environment, a header, a
    /// body. A 422.
    Refused(String),
    /// The Keychain would not read a secret, or a command secret's command failed. A 500.
    Unkept(String),
    /// The send names a command secret of `environment`, whose commands the person has not allowed
    /// as they stand. Nothing was run and nothing sent. `commands` are all of them, as he is shown them.
    Unallowed { environment: String, commands: Vec<String> },
    /// A UAT session's write to its round's environment that the person has not allowed for this session. Nothing was
    /// sent. A 409.
    WriteUnallowed { round: String, environment: String, write: RoundWrite },
}

/// A request sent, and what is kept of it. **Holds no secret's value**.
#[derive(Clone, Debug)]
pub struct Sent {
    pub by: RequestBy,
    pub answer: RequestSent,
    /// The write it was, where a UAT session sent its round's environment one: what the round logs as a change.
    pub write: Option<(String, RoundWrite)>,
    method: String,
    environment: Option<String>,
    headers: Vec<RequestHeader>,
    body: Option<String>,
    response: String,
    response_cut: bool,
    /// An agent's whole body, secrets hidden, until [`Sent::save_body`] writes it.
    whole: Option<Whole>,
    /// The saved request this was, by its collection's id and its own. Absent for a request's own,
    /// which keeps no run.
    saved: Option<(String, String)>,
    /// What a run keeps of the answer's body: secrets hidden, and cut at [`ANSWER_CAP`] whoever sent
    /// it, which `answer.body` is not, since it follows `pick`, `body_inline` and the agent's cap.
    kept_body: String,
    kept_cut: bool,
    /// What the answer weighed as it came.
    kept_bytes: u64,
}

#[derive(Clone, Debug)]
struct Whole {
    text: String,
    /// Whether the body ran past `cap`, so `text` is its start.
    cut: bool,
    cap: usize,
    json: bool,
}

impl Sent {
    /// Write an agent's whole body to `requests/<name>.json` under `folder`, `.txt` where the
    /// answer names no json, and answer where. **A failed write fails nothing**: `saved` stays
    /// absent and `note` says why.
    pub fn save_body(&mut self, folder: &Path, name: &str) {
        let Some(whole) = self.whole.take() else { return };
        let into = folder.join("requests");
        let path = into.join(format!("{name}.{}", if whole.json { "json" } else { "txt" }));
        match std::fs::create_dir_all(&into).and_then(|()| std::fs::write(&path, &whole.text)) {
            Ok(()) => {
                let bytes = whole.text.len() as u64;
                self.answer.saved =
                    Some(RequestBodySaved { path: path.to_string_lossy().into_owned(), bytes, truncated: whole.cut });
                if whole.cut {
                    self.noted(&format!("The body ran past {} bytes, and the file holds its first {bytes}.", whole.cap));
                }
            }
            Err(why) => self.noted(&format!("The body was not saved: {why}.")),
        }
    }

    fn noted(&mut self, more: &str) {
        self.answer.note = Some(match self.answer.note.take() {
            Some(note) => format!("{note} {more}"),
            None => more.to_string(),
        });
    }

    /// The thread's row, under `id` at `at`.
    pub fn row(&self, id: String, at: Instant) -> SessionRow {
        SessionRow::Requested {
            id,
            at,
            by: self.by,
            method: self.method.clone(),
            url: self.answer.url.clone(),
            environment: self.environment.clone(),
            headers: self.headers.clone(),
            body: self.body.clone(),
            status: self.answer.status,
            ms: self.answer.ms,
            error: self.answer.error.clone(),
            response: self.response.clone(),
            truncated: self.response_cut,
        }
    }

    /// The run of a saved request this send came to, to keep. `None` for a request's own. **Holds no
    /// secret's value**, as the row does not. `job` is the Job the ledger names and its title.
    pub fn run(&self, repository: &str, job: Option<(String, Option<String>)>, at: &str) -> Option<store::NewRun> {
        let (collection_id, request_id) = self.saved.clone()?;
        let pairs = |headers: &[RequestHeader]| headers.iter().map(|one| (one.name.clone(), one.value.clone())).collect();
        let (session_id, session_title) = match job {
            Some((id, title)) => (Some(id), title),
            None => (None, None),
        };
        Some(store::NewRun {
            repository: repository.to_string(),
            collection_id,
            request_id,
            sent_at: at.to_string(),
            sent_by: match self.by {
                RequestBy::Owner => "owner",
                RequestBy::Agent => "agent",
            }
            .to_string(),
            session_id,
            session_title,
            environment: self.environment.clone(),
            method: self.method.clone(),
            url: self.answer.url.clone(),
            request_headers: pairs(&self.headers),
            request_body: self.body.clone(),
            status: self.answer.status,
            ms: self.answer.ms,
            response_headers: pairs(&self.answer.headers),
            response_body: self.kept_body.clone(),
            response_bytes: self.kept_bytes,
            response_cut: self.kept_cut,
            error: self.answer.error.clone(),
        })
    }

    /// What the Job's agent is told of an owner's send, in the shape a run's end is told.
    pub fn told(&self) -> String {
        let mut text = format!("Owner sent `{} {}` from Requests.", self.method, self.answer.url);
        match (self.answer.status, &self.answer.error) {
            (Some(status), _) => {
                text.push_str(&format!(" {status} in {} ms.", self.answer.ms));
                if self.response.is_empty() {
                    text.push_str(" No body.");
                } else {
                    text.push_str(match self.response_cut {
                        true => " Body, cut:\n",
                        false => " Body:\n",
                    });
                    text.push_str(&crate::session_running::fenced(&self.response));
                }
            }
            (None, error) => text.push_str(&format!(
                " Nothing answered after {} ms: {}",
                self.answer.ms,
                error.as_deref().unwrap_or("no reason was given.")
            )),
        }
        if let Some(note) = &self.answer.note {
            text.push('\n');
            text.push_str(note);
        }
        text
    }
}

/// The host an `http` or `https` address names, in lower case, with no port.
pub fn host_of(url: &str) -> Result<String, String> {
    let lower = url.to_ascii_lowercase();
    let rest = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
        .ok_or_else(|| format!("{url} is not an http or https address"))?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let authority = authority.rsplit_once('@').map_or(authority, |(_, after)| after);
    let host = match authority.strip_prefix('[') {
        Some(bracketed) => bracketed.split(']').next().unwrap_or_default(),
        None => authority.split(':').next().unwrap_or_default(),
    };
    match host.is_empty() {
        true => Err(format!("{url} names no host")),
        false => Ok(host.to_string()),
    }
}

/// `text` cut to at most `most` bytes on a character's edge, and whether it was.
pub fn cut(text: &str, most: usize) -> (String, bool) {
    if text.len() <= most {
        return (text.to_string(), false);
    }
    let mut at = most;
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    (text[..at].to_string(), true)
}

/// Whether `name` is a header name a request line may carry.
pub fn header_named(name: &str) -> bool {
    let token = |c: char| c.is_ascii_alphanumeric() || "!#$%&'*+-.^_`|~".contains(c);
    !name.is_empty() && name.chars().all(token)
}

fn header_fits(name: &str, value: &str) -> Result<(), String> {
    if !header_named(name) {
        return Err(format!("{name:?} is not a header name"));
    }
    if value.contains(['\r', '\n']) {
        return Err(format!("the {name} header's value is more than one line"));
    }
    Ok(())
}

pub fn is_named(name: &str, wanted: &str) -> bool {
    name.trim().eq_ignore_ascii_case(wanted.trim())
}

/// Send `send` through `sender`, every `{{name}}` filled from `filling` and `secrets`. **A request
/// nothing answered is sent**: its answer carries the error.
pub fn sent(
    sender: &dyn RequestSender,
    secrets: &dyn RequestSecrets,
    by: RequestBy,
    send: &SendRequest,
    filling: &Filling,
    bounds: &Bounds,
) -> Result<Sent, Unsent> {
    let asked = filling.asked(send).map_err(Unsent::Refused)?;
    let method = asked.method.trim().to_ascii_uppercase();
    if !METHODS.contains(&method.as_str()) {
        return Err(Unsent::Refused(format!("{:?} is not one of {}", asked.method, METHODS.join(", "))));
    }
    let environment = send.environment.as_deref().map(str::trim).filter(|name| !name.is_empty());
    // Asked before anything runs or is filled, so a write he has not allowed reads no secret.
    let write = match filling.round_write(environment, &method, &asked) {
        Some((write, false)) => {
            let round = filling.round_writes.as_ref().map(|one| one.round.clone()).unwrap_or_default();
            return Err(Unsent::WriteUnallowed { round, environment: environment.unwrap_or_default().to_string(), write });
        }
        Some((write, true)) => filling.round_writes.as_ref().map(|one| (one.round.clone(), write)),
        None => None,
    };
    let values = filling.values(environment, &asked.texts(), secrets)?;
    let refused = |why: String| Unsent::Refused(values.hidden(&why));
    let url = values.filled(asked.url.trim());
    host_of(&url).map_err(refused)?;
    let headers: Vec<(String, String)> =
        asked.headers.iter().map(|one| (one.name.trim().to_string(), values.filled(&one.value))).collect();
    for (name, value) in &headers {
        header_fits(name, value).map_err(refused)?;
    }
    let body = asked.body.as_deref().map(|body| values.filled(body));
    if body.as_ref().is_some_and(|body| body.len() > bounds.request_body) {
        return Err(Unsent::Refused(format!("a request's body is at most {} bytes", bounds.request_body)));
    }
    let unfilled = values.unfilled(&asked.texts());
    let most = match by {
        RequestBy::Owner => bounds.answer,
        RequestBy::Agent => bounds.agent_answer,
    };
    let row_headers = headers
        .iter()
        .map(|(name, value)| RequestHeader { name: name.clone(), value: values.hidden(value) })
        .collect();
    let row_body = body.as_deref().map(|body| values.hidden(body));
    let outgoing = Outgoing { method: method.clone(), url: url.clone(), headers, body };
    let started = std::time::Instant::now();
    // An agent's is read to the file's cap, since the file keeps what the answer cannot. Past the
    // bound by the longest value, so a value straddling the cut is still whole to hide.
    let read = match by {
        RequestBy::Owner => bounds.answer,
        RequestBy::Agent => bounds.file,
    };
    let came = sender.send(outgoing, read.max(most) + values.longest());
    let ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    let note = (!unfilled.is_empty())
        .then(|| unfilled.iter().map(|name| format!("{{{{{name}}}}} was not filled.")).collect::<Vec<_>>().join(" "));
    let mut answer = RequestSent {
        url: values.hidden(&url),
        status: None,
        ms,
        headers: Vec::new(),
        body: String::new(),
        truncated: false,
        error: None,
        note,
        saved: None,
    };
    let (mut response, mut response_cut, mut whole) = (String::new(), false, None);
    let (mut kept_body, mut kept_cut, mut kept_bytes) = (String::new(), false, 0);
    match came {
        Ok(Incoming { status, headers, body, truncated }) => {
            kept_bytes = body.len() as u64;
            let text = values.hidden(&String::from_utf8_lossy(&body));
            (kept_body, kept_cut) = cut(&text, bounds.answer);
            kept_cut |= truncated;
            (response, response_cut) = cut(&text, bounds.row);
            response_cut |= truncated;
            let (inline, cut_here) = match (&send.pick, send.body_inline) {
                (Some(path), _) => {
                    // The path reads the whole body, so a body that was cut cannot be read.
                    let picked = if truncated || text.len() > read {
                        Err("the body ran past what is read, so `pick` cannot read it: read the saved file".to_string())
                    } else {
                        ipc::pick_json(&text, path)
                    };
                    match picked {
                        Ok(value) => cut(&values.hidden(&value), most),
                        Err(why) => {
                            answer.note = Some(match answer.note.take() {
                                Some(note) => format!("{note} {why}."),
                                None => format!("{why}."),
                            });
                            (String::new(), false)
                        }
                    }
                }
                (None, false) => (String::new(), false),
                (None, true) => cut(&text, most),
            };
            if by == RequestBy::Agent && !text.is_empty() {
                let json = headers.iter().any(|(name, value)| {
                    name.eq_ignore_ascii_case("content-type") && value.to_ascii_lowercase().contains("json")
                });
                let (text, cut_here) = cut(&text, bounds.file);
                whole = Some(Whole { text, cut: truncated || cut_here, cap: bounds.file, json });
            }
            answer.status = Some(status);
            answer.body = inline;
            answer.truncated = !answer.body.is_empty() && (truncated || cut_here);
            answer.headers = headers
                .into_iter()
                .filter(|(name, _)| by == RequestBy::Owner || !name.eq_ignore_ascii_case("set-cookie"))
                .map(|(name, value)| RequestHeader { name, value: values.hidden(&value) })
                .collect();
        }
        Err(failure) => answer.error = Some(values.hidden(&failure.said())),
    }
    Ok(Sent {
        by,
        write,
        method,
        environment: environment.map(str::to_string),
        headers: row_headers,
        body: row_body,
        answer,
        response,
        response_cut,
        whole,
        saved: asked.saved,
        kept_body,
        kept_cut,
        kept_bytes,
    })
}
