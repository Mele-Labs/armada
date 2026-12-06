//! The token panel: the values a module draws with, or every module's, each as text he can change. A change is
//! drawn at once on the real window and saved; Reset takes a value back to the theme's. A value he set that is
//! hard to read on its ground is warned of, and so is one the look can't read. What `look.toml` holds is shown
//! as it is, so a hand edit to the file shows here too.

use gpui::{div, prelude::*, AnyElement, Context, Entity, FocusHandle, Focusable, FontWeight, Role, SharedString, Subscription, Window};
use gpui_component::input::{Input, InputEvent, InputState};

use super::kit::{icon, tip};
use super::tokens::{app_look, contrast, look_for, DENSITY, TYPE_BODY_FONT, TYPE_BODY_SIZE, TYPE_CODE_FONT, TYPE_CODE_SIZE, TYPE_HEADING_FONT, TYPE_HEADING_SIZE, TYPE_LABEL_FONT, TYPE_LABEL_SIZE};
use super::{Customise, PanelFor, Setup};
use crate::labels::labelled;
use crate::look::{token, Look, Token};
use crate::modules::{spec, MODULES};
use crate::{prefs, words};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Group {
    Colours,
    Type,
    Spacing,
    Borders,
    Weight,
    Density,
}

const GROUPS: [(Group, &str); 6] = [
    (Group::Colours, "tokens.colours"),
    (Group::Type, "tokens.type"),
    (Group::Spacing, "tokens.spacing"),
    (Group::Borders, "tokens.borders"),
    (Group::Weight, "tokens.weight"),
    (Group::Density, "tokens.density"),
];

/// Each type role's font and size.
const ROLES: [(&str, Token, Token); 4] = [
    ("body", TYPE_BODY_FONT, TYPE_BODY_SIZE),
    ("heading", TYPE_HEADING_FONT, TYPE_HEADING_SIZE),
    ("code", TYPE_CODE_FONT, TYPE_CODE_SIZE),
    ("label", TYPE_LABEL_FONT, TYPE_LABEL_SIZE),
];

/// The values the panel lists for `scope`, by group: a module's own, or every module's once each.
fn rows(scope: PanelFor) -> Vec<(Group, &'static str)> {
    let modules: Vec<_> = match scope {
        PanelFor::Module(id) => spec(id).into_iter().collect(),
        PanelFor::Everywhere => MODULES.iter().collect(),
    };
    let mut rows: Vec<(Group, &'static str)> = Vec::new();
    let mut add = |group: Group, name: &'static str| {
        if !rows.iter().any(|(_, kept)| *kept == name) {
            rows.push((group, name));
        }
    };
    for module in &modules {
        module.colours.iter().for_each(|one| add(Group::Colours, one.0));
    }
    for (role, font, size) in ROLES {
        if scope == PanelFor::Everywhere || modules.iter().any(|module| module.roles.contains(&role)) {
            add(Group::Type, font.0);
            add(Group::Type, size.0);
        }
    }
    for module in &modules {
        module.spacing.iter().for_each(|one| add(Group::Spacing, one.0));
    }
    for module in &modules {
        module.edges.iter().for_each(|one| add(Group::Borders, one.0));
    }
    for module in &modules {
        module.weights.iter().for_each(|one| add(Group::Weight, one.0));
    }
    add(Group::Density, DENSITY);
    rows
}

fn layer_of(scope: PanelFor) -> Option<&'static str> {
    match scope {
        PanelFor::Module(id) => Some(id),
        PanelFor::Everywhere => None,
    }
}

/// Whether `scope`'s own values hold `name`: what Reset takes away.
fn is_set(setup: &Setup, scope: PanelFor, name: &str) -> bool {
    setup.tokens.layer(layer_of(scope)).is_some_and(|layer| layer.contains_key(name))
}

