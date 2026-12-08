//! The values a project, or every project, sets: the picker at the top of the sidebar, and each page's grid of
//! every project beside the project picked. The approved sketch "Native Settings: which project you're editing"
//! (13 Nov 2026).
//!
//! **A project's save writes its whole block.** `POST /projects/project/:id/edit` replaces the project's values, so
//! each write reads the project fresh, changes one key, and sends the rest as it found them; ✕ sends the block
//! without that key. Every project's are Kit's, written whole by `POST /kit/values`, and read back off what
//! `GET /projects/values` says came from Kit. **A kind of review falls through on its own** (#3504): a project sets
//! only the kinds it names.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{canvas, div, point, prelude::*, px, svg, AnyElement, App, Context, FocusHandle, FontWeight, Pixels, Role, ScrollHandle, SharedString, Toggled, Window};
use ipc::{LookSet, PrMode, Projects, ResolvedValues, ReviewsSet, ValueLayer, ValuesSet};

use super::entries::{self, Body};
use super::overlay::{Picking, SettingsOverlay};
use super::rows::{says, segment, segment_track, split_row, rows_card, Pick, Row, SEGMENTS_MAX, SELECT_W};
use super::view::{bone, bounds_of, ringed, small, switch_track, tip};
use crate::assets::icon_path;
use crate::labels::labelled;
use crate::look::{token, Look, Token};

/// A page of values, under the project picked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    PullRequests,
    StartingJobs,
    Look,
}

impl Page {
    pub fn keys(self) -> &'static [Key] {
        match self {
            // Plans, Pull requests and Walks are on no page: their values stay in the files and on the wire, unshown.
            Page::PullRequests => &[Key::Delivery, Key::PrMode, Key::AutoMerge, Key::ReviewModel, Key::ReviewHarness, Key::RunReviewTools, Key::RunJudges],
            Page::StartingJobs => &[Key::AgentStarts, Key::Tracker],
            Page::Look => &[Key::Theme, Key::Layout, Key::Density],
        }
    }

    /// The words a search finds it by, in `entries::SECTIONS`.
    pub fn section(self) -> &'static str {
        match self {
            Page::PullRequests => "pull-requests",
            Page::StartingJobs => "starting-jobs",
            Page::Look => "look",
        }
    }

    fn description(self) -> &'static str {
        match self {
            Page::PullRequests => "How a Job opens, reviews and lands its work",
            Page::StartingJobs => "How a Job starts, and the tracker its issues come from",
            Page::Look => "How Bridge is drawn",
        }
    }
}

/// The values a page holds that a project layer sets: a `ValuesSet` key's, or the project's share switch.
pub fn keys_of(body: Body) -> &'static [Key] {
    match body {
        Body::Values(page) => page.keys(),
        Body::Shared => &[Key::Shared],
        _ => &[],
    }
}

/// One value a project sets. `ValuesSet`'s keys, a kind of review each, and `shared_with_macs` on the project.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Key {
    Delivery,
    PrMode,
    AutoMerge,
    Plans,
    PullRequests,
    Walks,
    ReviewModel,
    ReviewHarness,
    RunReviewTools,
    RunJudges,
    AgentStarts,
    Tracker,
    Theme,
    Layout,
    Density,
    Shared,
}

pub const KEYS: [Key; 16] = [Key::Delivery, Key::PrMode, Key::AutoMerge, Key::Plans, Key::PullRequests, Key::Walks, Key::ReviewModel, Key::ReviewHarness, Key::RunReviewTools, Key::RunJudges, Key::AgentStarts, Key::Tracker, Key::Theme, Key::Layout, Key::Density, Key::Shared];

/// A cell's column: every project's, or the project picked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Column {
    Every,
    Own,
}

/// What `delivery` holds where a project asks on its first Job.
const ASK: &str = "ask";

impl Key {
    pub fn title(self) -> &'static str {
        match self {
            Key::Delivery => "How work lands",
            Key::PrMode => "Opens pull requests as",
            Key::AutoMerge => "Merging",
            Key::Plans => "Plans",
            Key::PullRequests => "Pull requests",
            Key::Walks => "Walks",
            Key::ReviewModel => "Review model",
            Key::ReviewHarness => "Review agent",
            Key::RunReviewTools => "Review tools",
            Key::RunJudges => "Judges",
            Key::AgentStarts => "Jobs a Job starts",
            Key::Tracker => "Tracker",
            Key::Theme => "Theme",
            Key::Layout => "Layout",
            Key::Density => "Spacing",
            Key::Shared => "Share with your other Macs",
        }
    }

    pub(super) fn description(self) -> &'static str {
        match self {
            Key::Delivery => "What a Job does with its branch when the work is done. Your first answer in a project is kept.",
            Key::PrMode => "Whether a new pull request starts as a draft or ready for review.",
            Key::AutoMerge => "When Fleet merges a pull request a Job opened.",
            Key::Plans => "How a plan is reviewed before you do.",
            Key::PullRequests => "How a pull request is reviewed before you do.",
            Key::Walks => "How a walk is reviewed before you do.",
            Key::ReviewModel => "The model a review runs on.",
            Key::ReviewHarness => "The agent CLI a review runs on. Where it is not set, this Mac's review agent.",
            Key::RunReviewTools => "The review tools that run on every pull request a Job of this project opens.",
            Key::RunJudges => "The judges that read a pull request a Job of this project opens.",
            Key::AgentStarts => "Whether Jobs that a Job starts begin at once or wait on your start card.",
            Key::Tracker => "The issue tracker this project's Jobs read from. It is set for this project only.",
            Key::Theme => "The colours Bridge is drawn in.",
            Key::Layout => "The layout mod Bridge arranges its panels by.",
            Key::Density => "How much room Bridge leaves around things.",
            Key::Shared => "Its Jobs can be seen and acted on from your other Macs.",
        }
    }

    /// Whether every project can set it. The tracker, the review agent and the share switch are a project's alone:
    /// every project's review agent is this Mac's, on the Models page.
    pub fn every(self) -> bool {
        !matches!(self, Key::Tracker | Key::Shared | Key::RunReviewTools | Key::RunJudges | Key::ReviewHarness)
    }

    /// The words it takes and how each reads, where they are fixed. The review model, the theme, the layout and
    /// the tracker are read from what this Mac and Fleet have (`SettingsOverlay::options`).
    pub(super) fn fixed(self) -> Vec<(String, String)> {
        let pairs: &[(&str, &str)] = match self {
            Key::Delivery => &[(ASK, "Ask each Job")],
            Key::PrMode => &[("draft", "Draft"), ("ready", "Ready for review")],
            Key::AutoMerge => &[("never", "Never"), ("checks-pass", "When checks pass"), ("always", "Always")],
            Key::Plans | Key::PullRequests => &[("off", "Off"), ("review", "Review"), ("review_and_approve", "Review and approve")],
            Key::Walks => &[("off", "Off"), ("review", "Review")],
            Key::AgentStarts => &[("at_once", "Start at once"), ("ask_me", "Ask me")],
            Key::Density => &[("compact", "Compact"), ("default", "Default"), ("roomy", "Roomy")],
            Key::ReviewModel | Key::ReviewHarness | Key::RunReviewTools | Key::RunJudges | Key::Theme | Key::Layout | Key::Tracker | Key::Shared => &[],
        };
        let mut words: Vec<(String, String)> = pairs.iter().map(|(word, said)| (word.to_string(), said.to_string())).collect();
        if self == Key::Delivery {
            words.extend(ipc::DeliveryChoice::OFFERED.iter().map(|one| (crate::new_project::values::delivery_word(*one).to_string(), one.label().to_string())));
        }
        words
    }
}

/// A key's word as the layers come to it, and the layer it came from. A kind of review says its own layer.
pub fn resolved(values: &ResolvedValues, key: Key) -> (Option<String>, ValueLayer) {
    let one = |value: &ipc::ResolvedValue| (value.value.clone().filter(|word| !word.is_empty()), value.from);
    let reviews = values.reviews.as_ref();
    let kind = |word: fn(&ipc::ResolvedReviews) -> (&String, Option<ValueLayer>)| reviews.map_or((Some("off".into()), ValueLayer::Default), |set| {
        let (said, from) = word(set);
        (Some(said.clone()), from.unwrap_or(set.from))
    });
    match key {
        // A project no layer tells how work lands asks on its first Job.
        Key::Delivery => values.delivery.as_ref().map_or((Some(ASK.into()), ValueLayer::Default), |value| {
            let (word, from) = one(value);
            (word.or_else(|| Some(ASK.into())), from)
        }),
        Key::PrMode => one(&values.pr_mode),
        Key::AutoMerge => one(&values.auto_merge),
        Key::ReviewModel => one(&values.review_model),
        Key::AgentStarts => values.agent_starts.as_ref().map_or((Some("at_once".into()), ValueLayer::Default), |value| one(value)),
        Key::Plans => kind(|set| (&set.plans, set.plans_from)),
        Key::PullRequests => kind(|set| (&set.pull_requests, set.pull_requests_from)),
        Key::Walks => kind(|set| (&set.walks, set.walks_from)),
        Key::Tracker => values.tracker.as_ref().map_or((None, ValueLayer::Default), |one| (one.value.as_ref().and_then(|block| block.get("provider").cloned()), one.from)),
        Key::Theme => one(&values.theme),
        Key::Layout => one(&values.layout),
        Key::Density => one(&values.density),
        // The layers do not resolve the review agent: `SettingsOverlay::own_harness` reads the project's own block.
        Key::ReviewHarness | Key::RunReviewTools | Key::RunJudges | Key::Shared => (None, ValueLayer::Default),
    }
}

