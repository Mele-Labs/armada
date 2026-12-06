//! What stands over a part while it is picked, drawn by the window over everything else: the ring that fills while
//! a part is held, the part's right-click menu, the toolbar centred above it, and the bar under it (Rename, Colour
//! or a note asking for a change), and the keys that work them.

use std::f32::consts::TAU;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    anchored, canvas, deferred, div, point, prelude::*, px, Action, AnyElement, App, Bounds, ClickEvent, Context, DispatchPhase, Div, Entity, FontWeight, Hsla, KeyBinding,
    KeyBindingContextPredicate, MouseButton, MouseMoveEvent, MouseUpEvent, PathBuilder, Pixels, Role, SharedString, Stateful, Window,
};
use gpui_component::input::{Input, InputState};

use super::kit::{icon, tip};
use super::pick::{AskPart, Bar, BarKind, CloseBar, ColourPart, DonePart, FieldsPart, HidePart, Part, PickPart, RenamePart, SendNote, BAR, TOOLBAR};
use super::{colour, note, Customise};
use crate::button_row::menu::{item, menu_box};
use crate::labels::labelled;
use crate::look::{token, Look};
use crate::{prefs, words};

/// Bind the keys the app's settings name for picking and the toolbar. Esc on the toolbar is Done; in a bar it shuts
/// the bar alone.
pub fn bind(cx: &mut App) {
    let keys = &prefs::get().keys;
    let wanted: [(&str, Box<dyn Action>, &str); 10] = [
        (&keys.pick, Box::new(PickPart), crate::shell::CONTEXT),
        (&keys.rename, Box::new(RenamePart), TOOLBAR),
        (&keys.colour, Box::new(ColourPart), TOOLBAR),
        (&keys.hide, Box::new(HidePart), TOOLBAR),
        (&keys.fields, Box::new(FieldsPart), TOOLBAR),
        (&keys.ask, Box::new(AskPart), TOOLBAR),
        (&keys.done, Box::new(DonePart), TOOLBAR),
        (&keys.close, Box::new(DonePart), TOOLBAR),
        (&keys.close, Box::new(CloseBar), BAR),
        (&keys.send, Box::new(SendNote), BAR),
    ];
    let mut bound = Vec::new();
    for (keystroke, action, context) in wanted {
        let context = KeyBindingContextPredicate::parse(context).ok().map(Rc::new);
        match KeyBinding::load(keystroke, action, context, false, None, cx) {
            Ok(binding) => bound.push(binding),
            Err(why) => crate::log::warn("a key in the app's settings did not parse and is not bound", [("key", keystroke.to_string().into()), ("why", why.to_string().into())]),
        }
    }
    cx.bind_keys(bound);
}

/// Everything over the picked or held part, in the order it is drawn.
pub fn draw(customise: &Entity<Customise>, look: &Look, cx: &App) -> Vec<AnyElement> {
    let mut drawn = Vec::new();
    drawn.extend(hold_ring(customise, look, cx));
    drawn.extend(menu(customise, look, cx));
    drawn.extend(toolbar(customise, look, cx));
    drawn
}

/// The ring under the pointer that fills while a part is held. It shows only after `ring_after_ms`, so a plain press
/// draws none, and it hears the pointer leave or let go wherever it is.
fn hold_ring(customise: &Entity<Customise>, look: &Look, cx: &App) -> Option<AnyElement> {
    let hold = customise.read(cx).picking().hold.as_ref()?;
    let pick = &prefs::get().pick;
    let across = px(pick.hold_ring);
    let (started, at) = (hold.started, hold.at);
    let (track, fill) = (look.color(token::BORDER_SUBTLE), look.color(token::ACCENT));
    let width = px(pick.ring_width);
    let calm = cx.reduce_motion();
    let (moving, letting) = (customise.clone(), customise.clone());
    let ring = canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let lapsed = started.elapsed();
            let after = Duration::from_millis(pick.ring_after_ms);
            if lapsed >= after && !calm {
                let span = Duration::from_millis(pick.hold_ms.saturating_sub(pick.ring_after_ms).max(1));
                let done = ((lapsed - after).as_secs_f32() / span.as_secs_f32()).clamp(0., 1.);
                paint_ring(bounds, width, 1., track, window);
                paint_ring(bounds, width, done, fill, window);
            }
            if !calm {
                window.request_animation_frame();
            }
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture {
                    if event.pressed_button == Some(MouseButton::Left) {
                        moving.update(cx, |this, cx| this.hold_moved(event.position, cx));
                    } else {
                        moving.update(cx, |this, cx| this.hold_end(cx));
                    }
                }
            });
            window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture {
                    letting.update(cx, |this, cx| this.hold_end(cx));
                }
            });
        },
    )
    .size(across);
    let corner = at - point(across * 0.5, across * 0.5);
    let ring = labelled(div().id("pick-holding").child(ring), Role::ProgressIndicator, words::get("pick.holding"));
    Some(deferred(anchored().position(corner).child(ring)).with_priority(5).into_any_element())
}

