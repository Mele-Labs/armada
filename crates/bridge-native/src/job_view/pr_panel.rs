//! A pull request's side panel, opened from its row (`PullRequestPanel`, `shared-panel/pull-request.tsx`):
//! the head, its title, what it is and where it is going, the act that moves it on, the plates beside it,
//! the tabs Overview, Comments, Checks, Files, Commits and Review, and the comment box at its foot. Review is
//! the author's "since you looked" (`pr_review`), the reading the Reviews screen gives a reviewer.

use std::collections::HashSet;

use chrono::Local;
use gpui::{
    anchored, deferred, div, point, prelude::*, px, Anchor, Animation, AnimationExt as _, AnyElement, Bounds, ClipboardItem, Context, Entity, FontWeight, KeyDownEvent, Pixels, Role, ScrollHandle, SharedString, Subscription, Task, Window,
};
use gpui_component::input::{Enter, InputEvent, Textarea, TextareaState};
use gpui_component::Sizable;
use ipc::{
    PullRequestCheckState, PullRequestEntry, PullRequestMergeable, PullRequestPage, PullRequestReviewState, PullRequestVerdict, PullRequestWriteKind, PullReviewThread,
};

use super::pulls::{gate_of, Gate, Pull, PullAct, PullChecks, PullState};
use super::rows::{age, glyph, mono, tip, Size};
use super::JobView;
use crate::labels::labelled;

#[path = "pr_draft.rs"]
mod pr_draft;
use crate::look::{token, ActiveLook, Look, Token};

/// The panel's tabs. Electron's Conversation (`TABS`) is split here: Overview holds the description, and
/// Comments what was said and the threads. Review says what changed since its author last looked.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum PullTab {
    Overview,
    Comments,
    Checks,
    Files,
    Commits,
    Review,
}

impl PullTab {
    const ALL: [PullTab; 6] = [PullTab::Overview, PullTab::Comments, PullTab::Checks, PullTab::Files, PullTab::Commits, PullTab::Review];

    fn word(self) -> &'static str {
        match self {
            PullTab::Overview => "Overview",
            PullTab::Comments => "Comments",
            PullTab::Checks => "Checks",
            PullTab::Files => "Files",
            PullTab::Commits => "Commits",
            PullTab::Review => "Review",
        }
    }
}

/// How long an open panel waits before it asks for its page again.
const REREAD: std::time::Duration = std::time::Duration::from_secs(60);

/// The open panel's own state.
pub(super) struct PullPanel {
    /// The pull request as its row read it when pressed. Its live facts come from the Job's record.
    pub pull: Pull,
    pub tab: PullTab,
    /// `GET /pull_request_details`: the tabs and the facts the row does not hold.
    pub page: Option<Result<PullRequestPage, String>>,
    /// The held row as it stood when the page was last asked for: a row that moves since asks again.
    pub read_as: Option<Pull>,
    /// The page asked for again now and then while the panel is open, for what the forge changes
    /// without the row moving, such as a reviewer asked by hand.
    _rereading: Option<Task<()>>,
    /// The comment box, its words kept under `pull-request:panel:{repository}#{number}`.
    pub say: Entity<TextareaState>,
    /// Whether the comment box holds the keys: it stands as one row while it does not and is empty.
    pub composing: std::rc::Rc<std::cell::Cell<bool>>,
    pub write: PullRequestWriteKind,
    pub writing: bool,
    pub write_said: Option<SharedString>,
    /// Notify Job was pressed and Fleet took it.
    pub sent_back: bool,
    /// The comments handed to the Job with Send to Job, by the forge's id.
    pub evaluated: HashSet<String>,
    /// Copy link said Copied a moment ago.
    pub copied: bool,
    /// The files whose tests are opened under their row in the list.
    pub reach_open: HashSet<String>,
    /// The Markdown files Files draws as their Preview, by path.
    pub previews: HashSet<String>,
    /// The search over Files.
    pub search: super::pr_search::FilesSearch,
    /// The file list's one focus, its current row, and the folders folded in it (`FileRows`).
    pub files_focus: gpui::FocusHandle,
    pub files_at: Option<super::pr_files::FileNav>,
    pub folded: HashSet<String>,
    /// The files folded to their heads on Files, by path, kept while the panel is open.
    pub shut: HashSet<String>,
    /// Whether the file list stood beside the files when last drawn, rather than over them in the body.
    pub list_beside: std::cell::Cell<bool>,
    /// Whether the file list is open where it stands over the files, which a narrow pane starts folded. Kept while the panel is open.
    pub list_open: bool,
    /// Whether the file list held the focus as the panel was drawn, so its current row is ringed.
    pub files_focused: std::cell::Cell<bool>,
    /// The floating list's scroll, so a row the keys reach is scrolled to.
    pub files_scroll: ScrollHandle,
    /// The file the list last pressed, marked current.
    pub current: Option<String>,
    /// The file and lines a press elsewhere opened the panel at, marked in Files and scrolled to once drawn.
    pub land: Option<super::pr_files::Landing>,
    /// The body's scroll, and the Files tab's sections, so a file pressed in the list is scrolled to.
    pub scroll: ScrollHandle,
    pub sections: ScrollHandle,
    /// Where each file's runs of lines stood in Files' last frame, by path, so only those near the view are drawn.
    pub placed: std::rc::Rc<std::cell::RefCell<std::collections::HashMap<String, super::pr_files::Placed>>>,
    /// The boxes notes are written in, each under its line: one for a new note and one per note being changed.
    pub note_boxes: Vec<super::pr_notes::NoteBox>,
    /// The boxes at review threads' feet, one per thread being replied on or sent to the Job.
    pub thread_boxes: Vec<super::pr_thread::ThreadBox>,
    /// His notes a Job resolved are drawn too.
    pub notes_resolved: bool,
    /// The merge line is open as a card under the head's queue button, which draws where it stood so the card hangs from it.
    pub queue_open: bool,
    pub queue_at: std::rc::Rc<std::cell::Cell<Option<Bounds<Pixels>>>>,
    /// The list of his notes is open under the notes bar, with the row the keys are on and its scroll.
    pub notes_open: bool,
    pub notes_at: usize,
    pub notes_scroll: ScrollHandle,
    /// A description the Job proposed, drawn in the description's place (`pr_draft`).
    pub draft: pr_draft::DraftPane,
    /// Note for the Job: the box open under the description's head, its words kept under `note_key`.
    pub note: Option<Entity<TextareaState>>,
    _noting: Option<Subscription>,
    /// The note on the description reached the Job.
    pub noted: bool,
    /// The commit Files shows alone, pressed in Commits. None shows every file.
    pub commit: Option<CommitShown>,
    /// The panel was opened from a Job's Story: its commit bar carries Back to the Story.
    pub from_story: bool,
    /// The range since the author last looked, read once the Review tab is entered (`pr_review`).
    pub since: Option<Result<super::pr_review::Since, String>>,
    /// Diff since you looked is open under the Review tab's commits.
    pub since_shown: bool,
    /// Mark as seen was pressed and Fleet has not answered.
    pub marking: bool,
    /// The Review tab's review tools and the runs on this pull request (`pr_tools`).
    pub tools: super::pr_tools::Tools,
    _typing: Subscription,
    _copied: Option<Task<()>>,
}

/// A commit Files shows alone, and the page narrowed to the files it changed once its patches are read.
pub(super) struct CommitShown {
    pub sha: String,
    pub headline: String,
    pub files: Option<PullRequestPage>,
}

/// The id of a pull request's tab: its repository and number, so the same number in two repositories is two tabs.
pub(super) fn pull_tab_id(pull: &Pull) -> String {
    format!("panel:pull:{}#{}", pull.manifest.as_deref().unwrap_or(""), pull.number)
}

impl PullPanel {
    fn kept_key(pull: &Pull) -> String {
        format!("pull-request:panel:{}#{}", pull.manifest.as_deref().unwrap_or(""), pull.number)
    }

    fn note_key(pull: &Pull) -> String {
        format!("pull-request:description-note:{}#{}", pull.manifest.as_deref().unwrap_or(""), pull.number)
    }

    pub(super) fn page(&self) -> Option<&PullRequestPage> {
        self.page.as_ref().and_then(|page| page.as_ref().ok())
    }

    /// The key Fleet's patches are kept under, as the Changes pane keeps them.
    pub(super) fn patches_key(&self) -> Option<String> {
        self.pull.manifest.as_ref().map(|manifest| format!("{manifest}#{}", self.pull.number))
    }

    /// The key of the patches Files draws: the commit's alone where one is pressed, else the pull request's.
    pub(super) fn shown_patches_key(&self) -> Option<String> {
        let whole = self.patches_key()?;
        Some(self.commit.as_ref().map_or_else(|| whole.clone(), |commit| format!("{whole}@{}", commit.sha)))
    }

    /// The page Files draws: narrowed to the commit's files where one is pressed, None until they are read.
    pub(super) fn files_page(&self) -> Option<&PullRequestPage> {
        match &self.commit {
            Some(commit) => commit.files.as_ref(),
            None => self.page(),
        }
    }
}

/// A plate's hue (`data-tone`), and the frame and ground it gives the plate.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Tone {
    Neutral,
    Running,
    Success,
    Failed,
}

impl Tone {
    pub(super) fn hue(self) -> Token {
        match self {
            Tone::Neutral => token::BORDER_DEFAULT,
            Tone::Running => token::STATUS_RUNNING,
            Tone::Success => token::STATUS_COMPLETED_SUCCESS,
            Tone::Failed => token::STATUS_COMPLETED_FAILED,
        }
    }
}

/// `1st`, `2nd`, `3rd`, `11th` (`ordinal`).
fn ordinal(place: u32) -> String {
    let suffix = match (place % 100, place % 10) {
        (11..=13, _) => "th",
        (_, 1) => "st",
        (_, 2) => "nd",
        (_, 3) => "rd",
        _ => "th",
    };
    format!("{place}{suffix}")
}

/// What the status plate says, its glyph and its hue (`standing`). `at` is its place in the merge queue;
/// `review` what the page says the reviews came to, once it is read.
fn standing(pull: &Pull, at: Option<u32>, review: Option<PullRequestReviewState>) -> (SharedString, &'static str, Tone) {
    let (what, icon, tone): (&'static str, &'static str, Tone) = if pull.state == PullState::Merged {
        ("Merged", "git-merge", Tone::Success)
    } else if pull.state == PullState::Closed {
        ("Closed", "git-pull-request-closed", Tone::Neutral)
    } else if pull.queued {
        let what = at.map_or_else(|| "In merge queue".to_string(), |at| format!("{} in the merge queue", ordinal(at)));
        return (what.into(), "clock", Tone::Running);
    } else if pull.state == PullState::Draft {
        ("Draft", "git-pull-request", Tone::Neutral)
    } else {
        match gate_of(pull.merge) {
            Gate::Merges => ("Ready to merge", "git-merge", Tone::Success),
            Gate::Blocked if matches!(review, Some(PullRequestReviewState::Required | PullRequestReviewState::ChangesRequested)) => ("Review required", "user-check", Tone::Neutral),
            Gate::Blocked => ("Merging is blocked", "ban", Tone::Failed),
            Gate::Behind => ("Branch is behind", "arrow-down", Tone::Neutral),
            Gate::Conflicts => ("Conflicts", "git-branch", Tone::Failed),
            // A Fleet before the forge's verdict: the Checks decide.
            Gate::Checks => match pull.checks {
                PullChecks::Failed => ("Checks failed", "circle-x", Tone::Failed),
                PullChecks::Passed => ("Ready to merge", "git-merge", Tone::Success),
                PullChecks::Running => ("Checks running", "loader-circle", Tone::Running),
            },
        }
    };
    (what.into(), icon, tone)
}

/// The act at the end of the title's line: what a press does, or where it stands once nothing is left to press.
#[derive(Debug, PartialEq)]
struct Act {
    which: Option<PullAct>,
    word: SharedString,
    said: &'static str,
    icon: &'static str,
    hue: Token,
}

/// The act a pull request offers (`PullRequestActs`), in the hue of where it stands. `at` is its place in the
/// merge queue. None where nothing moves it on and it has not ended, as with conflicts or failed checks.
fn act_of(pull: &Pull, at: Option<u32>) -> Option<Act> {
    let act = |which, word: &str, said, icon, hue| Some(Act { which, word: SharedString::from(word.to_string()), said, icon, hue });
    let (merge, auto) = (token::STATUS_COMPLETED_SUCCESS, token::ACCENT);
    if pull.state == PullState::Merged {
        return act(None, "Merged", "It merged", "git-merge", merge);
    }
    if pull.state == PullState::Closed {
        return act(None, "Closed", "It was closed without merging", "git-pull-request-closed", token::STATUS_NOT_STARTED);
    }
    if pull.queued {
        let word = at.map_or_else(|| "In merge queue".to_string(), |at| format!("{} in merge queue", ordinal(at)));
        return act(None, &word, "It merges when its turn in the queue comes", "clock", token::STATUS_RUNNING);
    }
    if pull.state == PullState::Draft {
        return act(Some(PullAct::Ready), "Ready for review", "Marks it ready for review", "git-pull-request", auto);
    }
    match gate_of(pull.merge) {
        Gate::Merges => act(Some(PullAct::Merge), "Merge", "Merges it now", "git-merge", merge),
        Gate::Blocked if pull.auto => act(None, "Auto-merge on", "It merges once nothing blocks it", "git-merge", token::STATUS_RUNNING),
        Gate::Blocked => act(Some(PullAct::AutoMerge), "Enable auto-merge", "Merges it once nothing blocks it", "git-merge", auto),
        Gate::Behind | Gate::Conflicts => None,
        // A Fleet before the forge's verdict: the Checks decide.
        Gate::Checks => match pull.checks {
            PullChecks::Passed => act(Some(PullAct::Merge), "Merge", "Merges it now", "git-merge", merge),
            PullChecks::Running if pull.auto => act(None, "Auto-merge on", "It merges when every check passes", "git-merge", token::STATUS_RUNNING),
            PullChecks::Running => act(Some(PullAct::AutoMerge), "Enable auto-merge", "Merges it when every check passes", "git-merge", auto),
            PullChecks::Failed => None,
        },
    }
}

/// The merge box's chips, each a fact in the hue of its state: its checks, auto-merge, its reviews and its
/// conflicts. `what` is the strip's headline: a fact it already says is not said twice.
fn status_chips(pull: &Pull, page: Option<&PullRequestPage>, what: &str) -> Vec<(&'static str, &'static str, &'static str, Token)> {
    let mut chips = Vec::new();
    let (icon, said, tone) = checks_fact(pull);
    let said_already = matches!((what, pull.checks), ("Checks failed", _) | ("Checks running", _) | ("Ready to merge", PullChecks::Passed));
    if !said_already {
        chips.push(("checks", icon, said, tone.hue()));
    }
    if pull.auto && !pull.ended() {
        chips.push(("auto", "git-merge", "Auto-merge on", token::STATUS_RUNNING));
    }
    let Some(page) = page else { return chips };
    match (page.review, page.approvals) {
        (PullRequestReviewState::ChangesRequested, _) => chips.push(("review", "ban", "Changes asked", token::STATUS_COMPLETED_FAILED)),
        (PullRequestReviewState::Approved, _) | (_, 1..) => chips.push(("review", "check", "Approved", token::STATUS_COMPLETED_SUCCESS)),
        // Where the forge names who, the reviewers under the chips say it.
        (PullRequestReviewState::Required, _) if page.reviewers.is_empty() && what != "Review required" => chips.push(("review", "user-check", "Review required", token::STATUS_AWAITING_REVIEW)),
        (PullRequestReviewState::Required | PullRequestReviewState::None, _) => {}
    }
    if !pull.ended() {
        match page.mergeable {
            PullRequestMergeable::Conflicting if gate_of(pull.merge) == Gate::Conflicts => {}
            PullRequestMergeable::Conflicting => chips.push(("conflicts", "git-branch", "Conflicts", token::STATUS_COMPLETED_FAILED)),
            PullRequestMergeable::Mergeable => chips.push(("conflicts", "git-branch", "No conflicts", token::STATUS_COMPLETED_SUCCESS)),
            PullRequestMergeable::Unknown => {}
        }
    }
    chips
}

