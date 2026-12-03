//! A hosted session's thread: rows kept and published one at a time, the line
//! Fleet adds for what a message names, and what a message carried.

use api::Refusal;
use api::Sessions;
use ipc::{
    AttachmentReport, Instant, SessionFact, SessionId, SessionReport, SessionRow,
    SessionRowChanged, SessionTag, TagKind,
};
use serde::Serialize;

use crate::daemon::Fleet;

/// A row that would not encode or a thread that would not read.
pub(super) const SESSION_THREAD_UNREADABLE: &str = "fleet.session_thread_unreadable";

impl Fleet {
    pub fn instant(&self) -> Instant {
        Instant::from(&self.now())
    }

    pub fn row_id(&self, session: &str) -> String {
        self.hosts()
            .next_row(session, &self.now().as_str().replace([':', '-', '.'], ""))
    }

    /// Keep a row and publish it. **Best effort**: a thread that will not write
    /// costs the row its place in the record and not the person the turn.
    pub async fn row_put(&self, session: &str, row: SessionRow) {
        let mut row = row;
        self.peers_named(std::slice::from_mut(&mut row)).await;
        if let Ok(body) = ipc::encode(&row) {
            let _ = self
                .store()
                .lock()
                .await
                .keep_session_row(session, row.id(), &body);
        }
        self.publish(ipc::Event::SessionRow(SessionRowChanged {
            session_id: SessionId::carried(session),
            row,
        }));
    }

    /// Fleet's own note in a session's thread, in Fleet's voice. **Never a `Tool` row**: Bridge
    /// names a tool row by its first word, and a note drawn that way read as a call named "the".
    pub async fn fleet_note(&self, session: &str, text: String) {
        self.fleet_note_as(session, text, None).await;
    }

    /// [`Self::fleet_note`] carrying the notice it is, as one Fleet sends does, though it starts no turn.
    pub async fn fleet_note_as(&self, session: &str, text: String, notice: Option<ipc::Notice>) {
        self.row_put(
            session,
            SessionRow::Message {
                id: self.row_id(session),
                at: self.instant(),
                from: ipc::SessionVoice::Session {
                    id: super::serving::FLEET_NAME.to_lowercase(),
                    title: super::serving::FLEET_NAME.to_string(),
                    mac: None,
                },
                text,
                files: Vec::new(),
                tags: Vec::new(),
                notice: notice.map(|notice| notice.word().to_string()),
                queued: false,
                edited_at: None,
                aside: None,
                sketches: Vec::new(),
                talk: None,
            },
        )
        .await;
    }

    /// A document the session wrote (`file`) or a picture it looked at
    /// (`image`) goes on its ledger as an artifact. The terminal mod tells the
    /// same fact from its own side; see `session.md`.
    pub async fn artifact_made(&self, session: &str, path: String, form: &str) {
        let title = path.rsplit('/').next().unwrap_or(&path).to_string();
        let _ = self
            .report_session(SessionReport {
                harness: String::from(adapters::HOSTED_HARNESS),
                session_id: SessionId::carried(session),
                fact: SessionFact::Attached {
                    attachment: AttachmentReport {
                        kind: String::from("artifact"),
                        target: path,
                        detail: [("form".into(), form.into()), ("title".into(), title)].into(),
                    },
                },
            })
            .await;
    }

    /// The thread, oldest first. **A row that will not read is left out**, as `waiting_from` leaves
    /// it: a Fleet a build behind the one that wrote the thread meets a kind it does not know, and
    /// failing the whole thread on it left a question he answered standing.
    pub async fn rows_of(&self, session: &str) -> Result<Vec<SessionRow>, Refusal> {
        let kept = self
            .store()
            .lock()
            .await
            .session_rows(session)
            .map_err(|why| self.ledger_fault(why))?;
        Ok(kept
            .iter()
            .filter_map(|body| ipc::decode::<SessionRow>("a job row", body.as_bytes()).ok())
            .collect())
    }
}

