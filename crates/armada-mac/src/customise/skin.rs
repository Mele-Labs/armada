//! How the dock draws the window's modules. Outside Customise a module is its content alone. In Customise each
//! gets a header band with its name, which is dragged to move it, and an outline that opens its values when
//! pressed; the splits between modules show, and a drop shows where a module will land.

use std::rc::Rc;

use gpui::{div, prelude::*, AnyElement, App, Div, Empty, Entity, Role, Stateful, Window};
use gpui_base::dock::{DockAreaRenderer, DropIndicator, PanelView, TabGroupContext, TabGroupRenderer};
use gpui_base::ResizeHandleContext;

use super::kit::{icon, tip};
use super::tokens::{app_look, TYPE_LABEL_SIZE};
use super::{renameable, Customise, PanelFor};
use crate::labels::labelled;
use crate::look::{token, Look};
use crate::modules::spec;
use crate::words;

pub struct ModuleSkin {
    groups: Rc<ModuleGroups>,
}

impl ModuleSkin {
    pub fn new(customise: Entity<Customise>) -> Rc<ModuleSkin> {
        Rc::new(ModuleSkin { groups: Rc::new(ModuleGroups { customise }) })
    }
}

impl DockAreaRenderer for ModuleSkin {
    fn frame(&self, _: &mut Window, cx: &mut App) -> Stateful<Div> {
        div().id("modules").size_full().bg(app_look(cx).color(token::BG_BASE))
    }

    fn render_split_handle(&self, handle: &ResizeHandleContext, _: &mut Window, cx: &mut App) -> Option<AnyElement> {
        let look = app_look(cx);
        let on = self.groups.customise.read(cx).on();
        let colour = match (handle.is_active(), on) {
            (true, _) => token::ACCENT,
            (false, true) => token::BORDER_STRONG,
            (false, false) => token::BORDER_SUBTLE,
        };
        let line = div().id("resize").flex_none().size_full().bg(look.color(colour));
        Some(labelled(line, Role::Splitter, words::get("module.resize")).into_any_element())
    }

    fn tab_group_renderer(&self) -> Rc<dyn TabGroupRenderer> {
        self.groups.clone()
    }
}

struct ModuleGroups {
    customise: Entity<Customise>,
}

/// The word id of a module's name.
fn name_of(panel: &std::sync::Arc<dyn PanelView>, cx: &App) -> &'static str {
    spec(panel.panel_name(cx)).map_or("module.unknown", |spec| spec.name)
}

impl TabGroupRenderer for ModuleGroups {
    fn frame(&self, group: &TabGroupContext, _: &mut Window, _: &mut App) -> Stateful<Div> {
        div().id(("module-group", group.node().as_u64()))
    }

    fn content_frame(&self, group: &TabGroupContext, _: &mut Window, cx: &mut App) -> Stateful<Div> {
        let frame = div().id(("module-content", group.node().as_u64())).relative();
        let customise = self.customise.read(cx);
        let Some(module) = group.active_panel().map(|panel| panel.panel_name(cx)).filter(|_| customise.on()) else { return frame };
        let Some(module) = spec(module).map(|spec| spec.id) else { return frame };
        let look = app_look(cx);
        let chosen = customise.panel() == Some(PanelFor::Module(module));
        let choosing = self.customise.clone();
        frame.border(look.length(if chosen { token::FOCUS_RING_WIDTH } else { token::BORDER_WIDTH })).border_color(look.color(token::ACCENT)).on_click(move |_, _, cx| {
            choosing.update(cx, |this, cx| this.choose_panel(PanelFor::Module(module), cx));
        })
    }

