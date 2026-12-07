//! Save the real window in a named Customise state. Set ARMADA_MAC_CAPTURE to the state
//! and ARMADA_MAC_PNG to the destination. The fixture uses the shipped layout in memory.
use gpui::{App, Entity, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, PlatformInput, Window};

use crate::customise::{Customise, pick::BarKind};

pub fn requested() -> bool {
    std::env::var_os("ARMADA_MAC_CAPTURE").is_some()
}

pub fn save(window: &mut Window, cx: &mut App) {
    let Ok(state) = std::env::var("ARMADA_MAC_CAPTURE") else { return };
    let customise = crate::customise::handle(cx).unwrap_or_else(|| fail("fixture missing"));
    if matches!(state.as_str(), "hover" | "drag") {
        customise.update(cx, |this, cx| this.toggle(cx));
    }
    window.draw(cx).clear(cx);
    prepare(customise, state, window, cx);
}

fn prepare(customise: Entity<Customise>, state: String, window: &mut Window, cx: &mut App) {
    let button_bounds = |cx: &App| customise.read(cx).picking().spots.borrow().get("ready.looks_good").copied()
        .unwrap_or_else(|| fail("Ready button missing"));
    if matches!(state.as_str(), "hover" | "drag") {
        let bounds = button_bounds(cx);
        let offset = gpui::point(gpui::Pixels::ZERO, bounds.size.height * 3.);
        window.dispatch_event(PlatformInput::Scroll(gpui::ScrollEvent {
            position: bounds.center() - offset,
            delta: gpui::ScrollDelta::Pixels(-offset),
            ..Default::default()
        }), cx);
        window.refresh();
        window.draw(cx).clear(cx);
    }
    let spot = button_bounds(cx);
    let position = spot.center();
    let normal = Modifiers::default();
    let moving = |window: &mut Window, cx: &mut App, position, pressed_button| {
        window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent { position, pressed_button, modifiers: normal }), cx);
    };
    moving(window, cx, position, None);
    if state != "hover" {
        let modifiers = if state == "drag" || state == "menu" { normal } else { Modifiers { control: true, alt: true, platform: true, ..normal } };
        let button = if state == "menu" { MouseButton::Right } else { MouseButton::Left };
        window.dispatch_event(PlatformInput::MouseDown(MouseDownEvent { position, modifiers, button, click_count: 1, first_mouse: false }), cx);
    }
    match state.as_str() {
        "drag" => {
            window.refresh();
            window.draw(cx).clear(cx);
            moving(window, cx, spot.top_right() + gpui::point(spot.size.width, gpui::Pixels::ZERO), Some(MouseButton::Left));
        }
        "custom" => customise.update(cx, |this, cx| {
            let hue = crate::customise::tokens::app_look(cx).color(crate::look::token::ACCENT);
            this.set_part_colour(serde_json::Value::String(crate::look::Hsv::of(hue).hex()), cx);
            this.open_bar(BarKind::Colour, window, cx);
        }),
        "hover" | "picked" | "menu" => (),
        "rename" | "colour" | "note" | "fields" => customise.update(cx, |this, cx| match state.as_str() {
            "rename" => this.open_bar(BarKind::Rename, window, cx),
            "colour" => this.open_bar(BarKind::Colour, window, cx),
            "note" => this.open_bar(BarKind::Note, window, cx),
            _ => this.fields_part(window, cx),
        }),
        _ => fail("unknown capture state"),
    }
    // Allow anchored overlays to settle after their first layout.
    window.refresh();
    window.draw(cx).clear(cx);
    window.refresh();
    window.draw(cx).clear(cx);
    let path = std::env::var_os("ARMADA_MAC_PNG").unwrap_or_else(|| fail("set ARMADA_MAC_PNG"));
    let pixels = window.render_to_image().unwrap_or_else(|why| fail(why));
    pixels.save(path).unwrap_or_else(|why| fail(why));
    cx.quit();
}

fn fail(why: impl std::fmt::Display) -> ! {
    crate::log::warn("Customise capture failed", [("why", why.to_string().into())]);
    std::process::exit(1)
}