/// One tracker a project can name: a row of the Tracker menu, and of any list of trackers drawn later.
#[derive(Clone, Debug, PartialEq)]
pub struct TrackerOption {
    /// The `provider` word a project's block names it by.
    pub word: String,
    pub said: String,
    /// The forge's own, which a project that names no tracker has.
    pub forge: bool,
    /// A tracker mod's state where it would not answer as it stands. Absent for one that passed its try.
    pub mark: Option<TrackerMark>,
}

/// A registry glyph in its state's hue, the fact under the row, and the tooltip that says more.
#[derive(Clone, Debug, PartialEq)]
pub struct TrackerMark {
    pub icon: &'static str,
    pub tone: Token,
    pub said: &'static str,
    pub why: String,
}

/// The one thing that stands between a tracker mod and its answering, the first that applies: switched off, not
/// valid, a failed try, edited since its try, never tried.
fn tracker_mark(row: &ipc::ModSummary) -> Option<TrackerMark> {
    let mark = |icon, tone, said, why: String| Some(TrackerMark { icon, tone, said, why });
    if !row.enabled {
        return mark("power-off", token::FG_MUTED, "Off", "Switched off in Mods".into());
    }
    if !row.valid {
        return mark("shield-x", token::STATUS_COMPLETED_FAILED, "Invalid", row.reason.clone().unwrap_or_else(|| "Its files break a rule".into()));
    }
    let tracked = super::mods::tracked(row, row.tried.as_ref());
    match tracked.tried {
        super::mods::Tried::Passed => None,
        super::mods::Tried::Failed => mark("flask-conical", token::STATUS_COMPLETED_FAILED, "Try failed", tracked.words),
        super::mods::Tried::Stale => mark("clock-alert", token::STATUS_AWAITING_REVIEW, "Stale", "Edited since its last try".into()),
        super::mods::Tried::Never => mark("circle-dashed", token::STATUS_NOT_STARTED, "Not tried", "Never tried against a repository".into()),
    }
}

fn capitalised(word: &str) -> String {
    let mut letters = word.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

/// What a key the project sets overrides, from the layers below it (#3519): the word, absent where nothing below
/// sets one, and its layer. `None` where the project does not set it.
pub fn inherited(values: &ResolvedValues, key: Key) -> Option<(Option<String>, ValueLayer)> {
    let below = |word: Option<&String>, from: Option<ValueLayer>| {
        let from = from.unwrap_or_default();
        (word.cloned().filter(|_| from != ValueLayer::Default), from)
    };
    // A kind of review says its own (#3524), where that kind is the project's.
    let kind = |own: Option<ValueLayer>, word: Option<&String>, from: Option<ValueLayer>| (own == Some(ValueLayer::Project)).then(|| below(word, from));
    let reviews = values.reviews.as_ref();
    match key {
        Key::Plans => return reviews.and_then(|set| kind(set.plans_from, set.plans_inherited.as_ref(), set.plans_inherited_from)),
        Key::PullRequests => return reviews.and_then(|set| kind(set.pull_requests_from, set.pull_requests_inherited.as_ref(), set.pull_requests_inherited_from)),
        Key::Walks => return reviews.and_then(|set| kind(set.walks_from, set.walks_inherited.as_ref(), set.walks_inherited_from)),
        _ => {}
    }
    let plain = match key {
        Key::PrMode => Some(&values.pr_mode),
        Key::AutoMerge => Some(&values.auto_merge),
        Key::ReviewModel => Some(&values.review_model),
        Key::Theme => Some(&values.theme),
        Key::Layout => Some(&values.layout),
        Key::Density => Some(&values.density),
        Key::AgentStarts => values.agent_starts.as_ref(),
        Key::Delivery => values.delivery.as_ref(),
        Key::Plans | Key::PullRequests | Key::Walks | Key::Tracker | Key::ReviewHarness | Key::RunReviewTools | Key::RunJudges | Key::Shared => None,
    }?;
    (plain.from == ValueLayer::Project).then(|| below(plain.inherited.as_ref(), plain.inherited_from))
}

/// Why every project's cell beside a key the project sets cannot be changed from here: the word it shows is a
/// repository's or this Mac's, under Kit, so changing Kit would change nothing the project shows.
pub fn locked(own: Option<&ResolvedValues>, key: Key) -> Option<&'static str> {
    match inherited(own?, key)?.1 {
        ValueLayer::Repository => Some("Set by the repository"),
        ValueLayer::Machine => Some("Set on this Mac"),
        _ => None,
    }
}

/// Whether the project's own block sets the key, as the layers say: a kind of review by its own layer.
pub fn set_here(values: &ResolvedValues, key: Key) -> bool {
    resolved(values, key).1 == ValueLayer::Project
}

/// A block with one key set to `word`, or taken out where `word` is `None`, every other key kept. A kind of review
/// is set alone, and a `reviews` or `look` left naming nothing is dropped.
pub fn with(own: Option<&ValuesSet>, key: Key, word: Option<&str>) -> ValuesSet {
    let mut set = own.cloned().unwrap_or_default();
    let word = word.filter(|word| !word.is_empty()).map(str::to_string);
    let mut reviews = set.reviews.clone().unwrap_or_default();
    let mut look = set.look.clone().unwrap_or_default();
    match key {
        Key::Delivery => set.delivery = word,
        Key::PrMode => set.pr_mode = word.as_deref().and_then(PrMode::from_wire),
        Key::AutoMerge => set.auto_merge = word,
        Key::ReviewModel => set.review_model = word,
        Key::ReviewHarness => set.review_harness = word,
        Key::AgentStarts => set.agent_starts = word,
        Key::Plans => reviews.plans = word,
        Key::PullRequests => reviews.pull_requests = word,
        Key::Walks => reviews.walks = word,
        Key::Theme => look.theme = word,
        Key::Layout => look.layout = word,
        Key::Density => look.density = word,
        Key::Tracker => {
            set.tracker = word.map(|provider| {
                let mut block = set.tracker.clone().unwrap_or_default();
                block.insert("provider".into(), provider);
                block
            });
        }
        // The rule is a piece of its own, kept by `review_rule`, and no key of the block.
        Key::RunReviewTools | Key::RunJudges => {}
        Key::Shared => {}
    }
    if matches!(key, Key::Plans | Key::PullRequests | Key::Walks) {
        set.reviews = (reviews != ReviewsSet::default()).then_some(reviews);
    }
    if matches!(key, Key::Theme | Key::Layout | Key::Density) {
        set.look = (look != LookSet::default()).then_some(look);
    }
    set
}

/// What Kit sets, read back off every project's values: each key whose word came from Kit. Kit names no tracker.
pub fn kit_own(every: &ResolvedValues) -> ValuesSet {
    let mut set = ValuesSet::default();
    for key in KEYS.into_iter().filter(|key| key.every()) {
        let (word, from) = resolved(every, key);
        if from == ValueLayer::Kit {
            set = with(Some(&set), key, word.as_deref());
        }
    }
    set
}

/// How many values a project's own block sets: each key, each look key and each kind of review.
pub fn set_count(own: Option<&ValuesSet>) -> usize {
    let Some(own) = own else { return 0 };
    let look = own.look.as_ref().map_or(0, |look| [&look.theme, &look.layout, &look.density].into_iter().filter(|one| one.is_some()).count());
    let reviews = own.reviews.as_ref().map_or(0, |set| [&set.plans, &set.pull_requests, &set.walks].into_iter().filter(|one| one.is_some()).count());
    let plain = [own.pr_mode.is_some(), own.auto_merge.is_some(), own.review_model.is_some(), own.review_harness.is_some(), own.tracker.is_some(), own.agent_starts.is_some(), own.delivery.is_some(), !own.review_on_new_pr.is_empty()].into_iter().filter(|one| *one).count();
    look + reviews + plain
}

/// Whether the project is shared with his other Macs, as a list of projects says. `None` where it is not there, or
/// is shown as `unread`: such a project has no switch.
pub fn shared_of(projects: &Projects, id: &str) -> Option<bool> {
    projects.projects.iter().find(|one| one.id == id).filter(|one| one.unread.is_none()).map(|one| one.shared_with_macs)
}

/// The project picked, by id and name; `None` is Every project.
pub type Editing = Option<(String, String)>;

/// The keys a page's grid draws, with Every project picked or a project: one Kit cannot set is a project's only.
pub fn rows(keys: &[Key], project: bool) -> Vec<Key> {
    keys.iter().copied().filter(|key| project || key.every()).collect()
}

/// The cells of a grid in the order Tab reaches them, row by row: every project's, then the project's.
pub fn cells(keys: &[Key], project: bool) -> Vec<Vec<(Key, Column)>> {
    rows(keys, project)
        .into_iter()
        .map(|key| {
            let mut row = Vec::new();
            if key.every() {
                row.push((key, Column::Every));
            }
            if project {
                row.push((key, Column::Own));
            }
            row
        })
        .collect()
}

/// Where the keys go from a cell on an arrow: along its row, or to the nearest cell in the row above or below.
pub fn moved(grid: &[Vec<(Key, Column)>], from: (Key, Column), arrow: &str) -> Option<(Key, Column)> {
    let (row, at) = grid.iter().enumerate().find_map(|(row, cells)| cells.iter().position(|one| *one == from).map(|at| (row, at)))?;
    match arrow {
        "left" => at.checked_sub(1).map(|at| grid[row][at]),
        "right" => grid[row].get(at + 1).copied(),
        "up" | "down" => {
            let next = if arrow == "up" { row.checked_sub(1)? } else { row + 1 };
            let cells = grid.get(next)?;
            cells.iter().find(|one| one.1 == from.1).or_else(|| cells.last()).copied()
        }
        _ => None,
    }
}

