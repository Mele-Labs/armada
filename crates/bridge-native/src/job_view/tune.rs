//! The model and effort picker on the message box's bar (`TunePicker.tsx`, section 4.1): a trigger
//! that names the model and draws the effort as a meter, and a panel that opens upward from it.
//!
//! ↑ and ↓ move between the models and pick the one they land on, ← and → slide the effort, Enter
//! and Esc put the panel away. A model list Fleet has not answered for draws its rows as shapes.
//!
//! Settings' review checks open the same panel under their Model field, with the harnesses Fleet runs
//! above the models and the first row named for the review model.
//!
//! **Given the agent CLIs a Job may run on** (`ModelChoices.runs_on`), the panel has two columns: the
//! harnesses on the left, and the models and effort of the one picked on the right. Tab moves the keys
//! between them. A harness this Mac has not installed is drawn greyed, with Install, and its models are
//! shown but cannot be picked. The composer, the new Job sheet and the pull request panel's review tools
//! all open this one panel.

use gpui::{
    anchored, deferred, div, prelude::*, svg, Anchor, Animation, AnimationExt, App, Context, DismissEvent, EventEmitter,
    FocusHandle, Focusable, FontWeight, KeyDownEvent, MouseButton, Pixels, Point, Role, SharedString, Window,
};
use ipc::{HarnessChoice, OfferedModel};

use crate::assets::icon_path;
use crate::job_parts::glyphs::tip;
use crate::labels::labelled;
use crate::look::{token, ActiveLook, Look};

/// What was picked: a harness, a model and an effort, each absent for the machine's own.
pub(crate) struct Tuned {
    pub model: Option<String>,
    pub effort: Option<String>,
    pub harness: Option<String>,
}

pub(crate) struct TunePicker {
    models: Option<Vec<OfferedModel>>,
    default: String,
    model: Option<String>,
    effort: Option<String>,
    at: Point<Pixels>,
    focus: FocusHandle,
    /// What the first row says in place of `Default · <model>`.
    default_said: Option<String>,
    /// The harnesses offered above the models, none where the panel offers no choice of harness.
    harnesses: Vec<String>,
    harness: Option<String>,
    /// Which corner of the panel stands at `at`: its foot over the composer's bar, its top under a field.
    anchor: Anchor,
    /// Over what it stands: the composer's bar, or Settings, which is itself drawn over the app.
    priority: usize,
    /// Every agent CLI a Job may run on, each with its models. Empty draws the one column.
    runs_on: Vec<HarnessChoice>,
    /// The harness whose models the right column shows: the one picked, or one not installed he moved to.
    viewing: Option<String>,
    /// Whether the keys are in the harness column.
    on_harnesses: bool,
    /// Where what is picked takes no effort, as a review run does: the effort row is not drawn.
    no_effort: bool,
}

/// Install pressed on a harness this Mac has not installed: the host opens the install and sign-in sheet.
pub(crate) struct InstallAsked {
    pub harness: String,
}

impl EventEmitter<Tuned> for TunePicker {}
impl EventEmitter<InstallAsked> for TunePicker {}
impl EventEmitter<DismissEvent> for TunePicker {}

impl Focusable for TunePicker {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// The efforts a model takes, weakest first, as the slider's steps after Auto.
fn efforts_of<'a>(models: &'a [OfferedModel], model: Option<&str>, default: &str) -> &'a [String] {
    let name = model.unwrap_or(default);
    models.iter().find(|one| one.name == name).map_or(&[], |one| one.efforts.as_slice())
}

