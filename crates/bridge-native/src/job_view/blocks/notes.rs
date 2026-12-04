//! The notes: each margin thread on the document stands level with the line of text its words are on, in the gutter at
//! the right, a line across the gutter joining the two. Where notes stack, one pushed down keeps its line to its own
//! words, bent across the gutter. The words, the line and the note share a hue, his requests' or the accent, and light
//! together while the pointer is on the note. His requests, the comments he holds, sit at the top with their Send. In a
//! narrow pane a note stands under its paragraph, with no line.
//!
//! gpui-component's text view does not say where a range of its words is laid out, so the line the words are on is
//! worked out by shaping the view's text again at the view's width, in its type (`measure`).
//!
//! Words he selects bring **Comment** and **Request change** into the gutter beside them; either opens a comment on them
//! through the margin, where Hold keeps it as a request.

use std::cell::Cell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use gpui::{div, prelude::*, px, AnyElement, Bounds, Context, FontWeight, Pixels, Role, SharedString, Window};
use ipc::blocks::Block;

use super::buttons::{button, Press};
use super::theme::Shape;
use super::{note_ink, BlockEvent, BlockPage, Note};
use crate::job_view::rows::tip;
use crate::job_view::sketch_card::mixed;
use crate::labels::labelled;
use crate::look::{token, Look};

