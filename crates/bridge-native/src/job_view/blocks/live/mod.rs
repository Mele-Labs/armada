//! Words edited where they are drawn, as in a document editor: a press puts the caret at a character and typing changes
//! the words there. Marks are drawn without their markers, ⌘B, ⌘I and ⌘E set them, ↩ splits a block and ⌫ at its start
//! joins it to the one above.
//!
//! [`LiveText`] holds the caret, the keys and undo; a [`Backend`] holds the text and makes each edit on it
//! (`markdown.rs` for Markdown, every byte he did not change kept). [`LivePiece`] draws one piece of words and takes the
//! pointer. Markdown goes in, and [`LiveEvent::Changed`] says what it became.
//!
//! What a host can hook: an `armada://` link is one atom; `/` and `@` typed call [`LiveText::on_trigger`]; a pasted
//! image goes to [`LiveText::on_image`]; a block made or taken is named in [`LiveEvent::Changed`]; the caret is read and
//! set by block id; and undo takes back a split or a join as it does typing.

mod caret;
mod element;
pub(in crate::job_view::blocks) mod inline;
pub(in crate::job_view::blocks) mod markdown;

use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    div, prelude::*, AnyElement, App, Bounds, ClipboardEntry, ClipboardItem, Context, Entity, EntityInputHandler, EventEmitter, FocusHandle, Pixels, Point, Role, SharedString,
    TextLayout, UTF16Selection, Window,
};
use gpui_base::actions::{SelectDown, SelectLeft, SelectRight, SelectUp};
use gpui_component::input::{
    Backspace, Copy, Cut, Delete, DeleteToBeginningOfLine, DeleteToEndOfLine, DeleteToNextWordEnd, DeleteToPreviousWordStart, Enter, Escape, IndentInline, MoveDown, MoveEnd, MoveHome, MoveLeft,
    MoveRight, MoveToEnd, MoveToEndOfLine, MoveToNextWord, MoveToPreviousWord, MoveToStart, MoveToStartOfLine, MoveUp, OutdentInline, Paste, Redo, SelectAll, SelectToEnd, SelectToEndOfLine,
    SelectToNextWordEnd, SelectToPreviousWordStart, SelectToStart, SelectToStartOfLine, Undo,
};

pub(in crate::job_view::blocks) use caret::Caret;
pub(in crate::job_view::blocks) use element::LivePiece;
use inline::Marks;

use crate::labels::labelled;

/// How long the caret shows, and how long it hides.
const BLINK: Duration = Duration::from_millis(600);

/// One run of words he edits: a paragraph, a heading, a list item, a table cell or a quote.
#[derive(Clone, Debug)]
pub(in crate::job_view::blocks) struct Piece {
    /// Where it stands in the text, as the host's keys name it: `2`, `1#h`, `3/0`, `6#c0.1`.
    pub key: String,
    /// Its block's id with the rest of its key: a block keeps its id while blocks are made and taken round it.
    // Hooks 4 and 5 for a host that keeps block ids; the draft keeps none.
    #[cfg_attr(not(test), allow(dead_code))]
    pub id: String,
    pub kind: Kind,
    pub line: inline::Inline,
}

#[derive(Clone, Debug, PartialEq)]
pub(in crate::job_view::blocks) enum Kind {
    Prose,
    Heading,
    Item,
    Cell,
    Quote,
    /// An empty paragraph held open, unwritten until he types in it.
    Ghost,
}

impl Kind {
    /// A heading and a cell are one line: a line break typed in one is a space.
    pub fn one_line(&self) -> bool {
        matches!(self, Kind::Heading | Kind::Cell)
    }
}

/// One edit, by piece and drawn offset.
#[derive(Clone, Debug)]
pub(in crate::job_view::blocks) enum Op {
    Type { piece: usize, at: usize, words: String },
    Delete { piece: usize, range: Range<usize> },
    Toggle { piece: usize, range: Range<usize>, mark: Marks },
    Split { piece: usize, at: usize },
    Break { piece: usize, at: usize },
    Join { piece: usize },
    /// Markdown put in place of `range` as written, not escaped: what a host's trigger inserts.
    Raw { piece: usize, range: Range<usize>, markdown: String },
}

/// What an edit did: where the caret goes, and the blocks it made or took.
#[derive(Clone, Debug)]
pub(in crate::job_view::blocks) struct Done {
    pub caret: Spot,
    pub blocks: Vec<BlockChange>,
    /// The edit stayed inside one block, read again alone: its place in the blocks and its source now.
    pub touched: Option<(usize, Range<usize>)>,
}

/// A place in the words: a piece and a drawn offset in it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::job_view::blocks) struct Spot {
    pub piece: usize,
    pub at: usize,
}

/// A block an edit made, after the block it follows, or took.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::job_view::blocks) enum BlockChange {
    Inserted { after: Option<String>, id: String },
    Removed { id: String },
}

/// The text and its block ids as they stood, for undo.
#[derive(Clone)]
pub(in crate::job_view::blocks) struct Saved {
    pub source: String,
    pub ids: Vec<String>,
}

/// One step of undo: the text on the other side of it, and where the caret stood before the edit and after it.
struct Step {
    saved: Saved,
    before: Spot,
    after: Spot,
}

/// The text the editor edits, and how each edit is made on it.
pub(in crate::job_view::blocks) trait Backend {
    fn source(&self) -> &str;
    fn pieces(&self) -> &[Piece];
    /// New text from outside: read again, every block named afresh.
    fn reset(&mut self, source: &str);
    fn saved(&self) -> Saved;
    fn restore(&mut self, saved: Saved);
    /// How a block it makes is named.
    fn name_with(&mut self, namer: Box<dyn FnMut() -> String>);
    /// The number of blocks before the paragraph held open, where one is.
    fn held_open_after(&self) -> Option<usize>;
    /// The caret moved to `caret`: a paragraph held open it left goes, and the caret's piece with it.
    fn left(&mut self, caret: Spot) -> Spot;
    fn edit(&mut self, op: Op) -> Option<Done>;
}

#[derive(Clone, Debug)]
pub(in crate::job_view::blocks) enum LiveEvent {
    /// The text changed: all of it, and the blocks made or taken.
    Changed {
        source: String,
        #[cfg_attr(not(test), allow(dead_code))]
        blocks: Vec<BlockChange>,
        /// The one block the edit stayed in, where it did: its place and its source now. The page reads that block alone.
        touched: Option<(usize, Range<usize>)>,
    },
    /// Esc: the words let go of the keys.
    Escaped,
}

type Trigger = Box<dyn FnMut(char, Spot, Bounds<Pixels>, &mut Window, &mut Context<LiveText>)>;
type Image = Box<dyn FnMut(gpui::Image, &mut Window, &mut Context<LiveText>)>;

/// Words he edits in place.
pub(in crate::job_view::blocks) struct LiveText {
    focus: FocusHandle,
    backend: Box<dyn Backend>,
    caret: Spot,
    /// Where a selection started: the caret's own place where there is none. Always in the caret's piece.
    anchor: Spot,
    /// The marks the next words typed take, after ⌘B with nothing selected.
    pending: Option<Marks>,
    /// Spaces typed at the end of the caret's piece, which the Markdown would drop: drawn, and written with the next words.
    trailing: String,
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// The last edit was words typed, so the next joins its undo.
    typing: bool,
    /// What an input method is composing, drawn at the caret and written only when it is done.
    composing: Option<String>,
    /// Where ↑ and ↓ aim across lines of different length.
    goal_x: Option<Pixels>,
    /// Each piece's words as last laid out, by key.
    laid: Rc<RefCell<HashMap<String, TextLayout>>>,
    dragging: bool,
    /// `/` or `@` typed: the character, where it stands, and where it is drawn in the window.
    pub on_trigger: Option<Trigger>,
    /// An image pasted. Where no host takes it, nothing is pasted.
    pub on_image: Option<Image>,
}

