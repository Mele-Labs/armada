//! Pull requests › Review tools: each review tool a repository of the project has, with a switch at its right that
//! says whether it runs on every pull request a Job of the project opens.
//!
//! **The switches edit one rule of the project's, `Review my PRs`**: when a Job opens a pull request, run review
//! tools, with the tools switched on. The first switch on makes the rule, a switch off takes its tool out, and the last
//! one off takes the rule away. It is saved at once, through `save_lifecycle_piece`, as a piece within the project.
//! A tool the rule narrows says how in place of where it came from, and a press on that line opens the rule in the
//! workflow editor.
//!
//! The tools and the rule are read off the main thread when the project's page is shown, as `review_offer` reads its list.

use std::collections::BTreeMap;

use gpui::{div, prelude::*, AnyElement, Context, FocusHandle, FontWeight, Role, SharedString, Task, Toggled, Window};
use ipc::{LifecycleRule, PieceScope, ReviewToolKind, ReviewToolSource, ReviewTrigger, RuleAct, RuleNarrowing, RuleReviewTool, RuleWhen};

use super::overlay::SettingsOverlay;
use super::project::{Column, Key};
use super::view::{bone, refusal, ringed, small, switch_track, tip};
use crate::assets::icon_path;
use crate::labels::labelled;
use crate::lanes_editor::rule as rules;
use crate::look::{token, Look};

/// The project's one rule, by the id its file carries and the name it is read by.
pub const RULE_ID: &str = "review-my-prs";
pub const RULE_NAME: &str = "Review my PRs";

/// What the page holds of the tools and the rule.
#[derive(Default)]
pub struct ReviewRule {
    /// The project they were read for.
    project: Option<String>,
    /// `None` while read; `Err` is Fleet's own sentence.
    tools: Option<Result<Vec<ipc::ReviewTool>, String>>,
    /// The project's rule, where it has one.
    rule: Option<Result<Option<LifecycleRule>, String>>,
    /// A switch's key by tool id, and a narrowing line's. The first switch takes the grid cell's.
    stops: BTreeMap<String, FocusHandle>,
    links: BTreeMap<String, FocusHandle>,
    /// What Fleet said of the last save, where it refused.
    refused: Option<String>,
    saving: bool,
    read: Option<Task<()>>,
    save: Option<Task<()>>,
}

/// One row: the tool, where it came from or how the rule narrows it, and whether the rule runs it.
struct Shown {
    id: String,
    name: String,
    kind: ReviewToolKind,
    source: ReviewToolSource,
    on: bool,
    /// How the rule narrows the tool, said as the line that opens the rule.
    narrowed: Option<String>,
}

/// Where a tool was read from, as its row says it.
pub fn source_said(source: ReviewToolSource) -> &'static str {
    match source {
        ReviewToolSource::Armada => "Armada's",
        ReviewToolSource::Repository => "This project's",
        ReviewToolSource::Kit => "Yours",
    }
}

