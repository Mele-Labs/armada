//! The values a person sets for how work behaves, laid over each other, the nearest winning:
//! **default, Machine, Kit, repository, Project, Job**. A key's answer names the layer it came
//! from, so a surface can say whose word it is.
//!
//! A Project sets them key by key over Kit, in a `values:` block of its own file. Kit's are a
//! `values.yml` of the same shape. How a repository *runs* (commands, Checks, ports) is not here:
//! it stays the repository's `armada.yml`. **Autonomy keeps the places it already has** (a piece
//! scoped to every repository, to a Project or to one repository) and is only read here, so it has no
//! second home; see [`AutonomyLayers`].
//!
//! **Pure.** Text in, values out, and no file or clock is touched, so a test drives every layer.

use std::path::Path;

use core_model::rule::{ActKind, Autonomy, AutonomyDefaults};
use core_model::{AgentStarts, AutoMerge, FEWEST_JOBS_AT_ONCE, FEWEST_VERSIONS, MOST_JOBS_AT_ONCE, MOST_VERSIONS, SHIPPED_JOBS_AT_ONCE, SHIPPED_VERSIONS, Board, BoardBlock, Layer, Look, Places, PrMode, ReviewMode, Reviews, ReviewsNamed, TrackerNamed, Values, WalkReview, DeliverySetting};
use serde_yaml_ng::{Mapping, Value};

use crate::error::{Fault, LoadError, Refusal};
use crate::settings::{SHIPPED_THEME, SPACINGS};
use crate::yaml::{self, Table};

const KEYS: &[&str] = &["pr_mode", "auto_merge", "review_model", "look", "tracker", "reviews", "agent_starts", "jobs_at_once", "preview", "versions", "delivery", "workflows_off", "review_on_new_pr", "review_harness"];
/// Kit's keys: a tracker and the workflows switched off are a Project's, so Kit's block refuses it as it does any key it has no word for.
const KIT_KEYS: &[&str] = &["pr_mode", "auto_merge", "review_model", "look", "reviews", "agent_starts", "jobs_at_once", "preview", "versions", "delivery"];
const LOOK: &[&str] = &["layout", "theme", "density", "board", "places", "metrics"];
const BOARD: &[&str] = &["blocks"];
const PLACES: &[&str] = &["order", "first"];
const BLOCK: &[&str] = &["kind", "x", "y", "w", "h", "view"];
const REVIEWS: &[&str] = &["plans", "pull_requests", "walks"];
const REVIEW_MODES: &[(&str, ReviewMode)] =
    &[("off", ReviewMode::Off), ("review", ReviewMode::Review), ("review_and_approve", ReviewMode::ReviewAndApprove)];
const REVIEW_MODES_LEGAL: &[&str] = &["off", "review", "review_and_approve"];
/// A walk takes no `review_and_approve`: it is the person's to look at.
const WALK_REVIEWS: &[(&str, WalkReview)] = &[("off", WalkReview::Off), ("review", WalkReview::Review)];
const WALK_REVIEWS_LEGAL: &[&str] = &["off", "review"];
const AGENT_STARTS: &[(&str, AgentStarts)] = &[("at_once", AgentStarts::AtOnce), ("ask_me", AgentStarts::AskMe)];
const AGENT_STARTS_LEGAL: &[&str] = &["at_once", "ask_me"];
const DELIVERIES: &[(&str, DeliverySetting)] = &[
    ("auto_land", DeliverySetting::AutoLand),
    ("open_pr", DeliverySetting::OpenPr),
    ("keep_local", DeliverySetting::KeepLocal),
    ("ask", DeliverySetting::Ask),
];
const DELIVERIES_LEGAL: &[&str] = &["auto_land", "open_pr", "keep_local", "ask"];
const KIT_FILE: &[&str] = &["version", "values"];
const PR_MODES: &[(&str, PrMode)] = &[("draft", PrMode::Draft), ("ready", PrMode::Ready)];
const PR_MODES_LEGAL: &[&str] = &["draft", "ready"];
const AUTO_MERGES: &[(&str, AutoMerge)] =
    &[("never", AutoMerge::Never), ("checks-pass", AutoMerge::ChecksPass), ("always", AutoMerge::Always)];
