//! A draft's words changed in place: words he selects in the review sheet take **Edit**, which turns the piece they are in,
//! a paragraph, a heading, a list item or a table cell, into a field holding its Markdown, drawn where the piece stood.
//! ↩ keeps it and ⇧↩ adds a line; Esc lets it go. A kept edit replaces that piece's Markdown in the draft's text and
//! nothing else, and the draft is drawn again from the new text.
//!
//! A text draft is one markdown block read into blocks keyed `<its key>/<n>`. Where each piece stands in the Markdown is
//! found by reading it again: a block starts on the first line from which the rest reads as that block and those after it.

use std::ops::Range;

use gpui::{div, prelude::*, AnyElement, Context, Entity, Role, SharedString, Subscription, Window};
use gpui_component::input::{InputEvent, Textarea, TextareaState};
use ipc::blocks::markdown::blocks_of;
use ipc::blocks::BlockBody;

use super::{key_of, BlockEvent, BlockPage, Place};
use crate::job_view::sketch_card::mixed;
use crate::labels::labelled;
use crate::look::{token, Look, Token};

/// The piece he is changing, and where its Markdown stands in its markdown block's text.
pub(super) struct Editing {
    /// The key of the piece the field stands in place of.
    on: String,
    block: String,
    range: Range<usize>,
    /// A heading or a table cell is one line: a line he adds is kept as a space.
    one_line: bool,
    area: Entity<TextareaState>,
    _typed: Subscription,
}

/// What a field's words are kept under while it is open, so a sheet shut and opened again finds them.
fn kept_key(page: &str, on: &str) -> String {
    format!("draft-edit:{page}:{on}")
}

