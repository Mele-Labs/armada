//! The Markdown backend: a markdown block's text read into the pieces he edits, and each edit made on the text itself, so
//! every byte he did not change stays as written.
//!
//! Where each piece stands in the text is found by reading it again: a block starts on the first line from which the rest
//! reads as that block and those after it. An empty paragraph cannot be written in Markdown, so ↩ at a paragraph's end
//! holds one open, unwritten, until he types in it.

use std::ops::Range;

use ipc::blocks::markdown::blocks_of;
use ipc::blocks::BlockBody;

use super::inline::{self, escaped, kept_spaces, written, Lead, Marks};
use super::{Backend, BlockChange, Done, Kind, Op, Piece, Saved, Spot};

pub(in crate::job_view::blocks) fn bodies(text: &str) -> Vec<BlockBody> {
    blocks_of(text).into_iter().map(|block| block.body).collect()
}

/// Each line of `text`, without its line break.
fn lines_of(text: &str) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut start = 0;
    for (at, one) in text.char_indices() {
        if one == '\n' {
            out.push(start..at);
            start = at + 1;
        }
    }
    if start < text.len() {
        out.push(start..text.len());
    }
    out
}

fn blank(text: &str, line: &Range<usize>) -> bool {
    text[line.clone()].trim().is_empty()
}

/// Where a line's words end, a carriage return left out.
fn end_of(text: &str, line: &Range<usize>) -> usize {
    if text[line.clone()].ends_with('\r') {
        line.end - 1
    } else {
        line.end
    }
}

/// The lines of each block `text` reads as, the blank lines after it left out. None where they cannot all be found.
fn block_lines(text: &str, lines: &[Range<usize>], read: &[BlockBody], within: usize) -> Option<Vec<Range<usize>>> {
    let mut firsts = Vec::new();
    let mut from = 0;
    for at in 0..read.len() {
        let first = (from..lines.len()).find(|line| !blank(text, &lines[*line]) && bodies(&text[lines[*line].start..within]) == read[at..])?;
        firsts.push(first);
        from = first + 1;
    }
    Some(
        firsts
            .iter()
            .enumerate()
            .map(|(at, first)| {
                let mut past = firsts.get(at + 1).copied().unwrap_or(lines.len());
                while past > first + 1 && blank(text, &lines[past - 1]) {
                    past -= 1;
                }
                *first..past
            })
            .collect(),
    )
}

/// A line's words shrunk to where they start and end.
fn trimmed(text: &str, range: Range<usize>) -> Range<usize> {
    let words = &text[range.clone()];
    let start = range.start + (words.len() - words.trim_start().len());
    let end = range.start + words.trim_end().len();
    start..end.max(start)
}

/// Each cell of a table's line, as `ipc::blocks::markdown` reads them: the edge pipes dropped, an escaped pipe kept.
fn cells_in(text: &str, line: Range<usize>) -> Vec<Range<usize>> {
    let line = trimmed(text, line);
    let (mut start, mut end) = (line.start, line.end);
    if text[start..end].starts_with('|') {
        start += 1;
    }
    if text[start..end].ends_with('|') && !text[start..end - 1].ends_with('\\') {
        end -= 1;
    }
    let bytes = text.as_bytes();
    let mut cells = Vec::new();
    let (mut from, mut at) = (start, start);
    while at < end {
        match bytes[at] {
            b'\\' if at + 1 < end && bytes[at + 1] == b'|' => at += 2,
            b'|' => {
                cells.push(from..at);
                from = at + 1;
                at += 1;
            }
            _ => at += 1,
        }
    }
    cells.push(from..end);
    cells.into_iter().map(|cell| trimmed(text, cell)).collect()
}

/// How far into a list item's first line its words start: its indent, its marker and the spaces after it.
fn marker_width(line: &str) -> usize {
    let rest = line.trim_start_matches(' ');
    let mark = if rest.starts_with(['-', '*', '+']) { 1 } else { rest.chars().take_while(char::is_ascii_digit).count() + 1 };
    let after = rest.get(mark..).unwrap_or_default();
    (line.len() - rest.len() + mark + after.chars().take_while(|one| *one == ' ').count().min(4)).min(line.len())
}

/// The text read once: its lines, its blocks, and each block's lines.
struct Found {
    lines: Vec<Range<usize>>,
    read: Vec<BlockBody>,
    spans: Vec<Range<usize>>,
}

fn found(text: &str) -> Option<Found> {
    let lines = lines_of(text);
    let read = bodies(text);
    let spans = block_lines(text, &lines, &read, text.len())?;
    Some(Found { lines, read, spans })
}

impl Found {
    /// Block `number`'s whole lines, from its first line's start to its last's end.
    fn whole(&self, text: &str, number: usize) -> Option<Range<usize>> {
        let block = self.spans.get(number.checked_sub(1)?)?;
        Some(self.lines[block.start].start..end_of(text, &self.lines[block.end - 1]))
    }

    /// Where piece `rest` of block `number` stands in `text`, as [`source_of`] names it.
    fn range(&self, text: &str, number: usize, rest: &str) -> Option<Range<usize>> {
        let block = self.spans.get(number.checked_sub(1)?)?.clone();
        let body = self.read.get(number - 1)?;
        let whole = self.whole(text, number)?;
        let lines = &self.lines;
        match (rest, body) {
            ("", BlockBody::Prose { .. } | BlockBody::Callout { .. } | BlockBody::Quote { .. }) | ("#t", BlockBody::Callout { .. }) | ("#cite", BlockBody::Quote { .. }) => Some(whole),
            ("#h", BlockBody::Heading { .. }) => {
                let line = whole.clone();
                let words = &text[line.clone()];
                let rest = words.trim_start_matches(' ').trim_start_matches('#');
                let start = line.end - rest.len() + (rest.len() - rest.trim_start().len());
                Some(trimmed(text, start.min(line.end)..line.end))
            }
            (item, BlockBody::List { items, ordered }) if item.starts_with('/') => {
                let wanted: usize = item[1..].parse().ok()?;
                let inner = &lines[block.clone()];
                let mut firsts = Vec::new();
                let mut from = 0;
                for at in 0..=wanted.min(items.len().saturating_sub(1)) {
                    let list = [BlockBody::List { items: items[at..].to_vec(), ordered: *ordered }];
                    let first = (from..inner.len()).find(|line| !blank(text, &inner[*line]) && bodies(&text[inner[*line].start..whole.end]) == list)?;
                    firsts.push(first);
                    from = first + 1;
                }
                let first = *firsts.get(wanted)?;
                // To the next item's first line, or the list's end.
                let next = (first + 1..inner.len()).find(|line| {
                    !blank(text, &inner[*line]) && items.get(wanted + 1).is_some_and(|_| bodies(&text[inner[*line].start..whole.end]) == [BlockBody::List { items: items[wanted + 1..].to_vec(), ordered: *ordered }])
                });
                let mut past = next.unwrap_or(inner.len());
                while past > first + 1 && blank(text, &inner[past - 1]) {
                    past -= 1;
                }
                let start = inner[first].start + marker_width(&text[inner[first].clone()]);
                Some(start..end_of(text, &inner[past - 1]).max(start))
            }
            (cell, BlockBody::Table { columns, .. }) if cell.starts_with("#c") || cell.starts_with("#l") => {
                let (line, column) = match cell.strip_prefix("#l") {
                    Some(column) => (block.start, column.parse::<usize>().ok()?),
                    None => {
                        let (row, column) = cell[2..].split_once('.')?;
                        (block.start + 2 + row.parse::<usize>().ok()?, column.parse::<usize>().ok()?)
                    }
                };
                if line >= block.end {
                    return None;
                }
                let cells = cells_in(text, lines[line].clone());
                // A row wider than the head keeps the words of the rest in its last cell.
                match (cells.get(column), cells.len() > columns.len() && column + 1 == columns.len()) {
                    (Some(one), true) => Some(one.start..cells.last().map_or(one.end, |last| last.end)),
                    (Some(one), false) => Some(one.clone()),
                    (None, _) => None,
                }
            }
            _ => None,
        }
    }