/// Where the notes were laid out last frame, read as this one lays them out.
#[derive(Default)]
pub(super) struct Gutter {
    /// The sheet the rows stand on, in the window.
    pub sheet: Rc<Cell<Bounds<Pixels>>>,
    /// Each text view's bounds in the window and the size of its type, by key.
    pub words: HashMap<String, Rc<Cell<(Bounds<Pixels>, Pixels)>>>,
    /// Each note's card in the window, by thread.
    pub cards: HashMap<String, Rc<Cell<Bounds<Pixels>>>>,
    /// How far down its view each thread's words stand: the middle of the line they start on.
    pub levels: HashMap<String, Pixels>,
    /// What the last frame laid out, so a frame that moved it is drawn once more.
    pub seen: Rc<Cell<u64>>,
}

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

    /// What stands under a top-level block in a narrow pane: Comment and Request change over words he selected in it,
    /// then the note of each thread on it or on a block it holds.
    pub(super) fn notes_of(&self, block: &Block, shape: &Rc<Shape>, cx: &Context<Self>) -> Vec<AnyElement> {
        let ids = ids_in(block);
        let mut out = Vec::new();
        if let Some((on, words)) = self.selected.as_ref().filter(|(on, _)| ids.contains(on)) {
            out.push(self.selection_bar(on, words, shape, cx));
        }
        let Some(notes) = self.world.notes.as_ref() else { return out };
        for note in notes.iter().filter(|note| ids.contains(&note.block)) {
            out.push(self.note_card(note, shape, cx));
        }
        out
    }

    /// Where each thread's words stand in their view: the view's text shaped again at its width, in its type.
    pub(super) fn measure(&mut self, shape: &Shape, window: &mut Window, cx: &gpui::App) {
        let Some(notes) = self.world.notes.clone() else { return };
        let look = &shape.look;
        let family = shape.body_font().or_else(|| look.font_stack(token::FONT_SANS).into_iter().next()).unwrap_or_default();
        let mut levels = HashMap::new();
        for note in &notes {
            self.gutter.cards.entry(note.thread.clone()).or_default();
            let (Some(state), Some(view)) = (self.texts.get(&note.block), self.gutter.words.get(&note.block)) else { continue };
            let (bounds, size) = view.get();
            if bounds.size.width <= px(0.) || size <= px(0.) {
                continue;
            }
            let text = state.read(cx).rendered_text().as_str().to_string();
            let Some(range) = super::super::reader::locate(&text, &note.quote) else { continue };
            // The view sets its lines at 1.6 times its type.
            let line = size * 1.6;
            let run = gpui::TextRun { len: text.len(), font: gpui::font(family.clone()), color: look.color(token::FG_DEFAULT), background_color: None, underline: None, strikethrough: None };
            let Ok(shaped) = window.text_system().shape_text(SharedString::from(text.clone()), size, &[run], Some(bounds.size.width), None) else { continue };
            let (mut top, mut start) = (px(0.), 0);
            for one in &shaped {
                let end = start + one.text.len();
                if range.start <= end {
                    if let Some(at) = one.position_for_index(range.start - start, line) {
                        levels.insert(note.thread.clone(), top + at.y + line / 2.);
                    }
                    break;
                }
                top += one.size(line).height;
                start = end + 1;
            }
        }
        self.gutter.levels = levels;
    }

    /// The gutter over the sheet: each note level with its words' line, stacked where they meet, each with its line
    /// back to its own words, and Comment and Request change beside words he selected. None until the sheet is laid out.
    pub(super) fn margin(&self, shape: &Rc<Shape>, cx: &Context<Self>) -> Option<AnyElement> {
        let look = &shape.look;
        let sheet = self.gutter.sheet.get();
        let column = self.bounds.get(super::layout::COLUMN)?.get();
        if column.size.width <= px(0.) || sheet.size.width <= px(0.) {
            return None;
        }
        let gap = look.length(token::SPACE_8);
        let enter = look.length(token::SPACE_4);
        let rule = look.length(token::BORDER_WIDTH);
        let top_of = |key: &str| self.gutter.words.get(key).map(|view| view.get().0).or_else(|| self.bounds.get(key).map(|bounds| bounds.get())).map(|bounds| bounds.top() - sheet.top());
        // What stands in the gutter, by where its words stand.
        let mut wants: Vec<(Pixels, Option<&Note>)> = Vec::new();
        if let Some((on, _)) = self.selected.as_ref() {
            wants.extend(self.bounds.get(on).map(|bounds| (bounds.get().top() - sheet.top(), None)));
        }
        for note in self.world.notes.iter().flatten() {
            let Some(top) = top_of(&note.block) else { continue };
            wants.push((top + self.gutter.levels.get(&note.thread).copied().unwrap_or(enter), Some(note)));
        }
        wants.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let mut floor = px(0.);
        let mut drawn: Vec<AnyElement> = Vec::new();
        for (words, note) in wants {
            let Some(note) = note else {
                let Some((on, said)) = self.selected.as_ref() else { continue };
                let top = words.max(floor);
                floor = top + look.length(token::H_CONTROL) + look.length(token::SPACE_2);
                drawn.push(div().absolute().top(top).left_0().w_full().child(self.selection_bar(on, said, shape, cx)).into_any_element());
                continue;
            };
            let tall = self.gutter.cards.get(&note.thread).map_or(px(0.), |card| card.get().size.height).max(enter * 4.);
            let top = (words - enter).max(floor);
            floor = top + tall + look.length(token::SPACE_2);
            let lit = self.lit.as_deref() == Some(note.thread.as_str());
            let ink = note_ink(look, note.request).opacity(if lit { 1. } else { 0.45 });
            let thick = if lit { rule * 1.5 } else { rule };
            let level = top + enter;
            let bar = |left: Pixels, top: Pixels, wide: Pixels, tall: Pixels| div().absolute().left(left).top(top).w(wide).h(tall).bg(ink).into_any_element();
            if (level - words).abs() < rule {
                drawn.push(bar(-gap, words, gap, thick));
            } else {
                // Out along the words' line, down the middle of the gap, and in to the note.
                drawn.push(bar(-gap, words, gap / 2., thick));
                drawn.push(bar(-gap / 2., words.min(level), thick, (level - words).abs() + thick));
                drawn.push(bar(-gap / 2., level, gap / 2., thick));
            }
            let dot = look.length(token::SPACE_2) - rule * 2.;
            drawn.push(div().absolute().left(-gap - dot / 2.).top(words - dot / 2. + thick / 2.).size(dot).rounded_full().bg(note_ink(look, note.request)).into_any_element());
            drawn.push(div().absolute().top(top).left_0().w_full().child(self.note_card(note, shape, cx)).into_any_element());
        }
        Some(div().absolute().top_0().left(column.right() - sheet.left() + gap).w(super::layout::gutter_width(look)).children(drawn).into_any_element())
    }

    /// A probe at the foot of the sheet: where a frame moved the notes' words or cards, the page is drawn once more, so
    /// the notes stand where the words came to be.
    pub(super) fn margin_probe(&self, cx: &Context<Self>) -> AnyElement {
        let sheet = self.gutter.sheet.clone();
        let cells: Vec<Rc<Cell<(Bounds<Pixels>, Pixels)>>> = self.gutter.words.values().cloned().collect();
        let cards: Vec<Rc<Cell<Bounds<Pixels>>>> = self.gutter.cards.values().cloned().collect();
        let column = self.bounds.get(super::layout::COLUMN).cloned();
        let seen = self.gutter.seen.clone();
        let me = cx.weak_entity();
        gpui::canvas(
            move |bounds, _, cx| {
                sheet.set(bounds);
                let mut hash = std::collections::hash_map::DefaultHasher::new();
                (f32::from(bounds.size.width).round() as i32).hash(&mut hash);
                let mut put = |at: Bounds<Pixels>| {
                    for one in [at.left() - bounds.left(), at.top() - bounds.top(), at.size.width, at.size.height] {
                        (f32::from(one).round() as i32).hash(&mut hash);
                    }
                };
                cells.iter().for_each(|cell| put(cell.get().0));
                cards.iter().for_each(|cell| put(cell.get()));
                column.iter().for_each(|cell| put(cell.get()));
                drop(put);
                let now = hash.finish();
                if seen.replace(now) != now {
                    let me = me.clone();
                    cx.defer(move |cx| {
                        me.update(cx, |_, cx| cx.notify()).ok();
                    });
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .into_any_element()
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

    /// One note's card: who said it and whether it is a request, the words it is on, what he said and the agent's answer.
    fn note_card(&self, note: &Note, shape: &Rc<Shape>, cx: &Context<Self>) -> AnyElement {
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
        let probe = self.gutter.cards.get(&note.thread).cloned().map(|cell| gpui::canvas(move |bounds, _, _| cell.set(bounds), |_, _, _, _| {}).absolute().top_0().left_0().size_full());
        let card = div()
            .id(SharedString::from(format!("blocks-note:{}", note.thread)))
            .relative()
            .w_full()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_1))
            .px(look.length(token::SPACE_3))
            .py(look.length(token::SPACE_2))
            .rounded(shape.corner())
            .bg(mixed(look, hue, if lit { 0.12 } else { 0.06 }))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(ink.opacity(if lit { 1. } else { 0.45 }))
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
            .children(answer)
            .children(probe);
        let name = format!("Note on \u{201c}{}\u{201d}", cut(&note.quote, 60));
        labelled(card, Role::Button, name).into_any_element()
    }
}
