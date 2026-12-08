//! Shared navigation rail splitter and window-wide pointer tracking.

use gpui::{canvas, div, prelude::*, App, DispatchPhase, Div, FocusHandle, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Stateful, Window};

use crate::tokens::Tokens;

#[derive(Clone, Copy)]
pub struct Resize {
    origin: Pixels,
    width: Pixels,
}

impl Resize {
    pub fn new(origin: Pixels, width: Pixels) -> Self {
        Self { origin, width }
    }

    pub fn initial_width(self) -> Pixels {
        self.width
    }

    pub fn width(self, position: Pixels, viewport: Pixels, look: &Tokens) -> Pixels {
        clamp(self.width + position - self.origin, viewport, look)
    }
}

pub fn clamp(width: Pixels, viewport: Pixels, look: &Tokens) -> Pixels {
    let min = look.length("rail-min-width");
    let max = (viewport - look.length("rail-width") - look.length("rail-splitter-width"))
        .min(look.length("rail-max-width")).max(min);
    width.clamp(min, max)
}

#[derive(Clone, Copy)]
pub enum Adjustment {
    Nudge(Pixels),
    Cancel,
}

pub fn splitter(
    look: &Tokens, id: &'static str, focus: &FocusHandle, active: bool,
    begin: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    adjust: impl Fn(Adjustment, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let tint = look.color("primary");
    let hairline = look.length("hairline");
    let step = look.length("item-gap");
    let focus = focus.clone();
    div().id(id).group(id).w(look.length("rail-splitter-width")).h_full().flex_none()
        .flex().items_center().justify_center().cursor_col_resize()
        .track_focus(&focus).tab_stop(true)
        .focus(move |style| style.border_color(tint))
        .on_key_down(move |event: &KeyDownEvent, window, cx| {
            if !focus.is_focused(window) {
                return;
            }
            let adjustment = match event.keystroke.key.as_str() {
                "left" => Adjustment::Nudge(-step),
                "right" => Adjustment::Nudge(step),
                "escape" if active => Adjustment::Cancel,
                _ => return,
            };
            adjust(adjustment, window, cx);
            window.prevent_default();
            cx.stop_propagation();
        })
        .bg(look.color("surface-dim")).border_r(hairline).border_color(look.color("outline-variant"))
        .hover(move |style| style.bg(tint.opacity(0.10)).border_color(tint.opacity(0.7)))
        .when(active, |handle| handle.bg(tint.opacity(0.14)).border_color(tint))
        .child(div().h(look.length("rail-grip-height")).w(hairline * 2.)
            .rounded(look.length("pill-radius")).bg(look.color("outline-variant"))
            .group_hover(id, move |style| style.bg(tint))
            .when(active, |grip| grip.bg(tint)))
        .on_mouse_down(MouseButton::Left, begin)
}

/// A rail-only child can be narrower than the drag path. Register against the
/// window's capture phase so crossing the adjacent pane never drops the drag.
pub fn track(
    active: bool,
    moved: impl Fn(&MouseMoveEvent, &mut Window, &mut App) + 'static,
    released: impl Fn(&MouseUpEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    canvas(|_, _, _| (), move |_, _, window, _| {
        if !active {
            return;
        }
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            if phase == DispatchPhase::Capture {
                moved(event, window, cx);
            }
        });
        window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
            if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                released(event, window, cx);
            }
        });
    }).absolute().inset_0()
}