impl SettingsOverlay {
    /// A project's name as Fleet last listed it, or its id before then.
    pub fn project_name(&self, id: &str) -> String {
        self.scope.projects.as_ref().and_then(|all| all.projects.iter().find(|one| one.id == id)).map_or_else(|| id.to_string(), |one| one.name.clone())
    }

    /// A key's words and how each reads: fixed ones, or what this Mac has for the review model, the theme and
    /// the layout. A word in force that is not among them is kept, as it reads.
    pub fn options(&self, key: Key, now: Option<&str>, cx: &App) -> Vec<(String, String)> {
        let mut words = match key {
            Key::ReviewModel => match &self.models.held {
                Some(Ok(choices)) if !choices.offered.is_empty() => choices.offered.iter().filter(|one| one.on).map(|one| (one.name.clone(), one.display.clone())).collect(),
                Some(Ok(choices)) => choices.models.iter().map(|one| (one.clone(), one.clone())).collect(),
                _ => Vec::new(),
            },
            Key::ReviewHarness => self.held_models().map(|held| held.runs_on.iter().filter(|one| one.installed).map(|one| (one.name.clone(), one.name.clone())).collect()).unwrap_or_default(),
            Key::Theme => self.theme_choices(cx).into_iter().map(|(_, one)| (one.id, one.title)).collect(),
            Key::Layout => self.wire.mods(cx).into_iter().filter(|row| row.kind == Some(ipc::ModKind::Layout) && row.valid).map(|row| (row.name.clone(), row.name)).collect(),
            Key::Tracker => self.tracker_options(cx).into_iter().map(|one| (one.word, one.said)).collect(),
            _ => key.fixed(),
        };
        if let Some(now) = now.filter(|now| !words.iter().any(|(word, _)| word == now)) {
            words.push((now.to_string(), now.to_string()));
        }
        words
    }

    /// The Tracker menu's rows: the trackers Fleet has, the forge's own first, then this Mac's tracker mods, the
    /// ones that ship with Armada ahead of his own. A folder of a built-in mod's name stands for it, as Fleet takes
    /// it. Every row is pickable; a mod's state is a mark on it.
    pub fn tracker_options(&self, cx: &App) -> Vec<TrackerOption> {
        let tracker = self.scope.values.as_ref().or(self.scope.every.as_ref()).and_then(|values| values.tracker.as_ref());
        let mut rows: Vec<TrackerOption> = tracker
            .map(|tracker| tracker.built_in.iter().map(|one| TrackerOption { word: one.provider.clone(), said: one.name.clone(), forge: one.forge, mark: None }).collect())
            .unwrap_or_default();
        let mut mods: Vec<ipc::ModSummary> = self.wire.mods(cx).into_iter().filter(|row| row.kind == Some(ipc::ModKind::Tracker)).collect();
        mods.sort_by_key(|row| row.origin != ipc::ModOrigin::BuiltIn);
        let words = |row: &ipc::ModSummary| row.name.strip_prefix(super::mods::BUILT_IN).unwrap_or(&row.name).to_string();
        for row in &mods {
            let word = words(row);
            if rows.iter().any(|one| one.word == word) {
                continue;
            }
            // A built-in mod reads as a name, as Fleet's own trackers do; his own read as their folders.
            let built_in = row.origin == ipc::ModOrigin::BuiltIn;
            let said = if built_in { capitalised(&word) } else { word.clone() };
            // His folder of the name is the one Fleet takes, so its state is the one shown.
            let taken = mods.iter().find(|one| one.origin == ipc::ModOrigin::Local && words(one) == word).unwrap_or(row);
            rows.push(TrackerOption { word, said, forge: false, mark: tracker_mark(taken) });
        }
        rows
    }

    /// The review agent the picked project's own block names, as Fleet last listed the project: the layers do not
    /// resolve it.
    fn own_harness(&self) -> Option<String> {
        let (id, _) = self.scope.project.as_ref()?;
        let one = self.scope.projects.as_ref()?.projects.iter().find(|one| &one.id == id)?;
        one.values.as_ref()?.review_harness.clone().filter(|word| !word.is_empty())
    }

    /// A cell's word and its layer: as the layers resolve it, and the review agent off the project's own block.
    fn resolved_at(&self, values: &ResolvedValues, (key, column): (Key, Column)) -> (Option<String>, ValueLayer) {
        match (key, column) {
            (Key::ReviewHarness, Column::Own) => self.own_harness().map_or((None, ValueLayer::Default), |word| (Some(word), ValueLayer::Project)),
            _ => resolved(values, key),
        }
    }

    /// How a word reads in a cell.
    fn said(&self, key: Key, word: Option<&str>, cx: &App) -> String {
        match (key, word) {
            (Key::Tracker, None) => self.tracker_options(cx).into_iter().find(|one| one.forge).map_or_else(|| "The forge's own".into(), |one| one.said),
            (Key::ReviewHarness, None) => "This Mac's".into(),
            (_, None) => String::new(),
            (_, Some(word)) => self.options(key, Some(word), cx).into_iter().find(|(one, _)| one == word).map_or_else(|| word.to_string(), |(_, said)| said),
        }
    }

    /// The keys the page shown draws in its grid, and the cells Tab reaches in it.
    pub fn grid_of(&self, cx: &App) -> Vec<Vec<(Key, Column)>> {
        let Some(shown) = self.shown(cx) else { return Vec::new() };
        let project = self.scope.project.is_some();
        // The share switch is a project's; with Every project picked, Other Macs draws none.
        let keys = keys_of(shown.body);
        if keys.is_empty() || (shown.body == Body::Shared && !project) {
            return Vec::new();
        }
        cells(keys, project)
    }

    /// The grid's keys, in the order Tab reaches them, once what they show has been read.
    pub fn grid_stops(&self, cx: &App) -> Vec<FocusHandle> {
        if self.scope.every.is_none() || (self.scope.project.is_some() && self.scope.values.is_none()) {
            return Vec::new();
        }
        let mut chip = self.learned_here() && self.grid_of(cx).iter().flatten().any(|cell| cell.0 == Key::Delivery);
        let mut stops = Vec::new();
        for cell in self.grid_of(cx).into_iter().flatten() {
            // The Learned chip is read before the value it is about.
            if chip && cell.0 == Key::Delivery {
                stops.push(self.scope.learned.clone());
                chip = false;
            }
            if cell.0 == Key::RunReviewTools {
                stops.extend(self.review_rule_stops(cx));
            } else if cell.0 == Key::RunJudges {
                stops.extend(self.judge_rule_stops(cx));
            } else {
                stops.extend(self.scope.cells.get(&cell).cloned());
            }
        }
        stops
    }

    /// Whether the page draws the Learned chip: the project's How work lands is the word Fleet learned from his first answer.
    pub fn learned_here(&self) -> bool {
        self.scope.project.is_some() && self.scope.values.as_ref().and_then(|own| own.delivery.as_ref()).is_some_and(|value| value.learned)
    }

    /// Take the keys to `at`'s value: Settings opens if it is shut, the project is picked, the page that holds the value
    /// is shown and the value's cell has the keys, scrolled into view.
    pub fn go_to(&mut self, at: SettingsAt, window: &mut Window, cx: &mut Context<Self>) {
        let SettingsAt { project, key } = at;
        let Some(entry) = entries::holding(key) else { return };
        if !self.open {
            self.show(project.clone(), false, window, cx);
        } else {
            if !self.query_text(cx).is_empty() {
                self.query.update(cx, |query, cx| query.set_value("", window, cx));
            }
            if self.scope.project != project {
                self.edit(project.clone(), window, cx);
            }
        }
        self.picked = entry.id;
        let column = if project.is_some() { Column::Own } else { Column::Every };
        if let Some(handle) = self.scope.cells.get(&(key, column)) {
            window.focus(handle, cx);
        }
        self.scope.reveal.set(Some(key));
        cx.notify();
    }

    /// A press on the Learned chip: its value, in the project picked.
    pub fn go_to_learned(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let at = SettingsAt { project: self.scope.project.clone(), key: Key::Delivery };
        self.go_to(at, window, cx);
    }

    /// The cell holding the keys, if one does.
    pub fn cell_focused(&self, window: &Window) -> Option<(Key, Column)> {
        self.scope.cells.iter().find(|(_, handle)| handle.is_focused(window)).map(|(cell, _)| *cell)
    }

    fn cell_name(&self, (key, column): (Key, Column)) -> String {
        match (column, &self.scope.project) {
            (Column::Own, Some((_, name))) => format!("{} for {name}", key.title()),
            _ => format!("{} for every project", key.title()),
        }
    }

    /// Open a cell's choices under it; picking one sets it in that column.
    pub fn open_cell(&mut self, cell: (Key, Column), from_keys: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.live || self.scope.saving.is_some() || matches!(cell.0, Key::Shared | Key::RunReviewTools | Key::RunJudges) {
            return;
        }
        if cell.1 == Column::Every && self.scope.project.is_some() && locked(self.scope.values.as_ref(), cell.0).is_some() {
            return;
        }
        let values = match cell.1 {
            Column::Every => self.scope.every.as_ref(),
            Column::Own => self.scope.values.as_ref(),
        };
        let Some(values) = values else { return };
        let (now, from) = self.resolved_at(values, cell);
        let own = cell.1 == Column::Every || from == ValueLayer::Project;
        let ticked = now.filter(|_| own);
        let name = self.cell_name(cell);
        let at = bounds_of(window, cx, Role::ComboBox, &name).or_else(|| bounds_of(window, cx, Role::RadioGroup, &name)).map(|bounds| bounds.bottom_left()).unwrap_or_default();
        if cell.0 == Key::Tracker {
            let (entries, tips) = self.tracker_rows(ticked.as_deref(), cx);
            self.open_menu(Picking::Cell(cell.0, cell.1), name.into(), entries, tips, at, from_keys, window, cx);
            return;
        }
        let options = self.options(cell.0, ticked.as_deref(), cx).into_iter().map(|(word, said)| (SharedString::from(said), ticked.as_deref() == Some(word.as_str()))).collect();
        self.open_choice(Picking::Cell(cell.0, cell.1), name.into(), options, at, from_keys, window, cx);
    }

