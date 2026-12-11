//! The bodies Electron's Job panes hold beside the thread: Plan, Changes, Files and Checks
//! (`job-panes/bodies.tsx`, `ChecksLayer`), and the file and Check panels their rows open. Each body
//! draws on its own, so the pane system mounts it as it is; until that lands, + opens each as a tab of
//! the right column's top pane.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    div, prelude::*, svg, Animation, AnimationExt, AnyElement, App, Context, Entity, FocusHandle, FontWeight, KeyDownEvent, Pixels, Role, SharedString, Subscription, Task, Window,
};
use gpui_component::input::{Input, InputEvent, InputState};
use ipc::{CheckOutput, PullRequestFilePatches, SessionCheckState, SessionRow, ThreadItem};

use super::head::{below_left, drawn};
use super::plan_track::{first_sentence, rows_of, FlowRow, Hooks, Row, Stand, Track};
use super::workflow::{stretches_of, Stretch, StretchState};
use super::rows::{age, clock, glyph, mono, tip, Size};
use super::{JobView, ViewPane, ViewTab};
use crate::assets::icon_path;
use crate::diff;
use crate::dropdown::Entry;
use crate::labels::labelled;
use crate::look::{token, ActiveLook, Look, Token};

/// A running Check's log is read again this often, as Electron's panel does.
const EVERY: Duration = Duration::from_secs(2);

/// Menu ids for the Changes picker's sources, by place: a menu id is `'static`.
const SOURCE_IDS: [&str; 16] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15"];

/// What the panes hold between draws, by Job.
#[derive(Default)]
pub(super) struct Panes {
    /// Plan rows unfolded, and a waiting plan's editor opened by Suggest, by key.
    pub(super) plan_open: HashSet<String>,
    /// The source each Job's Changes reads, by its value (`useKept("changes:<id>")`).
    changes_from: HashMap<SharedString, String>,
    /// Each pull request's patches as Fleet answered, by `{manifest}#{number}`: kept while it is read again.
    pub(super) patches: HashMap<String, Result<PullRequestFilePatches, String>>,
    /// Each pull request file's patch split into lines, by `{manifest}#{number}\0{path}`, kept while its patch is the same.
    pub(super) parsed: std::cell::RefCell<HashMap<String, super::pr_files::Parsed>>,
    /// Each pull request file read whole, by `{manifest}#{number}\0{side}\0{path}` (`pr_whole`).
    pub(super) contents: HashMap<String, super::pr_whole::Content>,
    /// The reads of those still being made ready off the main thread, by the same key.
    pub(super) reading: HashMap<String, Task<()>>,
    /// Each Job's branch against where it met the base, as Fleet answered, by the Job's id: kept while it is read again.
    branch_patches: HashMap<String, Result<ipc::SessionBranchPatch, String>>,
    /// The tests that reach each pull request's changed files, by `{manifest}#{number}`: None where the map holds no edge.
    pub(super) reach: HashMap<String, Option<super::pr_files::FilesReach>>,
    /// His notes on each pull request's lines as Fleet keeps them, by `{manifest}#{number}`.
    pub(super) notes: HashMap<String, Vec<ipc::PullRequestNote>>,
    /// What each Job's Files search holds (`useKept("files:<id>")`).
    files_query: HashMap<SharedString, String>,
    /// The paths Fleet found in each Job's worktree, by `{job}\0{query}`.
    found: HashMap<String, Vec<String>>,
    /// Folders pressed open or shut, by `{job}\0{query}\0{path}`; a new search starts from the defaults.
    folders: HashMap<String, bool>,
    search: Option<Search>,
    /// The file or Check panel over the Job, while one is open: one of these at a time.
    panel: Option<Panel>,
    /// Each pull request open in a tab of its own, in the order opened.
    pulls: Vec<Panel>,
    /// The pull request the panel's acts work on, as `(job, tab id)`: the one last opened, brought forward, pressed
    /// or focused in, or the one its tab is drawing.
    pull_at: std::cell::RefCell<Option<PullAt>>,
    /// The Jobs whose Ledger lists every command it ran, not the first few.
    pub(super) commands_all: HashSet<SharedString>,
    /// Closed items pressed to reopen, as `{job}\0{item}`, until Fleet's record no longer holds them.
    pub(super) reopened: HashSet<String>,
    /// A pull request's act out with Fleet, by `{job}#{number}`: its button spins and the others wait.
    pub(super) pull_pending: HashMap<String, super::pulls::PullAct>,
    /// What each pull request's page and each issue's tracker said of it, read as the pointer came onto its row, by
    /// `pr:{manifest}#{number}` or `issue:{key}`, with when it was asked. A read that failed holds none.
    pub(super) card_reads: HashMap<String, (std::time::Instant, Option<super::side_card::Read>)>,
    /// The running Ticket lifecycle's states, by repository; none where it has none or the read was refused.
    pub(super) tickets: HashMap<String, Vec<ipc::LifecycleStateDefinition>>,
    /// The System tab's reads and its poll.
    pub(super) systems: super::system::Systems,
    /// The pool the Bays and System tabs draw a Job's bays from, and the clashes unfolded.
    pub(super) bays: super::bays::Bays,
}

struct Search {
    job: SharedString,
    field: Entity<InputState>,
    _typed: Subscription,
}

/// Which pull request's tab: its Job and its tab id.
pub(super) type PullAt = (SharedString, String);

struct Panel {
    job: SharedString,
    /// The id of its view tab in the thread's pane, as `panel:check:{name}`.
    tab_id: String,
    focus: FocusHandle,
    back: Option<FocusHandle>,
    /// The issue a pull request's panel was opened from, which its Back returns to (`useBack`).
    came_from: Option<super::issues::IssueItem>,
    of: Of,
    /// A pull request's panel hears the keys going into it, which makes it the one its acts work on.
    _focused: Option<Subscription>,
}

enum Of {
    File { path: String, read: Option<FileRead> },
    Check { name: String, run: u64, tab: CheckTab, output: Option<Result<CheckOutput, String>>, _poll: Option<Task<()>> },
    Pull(Box<super::pr_panel::PullPanel>),
    Issue(Box<super::issues::IssuePanel>),
    Bay(Box<super::bays::BayPanel>),
    ClashFile(Box<super::bays::ClashFilePanel>),
    Watch(Box<super::watching::WatchPanel>),
    /// What a rule did on each instance, by its id in the Job's copy.
    Rule { job: SharedString, rule: String },
    /// The retro of a Job that said it is done (`retro_pane`).
    Retro { job: SharedString },
    /// A mod, by its folder name, opened from a row of the mods a Job made (`ModPanel`).
    Mod { name: String, title: String, kind: ipc::ModKind },
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum CheckTab {
    Runs,
    Log,
}

/// A file as the panel reads it: its text, or why it was not opened.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum FileRead {
    Text(String),
    Refused(Refusal),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Refusal {
    NotAddressable,
    TooBig,
    Binary,
    Unreadable,
}

impl Refusal {
    pub fn from_wire(why: &str) -> Self {
        match why {
            "not_addressable" => Refusal::NotAddressable,
            "too_big" => Refusal::TooBig,
            "binary" => Refusal::Binary,
            _ => Refusal::Unreadable,
        }
    }

    /// What a read was refused for, as a fact (`NOT_OPENED`).
    fn said(self) -> &'static str {
        match self {
            Refusal::NotAddressable => "Not a file this panel opens",
            Refusal::TooBig => "Too big to open",
            Refusal::Binary => "Not a text file",
            Refusal::Unreadable => "Could not be read",
        }
    }
}

/// Where Changes can be read from: the Job's own branch, each pull request the Job opened, then each of a Job it started.
struct Source {
    value: String,
    label: String,
    manifest: Option<String>,
    number: u64,
    /// The Job whose branch this is, for the branch source; none for a pull request.
    branch_of: Option<String>,
}

impl Source {
    fn key(&self) -> String {
        match &self.branch_of {
            Some(job) => format!("branch:{job}"),
            None => format!("{}#{}", self.manifest.as_deref().unwrap_or(""), self.number),
        }
    }
}

/// A branch's patch as the files it names, each its own `diff --git` section, so each is drawn to its own bound.
fn branch_sections(patch: &str) -> Vec<&str> {
    let mut starts: Vec<usize> = patch.match_indices("diff --git ").filter(|(at, _)| *at == 0 || patch.as_bytes()[at - 1] == b'\n').map(|(at, _)| at).collect();
    if starts.first() != Some(&0) {
        starts.insert(0, 0);
    }
    starts.iter().enumerate().map(|(ix, start)| &patch[*start..starts.get(ix + 1).copied().unwrap_or(patch.len())]).filter(|section| !section.trim().is_empty()).collect()
}

/// One entry of the Files tree: a folder holds children, a file none.
#[derive(Debug, PartialEq, Eq)]
struct Node {
    name: String,
    children: Option<Vec<Node>>,
}

/// The paths as a tree, folders before files, each in name order (`treeOf`).
fn tree_of(paths: &[String]) -> Vec<Node> {
    let mut root: Vec<Node> = Vec::new();
    for path in paths {
        let parts: Vec<&str> = path.split('/').collect();
        let mut at = &mut root;
        for (ix, name) in parts.iter().enumerate() {
            let last = ix == parts.len() - 1;
            let found = at.iter().position(|one| one.name == *name && one.children.is_none() == last);
            let place = match found {
                Some(place) => place,
                None => {
                    at.push(Node { name: name.to_string(), children: (!last).then(Vec::new) });
                    at.len() - 1
                }
            };
            match at[place].children.as_mut() {
                Some(children) => at = children,
                None => break,
            }
        }
    }
    fn order(nodes: &mut [Node]) {
        nodes.sort_by(|x, y| y.children.is_some().cmp(&x.children.is_some()).then_with(|| x.name.to_lowercase().cmp(&y.name.to_lowercase())));
        for node in nodes.iter_mut() {
            if let Some(children) = node.children.as_mut() {
                order(children);
            }
        }
    }
    order(&mut root);
    root
}

