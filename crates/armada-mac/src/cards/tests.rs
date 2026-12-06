//! The live card in a window: moved by drag, by key and by a hand edit, with its stream running throughout.

use std::time::Duration;

use gpui::{point, px, Bounds, Modifiers, MouseButton, Pixels, TestAppContext, VisualTestContext};

use super::*;
use crate::customise::{Setup, Store, Unread};
use crate::labels::{label_root, LabelBook};

fn window_of(name: &str, cx: &mut TestAppContext) -> (Store, Entity<Customise>, Entity<LiveCard>) {
    cx.update(|cx| {
        gpui_component::init(cx);
        crate::look::init(cx);
    });
    let dir = std::env::temp_dir().join(format!("armada-mac-cards-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = Store::in_folder(dir);
    let customise = cx.new(|cx| Customise::new(Some(store.clone()), Setup::shipped(), None, Unread::new(), cx));
    cx.update(|cx| init(&customise, cx));
    let card = cx.update(|cx| cx.global::<Cards>().0[0].1.clone());
    (store, customise, card)
}

fn standing(customise: &Entity<Customise>, cx: &mut TestAppContext) -> (Vec<&'static str>, Vec<&'static str>) {
    customise.read_with(cx, |this, _| {
        let placed = placed(this);
        (placed.slot(ABOVE_READY).to_vec(), placed.slot(TOP).to_vec())
    })
}

#[gpui::test]
fn card_moved_refused_and_reset_mid_stream_keeps_every_event_and_its_view(cx: &mut TestAppContext) {
    let (_, customise, card) = window_of("stream", cx);
    let feed = card.read_with(cx, |card, _| card.feed.clone());
    let drawn = std::rc::Rc::new(std::cell::Cell::new(0));
    let counted = drawn.clone();
    let _counting = cx.update(|cx| cx.observe(&card, move |_, _| counted.set(counted.get() + 1)));
    // A stretch long enough to hold a burst.
    let stretch = Duration::from_millis(prefs::get().feed.every_ms * (prefs::get().feed.burst_after + 2));
    let heard = |cx: &mut TestAppContext| {
        let (last, before) = (feed.read_with(cx, |feed, _| feed.stream.last), drawn.get());
        cx.executor().advance_clock(stretch);
        cx.run_until_parked();
        let stream = feed.read_with(cx, |feed, _| feed.stream.clone());
        assert_eq!(stream.gaps, 0, "no event was missed");
        assert!(stream.last > last && drawn.get() > before, "the card kept updating: {} after {last}", stream.last);
    };
    heard(cx);
    assert_eq!(standing(&customise, cx), (vec![BUILD], vec![]));

    card.update(cx, |card, cx| card.move_on(cx));
    cx.run_until_parked();
    assert_eq!(standing(&customise, cx), (vec![], vec![BUILD]), "moved to the top");
    heard(cx);

    let refused = customise.read_with(cx, |this, _| placed(this).to_end(BUILD, "ready.more"));
    assert_eq!(refused, None, "More takes no card");
    assert_eq!(standing(&customise, cx), (vec![], vec![BUILD]), "a refused drop leaves it where it was");
    heard(cx);

    customise.update(cx, |this, cx| this.reset_layout(cx));
    cx.run_until_parked();
    assert_eq!(standing(&customise, cx), (vec![BUILD], vec![]), "Reset puts it back");
    heard(cx);
    assert_eq!(cx.update(|cx| cx.global::<Cards>().0[0].1.entity_id()), card.entity_id(), "the same card throughout");
}

/// Both card slots in one window, as the Shell and the Ready to try card draw them.
struct Both {
    top: Entity<CardSlot>,
    above: Entity<CardSlot>,
}

impl Render for Both {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        label_root(div().size_full().flex().flex_col().child(self.top.clone()).child(self.above.clone()))
    }
}

fn found(name: &str, cx: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
    cx.update(|window, cx| cx.try_global::<LabelBook>()?.find(window.window_handle().window_id(), Role::Group, name).map(|drawn| drawn.bounds))
}

#[gpui::test]
fn card_dragged_by_the_pointer_lights_the_slot_that_takes_it_and_lands_there(cx: &mut TestAppContext) {
    let (_, customise, card) = window_of("drag", cx);
    let feed = card.read_with(cx, |card, _| card.feed.clone());
    let slots = customise.clone();
    let (_, cx) = cx.add_window_view(move |_, cx| Both { top: cx.new(|cx| CardSlot::new(TOP, slots.clone(), cx)), above: cx.new(|cx| CardSlot::new(ABOVE_READY, slots, cx)) });
    cx.run_until_parked();
    let held = found(words::get(BUILD), cx).expect("the card is drawn").center();
    let top = words::get(name_of(TOP));
    assert!(found(top, cx).is_none_or(|bounds| bounds.size.height == Pixels::ZERO), "an empty slot is not drawn while nothing is carried");

    cx.simulate_mouse_down(held, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(held + point(px(0.), px(12.)), MouseButton::Left, Modifiers::none());
    let last = feed.read_with(cx, |feed, _| feed.stream.last);
    cx.executor().advance_clock(Duration::from_millis(prefs::get().feed.every_ms * 4));
    cx.run_until_parked();
    let lit = found(top, cx).expect("the slot that takes it is drawn");
    assert!(lit.size.height > Pixels::ZERO, "and lit while the card is carried");

    cx.simulate_mouse_move(lit.center(), MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(lit.center(), MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(standing(&customise, cx), (vec![], vec![BUILD]), "dropped on the top");
    let stream = feed.read_with(cx, |feed, _| feed.stream.clone());
    assert!(stream.last > last && stream.gaps == 0, "the stream ran on through the drag");

    let held = found(words::get(BUILD), cx).expect("the card is drawn at the top").center();
    let nowhere = point(held.x, held.y + px(600.));
    cx.simulate_mouse_down(held, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(held + point(px(0.), px(12.)), MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(nowhere, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(nowhere, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(standing(&customise, cx), (vec![], vec![BUILD]), "a drop on no slot springs back");
}

#[gpui::test]
fn card_a_hand_edit_of_the_layout_moves_it_live(cx: &mut TestAppContext) {
    let (store, customise, _) = window_of("hand", cx);
    let mut setup = Setup::shipped();
    setup.layouts.current_mut().slots.insert(TOP.into(), vec![BUILD.into()]);
    let text = serde_json::to_string_pretty(&setup.layouts).expect("the layout writes");
    std::fs::create_dir_all(store.dir()).expect("the folder is made");
    std::fs::write(store.dir().join("layout.json"), text).expect("his edit is written");
    customise.update(cx, |this, cx| this.reread(cx));
    cx.run_until_parked();
    assert_eq!(standing(&customise, cx), (vec![], vec![BUILD]));
}
