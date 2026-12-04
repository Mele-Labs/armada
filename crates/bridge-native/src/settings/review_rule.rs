//! Pull requests › Review checks: each review tool a repository of the project has, one row each. The row says the
//! tool's name, where it came from and the model it runs on, and under them one line of words: the moments it runs at,
//! whether its findings block the merge, whether it runs on its own or asks first, and the files it reads. At its right,
//! Edit and the switch that says whether the rule runs it. Edit opens every setting in place: name, prompt, model (the
//! composer's harness, model and effort panel), the moments, findings, how it starts and its files. A tool switched off
//! draws its line quieter and is set up the same. In the header, New check writes a tool of Kit's, and the cap per PR
//! under the title is what the tools may spend on one pull request.
//!
//! **Every Edit, the switch and the cap edit one rule of the project's, `Review my PRs`**: when a Job opens a pull
//! request, run review tools. A tool switched off stays in it with `off`, and the rule goes once no tool is on and none
//! switched off has settings of its own. Others' PRs is the `others` moment, which took the place of the project's
//! `review_on_new_pr`: a save moves the tools that value still names into the rule and clears it. The rule is saved
//! through `save_lifecycle_piece`, as a piece within the project. A tool the rule narrows by workflow or feature says
//! how under its name, and a press on that line opens the rule in the workflow editor. A tool's prompt, model, effort
//! and harness are its own file, saved through `save_review_tool`; its moments, findings, start and files are its pick
//! in the rule, and the file holds nothing of them.
//!
//! The tools and the rule are read off the main thread when the project's page is shown.

use std::collections::BTreeMap;

use gpui::{div, prelude::*, AnyElement, Context, Entity, FocusHandle, Focusable, FontWeight, Role, SharedString, Subscription, Task, Toggled, Window};
use gpui_component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use ipc::{LifecycleRule, PieceScope, ReviewToolKind, ReviewToolSource, ReviewTrigger, RuleAct, RuleNarrowing, RuleReviewTool, RuleWhen, ValuesSet};

use super::overlay::SettingsOverlay;
use super::project::{Column, Key};
use super::rows::{segment, segment_track, Pick};
use super::view::{bone, ghost_with, mono, refusal, ringed, small, switch_track, tip};
use crate::assets::icon_path;
use crate::job_view::tune::{display_of, effort_meter, effort_place, TunePicker, Tuned};
use crate::labels::labelled;
use crate::lanes_editor::rule as rules;
use crate::look::{token, Look};

/// The project's one rule, by the id its file carries and the name it is read by.
pub const RULE_ID: &str = "review_my_prs";
pub const RULE_NAME: &str = "Review my PRs";

/// The moments a check can run at, in the order Edit lists them.
pub const TRIGGERS: [ReviewTrigger; 4] = [ReviewTrigger::Opened, ReviewTrigger::Push, ReviewTrigger::Ready, ReviewTrigger::Others];

/// A moment as the row's line says it, and its box in Edit is read by.
pub fn trigger_said(trigger: ReviewTrigger) -> &'static str {
    match trigger {
        ReviewTrigger::Opened => "When a PR opens",
        ReviewTrigger::Push => "On push",
        ReviewTrigger::Ready => "When the Job is ready",
        ReviewTrigger::Others => "On others' PRs",
    }
}

/// The moments in words, joined with commas and a final "and": `When a PR opens, on push and on others' PRs`.
pub fn triggers_said(on: &[ReviewTrigger]) -> String {
    let words: Vec<String> = TRIGGERS
        .into_iter()
        .filter(|one| on.contains(one))
        .enumerate()
        .map(|(n, one)| {
            let said = trigger_said(one);
            if n == 0 { said.to_string() } else { said.chars().take(1).flat_map(char::to_lowercase).chain(said.chars().skip(1)).collect() }
        })
        .collect();
    match words.as_slice() {
        [] => "Runs on no trigger".to_string(),
        [one] => one.clone(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// A row's line, in its four parts: the moments, the findings, how it starts, and the files.
pub fn line_parts(on: &[ReviewTrigger], blocking: bool, ask: bool, paths: &[String]) -> [String; 4] {
    [
        triggers_said(on),
        if blocking { "Blocks the merge" } else { "Advisory" }.to_string(),
        if ask { "Asks you first" } else { "Runs on its own" }.to_string(),
        if paths.is_empty() { "All files".to_string() } else { paths.join(", ") },
    ]
}

/// A row's line, as one string: `On push · Blocks the merge · Runs on its own · src/db/**`.
pub fn line_said(on: &[ReviewTrigger], blocking: bool, ask: bool, paths: &[String]) -> String {
    line_parts(on, blocking, ask, paths).join(" \u{b7} ")
}

/// What the open form's moments, findings and start hold, saved on the pick with Save.
#[derive(Clone, Debug, PartialEq, Eq)]
struct FormPick {
    on: Vec<ReviewTrigger>,
    blocking: bool,
    ask: bool,
}

impl Default for FormPick {
    fn default() -> FormPick {
        FormPick { on: ReviewTrigger::when_unsaid(), blocking: false, ask: false }
    }
}

/// The keys of the form's boxes and segments.
struct FormKeys {
    triggers: [FocusHandle; 4],
    /// Block the merge, then Advisory.
    findings: [FocusHandle; 2],
    /// On its own, then Ask me.
    starts: [FocusHandle; 2],
}

/// The fields the forms in the list type into: one form is open at a time, so they share them.
struct Fields {
    /// New check's name.
    name: Entity<InputState>,
    /// The prompt, of the tool being edited or the new check.
    prompt: Entity<TextareaState>,
    /// The files field of the Edit and New check forms, split by commas.
    files: Entity<InputState>,
    /// The cap per PR, in dollars.
    cap: Entity<InputState>,
}

/// Which form is open in the list.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Open {
    /// Every setting of a tool, by its id.
    Edit(String),
    /// New check.
    New,
}

/// What the page holds of the tools and the rule.
pub struct ReviewRule {
    /// The project they were read for.
    project: Option<String>,
    /// The repository a new or edited tool is written for: the project's first.
    manifest: Option<String>,
    /// `None` while read; `Err` is Fleet's own sentence.
    tools: Option<Result<Vec<ipc::ReviewTool>, String>>,
    /// The project's rule, where it has one.
    rule: Option<Result<Option<LifecycleRule>, String>>,
    /// A switch's key by tool id, and a narrowing line's. The first switch takes the grid cell's.
    stops: BTreeMap<String, FocusHandle>,
    links: BTreeMap<String, FocusHandle>,
    /// Each row's Edit, by tool id.
    edits: BTreeMap<String, FocusHandle>,
    /// New check, and the Save and Cancel of the open form.
    new: FocusHandle,
    form_save: FocusHandle,
    form_cancel: FocusHandle,
    fields: Fields,
    /// What the open form's Model field holds, and its key.
    tuning: FormTuning,
    tune_key: FocusHandle,
    /// What the open form's moments, findings and start hold, and their keys.
    pick: FormPick,
    pick_keys: FormKeys,
    /// The harness, model and effort panel, while it is open under the Model field.
    tune: Option<(Entity<TunePicker>, Vec<Subscription>)>,
    open: Option<Open>,
    /// What Fleet said of the last save, where it refused.
    refused: Option<String>,
    /// What Fleet said of the open form's save, or why it was not sent.
    form_refused: Option<String>,
    saving: bool,
    read: Option<Task<()>>,
    save: Option<Task<()>>,
    _typing: Vec<Subscription>,
}

impl ReviewRule {
    pub fn new(window: &mut Window, cx: &mut Context<SettingsOverlay>) -> ReviewRule {
        let fields = Fields {
            name: cx.new(|cx| InputState::new(window, cx).placeholder("Name")),
            prompt: cx.new(|cx| TextareaState::new(window, cx).auto_grow(4, 16)),
            files: cx.new(|cx| InputState::new(window, cx).placeholder("All files")),
            cap: cx.new(|cx| InputState::new(window, cx).placeholder("No cap")),
        };
        // Enter keeps the cap typed, and so does leaving it.
        let typing = vec![
            cx.subscribe_in(&fields.cap, window, |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                    this.save_review_cap(window, cx);
                }
            }),
        ];
        ReviewRule {
            project: None,
            manifest: None,
            tools: None,
            rule: None,
            stops: BTreeMap::new(),
            links: BTreeMap::new(),
            edits: BTreeMap::new(),
            new: cx.focus_handle().tab_stop(true),
            form_save: cx.focus_handle().tab_stop(true),
            form_cancel: cx.focus_handle().tab_stop(true),
            fields,
            tuning: FormTuning::default(),
            tune_key: cx.focus_handle().tab_stop(true),
            pick: FormPick::default(),
            pick_keys: FormKeys {
                triggers: std::array::from_fn(|_| cx.focus_handle().tab_stop(true)),
                findings: std::array::from_fn(|_| cx.focus_handle().tab_stop(true)),
                starts: std::array::from_fn(|_| cx.focus_handle().tab_stop(true)),
            },
            tune: None,
            open: None,
            refused: None,
            form_refused: None,
            saving: false,
            read: None,
            save: None,
            _typing: typing,
        }
    }
}

/// The harness, model and effort a form saves into the tool's file, each absent for the review model's own.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct FormTuning {
    model: Option<String>,
    effort: Option<String>,
    harness: Option<String>,
}

/// One row: the tool, where it came from, its model, how the rule narrows it, and what the rule says of it.
struct Shown {
    id: String,
    name: String,
    kind: ReviewToolKind,
    source: ReviewToolSource,
    model: Option<String>,
    effort: Option<String>,
    harness: Option<String>,
    /// The rule runs it. Off, its line still says how it is set up.
    on: bool,
    /// How the rule narrows the tool by workflow or feature, said as the line that opens the rule.
    narrowed: Option<String>,
    triggers: Vec<ReviewTrigger>,
    blocking: bool,
    /// Ask me: it waits for his OK on the PR. Off, it runs by itself.
    ask: bool,
    paths: Vec<String>,
}

/// Where a tool was read from, as its row says it.
pub fn source_said(source: ReviewToolSource) -> &'static str {
    match source {
        ReviewToolSource::Armada => "Armada's",
        ReviewToolSource::Repository => "This project's",
        ReviewToolSource::Kit => "Yours",
    }
}

/// The model a tool runs on, as its row says it: the project's review model where its file names none.
pub fn model_line(model: Option<&str>) -> String {
    model.filter(|model| !model.trim().is_empty()).map_or_else(|| "Review model".to_string(), crate::job_view::subagent_read::model_said)
}

/// An effort as a row and the Model field say it: `High`.
pub fn effort_said(effort: &str) -> String {
    match effort {
        "xhigh" => "Extra high".to_string(),
        word => word.chars().take(1).flat_map(char::to_uppercase).chain(word.chars().skip(1)).collect(),
    }
}

