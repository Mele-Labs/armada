//! What each block draws, worked out from what Fleet said. A block's rows are [`Item`]s whatever the block is, so List, Table and
//! Cards are drawn once each (`blocks.rs`) and a block's own code is only the function that turns its data into items.
//! Nothing here touches the screen or the wire.

use chrono::{DateTime, Utc};
use ipc::{
    AppRun, AppRunDraft, AppRunState, BoardChange, BoardProposal, JobLamp, PinnedCommandShown, ProjectDecision, LookedTag, ManifestConfig, ProjectOverview, RankedIssue, RankedPull, SessionRecord, SessionState, SinceYouLooked,
    TrackedIssue,
};

use super::layout::BlockKind;
use crate::look::{token, Token};
use crate::reviews::model::InboxRow;

/// A repository of the project, by Fleet's manifest id and the name the picker gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Repository {
    pub id: String,
    pub name: String,
}

/// The project the board is of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub repositories: Vec<Repository>,
}

impl Project {
    pub fn holds(&self, manifest: &str) -> bool {
        self.repositories.iter().any(|one| one.id == manifest)
    }

    pub fn repository_name(&self, manifest: &str) -> Option<&str> {
        self.repositories.iter().find(|one| one.id == manifest).map(|one| one.name.as_str())
    }
}

/// What a press on an item or one of its buttons asks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Press {
    /// A Job opens on the Jobs screen.
    Job(String),
    Pull { repository: String, number: u64 },
    /// An address opens in the browser.
    Url(String),
    /// A feature opens on the Features tab.
    Feature(String),
    /// A run, started on the checkout the board is on.
    RunStart { manifest: String, name: String },
    RunStop { manifest: String, name: String },
    /// The tail of a server's output.
    Logs { server: String, title: String },
    /// Fleet proposes a run for a repository that declares none.
    Draft { manifest: String },
    /// One Check or Command of the manifest, run in the main checkout. A Command flagged `confirm: true` asks first.
    Command { manifest: String, name: String, confirm: bool },
    /// A command pinned to the board, by its id. One that asks first opens the confirm with its line.
    Pinned { id: String, asks_first: bool },
    /// A Job's proposal for the board, approved or dismissed, by the proposal's id.
    Approve(String),
    Dismiss(String),
    /// The field for his outcome opens under an open decision, by the decision's id.
    Settle(String),
}

/// A row or block a Job proposed and he has not answered: drawn dashed, with the Job's name, Approve and Dismiss.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proposed {
    /// The proposal's id, which Approve and Dismiss send.
    pub id: String,
    /// The Job's title.
    pub job: String,
    /// What it would change, in the words the buttons are named by: `the metric Orders per hour`.
    pub what: String,
}

/// A button on a row. A row's buttons stand in fixed columns, so a row without one leaves its place empty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Button {
    pub glyph: &'static str,
    /// What the tooltip says and VoiceOver reads.
    pub name: String,
    pub press: Press,
}

/// One row of a block, drawn as a line, a table row or a card.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// What its element id is made of.
    pub key: String,
    /// The glyph that says what the row is or the state it is in, in its hue, with its words in the tooltip.
    pub glyph: &'static str,
    pub hue: Token,
    pub said: String,
    /// The glyph turns: the row is on its way to another state.
    pub turning: bool,
    pub title: String,
    /// The quiet words at the right: an age, a port, who it is for.
    pub meta: Option<String>,
    /// A chip with a fill: what kind of row it is.
    pub tag: Option<(String, Token)>,
    pub press: Option<Press>,
    /// A heading drawn above this row and the rows after it, up to the next that has one.
    pub section: Option<String>,
    /// One slot for each column of buttons the block has.
    pub buttons: Vec<Option<Button>>,
    /// The librarian's reason for the row's place, a line under its title, where it ranked the list.
    pub why: Option<String>,
    /// A second line under the title: its reference and chips. A row that has one is drawn on two lines.
    pub under: Option<Under>,
    /// A Job proposed it, and it waits for his Approve.
    pub proposed: Option<Proposed>,
}