/// One row of the merge queue a pull request is in (`PlaceRow`).
pub(super) struct PlaceRow {
    place: u32,
    number: u64,
    title: String,
    url: String,
    state: ipc::HubQueueState,
    /// The pull request the panel is for.
    current: bool,
}

/// The forge's merge queue the pull request is in, in place order (`placeOf`): found by its address,
/// else its number and branch. One waiting for ci to join the queue has no place, and neither does
/// one in no queue, so both give None and nothing is drawn.
fn place_of(lines: &[ipc::MergeLineView], pull: &Pull) -> Option<Vec<PlaceRow>> {
    for line in lines {
        let mut placed: Vec<(u32, &ipc::HubPullRequest)> = line.pulls.iter().filter_map(|view| Some((view.pull.queue.as_ref()?.position?, &view.pull))).collect();
        let Some(mine) = placed.iter().find(|(_, row)| row.url == pull.address || (row.number == pull.number && row.branch == pull.branch)).map(|(_, row)| *row) else {
            continue;
        };
        placed.sort_by_key(|(place, _)| *place);
        return Some(
            placed
                .into_iter()
                .filter_map(|(place, row)| {
                    Some(PlaceRow {
                        place,
                        number: row.number,
                        title: if row.title.is_empty() { row.branch.clone() } else { row.title.clone() },
                        url: row.url.clone(),
                        state: row.queue.as_ref()?.state,
                        current: std::ptr::eq(row, mine),
                    })
                })
                .collect(),
        );
    }
    None
}

/// Who a pull request was registered to, as a chip (`RegisteredOwner`): the kind's glyph and the short
/// id in mono, then the machine's mark past a divider. **Marks with tooltips, never a phrase.** `laptop`
/// is this machine; `monitor` is another, and its tooltip names it.
fn owner_chip(owner: &ipc::PullRequestOwner, look: &Look) -> AnyElement {
    let said = match owner.kind {
        ipc::HolderKind::Session => "Job",
    };
    let (icon, machine) = if owner.this_machine { ("laptop", "This machine".to_string()) } else { ("monitor", owner.machine.clone()) };
    let edge = look.color(token::BORDER_DEFAULT);
    labelled(
        div()
            .id("pull-owner")
            .flex_none()
            .flex()
            .items_center()
            .border(look.length(token::BORDER_WIDTH))
            .border_color(edge)
            .rounded(look.length(token::RADIUS_SM))
            .bg(look.color(token::BG_SUNKEN))
            .text_color(look.color(token::FG_MUTED))
            .font_family(mono(look))
            .text_size(look.length(token::TEXT_2XS))
            .line_height(look.length(token::LEADING_XS))
            .whitespace_nowrap()
            .child(
                div()
                    .id("pull-owner-who")
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_1))
                    .px(look.length(token::SPACE_2))
                    .tooltip(tip(said))
                    .child(glyph(look, "square-terminal", Size::Small, look.color(token::FG_MUTED)))
                    .child(SharedString::from(owner.id.clone())),
            )
            .child(
                div()
                    .id("pull-owner-machine")
                    .flex()
                    .items_center()
                    .self_stretch()
                    .px(look.length(token::SPACE_1))
                    .border_l(look.length(token::BORDER_WIDTH))
                    .border_color(edge)
                    .tooltip(tip(machine.clone()))
                    .child(glyph(look, icon, Size::Small, look.color(if owner.this_machine { token::FG_DEFAULT } else { token::FG_SUBTLE }))),
            ),
        Role::Group,
        format!("{said} {}, {machine}", owner.id),
    )
    .into_any_element()
}

/// A queue state's mark (`QUEUE`, read through `LAND_STATE`): its glyph, hue, and whether it pulses.
fn queue_mark(state: ipc::HubQueueState) -> (&'static str, Token, bool) {
    use ipc::HubQueueState as Q;
    match state {
        Q::WaitingForCi => ("git-merge", token::STATUS_RUNNING, true),
        Q::InQueue | Q::Queued => ("clock", token::STATUS_NOT_STARTED, false),
        Q::AwaitingChecks => ("circle-dot", token::STATUS_RUNNING, true),
        Q::Mergeable => ("circle-dot", token::STATUS_RUNNING, true),
        Q::Unmergeable => ("unplug", token::STATUS_ESCALATED, false),
    }
}

/// The checks fact (`CHECKS`).
fn checks_fact(pull: &Pull) -> (&'static str, &'static str, Tone) {
    match pull.checks {
        PullChecks::Running => ("loader-circle", "Checks running", Tone::Running),
        PullChecks::Passed => ("circle-check", "Checks passed", Tone::Success),
        PullChecks::Failed => ("circle-x", "Checks failed", Tone::Failed),
    }
}

/// A review's verdict as a glyph, its word and its hue (`VERDICT`); a reviewer with none is waiting.
pub(super) fn verdict_look(verdict: Option<PullRequestVerdict>) -> (&'static str, &'static str, Option<Tone>) {
    match verdict {
        None => ("clock", "Waiting", None),
        Some(PullRequestVerdict::Approved) => ("check", "Approved", Some(Tone::Success)),
        Some(PullRequestVerdict::ChangesRequested) => ("ban", "Changes requested", Some(Tone::Failed)),
        Some(PullRequestVerdict::Commented) => ("scroll-text", "Commented", None),
    }
}

/// A check row's state (`CHECK`).
fn check_look(state: PullRequestCheckState) -> (&'static str, &'static str, Option<Tone>) {
    match state {
        PullRequestCheckState::Passed => ("shield-check", "Passed", Some(Tone::Success)),
        PullRequestCheckState::Failed => ("shield-x", "Failed", Some(Tone::Failed)),
        PullRequestCheckState::Running => ("loader-circle", "Running", Some(Tone::Running)),
        PullRequestCheckState::Skipped => ("shield-off", "Skipped", None),
    }
}

/// How long a check ran (`ranFor`).
pub(super) fn ran_for(seconds: u64) -> String {
    let minutes = seconds / 60;
    if seconds < 60 {
        format!("{seconds}s")
    } else if minutes < 60 {
        format!("{minutes}m {:02}s", seconds % 60)
    } else {
        format!("{}h {:02}m", minutes / 60, minutes % 60)
    }
}

/// Where a thread is: its file, and its line or its range of lines where it has one (`whereOfThread`).
pub(super) fn where_of(thread: &PullReviewThread) -> String {
    match (thread.start_line, thread.line) {
        (Some(start), Some(line)) if start < line => format!("{}:{start}-{line}", thread.path),
        (_, Some(line)) => format!("{}:{line}", thread.path),
        (_, None) => thread.path.clone(),
    }
}

/// The message Send to Job hands the Job about one comment (`evaluateMessage`).
pub(super) fn evaluate_message(number: u64, id: &str, author: &str, body: &str, place: Option<&str>) -> String {
    let quoted = body.trim().split('\n').map(|line| if line.trim().is_empty() { ">".to_string() } else { format!("> {line}") }).collect::<Vec<_>>().join("\n");
    let mut lines = vec![format!("Evaluate a comment on #{number}."), format!("Comment: {id}"), format!("Author: {author}")];
    if let Some(place) = place {
        let lined = place.rsplit_once(':').is_some_and(|(_, tail)| !tail.is_empty() && tail.chars().all(|one| one.is_ascii_digit()));
        lines.push(format!("{}: {place}", if lined { "Line" } else { "File" }));
    }
    lines.push(String::new());
    lines.push(quoted);
    lines.push(String::new());
    lines.push("Decide whether the comment is right, and put what you propose in waiting_for as one item for me.".into());
    lines.push("Never reply on the pull request, and never post a comment, review or reaction anywhere.".into());
    lines.join("\n")
}

/// The message Note for the Job hands the Job that holds the pull request, so it writes the description again.
pub(super) fn description_note_message(number: u64, note: &str) -> String {
    format!("A note on the description of #{number}. Rewrite the description with it.\n\n{}", note.trim())
}

/// One thing said on Comments: an entry of the conversation, or a thread on the diff.
pub(super) enum Said<'a> {
    Entry(&'a PullRequestEntry),
    Thread(&'a PullReviewThread),
}

/// Comments: what was said and the threads on the diff, oldest first. The description is Overview's.
pub(super) fn comments_of(page: &PullRequestPage) -> Vec<Said<'_>> {
    let time = |at: &str| chrono::DateTime::parse_from_rfc3339(at).map(|at| at.timestamp_millis()).unwrap_or(0);
    let mut said: Vec<(i64, Said)> = page
        .conversation
        .iter()
        .map(|entry| {
            let at = match entry {
                PullRequestEntry::Comment { at, .. } | PullRequestEntry::Review { at, .. } => at,
            };
            (time(at), Said::Entry(entry))
        })
        .chain(page.threads.iter().filter_map(|thread| thread.comments.first().map(|first| (time(&first.at), Said::Thread(thread)))))
        .collect();
    said.sort_by_key(|(at, _)| *at);
    said.into_iter().map(|(_, one)| one).collect()
}

/// The comments on Comments, its tab's count: each comment and review, and each comment in a thread.
pub(super) fn comment_count(page: &PullRequestPage) -> usize {
    page.conversation.len() + page.threads.iter().map(|thread| thread.comments.len()).sum::<usize>()
}

/// Whether the box may send: a comment and a request for changes need words, an approval need not (`mayWrite`).
fn may_write(kind: PullRequestWriteKind, text: &str) -> bool {
    kind == PullRequestWriteKind::Approve || !text.trim().is_empty()
}

fn write_word(kind: PullRequestWriteKind, writing: bool) -> &'static str {
    match (kind, writing) {
        (PullRequestWriteKind::Comment, false) => "Comment",
        (PullRequestWriteKind::Comment, true) => "Commenting",
        (PullRequestWriteKind::Approve, false) => "Approve",
        (PullRequestWriteKind::Approve, true) => "Approving",
        (PullRequestWriteKind::RequestChanges, false) => "Request changes",
        (PullRequestWriteKind::RequestChanges, true) => "Requesting changes",
    }
}

/// A small button (`Button size="sm"`): primary, or ghost.
pub(super) fn small_button(look: &Look, id: impl Into<gpui::ElementId>, said: &str, primary: bool, on: bool) -> gpui::Stateful<gpui::Div> {
    let base = div()
        .id(id)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .gap(look.length(token::SPACE_2))
        .h(look.length(token::H_CONTROL_SM))
        .px(look.length(token::SPACE_3))
        .rounded(look.length(token::RADIUS_MD))
        .text_size(look.length(token::TEXT_XS))
        .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
        .child(SharedString::from(said.to_string()));
    let styled = if primary {
        let hover = look.color(token::ACCENT_HOVER);
        base.bg(look.color(token::ACCENT)).text_color(look.color(token::TEXT_ON_ACCENT)).when(on, move |button| button.hover(move |style| style.bg(hover)))
    } else {
        let (ground, ink) = (look.color(token::BG_HOVER), look.color(token::FG_DEFAULT));
        base.text_color(look.color(token::FG_MUTED)).when(on, move |button| button.hover(move |style| style.bg(ground).text_color(ink)))
    };
    if on {
        styled.cursor_pointer()
    } else {
        styled.opacity(0.5)
    }
}


/// A secondary small button (`Button variant="secondary" size="sm"`): a hairline frame on a raised fill, its
/// glyph before its word, lighter under the pointer and sunk while pressed. A small button's height, so it
/// sits on a card head's line as the primary one does.
pub(super) fn secondary_button(look: &Look, id: impl Into<gpui::ElementId>, icon: &'static str, said: &str, on: bool) -> gpui::Stateful<gpui::Div> {
    let ink = look.color(token::FG_DEFAULT);
    let (lit, sunk, edge) = (ink.opacity(0.14), ink.opacity(0.03), look.color(token::BORDER_STRONG));
    let button = div()
        .id(id)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .gap(look.length(token::SPACE_1))
        .h(look.length(token::H_CONTROL_SM))
        .pl(look.length(token::SPACE_2))
        .pr(look.length(token::SPACE_3))
        .rounded(look.length(token::RADIUS_MD))
        .border(look.length(token::BORDER_WIDTH))
        .border_color(look.color(token::BORDER_DEFAULT))
        .bg(ink.opacity(0.08))
        .text_color(ink)
        .text_size(look.length(token::TEXT_XS))
        .line_height(look.length(token::LEADING_XS))
        .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
        .child(glyph(look, icon, Size::Small, look.color(token::FG_MUTED)))
        .child(SharedString::from(said.to_string()));
    if on {
        button.cursor_pointer().hover(move |style| style.bg(lit).border_color(edge)).active(move |style| style.bg(sunk))
    } else {
        button.opacity(0.5)
    }
}

/// A ghost icon button (`Button variant="ghost" size="sm" iconOnly`).
pub(super) fn icon_button(look: &Look, id: impl Into<gpui::ElementId>, icon: &'static str, said: SharedString) -> gpui::Stateful<gpui::Div> {
    let ground = look.color(token::BG_HOVER);
    div()
        .id(id)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .size(look.length(token::H_CONTROL_SM))
        .rounded(look.length(token::RADIUS_MD))
        .cursor_pointer()
        .hover(move |style| style.bg(ground))
        .tooltip(tip(said))
        .child(glyph(look, icon, Size::Small, look.color(token::FG_MUTED)))
}

/// A glyph that names itself on hover (`Mark`), in its tone's hue.
pub(super) fn mark(look: &Look, id: String, icon: &'static str, said: &'static str, tone: Option<Tone>) -> AnyElement {
    let ink = tone.map_or(look.color(token::FG_MUTED), |tone| look.color(tone.hue()));
    labelled(div().id(SharedString::from(id)).flex_none().tooltip(tip(said)).child(glyph(look, icon, Size::Small, ink)), Role::Image, said).into_any_element()
}

/// A plate (`armada-pr-plate`): a hue-tinted frame round a column.
fn plate(look: &Look, tone: Tone) -> gpui::Div {
    let hue = look.color(tone.hue());
    div()
        .flex()
        .flex_col()
        .gap(look.length(token::SPACE_2))
        .p(look.length(token::SPACE_3))
        .border(look.length(token::BORDER_WIDTH) * 2.)
        .border_color(look.color(token::BORDER_SUBTLE).blend(hue.opacity(0.4)))
        .rounded(look.length(token::RADIUS_MD))
        .bg(look.color(token::BG_RAISED).blend(hue.opacity(0.05)))
}

fn eyebrow(look: &Look) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_2))
        .text_size(look.length(token::TEXT_2XS))
        .line_height(look.length(token::LEADING_2XS))
        .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
        .text_color(look.color(token::FG_MUTED))
}

/// Shapes in the places of the lines while the read is out (`SkeletonText`).
pub(super) fn stand_ins(look: &Look, key: &str, widths: &[f32]) -> AnyElement {
    let ground = look.color(token::FG_DEFAULT).opacity(0.07);
    div()
        .flex()
        .flex_col()
        .gap(look.length(token::SPACE_2))
        .children(widths.iter().enumerate().map(|(at, width)| {
            div()
                .h(look.length(token::LEADING_SM) - look.length(token::SPACE_1))
                .w(gpui::relative(*width))
                .rounded(look.length(token::RADIUS_SM))
                .bg(ground)
                .with_animation(SharedString::from(format!("{key}-{at}")), Animation::new(std::time::Duration::from_millis(1400)).repeat().with_easing(gpui::pulsating_between(0.5, 1.)), |shape, at| shape.opacity(at))
        }))
        .into_any_element()
}

/// `+a −d` in the diff's hues (`DiffSize`).
pub(super) fn diff_size(look: &Look, id: impl Into<SharedString>, added: u64, removed: u64) -> gpui::Stateful<gpui::Div> {
    div()
        .id(gpui::ElementId::Name(id.into()))
        .flex_none()
        .flex()
        .gap(look.length(token::SPACE_1))
        .font_family(mono(look))
        .text_size(look.length(token::TEXT_XS))
        .tooltip(tip("Lines added and removed"))
        .child(div().text_color(look.color(token::DIFF_ADD_FG)).child(SharedString::from(format!("+{added}"))))
        .child(div().text_color(look.color(token::DIFF_DEL_FG)).child(SharedString::from(format!("\u{2212}{removed}"))))
}