/// Where a tool came from, its model and its effort, as the line under its name: `Armada's · Opus · High`. A harness
/// its file names is said first among them.
pub fn tuning_line(source: ReviewToolSource, harness: Option<&str>, model: Option<&str>, effort: Option<&str>) -> String {
    let mut parts = vec![source_said(source).to_string()];
    parts.extend(harness.map(str::to_string));
    parts.push(model_line(model));
    parts.extend(effort.map(effort_said));
    parts.join(" \u{b7} ")
}

/// The tools the rule runs, where it runs any.
pub fn picks_of(rule: Option<&LifecycleRule>) -> Vec<RuleReviewTool> {
    rule.and_then(|rule| rule.does.iter().find_map(|one| rules::review_picks(&one.what).map(<[RuleReviewTool]>::to_vec))).unwrap_or_default()
}

/// What the rule may spend on one pull request, in cents, where it says.
pub fn cap_of(rule: Option<&LifecycleRule>) -> Option<u32> {
    rule.and_then(|rule| rule.does.iter().find(|one| rules::review_picks(&one.what).is_some())).and_then(|one| rules::review_cap(&one.what))
}

/// How a narrowing is said as a line, naming each list that is written. Empty says nothing.
pub fn narrowing_said(only: &RuleNarrowing, workflow_name: &dyn Fn(&str) -> String) -> Option<String> {
    let either = |words: Vec<String>| words.join(" or ");
    let mut parts = Vec::new();
    if !only.workflows.is_empty() {
        parts.push(format!("for {} Jobs", either(only.workflows.iter().map(|id| workflow_name(id)).collect())));
    }
    if !only.features.is_empty() {
        let noun = if only.features.len() == 1 { "feature" } else { "features" };
        parts.push(format!("when the PR touches the {} {noun}", either(only.features.clone())));
    }
    if !only.paths.is_empty() {
        parts.push(format!("when files match {}", either(only.paths.clone())));
    }
    (!parts.is_empty()).then(|| format!("Only {}", parts.join(" and ")))
}

/// A tool as the rule first takes it: at PR opened, advisory, on every file, and running.
fn fresh_pick(tool: &str) -> RuleReviewTool {
    RuleReviewTool { id: tool.to_string(), only: RuleNarrowing::default(), on: ReviewTrigger::when_unsaid(), blocking: false, off: false, ask: false }
}

/// Whether a tool switched off is set up as a fresh one is, so the rule need not keep it.
fn says_nothing(pick: &RuleReviewTool) -> bool {
    pick.off && pick.on == ReviewTrigger::when_unsaid() && !pick.blocking && !pick.ask && pick.only.is_empty()
}

/// The rule after `tool` is switched `on` or off, or `None` where nothing is left for it to run and it goes. A tool
/// switched off stays in the rule with its settings, unless it has none of its own. `current` is the project's rule
/// where it has one.
pub fn after_toggle(current: Option<&LifecycleRule>, tool: &str, on: bool, project: &str) -> Option<LifecycleRule> {
    let mut picks = picks_of(current);
    match (on, picks.iter_mut().find(|one| one.id == tool)) {
        (true, None) => picks.push(fresh_pick(tool)),
        (on, Some(held)) => held.off = !on,
        (false, None) => {}
    }
    with_picks(current, picks, project)
}

/// The rule running `picks`, each tool switched off that says nothing left out, or `None` where none is left and the
/// rule goes.
fn with_picks(current: Option<&LifecycleRule>, mut picks: Vec<RuleReviewTool>, project: &str) -> Option<LifecycleRule> {
    picks.retain(|one| !says_nothing(one));
    let mut rule = current.cloned().unwrap_or_else(|| rules::blank(RULE_ID, RULE_NAME, PieceScope::Within { id: project.to_string() }, RuleWhen::Job { event: "pull_request_opened".into() }, Vec::new()));
    let at = rule.does.iter().position(|one| rules::review_picks(&one.what).is_some());
    match (picks.is_empty(), at) {
        (true, Some(at)) => {
            rule.does.remove(at);
        }
        (false, Some(at)) => {
            if let RuleAct::RunReviewTools { tools, .. } = &mut rule.does[at].what {
                *tools = picks;
            }
        }
        (false, None) => rule.does.push(rules::doing(&rules::Vocab::default(), None, RuleAct::RunReviewTools { tools: picks, cap_cents: None })),
        (true, None) => {}
    }
    (!rule.does.is_empty()).then_some(rule)
}

/// The rule with each tool of the project's `review_on_new_pr` set on `others`, the trigger that took that value's
/// place: a tool the rule holds gains it, and one it does not is taken in running there alone. `current` where none is
/// named.
pub fn with_offered(current: Option<&LifecycleRule>, offered: &[String], project: &str) -> Option<LifecycleRule> {
    if offered.is_empty() {
        return current.cloned();
    }
    let mut picks = picks_of(current);
    for id in offered {
        match picks.iter_mut().find(|one| one.id == *id) {
            Some(held) if !held.on.contains(&ReviewTrigger::Others) => held.on = toggled(&held.on, ReviewTrigger::Others),
            Some(_) => {}
            None => picks.push(RuleReviewTool { on: vec![ReviewTrigger::Others], ..fresh_pick(id) }),
        }
    }
    with_picks(current, picks, project)
}

/// The rule with the pick of `tool` changed by `change`, or `None` where nothing is left and the rule goes. A tool the
/// rule does not hold yet is taken in switched off, so setting it up never starts it.
pub fn with_pick(current: Option<&LifecycleRule>, tool: &str, project: &str, change: impl FnOnce(&mut RuleReviewTool)) -> Option<LifecycleRule> {
    let mut picks = picks_of(current);
    let at = match picks.iter().position(|one| one.id == tool) {
        Some(at) => at,
        None => {
            picks.push(RuleReviewTool { off: true, ..fresh_pick(tool) });
            picks.len() - 1
        }
    };
    change(&mut picks[at]);
    with_picks(current, picks, project)
}

/// The rule with its cap per PR set, or `None` where it runs no tool to cap.
pub fn with_cap(current: Option<&LifecycleRule>, cap: Option<u32>) -> Option<LifecycleRule> {
    let mut rule = current?.clone();
    let held = rule.does.iter_mut().find_map(|one| match &mut one.what {
        RuleAct::RunReviewTools { cap_cents, .. } => Some(cap_cents),
        _ => None,
    })?;
    *held = cap;
    Some(rule)
}

/// The moments a tool runs at with `trigger` switched, in the order Edit lists them.
pub fn toggled(on: &[ReviewTrigger], trigger: ReviewTrigger) -> Vec<ReviewTrigger> {
    [ReviewTrigger::Opened, ReviewTrigger::Push, ReviewTrigger::Ready, ReviewTrigger::Others].into_iter().filter(|one| if *one == trigger { !on.contains(one) } else { on.contains(one) }).collect()
}

/// The globs typed, split by commas: none is all files.
pub fn globs_of(typed: &str) -> Vec<String> {
    typed.split(',').map(str::trim).filter(|one| !one.is_empty()).map(str::to_string).collect()
}

/// The cap typed in dollars, as cents: blank is no cap, and anything that is not an amount is `Err`.
pub fn cents_of(typed: &str) -> Result<Option<u32>, ()> {
    let typed = typed.trim().trim_start_matches('$').trim();
    if typed.is_empty() {
        return Ok(None);
    }
    let dollars: f64 = typed.parse().map_err(|_| ())?;
    if !dollars.is_finite() || !(0. ..=100_000.).contains(&dollars) {
        return Err(());
    }
    Ok(Some((dollars * 100.).round() as u32))
}

/// Cents as the cap field shows them: `4.00`.
pub fn dollars_of(cents: u32) -> String {
    format!("{}.{:02}", cents / 100, cents % 100)
}

impl ReviewRule {
    /// The rows, in the order drawn: each tool a repository of the project has, as `picks` set it.
    fn shown(&self, picks: &[RuleReviewTool], workflow_name: &dyn Fn(&str) -> String) -> Vec<Shown> {
        let Some(Ok(tools)) = &self.tools else { return Vec::new() };
        tools
            .iter()
            .map(|tool| {
                let pick = picks.iter().find(|one| one.id == tool.id);
                // The files are said in the row's line, so the line that opens the rule says only workflows and features.
                let elsewhere = pick.map(|pick| RuleNarrowing { paths: Vec::new(), ..pick.only.clone() });
                Shown {
                    id: tool.id.clone(),
                    name: tool.name.clone(),
                    kind: tool.kind,
                    source: tool.source,
                    model: tool.model.clone(),
                    effort: tool.effort.clone(),
                    harness: tool.harness.clone(),
                    on: pick.is_some_and(|pick| !pick.off),
                    narrowed: elsewhere.as_ref().and_then(|only| narrowing_said(only, workflow_name)),
                    triggers: pick.map_or_else(ReviewTrigger::when_unsaid, |pick| pick.on.clone()),
                    blocking: pick.is_some_and(|pick| pick.blocking),
                    ask: pick.is_some_and(|pick| pick.ask),
                    paths: pick.map(|pick| pick.only.paths.clone()).unwrap_or_default(),
                }
            })
            .collect()
    }

    fn rule_held(&self) -> Option<&LifecycleRule> {
        self.rule.as_ref().and_then(|read| read.as_ref().ok()).and_then(Option::as_ref)
    }

    fn tool(&self, id: &str) -> Option<&ipc::ReviewTool> {
        match &self.tools {
            Some(Ok(tools)) => tools.iter().find(|one| one.id == id),
            _ => None,
        }
    }

    /// The tools Fleet answered a save with, over what is held: each one replaced by id, and a new one added.
    fn take_tools(&mut self, answered: Vec<ipc::ReviewTool>) {
        let Some(Ok(tools)) = self.tools.as_mut() else { return };
        for one in answered {
            match tools.iter_mut().find(|held| held.id == one.id) {
                Some(held) => *held = one,
                None => tools.push(one),
            }
        }
    }
}

/// The glyph that says what a definition is: a tool that finds things, or an explanation.
fn kind_glyph(kind: ReviewToolKind) -> (&'static str, &'static str) {
    match kind {
        ReviewToolKind::Tool => ("scan-search", "Finds things in the change"),
        ReviewToolKind::Explanation => ("message-square-text", "Tells you one thing about the change"),
    }
}

/// A key the list answers: a stop he presses, with what the press does.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Stop {
    Switch(String),
    Link,
    Edit(String),
    Trigger(ReviewTrigger),
    /// Block the merge where true, Advisory where not.
    Findings(bool),
    /// Ask me where true, On its own where not.
    Starts(bool),
    New,
    FormSave,
    FormCancel,
}

/// The name the open form's Model field is read by: the tool it edits, or the new check's.
fn tune_name(open: &Option<Open>, tool_name: Option<&str>) -> String {
    match (open, tool_name) {
        (Some(Open::New), _) => "New check's model".to_string(),
        (_, Some(name)) => format!("Model of {name}"),
        _ => "Model".to_string(),
    }
}