/// The effort meter: one bar for each step, as tall as its place, lit up to the one picked.
pub(crate) fn effort_meter(look: &Look, steps: usize, lit: Option<usize>) -> impl IntoElement {
    let height = look.length(token::SPACE_3) - gpui::px(2.);
    labelled(
        div()
            .id("effort-meter")
            .flex_none()
            .flex()
            .items_end()
            .gap(gpui::px(2.))
            .h(height)
            .children((0..steps).map(move |at| {
                let on = lit.is_some_and(|lit| at <= lit);
                div()
                    .w(gpui::px(3.))
                    .h(height * ((at + 1) as f32 / steps as f32))
                    .rounded(gpui::px(1.))
                    .bg(if on { look.color(token::ACCENT) } else { look.color(token::FG_DEFAULT).opacity(0.16) })
            })),
        Role::Image,
        match lit {
            Some(_) => "Effort",
            None => "Effort: auto",
        },
    )
}

impl TunePicker {
    pub fn new(models: Option<Vec<OfferedModel>>, default: String, model: Option<String>, effort: Option<String>, at: Point<Pixels>, cx: &mut Context<Self>) -> Self {
        TunePicker { models, default, model, effort, at, focus: cx.focus_handle(), default_said: None, harnesses: Vec::new(), harness: None, anchor: Anchor::BottomLeft, priority: 1, runs_on: Vec::new(), viewing: None, on_harnesses: false, no_effort: false }
    }

    /// The two columns: the harnesses on the left, the one picked first where none is, and its models on the right.
    pub fn with_harnesses(mut self, runs_on: Vec<HarnessChoice>, harness: Option<String>) -> Self {
        let picked = harness.filter(|name| runs_on.iter().any(|one| &one.name == name)).or_else(|| runs_on.iter().find(|one| one.default).or(runs_on.first()).map(|one| one.name.clone()));
        self.viewing = picked.clone();
        self.harness = picked;
        self.runs_on = runs_on;
        self
    }

    /// Stand under the trigger rather than over it, as the pull request panel's review tools open it.
    pub fn below(mut self) -> Self {
        self.anchor = Anchor::TopLeft;
        self
    }

    /// Offer no effort, for a run that takes a harness and a model alone.
    pub fn without_effort(mut self) -> Self {
        self.no_effort = true;
        self
    }

    /// Stand over a layer drawn above the app, as the dispatch sheet is.
    pub fn over(mut self, priority: usize) -> Self {
        self.priority = priority;
        self
    }

    /// The harness the right column shows.
    fn viewed(&self) -> Option<&HarnessChoice> {
        self.viewing.as_ref().and_then(|name| self.runs_on.iter().find(|one| &one.name == name))
    }

    /// The models the right column offers: the viewed harness's, else the ones the panel was given.
    fn offered(&self) -> Option<&[OfferedModel]> {
        match self.viewed() {
            Some(one) => Some(one.models.as_slice()),
            None => self.models.as_deref(),
        }
    }

    /// The model a turn naming none runs on: the machine's own for its harness, the first offered for another.
    fn default_of(&self) -> String {
        match self.viewed() {
            Some(one) if !one.default => one.models.iter().find(|model| model.on).map_or_else(String::new, |model| model.name.clone()),
            _ => self.default.clone(),
        }
    }

    /// Whether the right column can be picked from: its harness is installed.
    fn pickable(&self) -> bool {
        self.viewed().is_none_or(|one| one.installed)
    }

    /// Move the harness column to `at`: an installed harness is picked, and its models start at its own default.
    fn view_harness(&mut self, at: usize, cx: &mut Context<Self>) {
        let Some(one) = self.runs_on.get(at) else { return };
        let (name, installed) = (one.name.clone(), one.installed);
        self.viewing = Some(name.clone());
        if installed && self.harness.as_deref() != Some(name.as_str()) {
            self.harness = Some(name);
            self.model = None;
            self.effort = None;
            self.tuned(cx);
        }
        cx.notify();
    }

    fn harness_at(&self) -> usize {
        self.runs_on.iter().position(|one| Some(&one.name) == self.viewing.as_ref()).unwrap_or(0)
    }

    fn ask_install(&mut self, harness: String, cx: &mut Context<Self>) {
        cx.emit(InstallAsked { harness });
    }