/// The second line of a two-line row: a reference in mono, and the chips that name what it touches.
#[derive(Clone, Debug, PartialEq)]
pub struct Under {
    pub reference: String,
    pub chips: Vec<String>,
}

impl Item {
    pub(super) fn new(key: impl Into<String>, glyph: &'static str, hue: Token, said: impl Into<String>, title: impl Into<String>) -> Item {
        Item { key: key.into(), glyph, hue, said: said.into(), turning: false, title: title.into(), meta: None, tag: None, press: None, section: None, buttons: Vec::new(), why: None, under: None, proposed: None }
    }

    pub(super) fn meta(mut self, meta: impl Into<String>) -> Item {
        let meta: String = meta.into();
        self.meta = Some(meta).filter(|meta| !meta.is_empty());
        self
    }

    pub(super) fn tag(mut self, words: impl Into<String>, hue: Token) -> Item {
        self.tag = Some((words.into(), hue));
        self
    }

    pub(super) fn press(mut self, press: Press) -> Item {
        self.press = Some(press);
        self
    }

    pub(super) fn why(mut self, why: Option<String>) -> Item {
        self.why = why.filter(|why| !why.is_empty());
        self
    }

    pub(super) fn section(mut self, heading: impl Into<String>) -> Item {
        self.section = Some(heading.into());
        self
    }

    pub(super) fn buttons(mut self, buttons: Vec<Option<Button>>) -> Item {
        self.buttons = buttons;
        self
    }

    pub(super) fn proposed(mut self, proposed: Proposed) -> Item {
        self.proposed = Some(proposed);
        self
    }

    pub(super) fn under(mut self, reference: impl Into<String>, chips: Vec<String>) -> Item {
        self.under = Some(Under { reference: reference.into(), chips });
        self
    }

    /// The name VoiceOver reads for the row.
    pub fn name(&self) -> String {
        if let Some(under) = &self.under {
            return [self.title.clone(), under.reference.clone()].into_iter().chain(under.chips.iter().cloned()).collect::<Vec<_>>().join(", ");
        }
        let said = match &self.meta {
            Some(meta) => format!("{}, {meta}", self.title),
            None => self.title.clone(),
        };
        match &self.proposed {
            Some(proposed) => format!("{said}, proposed by {}", proposed.job),
            None => said,
        }
    }
}

/// One room of the code map, drawn in the Features block's Picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    pub module: String,
    pub kind: String,
    pub hue: Token,
}

/// What a block has to draw.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shown {
    pub items: Vec<Item>,
    pub tiles: Vec<Tile>,
}

/// A read that may not have answered.
#[derive(Clone, Debug, PartialEq)]
pub enum Fill {
    Reading,
    Failed(String),
    Ready(Shown),
}

impl Fill {
    pub fn items(items: Vec<Item>) -> Fill {
        Fill::Ready(Shown { items, tiles: Vec::new() })
    }
}

/// `4m`, `3h`, `2d`: how long since `at`, as RFC 3339.
pub fn age(at: &str, now: DateTime<Utc>) -> Option<String> {
    let then = DateTime::parse_from_rfc3339(at).ok()?;
    let minutes = (now - then.with_timezone(&Utc)).num_minutes().max(0);
    Some(match minutes {
        0 => "now".into(),
        1..=59 => format!("{minutes}m"),
        60..=1439 => format!("{}h", minutes / 60),
        _ => format!("{}d", minutes / 1440),
    })
}

// ---- Needs you -------------------------------------------------------------------------------------------------------

