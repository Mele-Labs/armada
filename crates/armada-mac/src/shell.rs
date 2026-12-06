//! The window: the modules in the dock, and Customise over them. Customise is turned on by its key or the View
//! menu, never a button; while it is on, a band along the top holds the layouts and what changes them, and the
//! token panel and the rename popover stand over the modules.

use std::rc::Rc;

use gpui::{
    actions, anchored, deferred, div, prelude::*, Action, AnyElement, App, Context, Entity, FocusHandle, FontWeight, KeyBinding, KeyBindingContextPredicate, Menu, MenuItem, Modifiers, Role, SharedString, Subscription, Window,
};
use gpui_base::dock::{DockArea, DockEvent};
use gpui_component::input::Input;

use crate::cards::{self, CardSlot};
use crate::customise::kit::{icon, tip};
use crate::customise::panel::{unread_notices, TokenPanel};
use crate::customise::skin::ModuleSkin;
use crate::customise::tokens::{app_look, TYPE_BODY_FONT, TYPE_BODY_SIZE, TYPE_CODE_SIZE, TYPE_LABEL_SIZE};
use crate::customise::{handle, Change, Customise, PanelFor};
use crate::labels::{label_root, labelled};
use crate::look::{token, Look};
use crate::{prefs, words};

actions!(armada, [ToggleCustomise, NextLayout, UndoChange, ExportLayout, CloseOverlay, Quit]);

/// The key context the window sets. Undo and Close are bound under it, so a text box's own keys win.
pub const CONTEXT: &str = "ArmadaShell";

/// Bind the keys the app's settings name, and set the menus, which show them.
pub fn bind(cx: &mut App) {
    let keys = &prefs::get().keys;
    let wanted: [(&str, Box<dyn Action>, Option<&str>); 6] = [
        (&keys.customise, Box::new(ToggleCustomise), None),
        (&keys.next_layout, Box::new(NextLayout), None),
        (&keys.undo, Box::new(UndoChange), Some(CONTEXT)),
        (&keys.export, Box::new(ExportLayout), None),
        (&keys.quit, Box::new(Quit), None),
        (&keys.close, Box::new(CloseOverlay), Some(CONTEXT)),
    ];
    let mut bound = Vec::new();
    for (keystroke, action, context) in wanted {
        let context = context.and_then(|context| KeyBindingContextPredicate::parse(context).ok()).map(Rc::new);
        match KeyBinding::load(keystroke, action, context, false, None, cx) {
            Ok(binding) => bound.push(binding),
            Err(why) => crate::log::warn("a key in the app's settings did not parse and is not bound", [("key", keystroke.to_string().into()), ("why", why.to_string().into())]),
        }
    }
    cx.bind_keys(bound);
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.on_action(|_: &ToggleCustomise, cx| with_customise(cx, |this, cx| this.toggle(cx)));
    cx.on_action(|_: &NextLayout, cx| with_customise(cx, |this, cx| this.next_layout(cx)));
    cx.on_action(|_: &ExportLayout, cx| with_customise(cx, |this, cx| this.export(cx)));
    cx.on_action(|_: &UndoChange, cx| {
        with_customise(cx, |this, cx| {
            if this.on() {
                this.undo(cx);
            }
        })
    });
    cx.on_action(|_: &CloseOverlay, cx| with_customise(cx, |this, cx| this.close(cx)));
    cx.set_menus([
        Menu::new(words::get("menu.app")).items([MenuItem::action(words::get("menu.quit"), Quit)]),
        Menu::new(words::get("menu.view")).items([
            MenuItem::action(words::get("menu.customise"), ToggleCustomise),
            MenuItem::separator(),
            MenuItem::action(words::get("menu.next_layout"), NextLayout),
            MenuItem::action(words::get("menu.undo"), UndoChange),
            MenuItem::action(words::get("menu.export"), ExportLayout),
        ]),
    ]);
}

fn with_customise(cx: &mut App, act: impl FnOnce(&mut Customise, &mut Context<Customise>)) {
    if let Some(customise) = handle(cx) {
        customise.update(cx, act);
    }
}

