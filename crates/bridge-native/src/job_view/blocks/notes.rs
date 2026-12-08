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

use gpui::{div, prelude::*, px, AnimationExt as _, AnyElement, Bounds, Context, FontWeight, Pixels, Role, SharedString, Window};
use ipc::blocks::Block;

use super::theme::Shape;
use super::{note_ink, BlockEvent, BlockPage, Note};
use crate::job_view::rows::{glyph, tip, Size};
use crate::job_view::sketch_card::mixed;
use crate::labels::labelled;
use crate::look::{token, ActiveLook as _};

/// Where the notes were laid out last frame, read as this one lays them out.
#[derive(Default)]
pub(super) struct Gutter {
    /// The sheet the rows stand on, in the window.
    pub sheet: Rc<Cell<Bounds<Pixels>>>,
    /// Each text view's and plain piece's bounds in the window, the size of its type and the height of its lines, by key.
    pub words: HashMap<String, super::selectable::Laid>,
    /// Each note's card in the window, by thread.
    pub cards: HashMap<String, Rc<Cell<Bounds<Pixels>>>>,
    /// How far down its view each thread's words stand: the middle of the line they start on.
    pub levels: HashMap<String, Pixels>,
    /// What the last frame laid out, so a frame that moved it is drawn once more.
    pub seen: Rc<Cell<u64>>,
    /// Where the words he selected stand on the sheet, from the drag that selected them.
    pub picked: Option<Bounds<Pixels>>,
    /// Where each thread's words stand in the window, as the boxes a selection of them fills: a press on them opens it.
    pub marks: HashMap<String, Vec<Bounds<Pixels>>>,
    /// Where the words a comment was begun on stand on the sheet: its card opens level with them.
    pub begun: Option<Bounds<Pixels>>,
    /// The open card as the Job view drew it over the page last frame, in the window, and the thread or comment in it.
    pub open: Rc<Cell<Bounds<Pixels>>>,
    pub holds: Rc<Cell<Bounds<Pixels>>>,
    /// The note's size before its card opened, which it grows from and folds back to.
    pub rest: gpui::Size<Pixels>,
    /// How many times a card opened or closed, so each turn runs its own motion.
    pub turns: usize,
    /// A thread's card folding back into its note: the thread, the size it folds from and the turn.
    pub folding: Option<(String, gpui::Size<Pixels>, gpui::Size<Pixels>, usize)>,
    _folding: Option<gpui::Task<()>>,
}

/// The card of a comment he is writing, in the gutter, as the cards of threads are kept.
const NEW: &str = "~new";

/// Where the Job view draws the talk open over a page: under its words where the gutter is not drawn, else in the gutter.
pub(in crate::job_view) enum Talk {
    Under,
    Card(TalkCard),
}

/// The open card in the gutter, all in the page's frame.
pub(in crate::job_view) struct TalkCard {
    /// The note's place in the gutter: the card's top and right edge stand there.
    pub at: Bounds<Pixels>,
    /// How far left the card may grow: a gap short of the words it is on.
    pub reach: Pixels,
    /// The note's size before it opened.
    pub rest: gpui::Size<Pixels>,
    pub turn: usize,
    /// Where the open card is drawn and how tall its words stand, read back by the page.
    pub open: Rc<Cell<Bounds<Pixels>>>,
    pub holds: Rc<Cell<Bounds<Pixels>>>,
    pub fill: gpui::Hsla,
    pub ink: gpui::Hsla,
    pub corner: Pixels,
    /// The page, told when the card's size moves so the notes under it move with it.
    pub page: gpui::WeakEntity<BlockPage>,
}