const AUTO_MERGES_LEGAL: &[&str] = &["never", "checks-pass", "always"];

/// The `values:` block at `key`, refusing every fault with its key. **A key not set is not held**,
/// and a refused one reads as not set, since a file with any refusal does not load. **`tracker` is read
/// only where `with_tracker`**, which is a Project's file and not Kit's, and so are `workflows_off`, `review_on_new_pr` and `review_harness`.
pub(crate) fn read_block(key: &str, root: &Value, with_tracker: bool, out: &mut Vec<Refusal>) -> Values {
    let Some(mut table) = Table::open(key, root, out) else { return Values::default() };
    let pr_mode = table
        .optional("pr_mode")
        .and_then(|value| yaml::word(&table.at("pr_mode"), value, PR_MODES, PR_MODES_LEGAL, PR_MODES_LEGAL, out));
    let auto_merge = table
        .optional("auto_merge")
        .and_then(|value| yaml::word(&table.at("auto_merge"), value, AUTO_MERGES, AUTO_MERGES_LEGAL, AUTO_MERGES_LEGAL, out));
    let review_model = table.optional("review_model").and_then(|value| yaml::text(&table.at("review_model"), value, out));
    let look_at = table.at("look");
    let look = table.optional("look").map(|value| read_look(&look_at, value, out)).unwrap_or_default();
    let tracker = if with_tracker {
        crate::manifest::tracker::read(&mut table, out).map(|block| TrackerNamed {
            provider: block.provider().map(str::to_string),
            keys: block.keys().clone(),
        })
    } else {
        None
    };
    let reviews_at = table.at("reviews");
    let reviews = table.optional("reviews").map(|value| read_reviews(&reviews_at, value, out)).unwrap_or_default();
    let agent_starts = table
        .optional("agent_starts")
        .and_then(|value| yaml::word(&table.at("agent_starts"), value, AGENT_STARTS, AGENT_STARTS_LEGAL, AGENT_STARTS_LEGAL, out));
    let jobs_at_once = table.optional("jobs_at_once").and_then(|value| {
        let at = table.at("jobs_at_once");
        let held = yaml::positive(&at, value, out)?;
        match u8::try_from(held).ok().filter(|held| (FEWEST_JOBS_AT_ONCE..=MOST_JOBS_AT_ONCE).contains(held)) {
            Some(held) => Some(held),
            None => {
                out.push(Refusal::new(&at, Fault::WrongType { wanted: "a number of Jobs from 1 to 8", found: "a number outside that range" }));
                None
            }
        }
    });
    let preview = table.optional("preview").and_then(|value| yaml::flag(&table.at("preview"), value, out));
    let versions = table.optional("versions").and_then(|value| {
        let at = table.at("versions");
        let held = yaml::positive(&at, value, out)?;
        match u8::try_from(held).ok().filter(|held| (FEWEST_VERSIONS..=MOST_VERSIONS).contains(held)) {
            Some(held) => Some(held),
            None => {
                out.push(Refusal::new(&at, Fault::WrongType { wanted: "a number of versions from 1 to 6", found: "a number outside that range" }));
                None
            }
        }
    });
    let delivery = table
        .optional("delivery")
        .and_then(|value| yaml::word(&table.at("delivery"), value, DELIVERIES, DELIVERIES_LEGAL, DELIVERIES_LEGAL, out));
    // An empty list is nothing switched off, never a refusal: the last switch turned back on can leave one.
    let workflows_off = match with_tracker.then(|| table.optional("workflows_off")).flatten() {
        Some(Value::Sequence(items)) if items.is_empty() => Vec::new(),
        Some(value) => yaml::list(&table.at("workflows_off"), value, out)
            .map(|items| items.into_iter().filter_map(|(at, item)| yaml::text(&at, item, out)).map(|id| id.trim().to_string()).collect())
            .unwrap_or_default(),
        None => Vec::new(),
    };
    let review_on_new_pr = match with_tracker.then(|| table.optional("review_on_new_pr")).flatten() {
        Some(Value::Sequence(items)) if items.is_empty() => Vec::new(),
        Some(value) => yaml::list(&table.at("review_on_new_pr"), value, out)
            .map(|items| items.into_iter().filter_map(|(at, item)| yaml::text(&at, item, out)).map(|id| id.trim().to_string()).collect())
            .unwrap_or_default(),
        None => Vec::new(),
    };
    let review_harness = with_tracker
        .then(|| table.optional("review_harness"))
        .flatten()
        .and_then(|value| yaml::text(&table.at("review_harness"), value, out))
        .map(|harness| harness.trim().to_string())
        .filter(|harness| !harness.is_empty());
    table.close(if with_tracker { KEYS } else { KIT_KEYS }, out);
    Values {
        pr_mode,
        auto_merge,
        review_model: review_model.map(|model| model.trim().to_string()),
        look,
        tracker,
        reviews,
        agent_starts,
        jobs_at_once,
        preview,
        versions,
        delivery,
        workflows_off,
        review_on_new_pr,
        review_harness,
    }
}

