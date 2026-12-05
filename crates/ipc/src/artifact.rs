//! A Job's sketches, drafts and pages as one record: `get_job_artifacts`.
//! `crates/ipc/operations/get_job_artifacts.toml` is the contract, `docs/concepts/artifact.md` the rules.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{Instant, SessionId};

/// One artifact a Job made, across every revision of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobArtifact {
    /// Stable across revisions, the ledger target it is kept under: `sketch:<title>`, the page's path, or
    /// `draft:<title>`.
    pub id: String,
    /// The newest revision's title.
    pub title: String,
    /// The first part's kind read as the old forms: a drawing or takes `sketch`, words `draft`, buttons or a page
    /// `page`. Kept for a client that reads no parts.
    pub form: ArtifactForm,
    /// Oldest first. Never empty.
    pub revisions: Vec<ArtifactRevision>,
    /// Where the newest revision stands.
    pub state: ArtifactState,
    /// His note on a send back, his words with an approval, or his reason with a draft's dismissal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<String>,
    /// The Needs you item that answers it now: `sketch:<title>` (one item for the artifact, whatever it holds),
    /// `document:<path>`, `draft:<row id>`, or `plan:<version>` for a sketch the pending plan names. Absent where
    /// nothing waits on his answer, as for a page that asks nothing, which raises no item.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<String>,
    /// The plan version it goes with: the pending one that names it, so the plan's Approve settles it, or
    /// the one whose Approve did. Absent for a sketch no plan carries, and for every other form.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub in_plan: Option<u32>,
    /// Who folded it away, and when. Only `restore_artifact` lifts it; a new revision does not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub archived: Option<ArtifactArchived>,
    /// What the newest revision is for, and what it links to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub for_line: Option<ArtifactFor>,
    /// Every press of a page's action or a buttons part's, oldest first. Empty where nothing was pressed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub presses: Vec<PagePress>,
    /// The newest cast of each vote a page declares or a takes part holds, in the order first cast. Empty where
    /// nothing was voted on.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub votes: Vec<VoteCast>,
    /// The newest revision he opened. Absent where he opened none. Only moves forward.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seen: Option<u32>,
    /// What it holds, in the order the Job added it: a drawing, words, takes, buttons, a page. Each asks on its
    /// own and settles on its own, and the artifact settles once every part that asks is answered. Empty for a
    /// page that holds none of the Job's parts and a draft Fleet raised for a workflow change.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<crate::ArtifactPart>,
}

/// `mark_artifact_seen`: he opened revision `revision` of an artifact. `crates/ipc/operations/mark_artifact_seen.toml`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarkArtifactSeen {
    pub session_id: SessionId,
    /// The artifact's id, as `JobArtifact::id`.
    pub artifact: String,
    /// A kept revision. An older one than `seen` leaves `seen` as it is.
    pub revision: u32,
}

/// The answer to `mark_artifact_seen`: the newest revision he has opened, after the mark.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtifactSeen {
    pub seen: u32,
}

/// `press_page_action`: his press of an action a page declares with `<armada-action>`.
/// `crates/ipc/operations/press_page_action.toml`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PressPageAction {
    pub session_id: SessionId,
    /// The page's artifact id: its path.
    pub artifact: String,
    /// The kept revision whose action he pressed. The action is read off it, never off the page as it is now.
    pub revision: u32,
    /// The action's `id` attribute.
    pub action: String,
    /// What he typed with the press.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<String>,
}

/// One press of a page's action, as Fleet kept it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PagePress {
    pub revision: u32,
    /// The action's `id`.
    pub action: String,
    /// The row or part it sits on, its `item` attribute. Absent where the page gave none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<String>,
    pub act: PageAct,
    pub at: Instant,
    pub did: PressDid,
}

/// The acts a page may run. **Fleet keeps this list and refuses anything off it**: anything that lands,
/// merges, deletes or stops goes to the Job as a `message`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PageAct {
    Message,
    Start,
    Answer,
    /// Close the issues a page's button lists, in its repository's tracker. Only his press closes them.
    Close,
}

