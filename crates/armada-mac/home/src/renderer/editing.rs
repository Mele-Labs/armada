//! Home editing gestures and keyboard controls operate on the same saved layout.

use gpui::{div, prelude::*, AnyElement, Context, Div, Entity, Focusable, MouseButton, Pixels, Role, Window};
use gpui_component::{button::Button, input::{Input, InputState}};

use super::HomeFixture;
use armada_mac_ui::chartroom;

pub(super) struct Inspector {
    pub(super) id: String,
    text: Entity<InputState>,
    height: f32,
}

pub(super) struct Resize {
    id: String,
    start: Pixels,
    height: f32,
}

impl HomeFixture {
    pub(super) fn block_title(&self, id: &str) -> String {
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

    fn block_height(&self, id: &str, window: &Window, cx: &gpui::App) -> f32 {
        self.layout.height(id).or_else(|| {
            (self.host.bounds)(window, cx, Role::Group, &self.block_title(id))
                .map(|bounds| f32::from(bounds.size.height))
        }).unwrap_or_else(|| f32::from(self.length("post-height")))
    }

    pub(super) fn inspect(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        self.picker = None;
        let title = self.block_title(&id);
        let height = self.block_height(&id, window, cx);
        let text = cx.new(|cx| InputState::new(window, cx).default_value(title));
        text.read(cx).focus_handle(cx).focus(window, cx);
        self.inspector = Some(Inspector { id, text, height });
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

    pub(super) fn block_resize_handle(&self, id: &str, group: String, cx: &mut Context<Self>) -> impl IntoElement {
        let block = id.to_owned();
        let label = format!("{} {}", self.word("home_blocks.resize"), self.block_title(id));
        self.label(div().id("resize-block").absolute().bottom_0().right_0()
            .size(self.length("grid-gap")).flex().items_center().justify_center().cursor_row_resize()
            .opacity(0.).hover(|style| style.opacity(1.)).group_hover(group, |style| style.opacity(1.))
            .child(self.icon("grip-horizontal", "on-surface-variant"))
            .on_mouse_down(MouseButton::Left, cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                this.block_resize = Some(Resize { id: block.clone(), start: event.position.y,
                    height: this.block_height(&block, window, cx) });
                cx.stop_propagation();
            })), Role::Splitter, label)
    }

    pub(super) fn drag_block_size(&mut self, position: Pixels, cx: &mut Context<Self>) {
        if let Some(resize) = &self.block_resize {
            self.layout.resize(&resize.id, resize.height + f32::from(position - resize.start));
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

    pub(super) fn inspector_panel(&self, cx: &mut Context<Self>) -> Option<Div> {
        let inspector = self.inspector.as_ref()?;
        let id = inspector.id.clone();
        Some(chartroom::card(&self.look, self.color("surface-container-high"))
            .child(format!("{} · {}", self.word("home_blocks.inspector"), self.block_title(&id)))
            .child(Input::new(&inspector.text))
            .child(div().flex().flex_wrap().gap(self.length("item-gap"))
                .child(self.inspector_button("home_blocks.apply_text", cx, |this, _, cx| {
                    if let Some(inspector) = &this.inspector {
                        this.layout.rename(&inspector.id, &inspector.text.read(cx).value());
                        this.save_layout();
                        cx.notify();
                    }
                }))
                .child(self.inspector_button("home_blocks.shorter", cx, |this, _, cx| this.resize_inspected(-1., cx)))
                .child(self.inspector_button("home_blocks.taller", cx, |this, _, cx| this.resize_inspected(1., cx)))
                .child(self.inspector_button("home_blocks.earlier", cx, |this, _, cx| this.move_inspected(false, cx)))
                .child(self.inspector_button("home_blocks.later", cx, |this, _, cx| this.move_inspected(true, cx)))
                .child(self.inspector_button(if self.layout.muted_surface(&id) { "home_blocks.default_surface" }
                    else { "home_blocks.muted_surface" }, cx, |this, _, cx| {
                        if let Some(inspector) = &this.inspector {
                            this.layout.toggle_surface(&inspector.id);
                            this.save_layout();
                            cx.notify();
                        }
                    }))
                .child(self.inspector_button(if self.layout.hidden(&id) { "home_blocks.show_block" }
                    else { "home_blocks.hide_block" }, cx, |this, _, cx| {
                        if let Some(inspector) = &this.inspector {
                            this.layout.toggle_visibility(&inspector.id);
                            this.save_layout();
                            cx.notify();
                        }
                    }))
                .when(!self.defaults.order().contains(&id), |row| row.child(
                    self.inspector_button("home_blocks.remove", cx, |this, window, cx| {
                        if let Some(inspector) = &this.inspector {
                            if this.layout.remove_optional(&inspector.id, &this.defaults) {
                                this.save_layout();
                                this.inspector = None;
                                this.focus.focus(window, cx);
                                cx.notify();
                            }
                        }
                    })))
                .child(self.inspector_button("home_blocks.reset_block", cx, move |this, window, cx| {
                    this.layout.reset_block(&id);
                    this.save_layout();
                    this.inspect(id.clone(), window, cx);
                }))
                .child(self.inspector_button("home_blocks.next_block", cx, Self::inspect_next))
                .child(self.inspector_button("home_blocks.reset_home", cx, |this, window, cx| {
                    this.layout = this.defaults.clone();
                    this.rail_width = this.length("rail-width");
                    this.save_layout();
                    this.inspector = None;
                    this.focus.focus(window, cx);
                    cx.notify();
                }))
                .when(self.workspace, |actions| actions.child(self.inspector_button("report.open", cx, |this, _, cx| {
                    this.navigate(super::Destination::Report, cx);
                })))
                .child(self.inspector_button("home_blocks.done", cx, |this, window, cx| {
                    this.inspector = None;
                    this.focus.focus(window, cx);
                    cx.notify();
                }))))
    }

    fn resize_inspected(&mut self, direction: f32, cx: &mut Context<Self>) {
        let step = f32::from(self.length("grid-gap")) * direction;
        if let Some(inspector) = &mut self.inspector {
            self.layout.resize(&inspector.id, inspector.height + step);
            inspector.height = self.layout.height(&inspector.id).unwrap_or(inspector.height);
            self.save_layout();
            cx.notify();
        }
    }

    fn move_inspected(&mut self, later: bool, cx: &mut Context<Self>) {
        let Some(inspector) = &self.inspector else { return };
        let id = inspector.id.clone();
        let Some(index) = self.layout.order().iter().position(|block| block == &id) else { return };
        let gap = if later { index + 2 } else { index.saturating_sub(1) };
        if self.move_block(&id, gap) {
            cx.notify();
        }
    }
}