/// A card's head band: what it is, who said it, when, and the act at its end (`CommentHead`).
fn card_head(look: &Look, lead: Option<AnyElement>, who: Option<String>, bot: bool, ago: Option<String>, act: Option<AnyElement>) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_2))
        .px(look.length(token::SPACE_3))
        .py(look.length(token::SPACE_2))
        .bg(look.color(token::BG_OVERLAY))
        .text_size(look.length(token::TEXT_XS))
        .line_height(look.length(token::LEADING_XS))
        .text_color(look.color(token::FG_MUTED))
        .children(lead)
        .children(who.map(|who| div().font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).text_color(look.color(if bot { token::FG_MUTED } else { token::FG_DEFAULT })).child(SharedString::from(who))))
        .children(ago.map(|ago| div().child(SharedString::from(ago))))
        .child(div().flex_1())
        .children(act)
}

/// A description with the HTML comments a template leaves taken out.
fn strip_comments(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("<!--") {
        out.push_str(&rest[..start]);
        rest = rest[start..].find("-->").map_or("", |end| &rest[start + end + 3..]);
    }
    out.push_str(rest);
    out
}

/// The comment box's least and most rows: one while it is folded, three to eight once it takes the keys.
const FOLDED_ROWS: (usize, usize) = (1, 1);
const GROWN_ROWS: (usize, usize) = (3, 8);

impl JobView {
    /// A pull request's row was pressed: its tab opens and reads the page, or comes forward as it was left where it is open.
    pub(super) fn open_pull(&mut self, pull: Pull, window: &mut Window, cx: &mut Context<Self>) {
        if self.front_pull(&pull_tab_id(&pull), window, cx) {
            return;
        }
        let key = PullPanel::kept_key(&pull);
        let kept = self.draft_words(&key);
        // The box is one row until it takes the keys or holds words, and folds back when it loses them empty.
        let (low, high) = if kept.is_empty() { FOLDED_ROWS } else { GROWN_ROWS };
        // Focus and Blur reach the box only in an active window: one in the back folds it, as leaving it does.
        let say = cx.new(|cx| TextareaState::new(window, cx).auto_grow(low, high));
        say.update(cx, |say, cx| say.set_value(kept, window, cx));
        let composing = std::rc::Rc::new(std::cell::Cell::new(false));
        let held = composing.clone();
        let typing = cx.subscribe_in(&say, window, move |this, say, event: &InputEvent, _, cx| {
            let rows = match event {
                InputEvent::Change => {
                    let text = say.read(cx).value().to_string();
                    this.keep_words(&key, &text, cx);
                    (text.is_empty() && !held.get()).then_some(FOLDED_ROWS)
                }
                InputEvent::Focus => {
                    held.set(true);
                    Some(GROWN_ROWS)
                }
                InputEvent::Blur => {
                    held.set(false);
                    say.read(cx).value().is_empty().then_some(FOLDED_ROWS)
                }
                _ => None,
            };
            if let Some((low, high)) = rows {
                say.update(cx, |say, cx| say.set_auto_grow(low, high, cx));
            }
            cx.notify();
        });
        let panel = PullPanel {
            pull,
            tab: PullTab::Overview,
            page: None,
            read_as: None,
            _rereading: None,
            say,
            composing,
            write: PullRequestWriteKind::Comment,
            writing: false,
            write_said: None,
            sent_back: false,
            evaluated: HashSet::new(),
            copied: false,
            current: None,
            land: None,
            reach_open: HashSet::new(),
            previews: HashSet::new(),
            search: super::pr_search::FilesSearch::new(window, cx),
            files_focus: cx.focus_handle().tab_stop(true),
            files_at: None,
            folded: HashSet::new(),
            shut: HashSet::new(),
            list_beside: std::cell::Cell::new(false),
            list_open: false,
            files_focused: std::cell::Cell::new(false),
            files_scroll: ScrollHandle::new(),
            scroll: ScrollHandle::new(),
            sections: ScrollHandle::new(),
            placed: Default::default(),
            note_boxes: Vec::new(),
            thread_boxes: Vec::new(),
            notes_resolved: false,
            queue_open: false,
            queue_at: std::rc::Rc::new(std::cell::Cell::new(None)),
            notes_open: false,
            notes_at: 0,
            notes_scroll: ScrollHandle::new(),
            draft: pr_draft::DraftPane::default(),
            note: None,
            _noting: None,
            noted: false,
            commit: None,
            from_story: false,
            since: None,
            since_shown: false,
            marking: false,
            tools: Default::default(),
            _typing: typing,
            _copied: None,
        };
        self.open_pull_panel(panel, window, cx);
        self.read_pull_page(window, cx);
        if self.fleet.is_some() {
            let at = self.held_pull_at();
            let again = cx.spawn_in(window, async move |this, cx| loop {
                cx.background_executor().timer(REREAD).await;
                if this.update_in(cx, |this, window, cx| this.with_pull(at.clone(), |this| this.read_pull_page(window, cx))).is_err() {
                    break;
                }
            });
            if let Some(panel) = self.pull_panel_mut() {
                panel._rereading = Some(again);
            }
        }
    }

    /// The held row moved under an open pull request, as it does when a draft goes ready for review or the
    /// forge's verdict changes: its page is asked for again, since the forge changes it too.
    pub(super) fn pull_row_sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for at in self.pull_tabs() {
            self.with_pull(Some(at), |this| this.pull_row_moved(window, cx));
        }
    }

    fn pull_row_moved(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.pull_panel().filter(|panel| panel.pull.held()) else { return };
        let now = self.held_row(&panel.pull, cx);
        if panel.read_as.as_ref().is_some_and(|was| super::pulls::row_moved(was, &now)) {
            self.read_pull_page(window, cx);
        }
    }

    /// `GET /pull_request_details/:repository/:number`, on mock data the scenario's page.
    fn read_pull_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.pull_panel() else { return };
        let pull = panel.pull.clone();
        let row = self.held_row(&pull, cx);
        if let Some(panel) = self.pull_panel_mut() {
            panel.read_as = Some(row);
        }
        let Some(manifest) = pull.manifest.clone() else {
            if let Some(panel) = self.pull_panel_mut() {
                panel.page = Some(Err("This Job has no repository".into()));
            }
            return;
        };
        let number = pull.number;
        if self.fleet.is_none() {
            let page = crate::data_source::get().pull_page(&format!("{manifest}#{number}")).ok_or_else(|| "The forge did not answer for this pull request".to_string());
            if let Some(panel) = self.pull_panel_mut() {
                panel.page = Some(page);
            }
            self.want_pull_patches(window, cx);
            self.want_pull_reach(window, cx);
            self.want_pull_notes(window, cx);
            self.want_pull_since(window, cx);
            cx.notify();
            return;
        }
        self.get(
            format!("/pull_request_details/{}/{number}", super::wire::encoded(&manifest)),
            window,
            cx,
            Box::new(move |this, answer, window, cx| {
                let read = answer.and_then(|bytes| ipc::decode::<PullRequestPage>("PullRequestPage", &bytes).map_err(|why| why.to_string()));
                if let Some(panel) = this.pull_panel_mut().filter(|panel| panel.pull.number == number) {
                    // A read again that fails leaves the page it read before.
                    if read.is_ok() || !matches!(panel.page, Some(Ok(_))) {
                        panel.page = Some(read);
                    }
                }
                this.want_pull_patches(window, cx);
                this.want_pull_reach(window, cx);
                this.want_pull_notes(window, cx);
                this.want_pull_since(window, cx);
                cx.notify();
            }),
        );
    }

    /// The pull request as the Job's record holds it now, or as it was pressed where the record lets it go,
    /// with its Checks from the forge's read of its page once read: the ledger's row can be stale.
    fn live_pull(&self, pressed: &Pull, cx: &gpui::App) -> Pull {
        let page = self.pull_panel().filter(|panel| panel.pull.number == pressed.number).and_then(|panel| panel.page());
        super::pulls::with_page_read(self.held_row(pressed, cx), page)
    }

    /// The pull request as the Job's record holds it now, or as it was pressed where none does.
    fn held_row(&self, pressed: &Pull, cx: &gpui::App) -> Pull {
        if !pressed.held() {
            return pressed.clone();
        }
        let job = self.shown.clone().map(|id| id.to_string()).unwrap_or_default();
        self.pulls_of(&job, cx).into_iter().find(|one| one.number == pressed.number && one.job == pressed.job).unwrap_or_else(|| pressed.clone())
    }

    /// A commit pressed in Commits: Files opens on the files it changed alone, read from Fleet.
    pub(super) fn show_commit(&mut self, sha: String, headline: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.pull_panel_mut() else { return };
        panel.commit = Some(CommitShown { sha, headline, files: None });
        (panel.files_at, panel.current) = (None, None);
        self.pull_tab(PullTab::Files, window, cx);
        self.want_pull_patches(window, cx);
    }

    /// Show all: Files goes back to every file of the pull request.
    fn show_all_files(&mut self, cx: &mut Context<Self>) {
        let Some(panel) = self.pull_panel_mut() else { return };
        panel.commit = None;
        (panel.files_at, panel.current) = (None, None);
        panel.scroll.set_offset(point(px(0.), px(0.)));
        cx.notify();
    }

    /// Files, with the commit it is narrowed to and Show all over it where one was pressed in Commits.
    fn pull_files_shown(&self, panel: &PullPanel, page: &PullRequestPage, tree_inside: bool, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let Some(commit) = panel.commit.as_ref() else { return self.pull_files(panel, page, tree_inside, look, cx) };
        let short: String = commit.sha.chars().take(7).collect();
        let read = panel.shown_patches_key().and_then(|key| self.panes.patches.get(&key));
        let body: Option<AnyElement> = match (read, commit.files.as_ref()) {
            (Some(Err(why)), _) => Some(div().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_MUTED)).child(SharedString::from(why.clone())).into_any_element()),
            (_, Some(files)) => self.pull_files(panel, files, tree_inside, look, cx),
            _ => Some(stand_ins(look, "pull-commit-reading", &[0.9, 0.7, 0.8])),
        };
        let bar = div()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .min_w_0()
            .text_size(look.length(token::TEXT_XS))
            .text_color(look.color(token::FG_MUTED))
            .child(div().flex_none().child("Files in"))
            .child(div().flex_none().font_family(mono(look)).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(short)))
            .child(div().flex_1().min_w_0().truncate().text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(commit.headline.clone())))
            .child(labelled(
                small_button(look, "pull-files-all", "Show all", false, true).tooltip(tip("Every file the pull request changes")).on_click(cx.listener(|this, _, _, cx| this.show_all_files(cx))),
                Role::Button,
                "Show all",
            ))
            .children(panel.from_story.then(|| {
                labelled(
                    small_button(look, "pull-files-back", "Back to the Story", false, true).tooltip(tip("Closes the pull request and shows the Story")).on_click(cx.listener(|this, _, window, cx| {
                        this.close_pull(window, cx);
                        this.open_kind("story", cx);
                    })),
                    Role::Button,
                    "Back to the Story",
                )
            }));
        Some(div().flex().flex_col().gap(look.length(token::SPACE_3)).child(labelled(div().id("pull-files-commit").child(bar), Role::Group, format!("Files in {}", commit.headline))).children(body).into_any_element())
    }

    pub(super) fn pull_tab(&mut self, tab: PullTab, window: &mut Window, cx: &mut Context<Self>) {
        let entered = self.pull_panel_mut().map(|panel| {
            let entered = tab == PullTab::Files && panel.tab != PullTab::Files;
            panel.tab = tab;
            panel.queue_open = false;
            panel.scroll.set_offset(point(px(0.), px(0.)));
            entered
        });
        // His notes are read again on every entry to Files, since a Job resolves them while the panel is open.
        if entered == Some(true) {
            self.want_pull_notes(window, cx);
        }
        self.want_pull_since(window, cx);
        cx.notify();
    }

    /// The keys the panel takes before its box: `]` and `[` step the tabs where the box does not hold the keys.
    pub(super) fn pull_panel_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let key = event.keystroke.key.as_str();
        if !matches!(key, "[" | "]") || event.keystroke.modifiers.modified() {
            return false;
        }
        let Some(panel) = self.pull_panel() else { return false };
        if gpui::Focusable::focus_handle(panel.say.read(cx), cx).is_focused(window) || self.files_searching(window, cx) || self.thread_box_focused(window, cx) {
            return false;
        }
        let at = PullTab::ALL.iter().position(|one| *one == panel.tab).unwrap_or(0) as isize;
        let by = if key == "]" { 1 } else { -1 };
        let next = PullTab::ALL[(at + by).rem_euclid(PullTab::ALL.len() as isize) as usize];
        self.pull_tab(next, window, cx);
        true
    }

    /// Notify Job: the Job is told which checks failed (`Checks failed on #N: a, b`).
    fn notify_job(&mut self, pull: &Pull, window: &mut Window, cx: &mut Context<Self>) {
        let text = format!("Checks failed on #{}: {}", pull.number, pull.failing);
        self.send_to_job(pull.job.clone(), text, format!("ledger:pr:{}", pull.number), window, cx, |this, _, cx| {
            if let Some(panel) = this.pull_panel_mut() {
                panel.sent_back = true;
            }
            cx.notify();
        });
    }

    /// Send to Job: one comment handed to the Job that holds the pull request, nothing posted to the forge.
    #[allow(clippy::too_many_arguments)]
    fn evaluate(&mut self, pull: &Pull, id: String, author: String, body: String, place: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let text = evaluate_message(pull.number, &id, &author, &body, place.as_deref());
        self.send_to_job(pull.job.clone(), text, format!("ledger:pr:{}", pull.number), window, cx, move |this, _, cx| {
            if let Some(panel) = this.pull_panel_mut() {
                panel.evaluated.insert(id);
            }
            cx.notify();
        });
    }

    /// Note for the Job: a box under the description's head, holding what was typed in it before.
    fn open_description_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.pull_panel() else { return };
        if let Some(open) = panel.note.clone() {
            open.update(cx, |area, cx| area.focus(window, cx));
            return;
        }
        let key = PullPanel::note_key(&panel.pull);
        let kept = self.draft_words(&key);
        let state = cx.new(|cx| TextareaState::new(window, cx).auto_grow(3, 8));
        state.update(cx, |state, cx| state.set_value(kept, window, cx));
        let typing = cx.subscribe_in(&state, window, move |this, state, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::Change) {
                let text = state.read(cx).value().to_string();
                this.keep_words(&key, &text, cx);
                cx.notify();
            }
        });
        if let Some(panel) = self.pull_panel_mut() {
            panel.note = Some(state.clone());
            panel._noting = Some(typing);
            panel.noted = false;
        }
        state.update(cx, |area, cx| area.focus(window, cx));
        cx.notify();
    }

    /// Cancel: the box goes, what was typed in it is forgotten, and the keys go back to the panel.
    fn cancel_description_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.pull_panel_mut() else { return };
        panel.note = None;
        panel._noting = None;
        let key = PullPanel::note_key(&panel.pull);
        self.keep_words(&key, "", cx);
        self.focus_pull_panel(window, cx);
        cx.notify();
    }

    /// The box that held the keys is gone: they go back to the panel, so its tab keys still work.
    pub(super) fn focus_pull_panel(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((focus, _)) = self.pull_panel_focus() {
            window.focus(&focus, cx);
        }
    }

    /// Send to the Job, or ⌘↩ in the box: the note goes to the Job that holds the pull request, which
    /// writes the description again. Nothing is posted to the forge.
    fn send_description_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.pull_panel() else { return };
        let Some(state) = panel.note.clone() else { return };
        let pull = panel.pull.clone();
        let typed = state.read(cx).value().to_string();
        if typed.trim().is_empty() || !pull.held() {
            return;
        }
        let key = PullPanel::note_key(&pull);
        let number = pull.number;
        self.send_to_job(pull.job.clone(), description_note_message(number, &typed), format!("ledger:pr:{number}"), window, cx, move |this, window, cx| {
            if let Some(panel) = this.pull_panel_mut().filter(|panel| panel.pull.number == number) {
                panel.note = None;
                panel._noting = None;
                panel.noted = true;
                this.focus_pull_panel(window, cx);
            }
            this.keep_words(&key, "", cx);
            cx.notify();
        });
    }

    pub(super) fn send_to_job(&mut self, job: String, text: String, row: String, window: &mut Window, cx: &mut Context<Self>, sent: impl FnOnce(&mut JobView, &mut Window, &mut Context<JobView>) + 'static) {
        let body = ipc::encode(&ipc::SendSessionMessageBody {
            message: ipc::SendSessionMessage { session_id: ipc::SessionId::carried(job), text, attachments: Vec::new(), mentions: Vec::new(), sketches: Vec::new() },
            aim: None,
            on_screen: None,
        });
        self.post(
            "/sessions/message".into(),
            body,
            window,
            cx,
            Box::new(move |this, answer, window, cx| match answer {
                Ok(_) => sent(this, window, cx),
                Err(why) => {
                    if let Some(page) = this.shown.clone().and_then(|job| this.pages.get_mut(&job)) {
                        page.cards.said.insert(row, why.into());
                    }
                    cx.notify();
                }
            }),
        );
    }

    /// The comment box sends: a comment, an approval or a request for changes, posted to the forge
    /// (`POST /pull_request_writes/:repository`). Fleet's answer is the page read again; a refusal
    /// stands under the box and the words stay.
    fn write_pull(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.pull_panel() else { return };
        let text = panel.say.read(cx).value().to_string();
        if panel.writing || !may_write(panel.write, &text) {
            return;
        }
        let pull = panel.pull.clone();
        let kind = panel.write;
        let Some(manifest) = pull.manifest.clone() else { return };
        if let Some(panel) = self.pull_panel_mut() {
            panel.writing = true;
            panel.write_said = None;
        }
        cx.notify();
        let body = ipc::encode(&ipc::WritePullRequest {
            pull_request: pull.number,
            kind,
            body: (!text.trim().is_empty()).then(|| text.clone()),
            comments: Vec::new(),
            commit: None,
            session_id: pull.held().then(|| ipc::SessionId::carried(pull.job.clone())),
        });
        let number = pull.number;
        let key = PullPanel::kept_key(&pull);
        self.post(
            format!("/pull_request_writes/{}", super::wire::encoded(&manifest)),
            body,
            window,
            cx,
            Box::new(move |this, answer, window, cx| {
                let Some(panel) = this.pull_panel_mut().filter(|panel| panel.pull.number == number) else { return };
                panel.writing = false;
                match answer {
                    Ok(bytes) => {
                        if let Ok(page) = ipc::decode::<PullRequestPage>("PullRequestPage", &bytes) {
                            panel.page = Some(Ok(page));
                        }
                        let say = panel.say.clone();
                        say.update(cx, |say, cx| say.set_value("", window, cx));
                        this.keep_words(&key, "", cx);
                    }
                    Err(why) => panel.write_said = Some(why.into()),
                }
                cx.notify();
            }),
        );
    }

    fn pull_copied(&mut self, cx: &mut Context<Self>) {
        let at = self.held_pull_at();
        let wait = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(std::time::Duration::from_secs(2)).await;
            let _ = this.update(cx, |this, cx| {
                this.with_pull(at, |this| {
                    if let Some(panel) = this.pull_panel_mut() {
                        panel.copied = false;
                    }
                });
                cx.notify();
            });
        });
        if let Some(panel) = self.pull_panel_mut() {
            panel.copied = true;
            panel._copied = Some(wait);
        }
        cx.notify();
    }
}