impl PageAct {
    /// The act a page's `act` attribute names, where it is one on the list.
    pub fn named(word: &str) -> Option<PageAct> {
        match word.trim().to_ascii_lowercase().as_str() {
            "message" => Some(PageAct::Message),
            "start" => Some(PageAct::Start),
            "answer" => Some(PageAct::Answer),
            "close" => Some(PageAct::Close),
            _ => None,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            PageAct::Message => "message",
            PageAct::Start => "start",
            PageAct::Answer => "answer",
            PageAct::Close => "close",
        }
    }
}

/// What a press did.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PressDid {
    /// The Job was sent his press as his message.
    Sent,
    /// A Job started, at once, with the action's brief.
    Started { job: SessionId },
    /// The Job's ask, by its waiting id, was answered with the action's option.
    Answered { item: String },
    /// The issues the button listed that the tracker closed, in its order. One it refused is told to the Job.
    Closed { issues: Vec<String> },
}

/// `cast_page_vote`: his vote on an `<armada-vote>` a page declares. `crates/ipc/operations/cast_page_vote.toml`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CastPageVote {
    pub session_id: SessionId,
    /// The page's artifact id: its path.
    pub artifact: String,
    /// The kept revision whose vote he cast. The vote is read off it, never off the page as it is now.
    pub revision: u32,
    /// The vote's `id` attribute.
    pub vote: String,
    pub result: VoteResult,
}

/// The forms a vote takes, its `form` attribute.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoteForm {
    /// One take picked, with a note on any of the rest.
    Pick,
    /// Every take in an order.
    Rank,
    /// A keep or a drop on each named part of each take.
    Score,
}

impl VoteForm {
    /// The form a page's `form` attribute names, where it is one.
    pub fn named(word: &str) -> Option<VoteForm> {
        match word.trim().to_ascii_lowercase().as_str() {
            "pick" => Some(VoteForm::Pick),
            "rank" => Some(VoteForm::Rank),
            "score" => Some(VoteForm::Score),
            _ => None,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            VoteForm::Pick => "pick",
            VoteForm::Rank => "rank",
            VoteForm::Score => "score",
        }
    }
}

/// What he voted, tagged by `form`. `notes` are his words on a take, by the take's id.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "form", rename_all = "snake_case")]
pub enum VoteResult {
    /// The take he picked.
    Pick {
        take: String,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        notes: BTreeMap<String, String>,
    },
    /// Every take once, first place first.
    Rank {
        order: Vec<String>,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        notes: BTreeMap<String, String>,
    },
    /// A keep or a drop on a take's part. A part left out is no vote.
    Score {
        marks: Vec<VoteMark>,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        notes: BTreeMap<String, String>,
    },
}

impl VoteResult {
    pub fn form(&self) -> VoteForm {
        match self {
            VoteResult::Pick { .. } => VoteForm::Pick,
            VoteResult::Rank { .. } => VoteForm::Rank,
            VoteResult::Score { .. } => VoteForm::Score,
        }
    }

    pub fn notes(&self) -> &BTreeMap<String, String> {
        match self {
            VoteResult::Pick { notes, .. } | VoteResult::Rank { notes, .. } | VoteResult::Score { notes, .. } => notes,
        }
    }
}

/// One keep or drop on one named part of one take.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoteMark {
    pub take: String,
    pub part: String,
    pub keep: bool,
}

/// One cast of a page's vote, as Fleet kept it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoteCast {
    pub revision: u32,
    /// The vote's `id`.
    pub vote: String,
    pub form: VoteForm,
    pub result: VoteResult,
    pub at: Instant,
}

/// The `armada` every message between a sealed page and its host carries. It is always `1`, and a message with
/// another value does not parse: a page and a host that disagree about the messages are not talking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageMessages;

impl Serialize for PageMessages {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u8(1)
    }
}

