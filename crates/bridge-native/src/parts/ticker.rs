//! The one ticker every working loop moves on: a tool call's icon, the thinking mark, a running row's rail and
//! spinner, and a writing Job's boat. A loop moves only where it is asked to (its row in the Job in front), only while
//! the window is the active one and only without reduced motion; anywhere else it draws its still frame and asks for
//! nothing. The loops that are moving ask the ticker for the next frame, and it keeps one timer for all of them, at
//! [`FPS`], so ten running rows are one driver and not ten.

use std::cell::RefCell;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use gpui::{AnyElement, App, Bounds, Element, ElementId, EntityId, GlobalElementId, InspectorElementId, IntoElement, LayoutId, Pixels, Window};

/// How often a moving loop is drawn again. Thirty a second reads as smooth at a glyph's size.
pub const FPS: f32 = 30.;

/// Seconds on the one clock every moving loop reads, so two loops of a kind move together.
pub fn clock() -> f32 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f32()
}

/// Where `seconds` falls in a loop of `period` seconds, 0 to 1.
pub fn phase(seconds: f32, period: f32) -> f32 {
    (seconds % period) / period
}

/// Whether a loop moves: asked to (`on`), in the active window, and without reduced motion.
pub fn moves(on: bool, active: bool, reduced: bool) -> bool {
    on && active && !reduced
}

#[derive(Default)]
struct Wanted {
    /// The views that drew a moving loop since the last tick.
    views: Vec<EntityId>,
    /// When the one timer was started, while it waits.
    since: Option<Instant>,
}

/// How often a loop is drawn again: a moving glyph at [`FPS`], a readout of seconds once a second.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pace {
    Frame,
    Second,
}

thread_local! {
    /// One timer for each pace, by [`Pace`]'s order.
    static WANTED: [RefCell<Wanted>; 2] = Default::default();
}

/// Whether a tick is waiting to fire. A timer whose task was dropped (the app quitting, a test ending) is
/// let go after two seconds, so the next loop starts another.
fn waiting(wanted: &Wanted) -> bool {
    wanted.since.is_some_and(|since| since.elapsed() < Duration::from_secs(2))
}

/// How long until the next tick of `pace`. Every readout waits on the one timer, so they turn over together.
fn wait_for(pace: Pace) -> Duration {
    match pace {
        Pace::Frame => Duration::from_secs_f32(1. / FPS),
        Pace::Second => Duration::from_secs(1),
    }
}

/// Asks for the view being drawn to be drawn again on the next tick of `pace`, starting its timer if none waits.
fn want(pace: Pace, window: &Window, cx: &mut App) {
    let view = window.current_view();
    let start = WANTED.with(|all| {
        let mut wanted = all[pace as usize].borrow_mut();
        if !wanted.views.contains(&view) {
            wanted.views.push(view);
        }
        if waiting(&wanted) {
            return false;
        }
        wanted.since = Some(Instant::now());
        true
    });
    if !start {
        return;
    }
    cx.spawn(async move |cx| {
        cx.background_executor().timer(wait_for(pace)).await;
        let views = WANTED.with(|all| {
            let mut wanted = all[pace as usize].borrow_mut();
            wanted.since = None;
            std::mem::take(&mut wanted.views)
        });
        cx.update(|cx| views.into_iter().for_each(|view| cx.notify(view)));
    })
    .detach();
}

/// Whether a tick waits now, for a test of the gate.
#[cfg(test)]
pub fn ticking() -> bool {
    WANTED.with(|all| waiting(&all[Pace::Frame as usize].borrow()))
}

/// Forgets a waiting tick, so a test starts from none.
#[cfg(test)]
pub fn reset() {
    WANTED.with(|all| all.iter().for_each(|wanted| *wanted.borrow_mut() = Wanted::default()));
}

/// A loop's element: `build` is given the clock while it moves and `None` for its still frame.
pub struct Moving {
    on: bool,
    pace: Pace,
    build: Option<Box<dyn FnOnce(Option<f32>) -> AnyElement>>,
}

/// A loop that moves while `on` (and the gate holds), drawn by `build` at the clock or still.
pub fn moving<E: IntoElement>(on: bool, build: impl FnOnce(Option<f32>) -> E + 'static) -> Moving {
    Moving { on, pace: Pace::Frame, build: Some(Box::new(move |at| build(at).into_any_element())) }
}

/// A readout of seconds, such as a running clock: drawn again once a second wherever it is
/// drawn. It is a reading, not motion, so neither the window's focus nor reduced motion holds it.
pub fn each_second<E: IntoElement>(build: impl FnOnce() -> E + 'static) -> Moving {
    Moving { on: true, pace: Pace::Second, build: Some(Box::new(move |_| build().into_any_element())) }
}

