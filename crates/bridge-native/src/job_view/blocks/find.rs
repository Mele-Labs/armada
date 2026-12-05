//! Find in the document: ⌘F opens a box in the reader's controls, the words typed are marked wherever he reads them, in
//! the title, headings, prose, tables, code, cards and takes alike, the page goes to the first, and Return and ⇧Return
//! step through them in reading order, the current one marked more strongly. What he typed is kept under the page, so the
//! box opens on it again.

use std::ops::Range;

use gpui::{prelude::*, AnyElement, Context, HighlightStyle, Hsla, SharedString, StyledText};

use super::cards::snapshot_facts;
use super::live::inline::{self, Inline, Lead};
use super::selectable::Selectable;
use super::{key_of, BlockPage};
use crate::look::{token, Look};
use ipc::blocks::{BlockBody, CellKind, Column};

/// The key of the document's title among what find reads.
pub(super) const TITLE: &str = "~title";

/// The key of a piece of words drawn as plain text, by its block's key and what it is in the block.
pub(super) fn piece(block: &str, what: &str) -> String {
    format!("{block}#{what}")
}

/// The key of a table cell's words: under its row's id where the row has one, so a note on the row is on it, else under
/// its table's.
pub(super) fn cell_piece(table: &str, row_ids: &[String], row: usize, at: usize) -> String {
    match row_ids.get(row) {
        Some(named) => piece(named, &format!("c{at}")),
        None => piece(table, &format!("c{row}.{at}")),
    }
}

/// Where a piece's words stand: in a text view (marked by its view) or drawn plain (marked by [`BlockPage::marked`]).
enum Words {
    View,
    Plain(String),
}

/// Where the find box's words are kept.
pub(super) fn find_key(job: &str, page: &str) -> String {
    format!("blocks-find:{job}:{page}")
}

impl BlockPage {
    /// The box opens, on the words kept for the page.
    pub(in crate::job_view) fn open_find(&mut self, window: &mut gpui::Window, cx: &mut Context<Self>) {
        if !self.finding {
            self.finding = true;
            let kept = crate::drafts::kept(&find_key(&self.job, &self.page), cx).unwrap_or_default();
            if !kept.is_empty() && self.search.read(cx).value().is_empty() {
                self.search.update(cx, |search, cx| search.set_value(kept.clone(), window, cx));
                self.query = kept;
                self.find(cx);
            }
        }
        self.search.update(cx, |search, cx| search.focus(window, cx));
        cx.notify();
    }

    /// The box shuts and its marks go. The words stay kept.
    pub(in crate::job_view) fn close_find(&mut self, cx: &mut Context<Self>) {
        self.finding = false;
        self.matches.clear();
        self.paint(cx);
        cx.notify();
    }

    /// Every piece of words the page draws, in reading order, each by its key.
    fn pieces(&self) -> Vec<(String, Words)> {
        let Some(document) = self.document().cloned() else { return Vec::new() };
        let mut out = vec![(TITLE.to_string(), Words::Plain(document.title.clone()))];
        for block in self.every() {
            let key = key_of(block);
            let plain = |what: &str, words: &str| (piece(&key, what), Words::Plain(words.to_string()));
            match &block.body {
                BlockBody::Heading { text, .. } => out.push(plain("h", text)),
                BlockBody::Prose { .. } => out.push((key.clone(), Words::View)),
                BlockBody::List { items, .. } => out.extend((0..items.len()).map(|at| (format!("{key}/{at}"), Words::View))),
                BlockBody::Callout { title, .. } => {
                    out.extend(title.as_deref().map(|title| plain("t", title)));
                    out.push((key.clone(), Words::View));
                }
                BlockBody::Quote { cite, .. } => {
                    out.push((key.clone(), Words::View));
                    out.extend(cite.as_deref().map(|cite| plain("cite", cite)));
                }
                BlockBody::Code { text, .. } => out.push(plain("code", text)),
                BlockBody::Table { columns, rows, row_ids } => {
                    out.extend(columns.iter().enumerate().map(|(at, column)| plain(&format!("l{at}"), column.label())));
                    for (row, cells) in rows.iter().enumerate() {
                        out.extend(cells.iter().enumerate().map(|(at, cell)| (cell_piece(&key, row_ids, row, at), Words::Plain(super::table::shown(columns.get(at).map_or(CellKind::Text, Column::kind), cell)))));
                    }
                }
                BlockBody::Takes { takes, .. } => {
                    for take in takes {
                        let take_key = format!("{key}/{}", take.id);
                        out.push((piece(&take_key, "t"), Words::Plain(take.title.clone())));
                        out.push((take_key, Words::View));
                    }
                }
                BlockBody::Job { refers, snapshot } => {
                    let facts = self.world.jobs.get(&refers.job).cloned().or_else(|| snapshot.as_ref().map(|one| snapshot_facts(one, false)));
                    if let Some(facts) = facts {
                        out.push(plain("ct", &facts.title));
                        out.extend(facts.line.as_deref().map(|line| plain("cl", line)));
                    }
                }
                BlockBody::Plugin { snapshot: Some(snapshot), .. } => {
                    let facts = snapshot_facts(snapshot, false);
                    out.push(plain("ct", &facts.title));
                    out.extend(facts.line.as_deref().map(|line| plain("cl", line)));
                }
                BlockBody::Plugin { snapshot: None, .. } => {}
                BlockBody::Pr { refers, snapshot } => {
                    let facts = self.world.pulls.get(&refers.pr).cloned().or_else(|| snapshot.as_ref().map(|one| snapshot_facts(one, true)));
                    if let Some(facts) = facts {
                        out.push(plain("ct", &facts.title));
                        out.extend(facts.line.as_deref().map(|line| plain("cl", line)));
                    }
                }
                // A markdown block's words are those of the blocks it reads as, which follow it.
                BlockBody::Chart { .. } | BlockBody::Grid { .. } | BlockBody::Stack { .. } | BlockBody::Markdown { .. } => {}
            }
        }
        out
    }