/// The Jobs waiting on him in this project. A Job is in the project
/// Fleet says it was started for, else the one that holds its repository.
pub fn needs(project: &Project, jobs: &[SessionRecord], now: DateTime<Utc>) -> Vec<Item> {
    let in_project = |job: &SessionRecord| match job.hosted.as_ref().and_then(|hosted| hosted.project.as_deref()) {
        Some(id) => id == project.id,
        None => job.manifest_id.as_ref().is_some_and(|id| project.holds(id.as_str())),
    };
    let waiting: Vec<&SessionRecord> = jobs
        .iter()
        .filter(|job| job.state == SessionState::Live && job.snoozed_until.is_none() && job.mark.is_some_and(|mark| mark.lamp == JobLamp::Needs) && in_project(job))
        .collect();
    waiting
        .iter()
        .map(|job| {
            let item = job.waiting_for.iter().find(|item| item.source != ipc::WaitingSource::Done);
            let since = item.and_then(|item| age(item.since.as_str(), now));
            let title = crate::jobs::titled(job.title.as_deref());
            Item::new(format!("job-{}", job.id.as_str()), "bell-ring", token::YOU, "Needs you", title)
                .meta(item.map(|item| item.text.clone()).unwrap_or_default())
                .tag(since.map_or_else(|| "Job".to_string(), |since| format!("Job, {since}")), token::YOU)
                .press(Press::Job(job.id.as_str().to_string()))
        })
        .collect()
}

// ---- Run -------------------------------------------------------------------------------------------------------------

/// The glyph, the hue and the words of a process's state.
fn state_of(state: AppRunState) -> (&'static str, Token, &'static str, bool) {
    match state {
        AppRunState::Ready => ("circle-dot", token::RUN_SERVING, "Serving", false),
        AppRunState::Starting => ("loader-circle", token::RUN_STARTING, "Starting", true),
        AppRunState::Failed => ("circle-x", token::RUN_FAILED, "Failed", false),
        AppRunState::Exited => ("circle-dashed", token::RUN_STOPPED, "Stopped", false),
        AppRunState::NotStarted => ("circle-dashed", token::RUN_STOPPED, "Not started", false),
    }
}

/// A process of each run, with its state, its port and the buttons Open, Logs and Stop (Start where it is not running), in
/// those three columns.
pub fn run_rows(project: &Project, manifest: &str, runs: &[AppRun]) -> Vec<Item> {
    let many = project.repositories.len() > 1;
    let repository = project.repository_name(manifest).unwrap_or_default().to_string();
    let mut rows = Vec::new();
    for run in runs {
        let up = |state: AppRunState| matches!(state, AppRunState::Ready | AppRunState::Starting);
        for process in &run.processes {
            let (glyph, hue, said, turning) = state_of(process.state);
            let mut item = Item::new(format!("run-{manifest}-{}-{}", run.name, process.name), glyph, hue, said, process.name.clone());
            item.turning = turning;
            let port = process.port.map(|port| format!(":{port}"));
            item = item.meta(port.unwrap_or_default());
            let label = if many { format!("{repository}, {}", run.label) } else { run.label.clone() };
            item = item.tag(label, token::SKETCH_GREEN);
            let open = process.links.first().filter(|_| process.state == AppRunState::Ready).map(|link| Button {
                glyph: "square-arrow-out-up-right",
                name: format!("Open {}", link.name.clone().unwrap_or_else(|| process.name.clone())),
                press: Press::Url(link.url.clone()),
            });
            let logs = process.server_id.as_ref().map(|server| Button { glyph: "scroll-text", name: format!("Logs of {}", process.name), press: Press::Logs { server: server.clone(), title: process.name.clone() } });
            let last = if up(process.state) {
                Button { glyph: "square", name: format!("Stop {}", run.label), press: Press::RunStop { manifest: manifest.to_string(), name: run.name.clone() } }
            } else {
                Button { glyph: "play", name: format!("Start {}", run.label), press: Press::RunStart { manifest: manifest.to_string(), name: run.name.clone() } }
            };
            rows.push(item.buttons(vec![open, logs, Some(last)]));
        }
    }
    rows
}

