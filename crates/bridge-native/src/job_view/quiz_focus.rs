//! Focus on a quiz round: once he has worked in the round's card and then stayed a few seconds, the rest of the window
//! dims and the card stands clear. A press outside the card lifts the dim at once and still does what it pressed; Esc in
//! the card lifts it too, and moving the pointer does not. A press or a key back in the card starts the wait again.
//!
//! The dim is a scrim painted around the card, deferred so it lies over the whole window, with no hitbox, so it takes no
//! press. Dimming each other region by opacity would need a hook in every view that draws one, at every level above the card.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{canvas, deferred, div, fill, point, prelude::*, AnyElement, App, Bounds, DispatchPhase, ElementId, MouseDownEvent, Pixels, SharedString, Task, Window};

use super::JobView;
use crate::look::{token, ActiveLook, Look};

/// How long he stays in the round, after his last press or key in it, before the dim comes.
const SETTLE: Duration = Duration::from_secs(3);
/// How far the dim goes, as a share of the app's scrim: the rest stays readable, only quieter.
const DEPTH: f32 = 0.7;

/// Where the dim stands: off, coming in since a moment, or going since a moment from the depth it had then.
#[derive(Clone, Copy, Default)]
enum Fade {
    #[default]
    Off,
    In(Instant),
    Out(Instant, f32),
}

#[derive(Default)]
struct Held {
    /// The card at its last draw, where the dim leaves its hole.
    card: Option<Bounds<Pixels>>,
    fade: Fade,
    /// The wait for the dim, from his last act in the card.
    wait: Option<Task<()>>,
}

/// One Job view's dim. Cloned into the card's listeners; they all hold the one state.
#[derive(Clone, Default)]
pub(super) struct QuizFocus(Rc<RefCell<Held>>);

/// How deep the dim is at `now`, from none to one, and whether it is still moving.
fn depth(fade: Fade, now: Instant, look: &Look, still: bool) -> (f32, bool) {
    let part = |since: Instant, length: Duration| {
        if still || length.is_zero() {
            1.0
        } else {
            (now.saturating_duration_since(since).as_secs_f32() / length.as_secs_f32()).min(1.0)
        }
    };
    match fade {
        Fade::Off => (0.0, false),
        // A fade up from nothing, as a view entering does, only slower, so it never jumps.
        Fade::In(since) => {
            let at = part(since, look.duration(token::DURATION_ENTER) * 4);
            (gpui::ease_in_out(at), at < 1.0)
        }
        Fade::Out(since, from) => {
            let at = part(since, look.duration(token::DURATION_EXIT));
            (from * (1.0 - at), at < 1.0)
        }
    }
}

/// The room less the card: the band above it, the band below, and the two sides beside it.
fn around(room: Bounds<Pixels>, card: Bounds<Pixels>) -> [Bounds<Pixels>; 4] {
    let card = card.intersect(&room);
    [
        Bounds::from_corners(room.origin, point(room.right(), card.top())),
        Bounds::from_corners(point(room.left(), card.bottom()), room.bottom_right()),
        Bounds::from_corners(point(room.left(), card.top()), point(card.left(), card.bottom())),
        Bounds::from_corners(point(card.right(), card.top()), point(room.right(), card.bottom())),
    ]
}

impl QuizFocus {
    /// A press or a key in the card. While the dim is on it stays; otherwise the wait starts over.
    fn act(&self, window: &mut Window, cx: &mut App) {
        if matches!(self.0.borrow().fade, Fade::In(_)) {
            return;
        }
        let me = self.clone();
        let wait = window.spawn(cx, async move |cx| {
            cx.background_executor().timer(SETTLE).await;
            me.0.borrow_mut().fade = Fade::In(Instant::now());
            let _ = cx.update(|window, _| window.refresh());
        });
        self.0.borrow_mut().wait = Some(wait);
    }

    /// The dim goes at once, from wherever it stood, and the wait with it.
    fn lift(&self, window: &mut Window, cx: &App) {
        let mut held = self.0.borrow_mut();
        held.wait = None;
        let now = Instant::now();
        let (deep, _) = depth(held.fade, now, cx.look(), cx.reduce_motion());
        held.fade = if deep > 0.0 { Fade::Out(now, deep) } else { Fade::Off };
        if deep > 0.0 {
            window.refresh();
        }
    }

    /// The card drawn at `bounds`. A card not drawn the frame before is a round newly in front: it starts with no dim and no wait.
    fn drawn(&self, key: &str, bounds: Bounds<Pixels>, window: &mut Window) {
        let id = ElementId::Name(SharedString::from(format!("quiz-focus:{key}")));
        let fresh = window.with_global_id(id, |id, window| window.with_element_state(id, |was: Option<()>, _| (was.is_none(), ())));
        let shown = bounds.intersect(&window.content_mask().bounds);
        let mut held = self.0.borrow_mut();
        if fresh {
            *held = Held::default();
        }
        held.card = Some(shown);
    }

    /// The dim around the card, and the window's presses read: inside the card is an act, outside it lifts the dim. A press
    /// above the app, on a walk's bar, is neither.
    fn paint(&self, window: &mut Window, cx: &mut App) {
        let room = crate::room::of(window, cx);
        let (fade, card) = {
            let held = self.0.borrow();
            (held.fade, held.card)
        };
        let look = cx.look();
        let (deep, moving) = depth(fade, Instant::now(), look, cx.reduce_motion());
        if moving {
            window.request_animation_frame();
        } else if matches!(fade, Fade::Out(..)) {
            self.0.borrow_mut().fade = Fade::Off;
        }
        if let (true, Some(card)) = (deep > 0.0, card) {
            let ink = look.color(token::SCRIM).opacity(DEPTH * deep);
            for part in around(room, card) {
                window.paint_quad(fill(part, ink));
            }
        }
        let me = self.clone();
        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
            if phase != DispatchPhase::Capture || !crate::room::of(window, cx).contains(&event.position) {
                return;
            }
            let inside = me.0.borrow().card.is_some_and(|card| card.contains(&event.position));
            if inside {
                me.act(window, cx);
            } else {
                me.lift(window, cx);
            }
        });
    }
}

impl JobView {
    /// A quiz round's card, `key` naming the round: the dim over the rest of the window comes once he works in it.
    pub(super) fn quiz_focused(&self, key: String, card: AnyElement) -> AnyElement {
        let (keys, scrim, record) = (self.quiz_focus.clone(), self.quiz_focus.clone(), self.quiz_focus.clone());
        div()
            .relative()
            .flex_none()
            .flex()
            .flex_col()
            // Esc does what it does in the card, and lifts the dim; any other key there is work in the round.
            .capture_key_down(move |event, window, cx| {
                if event.keystroke.key == "escape" {
                    keys.lift(window, cx);
                } else {
                    keys.act(window, cx);
                }
            })
            .child(deferred(canvas(|_, _, _| {}, move |_, _, window, cx| scrim.paint(window, cx)).absolute()))
            .child(card)
            .child(canvas(move |bounds, window, _| record.drawn(&key, bounds, window), |_, _, _, _| {}).absolute().top_0().left_0().size_full())
            .into_any_element()
    }
}