/// Whether the recovery key the app's settings name is held: `alt`, `shift`, `control` or `cmd`.
pub fn launch_key_held(held: &Modifiers, key: &str) -> bool {
    match key {
        "alt" | "option" => held.alt,
        "shift" => held.shift,
        "control" | "ctrl" => held.control,
        "cmd" | "command" => held.platform,
        _ => false,
    }
}

pub struct Shell {
    customise: Entity<Customise>,
    dock: Entity<DockArea>,
    tokens: Entity<TokenPanel>,
    /// The live cards along the top, where he moves one.
    cards: Entity<CardSlot>,
    focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl Shell {
    pub fn new(customise: Entity<Customise>, window: &mut Window, cx: &mut Context<Self>) -> Shell {
        let skin = ModuleSkin::new(customise.clone());
        let dock = cx.new(|cx| DockArea::new("armada-modules", None, window, cx).with_renderer(skin));
        let (state, on) = {
            let customise = customise.read(cx);
            (customise.setup().layouts.current().dock.clone(), customise.on())
        };
        dock.update(cx, |dock, cx| {
            if let Err(why) = dock.load(state, window, cx) {
                crate::log::warn("the layout did not load", [("why", why.to_string().into())]);
            }
            dock.set_locked(!on, window, cx);
        });
        let moved = cx.subscribe(&dock, |this, dock, event: &DockEvent, cx| {
            if let DockEvent::LayoutChanged = event {
                let state = dock.read(cx).dump(cx);
                this.customise.update(cx, |customise, cx| customise.layout_moved(state, cx));
            }
        });
        let changed = cx.subscribe_in(&customise, window, |this, _, change: &Change, window, cx| {
            this.dock.update(cx, |dock, cx| match change {
                Change::Load(state) => {
                    if let Err(why) = dock.load(state.clone(), window, cx) {
                        crate::log::warn("the layout did not load", [("why", why.to_string().into())]);
                    }
                }
                Change::Mode(on) => dock.set_locked(!on, window, cx),
            });
        });
        let redraw = cx.observe(&customise, |_, _, cx| cx.notify());
        let tokens = cx.new(|cx| TokenPanel::new(customise.clone(), window, cx));
        let cards = cx.new(|cx| CardSlot::new(cards::TOP, customise.clone(), cx));
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Shell { customise, dock, tokens, cards, focus, _subscriptions: vec![moved, changed, redraw] }
    }

    /// One press in the Customise band: an icon and its word, with a sentence in its tooltip.
    fn press(id: &'static str, glyph: &'static str, word: &'static str, said: &'static str, primary: bool, enabled: bool, look: &Look, act: impl Fn(&mut Customise, &mut Context<Customise>) + 'static, customise: &Entity<Customise>) -> AnyElement {
        let colour = match (primary, enabled) {
            (_, false) => look.color(token::FG_SUBTLE),
            (true, true) => look.color(token::TEXT_ON_ACCENT),
            (false, true) => look.color(token::FG_DEFAULT),
        };
        let customise = customise.clone();
        let hover = look.color(if primary { token::ACCENT_HOVER } else { token::BG_HOVER });
        let face = div()
            .id(id)
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_1))
            .h(look.length(token::H_CONTROL_SM))
            .px(look.length(token::SPACE_2))
            .rounded(look.length(token::RADIUS_MD))
            .text_size(look.length(TYPE_LABEL_SIZE))
            .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
            .text_color(colour)
            .when(primary, |face| face.bg(look.color(token::ACCENT)))
            .when(enabled, |face| face.hover(move |style| style.bg(hover)))
            .child(icon(look, glyph, colour))
            .child(words::get(word))
            .tooltip(tip(words::get(said)))
            .when(enabled, |face| {
                face.on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    customise.update(cx, |this, cx| act(this, cx));
                })
            });
        labelled(face, Role::Button, words::get(word)).into_any_element()
    }

    fn band(&self, look: &Look, cx: &Context<Self>) -> AnyElement {
        let state = self.customise.read(cx);
        let setup = state.setup();
        let chosen = setup.layouts.current().name.clone();
        let layouts: Vec<AnyElement> = setup
            .layouts
            .layouts
            .iter()
            .enumerate()
            .map(|(ix, layout)| {
                let name = layout.name.clone();
                let on = name == chosen;
                let customise = self.customise.clone();
                let chip = div()
                    .id(("layout", ix as u64))
                    .px(look.length(token::SPACE_2))
                    .py(look.length(token::SPACE_1))
                    .rounded(look.length(token::RADIUS_SM))
                    .text_size(look.length(TYPE_LABEL_SIZE))
                    .text_color(look.color(if on { token::FG_DEFAULT } else { token::FG_MUTED }))
                    .when(on, |chip| chip.bg(look.color(token::BG_BASE)).border(look.length(token::BORDER_WIDTH)).border_color(look.color(token::ACCENT)))
                    .child(name.clone())
                    .on_click({
                        let name = name.clone();
                        move |_, _, cx| customise.update(cx, |this, cx| this.choose_layout(name.clone(), cx))
                    });
                labelled(chip, Role::Tab, name).into_any_element()
            })
            .collect();
        let layouts = div().id("layouts").flex().items_center().gap(look.length(token::SPACE_1)).children(layouts);
        let unread = (!state.unread().is_empty()).then(|| {
            let files: Vec<&str> = state.unread().keys().copied().collect();
            let said = format!("{}: {}", words::get("customise.unread"), files.join(", "));
            let glyph = div().id("unread").child(icon(look, "triangle-alert", look.color(token::STATUS_AWAITING_REVIEW))).tooltip(tip(said.clone()));
            labelled(glyph, Role::Status, said)
        });
        let said = state.said().map(|said| div().min_w_0().truncate().text_size(look.length(TYPE_LABEL_SIZE)).text_color(look.color(token::FG_MUTED)).child(said.to_string()));
        let can_undo = state.can_undo();
        let band = div()
            .id("customise-band")
            .flex()
            .flex_none()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .px(look.length(token::SPACE_3))
            .py(look.length(token::SPACE_2))
            .bg(look.color(token::ACCENT_FAINT))
            .border_b(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::ACCENT))
            .child(div().text_size(look.length(TYPE_LABEL_SIZE)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).child(words::get("customise.title")))
            .child(labelled(layouts, Role::TabList, words::get("customise.layouts")))
            .child(div().flex_1().min_w_0().flex().justify_end().children(said))
            .children(unread)
            .child(Self::press("undo", "undo-2", "customise.undo", "customise.undo_tip", false, can_undo, look, |this, cx| this.undo(cx), &self.customise))
            .child(Self::press("reset-layout", "rotate-ccw", "customise.reset_layout", "customise.reset_layout_tip", false, true, look, |this, cx| this.reset_layout(cx), &self.customise))
            .child(Self::press("tokens", "palette", "customise.tokens", "customise.tokens_tip", false, true, look, |this, cx| this.choose_panel(PanelFor::Everywhere, cx), &self.customise))
            .child(Self::press("export", "download", "customise.export", "customise.export_tip", false, true, look, |this, cx| this.export(cx), &self.customise))
            .child(Self::press("done", "check", "customise.done", "customise.done_tip", true, true, look, |this, cx| this.toggle(cx), &self.customise));
        labelled(band, Role::Toolbar, words::get("customise.title")).into_any_element()
    }

    /// Shown while a safe start holds his setup aside.
    fn safe_band(&self, look: &Look) -> AnyElement {
        let band = div()
            .id("safe-band")
            .flex()
            .flex_none()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .px(look.length(token::SPACE_3))
            .py(look.length(token::SPACE_2))
            .bg(look.color(token::STATUS_AWAITING_REVIEW_BG))
            .border_b(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .child(icon(look, "life-buoy", look.color(token::STATUS_AWAITING_REVIEW)))
            .child(div().flex_1().min_w_0().text_size(look.length(TYPE_LABEL_SIZE)).child(words::get("safe.said")))
            .child(Self::press("open-mine", "folder-open", "safe.open_mine", "safe.open_mine_tip", true, true, look, |this, cx| this.open_held(cx), &self.customise))
            .child(Self::press("start-fresh", "rotate-ccw", "safe.start_fresh", "safe.start_fresh_tip", false, true, look, |this, cx| this.drop_held(cx), &self.customise));
        labelled(band, Role::Alert, words::get("safe.said")).into_any_element()
    }

    /// The rename popover, where the word was pressed: its id, the word, and Reset when it is his own.
    fn rename(&self, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let state = self.customise.read(cx);
        let renaming = state.renaming()?;
        let id = renaming.id;
        let own = state.setup().words.contains_key(id);
        let mono = look.font_stack(token::FONT_MONO).into_iter().next();
        let closing = self.customise.clone();
        let reset = own.then(|| Self::press("rename-reset", "rotate-ccw", "rename.reset", "rename.reset_tip", false, true, look, move |this, cx| this.reset_word(id, cx), &self.customise));
        let card = div()
            .id("rename")
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_2))
            .w(look.length(token::W_MENU))
            .p(look.length(token::SPACE_3))
            .rounded(look.length(token::RADIUS_LG))
            .bg(look.color(token::SURFACE_FLOATING))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_DEFAULT))
            .shadow(look.shadows(token::SHADOW_OVERLAY))
            .on_mouse_down_out(move |_, _, cx| closing.update(cx, |this, cx| this.close(cx)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_2))
                    .child(div().text_size(look.length(TYPE_LABEL_SIZE)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).child(words::get("rename.title")))
                    .child(div().flex_1().min_w_0().truncate().when_some(mono, |text, font| text.font_family(font)).text_size(look.length(TYPE_CODE_SIZE)).text_color(look.color(token::FG_MUTED)).child(SharedString::from(id))),
            )
            .child(
                div()
                    .rounded(look.length(token::RADIUS_SM))
                    .border(look.length(token::BORDER_WIDTH))
                    .border_color(look.color(token::ACCENT))
                    .bg(look.color(token::BG_BASE))
                    .child(Input::new(&renaming.input).appearance(false)),
            )
            .children(reset);
        let at = renaming.at;
        Some(deferred(anchored().position(at).snap_to_window().child(labelled(card, Role::Dialog, words::get("rename.title")))).with_priority(1).into_any_element())
    }
}