    /// The key of every piece of words the page draws, in reading order.
    pub(super) fn pieces_order(&self) -> Vec<String> {
        self.pieces().into_iter().map(|(key, _)| key).collect()
    }

    /// Every match of the words, in reading order, and the page at the first.
    pub(super) fn find(&mut self, cx: &mut Context<Self>) {
        self.matches.clear();
        self.at_match = 0;
        let wanted = self.query.to_lowercase();
        if !wanted.is_empty() {
            for (key, words) in self.pieces() {
                let text = match (self.live_words(&key, cx), words) {
                    (Some(live), _) => live,
                    (None, Words::Plain(text)) => text,
                    (None, Words::View) => match self.texts.get(&key) {
                        Some(state) => state.read(cx).rendered_text().as_str().to_string(),
                        None => continue,
                    },
                };
                let lower = text.to_lowercase();
                // Lower casing can move a byte offset; words are found only where it does not.
                if lower.len() != text.len() {
                    continue;
                }
                self.matches.extend(lower.match_indices(&wanted).map(|(at, _)| (key.clone(), at..at + wanted.len())));
            }
        }
        self.paint(cx);
        self.go_to_match(cx);
    }

    /// Plain words, with the find's matches in them marked as a text view marks them. Words that take notes are drawn so
    /// he can select them, with the notes on them marked in their hue.
    pub(super) fn marked(&self, key: &str, words: &str, look: &Look) -> AnyElement {
        self.marked_within(key, words, look, gpui::Point::default())
    }

    /// Marked words a press or a drag still lands on `reach` round them: a table cell's, its padding.
    pub(super) fn marked_within(&self, key: &str, words: &str, look: &Look, reach: gpui::Point<gpui::Pixels>) -> AnyElement {
        self.drawn(key, words, None, look, reach)
    }

    /// A cell's inline Markdown, drawn as prose draws its own: the marks in the type and not as marks, and every note,
    /// match and selection on the words he reads.
    /// A link in them goes where a prose link goes, through `me`.
    pub(super) fn marked_inline(&self, key: &str, source: &str, look: &Look, reach: gpui::Point<gpui::Pixels>, me: gpui::WeakEntity<Self>) -> AnyElement {
        let line = inline::read(source, 0..source.len(), &Lead::Spaces);
        let words = line.text.clone();
        self.drawn(key, &words, Some((line, me)), look, reach)
    }

    fn drawn(&self, key: &str, words: &str, inline: Option<(Inline, gpui::WeakEntity<Self>)>, look: &Look, reach: gpui::Point<gpui::Pixels>) -> AnyElement {
        // The draft he edits draws its own words, the notes and matches on them.
        if let Some(live) = self.live_piece(key, look, self.marks_of(key, usize::MAX, look), reach) {
            return live;
        }
        let marks = self.marks_of(key, words.len(), look);
        let text = SharedString::from(words.to_string());
        let styled = StyledText::new(text.clone()).with_highlights(flat(marks.clone()));
        let id = SharedString::from(format!("blocks-words:{key}"));
        let placed = self.gutter.words.get(key).filter(|_| self.plain.contains_key(key)).map(|laid| (laid.clone(), self.first_order + self.plain.get(key).map_or(0, |(at, _)| *at)));
        match (placed, inline) {
            (Some((laid, order)), None) => Selectable::new(id, styled, text, laid, order).reach(reach).into_any_element(),
            (Some((laid, order)), Some((line, me))) => Selectable::new(id, styled, text, laid, order).reach(reach).inline(line, look.clone(), marks).on_link(followed(me)).into_any_element(),
            // Marks are drawn from the words' layout, which only this element does; where the page has not placed the
            // words they are drawn but not selected.
            (None, Some((line, me))) => Selectable::new(id, styled, text, Default::default(), 0).reach(reach).unselectable().inline(line, look.clone(), marks).on_link(followed(me)).into_any_element(),
            (None, None) => styled.into_any_element(),
        }
    }

