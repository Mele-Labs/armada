//! A live card on the fake feed, which he moves between the window's two card slots: by dragging it, or with its
//! Move button. The card is one entity for the window's life, drawn by whichever slot the layout puts it in, so a
//! move changes only its parent; what it observes and what it shows go with it.

use gpui::{div, prelude::*, App, Context, Entity, FocusHandle, FontWeight, Global, Role, SharedString, Subscription, Window};

use serde_json::Value;

use crate::customise::blocks::Block;
use crate::customise::fields::values;
use crate::customise::kit::{icon, tip};
use crate::customise::pick::{NameIn, Part};
use crate::customise::pickable::pickable;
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
    /// The card itself, which takes focus so the pick key picks it.
    face: FocusHandle,
    _watch: Subscription,
}

impl LiveCard {
    fn new(id: &'static str, feed: Entity<Feed>, customise: Entity<Customise>, cx: &mut Context<Self>) -> LiveCard {
        let watch = cx.observe(&feed, |_, _, cx| cx.notify());
        let face = cx.focus_handle().tab_index(0).tab_stop(true);
        LiveCard { id, feed, customise, focus: cx.focus_handle().tab_index(0).tab_stop(true), face, _watch: watch }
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
        let customise = self.customise.read(cx);
        // Hidden, it is not drawn; in Customise it is, faint, so he can show it again.
        if !customise.on() && customise.is_hidden(CARD.home, self.id) {
            return div().into_any_element();
        }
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
            .on_click(cx.listener(|this, _, _, cx| {
                cx.stop_propagation();
                this.move_on(cx);
            }))
            .child(icon(&look, "move", muted));
        let (header, hue) = {
            let customise = self.customise.read(cx);
            let header = SharedString::from(customise.text_field(self.id, "header", words::get(self.id)).to_string());
            (header, look.colour_of(customise.part_colour(self.id)))
        };
        let body = format!("{step} {event}");
        let card = div()
            .id(SharedString::from(self.id))
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_3))
            .px(look.length(token::SPACE_3))
            .py(look.length(token::SPACE_2))
            .rounded(look.length(token::RADIUS_LG))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(hue.unwrap_or(look.color(token::BORDER_DEFAULT)))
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
            .child(div().font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))).when_some(hue, |text, hue| text.text_color(hue)).child(header.clone()))
            .child(div().text_color(muted).child(step))
            .child(div().text_color(muted).child(event))
            .child(labelled(move_on, Role::Button, words::get("card.move")));
        let shipped = values([("header", Value::from(words::get(self.id))), ("colour", Value::from("")), ("body", Value::from(body))]);
        let card = pickable(card, &self.customise, Part::new(self.id, "card", CARD.home, NameIn::Field("header"), true, true, shipped), Some(&self.face), &look, cx);
        labelled(card, Role::Group, header).into_any_element()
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
mod tests;