/// The processes Fleet proposes for a repository that declares no run, as rows to read. Nothing is saved.
pub fn draft_rows(manifest: &str, draft: &AppRunDraft) -> Vec<Item> {
    draft.processes.iter().map(|process| Item::new(format!("draft-{manifest}-{}", process.name), "square-terminal", token::SKETCH_GREEN, "Proposed, not saved", process.name.clone()).meta(process.command.clone()).tag("Draft", token::SKETCH_GREEN)).collect()
}

/// The row that offers the draft where a repository declares no run.
pub fn offer_draft(project: &Project, manifest: &str) -> Item {
    let name = project.repository_name(manifest).unwrap_or("Repository").to_string();
    Item::new(format!("offer-{manifest}"), "square-terminal", token::RUN_STOPPED, "No run declared", name)
        .tag("No run", token::RUN_STOPPED)
        .buttons(vec![None, None, Some(Button { glyph: "pencil-line", name: "Draft a run".into(), press: Press::Draft { manifest: manifest.to_string() } })])
}

// ---- Reviews ---------------------------------------------------------------------------------------------------------

/// Requested of him, assigned to him and his own, each pull request once under the first list it is on.
pub fn reviews(rows: &[(Option<String>, &InboxRow)], project: &Project) -> Vec<Item> {
    use ipc::PullReviewList::{Assigned, Mine, Requested};
    let mut items = Vec::new();
    for (list, words, hue, glyph) in [(Requested, "Requested", token::SKETCH_AMBER, "git-pull-request-arrow"), (Assigned, "Assigned", token::SKETCH_BLUE, "git-pull-request"), (Mine, "Mine", token::SKETCH_TEAL, "git-pull-request")] {
        for (manifest, row) in rows {
            let first = [Requested, Assigned, Mine].into_iter().find(|one| row.lists.contains(one));
            let in_project = manifest.as_deref().is_none_or(|id| project.holds(id));
            if first != Some(list) || !in_project || row.ignored {
                continue;
            }
            let age = row.age.clone();
            items.push(
                Item::new(format!("pull-{}", row.number), glyph, hue, words, format!("#{} {}", row.number, row.title))
                    .meta(if list == Requested { row.author.clone() } else { age })
                    .tag(words, hue)
                    .press(Press::Pull { repository: row.repository.clone(), number: row.number }),
            );
        }
    }
    items
}

// ---- Issues ----------------------------------------------------------------------------------------------------------

/// The features a ranked row matched, by name, as the chips under its title.
fn feature_names(features: &[ipc::MatchedFeature]) -> Vec<String> {
    features.iter().map(|one| one.title.clone()).collect()
}

/// The issues assigned to him, then the ones Fleet ranked as ones he might pick up, in its order and each once. Each is its
/// title over its reference and the features it matched, under a heading for its section.
pub fn issues(mine: &[TrackedIssue], ranked: &[RankedIssue]) -> Vec<Item> {
    let mut items: Vec<Item> = mine
        .iter()
        .map(|issue| Item::new(format!("issue-{}", issue.reference), "ticket", token::SKETCH_TEAL, "Assigned to you", issue.title.clone()).under(issue.reference.clone(), Vec::new()).press(Press::Url(issue.url.clone())))
        .collect();
    if let Some(first) = items.first_mut() {
        first.section = Some("Assigned to you".to_string());
    }
    let mut headed = false;
    for one in ranked.iter().filter(|one| !mine.iter().any(|mine| mine.reference == one.issue.reference)) {
        let issue = &one.issue;
        let item = Item::new(format!("issue-{}", issue.reference), "ticket", token::SKETCH_GREY, "Open and unassigned", issue.title.clone())
            .under(issue.reference.clone(), feature_names(&one.features))
            .press(Press::Url(issue.url.clone()))
            .why(one.why.clone());
        items.push(if headed { item } else { item.section("Might pick up") });
        headed = true;
    }
    items
}