/// The `reviews:` block. **A kind it does not name is not set**, and falls through to the next layer.
fn read_reviews(key: &str, root: &Value, out: &mut Vec<Refusal>) -> ReviewsNamed {
    let Some(mut table) = Table::open(key, root, out) else { return ReviewsNamed::default() };
    let mode = |table: &mut Table<'_>, name: &str, out: &mut Vec<Refusal>| {
        let at = table.at(name);
        table.optional(name).and_then(|value| yaml::word(&at, value, REVIEW_MODES, REVIEW_MODES_LEGAL, REVIEW_MODES_LEGAL, out))
    };
    let plans = mode(&mut table, "plans", out);
    let pull_requests = mode(&mut table, "pull_requests", out);
    let walks_at = table.at("walks");
    let walks = table.optional("walks").and_then(|value| yaml::word(&walks_at, value, WALK_REVIEWS, WALK_REVIEWS_LEGAL, WALK_REVIEWS_LEGAL, out));
    table.close(REVIEWS, out);
    ReviewsNamed { plans, pull_requests, walks }
}

fn read_look(key: &str, root: &Value, out: &mut Vec<Refusal>) -> Look {
    let Some(mut table) = Table::open(key, root, out) else { return Look::default() };
    let layout = table.optional("layout").and_then(|value| yaml::text(&table.at("layout"), value, out));
    let theme = table.optional("theme").and_then(|value| yaml::text(&table.at("theme"), value, out));
    let density_at = table.at("density");
    let density = table.optional("density").and_then(|value| yaml::text(&density_at, value, out)).and_then(|found| {
        if SPACINGS.contains(&found.as_str()) {
            return Some(found);
        }
        out.push(Refusal::new(density_at.clone(), Fault::NotInTheSchema { value: found, legal: SPACINGS }));
        None
    });
    let board_at = table.at("board");
    let board = table.optional("board").map(|value| read_board(&board_at, value, out));
    let places_at = table.at("places");
    let places = table.optional("places").map(|value| read_places(&places_at, value, out));
    let metrics_at = table.at("metrics");
    let metrics = table.optional("metrics").map(|value| crate::metrics::read_metrics(&metrics_at, value, out)).unwrap_or_default();
    table.close(LOOK, out);
    Look { layout, theme, density, board, places, metrics }
}

