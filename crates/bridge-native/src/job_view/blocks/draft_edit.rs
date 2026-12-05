//! The review sheet's draft sent as text, edited where it is drawn: its one markdown block's words are a [`LiveText`], and
//! each paragraph, heading, list item, table cell and quote is drawn by a [`LivePiece`] in its own place and type. A press
//! puts the caret in the words and typing changes them; there is no field and no Edit.
//!
//! Each change goes up as [`BlockEvent::Edited`] with the whole text, which the Job view holds as his edits. An edit inside
//! one block reads that block alone again; any other reads the page again from the new Markdown. Code, a callout's title and a quote's cite are drawn as they were, to read.

use std::collections::HashSet;
use std::ops::Range;

use gpui::{prelude::*, AnyElement, App, Context, Entity, Hsla, Pixels, Point, Subscription, Window};
use ipc::blocks::{BlockBody, BlockDocument};

use super::live::markdown::GHOST;
use super::live::{Caret, LiveEvent, LivePiece, LiveText};
use super::{key_of, BlockEvent, BlockPage, Place};
use crate::look::Look;

/// The words he edits, and the markdown block they are.
pub(super) struct Live {
    pub editor: Entity<LiveText>,
    /// The caret, drawn over the page by a view of its own.
    caret: Entity<Caret>,
    /// The markdown block's key: each piece's key on the page is `<block>/<its own key>`.
    pub block: String,
    /// The page's key of every piece the editor draws, so drawing knows them without reading the editor.
    keys: HashSet<String>,
    _events: Vec<Subscription>,
}

impl BlockPage {
    /// The markdown block the review sheet's draft sent as text is, and its words. None for any other page.
    fn live_block(&self, document: &BlockDocument) -> Option<(String, String)> {
        if !matches!(self.place, Place::Noted | Place::Doc) || document.blocks.len() != 1 {
            return None;
        }
        let block = document.blocks.first()?;
        match &block.body {
            BlockBody::Markdown { text } => Some((key_of(block), text.clone())),
            _ => None,
        }
    }

    /// The document came: its words go to the editor, made the first time. Words the editor already holds keep its undo.
    pub(super) fn go_live(&mut self, document: &BlockDocument, cx: &mut Context<Self>) {
        let Some((block, text)) = self.live_block(document) else {
            self.live = None;
            return;
        };
        match &self.live {
            Some(live) if live.block == block => live.editor.update(cx, |editor, cx| editor.set_source(&text, cx)),
            _ => {
                let editor = cx.new(|cx| LiveText::new(&text, cx));
                let caret = cx.new(|cx| Caret::new(editor.clone(), cx));
                let events = vec![
                    cx.subscribe(&editor, |this: &mut BlockPage, _, event: &LiveEvent, cx| this.live_event(event, cx)),
                    // The selection and the words composed are the editor's: the page draws them, so it draws again when
                    // they move. The caret's blink is the caret's own and draws it alone.
                    cx.observe(&editor, |_, _, cx| cx.notify()),
                ];
                self.live = Some(Live { editor, caret, block, keys: HashSet::new(), _events: events });
            }
        }
        self.live_keys(cx);
    }

    fn live_keys(&mut self, cx: &App) {
        let Some(live) = self.live.as_mut() else { return };
        let block = live.block.clone();
        live.keys = live.editor.read(cx).pieces().iter().filter(|piece| piece.key != GHOST).map(|piece| format!("{block}/{}", piece.key)).collect();
    }

    /// His words changed: the page is read again from the new Markdown and the Job view told. Esc: the words let go.
    fn live_event(&mut self, event: &LiveEvent, cx: &mut Context<Self>) {
        match event {
            // Told after newer words were typed: the newer telling follows.
            LiveEvent::Changed { source, .. } if !self.live_holds(source, cx) => {}
            LiveEvent::Changed { source, touched, .. } => {
                if self.selected_in.as_deref().is_some_and(|key| self.live_key(key).is_some()) {
                    self.selected = None;
                    self.gutter.picked = None;
                }
                let Some(mut document) = self.document().map(|held| BlockDocument::clone(held)) else { return };
                let Some(first) = document.blocks.first_mut() else { return };
                if matches!(&first.body, BlockBody::Markdown { text } if text == source) {
                    // A paragraph held open, or the caret moved off one: the same words, drawn again.
                    self.live_keys(cx);
                    cx.notify();
                    return;
                }
                let one = match (&first.body, touched) {
                    (BlockBody::Markdown { text }, Some((at, range))) => self.one_block(text, source, *at, range.clone()).map(|body| (*at, body)),
                    _ => None,
                };
                first.body = BlockBody::Markdown { text: source.clone() };
                match one {
                    Some((at, body)) => self.one_block_arrived(document, at, body, cx),
                    None => self.arrived(Ok(document), cx),
                }
                cx.emit(BlockEvent::Edited { text: source.clone() });
            }
            LiveEvent::Escaped => cx.emit(BlockEvent::EditLeft),
        }
    }

