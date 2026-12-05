//! A draft's two forms: the blocks Bridge draws, and their Markdown, which Copy copies and the Job is handed on his OK.
//!
//! **Eight types have a Markdown form**: prose, heading, list, code, table, callout, quote and markdown, and a draft holds
//! only these. A markdown block is its Markdown as written, and is drawn read into the other seven, a subset of CommonMark
//! with GFM's tables, whatever else it holds staying prose, so no word is lost. A draft sent as text is one markdown block.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::{read_document, Block, BlockBody, CellKind, Column, ColumnShape, DocumentProblems, RawJson};

/// The types a draft may hold, in the order a refusal names them.
pub const MARKDOWN_TYPES: [&str; 8] = ["prose", "heading", "list", "code", "table", "callout", "quote", "markdown"];

/// A draft's blocks as its row keeps them: each block's JSON as Fleet read it, so the wire carries them as written and
/// Pocket's copy reads them as JSON.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DraftBlocks(Vec<Value>);

impl DraftBlocks {
    pub fn of(blocks: &[Block]) -> Self {
        DraftBlocks(blocks.iter().filter_map(|block| serde_json::to_value(block).ok()).collect())
    }

    /// The blocks, each one that reads as a block.
    pub fn blocks(&self) -> Vec<Block> {
        self.0.iter().filter_map(|block| serde_json::from_value(block.clone()).ok()).collect()
    }
}

/// Whether a block has a Markdown form.
pub fn has_markdown(body: &BlockBody) -> bool {
    matches!(
        body,
        BlockBody::Prose { .. }
            | BlockBody::Heading { .. }
            | BlockBody::List { .. }
            | BlockBody::Code { .. }
            | BlockBody::Table { .. }
            | BlockBody::Callout { .. }
            | BlockBody::Quote { .. }
            | BlockBody::Markdown { .. }
    )
}

/// A block's `type`, as the Job wrote it.
fn type_of(body: &BlockBody) -> String {
    serde_json::to_value(body).ok().and_then(|value| value.get("type").and_then(Value::as_str).map(str::to_string)).unwrap_or_default()
}

/// A draft's blocks as a Job sent them, read by a document's rules with each problem at its place, such as
/// `blocks[2].rows[1]`, then each block with no Markdown form refused by its id. Each block is given an id where it has
/// none, as a document's are.
pub fn draft_blocks(blocks: &[RawJson]) -> Result<Vec<Block>, DocumentProblems> {
    if blocks.is_empty() {
        return Err(DocumentProblems::one("`blocks` is empty, and a draft holds at least one block"));
    }
    let sent: Vec<Value> = blocks.iter().map(|one| one.0.clone()).collect();
    let document = read_document(json!({ "title": "Draft", "kind": "draft", "blocks": sent }))?;
    let strange: Vec<String> = document
        .blocks
        .iter()
        .enumerate()
        .filter(|(_, block)| !has_markdown(&block.body))
        .map(|(at, block)| {
            let id = block.id.as_deref().unwrap_or_default();
            format!("block `{id}` (`blocks[{at}]`) is a {} block, which has no Markdown form. A draft holds {}", type_of(&block.body), MARKDOWN_TYPES.join(", "))
        })
        .collect();
    match strange.is_empty() {
        true => Ok(document.blocks),
        false => Err(DocumentProblems(strange)),
    }
}

/// The blocks as Markdown, a blank line between each. A block with no Markdown form is left out.
pub fn markdown_of(blocks: &[Block]) -> String {
    blocks.iter().filter_map(|block| block_markdown(&block.body)).collect::<Vec<_>>().join("\n\n")
}