    /// A quote's or a callout's words: past the first line's `>`, a callout's title and a quote's cite left out.
    fn quoted(&self, text: &str, number: usize, title: bool, cite: bool) -> Option<Range<usize>> {
        let whole = self.whole(text, number)?;
        let block = self.spans.get(number - 1)?;
        let bytes = text.as_bytes();
        let mut start = whole.start;
        while start < whole.end && bytes[start] == b' ' {
            start += 1;
        }
        if start < whole.end && bytes[start] == b'>' {
            start += 1;
        }
        if start < whole.end && bytes[start] == b' ' {
            start += 1;
        }
        if title && text[start..].starts_with("**") {
            let close = text[start + 2..whole.end].find("**").map(|at| start + 2 + at + 2)?;
            start = close;
            while start < whole.end && bytes[start] == b' ' {
                start += 1;
            }
        }
        let end = if cite && block.end >= block.start + 3 { end_of(text, &self.lines[block.end - 3]) } else { whole.end };
        Some(start.min(end)..end)
    }
}

/// Where the Markdown of a piece of a markdown block's words stands in its `text`. `piece` is the piece's key after the
/// block's own and its `/`: `3` for the third block's words, `3#h` its heading, `3/0` its first list item, `3#c1.2` a
/// cell of its table and `3#l0` a column's label. A callout's title and a quote's cite are their block's.
#[cfg_attr(not(test), allow(dead_code))]
pub(in crate::job_view::blocks) fn source_of(text: &str, piece: &str) -> Option<Range<usize>> {
    let digits = piece.chars().take_while(char::is_ascii_digit).count();
    let number: usize = piece[..digits].parse().ok()?;
    found(text)?.range(text, number, &piece[digits..])
}

/// `text` with `range` holding `with` in place of what it held, every other byte as it was.
pub(in crate::job_view::blocks) fn replaced(text: &str, range: Range<usize>, with: &str) -> String {
    let mut out = String::with_capacity(text.len() + with.len());
    out.push_str(&text[..range.start]);
    out.push_str(with);
    out.push_str(&text[range.end..]);
    out
}

/// What a piece is besides its words: its block, and what opens its later lines.
#[derive(Clone, Debug)]
struct Extra {
    block: usize,
    lead: String,
}

/// Every piece `text` reads as, each with its block's place and its lead, in reading order. Code is no piece.
fn pieces_in(text: &str) -> (Vec<Range<usize>>, Vec<(String, Kind, Range<usize>, Lead, Extra)>) {
    let Some(found) = found(text) else { return (Vec::new(), Vec::new()) };
    let blocks = (1..=found.read.len()).filter_map(|number| found.whole(text, number)).collect();
    let mut out = Vec::new();
    for (at, body) in found.read.iter().enumerate() {
        let number = at + 1;
        let extra = |lead: &str| Extra { block: at, lead: lead.to_string() };
        let mut put = |rest: String, kind: Kind, range: Option<Range<usize>>, lead: Lead, more: Extra| {
            if let Some(range) = range {
                out.push((format!("{number}{rest}"), kind, range, lead, more));
            }
        };
        match body {
            BlockBody::Prose { .. } => put(String::new(), Kind::Prose, found.range(text, number, ""), Lead::Spaces, extra("")),
            BlockBody::Heading { .. } => put("#h".into(), Kind::Heading, found.range(text, number, "#h"), Lead::Spaces, extra("")),
            BlockBody::List { items, .. } => {
                for item in 0..items.len() {
                    let range = found.range(text, number, &format!("/{item}"));
                    let width = range.as_ref().map_or(0, |range| range.start - line_start(text, range.start));
                    put(format!("/{item}"), Kind::Item, range, Lead::Spaces, extra(&" ".repeat(width)));
                }
            }
            BlockBody::Callout { .. } => put(String::new(), Kind::Quote, found.quoted(text, number, true, false), Lead::Quote, extra("> ")),
            BlockBody::Quote { cite, .. } => put(String::new(), Kind::Quote, found.quoted(text, number, false, cite.is_some()), Lead::Quote, extra("> ")),
            BlockBody::Table { columns, rows } => {
                for column in 0..columns.len() {
                    put(format!("#l{column}"), Kind::Cell, found.range(text, number, &format!("#l{column}")), Lead::Spaces, extra(""));
                }
                for (row, cells) in rows.iter().enumerate() {
                    for column in 0..cells.len().min(columns.len()) {
                        let rest = format!("#c{row}.{column}");
                        put(rest.clone(), Kind::Cell, found.range(text, number, &rest), Lead::Spaces, extra(""));
                    }
                }
            }
            _ => {}
        }
    }
    (blocks, out)
}

fn line_start(text: &str, at: usize) -> usize {
    text[..at].rfind('\n').map_or(0, |newline| newline + 1)
}

/// A markdown block's text as pieces to edit.
pub(in crate::job_view::blocks) struct Markdown {
    source: String,
    /// Each block's id, in order: `b1`, `b2` and on as read, and a new block's as the host names it.
    ids: Vec<String>,
    made: usize,
    namer: Option<Box<dyn FnMut() -> String>>,
    pieces: Vec<Piece>,
    extra: Vec<Extra>,
    /// Each block's whole lines.
    blocks: Vec<Range<usize>>,
    /// An empty paragraph held open at this place in the source, unwritten until he types in it.
    ghost: Option<usize>,
}

impl Markdown {
    pub(in crate::job_view::blocks) fn new(source: &str) -> Self {
        let mut made = Markdown { source: String::new(), ids: Vec::new(), made: 0, namer: None, pieces: Vec::new(), extra: Vec::new(), blocks: Vec::new(), ghost: None };
        made.reset(source);
        made
    }

    fn reread(&mut self) {
        let (blocks, read) = pieces_in(&self.source);
        self.blocks = blocks;
        // Ids follow the blocks; where they fell out of step, those past the last known are named afresh.
        while self.ids.len() < self.blocks.len() {
            let id = self.name();
            self.ids.push(id);
        }
        self.ids.truncate(self.blocks.len());
        let ghost_at = self.ghost.map(|at| self.blocks.iter().filter(|block| block.end <= at).count());
        self.pieces.clear();
        self.extra.clear();
        for (key, kind, range, lead, extra) in read {
            if ghost_at.is_some_and(|after| extra.block >= after) && !self.pieces.iter().any(|piece| piece.kind == Kind::Ghost) {
                self.push_ghost();
            }
            let rest = key.trim_start_matches(|one: char| one.is_ascii_digit()).to_string();
            let id = format!("{}{rest}", self.ids[extra.block]);
            self.pieces.push(Piece { key, id, kind, line: inline::read(&self.source, range, &lead) });
            self.extra.push(extra);
        }
        if self.ghost.is_some() && !self.pieces.iter().any(|piece| piece.kind == Kind::Ghost) {
            self.push_ghost();
        }
    }