    /// The panel as a review check's Model field opens it: under the field where there is room, over it where not,
    /// the harnesses first, the first row the review model, and wide enough for every effort.
    pub fn for_review(mut self, harnesses: Vec<String>, harness: Option<String>, below: bool) -> Self {
        self.default_said = Some("Review model".into());
        self.harnesses = harnesses;
        self.harness = harness;
        self.anchor = if below { Anchor::TopLeft } else { Anchor::BottomLeft };
        self.priority = 4;
        self
    }

    fn pick_harness(&mut self, harness: Option<String>, cx: &mut Context<Self>) {
        self.harness = harness;
        self.tuned(cx);
    }

    /// The models Jobs may use, with the default's row first.
    fn rows(&self) -> Vec<Option<&OfferedModel>> {
        let mut rows = vec![None];
        rows.extend(self.offered().into_iter().flatten().filter(|one| one.on).map(Some));
        rows
    }

    fn row_at(&self) -> usize {
        if !self.pickable() || self.viewing != self.harness {
            return 0;
        }
        self.rows().iter().position(|row| row.map(|one| one.name.as_str()) == self.model.as_deref()).unwrap_or(0)
    }

    fn pick_model(&mut self, at: usize, cx: &mut Context<Self>) {
        if !self.pickable() {
            return;
        }
        let Some(model) = self.rows().get(at).map(|row| row.map(|one| one.name.clone())) else { return };
        self.model = model;
        // An effort the new model does not take is the machine's own.
        let steps = self.steps();
        if self.effort.as_ref().is_some_and(|effort| !steps.contains(effort)) {
            self.effort = None;
        }
        self.tuned(cx);
    }

    /// The efforts the model picked takes, weakest first.
    fn steps(&self) -> Vec<String> {
        if self.no_effort {
            return Vec::new();
        }
        let default = self.default_of();
        self.offered().map(|models| efforts_of(models, self.model.as_deref(), &default).to_vec()).unwrap_or_default()
    }

    fn slide(&mut self, by: isize, cx: &mut Context<Self>) {
        if !self.pickable() {
            return;
        }
        let steps = self.steps();
        let now = self.effort.as_ref().and_then(|effort| steps.iter().position(|one| one == effort)).map_or(0, |at| at + 1);
        let next = (now as isize + by).clamp(0, steps.len() as isize) as usize;
        self.effort = (next > 0).then(|| steps[next - 1].clone());
        self.tuned(cx);
    }

    fn pick_effort(&mut self, effort: Option<String>, cx: &mut Context<Self>) {
        self.effort = effort;
        self.tuned(cx);
    }

    fn tuned(&mut self, cx: &mut Context<Self>) {
        cx.emit(Tuned { model: self.model.clone(), effort: self.effort.clone(), harness: self.harness.clone() });
        cx.notify();
    }

    fn on_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let two = !self.runs_on.is_empty();
        if two && event.keystroke.key == "tab" {
            self.on_harnesses = !self.on_harnesses;
            crate::ui_sounds::moved();
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if two && self.on_harnesses {
            let at = self.harness_at();
            match event.keystroke.key.as_str() {
                "down" | "up" => {
                    let next = if event.keystroke.key == "down" { (at + 1).min(self.runs_on.len() - 1) } else { at.saturating_sub(1) };
                    if next != at {
                        crate::ui_sounds::moved();
                    }
                    self.view_harness(next, cx);
                }
                "right" => {
                    self.on_harnesses = false;
                    cx.notify();
                }
                "enter" => match self.viewed().filter(|one| !one.installed).map(|one| one.name.clone()) {
                    Some(harness) => self.ask_install(harness, cx),
                    None => cx.emit(DismissEvent),
                },
                "escape" => cx.emit(DismissEvent),
                _ => return,
            }
            cx.stop_propagation();
            return;
        }
        match event.keystroke.key.as_str() {
            "down" => {
                let next = (self.row_at() + 1).min(self.rows().len() - 1);
                if next != self.row_at() {
                    crate::ui_sounds::moved();
                }
                self.pick_model(next, cx);
            }
            "up" => {
                let next = self.row_at().saturating_sub(1);
                if next != self.row_at() {
                    crate::ui_sounds::moved();
                }
                self.pick_model(next, cx);
            }
            "right" | "left" => {
                let was = self.effort.clone();
                self.slide(if event.keystroke.key == "right" { 1 } else { -1 }, cx);
                if self.effort != was {
                    crate::ui_sounds::moved();
                }
            }
            "enter" | "escape" => cx.emit(DismissEvent),
            _ => return,
        }
        cx.stop_propagation();
    }
}