/// The text a value is shown as: his own, or the theme's as it was written.
fn shown(setup: &Setup, scope: PanelFor, name: &str, look: &Look) -> String {
    if let Some(own) = setup.tokens.layer(layer_of(scope)).and_then(|layer| layer.get(name)) {
        return own.clone();
    }
    if name == DENSITY {
        return setup.tokens.everywhere.get(DENSITY).cloned().unwrap_or_else(|| "1".to_string());
    }
    look.declared(name).unwrap_or_default()
}

fn look_of(scope: PanelFor, cx: &gpui::App) -> Look {
    match scope {
        PanelFor::Module(id) => look_for(id, cx),
        PanelFor::Everywhere => app_look(cx),
    }
}

fn ground_of(scope: PanelFor) -> Token {
    match scope {
        PanelFor::Module(id) => spec(id).map_or(token::BG_BASE, |spec| spec.ground),
        PanelFor::Everywhere => token::BG_BASE,
    }
}

/// Why a value he set is warned of, if it is: the look can't read it, or it is hard to read on its ground.
fn warning(setup: &Setup, scope: PanelFor, name: &str, look: &Look) -> Option<&'static str> {
    if !is_set(setup, scope, name) {
        return None;
    }
    if name == DENSITY {
        let reads = setup.tokens.layer(layer_of(scope)).and_then(|layer| layer.get(DENSITY)).and_then(|text| text.trim().parse::<f32>().ok()).is_some_and(|by| by > 0.0);
        return (!reads).then_some("tokens.unreadable");
    }
    if look.unresolved().contains_key(name) {
        return Some("tokens.unreadable");
    }
    let ground = ground_of(scope);
    let (text, behind) = if name == ground.0 {
        (look.color(token::FG_DEFAULT), look.color(ground))
    } else if name == token::TEXT_ON_ACCENT.0 {
        (look.color(token::TEXT_ON_ACCENT), look.color(token::ACCENT))
    } else if name.starts_with("--fg-") {
        (look.color_named(name).ok()?, look.color(ground))
    } else {
        return None;
    };
    (contrast(text, behind) < prefs::get().customise.min_contrast).then_some("tokens.low_contrast")
}

pub struct TokenPanel {
    customise: Entity<Customise>,
    /// What the panel shows now.
    scope: Option<PanelFor>,
    /// The module last chosen, so This module is a press away from Everywhere.
    module: Option<&'static str>,
    inputs: Vec<(&'static str, Entity<InputState>)>,
    _input_events: Vec<Subscription>,
    _watch: Subscription,
    focus: FocusHandle,
}

impl TokenPanel {
    pub fn new(customise: Entity<Customise>, window: &mut Window, cx: &mut Context<Self>) -> TokenPanel {
        let watch = cx.observe_in(&customise, window, |this, _, window, cx| this.sync(window, cx));
        let mut this = TokenPanel { customise, scope: None, module: None, inputs: Vec::new(), _input_events: Vec::new(), _watch: watch, focus: cx.focus_handle() };
        this.sync(window, cx);
        this
    }