impl<'de> Deserialize<'de> for PageMessages {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match u8::deserialize(deserializer)? {
            1 => Ok(PageMessages),
            other => Err(serde::de::Error::custom(format!("`armada` is {other}, and the only one read is 1"))),
        }
    }
}

/// One message between a sealed page and its host, as it crosses: `armada: 1` beside the message's own `kind` and
/// fields. **Not a route body, so it has no operation file**: the page posts it to its host, and the host's call
/// to Fleet is `press_page_action` or `cast_page_vote`. `docs/practices/protocol/a-pages-sealed-serving.md`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageMessage<T> {
    pub armada: PageMessages,
    #[serde(flatten)]
    pub message: T,
}

impl<T> PageMessage<T> {
    pub fn new(message: T) -> Self {
        PageMessage { armada: PageMessages, message }
    }
}

/// What the kit's script on a sealed page posts to its host, tagged by `kind`. Cross as `PageMessage<PageToHost>`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PageToHost {
    /// His press of an action: `press_page_action`'s body without the `session_id`, which the host adds.
    Press {
        artifact: String,
        revision: u32,
        action: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        words: Option<String>,
    },
    /// His vote: `cast_page_vote`'s body without the `session_id`.
    Vote { artifact: String, revision: u32, vote: String, result: VoteResult },
}

/// What the host sends back to the sealed page for it to draw, tagged by `kind`: Fleet's answer, or its refusal.
/// Cross as `PageMessage<HostToPage>`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum HostToPage {
    Pressed { press: PagePress },
    Voted { cast: VoteCast },
    /// Fleet's refusal of a press (`action`) or a vote (`vote`), with the error's own `code` and `message`.
    Refused {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        action: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        vote: Option<String>,
        code: String,
        message: String,
    },
}

/// An artifact the agent or he archived as stale. `archive_artifact`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtifactArchived {
    pub by: ArtifactBy,
    pub at: Instant,
}

/// `archive_artifact` and `restore_artifact`: one artifact of a Job, by its [`JobArtifact::id`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtifactRef {
    /// The artifact's id: `sketch:<title>`, the page's path, or `draft:<title>`.
    pub artifact: String,
    /// Which Job holds it. **Read only where the connection places no hosted session**, as `WithdrawSketch`'s.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
}

/// `save_artifact_edit`: his Edit of a page's or a draft's words, kept as the next revision, his.
/// `crates/ipc/operations/save_artifact_edit.toml`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveArtifactEdit {
    pub session_id: SessionId,
    /// The artifact's id: the page's path or `draft:<title>`.
    pub artifact: String,
    /// The revision he edited, which must be the newest.
    pub revision: u32,
    /// A page's whole HTML, or a draft's markdown.
    pub text: String,
}

/// `save_job_doc`: the words of his doc in a Job, as he typed them. `crates/ipc/operations/save_job_doc.toml`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveJobDoc {
    pub session_id: SessionId,
    /// Its first line, bare of `#`. Blank while he has typed nothing.
    pub title: String,
    pub markdown: String,
}

/// His doc's artifact id. A Job holds one.
pub const JOB_DOC: &str = "doc";

/// On a sketch or page's attachment: `agent` where the Job took it back with `withdraw_sketch` or
/// `withdraw_document`, so it reads `withdrawn` and his Dismiss reads `dismissed`.
pub const ARTIFACT_WITHDRAWN_BY: &str = "withdrawn_by";

/// One revision of an artifact.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtifactRevision {
    /// 1 and on, in the order they were kept.
    pub number: u32,
    /// When it was kept.
    pub at: Instant,
    pub by: ArtifactBy,
    pub form: ArtifactForm,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtifactForm {
    Sketch,
    Draft,
    /// A document: an HTML page under `.armada/documents/`.
    Page,
    /// His doc: Markdown he types in the Job, which the Job reads when he shares it. Its one part is its words.
    Doc,
}

/// Who wrote a revision.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtifactBy {
    Agent,
    Owner,
}