impl IntoElement for Moving {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for Moving {
    type RequestLayoutState = AnyElement;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, AnyElement) {
        let on = match self.pace {
            Pace::Frame => moves(self.on, window.is_window_active(), cx.reduce_motion()),
            Pace::Second => true,
        };
        if on {
            want(self.pace, window, cx);
        }
        let mut element = self.build.take().map_or_else(|| gpui::Empty.into_any_element(), |build| build(on.then(clock)));
        (element.request_layout(window, cx), element)
    }

    fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, _: Bounds<Pixels>, element: &mut AnyElement, window: &mut Window, cx: &mut App) {
        element.prepaint(window, cx);
    }

    fn paint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, _: Bounds<Pixels>, element: &mut AnyElement, _: &mut (), window: &mut Window, cx: &mut App) {
        element.paint(window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{div, prelude::*, Context, TestAppContext};

    #[test]
    fn a_loop_moves_only_when_asked_in_the_active_window_without_reduced_motion() {
        assert!(moves(true, true, false));
        assert!(!moves(false, true, false), "a row not in the Job in front stays still");
        assert!(!moves(true, false, false), "Bridge behind another window stays still");
        assert!(!moves(true, true, true), "reduced motion is a still frame");
    }

    struct Probe {
        on: bool,
        drawn: std::rc::Rc<std::cell::Cell<Option<bool>>>,
    }

    impl Render for Probe {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let drawn = self.drawn.clone();
            div().size_full().child(moving(self.on, move |at| {
                drawn.set(Some(at.is_some()));
                div().size_4()
            }))
        }
    }

    fn drawn(on: bool, active: bool, reduced: bool, cx: &mut TestAppContext) -> (Option<bool>, bool) {
        reset();
        cx.update(|cx| cx.set_reduce_motion(reduced));
        let seen = std::rc::Rc::new(std::cell::Cell::new(None));
        let held = seen.clone();
        let (_, cx) = cx.add_window_view(move |_, _| Probe { on, drawn: held });
        // A test window opens inactive: it is brought forward, then sent behind for the inactive case.
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        if !active {
            cx.deactivate_window();
        }
        reset();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        (seen.get(), ticking())
    }

    struct Many {
        renders: std::rc::Rc<std::cell::Cell<usize>>,
    }

    impl Render for Many {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.renders.set(self.renders.get() + 1);
            div().size_full().children((0..10).map(|_| moving(true, |_| div().size_4())))
        }
    }

    #[gpui::test]
    fn ten_running_loops_redraw_on_one_timer_at_most_thirty_times_a_second(cx: &mut TestAppContext) {
        reset();
        let renders = std::rc::Rc::new(std::cell::Cell::new(0));
        let held = renders.clone();
        let (_, cx) = cx.add_window_view(move |_, _| Many { renders: held });
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        let from = renders.get();
        for _ in 0..100 {
            cx.executor().advance_clock(Duration::from_millis(10));
            cx.run_until_parked();
        }
        let drawn = renders.get() - from;
        assert!((20..=31).contains(&drawn), "{drawn} redraws in a second");
    }

    struct Clock {
        renders: std::rc::Rc<std::cell::Cell<usize>>,
    }

    impl Render for Clock {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.renders.set(self.renders.get() + 1);
            div().size_full().child(each_second(|| div().size_4()))
        }
    }

    #[gpui::test]
    fn a_readout_of_seconds_redraws_once_a_second_even_behind_another_window(cx: &mut TestAppContext) {
        reset();
        let renders = std::rc::Rc::new(std::cell::Cell::new(0));
        let held = renders.clone();
        let (_, cx) = cx.add_window_view(move |_, _| Clock { renders: held });
        cx.deactivate_window();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        let from = renders.get();
        for _ in 0..300 {
            cx.executor().advance_clock(Duration::from_millis(10));
            cx.run_until_parked();
        }
        let drawn = renders.get() - from;
        assert!((2..=4).contains(&drawn), "{drawn} redraws in three seconds");
    }

    #[gpui::test]
    fn a_running_loop_in_the_active_window_moves_and_asks_one_tick(cx: &mut TestAppContext) {
        assert_eq!(drawn(true, true, false, cx), (Some(true), true));
    }

    #[gpui::test]
    fn a_loop_behind_another_window_draws_still_and_asks_nothing(cx: &mut TestAppContext) {
        assert_eq!(drawn(true, false, false, cx), (Some(false), false));
    }

    #[gpui::test]
    fn a_loop_not_asked_to_move_draws_still_and_asks_nothing(cx: &mut TestAppContext) {
        assert_eq!(drawn(false, true, false, cx), (Some(false), false));
    }

    #[gpui::test]
    fn reduced_motion_draws_still_and_asks_nothing(cx: &mut TestAppContext) {
        assert_eq!(drawn(true, true, true, cx), (Some(false), false));
    }
}
