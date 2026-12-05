//! The editor's colours: syntect's grammars, read as the diff reads them (`crate::syntax`), each kind in its Armada
//! token. The whole file is read once off the main thread ([`read`]); an edit reads again from its first line until
//! the grammar's state where a line starts is what it was before, so typing reads a line or two.

use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

use gpui::{Context, HighlightStyle, Hsla, SharedString, Window};
use gpui_component::input::{EditorState, FoldRange, HighlightStyleResolver, InputEdit, InputHighlighter, InputHighlighterFactory, Rope, RopeExt};
use syntect::parsing::{ParseState, ScopeStack, SyntaxReference};

use crate::look::Look;
use crate::syntax::{grammar_of_file, pieces_of, Hue};

type Start = (ParseState, ScopeStack);
type Pieces = Vec<(Range<usize>, Hue)>;

/// A file read through its grammar: the state each line starts in, and each line's coloured pieces.
pub struct Reading {
    grammar: &'static SyntaxReference,
    starts: Vec<Start>,
    pieces: Vec<Pieces>,
    /// The text's length, so the editor's first update over the same text reads nothing again.
    bytes: usize,
}

/// The whole of `text` read through the grammar of `path`; none where the language is unknown. Off the main thread only.
pub fn read(path: &str, text: &str) -> Option<Reading> {
    let grammar = grammar_of_file(path)?;
    let mut state = (ParseState::new(grammar), ScopeStack::new());
    let lines: Vec<&str> = text.split('\n').collect();
    let mut starts = Vec::with_capacity(lines.len());
    let mut pieces = Vec::with_capacity(lines.len());
    for line in lines {
        starts.push(state.clone());
        pieces.push(pieces_of(&mut state.0, &mut state.1, line));
    }
    Some(Reading { grammar, starts, pieces, bytes: text.len() })
}

/// The editor's highlighter for one file, handed the reading done off the main thread.
pub fn factory(reading: Reading, look: &Look) -> InputHighlighterFactory {
    let kinds = [Hue::Keyword, Hue::String, Hue::Number, Hue::Comment, Hue::Function, Hue::Type, Hue::Punctuation];
    let inks: Rc<Vec<(Hue, Hsla)>> = Rc::new(kinds.into_iter().map(|hue| (hue, look.color(hue.token()))).collect());
    let grammar = reading.grammar;
    let held = Rc::new(RefCell::new(Some(reading)));
    Rc::new(move |_language: &str| {
        // The first editor takes the reading; one made again later, as on a change of language, starts from nothing.
        let reading = held.borrow_mut().take().unwrap_or(Reading { grammar, starts: Vec::new(), pieces: Vec::new(), bytes: usize::MAX });
        let starts_at = Vec::new();
        Some(Box::new(Colours { reading, inks: inks.clone(), starts_at, primed: true }) as Box<dyn InputHighlighter>)
    })
}

struct Colours {
    reading: Reading,
    inks: Rc<Vec<(Hue, Hsla)>>,
    /// Where each line starts in the text, in bytes.
    starts_at: Vec<usize>,
    /// Until the first update: the reading is the text's own.
    primed: bool,
}

impl Colours {
    fn ink(&self, hue: Hue) -> Option<Hsla> {
        self.inks.iter().find(|(kind, _)| *kind == hue).map(|(_, ink)| *ink)
    }

    /// Read lines again from `row`, until a line past `settled` starts in the state it started in before.
    fn read_from(&mut self, row: usize, settled: usize, text: &Rope) {
        let lines = text.lines_len();
        let mut at = row.min(lines.saturating_sub(1));
        let mut state = self.reading.starts.get(at).cloned().unwrap_or_else(|| (ParseState::new(self.reading.grammar), ScopeStack::new()));
        while at < lines {
            self.reading.starts[at] = state.clone();
            let line = text.slice_line(at).to_string();
            self.reading.pieces[at] = pieces_of(&mut state.0, &mut state.1, &line);
            at += 1;
            if at >= lines || (at > settled && self.reading.starts[at] == state) {
                break;
            }
        }
    }
}

impl InputHighlighter for Colours {
    fn language(&self) -> SharedString {
        SharedString::from(self.reading.grammar.name.clone())
    }

    fn update(&mut self, edit: Option<InputEdit>, text: &Rope, _folding: bool, _window: &mut Window, _cx: &mut Context<EditorState>) {
        let lines = text.lines_len();
        let fresh = std::mem::take(&mut self.primed) && self.reading.bytes == text.len_bytes() && self.reading.pieces.len() == lines;
        if !fresh {
            match edit {
                Some(edit) if !self.reading.pieces.is_empty() => {
                    let row = edit.start_position.row;
                    let gone = edit.old_end_position.row.saturating_sub(row) + 1;
                    let came = edit.new_end_position.row.saturating_sub(row) + 1;
                    let end = (row + gone).min(self.reading.pieces.len());
                    let start = self.reading.starts.get(row).cloned().unwrap_or_else(|| (ParseState::new(self.reading.grammar), ScopeStack::new()));
                    self.reading.starts.splice(row.min(end)..end, std::iter::repeat_n(start, came));
                    self.reading.pieces.splice(row.min(end)..end, std::iter::repeat_n(Vec::new(), came));
                    // A count that still disagrees means the edit was not the one held: read the whole again.
                    if self.reading.pieces.len() != lines {
                        self.reading.starts = vec![(ParseState::new(self.reading.grammar), ScopeStack::new()); lines];
                        self.reading.pieces = vec![Vec::new(); lines];
                        self.read_from(0, lines, text);
                    } else {
                        self.read_from(row, row + came - 1, text);
                    }
                }
                _ => {
                    self.reading.starts = vec![(ParseState::new(self.reading.grammar), ScopeStack::new()); lines];
                    self.reading.pieces = vec![Vec::new(); lines];
                    self.read_from(0, lines, text);
                }
            }
            self.reading.bytes = text.len_bytes();
        }
        self.starts_at = (0..lines).map(|row| text.line_start_offset(row)).collect();
    }

    fn styles(&self, range: &Range<usize>, _resolver: &dyn HighlightStyleResolver) -> Vec<(Range<usize>, HighlightStyle)> {
        let mut runs: Vec<(Range<usize>, HighlightStyle)> = Vec::new();
        let mut at = range.start;
        let first = self.starts_at.partition_point(|start| *start <= range.start).saturating_sub(1);
        for row in first..self.starts_at.len() {
            let line_start = self.starts_at[row];
            if line_start >= range.end {
                break;
            }
            for (piece, hue) in self.reading.pieces.get(row).map(Vec::as_slice).unwrap_or_default() {
                let from = (line_start + piece.start).max(range.start);
                let to = (line_start + piece.end).min(range.end);
                if from >= to || from < at {
                    continue;
                }
                if from > at {
                    runs.push((at..from, HighlightStyle::default()));
                }
                runs.push((from..to, HighlightStyle { color: self.ink(*hue), ..Default::default() }));
                at = to;
            }
        }
        if at < range.end {
            runs.push((at..range.end, HighlightStyle::default()));
        }
        runs
    }

    fn fold_ranges(&self, _text: &Rope) -> Vec<FoldRange> {
        Vec::new()
    }
}