impl EventEmitter<LiveEvent> for LiveText {}

impl LiveText {
    pub(in crate::job_view::blocks) fn new(source: &str, cx: &mut Context<Self>) -> Self {
        LiveText {
            focus: cx.focus_handle(),
            backend: Box::new(markdown::Markdown::new(source)),
            caret: Spot::default(),
            anchor: Spot::default(),
            pending: None,
            trailing: String::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            typing: false,
            composing: None,
            goal_x: None,
            laid: Rc::default(),
            dragging: false,
            on_trigger: None,
            on_image: None,
        }
    }

    /// Text from outside, such as a newer revision: read again. Undo starts over.
    pub(in crate::job_view::blocks) fn set_source(&mut self, source: &str, cx: &mut Context<Self>) {
        if self.backend.source() == source {
            return;
        }
        self.backend.reset(source);
        self.undo.clear();
        self.redo.clear();
        self.caret = self.clamped(self.caret);
        self.anchor = self.caret;
        cx.notify();
    }

    pub(in crate::job_view::blocks) fn source(&self) -> &str {
        self.backend.source()
    }

    pub(in crate::job_view::blocks) fn pieces(&self) -> &[Piece] {
        self.backend.pieces()
    }

    pub(in crate::job_view::blocks) fn held_open_after(&self) -> Option<usize> {
        self.backend.held_open_after()
    }

    pub(in crate::job_view::blocks) fn focused(&self, window: &Window) -> bool {
        self.focus.is_focused(window)
    }

    /// The words of piece `key`.
    pub(in crate::job_view::blocks) fn text_of(&self, key: &str) -> Option<&str> {
        self.pieces().iter().find(|piece| piece.key == key).map(|piece| piece.line.text.as_str())
    }

    /// The words selected, with the key of the piece they are in.
    pub(in crate::job_view::blocks) fn selection(&self) -> Option<(String, String)> {
        let range = self.selected()?;
        let piece = self.pieces().get(self.caret.piece)?;
        Some((piece.key.clone(), piece.line.text.get(range)?.to_string()))
    }

    /// Where the words selected were last drawn, in the window: the lines they cover, as one box.
    pub(in crate::job_view::blocks) fn selection_bounds(&self) -> Option<Bounds<Pixels>> {
        let range = self.selected()?;
        let piece = self.pieces().get(self.caret.piece)?;
        let laid = self.laid.borrow();
        let layout = laid.get(&piece.key)?;
        let (start, end) = (element::start_of(layout, &piece.line.text, range.start)?, layout.position_for_index(range.end)?);
        crate::job_view::blocks::selectable::quads(start, end, layout.bounds(), layout.line_height()).into_iter().reduce(|one, two| one.union(&two))
    }

