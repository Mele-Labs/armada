//! The notes: each margin thread on the document stands level with its words in the gutter at the right, a line across
//! the gutter joining the two. The words, the line and the note share a hue, his requests' or the accent, and light
//! together while the pointer is on the note. His requests, the comments he holds, sit at the top with their Send. In a
//! narrow pane a note stands under its paragraph, with no line.
//!
//! Words he selects bring **Comment** and **Request change** into the gutter beside them; either opens a comment on them
//! through the margin, where Hold keeps it as a request.

use std::rc::Rc;

use gpui::{div, prelude::*, AnyElement, Context, FontWeight, Role, SharedString};
use ipc::blocks::Block;

use super::buttons::{button, Press};
use super::theme::Shape;
use super::{note_ink, BlockEvent, BlockPage, Note, Room};
use crate::job_view::rows::tip;
use crate::job_view::sketch_card::mixed;
use crate::labels::labelled;
use crate::look::{token, Look};

/// A block's id and the ids of every block it holds.
fn ids_in(block: &Block) -> Vec<String> {
    let mut all: Vec<String> = vec![super::key_of(block)];
    for child in block.children() {
        all.extend(ids_in(child));
    }
    all
}

/// Words cut to one line of a note.
fn cut(words: &str, most: usize) -> String {
    let flat: String = words.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= most {
        return flat;
    }
    format!("{}\u{2026}", flat.chars().take(most).collect::<String>().trim_end())
}