/// One block as Markdown. None for a block with no Markdown form.
pub fn block_markdown(body: &BlockBody) -> Option<String> {
    let said = match body {
        BlockBody::Prose { text, .. } => text.trim_matches('\n').to_string(),
        // As written, byte for byte: a draft sent as text is one of these, and Copy and his Approve hand back its text.
        BlockBody::Markdown { text } => text.clone(),
        BlockBody::Heading { text, level } => format!("{} {}", "#".repeat(usize::from((*level).clamp(1, 6))), squeezed(text)),
        BlockBody::List { items, ordered } => items
            .iter()
            .enumerate()
            .map(|(at, item)| {
                let marker = if *ordered { format!("{}.", at + 1) } else { String::from("-") };
                indented_under(&marker, item.trim_matches('\n'))
            })
            .collect::<Vec<_>>()
            .join("\n"),
        BlockBody::Code { text, lang, .. } => {
            let text = text.trim_end_matches('\n');
            let fence = "`".repeat(longest_run(text, '`').max(2) + 1);
            format!("{fence}{}\n{text}\n{fence}", lang.as_deref().map(str::trim).unwrap_or_default())
        }
        BlockBody::Table { columns, rows, .. } => {
            let line = |cells: Vec<String>| format!("| {} |", cells.join(" | "));
            let mut lines = vec![line(columns.iter().map(|column| cell_said(column.label())).collect())];
            lines.push(line(columns.iter().map(|column| String::from(if column.kind() == CellKind::Number { "---:" } else { "---" })).collect()));
            lines.extend(rows.iter().map(|row| line(row.iter().map(|cell| cell_said(cell.text())).collect())));
            lines.join("\n")
        }
        BlockBody::Callout { text, title } => {
            let text = text.trim_matches('\n');
            let words = match title.as_deref().map(squeezed).filter(|title| !title.is_empty()) {
                Some(title) if text.is_empty() => format!("**{title}**"),
                Some(title) => format!("**{title}** {text}"),
                None => text.to_string(),
            };
            quoted(&words)
        }
        BlockBody::Quote { text, cite } => {
            let text = text.trim_matches('\n');
            match cite.as_deref().map(squeezed).filter(|cite| !cite.is_empty()) {
                Some(cite) => quoted(&format!("{text}\n\n\u{2014} {cite}")),
                None => quoted(text),
            }
        }
        _ => return None,
    };
    Some(said)
}

/// Markdown read into blocks: the seven types, each given an id `b1`, `b2` and on, and anything else as prose.
pub fn blocks_of(text: &str) -> Vec<Block> {
    let text = text.replace("\r\n", "\n");
    let lines: Vec<&str> = text.lines().collect();
    let mut bodies = Vec::new();
    let mut at = 0;
    while at < lines.len() {
        let line = lines[at];
        if line.trim().is_empty() {
            at += 1;
            continue;
        }
        let (body, next) = if let Some(fence) = fence_of(line) {
            code_at(&lines, at, fence)
        } else if let Some((level, words)) = heading_of(line) {
            (BlockBody::Heading { text: words, level }, at + 1)
        } else if quote_line(line).is_some() {
            quote_at(&lines, at)
        } else if let Some(marker) = marker_of(line) {
            list_at(&lines, at, marker)
        } else if table_starts(&lines, at) {
            table_at(&lines, at)
        } else {
            prose_at(&lines, at)
        };
        bodies.push(body);
        at = next;
    }
    bodies
        .into_iter()
        .enumerate()
        .map(|(at, body)| Block { id: Some(format!("b{}", at + 1)), span: None, row_span: None, surface: None, tone: None, body })
        .collect()
}

/// An opening fence: its character and length, and the language its info string names.
#[derive(Clone, Copy)]
struct Fence<'a> {
    mark: char,
    length: usize,
    lang: &'a str,
}

/// A line's indent, where it is at most three spaces, and what follows it.
fn unindented(line: &str) -> Option<&str> {
    let rest = line.trim_start_matches(' ');
    (line.len() - rest.len() <= 3).then_some(rest)
}

fn fence_of(line: &str) -> Option<Fence<'_>> {
    let rest = unindented(line)?;
    let mark = rest.chars().next().filter(|mark| *mark == '`' || *mark == '~')?;
    let length = rest.chars().take_while(|one| *one == mark).count();
    let info = &rest[length..];
    if length < 3 || (mark == '`' && info.contains('`')) {
        return None;
    }
    Some(Fence { mark, length, lang: info.split_whitespace().next().unwrap_or_default() })
}