    /// Follow Customise: a new scope gets fresh boxes; otherwise each box he is not typing in shows what is in
    /// force, which is how a hand edit to look.toml reaches the panel.
    fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (scope, setup) = {
            let state = self.customise.read(cx);
            (state.panel(), state.setup().clone())
        };
        if let Some(PanelFor::Module(id)) = scope {
            self.module = Some(id);
        }
        if scope != self.scope {
            self.scope = scope;
            self.inputs.clear();
            self._input_events.clear();
            if let Some(scope) = scope {
                let look = look_of(scope, cx);
                for (_, name) in rows(scope) {
                    let value = shown(&setup, scope, name, &look);
                    let input = cx.new(|cx| InputState::new(window, cx).default_value(value));
                    let events = cx.subscribe_in(&input, window, move |this, input, event: &InputEvent, _, cx| {
                        if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                            this.commit(name, input, cx);
                        }
                    });
                    self.inputs.push((name, input));
                    self._input_events.push(events);
                }
            }
        } else if let Some(scope) = scope {
            let look = look_of(scope, cx);
            for (name, input) in &self.inputs {
                if input.focus_handle(cx).is_focused(window) {
                    continue;
                }
                let value = shown(&setup, scope, name, &look);
                if input.read(cx).value().as_ref() != value {
                    input.update(cx, |input, cx| input.set_value(value, window, cx));
                }
            }
        }
        cx.notify();
    }

    /// What `name`'s box holds, as its value. The text already in force changes nothing.
    fn commit(&mut self, name: &'static str, input: &Entity<InputState>, cx: &mut Context<Self>) {
        let Some(scope) = self.scope else { return };
        let value = input.read(cx).value().trim().to_string();
        let look = look_of(scope, cx);
        if value == shown(self.customise.read(cx).setup(), scope, name, &look) {
            return;
        }
        self.customise.update(cx, |this, cx| this.set_token(layer_of(scope), name, &value, cx));
    }

    fn reset(&mut self, name: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(scope) = self.scope else { return };
        self.customise.update(cx, |this, cx| this.reset_token(layer_of(scope), name, cx));
        let look = look_of(scope, cx);
        let value = shown(self.customise.read(cx).setup(), scope, name, &look);
        if let Some((_, input)) = self.inputs.iter().find(|(kept, _)| *kept == name) {
            input.update(cx, |input, cx| input.set_value(value, window, cx));
        }
    }

    fn row(&self, ix: usize, name: &'static str, input: &Entity<InputState>, scope: PanelFor, setup: &Setup, look: &Look, cx: &mut Context<Self>) -> AnyElement {
        let mono = look.font_stack(token::FONT_MONO).into_iter().next();
        let slot = || div().flex_none().flex().items_center().justify_center().size(look.length(token::SPACE_4));
        let swatch = (name != DENSITY).then(|| look.color_named(name).ok()).flatten().map(|colour| {
            div().size_full().rounded(look.length(token::RADIUS_SM)).bg(colour).border(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_STRONG))
        });
        let warned = warning(setup, scope, name, look).map(|said| {
            let glyph = div().id("warning").child(icon(look, "triangle-alert", look.color(token::STATUS_AWAITING_REVIEW))).tooltip(tip(words::get(said)));
            labelled(glyph, Role::Status, words::get(said))
        });
        let reset = is_set(setup, scope, name).then(|| {
            let press = div()
                .id("reset")
                .rounded(look.length(token::RADIUS_SM))
                .hover({
                    let hover = look.color(token::BG_HOVER);
                    move |style| style.bg(hover)
                })
                .child(icon(look, "rotate-ccw", look.color(token::FG_MUTED)))
                .tooltip(tip(words::get("tokens.reset_tip")))
                .on_click(cx.listener(move |this, _, window, cx| this.reset(name, window, cx)));
            labelled(press, Role::Button, format!("{} {name}", words::get("tokens.reset")))
        });
        let field = div()
            .id("value")
            .flex_1()
            .min_w_0()
            .rounded(look.length(token::RADIUS_SM))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(if is_set(setup, scope, name) { token::ACCENT } else { token::BORDER_SUBTLE }))
            .bg(look.color(token::BG_BASE))
            .child(Input::new(input).appearance(false));
        div()
            .id(("token-row", ix as u64))
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .py(look.length(token::SPACE_1))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .when_some(mono, |label, font| label.font_family(font))
                    .text_size(look.length(TYPE_CODE_SIZE))
                    .text_color(look.color(token::FG_MUTED))
                    .child(name),
            )
            .child(labelled(field, Role::TextInput, name))
            .child(slot().children(swatch))
            .child(slot().children(warned))
            .child(slot().children(reset))
            .into_any_element()
    }

    fn header(&self, scope: PanelFor, look: &Look, cx: &mut Context<Self>) -> AnyElement {
        let scope_chip = |id: &'static str, word: &'static str, to: PanelFor| {
            let chosen = scope == to;
            let press = div()
                .id(id)
                .px(look.length(token::SPACE_2))
                .py(look.length(token::SPACE_1))
                .rounded(look.length(token::RADIUS_SM))
                .text_size(look.length(TYPE_LABEL_SIZE))
                .text_color(look.color(if chosen { token::FG_DEFAULT } else { token::FG_MUTED }))
                .when(chosen, |chip| chip.bg(look.color(token::ACCENT_FAINT)).border(look.length(token::BORDER_WIDTH)).border_color(look.color(token::ACCENT)))
                .child(words::get(word))
                .on_click(cx.listener(move |this, _, _, cx| this.customise.update(cx, |customise, cx| customise.choose_panel(to, cx))));
            labelled(press, Role::Tab, words::get(word))
        };
        let close = div()
            .id("close")
            .rounded(look.length(token::RADIUS_SM))
            .hover({
                let hover = look.color(token::BG_HOVER);
                move |style| style.bg(hover)
            })
            .child(icon(look, "x", look.color(token::FG_MUTED)))
            .tooltip(tip(words::get("tokens.close")))
            .on_click(cx.listener(|this, _, _, cx| this.customise.update(cx, |customise, cx| customise.close(cx))));
        let subject = match scope {
            PanelFor::Module(id) => spec(id).map_or(words::get("module.unknown"), |spec| words::get(spec.name)),
            PanelFor::Everywhere => words::get("tokens.everywhere"),
        };
        let scopes = div()
            .id("token-scopes")
            .flex()
            .gap(look.length(token::SPACE_1))
            .when_some(self.module, |scopes, module| scopes.child(scope_chip("this-module", "tokens.this_module", PanelFor::Module(module))))
            .child(scope_chip("everywhere", "tokens.everywhere", PanelFor::Everywhere));
        div()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_2))
            .p(look.length(token::SPACE_4))
            .border_b(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_2))
                    .child(
                        div()
                            .flex_1()
                            .text_size(look.length(TYPE_HEADING_SIZE))
                            .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                            .child(format!("{} · {subject}", words::get("tokens.title"))),
                    )
                    .child(labelled(close, Role::Button, words::get("tokens.close"))),
            )
            .child(labelled(scopes, Role::TabList, words::get("tokens.title")))
            .into_any_element()
    }
}