    fn push_ghost(&mut self) {
        let at = self.ghost.unwrap_or_default();
        let block = self.blocks.iter().filter(|block| block.end <= at).count();
        self.pieces.push(Piece { key: GHOST.into(), id: GHOST.into(), kind: Kind::Ghost, line: inline::Inline { src: at..at, ..Default::default() } });
        self.extra.push(Extra { block, lead: String::new() });
    }

    fn name(&mut self) -> String {
        if let Some(namer) = self.namer.as_mut() {
            return namer();
        }
        self.made += 1;
        format!("b{}", self.made)
    }

    fn splice(&mut self, edits: Vec<(Range<usize>, String)>) {
        let mut edits = edits;
        edits.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
        for (range, with) in edits {
            // The paragraph held open moves with the words before it, as when a heading's kept space is trimmed.
            self.ghost = self.ghost.map(|at| match at {
                at if range.end <= at => at - range.len() + with.len(),
                at if range.start < at => range.start,
                at => at,
            });
            self.source = replaced(&self.source, range, &with);
        }
    }

    /// The source changed: read again, the ids put right round block `at`, and the caret where `caret` stands.
    fn done(&mut self, caret: usize, prefer: usize, at: usize, removed_self: bool) -> Done {
        let was = self.ids.len();
        let (blocks, _) = pieces_in(&self.source);
        let now = blocks.len();
        let mut changes = Vec::new();
        if now > was {
            for one in 0..now - was {
                let id = self.name();
                // `at` wraps round to before the first block, as a paragraph written above them all passes it.
                let place = at.wrapping_add(1 + one).min(self.ids.len());
                let after = place.checked_sub(1).and_then(|before| self.ids.get(before).cloned());
                self.ids.insert(place, id.clone());
                changes.push(BlockChange::Inserted { after, id });
            }
        } else if now < was {
            let from = if removed_self { at } else { at + 1 };
            for _ in 0..was - now {
                if from < self.ids.len() {
                    changes.push(BlockChange::Removed { id: self.ids.remove(from) });
                }
            }
        }
        self.reread();
        Done { caret: self.ghost_spot().unwrap_or_else(|| self.spot_of(caret, prefer)), blocks: changes, touched: None }
    }

    /// The source changed inside block `block` alone, `delta` bytes longer: where it still reads as the same pieces, only
    /// they are read again and the places after them moved. Else the whole text is, as [`Self::done`] reads it.
    fn done_in(&mut self, block: usize, delta: isize, caret: usize, prefer: usize) -> Done {
        if !self.reread_block(block, delta) {
            return self.done(caret, prefer, block, false);
        }
        Done { caret: self.spot_of(caret, prefer), blocks: Vec::new(), touched: Some((block, self.blocks[block].clone())) }
    }

    /// Block `block` read again by itself, false where that would not read as the whole text does: blank lines set it
    /// apart, and it is one block of the same pieces, each of the same kind. Nothing is changed where it is false.
    fn reread_block(&mut self, block: usize, delta: isize) -> bool {
        let Some(was) = self.blocks.get(block).cloned() else { return false };
        let Some(end) = was.end.checked_add_signed(delta).filter(|end| *end >= was.start && *end <= self.source.len()) else { return false };
        let (before, after) = (&self.source[..was.start], &self.source[end..]);
        if self.ghost.is_some() || !(before.is_empty() || before.ends_with("\n\n")) || !(after.is_empty() || after.starts_with("\n\n")) {
            return false;
        }
        let (blocks, read) = pieces_in(&self.source[was.start..end]);
        let mine: Vec<usize> = (0..self.pieces.len()).filter(|piece| self.extra[*piece].block == block).collect();
        let number = (block + 1).to_string();
        let same = blocks.len() == 1
            && read.len() == mine.len()
            && read.iter().zip(&mine).all(|((key, kind, ..), piece)| {
                let theirs = &self.pieces[*piece];
                theirs.kind == *kind && key.strip_prefix('1').is_some_and(|rest| theirs.key.strip_prefix(number.as_str()) == Some(rest))
            });
        if !same {
            return false;
        }
        for ((_, _, range, lead, extra), piece) in read.into_iter().zip(mine) {
            let range = range.start + was.start..range.end + was.start;
            self.pieces[piece].line = inline::read(&self.source, range, &lead);
            self.extra[piece].lead = extra.lead;
        }
        for piece in (0..self.pieces.len()).filter(|piece| self.extra[*piece].block > block) {
            self.pieces[piece].line.shift(delta);
        }
        self.blocks[block].end = end;
        for later in &mut self.blocks[block + 1..] {
            *later = later.start.saturating_add_signed(delta)..later.end.saturating_add_signed(delta);
        }
        true
    }

    fn ghost_spot(&self) -> Option<Spot> {
        self.ghost?;
        self.pieces.iter().position(|piece| piece.kind == Kind::Ghost).map(|piece| Spot { piece, at: 0 })
    }

    /// The caret at source offset `at`: in the piece that holds it, `prefer` where that one does.
    fn spot_of(&self, at: usize, prefer: usize) -> Spot {
        let holds = |piece: &Piece| piece.kind != Kind::Ghost && piece.line.src.start <= at && at <= piece.line.src.end;
        let piece = if self.pieces.get(prefer).is_some_and(holds) {
            prefer
        } else {
            self.pieces.iter().position(holds).or_else(|| self.pieces.iter().rposition(|piece| piece.kind != Kind::Ghost && piece.line.src.start <= at)).unwrap_or(0)
        };
        let Some(line) = self.pieces.get(piece).map(|piece| &piece.line) else { return Spot::default() };
        let index = line.chars.iter().take_while(|one| one.src.end <= at).count();
        Spot { piece, at: line.offset(index) }
    }

    /// Where removing block `at` whole takes the source from and to: it and the blank lines before it, or after it at
    /// the top.
    fn block_gone(&self, at: usize) -> Range<usize> {
        let block = self.blocks[at].clone();
        match (at.checked_sub(1).and_then(|before| self.blocks.get(before)), self.blocks.get(at + 1)) {
            (Some(before), _) => before.end..block.end,
            (None, Some(next)) => block.start..next.start,
            (None, None) => 0..self.source.len(),
        }
    }

    fn items_in(&self, block: usize) -> Vec<usize> {
        (0..self.pieces.len()).filter(|piece| self.pieces[*piece].kind == Kind::Item && self.extra[*piece].block == block).collect()
    }

    /// The marker the item after piece `piece` takes: the same bullet, or the next number.
    fn next_marker(&self, piece: usize) -> String {
        let start = self.pieces[piece].line.src.start;
        let head = &self.source[line_start(&self.source, start)..start];
        let bare = head.trim_start();
        let indent = &head[..head.len() - bare.len()];
        let digits = bare.chars().take_while(char::is_ascii_digit).count();
        if digits == 0 {
            return head.to_string();
        }
        let number: u64 = bare[..digits].parse().unwrap_or(0);
        format!("{indent}{}{}", number + 1, &bare[digits..])
    }

