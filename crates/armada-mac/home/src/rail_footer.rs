//! Shared bottom rail for onboarding and the workspace.

use gpui::{div, svg, prelude::*, AnyElement, App, Bounds, Context, Div, FocusHandle, MouseButton, Pixels, Role, Stateful, Window};
use gpui_component::{button::{Button, ButtonVariants}, Disableable};

use armada_mac_ui::tokens::Tokens;

pub struct State {
    pub menu_open: bool,
    status_hovered: bool,
    status_open: bool,
    status_focus: FocusHandle,
}

impl State {
    pub fn new(cx: &mut App) -> Self {
        Self { menu_open: false, status_hovered: false, status_open: false, status_focus: cx.focus_handle() }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Action {
    ApplyUpdate,
    Updates,
    Settings,
}

pub struct Appearance<'a> {
    pub look: &'a Tokens,
    pub width: Pixels,
    pub available: bool,
    pub includes_fleet: bool,
    pub show_menu: bool,
}

pub fn render<T: 'static>(
    appearance: Appearance<'_>,
    state: &State,
    word: impl Fn(&'static str) -> &'static str,
    label: impl Fn(Stateful<Div>, Role, &'static str) -> AnyElement,
    bounds: fn(&Window, &App, Role, &str) -> Option<Bounds<Pixels>>,
    state_of: fn(&mut T) -> &mut State,
    navigate: fn(&mut T, Action, &mut Window, &mut Context<T>),
    cx: &mut Context<T>,
) -> Div {
    let Appearance { look, width, available, includes_fleet, show_menu } = appearance;
    let length = |key| look.length(key);
    let color = |key| look.color(key);
    let icon = |name, tone| svg().path(format!("icons/{name}.svg")).size(length("glyph-size"))
        .text_color(color(tone)).flex_none();
    let quiet = |text| div().text_color(color("on-surface-variant")).text_size(length("small-text"))
        .line_height(length("small-line")).child(text);
    let footer = div().flex().flex_col().gap(length("nav-row-vertical"))
        .border_t(length("hairline")).border_color(color("outline-variant"))
        .pt(length("item-gap"));
    let banner = available.then(|| {
        let update = Button::new("rail.update-now").primary().w_full()
            .h(length("rail-update-action")).px(length("item-gap"))
            .accessibility_label(word("preview_update.update_now"))
            .child(div().text_size(length("label-text")).font_weight(look.weight("title-weight"))
                .child(word("preview_update.update_now")))
            .bg(color("primary")).text_color(color("on-primary"))
            .on_click(cx.listener(move |this, _, window, cx| navigate(this, Action::ApplyUpdate, window, cx)));
        let details = Button::new("rail.update-details").w_full().h(length("rail-update-action"))
            .px(length("item-gap")).accessibility_label(word("preview_update.details"))
            .child(div().text_size(length("label-text")).font_weight(look.weight("title-weight"))
                .child(word("preview_update.details")))
            .on_click(cx.listener(move |this, _, window, cx| navigate(this, Action::Updates, window, cx)));
        armada_mac_ui::chartroom::ready_update_card(look, width < length("rail-update-stack"),
            word("home_blocks.restart"), word(if includes_fleet {
                "home_blocks.restart_detail"
            } else {
                "preview_update.rail_detail"
            }), label(div().id("rail.update-now-label").child(update), Role::Button, word("preview_update.update_now")), label(div().id("rail.details").child(details),
                Role::Button, word("preview_update.details")))
    });
    let status_focus = color("surface-container-high");
    let status_hover = color("surface-container-low");
    let status = div().id("rail.main-status").relative().flex().items_center().gap(length("item-radius"))
        .px(length("item-radius")).py(length("nav-row-vertical")).rounded(length("item-radius"))
        .when(show_menu, |row| row.track_focus(&state.status_focus).tab_stop(true)
            .focus(move |style| style.bg(status_focus))
            .on_key_down(cx.listener(move |this, event: &gpui::KeyDownEvent, _, cx| {
                let state = state_of(this);
                if state.menu_open {
                    return;
                }
                match event.keystroke.key.as_str() {
                    "enter" | "space" => state.status_open = !state.status_open,
                    "escape" if state.status_open => state.status_open = false,
                    _ => return,
                }
                cx.stop_propagation();
                cx.notify();
            }))
            .on_mouse_down_out(cx.listener(move |this, _, _, cx| {
                let state = state_of(this);
                if state.status_open {
                    state.status_open = false;
                    cx.notify();
                }
            })))
        .when(!state.menu_open, |row| row
            .hover(move |style| style.bg(status_hover))
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                let state = state_of(this);
                if !state.menu_open && state.status_hovered != *hovered {
                    state.status_hovered = *hovered;
                    cx.notify();
                }
            })))
        .child(div().w(length("card-padding")).flex().justify_center()
            .child(div().size(length("status-dot")).rounded(length("pill-radius")).bg(color("success"))))
        .child(quiet(word("home_blocks.healthy")).flex_1().text_size(length("label-text"))
            .text_color(color("success")))
        .when(show_menu, |row| row.child(quiet(word("rail.main_revision"))
            .font_family("Fragment Mono").text_size(length("label-text"))))
        .when(show_menu && !state.menu_open && (state.status_hovered || state.status_open), |row| {
            // Keep the positioning box separate from the label and the card's content.
            let card = div().id("rail.main-status-detail").flex().flex_col().gap(length("nav-row-vertical"))
                .p(length("rail-padding")).bg(color("surface-container-high"))
                .border(length("hairline")).border_color(color("outline-variant"))
                .rounded(length("panel-radius")).shadow(look.overlay_shadow())
                .child(div().flex().justify_between().gap(length("item-gap"))
                    .font_family("Fragment Mono").text_size(length("label-text")).line_height(length("date-line"))
                    .child(div().text_color(color("success")).child(word("rail.main_last_merged")))
                    .child(div().flex_none().text_color(color("on-surface-variant")).child(word("rail.main_when"))))
                .child(div().font_family("Voyage Label").font_weight(look.weight("title-weight"))
                    .text_size(length("body-text")).line_height(length("body-line"))
                    .text_color(color("on-surface")).child(word("rail.main_change")))
                .child(quiet(word("rail.main_checks")).font_family("Maritime Body"));
            row.child(gpui::deferred(div().absolute().bottom_full().left_0()
                .mb(length("nav-row-vertical")).w(length("rail-status-tooltip"))
                .child(label(card, Role::Tooltip, word("rail.main_last_merged")))))
        });
    let status = label(status, Role::Status, word("home_blocks.healthy"));
    let menu_name = word("rail.menu");
    let menu = label(div().id("rail.menu")
        .on_key_down(cx.listener(move |this, event: &gpui::KeyDownEvent, _, cx| {
            let state = state_of(this);
            if event.keystroke.key == "escape" && state.menu_open {
                state.menu_open = false;
                cx.stop_propagation();
                cx.notify();
            }
        }))
        .child(Button::new("rail.menu-toggle").ghost().w_full()
        .accessibility_label(menu_name)
        .child(div().w_full().flex().items_center().justify_between()
            .text_color(color("on-surface-variant"))
            .child(div().flex().items_center().gap(length("item-gap") + length("caption-gap"))
                .child(icon("menu", "on-surface-variant")).child(word("rail.menu")))
            .child(icon("chevrons-up-down", "on-surface-variant")))
        .on_click(cx.listener(move |this, _, _, cx| {
            let state = state_of(this);
            state.menu_open = !state.menu_open;
            if state.menu_open {
                state.status_hovered = false;
                state.status_open = false;
            }
            cx.notify();
        }))), Role::Button, menu_name);
    footer.children(banner).child(status)
        .when(show_menu, |footer| footer.child(div().id("rail.menu-area").relative()
            .when(state.menu_open, |row| row.child(div().id("rail.menu-popup").occlude()
                .on_mouse_down_out(cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                    // The trigger owns its own toggle even though it sits outside the popup.
                    let on_trigger = bounds(window, cx, Role::Button, menu_name)
                        .is_some_and(|trigger| trigger.contains(&event.position));
                    if event.button == MouseButton::Left && !on_trigger {
                        state_of(this).menu_open = false;
                        cx.notify();
                    }
                }))
                .absolute().bottom_full().mb(length("caption-gap")).w_full()
                .p(length("caption-gap")).text_size(length("small-text"))
                .text_color(color("on-surface-variant")).bg(color("surface-container-high"))
                .border(length("hairline")).border_color(color("outline-variant"))
                .rounded(length("item-radius"))
                .children([
                    (Action::Settings, "rail.settings", "settings"),
                    (Action::Updates, "rail.update", "download"),
                ].into_iter().map(|(action, key, glyph)| {
                    let ready = action == Action::Updates && available;
                    let button = Button::new(key).ghost().w_full().accessibility_label(word(key))
                        .child(div().w_full().flex().items_center().gap(length("item-gap"))
                            .child(icon(glyph, if ready { "primary" } else { "on-surface-variant" }))
                            .child(div().flex_1().child(word(key)))
                            .when(ready, |row| row.child(div().size(length("status-dot"))
                                .rounded(length("pill-radius")).bg(color("primary")))))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            state_of(this).menu_open = false;
                            navigate(this, action, window, cx);
                            cx.notify();
                        }));
                    label(div().id(key).child(armada_mac_ui::interaction::hover_feedback(look, key, true, button)),
                        Role::Button, word(key))
                }))
                .child(div().flex().items_center().gap(length("item-gap")).p(length("item-gap"))
                    .child(icon("moon", "on-surface-variant"))
                    .child(div().flex_1().child(word("rail.theme")))
                    .child(quiet(word("rail.dark"))))
                .child(div().border_t(length("hairline")).border_color(color("outline-variant"))
                    .child(Button::new("rail.sign-in").ghost().w_full()
                        .accessibility_label(word("rail.sign_in")).disabled(true)
                        .child(div().w_full().flex().items_center().gap(length("item-gap"))
                            .child(icon("log-in", "on-surface-variant")).child(word("rail.sign_in")))))))
            .child(armada_mac_ui::interaction::hover_feedback(look, "rail.menu", true, menu))))
}