    /// The caret, by the id of its piece and its drawn offset.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::job_view::blocks) fn caret(&self) -> (String, usize) {
        self.pieces().get(self.caret.piece).map_or((String::new(), 0), |piece| (piece.id.clone(), self.caret.at))
    }

    /// The caret put at `offset` in the piece with id `id`. False where no piece has it.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::job_view::blocks) fn set_caret(&mut self, id: &str, offset: usize, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(piece) = self.pieces().iter().position(|piece| piece.id == id) else { return false };
        let at = self.clamped(Spot { piece, at: offset });
        self.go(at, false);
        self.trim_leads(false, cx);
        window.focus(&self.focus, cx);
        cx.notify();
        true
    }

    /// How a block the editor makes is named, in place of `b<n>`.
    #[allow(dead_code)]
    pub(in crate::job_view::blocks) fn name_with(&mut self, namer: Box<dyn FnMut() -> String>) {
        self.backend.name_with(namer);
    }

    /// The trigger character at `at` replaced by Markdown the host wrote, as one edit.
    #[allow(dead_code)]
    pub(in crate::job_view::blocks) fn replace_trigger(&mut self, at: Spot, markdown: String, cx: &mut Context<Self>) {
        self.change(false, cx, move |backend| backend.edit(Op::Raw { piece: at.piece, range: at.at..at.at + 1, markdown }));
    }

    // -- the caret ----------------------------------------------------------------------------------------------------

    fn line(&self, piece: usize) -> Option<&inline::Inline> {
        self.pieces().get(piece).map(|piece| &piece.line)
    }

    fn len_of(&self, piece: usize) -> usize {
        self.line(piece).map_or(0, |line| line.text.len())
    }

    /// The selection in the caret's piece, where there is one.
    fn selected(&self) -> Option<Range<usize>> {
        (self.anchor.piece == self.caret.piece && self.anchor.at != self.caret.at).then(|| self.anchor.at.min(self.caret.at)..self.anchor.at.max(self.caret.at))
    }

    /// A spot made to stand on a character's edge in a piece that is there.
    fn clamped(&self, spot: Spot) -> Spot {
        let count = self.pieces().len();
        if count == 0 {
            return Spot::default();
        }
        let piece = spot.piece.min(count - 1);
        let Some(line) = self.line(piece) else { return Spot::default() };
        Spot { piece, at: line.offset(line.index(spot.at.min(line.text.len()))) }
    }

    /// The caret to `to`; with `select` the selection grows to it, within the piece it started in.
    fn go(&mut self, to: Spot, select: bool) {
        if select {
            let to = if to.piece == self.anchor.piece {
                to
            } else if to.piece > self.anchor.piece {
                Spot { piece: self.anchor.piece, at: self.len_of(self.anchor.piece) }
            } else {
                Spot { piece: self.anchor.piece, at: 0 }
            };
            self.caret = to;
        } else {
            let to = self.backend.left(to);
            self.caret = self.clamped(to);
            self.anchor = self.caret;
        }
        self.pending = None;
        self.trailing.clear();
        self.typing = false;
        self.goal_x = None;
        self.composing = None;
    }

    fn moved(&mut self, to: Spot, select: bool, cx: &mut Context<Self>) {
        self.go(to, select);
        self.trim_leads(false, cx);
        cx.notify();
    }

    /// Spaces he typed where a piece's words start, taken out of every piece the caret is not in, or of all with `all`:
    /// the Markdown keeps one there only as an escape, so a space stays only while the caret is where he typed it. Undo
    /// does not step through this.
    fn trim_leads(&mut self, all: bool, cx: &mut Context<Self>) {
        let mut trimmed = false;
        for piece in 0..self.pieces().len() {
            let kept = self.line(piece).map_or(0, inline::Inline::kept_lead);
            if kept == 0 || (!all && piece == self.caret.piece) {
                continue;
            }
            if self.backend.edit(Op::Delete { piece, range: 0..kept }).is_some() {
                trimmed = true;
                if piece == self.caret.piece {
                    self.caret.at = self.caret.at.saturating_sub(kept);
                }
            }
        }
        if trimmed {
            self.caret = self.clamped(self.caret);
            self.anchor = self.clamped(self.anchor);
            cx.emit(LiveEvent::Changed { source: self.backend.source().to_string(), blocks: Vec::new(), touched: None });
        }
    }

    // -- edits --------------------------------------------------------------------------------------------------------

    /// An edit made as one step of undo. `coalesce` joins it to words typed just before.
    fn change(&mut self, coalesce: bool, cx: &mut Context<Self>, edit: impl FnOnce(&mut dyn Backend) -> Option<Done>) -> bool {
        let (saved, before) = (self.backend.saved(), self.caret);
        let Some(done) = edit(self.backend.as_mut()) else { return false };
        let after = self.clamped(done.caret);
        match self.undo.last_mut() {
            // Words typed join the step before: it ends where they do.
            Some(step) if coalesce && self.typing => step.after = after,
            _ => self.undo.push(Step { saved, before, after }),
        }
        self.redo.clear();
        self.typing = coalesce;
        self.caret = after;
        self.anchor = self.caret;
        self.goal_x = None;
        cx.emit(LiveEvent::Changed { source: self.backend.source().to_string(), blocks: done.blocks, touched: done.touched });
        // ↩ took the caret to the next piece: what it left keeps no space typed where it starts.
        if after.piece != before.piece {
            self.trim_leads(false, cx);
        }
        cx.notify();
        true
    }

    /// Words typed at the caret, over the selection or `over`, in the marks set for them.
    fn type_words(&mut self, words: &str, over: Option<Range<usize>>, cx: &mut Context<Self>) -> bool {
        let caret = self.caret;
        let over = over.or_else(|| self.selected()).filter(|range| !range.is_empty());
        let at_end = over.is_none() && caret.at == self.len_of(caret.piece) && self.pieces().get(caret.piece).is_some_and(|piece| piece.kind != Kind::Ghost);
        if at_end && !words.is_empty() && words.chars().all(|one| one == ' ') {
            self.trailing.push_str(words);
            cx.notify();
            return true;
        }
        let words = if at_end { format!("{}{words}", std::mem::take(&mut self.trailing)) } else { words.to_string() };
        let pending = self.pending;
        let plain = over.is_none();
        let coalesce = plain && !words.starts_with(char::is_whitespace);
        let typed = self.change(coalesce, cx, move |backend| {
            let mut blocks = Vec::new();
            let mut at = caret;
            // Where every edit made stayed in one block, the last says where it stands now.
            let mut steps = Vec::new();
            if let Some(range) = over {
                let done = backend.edit(Op::Delete { piece: caret.piece, range })?;
                at = done.caret;
                blocks.extend(done.blocks);
                steps.push(done.touched);
            }
            let before = backend.pieces().get(at.piece).map_or(0, |piece| if piece.kind == Kind::Ghost { 0 } else { piece.line.text.len() });
            let mut done = backend.edit(Op::Type { piece: at.piece, at: at.at, words })?;
            blocks.append(&mut done.blocks);
            steps.push(done.touched.clone());
            if let Some(wanted) = pending {
                let after = backend.pieces().get(done.caret.piece).map_or(0, |piece| piece.line.text.len());
                let range = done.caret.at.saturating_sub(after.saturating_sub(before))..done.caret.at;
                for mark in [Marks::BOLD, Marks::ITALIC, Marks::CODE, Marks::STRIKE] {
                    let line = &backend.pieces().get(done.caret.piece)?.line;
                    let (low, high) = (line.index(range.start), line.index(range.end));
                    let has = low < high && line.chars[low..high].iter().all(|one| one.marks.has(mark));
                    if low < high && has != wanted.has(mark) {
                        let mut toggled = backend.edit(Op::Toggle { piece: done.caret.piece, range: range.clone(), mark })?;
                        blocks.append(&mut toggled.blocks);
                        steps.push(toggled.touched);
                    }
                }
            }
            let block = steps.first().cloned().flatten().map(|(block, _)| block);
            let one = steps.iter().all(|step| step.as_ref().map(|(at, _)| *at) == block);
            Some(Done { caret: done.caret, blocks, touched: steps.pop().flatten().filter(|_| one) })
        });
        // The marks set stay for the words typed after, until the caret moves; a word begun with a space takes the
        // letters after it into its step.
        if typed {
            self.pending = pending;
            self.typing = plain;
        }
        typed
    }

    /// The selection, or the characters from `range` in the caret's piece, taken out.
    fn delete(&mut self, range: Range<usize>, cx: &mut Context<Self>) -> bool {
        let piece = self.caret.piece;
        let range = self.selected().unwrap_or(range);
        if range.is_empty() {
            return false;
        }
        self.change(false, cx, move |backend| backend.edit(Op::Delete { piece, range }))
    }

    fn join(&mut self, piece: usize, cx: &mut Context<Self>) -> bool {
        self.change(false, cx, move |backend| backend.edit(Op::Join { piece }))
    }

    /// The caret goes back where it stood before the edit.
    fn undo_step(&mut self, cx: &mut Context<Self>) {
        let Some(Step { saved, before, after }) = self.undo.pop() else { return };
        self.redo.push(Step { saved: self.backend.saved(), before, after });
        self.restored(saved, before, cx);
    }

    /// The caret goes where the edit done again ends.
    fn redo_step(&mut self, cx: &mut Context<Self>) {
        let Some(Step { saved, before, after }) = self.redo.pop() else { return };
        self.undo.push(Step { saved: self.backend.saved(), before, after });
        self.restored(saved, after, cx);
    }

    fn restored(&mut self, saved: Saved, caret: Spot, cx: &mut Context<Self>) {
        self.backend.restore(saved);
        self.caret = self.clamped(caret);
        self.anchor = self.caret;
        self.typing = false;
        self.pending = None;
        cx.emit(LiveEvent::Changed { source: self.backend.source().to_string(), blocks: Vec::new(), touched: None });
        cx.notify();
    }

    /// ⌘B, ⌘I or ⌘E: the mark on the selection, or on the words typed next.
    fn toggle(&mut self, mark: Marks, cx: &mut Context<Self>) {
        match self.selected() {
            Some(range) => {
                let (piece, anchor, caret) = (self.caret.piece, self.anchor, self.caret);
                if self.change(false, cx, move |backend| backend.edit(Op::Toggle { piece, range, mark })) {
                    // The words are the same: the selection stays on them.
                    self.anchor = anchor;
                    self.caret = caret;
                }
            }
            None => {
                let base = self.pending.unwrap_or_else(|| self.marks_at(self.caret));
                self.pending = Some(base.toggled(mark));
                cx.notify();
            }
        }
    }

    /// The marks words typed at `spot` take: those of the character before it.
    fn marks_at(&self, spot: Spot) -> Marks {
        let Some(line) = self.line(spot.piece) else { return Marks::default() };
        let index = line.index(spot.at);
        index.checked_sub(1).and_then(|before| line.chars.get(before)).map_or(Marks::default(), |one| one.marks.without(Marks::LINK))
    }

    // -- moving -------------------------------------------------------------------------------------------------------

    fn step_left(&self, spot: Spot) -> Spot {
        let Some(line) = self.line(spot.piece) else { return spot };
        if spot.at == 0 {
            return match spot.piece.checked_sub(1) {
                Some(before) => Spot { piece: before, at: self.len_of(before) },
                None => spot,
            };
        }
        let back = line.text[..spot.at].chars().next_back().map_or(0, char::len_utf8);
        Spot { piece: spot.piece, at: line.snapped(spot.at - back, false) }
    }

    fn step_right(&self, spot: Spot) -> Spot {
        let Some(line) = self.line(spot.piece) else { return spot };
        if spot.at >= line.text.len() {
            return if spot.piece + 1 < self.pieces().len() { Spot { piece: spot.piece + 1, at: 0 } } else { spot };
        }
        let ahead = line.text[spot.at..].chars().next().map_or(0, char::len_utf8);
        Spot { piece: spot.piece, at: line.snapped(spot.at + ahead, true) }
    }

    fn word_left(&self, spot: Spot) -> Spot {
        let Some(line) = self.line(spot.piece) else { return spot };
        if spot.at == 0 {
            return self.step_left(spot);
        }
        let text = &line.text[..spot.at];
        let trimmed = text.trim_end_matches(|one: char| !one.is_alphanumeric());
        let start = trimmed.trim_end_matches(char::is_alphanumeric).len();
        Spot { piece: spot.piece, at: line.snapped(start, false) }
    }

    fn word_right(&self, spot: Spot) -> Spot {
        let Some(line) = self.line(spot.piece) else { return spot };
        if spot.at >= line.text.len() {
            return self.step_right(spot);
        }
        let text = &line.text[spot.at..];
        let skipped = text.len() - text.trim_start_matches(|one: char| !one.is_alphanumeric()).len();
        let rest = &text[skipped..];
        let word = rest.len() - rest.trim_start_matches(char::is_alphanumeric).len();
        Spot { piece: spot.piece, at: line.snapped(spot.at + skipped + word, true) }
    }

    /// The word round `at`, for a double press.
    fn word_round(&self, piece: usize, at: usize) -> Range<usize> {
        let Some(line) = self.line(piece) else { return at..at };
        let text = &line.text;
        let start = text[..at].trim_end_matches(char::is_alphanumeric).len();
        let end = at + (text[at..].len() - text[at..].trim_start_matches(char::is_alphanumeric).len());
        start..end
    }

    /// The caret a line up or down, aiming at the same left edge: within the piece, then into the nearest piece that
    /// way as laid out.
    fn vertical(&mut self, down: bool, select: bool, cx: &mut Context<Self>) {
        let caret = self.caret;
        let Some(piece) = self.pieces().get(caret.piece) else { return };
        let laid = self.laid.clone();
        let laid = laid.borrow();
        let Some(layout) = laid.get(&piece.key) else {
            drop(laid);
            let to = if down { self.step_right(Spot { piece: caret.piece, at: self.len_of(caret.piece) }) } else { self.step_left(Spot { piece: caret.piece, at: 0 }) };
            self.moved(to, select, cx);
            return;
        };
        let Some(at) = layout.position_for_index(caret.at.min(layout.len())) else { return };
        let line = layout.line_height();
        let bounds = layout.bounds();
        let x = self.goal_x.unwrap_or(at.x);
        let y = if down { at.y + line * 1.5 } else { at.y - line * 0.5 };
        let index = |layout: &TextLayout, point: Point<Pixels>| layout.index_for_position(point).unwrap_or_else(|nearest| nearest);
        let to = if y >= bounds.top() && y < bounds.bottom() {
            Spot { piece: caret.piece, at: index(layout, Point::new(x, y)) }
        } else if select {
            Spot { piece: caret.piece, at: if down { self.len_of(caret.piece) } else { 0 } }
        } else {
            let mut best: Option<((Pixels, Pixels), usize)> = None;
            for (other, one) in self.pieces().iter().enumerate() {
                let Some(found) = laid.get(&one.key).filter(|_| other != caret.piece) else { continue };
                let them = found.bounds();
                let gap = if down { them.top() - bounds.bottom() } else { bounds.top() - them.bottom() };
                if gap < -line * 0.5 {
                    continue;
                }
                let aside = if x < them.left() { them.left() - x } else if x > them.right() { x - them.right() } else { Pixels::ZERO };
                if best.as_ref().is_none_or(|(score, _)| (gap, aside) < *score) {
                    best = Some(((gap, aside), other));
                }
            }
            match best {
                Some((_, other)) => {
                    let found = &laid[&self.pieces()[other].key];
                    let them = found.bounds();
                    let line = found.line_height();
                    let y = if down { them.top() + line * 0.5 } else { them.bottom() - line * 0.5 };
                    Spot { piece: other, at: index(found, Point::new(x.max(them.left()).min(them.right()), y)) }
                }
                None => Spot { piece: caret.piece, at: if down { self.len_of(caret.piece) } else { 0 } },
            }
        };
        drop(laid);
        let to = self.on_edge(to);
        self.moved(to, select, cx);
        self.goal_x = Some(x);
    }

    /// A spot from a layout made to stand on a character's edge, off an atom's inside.
    fn on_edge(&self, spot: Spot) -> Spot {
        let Some(line) = self.line(spot.piece) else { return spot };
        let mut at = spot.at.min(line.text.len());
        while !line.text.is_char_boundary(at) {
            at -= 1;
        }
        Spot { piece: spot.piece, at: line.snapped(at, true) }
    }

    /// The start or end of the line the caret is on, as laid out.
    fn line_edge(&self, end: bool) -> Spot {
        let caret = self.caret;
        let whole = Spot { piece: caret.piece, at: if end { self.len_of(caret.piece) } else { 0 } };
        let Some(piece) = self.pieces().get(caret.piece) else { return whole };
        let laid = self.laid.borrow();
        let Some(layout) = laid.get(&piece.key) else { return whole };
        let Some(at) = layout.position_for_index(caret.at.min(layout.len())) else { return whole };
        let bounds = layout.bounds();
        let y = at.y + layout.line_height() * 0.5;
        let x = if end { bounds.right() + layout.line_height() } else { bounds.left() - layout.line_height() };
        let found = layout.index_for_position(Point::new(x, y)).unwrap_or_else(|nearest| nearest);
        drop(laid);
        self.on_edge(Spot { piece: caret.piece, at: found })
    }

    // -- the pointer --------------------------------------------------------------------------------------------------

    fn index_of(&self, key: &str) -> Option<usize> {
        self.pieces().iter().position(|piece| piece.key == key)
    }

    /// A press at drawn offset `at` of piece `key`: the caret there, a word selected on a double press, the piece on a
    /// triple, the selection grown with ⇧.
    fn press(&mut self, key: &str, at: usize, extend: bool, clicks: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(piece) = self.index_of(key) else { return };
        window.focus(&self.focus, cx);
        let spot = self.on_edge(Spot { piece, at });
        if extend && piece == self.anchor.piece {
            self.go(spot, true);
        } else {
            self.go(spot, false);
        }
        match clicks {
            2 => {
                let word = self.word_round(self.caret.piece, self.caret.at);
                self.anchor = Spot { piece: self.caret.piece, at: word.start };
                self.caret = Spot { piece: self.caret.piece, at: word.end };
            }
            3.. => {
                self.anchor = Spot { piece: self.caret.piece, at: 0 };
                self.caret = Spot { piece: self.caret.piece, at: self.len_of(self.caret.piece) };
            }
            _ => {}
        }
        self.trim_leads(false, cx);
        self.dragging = clicks == 1;
        cx.notify();
    }

    /// The pointer dragged to drawn offset `at` of piece `key`: the selection grows to it.
    fn drag_to(&mut self, key: &str, at: usize, cx: &mut Context<Self>) {
        if !self.dragging || self.index_of(key) != Some(self.anchor.piece) {
            return;
        }
        let spot = self.on_edge(Spot { piece: self.anchor.piece, at });
        if spot != self.caret {
            self.caret = spot;
            cx.notify();
        }
    }

    fn release(&mut self) {
        self.dragging = false;
    }

    // -- keys ---------------------------------------------------------------------------------------------------------

    fn on_enter(&mut self, action: &Enter, _: &mut Window, cx: &mut Context<Self>) {
        // ⌘↩ is the host's.
        if action.secondary {
            cx.propagate();
            return;
        }
        let kind = self.pieces().get(self.caret.piece).map(|piece| piece.kind.clone());
        if kind == Some(Kind::Cell) {
            self.next_cell(true, cx);
            return;
        }
        if action.shift {
            let (piece, at) = (self.caret.piece, self.caret.at);
            if let Some(range) = self.selected() {
                self.delete(range, cx);
            }
            let at = if self.caret.piece == piece { self.caret.at } else { at };
            self.change(false, cx, move |backend| backend.edit(Op::Break { piece, at }));
            return;
        }
        if let Some(range) = self.selected() {
            self.delete(range, cx);
        }
        let caret = self.caret;
        self.change(false, cx, move |backend| backend.edit(Op::Split { piece: caret.piece, at: caret.at }));
    }

    /// ↩ or Tab in a cell: the next cell of the table, or the one before.
    fn next_cell(&mut self, forward: bool, cx: &mut Context<Self>) -> bool {
        let piece = self.caret.piece;
        let block = |key: &str| key.split('#').next().unwrap_or_default().to_string();
        let Some(here) = self.pieces().get(piece).map(|one| block(&one.key)) else { return false };
        let to = if forward { piece + 1 } else { piece.wrapping_sub(1) };
        let Some(next) = self.pieces().get(to).filter(|one| one.kind == Kind::Cell && block(&one.key) == here) else { return false };
        let at = next.line.text.len();
        self.moved(Spot { piece: to, at }, false, cx);
        true
    }

    fn on_indent(&mut self, _: &IndentInline, _: &mut Window, cx: &mut Context<Self>) {
        if !self.in_cell() || !self.next_cell(true, cx) {
            cx.propagate();
        }
    }

    fn on_outdent(&mut self, _: &OutdentInline, _: &mut Window, cx: &mut Context<Self>) {
        if !self.in_cell() || !self.next_cell(false, cx) {
            cx.propagate();
        }
    }

    fn in_cell(&self) -> bool {
        self.pieces().get(self.caret.piece).is_some_and(|piece| piece.kind == Kind::Cell)
    }

    fn on_backspace(&mut self, _: &Backspace, _: &mut Window, cx: &mut Context<Self>) {
        if self.trailing.pop().is_some() {
                cx.notify();
            return;
        }
        if let Some(range) = self.selected() {
            self.delete(range, cx);
            return;
        }
        let caret = self.caret;
        if caret.at == 0 {
            self.join(caret.piece, cx);
            return;
        }
        let back = self.step_left(caret);
        self.delete(back.at..caret.at, cx);
    }

    fn on_delete(&mut self, _: &Delete, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(range) = self.selected() {
            self.delete(range, cx);
            return;
        }
        let caret = self.caret;
        if caret.at >= self.len_of(caret.piece) {
            self.join_next(cx);
            return;
        }
        let ahead = self.step_right(caret);
        self.delete(caret.at..ahead.at, cx);
    }

    /// ⌦ at a piece's end: the piece below joined onto it, where both are words of their own.
    fn join_next(&mut self, cx: &mut Context<Self>) {
        let words = |kind: &Kind| matches!(kind, Kind::Prose | Kind::Heading | Kind::Quote);
        let piece = self.caret.piece;
        let both = self.pieces().get(piece).is_some_and(|one| words(&one.kind)) && self.pieces().get(piece + 1).is_some_and(|one| words(&one.kind));
        if both {
            self.join(piece + 1, cx);
        }
    }

    fn on_delete_word_back(&mut self, _: &DeleteToPreviousWordStart, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(range) = self.selected() {
            self.delete(range, cx);
            return;
        }
        let caret = self.caret;
        if caret.at == 0 {
            self.join(caret.piece, cx);
            return;
        }
        let to = self.word_left(caret);
        self.delete(to.at..caret.at, cx);
    }

    fn on_delete_word_ahead(&mut self, _: &DeleteToNextWordEnd, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(range) = self.selected() {
            self.delete(range, cx);
            return;
        }
        let caret = self.caret;
        if caret.at >= self.len_of(caret.piece) {
            self.join_next(cx);
            return;
        }
        let to = self.word_right(caret);
        self.delete(caret.at..to.at, cx);
    }

    fn on_delete_line_back(&mut self, _: &DeleteToBeginningOfLine, _: &mut Window, cx: &mut Context<Self>) {
        let caret = self.caret;
        let start = self.line_edge(false);
        self.delete(start.at..caret.at, cx);
    }

    fn on_delete_line_ahead(&mut self, _: &DeleteToEndOfLine, _: &mut Window, cx: &mut Context<Self>) {
        let caret = self.caret;
        let end = self.line_edge(true);
        self.delete(caret.at..end.at, cx);
    }

    fn on_left(&mut self, _: &MoveLeft, _: &mut Window, cx: &mut Context<Self>) {
        let to = match self.selected() {
            Some(range) => Spot { piece: self.caret.piece, at: range.start },
            None => self.step_left(self.caret),
        };
        self.moved(to, false, cx);
    }

    fn on_right(&mut self, _: &MoveRight, _: &mut Window, cx: &mut Context<Self>) {
        let to = match self.selected() {
            Some(range) => Spot { piece: self.caret.piece, at: range.end },
            None => self.step_right(self.caret),
        };
        self.moved(to, false, cx);
    }

    fn on_select_left(&mut self, _: &SelectLeft, _: &mut Window, cx: &mut Context<Self>) {
        let to = self.step_left(self.caret);
        self.moved(to, true, cx);
    }

    fn on_select_right(&mut self, _: &SelectRight, _: &mut Window, cx: &mut Context<Self>) {
        let to = self.step_right(self.caret);
        self.moved(to, true, cx);
    }

    fn on_up(&mut self, _: &MoveUp, _: &mut Window, cx: &mut Context<Self>) {
        self.vertical(false, false, cx);
    }

    fn on_down(&mut self, _: &MoveDown, _: &mut Window, cx: &mut Context<Self>) {
        self.vertical(true, false, cx);
    }

    fn on_select_up(&mut self, _: &SelectUp, _: &mut Window, cx: &mut Context<Self>) {
        self.vertical(false, true, cx);
    }

    fn on_select_down(&mut self, _: &SelectDown, _: &mut Window, cx: &mut Context<Self>) {
        self.vertical(true, true, cx);
    }

    fn on_home(&mut self, _: &MoveHome, _: &mut Window, cx: &mut Context<Self>) {
        let to = self.line_edge(false);
        self.moved(to, false, cx);
    }

    fn on_end(&mut self, _: &MoveEnd, _: &mut Window, cx: &mut Context<Self>) {
        let to = self.line_edge(true);
        self.moved(to, false, cx);
    }

    fn on_line_start(&mut self, _: &MoveToStartOfLine, _: &mut Window, cx: &mut Context<Self>) {
        let to = self.line_edge(false);
        self.moved(to, false, cx);
    }

    fn on_line_end(&mut self, _: &MoveToEndOfLine, _: &mut Window, cx: &mut Context<Self>) {
        let to = self.line_edge(true);
        self.moved(to, false, cx);
    }

    fn on_start(&mut self, _: &MoveToStart, _: &mut Window, cx: &mut Context<Self>) {
        self.moved(Spot::default(), false, cx);
    }

    fn on_end_of_all(&mut self, _: &MoveToEnd, _: &mut Window, cx: &mut Context<Self>) {
        let last = self.pieces().len().saturating_sub(1);
        self.moved(Spot { piece: last, at: self.len_of(last) }, false, cx);
    }

    fn on_word_left(&mut self, _: &MoveToPreviousWord, _: &mut Window, cx: &mut Context<Self>) {
        let to = self.word_left(self.caret);
        self.moved(to, false, cx);
    }

    fn on_word_right(&mut self, _: &MoveToNextWord, _: &mut Window, cx: &mut Context<Self>) {
        let to = self.word_right(self.caret);
        self.moved(to, false, cx);
    }

    fn on_select_word_left(&mut self, _: &SelectToPreviousWordStart, _: &mut Window, cx: &mut Context<Self>) {
        let to = self.word_left(self.caret);
        self.moved(to, true, cx);
    }

    fn on_select_word_right(&mut self, _: &SelectToNextWordEnd, _: &mut Window, cx: &mut Context<Self>) {
        let to = self.word_right(self.caret);
        self.moved(to, true, cx);
    }

    fn on_select_line_start(&mut self, _: &SelectToStartOfLine, _: &mut Window, cx: &mut Context<Self>) {
        let to = self.line_edge(false);
        self.moved(to, true, cx);
    }

    fn on_select_line_end(&mut self, _: &SelectToEndOfLine, _: &mut Window, cx: &mut Context<Self>) {
        let to = self.line_edge(true);
        self.moved(to, true, cx);
    }

    fn on_select_start(&mut self, _: &SelectToStart, _: &mut Window, cx: &mut Context<Self>) {
        self.moved(Spot { piece: self.caret.piece, at: 0 }, true, cx);
    }

    fn on_select_end(&mut self, _: &SelectToEnd, _: &mut Window, cx: &mut Context<Self>) {
        let piece = self.caret.piece;
        self.moved(Spot { piece, at: self.len_of(piece) }, true, cx);
    }

    fn on_select_all(&mut self, _: &SelectAll, _: &mut Window, cx: &mut Context<Self>) {
        let piece = self.caret.piece;
        self.anchor = Spot { piece, at: 0 };
        self.caret = Spot { piece, at: self.len_of(piece) };
        cx.notify();
    }

    fn on_copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if let Some((_, words)) = self.selection() {
            cx.write_to_clipboard(ClipboardItem::new_string(words));
        }
    }

    fn on_cut(&mut self, _: &Cut, _: &mut Window, cx: &mut Context<Self>) {
        if let Some((_, words)) = self.selection() {
            cx.write_to_clipboard(ClipboardItem::new_string(words));
            let range = self.selected().unwrap_or_default();
            self.delete(range, cx);
        }
    }

    fn on_paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = cx.read_from_clipboard() else { return };
        let image = item.entries().iter().find_map(|entry| match entry {
            ClipboardEntry::Image(image) => Some(image.clone()),
            _ => None,
        });
        if let Some(image) = image {
            // An image goes to the host, which may take it; nothing else is pasted.
            if let Some(mut take) = self.on_image.take() {
                take(image, window, cx);
                self.on_image.get_or_insert(take);
            }
            return;
        }
        if let Some(text) = item.text().filter(|text| !text.is_empty()) {
            self.type_words(&text, None, cx);
        }
    }

    fn on_undo(&mut self, _: &Undo, _: &mut Window, cx: &mut Context<Self>) {
        self.undo_step(cx);
    }

    fn on_redo(&mut self, _: &Redo, _: &mut Window, cx: &mut Context<Self>) {
        self.redo_step(cx);
    }

    fn on_escape(&mut self, _: &Escape, window: &mut Window, cx: &mut Context<Self>) {
        self.anchor = self.caret;
        self.pending = None;
        self.composing = None;
        // The caret leaves the words: no piece keeps a space typed where it starts.
        self.trim_leads(true, cx);
        window.blur(cx);
        cx.emit(LiveEvent::Escaped);
        cx.notify();
    }

    fn on_act(&mut self, act: &crate::keymap::Act, _: &mut Window, cx: &mut Context<Self>) {
        let mark = match act.id {
            "block_text_bold" => Marks::BOLD,
            "block_text_italic" => Marks::ITALIC,
            "block_text_code" => Marks::CODE,
            // ⌘Z is bound everywhere to undo the panes, and a text box keeps it: the Act reaches the words before the
            // box's own Undo would.
            "pane_undo" => return self.undo_step(cx),
            "pane_redo" => return self.redo_step(cx),
            _ => {
                cx.propagate();
                return;
            }
        };
        self.toggle(mark, cx);
    }

    // -- an input method ----------------------------------------------------------------------------------------------

    fn caret_text(&self) -> &str {
        self.line(self.caret.piece).map_or("", |line| line.text.as_str())
    }

    /// The caret's piece as drawn: its words, the spaces held at its end, and what an input method is composing at the
    /// caret, with where that starts. The ranges an input method asks for are in it.
    fn shown(&self) -> (String, usize) {
        let mut text = format!("{}{}", self.caret_text(), self.trailing);
        let at = (self.caret.at + self.trailing.len()).min(text.len());
        if let Some(composing) = &self.composing {
            text.insert_str(at, composing);
        }
        (text, at)
    }

    /// Where the caret is drawn in the window, and how tall: none while the words do not hold the keys or words are
    /// selected. At a soft wrap it stands at the start of the next line.
    pub(in crate::job_view::blocks) fn caret_drawn(&self, window: &Window) -> Option<(Point<Pixels>, Pixels)> {
        if !self.focus.is_focused(window) || self.selected().is_some() {
            return None;
        }
        let piece = self.pieces().get(self.caret.piece)?;
        let laid = self.laid.borrow();
        let layout = laid.get(&piece.key)?;
        let (text, at) = self.shown();
        let index = at + self.composing.as_ref().map_or(0, String::len);
        Some((element::start_of(layout, &text, index)?, layout.line_height()))
    }

    /// Where the selected words are drawn in the window: none while the words do not hold the keys or none are selected.
    /// Across a wrap it spans the lines whole.
    pub(in crate::job_view::blocks) fn selection_drawn(&self, window: &Window) -> Option<Bounds<Pixels>> {
        if !self.focus.is_focused(window) {
            return None;
        }
        let range = self.selected()?;
        let piece = self.pieces().get(self.caret.piece)?;
        let laid = self.laid.borrow();
        let layout = laid.get(&piece.key)?;
        let (start, end) = (layout.position_for_index(range.start.min(layout.len()))?, layout.position_for_index(range.end.min(layout.len()))?);
        let (left, right) = if end.y > start.y { (layout.bounds().left(), layout.bounds().right()) } else { (start.x, end.x) };
        Some(Bounds::from_corners(gpui::point(left, start.y), gpui::point(right, end.y + layout.line_height())))
    }

    /// Where `/` or `@` typed at `spot` is drawn, in the window.
    fn bounds_at(&self, spot: Spot) -> Bounds<Pixels> {
        let Some(piece) = self.pieces().get(spot.piece) else { return Bounds::default() };
        let laid = self.laid.borrow();
        let Some(layout) = laid.get(&piece.key) else { return Bounds::default() };
        let Some(at) = layout.position_for_index(spot.at.min(layout.len())) else { return Bounds::default() };
        Bounds::new(at, gpui::size(layout.line_height() * 0.5, layout.line_height()))
    }

    /// What an input method composed, written at the caret now it is done.
    fn commit_composing(&mut self, cx: &mut Context<Self>) {
        if let Some(words) = self.composing.take().filter(|words| !words.is_empty()) {
            self.type_words(&words, None, cx);
        }
        cx.notify();
    }
}