fn heading_of(line: &str) -> Option<(u8, String)> {
    let rest = unindented(line)?;
    let level = rest.chars().take_while(|one| *one == '#').count();
    let words = &rest[level..];
    if !(1..=6).contains(&level) || !(words.is_empty() || words.starts_with(' ') || words.starts_with('\t')) {
        return None;
    }
    // A closing run of `#` after a space is not words.
    let words = words.trim();
    let trimmed = words.trim_end_matches('#');
    let words = if trimmed.is_empty() || trimmed.ends_with(' ') { trimmed.trim_end() } else { words };
    Some((level.min(4) as u8, words.to_string()))
}

/// A quote's line: what stands after its `>` and the one space after that.
fn quote_line(line: &str) -> Option<&str> {
    let rest = unindented(line)?.strip_prefix('>')?;
    Some(rest.strip_prefix(' ').unwrap_or(rest))
}

/// A list item's marker: `-`, `*` or `+`, or a number and `.` or `)`.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Marker {
    /// The bullet, or the character after the number.
    mark: char,
    ordered: bool,
    /// Where the item's words begin.
    width: usize,
    /// The number, for an ordered item.
    number: u64,
}

fn marker_of(line: &str) -> Option<Marker> {
    let rest = unindented(line)?;
    let indent = line.len() - rest.len();
    if thematic(rest) {
        return None;
    }
    let digits = rest.chars().take_while(char::is_ascii_digit).count();
    let (mark, ordered, after, number) = match rest.chars().next()? {
        bullet @ ('-' | '*' | '+') => (bullet, false, 1, 0),
        _ if (1..=9).contains(&digits) => {
            let mark = rest[digits..].chars().next().filter(|mark| *mark == '.' || *mark == ')')?;
            (mark, true, digits + 1, rest[..digits].parse().unwrap_or(1))
        }
        _ => return None,
    };
    let words = &rest[after..];
    if !(words.is_empty() || words.starts_with(' ')) {
        return None;
    }
    let gap = words.chars().take_while(|one| *one == ' ').count().clamp(1, 4);
    Some(Marker { mark, ordered, width: indent + after + gap, number })
}

/// `---`, `***` or `___`, spaces between allowed: a rule, which is no list item.
fn thematic(rest: &str) -> bool {
    let marks: Vec<char> = rest.chars().filter(|one| !one.is_whitespace()).collect();
    marks.len() >= 3 && matches!(marks[0], '-' | '*' | '_') && marks.iter().all(|one| *one == marks[0])
}

/// Whether a line opens a block of its own, and so ends a paragraph or a lazy line. An ordered list does only from 1.
fn opens_block(lines: &[&str], at: usize) -> bool {
    let line = lines[at];
    fence_of(line).is_some()
        || heading_of(line).is_some()
        || quote_line(line).is_some()
        || marker_of(line).is_some_and(|marker| !marker.ordered || marker.number == 1)
        || table_starts(lines, at)
}

fn code_at(lines: &[&str], start: usize, fence: Fence<'_>) -> (BlockBody, usize) {
    let indent = lines[start].len() - lines[start].trim_start_matches(' ').len();
    let mut body = Vec::new();
    let mut at = start + 1;
    while at < lines.len() {
        let line = lines[at];
        let closing = unindented(line).is_some_and(|rest| {
            let run = rest.chars().take_while(|one| *one == fence.mark).count();
            run >= fence.length && rest[run..].trim().is_empty()
        });
        if closing {
            at += 1;
            break;
        }
        // An opening fence's indent is taken off each line, as far as it goes.
        let cut = line.len() - line.trim_start_matches(' ').len();
        body.push(&line[cut.min(indent)..]);
        at += 1;
    }
    let lang = (!fence.lang.is_empty()).then(|| fence.lang.to_string());
    (BlockBody::Code { text: body.join("\n"), lang, run: false }, at)
}

