//! The window's modules, each a dock panel named by id: the rail and the bar, two stand-ins with buttons, and the
//! Themes settings. A module draws with its own look (`customise::tokens::look_for`), so a value set for it in
//! Customise reaches it alone. Its buttons have ids, which Customise hides and reorders by.

use std::rc::Rc;
use std::sync::Arc;

use gpui::{div, prelude::*, AnyElement, AnyView, App, Context, Entity, EventEmitter, FocusHandle, Focusable, FontWeight, MouseButton, Role, SharedString, Subscription, Window};
use gpui_base::dock::{register_panel, Panel, PanelEvent};
use gpui_component::input::{Input, InputState};

use crate::customise::kit::{icon, tip};
use crate::customise::layout::arranged;
use crate::customise::tokens::{look_for, TYPE_BODY_FONT, TYPE_BODY_SIZE, TYPE_LABEL_FONT, TYPE_LABEL_SIZE};
use crate::customise::Customise;
use crate::labels::labelled;
use crate::look::{token, Look, Token};
use crate::words;

/// A button a module draws, by id. Its word has the same id.
pub struct ButtonSpec {
    pub id: &'static str,
    pub icon: &'static str,
    /// Drawn with its word beside the icon, and the accent behind. Otherwise the word is its tooltip.
    pub primary: bool,
}

/// What a module is, and which values it reads: the token panel lists these.
pub struct ModuleSpec {
    pub id: &'static str,
    /// The word id of its name.
    pub name: &'static str,
    /// The colour it is drawn on, which its text is read against for contrast.
    pub ground: Token,
    pub colours: &'static [Token],
    pub spacing: &'static [Token],
    pub edges: &'static [Token],
    pub weights: &'static [Token],
    /// The type roles it sets text in: `body`, `heading`, `code`, `label`.
    pub roles: &'static [&'static str],
    pub buttons: &'static [ButtonSpec],
}

pub static MODULES: [ModuleSpec; 4] = [
    ModuleSpec {
        id: "rail",
        name: "module.rail",
        ground: token::BG_SUNKEN,
        colours: &[token::BG_SUNKEN, token::FG_MUTED, token::FG_SUBTLE, token::BG_HOVER, token::ACCENT],
        spacing: &[token::SPACE_1, token::SPACE_2, token::SPACE_3],
        edges: &[token::RADIUS_MD, token::BORDER_WIDTH, token::BORDER_SUBTLE],
        weights: &[],
        roles: &["label"],
        buttons: &[
            ButtonSpec { id: "rail.voyages", icon: "folder-open", primary: false },
            ButtonSpec { id: "rail.projects", icon: "folder", primary: false },
            ButtonSpec { id: "rail.settings", icon: "settings", primary: false },
        ],
    },
    ModuleSpec {
        id: "themes",
        name: "module.themes",
        ground: token::BG_BASE,
        colours: &[token::BG_BASE, token::SURFACE_CARD, token::FG_DEFAULT, token::FG_MUTED, token::BORDER_SUBTLE, token::ACCENT],
        spacing: &[token::SPACE_2, token::SPACE_3, token::SPACE_4, token::SPACE_6],
        edges: &[token::RADIUS_LG, token::RADIUS_SM, token::BORDER_WIDTH],
        weights: &[token::WEIGHT_HEADING, token::WEIGHT_MEDIUM],
        roles: &["body", "heading", "code"],
        buttons: &[],
    },
    ModuleSpec {
        id: "bar",
        name: "module.bar",
        ground: token::BG_RAISED,
        colours: &[token::BG_RAISED, token::FG_DEFAULT, token::FG_MUTED, token::ACCENT, token::TEXT_ON_ACCENT, token::BG_HOVER, token::BORDER_SUBTLE],
        spacing: &[token::SPACE_1, token::SPACE_2, token::SPACE_3],
        edges: &[token::RADIUS_MD, token::BORDER_WIDTH],
        weights: &[token::WEIGHT_MEDIUM],
        roles: &["body", "label"],
        buttons: &[ButtonSpec { id: "bar.attach", icon: "paperclip", primary: false }, ButtonSpec { id: "bar.post", icon: "send", primary: true }],
    },
    ModuleSpec {
        id: "ready",
        name: "module.ready",
        ground: token::BG_BASE,
        colours: &[
            token::BG_BASE,
            token::BG_RAISED,
            token::BG_OVERLAY,
            token::FG_DEFAULT,
            token::FG_MUTED,
            token::FG_INVERSE,
            token::STATUS_COMPLETED_SUCCESS,
            token::BORDER_DEFAULT,
            token::BORDER_STRONG,
            token::BORDER_SUBTLE,
            token::BG_HOVER,
            token::ACCENT,
            token::ACCENT_FAINT,
        ],
        spacing: &[token::SPACE_1, token::SPACE_2, token::SPACE_3, token::SPACE_4],
        edges: &[token::RADIUS_LG, token::RADIUS_MD, token::RADIUS_SM, token::BORDER_WIDTH],
        weights: &[token::WEIGHT_HEADING, token::WEIGHT_MEDIUM],
        roles: &["body", "label"],
        buttons: &[],
    },
];

