//! Home editing gestures and keyboard controls operate on the same saved layout.

use gpui::{div, prelude::*, AnyElement, Context, Div, Entity, Focusable, FocusHandle, MouseButton, Pixels, Role, Window};
use gpui_component::{button::{Button, ButtonVariants}, input::{Input, InputEvent, InputState}};

use super::HomeFixture;
use armada_mac_ui::chartroom;

pub(super) struct Inspector {
    pub(super) id: String,
    text: Entity<InputState>,
    return_focus: Option<FocusHandle>,
    preview_title: String,
    original_layout: crate::Layout,
    _changes: gpui::Subscription,
    active: &'static str,
    pub(super) size: &'static str,
}

pub(super) struct Resize {
    id: String,
    start: gpui::Point<Pixels>,
    size: gpui::Size<Pixels>,
    width_changed: bool,
    height_changed: bool,
}

impl HomeFixture {
    pub(super) fn block_title(&self, id: &str) -> String {
        if let Some(inspector) = self.inspector.as_ref().filter(|inspector| inspector.id == id) {
            return inspector.preview_title.clone();
        }
        self.saved_block_title(id)
    }

    fn saved_block_title(&self, id: &str) -> String {
        self.layout.title(id).map_or_else(|| match id {
            "fixture.home.posts" => self.heading("home.posts"),
            "fixture.home.sitting" => self.heading("home.next-sitting"),
            "fixture.home.progress" => self.word("home_blocks.progress").to_owned(),
            _ => self.word("home_blocks.budget").to_owned(),
        }, str::to_owned)
    }

    pub(super) fn save_layout(&self) {
        if let Some(path) = &self.layout_path {
            if let Err(why) = self.layout.save(path) {
                (self.host.layout_error)(why);
            }
        }
    }

    pub(super) fn inspect(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        let return_focus = self.inspector.as_ref().and_then(|inspector| inspector.return_focus.clone())
            .or_else(|| window.focused(cx));
        self.cancel_inspector();
        self.picker = None;
        let title = self.saved_block_title(&id);
        let text = cx.new(|cx| InputState::new(window, cx).default_value(title.clone()));
        self.focus.focus(window, cx);
        let changes = cx.subscribe_in(&text, window, |this, input, event: &InputEvent, _, cx| {
            let Some(inspector) = this.inspector.as_mut().filter(|_| matches!(event, InputEvent::Change))
                else { return };
            let value = input.read(cx).value();
            inspector.preview_title = if value.trim().is_empty() {
                (this.host.word)("inspector.untitled").to_owned()
            } else {
                value.to_string()
            };
            cx.notify();
        });
        let size = match self.layout.height(&id) {
            Some(height) if height < 240. => "inspector.small",
            Some(height) if height > 360. => "inspector.large",
            _ => "inspector.medium",
        };
        self.inspector = Some(Inspector {
            id, text, return_focus, preview_title: title, original_layout: self.layout.clone(),
            _changes: changes, active: "inspector.text", size,
        });
        cx.notify();
    }