    /// The notes and the find's matches on the words kept under `key`, `len` long, each in its hue.
    pub(super) fn marks_of(&self, key: &str, len: usize, look: &Look) -> Vec<(Range<usize>, Hsla)> {
        let found = look.color(token::STATUS_AWAITING_REVIEW);
        let mut marks: Vec<(Range<usize>, Hsla)> = Vec::new();
        for note in self.world.notes.iter().flatten() {
            if let Some((_, range)) = self.placed.get(&note.thread).filter(|(on, range)| on == key && range.end <= len) {
                let lit = self.lit.as_deref() == Some(note.thread.as_str());
                marks.push((range.clone(), super::note_ink(look, note.request).opacity(if lit { 0.4 } else { 0.2 })));
            }
        }
        for (at, (_, range)) in self.matches.iter().enumerate().filter(|(_, (on, range))| on == key && range.end <= len) {
            marks.push((range.clone(), found.opacity(if at == self.at_match { 0.75 } else { 0.3 })));
        }
        marks
    }

    /// Each plain piece of words a note can be on, by its key, with its place in reading order and its words: all but
    /// the document's title and a card's line, which say what the card's Job or pull request is doing now.
    pub(super) fn notable(&self) -> Vec<(String, (u64, String))> {
        self.pieces()
            .into_iter()
            .enumerate()
            .filter_map(|(at, (key, words))| match words {
                // The draft's words he edits are the editor's to select.
                Words::Plain(text) if key != TITLE && !key.ends_with("#cl") && self.live_key(&key).is_none() => Some((key, (at as u64, text))),
                _ => None,
            })
            .collect()
    }

    /// The next match, or with `by` -1 the one before, round the ends.
    pub(in crate::job_view) fn find_step(&mut self, by: i32, cx: &mut Context<Self>) {
        if self.matches.is_empty() {
            return;
        }
        let count = self.matches.len() as i32;
        self.at_match = (self.at_match as i32 + by).rem_euclid(count) as usize;
        self.paint(cx);
        self.go_to_match(cx);
    }

    fn go_to_match(&mut self, cx: &mut Context<Self>) {
        if let Some((key, _)) = self.matches.get(self.at_match).cloned() {
            if key == TITLE {
                self.scroll.set_offset(gpui::point(self.scroll.offset().x, gpui::px(0.)));
            } else {
                let block = key.split(['/', '#']).next().unwrap_or_default().to_string();
                self.go_to(&block, cx);
            }
        }
        cx.notify();
    }

    /// Whether the find box holds the caret.
    pub(in crate::job_view) fn find_focused(&self, window: &gpui::Window, cx: &gpui::App) -> bool {
        use gpui::Focusable as _;
        self.finding && self.search.read(cx).focus_handle(cx).contains_focused(window, cx)
    }

    /// Where the find stands, as `2 of 7`, or that nothing matched. None while the box is empty.
    pub(in crate::job_view) fn find_said(&self) -> Option<String> {
        if self.query.is_empty() {
            return None;
        }
        Some(if self.matches.is_empty() { "No matches".to_string() } else { format!("{} of {}", self.at_match + 1, self.matches.len()) })
    }
}

/// Marks laid on words as one run each, where they meet the later one over the earlier: a found word over a note.
/// A link pressed in plain words: followed as a prose link is.
fn followed(me: gpui::WeakEntity<BlockPage>) -> impl Fn(&str, &mut gpui::Window, &mut gpui::App) {
    move |address, _, cx| {
        let address = address.to_string();
        me.update(cx, |this, cx| this.follow(&address, cx)).ok();
    }
}

fn flat(marks: Vec<(Range<usize>, Hsla)>) -> Vec<(Range<usize>, HighlightStyle)> {
    let mut edges: Vec<usize> = marks.iter().flat_map(|(range, _)| [range.start, range.end]).collect();
    edges.sort_unstable();
    edges.dedup();
    let mut out: Vec<(Range<usize>, HighlightStyle)> = Vec::new();
    for pair in edges.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        let Some((_, ink)) = marks.iter().rev().find(|(range, _)| range.start <= from && to <= range.end) else { continue };
        let style = HighlightStyle { background_color: Some(*ink), ..Default::default() };
        match out.last_mut() {
            Some((last, kept)) if last.end == from && *kept == style => last.end = to,
            _ => out.push((from..to, style)),
        }
    }
    out
}