impl JobView {
    /// The panel as the body of its tab: the way back as its first line where it was opened from an issue; the head; the strip of where it stands and his notes, in one place on every tab; then the body and
    /// comment box, and the file list beside them on Files where the pane has the room. The plates stand inside the
    /// body on every tab but Files, at every width, where Classic stands them off the leading edge.
    pub(super) fn render_pull_panel(&self, width: Pixels, cx: &Context<Self>) -> Option<AnyElement> {
        let (focus, panel) = self.pull_panel_focus()?;
        let at = self.held_pull_at()?;
        let look = cx.look();
        let look = &look;
        let pull = self.live_pull(&panel.pull, cx);
        let title: SharedString = format!("Pull request #{}", pull.number).into();
        let first = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_3))
            .px(look.length(token::SPACE_4))
            .py(look.length(token::SPACE_2))
            .border_b(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_DEFAULT));
        // Opened from an issue, the way back stands in the first line (`Sheet` back).
        let back = self.panel_came_from().cloned().map(|issue| {
            let said = format!("Back to {}", issue.label());
            let (ground, ink, muted) = (look.color(token::BG_HOVER), look.color(token::FG_DEFAULT), look.color(token::FG_MUTED));
            labelled(
                div()
                    .id("pull-panel-back")
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_1))
                    .h(look.length(token::H_CONTROL_SM))
                    .pl(look.length(token::SPACE_2))
                    .pr(look.length(token::SPACE_3))
                    .rounded(look.length(token::RADIUS_MD))
                    .text_size(look.length(token::TEXT_XS))
                    .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                    .text_color(muted)
                    .cursor_pointer()
                    .hover(move |style| style.bg(ground).text_color(ink))
                    .tooltip(tip(said.clone()))
                    .child(glyph(look, "chevron-left", Size::Small, muted))
                    .child(SharedString::from(said.clone()))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.close_pull(window, cx);
                        this.open_issue(issue.clone(), window, cx);
                    })),
                Role::Button,
                said,
            )
        });
        // The repository is a chip under the title, so the first line stands only for the way back.
        let first = back.map(|back| first.child(back));
        let margin = look.length(token::SPACE_4);
        let wide = look.length(token::W_DIALOG_WIDE);
        let aside_w = px(336.);
        let files_beside = panel.tab == PullTab::Files && panel.files_page().is_some_and(|page| !page.files.is_empty()) && width >= wide + aside_w + margin;
        panel.list_beside.set(files_beside);
        let (head, body) = self.pull_body(panel, &pull, panel.tab == PullTab::Overview, !files_beside, look, cx);
        let foot = self.pull_composer(panel, look, cx);
        let standing = self.pull_standing(panel, &pull, look, cx);
        // Files' list stands under the head at the left, and it and the files each scroll on their own.
        let beside: Option<AnyElement> = if files_beside { panel.files_page().map(|page| self.pull_file_list(panel, page, aside_w, look, cx)) } else { None };
        let under = div()
            .flex_1()
            .min_h_0()
            .flex()
            .items_stretch()
            .gap(look.length(token::SPACE_3))
            .children(beside.map(|list| div().flex_none().min_h_0().flex().py(look.length(token::SPACE_3)).pl(look.length(token::SPACE_3)).child(list)))
            .child(div().flex_1().min_w_0().min_h_0().flex().flex_col().child(body).child(foot));
        let sheet = labelled(
            div()
                .id("pull-panel")
                .track_focus(&focus)
                // A press or a key in this tab makes its pull request the one the acts work on, before the press lands.
                .capture_any_mouse_down({
                    let at = at.clone();
                    cx.listener(move |this, _, _, _| this.hold_pull(at.clone()))
                })
                .capture_key_down(cx.listener(move |this, event, window, cx| {
                    this.hold_pull(at.clone());
                    this.pull_key_down(event, window, cx);
                }))
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .flex_col()
                .overflow_hidden()
                .text_size(look.length(token::TEXT_SM))
                .line_height(look.length(token::LEADING_SM))
                .text_color(look.color(token::FG_DEFAULT))
                .children(first)
                .child(head)
                .children(standing)
                .child(under),
            Role::Region,
            title,
        );
        Some(div().size_full().flex().child(sheet).into_any_element())
    }

    /// Where the pull request stands (`standing`), with its place in the merge queue where it is in one.
    fn standing_of(&self, panel: &PullPanel, pull: &Pull, cx: &gpui::App) -> (SharedString, &'static str, Tone) {
        let at = self.place_of_open(pull, cx).and_then(|rows| rows.iter().find(|row| row.current).map(|row| row.place));
        standing(pull, at, panel.page().map(|page| page.review))
    }

    /// The strip under the head, on every tab: where it stands at the left, its glyph in its hue as the merge box
    /// once drew it, and his notes for the Job at the right, with the list of those off the diff opening under it.
    /// Each keeps its place on every tab, and the headline its place where there are no notes. Where the head's act
    /// already says where it stands (queued, merged, closed, auto-merge on), the strip leaves it out, and with no
    /// notes either, no strip is drawn.
    fn pull_standing(&self, panel: &PullPanel, pull: &Pull, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let (what, icon, tone) = self.standing_of(panel, pull, cx);
        let at = self.place_of_open(pull, cx).and_then(|rows| rows.iter().find(|row| row.current).map(|row| row.place));
        let said_by_head = act_of(pull, at).is_some_and(|act| act.which.is_none());
        let (notes, list) = self.notes_bar(panel, pull, look, cx).map_or((None, None), |(bar, list)| (Some(bar), list));
        if said_by_head && notes.is_none() {
            return None;
        }
        let hue = look.color(tone.hue());
        let ring = div()
            .id("pull-standing-mark")
            .flex_none()
            .size(look.length(token::H_CONTROL_SM))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(hue.opacity(0.16))
            .tooltip(tip(what.clone()))
            .child(glyph(look, icon, Size::Small, hue));
        let head = labelled(
            div().id("pull-standing-head").flex_1().min_w_0().truncate().text_size(look.length(token::TEXT_BASE)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).child(what.clone()),
            Role::Heading,
            what,
        );
        let (ring, head) = if said_by_head { (None, div().flex_1().into_any_element()) } else { (Some(ring), head.into_any_element()) };
        let row = div().flex().items_center().gap(look.length(token::SPACE_3)).h(look.length(token::H_CONTROL_LG)).children(ring).child(head).children(notes);
        Some(
            div()
                .id("pull-standing")
                .flex_none()
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_2))
                .px(look.length(token::SPACE_6))
                .py(look.length(token::SPACE_2))
                .border_b(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_DEFAULT))
                .child(row)
                .children(list.map(|list| div().pt(look.length(token::SPACE_2)).border_t(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_SUBTLE)).text_size(look.length(token::TEXT_XS)).child(list)))
                .into_any_element(),
        )
    }

    /// The column of plates (`PullRequestPlates`): the merge box with its facts and its reviewers under them,
    /// and the failing checks. Where it stands is the strip's, so the box does not say it again; the merge line opens
    /// from the head's queue button.
    fn pull_plates(&self, panel: &PullPanel, pull: &Pull, look: &Look, cx: &Context<Self>) -> AnyElement {
        let page = panel.page();
        let place = self.place_of_open(pull, cx);
        let at = place.as_ref().and_then(|rows| rows.iter().find(|row| row.current)).map(|row| row.place);
        let (what, _, tone) = standing(pull, at, page.map(|page| page.review));
        let failing: Vec<String> = if pull.checks == PullChecks::Failed && !pull.ended() {
            pull.failing.split(',').map(|one| one.trim().to_string()).filter(|one| !one.is_empty()).collect()
        } else {
            Vec::new()
        };
        // One row of chips, each a fact in its state's hue; the failing checks are named on their own plate.
        let chips: Vec<AnyElement> = status_chips(pull, page, what.as_ref())
            .into_iter()
            .map(|(key, icon, said, hue)| {
                let hue = look.color(hue);
                labelled(
                    div()
                        .id(SharedString::from(format!("pull-fact:{key}")))
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(look.length(token::SPACE_1))
                        .h(look.length(token::H_CONTROL_SM))
                        .px(look.length(token::SPACE_2))
                        .rounded_full()
                        .border(look.length(token::BORDER_WIDTH))
                        .border_color(hue.opacity(0.5))
                        .bg(hue.opacity(0.14))
                        .text_color(hue)
                        .text_size(look.length(token::TEXT_XS))
                        .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                        .whitespace_nowrap()
                        .child(glyph(look, icon, Size::Small, hue))
                        .child(said),
                    Role::ListItem,
                    said,
                )
                .into_any_element()
            })
            .collect();
        let facts = (!chips.is_empty()).then(|| labelled(div().id("pull-facts").flex().flex_wrap().items_center().gap(look.length(token::SPACE_2)).children(chips), Role::List, "Facts"));
        let reviewers = self.pull_reviewers(panel, look, cx);
        let status = (facts.is_some() || reviewers.is_some()).then(|| labelled(plate(look, tone).id("pull-status").children(facts).children(reviewers), Role::Region, "Status").into_any_element());
        let failing_plate = (!failing.is_empty()).then(|| {
            let sent = panel.sent_back;
            let held = pull.clone();
            let word = if sent { "Notified" } else { "Notify Job" };
            let notify = pull.held().then(|| labelled(
                small_button(look, "pull-notify", word, true, !sent)
                    .tooltip(tip("Tells the Job which checks failed"))
                    .when(!sent, |button| button.on_click(cx.listener(move |this, _, window, cx| this.notify_job(&held, window, cx)))),
                Role::Button,
                word,
            ));
            labelled(
                plate(look, Tone::Failed)
                    .id("pull-failing")
                    .child(eyebrow(look).child(glyph(look, "circle-x", Size::Small, look.color(Tone::Failed.hue()))).child("Failing checks"))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(look.length(token::SPACE_1))
                            .children(failing.iter().map(|name| div().font_family(mono(look)).text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).child(SharedString::from(name.clone())))),
                    )
                    .child(div().flex().children(notify)),
                Role::Region,
                "Failing checks",
            )
            .into_any_element()
        });
        div().flex().flex_col().gap(look.length(token::SPACE_3)).min_w_0().children(status).children(failing_plate).into_any_element()
    }

    /// The merge lines the open pull request is read against: the mock's in a walk, else Fleet's.
    fn place_of_open(&self, pull: &Pull, cx: &gpui::App) -> Option<Vec<PlaceRow>> {
        if let Some(lines) = crate::data_source::get().merge_lines() {
            return place_of(&lines, pull);
        }
        place_of(self.fleet.as_ref()?.read(cx).held().merge_lines.as_deref()?, pull)
    }

    /// Who the merge line says the pull request was registered to, where its page names nobody.
    fn owner_in_lines(&self, pull: &Pull, cx: &gpui::App) -> Option<ipc::PullRequestOwner> {
        let find = |lines: &[ipc::MergeLineView]| lines.iter().flat_map(|line| &line.pulls).find(|view| view.pull.url == pull.address || (view.pull.number == pull.number && view.pull.branch == pull.branch)).and_then(|view| view.pull.owner.clone());
        if let Some(lines) = crate::data_source::get().merge_lines() {
            return find(&lines);
        }
        find(self.fleet.as_ref()?.read(cx).held().merge_lines.as_deref()?)
    }

    /// The queue the pull request is in (`MergeLinePlace`), as a card hanging from the head's queue button: place,
    /// mark, then number and title, which open it on the forge. **No count**: the rows are the answer. Its own row
    /// takes the selected fill; the others are set back. A press outside it, Esc or the button shuts it.
    fn place_card(&self, from: Bounds<Pixels>, rows: Vec<PlaceRow>, look: &Look, cx: &Context<Self>) -> AnyElement {
        let muted = look.color(token::FG_MUTED);
        let items: Vec<AnyElement> = rows
            .into_iter()
            .map(|row| {
                let (icon, hue, pulsing) = queue_mark(row.state);
                let hue = look.color(hue);
                let says = crate::merge_strip::words::queue_reading(row.state).says;
                let mark = div().id(SharedString::from(format!("place-mark:{}", row.number))).flex_none().w(look.length(token::SPACE_4)).flex().justify_center().tooltip(tip(says)).child(glyph(look, icon, Size::Small, hue));
                let mark = if pulsing {
                    mark.with_animation(SharedString::from(format!("place-pulse:{}", row.number)), Animation::new(std::time::Duration::from_millis(1400)).repeat().with_easing(gpui::pulsating_between(0.5, 1.)), |mark, at| mark.opacity(at)).into_any_element()
                } else {
                    mark.into_any_element()
                };
                let (border, ground) = if row.current {
                    (look.color(token::ACCENT), look.color(token::ACCENT_MUTED))
                } else {
                    (look.color(token::BORDER_SUBTLE).blend(hue.opacity(0.4)), look.color(token::BG_RAISED).blend(hue.opacity(0.05)))
                };
                let set_back = (!row.current).then_some(muted);
                let strong = look.color(token::FG_DEFAULT);
                let pointed = look.color(token::BG_RAISED).blend(hue.opacity(0.1));
                let url = row.url.clone();
                let name = format!("{}, {says}", row.title);
                labelled(
                    div()
                        .id(SharedString::from(format!("place-row:{}", row.number)))
                        .flex()
                        .items_center()
                        .gap(look.length(token::SPACE_3))
                        .min_w_0()
                        .px(look.length(token::SPACE_3))
                        .py(look.length(token::SPACE_2))
                        .border(look.length(token::BORDER_WIDTH) * 2.)
                        .border_color(border)
                        .rounded(look.length(token::RADIUS_MD))
                        .bg(ground)
                        .text_size(look.length(token::TEXT_SM))
                        .line_height(look.length(token::LEADING_SM))
                        .text_color(set_back.unwrap_or(look.color(token::FG_DEFAULT)))
                        .cursor_pointer()
                        .when(!row.current, |tile| tile.hover(move |style| style.text_color(strong).bg(pointed)))
                        .on_click(cx.listener(move |_, _, _, cx| cx.open_url(&url)))
                        .child(
                            div()
                                .id(SharedString::from(format!("place-at:{}", row.number)))
                                .flex_none()
                                .w(look.length(token::SPACE_4))
                                .flex()
                                .justify_end()
                                .font_family(mono(look))
                                .text_size(look.length(token::TEXT_XS))
                                .text_color(muted)
                                .tooltip(tip("Place in the merge queue"))
                                .child(SharedString::from(row.place.to_string())),
                        )
                        .child(mark)
                        .child(div().flex_none().font_family(mono(look)).text_size(look.length(token::TEXT_XS)).text_color(set_back.unwrap_or(look.color(token::ACCENT))).child(SharedString::from(format!("#{}", row.number))))
                        .child(div().flex_1().min_w_0().truncate().child(SharedString::from(row.title.clone()))),
                    Role::ListItem,
                    name,
                )
                .into_any_element()
            })
            .collect();
        let card = crate::titlebar::parts::card(look)
            .id("pull-place-card")
            .w(look.length(token::W_DIALOG))
            .gap(look.length(token::SPACE_2))
            .p(look.length(token::SPACE_3))
            .text_size(look.length(token::TEXT_SM))
            .occlude()
            // A press elsewhere shuts it; one on the button itself is the button's own toggle.
            .on_mouse_down_out(cx.listener(|this, event: &gpui::MouseDownEvent, _, cx| {
                let over_button = this.pull_panel().and_then(|panel| panel.queue_at.get()).is_some_and(|button| button.contains(&event.position));
                if !over_button {
                    this.shut_queue_card(cx);
                }
            }))
            .child(eyebrow(look).child(glyph(look, "git-merge", Size::Small, muted)).child("Merge line"))
            .child(labelled(div().id("pull-place-queue").flex().flex_col().gap(look.length(token::SPACE_2)).max_h(look.length(token::SPACE_12) * 8.).overflow_y_scroll().children(items), Role::List, "Merge queue"));
        deferred(
            anchored()
                .position(point(from.right(), from.bottom() + look.length(token::SPACE_1)))
                .anchor(Anchor::TopRight)
                .snap_to_window_with_margin(look.length(token::SPACE_1))
                .child(labelled(card, Role::Region, "Merge line")),
        )
        .with_priority(1)
        .into_any_element()
    }

    /// The queue button was pressed: the merge line opens as a card under it, or goes.
    fn toggle_queue_card(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.pull_panel_mut() else { return };
        panel.queue_open = !panel.queue_open;
        if panel.queue_open {
            self.focus_pull_panel(window, cx);
        }
        cx.notify();
    }

    /// Shuts the merge line's card. Whether it was open, so Esc leaves the panel alone when it was not.
    pub(super) fn shut_queue_card(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(panel) = self.pull_panel_mut().filter(|panel| panel.queue_open) else { return false };
        panel.queue_open = false;
        cx.notify();
        true
    }

    /// Reviewers in the merge box, under its chips: To talk to, a row a team, then Approved (`pr_reviewers`).
    fn pull_reviewers(&self, panel: &PullPanel, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        self.reviewer_rows(&panel.page()?.reviewers, look, cx)
    }
}