impl Render for TunePicker {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = cx.look();
        let selected = self.row_at();
        // A review check's panel: wider, and its efforts wrap rather than run past its edge.
        let review = self.default_said.is_some();
        let row = |id: SharedString, label: SharedString, name: SharedString, ticked: bool, at: usize, cx: &Context<Self>| {
            labelled(
                div()
                    .id(id)
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_between()
                    .h(look.length(token::H_CONTROL_LG))
                    .px(look.length(token::SPACE_3))
                    .rounded(look.length(token::RADIUS_MD))
                    .text_size(look.length(token::TEXT_SM))
                    .text_color(look.color(token::FG_DEFAULT))
                    .cursor_pointer()
                    .hover(|style| style.bg(look.color(token::BG_HOVER)))
                    .child(label)
                    .when(ticked, |row| row.child(svg().path(icon_path("check")).size(look.length(token::SPACE_4)).text_color(look.color(token::ACCENT))))
                    .on_click(cx.listener(move |this, _, _, cx| this.pick_model(at, cx))),
                Role::MenuItemCheckBox,
                name,
            )
        };
        let pickable = self.pickable();
        let default = self.default_of();
        let offered: Option<Vec<OfferedModel>> = self.offered().map(<[OfferedModel]>::to_vec);
        let rows: Vec<gpui::AnyElement> = match &offered {
            None => (0..3)
                .map(|at| {
                    div()
                        .h(look.length(token::H_CONTROL_LG))
                        .flex()
                        .items_center()
                        .px(look.length(token::SPACE_3))
                        .child(
                            div()
                                .h(look.length(token::SPACE_2))
                                .w(gpui::relative(0.35 + 0.15 * at as f32))
                                .rounded(look.length(token::RADIUS_SM))
                                .bg(look.color(token::FG_DEFAULT).opacity(0.07)),
                        )
                        .with_animation(
                            SharedString::from(format!("tune-skeleton-{at}")),
                            Animation::new(look.duration(token::DURATION_PULSE)).repeat().with_easing(gpui::pulsating_between(0.5, 1.)),
                            |shape, at| shape.opacity(at),
                        )
                        .into_any_element()
                })
                .collect(),
            Some(models) => self
                .rows()
                .into_iter()
                .enumerate()
                .map(|(at, one)| {
                    let (label, name): (SharedString, SharedString) = match one {
                        None => match &self.default_said {
                            Some(said) => (said.clone().into(), said.clone().into()),
                            None => {
                                let named = models.iter().find(|model| model.name == default).map_or(default.clone(), |model| display_of(model));
                                (format!("Default \u{b7} {named}").into(), format!("Default, {named}").into())
                            }
                        },
                        Some(model) => (display_of(model).into(), display_of(model).into()),
                    };
                    if !pickable {
                        // A harness not installed shows what it would offer, greyed, with nothing to pick.
                        return labelled(
                            div()
                                .id(SharedString::from(format!("tune-model-{at}")))
                                .flex_none()
                                .flex()
                                .items_center()
                                .h(look.length(token::H_CONTROL_LG))
                                .px(look.length(token::SPACE_3))
                                .text_size(look.length(token::TEXT_SM))
                                .text_color(look.color(token::FG_SUBTLE))
                                .child(label),
                            Role::MenuItem,
                            name,
                        )
                        .into_any_element();
                    }
                    row(SharedString::from(format!("tune-model-{at}")), label, name, at == selected, at, cx).into_any_element()
                })
                .collect(),
        };
        let steps: Vec<String> = self.steps();
        let effort_row = (!steps.is_empty() && pickable).then(|| {
            let chosen = self.effort.clone();
            let step = |id: SharedString, label: SharedString, on: bool, value: Option<String>, cx: &Context<Self>| {
                labelled(
                    div()
                        .id(id)
                        .flex_none()
                        .flex()
                        .items_center()
                        .h(look.length(token::H_CONTROL_SM))
                        .px(look.length(token::SPACE_2))
                        .rounded(look.length(token::RADIUS_MD))
                        .text_size(look.length(token::TEXT_XS))
                        .text_color(if on { look.color(token::TEXT_ON_ACCENT) } else { look.color(token::FG_MUTED) })
                        .when(on, |step| step.bg(look.color(token::ACCENT)))
                        .when(!on, |step| step.hover(|style| style.bg(look.color(token::BG_HOVER))))
                        .cursor_pointer()
                        .child(label.clone())
                        .on_click(cx.listener(move |this, _, _, cx| this.pick_effort(value.clone(), cx))),
                    Role::MenuItemCheckBox,
                    label,
                )
            };
            div()
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_1))
                .px(look.length(token::SPACE_3))
                .pt(look.length(token::SPACE_3))
                .pb(look.length(token::SPACE_2))
                .border_t(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .child(div().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_SUBTLE)).child("Effort"))
                .child(
                    labelled(
                        div()
                            .id("tune-effort")
                            .flex()
                            .when(review, |steps| steps.flex_wrap())
                            .gap(look.length(token::SPACE_1))
                            .child(step("effort-auto".into(), "Auto".into(), chosen.is_none(), None, cx))
                            .children(steps.iter().map(|effort| {
                                step(SharedString::from(format!("effort-{effort}")), effort.clone().into(), chosen.as_ref() == Some(effort), Some(effort.clone()), cx)
                            })),
                        Role::Toolbar,
                        "Effort",
                    ),
                )
        });
        // With one harness it is the one chip, picked: the panel says what the check runs under.
        let harness_row = (!self.harnesses.is_empty() && self.runs_on.is_empty()).then(|| {
            let chosen = self.harness.clone().or_else(|| self.harnesses.first().cloned());
            let one = |harness: &String, cx: &Context<Self>| {
                let on = chosen.as_ref() == Some(harness);
                let value = Some(harness.clone());
                labelled(
                    div()
                        .id(SharedString::from(format!("harness-{harness}")))
                        .flex_none()
                        .flex()
                        .items_center()
                        .h(look.length(token::H_CONTROL_SM))
                        .px(look.length(token::SPACE_2))
                        .rounded(look.length(token::RADIUS_MD))
                        .text_size(look.length(token::TEXT_XS))
                        .text_color(if on { look.color(token::TEXT_ON_ACCENT) } else { look.color(token::FG_MUTED) })
                        .when(on, |step| step.bg(look.color(token::ACCENT)))
                        .when(!on, |step| step.hover(|style| style.bg(look.color(token::BG_HOVER))))
                        .cursor_pointer()
                        .child(SharedString::from(harness.clone()))
                        .on_click(cx.listener(move |this, _, _, cx| this.pick_harness(value.clone(), cx))),
                    Role::MenuItemCheckBox,
                    harness.clone(),
                )
            };
            div()
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_1))
                .px(look.length(token::SPACE_3))
                .pt(look.length(token::SPACE_2))
                .pb(look.length(token::SPACE_3))
                .border_b(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .child(div().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_SUBTLE)).child("Harness"))
                .child(labelled(div().id("tune-harness").flex().gap(look.length(token::SPACE_1)).children(self.harnesses.iter().map(|harness| one(harness, cx))), Role::Toolbar, "Harness"))
        });
        let two = !self.runs_on.is_empty();
        // The left column: each harness a row, the one picked ticked; one not installed greyed, with Install.
        let harness_column = two.then(|| {
            let viewing = self.viewing.clone();
            let keys_here = self.on_harnesses;
            let rows = self.runs_on.iter().enumerate().map(|(at, one)| {
                let name = one.name.clone();
                let on = viewing.as_ref() == Some(&name);
                let installed = one.installed;
                let install = (!installed).then(|| {
                    let harness = name.clone();
                    labelled(
                        div()
                            .id(SharedString::from(format!("install-{name}")))
                            .flex_none()
                            .flex()
                            .items_center()
                            .h(look.length(token::H_CONTROL_SM))
                            .px(look.length(token::SPACE_2))
                            .rounded(look.length(token::RADIUS_MD))
                            .text_size(look.length(token::TEXT_XS))
                            .text_color(look.color(token::ACCENT))
                            .bg(look.color(token::ACCENT_FAINT))
                            .hover(|style| style.bg(look.color(token::ACCENT_MUTED)))
                            .cursor_pointer()
                            .child("Install")
                            .tooltip(tip(format!("Install {name} and sign it in")))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.ask_install(harness.clone(), cx);
                            })),
                        Role::Button,
                        format!("Install {name}"),
                    )
                });
                labelled(
                    div()
                        .id(SharedString::from(format!("tune-harness-{at}")))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(look.length(token::SPACE_2))
                        .h(look.length(token::H_CONTROL_LG))
                        .px(look.length(token::SPACE_3))
                        .rounded(look.length(token::RADIUS_MD))
                        .text_size(look.length(token::TEXT_SM))
                        .text_color(if installed { look.color(token::FG_DEFAULT) } else { look.color(token::FG_SUBTLE) })
                        .when(on, |row| row.bg(if keys_here { look.color(token::ACCENT_FAINT) } else { look.color(token::BG_HOVER) }))
                        .when(!on, |row| row.hover(|style| style.bg(look.color(token::BG_HOVER))))
                        .cursor_pointer()
                        .child(div().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(SharedString::from(name.clone())))
                        .children(install)
                        .when(installed && on, |row| row.child(svg().flex_none().path(icon_path("check")).size(look.length(token::SPACE_4)).text_color(look.color(token::ACCENT))))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.on_harnesses = true;
                            this.view_harness(at, cx);
                        })),
                    Role::MenuItemCheckBox,
                    if installed { name.clone() } else { format!("{name}, not installed") },
                )
            });
            div()
                .flex_none()
                .w(look.length(token::SPACE_12) * 4.5)
                .flex()
                .flex_col()
                .pr(look.length(token::SPACE_1))
                .mr(look.length(token::SPACE_1))
                .border_r(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .child(div().px(look.length(token::SPACE_3)).py(look.length(token::SPACE_1)).text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_SUBTLE)).child("Agent"))
                .child(labelled(div().id("tune-harnesses").flex().flex_col().children(rows), Role::Menu, "Agent"))
        });
        // Over a harness not installed, the right column says so, and offers the install again.
        let not_installed = self.viewed().filter(|one| !one.installed).map(|one| {
            let harness = one.name.clone();
            let said = format!("{} is not installed", one.name);
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(look.length(token::SPACE_2))
                .px(look.length(token::SPACE_3))
                .py(look.length(token::SPACE_2))
                .mb(look.length(token::SPACE_1))
                .border_b(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .child(labelled(div().id("tune-not-installed").text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_MUTED)).child(said.clone()), Role::Label, said))
                .child(labelled(
                    div()
                        .id("tune-install")
                        .flex_none()
                        .flex()
                        .items_center()
                        .h(look.length(token::H_CONTROL_SM))
                        .px(look.length(token::SPACE_2))
                        .rounded(look.length(token::RADIUS_MD))
                        .text_size(look.length(token::TEXT_XS))
                        .text_color(look.color(token::TEXT_ON_ACCENT))
                        .bg(look.color(token::ACCENT))
                        .hover(|style| style.bg(look.color(token::ACCENT_HOVER)))
                        .cursor_pointer()
                        .child("Install")
                        .tooltip(tip(format!("Install {harness} and sign it in")))
                        .on_click(cx.listener(move |this, _, _, cx| this.ask_install(harness.clone(), cx))),
                    Role::Button,
                    "Install",
                ))
        });
        let below = self.anchor == Anchor::TopLeft;
        deferred(
            anchored().position(self.at).anchor(self.anchor).snap_to_window_with_margin(look.length(token::SPACE_1)).child(labelled(
                div()
                    .id("tune")
                    .track_focus(&self.focus)
                    .capture_key_down(cx.listener(Self::on_key))
                    .on_mouse_down_out(cx.listener(|_, _, _, cx| cx.emit(DismissEvent)))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .occlude()
                    .when(!below, |panel| panel.mb(look.length(token::SPACE_2)))
                    .when(below, |panel| panel.mt(look.length(token::SPACE_1)))
                    .w(look.length(token::SPACE_12) * if two { 10.5 } else if review { 7.5 } else { 6. })
                    .flex()
                    .when(!two, |panel| panel.flex_col())
                    .p(look.length(token::SPACE_1))
                    .rounded(look.length(token::RADIUS_LG))
                    .border(look.length(token::BORDER_WIDTH))
                    .border_color(look.color(token::BORDER_SUBTLE))
                    .bg(look.color(token::BG_OVERLAY))
                    .shadow(look.shadows(token::SHADOW_OVERLAY))
                    .font_weight(FontWeight(look.number(token::WEIGHT_BODY)))
                    .children(harness_row)
                    .children(harness_column)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .children(not_installed)
                            .child(labelled(div().id("tune-models").flex().flex_col().children(rows), Role::Menu, "Model"))
                            .children(effort_row),
                    ),
                Role::Dialog,
                "Model and effort",
            )),
        )
        .with_priority(self.priority)
    }
}

