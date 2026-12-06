//! A thread's frame on two fixed messages, to show which of its parts he can change. The frame is his: whether the
//! agent's name, its avatar and the time are shown, and which reactions each message offers. The messages are what
//! an agent wrote, so they are locked; their field shows them with a lock and takes no input.

use gpui::{div, prelude::*, Context, Entity, FocusHandle, FontWeight, Role, SharedString, Subscription, Window};
use serde_json::Value;

use crate::customise::fields::values;
use crate::customise::kit::{icon, tip};
use crate::customise::pick::{NameIn, Part};
use crate::customise::pickable::pickable;
use crate::customise::tokens::app_look;
use crate::customise::Customise;
use crate::labels::labelled;
use crate::look::{token, Look};
use crate::words;

/// The thread's block id, by which layout.json keeps what he set on it.
pub const THREAD: &str = "thread.main";
/// The messages, each its words and the time it was written.
const MESSAGES: [(&str, &str); 2] = [("thread.first", "thread.first_at"), ("thread.second", "thread.second_at")];
/// The reactions a message offers as it ships.
const REACTIONS: [&str; 2] = ["thumbs-up", "check"];

pub struct ThreadStandIn {
    customise: Entity<Customise>,
    focus: FocusHandle,
    _watch: Subscription,
}

impl ThreadStandIn {
    pub fn new(customise: Entity<Customise>, cx: &mut Context<Self>) -> ThreadStandIn {
        let watch = cx.observe(&customise, |_, _, cx| cx.notify());
        ThreadStandIn { customise, focus: cx.focus_handle().tab_index(0).tab_stop(true), _watch: watch }
    }
}

/// What the frame shows, his where he set it.
struct Frame {
    name: bool,
    avatar: bool,
    time: bool,
    reactions: Vec<String>,
}

fn message(at: usize, (said, when): (&'static str, &'static str), frame: &Frame, look: &Look) -> impl IntoElement {
    let muted = look.color(token::FG_MUTED);
    let avatar = frame.avatar.then(|| {
        let face = div().id(SharedString::from(format!("thread-avatar-{at}"))).flex_none().flex().items_center().justify_center().size(look.length(token::H_CONTROL_SM)).rounded(look.length(token::H_CONTROL_SM)).bg(look.color(token::ACCENT_FAINT)).child(icon(look, "bot", look.color(token::ACCENT)));
        labelled(face, Role::Image, words::get("thread.avatar"))
    });
    let name = frame.name.then(|| labelled(div().id(SharedString::from(format!("thread-name-{at}"))).font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))).child(words::get("thread.agent")), Role::Label, words::get("thread.agent")));
    let time = frame.time.then(|| labelled(div().id(SharedString::from(format!("thread-time-{at}"))).text_color(muted).child(words::get(when)), Role::Label, words::get(when)));
    let reactions = frame.reactions.iter().filter_map(|reaction| {
        let said = words::find(&format!("reaction.{reaction}"))?;
        let chip = div().id(SharedString::from(format!("thread-{reaction}-{at}"))).flex().items_center().justify_center().size(look.length(token::H_CONTROL_SM)).rounded(look.length(token::RADIUS_MD)).border(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_SUBTLE)).child(icon(look, reaction, muted)).tooltip(tip(said));
        Some(labelled(chip, Role::Button, said))
    });
    div()
        .flex()
        .gap(look.length(token::SPACE_2))
        .children(avatar)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_1))
                .when(frame.name || frame.time, |column| column.child(div().flex().items_center().gap(look.length(token::SPACE_2)).children(name).children(time)))
                .child(div().child(words::get(said)))
                .child(div().flex().gap(look.length(token::SPACE_1)).children(reactions)),
        )
}

impl Render for ThreadStandIn {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = app_look(cx);
        let customise = self.customise.read(cx);
        let shipped_reactions: Vec<Value> = REACTIONS.iter().map(|one| Value::from(*one)).collect();
        let reactions = customise.field(THREAD, "reactions").and_then(Value::as_array).unwrap_or(&shipped_reactions).iter().filter_map(Value::as_str).map(String::from).collect();
        let frame = Frame { name: customise.bool_field(THREAD, "name_shown", true), avatar: customise.bool_field(THREAD, "avatar_shown", true), time: customise.bool_field(THREAD, "time_shown", true), reactions };
        let messages: Vec<Value> = MESSAGES.iter().map(|(said, _)| Value::from(words::get(said))).collect();
        let shipped = values([("name_shown", Value::Bool(true)), ("avatar_shown", Value::Bool(true)), ("time_shown", Value::Bool(true)), ("reactions", Value::Array(shipped_reactions)), ("messages", Value::Array(messages))]);
        let thread = div()
            .id(THREAD)
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_3))
            .mt(look.length(token::SPACE_4))
            .p(look.length(token::SPACE_3))
            .rounded(look.length(token::RADIUS_LG))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .text_size(look.length(token::TEXT_XS))
            .line_height(look.length(token::LEADING_XS))
            .children(MESSAGES.into_iter().enumerate().map(|(at, one)| message(at, one, &frame, &look)));
        let thread = pickable(thread, &self.customise, Part::new(THREAD, "thread", "ready", NameIn::Word, false, false, shipped), Some(&self.focus), &look, cx);
        labelled(thread, Role::Group, words::get(THREAD))
    }
}