/// The pull requests of other people Fleet ranked, each once, as the second section of Reviews. One a list of Reviews already
/// holds is left to that list.
pub fn interested(pulls: &[RankedPull], held: &[Item]) -> Vec<Item> {
    let mut items: Vec<Item> = Vec::new();
    for pull in pulls.iter().filter(|pull| !held.iter().any(|one| one.key == format!("pull-{}", pull.number))) {
        let item = Item::new(format!("interested-{}", pull.number), "git-pull-request", token::SKETCH_GREY, "Open pull request of someone else", format!("#{} {}", pull.number, pull.title))
            .meta(feature_names(&pull.features).join(", "))
            .tag("Might be interested", token::SKETCH_GREY)
            .press(Press::Pull { repository: pull.repository.clone(), number: pull.number });
        items.push(if items.is_empty() { item.section("Might be interested") } else { item });
    }
    items
}

// ---- Features --------------------------------------------------------------------------------------------------------

/// What moved since he looked, in Fleet's order, and the code map's rooms for the Picture.
pub fn features(since: Option<&SinceYouLooked>, overview: Option<&ProjectOverview>) -> Shown {
    let items = since
        .map(|read| {
            read.features
                .iter()
                .map(|one| {
                    let (words, hue) = crate::features::tag_mark(one.tag);
                    let glyph = match one.tag {
                        LookedTag::New => "circle-plus",
                        LookedTag::Changed => "git-merge",
                        LookedTag::NeedsYou => "bell-ring",
                    };
                    Item::new(format!("feature-{}", one.slug), glyph, hue, words, one.title.clone()).meta(one.what.clone()).tag(words, hue).press(Press::Feature(one.slug.clone()))
                })
                .collect()
        })
        .unwrap_or_default();
    let hues = [token::SKETCH_BLUE, token::SKETCH_TEAL, token::SKETCH_GREEN, token::SKETCH_AMBER, token::SKETCH_ORANGE, token::SKETCH_RED, token::ASK_FEATURES];
    let mut areas: Vec<&str> = Vec::new();
    let tiles = overview
        .map(|read| {
            read.rooms
                .iter()
                .map(|room| {
                    let hue = match room.area.as_deref() {
                        Some(area) => {
                            let at = areas.iter().position(|one| *one == area).unwrap_or_else(|| {
                                areas.push(area);
                                areas.len() - 1
                            });
                            hues[at % hues.len()]
                        }
                        None => token::SKETCH_GREY,
                    };
                    Tile { module: room.module.clone(), kind: room.kind.clone(), hue }
                })
                .collect()
        })
        .unwrap_or_default();
    Shown { items, tiles }
}

// ---- Checks and commands ---------------------------------------------------------------------------------------------

/// The Checks, Commands and Servers the manifest declares, each Check and Command with a Run button.
pub fn checks(project: &Project, manifests: &[ManifestConfig]) -> Vec<Item> {
    let many = project.repositories.len() > 1;
    let mut items = Vec::new();
    for config in manifests {
        let manifest = config.id.as_str().to_string();
        let of = if many { project.repository_name(&manifest).map(str::to_string) } else { None };
        let run = |name: &str, confirm: bool| Some(Button { glyph: "play", name: format!("Run {name}"), press: Press::Command { manifest: manifest.clone(), name: name.to_string(), confirm } });
        for name in &config.checks_as_written {
            items.push(Item::new(format!("check-{manifest}-{name}"), "list-checks", token::SKETCH_GREY, "Check", name.clone()).meta(of.clone().unwrap_or_default()).tag("Check", token::SKETCH_GREY).buttons(vec![run(name, false)]));
        }
        for name in &config.commands {
            items.push(Item::new(format!("command-{manifest}-{name}"), "terminal", token::SKETCH_BLUE, "Command", name.clone()).meta(of.clone().unwrap_or_default()).tag("Command", token::SKETCH_BLUE).buttons(vec![run(name, config.confirm_commands.contains(name))]));
        }
        for name in &config.servers {
            items.push(Item::new(format!("server-{manifest}-{name}"), "square-terminal", token::SKETCH_GREEN, "Server", name.clone()).meta(of.clone().unwrap_or_default()).tag("Server", token::SKETCH_GREEN).buttons(vec![None]));
        }
        for name in &config.ports {
            items.push(Item::new(format!("port-{manifest}-{name}"), "circle-dot", token::SKETCH_TEAL, "Port", name.clone()).meta(of.clone().unwrap_or_default()).tag("Port", token::SKETCH_TEAL).buttons(vec![None]));
        }
    }
    items
}