/// A model as the picker names it: the harness's own label, or the alias where it gave none.
pub(crate) fn display_of(model: &OfferedModel) -> String {
    if model.display.is_empty() { model.name.clone() } else { model.display.clone() }
}

/// What the trigger says for a model and effort (`Model <name>, effort <level or auto>`).
pub(crate) fn trigger_name(models: Option<&[OfferedModel]>, default: &str, model: Option<&str>, effort: Option<&str>) -> (String, String) {
    let name = model.unwrap_or(default);
    let shown = models.and_then(|models| models.iter().find(|one| one.name == name)).map_or_else(|| name.to_string(), display_of);
    let said = format!("Model {shown}, effort {}", effort.unwrap_or("auto"));
    (shown, said)
}

/// The model a harness runs where a Job names none: the Session model where this harness offers it, else the first it has switched on.
/// **Offered, not "is the default harness"**: the default harness may be one the Session model is not a name of.
fn default_of(one: &HarnessChoice, session: &str) -> String {
    let offers = |name: &str| one.models.iter().any(|model| model.name == name);
    match one.default && (one.models.is_empty() || offers(session)) {
        true => session.to_string(),
        false => one.models.iter().find(|model| model.on).map_or_else(String::new, |model| model.name.clone()),
    }
}

/// What the composer's one button says for a harness, model and effort: `<agent> · Sonnet 5.5` on its face, and
/// `<agent>, model Sonnet 5.5, effort low` as its name. The model's name and default are the harness's own.
pub(crate) fn agent_trigger(runs_on: &[HarnessChoice], harness: Option<&str>, fallback: (Option<&[OfferedModel]>, &str), model: Option<&str>, effort: Option<&str>) -> (String, String) {
    let one = harness.and_then(|name| runs_on.iter().find(|one| one.name == name)).or_else(|| runs_on.iter().find(|one| one.default));
    let Some(one) = one else { return trigger_name(fallback.0, fallback.1, model, effort) };
    let default = default_of(one, fallback.1);
    // Fleet hands a harness only a model it offers (`model_for`), so a model left from another harness gives way to this one's own.
    let model = model.filter(|name| one.models.is_empty() || one.models.iter().any(|offered| offered.name == *name));
    let (shown, _) = trigger_name(Some(one.models.as_slice()), &default, model, effort);
    (format!("{} \u{b7} {shown}", one.name), format!("{}, model {shown}, effort {}", one.name, effort.unwrap_or("auto")))
}