    fn render_tab_bar(&self, group: &TabGroupContext, _: &mut Window, cx: &mut App) -> AnyElement {
        let on = self.customise.read(cx).on();
        if !on && group.panels().len() < 2 {
            return Empty.into_any_element();
        }
        let look = app_look(cx);
        let chips: Vec<AnyElement> = group.panels().iter().enumerate().map(|(ix, panel)| self.chip(group, ix, panel, on, &look, cx)).collect();
        let band = div()
            .id(("module-band", group.node().as_u64()))
            .flex()
            .flex_none()
            .items_center()
            .gap(look.length(token::SPACE_1))
            .px(look.length(token::SPACE_2))
            .py(look.length(token::SPACE_1))
            .bg(look.color(if on { token::ACCENT_FAINT } else { token::BG_RAISED }))
            .border_b(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .children(chips);
        labelled(band, Role::TabList, words::get("module.band")).into_any_element()
    }

    fn render_drop_indicator(&self, indicator: DropIndicator, _: &mut Window, cx: &mut App) -> Option<AnyElement> {
        let look = app_look(cx);
        let to = indicator.to();
        Some(
            div()
                .absolute()
                .left(to.origin().x)
                .top(to.origin().y)
                .w(to.size().width)
                .h(to.size().height)
                .rounded(look.length(token::RADIUS_SM))
                .bg(look.color(token::ACCENT_FAINT))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::ACCENT))
                .into_any_element(),
        )
    }
}

impl ModuleGroups {
    /// One module's chip in the band: its name, which renames it, a grip to drag it by, and its values.
    fn chip(&self, group: &TabGroupContext, ix: usize, panel: &std::sync::Arc<dyn PanelView>, on: bool, look: &Look, cx: &App) -> AnyElement {
        let word = name_of(panel, cx);
        let module = spec(panel.panel_name(cx)).map(|spec| spec.id);
        let active = ix == group.active_ix();
        let drag = if on && group.is_draggable() { group.drag_panel(ix, cx) } else { None };
        let selecting = group.clone();
        let name = div()
            .id("name")
            .text_size(look.length(TYPE_LABEL_SIZE))
            .text_color(look.color(if active { token::FG_DEFAULT } else { token::FG_MUTED }))
            .child(words::get(word));
        let chip = div()
            .id(("module-chip", ix as u64))
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_1))
            .px(look.length(token::SPACE_2))
            .py(look.length(token::SPACE_1))
            .rounded(look.length(token::RADIUS_SM))
            .when(active, |chip| chip.bg(look.color(token::BG_BASE)).border(look.length(token::BORDER_WIDTH)).border_color(look.color(if on { token::ACCENT } else { token::BORDER_SUBTLE })))
            .when(on, |chip| chip.child(icon(look, "grip-vertical", look.color(token::FG_SUBTLE))))
            .child(renameable(name, word, look, cx))
            .on_click(move |_, window, cx| selecting.select_tab(ix, window, cx))
            .when_some(drag, |chip, drag| {
                chip.cursor_grab().tooltip(tip(words::get("module.drag"))).on_drag(drag, move |drag, offset, _, cx| {
                    cx.stop_propagation();
                    drag.set_drag_offset(offset);
                    cx.new(|_| ModuleDrag { word })
                })
            });
        let values = module.filter(|_| on).map(|module| {
            let choosing = self.customise.clone();
            let press = div()
                .id("values")
                .flex()
                .items_center()
                .justify_center()
                .size(look.length(token::H_CONTROL_SM))
                .rounded(look.length(token::RADIUS_SM))
                .hover({
                    let hover = look.color(token::BG_HOVER);
                    move |style| style.bg(hover)
                })
                .child(icon(look, "palette", look.color(token::FG_MUTED)))
                .tooltip(tip(words::get("module.tokens_tip")))
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    choosing.update(cx, |this, cx| this.choose_panel(PanelFor::Module(module), cx));
                });
            labelled(press, Role::Button, format!("{} {}", words::get("module.tokens"), words::get(word)))
        });
        div()
            .id(("module-tab", ix as u64))
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_1))
            .child(labelled(chip, Role::Tab, words::get(word)))
            .children(values)
            .into_any_element()
    }
}

/// What follows the pointer while a module is dragged: its name in a chip.
struct ModuleDrag {
    word: &'static str,
}

impl Render for ModuleDrag {
    fn render(&mut self, _: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        let look = app_look(cx);
        div()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_1))
            .px(look.length(token::SPACE_2))
            .py(look.length(token::SPACE_1))
            .rounded(look.length(token::RADIUS_SM))
            .bg(look.color(token::SURFACE_FLOATING))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::ACCENT))
            .shadow(look.shadows(token::SHADOW_OVERLAY))
            .text_size(look.length(TYPE_LABEL_SIZE))
            .text_color(look.color(token::FG_DEFAULT))
            .child(icon(&look, "grip-vertical", look.color(token::FG_SUBTLE)))
            .child(words::get(self.word))
    }
}