/// A circle's arc from the top, clockwise, `done` of the way round.
fn paint_ring(bounds: Bounds<Pixels>, width: Pixels, done: f32, colour: Hsla, window: &mut Window) {
    if done <= 0. {
        return;
    }
    let centre = bounds.center();
    let radius = (bounds.size.width.min(bounds.size.height) - width) * 0.5;
    let at = |turn: f32| centre + point(radius * (turn * TAU).sin(), -radius * (turn * TAU).cos());
    let radii = point(radius, radius);
    let mut path = PathBuilder::stroke(width);
    path.move_to(at(0.));
    if done >= 1. {
        // An arc cannot end where it starts, so the whole circle is two halves.
        path.arc_to(radii, Pixels::ZERO, false, true, at(0.5));
        path.arc_to(radii, Pixels::ZERO, false, true, at(1.));
    } else {
        path.arc_to(radii, Pixels::ZERO, done > 0.5, true, at(done));
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, colour);
    }
}

/// A part's right-click menu: Customise this, and Hide or Show where it can be hidden.
fn menu(customise: &Entity<Customise>, look: &Look, cx: &App) -> Option<AnyElement> {
    let this = customise.read(cx);
    let open = this.picking().menu.as_ref()?;
    let part = open.part.clone();
    let hidden = this.is_hidden(part.home, part.block);
    let (picking, hiding, shutting) = (customise.clone(), customise.clone(), customise.clone());
    let picked = part.clone();
    let pick_item = item(look, "pick-menu-customise", words::get("pick.customise_this"), Some("pencil"), false).on_click(move |_, window, cx| {
        cx.stop_propagation();
        picking.update(cx, |this, cx| this.pick_now(picked.clone(), window, cx));
    });
    let mut items = vec![labelled(pick_item, Role::MenuItem, words::get("pick.customise_this")).into_any_element()];
    if part.hide {
        let (word, glyph) = if hidden { ("pick.show", "eye") } else { ("pick.hide", "eye-off") };
        let (home, block) = (part.home, part.block);
        let hide_item = item(look, "pick-menu-hide", words::get(word), Some(glyph), false).on_click(move |_, _, cx| {
            cx.stop_propagation();
            hiding.update(cx, |this, cx| {
                this.shut_menu(cx);
                this.toggle_button(home, block, cx);
            });
        });
        items.push(labelled(hide_item, Role::MenuItem, words::get(word)).into_any_element());
    }
    let menu = menu_box(look, "pick-menu").on_mouse_down_out(move |_, _, cx| shutting.update(cx, |this, cx| this.shut_menu(cx))).children(items);
    Some(deferred(anchored().position(open.at).snap_to_window().child(labelled(menu, Role::Menu, words::get("pick.menu")))).with_priority(4).into_any_element())
}

/// The floating surface the toolbar and its bar share.
fn surface(look: &Look, id: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_1))
        .p(look.length(token::SPACE_1))
        .bg(look.color(token::SURFACE_FLOATING))
        .border(look.length(token::BORDER_WIDTH))
        .border_color(look.color(token::BORDER_DEFAULT))
        .shadow(look.shadows(token::SHADOW_OVERLAY))
        .text_size(look.length(token::TEXT_SM))
        .occlude()
}