/// Where an artifact's newest revision stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtifactState {
    /// For reading: nothing was put to him.
    Reading,
    /// Put to him and not answered.
    Asking,
    Approved,
    SentBack,
    /// Taken back by the Job, replaced by a draft of the same title, or a page whose file is gone.
    Withdrawn,
    /// He passed on it with no verdict.
    Dismissed,
}

/// What an artifact is for: one sentence from the agent, and at most [`MOST_FOR_LINKS`] links to the plan, a pull
/// request or an issue. On a revision as it was kept, so a record reads the same later. `docs/concepts/artifact.md`,
/// *The For line*.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtifactFor {
    /// What it is for and what his answer changes. At most [`MOST_FOR_CHARS`] characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// The Job's plan, then its pull requests, then issues. At most [`MOST_FOR_LINKS`].
    #[serde(default)]
    pub links: Vec<ArtifactLink>,
}

/// One link on a For line.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtifactLink {
    pub kind: ArtifactLinkKind,
    pub label: String,
    /// `plan`, `#<n>`, or an `http(s)` address. A revision kept before 3 Dec 2026 may hold a plan group's or task's id.
    pub target: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtifactLinkKind {
    /// The Job's plan. Fleet's. Before 3 Dec 2026, the plan group of the task it had in progress.
    PlanStep,
    /// The plan task the Job had in progress, on a revision kept before 3 Dec 2026. Fleet adds none now.
    Task,
    /// An open pull request the Job holds. Fleet's.
    PullRequest,
    /// A pull request or an issue the agent gave by its address.
    Link,
}

/// A link as the agent gives it to `show_sketch` or `propose_draft`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForLink {
    pub label: String,
    /// `http://` or `https://`, else the call is refused.
    pub url: String,
}

/// The longest For sentence, in characters.
pub const MOST_FOR_CHARS: usize = 200;
/// The most links the agent gives one artifact, and the most a For line keeps.
pub const MOST_FOR_LINKS: usize = 2;

/// On an artifact's detail: its [`ArtifactFor`] as JSON text. Absent where it has none.
pub const ARTIFACT_FOR: &str = "for";

/// Whether `url` is an address a For link may hold.
fn is_web(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    ["http://", "https://"].iter().any(|scheme| lower.strip_prefix(scheme).is_some_and(|rest| !rest.is_empty()))
}

/// What an agent's address links: a pull request with its number, or an issue. `None` for anything else, which a
/// For line does not keep. Read off the path, as GitHub, GitLab, Bitbucket and Linear write them.
fn served(url: &str) -> Option<Served> {
    let lower = url.trim().to_ascii_lowercase();
    let rest = lower.split_once("://").map_or(lower.as_str(), |(_, rest)| rest);
    let path = rest.split(['?', '#']).next().unwrap_or_default();
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    parts.windows(2).find_map(|pair| match pair[0] {
        "pull" | "pulls" | "merge_requests" | "pull-requests" if pair[1].chars().all(|one| one.is_ascii_digit()) => Some(Served::PullRequest(pair[1].to_string())),
        "issues" | "issue" => Some(Served::Issue),
        _ => None,
    })
}

#[derive(PartialEq)]
enum Served {
    PullRequest(String),
    Issue,
}

fn link_of(link: &ForLink) -> ArtifactLink {
    let url = link.url.trim().to_string();
    let label = link.label.trim();
    ArtifactLink { kind: ArtifactLinkKind::Link, label: if label.is_empty() { url.clone() } else { label.to_string() }, target: url }
}