    /// The Tracker menu, in `options`' order: the forge's own ticked where the project names no tracker, and a
    /// tracker mod's state under its name, with its glyph and a tooltip.
    fn tracker_rows(&self, ticked: Option<&str>, cx: &App) -> (Vec<crate::dropdown::Entry>, Vec<(&'static str, SharedString)>) {
        let known = self.tracker_options(cx);
        let mut tips = Vec::new();
        let entries = self
            .options(Key::Tracker, ticked, cx)
            .into_iter()
            .take(super::overlay::AT.len())
            .enumerate()
            .map(|(n, (word, said))| {
                let id = super::overlay::AT[n];
                let one = known.iter().find(|one| one.word == word);
                let on = match ticked {
                    Some(ticked) => ticked == word,
                    None => one.is_some_and(|one| one.forge),
                };
                let mut row = crate::dropdown::Row::new(id, said).ticked(on);
                if let Some(mark) = one.and_then(|one| one.mark.as_ref()) {
                    row = row.mark(mark.icon, mark.tone).under(mark.said);
                    tips.push((id, SharedString::from(mark.why.clone())));
                }
                crate::dropdown::Entry::Row(row)
            })
            .collect();
        (entries, tips)
    }

    /// The `n`th option picked for a cell.
    pub fn chose_cell(&mut self, (key, column): (Key, Column), n: usize, window: &mut Window, cx: &mut Context<Self>) {
        let values = match column {
            Column::Every => self.scope.every.as_ref(),
            Column::Own => self.scope.values.as_ref(),
        };
        let now = values.and_then(|values| self.resolved_at(values, (key, column)).0);
        let Some((word, _)) = self.options(key, now.as_deref(), cx).into_iter().nth(n) else { return };
        // The forge's own is the tracker a project that names none has, so picking it drops the block.
        if key == Key::Tracker && self.tracker_options(cx).iter().any(|one| one.forge && one.word == word) {
            if now.is_some() {
                self.write_cell((key, column), None, window, cx);
            }
            return;
        }
        self.write_cell((key, column), Some(word), window, cx);
    }

    /// Clear a value the project sets, so it follows every project again.
    pub fn clear_cell(&mut self, key: Key, window: &mut Window, cx: &mut Context<Self>) {
        let set = if key == Key::ReviewHarness { self.own_harness().is_some() } else { self.scope.values.as_ref().is_some_and(|values| set_here(values, key)) };
        if set {
            self.write_cell((key, Column::Own), None, window, cx);
        }
    }
}

// ---- drawn ----------------------------------------------------------------------------------------

/// The picker at the top of the sidebar: Editing, over the project picked, with its glyph and a chevron.
pub fn picker(this: &SettingsOverlay, look: &Look, window: &Window, cx: &Context<SettingsOverlay>) -> AnyElement {
    let name = this.scope.project.as_ref().map_or("Every project".to_string(), |(_, name)| name.clone());
    let glyph = if this.scope.project.is_some() { "layers" } else { "globe" };
    let focus = &this.scope.picker;
    let button = div()
        .id("settings-editing")
        .track_focus(focus)
        .flex_none()
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_2))
        .h(look.length(token::H_CONTROL_LG) + look.length(token::SPACE_2))
        .mx(look.length(token::SPACE_2))
        .px(look.length(token::SPACE_3))
        .rounded(look.length(token::RADIUS_MD))
        .border(look.length(token::BORDER_WIDTH))
        .border_color(look.color(token::ACCENT))
        .bg(look.color(token::BG_RAISED))
        .cursor_pointer()
        .child(svg().flex_none().path(icon_path(glyph)).size(look.length(token::SPACE_4)).text_color(look.color(token::ACCENT)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(div().text_size(look.length(token::TEXT_2XS)).line_height(look.length(token::LEADING_2XS)).text_color(look.color(token::FG_SUBTLE)).child("Editing"))
                .child(
                    div()
                        .truncate()
                        .text_size(look.length(token::TEXT_SM))
                        .line_height(look.length(token::LEADING_SM))
                        .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                        .text_color(look.color(token::FG_DEFAULT))
                        .child(SharedString::from(name.clone())),
                ),
        )
        .child(svg().flex_none().path(icon_path("chevron-down")).size(look.length(token::SPACE_4)).text_color(look.color(token::FG_SUBTLE)))
        .tooltip(tip("⌘P"))
        .on_click(cx.listener(|this, _, window, cx| this.open_picker(false, window, cx)));
    labelled(ringed(look, button, focus, window), Role::ComboBox, format!("Editing {name}")).into_any_element()
}

/// The menu the picker opens: Every project, then each project with a chip at its right for the Mac that holds it, then
/// New project. **Every project has its acts beside it** where it has any, open at the one being edited and following
/// the keys and the pointer from there: Merge with the same-named project the other Mac holds, and Delete, which a
/// copy of another Mac's has as well: Fleet sends it to the Mac that keeps the project. A row's acts carry its place,
/// so a pick names its project.
pub fn picker_rows(picked: &Editing, projects: Option<&Projects>, macs: &[ipc::Mac]) -> Vec<crate::dropdown::Entry> {
    use crate::dropdown::{Entry, Row};
    let every = picked.is_none();
    let mut rows = vec![Entry::Row(Row::new("every", "Every project").icon(if every { "check" } else { "globe" }).detail("defaults")), Entry::Rule];
    let all = projects.map(|all| all.projects.as_slice()).unwrap_or_default();
    for (n, one) in all.iter().take(super::overlay::AT.len()).enumerate() {
        let on = picked.as_ref().is_some_and(|(id, _)| *id == one.id);
        let mut row = Row::new(super::overlay::AT[n], one.name.clone()).icon(if on { "check" } else { "layers" });
        let acts = acts_of(one, all, macs, n);
        row = if on { row.detail(format!("{} set here", set_count(one.values.as_ref()))).submenu(acts) } else { row.acts_on_arrival(acts) };
        if let Some(why) = &one.unread {
            row = row.off(why.clone());
        }
        row = match one.mac.as_deref() {
            None => row.chip(THIS_MAC, None),
            Some(id) => {
                let (name, colour) = mac_of(macs, id);
                row.chip(name, Some(colour))
            }
        };
        rows.push(Entry::Row(row));
    }
    rows.push(Entry::Rule);
    rows.push(Entry::Row(Row::new("new-project", "New project").icon("plus").key("⌘⇧N")));
    rows
}

/// What a project that holds another Mac's calls this Mac.
pub const THIS_MAC: &str = "This Mac";

/// A Mac by its id: its name and colour as the window lists it, else the id and the first colour, for one not listed.
pub fn mac_of(macs: &[ipc::Mac], id: &str) -> (String, ipc::MacColour) {
    macs.iter().find(|one| one.id == id).map_or_else(|| (id.to_string(), ipc::MacColour::Orange), |one| (one.name.clone(), one.colour))
}

/// Whose a project is, as a sentence names it: the Mac's name, or This Mac.
pub fn owner_of(macs: &[ipc::Mac], one: &ipc::Project) -> String {
    one.mac.as_deref().map_or_else(|| THIS_MAC.to_string(), |id| mac_of(macs, id).0)
}

/// The project of the same name the other Mac holds: this Mac's own for a copy, and the copy for an own.
pub fn twin_of<'a>(one: &ipc::Project, all: &'a [ipc::Project]) -> Option<&'a ipc::Project> {
    all.iter().find(|other| other.id != one.id && other.name == one.name && other.mac.is_some() != one.mac.is_some() && other.unread.is_none())
}

/// The ids a project row's acts carry in the dropdown: the act and the row's place among the projects.
pub const MERGE_AT: [&str; 24] = ["merge-0","merge-1","merge-2","merge-3","merge-4","merge-5","merge-6","merge-7","merge-8","merge-9","merge-10","merge-11","merge-12","merge-13","merge-14","merge-15","merge-16","merge-17","merge-18","merge-19","merge-20","merge-21","merge-22","merge-23"];
pub const DELETE_AT: [&str; 24] = ["delete-0","delete-1","delete-2","delete-3","delete-4","delete-5","delete-6","delete-7","delete-8","delete-9","delete-10","delete-11","delete-12","delete-13","delete-14","delete-15","delete-16","delete-17","delete-18","delete-19","delete-20","delete-21","delete-22","delete-23"];

/// What a pick in a project row's acts asks, and of the project at which place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowAct {
    Merge,
    Delete,
}

pub fn row_act(id: &str) -> Option<(RowAct, usize)> {
    MERGE_AT.iter().position(|one| *one == id).map(|n| (RowAct::Merge, n)).or_else(|| DELETE_AT.iter().position(|one| *one == id).map(|n| (RowAct::Delete, n)))
}

/// The acts beside the project at place `at`: Merge where a twin stands, then Delete.
fn acts_of(one: &ipc::Project, all: &[ipc::Project], macs: &[ipc::Mac], at: usize) -> Vec<crate::dropdown::Entry> {
    use crate::dropdown::{Entry, Row};
    let mut acts = Vec::new();
    if let Some(twin) = twin_of(one, all) {
        acts.push(Entry::Row(Row::new(MERGE_AT[at], format!("Merge with {} on {}", one.name, owner_of(macs, twin))).icon("git-merge").accent()));
    }
    if !acts.is_empty() {
        acts.push(Entry::Rule);
    }
    acts.push(Entry::Act { id: DELETE_AT[at], label: format!("Delete {}", one.name).into(), icon: Some("trash"), danger: true });
    acts
}