impl JobView {
    /// The head, which stays put on every tab: what Fleet refused, the title, its meta row, its acts and the
    /// tab strip, a hairline under it. Then the body that scrolls under it: the plates and the tab shown.
    #[allow(clippy::too_many_arguments)]
    fn pull_body(&self, panel: &PullPanel, pull: &Pull, plates_inside: bool, tree_inside: bool, look: &Look, cx: &Context<Self>) -> (AnyElement, AnyElement) {
        let page = panel.page();
        let number = pull.number;
        let refused = self
            .shown
            .as_ref()
            .and_then(|job| self.pages.get(job))
            .and_then(|page| page.cards.said.get(&format!("ledger:pr:{number}")).cloned())
            .map(|why| super::acts::refusal(look, &format!("pull-panel:{number}"), why));
        // The second line's chips: the repository, the branch and its base, who opened it and when, and its size.
        let chip = |id: &'static str, said: &'static str, icon: Option<&'static str>| {
            div()
                .id(id)
                .flex_none()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_1))
                .h(look.length(token::H_CONTROL_SM))
                .px(look.length(token::SPACE_2))
                .rounded(look.length(token::RADIUS_SM))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .bg(look.color(token::BG_SUNKEN))
                .text_size(look.length(token::TEXT_XS))
                .text_color(look.color(token::FG_MUTED))
                .whitespace_nowrap()
                .tooltip(tip(said))
                .children(icon.map(|icon| glyph(look, icon, Size::Small, look.color(token::FG_SUBTLE))))
        };
        let repository = pull.manifest.clone().map(|name| labelled(chip("pull-repository", "Repository", Some("folder-git-2")).font_family(mono(look)).child(SharedString::from(name.clone())), Role::Label, name));
        let branch_words = match page {
            Some(page) if !page.base.is_empty() => format!("{} \u{2192} {}", pull.branch, page.base),
            _ => pull.branch.clone(),
        };
        // One no Job holds has no branch name: the forge's page carries the base and not the head's name.
        let branch = (!pull.branch.is_empty()).then(|| {
            let said = if page.is_some() { "Branch and the branch it merges into" } else { "Branch" };
            labelled(chip("pull-branch", said, Some("git-branch")).font_family(mono(look)).child(SharedString::from(branch_words.clone())), Role::Label, branch_words)
        });
        let now = Local::now();
        let author = page.and_then(|page| page.author.clone());
        let opened = page.and_then(|page| page.created_at.as_deref()).and_then(|at| age(at, now));
        let by = match (author, opened) {
            (Some(author), Some(ago)) => Some(format!("{author} \u{b7} {ago}")),
            (Some(author), None) => Some(author),
            (None, Some(ago)) => Some(ago),
            (None, None) => None,
        };
        let by = by.map(|words| labelled(chip("pull-opened", "Opened by, and when", None).child(SharedString::from(words.clone())), Role::Label, words));
        let size = page.map(|page| diff_size(look, "pull-size", page.additions, page.deletions));
        let owner = page.and_then(|page| page.owner.clone()).or_else(|| self.owner_in_lines(pull, cx)).map(|owner| owner_chip(&owner, look));
        let meta = div().flex().flex_wrap().items_center().gap(look.length(token::SPACE_2)).min_w_0().children(repository).children(branch).children(by).children(size).children(owner);
        let acts = self.pull_acts(panel, pull, look, cx);
        let number_said: SharedString = format!("#{number}").into();
        let title = div()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .min_w_0()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_2))
                    // One line, cut with an ellipsis where it does not fit; the tooltip and the name hold it whole.
                    .child(labelled(
                        div()
                            .id("pull-title")
                            .min_w_0()
                            .truncate()
                            .text_size(look.length(token::TEXT_LG))
                            .line_height(look.length(token::LEADING_LG))
                            .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                            .tooltip(tip(pull.title.clone()))
                            .child(SharedString::from(pull.title.clone())),
                        Role::Heading,
                        pull.title.clone(),
                    ))
                    .child(div().flex_none().font_family(mono(look)).text_size(look.length(token::TEXT_SM)).text_color(look.color(token::FG_MUTED)).child(number_said)),
            )
            .child(acts);
        let plates = plates_inside.then(|| self.pull_plates(panel, pull, look, cx));
        let (strip, tabs) = match &panel.page {
            None => (None, Some(labelled(div().id("pull-reading").child(stand_ins(look, "pull-reading", &[1.0, 0.85, 0.6, 0.9, 0.4])), Role::Status, format!("Reading pull request #{number}")).into_any_element())),
            Some(Err(said)) => (None, Some(labelled(div().id("pull-page-said").text_size(look.length(token::TEXT_SM)).text_color(look.color(token::FG_MUTED)).child(SharedString::from(said.clone())), Role::Alert, said.clone()).into_any_element())),
            Some(Ok(page)) => (Some(self.pull_strip(panel, page, look, cx)), self.pull_shown(panel, pull, page, tree_inside, look, cx)),
        };
        let column = div()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_3))
            .min_w_0()
            .children(plates)
            .children(self.notes_resolved_toggle(panel, look, cx))
            .children(tabs);
        let head = div()
            .id("pull-head")
            .flex_none()
            .px(look.length(token::SPACE_6))
            .pt(look.length(token::SPACE_3))
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_2))
            .border_b(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_DEFAULT))
            .children(refused)
            .child(title)
            .child(meta)
            .children(strip)
            .into_any_element();
        let body = div()
            .id("pull-body")
            .track_scroll(&panel.scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(look.length(token::SPACE_6))
            .py(look.length(token::SPACE_4))
            .child(column)
            .into_any_element();
        (head, body)
    }

    /// The acts at the end of the title's line (`PullRequestActs`): the act that moves it on, drawn in the hue of
    /// where it stands, or where it stands once nothing is left to press, then Copy link and Open in browser.
    fn pull_acts(&self, panel: &PullPanel, pull: &Pull, look: &Look, cx: &Context<Self>) -> AnyElement {
        let pending = self.panes.pull_pending.get(&format!("{}#{}", pull.job, pull.number)).copied();
        let rows = pull.queued.then(|| self.place_of_open(pull, cx)).flatten();
        let at = rows.as_ref().and_then(|rows| rows.iter().find(|row| row.current).map(|row| row.place));
        let act = act_of(pull, at);
        // Where it is in a queue, its place opens the merge line under it; where it is in none, it is a word as before.
        let lined = act.as_ref().is_some_and(|act| act.which.is_none()) && rows.is_some();
        let card = (lined && panel.queue_open).then(|| panel.queue_at.get().zip(rows).map(|(from, rows)| self.place_card(from, rows, look, cx))).flatten();
        let act = act.map(|act| {
            let on = act.which.is_some() && pending.is_none();
            let spinning = act.which.is_some() && pending == act.which;
            let hue = look.color(act.hue);
            let lit = hue.opacity(0.28);
            let held = pull.clone();
            let word = act.word.clone();
            let button = div()
                .id("pull-act")
                .flex_none()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .h(look.length(token::H_CONTROL))
                .px(look.length(token::SPACE_3))
                .rounded(look.length(token::RADIUS_MD))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(hue)
                .bg(hue.opacity(0.16))
                .text_color(hue)
                .text_size(look.length(token::TEXT_SM))
                .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                .whitespace_nowrap()
                .tooltip(tip(if lined { format!("{}. Shows the merge line", act.said) } else { act.said.to_string() }))
                .child(glyph(look, act.icon, Size::Large, hue))
                .child(word.clone())
                .when(lined, |button| {
                    let from = panel.queue_at.clone();
                    button
                        .relative()
                        .cursor_pointer()
                        .hover(move |style| style.bg(lit))
                        .child(glyph(look, if panel.queue_open { "chevron-up" } else { "chevron-down" }, Size::Small, hue))
                        .child(gpui::canvas(move |bounds, _, _| from.set(Some(bounds)), |_, _, _, _| {}).absolute().top_0().left_0().size_full())
                        .on_click(cx.listener(|this, _, window, cx| this.toggle_queue_card(window, cx)))
                })
                .when(on, |button| button.cursor_pointer().hover(move |style| style.bg(lit)))
                .when(spinning, |button| button.relative().child(crate::parts::ring::ring_overlay(look, "pull-act-ring", look.length(token::RADIUS_MD), hue)))
                .when_some(act.which.filter(|_| on), |button, which| button.on_click(cx.listener(move |this, _, window, cx| this.press_pull(&held, which, format!("ledger:pr:{}", held.number), window, cx))));
            labelled(button, if act.which.is_some() || lined { Role::Button } else { Role::Status }, word)
        });
        let address = pull.address.clone();
        let copy = (!address.is_empty()).then(|| {
            let said: SharedString = if panel.copied { "Copied".into() } else { "Copy link".into() };
            let address = address.clone();
            labelled(
                icon_button(look, "pull-copy", if panel.copied { "check" } else { "link" }, said.clone()).on_click(cx.listener(move |this, _, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(address.clone()));
                    this.pull_copied(cx);
                })),
                Role::Button,
                said,
            )
        });
        let open = (!address.is_empty()).then(|| labelled(icon_button(look, "pull-open", "external-link", "Open in browser".into()).on_click(cx.listener(move |_, _, _, cx| cx.open_url(&address))), Role::Button, "Open in browser"));
        labelled(div().id("pull-acts").flex_none().flex().items_center().gap(look.length(token::SPACE_1)).children(act.map(|act| div().pr(look.length(token::SPACE_1)).child(act))).children(copy).children(open).children(card), Role::Group, "Acts").into_any_element()
    }

    /// The tab strip (`PullRequestTabs`), at the foot of the head: the head's hairline is its edge.
    fn pull_strip(&self, panel: &PullPanel, page: &PullRequestPage, look: &Look, cx: &Context<Self>) -> AnyElement {
        let accent = look.color(token::ACCENT);
        let strong = look.color(token::FG_DEFAULT);
        let comments = comment_count(page);
        let strip = div().id("pull-tabs").flex().children(PullTab::ALL.into_iter().map(|one| {
            let front = one == panel.tab;
            // Comments says how many it holds, as the forge's tab does.
            let count = (one == PullTab::Comments).then(|| {
                div()
                    .flex_none()
                    .px(look.length(token::SPACE_2))
                    .rounded_full()
                    .bg(look.color(token::BG_HOVER))
                    .text_size(look.length(token::TEXT_XS))
                    .line_height(look.length(token::LEADING_XS))
                    .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                    .text_color(look.color(token::FG_MUTED))
                    .child(SharedString::from(comments.to_string()))
            });
            let name = if one == PullTab::Comments { format!("Comments {comments}") } else { one.word().to_string() };
            labelled(
                div()
                    .id(SharedString::from(format!("pull-tab:{}", one.word())))
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_2))
                    .px(look.length(token::SPACE_3))
                    .py(look.length(token::SPACE_2))
                    .text_size(look.length(token::TEXT_SM))
                    .font_weight(FontWeight(look.number(if front { token::WEIGHT_HEADING } else { token::WEIGHT_MEDIUM })))
                    .text_color(if front { strong } else { look.color(token::FG_MUTED) })
                    .border_b(look.length(token::BORDER_WIDTH) * 2.)
                    .border_color(if front { accent } else { gpui::transparent_black() })
                    .cursor_pointer()
                    .hover(move |style| style.text_color(strong))
                    .tooltip(tip(format!("{} \u{b7} [ ]", one.word())))
                    .on_click(cx.listener(move |this, _, window, cx| this.pull_tab(one, window, cx)))
                    .child(one.word())
                    .children(count)
                    // A run going shows from every tab.
                    .children((one == PullTab::Review && panel.tools.going()).then(|| super::pr_tools::going_mark(look))),
                Role::Tab,
                name,
            )
        }));
        labelled(strip, Role::TabList, "Pull request").into_any_element()
    }

    /// The tab shown, under the head. Nothing to show, nothing drawn.
    fn pull_shown(&self, panel: &PullPanel, pull: &Pull, page: &PullRequestPage, tree_inside: bool, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let shown: Option<AnyElement> = match panel.tab {
            PullTab::Overview => self.pull_overview(panel, pull, page, look, cx),
            PullTab::Comments => self.pull_comments(panel, pull, page, look, cx),
            PullTab::Checks => pull_checks(page, look, cx),
            PullTab::Files => self.pull_files_shown(panel, page, tree_inside, look, cx),
            PullTab::Commits => pull_commits(page, look, cx),
            PullTab::Review => self.pull_review(panel, page, look, cx),
        };
        shown.map(|shown| labelled(div().id("pull-tab-panel").child(shown), Role::TabPanel, panel.tab.word()).into_any_element())
    }

    /// Overview: the description, or the draft of a new one in its place. Neither, nothing drawn. One a
    /// Job holds offers Note for the Job on the description's head.
    fn pull_overview(&self, panel: &PullPanel, pull: &Pull, page: &PullRequestPage, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let description = strip_comments(page.body.as_deref().unwrap_or(""));
        let card = if let Some(draft) = &page.draft {
            self.pull_draft_card(panel, page, draft, look, cx)
        } else if !description.trim().is_empty() {
            let lead = mark(look, "pull-description-mark".into(), "file-text", "Description", None);
            let act = pull.held().then(|| self.description_note_act(panel, look, cx));
            let under = panel.note.as_ref().map(|state| self.description_note_box(state, look, cx));
            self.pull_card_under("pull-description", Some(lead), page.author.clone(), false, page.created_at.as_deref(), act, under, &description, "Description".into(), look, Local::now(), cx)
        } else {
            return None;
        };
        Some(labelled(div().id("pull-overview").flex().flex_col().gap(look.length(token::SPACE_3)).child(card), Role::List, "Overview").into_any_element())
    }

    /// Comments: what was said and the threads on the diff with their file and line, in the order they
    /// were said. The threads stay in Files too. Nothing said, nothing drawn.
    fn pull_comments(&self, panel: &PullPanel, pull: &Pull, page: &PullRequestPage, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let said = comments_of(page);
        if said.is_empty() {
            return None;
        }
        let now = Local::now();
        let mut cards: Vec<AnyElement> = Vec::new();
        for one in said {
            match one {
                Said::Entry(entry) => {
                    let (id, author, bot, at, body, verdict) = match entry {
                        PullRequestEntry::Comment { id, author, bot, at, body, .. } => (id, author, *bot, at, body, None),
                        PullRequestEntry::Review { id, author, bot, at, body, verdict, .. } => (id, author, *bot, at, body, Some(*verdict)),
                    };
                    let lead = verdict.map(|verdict| {
                        let (icon, said, tone) = verdict_look(Some(verdict));
                        mark(look, format!("pull-verdict:{id}"), icon, said, tone)
                    });
                    let act = (!body.trim().is_empty() && pull.held()).then(|| self.evaluate_act(panel, pull, id, author, body, None, look, cx));
                    cards.push(self.pull_card(&format!("pull-entry:{id}"), lead, Some(author.clone()), bot, Some(at), act, body, author.clone(), look, now, cx));
                }
                Said::Thread(thread) => cards.push(self.pull_thread(panel, pull, thread, false, look, now, cx)),
            }
        }
        Some(labelled(div().id("pull-comments").flex().flex_col().gap(look.length(token::SPACE_3)).children(cards), Role::List, "Comments").into_any_element())
    }

    /// Send to Job at the head's end, or the mark that it was sent in the same cell (`Evaluate`).
    #[allow(clippy::too_many_arguments)]
    fn evaluate_act(&self, panel: &PullPanel, pull: &Pull, id: &str, author: &str, body: &str, place: Option<String>, look: &Look, cx: &Context<Self>) -> AnyElement {
        if panel.evaluated.contains(id) {
            return mark(look, format!("pull-evaluated:{id}"), "check", "Sent to the Job", Some(Tone::Success));
        }
        let name = format!("Send to Job: {author}{}", place.as_ref().map(|place| format!(" on {place}")).unwrap_or_default());
        let (held, id, author, body) = (pull.clone(), id.to_string(), author.to_string(), body.to_string());
        labelled(
            secondary_button(look, SharedString::from(format!("pull-evaluate:{id}")), "send", "Send to Job", true)
                .tooltip(tip("Hands this comment to the Job to weigh"))
                .on_click(cx.listener(move |this, _, window, cx| this.evaluate(&held, id.clone(), author.clone(), body.clone(), place.clone(), window, cx))),
            Role::Button,
            name,
        )
        .into_any_element()
    }

    /// Note for the Job at the description head's end, or, once the note reached the Job, the mark that
    /// says so in its place, as Send to Job marks a comment.
    fn description_note_act(&self, panel: &PullPanel, look: &Look, cx: &Context<Self>) -> AnyElement {
        if panel.noted && panel.note.is_none() {
            return mark(look, "pull-description-noted".into(), "check", "Sent to the Job", Some(Tone::Success));
        }
        let on = panel.note.is_none();
        labelled(
            secondary_button(look, "pull-description-note", "message-square-text", "Note for the Job", on)
                .tooltip(tip("Tells the Job what to change in the description"))
                .when(on, |button| button.on_click(cx.listener(|this, _, window, cx| this.open_description_note(window, cx)))),
            Role::Button,
            "Note for the Job",
        )
        .into_any_element()
    }

    /// The box Note for the Job opens under the description's head, with Cancel and Send to the Job.
    fn description_note_box(&self, state: &Entity<TextareaState>, look: &Look, cx: &Context<Self>) -> AnyElement {
        let ready = !state.read(cx).value().trim().is_empty();
        let field = div()
            .id("pull-description-note-box")
            .capture_action(cx.listener(|this, action: &Enter, window, cx| {
                if action.secondary {
                    cx.stop_propagation();
                    this.send_description_note(window, cx);
                }
            }))
            .w_full()
            .px(look.length(token::SPACE_3))
            .py(look.length(token::SPACE_2))
            .rounded(look.length(token::RADIUS_MD))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_DEFAULT))
            .bg(look.color(token::BG_SUNKEN))
            .child(Textarea::new(state).appearance(false));
        let acts = div()
            .flex()
            .items_center()
            .justify_end()
            .gap(look.length(token::SPACE_2))
            .child(labelled(
                small_button(look, "pull-description-note-cancel", "Cancel", false, true).on_click(cx.listener(|this, _, window, cx| this.cancel_description_note(window, cx))),
                Role::Button,
                "Cancel",
            ))
            .child(labelled(
                small_button(look, "pull-description-note-send", "Send to the Job", true, ready)
                    .tooltip(tip("The Job writes the description again with your note \u{b7} \u{2318}\u{21a9}"))
                    .when(ready, |button| button.on_click(cx.listener(|this, _, window, cx| this.send_description_note(window, cx)))),
                Role::Button,
                "Send to the Job",
            ));
        div()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_2))
            .p(look.length(token::SPACE_3))
            .border_b(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .child(labelled(field, Role::TextInput, "Note for the Job"))
            .child(acts)
            .into_any_element()
    }

    /// One card: its head band (what, who, when, and the act), then its words (`Entry`).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn pull_card(&self, id: &str, lead: Option<AnyElement>, who: Option<String>, bot: bool, at: Option<&str>, act: Option<AnyElement>, body: &str, name: String, look: &Look, now: chrono::DateTime<Local>, cx: &Context<Self>) -> AnyElement {
        self.pull_card_under(id, lead, who, bot, at, act, None, body, name, look, now, cx)
    }

    /// A card with something standing between its head and its words: the box Note for the Job opens.
    #[allow(clippy::too_many_arguments)]
    fn pull_card_under(&self, id: &str, lead: Option<AnyElement>, who: Option<String>, bot: bool, at: Option<&str>, act: Option<AnyElement>, under: Option<AnyElement>, body: &str, name: String, look: &Look, now: chrono::DateTime<Local>, cx: &Context<Self>) -> AnyElement {
        let head = card_head(look, lead, who, bot, at.and_then(|at| age(at, now)), act);
        let words = (!body.trim().is_empty()).then(|| div().min_w_0().p(look.length(token::SPACE_3)).child(self.pull_prose(format!("{id}:body"), body, look, cx)));
        labelled(
            div()
                .id(SharedString::from(id.to_string()))
                .min_w_0()
                .overflow_hidden()
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .rounded(look.length(token::RADIUS_MD))
                .bg(look.color(token::BG_RAISED))
                .child(head)
                .children(under)
                .children(words),
            Role::Article,
            name,
        )
        .into_any_element()
    }

    /// The comment box at the panel's foot (`PullRequestComposer`): the box, Comment, Approve or Request
    /// changes, and the button that sends it. One row while it neither holds the keys nor words.
    fn pull_composer(&self, panel: &PullPanel, look: &Look, cx: &Context<Self>) -> AnyElement {
        let text = panel.say.read(cx).value().to_string();
        let folded = !panel.composing.get() && text.is_empty();
        let kind = panel.write;
        let on = !panel.writing && may_write(kind, &text);
        let pick = |which: PullRequestWriteKind| {
            let front = which == kind;
            let word = write_word(which, false);
            labelled(
                div()
                    .id(SharedString::from(format!("pull-write:{word}")))
                    .px(look.length(token::SPACE_2))
                    .h(look.length(token::H_CONTROL_SM) - look.length(token::SPACE_1))
                    .flex()
                    .items_center()
                    .rounded(look.length(token::RADIUS_SM))
                    .text_size(look.length(token::TEXT_XS))
                    .font_weight(FontWeight(look.number(if front { token::WEIGHT_HEADING } else { token::WEIGHT_MEDIUM })))
                    .text_color(look.color(if front { token::FG_DEFAULT } else { token::FG_MUTED }))
                    .when(front, |tab| tab.bg(look.color(token::BG_RAISED)))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(panel) = this.pull_panel_mut() {
                            panel.write = which;
                        }
                        cx.notify();
                    }))
                    .child(word),
                Role::Tab,
                word,
            )
        };
        let kinds = labelled(
            div()
                .id("pull-write-kinds")
                .flex()
                .items_center()
                .gap(px(2.))
                .p(px(2.))
                .rounded(look.length(token::RADIUS_MD))
                .bg(look.color(token::BG_SUNKEN))
                .child(pick(PullRequestWriteKind::Comment))
                .child(pick(PullRequestWriteKind::Approve))
                .child(pick(PullRequestWriteKind::RequestChanges)),
            Role::TabList,
            "Write",
        );
        let word = write_word(kind, panel.writing);
        let send = labelled(
            small_button(look, "pull-write-send", word, true, on).tooltip(tip(format!("{word} \u{b7} \u{2318}\u{21a9}"))).when(on, |button| button.on_click(cx.listener(|this, _, window, cx| this.write_pull(window, cx)))),
            Role::Button,
            word,
        );
        let said = panel.write_said.clone().map(|why| labelled(div().id("pull-write-said").text_size(look.length(token::TEXT_XS)).text_color(look.color(token::STATUS_COMPLETED_FAILED)).child(why.clone()), Role::Alert, why));
        let field = div()
            .id("pull-comment")
            // ⌘↩ sends. The text area takes the key as its own action before any key listener, so it is
            // caught there, ahead of the line break it would put in.
            .capture_action(cx.listener(|this, action: &Enter, window, cx| {
                if action.secondary {
                    cx.stop_propagation();
                    this.write_pull(window, cx);
                }
            }))
            // A press on its edge takes the keys too, as a press on its words does.
            .on_click(cx.listener(|this, _, window, cx| {
                if let Some(panel) = this.pull_panel() {
                    let focus = gpui::Focusable::focus_handle(panel.say.read(cx), cx);
                    window.focus(&focus, cx);
                }
            }))
            .px(look.length(token::SPACE_3))
            // Folded, one line stands a control high.
            .when(folded, |field| field.h(look.length(token::H_CONTROL)).flex().items_center().overflow_hidden())
            .when(!folded, |field| field.py(look.length(token::SPACE_2)))
            .rounded(look.length(token::RADIUS_MD))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_DEFAULT))
            .bg(look.color(token::BG_SUNKEN))
            .child(Textarea::new(&panel.say).appearance(false).with_size(gpui_component::Size::Small));
        let field = labelled(field, Role::TextInput, "Comment");
        let column = div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_2))
            .px(look.length(token::SPACE_6))
            .py(look.length(if folded { token::SPACE_2 } else { token::SPACE_3 }))
            .border_t(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_DEFAULT));
        // Folded, the box, the switch and the act share one row.
        let column = if folded {
            column.child(div().flex().items_center().gap(look.length(token::SPACE_2)).child(div().flex_1().min_w_0().child(field)).child(kinds).child(send))
        } else {
            column.child(field).child(div().flex().items_center().gap(look.length(token::SPACE_2)).child(kinds).child(div().flex_1()).child(send))
        };
        column.children(said).into_any_element()
    }
}

