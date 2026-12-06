//! A live card on the fake feed, which he moves between the window's two card slots: by dragging it, or with its
//! Move button. The card is one entity for the window's life, drawn by whichever slot the layout puts it in, so a
//! move changes only its parent; what it observes and what it shows go with it.

use gpui::{div, prelude::*, App, Context, Entity, FocusHandle, FontWeight, Global, Role, SharedString, Subscription, Window};

use crate::customise::blocks::Block;
use crate::customise::kit::{icon, tip};
use crate::customise::placed::Placed;
use crate::customise::tokens::app_look;
use crate::customise::Customise;
use crate::feed::{Feed, STEPS};
use crate::labels::labelled;
use crate::look::token;
use crate::{prefs, words};

const CARD: Block = Block { kind: "card", home: "window" };
const BUILD: &str = "card.build";
/// Above the Ready to try card, where the card ships.
pub const ABOVE_READY: &str = "ready.cards";
/// Along the top of the window.
pub const TOP: &str = "window.cards";

/// The card slots, each with the word VoiceOver reads for it, and what each ships.
fn shipped() -> Vec<(&'static str, Vec<(&'static str, Block)>)> {
    vec![(ABOVE_READY, vec![(BUILD, CARD)]), (TOP, Vec::new())]
}

fn name_of(slot: &str) -> &'static str {
    if slot == TOP { "card.window_cards" } else { "card.ready_cards" }
}

/// Where each card stands in the layout in force.
pub fn placed(customise: &Customise) -> Placed {
    Placed::of(&shipped(), None, customise.slots())
}

/// The window's cards by id, each made once.
pub struct Cards(Vec<(&'static str, Entity<LiveCard>)>);

impl Global for Cards {}

/// The card being dragged. gpui hands a drag's value only to the slot under the pointer, so it is kept here when
/// the drag starts, for every slot that takes it to light. Read only while a drag is on.
struct Carried(&'static str);

impl Global for Carried {}

/// What a card's drag carries: its id.
struct CardDrag(&'static str);

/// Make the window's cards and their feed. Before any slot is drawn.
pub fn init(customise: &Entity<Customise>, cx: &mut App) {
    let feed = cx.new(Feed::new);
    let card = cx.new(|cx| LiveCard::new(BUILD, feed, customise.clone(), cx));
    cx.set_global(Cards(vec![(BUILD, card)]));
}

/// `next` kept in the layout in force, where there is a move to keep.
fn keep(customise: &Entity<Customise>, next: Option<Placed>, cx: &mut App) {
    if let Some(next) = next {
        customise.update(cx, |this, cx| this.place_slots(next.kept(), cx));
    }
}

pub struct LiveCard {
    id: &'static str,
    feed: Entity<Feed>,
    customise: Entity<Customise>,
    focus: FocusHandle,
    _watch: Subscription,
}

impl LiveCard {
    fn new(id: &'static str, feed: Entity<Feed>, customise: Entity<Customise>, cx: &mut Context<Self>) -> LiveCard {
        let watch = cx.observe(&feed, |_, _, cx| cx.notify());
        LiveCard { id, feed, customise, focus: cx.focus_handle().tab_index(0).tab_stop(true), _watch: watch }
    }

    /// The keyboard's way to move it: to the next slot that takes it.
    fn move_on(&mut self, cx: &mut Context<Self>) {
        let next = placed(self.customise.read(cx)).to_next(self.id);
        keep(&self.customise, next, cx);
    }
}

impl Render for LiveCard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = app_look(cx);
        let stream = &self.feed.read(cx).stream;
        let (glyph, ink, said) = match stream.gaps {
            0 => ("circle-check", token::STATUS_COMPLETED_SUCCESS, "card.whole"),
            _ => ("triangle-alert", token::STATUS_AWAITING_REVIEW, "card.missed"),
        };
        let state = labelled(div().id("card-state").flex_none().child(icon(&look, glyph, look.color(ink))).tooltip(tip(words::get(said))), Role::Status, words::get(said));
        let step = words::get(STEPS[stream.step % STEPS.len()]);
        let event = format!("{} {}", words::get("card.event"), stream.last);
        let muted = look.color(token::FG_MUTED);
        let hover = look.color(token::BG_HOVER);
        let lit = look.color(token::ACCENT);
        let move_on = div()
            .id("card-move")
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .size(look.length(token::H_CONTROL_SM))
            .rounded(look.length(token::RADIUS_MD))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BG_RAISED))
            .cursor_pointer()
            .track_focus(&self.focus)
            .focus_visible(move |style| style.border_color(lit))
            .hover(move |style| style.bg(hover))
            .tooltip(tip(words::get("card.move_tip")))
            .on_click(cx.listener(|this, _, _, cx| this.move_on(cx)))
            .child(icon(&look, "move", muted));
        let card = div()
            .id(SharedString::from(self.id))
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_3))
            .px(look.length(token::SPACE_3))
            .py(look.length(token::SPACE_2))
            .rounded(look.length(token::RADIUS_LG))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_DEFAULT))
            .bg(look.color(token::BG_RAISED))
            .shadow(look.shadows(token::SHADOW_CARD))
            .text_size(look.length(token::TEXT_XS))
            .line_height(look.length(token::LEADING_XS))
            .cursor_grab()
            .on_drag(CardDrag(self.id), |drag, _, _, cx| {
                cx.set_global(Carried(drag.0));
                cx.new(|_| Ghost(drag.0))
            })
            .child(state)
            .child(div().font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))).child(words::get(self.id)))
            .child(div().text_color(muted).child(step))
            .child(div().text_color(muted).child(event))
            .child(labelled(move_on, Role::Button, words::get("card.move")));
        labelled(card, Role::Group, words::get(self.id))
    }
}