/// The `look.board:` block, `blocks:` a list. **An empty list is a board with no block drawn**, not a refusal, and is
/// kept as one: only a project that wrote no `board:` has none.
fn read_board(key: &str, root: &Value, out: &mut Vec<Refusal>) -> Board {
    let Some(mut table) = Table::open(key, root, out) else { return Board::default() };
    let blocks_at = table.at("blocks");
    let blocks = match table.optional("blocks") {
        Some(Value::Sequence(items)) if items.is_empty() => Vec::new(),
        Some(value) => yaml::list(&blocks_at, value, out)
            .map(|items| items.into_iter().filter_map(|(at, item)| read_block_of_board(&at, item, out)).collect())
            .unwrap_or_default(),
        None => Vec::new(),
    };
    table.close(BOARD, out);
    Board { blocks }
}

/// The `look.places:` block: `order:` a list of place ids and `first:` the one the window opens on. **An empty `order`
/// is a window with no place**, not a refusal, and is kept as one: only a project that wrote no `places:` has none.
/// Ids are Bridge's words, kept as written, so one this build does not know survives; an empty one is refused.
fn read_places(key: &str, root: &Value, out: &mut Vec<Refusal>) -> Places {
    let Some(mut table) = Table::open(key, root, out) else { return Places::default() };
    let order_at = table.at("order");
    let order = match table.optional("order") {
        Some(Value::Sequence(items)) if items.is_empty() => Vec::new(),
        Some(value) => yaml::list(&order_at, value, out)
            .map(|items| items.into_iter().filter_map(|(at, item)| yaml::text(&at, item, out)).collect())
            .unwrap_or_default(),
        None => Vec::new(),
    };
    let first = table.optional("first").and_then(|value| yaml::text(&table.at("first"), value, out));
    table.close(PLACES, out);
    Places { order, first }
}

fn read_block_of_board(key: &str, root: &Value, out: &mut Vec<Refusal>) -> Option<BoardBlock> {
    let mut table = Table::open(key, root, out)?;
    let kind = table.required("kind", out).and_then(|value| yaml::text(&table.at("kind"), value, out));
    let view = table.required("view", out).and_then(|value| yaml::text(&table.at("view"), value, out));
    let mut cell = |name: &str, out: &mut Vec<Refusal>| {
        let at = table.at(name);
        table.required(name, out).and_then(|value| yaml::counted(&at, value, out)).map(|n| u8::try_from(n).unwrap_or(u8::MAX))
    };
    let (x, y, w, h) = (cell("x", out), cell("y", out), cell("w", out), cell("h", out));
    table.close(BLOCK, out);
    Some(BoardBlock { kind: kind?, x: x?, y: y?, w: w?, h: h?, view: view? })
}