/// Checks: each of the forge's checks, how long it ran, and its log (`Checks`). None, nothing drawn.
pub(super) fn pull_checks(page: &PullRequestPage, look: &Look, cx: &Context<JobView>) -> Option<AnyElement> {
    if page.checks.is_empty() {
        return None;
    }
    let last = page.checks.len() - 1;
    let rows: Vec<AnyElement> = page
        .checks
        .iter()
        .enumerate()
        .map(|(at, row)| {
            let (icon, said, tone) = check_look(row.state);
            let figure = row.seconds.map(|seconds| div().id(SharedString::from(format!("pull-check-ran:{at}"))).flex_none().font_family(mono(look)).tooltip(tip("Ran for")).child(SharedString::from(ran_for(seconds))));
            let log = row.address.clone().map(|address| {
                labelled(icon_button(look, SharedString::from(format!("pull-check-log:{at}")), "external-link", "Open the log".into()).on_click(cx.listener(move |_, _, _, cx| cx.open_url(&address))), Role::Button, format!("Open the log of {}", row.name))
            });
            labelled(
                div()
                    .id(SharedString::from(format!("pull-check:{at}")))
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_3))
                    .py(look.length(token::SPACE_2))
                    .when(at < last, |row| row.border_b(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_SUBTLE)))
                    .text_size(look.length(token::TEXT_XS))
                    .line_height(look.length(token::LEADING_XS))
                    .text_color(look.color(token::FG_MUTED))
                    .child(mark(look, format!("pull-check-mark:{at}"), icon, said, tone))
                    .child(div().flex_1().min_w_0().truncate().font_family(mono(look)).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(row.name.clone())))
                    .children(figure)
                    .child(div().flex_none().w(look.length(token::H_CONTROL_SM)).children(log)),
                Role::ListItem,
                format!("{}, {said}", row.name),
            )
            .into_any_element()
        })
        .collect();
    Some(labelled(div().id("pull-checks").flex().flex_col().children(rows), Role::List, "Checks").into_any_element())
}