/// The columns of buttons a block draws: a row's buttons stand in the same places down the block.
pub fn button_columns(kind: BlockKind) -> usize {
    match kind {
        BlockKind::Run => 3,
        BlockKind::Checks | BlockKind::Decisions => 1,
        _ => 0,
    }
}

// ---- what Jobs proposed ----------------------------------------------------------------------------------------------

/// What a proposal would change, in the words its Approve and Dismiss are named by.
pub fn proposal_what(change: &BoardChange) -> String {
    match change {
        BoardChange::Layout { .. } => "the layout".to_string(),
        BoardChange::Metric { recipe } => format!("the panel {}", recipe.title),
        BoardChange::PinnedCommand { command } => format!("the pinned command {}", command.title),
        BoardChange::Note { decision } => format!("the open decision {}", decision.question),
        BoardChange::Settle { .. } => "settling the decision".to_string(),
    }
}

/// The dashed mark a proposal's row or block wears.
pub fn proposed(proposal: &BoardProposal) -> Proposed {
    Proposed { id: proposal.id.clone(), job: proposal.job_title.clone(), what: proposal_what(&proposal.change) }
}

/// A proposal in Needs you, like any other item there: the Job's title, the question, and a press that opens the Job. A Job
/// already listed for that same question is not listed twice. A settle is listed under its decision, by `settle_needs`.
pub fn proposal_needs(proposals: &[BoardProposal], listed: &[Item], now: DateTime<Utc>) -> Vec<Item> {
    proposals
        .iter()
        .filter(|one| !matches!(one.change, BoardChange::Settle { .. }))
        .filter(|one| !listed.iter().any(|item| item.key == format!("job-{}", one.job.as_str()) && item.meta.as_deref() == Some(one.question.as_str())))
        .map(|one| {
            let since = age(one.proposed_at.as_str(), now);
            Item::new(format!("proposal-{}", one.id), "bell-ring", token::YOU, "Needs you", one.job_title.clone())
                .meta(one.question.clone())
                .tag(since.map_or_else(|| "Proposal".to_string(), |since| format!("Proposal, {since}")), token::YOU)
                .press(Press::Job(one.job.as_str().to_string()))
        })
        .collect()
}

// ---- pinned commands -------------------------------------------------------------------------------------------------

/// The hue of a pinned command's glyph and chip.
pub const PINNED_HUE: Token = token::SKETCH_ORANGE;

/// The pinned commands, each with Run in the Checks block's one column, then each pin a Job proposed, dashed, with no Run
/// until it is approved. They stand above the repository's own Checks.
pub fn pinned_rows(project: &Project, pinned: &[PinnedCommandShown], proposals: &[BoardProposal]) -> Vec<Item> {
    let many = project.repositories.len() > 1;
    let of = |manifest: &str| if many { project.repository_name(manifest).map(|name| format!("{name}: ")).unwrap_or_default() } else { String::new() };
    let mut items: Vec<Item> = pinned
        .iter()
        .map(|one| {
            let command = &one.command;
            let said = if command.asks == Some(ipc::PinnedAsks::EveryRun) {
                "Pinned, asks before every run"
            } else if one.asks_first {
                "Pinned, asks before it runs"
            } else {
                "Pinned"
            };
            let run = Button { glyph: "play", name: format!("Run {}", command.title), press: Press::Pinned { id: command.id.clone(), asks_first: one.asks_first } };
            Item::new(format!("pinned-{}", command.id), "pin", PINNED_HUE, said, command.title.clone())
                .meta(format!("{}{}", of(&command.repository), command.run))
                .tag("Pinned", PINNED_HUE)
                .buttons(vec![Some(run)])
        })
        .collect();
    for proposal in proposals {
        let BoardChange::PinnedCommand { command } = &proposal.change else { continue };
        items.push(
            Item::new(format!("proposed-pin-{}", proposal.id), "pin", token::YOU, "Proposed", command.title.clone())
                .meta(format!("{}{}", of(&command.repository), command.run))
                .tag("Pinned", PINNED_HUE)
                .buttons(vec![None])
                .proposed(proposed(proposal)),
        );
    }
    items
}