impl Render for Shell {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = app_look(cx);
        let (on, holding, panel) = {
            let state = self.customise.read(cx);
            (state.on(), state.holding(), state.panel())
        };
        let body_font = look.font_stack(TYPE_BODY_FONT).into_iter().next();
        // In Customise the band's glyph says it; outside, a hand edit he can't read still warns.
        let unread = if on { Vec::new() } else { unread_notices(self.customise.read(cx).unread(), &look) };
        let modules = div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(self.dock.clone())
            .when(panel.is_some(), |modules| modules.child(div().absolute().top_0().right_0().bottom_0().child(self.tokens.clone())));
        let root = div()
            .id("armada-shell")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .when(on || self.customise.read(cx).picked_part().is_some(), |root| root.on_key_down(|event, window, cx| {
                if event.keystroke.key == "tab" {
                    if event.keystroke.modifiers.shift { window.focus_prev(cx); } else { window.focus_next(cx); }
                    cx.stop_propagation();
                }
            }))
            .size_full()
            .flex()
            .flex_col()
            .bg(look.color(token::BG_BASE))
            .text_color(look.color(token::FG_DEFAULT))
            .when_some(body_font, |root, font| root.font_family(font))
            .text_size(look.length(TYPE_BODY_SIZE))
            .when(holding, |root| root.child(self.safe_band(&look)))
            .when(on, |root| root.child(self.band(&look, cx)))
            .children(unread)
            .child(self.cards.clone())
            .child(modules)
            .children(self.rename(&look, cx))
            .children(crate::customise::field_panel::draw(&self.customise, &look, cx))
            .children(crate::customise::toolbar::draw(&self.customise, &look, cx));
        label_root(root)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_recovery_key_is_read_from_its_name() {
        let alt = Modifiers { alt: true, ..Default::default() };
        assert!(launch_key_held(&alt, "alt"));
        assert!(!launch_key_held(&alt, "shift"));
        assert!(!launch_key_held(&Modifiers::default(), "alt"));
        assert!(!launch_key_held(&alt, "banana"));
    }

    #[test]
    fn every_key_the_settings_name_parses() {
        let keys = &prefs::get().keys;
        let pick = [&keys.pick, &keys.rename, &keys.colour, &keys.hide, &keys.fields, &keys.ask, &keys.done, &keys.send];
        for key in [&keys.customise, &keys.next_layout, &keys.undo, &keys.export, &keys.quit, &keys.close].into_iter().chain(pick) {
            assert!(gpui::Keystroke::parse(key).is_ok(), "{key}");
        }
    }
}