impl Focusable for TokenPanel {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

/// The files with a line that doesn't read, each with TOML's reason: shown in the panel and the toolbar.
pub fn unread_notices(unread: &super::Unread, look: &Look) -> Vec<AnyElement> {
    let mono = look.font_stack(token::FONT_MONO).into_iter().next();
    unread
        .iter()
        .map(|(file, why)| {
            let said = format!("{} {file}", words::get("customise.unread"));
            let notice = div()
                .id(SharedString::from(format!("unread-{file}")))
                .flex()
                .items_start()
                .gap(look.length(token::SPACE_2))
                .p(look.length(token::SPACE_2))
                .rounded(look.length(token::RADIUS_SM))
                .bg(look.color(token::STATUS_AWAITING_REVIEW_BG))
                .child(icon(look, "triangle-alert", look.color(token::STATUS_AWAITING_REVIEW)))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .gap(look.length(token::SPACE_1))
                        .child(div().text_size(look.length(TYPE_LABEL_SIZE)).child(format!("{}: {file}", words::get("customise.unread"))))
                        .child(div().when_some(mono.clone(), |text, font| text.font_family(font)).text_size(look.length(TYPE_CODE_SIZE)).text_color(look.color(token::FG_MUTED)).child(why.clone())),
                );
            labelled(notice, Role::Alert, said).into_any_element()
        })
        .collect()
}