/// The `values:` block as YAML, holding only the keys `values` sets. `None` where it sets none.
pub(crate) fn block_value(values: &Values) -> Option<Value> {
    let text = |written: &str| Value::String(written.to_string());
    let mut block = Mapping::new();
    if let Some(mode) = values.pr_mode {
        block.insert(text("pr_mode"), text(mode.as_wire()));
    }
    if let Some(policy) = values.auto_merge {
        block.insert(text("auto_merge"), text(policy.as_written()));
    }
    if let Some(model) = &values.review_model {
        block.insert(text("review_model"), text(model));
    }
    let mut look = Mapping::new();
    for (name, held) in [("layout", &values.look.layout), ("theme", &values.look.theme), ("density", &values.look.density)] {
        if let Some(held) = held {
            look.insert(text(name), text(held));
        }
    }
    if let Some(board) = &values.look.board {
        let blocks = board
            .blocks
            .iter()
            .map(|one| {
                let mut written = Mapping::new();
                written.insert(text("kind"), text(&one.kind));
                for (name, cell) in [("x", one.x), ("y", one.y), ("w", one.w), ("h", one.h)] {
                    written.insert(text(name), Value::Number(cell.into()));
                }
                written.insert(text("view"), text(&one.view));
                Value::Mapping(written)
            })
            .collect();
        let mut kept = Mapping::new();
        kept.insert(text("blocks"), Value::Sequence(blocks));
        look.insert(text("board"), Value::Mapping(kept));
    }
    if let Some(places) = &values.look.places {
        let mut kept = Mapping::new();
        kept.insert(text("order"), Value::Sequence(places.order.iter().map(|id| text(id)).collect()));
        if let Some(first) = &places.first {
            kept.insert(text("first"), text(first));
        }
        look.insert(text("places"), Value::Mapping(kept));
    }
    if !values.look.metrics.is_empty() {
        look.insert(text("metrics"), crate::metrics::metrics_value(&values.look.metrics));
    }
    if !look.is_empty() {
        block.insert(text("look"), Value::Mapping(look));
    }
    if let Some(tracker) = &values.tracker {
        let mut named = Mapping::new();
        if let Some(provider) = &tracker.provider {
            named.insert(text("provider"), text(provider));
        }
        for (name, held) in &tracker.keys {
            named.insert(text(name), text(held));
        }
        block.insert(text("tracker"), Value::Mapping(named));
    }
    let reviews = &values.reviews;
    let mut named = Mapping::new();
    if let Some(mode) = reviews.plans {
        named.insert(text("plans"), text(mode.as_wire()));
    }
    if let Some(mode) = reviews.pull_requests {
        named.insert(text("pull_requests"), text(mode.as_wire()));
    }
    if let Some(mode) = reviews.walks {
        named.insert(text("walks"), text(mode.as_wire()));
    }
    if !named.is_empty() {
        block.insert(text("reviews"), Value::Mapping(named));
    }
    if let Some(starts) = values.agent_starts {
        block.insert(text("agent_starts"), text(starts.as_wire()));
    }
    if let Some(places) = values.jobs_at_once {
        block.insert(text("jobs_at_once"), Value::Number(places.into()));
    }
    if let Some(preview) = values.preview {
        block.insert(text("preview"), Value::Bool(preview));
    }
    if let Some(versions) = values.versions {
        block.insert(text("versions"), Value::Number(versions.into()));
    }
    if let Some(delivery) = values.delivery {
        block.insert(text("delivery"), text(delivery.as_wire()));
    }
    if !values.workflows_off.is_empty() {
        block.insert(text("workflows_off"), Value::Sequence(values.workflows_off.iter().map(|id| text(id)).collect()));
    }
    if !values.review_on_new_pr.is_empty() {
        block.insert(text("review_on_new_pr"), Value::Sequence(values.review_on_new_pr.iter().map(|id| text(id)).collect()));
    }
    if let Some(harness) = &values.review_harness {
        block.insert(text("review_harness"), text(harness));
    }
    (!block.is_empty()).then_some(Value::Mapping(block))
}

/// Read Kit's `values.yml` from its text: `version: 1` and a `values:` block. **An empty file is not
/// one**; an absent file is what sets nothing, and is the caller's to say. `path` is only named in a refusal.
pub fn parse_kit_values(path: &Path, text: &str) -> Result<Values, LoadError> {
    let root: Value = serde_yaml_ng::from_str(text).map_err(|cause| LoadError::NotYaml { path: path.to_path_buf(), cause })?;
    let mut out = Vec::new();
    let mut values = Values::default();
    if let Some(mut top) = Table::open("", &root, &mut out) {
        if let Some(version) = top.required("version", &mut out).and_then(|value| yaml::positive("version", value, &mut out)) {
            if version != 1 {
                out.push(Refusal::new("version", Fault::NotYetCarried { value: version.to_string(), carried: &["1"] }));
            }
        }
        if let Some(block) = top.optional("values") {
            values = read_block("values", block, false, &mut out);
        }
        top.close(KIT_FILE, &mut out);
    }
    match out.is_empty() {
        true => Ok(values),
        false => Err(LoadError::Refused { path: path.to_path_buf(), refusals: out }),
    }
}

