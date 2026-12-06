//! The Colour bar under a picked part: what its colour is now, the theme's colours by role, and a custom picker
//! that is always open. It changes only the part's `colour` field, a token's name or a `#RRGGBB`, kept in the
//! layout as any field is.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{canvas, div, prelude::*, px, AnyElement, Bounds, Context, DispatchPhase, Entity, Hsla, MouseButton, MouseMoveEvent, MouseUpEvent, Pixels, Point, Role, SharedString, Subscription, Window};
use gpui_component::input::{Input, InputEvent, InputState};
use serde_json::Value;

use super::kit::{icon, tip};
use super::pick::{Bar, Part};
use super::tokens::{app_look, TYPE_CODE_SIZE};
use super::Customise;
use crate::labels::labelled;
use crate::look::{hex_colour, hue_pieces, square_washes, token, Hsv, Look};
use crate::{prefs, words};

/// Which of the picker's two surfaces the pointer is dragging.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Drag {
    Square,
    Hue,
}

/// The picker's colour while he mixes it, the box its hex is typed in, and where its square and strip were drawn.
pub struct Mixing {
    hsv: Hsv,
    drag: Option<Drag>,
    hex: Entity<InputState>,
    _events: Subscription,
    square: Rc<Cell<Bounds<Pixels>>>,
    strip: Rc<Cell<Bounds<Pixels>>>,
}

impl Mixing {
    /// The picker on `current`, the part's colour field, or on the accent where it has none.
    pub fn new(current: &str, window: &mut Window, cx: &mut Context<Customise>) -> Mixing {
        let look = app_look(cx);
        let hsv = Hsv::of(look.colour_of(current).unwrap_or(look.color(token::ACCENT)));
        let hex = cx.new(|cx| InputState::new(window, cx).default_value(hsv.hex()));
        let events = cx.subscribe_in(&hex, window, |this, _, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                this.commit_hex(window, cx);
            }
        });
        hex.update(cx, |hex, cx| hex.focus(window, cx));
        Mixing { hsv, drag: None, hex, _events: events, square: Rc::default(), strip: Rc::default() }
    }
}

impl Customise {
    fn mixing(&mut self) -> Option<&mut Mixing> {
        match self.pick.picked.as_mut()?.bar.as_mut()? {
            Bar::Colour(mixing) => Some(mixing),
            _ => None,
        }
    }

    /// The hex box kept: a `#RRGGBB`, or a theme colour by name. Anything else puts the box back.
    fn commit_hex(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mixing) = self.mixing() else { return };
        let text = mixing.hex.read(cx).value().trim().to_string();
        let before = mixing.hsv;
        // A box he left as it was, by Enter or by pressing elsewhere, changes nothing.
        if text.eq_ignore_ascii_case(&before.hex()) {
            return;
        }
        let look = app_look(cx);
        let value = match hex_colour(&text) {
            Some(colour) => Some((Hsv::of(colour), Value::String(Hsv::of(colour).hex()))),
            None => look.color_named(&text).ok().map(|colour| (Hsv::of(colour), Value::String(text.clone()))),
        };
        match value {
            Some((hsv, value)) => {
                if self.part_colour_value() == Some(&value) {
                    return;
                }
                self.set_mixed(hsv, window, cx);
                self.set_part_colour(value, cx);
            }
            None => self.set_mixed(before, window, cx),
        }
    }

    /// What `block`'s colour field holds: a token's name, a `#RRGGBB`, or nothing.
    pub fn part_colour(&self, block: &str) -> &str {
        self.field(block, "colour").and_then(Value::as_str).unwrap_or("")
    }

    /// The picked part's colour set to `value`. Null puts it back as it ships.
    pub fn set_part_colour(&mut self, value: Value, cx: &mut Context<Self>) {
        let Some(part) = self.picked_part().cloned() else { return };
        self.set_part_field(&part, "colour", value, cx);
    }

    fn part_colour_value(&self) -> Option<&Value> {
        self.picked_part().and_then(|part| self.field(part.block, "colour"))
    }

    /// The picker on `hsv`, its hex box saying so.
    fn set_mixed(&mut self, hsv: Hsv, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mixing) = self.mixing() else { return };
        mixing.hsv = hsv;
        let hex = mixing.hex.clone();
        hex.update(cx, |hex, cx| hex.set_value(hsv.hex(), window, cx));
        cx.notify();
    }

    /// A theme colour pressed: the part takes the token's name, and the picker its colour.
    fn take_token(&mut self, name: &str, colour: Hsla, window: &mut Window, cx: &mut Context<Self>) {
        self.set_mixed(Hsv::of(colour), window, cx);
        self.set_part_colour(Value::String(name.to_string()), cx);
    }

    fn drag_start(&mut self, drag: Drag, at: Point<Pixels>, cx: &mut Context<Self>) {
        if let Some(mixing) = self.mixing() {
            mixing.drag = Some(drag);
        }
        self.drag_to(at, cx);
    }

    /// The pointer at `at` while dragging: the picker follows; the part waits for the pointer to let go.
    fn drag_to(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(mixing) = self.mixing() else { return };
        let share = |bounds: Bounds<Pixels>, x: bool| {
            let (from, span, to) = if x { (bounds.left(), bounds.size.width, at.x) } else { (bounds.top(), bounds.size.height, at.y) };
            if span <= Pixels::ZERO { 0. } else { ((to - from) / span).clamp(0., 1.) }
        };
        match mixing.drag {
            Some(Drag::Square) => {
                let square = mixing.square.get();
                mixing.hsv.s = share(square, true);
                mixing.hsv.v = 1. - share(square, false);
            }
            Some(Drag::Hue) => mixing.hsv.h = share(mixing.strip.get(), true).min(0.9999),
            None => return,
        }
        cx.notify();
    }

    /// The pointer let go: the part takes the colour he mixed.
    fn drag_end(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mixing) = self.mixing() else { return };
        if mixing.drag.take().is_none() {
            return;
        }
        let hsv = mixing.hsv;
        self.set_mixed(hsv, window, cx);
        self.set_part_colour(Value::String(hsv.hex()), cx);
    }
}