/// What the confirm says: the project, and the tasks that go with it. None says no more than the project.
pub fn delete_sentence(name: &str, tasks: usize) -> String {
    match tasks {
        0 => format!("Delete {name}?"),
        1 => format!("Delete {name}? Its 1 task goes with it."),
        n => format!("Delete {name}? Its {n} tasks go with it."),
    }
}

/// A cell under its caption, where a project is picked and every project's value stands beside its own.
fn captioned(look: &Look, caption: Option<(String, bool)>, cell: AnyElement) -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .gap(look.length(token::SPACE_1))
        .children(caption.map(|(said, accent)| {
            div()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_1))
                .text_size(look.length(token::TEXT_2XS))
                .line_height(look.length(token::LEADING_2XS))
                .text_color(if accent { look.color(token::ACCENT) } else { look.color(token::FG_SUBTLE) })
                .child(svg().flex_none().path(icon_path(if accent { "layers" } else { "globe" })).size(look.length(token::SPACE_3)).text_color(if accent { look.color(token::ACCENT) } else { look.color(token::FG_SUBTLE) }))
                .child(SharedString::from(said))
        }))
        .child(cell)
}

/// A page's values as rows in one card: each key's words at the left, and at the right its control, with the project
/// picked beside every project where one is. Bones stand in the controls until both are read.
pub fn grid(this: &SettingsOverlay, title: &str, keys: &[Key], look: &Look, window: &Window, cx: &Context<SettingsOverlay>) -> AnyElement {
    let project = this.scope.project.clone();
    let spread = this.spread(look, window, cx);
    let rows = rows(keys, project.is_some()).into_iter().enumerate().map(|(n, key)| {
        // The review tools are a list as wide as the card, which draws its own title.
        if key == Key::RunReviewTools {
            let block = super::review_rule::block(this, look, window, cx);
            let line = div().id("values-row-RunReviewTools").relative().when(n > 0, |line| line.border_t(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_SUBTLE))).child(block);
            return labelled(line, Role::Row, key.title()).into_any_element();
        }
        if key == Key::RunJudges {
            let block = super::judge_rule::block(this, look, window, cx);
            let line = div().id("values-row-RunJudges").relative().when(n > 0, |line| line.border_t(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_SUBTLE))).child(block);
            return labelled(line, Role::Row, key.title()).into_any_element();
        }
        let mut cells = div().flex().flex_wrap().items_start().gap_x(look.length(token::SPACE_6)).gap_y(look.length(token::SPACE_3));
        if key.every() {
            let caption = project.as_ref().map(|_| ("Every project".to_string(), false));
            cells = cells.child(captioned(look, caption, cell(this, (key, Column::Every), look, window, cx)));
        }
        if let Some((_, name)) = &project {
            cells = cells.child(captioned(look, Some((name.clone(), true)), cell(this, (key, Column::Own), look, window, cx)));
        }
        let mut said = vec![says(look, key.description()).into_any_element()];
        if key == Key::Tracker {
            said.extend(tracker_refused(this, look));
        }
        let row = Row {
            id: SharedString::from(format!("values-row-{key:?}")),
            title: key.title().into(),
            tip: None,
            chips: learned(this, key, look, window, cx).into_iter().collect(),
            says: said,
            changed: false,
            glyph: None,
            control: cells.into_any_element(),
        };
        let line = split_row(look, spread, row, n == 0).when(this.scope.reveal.get() == Some(key), |line| line.child(reveal(this.scope.page_scroll.clone(), Rc::clone(&this.scope.reveal), key)));
        labelled(line, Role::Row, key.title()).into_any_element()
    });
    let refused = this.scope.refused.clone().map(|said| labelled(super::view::refusal(look, said.clone()).id("values-refused"), Role::Alert, said).into_any_element());
    let shared_refused = this.scope.share_refused.clone().map(|said| labelled(super::view::refusal(look, said.clone()).id("project-shared-refused"), Role::Alert, said).into_any_element());
    let table = labelled(rows_card(look, SharedString::from(format!("values-grid-{title}")), rows.collect()), Role::Table, title.to_string());
    if refused.is_none() && shared_refused.is_none() {
        return table.into_any_element();
    }
    div().flex().flex_col().gap(look.length(token::SPACE_2)).child(table).children(refused).children(shared_refused).into_any_element()
}

/// Fleet's refusal of the project's tracker as it stands, such as the keys a Jira block lacks, in one line under the
/// row. Nothing where it can answer.
fn tracker_refused(this: &SettingsOverlay, look: &Look) -> Option<AnyElement> {
    let refused = this.scope.values.as_ref()?.tracker.as_ref()?.refused.as_deref()?;
    let said = capitalised(refused);
    Some(labelled(super::view::refusal(look, said.clone()).id("value-tracker-refused"), Role::Alert, said).into_any_element())
}

/// "Learned" beside how work lands, while the project's word is the one Fleet learned from his first answer. A press
/// on it, or Enter, takes the keys to the value it is about, so he can change it where he disagrees.
fn learned(this: &SettingsOverlay, key: Key, look: &Look, window: &Window, cx: &Context<SettingsOverlay>) -> Option<AnyElement> {
    if key != Key::Delivery || !this.learned_here() {
        return None;
    }
    let ink = look.color(token::STATUS_AWAITING_REVIEW);
    let chip = div()
        .id("value-learned-Delivery")
        .track_focus(&this.scope.learned)
        .flex_none()
        .px(look.length(token::SPACE_2))
        .rounded_full()
        .border(look.length(token::BORDER_WIDTH))
        .border_color(ink)
        .bg(look.color(token::STATUS_AWAITING_REVIEW_BG))
        .text_size(look.length(token::TEXT_2XS))
        .line_height(look.length(token::LEADING_2XS))
        .text_color(ink)
        .cursor_pointer()
        .hover(|chip| chip.bg(ink).text_color(look.color(token::BG_RAISED)))
        .tooltip(tip(LEARNED_WHY))
        .on_click(cx.listener(|this, _, window, cx| this.go_to_learned(window, cx)))
        .child("Learned");
    Some(labelled(ringed(look, chip, &this.scope.learned, window), Role::Button, LEARNED_NAME).into_any_element())
}

const LEARNED_WHY: &str = "Fleet learned this from your first answer. Press to change it";
const LEARNED_NAME: &str = "Learned: How work lands";