impl SettingsOverlay {
    fn workflow_name_of(&self, cx: &gpui::App) -> impl Fn(&str) -> String {
        let names: Vec<(String, String)> = self.wire.workflows(cx).unwrap_or_default().into_iter().map(|one| (one.id.as_str().to_string(), one.name)).collect();
        move |id: &str| names.iter().find(|(one, _)| one == id).map_or_else(|| id.to_string(), |(_, name)| name.to_lowercase())
    }

    fn rule_rows(&self, cx: &gpui::App) -> Vec<Shown> {
        self.review_rule.shown(&picks_of(self.review_rule_now().as_ref()), &self.workflow_name_of(cx))
    }

    /// The block the project picked sets, as `GET /projects` last listed it.
    fn own_block(&self) -> Option<&ValuesSet> {
        let (id, _) = self.scope.project.as_ref()?;
        self.scope.projects.as_ref()?.projects.iter().find(|one| one.id == *id)?.values.as_ref()
    }

    /// The tools the project's `review_on_new_pr` still names, which the next save moves into the rule.
    fn offered_before(&self) -> &[String] {
        self.own_block().map_or(&[], |own| own.review_on_new_pr.as_slice())
    }

    /// The project's rule as it reads and as the next save keeps it: with the tools `review_on_new_pr` names on `others`.
    fn review_rule_now(&self) -> Option<LifecycleRule> {
        let held = self.review_rule.rule_held();
        match &self.scope.project {
            Some((project, _)) => with_offered(held, self.offered_before(), project),
            None => held.cloned(),
        }
    }

    /// Read the project picked's tools and rule, unless they are read for it already.
    pub(super) fn read_review_rule(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((id, _)) = self.scope.project.clone() else { return };
        if self.review_rule.project.as_ref() == Some(&id) && !matches!(self.review_rule.tools, Some(Err(_))) {
            return;
        }
        let Some(project) = self.scope.projects.as_ref().and_then(|all| all.projects.iter().find(|one| one.id == id)) else { return };
        let mut manifests: Vec<String> = Vec::new();
        for member in &project.members {
            let manifest = member.manifest_id.as_str().to_string();
            if !manifests.contains(&manifest) {
                manifests.push(manifest);
            }
        }
        self.review_rule.project = Some(id.clone());
        self.review_rule.manifest = manifests.first().cloned();
        self.review_rule.tools = None;
        self.review_rule.rule = None;
        self.review_rule.open = None;
        let reads: Vec<_> = manifests.iter().map(|manifest| self.wire.review_tools_resolved(manifest, cx)).collect();
        let rule_read = manifests.first().map(|manifest| self.wire.lifecycle_rules(manifest, cx));
        self.review_rule.read = Some(cx.spawn_in(window, async move |this, cx| {
            let mut tools: Vec<ipc::ReviewTool> = Vec::new();
            let mut refused: Option<String> = None;
            let mut read_any = reads.is_empty();
            for read in reads {
                match read.await {
                    Ok(found) => {
                        read_any = true;
                        for tool in found.tools {
                            if !tools.iter().any(|one| one.id == tool.id) {
                                tools.push(tool);
                            }
                        }
                    }
                    Err(why) => refused = refused.or(Some(why.said)),
                }
            }
            let rule = match rule_read {
                Some(read) => Some(read.await),
                None => None,
            };
            let _ = this.update_in(cx, |this, window, cx| {
                // An answer for a project no longer picked is let go.
                if this.review_rule.project.as_ref() != Some(&id) {
                    return;
                }
                this.review_rule.tools = Some(match refused {
                    Some(why) if !read_any => Err(why),
                    _ => Ok(tools),
                });
                this.review_rule.rule = Some(match rule {
                    Some(Ok(read)) => Ok(read.rules.into_iter().find(|one| one.rule.id == RULE_ID && one.kept.overridden_by.is_none() && one.rule.scope == (PieceScope::Within { id: id.clone() })).map(|one| one.rule)),
                    Some(Err(why)) => Err(why.said),
                    None => Ok(None),
                });
                this.make_review_rule_stops(cx);
                this.fill_review_cap(window, cx);
                cx.notify();
            });
        }));
    }

    /// The cap field shows what the rule holds.
    fn fill_review_cap(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let said = cap_of(self.review_rule.rule_held()).map(dollars_of).unwrap_or_default();
        self.review_rule.fields.cap.update(cx, |field, cx| field.set_value(said, window, cx));
    }

    /// A key for each switch past the first, each narrowing line and each Edit, made when its tool is first listed.
    pub(super) fn make_review_rule_stops(&mut self, cx: &mut Context<Self>) {
        let rows = self.rule_rows(cx);
        for one in rows {
            self.review_rule.stops.entry(one.id.clone()).or_insert_with(|| cx.focus_handle().tab_stop(true));
            self.review_rule.links.entry(one.id.clone()).or_insert_with(|| cx.focus_handle().tab_stop(true));
            self.review_rule.edits.entry(one.id.clone()).or_insert_with(|| cx.focus_handle().tab_stop(true));
        }
    }

    /// The key of the switch at `n` among those drawn: the first takes the grid cell's.
    fn rule_switch_stop(&self, n: usize, id: &str) -> Option<FocusHandle> {
        if n == 0 {
            self.scope.cells.get(&(Key::RunReviewTools, Column::Own)).cloned()
        } else {
            self.review_rule.stops.get(id).cloned()
        }
    }

    /// The open form's keys in the order Tab reaches them, each with what a press on it does. A field has none: it takes
    /// what is typed, and the Model field opens its panel on its own.
    fn review_form_keys(&self, cx: &gpui::App) -> Vec<(FocusHandle, Option<Stop>)> {
        let fields = &self.review_rule.fields;
        let keys = &self.review_rule.pick_keys;
        let mut out = Vec::new();
        if self.review_rule.open == Some(Open::New) {
            out.push((fields.name.read(cx).focus_handle(cx), None));
        }
        out.push((Focusable::focus_handle(fields.prompt.read(cx), cx), None));
        out.push((self.review_rule.tune_key.clone(), None));
        out.extend(TRIGGERS.into_iter().zip(keys.triggers.iter()).map(|(trigger, handle)| (handle.clone(), Some(Stop::Trigger(trigger)))));
        out.extend([true, false].into_iter().zip(keys.findings.iter()).map(|(blocking, handle)| (handle.clone(), Some(Stop::Findings(blocking)))));
        out.extend([false, true].into_iter().zip(keys.starts.iter()).map(|(ask, handle)| (handle.clone(), Some(Stop::Starts(ask)))));
        out.push((fields.files.read(cx).focus_handle(cx), None));
        out.push((self.review_rule.form_save.clone(), Some(Stop::FormSave)));
        out.push((self.review_rule.form_cancel.clone(), Some(Stop::FormCancel)));
        out
    }

    /// Every key in the order Tab reaches them: New check, its form and the cap, then each row's switch, its narrowing
    /// line, its Edit and any form open under it. A press stop carries what it does.
    fn review_rule_all_keys(&self, cx: &gpui::App) -> Vec<(FocusHandle, Option<Stop>)> {
        let mut out = Vec::new();
        if self.review_rule.tools.as_ref().is_some_and(Result::is_ok) {
            out.push((self.review_rule.new.clone(), Some(Stop::New)));
            if self.review_rule.open == Some(Open::New) {
                out.extend(self.review_form_keys(cx));
            }
            out.push((self.review_rule.fields.cap.read(cx).focus_handle(cx), None));
        }
        for (n, one) in self.rule_rows(cx).iter().enumerate() {
            out.extend(self.rule_switch_stop(n, &one.id).map(|handle| (handle, Some(Stop::Switch(one.id.clone())))));
            if one.narrowed.is_some() {
                out.extend(self.review_rule.links.get(&one.id).map(|handle| (handle.clone(), Some(Stop::Link))));
            }
            out.extend(self.review_rule.edits.get(&one.id).map(|handle| (handle.clone(), Some(Stop::Edit(one.id.clone())))));
            if matches!(&self.review_rule.open, Some(Open::Edit(id)) if *id == one.id) {
                out.extend(self.review_form_keys(cx));
            }
        }
        out
    }

    /// The stops a press acts on, in the order drawn, with what the press does. The fields are Tab's alone.
    fn review_rule_keys(&self, cx: &gpui::App) -> Vec<(FocusHandle, Stop)> {
        self.review_rule_all_keys(cx).into_iter().filter_map(|(handle, stop)| stop.map(|stop| (handle, stop))).collect()
    }

    /// Every stop in the order Tab reaches them.
    pub(super) fn review_rule_stops(&self, cx: &gpui::App) -> Vec<FocusHandle> {
        self.review_rule_all_keys(cx).into_iter().map(|(handle, _)| handle).collect()
    }