    /// Piece `piece` split at character `index`, `between` standing between its halves; a run the split falls in is shut
    /// before it and opened again after.
    fn split_with(&mut self, piece: usize, index: usize, between: &str) -> Done {
        let line = self.pieces[piece].line.clone();
        let extra = self.extra[piece].clone();
        let (region, src) = line.closed(index..index);
        // The spaces after the split go: Markdown would not draw them at the start of the new block.
        let (edit, caret) = if region.is_empty() {
            let at = line.between(index);
            let spaces = self.source[at..].len() - self.source[at..].trim_start_matches(' ').len();
            ((at..at + spaces, between.to_string()), at + between.len())
        } else {
            let left = written(&line.styled(region.start..index), &extra.lead, false);
            let right = written(&line.styled(index..region.end), &extra.lead, false);
            let right = right.trim_start_matches(' ');
            let caret = src.start + left.len() + between.len();
            ((src, format!("{left}{between}{right}")), caret)
        };
        self.splice(vec![edit]);
        self.done(caret, piece + 1, extra.block, false)
    }

    /// An empty paragraph held open at `at`.
    fn ghost_at(&mut self, at: usize, block: usize) -> Done {
        self.ghost = Some(at);
        self.done(at, 0, block, false)
    }

    /// Words typed in the paragraph held open: it is written, set apart from the blocks either side of it.
    fn fill_ghost(&mut self, words: &str) -> Option<Done> {
        let at = self.ghost.take()?;
        let before = &self.source[..at];
        let after = &self.source[at..];
        let lead = if !before.trim_end().is_empty() && !before.ends_with("\n\n") { if before.ends_with('\n') { "\n" } else { "\n\n" } } else { "" };
        let tail = if !after.trim_start().is_empty() && !after.starts_with("\n\n") { if after.starts_with('\n') { "\n" } else { "\n\n" } } else { "" };
        let words = kept_spaces(&escaped(&words.replace(['\r', '\n'], " "), None, false));
        let blocks_before = self.blocks.iter().filter(|block| block.end <= at).count();
        self.splice(vec![(at..at, format!("{lead}{words}{tail}"))]);
        let caret = at + lead.len() + words.len();
        Some(self.done(caret, 0, blocks_before.wrapping_sub(1), false))
    }

    /// ⌫ at the start of a list item: it becomes a paragraph, the list either side of it kept.
    fn unlist(&mut self, piece: usize) -> Option<Done> {
        let line = self.pieces[piece].line.clone();
        let block = self.extra[piece].block;
        let items = self.items_in(block);
        let first = items.first() == Some(&piece);
        let last = items.last() == Some(&piece);
        let start = line_start(&self.source, line.src.start);
        let mut edits = vec![(start..line.src.start, String::from(if first { "" } else { "\n" }))];
        if !last {
            edits.push((line.src.end..line.src.end, "\n".to_string()));
        }
        self.splice(edits);
        Some(self.done(start + usize::from(!first), piece, block, false))
    }

    /// A list item taken out whole: its line, and the list with it where it was the only one.
    fn item_gone(&mut self, piece: usize) -> (usize, bool) {
        let line = self.pieces[piece].line.clone();
        let block = self.extra[piece].block;
        let items = self.items_in(block);
        if items.len() == 1 {
            let gone = self.block_gone(block);
            self.splice(vec![(gone.clone(), String::new())]);
            return (gone.start, true);
        }
        let start = line_start(&self.source, line.src.start);
        if items.last() == Some(&piece) {
            self.splice(vec![(start - 1..line.src.end, String::new())]);
            (start - 1, false)
        } else {
            let end = (line.src.end + 1).min(self.source.len());
            self.splice(vec![(start..end, String::new())]);
            (start, false)
        }
    }

    /// ↩ on an empty item in a list's middle: the item goes, and a paragraph is held open between the two halves. The
    /// later half takes the other marker of its kind, or Markdown would read the two halves as one list again.
    fn list_split(&mut self, piece: usize, items: &[usize]) -> Done {
        let line = self.pieces[piece].line.clone();
        let block = self.extra[piece].block;
        let start = line_start(&self.source, line.src.start);
        let indent = |text: &str, at: usize| {
            let head = &text[line_start(text, at)..at];
            head.len() - head.trim_start().len()
        };
        let depth = indent(&self.source, line.src.start);
        let end = (line.src.end + 1).min(self.source.len());
        let mut edits = vec![(start..end, "\n".to_string())];
        for later in items.iter().filter(|later| **later > piece) {
            let at = self.pieces[*later].line.src.start;
            if indent(&self.source, at) != depth {
                continue;
            }
            let head = line_start(&self.source, at) + depth;
            let digits = self.source[head..].chars().take_while(char::is_ascii_digit).count();
            let mark = head + digits;
            let other = match self.source[mark..].chars().next() {
                Some('-') => "*",
                Some('*' | '+') => "-",
                Some('.') => ")",
                Some(')') => ".",
                _ => continue,
            };
            edits.push((mark..mark + 1, other.to_string()));
        }
        self.splice(edits);
        self.ghost = Some(start + 1);
        self.done(start + 1, piece, block, false)
    }

    fn joinable(kind: &Kind) -> bool {
        matches!(kind, Kind::Prose | Kind::Heading | Kind::Item | Kind::Quote)
    }
}

/// The key and id of the paragraph held open.
pub(in crate::job_view::blocks) const GHOST: &str = "ghost";

impl Backend for Markdown {
    fn source(&self) -> &str {
        &self.source
    }

    fn pieces(&self) -> &[Piece] {
        &self.pieces
    }

    fn reset(&mut self, source: &str) {
        self.source = source.to_string();
        // A blank text holds one paragraph open, so the first key typed has somewhere to go.
        self.ghost = source.trim().is_empty().then_some(0);
        let count = bodies(source).len();
        self.ids = (1..=count).map(|at| format!("b{at}")).collect();
        self.made = count;
        self.reread();
    }

    fn saved(&self) -> Saved {
        Saved { source: self.source.clone(), ids: self.ids.clone() }
    }

    fn restore(&mut self, saved: Saved) {
        self.source = saved.source;
        self.ids = saved.ids;
        self.ghost = self.source.trim().is_empty().then_some(0);
        self.reread();
    }

    fn name_with(&mut self, namer: Box<dyn FnMut() -> String>) {
        self.namer = Some(namer);
    }

    fn held_open_after(&self) -> Option<usize> {
        self.ghost.map(|at| self.blocks.iter().filter(|block| block.end <= at).count())
    }

    fn left(&mut self, caret: Spot) -> Spot {
        let Some(ghost) = self.pieces.iter().position(|piece| piece.kind == Kind::Ghost) else { return caret };
        if caret.piece == ghost {
            return caret;
        }
        self.ghost = None;
        self.reread();
        Spot { piece: if caret.piece > ghost { caret.piece - 1 } else { caret.piece }, at: caret.at }
    }