pub fn spec(id: &str) -> Option<&'static ModuleSpec> {
    MODULES.iter().find(|one| one.id == id)
}

/// A module in the dock: its id, and the view it draws.
pub struct Module {
    id: &'static str,
    view: AnyView,
    focus: FocusHandle,
}

impl Module {
    pub fn new(id: &'static str, view: AnyView, cx: &mut Context<Self>) -> Module {
        Module { id, view, focus: cx.focus_handle() }
    }
}

impl EventEmitter<PanelEvent> for Module {}

impl Focusable for Module {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Panel for Module {
    fn panel_name(&self) -> &'static str {
        self.id
    }

    fn closable(&self, _: &App) -> bool {
        false
    }

    fn zoomable(&self, _: &App) -> bool {
        false
    }
}

impl Render for Module {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = look_for(self.id, cx);
        let ground = spec(self.id).map_or(token::BG_BASE, |spec| spec.ground);
        let region = div()
            .id(self.id)
            .size_full()
            .track_focus(&self.focus)
            .bg(look.color(ground))
            .text_color(look.color(token::FG_DEFAULT))
            .font_family(first(&look, TYPE_BODY_FONT))
            .text_size(look.length(TYPE_BODY_SIZE))
            .child(self.view.clone());
        labelled(region, Role::Region, spec(self.id).map_or(self.id, |spec| words::get(spec.name)))
    }
}

/// Let the dock build each module by its id: always the same entity, so what a module holds, such as the bar's
/// draft, lives through a change of layout.
pub fn register(modules: &[Entity<Module>], cx: &mut App) {
    for module in modules {
        let id = module.read(cx).id;
        let module = module.clone();
        register_panel(cx, id, move |_, _, _| Arc::new(module.clone()));
    }
}

fn first(look: &Look, font: Token) -> SharedString {
    look.font_stack(font).into_iter().next().unwrap_or_default()
}

/// A button on its way to a new place in its module.
#[derive(Clone)]
pub struct ButtonDrag {
    module: &'static str,
    id: &'static str,
}

impl Render for ButtonDrag {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = look_for(self.module, cx);
        div()
            .px(look.length(token::SPACE_2))
            .py(look.length(token::SPACE_1))
            .rounded(look.length(token::RADIUS_SM))
            .bg(look.color(token::ACCENT_FAINT))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::ACCENT))
            .text_color(look.color(token::FG_DEFAULT))
            .text_size(look.length(TYPE_LABEL_SIZE))
            .child(words::get(self.id))
    }
}

/// `module`'s buttons as the layout in force arranges them. While Customise is on, the hidden ones are drawn
/// faint with Show, each can be dragged before another, and pressing one renames it.
fn buttons(module: &'static ModuleSpec, customise: &Entity<Customise>, look: &Look, cx: &App) -> Vec<AnyElement> {
    let state = customise.read(cx);
    let on = state.on();
    let shipped: Vec<&'static str> = module.buttons.iter().map(|button| button.id).collect();
    let shown = arranged(&shipped, state.buttons(module.id), on);
    let drawn: Rc<Vec<&'static str>> = Rc::new(shown.iter().map(|(id, _)| *id).collect());
    shown
        .into_iter()
        .filter_map(|(id, hidden)| module.buttons.iter().find(|button| button.id == id).map(|button| (button, hidden)))
        .map(|(button, hidden)| draw_button(module, button, hidden, on, &drawn, customise, look))
        .collect()
}