fn byte_of(text: &str, utf16: usize) -> usize {
    let mut count = 0;
    for (at, one) in text.char_indices() {
        if count >= utf16 {
            return at;
        }
        count += one.len_utf16();
    }
    text.len()
}

fn utf16_of(text: &str, byte: usize) -> usize {
    let mut byte = byte.min(text.len());
    while !text.is_char_boundary(byte) {
        byte -= 1;
    }
    text[..byte].encode_utf16().count()
}

/// Words typed and composed, emoji and dictation among them, come through here into the caret's piece. What an input
/// method composes is held at the caret, drawn underlined, and written to the Markdown only once it is done.
impl EntityInputHandler for LiveText {
    fn text_for_range(&mut self, range: Range<usize>, adjusted: &mut Option<Range<usize>>, _: &mut Window, _: &mut Context<Self>) -> Option<String> {
        let (text, _) = self.shown();
        let (start, end) = (byte_of(&text, range.start), byte_of(&text, range.end));
        *adjusted = Some(utf16_of(&text, start)..utf16_of(&text, end));
        Some(text[start..end].to_string())
    }

    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> {
        let (text, at) = self.shown();
        let range = match &self.composing {
            Some(composing) => at + composing.len()..at + composing.len(),
            None => self.selected().unwrap_or(self.caret.at..self.caret.at),
        };
        Some(UTF16Selection { range: utf16_of(&text, range.start)..utf16_of(&text, range.end), reversed: self.caret.at < self.anchor.at })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        let composing = self.composing.as_ref()?;
        let (text, at) = self.shown();
        Some(utf16_of(&text, at)..utf16_of(&text, at + composing.len()))
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.commit_composing(cx);
    }