/// A Check's state as Electron's Checks rows draw it: the glyph before the name, the mark after it,
/// that mark's hue and its word.
fn check_row_look(state: SessionCheckState) -> (&'static str, &'static str, Token, &'static str) {
    match state {
        SessionCheckState::Running => ("loader-circle", "circle-dot", token::STEP_RUNNING, "Running"),
        SessionCheckState::Passed => ("shield-check", "shield-check", token::STEP_ADVANCED, "Passed"),
        SessionCheckState::Failed => ("circle-x", "shield-x", token::STEP_FAILED, "Failed"),
        SessionCheckState::TimedOut => ("circle-x", "shield-x", token::STEP_FAILED, "Timed out"),
    }
}

/// The Check panel's badge for a run: its glyph, its word and the status hue it takes (`CHECK`).
fn check_badge(state: SessionCheckState) -> (&'static str, &'static str, Token, Token) {
    match state {
        SessionCheckState::Running => ("loader-circle", "Running", token::STATUS_RUNNING, token::STATUS_RUNNING_BG),
        SessionCheckState::Passed => ("shield-check", "Passed", token::STATUS_COMPLETED_SUCCESS, token::STATUS_COMPLETED_SUCCESS_BG),
        SessionCheckState::Failed | SessionCheckState::TimedOut => ("shield-x", "Failed", token::STATUS_COMPLETED_FAILED, token::STATUS_COMPLETED_FAILED_BG),
    }
}

/// A 16 px glyph, as the panes' rows draw theirs.
fn glyph16(look: &Look, name: &'static str, ink: gpui::Hsla) -> gpui::Svg {
    svg().path(icon_path(name)).flex_none().size(look.length(token::SPACE_4)).text_color(ink)
}

/// The strip over a body that picks what it shows (`.job-pane__pick`).
fn pick_strip(look: &Look) -> gpui::Div {
    div().flex_none().px(look.length(token::SPACE_3)).py(look.length(token::SPACE_2)).border_b(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_SUBTLE))
}

/// The body under it, which scrolls (`.job-pane__scroll`).
fn scroll(look: &Look, id: impl Into<gpui::ElementId>) -> gpui::Stateful<gpui::Div> {
    div().id(id).flex_1().min_h_0().min_w_0().overflow_y_scroll().p(look.length(token::SPACE_3))
}

impl JobView {
    /// The check rows of the thread held for a Job, newest first.
    pub(super) fn check_rows(&self, id: &str, cx: &gpui::App) -> Vec<SessionRow> {
        let Some(held) = self.thread(id, cx) else { return Vec::new() };
        let mut rows: Vec<SessionRow> = Vec::new();
        for item in &held.items {
            match item {
                ThreadItem::Row { row: row @ SessionRow::Check { .. } } => rows.push(row.clone()),
                ThreadItem::Checks { rows: runs, .. } => rows.extend(runs.iter().filter(|row| matches!(row, SessionRow::Check { .. })).cloned()),
                _ => {}
            }
        }
        rows.reverse();
        rows
    }

    fn sources(&self, id: &str, cx: &gpui::App) -> Vec<Source> {
        let Some(job) = self.record(id, cx) else { return Vec::new() };
        let pulls = |record: &ipc::SessionRecord, from: Option<String>| -> Vec<Source> {
            record
                .attachments
                .iter()
                .filter(|one| matches!(one.kind.as_str(), "pr" | "pull_request"))
                .filter_map(|one| {
                    let number: u64 = one.target.trim_start_matches('#').parse().ok()?;
                    let title = one.detail.get("title").cloned().unwrap_or_default();
                    let (value, label) = match &from {
                        None => (format!("pr:{number}"), format!("#{number} {title}").trim_end().to_string()),
                        Some(job) => (format!("job:{}:{number}", record.id.as_str()), format!("{job} #{number}")),
                    };
                    Some(Source { value, label, manifest: record.manifest_id.as_ref().map(|id| id.as_str().to_string()), number, branch_of: None })
                })
                .collect()
        };
        let mut out = Vec::new();
        // A Job Fleet hosts has a branch from its first write, so it is read before any pull request exists.
        if job.hosted.is_some() {
            let named = self.panes.branch_patches.get(job.id.as_str()).and_then(|read| read.as_ref().ok()).map(|read| read.branch.clone());
            out.push(Source { value: "branch".into(), label: named.unwrap_or_else(|| "This Job's branch".into()), manifest: None, number: 0, branch_of: Some(job.id.as_str().to_string()) });
        }
        out.extend(pulls(job, None));
        for one in job.attachments.iter().filter(|one| one.kind == "started_to") {
            if let Some(child) = self.record(&one.target, cx) {
                let name = child.title.clone().unwrap_or_else(|| child.id.as_str().to_string());
                out.extend(pulls(child, Some(name)));
            }
        }
        out
    }

    fn source(&self, id: &SharedString, cx: &gpui::App) -> Option<Source> {
        let chosen = self.panes.changes_from.get(id).cloned().unwrap_or_default();
        let mut sources = self.sources(id, cx);
        let at = sources.iter().position(|one| one.value == chosen).unwrap_or(0);
        (at < sources.len()).then(|| sources.swap_remove(at))
    }

    fn files_query(&self, id: &SharedString) -> String {
        self.panes.files_query.get(id).cloned().unwrap_or_default()
    }

    /// Ask for what the top pane's body reads, where it has not been read: a pull request's patches
    /// for Changes, the matching paths for Files. Called where the tab or the Job changes, never while drawing.
    pub(super) fn want_pane_reads(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.shown.clone() else {
            self.want_system(window, cx);
            return;
        };
        for zone in self.zones_shown() {
            if let Some(tab) = super::side_list::Tab::of(zone) {
                self.keep_list_find(&id, tab, window, cx);
            }
            match zone {
                super::side::Zone::Changes => self.want_patches(&id, window, cx),
                super::side::Zone::Files => {
                    self.keep_search(&id, window, cx);
                    self.want_found(&id, window, cx);
                }
                super::side::Zone::Judge => self.keep_judge(window, cx),
                super::side::Zone::Ledger => {
                    self.forget_reopened(&id, cx);
                    self.judge_read(&id, cx);
                }
                super::side::Zone::Subagents | super::side::Zone::Pulls => self.judge_read(&id, cx),
                super::side::Zone::Issues => self.want_tickets(&id, window, cx),
                super::side::Zone::Bays | super::side::Zone::System => self.read_pool(window, cx),
                _ => {}
            }
        }
        // The retro beside the thread lists its items in the same layout, so its Find box is made as it opens.
        if let Some(job) = self.retro_panel() {
            self.keep_list_find(&job, super::side_list::Tab::Retro, window, cx);
        }
        // The System tab's 5 s read runs only while that tab is in front; this stops it otherwise.
        self.want_system(window, cx);
    }

    /// Items pressed to reopen that the record no longer lists are done with: one closed again is its own row.
    fn forget_reopened(&mut self, id: &SharedString, cx: &gpui::App) {
        let Some(record) = self.record(id, cx) else { return };
        let held: HashSet<String> = record.closed.iter().map(|one| format!("{id}\0{}", one.item.id)).collect();
        let prefix = format!("{id}\0");
        self.panes.reopened.retain(|mark| !mark.starts_with(&prefix) || held.contains(mark));
    }

    fn want_patches(&mut self, id: &SharedString, window: &mut Window, cx: &mut Context<Self>) {
        let Some(source) = self.source(id, cx) else { return };
        if let Some(job) = source.branch_of {
            self.want_branch(job, window, cx);
            return;
        }
        let key = source.key();
        if self.fleet.is_none() {
            if let Some(patches) = crate::data_source::get().patches(&key) {
                self.panes.patches.insert(key, Ok(patches));
            }
            return;
        }
        let Some(manifest) = source.manifest.clone() else {
            self.panes.patches.insert(key, Err("This Job names no repository to read its changes from.".into()));
            return;
        };
        let path = format!("/pull_request_patches/{}/{}", super::wire::encoded(&manifest), source.number);
        self.get(
            path,
            window,
            cx,
            Box::new(move |this, answer, _, cx| {
                let read = answer.and_then(|bytes| ipc::decode::<PullRequestFilePatches>("PullRequestFilePatches", &bytes).map_err(|why| why.to_string()));
                this.panes.patches.insert(key, read);
                cx.notify();
            }),
        );
    }

    /// The Job's branch against where it met the base, read each time Changes is shown on it, as the Job keeps writing.
    fn want_branch(&mut self, job: String, window: &mut Window, cx: &mut Context<Self>) {
        if self.fleet.is_none() {
            if let Some(patch) = crate::data_source::get().branch_patch(&job) {
                self.panes.branch_patches.insert(job, Ok(patch));
            }
            return;
        }
        let path = format!("/sessions/branch_patch?session_id={}", super::wire::encoded(&job));
        self.get(
            path,
            window,
            cx,
            Box::new(move |this, answer, _, cx| {
                let read = answer.and_then(|bytes| ipc::decode::<ipc::SessionBranchPatch>("SessionBranchPatch", &bytes).map_err(|why| why.to_string()));
                this.panes.branch_patches.insert(job, read);
                cx.notify();
            }),
        );
    }