impl BlockPage {
    /// His requests and their Send, at the top of the gutter. None while he holds none.
    pub(super) fn requests(&self, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let held = self.world.notes.as_ref()?.iter().filter(|note| note.request).count();
        if held == 0 {
            return None;
        }
        let ink = look.color(token::STATUS_AWAITING_REVIEW);
        let said = format!("{held} {} \u{b7} Send", if held == 1 { "request" } else { "requests" });
        Some(
            labelled(
                div()
                    .id(SharedString::from(format!("blocks-requests:{}", self.page)))
                    .flex()
                    .items_center()
                    .px(look.length(token::SPACE_3))
                    .h(look.length(token::H_CONTROL))
                    .rounded_full()
                    .bg(mixed(look, token::STATUS_AWAITING_REVIEW, 0.14))
                    .border(look.length(token::BORDER_WIDTH))
                    .border_color(ink.opacity(0.45))
                    .text_size(look.length(token::TEXT_XS))
                    .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                    .text_color(look.color(token::FG_DEFAULT))
                    .whitespace_nowrap()
                    .cursor_pointer()
                    .hover(|style| style.border_color(ink))
                    .tooltip(tip("Send the changes you asked for to the Job together"))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(BlockEvent::SendHeld)))
                    .child(SharedString::from(said)),
                Role::Button,
                "Send your requests",
            )
            .into_any_element(),
        )
    }

    /// What stands beside a top-level block: Comment and Request change over words he selected in it, then the note of
    /// each thread on it or on a block it holds.
    pub(super) fn notes_of(&self, block: &Block, shape: &Rc<Shape>, room: Room, cx: &Context<Self>) -> Vec<AnyElement> {
        let ids = ids_in(block);
        let mut out = Vec::new();
        if let Some((on, words)) = self.selected.as_ref().filter(|(on, _)| ids.contains(on)) {
            out.push(self.selection_bar(on, words, shape, cx));
        }
        let Some(notes) = self.world.notes.as_ref() else { return out };
        for note in notes.iter().filter(|note| ids.contains(&note.block)) {
            out.push(self.note(note, shape, room, cx));
        }
        out
    }

    /// Comment and Request change, over the words he selected.
    fn selection_bar(&self, block: &str, words: &str, shape: &Rc<Shape>, cx: &Context<Self>) -> AnyElement {
        let look = &shape.look;
        let press = |label: &'static str, said: &'static str| {
            let (block, quote) = (block.to_string(), words.trim().to_string());
            labelled(
                button(look, shape, format!("blocks-{}:{block}", label.to_lowercase().replace(' ', "-")), label, Press::Plain, true).tooltip(tip(said)).on_click(cx.listener(move |this, _, window, cx| {
                    let at = this.spot(&block);
                    let section = this.section_of(&block);
                    this.selected = None;
                    gpui_base::TextSelection::clear(window, cx);
                    cx.emit(BlockEvent::Comment { quote: quote.clone(), block: block.clone(), section, at });
                })),
                Role::Button,
                label,
            )
        };
        div()
            .flex()
            .flex_wrap()
            .gap(look.length(token::SPACE_2))
            .child(press("Comment", "Comment on the words you selected"))
            .child(press("Request change", "Ask the Job to change the words you selected"))
            .into_any_element()
    }

    /// One note: who said it and whether it is a request, the words it is on, what he said and the agent's answer.
    fn note(&self, note: &Note, shape: &Rc<Shape>, room: Room, cx: &Context<Self>) -> AnyElement {
        let look = &shape.look;
        let ink = note_ink(look, note.request);
        let lit = self.lit.as_deref() == Some(note.thread.as_str());
        let hue = if note.request { token::STATUS_AWAITING_REVIEW } else { token::ACCENT };
        let chip = note.request.then(|| {
            div()
                .flex_none()
                .px(look.length(token::SPACE_2))
                .rounded_full()
                .bg(ink.opacity(0.16))
                .text_color(ink)
                .text_size(look.length(token::TEXT_2XS))
                .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                .child("Change")
        });
        let who = div()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .text_size(look.length(token::TEXT_2XS))
            .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
            .text_color(look.color(token::FG_DEFAULT))
            .children(chip)
            .child("You");
        let answer = note.answer.as_ref().map(|answer| {
            div()
                .flex()
                .flex_col()
                .gap(look.length(token::BORDER_WIDTH) * 2.)
                .pt(look.length(token::SPACE_2))
                .border_t(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .child(div().text_size(look.length(token::TEXT_2XS)).font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))).text_color(look.color(token::FG_MUTED)).child("Agent"))
                .child(div().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).text_color(look.color(token::FG_MUTED)).child(SharedString::from(answer.clone())))
        });
        let (thread, block, hover_thread) = (note.thread.clone(), note.block.clone(), note.thread.clone());
        let card = div()
            .id(SharedString::from(format!("blocks-note:{}", note.thread)))
            .w_full()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_1))
            .px(look.length(token::SPACE_3))
            .py(look.length(token::SPACE_2))
            .rounded(shape.corner())
            .bg(if note.request { mixed(look, hue, 0.06) } else { look.color(token::BG_RAISED) })
            .border(look.length(token::BORDER_WIDTH))
            .border_color(if lit { ink } else if note.request { ink.opacity(0.45) } else { look.color(token::BORDER_SUBTLE) })
            .cursor_pointer()
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| this.light(hovered.then(|| hover_thread.clone()), cx)))
            .on_click(cx.listener(move |this, _, _, cx| {
                let at = this.spot(&block);
                cx.emit(BlockEvent::Note { thread: thread.clone(), at });
            }))
            .tooltip(tip("Open the thread"))
            .child(who)
            .child(div().text_size(look.length(token::TEXT_2XS)).text_color(look.color(token::FG_SUBTLE)).child(SharedString::from(format!("\u{201c}{}\u{201d}", cut(&note.quote, 60)))))
            .child(div().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(note.said.clone())))
            .children(answer);
        let name = format!("Note on \u{201c}{}\u{201d}", cut(&note.quote, 60));
        let card = labelled(card, Role::Button, name);
        if room == Room::Narrow {
            return card.into_any_element();
        }
        // The line across the gutter, from the words' edge to the note, with a dot where it leaves the words.
        let gap = look.length(token::SPACE_8);
        let level = look.length(token::SPACE_4);
        let line = div().absolute().left(-gap).top(level).w(gap).h(look.length(token::BORDER_WIDTH) * if lit { 1.5 } else { 1. }).bg(ink.opacity(if lit { 1. } else { 0.45 }));
        let dot_size = look.length(token::SPACE_2) - look.length(token::BORDER_WIDTH) * 2.;
        let dot = div().absolute().left(-gap - dot_size / 2.).top(level - dot_size / 2. + look.length(token::BORDER_WIDTH) / 2.).size(dot_size).rounded_full().bg(ink);
        div().relative().w_full().child(line).child(dot).child(card).into_any_element()
    }
}