/// The card under the pointer while it is dragged.
struct Ghost(&'static str);

impl Render for Ghost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = app_look(cx);
        div()
            .px(look.length(token::SPACE_3))
            .py(look.length(token::SPACE_2))
            .rounded(look.length(token::RADIUS_LG))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::ACCENT))
            .bg(look.color(token::BG_RAISED))
            .shadow(look.shadows(token::SHADOW_OVERLAY))
            .opacity(prefs::get().button_row.lifted_opacity)
            .text_size(look.length(token::TEXT_XS))
            .line_height(look.length(token::LEADING_XS))
            .child(words::get(self.0))
    }
}

/// One card slot as drawn: the cards the layout puts in it, and while a card that fits is dragged, an edge that
/// says it takes it. A drop on a slot that does not take the card is refused, and the card stays where it was.
pub struct CardSlot {
    slot: &'static str,
    customise: Entity<Customise>,
    _watch: Subscription,
}

impl CardSlot {
    pub fn new(slot: &'static str, customise: Entity<Customise>, cx: &mut Context<Self>) -> CardSlot {
        let watch = cx.observe(&customise, |_, _, cx| cx.notify());
        CardSlot { slot, customise, _watch: watch }
    }
}

impl Render for CardSlot {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = app_look(cx);
        let slot = self.slot;
        let placed = placed(self.customise.read(cx));
        let carried = cx.has_active_drag().then(|| cx.try_global::<Carried>().map(|carried| carried.0)).flatten();
        let lit = carried.is_some_and(|id| placed.fits(id, slot));
        let cards: Vec<Entity<LiveCard>> = match cx.try_global::<Cards>() {
            Some(cards) => placed.slot(slot).iter().filter_map(|id| cards.0.iter().find(|(one, _)| one == id).map(|(_, card)| card.clone())).collect(),
            None => Vec::new(),
        };
        let shown = lit || !cards.is_empty();
        let (fits, drops) = (self.customise.clone(), self.customise.clone());
        let faint = look.color(token::ACCENT_FAINT);
        let zone = div()
            .id(SharedString::from(slot))
            .flex()
            .flex_wrap()
            .gap(look.length(token::SPACE_2))
            .when(shown, |zone| zone.p(look.length(token::SPACE_2)))
            .when(lit, |zone| zone.min_h(look.length(token::H_CONTROL)).rounded(look.length(token::RADIUS_LG)).border(look.length(token::BORDER_WIDTH)).border_color(look.color(token::ACCENT)))
            .can_drop(move |value, _, cx| value.downcast_ref::<CardDrag>().is_some_and(|drag| placed_now(&fits, cx).fits(drag.0, slot)))
            .drag_over::<CardDrag>(move |style, _, _, _| style.bg(faint))
            .on_drop(move |drag: &CardDrag, _, cx| {
                let next = placed_now(&drops, cx).to_end(drag.0, slot);
                keep(&drops, next, cx);
            })
            .children(cards);
        labelled(zone, Role::Group, words::get(name_of(slot)))
    }
}

fn placed_now(customise: &Entity<Customise>, cx: &App) -> Placed {
    placed(customise.read(cx))
}

#[cfg(test)]
mod tests {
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
}