/// Scrolls the page the least that shows the row this fills, once, then lets go of the request. It waits while the page
/// has not been laid out.
fn reveal(page: ScrollHandle, pending: Rc<Cell<Option<Key>>>, key: Key) -> impl IntoElement {
    canvas(
        move |bounds, window, _| {
            let view = page.bounds();
            if pending.get() != Some(key) || view.size.height == Pixels::ZERO {
                return;
            }
            pending.set(None);
            let mut by = Pixels::ZERO;
            if bounds.bottom() > view.bottom() {
                by = bounds.bottom() - view.bottom();
            }
            if bounds.top() - by < view.top() {
                by = bounds.top() - view.top();
            }
            if by == Pixels::ZERO {
                return;
            }
            let offset = page.offset();
            page.set_offset(point(offset.x, (offset.y - by).max(-page.max_offset().y).min(Pixels::ZERO)));
            window.refresh();
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// A value to take the keys to: the page that holds it, with `project` picked in the Editing picker, or every project.
#[derive(Clone, Debug, PartialEq)]
pub struct SettingsAt {
    pub project: Editing,
    pub key: Key,
}

impl SettingsAt {
    /// How work lands, in `project`'s column, or every project's.
    pub fn delivery(project: Editing) -> SettingsAt {
        SettingsAt { project, key: Key::Delivery }
    }
}

/// A page of values: its band, then its rows.
pub fn page(this: &SettingsOverlay, entry: &'static super::entries::Entry, page: Page, look: &Look, window: &Window, cx: &Context<SettingsOverlay>) -> AnyElement {
    let who = this.scope.project.as_ref().map_or("every project".to_string(), |(_, name)| name.clone());
    let card = grid(this, entry.label, page.keys(), look, window, cx);
    this.rows_page(entry, format!("{}, for {who}.", page.description()).into(), false, Vec::new(), vec![card], look, window, cx)
}

/// One cell: a control that opens its choices, an empty place where every project has none, the share switch, or
/// a bone while its values are read.
fn cell(this: &SettingsOverlay, (key, column): (Key, Column), look: &Look, window: &Window, cx: &Context<SettingsOverlay>) -> AnyElement {
    let tall = look.length(token::H_CONTROL);
    if column == Column::Every && !key.every() {
        return div().h(tall).into_any_element();
    }
    // A key the project sets: every project's cell says what it overrides.
    let picked = this.scope.project.is_some();
    let overridden = (column == Column::Every && picked).then(|| this.scope.values.as_ref().and_then(|own| inherited(own, key))).flatten();
    if key == Key::Shared {
        return shared(this, look, window, cx).unwrap_or_else(|| bone(look, look.length(token::SPACE_12), look.length(token::H_BADGE)).into_any_element());
    }
    let values = match column {
        Column::Every => this.scope.every.as_ref(),
        Column::Own => this.scope.values.as_ref(),
    };
    let Some(values) = values else { return bone(look, px(SELECT_W), tall).into_any_element() };
    let Some(focus) = this.scope.cells.get(&(key, column)) else { return div().into_any_element() };
    // Nothing below the project sets it: the default's word, muted. A repository's or this Mac's word is shown and
    // cannot be changed here.
    let defaulted = matches!(overridden, Some((None, ValueLayer::Default)));
    let lock = if overridden.is_some() { locked(this.scope.values.as_ref(), key) } else { None };
    let (word, from) = match overridden {
        Some((None, ValueLayer::Default)) => (resolved(values, key).0, ValueLayer::Default),
        Some((word, from)) => (word, from),
        None => this.resolved_at(values, (key, column)),
    };
    let set = column == Column::Own && from == ValueLayer::Project;
    // A project cell that follows every project says so; the tracker, which no layer but a project's names, says
    // what it comes to.
    let same = column == Column::Own && !set;
    let said = if same && key.every() { "Same as every project".to_string() } else { this.said(key, word.as_deref(), cx) };
    let off = !this.live || this.scope.saving.is_some() || lock.is_some();
    let name = this.cell_name((key, column));
    let ink = if same || off || defaulted { look.color(token::FG_SUBTLE) } else { look.color(token::FG_DEFAULT) };
    let tooltip = (column == Column::Every && picked).then(|| lock.unwrap_or(if defaulted { "Armada's default" } else { "Changes every project" }));
    let clear = set.then(|| {
        let project = this.scope.project.as_ref().map(|(_, name)| name.clone()).unwrap_or_default();
        let clear = div()
            .id(SharedString::from(format!("value-clear-{key:?}")))
            .flex_none()
            .size(look.length(token::SPACE_4))
            .flex()
            .items_center()
            .justify_center()
            .rounded(look.length(token::RADIUS_SM))
            .when(!off, |clear| clear.cursor_pointer().hover(|style| style.bg(look.color(token::BG_HOVER))))
            .tooltip(tip(format!("Clears {project}'s value, so it follows every project again")))
            .child(svg().path(icon_path("x")).size(look.length(token::SPACE_3)).text_color(look.color(token::FG_MUTED)))
            .when(!off, |clear| {
                clear.on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.clear_cell(key, window, cx);
                }))
            });
        labelled(clear, Role::Button, format!("Clear {} for {project}", key.title()))
    });
    let options = this.options(key, word.as_deref(), cx);
    // What this Mac has, such as models, themes, layouts and trackers, grows, so it is a dropdown however few there are.
    let open_ended = matches!(key, Key::ReviewModel | Key::ReviewHarness | Key::Theme | Key::Layout | Key::Tracker);
    if !open_ended && !options.is_empty() && options.len() <= SEGMENTS_MAX {
        // Up to three words are segments: the word in force raised, in the accent where it is set at this layer.
        let strong = !same && !defaulted && lock.is_none();
        let mut track = segment_track(look, SharedString::from(format!("value-{key:?}-{column:?}"))).track_focus(focus);
        for (n, (option, option_said)) in options.iter().enumerate() {
            let on = word.as_deref() == Some(option.as_str());
            let pick = match (on, strong) {
                (true, true) => Pick::Set,
                (true, false) => Pick::Muted,
                (false, _) => Pick::No,
            };
            let press = option.clone();
            let segment = segment(look, SharedString::from(format!("value-{key:?}-{column:?}-{n}")), option_said.clone().into(), pick, off)
                .aria_toggled(if on { Toggled::True } else { Toggled::False })
                .when(!off && !(on && strong), |segment| {
                    segment.on_click(cx.listener(move |this, _, window, cx| {
                        if let Some(handle) = this.scope.cells.get(&(key, column)) {
                            window.focus(handle, cx);
                        }
                        this.write_cell((key, column), Some(press.clone()), window, cx);
                    }))
                });
            track = track.child(labelled(segment, Role::RadioButton, option_said.clone()));
        }
        let track = ringed(look, track, focus, window).when_some(tooltip, |track, said| track.tooltip(tip(said)));
        let beside = if same { Some(said.clone()) } else if defaulted { Some("Armada's default".to_string()) } else { lock.map(String::from) };
        return div()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_3))
            .h(tall)
            .child(labelled(track, Role::RadioGroup, name))
            .children(beside.filter(|beside| !beside.is_empty()).map(|beside| small(look, beside, look.color(token::FG_SUBTLE))))
            .children(clear)
            .into_any_element();
    }
    let control = div()
        .id(SharedString::from(format!("value-{key:?}-{column:?}")))
        .track_focus(focus)
        .flex_none()
        .w(px(SELECT_W))
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_2))
        .h(tall)
        .px(look.length(token::SPACE_3))
        .rounded(look.length(token::RADIUS_MD))
        .border(look.length(token::BORDER_WIDTH))
        .text_size(look.length(token::TEXT_SM))
        .line_height(look.length(token::LEADING_SM))
        .text_color(ink)
        .map(|control| {
            if set {
                control.border_color(look.color(token::ACCENT)).bg(look.color(token::ACCENT_FAINT)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
            } else if same {
                control.border_dashed().border_color(look.color(token::BORDER_DEFAULT))
            } else {
                control.border_color(look.color(token::BORDER_DEFAULT)).bg(look.color(token::BG_SUNKEN))
            }
        })
        .when(!off, |control| control.cursor_pointer().on_click(cx.listener(move |this, _, window, cx| this.open_cell((key, column), false, window, cx))))
        .when_some(tooltip, |control, said| control.tooltip(tip(said)))
        .child(div().flex_1().min_w_0().truncate().child(SharedString::from(said)));
    let control = match clear {
        Some(clear) => control.child(clear),
        None if lock.is_some() => control,
        None => control.child(svg().flex_none().path(icon_path("chevron-down")).size(look.length(token::SPACE_4)).text_color(look.color(token::FG_SUBTLE))),
    };
    labelled(ringed(look, control, focus, window), Role::ComboBox, name).into_any_element()
}