/// One of the toolbar's buttons: its glyph, or what `face` draws, with its word as a tooltip. Pressed, it does what
/// its key does.
fn tool(
    customise: &Entity<Customise>,
    look: &Look,
    id: &'static str,
    face: AnyElement,
    word: &'static str,
    tooltip: &'static str,
    lit: bool,
    press: impl Fn(&mut Customise, &mut Window, &mut Context<Customise>) + 'static,
) -> AnyElement {
    let hover = look.color(token::BG_HOVER);
    let customise = customise.clone();
    let button = super::kit::interactive(div().id(id), look)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .h(look.length(token::H_CONTROL_LG))
        .min_w(look.length(token::H_CONTROL_LG))
        .when(id == "pick-done", |button| button.gap(look.length(token::SPACE_1))
            .px(look.length(token::SPACE_2)).text_color(look.color(token::ACCENT)))
        .rounded(look.length(token::RADIUS_MD))
        .cursor_pointer()
        .when(lit, |button| button.bg(look.color(token::ACCENT_FAINT)))
        .hover(move |style| style.bg(hover))
        .child(face)
        .when(id == "pick-done", |button| button.child(words::get(word)))
        .tooltip(tip(words::get(tooltip)))
        .on_click(move |_: &ClickEvent, window, cx| {
            cx.stop_propagation();
            customise.update(cx, |this, cx| press(this, window, cx));
        });
    labelled(button, Role::Button, words::get(word)).into_any_element()
}

/// The toolbar over the picked part, and its bar where one is open. Above the part where there is room, below it
/// otherwise.
fn toolbar(customise: &Entity<Customise>, look: &Look, cx: &App) -> Vec<AnyElement> {
    let this = customise.read(cx);
    let Some(picked) = this.picking().picked.as_ref() else { return Vec::new() };
    let part = &picked.part;
    let Some(spot) = this.picking().spots.borrow().get(part.block).copied() else { return Vec::new() };
    let pick = &prefs::get().pick;
    let gap = px(pick.gap);
    let pill_h = look.length(token::H_CONTROL_LG) + look.length(token::SPACE_1) * 2. + look.length(token::BORDER_WIDTH) * 2.;
    let above = spot.top() - gap - pill_h >= Pixels::ZERO;
    let (at, anchor, offset) = if above { (spot.top_center(), gpui::Anchor::BottomCenter, -gap) } else { (spot.bottom_center(), gpui::Anchor::TopCenter, gap) };
    let open = picked.bar.as_ref().map(Bar::kind);
    let pill = pill(customise, part, open, this, look);
    let mut stack = div().flex().items_start().gap(look.length(token::SPACE_2))
        .when(above, |stack| stack.flex_col_reverse())
        .when(!above, |stack| stack.flex_col())
        .child(pill);
    if let Some(bar) = &picked.bar {
        let face = match bar {
            Bar::Rename { input, .. } => rename(customise, input, look),
            Bar::Colour(mixing) => colour::draw(customise, mixing, part, this, look),
            Bar::Note(noting) => note::draw(customise, noting, look),
        };
        let closing = customise.clone();
        let sending = customise.clone();
        let framed = surface(look, "pick-bar")
            .key_context(BAR)
            .rounded(look.length(token::RADIUS_LG))
            .p(look.length(token::SPACE_3))
            .items_start()
            .on_action(move |_: &CloseBar, window, cx| closing.update(cx, |this, cx| this.close_bar_focus(window, cx)))
            .on_action(move |_: &SendNote, window, cx| sending.update(cx, |this, cx| this.send_note(window, cx)))
            .child(face);
        let name = words::get(match bar.kind() {
            BarKind::Rename => "rename.title",
            BarKind::Colour => "colour.title",
            BarKind::Note => "ask.title",
        });
        stack = stack.child(labelled(framed, Role::Dialog, name));
    }
    vec![deferred(anchored().position(at).anchor(anchor).offset(point(Pixels::ZERO, offset))
        .snap_to_window_with_margin(look.length(token::SPACE_2)).child(stack)).with_priority(4).into_any_element()]
}