/// Commits: each one's short sha, headline and author (`Commits`). A press opens Files on its files alone.
/// None, nothing drawn.
fn pull_commits(page: &PullRequestPage, look: &Look, cx: &Context<JobView>) -> Option<AnyElement> {
    if page.commits.is_empty() {
        return None;
    }
    let last = page.commits.len() - 1;
    let rows: Vec<AnyElement> = page
        .commits
        .iter()
        .enumerate()
        .map(|(at, commit)| {
            let (sha, headline) = (commit.sha.clone(), commit.headline.clone());
            let hover = look.color(token::BG_HOVER);
            labelled(
                div()
                    .id(SharedString::from(format!("pull-commit-row:{at}")))
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_3))
                    .py(look.length(token::SPACE_2))
                    .cursor_pointer()
                    .hover(move |style| style.bg(hover))
                    .tooltip(tip("Shows the files it changed"))
                    .on_click(cx.listener(move |this, _, window, cx| this.show_commit(sha.clone(), headline.clone(), window, cx)))
                    .when(at < last, |row| row.border_b(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_SUBTLE)))
                    .text_size(look.length(token::TEXT_XS))
                    .line_height(look.length(token::LEADING_XS))
                    .text_color(look.color(token::FG_MUTED))
                    .child(div().id(SharedString::from(format!("pull-commit:{at}"))).flex_none().font_family(mono(look)).tooltip(tip("Commit")).child(SharedString::from(commit.sha.chars().take(7).collect::<String>())))
                    .child(div().flex_1().min_w_0().truncate().text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(commit.headline.clone())))
                    .children(commit.author.clone().map(|author| div().flex_none().child(SharedString::from(author)))),
                Role::Button,
                commit.headline.clone(),
            )
            .into_any_element()
        })
        .collect();
    Some(labelled(div().id("pull-commits").flex().flex_col().children(rows), Role::List, "Commits").into_any_element())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #2209's row on mock-01, with its state set as Fleet's ledger would say it.
    fn row_2209(jobs: &mut [ipc::SessionRecord], state: Option<&str>) {
        let job = jobs.iter_mut().find(|job| job.id.as_str() == "mock-01").expect("mock-01 is in the fixture");
        let row = job.attachments.iter_mut().find(|one| one.kind == "pr" && one.target == "2209").expect("mock-01 holds #2209");
        row.detail.remove("queued");
        match state {
            Some(state) => row.detail.insert("state".into(), state.into()),
            None => row.detail.remove("state"),
        };
    }

    #[gpui::test]
    fn a_reviewer_the_forge_adds_once_a_draft_goes_ready_shows_without_opening_the_tab_again(cx: &mut gpui::TestAppContext) {
        use super::super::parts_fold::{redraw, rooted_job};
        let (view, cx) = rooted_job(cx, "job-pulls", "mock-01", gpui::size(px(2400.), px(900.)), |jobs| row_2209(jobs, Some("draft")));
        view.update_in(cx, |view, window, cx| {
            let pull = view.pulls_of("mock-01", cx).into_iter().find(|pull| pull.number == 2209).expect("the Job holds #2209");
            view.open_pull(pull, window, cx);
        });
        // The page as the forge gave it while a draft: nobody asked to review yet.
        view.update(cx, |view, _| {
            if let Some(Ok(page)) = view.pull_panel_mut().and_then(|panel| panel.page.as_mut()) {
                page.reviewers.clear();
            }
        });
        redraw(cx);
        let reviewers = |view: &gpui::Entity<JobView>, cx: &mut gpui::VisualTestContext| view.read_with(cx, |view, _| view.pull_panel().and_then(|panel| panel.page()).map_or(0, |page| page.reviewers.len()));
        assert_eq!(reviewers(&view, cx), 0);
        // Marked ready on the forge, which asks its reviewers: Fleet's row says open.
        let list = view.read_with(cx, |view, _| view.list.clone());
        list.update(cx, |list, cx| {
            let mut jobs = list.records().to_vec();
            row_2209(&mut jobs, None);
            list.replace_records(jobs, cx);
        });
        redraw(cx);
        assert_eq!(reviewers(&view, cx), 3, "the page is read again, and names the reviewers the forge asked");
    }

    #[gpui::test]
    fn each_pull_request_opens_in_its_own_tab_and_a_second_press_brings_its_tab_forward_as_it_was_left(cx: &mut gpui::TestAppContext) {
        use super::super::parts_fold::{drawn, redraw, rooted_job};
        let (view, cx) = rooted_job(cx, "job-pulls", "mock-01", gpui::size(px(2400.), px(900.)), |_| {});
        let pull = |view: &JobView, number: u64, cx: &gpui::App| view.pulls_of("mock-01", cx).into_iter().find(|pull| pull.number == number).unwrap_or_else(|| panic!("the Job holds #{number}"));
        let (first, second) = view.read_with(cx, |view, cx| (pull_tab_id(&pull(view, 2209, cx)), pull_tab_id(&pull(view, 2210, cx))));
        let tabs = |view: &Entity<JobView>, cx: &mut gpui::VisualTestContext| view.read_with(cx, |view, _| view.view_tab_ids("mock-01").into_iter().filter(|id| id.starts_with("panel:pull:")).collect::<Vec<_>>());
        let held = |view: &Entity<JobView>, cx: &mut gpui::VisualTestContext| view.read_with(cx, |view, _| view.pull_panel().map(|panel| (panel.pull.number, panel.tab)));
        view.update_in(cx, |view, window, cx| {
            let one = pull(view, 2209, cx);
            view.open_pull(one, window, cx);
            view.pull_tab(PullTab::Files, window, cx);
        });
        redraw(cx);
        view.update_in(cx, |view, window, cx| {
            let two = pull(view, 2210, cx);
            view.open_pull(two, window, cx);
        });
        redraw(cx);
        assert_eq!(tabs(&view, cx), [first.clone(), second.clone()], "the second opens beside the first");
        assert!(first.contains('#') && first.ends_with("#2209"), "the tab names the repository and the number: {first}");
        assert!(drawn(cx, Role::Region, "Pull request #2210"), "the one opened last is in front");
        assert_eq!(held(&view, cx), Some((2210, PullTab::Overview)));
        view.update_in(cx, |view, window, cx| {
            let one = pull(view, 2209, cx);
            view.open_pull(one, window, cx);
        });
        redraw(cx);
        assert_eq!(tabs(&view, cx), [first.clone(), second.clone()], "a second press opens no third tab");
        assert!(drawn(cx, Role::Region, "Pull request #2209"), "its tab comes forward");
        assert!(!drawn(cx, Role::Region, "Pull request #2210"), "the other stands behind it");
        assert_eq!(held(&view, cx), Some((2209, PullTab::Files)), "on the tab it was left on");
        view.update_in(cx, |view, window, cx| view.close_pull(window, cx));
        redraw(cx);
        assert_eq!(tabs(&view, cx), [second], "closing one leaves the other");
        assert_eq!(held(&view, cx), Some((2210, PullTab::Overview)));
    }

    #[gpui::test]
    fn the_head_stays_put_while_a_tab_scrolls_and_the_file_list_stands_under_it(cx: &mut gpui::TestAppContext) {
        use super::super::parts_fold::{redraw, rooted_job};
        let (view, cx) = rooted_job(cx, "job-pulls", "mock-01", gpui::size(px(2400.), px(800.)), |_| {});
        view.update_in(cx, |view, window, cx| {
            let pull = view.pulls_of("mock-01", cx).into_iter().find(|pull| pull.number == 2209).expect("the Job holds #2209");
            view.open_pull(pull, window, cx);
            view.pull_tab(PullTab::Files, window, cx);
        });
        redraw(cx);
        let at = |cx: &mut gpui::VisualTestContext, role: Role, name: &str| {
            cx.update(|window, cx| cx.global::<crate::labels::LabelBook>().find(window.window_handle().window_id(), role, name).map(|one| one.bounds)).unwrap_or_else(|| panic!("{name} was not drawn"))
        };
        let tabs = at(cx, Role::TabList, "Pull request");
        let list = at(cx, Role::Complementary, "Files");
        assert!(list.origin.y >= tabs.bottom(), "the file list starts under the head: it starts at {:?}, the tabs end at {:?}", list.origin.y, tabs.bottom());
        let file = at(cx, Role::Group, "apps/desktop/src/main/forge.ts");
        view.update(cx, |view, _| view.pull_panel().expect("the panel is open").scroll.set_offset(point(px(0.), px(-200.))));
        redraw(cx);
        assert!(at(cx, Role::Group, "apps/desktop/src/main/forge.ts").origin.y < file.origin.y, "the files scrolled");
        assert_eq!(at(cx, Role::TabList, "Pull request"), tabs, "the head stays where it was");
    }

    #[gpui::test]
    fn the_head_is_two_lines_the_title_with_its_act_at_the_end_then_its_chips_and_the_queue_place_is_said_once(cx: &mut gpui::TestAppContext) {
        use super::super::parts_fold::{drawn, redraw, rooted_job};
        let (view, cx) = rooted_job(cx, "job-pulls", "mock-01", gpui::size(px(2400.), px(900.)), |_| {});
        view.update_in(cx, |view, window, cx| {
            let pull = view.pulls_of("mock-01", cx).into_iter().find(|pull| pull.number == 2209).expect("the Job holds #2209");
            view.open_pull(pull, window, cx);
        });
        redraw(cx);
        let at = |cx: &mut gpui::VisualTestContext, role: Role, name: &str| {
            cx.update(|window, cx| cx.global::<crate::labels::LabelBook>().find(window.window_handle().window_id(), role, name).map(|one| one.bounds)).unwrap_or_else(|| panic!("{name} was not drawn"))
        };
        let act = at(cx, Role::Button, "3rd in merge queue");
        let copy = at(cx, Role::Button, "Copy link");
        let open = at(cx, Role::Button, "Open in browser");
        assert!(act.right() <= copy.origin.x && copy.right() <= open.origin.x, "the act, then Copy link and Open in browser, at the line's end: {act:?} {copy:?} {open:?}");
        assert!((act.center().y - open.center().y).abs() < px(2.), "on one line");
        assert!(act.size.height > copy.size.height, "the act stands taller than the icon buttons: {act:?}, {copy:?}");
        let repository = at(cx, Role::Label, "armada");
        let branch = at(cx, Role::Label, "claude/pr-panel-redesign \u{2192} main");
        assert!(repository.origin.y >= act.bottom() && (repository.center().y - branch.center().y).abs() < px(2.), "the repository and branch are chips on the second line: {repository:?}, {branch:?}");
        let tabs = at(cx, Role::TabList, "Pull request");
        assert!(tabs.origin.y >= repository.bottom(), "then the tabs");
        assert!(!drawn(cx, Role::Image, "Place in the merge queue: 3"), "the place is said in words once, never drawn as a figure in the merge box");
    }

    #[gpui::test]
    fn the_merge_line_is_a_card_under_the_queue_button_and_shuts_on_esc_a_press_outside_or_the_button_again(cx: &mut gpui::TestAppContext) {
        use super::super::parts_fold::{drawn, redraw, rooted_job};
        let (view, cx) = rooted_job(cx, "job-pulls", "mock-01", gpui::size(px(2400.), px(900.)), |_| {});
        view.update_in(cx, |view, window, cx| {
            let pull = view.pulls_of("mock-01", cx).into_iter().find(|pull| pull.number == 2209).expect("the Job holds #2209");
            view.open_pull(pull, window, cx);
        });
        redraw(cx);
        let at = |cx: &mut gpui::VisualTestContext, role: Role, name: &str| {
            cx.update(|window, cx| cx.global::<crate::labels::LabelBook>().find(window.window_handle().window_id(), role, name).map(|one| one.bounds)).unwrap_or_else(|| panic!("{name} was not drawn"))
        };
        let press = |cx: &mut gpui::VisualTestContext, role: Role, name: &str| {
            let bounds = at(cx, role, name);
            cx.simulate_click(bounds.center(), gpui::Modifiers::none());
            redraw(cx);
        };
        assert!(!drawn(cx, Role::Region, "Merge line"), "the merge line is not drawn in the page");
        press(cx, Role::Button, "3rd in merge queue");
        let card = at(cx, Role::Region, "Merge line");
        let button = at(cx, Role::Button, "3rd in merge queue");
        assert!(card.origin.y >= button.bottom() && card.right() <= button.right() + px(1.), "the card hangs under the button: {card:?}, {button:?}");
        assert!(drawn(cx, Role::List, "Merge queue"), "with the queue's rows");
        assert!(drawn(cx, Role::Region, "Pull request #2209"), "the panel is still open under it");
        cx.simulate_keystrokes("escape");
        redraw(cx);
        assert!(!drawn(cx, Role::Region, "Merge line") && drawn(cx, Role::Region, "Pull request #2209"), "Esc shuts the card and leaves the panel");
        press(cx, Role::Button, "3rd in merge queue");
        press(cx, Role::Button, "3rd in merge queue");
        assert!(!drawn(cx, Role::Region, "Merge line"), "the button again shuts it");
        press(cx, Role::Button, "3rd in merge queue");
        press(cx, Role::Button, "Copy link");
        assert!(!drawn(cx, Role::Region, "Merge line"), "a press outside shuts it");
    }

    #[gpui::test]
    fn a_long_title_takes_one_line_cut_at_its_end_and_is_named_whole_and_the_act_keeps_its_size(cx: &mut gpui::TestAppContext) {
        use super::super::parts_fold::{redraw, rooted_job};
        const LONG: &str = "Open pull requests in Armada, from the merge line, the Pull Requests tab and a deep link, in a tab of their own beside the Job";
        let (view, cx) = rooted_job(cx, "job-pulls", "mock-01", gpui::size(px(1100.), px(900.)), |jobs| {
            let job = jobs.iter_mut().find(|job| job.id.as_str() == "mock-01").expect("mock-01 is in the fixture");
            let row = job.attachments.iter_mut().find(|one| one.kind == "pr" && one.target == "2209").expect("mock-01 holds #2209");
            row.detail.insert("title".into(), LONG.into());
        });
        view.update_in(cx, |view, window, cx| {
            let pull = view.pulls_of("mock-01", cx).into_iter().find(|pull| pull.number == 2209).expect("the Job holds #2209");
            view.open_pull(pull, window, cx);
        });
        redraw(cx);
        let at = |cx: &mut gpui::VisualTestContext, role: Role, name: &str| {
            cx.update(|window, cx| cx.global::<crate::labels::LabelBook>().find(window.window_handle().window_id(), role, name).map(|one| one.bounds)).unwrap_or_else(|| panic!("{name} was not drawn"))
        };
        let line = cx.update(|_, cx| cx.look().length(token::LEADING_LG));
        let title = at(cx, Role::Heading, LONG);
        let act = at(cx, Role::Button, "3rd in merge queue");
        assert!(title.size.height <= line + px(1.), "the title takes one line: {title:?}");
        assert!(title.right() <= act.origin.x, "the title ends before its act: {title:?}, {act:?}");
        assert!(act.size.height > at(cx, Role::Button, "Copy link").size.height, "the act keeps its size: {act:?}");
    }

    #[gpui::test]
    fn reviewers_stand_in_the_merge_box_under_its_chips_a_row_a_team_to_talk_to_then_approved_and_on_overview_alone(cx: &mut gpui::TestAppContext) {
        use super::super::parts_fold::{drawn, redraw, rooted_job};
        let (view, cx) = rooted_job(cx, "job-pulls", "mock-01", gpui::size(px(2400.), px(900.)), |_| {});
        view.update_in(cx, |view, window, cx| {
            let pull = view.pulls_of("mock-01", cx).into_iter().find(|pull| pull.number == 2214).expect("the Job holds #2214");
            view.open_pull(pull, window, cx);
        });
        redraw(cx);
        let find = |cx: &mut gpui::VisualTestContext, role: Role, name: &str| cx.update(|window, cx| cx.global::<crate::labels::LabelBook>().find(window.window_handle().window_id(), role, name).map(|one| one.bounds));
        let at = |cx: &mut gpui::VisualTestContext, role: Role, name: &str| find(cx, role, name).unwrap_or_else(|| panic!("{name} was not drawn"));
        let inside = |one: gpui::Bounds<Pixels>, of: gpui::Bounds<Pixels>| one.origin.x >= of.origin.x && one.right() <= of.right() && one.origin.y >= of.origin.y && one.bottom() <= of.bottom();
        let status = at(cx, Role::Region, "Status");
        let facts = at(cx, Role::List, "Facts");
        let chips: Vec<_> = ["Changes asked", "No conflicts"].into_iter().map(|said| at(cx, Role::ListItem, said)).collect();
        assert!(chips.iter().all(|chip| (chip.center().y - chips[0].center().y).abs() < px(1.)), "the chips stand in one row: {chips:?}");
        let reviewers = at(cx, Role::Region, "Reviewers");
        assert!(inside(reviewers, status) && reviewers.origin.y >= facts.bottom(), "Reviewers stands in the merge box under the chips: {reviewers:?}, {status:?}");
        let (talk, approved) = (at(cx, Role::Group, "To talk to"), at(cx, Role::Group, "Approved"));
        assert!(approved.origin.y >= talk.bottom(), "To talk to, then Approved");
        let platform = at(cx, Role::Group, "team-platform");
        assert!(inside(platform, talk), "the team's row stands in To talk to");
        for who in ["ana-lopez", "bo"] {
            assert!(inside(at(cx, Role::ListItem, who), platform), "{who}, not approved, stands in the team's row");
        }
        assert!(inside(at(cx, Role::ListItem, "cyrus"), approved), "a member who approved stands under Approved");
        assert!(drawn(cx, Role::Image, "Changes asked") && drawn(cx, Role::Image, "Not reviewed"), "each person says their state as a glyph that names itself");
        let appsec = at(cx, Role::Group, "appsec-reviewers");
        let nobody = at(cx, Role::Status, "Nobody picked it up");
        assert!(inside(nobody, appsec), "a team asked that nobody reviewed for says so in its row");
        assert!(inside(at(cx, Role::Status, "team asked"), platform), "a team asked as a whole says it beside its people");
        let jules = at(cx, Role::ListItem, "jules");
        assert!(inside(jules, talk) && (jules.origin.x >= appsec.right() || jules.origin.y >= appsec.bottom()), "the people on no team come after the teams: {jules:?}, {appsec:?}");
        for tab in [PullTab::Comments, PullTab::Checks, PullTab::Files, PullTab::Commits, PullTab::Review] {
            view.update_in(cx, |view, window, cx| view.pull_tab(tab, window, cx));
            redraw(cx);
            assert!(find(cx, Role::Region, "Status").is_none(), "{tab:?} draws no merge box: its own content starts under the strip");
        }
    }

    #[gpui::test]
    fn the_comment_box_is_one_row_until_it_takes_the_keys_and_folds_back_when_it_loses_them_empty(cx: &mut gpui::TestAppContext) {
        use super::super::parts_fold::{redraw, rooted_job};
        let (view, cx) = rooted_job(cx, "job-pulls", "mock-01", gpui::size(px(2400.), px(900.)), |_| {});
        // Focus and Blur reach a box only in the window in front.
        cx.update(|window, _| window.activate_window());
        view.update_in(cx, |view, window, cx| {
            let pull = view.pulls_of("mock-01", cx).into_iter().find(|pull| pull.number == 2209).expect("the Job holds #2209");
            view.open_pull(pull, window, cx);
        });
        redraw(cx);
        let at = |cx: &mut gpui::VisualTestContext, role: Role, name: &str| {
            cx.update(|window, cx| cx.global::<crate::labels::LabelBook>().find(window.window_handle().window_id(), role, name).map(|one| one.bounds)).unwrap_or_else(|| panic!("{name} was not drawn"))
        };
        let focus = |view: &Entity<JobView>, cx: &mut gpui::VisualTestContext, the_box: bool| {
            view.update_in(cx, |view, window, cx| {
                let panel = view.pull_panel().expect("the panel is open");
                let handle = if the_box { gpui::Focusable::focus_handle(panel.say.read(cx), cx) } else { panel.files_focus.clone() };
                window.focus(&handle, cx);
            });
            redraw(cx);
        };
        let (folded, kinds) = (at(cx, Role::TextInput, "Comment"), at(cx, Role::TabList, "Write"));
        assert!((folded.center().y - kinds.center().y).abs() < px(2.), "folded, the box and Comment, Approve and Request changes share one row: {folded:?}, {kinds:?}");
        assert!(folded.size.height <= px(32.), "one line, a control high: {folded:?}");
        focus(&view, cx, true);
        let grown = at(cx, Role::TextInput, "Comment");
        assert!(grown.size.height > folded.size.height, "with the keys it grows: {grown:?} from {folded:?}");
        assert!(at(cx, Role::TabList, "Write").origin.y >= grown.bottom(), "and the switch stands under it");
        focus(&view, cx, false);
        assert_eq!(at(cx, Role::TextInput, "Comment").size.height, folded.size.height, "empty, it folds back once the keys leave");
        focus(&view, cx, true);
        cx.simulate_input("Looks right");
        redraw(cx);
        focus(&view, cx, false);
        assert!(at(cx, Role::TextInput, "Comment").size.height > folded.size.height, "holding words, it stays grown");
    }

    #[gpui::test]
    fn a_thread_in_its_file_says_its_lines_alone_and_on_comments_names_its_file_too(cx: &mut gpui::TestAppContext) {
        use super::super::parts_fold::{drawn, redraw, rooted_job};
        let (view, cx) = rooted_job(cx, "job-pulls", "mock-01", gpui::size(px(2400.), px(2400.)), |_| {});
        view.update_in(cx, |view, window, cx| {
            let pull = view.pulls_of("mock-01", cx).into_iter().find(|pull| pull.number == 2209).expect("the Job holds #2209");
            view.open_pull(pull, window, cx);
            view.pull_tab(PullTab::Files, window, cx);
        });
        redraw(cx);
        assert!(drawn(cx, Role::Article, "Thread on crates/config/settings.toml:16"), "the thread stands in its file");
        assert!(drawn(cx, Role::Label, "Line 16"), "its first comment says the line");
        assert!(drawn(cx, Role::Label, "Lines 18 to 20"), "and one on a range says the range");
        assert!(!drawn(cx, Role::Label, "crates/config/settings.toml"), "and not the path the file's head says above it");
        assert!(!drawn(cx, Role::Label, "apps/desktop/src/main/forge.ts"), "one on the file as a whole says no path either");
        view.update_in(cx, |view, window, cx| view.pull_tab(PullTab::Comments, window, cx));
        redraw(cx);
        assert!(drawn(cx, Role::Label, "crates/config/settings.toml"), "on Comments, away from its file, it names the file");
        assert!(drawn(cx, Role::Label, "Line 16"), "with its line on its first comment");
        assert!(drawn(cx, Role::Label, "apps/desktop/src/main/forge.ts"), "and the path of one on a whole file");
    }

    #[gpui::test]
    fn where_it_stands_is_said_once_by_the_head_and_the_notes_count_keeps_one_place_on_overview_files_and_comments(cx: &mut gpui::TestAppContext) {
        use super::super::parts_fold::{drawn, drawn_like, redraw, rooted_job};
        let (view, cx) = rooted_job(cx, "job-pulls", "mock-01", gpui::size(px(2400.), px(900.)), |_| {});
        view.update_in(cx, |view, window, cx| {
            let pull = view.pulls_of("mock-01", cx).into_iter().find(|pull| pull.number == 2209).expect("the Job holds #2209");
            view.open_pull(pull, window, cx);
        });
        redraw(cx);
        let what = view.read_with(cx, |view, cx| {
            let panel = view.pull_panel().expect("the panel is open");
            view.standing_of(panel, &view.live_pull(&panel.pull, cx), cx).0.to_string()
        });
        let count = "1 note for Fix the merge line freshness chip";
        let at = |cx: &mut gpui::VisualTestContext, role: Role, name: &str| {
            cx.update(|window, cx| cx.global::<crate::labels::LabelBook>().find(window.window_handle().window_id(), role, name).map(|one| one.bounds)).unwrap_or_else(|| panic!("{name} was not drawn"))
        };
        let mut seen = Vec::new();
        for tab in [PullTab::Overview, PullTab::Files, PullTab::Comments] {
            view.update_in(cx, |view, window, cx| view.pull_tab(tab, window, cx));
            redraw(cx);
            assert!(!drawn(cx, Role::Heading, &what), "{tab:?}: the strip leaves out where it stands, which the head's button says");
            seen.push((tab, at(cx, Role::Button, "3rd in merge queue"), at(cx, Role::Button, count)));
        }
        let (_, act, notes) = seen[0];
        assert!(notes.origin.y >= act.bottom(), "the count stands in the strip under the head: {act:?}, {notes:?}");
        for (tab, one, two) in &seen {
            assert_eq!((*one, *two), (act, notes), "{tab:?} draws them where Overview does");
        }
        view.update_in(cx, |view, _, cx| {
            view.panes.notes.insert("armada#2209".into(), Vec::new());
            cx.notify();
        });
        redraw(cx);
        assert!(drawn_like(cx, Role::Button, "1 note").is_empty(), "no notes, no count, and no strip");
        assert_eq!(at(cx, Role::Button, "3rd in merge queue"), act, "the head's button keeps its place");
    }

    #[test]
    fn a_check_ran_for_reads_as_electrons() {
        assert_eq!(ran_for(42), "42s");
        assert_eq!(ran_for(125), "2m 05s");
        assert_eq!(ran_for(3725), "1h 02m");
    }

    #[test]
    fn evaluate_names_a_line_or_a_file_and_quotes_the_comment() {
        let said = evaluate_message(12, "c1", "ana", "Too slow\n\nTry a map", Some("src/a.rs:40"));
        assert!(said.starts_with("Evaluate a comment on #12.\nComment: c1\nAuthor: ana\nLine: src/a.rs:40\n\n> Too slow\n>\n> Try a map\n"));
        assert!(evaluate_message(12, "c1", "ana", "x", Some("src/a.rs")).contains("\nFile: src/a.rs\n"));
        assert!(!evaluate_message(12, "c1", "ana", "x", None).contains("Line:"));
    }

    #[test]
    fn an_approval_may_go_without_words() {
        assert!(may_write(PullRequestWriteKind::Approve, ""));
        assert!(!may_write(PullRequestWriteKind::Comment, "  "));
        assert!(!may_write(PullRequestWriteKind::RequestChanges, ""));
    }

    #[test]
    fn a_template_comment_leaves_the_description() {
        assert_eq!(strip_comments("Fixes it.<!-- fill in --> Done."), "Fixes it. Done.");
    }

    #[test]
    fn the_head_says_what_stops_a_merge_and_the_chips_say_the_rest_once() {
        use ipc::PullRequestMergeState as Merge;
        use PullRequestReviewState as Review;
        let head = |merge, checks, review| {
            let mut pull = super::super::pulls::addressed("m".into(), "", 7, String::new());
            (pull.merge, pull.checks) = (merge, checks);
            standing(&pull, None, review).0.to_string()
        };
        assert_eq!(head(Merge::Blocked, PullChecks::Passed, Some(Review::Required)), "Review required");
        assert_eq!(head(Merge::Blocked, PullChecks::Passed, Some(Review::ChangesRequested)), "Review required");
        assert_eq!(head(Merge::Blocked, PullChecks::Passed, Some(Review::Approved)), "Merging is blocked");
        assert_eq!(head(Merge::Blocked, PullChecks::Passed, None), "Merging is blocked");
        assert_eq!(head(Merge::Behind, PullChecks::Passed, None), "Branch is behind");
        assert_eq!(head(Merge::Dirty, PullChecks::Passed, None), "Conflicts");
        assert_eq!(head(Merge::Clean, PullChecks::Passed, None), "Ready to merge");
        assert_eq!(head(Merge::Unstable, PullChecks::Failed, None), "Ready to merge");
        assert_eq!(head(Merge::Unknown, PullChecks::Passed, None), "Ready to merge", "an older Fleet: the checks decide");
        assert_eq!(head(Merge::Unknown, PullChecks::Failed, None), "Checks failed");

        let page: PullRequestPage = ipc::decode(
            "PullRequestPage",
            serde_json::json!({
                "manifest_id": "m", "number": 7, "base": "main", "additions": 0, "deletions": 0, "mergeable": "mergeable", "merge_state": "blocked", "review": "required", "approvals": 0,
                "conversation": [], "files": [], "commits": [], "checks": [],
            })
            .to_string()
            .as_bytes(),
        )
        .expect("a page");
        let mut pull = super::super::pulls::addressed("m".into(), "", 7, String::new());
        (pull.merge, pull.checks) = (Merge::Blocked, PullChecks::Passed);
        let chips = |pull: &Pull, page: &PullRequestPage| status_chips(pull, Some(page), &standing(pull, None, Some(page.review)).0).into_iter().map(|(_, _, said, _)| said).collect::<Vec<_>>();
        assert_eq!(chips(&pull, &page), ["Checks passed", "No conflicts"], "the headline says Review required, so no chip says it again");
        let mut asked = page.clone();
        asked.review = Review::ChangesRequested;
        assert_eq!(chips(&pull, &asked), ["Checks passed", "Changes asked", "No conflicts"]);
        pull.merge = Merge::Clean;
        let mut clean = page.clone();
        clean.review = Review::None;
        assert_eq!(chips(&pull, &clean), ["No conflicts"], "Ready to merge says the checks passed");
    }

    #[test]
    fn the_act_says_what_a_press_does_or_where_it_stands_in_its_hue() {
        use ipc::PullRequestMergeState as Merge;
        let mut pull = super::super::pulls::addressed("m".into(), "", 7, String::new());
        (pull.merge, pull.checks) = (Merge::Clean, PullChecks::Passed);
        let act = act_of(&pull, None).expect("an act");
        assert_eq!((act.which, act.word.as_ref(), act.hue), (Some(PullAct::Merge), "Merge", token::STATUS_COMPLETED_SUCCESS));
        pull.queued = true;
        let act = act_of(&pull, Some(3)).expect("an act");
        assert_eq!((act.which, act.word.as_ref(), act.icon), (None, "3rd in merge queue", "clock"));
        pull.state = PullState::Merged;
        assert_eq!(act_of(&pull, None).map(|act| act.word), Some("Merged".into()), "an ended one says where it stands in the act's place");
        (pull.state, pull.queued, pull.merge) = (PullState::Open, false, Merge::Dirty);
        assert_eq!(act_of(&pull, None), None, "conflicts leave nothing to press");
    }

    #[test]
    fn a_note_on_the_description_names_the_pull_request_asks_for_a_rewrite_then_says_the_note() {
        let said = description_note_message(418, "  Say why the cache moved.\n");
        assert_eq!(said, "A note on the description of #418. Rewrite the description with it.\n\nSay why the cache moved.");
    }

    #[test]
    fn comments_are_what_was_said_and_the_threads_oldest_first() {
        let page: PullRequestPage = ipc::decode(
            "PullRequestPage",
            serde_json::json!({
                "manifest_id": "m", "number": 7, "base": "main", "additions": 0, "deletions": 0, "mergeable": "unknown", "review": "none", "approvals": 0,
                "body": "The description.",
                "conversation": [
                    { "kind": "review", "id": "R2", "author": "bob", "at": "2026-11-08T12:00:00Z", "verdict": "commented", "body": "Later" },
                    { "kind": "comment", "id": "C1", "author": "alice", "at": "2026-11-08T10:00:00Z", "body": "First" },
                ],
                "threads": [
                    { "id": "T1", "path": "src/a.rs", "line": 4, "side": "right", "resolved": false, "comments": [
                        { "id": "TC1", "author": "cleo", "at": "2026-11-08T11:00:00Z", "body": "On a line" },
                        { "id": "TC2", "author": "alice", "at": "2026-11-08T11:30:00Z", "body": "A reply" },
                    ] },
                    { "id": "T2", "path": "src/b.rs", "side": "right", "resolved": true, "comments": [] },
                ],
                "checks": [], "files": [], "commits": [],
            })
            .to_string()
            .as_bytes(),
        )
        .expect("a page");
        let ids: Vec<&str> = comments_of(&page)
            .iter()
            .map(|said| match said {
                Said::Entry(PullRequestEntry::Comment { id, .. } | PullRequestEntry::Review { id, .. }) => id.as_str(),
                Said::Thread(thread) => thread.id.as_str(),
            })
            .collect();
        assert_eq!(ids, ["C1", "T1", "R2"], "a thread with no comment is not one");
        assert_eq!(comment_count(&page), 4, "a reply in a thread is a comment of its own");
    }
}