    pub(super) fn inspect_next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let order = self.layout.order();
        if order.is_empty() {
            return;
        }
        let current = self.inspector.as_ref().and_then(|inspector| order.iter().position(|id| id == &inspector.id));
        let next = current.map_or(0, |index| (index + 1) % order.len());
        self.inspect(order[next].clone(), window, cx);
    }

    pub(super) fn block_resize_handle(&self, id: &str, group: String,
        size: std::rc::Rc<std::cell::Cell<gpui::Size<Pixels>>>, cx: &mut Context<Self>) -> impl IntoElement {
        let block = id.to_owned();
        let label = format!("{} {}", self.word("home_blocks.resize"), self.block_title(id));
        self.label(div().id("resize-block").absolute().bottom_0().right_0()
            .size(self.length("grid-gap")).flex().items_center().justify_center().cursor(gpui::CursorStyle::ResizeUpLeftDownRight)
            .opacity(0.).hover(|style| style.opacity(1.)).group_hover(group, |style| style.opacity(1.))
            .child(self.icon("grip-horizontal", "on-surface-variant"))
            .on_mouse_down(MouseButton::Left, cx.listener(move |this, event: &gpui::MouseDownEvent, _, cx| {
                this.block_resize = Some(Resize {
                    id: block.clone(), start: event.position, size: size.get(),
                    width_changed: false, height_changed: false,
                });
                cx.stop_propagation();
            })), Role::Splitter, label)
    }

    pub(super) fn drag_block_size(&mut self, position: gpui::Point<Pixels>, cx: &mut Context<Self>) {
        let min_width = self.length("rail-min-width");
        if let Some(resize) = &mut self.block_resize {
            let delta = position - resize.start;
            resize.width_changed |= delta.x != Pixels::ZERO;
            resize.height_changed |= delta.y != Pixels::ZERO;
            if resize.width_changed {
                self.layout.resize_width(&resize.id, f32::from((resize.size.width + delta.x).max(min_width)));
            }
            if resize.height_changed {
                self.layout.resize(&resize.id, f32::from(resize.size.height + delta.y));
            }
            cx.notify();
        }
    }

    pub(super) fn finish_resize(&mut self, cx: &mut Context<Self>) {
        let rail = self.rail_drag.take().is_some();
        if rail {
            self.layout.set_rail_width(f32::from(self.rail_width));
        }
        if self.block_resize.take().is_some() || rail {
            self.save_layout();
            cx.notify();
        }
    }

    pub(super) fn inspector_button(
        &self, id: &'static str, cx: &mut Context<Self>,
        press: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        let label = self.word(id);
        self.label(div().id(id).child(Button::new(id).label(label)
            .on_click(cx.listener(move |this, _, window, cx| press(this, window, cx)))), Role::Button, label).into_any_element()
    }

    pub(super) fn cancel_inspector(&mut self) {
        if let Some(inspector) = self.inspector.take() {
            self.layout = inspector.original_layout;
        }
    }

    pub(super) fn close_inspector(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(inspector) = self.inspector.take() else { return };
        self.layout = inspector.original_layout;
        self.restore_inspector_focus(inspector.return_focus, window, cx);
    }

    fn restore_inspector_focus(&self, focus: Option<FocusHandle>, window: &mut Window, cx: &mut Context<Self>) {
        focus.unwrap_or_else(|| self.focus.clone()).focus(window, cx);
        cx.notify();
    }

    fn inspector_action(
        &self, key: &'static str, icon: Option<&str>, selected: bool, tone: &'static str,
        cx: &mut Context<Self>, press: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        let name = self.word(key);
        let button = Button::new(key).ghost().h(self.length("inspector-action-height"))
            .px(self.length("item-radius")).accessibility_label(name)
            .text_color(self.color(tone))
            .when(selected, |button| button.bg(self.color(if key == "inspector.apply" {
                "primary"
            } else if key == "inspector.text" || key == "inspector.tokens" || key == "inspector.size" || key == "inspector.place" {
                "primary-container"
            } else {
                "surface-container-high"
            })))
            .child(div().flex().items_center().gap(self.length("nav-row-vertical"))
                .text_size(self.length("label-text"))
                .children(icon.map(|icon| self.icon(icon, tone))).child(name))
            .on_click(cx.listener(move |this, _, window, cx| press(this, window, cx)));
        self.label(div().id(key).child(button), Role::Button, name)
    }

    pub(super) fn inspector_panel(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let inspector = self.inspector.as_ref()?;
        let id = inspector.id.clone();
        let hidden = self.layout.hidden(&id);
        let tools = [
            ("inspector.text", "type"),
            ("inspector.tokens", "palette"),
            ("inspector.size", "maximize"),
            ("inspector.place", "move-right"),
        ].into_iter().map(|(key, glyph)| {
            self.inspector_action(key, Some(glyph), inspector.active == key,
                if inspector.active == key { "on-primary-container" } else { "on-surface-variant" }, cx,
                move |this, window, cx| {
                    if let Some(inspector) = &mut this.inspector {
                        inspector.active = key;
                        if key == "inspector.text" {
                            inspector.text.read(cx).focus_handle(cx).focus(window, cx);
                        }
                        cx.notify();
                    }
                })
        }).collect::<Vec<_>>();
        let divider = div().h(self.length("card-padding")).w(self.length("hairline"))
            .bg(self.color("outline-variant"));
        let report = |this: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
            this.navigate(super::Destination::Report, cx);
        };
        let bar = chartroom::inspector_toolbar(&self.look).id("inspector.toolbar").self_start()
            .children(tools).child(divider)
            .child(self.inspector_action(if hidden { "inspector.hidden" } else { "inspector.visible" },
                Some(if hidden { "eye-off" } else { "eye" }), false, "on-surface-variant", cx, |this, _, cx| {
                    if let Some(inspector) = &this.inspector {
                        this.layout.toggle_visibility(&inspector.id);
                        cx.notify();
                    }
                }))
            .when(self.workspace, |bar| bar.child(
                self.inspector_action("inspector.report", Some("flag"), false, "error", cx, report)));
        let row = |key, body: Div| div().flex().items_center().gap(self.length("rail-padding"))
            .child(div().w(gpui::relative(0.23)).flex_none().text_size(self.length("label-text"))
                .text_color(self.color("on-surface-variant")).child(self.word(key)))
            .child(body.flex_1().min_w_0());
        let tokens = ["surface-container", "primary", "secondary", "warning", "error"]
            .into_iter().map(|token| {
                let chosen = self.layout.surface(&id).unwrap_or("surface-container") == token;
                let label = if token == "surface-container" { self.word("inspector.surface") } else { token };
                let button = Button::new(format!("inspector.token.{token}")).ghost().accessibility_label(label)
                    .child(div().font_family("Fragment Mono").text_size(self.length("label-text"))
                        .text_color(self.color(if token == "surface-container" { "on-surface" } else { token })).child(label))
                    .h(self.length("rail-update-action"))
                    .min_w(self.length(match token {
                        "secondary" => "inspector-token-wide-width",
                        "error" => "inspector-token-short-width",
                        _ => "inspector-token-min-width",
                    }))
                    .rounded(self.length("pill-radius"))
                    .border(self.length("hairline")).border_color(self.color(if token == "surface-container" { "inspector-outline" } else { token }).opacity(if chosen { 1. } else { 0.60 }))
                    .bg(self.color(if token == "surface-container" { "surface-container-high" } else { match token {
                        "primary" => "primary-container", "secondary" => "secondary-container",
                        "warning" => "warning-container", _ => "error-container",
                    }}))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(inspector) = &mut this.inspector {
                            inspector.active = "inspector.tokens";
                            this.layout.set_surface(&inspector.id, token);
                                cx.notify();
                        }
                    }));
                self.label(div().id(format!("inspector.token.label.{token}")).child(button), Role::Button, label)
            }).collect::<Vec<_>>();
        let sizes = [
            ("inspector.small", Some(192.)), ("inspector.medium", Some(288.)),
            ("inspector.large", Some(432.)), ("inspector.full", None),
        ].into_iter().map(|(key, height)| {
            self.inspector_action(key, None, inspector.size == key, "on-surface-variant", cx, move |this, _, cx| {
                if let Some(inspector) = &mut this.inspector {
                    inspector.size = key;
                    inspector.active = "inspector.size";
                    if let Some(height) = height {
                        this.layout.resize(&inspector.id, height);
                    } else {
                        this.layout.move_block(&inspector.id, 0);
                    }
                    cx.notify();
                }
            })
        }).collect::<Vec<_>>();
        let placement = [
            ("inspector.up", "arrow-up"), ("inspector.down", "arrow-down"),
            ("inspector.columns", "panel-left"),
        ].into_iter().map(|(key, icon)| {
            let name = self.word(key);
            self.label(div().id(key).child(Button::new(key).ghost().accessibility_label(name)
                .size(self.length("rail-update-action")).bg(self.color("surface-container-low"))
                .border(self.length("hairline")).border_color(self.color("outline-variant"))
                .child(self.icon(icon, "on-surface-variant"))
                .on_click(cx.listener(move |this, _, _, cx| this.place_inspected(key, cx)))), Role::Button, name)
        }).collect::<Vec<_>>();
        let text = div().flex().items_center().gap(self.length("item-gap"))
            .child(div().flex_1().min_w_0().h(self.length("inspector-action-height"))
                .bg(self.color("surface-container-low")).border(self.length("hairline"))
                .border_color(self.color("outline-variant")).rounded(self.length("item-radius"))
                .child(Input::new(&inspector.text).appearance(false)))
            .child(div().font_family("Fragment Mono").text_size(self.length("label-text"))
                .h(self.length("inspector-action-height")).flex().items_center().px(self.length("item-radius"))
                .text_color(self.color("secondary"))
                .bg(self.color("surface-container-high")).rounded(self.length("item-radius"))
                .child("title-md"));
        let panel = chartroom::card(&self.look, self.color("surface-container")).p(self.length("panel-gap"))
            .child(row("inspector.label_text", text))
            .child(row("inspector.theme_token", div().flex().flex_wrap().gap(self.length("item-gap")).children(tokens)))
            .child(row("inspector.size_slot", div().flex().flex_wrap().justify_between()
                .child(div().flex().bg(self.color("surface-container-low")).rounded(self.length("item-radius")).children(sizes))
                .child(div().flex().children(placement))))
            .child(div().flex().items_center().justify_between().pt(self.length("rail-padding"))
                .border_t(self.length("hairline")).border_color(self.color("outline-variant"))
                .when(self.workspace, |footer| footer.child(self.inspector_action("inspector.report_issue",
                    Some("bug"), false, "error", cx, report)))
                .child(self.inspector_action("inspector.apply", None, true, "on-primary", cx, |this, window, cx| {
                    if let Some(inspector) = this.inspector.take() {
                        this.layout.rename(&inspector.id, &inspector.text.read(cx).value());
                        this.save_layout();
                        this.restore_inspector_focus(inspector.return_focus, window, cx);
                    }
                })));
        Some(div().id("home.inspector").flex().flex_col().gap(self.length("rail-padding"))
            .on_mouse_down_out(cx.listener(|this, event: &gpui::MouseDownEvent, window, cx| {
                if event.button == MouseButton::Left {
                    this.close_inspector(window, cx);
                }
            }))
            .child(bar).child(panel))
    }

    fn place_inspected(&mut self, key: &str, cx: &mut Context<Self>) {
        let Some(inspector) = &mut self.inspector else { return };
        inspector.active = "inspector.place";
        let Some(index) = self.layout.order().iter().position(|id| id == &inspector.id) else { return };
        let gap = match key {
            "inspector.up" => index.saturating_sub(1),
            "inspector.down" => index + 2,
            "inspector.columns" => {
                let mut visible = self.layout.order().iter().enumerate()
                    .filter(|(_, id)| !self.layout.hidden(id));
                let top = visible.next().map(|(position, _)| position);
                let left = visible.next().map(|(position, _)| position);
                let right = visible.next().map(|(position, _)| position);
                match (top, left, right) {
                    (Some(top), Some(left), _) if index == top => left + 1,
                    (_, Some(left), Some(right)) if index == left => right + 1,
                    (_, Some(left), _) => left,
                    _ => index,
                }
            }
            _ => index,
        };
        self.layout.move_block(&inspector.id, gap);
        cx.notify();
    }
}
