//! The note bar under a picked part: he says what should change, and Send hands it to Fleet as Classic's annotate
//! does (`crate::ask`), with the part's block, kind and the layout in force. Fleet gives it to the Job on the
//! feature that draws the part, or starts one.

use std::time::Duration;

use gpui::{div, prelude::*, AnyElement, Context, Entity, Role, Subscription, Task, Window};
use gpui_component::input::{InputEvent, Textarea, TextareaState};

use super::kit::{icon, tip};
use super::pick::Bar;
use super::Customise;
use crate::ask::{self, About};
use crate::labels::labelled;
use crate::look::{token, Look, Token};
use crate::{prefs, words};

/// The box's least and most rows before it scrolls.
const ROWS: (usize, usize) = (2, 6);

/// Where a note is.
pub enum Sending {
    Writing,
    /// On its way; dropped with the bar, which stops waiting for it.
    Sending { _task: Task<()> },
    /// Fleet took it; the bar shuts when the wait ends.
    Sent { _task: Task<()> },
    /// Fleet did not take it, and the word that says why.
    Failed(ask::Why),
}

/// The note's box and where it is.
pub struct Noting {
    pub input: Entity<TextareaState>,
    pub state: Sending,
    _events: Subscription,
}

impl Noting {
    /// The bar with `draft` in it, focused.
    pub fn new(draft: String, window: &mut Window, cx: &mut Context<Customise>) -> Noting {
        let input = cx.new(|cx| TextareaState::new(window, cx).auto_grow(ROWS.0, ROWS.1).placeholder(words::get("ask.placeholder")).default_value(draft));
        let events = cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| {
            if let InputEvent::PressEnter { secondary: true, .. } = event {
                this.send_note(window, cx);
            }
        });
        input.update(cx, |input, cx| input.focus(window, cx));
        Noting { input, state: Sending::Writing, _events: events }
    }
}

impl Customise {
    fn noting(&mut self) -> Option<&mut Noting> {
        match self.pick.picked.as_mut()?.bar.as_mut()? {
            Bar::Note(noting) => Some(noting),
            _ => None,
        }
    }

    /// Send the note. Cmd-Enter has put a new line in the box first, so what is sent is trimmed.
    pub fn send_note(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let layout = self.setup.layouts.current().name.clone();
        let Some(part) = self.picked_part().cloned() else { return };
        let name = part.word(self);
        let Some(noting) = self.noting() else { return };
        if matches!(noting.state, Sending::Sending { .. } | Sending::Sent { .. }) {
            return;
        }
        let said = noting.input.read(cx).value().trim().to_string();
        if said.is_empty() {
            return;
        }
        let about = About {
            block: part.block.to_string(),
            kind: part.kind.to_string(),
            home: part.home.to_string(),
            name,
            layout,
            drawn: part.drawn.map(|drawn| (ask::from_root(drawn.file()), drawn.line())),
        };
        let going = cx.background_executor().spawn(async move { ask::send(&said, &about) });
        let block = part.block;
        let task = cx.spawn(async move |this, cx| {
            let answer = going.await;
            let _ = this.update(cx, |this, cx| this.note_answered(block, answer.map(|_| ()), cx));
        });
        noting.state = Sending::Sending { _task: task };
        cx.notify();
    }

    fn note_answered(&mut self, block: &'static str, answer: Result<(), ask::Why>, cx: &mut Context<Self>) {
        let Some(noting) = self.noting() else { return };
        noting.state = match answer {
            Ok(()) => {
                let wait = cx.background_executor().timer(Duration::from_millis(prefs::get().ask.sent_ms));
                let task = cx.spawn(async move |this, cx| {
                    wait.await;
                    let _ = this.update(cx, |this, cx| this.note_done(block, cx));
                });
                Sending::Sent { _task: task }
            }
            Err(why) => Sending::Failed(why),
        };
        cx.notify();
    }

    /// The note was taken and shown as sent: its draft goes, and the bar shuts.
    fn note_done(&mut self, block: &'static str, cx: &mut Context<Self>) {
        if self.noting().is_none() {
            return;
        }
        if let Some(picked) = self.pick.picked.as_mut() {
            picked.bar = None;
        }
        self.forget_draft("ask", block);
        cx.notify();
    }
}

/// The bar's face: the box, Send, and where the note is.
pub fn draw(customise: &Entity<Customise>, noting: &Noting, look: &Look) -> AnyElement {
    let field = div()
        .id("ask-box")
        .w(look.length(token::W_TOOLTIP))
        .rounded(look.length(token::RADIUS_SM))
        .border(look.length(token::BORDER_WIDTH))
        .border_color(look.color(token::ACCENT))
        .bg(look.color(token::BG_BASE))
        .child(Textarea::new(&noting.input).appearance(false));
    let busy = matches!(noting.state, Sending::Sending { .. } | Sending::Sent { .. });
    let sending = customise.clone();
    let send = super::kit::interactive(div().id("ask-send"), look)
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_1))
        .h(look.length(token::H_CONTROL_SM))
        .px(look.length(token::SPACE_3))
        .rounded(look.length(token::RADIUS_MD))
        .bg(look.color(if busy { token::BG_HOVER } else { token::ACCENT }))
        .text_color(look.color(if busy { token::FG_MUTED } else { token::FG_INVERSE }))
        .when(!busy, |send| send.cursor_pointer().hover({ let hover = look.color(token::ACCENT_HOVER); move |style| style.bg(hover) }))
        .child(icon(look, "send", look.color(if busy { token::FG_MUTED } else { token::FG_INVERSE })))
        .child(words::get("ask.send"))
        .tooltip(tip(words::get("ask.send_tip")))
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            sending.update(cx, |this, cx| this.send_note(window, cx));
        });
    let state = match &noting.state {
        Sending::Writing => None,
        Sending::Sending { .. } => Some(glyph(look, "ask-state", "loader-circle", token::FG_MUTED, "ask.sending", None)),
        Sending::Sent { .. } => Some(glyph(look, "ask-state", "check", token::ACCENT, "ask.sent", Some("ask.sent"))),
        Sending::Failed(why) => Some(glyph(look, "ask-state", "triangle-alert", token::NOTICE_CAUTION, *why, None)),
    };
    div()
        .flex()
        .items_end()
        .gap(look.length(token::SPACE_2))
        .child(labelled(field, Role::MultilineTextInput, words::get("ask.title")))
        .child(div().flex().flex_col().items_end().gap(look.length(token::SPACE_1)).children(state).child(labelled(send, Role::Button, words::get("ask.send"))))
        .into_any_element()
}

/// A state's glyph with its word as a tooltip, and the word beside it where `shown`.
fn glyph(look: &Look, id: &'static str, name: &str, ink: Token, word: &'static str, shown: Option<&'static str>) -> AnyElement {
    let ink = look.color(ink);
    let mark = div()
        .id(id)
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_1))
        .text_color(ink)
        .child(icon(look, name, ink))
        .children(shown.map(words::get))
        .tooltip(tip(words::get(word)));
    labelled(mark, Role::Status, words::get(word)).into_any_element()
}