    fn edit(&mut self, op: Op) -> Option<Done> {
        match op {
            Op::Type { piece, at, words } => {
                let kind = self.pieces.get(piece)?.kind.clone();
                if kind == Kind::Ghost {
                    return self.fill_ghost(&words);
                }
                let line = &self.pieces[piece].line;
                let extra = self.extra[piece].clone();
                let index = line.index(at);
                let spot = line.typed_at(at);
                let before = index.checked_sub(1).map(|before| line.chars[before].one);
                let code = index > 0 && line.chars[index - 1].marks.has(Marks::CODE) && line.atom_of(index - 1).is_none() && spot == line.chars[index - 1].src.end;
                let one_line = kind.one_line();
                let words = if one_line { words.replace(['\r', '\n'], " ") } else { words.replace("\r\n", "\n").replace('\r', "\n") };
                // A space typed where a line starts is kept: Markdown drops a bare one there.
                let starts = index == 0 || before == Some('\n');
                let typed = words
                    .split('\n')
                    .enumerate()
                    .map(|(at, part)| match escaped(part, before, kind == Kind::Cell) {
                        _ if code => part.to_string(),
                        part if at > 0 || starts => kept_spaces(&part),
                        part => part,
                    })
                    .collect::<Vec<_>>()
                    .join(&format!("\n{}", extra.lead));
                // A marker typed alone, as `-` or `#` on a new line, has no space after it yet: the space is written first, so
                // the words typed next stay in the item or the heading. A space typed there is that space.
                let bare_marker = matches!(kind, Kind::Item | Kind::Heading) && spot == line.src.start && self.source[..spot].ends_with(['-', '*', '+', '#', '.', ')']);
                let typed = match bare_marker {
                    true if words.trim().is_empty() => " ".to_string(),
                    true => format!(" {typed}"),
                    false => typed,
                };
                self.splice(vec![(spot..spot, typed.clone())]);
                Some(self.done_in(extra.block, typed.len() as isize, spot + typed.len(), piece))
            }
            Op::Delete { piece, range } => {
                let line = self.pieces.get(piece)?.line.clone();
                let kind = self.pieces[piece].kind.clone();
                let block = self.extra[piece].block;
                let (low, high) = (line.index(range.start), line.index(range.end));
                if low >= high {
                    return None;
                }
                let gone = line.deleted(low..high);
                // A paragraph emptied cannot be written: it is held open where it stood.
                if kind == Kind::Prose && gone.first().is_some_and(|first| first.start <= line.src.start) && gone.last().is_some_and(|last| last.end >= line.src.end) {
                    let whole = self.block_gone(block);
                    self.splice(vec![(whole.clone(), String::new())]);
                    self.ghost = Some(whole.start);
                    return Some(self.done(whole.start, piece, block, true));
                }
                let caret = gone.first().map_or(line.src.start, |first| first.start);
                let delta = -(gone.iter().map(ExactSizeIterator::len).sum::<usize>() as isize);
                self.splice(gone.into_iter().map(|range| (range, String::new())).collect());
                Some(self.done_in(block, delta, caret, piece))
            }
            Op::Toggle { piece, range, mark } => {
                let line = self.pieces.get(piece)?.line.clone();
                let extra = self.extra[piece].clone();
                let cell = self.pieces[piece].kind == Kind::Cell;
                let (low, high) = (line.index(range.start), line.index(range.end));
                if low >= high {
                    return None;
                }
                let all = line.chars[low..high].iter().all(|one| one.marks.has(mark));
                let (region, src) = line.closed(low..high);
                let mut chars = line.styled(region.clone());
                for (at, (_, marks, _)) in chars.iter_mut().enumerate() {
                    if (low..high).contains(&(region.start + at)) {
                        *marks = if all { marks.without(mark) } else { marks.with(mark) };
                    }
                }
                let text = written(&chars, &extra.lead, cell);
                let text = if region.start == 0 { kept_spaces(&text) } else { text };
                let delta = text.len() as isize - src.len() as isize;
                self.splice(vec![(src, text)]);
                let mut done = self.done_in(extra.block, delta, 0, piece);
                // The words are the same: the caret stays where it was.
                done.caret = Spot { piece, at: range.end };
                Some(done)
            }
            Op::Split { piece, at } => {
                let kind = self.pieces.get(piece)?.kind.clone();
                let line = self.pieces[piece].line.clone();
                let block = self.extra[piece].block;
                let index = line.index(at);
                match kind {
                    Kind::Ghost | Kind::Cell => None,
                    Kind::Quote => self.edit(Op::Break { piece, at }),
                    Kind::Item if line.text.is_empty() => {
                        let items = self.items_in(block);
                        if items.first() != Some(&piece) && items.last() != Some(&piece) {
                            return Some(self.list_split(piece, &items));
                        }
                        // ↩ on an empty item ends the list: a paragraph is held open under it.
                        let (at, whole) = self.item_gone(piece);
                        self.ghost = Some(at);
                        Some(self.done(at, piece, block, whole))
                    }
                    Kind::Item => {
                        let between = format!("\n{}", self.next_marker(piece));
                        if index >= line.chars.len() {
                            let end = line.src.end;
                            self.splice(vec![(end..end, between.clone())]);
                            return Some(self.done(end + between.len(), piece + 1, block, false));
                        }
                        Some(self.split_with(piece, index, &between))
                    }
                    Kind::Prose | Kind::Heading if index >= line.chars.len() => Some(self.ghost_at(self.blocks[block].end, block)),
                    Kind::Prose | Kind::Heading if index == 0 => Some(self.ghost_at(self.blocks[block].start, block)),
                    Kind::Prose | Kind::Heading => Some(self.split_with(piece, index, "\n\n")),
                }
            }
            Op::Break { piece, at } => {
                let kind = self.pieces.get(piece)?.kind.clone();
                if kind.one_line() || kind == Kind::Ghost {
                    return None;
                }
                let spot = self.pieces[piece].line.typed_at(at);
                let extra = self.extra[piece].clone();
                let words = format!("\n{}", extra.lead);
                self.splice(vec![(spot..spot, words.clone())]);
                Some(self.done_in(extra.block, words.len() as isize, spot + words.len(), piece))
            }
            Op::Join { piece } => {
                let kind = self.pieces.get(piece)?.kind.clone();
                let block = self.extra[piece].block;
                match kind {
                    Kind::Cell => None,
                    Kind::Ghost => {
                        self.ghost = None;
                        self.reread();
                        let before = piece.checked_sub(1)?;
                        let end = self.pieces.get(before)?.line.text.len();
                        Some(Done { caret: Spot { piece: before, at: end }, blocks: Vec::new(), touched: None })
                    }
                    Kind::Item if self.pieces[piece].line.text.is_empty() => {
                        let (at, whole) = self.item_gone(piece);
                        let mut done = self.done(at, piece.saturating_sub(1), block, whole);
                        if let Some(before) = piece.checked_sub(1).filter(|before| self.pieces.get(*before).is_some_and(|one| one.kind != Kind::Ghost)) {
                            done.caret = Spot { piece: before, at: self.pieces[before].line.text.len() };
                        }
                        Some(done)
                    }
                    Kind::Item => self.unlist(piece),
                    Kind::Prose | Kind::Heading | Kind::Quote => {
                        let before = piece.checked_sub(1)?;
                        let above = &self.pieces[before];
                        let above_block = self.extra[before].block;
                        // Only onto the words of the block just above, where its words end it.
                        if !Self::joinable(&above.kind) || above_block + 1 != block || above.line.src.end != self.blocks[above_block].end {
                            return None;
                        }
                        let (end, start) = (above.line.src.end, self.pieces[piece].line.src.start);
                        let words = above.line.text.len();
                        self.splice(vec![(end..start, String::new())]);
                        let mut done = self.done(end, before, block, true);
                        done.caret = Spot { piece: before, at: words };
                        Some(done)
                    }
                }
            }
            Op::Raw { piece, range, markdown } => {
                let line = self.pieces.get(piece)?.line.clone();
                let block = self.extra[piece].block;
                if self.pieces[piece].kind == Kind::Ghost {
                    let at = self.ghost.take()?;
                    self.splice(vec![(at..at, format!("\n\n{markdown}\n\n"))]);
                    return Some(self.done(at + 2 + markdown.len(), piece, block.wrapping_sub(1), false));
                }
                let (low, high) = (line.index(range.start), line.index(range.end));
                let gone = if low < high { line.deleted(low..high) } else { Vec::new() };
                let at = gone.first().map_or_else(|| line.typed_at(range.start), |first| first.start);
                let mut edits: Vec<(Range<usize>, String)> = gone.into_iter().map(|range| (range, String::new())).collect();
                edits.push((at..at, markdown.clone()));
                // The insert is made after the deletes at its place, so it lands where the first one began.
                edits.sort_by_key(|(range, with)| (std::cmp::Reverse(range.start), with.is_empty()));
                for (range, with) in edits {
                    self.source = replaced(&self.source, range, &with);
                }
                Some(self.done(at + markdown.len(), piece, block, false))
            }
        }
    }
}

