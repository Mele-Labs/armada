use gpui::{div, svg, prelude::*, Context, Div, MouseButton, Role, ScrollHandle, Window};
use gpui_component::{button::{Button, ButtonVariants}, input::Input, switch::Switch, Disableable};

use super::{label_root, labelled, navigation, words, Onboarding, Route};

const STEPS: [(Route, &str, &str, &str); 4] = [
    (Route::Repositories, "setup.create", "setup.create_subtitle", "setup.create_title"),
    (Route::Discovery, "setup.discover", "setup.discover_subtitle", "setup.discover_title"),
    (Route::SetupSitting, "setup.sitting", "setup.sitting_subtitle", "setup.sitting_title"),
    (Route::FirstVoyage, "setup.first_voyage", "onboarding.request_example", "setup.first_voyage_title"),
];

impl Onboarding {
    pub(super) fn setup_step(&self) -> Option<usize> {
        STEPS.iter().position(|step| step.0 == *self.route.current())
    }

    pub(super) fn setup_shell(&self, step: usize, content: Div, scroll: ScrollHandle, window: &Window, cx: &mut Context<Self>) -> crate::labels::Labelled {
        let look = &self.look;
        let (_, label, _, heading) = STEPS[step];
        let project = self.project.read(cx).value();
        let project = project.trim();
        let heading = words::get(if step == 0 && project.is_empty() {
            "setup.create_fresh_title"
        } else if step == 3 && project.is_empty() {
            "setup.first_voyage_unnamed"
        } else {
            heading
        }).replace("{project}", project);
        let quiet = look.color("on-surface-variant");
        let border = look.color("outline-variant");
        let hairline = look.length("hairline");
        let stepper = self.onboarding_stepper(step, cx);
        let reduced_motion = cx.reduce_motion();
        let motion_label = words::get(if reduced_motion { "setup.motion_on" } else { "setup.motion_off" });
        let command_held = window.modifiers().platform;
        let compact_header = window.viewport_size().width - self.setup_width(window) < look.length("setup-check-breakpoint");
        let (status_label, status_fill, status_text, status_dot) = if self.furthest_setup_step >= 2 && self.setup_decisions_ready() {
            ("setup.ready_to_start", "success-container", "success", "success")
        } else {
            ("setup.in_progress", "warning-container", "on-warning-container", "warning")
        };
        let status_badge = |with_dot: bool| div().flex().items_center().gap(look.length("setup-decision-gap"))
            .font_family("Fragment Mono").py(look.length("caption-gap"))
            .px(look.length(if with_dot { "item-gap" } else { "rail-padding" }))
            .rounded(look.length("pill-radius")).bg(look.color(status_fill))
            .text_color(look.color(status_text)).text_size(look.length("label-text"))
            .when(with_dot, |badge| badge.child(div().size(look.length("status-dot"))
                .rounded(look.length("pill-radius")).bg(look.color(status_dot))))
            .child(words::get(status_label));
        let header = div().when(!compact_header, |bar| bar.h(look.length("setup-bar-height")))
            .when(compact_header, |bar| bar.flex_wrap().gap(look.length("item-gap")).py(look.length("item-gap")))
            .flex_shrink_0().w_full().flex().items_center()
            .justify_between().px(look.length("shell-padding"))
            .bg(look.color("surface-dim")).border_b(hairline).border_color(border)
            .child(div().flex().items_center().gap(look.length("item-gap"))
                .child(Button::new("onboarding.back").label("←").accessibility_label(words::get("onboarding.back"))
                    .child(navigation::key_hint(look, "⌘[", command_held && self.route.can_back()))
                    .disabled(!self.route.can_back()).on_click(cx.listener(|this, _, window, cx| this.back(window, cx))))
                .child(Button::new("onboarding.forward").label("→").accessibility_label(words::get("onboarding.forward"))
                    .child(navigation::key_hint(look, "⌘]", command_held && self.route.can_forward()))
                    .disabled(!self.route.can_forward()).on_click(cx.listener(|this, _, window, cx| this.forward(window, cx))))
                .child(div().font_family("Fragment Mono").text_size(look.length("label-text")).text_color(quiet)
                    .child(format!("{}. {}", step + 1, if step == 0 && !project.is_empty() {
                        format!("{} {project}", words::get("setup.create_short"))
                    } else {
                        words::get(label).to_owned()
                    }))))
            .child(div().flex().flex_wrap().items_center().gap(look.length("item-gap"))
                .child(Button::new("setup.motion")
                    .ghost().rounded(look.length("post-radius")).bg(look.color("surface-container"))
                    .border(hairline).border_color(border).accessibility_label(motion_label)
                    .child(div().flex().items_center().gap(look.length("setup-decision-gap"))
                        .font_family("Fragment Mono").text_size(look.length("label-text")).text_color(quiet)
                        .child(svg().path(crate::assets::icon_path("orbit")).size(look.length("page-glyph-size")).text_color(quiet))
                        .child(motion_label))
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.set_reduce_motion(!reduced_motion);
                        cx.notify();
                    })))
                .child(status_badge(true)));
        let title = labelled(div().id("setup.heading").when(compact_header, |title| title.w_full().min_w_0()).font_family("Voyage Label").font_weight(look.weight("setup-heading-weight")).text_size(look.length("header-padding"))
            .line_height(look.length("setup-heading-line")).child(heading.clone()), Role::Heading, heading);
        let body = div().id("setup-content").flex_1().min_w_0().h_full()
            .overflow_y_scroll().track_scroll(&scroll).p(look.length("header-padding")).max_w(look.length("setup-content-width"))
            .flex().flex_col().gap(look.length("card-padding"))
            .when(step != 1, |body| body.child(div().flex().flex_col().gap(look.length("caption-gap"))
                .child(div().flex().flex_wrap().items_center().justify_between().child(div().font_family("Fragment Mono").text_size(look.length("label-text")).text_color(look.color("secondary"))
                    .child(format!("{} {} {} {} · {}", words::get("kickoff.step"), step + 1,
                        words::get("setup.of"), STEPS.len(), words::get(if step == 3 { "setup.start_first_voyage" } else { label })).to_uppercase()))
                    .when(step == 3, |row| row.child(status_badge(false))))
                .child(div().flex().flex_wrap().items_center().justify_between().gap(look.length("item-gap"))
                    .child(div().when(compact_header, |slot| slot.w_full().min_w_0()).child(title))
                    .when(step == 2, |row| row.child(div().min_w_0().max_w_full().font_family("Fragment Mono")
                        .text_size(look.length("label-text")).text_color(quiet).child(words::get("setup.answered_items")))))
                .when(step == 0, |heading| heading.child(div().text_color(quiet).child(words::get("setup.repo_intro"))))))
            .child(content);
        label_root(div().id("onboarding").relative().size_full().flex().flex_col()
            .font_family("Maritime Body").text_size(look.length("body-text"))
            .line_height(look.length("body-line")).bg(look.color("surface")).text_color(look.color("on-surface"))
            .track_focus(&self.focus).key_context(navigation::CONTEXT)
            .on_key_down(navigation::tab)
            .on_modifiers_changed(cx.listener(|_, _: &gpui::ModifiersChangedEvent, _, cx| cx.notify()))
            .on_action(cx.listener(|this, _: &navigation::Back, window, cx| this.back(window, cx)))
            .on_action(cx.listener(|this, _: &navigation::Forward, window, cx| this.forward(window, cx)))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::show_report_menu))
            .child(div().flex().flex_1().min_h_0()
                .children(self.home.clone())
                .when(self.home.is_none(), |shell| shell.child(self.setup_rail(step, window, cx))
                    .child(self.setup_splitter(window, cx)).child(self.setup_resize_tracker(cx)))
                .child(div().flex_1().min_w_0().flex().flex_col().child(header).child(stepper).child(body)))
            .children(self.toast(cx))
            .children(self.report_menu(cx)).children(self.report_preview(window, cx)))
    }

    fn onboarding_stepper(&self, step: usize, cx: &mut Context<Self>) -> Div {
        let look = &self.look;
        let steps = [
            (Route::Repositories, "setup.create"),
            (Route::Discovery, "setup.scan_manifests"),
            (Route::SetupSitting, "setup.sitting"),
            (Route::FirstVoyage, "setup.first_voyage"),
        ];
        div().flex().flex_wrap().gap(look.length("item-gap"))
            .px(look.length("header-padding")).py(look.length("item-gap"))
            .bg(look.color("surface-container-low")).border_b(look.length("hairline"))
            .border_color(look.color("outline-variant"))
            .children(steps.into_iter().enumerate().map(|(index, (route, key))| {
                let active = index == step;
                let enabled = index <= self.furthest_setup_step || (index + 1 == STEPS.len() && self.workspace_entered);
                let button = Button::new(("setup.horizontal-step", index)).ghost().rounded(look.length("post-radius"))
                    .bg(look.color(if active { "surface-container" } else { "surface-container-low" }))
                    .border(look.length("hairline")).border_color(look.color(if active { "primary" } else { "outline-variant" }))
                    .disabled(!enabled).accessibility_label(words::get(key))
                    .child(div().flex().items_center().gap(look.length("item-gap"))
                        .child(div().size(look.length("card-padding")).rounded(look.length("pill-radius"))
                            .flex().items_center().justify_center().font_family("Fragment Mono")
                            .bg(look.color(if active { "primary" } else { "surface-container-highest" }))
                            .text_color(look.color(if active { "on-primary" } else { "on-surface" }))
                            .child((index + 1).to_string()))
                        .child(words::get(key)))
                    .on_click(cx.listener(move |this, _, window, cx| this.go(route, window, cx)));
                labelled(div().id(("setup.horizontal-label", index)).child(button), Role::Button, words::get(key))
            }))
    }

    fn setup_width(&self, window: &Window) -> gpui::Pixels {
        let viewport = window.viewport_size().width;
        armada_mac_ui::rail::clamp(self.setup_rail_width.unwrap_or(viewport / 4.), viewport, &self.look)
    }

    pub(super) fn setup_splitter(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        labelled(armada_mac_ui::rail::splitter(&self.look, "setup.rail.resize", &self.setup_rail_focus, window, self.setup_rail_drag.is_some(),
            cx.listener(|this, event: &gpui::MouseDownEvent, window, cx| {
                this.setup_rail_focus.focus(window, cx);
                this.setup_rail_drag = Some(armada_mac_ui::rail::Resize::new(event.position.x, this.setup_width(window)));
                cx.notify();
            }),
            {
                let adjust = cx.listener(|this, adjustment: &armada_mac_ui::rail::Adjustment, window, cx| {
                    use armada_mac_ui::rail::Adjustment;
                    let width = match *adjustment {
                        Adjustment::Nudge(delta) => this.setup_width(window) + delta,
                        Adjustment::Cancel => this.setup_rail_drag.take()
                            .map_or_else(|| this.setup_width(window), |drag| drag.initial_width()),
                    };
                    this.setup_rail_width = Some(armada_mac_ui::rail::clamp(
                        width, window.viewport_size().width, &this.look,
                    ));
                    cx.notify();
                });
                move |delta, window, cx| adjust(&delta, window, cx)
            }), Role::Splitter, words::get("module.resize"))
    }

    pub(super) fn setup_resize_tracker(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        armada_mac_ui::rail::track(self.setup_rail_drag.is_some(), cx.listener(|this, event: &gpui::MouseMoveEvent, window, cx| {
            if let Some(drag) = this.setup_rail_drag {
                if event.pressed_button == Some(MouseButton::Left) {
                    let width = drag.width(event.position.x, window.viewport_size().width, &this.look);
                    if Some(width) != this.setup_rail_width {
                        this.setup_rail_width = Some(width);
                        cx.notify();
                    }
                } else {
                    this.setup_rail_drag = None;
                    cx.notify();
                }
            }
        }), cx.listener(|this, _, _, cx| {
            if this.setup_rail_drag.take().is_some() {
                cx.notify();
            }
        })).into_any_element()
    }

    pub(super) fn setup_rail(&self, step: usize, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = &self.look;
        let quiet = look.color("on-surface-variant");
        let border = look.color("outline-variant");
        let hairline = look.length("hairline");
        let caption = |key| div().text_size(look.length("label-text"))
            .line_height(look.length("setup-label-line")).text_color(quiet)
            .font_family("Voyage Label").font_weight(look.weight("title-weight")).child(words::get(key));
        let body = |key| div().text_size(look.length("small-text"))
            .line_height(look.length("setup-rail-body-line")).text_color(quiet).child(words::get(key));
        let project = self.project.read(cx).value();
        let project = project.trim();
        let steps = STEPS.iter().map(|&(route, name, detail, _)| (route, name, detail));
        let navigation = div().flex().flex_col().gap(look.length("item-gap"))
            .children(steps.enumerate().map(|(index, (route, name, detail))| {
                let active = step == index;
                let available = index <= self.furthest_setup_step || (index + 1 == STEPS.len() && self.workspace_entered);
                let label = words::get(name);
                let badge = div().size(look.length("card-padding")).flex_shrink_0()
                    .flex().justify_center().items_center().rounded(look.length("pill-radius"))
                    .bg(look.color(if active { "primary" } else { "surface-container-highest" }))
                    .text_color(look.color(if active { "on-primary" } else { "on-surface" }))
                    .font_family("Fragment Mono").text_size(look.length("label-text"))
                    .child((index + 1).to_string());
                let details = div().flex().flex_col().min_w_0().flex_1()
                    .child(div().font_family("Voyage Label").font_weight(look.weight("title-weight"))
                        .text_size(look.length("body-text")).line_height(look.length("body-line"))
                        .text_color(look.color("on-surface")).truncate().child(label))
                    .child(if index == 0 && !self.repository_examples {
                        div().truncate().text_size(look.length("small-text")).text_color(quiet)
                            .child(if self.repositories.is_empty() {
                                words::get("repos.empty_short").to_owned()
                            } else {
                                self.repositories.iter().map(|repo| repo.name.as_str()).collect::<Vec<_>>().join(", ")
                            })
                    } else {
                        body(detail).truncate()
                    });
                let row = div().w_full().flex().items_start().gap(look.length("setup-rail-inset"))
                    .px(look.length("setup-rail-inset")).child(badge).child(details);
                let fill = if active { "surface-container" } else { "surface-container-low" };
                let edge = if active { look.color("primary").opacity(0.6) } else { border };
                let button = Button::new(("setup.step", index)).ghost().w_full()
                        .h(look.length("setup-step-height")).p_0()
                        .rounded(look.length("post-radius")).bg(look.color(fill))
                        .border(hairline).border_color(edge).disabled(!available)
                        .accessibility_label(label).child(row)
                        .on_click(cx.listener(move |this, _, window, cx| this.go(route, window, cx)));
                labelled(div().id(("setup.step-label", index)).w_full()
                    .child(armada_mac_ui::interaction::hover_feedback(look, format!("setup.step:{index}"), available, button)),
                    Role::Button, label)
            }));
        let settings_label = words::get("setup.project_settings");
        let settings = div().flex().flex_col().gap(look.length("item-gap"))
            .pt(look.length("rail-padding")).border_t(hairline).border_color(border.opacity(0.6))
            .child(caption("setup.way_of_working"))
            .child(labelled(div().id("setup.settings-label").w_full()
                .child(Button::new("setup.project-settings").ghost().w_full().p_0()
                    .h(look.length("setup-settings-height")).bg(look.color("surface-container-low"))
                    .border(hairline).border_color(border).rounded(look.length("post-radius"))
                    .accessibility_label(settings_label)
                    .child(div().w_full().flex().items_center().justify_between().px(look.length("rail-padding"))
                        .child(div().flex().items_center().gap(look.length("item-gap"))
                            .child(svg().path(crate::assets::icon_path("sliders-horizontal"))
                                .size(look.length("setup-icon-size")).text_color(look.color("secondary")))
                            .child(div().font_family("Voyage Label").text_size(look.length("small-text"))
                                .font_weight(look.weight("title-weight")).text_color(look.color("on-surface"))
                                .child(settings_label)))
                        .child(div().font_family("Fragment Mono").text_color(look.color("secondary"))
                            .text_size(look.length("label-text")).child(words::get("setup.open_settings"))))
                    .on_click(cx.listener(|this, _, window, cx| this.go(Route::ProjectSettings, window, cx)))),
                Role::Button, settings_label));
        use armada_mac_home::rail_footer::{self, Action, Appearance};
        let footer = rail_footer::render(
            Appearance {
                look, width: self.setup_width(window),
                available: self.update_status.available(self.update_channel),
                includes_fleet: self.update_status.includes_fleet(self.update_channel),
                show_menu: true,
            },
            &self.setup_footer, words::get, |element, role, name| labelled(element, role, name).into_any_element(),
            |window, cx, role, name| cx.try_global::<crate::labels::LabelBook>()?
                .find(window.window_handle().window_id(), role, name).map(|item| item.bounds),
            |this| &mut this.setup_footer,
            |this, action, window, cx| match action {
                Action::ApplyUpdate => this.apply_rail_update(cx),
                Action::Updates => this.go(Route::Updates, window, cx),
                Action::Settings => this.go(Route::ProjectSettings, window, cx),
            },
            cx,
        );
        div().id("setup.rail").w(self.setup_width(window)).flex_shrink_0().h_full()
            .overflow_y_scroll().bg(look.color("surface-dim"))
            .p(look.length("rail-padding")).pb(look.length("rail-padding") - look.length("caption-gap"))
            .flex().flex_col().justify_between().gap(look.length("card-padding"))
            .child(div().p(look.length("card-padding") - look.length("rail-padding"))
                .flex().flex_col().gap(look.length("card-padding"))
                .child(div().flex().flex_col().gap(look.length("caption-gap"))
                    .child(caption("setup.flow"))
                    .child(div().text_size(look.length("small-text")).line_height(look.length("setup-rail-body-line"))
                        .text_color(quiet).child(if project.is_empty() { words::get("setup.flow_fresh").to_owned() }
                            else { format!("{} {project}.", words::get("setup.flow_summary")) })))
                .child(navigation).child(settings))
            .child(footer)
    }

    pub(super) fn setup_repositories(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let look = &self.look;
        let columns = if window.viewport_size().width >= look.length("setup-check-breakpoint") { 2 } else { 1 };
        let wide = window.viewport_size().width >= look.length("setup-repo-breakpoint");
        let checks = ["onboarding.manifests", "onboarding.catalogs", "onboarding.landing", "onboarding.signals", "setup.crew"];
        let quiet = look.color("on-surface-variant");
        let row = || div().flex().when(!wide, |row| row.flex_col()).gap(look.length("panel-gap"));
        let card = || self.card().when(wide, |card| card.flex_1()).min_w_0().p(look.length("setup-project-padding"));
        div().flex().flex_col().gap(look.length("card-padding"))
            .child(row()
                .child(card().child(div().font_weight(look.weight("title-weight")).child(words::get("onboarding.project_name")))
                    .child(labelled(div().id("setup.project-name").w_full().child(Input::new(&self.project)), Role::TextInput,
                        words::get("onboarding.project_name"))))
                .child(card().flex_row().items_center().justify_between()
                    .child(div().flex().flex_col().gap(look.length("caption-gap"))
                        .child(div().flex().items_center().gap(look.length("item-gap"))
                            .child(div().font_weight(look.weight("title-weight")).child(words::get("setup.rollout")))
                            .child(div().px(look.length("item-gap")).rounded(look.length("pill-radius"))
                                .bg(look.color("warning-container")).text_color(look.color("on-warning-container"))
                                .text_size(look.length("label-text")).child(words::get("setup.default_off"))))
                        .child(div().text_color(quiet).text_size(look.length("small-text")).child(words::get("setup.rollout_detail"))))
                    .child(Switch::new("setup.rollout").checked(self.rollout).color(look.color("primary"))
                        .accessibility_label(words::get("setup.rollout"))
                        .on_change(cx.listener(|this, checked: &bool, _, cx| {
                            this.rollout = *checked;
                            cx.notify();
                        })))))
            .child(self.card().child(self.repository_cards(if wide { 3 } else { 1 }, cx))
                .child(div().border_t(look.length("hairline")).border_color(look.color("outline-variant"))
                    .pt(look.length("rail-padding")).flex().flex_col().gap(look.length("item-gap"))
                    .child(div().font_weight(look.weight("title-weight")).child(words::get("onboarding.quartermaster")))
                    .child(div().flex().flex_col().gap(look.length("caption-gap"))
                        .children(checks.chunks(columns).enumerate().map(|(row_index, items)| {
                            div().flex().gap(look.length("item-gap")).children(items.iter().copied().enumerate()
                                .map(|(column, item)| {
                                    let index = row_index * columns + column;
                                    let checked = self.checklist[index];
                                    let indicator = crate::chartroom::check_indicator(look, checked);
                                    let change = cx.listener(move |this, state: &gpui_base::CheckboxState, _, cx| {
                                        this.checklist[index] = *state == gpui_base::CheckboxState::Checked;
                                        cx.notify();
                                    });
                                    div().flex_1().min_w_0().child(labelled(div().id(("setup.check-label", index)).child(
                                        gpui_base::Checkbox::new(("setup.check", index))
                                            .checked(checked).accessibility_label(words::get(item))
                                            .cursor_pointer().h(look.length("setup-check-row")).w_full()
                                            .flex().items_center().gap(look.length("item-gap"))
                                            .text_size(look.length("small-text")).child(indicator).child(words::get(item))
                                            .on_change(move |state, _, window, cx| change(&state, window, cx))),
                                        Role::CheckBox, words::get(item)))
                                }))
                    })))))
            .child(div().flex().items_center().justify_end().gap(look.length("item-gap"))
                .when(self.repositories.is_empty(), |row| row.child(div().flex_1().font_family("Fragment Mono")
                    .text_size(look.length("label-text")).text_color(look.color("warning"))
                    .child(words::get("setup.repository_required"))))
                .child(self.action("onboarding.start", !self.project.read(cx).value().trim().is_empty() && !self.repositories.is_empty() && self.repository_editor.is_none(), true, cx, Self::start)))
    }
}