/// The line Fleet adds ahead of a message that names something, and one line for each of Armada's
/// tools, each request, feature, design entry and artifact it tags. **Written for the agent**, and never shown on
/// the thread, which keeps the person's words. Beside each tag is what Fleet looked up for it: a Job's address, or
/// an artifact's Job's title.
pub fn mention_line(tags: &[(SessionTag, Option<String>)]) -> Option<String> {
    let named: Vec<String> = tags
        .iter()
        .filter(|(tag, _)| !said_on_its_own_line(tag.kind))
        .map(|(tag, address)| match tag.kind {
            TagKind::Session => match address {
                Some(address) => format!(
                    "job \"{}\" (address {address}; write to it with SendMessage)",
                    tag.title
                ),
                None => format!(
                    "job \"{}\" (id {}; find its address with ListAgents)",
                    tag.title, tag.id
                ),
            },
            TagKind::PullRequest => format!(
                "pull request #{} \"{}\"{}",
                tag.id,
                bare_title(tag),
                address_suffix(tag)
            ),
            // `#7` for the forge's number, `ABC-12` for a tracker's key, as each is written.
            TagKind::Issue => format!(
                "issue {} \"{}\"{}",
                ipc::IssueReference::read(&tag.id).map_or_else(|| format!("#{}", tag.id), |issue| issue.to_string()),
                bare_title(tag),
                address_suffix(tag)
            ),
            TagKind::Report => format!("reported bug \"{}\"", tag.title),
            TagKind::Branch => format!("branch {}", tag.id),
            TagKind::Terminal => format!(
                "terminal {} \"{}\" (pass {} as `terminal` to type_in_terminal or read_terminal)",
                tag.id, tag.title, tag.id
            ),
            TagKind::Tool | TagKind::Request | TagKind::Feature | TagKind::Design | TagKind::Artifact => {
                unreachable!("tools, requests, features, design entries and artifacts are said on lines of their own")
            }
        })
        .collect();
    let mut lines: Vec<String> = Vec::new();
    if !named.is_empty() {
        lines.push(format!("The person named: {}.", named.join("; ")));
    }
    lines.extend(
        tags.iter()
            .filter(|(tag, _)| tag.kind == TagKind::Tool)
            // The tool's `line` in `ask_tools.toml` says how the agent answers. An id the file does not hold adds
            // nothing: the person's words still say what they meant.
            .filter_map(|(tag, _)| ipc::ask_tools::ask_tool(&tag.id).map(|tool| format!("The person asked for {}: {}.", tag.title, tool.line))),
    );
    lines.extend(tags.iter().filter(|(tag, _)| tag.kind == TagKind::Request).filter_map(|(tag, _)| request_line(tag)));
    lines.extend(tags.iter().filter(|(tag, _)| tag.kind == TagKind::Feature).filter_map(|(tag, _)| feature_line(tag)));
    lines.extend(tags.iter().filter(|(tag, _)| tag.kind == TagKind::Design).filter_map(|(tag, _)| design_line(tag)));
    lines.extend(tags.iter().filter(|(tag, _)| tag.kind == TagKind::Artifact).filter_map(|(tag, job)| artifact_line(tag, job.as_deref())));
    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// The kinds told on a line of their own, which the `The person named:` list leaves out.
fn said_on_its_own_line(kind: TagKind) -> bool {
    matches!(kind, TagKind::Tool | TagKind::Request | TagKind::Feature | TagKind::Design | TagKind::Artifact)
}

/// What the agent is told of a design catalogue tag: the entry, a component's file, and how to read it with
/// `get_design_catalogue`. An `id` that is not `component/<name>` or `pattern/<name>` says nothing.
fn design_line(tag: &SessionTag) -> Option<String> {
    let (kind, name) = tag.id.split_once('/')?;
    if name.is_empty() {
        return None;
    }
    match kind {
        "component" => {
            let file = tag.url.as_deref().filter(|file| !file.is_empty()).map(|file| format!(" (file `{file}`)")).unwrap_or_default();
            Some(format!(
                "The person tagged the design component \"{}\"{file}: read it with `get_design_catalogue` (area `components`, match `{name}`).",
                tag.title
            ))
        }
        "pattern" => Some(format!(
            "The person tagged the design pattern \"{}\", which has no file of its own: read it with `get_design_catalogue` (area `patterns`, match `{name}`).",
            tag.title
        )),
        _ => None,
    }
}

/// What the agent is told of an artifact tag: its kind, read off its id, its title, its Job, and how to read it with
/// `get_artifact`. `job_title` is the Job's title where Fleet knows it. An `id` that is not `<job>/<artifact>` says
/// nothing.
fn artifact_line(tag: &SessionTag, job_title: Option<&str>) -> Option<String> {
    let (job, artifact) = tag.id.split_once('/')?;
    if job.is_empty() || artifact.is_empty() {
        return None;
    }
    let kind = match artifact {
        sketch if sketch.starts_with("sketch:") => "sketch",
        draft if draft.starts_with("draft:") => "draft",
        _ => "page",
    };
    let of = match job_title {
        Some(title) => format!("the Job \"{title}\""),
        None => format!("the Job {job}"),
    };
    Some(format!(
        "The person tagged the {kind} \"{}\" of {of}: read it with `get_artifact` (job `{job}`, artifact `{artifact}`).",
        tag.title
    ))
}

/// What the agent is told of a request tag: a saved one by its collection and request, as `send_request`'s
/// `saved` takes them, or a new one to build. An `id` that is neither says nothing.
fn request_line(tag: &SessionTag) -> Option<String> {
    if tag.id == "new" {
        return Some("The person asked for a new request: build it, send it with `send_request`, and save it with `save_request_to_collection`.".to_string());
    }
    let (collection, request) = tag.id.split_once('/')?;
    if collection.is_empty() || request.is_empty() {
        return None;
    }
    Some(format!(
        "The person tagged the saved request \"{}\": load it with `get_requests` (collection `{collection}`, request `{request}`) and send it with `send_request` by that id.",
        tag.title
    ))
}

/// What the agent is told of a feature tag: its project and slug, as `get_feature_brief` takes them. An `id`
/// that is not `<project>/<slug>` says nothing.
fn feature_line(tag: &SessionTag) -> Option<String> {
    let (project, slug) = tag.id.split_once('/')?;
    if project.is_empty() || slug.is_empty() {
        return None;
    }
    Some(format!(
        "The person tagged the feature \"{}\": read its page with `get_feature_brief` (project `{project}`, feature `{slug}`).",
        tag.title
    ))
}

/// The title without the `#<id> ` Bridge puts in front of an issue's or a pull request's, so the
/// line does not say `#219 "#219 ..."`.
fn bare_title(tag: &SessionTag) -> &str {
    tag.title
        .strip_prefix('#')
        .and_then(|rest| rest.strip_prefix(tag.id.as_str()))
        .and_then(|rest| rest.strip_prefix(' '))
        .unwrap_or(&tag.title)
}

fn address_suffix(tag: &SessionTag) -> String {
    tag.url
        .as_ref()
        .map(|url| format!(" ({url})"))
        .unwrap_or_default()
}

/// A file name as one path component: anything that is not a letter, a digit,
/// `.`, `-` or `_` is written as `_`, so no name can leave its directory.
pub fn safe_name(name: &str) -> String {
    let kept: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let kept = kept.trim_start_matches('.').to_string();
    if kept.is_empty() {
        String::from("file")
    } else {
        kept
    }
}

/// One line of the agent CLI's input: a person's turn.
#[derive(Serialize)]
pub struct UserLine {
    #[serde(rename = "type")]
    kind: &'static str,
    message: UserMessage,
}

#[derive(Serialize)]
struct UserMessage {
    role: &'static str,
    content: Vec<Block>,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Block {
    Text { text: String },
    Image { source: Source },
}

#[derive(Serialize)]
struct Source {
    #[serde(rename = "type")]
    kind: &'static str,
    media_type: String,
    data: String,
}

impl UserLine {
    /// `text` and each picture as `(media type, base64)`.
    pub fn of(text: String, pictures: Vec<(String, String)>) -> UserLine {
        let mut content = vec![Block::Text { text }];
        content.extend(pictures.into_iter().map(|(media_type, data)| Block::Image {
            source: Source {
                kind: "base64",
                media_type,
                data,
            },
        }));
        UserLine {
            kind: "user",
            message: UserMessage {
                role: "user",
                content,
            },
        }
    }
}

/// A uuid, as the agent CLI insists a session id be. **Random, version 4.**
pub fn new_id() -> String {
    let mut bytes: [u8; 16] = rand::random();
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}