fn quote_at(lines: &[&str], start: usize) -> (BlockBody, usize) {
    let mut said: Vec<String> = Vec::new();
    let mut at = start;
    while at < lines.len() {
        let line = lines[at];
        match quote_line(line) {
            Some(rest) => said.push(rest.to_string()),
            // A lazy line goes on the paragraph above it.
            None if !line.trim().is_empty() && said.last().is_some_and(|last| !last.trim().is_empty()) && !opens_block(lines, at) => said.push(line.trim().to_string()),
            None => break,
        }
        at += 1;
    }
    while said.last().is_some_and(|last| last.trim().is_empty()) {
        said.pop();
    }
    if let Some((title, first)) = said.first().and_then(|first| titled(first)) {
        let text = std::iter::once(first).chain(said[1..].iter().cloned()).collect::<Vec<_>>().join("\n");
        return (BlockBody::Callout { text: text.trim_matches('\n').to_string(), title: Some(title) }, at);
    }
    // Whom it is from: a last paragraph of one line after a dash.
    let cite = match said.as_slice() {
        [.., blank, last] if said.len() > 2 && blank.trim().is_empty() => ["\u{2014} ", "-- ", "\u{2015} "].iter().find_map(|dash| last.trim().strip_prefix(dash)).map(str::trim).filter(|cite| !cite.is_empty()).map(str::to_string),
        _ => None,
    };
    if cite.is_some() {
        said.truncate(said.len() - 2);
    }
    (BlockBody::Quote { text: said.join("\n"), cite }, at)
}

/// A first line that opens with strong words: the callout's title, and the words after it.
fn titled(first: &str) -> Option<(String, String)> {
    let rest = first.strip_prefix("**")?;
    let close = rest.find("**")?;
    let title = rest[..close].trim();
    let after = &rest[close + 2..];
    if title.is_empty() || !(after.is_empty() || after.starts_with(' ')) {
        return None;
    }
    Some((title.to_string(), after.trim_start().to_string()))
}

fn list_at(lines: &[&str], start: usize, first: Marker) -> (BlockBody, usize) {
    let same = |marker: &Marker| marker.ordered == first.ordered && marker.mark == first.mark;
    let mut items: Vec<Vec<String>> = Vec::new();
    let mut width = first.width;
    let mut at = start;
    while at < lines.len() {
        let line = lines[at];
        let indent = line.len() - line.trim_start_matches(' ').len();
        if line.trim().is_empty() {
            // A blank line goes on where the list does: under the item, or to its next item.
            let next = (at + 1..lines.len()).find(|ahead| !lines[*ahead].trim().is_empty());
            let goes_on = next.is_some_and(|ahead| {
                let line = lines[ahead];
                let indent = line.len() - line.trim_start_matches(' ').len();
                indent >= width || marker_of(line).is_some_and(|marker| same(&marker) && indent < width)
            });
            if !goes_on || items.is_empty() {
                break;
            }
            if let Some(item) = items.last_mut() {
                item.push(String::new());
            }
            at += 1;
            continue;
        }
        match marker_of(line).filter(|_| indent < width || items.is_empty()) {
            Some(marker) if same(&marker) => {
                width = marker.width;
                items.push(vec![line.get(marker.width..).unwrap_or_default().to_string()]);
            }
            Some(_) => break,
            None if indent >= width => {
                if let Some(item) = items.last_mut() {
                    item.push(line[width..].to_string());
                }
            }
            None => {
                let lazy = items.last().and_then(|item| item.last()).is_some_and(|last| !last.trim().is_empty()) && !opens_block(lines, at);
                if !lazy {
                    break;
                }
                if let Some(item) = items.last_mut() {
                    item.push(line.trim().to_string());
                }
            }
        }
        at += 1;
    }
    let items = items.into_iter().map(|item| item.join("\n").trim_matches('\n').to_string()).collect();
    (BlockBody::List { items, ordered: first.ordered }, at)
}

