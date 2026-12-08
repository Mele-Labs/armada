use gpui::{div, svg, prelude::*, Context, Div, MouseButton, Role, ScrollHandle, Window};
use gpui_component::{button::{Button, ButtonVariants}, input::Input, switch::Switch, Disableable};

use super::{label_root, labelled, navigation, words, Onboarding, Route};

const STEPS: [(Route, &str, &str, &str); 3] = [
    (Route::Repositories, "setup.create", "setup.create_subtitle", "setup.create_title"),
    (Route::Discovery, "setup.discover", "setup.discover_subtitle", "setup.discover_title"),
    (Route::SetupSitting, "setup.sitting", "setup.sitting_subtitle", "setup.sitting_title"),
];

impl Onboarding {
    pub(super) fn setup_step(&self) -> Option<usize> {
        STEPS.iter().position(|step| step.0 == *self.route.current())
    }

    pub(super) fn setup_shell(&self, step: usize, content: Div, scroll: ScrollHandle, window: &Window, cx: &mut Context<Self>) -> crate::labels::Labelled {
        let look = &self.look;
        let (_, label, _, heading) = STEPS[step];
        let quiet = look.color("on-surface-variant");
        let border = look.color("outline-variant");
        let hairline = look.length("hairline");
        let rail = self.setup_rail(step, window, cx);
        let reduced_motion = cx.reduce_motion();
        let header = div().h(look.length("setup-bar-height")).flex_shrink_0().w_full().flex().items_center()
            .justify_between().px(look.length("sitting-padding"))
            .bg(look.color("surface-dim")).border_b(hairline).border_color(border)
            .child(div().flex().items_center().gap(look.length("rail-padding"))
                .child(div().font_weight(look.weight("title-weight"))
                    .child(format!("{} · {}", words::get("window.title"), self.project.read(cx).value())))
                .child(Button::new("onboarding.back").label(words::get("onboarding.back"))
                    .disabled(!self.route.can_back()).on_click(cx.listener(|this, _, window, cx| this.back(window, cx))))
                .child(Button::new("onboarding.forward").label(words::get("onboarding.forward"))
                    .disabled(!self.route.can_forward()).on_click(cx.listener(|this, _, window, cx| this.forward(window, cx))))
                .child(div().text_size(look.length("label-text")).text_color(quiet).child(words::get(label))))
            .child(div().flex().items_center().gap(look.length("item-gap"))
                .child(Button::new("setup.motion")
                    .label(words::get(if reduced_motion { "setup.motion_on" } else { "setup.motion_off" }))
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.set_reduce_motion(!reduced_motion);
                        cx.notify();
                    })))
                .child(div().px(look.length("item-gap")).py(look.length("caption-gap"))
                    .rounded(look.length("pill-radius")).bg(look.color("warning-container"))
                    .text_color(look.color("on-warning-container")).text_size(look.length("label-text"))
                    .child(words::get("setup.in_progress"))));
        let title = labelled(div().id("setup.heading").font_weight(look.weight("setup-heading-weight")).text_size(look.length("header-padding"))
            .line_height(look.length("setup-heading-line")).child(words::get(heading)), Role::Heading, words::get(heading));
        let body = div().id("setup-content").flex_1().min_w_0().h_full()
            .overflow_y_scroll().track_scroll(&scroll).p(look.length("header-padding")).max_w(look.length("setup-content-width"))
            .flex().flex_col().gap(look.length("card-padding"))
            .child(div().flex().flex_col().gap(look.length("caption-gap"))
                .child(div().text_size(look.length("label-text")).text_color(look.color("secondary"))
                    .child(format!("{} · {}", step + 1, words::get(label))))
                .child(title))
            .child(content);
        label_root(div().id("onboarding").relative().size_full().flex().flex_col()
            .font_family("Maritime Body").text_size(look.length("body-text"))
            .line_height(look.length("body-line")).bg(look.color("surface")).text_color(look.color("on-surface"))
            .track_focus(&self.focus).key_context(navigation::CONTEXT)
            .on_action(cx.listener(|this, _: &navigation::Back, window, cx| this.back(window, cx)))
            .on_action(cx.listener(|this, _: &navigation::Forward, window, cx| this.forward(window, cx)))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::show_report_menu))
            .child(header).child(div().flex().flex_1().min_h_0().child(rail).child(self.setup_splitter(cx)).child(self.setup_resize_tracker(cx)).child(body)).children(self.toast(cx))
            .children(self.report_menu(cx)).children(self.report_preview(cx)))
    }

    fn setup_width(&self, window: &Window) -> gpui::Pixels {
        let viewport = window.viewport_size().width;
        armada_mac_ui::rail::clamp(self.setup_rail_width.unwrap_or(viewport / 4.), viewport, &self.look)
    }

    pub(super) fn setup_splitter(&self, cx: &mut Context<Self>) -> impl IntoElement {
        labelled(armada_mac_ui::rail::splitter(&self.look, "setup.rail.resize", &self.setup_rail_focus, self.setup_rail_drag.is_some(),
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
        let steps = STEPS.iter().map(|&(route, name, detail, _)| (route, name, detail))
            .chain([(Route::Compose, "setup.first_voyage", "onboarding.request_example")]);
        let navigation = div().flex().flex_col().gap(look.length("item-gap"))
            .children(steps.enumerate().map(|(index, (route, name, detail))| {
                let active = step == index;
                let available = index <= self.furthest_setup_step || (index == STEPS.len() && self.home.is_some());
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
                        .text_color(look.color("on-surface")).child(label))
                    .child(body(detail));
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
        let decisions = div().flex().flex_col().gap(look.length("setup-decision-gap"))
            .p(look.length("rail-padding")).rounded(look.length("item-radius"))
            .bg(look.color("warning-container").opacity(0.25))
            .border(hairline).border_color(look.color("warning").opacity(0.4))
            .child(div().font_family("Fragment Mono").text_color(look.color("warning"))
                .text_size(look.length("label-text")).line_height(look.length("setup-label-line"))
                .child(words::get("setup.decisions")))
            .child(div().flex().flex_col().gap(look.length("caption-gap")).children(
                ["setup.decision_rollout", "setup.decision_words", "setup.decision_landing"].into_iter().map(body),
            ));
        let available = self.update_status.available(self.update_channel);
        let update = if available {
            let action = |key| Button::new(key).w_full().h(look.length("rail-update-action"))
                .px(look.length("item-gap")).accessibility_label(words::get(key))
                .child(div().text_size(look.length("label-text")).font_weight(look.weight("title-weight"))
                    .child(words::get(key)));
            let update = action("preview_update.update_now").primary()
                .bg(look.color("primary")).text_color(look.color("on-primary"))
                .on_click(cx.listener(|this, _, _, cx| this.apply_rail_update(cx)));
            let details = action("preview_update.details")
                .on_click(cx.listener(|this, _, window, cx| this.go(Route::Updates, window, cx)));
            crate::chartroom::ready_update_card(look, self.setup_width(window) < look.length("rail-update-stack"),
                words::get("home_blocks.restart"), words::get(if self.update_status.includes_fleet(self.update_channel) {
                    "home_blocks.restart_detail"
                } else {
                    "preview_update.rail_detail"
                }), update, labelled(div().id("setup.update-label").w_full().child(details),
                    Role::Button, words::get("preview_update.details"))).into_any_element()
        } else {
            let label = words::get("preview_update.title");
            let button = Button::new("setup.update").ghost().w_full().label(label)
                .on_click(cx.listener(|this, _, window, cx| this.go(Route::Updates, window, cx)));
            labelled(div().id("setup.update-label").w_full()
                .child(armada_mac_ui::interaction::hover_feedback(look, "setup.update", true, button)),
                Role::Button, label).into_any_element()
        };
        div().id("setup.rail").w(self.setup_width(window)).flex_shrink_0().h_full()
            .overflow_y_scroll().bg(look.color("surface-dim")).border_r(hairline).border_color(border)
            .p(look.length("card-padding")).flex().flex_col().justify_between().gap(look.length("card-padding"))
            .child(div().flex().flex_col().gap(look.length("card-padding"))
                .child(div().flex().flex_col().gap(look.length("caption-gap"))
                    .child(caption("setup.flow"))
                    .child(div().text_size(look.length("small-text")).line_height(look.length("setup-rail-body-line"))
                        .text_color(quiet).child(format!("{} {project}.", words::get("setup.flow_summary")))))
                .child(navigation).child(settings))
            .child(div().flex().flex_col().gap(look.length("item-gap"))
                .child(decisions)
                .child(update))
    }

    pub(super) fn setup_context(&self, messages: [&'static str; 3]) -> Div {
        let look = &self.look;
        div().flex().gap(look.length("rail-padding")).p(look.length("action-padding"))
            .bg(look.color("surface-container-low")).border(look.length("hairline"))
            .border_color(look.color("outline-variant")).rounded(look.length("item-radius"))
            .text_size(look.length("small-text"))
            .children(messages.into_iter().zip(["on-surface", "secondary", "warning"])
                .map(|(text, color)| div().flex_1().min_w_0().text_color(look.color(color)).child(words::get(text))))
    }

    pub(super) fn setup_repositories(&self, cx: &mut Context<Self>) -> Div {
        let look = &self.look;
        let quiet = look.color("on-surface-variant");
        let row = || div().flex().gap(look.length("panel-gap"));
        let card = || self.card().flex_1().min_w_0();
        div().flex().flex_col().gap(look.length("card-padding"))
            .child(self.setup_context(["setup.you_can", "setup.armada_does", "setup.holds"]))
            .child(row()
                .child(card().child(div().font_weight(look.weight("title-weight")).child(words::get("onboarding.project_name")))
                    .child(labelled(div().id("setup.project-name").w_full().child(Input::new(&self.project)), Role::TextInput,
                        words::get("onboarding.project_name"))))
                .child(card().flex_row().items_center().justify_between()
                    .child(div().flex().flex_col().gap(look.length("caption-gap"))
                        .child(div().font_weight(look.weight("title-weight")).child(words::get("setup.rollout")))
                        .child(div().text_color(quiet).text_size(look.length("small-text")).child(words::get("setup.rollout_detail"))))
                    .child(Switch::new("setup.rollout").checked(self.rollout).color(look.color("primary"))
                        .accessibility_label(words::get("setup.rollout"))
                        .on_change(cx.listener(|this, checked: &bool, _, cx| {
                            this.rollout = *checked;
                            cx.notify();
                        })))))
            .child(self.card().child(self.repository_cards(cx))
                .child(div().border_t(look.length("hairline")).border_color(look.color("outline-variant"))
                    .pt(look.length("rail-padding")).flex().flex_col().gap(look.length("item-gap"))
                    .child(div().font_weight(look.weight("title-weight")).child(words::get("onboarding.quartermaster")))
                    .child(row().children([
                        ["onboarding.manifests", "onboarding.landing", "setup.crew"],
                        ["onboarding.catalogs", "onboarding.signals", ""],
                    ].into_iter().enumerate().map(|(column, items)| {
                        div().flex_1().flex().flex_col().gap(look.length("caption-gap"))
                            .children(items.into_iter().enumerate().filter(|(_, item)| !item.is_empty())
                                .map(|(row, item)| {
                                    let index = row * 2 + column;
                                    let checked = self.checklist[index];
                                    let indicator = crate::chartroom::check_indicator(look, checked);
                                    let change = cx.listener(move |this, state: &gpui_base::CheckboxState, _, cx| {
                                        this.checklist[index] = *state == gpui_base::CheckboxState::Checked;
                                        cx.notify();
                                    });
                                    labelled(div().id(("setup.check-label", index)).child(
                                        gpui_base::Checkbox::new(("setup.check", index))
                                            .checked(checked).accessibility_label(words::get(item))
                                            .cursor_pointer().h(look.length("setup-check-row")).w_full()
                                            .flex().items_center().gap(look.length("item-gap"))
                                            .child(indicator).child(words::get(item))
                                            .on_change(move |state, _, window, cx| change(&state, window, cx))),
                                        Role::CheckBox, words::get(item))
                                }))
                    })))))
            .child(div().flex().justify_end().child(self.action("onboarding.start", !self.repositories.is_empty() && self.repository_editor.is_none(), true, cx, Self::start)))
    }
}