/// "Share with your other Macs": the project's switch. None for a project Fleet has not listed yet, or shows as
/// `unread`.
fn shared(this: &SettingsOverlay, look: &Look, window: &Window, cx: &Context<SettingsOverlay>) -> Option<AnyElement> {
    let (id, _) = this.scope.project.as_ref()?;
    let on = shared_of(this.scope.projects.as_ref()?, id)?;
    let off = !this.live || this.scope.saving.is_some();
    let focus = this.scope.cells.get(&(Key::Shared, Column::Own))?;
    let row = div()
        .id("project-shared")
        .flex()
        .items_center()
        .h(look.length(token::H_CONTROL_LG))
        .px(look.length(token::SPACE_2))
        .mx(-look.length(token::SPACE_2))
        .rounded(look.length(token::RADIUS_MD))
        .child(switch_track(look, on, off))
        .track_focus(focus)
        .when(!off, |row| row.cursor_pointer().on_click(cx.listener(|this, _, window, cx| this.flip_shared(window, cx))));
    Some(labelled(ringed(look, row, focus, window), Role::Switch, Key::Shared.title()).into_any_element())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ipc::{Project, ResolvedReviews, ResolvedValue};

    fn armada() -> ValuesSet {
        ValuesSet {
            delivery: Some("auto_land".into()),
            auto_merge: Some("always".into()),
            reviews: Some(ReviewsSet { plans: Some("review_and_approve".into()), ..ReviewsSet::default() }),
            look: Some(LookSet { density: Some("roomy".into()), ..LookSet::default() }),
            ..ValuesSet::default()
        }
    }

    #[test]
    fn every_value_a_project_sets_is_on_one_page_under_the_project() {
        // Every key `ValuesSet` has, named so a key added to it fails here until a page holds it. `workflows_off` is
        // switched a row at a time on the Workflows page, through `set_project_workflow`, and is on no values page. `review_on_new_pr` is on no page: a save of the project's review rule moves its tools onto `others` and clears it. `jobs_at_once` is a number, which no page here edits yet: a project's file or Kit's `values.yml` sets it, and a save carries it through unchanged. `preview` and `versions` are the same: stored and sent, and no page here edits them yet. `review_harness` is the Review agent row's, read off the project's own block since the layers do not resolve it.
        let ValuesSet { pr_mode: _, auto_merge: _, review_model: _, look: _, tracker: _, reviews: _, agent_starts: _, jobs_at_once: _, preview: _, versions: _, delivery: _, workflows_off: _, review_on_new_pr: _, review_harness: _ } = ValuesSet::default();
        let keys: Vec<Key> = [Body::Values(Page::PullRequests), Body::Values(Page::StartingJobs), Body::Values(Page::Look), Body::Shared].into_iter().flat_map(|body| keys_of(body).iter().copied()).collect();
        // The review kinds are held and not shown.
        let keys: Vec<Key> = keys.into_iter().chain([Key::Plans, Key::PullRequests, Key::Walks]).collect();
        let mut sorted = keys.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), keys.len(), "no key is on two pages");
        assert_eq!(sorted, KEYS.to_vec(), "every key is on a page");
        assert!(keys_of(Body::Models).is_empty() && keys_of(Body::Theme).is_empty() && keys_of(Body::Layout).is_empty());
    }

    #[test]
    fn a_set_cell_is_cleared_alone_and_the_rest_of_the_block_kept() {
        let cleared = with(Some(&armada()), Key::AutoMerge, None);
        assert_eq!(cleared, ValuesSet { auto_merge: None, ..armada() });
        let cleared = with(Some(&armada()), Key::Density, None);
        assert_eq!(cleared.look, None, "a look naming nothing is dropped");
        assert_eq!(cleared.delivery.as_deref(), Some("auto_land"));
        let set = with(Some(&armada()), Key::PrMode, Some("draft"));
        assert_eq!(set, ValuesSet { pr_mode: PrMode::from_wire("draft"), ..armada() });
    }

    #[test]
    fn a_kind_of_review_is_set_and_cleared_alone() {
        let set = with(Some(&armada()), Key::Walks, Some("review"));
        assert_eq!(set.reviews, Some(ReviewsSet { plans: Some("review_and_approve".into()), pull_requests: None, walks: Some("review".into()) }), "the other two still fall through");
        let cleared = with(Some(&set), Key::Plans, None);
        assert_eq!(cleared.reviews, Some(ReviewsSet { walks: Some("review".into()), ..ReviewsSet::default() }));
        let none = with(Some(&cleared), Key::Walks, None);
        assert_eq!(none.reviews, None, "a block naming no kind is not sent");
        assert_eq!(none.auto_merge.as_deref(), Some("always"));
    }

    fn values(plans: ValueLayer, pull_requests: ValueLayer) -> ResolvedValues {
        ResolvedValues {
            pr_mode: ResolvedValue { value: Some("draft".into()), from: ValueLayer::Kit, ..ResolvedValue::default() },
            auto_merge: ResolvedValue { value: Some("always".into()), from: ValueLayer::Project, ..ResolvedValue::default() },
            delivery: Some(ResolvedValue { value: Some("auto_land".into()), from: ValueLayer::Project, ..ResolvedValue::default() }),
            reviews: Some(ResolvedReviews {
                plans: "review_and_approve".into(),
                pull_requests: "review".into(),
                walks: "off".into(),
                from: ValueLayer::Project,
                plans_from: Some(plans),
                pull_requests_from: Some(pull_requests),
                walks_from: Some(ValueLayer::Default),
                plans_inherited: None,
                plans_inherited_from: None,
                pull_requests_inherited: None,
                pull_requests_inherited_from: None,
                walks_inherited: None,
                walks_inherited_from: None,
            }),
            ..ResolvedValues::default()
        }
    }

    #[test]
    fn a_cell_is_set_where_the_project_layer_said_it_and_same_where_it_falls_through() {
        let values = values(ValueLayer::Project, ValueLayer::Kit);
        assert!(set_here(&values, Key::Plans));
        assert!(!set_here(&values, Key::PullRequests), "each kind says its own layer, not the block's");
        assert!(!set_here(&values, Key::Walks));
        assert!(set_here(&values, Key::AutoMerge) && set_here(&values, Key::Delivery));
        assert!(!set_here(&values, Key::PrMode));
        assert_eq!(resolved(&ResolvedValues::default(), Key::Delivery), (Some(ASK.into()), ValueLayer::Default), "no layer says: each Job asks");
    }

    #[test]
    fn every_projects_block_is_what_came_from_kit() {
        let every = values(ValueLayer::Kit, ValueLayer::Default);
        let kit = kit_own(&every);
        assert_eq!(kit.pr_mode, PrMode::from_wire("draft"));
        assert_eq!(kit.reviews, Some(ReviewsSet { plans: Some("review_and_approve".into()), ..ReviewsSet::default() }));
        assert_eq!((kit.auto_merge, kit.delivery), (None, None), "a project's word is not Kit's");
    }

    #[test]
    fn every_project_draws_one_column_and_leaves_out_what_only_a_project_sets() {
        let one = cells(Page::StartingJobs.keys(), false);
        assert_eq!(one, vec![vec![(Key::AgentStarts, Column::Every)]], "Kit names no tracker");
        let two = cells(Page::StartingJobs.keys(), true);
        assert_eq!(two, vec![vec![(Key::AgentStarts, Column::Every), (Key::AgentStarts, Column::Own)], vec![(Key::Tracker, Column::Own)]], "the tracker's every project cell is empty");
        assert_eq!(cells(keys_of(Body::Shared), true), vec![vec![(Key::Shared, Column::Own)]]);
    }

    #[test]
    fn beside_a_key_the_project_sets_every_projects_cell_says_what_it_overrides_and_is_blank_where_nothing_does() {
        let mut own = values(ValueLayer::Project, ValueLayer::Kit);
        own.auto_merge.inherited = Some("checks-pass".into());
        own.auto_merge.inherited_from = Some(ValueLayer::Kit);
        own.delivery = Some(ResolvedValue { value: Some("auto_land".into()), from: ValueLayer::Project, learned: true, inherited: None, inherited_from: Some(ValueLayer::Default) });
        assert_eq!(inherited(&own, Key::AutoMerge), Some((Some("checks-pass".into()), ValueLayer::Kit)));
        assert_eq!(inherited(&own, Key::Delivery), Some((None, ValueLayer::Default)), "nothing below sets it: drawn unset");
        assert_eq!(inherited(&own, Key::PrMode), None, "a key the project does not set overrides nothing");
        if let Some(reviews) = own.reviews.as_mut() {
            reviews.plans_inherited_from = Some(ValueLayer::Default);
        }
        assert_eq!(inherited(&own, Key::Plans), Some((None, ValueLayer::Default)), "a kind nothing below sets reads off from the default: unset");
        assert_eq!(inherited(&own, Key::PullRequests), None, "a kind the project does not set");
        assert_eq!(locked(Some(&own), Key::AutoMerge), None, "Kit's word is changed from here");
        own.auto_merge.inherited_from = Some(ValueLayer::Machine);
        assert_eq!(locked(Some(&own), Key::AutoMerge), Some("Set on this Mac"));
        own.auto_merge.inherited_from = Some(ValueLayer::Repository);
        assert_eq!(locked(Some(&own), Key::AutoMerge), Some("Set by the repository"));
        let grid = cells(&[Key::AutoMerge, Key::Delivery, Key::Plans], true);
        assert_eq!(grid, vec![vec![(Key::AutoMerge, Column::Every), (Key::AutoMerge, Column::Own)], vec![(Key::Delivery, Column::Every), (Key::Delivery, Column::Own)], vec![(Key::Plans, Column::Every), (Key::Plans, Column::Own)]]);
    }


    #[test]
    fn the_arrows_move_along_a_row_and_to_the_same_column_above_and_below() {
        let grid = cells(Page::StartingJobs.keys(), true);
        assert_eq!(moved(&grid, (Key::AgentStarts, Column::Every), "right"), Some((Key::AgentStarts, Column::Own)));
        assert_eq!(moved(&grid, (Key::AgentStarts, Column::Every), "left"), None, "past the first column the sidebar takes the keys");
        assert_eq!(moved(&grid, (Key::AgentStarts, Column::Own), "down"), Some((Key::Tracker, Column::Own)));
        assert_eq!(moved(&grid, (Key::AgentStarts, Column::Every), "down"), Some((Key::Tracker, Column::Own)), "a row with no such column takes its nearest");
        assert_eq!(moved(&grid, (Key::Tracker, Column::Own), "down"), None);
    }

    #[test]
    fn the_picker_lists_every_project_each_with_its_mac_and_new_project_with_the_acts_beside_the_one_edited() {
        use crate::dropdown::Entry;
        let one = |id: &str, name: &str, values: Option<ValuesSet>, unread: Option<&str>| Project { id: id.into(), name: name.into(), values, unread: unread.map(String::from), ..Project::default() };
        let projects = Projects { projects: vec![one("armada", "Armada", Some(armada()), None), one("ledger", "Ledger", None, Some("the file is gone"))], loose: Vec::new(), left_out: Vec::new(), left_behind: Vec::new() };
        let rows = picker_rows(&Some(("armada".into(), "Armada".into())), Some(&projects), &[]);
        let said: Vec<(String, Option<String>, bool)> = rows
            .iter()
            .filter_map(|entry| match entry {
                Entry::Row(row) => Some((row.label.to_string(), row.detail.as_ref().map(|one| one.to_string()), row.off.is_some())),
                _ => None,
            })
            .collect();
        assert_eq!(
            said,
            [("Every project".into(), Some("defaults".into()), false), ("Armada".into(), Some("4 set here".into()), false), ("Ledger".into(), None, true), ("New project".into(), None, false)]
        );
        assert_eq!(rows.iter().filter(|entry| matches!(entry, Entry::Rule)).count(), 2);
        assert!(rows.iter().all(|entry| !matches!(entry, Entry::Act { .. })), "no act at the bottom of the menu");
        let acts = |rows: &[Entry], name: &str| -> Vec<String> {
            rows.iter()
                .find_map(|entry| match entry {
                    Entry::Row(row) if row.label.as_ref() == name => Some(row.acts().iter().filter_map(|act| if let Entry::Act { label, .. } | Entry::Row(crate::dropdown::Row { label, .. }) = act { Some(label.to_string()) } else { None }).collect()),
                    _ => None,
                })
                .unwrap_or_default()
        };
        assert_eq!(acts(&rows, "Armada"), ["Delete Armada"]);
        assert_eq!(acts(&rows, "Ledger"), ["Delete Ledger"], "a project not being edited has its acts too, for the keys and the pointer to open");
        assert!(acts(&rows, "Every project").is_empty() && acts(&rows, "New project").is_empty());
        let ledger = picker_rows(&Some(("ledger".into(), "Ledger".into())), Some(&projects), &[]);
        assert_eq!(acts(&ledger, "Ledger"), ["Delete Ledger"], "an unread project can still be deleted");
    }

    fn twins() -> Projects {
        let own = Project { id: "pricing".into(), name: "Pricing".into(), ..Project::default() };
        let copy = Project { id: "pricing-air".into(), name: "Pricing".into(), mac: Some("mac-air".into()), ..Project::default() };
        let other = Project { id: "onboarding".into(), name: "Onboarding".into(), ..Project::default() };
        Projects { projects: vec![own, copy, other], loose: Vec::new(), left_out: Vec::new(), left_behind: Vec::new() }
    }

    fn chip_and_acts(rows: &[crate::dropdown::Entry], id: &str) -> (Option<String>, Vec<String>) {
        use crate::dropdown::Entry;
        rows.iter()
            .find_map(|entry| match entry {
                Entry::Row(row) if row.id == id => Some((
                    row.chip_of().map(|(name, _)| name.to_string()),
                    row.acts().iter().filter_map(|act| if let Entry::Act { label, .. } | Entry::Row(crate::dropdown::Row { label, .. }) = act { Some(label.to_string()) } else { None }).collect(),
                )),
                _ => None,
            })
            .expect("the row")
    }

    #[test]
    fn every_project_row_wears_its_macs_chip_and_merge_is_offered_where_a_twin_stands() {
        let projects = twins();
        let at = super::super::overlay::AT;
        let own = picker_rows(&Some(("pricing".into(), "Pricing".into())), Some(&projects), &[]);
        assert_eq!(chip_and_acts(&own, at[0]), (Some("This Mac".into()), vec!["Merge with Pricing on mac-air".into(), "Delete Pricing".into()]));
        assert_eq!(chip_and_acts(&own, at[1]).0.as_deref(), Some("mac-air"), "a copy wears the Mac's name");
        assert_eq!(chip_and_acts(&own, at[2]), (Some("This Mac".into()), vec!["Delete Onboarding".into()]), "the row not edited has its own acts");
        assert_eq!(chip_and_acts(&own, at[1]).1, ["Merge with Pricing on This Mac", "Delete Pricing"], "a copy with a twin has Merge and Delete");
        let copy = picker_rows(&Some(("pricing-air".into(), "Pricing".into())), Some(&projects), &[]);
        assert_eq!(chip_and_acts(&copy, at[1]).1, ["Merge with Pricing on This Mac", "Delete Pricing"], "a copy is deleted as his own is");
        let lone_copy = Projects { projects: vec![Project { id: "solo".into(), name: "Solo".into(), mac: Some("mac-air".into()), ..Project::default() }], loose: Vec::new(), left_out: Vec::new(), left_behind: Vec::new() };
        assert_eq!(chip_and_acts(&picker_rows(&None, Some(&lone_copy), &[]), at[0]).1, ["Delete Solo"], "a copy with no twin has Delete alone");
        let alone = picker_rows(&Some(("onboarding".into(), "Onboarding".into())), Some(&projects), &[]);
        assert_eq!(chip_and_acts(&alone, at[2]).1, ["Delete Onboarding"], "no twin, no Merge");
    }

    #[test]
    fn a_listed_macs_name_is_the_chip_and_the_merge_words() {
        let macs = [ipc::Mac { id: "mac-air".into(), name: "Air".into(), colour: ipc::MacColour::Blue, ..Default::default() }];
        let rows = picker_rows(&Some(("pricing".into(), "Pricing".into())), Some(&twins()), &macs);
        assert_eq!(chip_and_acts(&rows, super::super::overlay::AT[1]).0.as_deref(), Some("Air"));
        assert_eq!(chip_and_acts(&rows, super::super::overlay::AT[0]).1[0], "Merge with Pricing on Air");
    }

    #[test]
    fn a_project_shows_the_share_switch_as_listed_and_an_unread_one_has_none() {
        let one = |id: &str, shared: bool, unread: Option<&str>| Project { id: id.into(), shared_with_macs: shared, unread: unread.map(String::from), ..Project::default() };
        let projects = Projects { projects: vec![one("web", true, None), one("api", false, None), one("lost", true, Some("the file is gone"))], loose: Vec::new(), left_out: Vec::new(), left_behind: Vec::new() };
        assert_eq!(shared_of(&projects, "web"), Some(true));
        assert_eq!(shared_of(&projects, "api"), Some(false));
        assert_eq!(shared_of(&projects, "lost"), None, "a project shown as unread has no switch");
        assert_eq!(shared_of(&projects, "none"), None);
    }

    use gpui::{TestAppContext, VisualTestContext};

    use super::super::mock::MockFleet;
    use super::super::wire::Wire;

    /// Settings over the mock Fleet, shut, on a page that is not the one a learned value is on.
    fn shut(cx: &mut TestAppContext) -> (gpui::Entity<SettingsOverlay>, &mut VisualTestContext, (String, String)) {
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::look::init(cx);
            crate::keymap::install(&crate::keymap::Rebinding::default(), cx);
        });
        let armada = crate::mock::projects().projects.first().map(|one| (one.id.clone(), one.name.clone())).expect("the mock Fleet's first project");
        let (overlay, cx) = cx.add_window_view(|window, cx| SettingsOverlay::new(Wire::Mock(Box::new(MockFleet::new())), window, cx));
        (overlay, cx, armada)
    }

    fn learned_at(armada: &(String, String)) -> SettingsAt {
        SettingsAt { project: Some(armada.clone()), key: Key::Delivery }
    }

    #[gpui::test]
    fn a_learned_chip_opens_settings_on_its_page_with_its_project_picked_and_its_row_focused(cx: &mut TestAppContext) {
        let (overlay, cx, armada) = shut(cx);
        cx.update(|window, cx| overlay.update(cx, |this, cx| this.go_to(learned_at(&armada), window, cx)));
        cx.run_until_parked();
        cx.update(|window, cx| {
            let this = overlay.read(cx);
            assert!(this.open, "Settings opened from shut");
            assert_eq!(this.scope.project.as_ref(), Some(&armada), "the project it is about is in the Editing picker");
            assert_eq!(this.picked, "values:pull-requests", "the page that holds How work lands");
            assert_eq!(this.cell_focused(window), Some((Key::Delivery, Column::Own)), "its row has the keys, in the project's column");
            assert!(this.learned_here(), "and the chip is drawn on it");
        });
    }

    #[gpui::test]
    fn a_link_from_another_page_and_project_changes_both_and_leaves_no_search_in_the_way(cx: &mut TestAppContext) {
        let (overlay, cx, armada) = shut(cx);
        cx.update(|window, cx| overlay.update(cx, |this, cx| this.show(None, false, window, cx)));
        cx.run_until_parked();
        cx.update(|window, cx| {
            overlay.update(cx, |this, cx| {
                this.pick("kit:models", cx);
                this.query.update(cx, |query, cx| query.set_value("models", window, cx));
                this.go_to(learned_at(&armada), window, cx);
            })
        });
        cx.run_until_parked();
        cx.update(|window, cx| {
            let this = overlay.read(cx);
            assert_eq!((this.scope.project.as_ref(), this.picked), (Some(&armada), "values:pull-requests"));
            assert_eq!(this.query_text(cx), "", "a search that hid the page is cleared");
            assert_eq!(this.cell_focused(window), Some((Key::Delivery, Column::Own)));
        });
    }

    #[gpui::test]
    fn the_learned_chip_is_a_stop_just_before_how_work_lands_and_enter_on_it_takes_the_keys_there(cx: &mut TestAppContext) {
        let (overlay, cx, armada) = shut(cx);
        cx.update(|window, cx| overlay.update(cx, |this, cx| this.go_to(learned_at(&armada), window, cx)));
        cx.run_until_parked();
        let stops = cx.update(|_, cx| overlay.read(cx).grid_stops(cx));
        let (chip, every, own) = cx.update(|_, cx| {
            let this = overlay.read(cx);
            (this.scope.learned.clone(), this.scope.cells[&(Key::Delivery, Column::Every)].clone(), this.scope.cells[&(Key::Delivery, Column::Own)].clone())
        });
        assert_eq!(stops.iter().take(3).collect::<Vec<_>>(), [&chip, &every, &own], "Tab reaches the chip, then the value in every project, then the project's");
        cx.update(|window, cx| window.focus(&chip, cx));
        cx.simulate_keystrokes("enter");
        cx.update(|window, cx| assert_eq!(overlay.read(cx).cell_focused(window), Some((Key::Delivery, Column::Own)), "Enter followed the link"));
    }

    #[gpui::test]
    fn the_chip_is_drawn_only_for_a_project_whose_word_was_learned(cx: &mut TestAppContext) {
        let (overlay, cx, armada) = shut(cx);
        cx.update(|window, cx| overlay.update(cx, |this, cx| this.go_to(learned_at(&armada), window, cx)));
        cx.run_until_parked();
        cx.update(|_, cx| assert!(overlay.read(cx).learned_here()));
        cx.update(|_, cx| {
            overlay.update(cx, |this, _| {
                if let Some(value) = this.scope.values.as_mut().and_then(|own| own.delivery.as_mut()) {
                    value.learned = false;
                }
            })
        });
        cx.update(|_, cx| assert!(!overlay.read(cx).learned_here(), "a word he set, or changed, is not learned"));
        cx.update(|window, cx| overlay.update(cx, |this, cx| this.edit(None, window, cx)));
        cx.run_until_parked();
        cx.update(|_, cx| assert!(!overlay.read(cx).learned_here(), "every project has none"));
    }

    #[gpui::test]
    fn a_line_in_the_thread_that_asks_the_app_for_settings_at_delivery_opens_it_on_its_project_with_its_row_focused(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::look::init(cx);
            crate::keymap::install(&crate::keymap::Rebinding::default(), cx);
        });
        let armada = crate::mock::projects().projects.first().map(|one| (one.id.clone(), one.name.clone())).expect("the mock Fleet's first project");
        let (screen, cx) = cx.add_window_view(|window, cx| {
            let under = cx.new(|_| gpui::Empty);
            crate::settings::SettingsScreen::mock(under.into(), window, cx)
        });
        cx.update(|_, cx| {
            let sink = cx.try_global::<crate::titlebar::AskedSink>().cloned().expect("Settings listens for what a line asks");
            (sink.0)(&crate::titlebar::Asked::SettingsAt(SettingsAt::delivery(Some(armada.clone()))), cx);
        });
        cx.run_until_parked();
        let overlay = screen.read_with(cx, |screen, _| screen.overlay.clone());
        cx.update(|window, cx| {
            let this = overlay.read(cx);
            assert!(this.open, "Settings opened");
            assert_eq!((this.scope.project.as_ref(), this.picked), (Some(&armada), "values:pull-requests"));
            assert_eq!(this.cell_focused(window), Some((Key::Delivery, Column::Own)));
        });
    }
}
