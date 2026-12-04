//! Find in the document: ⌘F opens a box in the reader's controls, the words typed are marked wherever he reads them, in
//! the title, headings, prose, tables, code, cards and takes alike, the page goes to the first, and Return and ⇧Return
//! step through them in reading order, the current one marked more strongly. What he typed is kept under the page, so the
//! box opens on it again.

use std::ops::Range;

use gpui::{Context, HighlightStyle, SharedString, StyledText};

use super::cards::snapshot_facts;
use super::{key_of, BlockPage};
use crate::look::{token, Look};
use ipc::blocks::BlockBody;

/// The key of the document's title among what find reads.
pub(super) const TITLE: &str = "~title";

/// The key of a piece of words drawn as plain text, by its block's key and what it is in the block.
pub(super) fn piece(block: &str, what: &str) -> String {
    format!("{block}#{what}")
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
        for block in document.every_block() {
            let key = key_of(block);
            let plain = |what: &str, words: &str| (piece(&key, what), Words::Plain(words.to_string()));
            match &block.body {
                BlockBody::Heading { text, .. } => out.push(plain("h", text)),
                BlockBody::Prose { .. } => out.push((key.clone(), Words::View)),
                BlockBody::Callout { title, .. } => {
                    out.extend(title.as_deref().map(|title| plain("t", title)));
                    out.push((key.clone(), Words::View));
                }
                BlockBody::Quote { cite, .. } => {
                    out.push((key.clone(), Words::View));
                    out.extend(cite.as_deref().map(|cite| plain("cite", cite)));
                }
                BlockBody::Code { text, .. } => out.push(plain("code", text)),
                BlockBody::Table { columns, rows } => {
                    out.extend(columns.iter().enumerate().map(|(at, column)| plain(&format!("l{at}"), column.label())));
                    for (row, cells) in rows.iter().enumerate() {
                        out.extend(cells.iter().enumerate().map(|(at, cell)| plain(&format!("c{row}.{at}"), cell.text())));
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
                BlockBody::Chart { .. } | BlockBody::Grid { .. } | BlockBody::Stack { .. } => {}
            }
        }
        out
    }

    /// Every match of the words, in reading order, and the page at the first.
    pub(super) fn find(&mut self, cx: &mut Context<Self>) {
        self.matches.clear();
        self.at_match = 0;
        let wanted = self.query.to_lowercase();
        if !wanted.is_empty() {
            for (key, words) in self.pieces() {
                let text = match words {
                    Words::Plain(text) => text,
                    Words::View => match self.texts.get(&key) {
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

    /// Plain words, with the find's matches in them marked as a text view marks them.
    pub(super) fn marked(&self, key: &str, words: &str, look: &Look) -> StyledText {
        let ink = look.color(token::STATUS_AWAITING_REVIEW);
        let marks: Vec<(Range<usize>, HighlightStyle)> = self
            .matches
            .iter()
            .enumerate()
            .filter(|(_, (on, range))| on == key && range.end <= words.len())
            .map(|(at, (_, range))| (range.clone(), HighlightStyle { background_color: Some(ink.opacity(if at == self.at_match { 0.75 } else { 0.3 })), ..Default::default() }))
            .collect();
        StyledText::new(SharedString::from(words.to_string())).with_highlights(marks)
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