    /// Save the project's rule as `next`, or take it away where `next` is none. The rule shows as saved once Fleet keeps it.
    /// A project that still names tools in `review_on_new_pr` has them in `next` on `others`, so the same save clears it.
    fn save_review_rule(&mut self, next: Option<LifecycleRule>, window: &mut Window, cx: &mut Context<Self>) {
        let Some((project, _)) = self.scope.project.clone() else { return };
        let Some(Ok(current)) = self.review_rule.rule.clone() else { return };
        let cleared = self.own_block().filter(|own| !own.review_on_new_pr.is_empty()).map(|own| ValuesSet { review_on_new_pr: Vec::new(), ..own.clone() });
        self.review_rule.refused = None;
        self.review_rule.saving = true;
        let task = match &next {
            Some(rule) => {
                let save = self.wire.save_lifecycle_piece(ipc::SaveLifecyclePiece { piece: ipc::LifecyclePiece::Rule { rule: rule.clone() }, overwrite: current.is_some() }, cx);
                cx.spawn_in(window, async move |_, _| save.await.map(|_| ()))
            }
            None => {
                let scope = current.as_ref().map_or(PieceScope::Within { id: project.clone() }, |rule| rule.scope.clone());
                let gone = self.wire.delete_lifecycle_piece(ipc::DeleteLifecyclePiece { kind: ipc::LifecyclePieceKind::Rule, id: RULE_ID.into(), scope }, cx);
                cx.spawn_in(window, async move |_, _| gone.await.map(|_| ()))
            }
        };
        self.review_rule.save = Some(cx.spawn_in(window, async move |this, cx| {
            let done = task.await;
            let mut cleared_done = None;
            if let (Ok(()), Some(values)) = (&done, cleared) {
                if let Ok(sent) = this.update_in(cx, |this, _, cx| this.wire.set_values(&project, values, cx)) {
                    cleared_done = Some(sent.await);
                }
            }
            let _ = this.update_in(cx, |this, window, cx| {
                this.review_rule.saving = false;
                match done {
                    Ok(()) => this.review_rule.rule = Some(Ok(next)),
                    Err(why) => this.review_rule.refused = Some(why.said),
                }
                match cleared_done {
                    Some(Ok(_)) => this.read_scope(window, cx),
                    Some(Err(why)) => this.review_rule.refused = Some(why.said),
                    None => {}
                }
                this.fill_review_cap(window, cx);
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// Whether the rule can be saved now: it is read, nothing is being saved, and Fleet is live.
    fn review_rule_ready(&self) -> bool {
        !self.review_rule.saving && self.live && matches!(self.review_rule.rule, Some(Ok(_)))
    }

    /// Switch one tool and keep the project's rule at once.
    pub fn toggle_review_rule_tool(&mut self, tool: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some((project, _)) = self.scope.project.clone() else { return };
        if !self.review_rule_ready() {
            return;
        }
        let current = self.review_rule_now();
        let on = !picks_of(current.as_ref()).iter().any(|one| one.id == tool && !one.off);
        let next = after_toggle(current.as_ref(), tool, on, &project);
        self.save_review_rule(next, window, cx);
    }

    /// A box or segment of the open form pressed: the form holds it until Save.
    fn press_review_pick(&mut self, stop: &Stop, cx: &mut Context<Self>) {
        let pick = &mut self.review_rule.pick;
        match stop {
            Stop::Trigger(trigger) => pick.on = toggled(&pick.on, *trigger),
            Stop::Findings(blocking) => pick.blocking = *blocking,
            Stop::Starts(ask) => pick.ask = *ask,
            _ => return,
        }
        cx.notify();
    }

    /// The files the rule reads `tool` on, as the fields show them.
    fn paths_of(&self, tool: &str) -> String {
        picks_of(self.review_rule_now().as_ref()).into_iter().find(|one| one.id == tool).map(|one| one.only.paths.join(", ")).unwrap_or_default()
    }

    /// Every setting of a tool, opened under its row, on or off. A second press puts them away.
    fn open_review_edit(&mut self, tool: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.review_rule.open == Some(Open::Edit(tool.to_string())) {
            return self.close_review_form(window, cx);
        }
        let Some((prompt, tuning)) = self.review_rule.tool(tool).map(|one| (one.prompt.clone(), FormTuning { model: one.model.clone(), effort: one.effort.clone(), harness: one.harness.clone() })) else { return };
        let paths = self.paths_of(tool);
        self.review_rule.pick = picks_of(self.review_rule_now().as_ref()).into_iter().find(|one| one.id == tool).map_or_else(FormPick::default, |one| FormPick { on: one.on, blocking: one.blocking, ask: one.ask });
        self.review_rule.open = Some(Open::Edit(tool.to_string()));
        self.review_rule.form_refused = None;
        self.review_rule.tuning = tuning;
        self.review_rule.tune = None;
        let name = self.review_rule.tool(tool).map(|one| one.name.clone()).unwrap_or_default();
        self.review_rule.fields.name.update(cx, |field, cx| field.set_value(name, window, cx));
        self.review_rule.fields.files.update(cx, |field, cx| field.set_value(paths, window, cx));
        self.review_rule.fields.prompt.update(cx, |field, cx| {
            field.set_value(prompt, window, cx);
            field.focus(window, cx);
        });
        cx.notify();
    }

    /// New check: the form under the header, empty. A second press puts it away.
    fn open_review_new(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.review_rule.open == Some(Open::New) {
            return self.close_review_form(window, cx);
        }
        self.review_rule.open = Some(Open::New);
        self.review_rule.form_refused = None;
        self.review_rule.tuning = FormTuning::default();
        self.review_rule.pick = FormPick::default();
        self.review_rule.tune = None;
        self.review_rule.fields.files.update(cx, |field, cx| field.set_value("", window, cx));
        self.review_rule.fields.prompt.update(cx, |field, cx| field.set_value("", window, cx));
        self.review_rule.fields.name.update(cx, |field, cx| {
            field.set_value("", window, cx);
            field.focus(window, cx);
        });
        cx.notify();
    }

    /// The open form goes, nothing is saved, and the keys go back to what opened it.
    fn close_review_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let back = match self.review_rule.open.take() {
            Some(Open::Edit(tool)) => self.review_rule.edits.get(&tool).cloned(),
            Some(Open::New) => Some(self.review_rule.new.clone()),
            None => None,
        };
        self.review_rule.form_refused = None;
        self.review_rule.tune = None;
        if let Some(back) = back {
            window.focus(&back, cx);
        }
        cx.notify();
    }

    /// Esc puts away the form that is open. False where none is.
    pub(super) fn review_rule_escape(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.review_rule.open.is_none() {
            return false;
        }
        self.close_review_form(window, cx);
        true
    }

    /// Save on the open form: an edited tool written where it is kept, or a new check written in Kit.
    fn save_review_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(manifest) = self.review_rule.manifest.clone() else { return };
        if self.review_rule.saving || !self.live {
            return;
        }
        let prompt = self.review_rule.fields.prompt.read(cx).value().to_string();
        let FormTuning { model, effort, harness } = self.review_rule.tuning.clone();
        let paths = globs_of(&self.review_rule.fields.files.read(cx).value());
        let pick = self.review_rule.pick.clone();
        let (save, edited) = match self.review_rule.open.clone() {
            Some(Open::Edit(tool)) => {
                let Some(one) = self.review_rule.tool(&tool) else { return };
                // Armada's own file is never written: an edit of it is Kit's copy, which takes its place.
                let scope = if one.source == ReviewToolSource::Repository { ipc::ReviewToolScope::Repository } else { ipc::ReviewToolScope::Kit };
                (ipc::SaveReviewTool { scope, kind: one.kind, name: one.name.clone(), prompt, model, effort, harness, overwrite: one.source != ReviewToolSource::Armada }, Some(tool))
            }
            Some(Open::New) => {
                let name = self.review_rule.fields.name.read(cx).value().trim().to_string();
                (ipc::SaveReviewTool { scope: ipc::ReviewToolScope::Kit, kind: ReviewToolKind::Tool, name, prompt, model, effort, harness, overwrite: false }, None)
            }
            _ => return,
        };
        let name = save.name.trim().to_string();
        if save.name.trim().is_empty() || save.prompt.trim().is_empty() {
            self.review_rule.form_refused = Some("A check needs a name and a prompt".into());
            cx.notify();
            return;
        }
        self.review_rule.saving = true;
        self.review_rule.form_refused = None;
        let written = self.wire.save_review_tool(&manifest, save, cx);
        self.review_rule.save = Some(cx.spawn_in(window, async move |this, cx| {
            let done = written.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.review_rule.saving = false;
                match done {
                    Ok(read) => {
                        // The moments, findings, start and files are the rule's: the tool saved, its pick takes them.
                        let id = edited.or_else(|| read.tools.iter().find(|one| one.name == name).map(|one| one.id.clone()));
                        this.review_rule.take_tools(read.tools);
                        this.make_review_rule_stops(cx);
                        this.close_review_form(window, cx);
                        if let Some(id) = id {
                            this.save_review_pick(&id, pick, paths, window, cx);
                        }
                    }
                    Err(why) => this.review_rule.form_refused = Some(why.said),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// The rule runs `tool` as the form set it, on `paths`, all files where none is, saved where that changed it. A tool
    /// the rule does not hold yet is taken in switched off.
    fn save_review_pick(&mut self, tool: &str, set: FormPick, paths: Vec<String>, window: &mut Window, cx: &mut Context<Self>) {
        let Some((project, _)) = self.scope.project.clone() else { return };
        if !self.review_rule_ready() {
            return;
        }
        let current = self.review_rule_now();
        let next = with_pick(current.as_ref(), tool, &project, |pick| {
            pick.on = set.on;
            pick.blocking = set.blocking;
            pick.ask = set.ask;
            pick.only.paths = paths;
        });
        if next != current {
            self.save_review_rule(next, window, cx);
        }
    }

    /// Whether the harness, model and effort panel is open: it takes its own keys.
    pub(super) fn review_rule_tune_open(&self) -> bool {
        self.review_rule.tune.is_some()
    }

    /// The harness, model and effort panel, opened under the open form's Model field. A second press puts it away.
    fn open_review_tune(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.review_rule.tune.take().is_some() {
            cx.notify();
            return;
        }
        let tool_name = match &self.review_rule.open {
            Some(Open::Edit(id)) => self.review_rule.tool(id).map(|one| one.name.clone()),
            _ => None,
        };
        let name = tune_name(&self.review_rule.open, tool_name.as_deref());
        let Some(field) = super::view::bounds_of(window, cx, Role::Button, &name) else { return };
        let held = self.models.held.as_ref().and_then(|held| held.as_ref().ok());
        // Under the field where the panel fits above the window's foot, over it where not: a row for each model and
        // the review model, and about four more for the harness, the effort and the panel's edges.
        let rows = held.map_or(3, |held| held.offered.iter().filter(|one| one.on).count() + 1);
        let tall = crate::look::ActiveLook::look(&**cx).length(token::H_CONTROL_LG) * (rows as f32 + 4.);
        let below = field.bottom() + tall < window.viewport_size().height;
        let at = if below { field.bottom_left() } else { field.origin };
        let offered = held.map(|held| held.offered.clone());
        let harnesses = held.map(|held| held.harnesses.clone()).unwrap_or_default();
        let default = self.slot_word(super::models::Slot::Reviews);
        let FormTuning { model, effort, harness } = self.review_rule.tuning.clone();
        let picker = cx.new(|cx| TunePicker::new(offered, default, model, effort, at, cx).for_review(harnesses, harness, below));
        let tuned = cx.subscribe_in(&picker, window, |this, _, tuned: &Tuned, _, cx| {
            this.review_rule.tuning = FormTuning { model: tuned.model.clone(), effort: tuned.effort.clone(), harness: tuned.harness.clone() };
            cx.notify();
        });
        let dismissed = cx.subscribe_in(&picker, window, |this, _, _: &gpui::DismissEvent, window, cx| {
            this.review_rule.tune = None;
            window.focus(&this.review_rule.tune_key, cx);
            cx.notify();
        });
        let keys = Focusable::focus_handle(picker.read(cx), cx);
        window.defer(cx, move |window, cx| window.focus(&keys, cx));
        self.review_rule.tune = Some((picker, vec![tuned, dismissed]));
        cx.notify();
    }

    /// The cap typed, kept on the rule where it changed. What is not an amount stays in the field and says so.
    fn save_review_cap(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.review_rule_ready() {
            return;
        }
        let current = self.review_rule_now();
        match cents_of(&self.review_rule.fields.cap.read(cx).value()) {
            Ok(cap) if cap == cap_of(current.as_ref()) => {}
            Ok(cap) => {
                if let Some(next) = with_cap(current.as_ref(), cap) {
                    self.save_review_rule(Some(next), window, cx);
                }
            }
            Err(()) => {
                self.review_rule.refused = Some("The cap is an amount in dollars, such as 4.00".into());
                cx.notify();
            }
        }
    }

    /// A press on the line that narrows a tool: the project's rule, in the workflow editor.
    pub fn open_review_rule(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_rule_in_editor(RULE_ID, window, cx);
    }

    /// Space and Enter press the stop that has the keys; ↑ and ↓ move among the stops, and past either end to the row
    /// beside. False where none of them has the keys.
    pub(super) fn review_rule_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.review_rule.tune_key.is_focused(window) && matches!(key, "enter" | "space") {
            self.open_review_tune(window, cx);
            return true;
        }
        let stops = self.review_rule_keys(cx);
        let Some(at) = stops.iter().position(|(handle, _)| handle.is_focused(window)) else { return false };
        match key {
            "enter" | "space" => match stops[at].1.clone() {
                Stop::Switch(id) => self.toggle_review_rule_tool(&id, window, cx),
                Stop::Link => self.open_review_rule(window, cx),
                Stop::Edit(id) => self.open_review_edit(&id, window, cx),
                stop @ (Stop::Trigger(_) | Stop::Findings(_) | Stop::Starts(_)) => self.press_review_pick(&stop, cx),
                Stop::New => self.open_review_new(window, cx),
                Stop::FormSave => self.save_review_form(window, cx),
                Stop::FormCancel => self.close_review_form(window, cx),
            },
            "up" | "down" => {
                let to = if key == "up" { at.checked_sub(1) } else { Some(at + 1).filter(|to| *to < stops.len()) };
                let handle = match to {
                    Some(to) => Some(stops[to].0.clone()),
                    None => super::project::moved(&self.grid_of(cx), (Key::RunReviewTools, Column::Own), key).and_then(|cell| self.scope.cells.get(&cell).cloned()),
                };
                if let Some(handle) = handle {
                    window.focus(&handle, cx);
                    crate::ui_sounds::moved();
                    cx.notify();
                }
            }
            _ => return false,
        }
        true
    }

    /// The place the project is kept, as a phrase: `on this Mac`.
    fn project_place_said(&self) -> Option<String> {
        let (id, _) = self.scope.project.as_ref()?;
        let project = self.scope.projects.as_ref()?.projects.iter().find(|one| one.id == *id)?;
        Some(crate::titlebar::place_of(&project.place).phrase())
    }
}

/// The row at the page's grid: the header with New check, the cap per PR and where the rule is kept under the title,
/// then a row for each tool. Bones stand in while the tools are read, and Fleet's own sentence where they could not be.
pub fn block(this: &SettingsOverlay, look: &Look, window: &Window, cx: &Context<SettingsOverlay>) -> AnyElement {
    let title = Key::RunReviewTools.title();
    let column = look.length(token::SPACE_12) * 2.5;
    let heading = |said: &'static str, strong: bool| {
        div()
            .text_size(look.length(token::TEXT_SM))
            .line_height(look.length(token::LEADING_SM))
            .font_weight(FontWeight(look.number(if strong { token::WEIGHT_HEADING } else { token::WEIGHT_MEDIUM })))
            .text_color(look.color(if strong { token::FG_DEFAULT } else { token::FG_MUTED }))
            .child(said)
    };
    let tall = look.length(token::H_CONTROL_LG);
    let read = matches!((&this.review_rule.tools, &this.review_rule.rule), (Some(Ok(_)), Some(Ok(_))));
    let reading = this.review_rule.tools.is_none() || this.review_rule.rule.is_none();
    let off = !this.live || this.review_rule.saving;
    let new = read.then(|| {
        let new = ghost_with(look, "review-new-check", Some("plus"), "New check", off)
            .track_focus(&this.review_rule.new)
            .when(this.review_rule.open == Some(Open::New), |press| press.bg(look.color(token::ACCENT_FAINT)))
            .tooltip(tip("Writes a check of your own, kept in Kit"))
            .when(!off, |press| press.on_click(cx.listener(|this, _, window, cx| this.open_review_new(window, cx))));
        labelled(ringed(look, new, &this.review_rule.new, window), Role::Button, "New check")
    });
    let header = div()
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_3))
        .child(div().flex_1().min_w_0().child(heading(title, true)))
        .children(new)
        .child(div().flex_none().w(column).flex().justify_end().child(heading("On", false)));
    let cap = if read { Some(cap_line(this, column, look)) } else { reading.then(|| bone(look, look.length(token::SPACE_12) * 3., look.length(token::H_CONTROL_SM)).into_any_element()) };
    let kept = this.project_place_said().filter(|_| !reading).map(|place| small(look, format!("Kept with the project, {place}"), look.color(token::FG_SUBTLE)));
    let new_form = (read && this.review_rule.open == Some(Open::New)).then(|| form(this, None, look, window, cx));
    let body: Vec<AnyElement> = match (&this.review_rule.tools, &this.review_rule.rule) {
        (Some(Err(why)), _) => vec![refusal(look, format!("The review tools could not be read. {why}")).into_any_element()],
        (_, Some(Err(why))) => vec![refusal(look, format!("The rule could not be read. {why}")).into_any_element()],
        (Some(Ok(tools)), Some(Ok(_))) if tools.is_empty() => vec![small(look, "This project's repositories define no review tools", look.color(token::FG_SUBTLE)).into_any_element()],
        (Some(Ok(_)), Some(Ok(_))) => this.rule_rows(cx).into_iter().enumerate().map(|(n, one)| row(this, n, one, column, look, window, cx)).collect(),
        _ => (0..3).map(|n| div().id(SharedString::from(format!("review-rule-reading-{n}"))).flex().items_center().justify_between().h(tall).child(bone(look, look.length(token::SPACE_12) * 3., look.length(token::TEXT_SM))).child(bone(look, look.length(token::SPACE_12), look.length(token::H_BADGE))).into_any_element()).collect(),
    };
    let refused = this.review_rule.refused.clone().map(|said| labelled(refusal(look, said.clone()).id("review-rule-refused"), Role::Alert, said));
    let list = div().id("review-rule-list").flex().flex_col().children(body);
    labelled(
        div()
            .id("review-rule")
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_3))
            .px(look.length(token::SPACE_6))
            .py(look.length(token::SPACE_4))
            .child(div().flex().flex_col().gap(look.length(token::SPACE_2)).child(header).children(cap).children(kept))
            .children(new_form)
            .children(refused)
            .child(labelled(list, Role::List, title))
            .children(this.review_rule.tune.as_ref().map(|(picker, _)| picker.clone())),
        Role::Group,
        title,
    )
    .into_any_element()
}

/// The cap per PR, under the title: what the checks may spend on one pull request, in dollars.
fn cap_line(this: &SettingsOverlay, column: gpui::Pixels, look: &Look) -> AnyElement {
    let off = !this.live || this.review_rule.saving;
    let runs_any = !picks_of(this.review_rule_now().as_ref()).is_empty();
    div()
        .id("review-cap")
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_2))
        .child(small(look, "Cap per PR", look.color(token::FG_MUTED)))
        .child(small(look, "$", look.color(token::FG_MUTED)))
        .child(labelled(div().id("review-cap-field").w(column).child(line_field(look, &this.review_rule.fields.cap, !runs_any || off)), Role::TextInput, "Cap per PR"))
        .tooltip(tip(if runs_any { "What the checks may spend on one PR. Past it, runs wait for you on the card. Empty is no cap" } else { "Switch a check on first" }))
        .into_any_element()
}

/// A row's line of words: the moments, the findings in the failed hue where they block, how it starts, and the files
/// in mono. A tool switched off says the same, quieter.
fn line(look: &Look, one: &Shown) -> AnyElement {
    let [runs, findings, starts, files] = line_parts(&one.triggers, one.blocking, one.ask, &one.paths);
    let said = line_said(&one.triggers, one.blocking, one.ask, &one.paths);
    let quiet = look.color(if one.on { token::FG_MUTED } else { token::FG_SUBTLE });
    let findings_ink = if one.on && one.blocking { look.color(token::STATUS_COMPLETED_FAILED) } else { quiet };
    let dot = || div().flex_none().child("\u{b7}");
    let words = |said: String| div().flex_none().child(SharedString::from(said));
    let element = div()
        .id(SharedString::from(format!("review-rule-line-{}", one.id)))
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(look.length(token::SPACE_1))
        .text_size(look.length(token::TEXT_XS))
        .line_height(look.length(token::LEADING_XS))
        .text_color(quiet)
        .child(words(runs))
        .child(dot())
        .child(words(findings).text_color(findings_ink).when(one.on && one.blocking, |words| words.font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))))
        .child(dot())
        .child(words(starts))
        .child(dot())
        .child(div().min_w_0().truncate().when(!one.paths.is_empty(), |files| files.font_family(mono(look))).child(SharedString::from(files)));
    labelled(element, Role::Label, said).into_any_element()
}