/// The tools the rule runs, where it runs any.
pub fn picks_of(rule: Option<&LifecycleRule>) -> Vec<RuleReviewTool> {
    rule.and_then(|rule| rule.does.iter().find_map(|one| rules::review_picks(&one.what).map(<[RuleReviewTool]>::to_vec))).unwrap_or_default()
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

/// The rule after `tool` is switched `on` or off, or `None` where nothing is left for it to run and it goes. A tool the
/// rule already runs keeps what narrows it. `current` is the project's rule where it has one.
pub fn after_toggle(current: Option<&LifecycleRule>, tool: &str, on: bool, project: &str) -> Option<LifecycleRule> {
    let mut picks = picks_of(current);
    let held = picks.iter().position(|one| one.id == tool);
    match (on, held) {
        (true, None) => picks.push(RuleReviewTool { id: tool.to_string(), only: RuleNarrowing::default(), on: ReviewTrigger::when_unsaid(), blocking: false }),
        (false, Some(at)) => {
            picks.remove(at);
        }
        _ => {}
    }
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

impl ReviewRule {
    /// The rows, in the order drawn: each tool a repository of the project has.
    fn shown(&self, workflow_name: &dyn Fn(&str) -> String) -> Vec<Shown> {
        let Some(Ok(tools)) = &self.tools else { return Vec::new() };
        let rule = self.rule.as_ref().and_then(|read| read.as_ref().ok()).and_then(Option::as_ref);
        let picks = picks_of(rule);
        tools
            .iter()
            .map(|tool| {
                let pick = picks.iter().find(|one| one.id == tool.id);
                Shown { id: tool.id.clone(), name: tool.name.clone(), kind: tool.kind, source: tool.source, on: pick.is_some(), narrowed: pick.and_then(|pick| narrowing_said(&pick.only, workflow_name)) }
            })
            .collect()
    }
}

/// The glyph that says what a definition is: a tool that finds things, or an explanation.
fn kind_glyph(kind: ReviewToolKind) -> (&'static str, &'static str) {
    match kind {
        ReviewToolKind::Tool => ("scan-search", "Finds things in the change"),
        ReviewToolKind::Explanation => ("message-square-text", "Tells you one thing about the change"),
    }
}

impl SettingsOverlay {
    fn workflow_name_of(&self, cx: &gpui::App) -> impl Fn(&str) -> String {
        let names: Vec<(String, String)> = self.wire.workflows(cx).unwrap_or_default().into_iter().map(|one| (one.id.as_str().to_string(), one.name)).collect();
        move |id: &str| names.iter().find(|(one, _)| one == id).map_or_else(|| id.to_string(), |(_, name)| name.to_lowercase())
    }

    fn rule_rows(&self, cx: &gpui::App) -> Vec<Shown> {
        self.review_rule.shown(&self.workflow_name_of(cx))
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
        self.review_rule.tools = None;
        self.review_rule.rule = None;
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
            let _ = this.update_in(cx, |this, _, cx| {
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
                cx.notify();
            });
        }));
    }

    /// A key for each switch past the first, and for each narrowing line, made when it is first listed.
    pub(super) fn make_review_rule_stops(&mut self, cx: &mut Context<Self>) {
        let rows = self.rule_rows(cx);
        for one in rows {
            self.review_rule.stops.entry(one.id.clone()).or_insert_with(|| cx.focus_handle().tab_stop(true));
            self.review_rule.links.entry(one.id).or_insert_with(|| cx.focus_handle().tab_stop(true));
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

    /// Every stop in the order Tab reaches them: a switch, then the line that narrows its tool where there is one.
    pub(super) fn review_rule_stops(&self, cx: &gpui::App) -> Vec<FocusHandle> {
        let mut out = Vec::new();
        for (n, one) in self.rule_rows(cx).iter().enumerate() {
            out.extend(self.rule_switch_stop(n, &one.id));
            if one.narrowed.is_some() {
                out.extend(self.review_rule.links.get(&one.id).cloned());
            }
        }
        out
    }

    /// Switch one tool and keep the project's rule at once.
    pub fn toggle_review_rule_tool(&mut self, tool: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some((project, _)) = self.scope.project.clone() else { return };
        if self.review_rule.saving || !self.live {
            return;
        }
        let Some(Ok(current)) = self.review_rule.rule.clone() else { return };
        let on = !picks_of(current.as_ref()).iter().any(|one| one.id == tool);
        let next = after_toggle(current.as_ref(), tool, on, &project);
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
            let _ = this.update_in(cx, |this, _, cx| {
                this.review_rule.saving = false;
                match done {
                    Ok(()) => this.review_rule.rule = Some(Ok(next)),
                    Err(why) => this.review_rule.refused = Some(why.said),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// A press on the line that narrows a tool: the project's rule, in the workflow editor.
    pub fn open_review_rule(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_rule_in_editor(RULE_ID, window, cx);
    }

    /// Space and Enter switch the tool that has the keys, or open its rule from its narrowing line; ↑ and ↓ move among
    /// the stops, and past either end to the row beside. False where none of them has the keys.
    pub(super) fn review_rule_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let rows = self.rule_rows(cx);
        let mut stops: Vec<(FocusHandle, Option<(String, bool)>)> = Vec::new();
        for (n, one) in rows.iter().enumerate() {
            if let Some(handle) = self.rule_switch_stop(n, &one.id) {
                stops.push((handle, Some((one.id.clone(), false))));
            }
            if one.narrowed.is_some() {
                if let Some(handle) = self.review_rule.links.get(&one.id) {
                    stops.push((handle.clone(), Some((one.id.clone(), true))));
                }
            }
        }
        let Some(at) = stops.iter().position(|(handle, _)| handle.is_focused(window)) else { return false };
        match key {
            "enter" | "space" => match stops[at].1.clone() {
                Some((id, false)) => self.toggle_review_rule_tool(&id, window, cx),
                Some((_, true)) => self.open_review_rule(window, cx),
                None => {}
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

/// The row at the page's grid: the header, a switch for each tool, and where the rule is kept. Bones stand in while the
/// tools are read, and Fleet's own sentence where they could not be.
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
    let header = div().flex().items_center().justify_between().gap(look.length(token::SPACE_3)).child(heading(title, true)).child(div().flex_none().w(column).flex().justify_end().child(heading("Run on every PR", false)));
    let tall = look.length(token::H_CONTROL_LG);
    let body: Vec<AnyElement> = match (&this.review_rule.tools, &this.review_rule.rule) {
        (Some(Err(why)), _) => vec![refusal(look, format!("The review tools could not be read. {why}")).into_any_element()],
        (_, Some(Err(why))) => vec![refusal(look, format!("The rule could not be read. {why}")).into_any_element()],
        (Some(Ok(tools)), Some(Ok(_))) if tools.is_empty() => vec![small(look, "This project's repositories define no review tools", look.color(token::FG_SUBTLE)).into_any_element()],
        (Some(Ok(_)), Some(Ok(_))) => this.rule_rows(cx).into_iter().enumerate().map(|(n, one)| row(this, n, one, column, look, window, cx)).collect(),
        _ => (0..3).map(|n| div().id(SharedString::from(format!("review-rule-reading-{n}"))).flex().items_center().justify_between().h(tall).child(bone(look, look.length(token::SPACE_12) * 3., look.length(token::TEXT_SM))).child(bone(look, look.length(token::SPACE_12), look.length(token::H_BADGE))).into_any_element()).collect(),
    };
    let reading = this.review_rule.tools.is_none() || this.review_rule.rule.is_none();
    let footer = this.project_place_said().filter(|_| !reading).map(|place| small(look, format!("Kept with the project, {place}"), look.color(token::FG_SUBTLE)));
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
            .child(header)
            .child(labelled(list, Role::List, title))
            .children(refused)
            .children(footer),
        Role::Group,
        title,
    )
    .into_any_element()
}

/// One tool: its kind, its name over where it came from or how the rule narrows it, and its switch in the fixed column.
fn row(this: &SettingsOverlay, n: usize, one: Shown, column: gpui::Pixels, look: &Look, window: &Window, cx: &Context<SettingsOverlay>) -> AnyElement {
    let (glyph, kind_said) = kind_glyph(one.kind);
    let off = !this.live || this.review_rule.saving;
    let id = one.id.clone();
    let under: AnyElement = match (&one.narrowed, this.review_rule.links.get(&one.id)) {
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
            labelled(ringed(look, line, link, window), Role::Link, said.clone()).into_any_element()
        }
        _ => small(look, source_said(one.source), look.color(token::FG_SUBTLE)).into_any_element(),
    };
    let switch: AnyElement = match this.rule_switch_stop(n, &one.id) {
        Some(handle) => {
            let pressed = handle.clone();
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
            labelled(ringed(look, control, &handle, window), Role::Switch, format!("{}, run on every PR", one.name)).into_any_element()
        }
        None => div().into_any_element(),
    };
    div()
        .id(SharedString::from(format!("review-rule-row-{}", one.id)))
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_3))
        .min_h(look.length(token::H_CONTROL_LG))
        .py(look.length(token::SPACE_2))
        .when(n > 0, |row| row.border_t(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_SUBTLE)))
        .child(div().id(SharedString::from(format!("review-rule-kind-{}", one.id))).flex_none().child(gpui::svg().flex_none().path(icon_path(glyph)).size(look.length(token::SPACE_4)).text_color(look.color(token::FG_MUTED))).tooltip(tip(kind_said)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(div().text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(one.name.clone())))
                .child(div().flex().child(under)),
        )
        .child(div().flex_none().w(column).flex().justify_end().child(switch))
        .into_any_element()
}