/// A piece he changed: where it was on the page, its words as drawn then, and its Markdown now.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::job_view::blocks) struct Change {
    pub key: String,
    pub old: String,
    pub new: String,
}

/// What changed from `was` to `now`, piece by piece, each keyed as the page keys the markdown block `block`'s pieces.
/// Pieces whose Markdown is the same are matched in order; a run between them that holds as many pieces on each side is
/// one change a piece, and any other run one change, its words drawn then on the first piece of the run, or on the piece
/// before it where the run only adds. A run's Markdown now is read whole from `now`, so a list item keeps its marker.
pub(in crate::job_view::blocks) fn changes(block: &str, was: &str, now: &str) -> Vec<Change> {
    let words = |text: &str| -> Vec<(String, String, String, Range<usize>)> {
        Markdown::new(text).pieces.iter().map(|piece| (piece.key.clone(), text[piece.line.src.clone()].to_string(), piece.line.text.clone(), piece.line.src.clone())).collect()
    };
    let (before, after) = (words(was), words(now));
    let (count, other) = (before.len(), after.len());
    // The longest run of pieces left as they were, matched in order.
    let mut longest = vec![vec![0usize; other + 1]; count + 1];
    for at in (0..count).rev() {
        for to in (0..other).rev() {
            longest[at][to] = if before[at].1 == after[to].1 { longest[at + 1][to + 1] + 1 } else { longest[at + 1][to].max(longest[at][to + 1]) };
        }
    }
    let mut kept = Vec::new();
    let (mut at, mut to) = (0, 0);
    while at < count && to < other {
        if before[at].1 == after[to].1 {
            kept.push((at, to));
            at += 1;
            to += 1;
        } else if longest[at + 1][to] >= longest[at][to + 1] {
            at += 1;
        } else {
            to += 1;
        }
    }
    kept.push((count, other));
    let key = |at: usize| format!("{block}/{}", before[at].0);
    // The Markdown now from piece `first` to the end of the piece before `end`, markers and all.
    let now_of = |first: usize, end: usize| if first < end { now[after[first].3.start..after[end - 1].3.end].to_string() } else { String::new() };
    let mut out = Vec::new();
    let (mut from, mut into) = (0, 0);
    for (at, to) in kept {
        let (gone, came) = (&before[from..at], &after[into..to]);
        if gone.len() == came.len() {
            for (index, (one, other)) in gone.iter().zip(came).enumerate() {
                out.push(Change { key: key(from + index), old: one.2.clone(), new: other.1.clone() });
            }
        } else if !gone.is_empty() {
            let old = gone.iter().map(|one| one.2.as_str()).collect::<Vec<_>>().join("\n");
            out.push(Change { key: key(from), old, new: now_of(into, to) });
        } else if let Some(last) = from.checked_sub(1) {
            // Only added: on the piece before, which now has the new pieces after it.
            out.push(Change { key: key(last), old: before[last].2.clone(), new: now_of(into - 1, to) });
        } else if at < count {
            out.push(Change { key: key(at), old: before[at].2.clone(), new: now_of(into, to + 1) });
        }
        from = at + 1;
        into = to + 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The walk's draft: a heading, prose with marks, a list, code and a table with a right-aligned column.
    const DRAFT: &str = "## Summary\n\nDrafts made with `propose_draft` are block documents. Bridge draws them as blocks on the card and in the reader, and **Copy** puts their Markdown on the clipboard: the text the Job is handed when the draft is approved.\n\n- A `markdown` block holds Markdown as written\n- A draft sent as text is one markdown block\n- Fleet refuses a markdown block with no text\n\n```bash\nbridge-native --walk native-blocks-draft --check\n```\n\n## Checks\n\n| Check | Seconds | State |\n| --- | ---: | --- |\n| ipc | 4 | Passed |\n| fleet | 38 | Passed |\n| bridge-native | 212 | Running |";

    fn edited(piece: &str, with: &str) -> String {
        let range = source_of(DRAFT, piece).unwrap_or_else(|| panic!("{piece} has a source"));
        replaced(DRAFT, range, with)
    }

    #[test]
    fn each_piece_finds_its_own_markdown() {
        let source = |piece: &str| source_of(DRAFT, piece).map(|range| &DRAFT[range]);
        assert_eq!(source("1#h"), Some("Summary"));
        assert!(source("2").is_some_and(|words| words.starts_with("Drafts made with `propose_draft`") && words.ends_with("approved.")));
        assert_eq!(source("3/0"), Some("A `markdown` block holds Markdown as written"));
        assert_eq!(source("3/2"), Some("Fleet refuses a markdown block with no text"));
        assert_eq!(source("5#h"), Some("Checks"));
        assert_eq!(source("6#l1"), Some("Seconds"));
        assert_eq!(source("6#c2.0"), Some("bridge-native"));
        assert_eq!(source("6#c0.2"), Some("Passed"));
        assert_eq!(source("4#code"), None, "code is no piece");
        assert_eq!(source("9"), None, "a block the Markdown does not hold");
    }

    /// An edit changes the piece's Markdown and no other byte: the text before and after it is the draft's own, and
    /// putting back the piece's own words gives the draft back byte for byte.
    #[test]
    fn an_edit_round_trips_every_byte_outside_its_piece() {
        for piece in ["1#h", "2", "3/0", "3/1", "3/2", "5#h", "6#l0", "6#c0.0", "6#c1.1", "6#c2.2"] {
            let range = source_of(DRAFT, piece).unwrap_or_else(|| panic!("{piece} has a source"));
            assert_eq!(replaced(DRAFT, range.clone(), &DRAFT[range.clone()]), DRAFT, "{piece}: its own words give the draft back");
            let changed = replaced(DRAFT, range.clone(), "New words");
            assert_eq!(&changed[..range.start], &DRAFT[..range.start], "{piece}: every byte before it");
            assert_eq!(&changed[range.start + "New words".len()..], &DRAFT[range.end..], "{piece}: every byte after it");
            // Typed in place, the same: only the piece's own bytes change.
            let mut markdown = Markdown::new(DRAFT);
            let index = markdown.pieces().iter().position(|one| one.key == piece).unwrap_or_else(|| panic!("{piece} is a piece"));
            markdown.edit(Op::Type { piece: index, at: 0, words: "New ".into() }).expect("typed");
            let now = markdown.source();
            assert_eq!(&now[..range.start], &DRAFT[..range.start], "{piece}: typed, every byte before it");
            assert_eq!(&now[range.end + "New ".len()..], &DRAFT[range.end..], "{piece}: typed, every byte after it");
        }
    }

    #[test]
    fn an_edited_piece_reads_back_in_its_place_and_the_rest_as_it_was() {
        let before = bodies(DRAFT);
        let cell = bodies(&edited("6#c2.0", "bridge-native tests"));
        assert_eq!(cell.len(), before.len());
        match (&cell[5], &before[5]) {
            (BlockBody::Table { rows, .. }, BlockBody::Table { rows: was, .. }) => {
                assert_eq!(rows[2][0].text(), "bridge-native tests");
                assert_eq!(rows[..2], was[..2], "the other rows as they were");
            }
            other => panic!("still a table: {other:?}"),
        }
        assert_eq!(cell[..5], before[..5], "the blocks before the table as they were");
        let item = bodies(&edited("3/1", "A draft sent as text is drawn as blocks"));
        assert_eq!(item[2], BlockBody::List { items: vec!["A `markdown` block holds Markdown as written".into(), "A draft sent as text is drawn as blocks".into(), "Fleet refuses a markdown block with no text".into()], ordered: false });
        let prose = bodies(&edited("2", "Two lines\nof prose"));
        assert_eq!(prose[1], BlockBody::Prose { text: "Two lines\nof prose".into(), size: Default::default() });
    }

    #[test]
    fn a_numbered_item_a_cell_with_an_escaped_pipe_and_a_wide_row_find_their_words() {
        const TEXT: &str = "Intro\n\n1. first\n2.  second\n   goes on\n\n| A | B |\n|---|---|\n| x \\| y | z |\n| p | q | r |\n";
        let source = |piece: &str| source_of(TEXT, piece).map(|range| &TEXT[range]);
        assert_eq!(source("2/0"), Some("first"));
        assert_eq!(source("2/1"), Some("second\n   goes on"));
        assert_eq!(source("3#c0.0"), Some("x \\| y"));
        assert_eq!(source("3#c1.1"), Some("q | r"), "a wide row's last cell holds the rest");
        let range = source_of(TEXT, "2/1").expect("the second item");
        let changed = replaced(TEXT, range.clone(), "changed");
        assert_eq!((&changed[..range.start], &changed[range.start + 7..]), (&TEXT[..range.start], &TEXT[range.end..]));
    }

    /// Ask for changes says each piece he changed: a cell's new words on the cell, a split paragraph on the paragraph.
    #[test]
    fn changes_name_each_piece_changed_by_its_words_then() {
        let cell = edited("6#c2.0", "bridge-native tests");
        assert_eq!(changes("b1", DRAFT, &cell), vec![Change { key: "b1/6#c2.0".into(), old: "bridge-native".into(), new: "bridge-native tests".into() }]);
        let mut markdown = Markdown::new("One two\n\nThree");
        markdown.edit(Op::Split { piece: 0, at: 3 }).expect("split");
        assert_eq!(changes("b1", "One two\n\nThree", markdown.source()), vec![Change { key: "b1/1".into(), old: "One two".into(), new: "One\n\ntwo".into() }]);
        assert!(changes("b1", DRAFT, DRAFT).is_empty());
        let added = "- one\n- two\n- three";
        assert_eq!(
            changes("b1", "- one\n- three", added),
            vec![Change { key: "b1/1/0".into(), old: "one".into(), new: "one\n- two".into() }],
            "an item added keeps its marker"
        );
    }

    fn keys(markdown: &Markdown) -> Vec<String> {
        markdown.pieces().iter().map(|piece| piece.key.clone()).collect()
    }

    fn piece(markdown: &Markdown, key: &str) -> usize {
        markdown.pieces().iter().position(|piece| piece.key == key).unwrap_or_else(|| panic!("{key} is a piece"))
    }

    #[test]
    fn every_piece_but_code_is_one_to_edit() {
        let text = "## Head\n\nSome **words**.\n\n- one\n- two\n\n```\ncode\n```\n\n> **Note** said here\n\n| A | B |\n| --- | --- |\n| x | y |";
        let markdown = Markdown::new(text);
        assert_eq!(keys(&markdown), ["1#h", "2", "3/0", "3/1", "5", "6#l0", "6#l1", "6#c0.0", "6#c0.1"]);
        assert_eq!(markdown.pieces()[piece(&markdown, "5")].line.text, "said here", "a callout's title is not its words");
        assert_eq!(markdown.pieces()[piece(&markdown, "2")].line.text, "Some words.");
    }

    #[test]
    fn typing_inside_bold_stays_bold_and_changes_no_other_byte() {
        let text = "## Head\n\nSome **words** here.";
        let mut markdown = Markdown::new(text);
        let prose = piece(&markdown, "2");
        let at = markdown.pieces()[prose].line.text.find(" here").expect("drawn");
        let done = markdown.edit(Op::Type { piece: prose, at, words: "mith".into() }).expect("typed");
        assert_eq!(markdown.source(), "## Head\n\nSome **wordsmith** here.");
        assert_eq!(done.caret, Spot { piece: prose, at: at + 4 });
        markdown.edit(Op::Type { piece: prose, at: 0, words: "2*3 ".into() }).expect("typed");
        assert_eq!(markdown.source(), "## Head\n\n2\\*3 Some **wordsmith** here.", "a typed star is escaped");
    }

    #[test]
    fn bold_wraps_and_unwraps_the_selection() {
        let mut markdown = Markdown::new("one two three");
        let at = "one ".len();
        markdown.edit(Op::Toggle { piece: 0, range: at..at + 3, mark: Marks::BOLD }).expect("bold");
        assert_eq!(markdown.source(), "one **two** three");
        markdown.edit(Op::Toggle { piece: 0, range: at..at + 3, mark: Marks::BOLD }).expect("not bold");
        assert_eq!(markdown.source(), "one two three");
        markdown.edit(Op::Toggle { piece: 0, range: 0..7, mark: Marks::ITALIC }).expect("italic");
        assert_eq!(markdown.source(), "*one two* three");
    }

    #[test]
    fn return_splits_a_paragraph_and_a_list_item() {
        let mut markdown = Markdown::new("First half second half\n\n- a\n- b");
        let done = markdown.edit(Op::Split { piece: 0, at: "First half".len() }).expect("split");
        assert_eq!(markdown.source(), "First half\n\nsecond half\n\n- a\n- b", "the space after the split goes");
        assert_eq!(done.caret, Spot { piece: 1, at: 0 });
        let item = piece(&markdown, "3/0");
        markdown.edit(Op::Split { piece: item, at: 1 }).expect("new item");
        assert_eq!(markdown.source(), "First half\n\nsecond half\n\n- a\n- \n- b");
        let empty = piece(&markdown, "3/1");
        let done = markdown.edit(Op::Split { piece: empty, at: 0 }).expect("ends the list");
        assert_eq!(markdown.pieces()[done.caret.piece].kind, Kind::Ghost, "a paragraph is held open");
        markdown.edit(Op::Type { piece: done.caret.piece, at: 0, words: "After".into() }).expect("typed");
        // The empty item was a middle one: the list splits round the paragraph, as an empty middle item's Return does.
        assert_eq!(markdown.source(), "First half\n\nsecond half\n\n- a\n\nAfter\n\n* b");
    }

    #[test]
    fn backspace_joins_a_block_and_unlists_an_item() {
        let mut markdown = Markdown::new("Above\n\nBelow\n\n- one\n- two\n- three");
        let below = piece(&markdown, "2");
        let done = markdown.edit(Op::Join { piece: below }).expect("joined");
        assert_eq!(markdown.source(), "AboveBelow\n\n- one\n- two\n- three");
        assert_eq!(done.caret, Spot { piece: 0, at: 5 });
        let two = piece(&markdown, "2/1");
        markdown.edit(Op::Join { piece: two }).expect("unlisted");
        assert_eq!(markdown.source(), "AboveBelow\n\n- one\n\ntwo\n\n- three");
    }

    #[test]
    fn a_cell_takes_one_line_and_an_escaped_pipe() {
        let mut markdown = Markdown::new("| A | B |\n| --- | --- |\n| x | y |");
        let cell = piece(&markdown, "1#c0.0");
        markdown.edit(Op::Type { piece: cell, at: 1, words: " | z\nw".into() }).expect("typed");
        assert_eq!(markdown.source(), "| A | B |\n| --- | --- |\n| x \\| z w | y |");
    }

    /// Hook 4: a split names the block it made and the one it stands after; a join names the block it took.
    #[test]
    fn block_ops_report_the_blocks_they_make_and_take() {
        let mut markdown = Markdown::new("One two\n\nThree");
        let mut next = 0;
        markdown.name_with(Box::new(move || {
            next += 1;
            format!("new-{next}")
        }));
        // Inside a word, so the join gives back every letter: a split at a space lets the space go.
        let done = markdown.edit(Op::Split { piece: 0, at: 2 }).expect("split");
        assert_eq!(done.blocks, vec![BlockChange::Inserted { after: Some("b1".into()), id: "new-1".into() }]);
        assert_eq!(markdown.pieces()[1].id, "new-1");
        assert_eq!(markdown.pieces()[2].id, "b2");
        let done = markdown.edit(Op::Join { piece: 1 }).expect("joined");
        assert_eq!(done.blocks, vec![BlockChange::Removed { id: "new-1".into() }]);
        assert_eq!(markdown.source(), "One two\n\nThree");
        let done = markdown.edit(Op::Split { piece: 1, at: 5 }).expect("held open");
        assert!(done.blocks.is_empty(), "a paragraph held open is no block yet");
        let done = markdown.edit(Op::Type { piece: done.caret.piece, at: 0, words: "Four".into() }).expect("typed");
        assert_eq!(done.blocks, vec![BlockChange::Inserted { after: Some("b2".into()), id: "new-2".into() }]);
    }

    /// Hook 1: an atom goes whole under ⌫.
    #[test]
    fn backspace_after_an_atom_takes_the_whole_link() {
        let mut markdown = Markdown::new("See [the job](armada://job/abc) now");
        let end = "See the job".len();
        markdown.edit(Op::Delete { piece: 0, range: end - 1..end }).expect("deleted");
        assert_eq!(markdown.source(), "See  now");
    }

    #[test]
    fn return_on_an_empty_middle_item_splits_the_list_round_a_paragraph() {
        let mut markdown = Markdown::new("- a\n- \n- c\n- d\n\nAfter");
        let empty = piece(&markdown, "1/1");
        let done = markdown.edit(Op::Split { piece: empty, at: 0 }).expect("split");
        assert_eq!(markdown.source(), "- a\n\n* c\n* d\n\nAfter", "the later half takes the other bullet");
        assert_eq!(markdown.pieces()[done.caret.piece].kind, Kind::Ghost, "a paragraph is held open between the halves");
        assert_eq!(markdown.held_open_after(), Some(1));
        assert_eq!(keys(&markdown), ["1/0", GHOST, "2/0", "2/1", "3"]);
        markdown.edit(Op::Type { piece: done.caret.piece, at: 0, words: "Between".into() }).expect("typed");
        assert_eq!(markdown.source(), "- a\n\nBetween\n\n* c\n* d\n\nAfter");

        let mut numbered = Markdown::new("1. a\n2. \n3. c");
        let empty = piece(&numbered, "1/1");
        numbered.edit(Op::Split { piece: empty, at: 0 }).expect("split");
        assert_eq!(numbered.source(), "1. a\n\n3) c");
        assert_eq!(keys(&numbered), ["1/0", GHOST, "2/0"]);
    }

    #[test]
    fn a_space_typed_where_a_piece_starts_is_kept_while_he_types_and_never_sent() {
        let mut markdown = Markdown::new("Words");
        markdown.edit(Op::Type { piece: 0, at: 0, words: " ".into() }).expect("typed");
        assert_eq!(markdown.source(), "&#32;Words", "while the caret is there, a bare space would be dropped");
        assert_eq!(markdown.pieces()[0].line.text, " Words", "it is drawn as a space");
        assert_eq!(markdown.pieces()[0].line.kept_lead(), 1, "the caret leaving takes it out");
        assert_eq!(super::super::inline::bare_spaces(markdown.source()), "Words", "what is sent, copied or noted has no escape");
        markdown.edit(Op::Delete { piece: 0, range: 0..1 }).expect("deleted");
        assert_eq!(markdown.source(), "Words", "taken back whole");
    }

    #[test]
    fn an_edit_inside_one_block_reads_it_alone_as_the_whole_text_would() {
        let text = "# Title\n\nFirst **bold** words\n\n- one\n- two\n\n| a | b |\n| --- | --- |\n| c | d |\n\nLast";
        let mut markdown = Markdown::new(text);
        let at = piece(&markdown, "2");
        let done = markdown.edit(Op::Type { piece: at, at: 5, words: " more".into() }).expect("typed");
        assert_eq!(done.touched.as_ref().map(|(block, _)| *block), Some(1), "typing in a paragraph stays in it");
        let item = piece(&markdown, "3/1");
        markdown.edit(Op::Delete { piece: item, range: 0..1 }).expect("deleted");
        let cell = piece(&markdown, "4#c0.1");
        markdown.edit(Op::Type { piece: cell, at: 1, words: "x".into() }).expect("typed");
        let last = piece(&markdown, "5");
        markdown.edit(Op::Toggle { piece: last, range: 0..4, mark: Marks::BOLD }).expect("toggled");
        let whole = Markdown::new(markdown.source());
        assert_eq!(markdown.source(), "# Title\n\nFirst more **bold** words\n\n- one\n- wo\n\n| a | b |\n| --- | --- |\n| c | dx |\n\n**Last**");
        assert_eq!(markdown.blocks, whole.blocks);
        for (one, two) in markdown.pieces().iter().zip(whole.pieces()) {
            assert_eq!((&one.key, &one.kind, &one.line), (&two.key, &two.kind, &two.line));
        }
        assert_eq!(markdown.pieces().len(), whole.pieces().len());

        // Words that make the block two are read whole.
        let mut markdown = Markdown::new("One two\n\nMore");
        let done = markdown.edit(Op::Type { piece: 0, at: 4, words: "\n\n".into() }).expect("typed");
        assert!(done.touched.is_none(), "the edit reached past its block");
        assert_eq!(keys(&markdown), ["1", "2", "3"]);
    }
}