/// A field as the forms draw it: its words over it.
fn field(look: &Look, said: &'static str, name: String, input: AnyElement) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(look.length(token::SPACE_1))
        .child(small(look, said, look.color(token::FG_MUTED)))
        .child(labelled(div().id(SharedString::from(format!("review-field-{name}"))).child(input), Role::TextInput, name))
        .into_any_element()
}

/// A one-line field, framed.
fn line_field(look: &Look, state: &Entity<InputState>, disabled: bool) -> AnyElement {
    div().key_context(crate::keymap::TEXT_BOX).text_size(look.length(token::TEXT_SM)).child(Input::new(state).disabled(disabled)).into_any_element()
}

/// Save and Cancel under a form, with Fleet's sentence where it refused.
fn form_acts(this: &SettingsOverlay, look: &Look, window: &Window, cx: &Context<SettingsOverlay>) -> AnyElement {
    let off = !this.live || this.review_rule.saving;
    let said = if this.review_rule.saving { "Saving\u{2026}" } else { "Save" };
    let save = div()
        .id("review-form-save")
        .flex_none()
        .flex()
        .items_center()
        .h(look.length(token::H_CONTROL_SM))
        .px(look.length(token::SPACE_3))
        .rounded(look.length(token::RADIUS_MD))
        .border(look.length(token::BORDER_WIDTH))
        .border_color(look.color(token::ACCENT))
        .bg(look.color(token::ACCENT))
        .text_size(look.length(token::TEXT_XS))
        .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
        .text_color(look.color(token::TEXT_ON_ACCENT))
        .track_focus(&this.review_rule.form_save)
        .when(off, |press| press.opacity(0.5))
        .when(!off, |press| press.cursor_pointer().hover(|style| style.bg(look.color(token::ACCENT_HOVER))).on_click(cx.listener(|this, _, window, cx| this.save_review_form(window, cx))))
        .child(said);
    let cancel = ghost_with(look, "review-form-cancel", None, "Cancel", false).track_focus(&this.review_rule.form_cancel).tooltip(tip("Esc")).on_click(cx.listener(|this, _, window, cx| this.close_review_form(window, cx)));
    let refused = this.review_rule.form_refused.clone().map(|said| labelled(refusal(look, said.clone()).id("review-form-refused"), Role::Alert, said));
    div()
        .flex()
        .flex_col()
        .gap(look.length(token::SPACE_2))
        .child(
            div()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .child(labelled(ringed(look, save, &this.review_rule.form_save, window), Role::Button, "Save"))
                .child(labelled(ringed(look, cancel, &this.review_rule.form_cancel, window), Role::Button, "Cancel")),
        )
        .children(refused)
        .into_any_element()
}