impl ArtifactFor {
    /// The agent's For line off a tool call, or every reason it is refused in one sentence an agent can act on.
    /// `None` where it gave neither.
    pub fn checked(text: Option<&str>, links: &[ForLink]) -> Result<Option<ArtifactFor>, String> {
        let text = text.map(str::trim).filter(|text| !text.is_empty());
        let mut problems = Vec::new();
        if let Some(count) = text.map(|text| text.chars().count()).filter(|count| *count > MOST_FOR_CHARS) {
            problems.push(format!("`for` is {count} characters and holds at most {MOST_FOR_CHARS}. Say what it is for in one sentence"));
        }
        if links.len() > MOST_FOR_LINKS {
            problems.push(format!("`links` holds {} and takes at most {MOST_FOR_LINKS}", links.len()));
        }
        for (at, link) in links.iter().enumerate() {
            if !is_web(&link.url) {
                problems.push(format!("links[{at}] `{}` is `{}`, and a link must start http:// or https://", link.label.trim(), link.url.trim()));
            }
        }
        if !problems.is_empty() {
            return Err(problems.join("; "));
        }
        // A link to anything but a pull request or an issue is dropped, as a page's is.
        let links: Vec<ArtifactLink> = links.iter().filter(|link| served(&link.url).is_some()).map(link_of).collect();
        Ok((text.is_some() || !links.is_empty()).then(|| ArtifactFor { text: text.map(str::to_string), links }))
    }

    /// A page's For line, which is never refused: the first [`MOST_FOR_CHARS`] characters, and the first
    /// [`MOST_FOR_LINKS`] `http(s)` links to a pull request or an issue. Each link it dropped is named in the second.
    pub fn kept(text: Option<&str>, links: &[ForLink]) -> (Option<ArtifactFor>, Vec<String>) {
        let text = text.map(str::trim).filter(|text| !text.is_empty()).map(|text| text.chars().take(MOST_FOR_CHARS).collect::<String>());
        let mut dropped = Vec::new();
        let mut kept = Vec::new();
        for link in links {
            let named = format!("`{}` ({})", link.label.trim(), link.url.trim());
            if !is_web(&link.url) {
                dropped.push(format!("{named}, which is not http:// or https://"));
            } else if served(&link.url).is_none() {
                dropped.push(format!("{named}, which is not a pull request or an issue"));
            } else if kept.len() == MOST_FOR_LINKS {
                dropped.push(format!("{named}, past the first {MOST_FOR_LINKS}"));
            } else {
                kept.push(link_of(link));
            }
        }
        ((text.is_some() || !kept.is_empty()).then(|| ArtifactFor { text, links: kept }), dropped)
    }

    /// The agent's For line with Fleet's `links`, in the order a For line keeps them, to [`MOST_FOR_LINKS`]: the
    /// plan, then each pull request, the agent's before Fleet's, then the agent's issues. A pull request the agent
    /// linked by its address is not linked again.
    pub fn with_links(said: Option<ArtifactFor>, links: Vec<ArtifactLink>) -> Option<ArtifactFor> {
        let said = said.unwrap_or_default();
        let agents_pull = |link: &ArtifactLink| matches!(served(&link.target), Some(Served::PullRequest(_)));
        let (pulls, issues): (Vec<ArtifactLink>, Vec<ArtifactLink>) = said.links.into_iter().partition(agents_pull);
        let (plan, fleets_pulls): (Vec<ArtifactLink>, Vec<ArtifactLink>) = links.into_iter().partition(|link| link.kind == ArtifactLinkKind::PlanStep);
        let mut kept: Vec<ArtifactLink> = Vec::new();
        for link in plan.into_iter().chain(pulls).chain(fleets_pulls).chain(issues) {
            let number = link.target.trim_start_matches('#').to_string();
            let held = kept.iter().any(|one| {
                one.target == link.target
                    || (link.kind == ArtifactLinkKind::PullRequest && served(&one.target) == Some(Served::PullRequest(number.clone())))
            });
            if !held && kept.len() < MOST_FOR_LINKS {
                kept.push(link);
            }
        }
        let whole = ArtifactFor { text: said.text, links: kept };
        (whole.text.is_some() || !whole.links.is_empty()).then_some(whole)
    }

    /// An artifact's For line off its detail, where it holds one that reads.
    pub fn of_detail(detail: &std::collections::BTreeMap<String, String>) -> Option<ArtifactFor> {
        crate::decode("an artifact's for line", detail.get(ARTIFACT_FOR)?.as_bytes()).ok()
    }
}