/// The bar's face for `part`, mixed in `mixing`.
pub fn draw(customise: &Entity<Customise>, mixing: &Mixing, part: &Part, this: &Customise, look: &Look) -> AnyElement {
    let value = part.colour_key(this);
    let colour = prefs::get();
    let swatch = px(colour.colour.swatch);
    let custom = value.starts_with('#');
    let shown = if mixing.drag.is_some() || custom { Some(mixing.hsv.to_hsla()) } else { look.colour_of(value) };
    let mut rows = vec![top(customise, value, shown, custom, !this.part_colour(part.block).is_empty(), look)];
    for role in &colour.colour.roles {
        let name = words::find(&format!("colour.role.{}", role.name)).unwrap_or(role.name.as_str());
        let swatches = role.tokens.iter().filter_map(|token_name| {
            let hue = look.color_named(token_name).ok()?;
            Some(theme_swatch(customise, token_name, hue, value == token_name, swatch, look))
        });
        rows.push(
            div()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .child(div().flex_none().w(look.length(token::SPACE_12) + look.length(token::SPACE_4)).text_color(look.color(token::FG_MUTED)).child(SharedString::from(name.to_string())))
                .child(div().flex().flex_wrap().gap(look.length(token::SPACE_1)).children(swatches))
                .into_any_element(),
        );
    }
    rows.push(picker(customise, mixing, look));
    rows.push(hex_row(mixing, look));
    div().flex().flex_col().gap(look.length(token::SPACE_3)).children(rows).into_any_element()
}

/// The colour now: a swatch, its name, its key in mono, and Reset where he set one.
fn top(customise: &Entity<Customise>, value: &str, shown: Option<Hsla>, custom: bool, overridden: bool, look: &Look) -> AnyElement {
    let name: SharedString = if value.is_empty() {
        words::get("colour.shipped").into()
    } else if custom {
        words::get("colour.custom").into()
    } else {
        words::find(&format!("colour.name.{value}")).unwrap_or(value).to_string().into()
    };
    let mono = look.font_stack(token::FONT_MONO).into_iter().next();
    let blank = look.color(token::BORDER_STRONG);
    let swatch = div().flex_none().size(look.length(token::SPACE_4)).rounded(look.length(token::RADIUS_SM)).bg(shown.unwrap_or(blank)).border(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_DEFAULT));
    let resetting = customise.clone();
    let hover = look.color(token::BG_HOVER);
    let face = div().id("colour-reset").flex_none().flex().items_center()
        .h(look.length(token::H_CONTROL)).px(look.length(token::SPACE_2))
        .rounded(look.length(token::RADIUS_MD))
        .text_color(look.color(if overridden { token::ACCENT } else { token::FG_SUBTLE }))
        .child(words::get("colour.reset"));
    let reset = if overridden {
        super::kit::interactive(face, look).cursor_pointer().hover(move |style| style.bg(hover))
            .tooltip(tip(words::get("colour.reset_tip")))
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                resetting.update(cx, |this, cx| {
                    this.set_part_colour(Value::Null, cx);
                    if let Some(part) = this.picked_part() {
                        let look = app_look(cx);
                        let colour = look.colour_of(part.colour_key(this)).unwrap_or(look.color(token::ACCENT));
                        this.set_mixed(Hsv::of(colour), window, cx);
                    }
                });
            })
    } else { face };
    div()
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_2))
        .child(swatch)
        .child(div().flex_none().child(name))
        .child(div().flex_1().min_w_0().truncate().when_some(mono, |key, font| key.font_family(font)).text_size(look.length(TYPE_CODE_SIZE)).text_color(look.color(token::FG_MUTED)).child(SharedString::from(value.to_string())))
        .child(labelled(reset, Role::Button, words::get("colour.reset")))
        .into_any_element()
}