impl Render for TokenPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(scope) = self.scope else { return div().id("token-panel").into_any_element() };
        let chrome = app_look(cx);
        let look = look_of(scope, cx);
        let (setup, unread) = {
            let state = self.customise.read(cx);
            (state.setup().clone(), state.unread().clone())
        };
        let mut body: Vec<AnyElement> = unread_notices(&unread, &chrome);
        let listed = rows(scope);
        let mut ix = 0;
        for (group, word) in GROUPS {
            let mine: Vec<&'static str> = listed.iter().filter(|(kept, _)| *kept == group).map(|(_, name)| *name).collect();
            if mine.is_empty() {
                continue;
            }
            body.push(
                div()
                    .pt(look.length(token::SPACE_3))
                    .pb(look.length(token::SPACE_1))
                    .text_size(chrome.length(TYPE_LABEL_SIZE))
                    .font_weight(FontWeight(chrome.number(token::WEIGHT_MEDIUM)))
                    .text_color(chrome.color(token::FG_MUTED))
                    .child(words::get(word))
                    .into_any_element(),
            );
            for name in mine {
                if let Some(input) = self.inputs.iter().find(|(kept, _)| *kept == name).map(|(_, input)| input.clone()) {
                    body.push(self.row(ix, name, &input, scope, &setup, &look, cx));
                    ix += 1;
                }
            }
        }
        let header = self.header(scope, &chrome, cx);
        let body_font = chrome.font_stack(TYPE_BODY_FONT).into_iter().next();
        let sheet = div()
            .id("token-panel")
            .track_focus(&self.focus)
            .flex()
            .flex_col()
            .h_full()
            .w(chrome.length(token::W_SHEET))
            .bg(chrome.color(token::SURFACE_FLOATING))
            .border_l(chrome.length(token::BORDER_WIDTH))
            .border_color(chrome.color(token::BORDER_SUBTLE))
            .shadow(chrome.shadows(token::SHADOW_OVERLAY))
            .text_color(chrome.color(token::FG_DEFAULT))
            .when_some(body_font, |sheet, font| sheet.font_family(font))
            .text_size(chrome.length(TYPE_BODY_SIZE))
            .child(header)
            .child(div().id("token-rows").flex_1().min_h_0().overflow_y_scroll().px(chrome.length(token::SPACE_4)).pb(chrome.length(token::SPACE_4)).children(body));
        labelled(sheet, Role::Dialog, words::get("tokens.title")).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_module_lists_what_it_reads_and_everywhere_lists_each_value_once() {
        let rail = rows(PanelFor::Module("rail"));
        assert!(rail.contains(&(Group::Colours, token::ACCENT.0)));
        assert!(rail.contains(&(Group::Type, TYPE_LABEL_SIZE.0)));
        assert!(!rail.iter().any(|(_, name)| *name == TYPE_HEADING_SIZE.0), "the rail sets no headings");
        assert_eq!(rail.last(), Some(&(Group::Density, DENSITY)));
        let everywhere = rows(PanelFor::Everywhere);
        let mut names: Vec<_> = everywhere.iter().map(|(_, name)| *name).collect();
        let listed = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), listed);
        assert!(everywhere.contains(&(Group::Type, TYPE_HEADING_FONT.0)));
    }

    #[test]
    fn only_a_value_he_set_is_warned_of() {
        let theme = Look::dark();
        let mut setup = Setup::shipped();
        let scope = PanelFor::Everywhere;
        assert_eq!(warning(&setup, scope, token::FG_DEFAULT.0, &theme), None);
        setup.tokens.everywhere.insert(token::FG_DEFAULT.0.into(), theme.declared(token::BG_BASE.0).unwrap_or_default());
        let laid = theme.laid_over(setup.tokens.everywhere.clone());
        assert_eq!(warning(&setup, scope, token::FG_DEFAULT.0, &laid), Some("tokens.low_contrast"));
        setup.tokens.everywhere.insert(DENSITY.into(), "wide".into());
        assert_eq!(warning(&setup, scope, DENSITY, &laid), Some("tokens.unreadable"));
    }
}