    fn want_found(&mut self, id: &SharedString, window: &mut Window, cx: &mut Context<Self>) {
        let query = self.files_query(id);
        let key = format!("{id}\0{query}");
        if self.fleet.is_none() {
            // Mock data: the Job's files are the fixture's, narrowed as Fleet narrows them: every one with nothing typed.
            let lowered = query.to_lowercase();
            let cap = if query.is_empty() { usize::MAX } else { 50 };
            let paths = self.composer.catalog.mock_files.iter().filter(|path| path.to_lowercase().contains(&lowered)).take(cap).cloned().collect();
            self.panes.found.insert(key, paths);
            return;
        }
        // The Job's own worktree, not the checkout at rest: what the Job sees.
        let path = format!("/manifest/files?q={}&session_id={}", super::wire::encoded(&query), super::wire::encoded(id));
        self.get(
            path,
            window,
            cx,
            Box::new(move |this, answer, _, cx| {
                if let Ok(found) = answer.and_then(|bytes| ipc::decode::<ipc::FilesFound>("FilesFound", &bytes).map_err(|why| why.to_string())) {
                    this.panes.found.insert(key, found.paths);
                    cx.notify();
                }
            }),
        );
    }

    /// The Files search for the Job on screen, holding what was last typed in it.
    fn keep_search(&mut self, id: &SharedString, window: &mut Window, cx: &mut Context<Self>) {
        if self.panes.search.as_ref().is_some_and(|search| search.job == *id) {
            return;
        }
        let field = cx.new(|cx| InputState::new(window, cx).placeholder("Search files"));
        let held = self.files_query(id);
        if !held.is_empty() {
            field.update(cx, |field, cx| field.set_value(held, window, cx));
        }
        let job = id.clone();
        let typed = cx.subscribe_in(&field, window, move |this, field, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::Change) {
                let query = field.read(cx).value().to_string();
                this.panes.files_query.insert(job.clone(), query);
                this.want_found(&job.clone(), window, cx);
                cx.notify();
            }
        });
        self.panes.search = Some(Search { job: id.clone(), field, _typed: typed });
    }

    fn pick_source(&mut self, at: Option<gpui::Point<gpui::Pixels>>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.shown.clone() else { return };
        let chosen = self.source(&id, cx).map(|one| one.value);
        let sources = self.sources(&id, cx);
        let entries = sources
            .iter()
            .zip(SOURCE_IDS)
            .map(|(one, menu_id)| Entry::Choice { id: menu_id, label: one.label.clone().into(), on: Some(&one.value) == chosen.as_ref() })
            .collect();
        let at = at.unwrap_or_else(|| window.mouse_position());
        let back = window.focused(cx);
        self.open_button_menu("Changes from", entries, at, back, move |this, picked, window, cx| {
            let Some(id) = this.shown.clone() else { return };
            let Some(ix) = SOURCE_IDS.iter().position(|one| *one == picked) else { return };
            if let Some(one) = this.sources(&id, cx).into_iter().nth(ix) {
                this.panes.changes_from.insert(id, one.value);
                this.want_pane_reads(window, cx);
                cx.notify();
            }
        }, window, cx);
    }

    // ---- bodies ------------------------------------------------------------------------------------

    /// Plan, which took in Spine, Done and Open: the workflow with its picker at the head, the Brief folded to one line,
    /// then the plan's track, live once he approved it, or the thread's card with its answers while it waits on him, or the
    /// workflow's steps where the Job has no plan, each row with
    /// its menu; what has not landed and what Fleet is to do; and Everything made, folded at the foot. A done step opens to
    /// the gate that closed after it and what it made. With neither a plan nor a workflow's steps, the head and the Brief, then
    /// what has not landed and Everything made, as Open and Done drew them for any Job; with none of them, no body.
    pub(super) fn pane_plan(&self, id: &SharedString, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let job = self.record(id, cx)?;
        let work = self.work(job, cx);
        let plan = job.plan.as_ref().filter(|plan| !plan.groups.is_empty());
        let brief = self.plan_brief(id, job, look, cx);
        let scope = format!("pane:{id}");
        // A plan's Job on a stepped workflow has no rows to carry its steps' acts, so they stand on the head's line.
        let stepped = plan.is_some() && work.stepped();
        let head = work.head().then(|| {
            let acts = if stepped { self.flow_head(&scope, &work, job.hosted.is_some(), look, cx) } else { Vec::new() };
            div().flex().items_center().gap(look.length(token::SPACE_2)).min_w_0().children(self.workflow_named(&work, look, cx)).children(acts)
        });
        let column = div().id("pane-plan").flex().flex_col().gap(look.length(token::SPACE_2)).text_size(look.length(token::TEXT_XS));
        let pressed = |key: &str| self.panes.plan_open.contains(key);
        let flip: Rc<dyn Fn(&mut JobView, &str, &mut Context<JobView>)> = Rc::new(|this, key, cx| {
            if !this.panes.plan_open.remove(key) {
                this.panes.plan_open.insert(key.to_string());
            }
            cx.notify();
        });
        // A workflow with no step set, or no workflow, and no plan: no track, but a Mod Job's mods, a report or a stacked
        // branch still show here, as Done and Open showed them for any Job.
        if plan.is_none() && !work.stepped() {
            let open = self.open_work(id, job, look, cx);
            let (_, toggle, made) = self.done_parts(id, look, cx);
            let made = made.map(|made| self.everything_made(&scope, toggle, made, flip.clone(), look, cx));
            let any = head.is_some() || brief.is_some() || open.is_some() || made.is_some();
            return any.then(|| labelled(column.children(head).children(brief).children(open).children(made), Role::Region, "Plan").into_any_element());
        }
        let mut column = column.children(head).children(brief);
        match plan {
            Some(plan) => {
                let rows = rows_of(plan, plan.approved);
                let landed = rows.iter().any(|row| matches!(row, Row::Landed));
                let (said, ink) = match (plan.approved, landed) {
                    (false, _) => ("Plan to approve", token::STEP_WAITING),
                    (true, false) => ("Plan approved \u{b7} working", token::STEP_RUNNING),
                    (true, true) => ("Landed", token::STEP_ADVANCED),
                };
                let done: Vec<&ipc::SessionPlanGroup> = rows.iter().filter_map(|row| if let Row::Step { group, stand: Stand::Done, .. } = row { Some(*group) } else { None }).collect();
                let headline = plan.headline.clone().filter(|line| !line.trim().is_empty()).unwrap_or_else(|| first_sentence(&plan.summary));
                // A gate that closed after a done step heads what it opens to, with the fact Fleet saw close it and when.
                let gates: Vec<Stretch> = if plan.approved { stretches_of(&plan.groups, plan.held.as_ref()) } else { Vec::new() };
                let under = |group: &ipc::SessionPlanGroup| -> Option<AnyElement> {
                    let opened = done.iter().any(|one| one.id == group.id) && pressed(&format!("{scope}:step:{}", group.id));
                    if !opened {
                        return None;
                    }
                    let key = format!("{scope}:gate:{}", group.id);
                    let gate = gates.iter().find(|one| one.groups.last().is_some_and(|last| last.id == group.id)).and_then(|one| self.gate_closed(one.gate.as_ref(), &key, look, cx));
                    let made = self.made_by(id, group, &done, look, cx);
                    (gate.is_some() || made.is_some()).then(|| div().flex().flex_col().children(gate).children(made).into_any_element())
                };
                // A plan waiting on him is the thread's card, answers and all, so it reads the same everywhere.
                if !plan.approved {
                    column = column.child(self.plan_on_tab(id, plan, look, cx));
                    column = column.children(self.open_work(id, job, look, cx));
                    return Some(labelled(column, Role::Region, "Plan").into_any_element());
                }
                let track = self.plan_track(Track { scope: scope.clone(), plan, live: plan.approved, changes: None, ground: token::BG_BASE }, Hooks { pressed: &pressed, flip: flip.clone(), beside: &|_| None, under: &under, menu: true }, look, cx);
                column = column
                    .child(div().text_size(look.length(token::TEXT_2XS)).line_height(look.length(token::LEADING_2XS)).text_color(look.color(ink)).child(said))
                    .children((!headline.is_empty()).then(|| {
                        div()
                            .text_size(look.length(token::TEXT_BASE))
                            .line_height(look.length(token::LEADING_BASE))
                            .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                            .text_color(look.color(token::FG_DEFAULT))
                            .child(SharedString::from(headline))
                    }))
                    .child(track);
            }
            None => {
                let can = job.hosted.is_some();
                let last = work.steps.len().saturating_sub(1);
                let steps: Vec<FlowRow> = work
                    .steps
                    .iter()
                    .enumerate()
                    .map(|(step, name)| {
                        let state = work.state(step);
                        let skipped = work.skipped.contains(&step) && step != last;
                        let stand = match state {
                            StretchState::Done => Stand::Done,
                            StretchState::Now => Stand::Now,
                            StretchState::Next => Stand::Open,
                        };
                        FlowRow { step, name: name.clone(), stand, skipped, skip: can && step != last, jump: can && state == StretchState::Next && !skipped }
                    })
                    .collect();
                column = column.child(self.flow_track(&scope, &steps, token::BG_BASE, look, cx));
            }
        }
        column = column.children(self.open_work(id, job, look, cx));
        let (_, toggle, made) = self.done_parts(id, look, cx);
        column = column.children(made.map(|made| self.everything_made(&scope, toggle, made, flip.clone(), look, cx)));
        Some(labelled(column, Role::Region, "Plan").into_any_element())
    }

    /// Everything the Job made, Done's list taken in by the Plan tab: one line at its foot that a press, Enter or Space opens
    /// to the list, By step or By kind.
    fn everything_made(&self, scope: &str, toggle: AnyElement, made: AnyElement, flip: Rc<dyn Fn(&mut JobView, &str, &mut Context<JobView>)>, look: &Look, cx: &Context<Self>) -> AnyElement {
        let key = format!("{scope}:made");
        let open = self.panes.plan_open.contains(&key);
        let (by_press, by_key, press_key, key_key) = (flip.clone(), flip, key.clone(), key.clone());
        let line = div()
            .id(SharedString::from(key.clone()))
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .min_h(look.length(token::H_ROW))
            .px(look.length(token::SPACE_1))
            .rounded(look.length(token::RADIUS_MD))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(gpui::transparent_black())
            .text_size(look.length(token::TEXT_XS))
            .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
            .text_color(look.color(token::FG_MUTED))
            .cursor_pointer()
            .focusable()
            .tab_stop(true)
            .hover(|style| style.bg(look.color(token::BG_HOVER)).text_color(look.color(token::FG_DEFAULT)))
            .focus_visible(|style| style.border_color(look.color(token::ACCENT)))
            .aria_expanded(open)
            .child(glyph(look, if open { "chevron-down" } else { "chevron-right" }, Size::Small, look.color(token::FG_SUBTLE)))
            .child("Everything made")
            .on_click(cx.listener(move |this, _, _, cx| by_press(this, press_key.as_str(), cx)))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| {
                let keys = &event.keystroke;
                if matches!(keys.key.as_str(), "enter" | "space") && !keys.modifiers.modified() {
                    cx.stop_propagation();
                    by_key(this, key_key.as_str(), cx);
                }
            }));
        let body = open.then(|| {
            labelled(
                div().id(SharedString::from(format!("{key}:list"))).flex().flex_col().gap(look.length(token::SPACE_2)).pl(look.length(token::SPACE_4)).child(div().flex().child(toggle)).child(made),
                Role::Group,
                "Everything made",
            )
        });
        div().flex().flex_col().gap(look.length(token::SPACE_1)).pt(look.length(token::SPACE_2)).child(labelled(line, Role::Button, "Everything made")).children(body).into_any_element()
    }

    /// Checks: the runs of Checks the agent ran, newest first, each opening its Check (`ChecksLayer`).
    pub(super) fn pane_checks(&self, id: &SharedString, look: &Look, cx: &Context<Self>) -> AnyElement {
        let rows = self.check_rows(id, cx);
        let runs = rows.iter().filter_map(|row| {
            let SessionRow::Check { id: row_id, at, name, run, state, .. } = row else { return None };
            let (kind, mark, ink, said) = check_row_look(*state);
            let spinning = *state == SessionCheckState::Running;
            let glyph_drawn: AnyElement = if spinning {
                glyph16(look, kind, look.color(token::FG_MUTED))
                    .with_animation(SharedString::from(format!("pane-check-turn:{row_id}")), Animation::new(look.duration(token::DURATION_SPIN)).repeat(), |mark, delta| {
                        mark.with_transformation(gpui::Transformation::rotate(gpui::percentage(delta)))
                    })
                    .into_any_element()
            } else {
                glyph16(look, kind, look.color(token::FG_MUTED)).into_any_element()
            };
            let (name, run) = (name.clone(), *run);
            let label = format!("{name}, {}", said.to_lowercase());
            Some(labelled(
                div()
                    .id(SharedString::from(format!("pane-check:{row_id}")))
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_3))
                    .min_h(look.length(token::H_ROW))
                    .px(look.length(token::SPACE_2))
                    .py(look.length(token::SPACE_1))
                    .rounded(look.length(token::RADIUS_MD))
                    .text_size(look.length(token::TEXT_SM))
                    .cursor_pointer()
                    .hover(|style| style.bg(look.color(token::BG_HOVER)))
                    .child(div().flex_none().w(look.length(token::SPACE_6)).flex().justify_center().child(glyph_drawn))
                    .child(div().flex_1().min_w_0().truncate().text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(name.clone())))
                    .child(
                        div()
                            .flex_shrink_0()
                            .min_w_0()
                            .max_w(look.length(token::SPACE_12) * 6.)
                            .truncate()
                            .font_family(mono(look))
                            .text_size(look.length(token::TEXT_2XS))
                            .text_color(look.color(token::FG_SUBTLE))
                            .child(SharedString::from(at.as_str().to_string())),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("pane-check-mark:{row_id}")))
                            .flex_none()
                            .min_w(look.length(token::SPACE_4))
                            .flex()
                            .justify_end()
                            .tooltip(tip(said))
                            .child(glyph(look, mark, Size::Small, look.color(ink))),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| this.open_check(name.clone(), run, window, cx))),
                Role::Button,
                label,
            ))
        });
        div()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_4))
            .child(
                div()
                    .px(look.length(token::SPACE_2))
                    .text_size(look.length(token::TEXT_XS))
                    .line_height(look.length(token::LEADING_XS))
                    .text_color(look.color(token::FG_MUTED))
                    .child("The agent that ran each Check gets its result when the run ends."),
            )
            .child(labelled(div().id("pane-checks").flex().flex_col().children(runs), Role::List, "Checks"))
            .into_any_element()
    }

    /// Changes: the picker of pull requests over every file's patch as the forge has it (`ChangesBody`).
    /// No pull request, no body.
    pub(super) fn pane_changes(&self, id: &SharedString, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let source = self.source(id, cx)?;
        let picker = labelled(
            div()
                .id("changes-from")
                .w_full()
                .h(look.length(token::H_CONTROL))
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .px(look.length(token::SPACE_3))
                .rounded(look.length(token::RADIUS_MD))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_DEFAULT))
                .bg(look.color(token::BG_SUNKEN))
                .text_size(look.length(token::TEXT_SM))
                .text_color(look.color(token::FG_DEFAULT))
                .cursor_pointer()
                .hover(|style| style.bg(look.color(token::BG_HOVER)))
                .child(div().flex_1().min_w_0().truncate().child(SharedString::from(source.label.clone())))
                .child(glyph(look, "chevron-down", Size::Small, look.color(token::FG_MUTED)))
                .on_click(cx.listener(|this, _, window, cx| {
                    let at = drawn(window, cx, Role::ComboBox, "Changes from").map(below_left);
                    this.pick_source(at, window, cx);
                })),
            Role::ComboBox,
            "Changes from",
        );
        let said = |words: String| div().text_size(look.length(token::TEXT_SM)).text_color(look.color(token::FG_MUTED)).child(SharedString::from(words)).into_any_element();
        let body: Option<AnyElement> = match source.branch_of.as_ref().map(|job| self.panes.branch_patches.get(job)) {
            Some(None) => None,
            Some(Some(Err(why))) => Some(said(why.clone())),
            Some(Some(Ok(read))) if read.patch.trim().is_empty() => Some(said("No changes against the base yet".into())),
            Some(Some(Ok(read))) => Some(
                div()
                    .flex()
                    .flex_col()
                    .children(branch_sections(&read.patch).into_iter().enumerate().map(|(ix, section)| {
                        let drawn = diff::drawn_of(section, |shown, total| format!("The first {shown} of {total} lines of this file."));
                        diff::unified(format!("changes:{}:{ix}", source.key()), &drawn, look)
                    }))
                    .children(read.cut.then(|| said("The rest of the branch is not shown".into())))
                    .into_any_element(),
            ),
            None => match self.panes.patches.get(&source.key()) {
            None => None,
            Some(Err(said)) => Some(div().text_size(look.length(token::TEXT_SM)).text_color(look.color(token::FG_MUTED)).child(SharedString::from(said.clone())).into_any_element()),
            Some(Ok(patches)) => Some(
                div()
                    .flex()
                    .flex_col()
                    .children(patches.files.iter().enumerate().map(|(ix, file)| diff::unified(format!("changes:{}:{ix}", source.key()), &diff::file_diff_of(&file.path, file.patch.as_deref(), file.said.as_deref()), look)))
                    .into_any_element(),
            ),
            },
        };
        Some(div().size_full().flex().flex_col().child(pick_strip(look).child(picker)).child(scroll(look, "pane-changes").children(body)).into_any_element())
    }

    /// Files: the Job's worktree as a tree, every file with nothing typed, narrowed by what is typed
    /// (`FilesBody`). A file opens read-only in its panel.
    pub(super) fn pane_files(&self, id: &SharedString, look: &Look, cx: &Context<Self>) -> AnyElement {
        let query = self.files_query(id);
        let paths = self.panes.found.get(&format!("{id}\0{query}")).cloned().unwrap_or_default();
        let field = self.panes.search.as_ref().filter(|search| search.job == *id).map(|search| {
            labelled(
                div().id("files-search").key_context(crate::keymap::TEXT_BOX).w_full().child(
                    Input::new(&search.field)
                        .h(look.length(token::H_CONTROL))
                        .rounded(look.length(token::RADIUS_MD))
                        .prefix(svg().path(icon_path("search")).size(look.length(token::SPACE_4)).text_color(look.color(token::FG_SUBTLE))),
                ),
                Role::SearchInput,
                "Search files",
            )
        });
        let mut rows: Vec<AnyElement> = Vec::new();
        self.tree_rows(id, &query, &tree_of(&paths), "", 0, look, cx, &mut rows);
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(pick_strip(look).children(field))
            .child(scroll(look, "pane-files").child(labelled(div().id("files-tree").flex().flex_col().py(look.length(token::SPACE_2)).children(rows), Role::Tree, "Files")))
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn tree_rows(&self, id: &SharedString, query: &str, nodes: &[Node], path: &str, depth: usize, look: &Look, cx: &Context<Self>, out: &mut Vec<AnyElement>) {
        for node in nodes {
            let at = format!("{path}{}", node.name);
            let row = div()
                .id(SharedString::from(format!("tree:{at}")))
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .min_h(look.length(token::H_CONTROL_SM))
                .pl(look.length(token::SPACE_3) * (depth + 1) as f32)
                .pr(look.length(token::SPACE_2))
                .font_family(mono(look))
                .text_size(look.length(token::TEXT_XS))
                .text_color(look.color(token::FG_MUTED))
                .cursor_pointer()
                .hover(|style| style.bg(look.color(token::BG_HOVER)).text_color(look.color(token::FG_DEFAULT)));
            match &node.children {
                None => {
                    let file = at.clone();
                    out.push(
                        labelled(
                            row.child(glyph16(look, "file", look.color(token::FG_MUTED))).child(div().min_w_0().truncate().child(SharedString::from(node.name.clone()))).on_click(cx.listener(move |this, _, window, cx| this.open_file(file.clone(), window, cx))),
                            Role::TreeItem,
                            format!("Open {at}"),
                        )
                        .into_any_element(),
                    );
                }
                Some(children) => {
                    let key = format!("{id}\0{query}\0{at}");
                    let open = self.panes.folders.get(&key).copied().unwrap_or(!query.is_empty() || depth < 2);
                    out.push(
                        labelled(
                            row.child(glyph16(look, if open { "folder-open" } else { "folder" }, look.color(token::FG_MUTED))).child(div().min_w_0().truncate().child(SharedString::from(node.name.clone()))).on_click(cx.listener(move |this, _, _, cx| {
                                this.panes.folders.insert(key.clone(), !open);
                                cx.notify();
                            })),
                            Role::TreeItem,
                            node.name.clone(),
                        )
                        .into_any_element(),
                    );
                    if open {
                        self.tree_rows(id, query, children, &format!("{at}/"), depth + 1, look, cx, out);
                    }
                }
            }
        }
    }

    // ---- panels ------------------------------------------------------------------------------------

    fn open_panel(&mut self, of: Of, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(of, Of::Pull(_)) {
            self.open_pull_tab(of, window, cx);
            return;
        }
        let Some(job) = self.shown.clone() else { return };
        let (tab_id, title, icon) = self.panel_tab_of(&of, &job, cx);
        // Every panel, the retro too, opens as a tab beside the thread (the owner's ruling, 4 Dec 2026).
        let pane = ViewPane::Thread;
        let focus = cx.focus_handle();
        // A panel opened from another gives the keys back where the first was opened from.
        let open = self.panes.panel.take();
        let gone = open.as_ref().map(|open| (open.job.clone(), open.tab_id.clone()));
        let back = match open {
            Some(open) => open.back,
            None => window.focused(cx),
        };
        window.focus(&focus, cx);
        self.panes.panel = Some(Panel { job: job.clone(), tab_id: tab_id.clone(), focus, back, came_from: None, of, _focused: None });
        // One panel is open at a time: the tab of the one it replaces goes, unless it is the same thing again.
        if let Some((old_job, old_id)) = gone.filter(|(old_job, old_id)| !(*old_job == job && *old_id == tab_id)) {
            self.close_view_tab(&old_job, &old_id, window, cx);
        }
        let weak = cx.weak_entity();
        let view = cx.new(|_| super::panel_tab::PanelTab::new(weak.clone(), None));
        let closed_id = tab_id.clone();
        let closed: Rc<dyn Fn(&mut Window, &mut App)> = Rc::new(move |window, cx| {
            weak.update(cx, |this, cx| this.panel_gone(&closed_id, window, cx)).ok();
        });
        let tab = ViewTab { id: tab_id, title, glyph: icon, view: view.into(), menu: Vec::new(), closing: None, closed: Some(closed), renamed: None };
        self.open_view_tab_in(&job, pane, tab, true, cx);
    }

    /// A pull request opens in a tab of its own beside any other open one. Opened while an issue's panel is open, it
    /// takes that panel's place, with Back to the issue in its first line (`openInPanel`).
    fn open_pull_tab(&mut self, of: Of, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = self.shown.clone() else { return };
        let (tab_id, title, icon) = self.panel_tab_of(&of, &job, cx);
        let focus = cx.focus_handle();
        let issue = self.panes.panel.take_if(|open| matches!(open.of, Of::Issue(_)));
        let came_from = issue.as_ref().and_then(|open| match &open.of {
            Of::Issue(issue) => Some(issue.item.clone()),
            _ => None,
        });
        let back = match &issue {
            Some(open) => open.back.clone(),
            None => window.focused(cx),
        };
        window.focus(&focus, cx);
        let at: PullAt = (job.clone(), tab_id.clone());
        let focused = cx.on_focus_in(&focus, window, {
            let at = at.clone();
            move |this, _, _| this.hold_pull(at.clone())
        });
        self.panes.pulls.push(Panel { job: job.clone(), tab_id: tab_id.clone(), focus, back, came_from, of, _focused: Some(focused) });
        self.hold_pull(at.clone());
        if let Some(issue) = issue {
            self.close_view_tab(&issue.job, &issue.tab_id, window, cx);
        }
        let weak = cx.weak_entity();
        let view = cx.new(|_| super::panel_tab::PanelTab::new(weak.clone(), Some(at.clone())));
        let closed: Rc<dyn Fn(&mut Window, &mut App)> = Rc::new(move |window, cx| {
            weak.update(cx, |this, cx| this.pull_gone(&at, window, cx)).ok();
        });
        let tab = ViewTab { id: tab_id, title, glyph: icon, view: view.into(), menu: Vec::new(), closing: None, closed: Some(closed), renamed: None };
        self.open_view_tab_in(&job, ViewPane::Thread, tab, true, cx);
    }

    /// Bring the shown Job's open pull request tab `id` forward as it was left, and say whether there is one.
    pub(super) fn front_pull(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(job) = self.shown.clone() else { return false };
        let Some(focus) = self.panes.pulls.iter().find(|open| open.job == job && open.tab_id == id).map(|open| open.focus.clone()) else { return false };
        self.hold_pull((job.clone(), id.to_string()));
        self.front_view_tab(&job, id, cx);
        window.focus(&focus, cx);
        cx.notify();
        true
    }

    /// The pull request the panel's acts work on is now `at`.
    pub(super) fn hold_pull(&self, at: PullAt) {
        self.panes.pull_at.replace(Some(at));
    }

    /// The pull request the panel's acts work on, where one is open.
    pub(super) fn held_pull_at(&self) -> Option<PullAt> {
        self.panes.pull_at.borrow().clone()
    }

    /// Every pull request open in a tab.
    pub(super) fn pull_tabs(&self) -> Vec<PullAt> {
        self.panes.pulls.iter().map(|open| (open.job.clone(), open.tab_id.clone())).collect()
    }

    /// Every open pull request's panel.
    pub(super) fn pull_panels_mut(&mut self) -> impl Iterator<Item = &mut super::pr_panel::PullPanel> {
        self.panes.pulls.iter_mut().filter_map(|open| match &mut open.of {
            Of::Pull(panel) => Some(panel.as_mut()),
            _ => None,
        })
    }

    /// Run `act` with pull request `at` as the one the panel's acts work on, as when its answer or its timer comes in,
    /// then give back the one held before, unless `act` moved it.
    pub(super) fn with_pull<R>(&mut self, at: Option<PullAt>, act: impl FnOnce(&mut Self) -> R) -> R {
        let was = self.panes.pull_at.replace(at.clone());
        let done = act(self);
        if *self.panes.pull_at.borrow() == at {
            let back = was.filter(|was| self.panes.pulls.iter().any(|open| open.job == was.0 && open.tab_id == was.1));
            self.panes.pull_at.replace(back);
        }
        done
    }

    /// Draw with pull request `at` as the one the panel's acts work on: its tab draws its own.
    fn drawing_pull<R>(&self, at: PullAt, draw: impl FnOnce(&Self) -> R) -> R {
        let was = self.panes.pull_at.replace(Some(at));
        let drawn = draw(self);
        self.panes.pull_at.replace(was);
        drawn
    }

    /// A pull request's tab has closed: its panel is let go, and the keys go back where it was opened from if they were in it.
    fn pull_gone(&mut self, at: &PullAt, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.panes.pulls.iter().position(|open| open.job == at.0 && open.tab_id == at.1) else { return };
        let gone = self.panes.pulls.remove(ix);
        if self.held_pull_at().as_ref() == Some(at) {
            let next = self.panes.pulls.iter().rev().find(|open| open.job == at.0).map(|open| (open.job.clone(), open.tab_id.clone()));
            self.panes.pull_at.replace(next);
        }
        if let Some(back) = gone.back.filter(|_| gone.focus.contains_focused(window, cx) || window.focused(cx).is_none()) {
            window.focus(&back, cx);
        }
        cx.notify();
    }

    /// Close the pull request the panel's acts work on: its tab goes and the keys go back where it was opened from.
    pub(super) fn close_pull(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(at) = self.held_pull_at() else { return };
        self.close_view_tab(&at.0, &at.1, window, cx);
        self.pull_gone(&at, window, cx);
    }

    /// The keys a pull request's panel takes first: Escape clears its search, shuts its merge line or its list of notes, else closes it, then its own.
    pub(super) fn pull_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key == "escape" && self.files_searching(window, cx) && self.clear_files_search(window, cx) {
            cx.stop_propagation();
        } else if event.keystroke.key == "escape" && self.shut_queue_card(cx) {
            cx.stop_propagation();
        } else if self.notes_key(event, window, cx) {
            cx.stop_propagation();
        } else if event.keystroke.key == "escape" {
            self.close_pull(window, cx);
            cx.stop_propagation();
        } else if self.pull_panel_key(event, window, cx) {
            cx.stop_propagation();
        }
    }

    /// A panel's tab: its id, which names the thing so a second press on it brings the same tab forward, the title
    /// its sheet's head had, and a glyph for its kind.
    fn panel_tab_of(&self, of: &Of, job: &SharedString, cx: &Context<Self>) -> (String, SharedString, &'static str) {
        let file_name = |path: &str| path.rsplit('/').next().unwrap_or(path).to_string();
        match of {
            Of::File { path, .. } => (format!("panel:file:{path}"), file_name(path).into(), "file"),
            Of::Check { name, .. } => (format!("panel:check:{name}"), format!("Check {name}").into(), "shield-check"),
            Of::Pull(panel) => (super::pr_panel::pull_tab_id(&panel.pull), format!("Pull request #{}", panel.pull.number).into(), "git-pull-request"),
            Of::Issue(issue) => (format!("panel:issue:{}:{}", issue.item.manifest.as_ref().map_or("", |id| id.as_str()), issue.item.reference), format!("Issue {}", issue.item.label()).into(), "ticket"),
            Of::Bay(bay) => (format!("panel:bay:{}:{}", bay.manifest.as_str(), bay.slot), format!("Bay slot-{}", bay.slot).into(), "layout-grid"),
            Of::ClashFile(clash) => (format!("panel:clash:{}", clash.path), file_name(&clash.path).into(), "file"),
            Of::Watch(watch) => (format!("panel:watch:{}", watch.watch), format!("Watch {}", watch.name).into(), "radar"),
            Of::Rule { rule, .. } => (format!("panel:rule:{rule}"), format!("Rule: {}", self.rule_label(job, rule, cx)).into(), "scroll-text"),
            Of::Retro { .. } => ("panel:retro".into(), "Retro".into(), "scroll-text"),
            Of::Mod { name, title, .. } => (format!("panel:mod:{name}"), title.clone().into(), "box"),
        }
    }

    /// A file of the Job's repository, read-only, as Fleet reads it (`GET /sessions/repository_file`).
    /// A path a call named may be absolute, `~/` led or the repository's own; Fleet places each.
    /// The Job shown and its repository, where a file pressed in its thread opens in the viewer: on mock data only,
    /// until Fleet answers the viewer.
    pub(super) fn file_viewer_of(&self, cx: &App) -> Option<(String, String)> {
        if self.fleet.is_some() || !cx.has_global::<crate::file_view::files::Source>() {
            return None;
        }
        let job = self.shown.clone()?;
        let repository = self.record(&job, cx)?.manifest_id.clone()?;
        Some((job.to_string(), repository.as_str().to_string()))
    }

    pub(super) fn open_file(&mut self, path: String, window: &mut Window, cx: &mut Context<Self>) {
        if self.fleet.is_none() {
            let read = crate::data_source::get().repository_file(&path)
                .map(|read| read.map_or_else(|why| FileRead::Refused(Refusal::from_wire(&why)), FileRead::Text));
            self.open_panel(Of::File { path, read }, window, cx);
            return;
        }
        let Some(job) = self.shown.clone() else { return };
        self.open_panel(Of::File { path: path.clone(), read: None }, window, cx);
        let ask = format!("/sessions/repository_file?session_id={}&path={}", super::wire::encoded(&job), super::wire::encoded(&path));
        let done: super::wire::Done = Box::new(move |this, answer, _, cx| {
            let read = match answer {
                Ok(body) => match ipc::decode::<ipc::RepositoryFile>("RepositoryFile", &body) {
                    Ok(ipc::RepositoryFile::Text { text, .. }) => FileRead::Text(text),
                    Ok(ipc::RepositoryFile::Picture { .. }) => FileRead::Refused(Refusal::Binary),
                    Err(_) => FileRead::Refused(Refusal::Unreadable),
                },
                Err(_) => {
                    let code = this.refused_code.clone().unwrap_or_default();
                    FileRead::Refused(Refusal::from_wire(code.strip_prefix("fleet.repository_file_").unwrap_or(&code)))
                }
            };
            if let Some(Panel { of: Of::File { path: open, read: shown }, .. }) = this.panes.panel.as_mut() {
                if *open == path {
                    *shown = Some(read);
                    cx.notify();
                }
            }
        });
        self.get(ask, window, cx, done);
    }

    /// A file the Job showed, read-only in the side panel, as Fleet keeps it (`GET /sessions/shown`): the path the
    /// Job's ledger holds, which may lie outside its tree.
    pub(super) fn open_shown_file(&mut self, path: String, window: &mut Window, cx: &mut Context<Self>) {
        if self.fleet.is_none() {
            let read = crate::data_source::get().shown_text(&path).map_or(FileRead::Refused(Refusal::Unreadable), FileRead::Text);
            self.open_panel(Of::File { path, read: Some(read) }, window, cx);
            return;
        }
        let Some(job) = self.shown.clone() else { return };
        self.open_panel(Of::File { path: path.clone(), read: None }, window, cx);
        let ask = super::pictures::shown_path(&job, &path);
        let done: super::wire::Done = Box::new(move |this, answer, _, cx| {
            let read = match answer {
                Ok(body) => match ipc::decode::<ipc::ShownText>("ShownText", &body) {
                    Ok(shown) => FileRead::Text(shown.text),
                    Err(_) => FileRead::Refused(Refusal::Unreadable),
                },
                Err(_) => FileRead::Refused(Refusal::Unreadable),
            };
            if let Some(Panel { of: Of::File { path: open, read: shown }, .. }) = this.panes.panel.as_mut() {
                if *open == path {
                    *shown = Some(read);
                    cx.notify();
                }
            }
        });
        self.get(ask, window, cx, done);
    }

    /// A Check the agent ran: its runs in this Job, and the pressed run's log, read again while it runs.
    pub(super) fn open_check(&mut self, name: String, run: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = self.shown.clone() else { return };
        let running = self.check_rows(&job, cx).iter().any(|row| matches!(row, SessionRow::Check { run: one, state: SessionCheckState::Running, .. } if *one == run));
        let (output, poll) = match self.port(cx) {
            None => (crate::data_source::get().check_output(run).map(Ok), None),
            Some(port) => {
                let path = format!("/sessions/checks/{run}/output");
                let poll = cx.spawn(async move |this, cx| loop {
                    let path = path.clone();
                    let answer = cx
                        .background_executor()
                        .spawn(async move {
                            let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|why| why.to_string())?;
                            let (status, bytes) = runtime.block_on(crate::transport::get(port, &path))?;
                            if !(200..300).contains(&status) {
                                return Err(super::wire::reason(status, &bytes));
                            }
                            ipc::decode::<CheckOutput>("CheckOutput", &bytes).map_err(|why| why.to_string())
                        })
                        .await;
                    let still = this.update(cx, |this, cx| {
                        let Some(Panel { of: Of::Check { run: open, output, .. }, .. }) = this.panes.panel.as_mut() else { return false };
                        if *open != run {
                            return false;
                        }
                        *output = Some(answer);
                        cx.notify();
                        true
                    });
                    if !still.unwrap_or(false) || !running {
                        return;
                    }
                    cx.background_executor().timer(EVERY).await;
                });
                (None, Some(poll))
            }
        };
        self.open_panel(Of::Check { name, run, tab: CheckTab::Runs, output, _poll: poll }, window, cx);
    }

    /// A pull request's panel, opened from its row.
    pub(super) fn open_pull_panel(&mut self, panel: super::pr_panel::PullPanel, window: &mut Window, cx: &mut Context<Self>) {
        self.open_panel(Of::Pull(Box::new(panel)), window, cx);
    }

    /// An issue's panel, opened from its row.
    pub(super) fn open_issue_panel(&mut self, panel: super::issues::IssuePanel, window: &mut Window, cx: &mut Context<Self>) {
        self.open_panel(Of::Issue(Box::new(panel)), window, cx);
    }

    /// A bay's panel, opened from its Berth.
    pub(super) fn open_bay_panel(&mut self, panel: super::bays::BayPanel, window: &mut Window, cx: &mut Context<Self>) {
        self.open_panel(Of::Bay(Box::new(panel)), window, cx);
    }

    pub(super) fn bay_panel_mut(&mut self) -> Option<&mut super::bays::BayPanel> {
        match self.panes.panel.as_mut() {
            Some(Panel { of: Of::Bay(panel), .. }) => Some(panel),
            _ => None,
        }
    }

    /// A clash's file, opened from its chip.
    pub(super) fn open_clash_panel(&mut self, panel: super::bays::ClashFilePanel, window: &mut Window, cx: &mut Context<Self>) {
        self.open_panel(Of::ClashFile(Box::new(panel)), window, cx);
    }

    pub(super) fn clash_panel_mut(&mut self) -> Option<&mut super::bays::ClashFilePanel> {
        match self.panes.panel.as_mut() {
            Some(Panel { of: Of::ClashFile(panel), .. }) => Some(panel),
            _ => None,
        }
    }

    /// A watch's panel, opened from its Watching row.
    pub(super) fn open_watch(&mut self, panel: super::watching::WatchPanel, window: &mut Window, cx: &mut Context<Self>) {
        self.open_panel(Of::Watch(Box::new(panel)), window, cx);
    }

    /// A rule's acts, opened as a rule with acts Fleet kept is picked (`ActsPanel`).
    pub(super) fn open_rule_panel(&mut self, job: SharedString, rule: String, window: &mut Window, cx: &mut Context<Self>) {
        self.open_panel(Of::Rule { job, rule }, window, cx);
    }

    /// A Job's retro, opened from its done card's row.
    pub(super) fn open_retro_panel(&mut self, job: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        self.open_panel(Of::Retro { job }, window, cx);
    }

    /// The Job whose retro is the open panel.
    fn retro_panel(&self) -> Option<SharedString> {
        match self.panes.panel.as_ref() {
            Some(Panel { of: Of::Retro { job }, .. }) => Some(job.clone()),
            _ => None,
        }
    }

    /// A mod's panel, opened from its row (`openMod`).
    pub(super) fn open_mod(&mut self, name: String, title: String, kind: ipc::ModKind, window: &mut Window, cx: &mut Context<Self>) {
        self.open_panel(Of::Mod { name, title, kind }, window, cx);
    }

    pub(super) fn watch_panel(&self) -> Option<&super::watching::WatchPanel> {
        match self.panes.panel.as_ref() {
            Some(Panel { of: Of::Watch(panel), .. }) => Some(panel),
            _ => None,
        }
    }

    /// The keys go back to the panel itself, as when a pressed control in it goes away.
    pub(super) fn keys_to_panel(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(panel) = self.panes.panel.as_ref() {
            window.focus(&panel.focus, cx);
        }
    }

    pub(super) fn watch_panel_mut(&mut self) -> Option<&mut super::watching::WatchPanel> {
        match self.panes.panel.as_mut() {
            Some(Panel { of: Of::Watch(panel), .. }) => Some(panel),
            _ => None,
        }
    }

    /// A log of the Job's, in the file panel. Only the mock reads one: Fleet serves no Job log.
    pub(super) fn open_log(&mut self, path: String, window: &mut Window, cx: &mut Context<Self>) {
        self.open_file(path, window, cx);
    }

    pub(super) fn issue_panel(&self) -> Option<&super::issues::IssuePanel> {
        match self.panes.panel.as_ref() {
            Some(Panel { of: Of::Issue(panel), .. }) => Some(panel),
            _ => None,
        }
    }

    pub(super) fn issue_panel_mut(&mut self) -> Option<&mut super::issues::IssuePanel> {
        match self.panes.panel.as_mut() {
            Some(Panel { of: Of::Issue(panel), .. }) => Some(panel),
            _ => None,
        }
    }

    /// The issue the held pull request was opened from, where it was.
    pub(super) fn panel_came_from(&self) -> Option<&super::issues::IssueItem> {
        self.held_pull()?.came_from.as_ref()
    }

    fn held_pull(&self) -> Option<&Panel> {
        let (job, id) = self.held_pull_at()?;
        self.panes.pulls.iter().find(|open| open.job == job && open.tab_id == id)
    }

    /// The pull request the panel's acts work on.
    pub(super) fn pull_panel(&self) -> Option<&super::pr_panel::PullPanel> {
        match self.held_pull() {
            Some(Panel { of: Of::Pull(panel), .. }) => Some(panel),
            _ => None,
        }
    }

    pub(super) fn pull_panel_mut(&mut self) -> Option<&mut super::pr_panel::PullPanel> {
        let (job, id) = self.held_pull_at()?;
        match self.panes.pulls.iter_mut().find(|open| open.job == job && open.tab_id == id) {
            Some(Panel { of: Of::Pull(panel), .. }) => Some(panel),
            _ => None,
        }
    }

    /// The held pull request panel with the focus its sheet keeps.
    pub(super) fn pull_panel_focus(&self) -> Option<(FocusHandle, &super::pr_panel::PullPanel)> {
        match self.held_pull() {
            Some(Panel { of: Of::Pull(panel), focus, .. }) => Some((focus.clone(), panel)),
            _ => None,
        }
    }

    /// Close the open panel: its tab goes and the keys go back to where they were.
    pub(super) fn close_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((job, id)) = self.panes.panel.as_ref().map(|panel| (panel.job.clone(), panel.tab_id.clone())) else { return };
        self.close_view_tab(&job, &id, window, cx);
        self.panel_gone(&id, window, cx);
    }

    /// The tab `id` has closed, by its × or by [`Self::close_panel`]: the panel it held is let go, and the keys go back.
    /// A tab that held a panel since replaced leaves the new one be.
    pub(super) fn panel_gone(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.panes.panel.as_ref().is_none_or(|panel| panel.tab_id != id) {
            return;
        }
        if let Some(back) = self.panes.panel.take().and_then(|panel| panel.back) {
            window.focus(&back, cx);
        }
        cx.notify();
    }

    pub(super) fn panel_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        let plain = !event.keystroke.modifiers.modified();
        let retro = self.retro_panel();
        if key == "escape" {
            // In the retro's Find box, or on its chips or Group menu, Esc is the list's before it closes the tab.
            if retro.as_ref().is_some_and(|job| self.list_holds_escape(job, super::side_list::Tab::Retro, window, cx)) {
                return;
            }
            // Esc unticks the retro's items first, and a second Esc closes it.
            if !retro.as_ref().is_some_and(|job| self.retro_clear(job, cx)) {
                self.close_panel(window, cx);
            }
            cx.stop_propagation();
        } else if let Some(job) = retro.as_ref().filter(|_| key == "enter" && event.keystroke.modifiers.platform && !event.keystroke.modifiers.alt && !event.keystroke.modifiers.control) {
            self.retro_together(job, window, cx);
            cx.stop_propagation();
        } else if let Some((job, item)) = retro.as_ref().filter(|_| key == "space" && plain).and_then(|job| self.retro_focused(job, window, cx).map(|item| (job, item))) {
            self.retro_tick(job, &item, cx);
            cx.stop_propagation();
        } else if matches!(key, "[" | "]") && !event.keystroke.modifiers.modified() && self.issue_panel().is_some() {
            self.issue_panel_key(cx);
            cx.stop_propagation();
        } else if matches!(key, "[" | "]") && !event.keystroke.modifiers.modified() && self.watch_panel().is_some() {
            self.watch_panel_key(key == "[", window, cx);
            cx.stop_propagation();
        } else if matches!(key, "[" | "]") && !event.keystroke.modifiers.modified() {
            if let Some(Panel { of: Of::Check { tab, .. }, .. }) = self.panes.panel.as_mut() {
                *tab = if *tab == CheckTab::Runs { CheckTab::Log } else { CheckTab::Runs };
                cx.stop_propagation();
                cx.notify();
            }
        }
    }

    /// The panel a pane's row opened, as the body of its tab beside the thread. `width` is the pane's, as last drawn.
    /// The subtitle (a file's path, a manifest) is its first line; the tab's own title is the panel's.
    pub(super) fn render_panel_tab(&self, width: Pixels, pull: Option<PullAt>, window: &mut Window, cx: &Context<Self>) -> AnyElement {
        if let Some(at) = pull {
            return self.drawing_pull(at, |this| this.render_pull_panel(width, cx)).unwrap_or_else(|| div().into_any_element());
        }
        let Some(panel) = self.panes.panel.as_ref() else { return div().into_any_element() };
        let look = cx.look();
        let look = &look;
        let (title, subtitle, body): (SharedString, Option<SharedString>, AnyElement) = match &panel.of {
            Of::Pull(_) => return div().into_any_element(),
            Of::File { path, read } => {
                let name = path.rsplit('/').next().unwrap_or(path).to_string();
                (name.into(), Some(path.clone().into()), Self::file_body(read.as_ref(), look))
            }
            Of::Check { name, run, tab, output, .. } => (format!("Check {name}").into(), None, Self::check_body(name, *run, *tab, output.as_ref(), &Self::runs_of(self.check_rows(&panel.job, cx), name), look, |which| {
                cx.listener(move |this, _, _, cx| {
                    if let Some(Panel { of: Of::Check { tab, .. }, .. }) = this.panes.panel.as_mut() {
                        *tab = which;
                        cx.notify();
                    }
                })
            })),
            Of::Issue(issue) => (format!("Issue {}", issue.item.label()).into(), issue.item.manifest.as_ref().map(|id| id.as_str().to_string().into()), self.issue_body(issue, look, cx)),
            Of::Bay(bay) => (format!("Bay slot-{}", bay.slot).into(), Some(bay.manifest.as_str().to_string().into()), self.bay_body(bay, look, cx)),
            Of::ClashFile(clash) => {
                let name = clash.path.rsplit('/').next().unwrap_or(&clash.path).to_string();
                (name.into(), Some(clash.path.clone().into()), self.clash_file_body(clash, look, cx))
            }
            Of::Watch(watch) => (format!("Watch {}", watch.name).into(), None, self.watch_body(watch, look, cx)),
            Of::Rule { job, rule } => (format!("Rule: {}", self.rule_label(job, rule, cx)).into(), None, self.rule_body(job, rule, look, cx)),
            Of::Retro { job } => ("Retro".into(), None, self.retro_body(job, look, window, cx)),
            Of::Mod { name, title, kind } => (title.clone().into(), None, self.mod_body(name, title, *kind, look, cx)),
        };
        let subtitle = subtitle.map(|path| {
            div()
                .flex_none()
                .truncate()
                .px(look.length(token::SPACE_4))
                .py(look.length(token::SPACE_2))
                .border_b(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_DEFAULT))
                .font_family(mono(look))
                .text_size(look.length(token::TEXT_XS))
                .text_color(look.color(token::FG_MUTED))
                .child(path)
        });
        labelled(
            div()
                .id("pane-panel")
                .track_focus(&panel.focus)
                .capture_key_down(cx.listener(Self::panel_key_down))
                .size_full()
                .flex()
                .flex_col()
                .overflow_hidden()
                .text_size(look.length(token::TEXT_SM))
                .line_height(look.length(token::LEADING_SM))
                .text_color(look.color(token::FG_DEFAULT))
                .children(subtitle)
                .child(body),
            Role::Region,
            title,
        )
        .into_any_element()
    }

    /// The file: its lines under their numbers, or why it was not opened (`FileBody`, read-only).
    pub(super) fn file_body(read: Option<&FileRead>, look: &Look) -> AnyElement {
        let body = div().id("file-body").flex_1().min_h_0().overflow_y_scroll();
        match read {
            None => body.into_any_element(),
            Some(FileRead::Refused(why)) => body
                .p(look.length(token::PAD_CARD))
                .child(labelled(
                    div().id("pane-file-refused")
                        .flex()
                        .flex_col()
                        .gap(look.length(token::SPACE_1))
                        .p(look.length(token::SPACE_3))
                        .rounded(look.length(token::RADIUS_LG))
                        .border(look.length(token::BORDER_WIDTH))
                        .border_color(look.color(token::STATUS_ESCALATED))
                        .bg(look.color(token::STATUS_ESCALATED_BG))
                        .child(div().font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).text_color(look.color(token::STATUS_ESCALATED)).child("Not opened"))
                        .child(div().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).text_color(look.color(token::FG_MUTED)).child(why.said())),
                    Role::Alert,
                    "Not opened",
                ))
                .into_any_element(),
            Some(FileRead::Text(text)) => {
                let lines: Vec<&str> = text.strip_suffix('\n').unwrap_or(text).split('\n').collect();
                let numbers = lines.iter().enumerate().map(|(ix, _)| div().child(SharedString::from((ix + 1).to_string())));
                let words = lines.iter().map(|line| div().px(look.length(token::SPACE_3)).whitespace_nowrap().child(SharedString::from(line.to_string())));
                body.child(
                    div()
                        .flex()
                        .min_h_full()
                        .font_family(mono(look))
                        .text_size(look.length(token::TEXT_XS))
                        .line_height(look.length(token::LEADING_XS))
                        .child(
                            div()
                                .flex_none()
                                .flex()
                                .flex_col()
                                .items_end()
                                .min_w(look.length(token::SPACE_8))
                                .py(look.length(token::SPACE_2))
                                .pl(look.length(token::SPACE_3))
                                .pr(look.length(token::SPACE_2))
                                .bg(look.color(token::BG_SUNKEN))
                                .text_color(look.color(token::FG_SUBTLE))
                                .children(numbers),
                        )
                        .child(div().id("file-lines").flex_1().min_w_0().overflow_x_scroll().py(look.length(token::SPACE_2)).child(div().flex().flex_col().children(words))),
                )
                .into_any_element()
            }
        }
    }

    /// The runs of the Check named `name`, from a Job's Check rows: run, state and when it started.
    pub(super) fn runs_of(rows: Vec<SessionRow>, name: &str) -> Vec<(u64, SessionCheckState, String)> {
        rows.into_iter()
            .filter_map(|row| match row {
                SessionRow::Check { name: one, run, state, at, .. } if one == name => Some((run, state, at.as_str().to_string())),
                _ => None,
            })
            .collect()
    }

    /// The Check: its name and state, then Runs and Log (`CheckPanel`). `pick` makes the press that shows a tab.
    pub(super) fn check_body<F>(name: &str, run: u64, tab: CheckTab, output: Option<&Result<CheckOutput, String>>, runs: &[(u64, SessionCheckState, String)], look: &Look, pick: impl Fn(CheckTab) -> F) -> AnyElement
    where
        F: Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
    {
        let state = runs.iter().find(|(one, ..)| *one == run).map_or(SessionCheckState::Running, |(_, state, _)| *state);
        let (icon, said, hue, ground) = check_badge(state);
        let badge = labelled(
            div().id("pane-check-badge")
                .flex_none()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_1))
                .h(look.length(token::H_BADGE))
                .px(look.length(token::SPACE_2))
                .rounded(look.length(token::RADIUS_SM))
                .bg(look.color(ground))
                .text_color(look.color(hue))
                .text_size(look.length(token::TEXT_2XS))
                .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                .child(glyph(look, icon, Size::Small, look.color(hue)))
                .child(said),
            Role::Status,
            said,
        );
        let tab_button = |which: CheckTab, word: &'static str| {
            let front = which == tab;
            labelled(
                div()
                    .id(SharedString::from(format!("check-tab:{word}")))
                    .px(look.length(token::SPACE_3))
                    .py(look.length(token::SPACE_2))
                    .text_size(look.length(token::TEXT_SM))
                    .font_weight(FontWeight(look.number(if front { token::WEIGHT_HEADING } else { token::WEIGHT_MEDIUM })))
                    .text_color(look.color(if front { token::FG_DEFAULT } else { token::FG_MUTED }))
                    .border_b(look.length(token::BORDER_WIDTH) * 2.)
                    .border_color(if front { look.color(token::ACCENT) } else { gpui::transparent_black() })
                    .cursor_pointer()
                    .hover(|style| style.text_color(look.color(token::FG_DEFAULT)))
                    .on_click(pick(which))
                    .child(word),
                Role::Tab,
                word,
            )
        };
        let tabs = div().id("pane-check-tabs").flex().border_b(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_SUBTLE)).child(tab_button(CheckTab::Runs, "Runs")).child(tab_button(CheckTab::Log, "Log"));
        let now = chrono::Local::now();
        let shown: AnyElement = match tab {
            CheckTab::Runs => labelled(
                div().id("check-runs").flex().flex_col().children(runs.iter().enumerate().map(|(ix, (one, state, at))| {
                    let (_, mark, ink, said) = check_row_look(*state);
                    div()
                        .id(SharedString::from(format!("check-run:{one}")))
                        .flex()
                        .items_start()
                        .gap(look.length(token::SPACE_3))
                        .py(look.length(token::SPACE_2))
                        .when(ix + 1 < runs.len(), |row| row.border_b(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_SUBTLE)))
                        .text_size(look.length(token::TEXT_XS))
                        .line_height(look.length(token::LEADING_XS))
                        .text_color(look.color(token::FG_MUTED))
                        .child(div().id(SharedString::from(format!("check-run-mark:{one}"))).flex_none().h(look.length(token::LEADING_XS)).flex().items_center().tooltip(tip(said)).child(glyph(look, mark, Size::Small, look.color(ink))))
                        // The time is what the row is for: it is never cut, and the age drops under it where the row is narrow.
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_wrap()
                                .justify_between()
                                .gap_x(look.length(token::SPACE_3))
                                .child(div().flex_none().whitespace_nowrap().font_family(mono(look)).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(clock(at, now).unwrap_or_else(|| at.clone()))))
                                .child(div().flex_none().whitespace_nowrap().child(SharedString::from(age(at, now).unwrap_or_default()))),
                        )
                })),
                Role::List,
                "Runs",
            )
            .into_any_element(),
            CheckTab::Log => {
                let lines = match output {
                    None => String::new(),
                    Some(Ok(output)) => output.lines.join("\n"),
                    Some(Err(said)) => said.clone(),
                };
                labelled(
                    div()
                        .id("check-log")
                        .overflow_x_scroll()
                        .p(look.length(token::SPACE_3))
                        .rounded(look.length(token::RADIUS_SM))
                        .bg(look.color(token::BG_SUNKEN))
                        .font_family(mono(look))
                        .text_size(look.length(token::TEXT_XS))
                        .line_height(look.length(token::LEADING_XS))
                        .text_color(look.color(token::FG_DEFAULT))
                        .child(div().flex().flex_col().children(lines.split('\n').map(|line| div().whitespace_nowrap().child(SharedString::from(line.to_string()))).collect::<Vec<_>>())),
                    Role::Region,
                    format!("Log of run {run}"),
                )
                .into_any_element()
            }
        };
        div()
            .id("check-body")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p(look.length(token::PAD_CARD))
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_3))
            .child(div().text_size(look.length(token::TEXT_LG)).line_height(look.length(token::LEADING_LG)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).child(SharedString::from(name.to_string())))
            .child(div().flex().items_center().gap(look.length(token::SPACE_2)).child(badge))
            .child(div().flex().flex_col().gap(look.length(token::SPACE_3)).child(labelled(tabs, Role::TabList, "Check")).child(shown))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(nodes: &[Node]) -> Vec<String> {
        nodes.iter().map(|one| format!("{}{}", one.name, if one.children.is_some() { "/" } else { "" })).collect()
    }

    #[test]
    fn the_tree_puts_folders_first_each_in_name_order() {
        let paths = ["src/b.rs", "README.md", "src/a/x.rs", "Cargo.toml", "src/a.rs"].map(String::from);
        let tree = tree_of(&paths);
        assert_eq!(names(&tree), vec!["src/", "Cargo.toml", "README.md"]);
        assert_eq!(names(tree[0].children.as_ref().unwrap()), vec!["a/", "a.rs", "b.rs"]);
    }

    #[test]
    fn a_branch_patch_splits_into_one_section_per_file() {
        let patch = "diff --git a/a.rs b/a.rs\n--- a/a.rs\n+++ b/a.rs\n@@ -1 +1 @@\n-x\n+y\ndiff --git a/b.rs b/b.rs\nnew file mode 100644\n+++ b/b.rs\n@@ -0,0 +1 @@\n+z\ndiff --git a/c.rs b/c.rs\n--- a/c.rs\n+++ b/c.rs\n@@ -1 +1 @@\n-p\n+q\n";
        let sections = branch_sections(patch);
        assert_eq!(sections.len(), 3);
        assert!(sections.iter().all(|section| section.starts_with("diff --git ")), "{sections:?}");
        assert!(sections[1].contains("b.rs") && !sections[1].contains("a.rs\n"), "each section holds only its own file: {sections:?}");
        assert_eq!(sections.concat(), patch, "nothing is dropped between sections");
    }

    #[test]
    fn an_empty_branch_patch_has_no_sections() {
        assert!(branch_sections("").is_empty());
        assert!(branch_sections("\n").is_empty());
    }

    #[test]
    fn refusals_read_from_the_wire_and_say_electrons_words() {
        assert_eq!(Refusal::from_wire("too_big").said(), "Too big to open");
        assert_eq!(Refusal::from_wire("binary").said(), "Not a text file");
        assert_eq!(Refusal::from_wire("not_addressable").said(), "Not a file this panel opens");
        assert_eq!(Refusal::from_wire("anything").said(), "Could not be read");
    }
}