/// `values` as the text of Kit's `values.yml`.
pub fn kit_values_text(values: &Values) -> Result<String, String> {
    let mut top = Mapping::new();
    top.insert(Value::String("version".into()), Value::Number(1.into()));
    top.insert(Value::String("values".into()), block_value(values).unwrap_or_else(|| Value::Mapping(Mapping::new())));
    crate::piece_text(&Value::Mapping(top))
}

/// What Armada ships when nothing else speaks: pull requests ready, no machine merging, the shipped
/// theme and the default density. `review_model` and `layout` have none of their own, and the
/// caller adds the review model the Machine's settings ship.
pub fn shipped_values() -> Values {
    Values {
        pr_mode: Some(PrMode::Ready),
        auto_merge: Some(AutoMerge::Never),
        review_model: None,
        look: Look { layout: None, theme: Some(SHIPPED_THEME.to_string()), density: Some("default".to_string()), board: None, places: None, metrics: Vec::new() },
        tracker: None,
        reviews: ReviewsNamed::default(),
        agent_starts: Some(AgentStarts::AtOnce),
        jobs_at_once: Some(SHIPPED_JOBS_AT_ONCE),
        preview: Some(false),
        versions: Some(SHIPPED_VERSIONS),
        delivery: None,
        workflows_off: Vec::new(),
        review_on_new_pr: Vec::new(),
        review_harness: None,
    }
}

/// One key's answer: the value, and the layer it came from. **`None` is a key no layer set and the
/// default has no word for**, and then `from` is [`Layer::Default`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedValue<T> {
    pub value: Option<T>,
    pub from: Layer,
}

/// What autonomy says for one kind of act, and the layer it came from: `Kit`, `Project` or
/// `Repository`, or the kind's own default.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolvedAutonomy {
    pub kind: ActKind,
    pub value: Autonomy,
    pub from: Layer,
}

/// The autonomy pieces that apply, by the place each is scoped to: every repository (Kit's own
/// and anywhere else), a Project, and one repository. **Read as `Autonomies` holds them**, which is the
/// only home autonomy has. A repository's laid over its Project's, as the pieces always were.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AutonomyLayers {
    pub kit: AutonomyDefaults,
    pub project: AutonomyDefaults,
    pub repository: AutonomyDefaults,
}

/// What each layer sets. `job` is what the Job itself was started with: nothing sets one yet, and it
/// is the nearest, so the day something does it wins without a change here.
#[derive(Clone, Debug, Default)]
pub struct Layers {
    pub default: Values,
    pub machine: Values,
    pub kit: Values,
    pub repository: Values,
    pub project: Values,
    pub job: Values,
    pub autonomy: AutonomyLayers,
}

/// Every key resolved, each with its layer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedValues {
    pub pr_mode: ResolvedValue<PrMode>,
    pub auto_merge: ResolvedValue<AutoMerge>,
    pub review_model: ResolvedValue<String>,
    pub layout: ResolvedValue<String>,
    pub theme: ResolvedValue<String>,
    pub density: ResolvedValue<String>,
    /// The tracker a layer named, a Project's over its repository's. **`None` is the forge's own**, or the
    /// repository's where this is a Job's: no Machine, Kit or default layer names one.
    pub tracker: ResolvedValue<TrackerNamed>,
    /// How work is reviewed before the person sees it, each kind resolved on its own. **A kind no layer sets is Off.**
    pub reviews: ResolvedReviews,
    /// Whether a Job an agent or the Operator starts begins at once. **The shipped word is `AtOnce`.**
    pub agent_starts: ResolvedValue<AgentStarts>,
    /// How many Jobs a Job runs at once below it. **The shipped number is 2.**
    pub jobs_at_once: ResolvedValue<u8>,
    /// Whether a Job offers its branch for the person to try before it lands. **The shipped word is false.**
    pub preview: ResolvedValue<bool>,
    /// How many versions of one change a Job makes side by side. **The shipped number is 1.**
    pub versions: ResolvedValue<u8>,
    /// How a Job lands its work. **`None` is the question**: no layer sets it and the default has no word for it.
    pub delivery: ResolvedValue<DeliverySetting>,
    /// One for each kind of act, in the order of the kinds.
    pub autonomy: Vec<ResolvedAutonomy>,
}