/// The well a form stands in, under what opened it.
fn well(look: &Look, id: &str, children: Vec<AnyElement>) -> AnyElement {
    div()
        .id(SharedString::from(id.to_string()))
        .flex()
        .flex_col()
        .gap(look.length(token::SPACE_3))
        .p(look.length(token::SPACE_3))
        .rounded(look.length(token::RADIUS_MD))
        .border(look.length(token::BORDER_WIDTH))
        .border_color(look.color(token::BORDER_SUBTLE))
        .bg(look.color(token::BG_SUNKEN))
        .children(children)
        .into_any_element()
}

/// The Model field: the harness, model and effort the check runs on, as a select that opens the composer's panel.
fn tune_field(this: &SettingsOverlay, name: String, look: &Look, window: &Window, cx: &Context<SettingsOverlay>) -> AnyElement {
    let FormTuning { model, effort, .. } = &this.review_rule.tuning;
    let held = this.models.held.as_ref().and_then(|held| held.as_ref().ok());
    let offered = held.map(|held| held.offered.as_slice());
    let shown = match model {
        Some(model) => offered.and_then(|offered| offered.iter().find(|one| one.name == *model)).map_or_else(|| model_line(Some(model)), display_of),
        None => "Review model".to_string(),
    };
    let said = match effort {
        Some(effort) => format!("{shown} \u{b7} {}", effort_said(effort)),
        None => shown,
    };
    let default = this.slot_word(super::models::Slot::Reviews);
    let (steps, lit) = effort_place(offered, &default, model.as_deref(), effort.as_deref());
    let key = &this.review_rule.tune_key;
    let open = this.review_rule.tune.is_some();
    let select = div()
        .id(SharedString::from(format!("review-tune-{name}")))
        .track_focus(key)
        .flex()
        .items_center()
        .justify_between()
        .gap(look.length(token::SPACE_2))
        .h(look.length(token::H_CONTROL_LG))
        .px(look.length(token::SPACE_3))
        .rounded(look.length(token::RADIUS_MD))
        .border(look.length(token::BORDER_WIDTH))
        .border_color(look.color(if open { token::ACCENT } else { token::BORDER_DEFAULT }))
        .bg(look.color(token::BG_BASE))
        .text_size(look.length(token::TEXT_SM))
        .text_color(look.color(token::FG_DEFAULT))
        .cursor_pointer()
        .hover(|style| style.bg(look.color(token::BG_HOVER)))
        .tooltip(tip("The harness, model and effort it runs on"))
        .on_click(cx.listener(|this, _, window, cx| {
            window.focus(&this.review_rule.tune_key, cx);
            this.open_review_tune(window, cx);
        }))
        .child(div().flex().items_center().gap(look.length(token::SPACE_2)).child(SharedString::from(said)).children((steps > 0).then(|| effort_meter(look, steps, lit))))
        .child(gpui::svg().flex_none().path(icon_path("chevron-down")).size(look.length(token::SPACE_3)).text_color(look.color(token::FG_MUTED)));
    div()
        .flex()
        .flex_col()
        .gap(look.length(token::SPACE_1))
        .child(small(look, "Model", look.color(token::FG_MUTED)))
        .child(labelled(ringed(look, select, key, window), Role::Button, name))
        .into_any_element()
}

/// The Files field of a form: the globs the rule reads the check on, split by commas. Empty is all files.
fn files_field(this: &SettingsOverlay, name: String, look: &Look) -> AnyElement {
    field(look, "Files, split by commas. Runs only when the PR changes one, on every trigger", name, line_field(look, &this.review_rule.fields.files, false))
}

/// The prompt, framed in mono as Judges frames it.
fn prompt_field(this: &SettingsOverlay, look: &Look, name: String) -> AnyElement {
    let boxed = div()
        .key_context(crate::keymap::TEXT_BOX)
        .w_full()
        .px(look.length(token::SPACE_3))
        .py(look.length(token::SPACE_2))
        .rounded(look.length(token::RADIUS_MD))
        .border(look.length(token::BORDER_WIDTH))
        .border_color(look.color(token::BORDER_DEFAULT))
        .bg(look.color(token::BG_BASE))
        .font_family(mono(look))
        .text_size(look.length(token::TEXT_SM))
        .text_color(look.color(token::FG_DEFAULT))
        .child(Textarea::new(&this.review_rule.fields.prompt).appearance(false));
    field(look, "Prompt", name, boxed.into_any_element())
}

/// A box or segment of the form: focused and pressed, it sets what the form holds until Save.
fn picked(this: &SettingsOverlay, look: &Look, element: gpui::Stateful<gpui::Div>, handle: &FocusHandle, stop: Stop, window: &Window, cx: &Context<SettingsOverlay>) -> gpui::Stateful<gpui::Div> {
    let pressed = handle.clone();
    let element = element.track_focus(handle).when(this.live, |element| {
        element.cursor_pointer().on_click(cx.listener(move |this, _, window, cx| {
            window.focus(&pressed, cx);
            this.press_review_pick(&stop, cx);
        }))
    });
    ringed(look, element, handle, window)
}

/// Runs on: a box for each moment, ticked where the check runs at it.
fn runs_on_field(this: &SettingsOverlay, look: &Look, window: &Window, cx: &Context<SettingsOverlay>) -> AnyElement {
    let hover = |trigger: ReviewTrigger| match trigger {
        ReviewTrigger::Opened => "Runs when the Job opens the PR",
        ReviewTrigger::Push => "Runs on a push that changes its files",
        ReviewTrigger::Ready => "Runs when the Job says the PR is ready",
        ReviewTrigger::Others => "Offered to run on a PR no Job opened. It never runs by itself",
    };
    let boxes = TRIGGERS.into_iter().zip(this.review_rule.pick_keys.triggers.iter()).map(|(trigger, handle)| {
        let ticked = this.review_rule.pick.on.contains(&trigger);
        let element = div()
            .id(SharedString::from(format!("review-form-trigger-{trigger:?}")))
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .px(look.length(token::SPACE_1))
            .rounded(look.length(token::RADIUS_SM))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(gpui::transparent_black())
            .text_size(look.length(token::TEXT_SM))
            .line_height(look.length(token::LEADING_SM))
            .text_color(look.color(token::FG_DEFAULT))
            .aria_toggled(if ticked { Toggled::True } else { Toggled::False })
            .tooltip(tip(hover(trigger)))
            .child(crate::lanes_editor::ask::tick(look, ticked, !this.live))
            .child(trigger_said(trigger));
        labelled(picked(this, look, element, handle, Stop::Trigger(trigger), window, cx), Role::CheckBox, trigger_said(trigger)).into_any_element()
    });
    let boxes = div().id("review-form-runs-on").flex().flex_wrap().items_center().gap_x(look.length(token::SPACE_4)).gap_y(look.length(token::SPACE_2)).children(boxes);
    div().flex().flex_col().gap(look.length(token::SPACE_1)).child(small(look, "Runs on", look.color(token::FG_MUTED))).child(labelled(boxes, Role::Group, "Runs on")).into_any_element()
}

/// Two words in a track, the one the form holds set: Findings and Starts.
#[allow(clippy::too_many_arguments)]
fn two_way(this: &SettingsOverlay, said: &'static str, words: [(&'static str, &'static str, Stop, bool); 2], handles: &[FocusHandle; 2], look: &Look, window: &Window, cx: &Context<SettingsOverlay>) -> AnyElement {
    let mut track = segment_track(look, SharedString::from(format!("review-form-{}", said.to_lowercase())));
    for ((word, hover, stop, set), handle) in words.into_iter().zip(handles.iter()) {
        let one = segment(look, SharedString::from(format!("review-form-{}-{word}", said.to_lowercase())), word.into(), if set { Pick::Set } else { Pick::No }, !this.live)
            .aria_toggled(if set { Toggled::True } else { Toggled::False })
            .tooltip(tip(hover));
        track = track.child(labelled(picked(this, look, one, handle, stop, window, cx), Role::RadioButton, word));
    }
    div().flex().flex_col().items_start().gap(look.length(token::SPACE_1)).child(small(look, said, look.color(token::FG_MUTED))).child(labelled(track, Role::RadioGroup, said)).into_any_element()
}

/// Findings: whether an open finding holds the merge.
fn findings_field(this: &SettingsOverlay, look: &Look, window: &Window, cx: &Context<SettingsOverlay>) -> AnyElement {
    let blocking = this.review_rule.pick.blocking;
    two_way(
        this,
        "Findings",
        [("Block the merge", "An open finding holds the merge", Stop::Findings(true), blocking), ("Advisory", "Its findings never hold the merge", Stop::Findings(false), !blocking)],
        &this.review_rule.pick_keys.findings,
        look,
        window,
        cx,
    )
}

/// Starts: on its triggers by itself, or after his OK on the PR.
fn starts_field(this: &SettingsOverlay, look: &Look, window: &Window, cx: &Context<SettingsOverlay>) -> AnyElement {
    let ask = this.review_rule.pick.ask;
    two_way(
        this,
        "Starts",
        [("On its own", "Runs on its triggers", Stop::Starts(false), !ask), ("Ask me", "Waits for your OK on the PR, one question per PR", Stop::Starts(true), ask)],
        &this.review_rule.pick_keys.starts,
        look,
        window,
        cx,
    )
}

/// The form Edit and New check open: every setting of a check, labelled, then Save and Cancel. `tool` is the one
/// edited, none for New check.
fn form(this: &SettingsOverlay, tool: Option<&Shown>, look: &Look, window: &Window, cx: &Context<SettingsOverlay>) -> AnyElement {
    let (id, name_said, prompt_said, model_said, files_said, kept) = match tool {
        Some(one) => (
            format!("review-edit-{}", one.id),
            format!("Name of {}", one.name),
            format!("Prompt of {}", one.name),
            format!("Model of {}", one.name),
            format!("Files {} reads", one.name),
            if one.source == ReviewToolSource::Armada { "Saved as your own copy, which takes the place of Armada's" } else { "Saved in its own file" },
        ),
        None => ("review-new-form".to_string(), "New check's name".to_string(), "New check's prompt".to_string(), "New check's model".to_string(), "New check's files".to_string(), "Kept in Kit on this Mac"),
    };
    well(
        look,
        &id,
        vec![
            field(look, "Name", name_said, line_field(look, &this.review_rule.fields.name, tool.is_some())),
            prompt_field(this, look, prompt_said),
            tune_field(this, model_said, look, window, cx),
            runs_on_field(this, look, window, cx),
            div().flex().flex_wrap().gap_x(look.length(token::SPACE_6)).gap_y(look.length(token::SPACE_3)).child(findings_field(this, look, window, cx)).child(starts_field(this, look, window, cx)).into_any_element(),
            files_field(this, files_said, look),
            small(look, kept, look.color(token::FG_SUBTLE)).into_any_element(),
            form_acts(this, look, window, cx),
        ],
    )
}