/// A table's cells, the edge pipes dropped and an escaped pipe read as one.
fn cells_of(line: &str) -> Vec<String> {
    let line = line.trim();
    let line = line.strip_prefix('|').unwrap_or(line);
    let line = match line.strip_suffix('|') {
        Some(rest) if !rest.ends_with('\\') => rest,
        _ => line,
    };
    let mut cells = vec![String::new()];
    let mut chars = line.chars().peekable();
    while let Some(one) = chars.next() {
        let one = match one {
            '\\' if chars.peek() == Some(&'|') => chars.next().unwrap_or('|'),
            '|' => {
                cells.push(String::new());
                continue;
            }
            other => other,
        };
        if let Some(cell) = cells.last_mut() {
            cell.push(one);
        }
    }
    cells.into_iter().map(|cell| cell.trim().to_string()).collect()
}

/// A delimiter row's cells, each read as right aligned or not. None where the line is not one.
fn delimiters(line: &str) -> Option<Vec<bool>> {
    if !line.contains('-') {
        return None;
    }
    cells_of(line)
        .iter()
        .map(|cell| {
            let inner = cell.trim_start_matches(':').trim_end_matches(':');
            (!inner.is_empty() && inner.chars().all(|one| one == '-')).then(|| cell.ends_with(':') && !cell.starts_with(':'))
        })
        .collect()
}

fn table_starts(lines: &[&str], at: usize) -> bool {
    let (Some(head), Some(rule)) = (lines.get(at), lines.get(at + 1)) else { return false };
    head.contains('|') && delimiters(rule).is_some_and(|rule| rule.len() == cells_of(head).len())
}

fn table_at(lines: &[&str], start: usize) -> (BlockBody, usize) {
    let labels = cells_of(lines[start]);
    let right = delimiters(lines[start + 1]).unwrap_or_default();
    let columns = labels
        .into_iter()
        .zip(right)
        .map(|(label, right)| match right {
            true => Column::Shaped(ColumnShape { label, kind: CellKind::Number, secondary: false }),
            false => Column::Label(label),
        })
        .collect::<Vec<_>>();
    let mut rows = Vec::new();
    let mut at = start + 2;
    while at < lines.len() && !lines[at].trim().is_empty() && lines[at].contains('|') {
        let mut cells = cells_of(lines[at]);
        // A row as wide as the head: short ones filled, the words of long ones kept in the last cell.
        if cells.len() > columns.len() {
            let rest = cells.split_off(columns.len() - 1).join(" | ");
            cells.push(rest);
        }
        cells.resize(columns.len(), String::new());
        rows.push(cells.into_iter().map(super::Cell::Text).collect());
        at += 1;
    }
    (BlockBody::Table { columns, rows, row_ids: Vec::new() }, at)
}

fn prose_at(lines: &[&str], start: usize) -> (BlockBody, usize) {
    let mut at = start + 1;
    while at < lines.len() && !lines[at].trim().is_empty() && !opens_block(lines, at) {
        at += 1;
    }
    (BlockBody::Prose { text: lines[start..at].join("\n").trim_end().to_string(), size: Default::default() }, at)
}

/// Words after a marker, each line after the first indented to stand under the first.
fn indented_under(marker: &str, words: &str) -> String {
    let pad = " ".repeat(marker.chars().count() + 1);
    words
        .split('\n')
        .enumerate()
        .map(|(at, line)| match (at, line.is_empty()) {
            (0, _) => format!("{marker} {line}"),
            (_, true) => String::new(),
            _ => format!("{pad}{line}"),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Each line after `>`, a blank line as `>` alone.
fn quoted(words: &str) -> String {
    words.split('\n').map(|line| if line.trim().is_empty() { String::from(">") } else { format!("> {line}") }).collect::<Vec<_>>().join("\n")
}

/// A cell's words on one line, a pipe escaped.
fn cell_said(words: &str) -> String {
    squeezed(words).replace('|', "\\|")
}

fn longest_run(text: &str, mark: char) -> usize {
    let (mut most, mut run) = (0, 0);
    for one in text.chars() {
        run = if one == mark { run + 1 } else { 0 };
        most = most.max(run);
    }
    most
}

fn squeezed(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