    fn replace_text_in_range(&mut self, range: Option<Range<usize>>, words: &str, window: &mut Window, cx: &mut Context<Self>) {
        // Words that end a composition stand in for it; otherwise the range is in the piece's words.
        let over = match self.composing.take() {
            Some(_) => None,
            None => {
                let text = self.caret_text();
                range.map(|range| byte_of(text, range.start)..byte_of(text, range.end))
            }
        };
        if words.is_empty() {
            if let Some(over) = over.filter(|over| !over.is_empty()) {
                let piece = self.caret.piece;
                self.change(false, cx, move |backend| backend.edit(Op::Delete { piece, range: over }));
            }
            cx.notify();
            return;
        }
        if !self.type_words(words, over, cx) {
            return;
        }
        let mut chars = words.chars();
        if let (Some(one @ ('/' | '@')), None) = (chars.next(), chars.next()) {
            if let Some(mut trigger) = self.on_trigger.take() {
                let at = self.step_left(self.caret);
                let bounds = self.bounds_at(at);
                trigger(one, at, bounds, window, cx);
                self.on_trigger.get_or_insert(trigger);
            }
        }
    }

    fn replace_and_mark_text_in_range(&mut self, range: Option<Range<usize>>, words: &str, _: Option<Range<usize>>, _: &mut Window, cx: &mut Context<Self>) {
        // A composition begun over words takes them out first; one going on replaces what it composed so far.
        if self.composing.is_none() {
            let text = self.caret_text();
            let over = self.selected().or_else(|| range.map(|range| byte_of(text, range.start)..byte_of(text, range.end))).filter(|over| !over.is_empty());
            if let Some(over) = over {
                let piece = self.caret.piece;
                self.change(false, cx, move |backend| backend.edit(Op::Delete { piece, range: over }));
            }
        }
        self.composing = (!words.is_empty()).then(|| words.to_string());
        cx.notify();
    }