// ---- Open decisions --------------------------------------------------------------------------------------------------

/// An outcome a Job proposed for an open decision, waiting for his Approve: a held `BoardChange::Settle`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProposedSettle {
    pub id: String,
    pub decision: String,
    pub job: String,
    pub job_title: String,
    pub outcome: String,
}

/// The settles among the proposals Fleet holds.
pub fn settles_of(proposals: &[BoardProposal]) -> Vec<ProposedSettle> {
    proposals
        .iter()
        .filter_map(|one| match &one.change {
            BoardChange::Settle { decision, outcome } => Some(ProposedSettle {
                id: one.id.clone(),
                decision: decision.clone(),
                job: one.job.as_str().to_string(),
                job_title: one.job_title.clone(),
                outcome: outcome.clone(),
            }),
            _ => None,
        })
        .collect()
}

/// Each settle a Job proposed, in Needs you as any other proposal is: the Job's title, the question, and a press that opens the Job.
pub fn settle_needs(settles: &[ProposedSettle], list: &[ProjectDecision]) -> Vec<Item> {
    settles
        .iter()
        .filter_map(|one| {
            let decision = list.iter().find(|decision| decision.id == one.decision && decision.outcome.is_none())?;
            Some(
                Item::new(format!("proposal-{}", one.id), "bell-ring", token::YOU, "Needs you", one.job_title.clone())
                    .meta(format!("Settle {}", decision.question))
                    .tag("Proposal", token::YOU)
                    .press(Press::Job(one.job.clone())),
            )
        })
        .collect()
}

/// The open decisions, each with who noted it and when and Settle in the block's one column; under them, where he asked to
/// see them, the settled ones with their outcome. An open one a Job proposed to settle is drawn dashed with its outcome.
pub fn decisions(list: &[ProjectDecision], settles: &[ProposedSettle], show_settled: bool, now: DateTime<Utc>) -> Vec<Item> {
    let mut items: Vec<Item> = Vec::new();
    for one in list.iter().filter(|one| one.outcome.is_none()) {
        let when = age(one.noted_at.as_str(), now).map(|age| format!(", {age}")).unwrap_or_default();
        let settle = Button { glyph: "gavel", name: format!("Settle {}", one.question), press: Press::Settle(one.id.clone()) };
        let item = Item::new(format!("decision-{}", one.id), "circle-question-mark", token::SKETCH_ORANGE, "Open", one.question.clone()).buttons(vec![Some(settle)]);
        match settles.iter().find(|settle| settle.decision == one.id) {
            Some(proposal) => {
                let what = format!("settling {}", one.question);
                items.push(item.meta(proposal.outcome.clone()).proposed(Proposed { id: proposal.id.clone(), job: proposal.job_title.clone(), what }));
            }
            None => items.push(item.meta(format!("{}{when}", one.noted_by))),
        }
    }
    if show_settled {
        let mut first = true;
        for one in list.iter().filter(|one| one.outcome.is_some()) {
            let mut item = Item::new(format!("decision-{}", one.id), "circle-check", token::SKETCH_GREEN, "Settled", one.question.clone()).meta(one.outcome.clone().unwrap_or_default()).buttons(vec![None]);
            if first {
                item = item.section("Settled");
                first = false;
            }
            items.push(item);
        }
    }
    items
}