    /// Block `at` of the draft's Markdown read alone, where the edit from `was` to `now` stayed inside its `range` and
    /// it reads as the same kind of block. None where the rest of the words moved too, and the page is read whole.
    fn one_block(&self, was: &str, now: &str, at: usize, range: Range<usize>) -> Option<BlockBody> {
        let words = now.get(range.clone())?;
        let past = was.len().checked_sub(now.len() - range.end).filter(|past| *past >= range.start)?;
        if was.get(..range.start)? != &now[..range.start] || was.get(past..)? != &now[range.end..] {
            return None;
        }
        let mut read = ipc::blocks::markdown::blocks_of(words);
        let held = self.marked.get(&self.live.as_ref()?.block)?.get(at)?;
        (read.len() == 1 && std::mem::discriminant(&read[0].body) == std::mem::discriminant(&held.body)).then(|| read.remove(0).body)
    }

    /// One block of the draft's words changed: it alone is put in the page, and the page drawn again.
    fn one_block_arrived(&mut self, document: BlockDocument, at: usize, body: BlockBody, cx: &mut Context<Self>) {
        let block = self.live.as_ref().map(|live| live.block.clone()).unwrap_or_default();
        if let Some(held) = self.marked.get_mut(&block).and_then(|read| read.get_mut(at)) {
            held.body = body;
        }
        self.read = super::Read::Ready(std::rc::Rc::new(document));
        self.plain = self.notable().into_iter().collect();
        self.paint(cx);
        cx.notify();
    }

    /// The caret over the draft's words, where the page has words he edits.
    pub(super) fn live_caret(&self) -> Option<AnyElement> {
        self.live.as_ref().map(|live| live.caret.clone().into_any_element())
    }

    /// The editor's own key of the piece the page keys `key`, where the editor draws it.
    pub(super) fn live_key<'a>(&self, key: &'a str) -> Option<&'a str> {
        let live = self.live.as_ref()?;
        live.keys.contains(key).then(|| &key[live.block.len() + 1..])
    }

    /// The drawn words of the piece the page keys `key`, where the editor draws it.
    pub(super) fn live_words(&self, key: &str, cx: &App) -> Option<String> {
        let piece = self.live_key(key)?;
        self.live.as_ref()?.editor.read(cx).text_of(piece).map(str::to_string)
    }

    /// The editor holds `text` now, or the page has none. Words typed faster than a frame are told one at a time after
    /// it: an older one would put the editor back.
    fn live_holds(&self, text: &str, cx: &App) -> bool {
        self.live.as_ref().is_none_or(|live| live.editor.read(cx).source() == text)
    }

    /// The caret is in the draft's words: every key but ⌘↩ is theirs.
    pub(in crate::job_view) fn live_focused(&self, window: &Window, cx: &App) -> bool {
        self.live.as_ref().is_some_and(|live| live.editor.read(cx).focused(window))
    }

    /// A press or a drag in the draft's words ended: words selected bring Comment and Request change over them, and none
    /// let the bar go.
    pub(super) fn live_released(&mut self, cx: &mut Context<Self>) {
        let Some(live) = self.live.as_ref() else { return };
        let editor = live.editor.read(cx);
        let found = editor.selection().filter(|(_, words)| !words.trim().is_empty()).zip(editor.selection_bounds());
        let Some(((piece, words), at)) = found else {
            if self.selected.take().is_some() {
                self.gutter.picked = None;
                cx.notify();
            }
            return;
        };
        let sheet = self.gutter.sheet.get().origin;
        self.gutter.picked = Some(gpui::Bounds { origin: at.origin - sheet, size: at.size });
        self.selected = Some((live.block.clone(), words));
        self.selected_in = Some(format!("{}/{piece}", live.block));
        cx.notify();
    }

    /// The piece the page keys `key`, drawn by the editor, with `highlights` on its words: None where the editor does not
    /// draw it.
    pub(super) fn live_piece(&self, key: &str, look: &Look, highlights: Vec<(Range<usize>, Hsla)>, reach: Point<Pixels>) -> Option<AnyElement> {
        let piece = self.live_key(key)?;
        let live = self.live.as_ref()?;
        Some(LivePiece::new(live.editor.clone(), piece, look, highlights, self.gutter.words.get(key).cloned()).reach(reach).into_any_element())
    }

    /// The paragraph held open after ↩ on an empty one, which the Markdown does not hold until he types in it, and the
    /// number of the draft's blocks before it.
    pub(super) fn live_ghost(&self, look: &Look, cx: &App) -> Option<(usize, AnyElement)> {
        let live = self.live.as_ref()?;
        let after = live.editor.read(cx).held_open_after()?;
        Some((after, LivePiece::new(live.editor.clone(), GHOST, look, Vec::new(), None).into_any_element()))
    }

    /// The draft's words under the keys that edit them, where `block` is the markdown block they are.
    pub(super) fn live_wrap(&self, block: &str, child: AnyElement, cx: &App) -> AnyElement {
        match self.live.as_ref().filter(|live| live.block == block) {
            Some(live) => super::live::wrap(&live.editor, if self.place == Place::Doc { "Doc words" } else { "Draft words" }, child, cx),
            None => child,
        }
    }

    /// Where a note quoting `quote` stands now his words changed: the words it was on, where they still hold it, else the
    /// first in reading order that do. None where none do.
    pub(super) fn anchor_of(&self, on: Option<&str>, quote: &str, cx: &App) -> Option<String> {
        let holds = |key: &str| self.words_of(key, cx).is_some_and(|words| crate::job_view::reader::locate(&words, quote).is_some());
        on.filter(|key| holds(key)).map(str::to_string).or_else(|| self.reading.iter().find(|key| holds(key)).cloned())
    }
}