/// One tool: its kind, its name over where it came from and its model, any line that narrows it, and its line of words;
/// Edit and its switch in the fixed columns. The form Edit opened under it.
fn row(this: &SettingsOverlay, n: usize, one: Shown, column: gpui::Pixels, look: &Look, window: &Window, cx: &Context<SettingsOverlay>) -> AnyElement {
    let (glyph, kind_said) = kind_glyph(one.kind);
    let off = !this.live || this.review_rule.saving;
    let id = one.id.clone();
    let meta = small(look, tuning_line(one.source, one.harness.as_deref(), one.model.as_deref(), one.effort.as_deref()), look.color(token::FG_SUBTLE));
    let narrowed: Option<AnyElement> = match (&one.narrowed, this.review_rule.links.get(&one.id)) {
        (Some(said), Some(link)) => {
            let line = div()
                .id(SharedString::from(format!("review-rule-only-{}", one.id)))
                .track_focus(link)
                .rounded(look.length(token::RADIUS_SM))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(gpui::transparent_black())
                .text_size(look.length(token::TEXT_XS))
                .line_height(look.length(token::LEADING_XS))
                .text_color(look.color(token::ACCENT))
                .cursor_pointer()
                .hover(|line| line.bg(look.color(token::ACCENT_FAINT)))
                .tooltip(tip("Opens the rule in the workflow editor"))
                .on_click(cx.listener(|this, _, window, cx| this.open_review_rule(window, cx)))
                .child(SharedString::from(said.clone()));
            Some(labelled(ringed(look, line, link, window), Role::Link, said.clone()).into_any_element())
        }
        _ => None,
    };
    let switch: AnyElement = match this.rule_switch_stop(n, &one.id) {
        Some(handle) => {
            let pressed = handle.clone();
            let id = id.clone();
            let control = div()
                .id(SharedString::from(format!("review-rule-tool-{}", one.id)))
                .track_focus(&handle)
                .rounded(look.length(token::RADIUS_MD))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(gpui::transparent_black())
                .aria_toggled(if one.on { Toggled::True } else { Toggled::False })
                .child(switch_track(look, one.on, off))
                .when(!off, |control| {
                    control.cursor_pointer().on_click(cx.listener(move |this, _, window, cx| {
                        window.focus(&pressed, cx);
                        this.toggle_review_rule_tool(&id, window, cx);
                    }))
                });
            labelled(ringed(look, control, &handle, window), Role::Switch, format!("{}, on", one.name)).into_any_element()
        }
        None => div().into_any_element(),
    };
    let edit_open = matches!(&this.review_rule.open, Some(Open::Edit(open)) if *open == one.id);
    // Opening Edit saves nothing, so it takes a press while a save is out.
    let edit: AnyElement = match this.review_rule.edits.get(&one.id) {
        Some(handle) => {
            let pressed = handle.clone();
            let press = ghost_with(look, SharedString::from(format!("review-rule-edit-{}", one.id)), None, "Edit", !this.live)
                .track_focus(handle)
                .when(edit_open, |press| press.bg(look.color(token::ACCENT_FAINT)))
                .tooltip(tip("Its name, prompt, model, triggers, findings and files"))
                .when(this.live, |press| {
                    press.on_click(cx.listener(move |this, _, window, cx| {
                        window.focus(&pressed, cx);
                        this.open_review_edit(&id, window, cx);
                    }))
                });
            labelled(ringed(look, press, handle, window), Role::Button, format!("Edit {}", one.name)).into_any_element()
        }
        None => div().into_any_element(),
    };
    // The form stands under the name, past the glyph.
    let indent = look.length(token::SPACE_4) + look.length(token::SPACE_3);
    let form = edit_open.then(|| form(this, Some(&one), look, window, cx));
    let top = div()
        .flex()
        .items_start()
        .gap(look.length(token::SPACE_3))
        .child(div().id(SharedString::from(format!("review-rule-kind-{}", one.id))).flex_none().pt(look.length(token::SPACE_1) / 2.).child(gpui::svg().flex_none().path(icon_path(glyph)).size(look.length(token::SPACE_4)).text_color(look.color(token::FG_MUTED))).tooltip(tip(kind_said)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_1) / 2.)
                .child(div().text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))).text_color(look.color(if one.on { token::FG_DEFAULT } else { token::FG_MUTED })).child(SharedString::from(one.name.clone())))
                .child(div().flex().child(meta))
                .children(narrowed.map(|line| div().flex().child(line)))
                .child(line(look, &one)),
        )
        .child(div().flex_none().w(look.length(token::SPACE_12)).flex().justify_end().child(edit))
        .child(div().flex_none().w(column).flex().justify_end().child(switch));
    div()
        .id(SharedString::from(format!("review-rule-row-{}", one.id)))
        .flex()
        .flex_col()
        .gap(look.length(token::SPACE_2))
        .min_h(look.length(token::H_CONTROL_LG))
        .py(look.length(token::SPACE_3))
        .when(n > 0, |row| row.border_t(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_SUBTLE)))
        .child(top)
        .children(form.map(|form| div().pl(indent).child(form)))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(tools: Vec<RuleReviewTool>, cap_cents: Option<u32>) -> LifecycleRule {
        rules::blank(RULE_ID, RULE_NAME, PieceScope::Within { id: "work-api".into() }, RuleWhen::Job { event: "pull_request_opened".into() }, vec![rules::doing(&rules::Vocab::default(), None, RuleAct::RunReviewTools { tools, cap_cents })])
    }

    fn pick(id: &str) -> RuleReviewTool {
        RuleReviewTool { id: id.into(), only: RuleNarrowing::default(), on: ReviewTrigger::when_unsaid(), blocking: false, off: false, ask: false }
    }

    #[test]
    fn a_trigger_box_switches_its_moment_and_keeps_the_order_edit_lists() {
        assert_eq!(toggled(&[ReviewTrigger::Opened], ReviewTrigger::Push), [ReviewTrigger::Opened, ReviewTrigger::Push]);
        assert_eq!(toggled(&[ReviewTrigger::Ready, ReviewTrigger::Opened], ReviewTrigger::Opened), [ReviewTrigger::Ready]);
        assert!(toggled(&[ReviewTrigger::Push], ReviewTrigger::Push).is_empty(), "with none it runs only by hand");
    }

    #[test]
    fn a_pick_saved_changes_only_its_own_tool_and_the_cap_stays() {
        let before = rule(vec![pick("bugs"), pick("risks")], Some(400));
        let after = with_pick(Some(&before), "risks", "work-api", |one| one.blocking = true).expect("the rule runs risks");
        let picks = picks_of(Some(&after));
        assert!(picks.iter().find(|one| one.id == "risks").is_some_and(|one| one.blocking));
        assert!(picks.iter().find(|one| one.id == "bugs").is_some_and(|one| !one.blocking));
        assert_eq!(cap_of(Some(&after)), Some(400));
    }

    #[test]
    fn a_pick_saved_on_a_tool_the_rule_does_not_hold_takes_it_in_switched_off() {
        let before = rule(vec![pick("bugs")], None);
        let after = with_pick(Some(&before), "simplify", "work-api", |one| one.blocking = true);
        let simplify = picks_of(after.as_ref()).into_iter().find(|one| one.id == "simplify").expect("taken in");
        assert!(simplify.off && simplify.blocking, "{simplify:?}");
        let fresh = with_pick(None, "simplify", "work-api", |one| one.on = toggled(&one.on, ReviewTrigger::Push));
        assert!(picks_of(fresh.as_ref()).iter().all(|one| one.off), "a rule made by an Edit runs nothing");
    }

    #[test]
    fn a_switch_off_keeps_the_settings_and_the_rule_goes_only_when_nothing_is_set_up() {
        let set_up = RuleReviewTool { blocking: true, on: vec![ReviewTrigger::Push], ..pick("sql") };
        let before = rule(vec![set_up.clone(), pick("bugs")], Some(400));
        let after = after_toggle(Some(&before), "sql", false, "work-api");
        assert_eq!(picks_of(after.as_ref()), [RuleReviewTool { off: true, ..set_up.clone() }, pick("bugs")]);
        let both = after_toggle(after.as_ref(), "bugs", false, "work-api");
        assert_eq!(picks_of(both.as_ref()), [RuleReviewTool { off: true, ..set_up.clone() }], "bugs says nothing of its own and goes");
        assert_eq!(picks_of(after_toggle(both.as_ref(), "sql", true, "work-api").as_ref()), [set_up], "switched on again as it was set");
        assert!(after_toggle(Some(&rule(vec![pick("bugs")], None)), "bugs", false, "work-api").is_none(), "nothing set up, the rule goes");
    }

    #[test]
    fn the_cap_is_typed_in_dollars_and_kept_in_cents() {
        assert_eq!(cents_of("4"), Ok(Some(400)));
        assert_eq!(cents_of("$4.50"), Ok(Some(450)));
        assert_eq!(cents_of("  "), Ok(None));
        assert_eq!(cents_of("four"), Err(()));
        assert_eq!(cents_of("-1"), Err(()));
        assert_eq!(dollars_of(400), "4.00");
        let before = rule(vec![pick("bugs")], None);
        assert_eq!(cap_of(with_cap(Some(&before), Some(250)).as_ref()), Some(250));
        assert_eq!(cap_of(with_cap(Some(&before), None).as_ref()), None);
    }

    #[test]
    fn the_files_are_globs_split_by_commas_and_none_is_all_files() {
        assert_eq!(globs_of("src/db/**, migrations/**"), ["src/db/**", "migrations/**"]);
        assert!(globs_of(" , ").is_empty());
    }

    fn checks_opened(cx: &mut gpui::TestAppContext) -> (Entity<SettingsOverlay>, &mut gpui::VisualTestContext) {
        checks_offering(cx, &[])
    }

    /// Settings on work-api's checks, with the project's `review_on_new_pr` naming `offered`.
    fn checks_offering<'a>(cx: &'a mut gpui::TestAppContext, offered: &[&str]) -> (Entity<SettingsOverlay>, &'a mut gpui::VisualTestContext) {
        let offered: Vec<String> = offered.iter().map(|one| one.to_string()).collect();
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::look::init(cx);
            crate::keymap::install(&crate::keymap::Rebinding::default(), cx);
        });
        let (overlay, cx) = cx.add_window_view(|window, cx| {
            let mut mock = super::super::mock::MockFleet::new();
            mock.review_checks_project();
            if let Some(project) = mock.projects.projects.iter_mut().find(|one| one.id == "work-api") {
                project.values = Some(ValuesSet { review_on_new_pr: offered.clone(), ..ValuesSet::default() });
            }
            SettingsOverlay::new(super::super::wire::Wire::Mock(Box::new(mock)), window, cx)
        });
        cx.update(|window, cx| overlay.update(cx, |this, cx| this.show(None, false, window, cx)));
        cx.run_until_parked();
        cx.update(|window, cx| overlay.update(cx, |this, cx| this.edit(Some(("work-api".into(), "work-api".into())), window, cx)));
        cx.run_until_parked();
        (overlay, cx)
    }

    fn held_pick(overlay: &Entity<SettingsOverlay>, cx: &mut gpui::VisualTestContext, tool: &str) -> Option<RuleReviewTool> {
        overlay.read_with(cx, |this, _| picks_of(this.review_rule.rule_held()).into_iter().find(|one| one.id == tool))
    }

    /// Edit opened on `tool`, `change` made to the form, and Save pressed.
    fn edited(overlay: &Entity<SettingsOverlay>, cx: &mut gpui::VisualTestContext, tool: &str, change: impl FnOnce(&mut SettingsOverlay, &mut Window, &mut Context<SettingsOverlay>)) {
        cx.update(|window, cx| overlay.update(cx, |this, cx| this.open_review_edit(tool, window, cx)));
        cx.update(|window, cx| {
            overlay.update(cx, |this, cx| {
                change(this, window, cx);
                this.save_review_form(window, cx);
            })
        });
        cx.run_until_parked();
    }

    #[gpui::test]
    fn edit_saves_the_triggers_findings_start_and_files_on_a_check_switched_off_and_leaves_it_off(cx: &mut gpui::TestAppContext) {
        let (overlay, cx) = checks_opened(cx);
        assert!(held_pick(&overlay, cx, "risks").is_none(), "Risks is off and set up as a fresh check");
        edited(&overlay, cx, "risks", |this, window, cx| {
            this.press_review_pick(&Stop::Trigger(ReviewTrigger::Push), cx);
            this.press_review_pick(&Stop::Findings(true), cx);
            this.press_review_pick(&Stop::Starts(true), cx);
            this.review_rule.fields.files.update(cx, |field, cx| field.set_value("src/**", window, cx));
        });
        let risks = held_pick(&overlay, cx, "risks").expect("kept in the rule");
        assert_eq!((risks.off, risks.on.as_slice(), risks.blocking, risks.ask, risks.only.paths.as_slice()), (true, [ReviewTrigger::Opened, ReviewTrigger::Push].as_slice(), true, true, ["src/**".to_string()].as_slice()));
        assert_eq!(overlay.read_with(cx, |this, _| this.review_rule.open.clone()), None, "Save puts the form away");
        // Switched on, it runs as it was set up.
        cx.update(|window, cx| overlay.update(cx, |this, cx| this.toggle_review_rule_tool("risks", window, cx)));
        cx.run_until_parked();
        let risks = held_pick(&overlay, cx, "risks").expect("kept in the rule");
        assert_eq!((risks.off, risks.blocking, risks.ask), (false, true, true));
    }

    #[gpui::test]
    fn edit_opens_with_what_the_rule_holds_and_cancel_saves_nothing(cx: &mut gpui::TestAppContext) {
        let (overlay, cx) = checks_opened(cx);
        cx.update(|window, cx| overlay.update(cx, |this, cx| this.open_review_edit("api-breaking-changes", window, cx)));
        let shown = overlay.read_with(cx, |this, cx| (this.review_rule.pick.clone(), this.review_rule.fields.files.read(cx).value().to_string()));
        assert_eq!(shown, (FormPick { on: vec![ReviewTrigger::Ready], blocking: false, ask: true }, "api/**".to_string()));
        cx.update(|window, cx| {
            overlay.update(cx, |this, cx| {
                this.press_review_pick(&Stop::Starts(false), cx);
                this.close_review_form(window, cx);
            })
        });
        cx.run_until_parked();
        assert!(held_pick(&overlay, cx, "api-breaking-changes").is_some_and(|one| one.ask), "Cancel keeps Ask me");
        // Ask me set back to On its own through Save, and nothing else moves.
        edited(&overlay, cx, "api-breaking-changes", |this, _, cx| this.press_review_pick(&Stop::Starts(false), cx));
        let api = held_pick(&overlay, cx, "api-breaking-changes").expect("kept in the rule");
        assert_eq!((api.ask, api.blocking, api.on.as_slice(), api.only.paths.as_slice()), (false, false, [ReviewTrigger::Ready].as_slice(), ["api/**".to_string()].as_slice()));
    }

    #[gpui::test]
    fn a_save_moves_the_projects_review_on_new_pr_onto_others_and_clears_it(cx: &mut gpui::TestAppContext) {
        let (overlay, cx) = checks_offering(cx, &["bugs", "risks"]);
        let shown = overlay.read_with(cx, |this, cx| this.rule_rows(cx).into_iter().map(|one| (one.id, one.on, one.triggers)).collect::<Vec<_>>());
        assert!(shown.iter().any(|(id, on, triggers)| id == "risks" && *on && triggers == &[ReviewTrigger::Others]), "read as the rule will keep it: {shown:?}");
        edited(&overlay, cx, "sql-safety", |this, _, cx| this.press_review_pick(&Stop::Trigger(ReviewTrigger::Opened), cx));

        let bugs = held_pick(&overlay, cx, "bugs").expect("bugs");
        assert_eq!(bugs.on, [ReviewTrigger::Opened, ReviewTrigger::Push, ReviewTrigger::Others], "a tool the rule runs gains others");
        let risks = held_pick(&overlay, cx, "risks").expect("risks taken in");
        assert_eq!((risks.on.as_slice(), risks.off), ([ReviewTrigger::Others].as_slice(), false));
        let left = overlay.read_with(cx, |this, _| match &this.wire {
            super::super::wire::Wire::Mock(mock) => mock.projects.projects.iter().find(|one| one.id == "work-api").and_then(|one| one.values.clone()).map(|values| values.review_on_new_pr),
            _ => None,
        });
        assert_eq!(left, Some(Vec::new()), "the same save clears the value");
    }

    fn drawn(cx: &mut gpui::VisualTestContext) {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    #[gpui::test]
    fn edit_opens_even_while_a_save_is_out_and_the_row_s_line_reads_the_files_saved(cx: &mut gpui::TestAppContext) {
        let (overlay, cx) = checks_opened(cx);
        overlay.update(cx, |this, _| {
            this.picked = super::super::overlay::FIRST_VALUES;
            this.review_rule.saving = true;
        });
        cx.update(|window, cx| overlay.update(cx, |this, cx| this.open_review_edit("sql-safety", window, cx)));
        let shown = overlay.read_with(cx, |this, cx| (this.review_rule.open.clone(), this.review_rule.fields.files.read(cx).value().to_string()));
        assert_eq!(shown, (Some(Open::Edit("sql-safety".into())), "src/db/**".to_string()), "Edit opens with what the rule reads");
        overlay.update(cx, |this, _| this.review_rule.saving = false);
        drawn(cx);
        let found = |cx: &mut gpui::VisualTestContext, role: Role, name: &str| cx.update(|window, cx| super::super::view::bounds_of(window, cx, role, name).is_some());
        assert!(found(cx, Role::Label, "On push \u{b7} Blocks the merge \u{b7} Runs on its own \u{b7} src/db/**"), "the row's line");
        assert!(found(cx, Role::CheckBox, "When a PR opens") && found(cx, Role::RadioButton, "Block the merge") && found(cx, Role::RadioButton, "Ask me"), "the form's boxes and segments");
        assert!(found(cx, Role::TextInput, "Files SQL safety reads"), "the files field");
        cx.update(|window, cx| {
            overlay.update(cx, |this, cx| {
                this.review_rule.fields.files.update(cx, |field, cx| field.set_value("src/db/**, migrations/**", window, cx));
                this.save_review_form(window, cx);
            })
        });
        drawn(cx);
        let sql = held_pick(&overlay, cx, "sql-safety").expect("kept in the rule");
        assert_eq!(sql.only.paths, ["src/db/**", "migrations/**"]);
        assert!(found(cx, Role::Label, "On push \u{b7} Blocks the merge \u{b7} Runs on its own \u{b7} src/db/**, migrations/**"), "the line reads the files saved");
    }

    #[gpui::test]
    fn the_new_check_form_saves_its_files_on_the_pick_and_its_effort_in_its_file(cx: &mut gpui::TestAppContext) {
        let (overlay, cx) = checks_opened(cx);
        cx.update(|window, cx| {
            overlay.update(cx, |this, cx| {
                this.open_review_new(window, cx);
                this.review_rule.fields.name.update(cx, |field, cx| field.set_value("Migrations", window, cx));
                this.review_rule.fields.prompt.update(cx, |field, cx| field.set_value("Read the migrations.", window, cx));
                this.review_rule.fields.files.update(cx, |field, cx| field.set_value("migrations/**, db/schema.sql", window, cx));
                this.review_rule.tuning = FormTuning { model: Some("sonnet".into()), effort: Some("high".into()), harness: Some("claude".into()) };
                this.save_review_form(window, cx);
            })
        });
        cx.run_until_parked();
        let pick = held_pick(&overlay, cx, "migrations").expect("the rule reads it on its files");
        assert_eq!((pick.only.paths.as_slice(), pick.off), (["migrations/**".to_string(), "db/schema.sql".to_string()].as_slice(), true), "taken in switched off");
        let tool = overlay.read_with(cx, |this, _| this.review_rule.tool("migrations").map(|one| (one.model.clone(), one.effort.clone(), one.harness.clone())));
        assert_eq!(tool, Some((Some("sonnet".into()), Some("high".into()), Some("claude".into()))));
    }

    #[test]
    fn the_row_s_line_says_its_moments_findings_start_and_files_in_words() {
        assert_eq!(line_said(&[ReviewTrigger::Push], true, false, &["src/db/**".into()]), "On push \u{b7} Blocks the merge \u{b7} Runs on its own \u{b7} src/db/**");
        assert_eq!(line_said(&[ReviewTrigger::Others, ReviewTrigger::Opened], false, true, &[]), "When a PR opens and on others' PRs \u{b7} Advisory \u{b7} Asks you first \u{b7} All files");
        assert_eq!(triggers_said(&[ReviewTrigger::Ready, ReviewTrigger::Push, ReviewTrigger::Opened]), "When a PR opens, on push and when the Job is ready");
        assert_eq!(line_said(&[], false, false, &["a/**".into(), "b/**".into()]), "Runs on no trigger \u{b7} Advisory \u{b7} Runs on its own \u{b7} a/**, b/**");
    }

    #[test]
    fn the_row_says_where_it_came_from_its_model_and_its_effort() {
        assert_eq!(tuning_line(ReviewToolSource::Armada, None, Some("opus"), Some("high")), "Armada's \u{b7} Opus \u{b7} High");
        assert_eq!(tuning_line(ReviewToolSource::Kit, None, None, None), "Yours \u{b7} Review model");
    }

    #[test]
    fn a_switch_on_keeps_the_cap() {
        let before = rule(vec![pick("bugs")], Some(400));
        let after = after_toggle(Some(&before), "risks", true, "work-api");
        assert_eq!(cap_of(after.as_ref()), Some(400));
        assert_eq!(picks_of(after.as_ref()).len(), 2);
    }
}