/// How each kind of work is reviewed, and the layer each kind's word came from. **A kind falls through on its own**:
/// a project may set one and leave the others to Kit. `None` is a kind no layer sets, which is Off.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedReviews {
    pub plans: ResolvedValue<ReviewMode>,
    pub pull_requests: ResolvedValue<ReviewMode>,
    pub walks: ResolvedValue<WalkReview>,
}

impl ResolvedReviews {
    /// Every kind as a word, Off where no layer set it.
    pub fn all(&self) -> Reviews {
        Reviews {
            plans: self.plans.value.unwrap_or_default(),
            pull_requests: self.pull_requests.value.unwrap_or_default(),
            walks: self.walks.value.unwrap_or_default(),
        }
    }

    /// The nearest layer that set any kind, else the default.
    pub fn nearest_layer(&self) -> Layer {
        let set = [
            self.plans.value.is_some().then_some(self.plans.from),
            self.pull_requests.value.is_some().then_some(self.pull_requests.from),
            self.walks.value.is_some().then_some(self.walks.from),
        ];
        set.into_iter().flatten().max().unwrap_or(Layer::Default)
    }
}

/// The nearest layer that sets the key, else the default's word, else nothing.
fn nearest<T: Clone>(layers: &Layers, of: impl Fn(&Values) -> Option<T>) -> ResolvedValue<T> {
    let ordered = [
        (Layer::Job, &layers.job),
        (Layer::Project, &layers.project),
        (Layer::Repository, &layers.repository),
        (Layer::Kit, &layers.kit),
        (Layer::Machine, &layers.machine),
        (Layer::Default, &layers.default),
    ];
    for (layer, values) in ordered {
        if let Some(value) = of(values) {
            return ResolvedValue { value: Some(value), from: layer };
        }
    }
    ResolvedValue { value: None, from: Layer::Default }
}

/// Lay the layers over each other. **A Project's auto merge replaces the repository's**: nothing
/// is folded between them.
pub fn resolve(layers: &Layers) -> ResolvedValues {
    let autonomy = &layers.autonomy;
    ResolvedValues {
        pr_mode: nearest(layers, |values| values.pr_mode),
        auto_merge: nearest(layers, |values| values.auto_merge),
        review_model: nearest(layers, |values| values.review_model.clone()),
        layout: nearest(layers, |values| values.look.layout.clone()),
        theme: nearest(layers, |values| values.look.theme.clone()),
        density: nearest(layers, |values| values.look.density.clone()),
        tracker: nearest(layers, |values| values.tracker.clone()),
        reviews: ResolvedReviews {
            plans: nearest(layers, |values| values.reviews.plans),
            pull_requests: nearest(layers, |values| values.reviews.pull_requests),
            walks: nearest(layers, |values| values.reviews.walks),
        },
        agent_starts: nearest(layers, |values| values.agent_starts),
        jobs_at_once: nearest(layers, |values| values.jobs_at_once),
        preview: nearest(layers, |values| values.preview),
        versions: nearest(layers, |values| values.versions),
        delivery: nearest(layers, |values| values.delivery),
        autonomy: ActKind::ALL
            .iter()
            .map(|kind| {
                let from = [(Layer::Repository, &autonomy.repository), (Layer::Project, &autonomy.project), (Layer::Kit, &autonomy.kit)]
                    .into_iter()
                    .find_map(|(layer, set)| set.get(*kind).map(|value| (value, layer)));
                match from {
                    Some((value, from)) => ResolvedAutonomy { kind: *kind, value, from },
                    None => ResolvedAutonomy { kind: *kind, value: kind.default_autonomy(), from: Layer::Default },
                }
            })
            .collect(),
    }
}