/// One theme colour: pressed, the part takes it. The one it has wears a check and a ring.
fn theme_swatch(customise: &Entity<Customise>, name: &str, hue: Hsla, chosen: bool, across: Pixels, look: &Look) -> AnyElement {
    let customise = customise.clone();
    let token_name = name.to_string();
    let word = words::find(&format!("colour.name.{name}")).unwrap_or(name).to_string();
    let ring = px(prefs::get().pick.ring_width);
    let press = super::kit::interactive(div().id(SharedString::from(format!("colour-{name}"))), look)
        .flex()
        .items_center()
        .justify_center()
        .size(across)
        .rounded(look.length(token::RADIUS_SM))
        .bg(hue)
        .hover({ let ink = look.color(token::FG_DEFAULT); move |style| style.border_color(ink) })
        .cursor_pointer()
        .border(if chosen { ring } else { look.length(token::BORDER_WIDTH) })
        .border_color(look.color(if chosen { token::FG_DEFAULT } else { token::BORDER_SUBTLE }))
        .when(chosen, |press| press.child(icon(look, "check", look.color(token::FG_INVERSE))))
        .tooltip(tip(word.clone()))
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            customise.update(cx, |this, cx| this.take_token(&token_name, hue, window, cx));
        });
    labelled(press, Role::RadioButton, word).into_any_element()
}

/// Arrow keys adjust the same HSV values as the pointer. Shift makes a larger step.
fn slider(id: &'static str, which: Drag, customise: &Entity<Customise>, look: &Look) -> gpui::Stateful<gpui::Div> {
    let customise = customise.clone();
    let ring = look.color(token::FG_DEFAULT);
    let width = look.length(token::BORDER_WIDTH);
    div().id(id).focusable().tab_stop(true)
        .focus_visible(move |style| style.border(width).border_color(ring))
        .hover(move |style| style.border(width).border_color(ring))
        .active(move |style| style.border(width).border_color(ring))
        .on_key_down(move |event, window, cx| {
            let step = if event.keystroke.modifiers.shift { 0.1 } else { 0.01 };
            customise.update(cx, |this, cx| {
                let Some(mixing) = this.mixing() else { return };
                let mut hsv = mixing.hsv;
                match (which, event.keystroke.key.as_str()) {
                    (Drag::Square, "left") => hsv.s = (hsv.s - step).max(0.),
                    (Drag::Square, "right") => hsv.s = (hsv.s + step).min(1.),
                    (Drag::Square, "up") => hsv.v = (hsv.v + step).min(1.),
                    (Drag::Square, "down") => hsv.v = (hsv.v - step).max(0.),
                    (Drag::Hue, "left") => hsv.h = (hsv.h - step).rem_euclid(1.),
                    (Drag::Hue, "right") => hsv.h = (hsv.h + step).rem_euclid(1.),
                    _ => return,
                }
                cx.stop_propagation();
                this.set_mixed(hsv, window, cx);
                this.set_part_colour(Value::String(hsv.hex()), cx);
            });
        })
}