    fn bounds_for_range(&mut self, range: Range<usize>, _: Bounds<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<Bounds<Pixels>> {
        let piece = self.pieces().get(self.caret.piece)?;
        let laid = self.laid.borrow();
        let layout = laid.get(&piece.key)?;
        let (text, _) = self.shown();
        let at = layout.position_for_index(byte_of(&text, range.start).min(layout.len()))?;
        Some(Bounds::new(at, gpui::size(layout.line_height() * 0.5, layout.line_height())))
    }

    fn character_index_for_point(&mut self, point: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        let piece = self.pieces().get(self.caret.piece)?;
        let laid = self.laid.borrow();
        let layout = laid.get(&piece.key)?;
        let at = layout.index_for_position(point).unwrap_or_else(|nearest| nearest);
        Some(utf16_of(&self.shown().0, at))
    }
}

/// `child`, the words of `editor`, under the keys that edit them.
pub(in crate::job_view::blocks) fn wrap(editor: &Entity<LiveText>, name: impl Into<SharedString>, child: impl IntoElement, cx: &App) -> AnyElement {
    macro_rules! keyed {
        ($element:expr, $($action:ty => $method:ident),+ $(,)?) => {{
            let element = $element;
            $(
                let element = {
                    let editor = editor.clone();
                    element.on_action(move |action: &$action, window: &mut Window, cx: &mut App| editor.update(cx, |this, cx| this.$method(action, window, cx)))
                };
            )+
            element
        }};
    }
    let focus = editor.read(cx).focus.clone();
    let inner = div().id(SharedString::from(format!("live-text:{}", editor.entity_id()))).w_full().key_context(crate::keymap::TEXT_BOX).track_focus(&focus);
    let inner = keyed!(
        inner,
        Enter => on_enter,
        IndentInline => on_indent,
        OutdentInline => on_outdent,
        Backspace => on_backspace,
        Delete => on_delete,
        DeleteToPreviousWordStart => on_delete_word_back,
        DeleteToNextWordEnd => on_delete_word_ahead,
        DeleteToBeginningOfLine => on_delete_line_back,
        DeleteToEndOfLine => on_delete_line_ahead,
        MoveLeft => on_left,
        MoveRight => on_right,
        SelectLeft => on_select_left,
        SelectRight => on_select_right,
        MoveUp => on_up,
        MoveDown => on_down,
        SelectUp => on_select_up,
        SelectDown => on_select_down,
        MoveHome => on_home,
        MoveEnd => on_end,
        MoveToStartOfLine => on_line_start,
        MoveToEndOfLine => on_line_end,
        MoveToStart => on_start,
        MoveToEnd => on_end_of_all,
        MoveToPreviousWord => on_word_left,
        MoveToNextWord => on_word_right,
        SelectToPreviousWordStart => on_select_word_left,
        SelectToNextWordEnd => on_select_word_right,
        SelectToStartOfLine => on_select_line_start,
        SelectToEndOfLine => on_select_line_end,
        SelectToStart => on_select_start,
        SelectToEnd => on_select_end,
        SelectAll => on_select_all,
        Copy => on_copy,
        Cut => on_cut,
        Paste => on_paste,
        Undo => on_undo,
        Redo => on_redo,
        Escape => on_escape,
    );
    let outer = keyed!(div().w_full().key_context("block-text"), crate::keymap::Act => on_act);
    outer.child(labelled(inner.child(child), Role::TextInput, name)).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edited(cx: &mut gpui::TestAppContext, source: &str) -> Entity<LiveText> {
        cx.update(|cx| cx.new(|cx| LiveText::new(source, cx)))
    }

    /// Hook 6: ⌘Z after ↩ takes the split back, the two blocks one again, and ⇧⌘Z makes it again.
    #[gpui::test]
    fn undo_takes_back_a_split_as_one_step(cx: &mut gpui::TestAppContext) {
        let editor = edited(cx, "One two");
        cx.update(|cx| {
            editor.update(cx, |editor, cx| {
                editor.caret = Spot { piece: 0, at: 3 };
                editor.anchor = editor.caret;
                editor.change(false, cx, |backend| backend.edit(Op::Split { piece: 0, at: 3 }));
                // The space after the split goes, as no piece starts with one.
                assert_eq!(editor.source(), "One\n\ntwo");
                assert_eq!(editor.caret, Spot { piece: 1, at: 0 });
                editor.undo_step(cx);
                assert_eq!(editor.source(), "One two");
                assert_eq!(editor.caret, Spot { piece: 0, at: 3 });
                editor.redo_step(cx);
                assert_eq!(editor.source(), "One\n\ntwo");
                assert_eq!(editor.caret, Spot { piece: 1, at: 0 }, "the caret stands where the split done again ends");
            });
        });
    }

    /// Words typed one after another are one step of undo; a space starts the next.
    #[gpui::test]
    fn typing_is_undone_a_word_at_a_time(cx: &mut gpui::TestAppContext) {
        let editor = edited(cx, "Start");
        cx.update(|cx| {
            editor.update(cx, |editor, cx| {
                editor.caret = Spot { piece: 0, at: 5 };
                editor.anchor = editor.caret;
                for words in ["e", "d", " ", "n", "o", "w"] {
                    editor.type_words(words, None, cx);
                }
                assert_eq!(editor.source(), "Started now");
                editor.undo_step(cx);
                assert_eq!(editor.source(), "Started");
                editor.undo_step(cx);
                assert_eq!(editor.source(), "Start");
            });
        });
    }

    /// A space typed at the end of a cell, which the Markdown drops, is held and written with the word after it.
    #[gpui::test]
    fn a_space_typed_at_a_pieces_end_is_held_until_a_word_follows(cx: &mut gpui::TestAppContext) {
        let editor = edited(cx, "| A |\n| - |\n| x |");
        cx.update(|cx| {
            editor.update(cx, |editor, cx| {
                let cell = editor.pieces().iter().position(|piece| piece.kind == Kind::Cell && piece.line.text == "x").expect("the cell");
                editor.caret = Spot { piece: cell, at: 1 };
                editor.anchor = editor.caret;
                editor.type_words(" ", None, cx);
                editor.type_words(" ", None, cx);
                assert_eq!(editor.source(), "| A |\n| - |\n| x |", "nothing written yet");
                editor.type_words("y", None, cx);
                assert_eq!(editor.source(), "| A |\n| - |\n| x  y |");
                assert_eq!(editor.pieces()[cell].line.text, "x  y");
                assert!(editor.trailing.is_empty());
            });
        });
    }

    /// A space typed where a paragraph's words start stays while the caret is there, and is taken out when it leaves.
    #[gpui::test]
    fn a_space_typed_where_words_start_goes_when_the_caret_leaves(cx: &mut gpui::TestAppContext) {
        let editor = edited(cx, "One\n\nTwo");
        cx.update(|cx| {
            editor.update(cx, |editor, cx| {
                let (one, two) = (0, editor.pieces().iter().position(|piece| piece.line.text == "Two").expect("the second paragraph"));
                editor.caret = Spot { piece: one, at: 0 };
                editor.anchor = editor.caret;
                editor.type_words(" ", None, cx);
                assert_eq!(editor.pieces()[one].line.text, " One", "drawn while the caret is there");
                editor.moved(Spot { piece: two, at: 1 }, false, cx);
                assert_eq!(editor.source(), "One\n\nTwo", "gone once it leaves, so the Markdown needs no escape");
                assert_eq!(editor.caret, Spot { piece: two, at: 1 });
            });
        });
    }

    /// `# ` typed in a blank doc keeps its space as an escape; ↩ trims it as the caret leaves for the paragraph held open,
    /// and words typed there land past the heading. The walk `native-job-doc` panicked here: the trim left the held
    /// paragraph where the longer source had ended.
    #[gpui::test]
    fn words_typed_under_a_new_heading_follow_its_trimmed_space(cx: &mut gpui::TestAppContext) {
        let editor = edited(cx, "");
        cx.update(|cx| {
            editor.update(cx, |editor, cx| {
                for one in "# Launch notes".chars() {
                    editor.type_words(&one.to_string(), None, cx);
                }
                let caret = editor.caret;
                editor.change(false, cx, move |backend| backend.edit(Op::Split { piece: caret.piece, at: caret.at }));
                assert_eq!(editor.source(), "# Launch notes", "the kept space is trimmed as the caret leaves the heading");
                for one in "Ship it".chars() {
                    editor.type_words(&one.to_string(), None, cx);
                }
                assert_eq!(editor.source(), "# Launch notes\n\nShip it");
            });
        });
    }

    /// A space typed first in a new paragraph is kept as an escape; ↩ trims it as the caret leaves for the paragraph held
    /// open, and words typed there land past it. The walk `native-job-doc` panicked here: the trim left the held
    /// paragraph where the longer source had ended.
    #[gpui::test]
    fn words_typed_after_a_trimmed_space_land_in_the_paragraph_held_open(cx: &mut gpui::TestAppContext) {
        let editor = edited(cx, "Intro");
        cx.update(|cx| {
            editor.update(cx, |editor, cx| {
                editor.caret = Spot { piece: 0, at: 5 };
                editor.anchor = editor.caret;
                let caret = editor.caret;
                editor.change(false, cx, move |backend| backend.edit(Op::Split { piece: caret.piece, at: caret.at }));
                for one in " Launch notes".chars() {
                    editor.type_words(&one.to_string(), None, cx);
                }
                let caret = editor.caret;
                editor.change(false, cx, move |backend| backend.edit(Op::Split { piece: caret.piece, at: caret.at }));
                assert_eq!(editor.source(), "Intro\n\nLaunch notes", "the kept space is trimmed as the caret leaves its paragraph");
                for one in "Ship it".chars() {
                    editor.type_words(&one.to_string(), None, cx);
                }
                assert_eq!(editor.source(), "Intro\n\nLaunch notes\n\nShip it");
            });
        });
    }

    /// ⌘B with nothing selected: the next words typed are bold, and typing goes on in bold.
    #[gpui::test]
    fn bold_set_before_typing_marks_the_words_typed(cx: &mut gpui::TestAppContext) {
        let editor = edited(cx, "Plain ");
        cx.update(|cx| {
            editor.update(cx, |editor, cx| {
                editor.caret = Spot { piece: 0, at: 6 };
                editor.anchor = editor.caret;
                editor.toggle(Marks::BOLD, cx);
                editor.type_words("b", None, cx);
                editor.type_words("old", None, cx);
                assert_eq!(editor.source(), "Plain **bold**");
            });
        });
    }

    struct Host;

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }

    /// What an input method composes is drawn at the caret and written to the Markdown only when it is done.
    #[gpui::test]
    fn composed_words_are_written_only_when_done(cx: &mut gpui::TestAppContext) {
        let editor = edited(cx, "Ab");
        let (_, cx) = cx.add_window_view(|_, _| Host);
        cx.update(|window, cx| {
            editor.update(cx, |editor, cx| {
                editor.caret = Spot { piece: 0, at: 1 };
                editor.anchor = editor.caret;
                editor.replace_and_mark_text_in_range(None, "k", None, window, cx);
                editor.replace_and_mark_text_in_range(None, "か", None, window, cx);
                assert_eq!(editor.source(), "Ab", "nothing written while it composes");
                assert_eq!(editor.marked_text_range(window, cx), Some(1..2));
                assert_eq!(editor.shown().0, "Aかb");
                editor.replace_text_in_range(None, "漢", window, cx);
                assert_eq!(editor.source(), "A漢b");
                assert_eq!(editor.marked_text_range(window, cx), None);
                editor.replace_and_mark_text_in_range(None, "x", None, window, cx);
                editor.unmark_text(window, cx);
                assert_eq!(editor.source(), "A漢xb", "letting go of the composition writes it");
            });
        });
    }

    /// Hook 1: the caret steps over an atom in one press each way.
    #[gpui::test]
    fn the_caret_steps_over_an_atom(cx: &mut gpui::TestAppContext) {
        let editor = edited(cx, "See [the job](armada://job/abc) now");
        cx.update(|cx| {
            editor.update(cx, |editor, _| {
                let start = Spot { piece: 0, at: "See ".len() };
                let past = editor.step_right(start);
                assert_eq!(past.at, "See the job".len());
                assert_eq!(editor.step_left(past), start);
            });
        });
    }
}