fn bodies(text: &str) -> Vec<BlockBody> {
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

/// Where the Markdown of a piece of a markdown block's words stands in its `text`. `piece` is the piece's key after the
/// block's own and its `/`: `3` for the third block's words, `3#h` its heading, `3/0` its first list item, `3#c1.2` a
/// cell of its table and `3#l0` a column's label. A callout's title and a quote's cite are their block's.
pub(super) fn source_of(text: &str, piece: &str) -> Option<Range<usize>> {
    let digits = piece.chars().take_while(char::is_ascii_digit).count();
    let number: usize = piece[..digits].parse().ok()?;
    let rest = &piece[digits..];
    let lines = lines_of(text);
    let read = bodies(text);
    let spans = block_lines(text, &lines, &read, text.len())?;
    let block = spans.get(number.checked_sub(1)?)?.clone();
    let body = read.get(number - 1)?;
    let whole = lines[block.start].start..end_of(text, &lines[block.end - 1]);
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

/// `text` with `range` holding `with` in place of what it held, every other byte as it was.
pub(super) fn replaced(text: &str, range: Range<usize>, with: &str) -> String {
    let mut out = String::with_capacity(text.len() + with.len());
    out.push_str(&text[..range.start]);
    out.push_str(with);
    out.push_str(&text[range.end..]);
    out
}

/// Where words he selected as drawn stand in their Markdown: as written, else with its emphasis and code marks passed over,
/// as the drawn words have none.
fn selected_in(source: &str, words: &str) -> Option<Range<usize>> {
    if let Some(found) = crate::job_view::reader::locate(source, words) {
        return Some(found);
    }
    let (mut plain, mut at) = (String::new(), Vec::new());
    for (from, one) in source.char_indices().filter(|(_, one)| !matches!(one, '*' | '`' | '~')) {
        plain.push(one);
        at.extend((0..one.len_utf8()).map(|by| from + by));
    }
    let found = crate::job_view::reader::locate(&plain, words)?;
    Some(*at.get(found.start)?..at.get(found.end.checked_sub(1)?)? + 1)
}

/// Whether a piece key's end, after its block's number, names a table cell or a column's label.
fn in_table(rest: &str) -> bool {
    let digit = |cell: &str| cell.starts_with(|one: char| one.is_ascii_digit());
    rest.strip_prefix("#c").is_some_and(digit) || rest.strip_prefix("#l").is_some_and(digit)
}

/// Where the field stands in for a piece: a callout's title and a quote's cite open their block's words.
fn field_key(key: &str) -> String {
    key.strip_suffix("#t").or_else(|| key.strip_suffix("#cite")).unwrap_or(key).to_string()
}

impl BlockPage {
    /// The text of markdown block `block`, as the page holds it now.
    fn markdown_of(&self, block: &str) -> Option<String> {
        self.document()?.blocks.iter().find(|one| key_of(one) == block).and_then(|one| match &one.body {
            BlockBody::Markdown { text } => Some(text.clone()),
            _ => None,
        })
    }

    /// Whether the words selected in piece `key` take Edit: a paragraph, heading, list item, table cell, callout or
    /// quote of the review sheet's draft sent as text.
    pub(super) fn editable(&self, key: &str) -> bool {
        if self.place != Place::Noted || self.document().is_none_or(|document| document.blocks.len() != 1) {
            return false;
        }
        let Some((block, piece)) = key.split_once('/') else { return false };
        if !self.marked.contains_key(block) {
            return false;
        }
        let rest = piece.trim_start_matches(|one: char| one.is_ascii_digit());
        matches!(rest, "" | "#h" | "#t" | "#cite") || in_table(rest) || rest.strip_prefix('/').is_some_and(|at| at.parse::<usize>().is_ok())
    }

    /// Edit on words he selected in piece `key`: the piece becomes a field holding its Markdown, the words still selected.
    pub(super) fn edit_words(&mut self, key: String, words: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some((block, piece)) = key.split_once('/') else { return };
        let Some(text) = self.markdown_of(block) else { return };
        let Some(range) = source_of(&text, piece) else { return };
        let rest = piece.trim_start_matches(|one: char| one.is_ascii_digit());
        let one_line = rest == "#h" || in_table(rest);
        let on = field_key(&key);
        let kept = kept_key(&self.page, &on);
        let value = crate::drafts::kept(&kept, cx).unwrap_or_else(|| text[range.clone()].to_string());
        let area = cx.new(|cx| TextareaState::new(window, cx).auto_grow(1, 12).submit_on_enter(true));
        area.update(cx, |area, cx| {
            area.set_value(value.clone(), window, cx);
            area.focus(window, cx);
            let picked = selected_in(&value, &words).unwrap_or(value.len()..value.len());
            area.set_selected_range(picked, cx);
        });
        let typed = cx.subscribe_in(&area, window, move |this: &mut BlockPage, area, event: &InputEvent, _, cx| match event {
            // ↩ and ⌘↩ keep it; ⇧↩ has added a line.
            InputEvent::PressEnter { shift: false, .. } => {
                this.keep_edit(cx);
            }
            InputEvent::Change => crate::drafts::keep(&kept, &area.read(cx).value(), cx),
            _ => {}
        });
        self.editing = Some(Editing { on, block: block.to_string(), range, one_line, area, _typed: typed });
        cx.notify();
    }

    /// ↩: the piece's Markdown is replaced by the field's words in the draft's text, which the Job view holds and draws.
    pub(in crate::job_view) fn keep_edit(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(editing) = self.editing.take() else { return false };
        crate::drafts::keep(&kept_key(&self.page, &editing.on), "", cx);
        // The Return that keeps it can reach the field as a line break too; a piece's Markdown never ends in one.
        let typed = editing.area.read(cx).value().trim_end_matches(['\r', '\n']).to_string();
        let words = if editing.one_line { typed.split(['\r', '\n']).map(str::trim).filter(|line| !line.is_empty()).collect::<Vec<_>>().join(" ") } else { typed };
        let held = self.markdown_of(&editing.block).filter(|text| text.get(editing.range.clone()).is_some_and(|was| was != words));
        if let Some(text) = held {
            let was = text[editing.range.clone()].to_string();
            cx.emit(BlockEvent::Edited { text: replaced(&text, editing.range, &words), on: editing.on, was, words });
        }
        cx.notify();
        true
    }

    /// Esc: the field shuts and the piece stands as it was. False where no field was open.
    pub(in crate::job_view) fn drop_edit(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(editing) = self.editing.take() else { return false };
        crate::drafts::keep(&kept_key(&self.page, &editing.on), "", cx);
        cx.notify();
        true
    }

    /// The caret is in the field: every key is the field's.
    pub(in crate::job_view) fn edit_focused(&self, window: &Window, cx: &gpui::App) -> bool {
        use gpui::Focusable as _;
        self.editing.as_ref().is_some_and(|editing| editing.area.read(cx).focus_handle(cx).contains_focused(window, cx))
    }

    /// The field, where piece `key` is being changed: in the piece's own place and type, a hairline in the accent round a
    /// tint of it, the keys under it. `size` is the piece's type where its parent does not set it.
    pub(super) fn edit_field(&self, key: &str, size: Option<Token>, look: &Look) -> Option<AnyElement> {
        let editing = self.editing.as_ref().filter(|editing| editing.on == key)?;
        let pad = look.length(token::SPACE_1);
        let field = div()
            .id(SharedString::from(format!("blocks-editing:{key}")))
            .key_context(crate::keymap::TEXT_BOX)
            .mx(-pad)
            .px(pad)
            .rounded(look.length(token::RADIUS_SM))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::ACCENT))
            .bg(mixed(look, token::ACCENT, 0.08))
            .text_color(look.color(token::FG_DEFAULT))
            .when_some(size, |field, size| field.text_size(look.length(size)))
            .child(Textarea::new(&editing.area).appearance(false));
        let hint = div().text_size(look.length(token::TEXT_2XS)).line_height(look.length(token::LEADING_2XS)).text_color(look.color(token::FG_SUBTLE)).whitespace_nowrap().child("\u{21a9} Keep \u{b7} Esc");
        Some(
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_1))
                .child(labelled(field, Role::TextInput, "Edit"))
                .child(labelled(div().id(SharedString::from(format!("blocks-edit-keys:{key}"))).child(hint), Role::Label, "\u{21a9} Keep \u{b7} Esc"))
                .into_any_element(),
        )
    }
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
        assert_eq!(source("4#code"), None, "code takes no Edit");
        assert_eq!(source("9"), None, "a block the Markdown does not hold");
    }

    /// Keeping an edit changes the piece's Markdown and no other byte: the text before and after it is the draft's own,
    /// and keeping the piece's own words gives the draft back byte for byte.
    #[test]
    fn an_edit_round_trips_every_byte_outside_its_piece() {
        for piece in ["1#h", "2", "3/0", "3/1", "3/2", "5#h", "6#l0", "6#c0.0", "6#c1.1", "6#c2.2"] {
            let range = source_of(DRAFT, piece).unwrap_or_else(|| panic!("{piece} has a source"));
            assert_eq!(replaced(DRAFT, range.clone(), &DRAFT[range.clone()]), DRAFT, "{piece}: its own words give the draft back");
            let changed = replaced(DRAFT, range.clone(), "New words");
            assert_eq!(&changed[..range.start], &DRAFT[..range.start], "{piece}: every byte before it");
            assert_eq!(&changed[range.start + "New words".len()..], &DRAFT[range.end..], "{piece}: every byte after it");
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
    fn words_selected_as_drawn_are_found_in_their_markdown_past_its_marks() {
        let source = "A `markdown` block holds **Markdown** as written";
        let range = selected_in(source, "A markdown block holds Markdown as written").expect("found past the marks");
        assert_eq!(&source[range], source, "the whole item");
        let range = selected_in(source, "block holds Markdown").expect("found inside");
        assert_eq!(&source[range], "block holds **Markdown");
        assert_eq!(selected_in(source, "not there"), None);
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
}