fn draw_button(module: &'static ModuleSpec, button: &'static ButtonSpec, hidden: bool, on: bool, drawn: &Rc<Vec<&'static str>>, customise: &Entity<Customise>, look: &Look) -> AnyElement {
    let id = button.id;
    let colour = match (hidden, button.primary) {
        (true, _) => look.color(token::FG_SUBTLE),
        (false, true) => look.color(token::TEXT_ON_ACCENT),
        (false, false) => look.color(token::FG_MUTED),
    };
    let hover = look.color(token::BG_HOVER);
    let face = div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap(look.length(token::SPACE_1))
        .h(look.length(token::H_CONTROL))
        .min_w(look.length(token::H_CONTROL))
        .rounded(look.length(token::RADIUS_MD))
        .when(button.primary, |face| face.px(look.length(token::SPACE_3)))
        .when(button.primary && !hidden, |face| face.bg(look.color(token::ACCENT)))
        .when(!button.primary, move |face| face.hover(move |style| style.bg(hover)))
        .child(icon(look, button.icon, colour))
        .when(button.primary, |face| {
            face.child(
                div()
                    .font_family(first(look, TYPE_LABEL_FONT))
                    .text_size(look.length(TYPE_LABEL_SIZE))
                    .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                    .text_color(colour)
                    .child(words::get(id)),
            )
        })
        .tooltip(tip(if on { words::get("customise.drag_button") } else { words::get(id) }));
    if !on {
        return labelled(face, Role::Button, words::get(id)).into_any_element();
    }
    let tint = look.color(token::ACCENT_FAINT);
    let renaming = customise.clone();
    let reordering = customise.clone();
    let drawn = drawn.clone();
    let face = face
        .cursor_grab()
        .on_click(move |event, window, cx| {
            cx.stop_propagation();
            renaming.update(cx, |this, cx| this.open_rename(id, event.position(), window, cx));
        })
        .on_drag(ButtonDrag { module: module.id, id }, |drag, _, _, cx| cx.new(|_| drag.clone()))
        .drag_over::<ButtonDrag>(move |style, _, _, _| style.bg(tint))
        .on_drop(move |drag: &ButtonDrag, _, cx| {
            if drag.module == module.id {
                reordering.update(cx, |this, cx| this.reorder_button(module.id, &drawn, drag.id, id, cx));
            }
        });
    let toggling = customise.clone();
    let (eye, said) = if hidden { ("eye-off", "customise.show") } else { ("eye", "customise.hide") };
    let chip = div()
        .id(SharedString::from(format!("{id}-shown")))
        .absolute()
        .top_0()
        .right_0()
        .flex()
        .items_center()
        .justify_center()
        .size(look.length(token::SPACE_4))
        .rounded(look.length(token::RADIUS_SM))
        .bg(look.color(token::BG_OVERLAY))
        .border(look.length(token::BORDER_WIDTH))
        .border_color(look.color(token::ACCENT))
        .child(gpui::svg().path(crate::assets::icon_path(eye)).size(look.length(token::SPACE_3)).text_color(look.color(token::FG_DEFAULT)))
        .tooltip(tip(if hidden { words::get("customise.hidden") } else { words::get(said) }))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, _, cx| {
            cx.stop_propagation();
            toggling.update(cx, |this, cx| this.toggle_button(module.id, id, cx));
        });
    div()
        .relative()
        .child(labelled(face, Role::Button, words::get(id)))
        .child(labelled(chip, Role::Button, format!("{} {}", words::get(said), words::get(id))))
        .into_any_element()
}

/// Stand-in for the app's rail: three buttons down the window's side.
pub struct Rail {
    customise: Entity<Customise>,
    _watch: Subscription,
}

impl Rail {
    pub fn new(customise: Entity<Customise>, cx: &mut Context<Self>) -> Rail {
        let watch = cx.observe(&customise, |_, _, cx| cx.notify());
        Rail { customise, _watch: watch }
    }
}

impl Render for Rail {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = look_for("rail", cx);
        let module = &MODULES[0];
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .py(look.length(token::SPACE_3))
            .px(look.length(token::SPACE_2))
            .children(buttons(module, &self.customise, &look, cx))
    }
}

/// Stand-in for the app's post bar: a text box, then Attach and Post.
pub struct Bar {
    customise: Entity<Customise>,
    draft: Entity<InputState>,
    _watch: Subscription,
}

impl Bar {
    pub fn new(customise: Entity<Customise>, window: &mut Window, cx: &mut Context<Self>) -> Bar {
        let watch = cx.observe(&customise, |_, _, cx| cx.notify());
        let draft = cx.new(|cx| InputState::new(window, cx).placeholder(words::get("bar.placeholder")));
        Bar { customise, draft, _watch: watch }
    }
}

impl Render for Bar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = look_for("bar", cx);
        let module = &MODULES[2];
        let field = div()
            .id("bar-draft")
            .flex_1()
            .min_w_0()
            .rounded(look.length(token::RADIUS_MD))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .bg(look.color(token::BG_BASE))
            .child(Input::new(&self.draft).appearance(false));
        div()
            .size_full()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .px(look.length(token::SPACE_3))
            .py(look.length(token::SPACE_2))
            .child(labelled(field, Role::TextInput, words::get("bar.placeholder")))
            .children(buttons(module, &self.customise, &look, cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_module_and_button_has_a_word_and_an_icon() {
        let shipped: toml::Table = include_str!("../words.toml").parse().expect("words.toml reads");
        let has = |id: &str| {
            let mut at = &shipped;
            let parts: Vec<&str> = id.split('.').collect();
            for part in &parts[..parts.len() - 1] {
                match at.get(*part).and_then(toml::Value::as_table) {
                    Some(inner) => at = inner,
                    None => return false,
                }
            }
            at.get(parts[parts.len() - 1]).is_some_and(toml::Value::is_str)
        };
        for module in &MODULES {
            assert!(has(module.name), "{}", module.name);
            for button in module.buttons {
                assert!(has(button.id), "{}", button.id);
                let path = crate::assets::icon_path(button.icon);
                assert!(gpui::AssetSource::load(&crate::assets::Assets, &path).ok().flatten().is_some(), "{}", button.icon);
            }
        }
        for icon in ["eye", "eye-off", "grip-vertical", "palette", "rotate-ccw", "triangle-alert", "x", "undo-2", "download", "check", "life-buoy", "folder-open", "ellipsis", "message-circle-question-mark", "messages-square", "play", "skip-forward", "clock", "circle-dot"] {
            assert!(gpui::AssetSource::load(&crate::assets::Assets, &crate::assets::icon_path(icon)).ok().flatten().is_some(), "{icon}");
        }
    }
}