/// The models and default for a harness, from the agent CLIs a Job may run on, for the effort meter beside a trigger.
pub(crate) fn models_of<'a>(runs_on: &'a [HarnessChoice], harness: Option<&str>, fallback: (Option<&'a [OfferedModel]>, &'a str)) -> (Option<&'a [OfferedModel]>, String) {
    match harness.and_then(|name| runs_on.iter().find(|one| one.name == name)).or_else(|| runs_on.iter().find(|one| one.default)) {
        Some(one) => (Some(one.models.as_slice()), default_of(one, fallback.1)),
        None => (fallback.0, fallback.1.to_string()),
    }
}

/// Where the effort sits among a model's steps: its place, or `None` for Auto.
pub(crate) fn effort_place(models: Option<&[OfferedModel]>, default: &str, model: Option<&str>, effort: Option<&str>) -> (usize, Option<usize>) {
    let steps = models.map_or(&[][..], |models| efforts_of(models, model, default));
    let at = effort.and_then(|effort| steps.iter().position(|one| one == effort));
    (steps.len(), at)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offered(name: &str, on: bool) -> OfferedModel {
        OfferedModel { name: name.into(), display: String::new(), version: String::new(), description: String::new(), efforts: Vec::new(), on }
    }

    fn choice(name: &str, default: bool, models: &[&str]) -> HarnessChoice {
        HarnessChoice { name: name.into(), installed: true, default, models: models.iter().map(|model| offered(model, true)).collect(), read: Default::default() }
    }

    #[test]
    fn a_default_harness_that_does_not_offer_the_session_model_shows_its_own_first_model() {
        // The default harness is the second one here, and "sonnet" is the Session model of the first.
        let runs_on = [choice("first", false, &["sonnet", "opus"]), choice("second", true, &["gpt-6-luna", "gpt-5.6-luna"])];
        let (shown, said) = agent_trigger(&runs_on, None, (None, "sonnet"), None, None);
        assert_eq!(shown, "second \u{b7} gpt-6-luna");
        assert_eq!(said, "second, model gpt-6-luna, effort auto");
        let (_, default) = models_of(&runs_on, None, (None, "sonnet"));
        assert_eq!(default, "gpt-6-luna");

        // A Job that names a model keeps it, and a default harness that offers the Session model still shows it.
        assert_eq!(agent_trigger(&runs_on, None, (None, "sonnet"), Some("gpt-5.6-luna"), None).0, "second \u{b7} gpt-5.6-luna");
        let runs_on = [choice("first", true, &["sonnet", "opus"]), choice("second", false, &["gpt-6-luna"])];
        assert_eq!(agent_trigger(&runs_on, None, (None, "opus"), None, None).0, "first \u{b7} opus");
    }

    #[test]
    fn a_job_moved_to_a_harness_that_does_not_offer_its_model_shows_that_harness_s_own() {
        // The Job kept "opus" from the default harness; Fleet starts "second" without it, so "second" runs its own default.
        let runs_on = [choice("first", true, &["sonnet", "opus"]), choice("second", false, &["gpt-6-luna", "gpt-5.6-luna"])];
        let (shown, said) = agent_trigger(&runs_on, Some("second"), (None, "opus"), Some("opus"), Some("high"));
        assert_eq!(shown, "second \u{b7} gpt-6-luna");
        assert_eq!(said, "second, model gpt-6-luna, effort high");
        // A model the harness offers is still shown.
        assert_eq!(agent_trigger(&runs_on, Some("second"), (None, "opus"), Some("gpt-5.6-luna"), None).0, "second \u{b7} gpt-5.6-luna");
    }
}