/// A block's id and the ids of every block it holds, and of a table's rows.
pub(super) fn ids_in(block: &Block) -> Vec<String> {
    let mut all: Vec<String> = vec![super::key_of(block)];
    if let ipc::blocks::BlockBody::Table { row_ids, .. } = &block.body {
        all.extend(row_ids.iter().cloned());
    }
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
    pub(super) fn requests(&self, shape: &Shape, cx: &Context<Self>) -> Option<AnyElement> {
        let look = &shape.look;
        let held = self.world.notes.as_ref()?.iter().filter(|note| note.request).count();
        if held == 0 {
            return None;
        }
        let said = format!("Send {held} {}", if held == 1 { "request" } else { "requests" });
        Some(
            labelled(
                div()
                    .id(SharedString::from(format!("blocks-requests:{}", self.page)))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_2))
                    .h(look.length(token::H_CONTROL))
                    .px(look.length(token::SPACE_3))
                    .rounded(shape.corner())
                    .bg(look.color(token::ACCENT))
                    .text_size(look.length(token::TEXT_SM))
                    .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                    .text_color(look.color(token::TEXT_ON_ACCENT))
                    .whitespace_nowrap()
                    .cursor_pointer()
                    .hover(|style| style.bg(look.color(token::ACCENT_HOVER)))
                    .tooltip(tip("Send the changes you asked for to the Job together"))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(BlockEvent::SendHeld)))
                    .child(glyph(look, "send", Size::Small, look.color(token::TEXT_ON_ACCENT)))
                    .child(SharedString::from(said.clone())),
                Role::Button,
                said,
            )
            .into_any_element(),
        )
    }

    /// What stands under a top-level block in a narrow pane: the note of each thread on it or on a block it holds.
    pub(super) fn notes_of(&self, block: &Block, shape: &Rc<Shape>, cx: &Context<Self>) -> Vec<AnyElement> {
        let ids = ids_in(block);
        let mut out = Vec::new();
        let Some(notes) = self.world.notes.as_ref() else { return out };
        for note in notes.iter().filter(|note| ids.contains(&note.block)) {
            out.push(self.note_card(note, false, shape, cx));
        }
        out
    }

    /// Where each thread's words stand in their words: the text shaped again at its width, in its type.
    pub(super) fn measure(&mut self, shape: &Shape, window: &mut Window, cx: &gpui::App) {
        let look = &shape.look;
        let family = shape.body_font().or_else(|| look.font_stack(token::FONT_SANS).into_iter().next()).unwrap_or_default();
        if self.world.open == Some(super::Open::New) {
            self.gutter.cards.entry(NEW.to_string()).or_default();
        }
        let Some(notes) = self.world.notes.clone() else { return };
        let mut levels = HashMap::new();
        let mut marks = HashMap::new();
        for note in &notes {
            self.gutter.cards.entry(note.thread.clone()).or_default();
            let Some((key, range)) = self.placed.get(&note.thread).cloned() else { continue };
            let (Some(text), Some(view)) = (self.words_of(&key, cx), self.gutter.words.get(&key)) else { continue };
            let (bounds, size, line) = view.get();
            if bounds.size.width <= px(0.) || size <= px(0.) {
                continue;
            }
            let run = gpui::TextRun { len: text.len(), font: gpui::font(family.clone()), color: look.color(token::FG_DEFAULT), background_color: None, underline: None, strikethrough: None };
            let Ok(shaped) = window.text_system().shape_text(SharedString::from(text.clone()), size, &[run], Some(bounds.size.width), None) else { continue };
            let (mut top, mut start, mut from) = (px(0.), 0, None);
            for one in &shaped {
                let end = start + one.text.len();
                if from.is_none() && range.start <= end {
                    if let Some(at) = one.position_for_index(range.start - start, line) {
                        levels.insert(note.thread.clone(), top + at.y + line / 2.);
                        from = Some(bounds.origin + gpui::point(at.x, top + at.y));
                    }
                }
                if range.end <= end {
                    if let (Some(from), Some(to)) = (from, one.position_for_index(range.end - start, line)) {
                        marks.insert(note.thread.clone(), super::selectable::quads(from, bounds.origin + gpui::point(to.x, top + to.y), bounds, line));
                    }
                    break;
                }
                top += one.size(line).height;
                start = end + 1;
            }
        }
        self.gutter.levels = levels;
        self.gutter.marks = marks;
    }

    /// A drag ended: the words the window holds selected, the text view it began in, and the lines it crossed, so the bar
    /// stands over them. A press that selected nothing lets the words go.
    pub(super) fn released(&mut self, up: gpui::Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(down) = self.down.take() else {
            // The press was in the draft's words he edits, which hold their own selection.
            self.live_released(cx);
            return;
        };
        let words = if gpui_base::TextSelection::has_selection(window, cx) { gpui_base::TextSelection::selected_text(window, cx) } else { String::new() };
        // A press, not a drag, on a note's words opens its thread, as a press on the note does.
        let still = (up.x - down.x).abs() < px(4.) && (up.y - down.y).abs() < px(4.);
        let pressed = self.gutter.marks.iter().find(|(_, boxes)| boxes.iter().any(|one| one.contains(&up))).map(|(thread, _)| thread.clone());
        if let Some(thread) = pressed.filter(|_| still && words.trim().is_empty()) {
            let block = self.world.notes.iter().flatten().find(|note| note.thread == thread).map(|note| note.block.clone()).unwrap_or_default();
            self.selected = None;
            self.gutter.picked = None;
            let at = self.note_spot(&thread, &block);
            cx.emit(BlockEvent::Note { thread, at });
            cx.notify();
            return;
        }
        // The words the drag began in, else ended in, else the nearest on the line it began on: a drag may begin in a
        // table cell's room either side of its words.
        let laid: Vec<(&String, (Bounds<Pixels>, Pixels, Pixels))> = self.gutter.words.iter().map(|(key, cell)| (key, cell.get())).filter(|(_, (bounds, _, _))| bounds.size.width > px(0.)).collect();
        let along = |bounds: &Bounds<Pixels>| if down.x < bounds.left() { bounds.left() - down.x } else { (down.x - bounds.right()).max(px(0.)) };
        let view = laid
            .iter()
            .find(|(_, (bounds, _, _))| bounds.contains(&down))
            .or_else(|| laid.iter().find(|(_, (bounds, _, _))| bounds.contains(&up)))
            .or_else(|| laid.iter().filter(|(_, (bounds, _, _))| bounds.top() <= down.y && down.y <= bounds.bottom()).min_by(|a, b| along(&a.1 .0).partial_cmp(&along(&b.1 .0)).unwrap_or(std::cmp::Ordering::Equal)))
            .copied();
        // A chart has no words: a press on it takes the whole chart, the bar over its top.
        let chart = || self.charts.keys().find_map(|id| self.bounds.get(id).map(|cell| (id, cell.get())).filter(|(_, at)| at.contains(&down) && at.contains(&up)));
        if let Some((block, at)) = chart().filter(|_| words.trim().is_empty()) {
            let sheet = self.gutter.sheet.get().origin;
            self.gutter.picked = Some(Bounds { origin: at.origin - sheet, size: gpui::size(at.size.width, px(0.)) });
            self.selected = Some((block.clone(), String::new()));
            self.selected_in = None;
            cx.notify();
            return;
        }
        let (Some((key, (bounds, size, _))), false) = (view, words.trim().is_empty()) else {
            if self.selected.take().is_some() {
                self.gutter.picked = None;
                cx.notify();
            }
            return;
        };
        // A take's words and a table's cells are kept under their block's id, which the note is on.
        let block = key.split(['/', '#']).next().unwrap_or_default().to_string();
        let half = size * 0.8;
        let (top, bottom) = (down.y.min(up.y) - half, down.y.max(up.y) + half);
        // On one line the bar centres on the words; across lines, on the view.
        let (left, right) = if (down.y - up.y).abs() < half { (down.x.min(up.x), down.x.max(up.x)) } else { (bounds.left(), bounds.right()) };
        let sheet = self.gutter.sheet.get().origin;
        self.gutter.picked = Some(Bounds::from_corners(gpui::point(left, top) - sheet, gpui::point(right, bottom) - sheet));
        self.selected = Some((block, words));
        self.selected_in = Some(key.clone());
        cx.notify();
    }

    /// Comment and Request change, on a small bar just above the words he selected and centred on them, or just under
    /// them at the top of the view. None until they are laid out.
    pub(super) fn selection_float(&self, shape: &Rc<Shape>, cx: &Context<Self>) -> Option<AnyElement> {
        let look = &shape.look;
        let (on, said) = self.selected.as_ref()?;
        let picked = self.gutter.picked?;
        let sheet = self.gutter.sheet.get();
        if sheet.size.width <= px(0.) {
            return None;
        }
        let tall = look.length(token::H_CONTROL) + look.length(token::SPACE_1) * 2.;
        let middle = (picked.left() + picked.right()) / 2.;
        let gap = look.length(token::SPACE_2);
        // Above the words, or under them where the view's top would cut it.
        let above = picked.top() - tall - gap;
        let top = if sheet.top() + above < self.scroll.bounds().top() { picked.bottom() + gap } else { above };
        // A bar of no width at the words' middle, the toolbar centred on it.
        Some(div().absolute().left(middle).top(top).w(px(0.)).h(tall).flex().justify_center().child(self.selection_bar(on, said, shape, cx)).into_any_element())
    }

    /// The gutter over the sheet: each note level with its words' line, stacked where they meet, each with its line
    /// back to its own words. None until the sheet is laid out.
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
        // What stands in the gutter, by where its words stand: each note, and the comment he is writing.
        let mut wants: Vec<(Pixels, Option<&Note>)> = Vec::new();
        for note in self.world.notes.iter().flatten() {
            let on = self.placed.get(&note.thread).map_or(note.block.as_str(), |(key, _)| key.as_str());
            let Some(top) = top_of(on) else { continue };
            wants.push((top + self.gutter.levels.get(&note.thread).copied().unwrap_or(enter), Some(note)));
        }
        if let (Some(super::Open::New), Some(begun)) = (&self.world.open, self.gutter.begun) {
            wants.push((begun.top() + enter, None));
        }
        wants.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let mut floor = px(0.);
        let mut drawn: Vec<AnyElement> = Vec::new();
        for (words, note) in wants {
            let key = note.map_or(NEW, |note| note.thread.as_str());
            let tall = self.gutter.cards.get(key).map_or(px(0.), |card| card.get().size.height).max(enter * 4.);
            let top = (words - enter).max(floor);
            floor = top + tall + look.length(token::SPACE_2);
            let open = match &self.world.open {
                Some(super::Open::Thread(thread)) => thread == key,
                Some(super::Open::New) => note.is_none(),
                None => false,
            };
            // The open card is the Job view's, drawn over the page: the note keeps its place, as tall as the card, so the
            // notes under it stand clear of it.
            let probe = |cell: Option<&Rc<Cell<Bounds<Pixels>>>>| cell.cloned().map(|cell| gpui::canvas(move |bounds, _, _| cell.set(bounds), |_, _, _, _| {}).absolute().top_0().left_0().size_full());
            if open {
                let card = self.gutter.open.get().size.height;
                let high = if card > px(0.) { card } else { self.gutter.rest.height.max(enter * 4.) };
                drawn.push(div().absolute().top(top).left_0().w_full().h(high).children(probe(self.gutter.cards.get(key))).into_any_element());
            }
            let Some(note) = note else { continue };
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
            if open {
                continue;
            }
            match &self.gutter.folding {
                // A card just closed folds back from the size it stood open at to the note's, its right edge still.
                Some((thread, from, to, turn)) if *thread == note.thread => {
                    let (from, to) = (*from, *to);
                    let folds = gpui::Animation::new(look.duration(token::DURATION_EXIT)).with_easing(gpui::ease_out_quint());
                    drawn.push(
                        div()
                            .id(SharedString::from(format!("blocks-fold:{thread}:{turn}")))
                            .absolute()
                            .top(top)
                            .right_0()
                            .flex()
                            .flex_col()
                            .overflow_hidden()
                            .w(from.width)
                            .h(from.height)
                            .child(self.note_card(note, true, shape, cx))
                            .with_animation(SharedString::from(format!("blocks-folding:{thread}:{turn}")), folds, move |el, t| el.w(from.width + (to.width - from.width) * t).h(from.height + (to.height - from.height) * t))
                            .into_any_element(),
                    );
                }
                _ => drawn.push(div().absolute().top(top).left_0().w_full().child(self.note_card(note, false, shape, cx)).into_any_element()),
            }
        }
        drawn.extend(self.writing_card(shape, gap, floor));
        Some(div().absolute().top_0().left(column.right() - sheet.left() + gap).w(super::layout::gutter_width(look)).children(drawn).into_any_element())
    }

    /// A probe at the foot of the sheet: where a frame moved the notes' words or cards, the page is drawn once more, so
    /// the notes stand where the words came to be.
    pub(super) fn margin_probe(&self, cx: &Context<Self>) -> AnyElement {
        let sheet = self.gutter.sheet.clone();
        let cells: Vec<super::selectable::Laid> = self.gutter.words.values().cloned().collect();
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

    /// The talk open over this page moved: a thread's card that stood open folds back into its note, and the card that
    /// opens grows from its note's size.
    pub(super) fn turned(&mut self, now: Option<super::Open>, cx: &mut Context<Self>) {
        self.gutter.turns += 1;
        let turn = self.gutter.turns;
        let open = self.gutter.open.get();
        self.gutter.folding = None;
        if let Some(super::Open::Thread(thread)) = &self.world.open {
            let rest = self.gutter.rest;
            if open.size.width > px(0.) && rest.width > px(0.) && now.as_ref() != Some(&super::Open::Thread(thread.clone())) {
                self.gutter.folding = Some((thread.clone(), open.size, rest, turn));
                let over = cx.look().duration(token::DURATION_EXIT);
                self.gutter._folding = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(over).await;
                    this.update(cx, |this, cx| {
                        if this.gutter.folding.as_ref().is_some_and(|folding| folding.3 == turn) {
                            this.gutter.folding = None;
                            cx.notify();
                        }
                    })
                    .ok();
                }));
            }
        }
        if now != Some(super::Open::New) {
            self.gutter.begun = None;
        }
        self.gutter.open.set(Bounds::default());
        self.gutter.holds.set(Bounds::default());
        let look = cx.look();
        let resting = gpui::size(super::layout::gutter_width(look), look.length(token::SPACE_4) * 4.);
        self.gutter.rest = match &now {
            Some(super::Open::Thread(thread)) => self.gutter.cards.get(thread).map(|card| card.get().size).filter(|size| size.width > px(0.)).unwrap_or(resting),
            _ => resting,
        };
    }

    /// He began a comment on the words at `at`, in the page's frame: its card opens in the gutter level with them.
    pub(super) fn begin(&mut self, at: Option<Bounds<Pixels>>) -> Option<Bounds<Pixels>> {
        let (sheet, frame) = (self.gutter.sheet.get(), self.frame.get());
        self.gutter.begun = at.map(|at| Bounds { origin: at.origin + frame.origin - sheet.origin, size: at.size });
        at
    }

    /// Where the Job view draws the talk open over this page: in the gutter, from the note's place, where the gutter is
    /// drawn and the words it is on are laid out; else under the words.
    pub(in crate::job_view) fn talk(&self, open: &super::Open, page: gpui::WeakEntity<BlockPage>, cx: &gpui::App) -> Talk {
        let shape = self.shape(cx.look());
        let look = &shape.look;
        let frame = self.frame.get();
        if frame.size.width <= px(0.) || super::Room::of(frame.size.width, look) == super::Room::Narrow {
            return Talk::Under;
        }
        let Some(column) = self.bounds.get(super::layout::COLUMN).map(|cell| cell.get()) else { return Talk::Under };
        let (key, anchor, request) = match open {
            super::Open::Thread(thread) => {
                let Some(note) = self.world.notes.iter().flatten().find(|note| &note.thread == thread) else { return Talk::Under };
                let on = self.placed.get(thread).map_or(note.block.as_str(), |(key, _)| key.as_str());
                let words = self.gutter.words.get(on).map(|laid| laid.get().0).filter(|bounds| bounds.size.width > px(0.));
                let block = self.bounds.get(on).map(|cell| cell.get()).filter(|bounds| bounds.size.width > px(0.));
                let anchor = match (words, block) {
                    (Some(words), Some(block)) => Some(if block.right() > words.right() { block } else { words }),
                    (words, block) => words.or(block),
                };
                (thread.as_str(), anchor, note.request)
            }
            super::Open::New => (NEW, self.gutter.begun.map(|begun| Bounds { origin: begun.origin + self.gutter.sheet.get().origin, size: begun.size }), false),
        };
        let Some(anchor) = anchor else { return Talk::Under };
        let wide = super::layout::gutter_width(look);
        let rest = if self.gutter.rest.width > px(0.) { self.gutter.rest } else { gpui::size(wide, look.length(token::SPACE_4) * 4.) };
        let laid = self.gutter.cards.get(key).map(|card| card.get()).filter(|card| card.size.width > px(0.));
        let place = laid.unwrap_or(Bounds { origin: gpui::point(column.right() + look.length(token::SPACE_8), anchor.top()), size: gpui::size(wide, rest.height) });
        let hue = if request { token::STATUS_AWAITING_REVIEW } else { token::ACCENT };
        Talk::Card(TalkCard {
            at: Bounds { origin: place.origin - frame.origin, size: place.size },
            reach: anchor.right() + look.length(token::SPACE_4) - frame.left(),
            rest,
            turn: self.gutter.turns,
            open: self.gutter.open.clone(),
            holds: self.gutter.holds.clone(),
            fill: mixed(look, hue, 0.06),
            ink: note_ink(look, request),
            corner: shape.corner(),
            page,
        })
    }

    /// Comment and Request change, on a raised bar. A press opens the comment's card in the gutter beside the words.
    fn selection_bar(&self, block: &str, words: &str, shape: &Rc<Shape>, cx: &Context<Self>) -> AnyElement {
        let look = &shape.look;
        let whole = words.trim().is_empty();
        let press = |label: &'static str, said: &'static str, glyph_name: &'static str| {
            let (block, quote) = (block.to_string(), words.trim().to_string());
            labelled(
                div()
                    .id(SharedString::from(format!("blocks-{}:{block}", label.to_lowercase().replace(' ', "-"))))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_1))
                    .h(look.length(token::H_CONTROL))
                    .px(look.length(token::SPACE_2))
                    .rounded(look.length(token::RADIUS_MD))
                    .text_size(look.length(token::TEXT_SM))
                    .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                    .text_color(look.color(token::FG_DEFAULT))
                    .whitespace_nowrap()
                    .cursor_pointer()
                    .hover(|style| style.bg(look.color(token::BG_HOVER)))
                    .tooltip(tip(said))
                    .child(glyph(look, glyph_name, Size::Small, look.color(token::FG_SUBTLE)))
                    .child(label)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        // On a draft the note is written beside the words and goes with his Ask for changes.
                        if this.place == super::Place::Noted {
                            this.selected = None;
                            gpui_base::TextSelection::clear(window, cx);
                            this.write_note(block.clone(), quote.clone(), label == "Request change", window, cx);
                            return;
                        }
                        let at = this.begin(this.picked_spot().or_else(|| this.spot(&block)));
                        let section = this.section_of(&block);
                        this.selected = None;
                        gpui_base::TextSelection::clear(window, cx);
                        cx.emit(BlockEvent::Comment { quote: quote.clone(), block: block.clone(), section, at });
                    })),
                Role::Button,
                label,
            )
        };
        labelled(
            div()
                .id("blocks-selection-bar")
                // It stands over the page: nothing under it takes a press meant for it.
                .occlude()
                .flex_none()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_1))
                .p(look.length(token::SPACE_1))
                .rounded(look.length(token::RADIUS_LG))
                .bg(look.color(token::BG_OVERLAY))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_DEFAULT))
                .shadow(look.shadows(token::SHADOW_OVERLAY))
                .child(press("Comment", if whole { "Comment on the chart" } else { "Comment on the words you selected" }, "message-square"))
                .child(div().w(look.length(token::BORDER_WIDTH)).h(look.length(token::SPACE_4)).bg(look.color(token::BORDER_SUBTLE)))
                .child(press("Request change", if whole { "Ask the Job to change the chart" } else { "Ask the Job to change the words you selected" }, "pencil")),
            Role::Toolbar,
            if whole { "Selected chart" } else { "Selected words" },
        )
        .into_any_element()
    }

    /// Where the words he selected stand in the page's frame, as a note box opening under them wants it.
    pub(super) fn picked_spot(&self) -> Option<Bounds<Pixels>> {
        let picked = self.gutter.picked?;
        let (sheet, frame) = (self.gutter.sheet.get(), self.frame.get());
        Some(Bounds { origin: picked.origin + sheet.origin - frame.origin, size: picked.size })
    }

    /// Where the line a thread's words start on stands in the page's frame: a cell's, not its table's. Its block's
    /// bounds until its words are laid out.
    pub(super) fn note_spot(&self, thread: &str, block: &str) -> Option<Bounds<Pixels>> {
        let laid = self.placed.get(thread).and_then(|(key, _)| self.gutter.words.get(key)).map(|cell| cell.get()).filter(|(bounds, _, _)| bounds.size.width > px(0.));
        let Some((bounds, _, line)) = laid else { return self.spot(block) };
        let level = self.gutter.levels.get(thread).copied().unwrap_or(line / 2.);
        let top = bounds.top() + level - line / 2.;
        Some(Bounds { origin: gpui::point(bounds.left(), top) - self.frame.get().origin, size: gpui::size(bounds.size.width, line) })
    }

    /// One note's card: who said it and whether it is a request, the words it is on, what he said and the agent's answer.
    fn note_card(&self, note: &Note, fill: bool, shape: &Rc<Shape>, cx: &Context<Self>) -> AnyElement {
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
            .when(fill, |card| card.flex_none().h_full())
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_1))
            .px(look.length(token::SPACE_3))
            .py(look.length(token::SPACE_2))
            .rounded(shape.corner())
            .bg(mixed(look, hue, if lit { 0.12 } else { 0.06 }))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(ink.opacity(if lit { 1. } else { 0.45 }))
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| this.light(hovered.then(|| hover_thread.clone()), cx)))
            // A draft's note has no thread: it waits to go with his Ask for changes.
            .when(self.place != super::Place::Noted, |card| {
                card.cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let at = this.note_spot(&thread, &block);
                        cx.emit(BlockEvent::Note { thread: thread.clone(), at });
                    }))
                    .tooltip(tip("Open the thread"))
            })
            .child(who)
            .children((!note.quote.is_empty()).then(|| div().text_size(look.length(token::TEXT_2XS)).text_color(look.color(token::FG_SUBTLE)).child(SharedString::from(format!("\u{201c}{}\u{201d}", cut(&note.quote, 60))))))
            .child(div().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(note.said.clone())))
            .children(answer)
            .children(probe);
        let name = if note.quote.is_empty() { "Note on the chart".to_string() } else { format!("Note on \u{201c}{}\u{201d}", cut(&note.quote, 60)) };
        labelled(card, Role::Button, name).into_any_element()
    }
}