/// The custom picker: saturation and value in a square, hue in a strip, each with a knob.
fn picker(customise: &Entity<Customise>, mixing: &Mixing, look: &Look) -> AnyElement {
    let sizes = &prefs::get().colour;
    let (width, height, knob) = (px(sizes.sv_width), px(sizes.sv_height), px(sizes.knob));
    let hsv = mixing.hsv;
    let [across, down] = square_washes();
    let (square_seen, strip_seen) = (mixing.square.clone(), mixing.strip.clone());
    let knob_at = |x: Pixels, y: Pixels| {
        div()
            .absolute()
            .left(x - knob * 0.5)
            .top(y - knob * 0.5)
            .size(knob)
            .rounded(knob)
            .border(px(prefs::get().pick.ring_width))
            .border_color(look.color(token::FG_INVERSE))
            .bg(hsv.to_hsla())
            .shadow(look.shadows(token::SHADOW_CARD))
    };
    let pressing = customise.clone();
    let square = slider("colour-square", Drag::Square, customise, look)
        .relative()
        .w(width)
        .h(height)
        .rounded(look.length(token::RADIUS_SM))
        .bg(hsv.pure())
        .cursor_pointer()
        .child(div().absolute().top_0().left_0().size_full().rounded(look.length(token::RADIUS_SM)).bg(across))
        .child(div().absolute().top_0().left_0().size_full().rounded(look.length(token::RADIUS_SM)).bg(down))
        .child(canvas(move |bounds, _, _| square_seen.set(bounds), |_, _, _, _| {}).absolute().top_0().left_0().size_full())
        .child(knob_at(width * hsv.s, height * (1. - hsv.v)))
        .on_mouse_down(MouseButton::Left, move |event, _, cx| {
            cx.stop_propagation();
            pressing.update(cx, |this, cx| this.drag_start(Drag::Square, event.position, cx));
        });
    let pressing = customise.clone();
    let strip = slider("colour-hue", Drag::Hue, customise, look)
        .relative()
        .flex()
        .w(width)
        .h(px(sizes.hue_height))
        .cursor_pointer()
        .children(hue_pieces().into_iter().map(|piece| div().flex_1().h_full().bg(piece)))
        .child(canvas(move |bounds, _, _| strip_seen.set(bounds), |_, _, _, _| {}).absolute().top_0().left_0().size_full())
        .child(knob_at(width * hsv.h, px(sizes.hue_height) * 0.5))
        .on_mouse_down(MouseButton::Left, move |event, _, cx| {
            cx.stop_propagation();
            pressing.update(cx, |this, cx| this.drag_start(Drag::Hue, event.position, cx));
        });
    // While a drag is under way the pointer is heard wherever it goes, and letting go ends it.
    let dragging = mixing.drag.is_some().then(|| {
        let (moving, letting) = (customise.clone(), customise.clone());
        canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture {
                        moving.update(cx, |this, cx| this.drag_to(event.position, cx));
                    }
                });
                window.on_mouse_event(move |_: &MouseUpEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture {
                        letting.update(cx, |this, cx| this.drag_end(window, cx));
                    }
                });
            },
        )
        .absolute()
        .size_full()
    });
    div()
        .relative()
        .flex()
        .flex_col()
        .gap(look.length(token::SPACE_2))
        .child(labelled(square, Role::Slider, words::get("colour.square")))
        .child(labelled(strip, Role::Slider, words::get("colour.hue")))
        .children(dragging)
        .into_any_element()
}

/// The custom colour in hex, editable directly.
fn hex_row(mixing: &Mixing, look: &Look) -> AnyElement {
    let mono = look.font_stack(token::FONT_MONO).into_iter().next();
    let field = div()
        .id("colour-hex")
        .w(look.length(token::SPACE_12) * 2.)
        .rounded(look.length(token::RADIUS_SM))
        .border(look.length(token::BORDER_WIDTH))
        .border_color(look.color(token::BORDER_DEFAULT))
        .bg(look.color(token::BG_BASE))
        .when_some(mono, |field, font| field.font_family(font))
        .child(Input::new(&mixing.hex).appearance(false));

    div()
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_2))
        .child(div().text_color(look.color(token::FG_MUTED)).child(words::get("colour.hex")))
        .child(labelled(field, Role::TextInput, words::get("colour.hex")))

        .into_any_element()
}

pub(super) fn custom_chip(look: &Look) -> AnyElement {
    let caution = look.color(token::NOTICE_CAUTION);
    let chip = div()
        .id("colour-not-theme")
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_1))
        .px(look.length(token::SPACE_2))
        .rounded(look.length(token::RADIUS_SM))
        .bg(look.color(token::NOTICE_CAUTION_BG))
        .text_color(caution)
        .text_size(look.length(token::TEXT_XS))
        .child(icon(look, "triangle-alert", caution))
        .child(words::get("colour.not_theme"))
        .tooltip(tip(words::get("colour.not_theme_tip")));
    labelled(chip, Role::Status, words::get("colour.not_theme")).into_any_element()
}