/// The toolbar: the part's name, then Rename, Colour, Hide, Fields and Ask, then Done.
fn pill(customise: &Entity<Customise>, part: &Part, open: Option<BarKind>, this: &Customise, look: &Look) -> AnyElement {
    let muted = look.color(token::FG_DEFAULT);
    let ink = look.color(token::FG_DEFAULT);
    let name = div().max_w(look.length(token::SPACE_12) * 2.).truncate().font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))).px(look.length(token::SPACE_3)).text_color(muted).child(SharedString::from(part.word(this)));
    let mut tools = vec![name.into_any_element()];
    tools.push(tool(customise, look, "pick-rename", icon(look, "pencil", ink).into_any_element(), "pick.rename", "pick.rename", open == Some(BarKind::Rename), |this, window, cx| this.open_bar(BarKind::Rename, window, cx)));
    if part.colour {
        let dot = look.colour_of(part.colour_key(this)).unwrap_or(look.color(token::BORDER_STRONG));
        let face = div().size(look.length(token::SPACE_3)).rounded(look.length(token::H_CONTROL_SM)).bg(dot).border(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_DEFAULT));
        tools.push(tool(customise, look, "pick-colour", face.into_any_element(), "pick.colour", "pick.colour", open == Some(BarKind::Colour), |this, window, cx| this.open_bar(BarKind::Colour, window, cx)));
    }
    if this.part_colour(part.block).starts_with('#') {
        tools.push(colour::custom_chip(look));
    }
    if part.hide {
        let hidden = this.is_hidden(part.home, part.block);
        let (glyph, word, tooltip) = if hidden { ("eye", "pick.show", "pick.show_tip") } else { ("eye-off", "pick.hide", "pick.hide") };
        tools.push(tool(customise, look, "pick-hide", icon(look, glyph, ink).into_any_element(), word, tooltip, false, |this, window, cx| this.hide_part(window, cx)));
    }
    tools.push(tool(customise, look, "pick-fields", icon(look, "sliders-horizontal", ink).into_any_element(), "pick.fields", "pick.fields_tip", this.editing().is_some(), |this, window, cx| this.fields_part(window, cx)));
    tools.push(tool(customise, look, "pick-ask", icon(look, "message-square-plus", ink).into_any_element(), "pick.ask", "pick.ask", open == Some(BarKind::Note), |this, window, cx| this.open_bar(BarKind::Note, window, cx)));
    tools.push(div().w(look.length(token::BORDER_WIDTH)).h(look.length(token::SPACE_4)).bg(look.color(token::BORDER_DEFAULT)).into_any_element());
    tools.push(tool(customise, look, "pick-done", icon(look, "check", look.color(token::ACCENT)).into_any_element(), "pick.done", "pick.done_tip", false, |this, window, cx| this.done(window, cx)));
    let handlers = [customise.clone(), customise.clone(), customise.clone(), customise.clone(), customise.clone(), customise.clone()];
    let [renaming, colouring, hiding, fielding, asking, finishing] = handlers;
    let pill = surface(look, "pick-toolbar")
        .key_context(TOOLBAR)
        .track_focus(&this.picking().focus)
        .rounded(look.length(token::RADIUS_LG))
        .on_action(move |_: &RenamePart, window, cx| renaming.update(cx, |this, cx| this.open_bar(BarKind::Rename, window, cx)))
        .on_action(move |_: &ColourPart, window, cx| colouring.update(cx, |this, cx| this.open_bar(BarKind::Colour, window, cx)))
        .on_action(move |_: &HidePart, window, cx| hiding.update(cx, |this, cx| this.hide_part(window, cx)))
        .on_action(move |_: &FieldsPart, window, cx| fielding.update(cx, |this, cx| this.fields_part(window, cx)))
        .on_action(move |_: &AskPart, window, cx| asking.update(cx, |this, cx| this.open_bar(BarKind::Note, window, cx)))
        .on_action(move |_: &DonePart, window, cx| finishing.update(cx, |this, cx| this.done(window, cx)))
        .children(tools);
    labelled(pill, Role::Toolbar, words::get("pick.toolbar")).into_any_element()
}

/// The rename bar: the name in a box, and Rename. Enter keeps it; Esc shuts it with what he typed kept.
fn rename(customise: &Entity<Customise>, input: &Entity<InputState>, look: &Look) -> AnyElement {
    let field = div()
        .id("pick-rename-box")
        .w(look.length(token::W_MENU))
        .rounded(look.length(token::RADIUS_SM))
        .border(look.length(token::BORDER_WIDTH))
        .border_color(look.color(token::ACCENT))
        .bg(look.color(token::BG_BASE))
        .child(Input::new(input).appearance(false));
    let saving = customise.clone();
    let save = super::kit::interactive(div().id("pick-rename-save"), look)
        .flex()
        .items_center()
        .h(look.length(token::H_CONTROL_SM))
        .px(look.length(token::SPACE_3))
        .rounded(look.length(token::RADIUS_MD))
        .bg(look.color(token::ACCENT))
        .text_color(look.color(token::FG_INVERSE))
        .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
        .cursor_pointer()
        .hover({ let hover = look.color(token::ACCENT_HOVER); move |style| style.bg(hover) })
        .child(words::get("rename.save"))
        .tooltip(tip(words::get("rename.save_tip")))
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            saving.update(cx, |this, cx| this.commit_rename_bar(window, cx));
        });
    div()
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_2))
        .child(labelled(field, Role::TextInput, words::get("rename.title")))
        .child(labelled(save, Role::Button, words::get("rename.save")))
        .into_any_element()
}
