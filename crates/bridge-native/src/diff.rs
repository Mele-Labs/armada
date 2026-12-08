//! A unified diff, as Electron's `UnifiedDiff` draws it: one box per file under its path, each line
//! a `+`, `-`, context or hunk row in mono, no wrap, and line numbers only where the host asks
//! (a pull request's Files). A Job's Changes pane draws
//! it now; the thread's diffs and Reviews take the same one later.
//!
//! **The split is `drawn-patch.ts` ported as it is**, so both apps cut a long patch at the same line.

use std::borrow::Cow;
use std::cell::Cell;
use std::collections::HashMap;
use std::ops::RangeInclusive;
use std::rc::Rc;

use gpui::{div, prelude::*, px, AnyElement, App, ClipboardItem, ElementId, KeyDownEvent, Pixels, Role, SharedString, Window};
use ipc::{SettingValue, SettingsList};

use crate::labels::labelled;
use crate::look::{token, Look};
use crate::titlebar::parts::{glyph, tip};

/// The most lines drawn; the forge holds the rest.
pub const DRAWN_LINES: usize = 2000;

/// How code in a diff is drawn, as Settings › Code sets it: its text size and each line's height in pixels, and the
/// columns a tab takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Code {
    pub text_size: u32,
    pub line_height: u32,
    pub tab_width: u32,
}

impl Code {
    pub fn text(self) -> Pixels {
        px(self.text_size as f32)
    }

    /// A line never stands lower than its text.
    pub fn line(self) -> Pixels {
        px(self.line_height.max(self.text_size) as f32)
    }
}

/// Each setting's key, the values it may hold, and what ships, as `crates/config` declares them.
pub const TEXT_SIZE: (&str, RangeInclusive<u32>, u32) = ("code.textSize", 10..=18, 12);
pub const LINE_HEIGHT: (&str, RangeInclusive<u32>, u32) = ("code.lineHeight", 14..=32, 20);
pub const TAB_WIDTH: (&str, RangeInclusive<u32>, u32) = ("code.tabWidth", 1..=8, 4);

/// What ships.
pub const CODE_SHIPS: Code = Code { text_size: TEXT_SIZE.2, line_height: LINE_HEIGHT.2, tab_width: TAB_WIDTH.2 };

thread_local! {
    /// What Fleet's settings last said, read by every diff drawn on this thread.
    static CODE: Cell<Code> = const { Cell::new(CODE_SHIPS) };
}

/// How code in a diff is drawn now.
pub fn code() -> Code {
    CODE.get()
}

/// Take Settings › Code from the list as it arrives, as `dials::set` does.
pub fn set_code(list: &SettingsList) {
    CODE.set(code_in(list));
}

/// Settings › Code in `list`: a key it lacks, or holds as another kind or outside its range, keeps what ships.
pub fn code_in(list: &SettingsList) -> Code {
    let number = |(key, range, ships): (&str, RangeInclusive<u32>, u32)| {
        list.settings
            .iter()
            .find(|one| one.key == key)
            .and_then(|one| match one.value {
                SettingValue::Integer(n) => u32::try_from(n).ok(),
                _ => None,
            })
            .filter(|n| range.contains(n))
            .unwrap_or(ships)
    };
    Code { text_size: number(TEXT_SIZE), line_height: number(LINE_HEIGHT), tab_width: number(TAB_WIDTH) }
}

/// `text` with each tab out to its next stop, `width` columns apart and counted from after the line's sign, and where
/// each byte of `text` begins in it. None where the line holds no tab.
fn tabbed(text: &str, width: u32) -> Option<(String, Vec<usize>)> {
    if !text.contains('\t') {
        return None;
    }
    let width = width.max(1) as usize;
    let sign = text.chars().next().map_or(0, char::len_utf8);
    let mut out = String::with_capacity(text.len() + width * 4);
    let mut at = vec![0; text.len() + 1];
    let mut column = 0;
    for (byte, one) in text.char_indices() {
        at[byte] = out.len();
        if one == '\t' && byte >= sign {
            let room = width - column % width;
            out.extend(std::iter::repeat_n(' ', room));
            column += room;
        } else {
            out.push(one);
            if byte >= sign {
                column += 1;
            }
        }
        for inner in byte + 1..byte + one.len_utf8() {
            at[inner] = out.len();
        }
    }
    at[text.len()] = out.len();
    Some((out, at))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LineKind {
    Hunk,
    Added,
    Removed,
    Context,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DiffLine {
    pub kind: LineKind,
    pub text: String,
    /// A hunk that collides with another side's change says with whom (`collides`).
    pub collides: Option<String>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DiffFile {
    pub path: String,
    /// The mode, rename and binary lines git writes above the hunks, joined by ` · `.
    pub meta: Option<String>,
    pub lines: Vec<DiffLine>,
}

/// What one diff draws: its files, the sentence a cut patch says, or the sentence where it has none.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Drawn {
    pub files: Vec<DiffFile>,
    pub cut: Option<String>,
    pub empty: Option<String>,
}

const FILE_HEADER: &str = "diff --git ";
const META: [&str; 9] = ["new file mode ", "deleted file mode ", "old mode ", "new mode ", "rename from ", "rename to ", "copy from ", "copy to ", "Binary files "];
const UNNAMED: &str = "(the patch names no file)";
const NO_CHANGE: &str = "No lines changed in this file.";

/// A patch split into files, cut at [`DRAWN_LINES`] with `cut_said(drawn, total)`.
pub fn drawn_of(patch: &str, cut_said: impl Fn(usize, usize) -> String) -> Drawn {
    let mut files: Vec<DiffFile> = Vec::new();
    let mut in_hunk = false;
    let (mut drawn, mut total, mut cut) = (0, 0, false);
    for row in patch.split('\n') {
        if let Some(rest) = row.strip_prefix(FILE_HEADER) {
            files.push(DiffFile { path: path_of(rest).unwrap_or_else(|| UNNAMED.to_string()), meta: None, lines: Vec::new() });
            in_hunk = false;
            continue;
        }
        if !in_hunk {
            if row.starts_with("+++ ") || row.starts_with("--- ") {
                if let (Some(open), Some(named)) = (files.last_mut(), stripped(&row[4..])) {
                    open.path = named;
                }
                continue;
            }
            if let Some(open) = files.last_mut().filter(|_| META.iter().any(|prefix| row.starts_with(prefix))) {
                open.meta = Some(match open.meta.take() {
                    None => row.to_string(),
                    Some(before) => format!("{before} \u{b7} {row}"),
                });
                continue;
            }
        }
        let Some(kind) = kind_of(row) else { continue };
        if kind == LineKind::Hunk {
            in_hunk = true;
        }
        total += 1;
        if drawn >= DRAWN_LINES {
            cut = true;
            continue;
        }
        if files.is_empty() {
            files.push(DiffFile { path: UNNAMED.to_string(), meta: None, lines: Vec::new() });
        }
        if let Some(open) = files.last_mut() {
            open.lines.push(DiffLine { kind, text: row.to_string(), collides: None });
        }
        drawn += 1;
    }
    files.retain(|file| !file.lines.is_empty());
    Drawn { files, cut: cut.then(|| cut_said(drawn, total)), empty: None }
}

/// One file of a pull request, as the forge gave its patch (`fileDiffOf`). The forge's patch has no
/// `diff --git` line, so one is written for the split to name the file by; a file with no patch says
/// Fleet's sentence.
pub fn file_diff_of(path: &str, patch: Option<&str>, said: Option<&str>) -> Drawn {
    let Some(patch) = patch else {
        return Drawn { empty: Some(said.unwrap_or(NO_CHANGE).to_string()), ..Drawn::default() };
    };
    let drawn = drawn_of(&format!("diff --git a/{path} b/{path}\n{patch}"), |shown, total| {
        format!("The first {} of {} lines. Open the pull request in the browser for the rest.", grouped(shown), grouped(total))
    });
    if drawn.files.is_empty() {
        return Drawn { empty: Some(NO_CHANGE.to_string()), ..Drawn::default() };
    }
    drawn
}

/// A file read whole, as one hunk of a patch: every line added where the file is new, else every line kept.
/// Empty for an empty file.
pub fn whole_patch(text: &str, added: bool) -> String {
    if text.is_empty() {
        return String::new();
    }
    let rows: Vec<&str> = text.strip_suffix('\n').unwrap_or(text).split('\n').collect();
    let count = rows.len();
    let (head, sign) = if added { (format!("@@ -0,0 +1,{count} @@"), '+') } else { (format!("@@ -1,{count} +1,{count} @@"), ' ') };
    let mut patch = String::with_capacity(text.len() + count + head.len() + 1);
    patch.push_str(&head);
    for row in rows {
        patch.push('\n');
        patch.push(sign);
        patch.push_str(row);
    }
    patch
}

fn kind_of(row: &str) -> Option<LineKind> {
    if row.starts_with("@@") {
        Some(LineKind::Hunk)
    } else if row.starts_with('+') {
        Some(LineKind::Added)
    } else if row.starts_with('-') {
        Some(LineKind::Removed)
    } else if row.starts_with(' ') || row.starts_with('\\') {
        Some(LineKind::Context)
    } else {
        None
    }
}

fn path_of(rest: &str) -> Option<String> {
    let half = rest.len() / 2;
    if rest.is_char_boundary(half) && rest.as_bytes().get(half) == Some(&b' ') {
        return stripped(&rest[half + 1..]);
    }
    rest.find(" b/").and_then(|cut| stripped(&rest[cut + 1..]))
}

fn stripped(value: &str) -> Option<String> {
    let path = value.trim();
    if path.is_empty() || path == "/dev/null" {
        return None;
    }
    Some(path.strip_prefix("a/").or_else(|| path.strip_prefix("b/")).unwrap_or(path).to_string())
}

/// A count with its thousands marked, as `toLocaleString` writes it.
fn grouped(count: usize) -> String {
    let digits = count.to_string();
    let mut out = String::new();
    for (ix, digit) in digits.chars().enumerate() {
        if ix > 0 && (digits.len() - ix) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

fn mono(look: &Look) -> SharedString {
    look.font_stack(token::FONT_MONO).into_iter().next().unwrap_or_default()
}

/// The press each changed line's gutter makes (`onLine`): the words on its tip, each line's own name,
/// and the press with whether Shift was held.
#[derive(Clone)]
pub struct Gutter {
    pub label: SharedString,
    pub name: Option<Rc<dyn Fn(usize) -> String>>,
    pub press: Rc<dyn Fn(usize, bool, &mut Window, &mut App)>,
}

/// What a host puts on a file's lines beside the diff: the gutter, the line picked for a note
/// (`markOf`), and what stands under a line (`under`), each by the line's place in the file.
#[derive(Default)]
pub struct Slots {
    pub gutter: Option<Gutter>,
    pub picked: Option<usize>,
    pub under: HashMap<usize, AnyElement>,
    /// Wrap long lines inside the frame, for a card too narrow to scroll sideways (a draft's excerpt).
    pub wrap: bool,
    /// Each line's coloured code, by its place in the file; a line with none is drawn plain.
    pub hues: Vec<Option<crate::syntax::Pieces>>,
    /// Lines a press elsewhere landed on, such as a review finding's range, tinted in the accent.
    pub marked: Option<Marked>,
    /// Draw only the lines near the view, for a diff too long to build whole each frame.
    pub lazy: Option<Lazy>,
    /// What a search found in the lines, marked in them.
    pub found: Option<Found>,
    /// How the code is drawn, where it is not as Settings › Code says: the setting's own preview.
    pub code: Option<Code>,
    /// Runs of lines a review thread is on, each outlined whole in the accent, by their places in the file.
    pub outlined: Vec<Outline>,
    /// Each line's numbers from [`numbers`], drawn in two columns before the sign; none, no columns.
    pub numbers: Vec<(Option<u64>, Option<u64>)>,
}

/// One figure of a monospaced face, as a share of its size.
const FIGURE: f32 = 0.6;

/// Each line's number in the file as it was and as it is, by its place in the file: an added line has no
/// old number, a removed one no new number, and a hunk's head and git's `\` lines neither.
pub fn numbers(lines: &[DiffLine]) -> Vec<(Option<u64>, Option<u64>)> {
    let (mut old, mut new) = (0u64, 0u64);
    lines
        .iter()
        .map(|line| match line.kind {
            LineKind::Hunk => {
                if let Some((from, to)) = hunk_starts(&line.text) {
                    (old, new) = (from, to);
                }
                (None, None)
            }
            LineKind::Context if line.text.starts_with('\\') => (None, None),
            LineKind::Removed => {
                old += 1;
                (Some(old), None)
            }
            LineKind::Added => {
                new += 1;
                (None, Some(new))
            }
            LineKind::Context => {
                old += 1;
                new += 1;
                (Some(old), Some(new))
            }
        })
        .collect()
}

/// One number column: as wide as the file's largest number, with room either side.
fn number_width(numbers: &[(Option<u64>, Option<u64>)], drawn_as: Code, look: &Look) -> Pixels {
    let most = numbers.iter().flat_map(|(old, new)| [*old, *new]).flatten().max().unwrap_or(0);
    let figures = most.max(1).ilog10() + 1;
    drawn_as.text() * (FIGURE * figures as f32) + look.length(token::SPACE_2) * 2.
}

/// How far what stands under a line starts in from its own margin to stand past both number columns.
pub fn past_numbers(numbers: &[(Option<u64>, Option<u64>)], look: &Look) -> Pixels {
    (number_width(numbers, code(), look) * 2. - look.length(token::SPACE_3)).max(px(0.))
}

/// A run of lines outlined as one: from `first` to `last`, by their places in the file, and the name the first carries.
pub struct Outline {
    pub first: usize,
    pub last: usize,
    pub name: SharedString,
}

/// A search's matches in a file's lines: each line's, as byte ranges of its text sign and all, the current
/// one's line and place among that line's, the two fills, and what is told where the current line is drawn.
pub struct Found {
    pub lines: HashMap<usize, Vec<std::ops::Range<usize>>>,
    pub current: Option<(usize, usize)>,
    pub fills: (gpui::Hsla, gpui::Hsla),
    pub drawn: Rc<dyn Fn(gpui::Bounds<gpui::Pixels>, &mut Window)>,
}

impl Found {
    /// The marks on line `at`, the current match in the stronger fill.
    fn marks(&self, at: usize) -> Vec<(std::ops::Range<usize>, gpui::HighlightStyle)> {
        let (all, now) = self.fills;
        self.lines
            .get(&at)
            .map(|ranges| {
                ranges.iter().enumerate().map(|(nth, range)| (range.clone(), gpui::HighlightStyle { background_color: Some(if self.current == Some((at, nth)) { now } else { all }), ..Default::default() })).collect()
            })
            .unwrap_or_default()
    }
}

/// The lines a lazy diff stands in at a time: each run of them is drawn whole or as a blank as high.
pub const CHUNK: usize = 32;

/// How a host draws a long diff in runs of [`CHUNK`] lines: `live` says whether run `n` is drawn, and `placed`
/// hears where every run stood as the frame was laid out and which were drawn, so it can draw the next frame
/// with the runs near the view, and ask for one where a blank came into it.
pub struct Lazy {
    pub live: Rc<dyn Fn(usize) -> bool>,
    pub placed: Rc<dyn Fn(&[gpui::Bounds<gpui::Pixels>], &[bool], &mut Window, &mut App)>,
}

/// The lines a host marks, by their place in the file, the name the first of them carries, and what is told
/// where the first is drawn, so the host can bring it into view.
pub struct Marked {
    pub lines: Vec<usize>,
    pub name: SharedString,
    pub drawn: Rc<dyn Fn(gpui::Bounds<gpui::Pixels>, &mut Window)>,
}

/// A file's lines alone, with no path above them: what a pull request's Files section and a thread's
/// excerpt draw under their own heads.
pub fn lines(id: impl Into<SharedString>, lines: &[DiffLine], look: &Look) -> AnyElement {
    lines_with(id, lines, look, Slots::default())
}

/// A file's lines with what the host puts on them (`UnifiedDiff`'s `onLine`, `markOf` and `under`). The
/// gutter is a button over the line's start that shows while the pointer is on the line or the key is
/// on it (`.armada-diff__gutter`), so Tab reaches each one and Enter or Space presses it.
pub fn lines_with(id: impl Into<SharedString>, lines: &[DiffLine], look: &Look, mut slots: Slots) -> AnyElement {
    let id: SharedString = id.into();
    let wrap = slots.wrap;
    let drawn_as = *slots.code.get_or_insert_with(code);
    let columns = (!slots.numbers.is_empty()).then(|| number_width(&slots.numbers, drawn_as, look));
    let column = div().flex().flex_col().min_w_full().when(wrap, |rows| rows.w_full());
    let column = match slots.lazy.take() {
        None => {
            let rows: Vec<AnyElement> = lines.iter().enumerate().map(|(at, line)| row_of(&id, at, line, columns, look, &mut slots)).collect();
            column.children(rows)
        }
        Some(lazy) => {
            // A blank stands as high as its rows would: each line one line high, a hunk's head padded above and below.
            let (line_high, hunk_pad) = (drawn_as.line(), look.length(token::SPACE_1) * 2.);
            let (mut chunks, mut drawn): (Vec<AnyElement>, Vec<bool>) = (Vec::new(), Vec::new());
            for (n, part) in lines.chunks(CHUNK).enumerate() {
                let first = n * CHUNK;
                // What stands under a line, the picked line and the marked ones are drawn wherever they are.
                let held = (first..first + part.len()).any(|at| {
                    slots.picked == Some(at)
                        || slots.under.contains_key(&at)
                        || slots.marked.as_ref().is_some_and(|marked| marked.lines.contains(&at))
                        || slots.found.as_ref().and_then(|found| found.current).is_some_and(|(line, _)| line == at)
                });
                let live = held || (lazy.live)(n);
                drawn.push(live);
                chunks.push(if live {
                    let rows: Vec<AnyElement> = part.iter().enumerate().map(|(ix, line)| row_of(&id, first + ix, line, columns, look, &mut slots)).collect();
                    div().flex().flex_col().children(rows).into_any_element()
                } else {
                    let hunks = part.iter().filter(|line| line.kind == LineKind::Hunk).count();
                    div().h(line_high * part.len() as f32 + hunk_pad * hunks as f32).into_any_element()
                });
            }
            let placed = lazy.placed;
            column.children(chunks).on_children_prepainted(move |bounds, window, cx| placed(&bounds, &drawn, window, cx))
        }
    };
    div()
        .id(ElementId::Name(id.into()))
        .min_w_0()
        .when(!wrap, |frame| frame.overflow_x_scroll())
        .bg(look.color(token::BG_BASE))
        .font_family(mono(look))
        .text_size(drawn_as.text())
        .line_height(drawn_as.line())
        .child(column)
        .into_any_element()
}

/// One line of a diff, with what the host put on it.
fn row_of(id: &SharedString, at: usize, line: &DiffLine, columns: Option<Pixels>, look: &Look, slots: &mut Slots) -> AnyElement {
    let accent = look.color(token::ACCENT);
    let ring = look.color(token::ACCENT);
    let collides = look.color(token::STATUS_AWAITING_REVIEW);
    let wrap = slots.wrap;
    let (ground, ink) = match line.kind {
        LineKind::Added => (Some(token::DIFF_ADD_BG), token::DIFF_ADD_FG),
        LineKind::Removed => (Some(token::DIFF_DEL_BG), token::DIFF_DEL_FG),
        LineKind::Hunk => (Some(token::BG_RAISED), token::FG_SUBTLE),
        LineKind::Context => (None, token::DIFF_CONTEXT),
    };
    let picked = slots.picked == Some(at);
    let drawn_as = slots.code.unwrap_or_else(code);
    let group: SharedString = format!("{id}:line:{at}").into();
    let gutter = slots.gutter.as_ref().filter(|_| line.kind != LineKind::Hunk).map(|gutter| {
        let name = gutter.name.as_ref().map_or_else(|| gutter.label.to_string(), |name| name(at));
        let (press, keyed) = (gutter.press.clone(), gutter.press.clone());
        labelled(
            div()
                .id(ElementId::Name(format!("{id}:gutter:{at}").into()))
                .absolute()
                .left_0()
                .top_0()
                .w(look.length(token::SPACE_4))
                .h(drawn_as.line())
                .flex()
                .items_center()
                .justify_center()
                .rounded(look.length(token::RADIUS_SM))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(gpui::transparent_black())
                .bg(accent)
                .cursor_pointer()
                .when(!picked, |button| button.opacity(0.).group_hover(group.clone(), |style| style.opacity(1.)))
                .focusable()
                .tab_stop(true)
                .focus_visible(move |style| style.opacity(1.).border_color(ring))
                .tooltip(tip(gutter.label.clone()))
                .child(glyph("message-square", px(12.), look.color(token::TEXT_ON_ACCENT)))
                .on_click(move |event, window, cx| {
                    cx.stop_propagation();
                    press(at, event.modifiers().shift, window, cx);
                })
                .on_key_down(move |event: &KeyDownEvent, window, cx| {
                    if matches!(event.keystroke.key.as_str(), "enter" | "space") && !event.keystroke.modifiers.modified() {
                        cx.stop_propagation();
                        keyed(at, false, window, cx);
                    }
                }),
            Role::Button,
            name,
        )
    });
    let swords = line.collides.clone().map(|said| {
        labelled(
            div()
                .id(ElementId::Name(format!("{id}:collides:{at}").into()))
                .absolute()
                .top_0()
                .bottom_0()
                .right(look.length(token::SPACE_2))
                .flex()
                .items_center()
                .tooltip(tip(said.clone()))
                .child(glyph("swords", px(12.), collides)),
            Role::Image,
            said,
        )
    });
    let marked = slots.marked.as_ref().is_some_and(|marked| marked.lines.contains(&at));
    let first_marked = slots.marked.as_ref().filter(|marked| marked.lines.first() == Some(&at));
    let found = slots.found.as_ref().map(|found| found.marks(at)).unwrap_or_default();
    let found_here = slots.found.as_ref().filter(|found| found.current.is_some_and(|(line, _)| line == at)).map(|found| found.drawn.clone());
    // A thread's lines are one box: a hairline round the run, its top on the first line and its foot on the last.
    let outline = slots.outlined.iter().find(|run| (run.first..=run.last).contains(&at));
    let outlined_from = outline.filter(|run| run.first == at).map(|run| run.name.clone());
    let ring_box = outline.map(|run| {
        let (edge, radius) = (look.length(token::BORDER_WIDTH), look.length(token::RADIUS_SM));
        div()
            .absolute()
            .inset_0()
            .bg(accent.opacity(0.07))
            .border_color(accent)
            .border_l(edge)
            .border_r(edge)
            .when(run.first == at, |ring| ring.border_t(edge).rounded_t(radius))
            .when(run.last == at, |ring| ring.border_b(edge).rounded_b(radius))
    });
    // With number columns the ground and a thread's box take the whole row, the numbers in it.
    let (ring_box, ring_row) = if columns.is_some() { (None, ring_box) } else { (ring_box, None) };
    let text = div()
        .relative()
        .px(look.length(token::SPACE_3))
        .when(line.kind == LineKind::Hunk, |row| row.py(look.length(token::SPACE_1)))
        .when(!wrap, |row| row.whitespace_nowrap())
        .when_some(ground.filter(|_| columns.is_none()), |row, ground| row.bg(look.color(ground)))
        .text_color(if line.collides.is_some() { collides } else { look.color(ink) })
        .children((picked || marked).then(|| div().absolute().inset_0().bg(accent.opacity(0.16))))
        .children(ring_box)
        .children(first_marked.map(|marked| {
            let drawn = marked.drawn.clone();
            gpui::canvas(move |bounds, window, _| drawn(bounds, window), |_, _, _, _| {}).absolute().inset_0()
        }))
        .children(found_here.map(|drawn| gpui::canvas(move |bounds, window, _| drawn(bounds, window), |_, _, _, _| {}).absolute().inset_0()))
        .children(picked.then(|| div().absolute().left_0().top_0().bottom_0().w(look.length(token::SPACE_1)).bg(accent)))
        .when(line.collides.is_some(), |row| row.child(div().absolute().left_0().top_0().bottom_0().w(px(2.)).bg(collides)))
        .child(code_of(line, slots.hues.get(at).cloned().flatten(), &found, wrap, drawn_as.tab_width, look))
        .children(gutter)
        .children(swords);
    let under = slots.under.remove(&at).map(|under| {
        div()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_2))
            .my(look.length(token::SPACE_2))
            .mx(look.length(token::SPACE_3))
            .whitespace_normal()
            .font_family(look.font_stack(token::FONT_SANS).into_iter().next().unwrap_or_default())
            .text_size(look.length(token::TEXT_XS))
            .line_height(look.length(token::LEADING_XS))
            .text_color(look.color(token::FG_DEFAULT))
            .child(under)
    });
    let text = match columns {
        None => text,
        Some(width) => {
            let (old, new) = slots.numbers.get(at).copied().unwrap_or_default();
            let figures = look.color(if outline.is_some() { token::FG_DEFAULT } else { token::FG_SUBTLE });
            let column = |number: Option<u64>| div().flex_none().w(width).px(look.length(token::SPACE_2)).flex().justify_end().text_color(figures).children(number.map(|number| SharedString::from(number.to_string())));
            div()
                .relative()
                .flex()
                .when(!wrap, |row| row.whitespace_nowrap())
                .when_some(ground, |row, ground| row.bg(look.color(ground)))
                .children(ring_row)
                .child(column(old))
                .child(column(new))
                .child(text.flex_1().when(wrap, |text| text.min_w_0()))
        }
    };
    let row = div().group(group).relative().flex().flex_col().child(text).children(under);
    match (first_marked, outlined_from) {
        (Some(marked), _) => labelled(row.id(ElementId::Name(format!("{id}:marked").into())), Role::Group, marked.name.clone()).into_any_element(),
        (None, Some(name)) => labelled(row.id(ElementId::Name(format!("{id}:outlined:{at}").into())), Role::Group, name).into_any_element(),
        (None, None) => row.into_any_element(),
    }
}

/// A line's words: its sign in a column of its own when the code is coloured or wraps, so a wrapped
/// line breaks in its code and never between the sign and the indent. A tab goes out to its stop, `tab` columns apart.
fn code_of(line: &DiffLine, pieces: Option<crate::syntax::Pieces>, found: &[(std::ops::Range<usize>, gpui::HighlightStyle)], wrap: bool, tab: u32, look: &Look) -> gpui::Div {
    // A colliding line keeps its one warning hue.
    let pieces = pieces.filter(|_| line.collides.is_none() && line.kind != LineKind::Hunk);
    // Marks and hues are ranges of the line as written, so they move with the room the tabs take.
    let (text, found, pieces): (Cow<str>, Cow<[(std::ops::Range<usize>, gpui::HighlightStyle)]>, _) = match tabbed(&line.text, tab).filter(|_| line.kind != LineKind::Hunk) {
        None => (Cow::Borrowed(line.text.as_str()), Cow::Borrowed(found), pieces),
        Some((text, at)) => {
            let skip = line.text.chars().next().map_or(0, char::len_utf8);
            let moved = |range: &std::ops::Range<usize>, by: usize| at[(range.start + by).min(line.text.len())] - by..at[(range.end + by).min(line.text.len())] - by;
            let found: Vec<_> = found.iter().map(|(range, style)| (moved(range, 0), *style)).collect();
            let pieces: Option<crate::syntax::Pieces> = pieces.map(|pieces| pieces.iter().map(|(range, hue)| (moved(range, skip), *hue)).collect());
            (Cow::Owned(text), Cow::Owned(found), pieces)
        }
    };
    let found: &[(std::ops::Range<usize>, gpui::HighlightStyle)] = &found;
    if line.kind == LineKind::Hunk || text.is_empty() || !(wrap || pieces.is_some() || !found.is_empty()) {
        let words = div().relative().min_w_0();
        return if found.is_empty() { words.child(SharedString::from(text.into_owned())) } else { words.child(gpui::StyledText::new(text.into_owned()).with_highlights(found.to_vec())) };
    }
    let (sign, code) = text.split_at(text.chars().next().map_or(0, char::len_utf8));
    // A search's marks are ranges of the whole line; the code's start where the sign ends.
    let skip = sign.len();
    let found: Vec<(std::ops::Range<usize>, gpui::HighlightStyle)> = found.iter().filter(|(range, _)| range.end > skip).map(|(range, style)| (range.start.max(skip) - skip..range.end - skip, *style)).collect();
    let code: AnyElement = match pieces {
        Some(pieces) => {
            // Plain code reads as the row's text; the sign alone keeps the added or removed hue.
            let plain = if line.kind == LineKind::Context { token::DIFF_CONTEXT } else { token::FG_DEFAULT };
            let runs = pieces
                .iter()
                .filter(|(range, _)| range.end <= code.len())
                .map(|(range, hue)| (range.clone(), gpui::HighlightStyle { color: Some(look.color(hue.token())), ..Default::default() }))
                .collect::<Vec<_>>();
            let runs: Vec<_> = gpui::combine_highlights(runs, found).collect();
            div().text_color(look.color(plain)).child(gpui::StyledText::new(code.to_string()).with_highlights(runs)).into_any_element()
        }
        None if !found.is_empty() => gpui::StyledText::new(code.to_string()).with_highlights(found).into_any_element(),
        None => SharedString::from(code.to_string()).into_any_element(),
    };
    div()
        .relative()
        .flex()
        .child(div().flex_none().child(SharedString::from(sign.to_string())))
        .child(div().when(wrap, |code| code.flex_1().min_w_0()).when(!wrap, |code| code.flex_none()).child(code))
}

/// The lines a review thread is about: up to four, ending at its line on its side, under their hunk's
/// head (`excerptOf`). None where the patch does not reach the line.
pub fn excerpt(patch: &str, line: u64, left: bool) -> Option<Vec<DiffLine>> {
    let (mut old, mut new) = (0u64, 0u64);
    let mut hunk: Option<DiffLine> = None;
    let mut run: Vec<DiffLine> = Vec::new();
    for row in patch.split('\n') {
        let Some(kind) = kind_of(row) else { continue };
        if kind == LineKind::Hunk {
            let (from, to) = hunk_starts(row)?;
            (old, new) = (from, to);
            hunk = Some(DiffLine { kind, text: row.to_string(), collides: None });
            run.clear();
            continue;
        }
        let at = match kind {
            LineKind::Added => {
                new += 1;
                (!left).then_some(new)
            }
            LineKind::Removed => {
                old += 1;
                left.then_some(old)
            }
            _ => {
                old += 1;
                new += 1;
                Some(if left { old } else { new })
            }
        };
        run.push(DiffLine { kind, text: row.to_string(), collides: None });
        if at == Some(line) {
            let from = run.len().saturating_sub(4);
            return Some(hunk.into_iter().chain(run.drain(from..)).collect());
        }
    }
    None
}

/// Each line's number as the forge names it, and whether it is on the removed side, by its place in the
/// file (`counted` and `placeOfLine`, `pr-review/patch.ts`): a line with a number in the new file is on
/// the right, a removed line on the left. A hunk's head and git's `\` lines have none.
pub fn places(lines: &[DiffLine]) -> Vec<Option<(u64, bool)>> {
    let (mut old, mut new) = (0u64, 0u64);
    lines
        .iter()
        .map(|line| match line.kind {
            LineKind::Hunk => {
                if let Some((from, to)) = hunk_starts(&line.text) {
                    (old, new) = (from, to);
                }
                None
            }
            LineKind::Context if line.text.starts_with('\\') => None,
            LineKind::Removed => {
                old += 1;
                Some((old, true))
            }
            LineKind::Added => {
                new += 1;
                Some((new, false))
            }
            LineKind::Context => {
                old += 1;
                new += 1;
                Some((new, false))
            }
        })
        .collect()
}

/// The lines of the file as it was that a hunk header changes, as `[from, to)`; a count of nought is a
/// point (`rangeOf`).
fn range_of(header: &str) -> Option<(u64, u64)> {
    let old = header.strip_prefix("@@ -")?.split(' ').next()?;
    let mut parts = old.split(',');
    let from = parts.next()?.parse::<u64>().ok()?;
    let count = match parts.next() {
        None => 1,
        Some(count) => count.parse::<u64>().ok()?,
    };
    Some((from, from + count.max(1)))
}

/// Each hunk of `file` that changes lines a hunk of `other` changes says it collides, in `said`
/// (`markCollisions`). Both patches run from where the two sides split, so their old-side ranges count
/// the same file's lines.
pub fn mark_collisions(file: &mut Drawn, other: &Drawn, said: &str) {
    let theirs: Vec<(u64, u64)> = other.files.iter().flat_map(|one| one.lines.iter()).filter(|line| line.kind == LineKind::Hunk).filter_map(|line| range_of(&line.text)).collect();
    for line in file.files.iter_mut().flat_map(|one| one.lines.iter_mut()).filter(|line| line.kind == LineKind::Hunk) {
        if range_of(&line.text).is_some_and(|(a0, a1)| theirs.iter().any(|&(b0, b1)| a0 < b1 && b0 < a1)) {
            line.collides = Some(said.to_string());
        }
    }
}

/// `@@ -a,b +c,d @@` → the line before each side's first, so the first row counts as `a` and `c`.
fn hunk_starts(row: &str) -> Option<(u64, u64)> {
    let mut parts = row.split_whitespace().skip(1);
    let start = |part: &str| part.get(1..)?.split(',').next()?.parse::<u64>().ok();
    let old = start(parts.next()?)?;
    let new = start(parts.next()?)?;
    Some((old.saturating_sub(1), new.saturating_sub(1)))
}

/// The diff drawn: the cut first, then each file, or the empty sentence alone. `id` keeps each file's
/// sideways scroll apart from another diff's.
pub fn unified(id: impl Into<SharedString>, drawn: &Drawn, look: &Look) -> AnyElement {
    let id: SharedString = id.into();
    if drawn.files.is_empty() {
        return match &drawn.empty {
            None => div().into_any_element(),
            Some(said) => labelled(
                div().id(ElementId::Name(format!("{id}:empty").into()))
                    .p(look.length(token::SPACE_4))
                    .rounded(look.length(token::RADIUS_MD))
                    .bg(look.color(token::BG_SUNKEN))
                    .text_size(look.length(token::TEXT_XS))
                    .line_height(look.length(token::LEADING_XS))
                    .text_color(look.color(token::FG_MUTED))
                    .child(SharedString::from(said.clone())),
                Role::Note,
                said.clone(),
            )
            .into_any_element(),
        };
    }
    let font = mono(look);
    let cut = drawn.cut.clone().map(|said| {
        labelled(
            div().id(ElementId::Name(format!("{id}:cut").into()))
                .p(look.length(token::SPACE_3))
                .rounded(look.length(token::RADIUS_MD))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::STATUS_COMPLETED_FAILED))
                .bg(look.color(token::STATUS_COMPLETED_FAILED_BG))
                .text_size(look.length(token::TEXT_XS))
                .line_height(look.length(token::LEADING_XS))
                .text_color(look.color(token::FG_DEFAULT))
                .child(SharedString::from(said.clone())),
            Role::Note,
            said,
        )
    });
    let files = drawn.files.iter().enumerate().map(|(ix, file)| {
        let path = file.path.clone();
        let accent = look.color(token::ACCENT);
        let head = div()
            .flex()
            .items_baseline()
            .gap(look.length(token::SPACE_3))
            .min_w_0()
            .px(look.length(token::SPACE_3))
            .py(look.length(token::SPACE_2))
            .bg(look.color(token::BG_RAISED))
            .border_b(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .child(
                div()
                    .id(ElementId::Name(format!("{id}:path:{ix}").into()))
                    .min_w_0()
                    .truncate()
                    .font_family(font.clone())
                    .text_size(look.length(token::TEXT_XS))
                    .line_height(look.length(token::LEADING_XS))
                    .text_color(look.color(token::FG_DEFAULT))
                    .cursor_pointer()
                    .hover(move |style| style.text_color(accent))
                    .on_click(move |_, _, cx: &mut App| cx.write_to_clipboard(ClipboardItem::new_string(path.clone())))
                    .child(SharedString::from(file.path.clone())),
            )
            .children(file.meta.clone().map(|meta| {
                div()
                    .flex_none()
                    .whitespace_nowrap()
                    .font_family(font.clone())
                    .text_size(look.length(token::TEXT_2XS))
                    .line_height(look.length(token::LEADING_2XS))
                    .text_color(look.color(token::FG_MUTED))
                    .child(SharedString::from(meta))
            }));
        labelled(
            div().id(ElementId::Name(format!("{id}:file:{ix}").into()))
                .flex()
                .flex_col()
                .min_w_0()
                .rounded(look.length(token::RADIUS_SM))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .overflow_hidden()
                .child(head)
                .child(lines(format!("{id}:lines:{ix}"), &file.lines, look)),
            Role::Group,
            file.path.clone(),
        )
    });
    div()
        .flex()
        .flex_col()
        .gap(look.length(token::SPACE_3))
        .min_w_0()
        .p(look.length(token::SPACE_2))
        .rounded(look.length(token::RADIUS_MD))
        .bg(look.color(token::BG_SUNKEN))
        .children(cut)
        .children(files)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tab_goes_out_to_its_next_stop_counted_after_the_sign_and_the_marks_move_with_it() {
        assert_eq!(tabbed("+no tabs", 4), None);
        let (text, at) = tabbed("+\tab\tc", 4).expect("the line holds tabs");
        assert_eq!(text, "+    ab  c");
        assert_eq!((at[2], at[4], at[5]), (5, 7, 9), "a, the second tab and c land past the room the tabs take");
        assert_eq!(tabbed("-\tx", 2).map(|(text, _)| text), Some("-  x".to_string()));
    }

    #[test]
    fn code_reads_each_figure_from_the_settings_and_keeps_what_ships_outside_the_range() {
        let list = |pairs: &[(&str, i64)]| {
            let settings: Vec<String> = pairs
                .iter()
                .map(|(key, n)| format!(r#"{{"key":"{key}","group":"Appearance","section":"Code","title":"","description":"","tip":null,"kind":{{"kind":"integer","min":0,"max":99,"unit":"px"}},"default":0,"value":{n},"saved":null,"applies":"live","pending_restart":false,"overridden_by_env":null}}"#))
                .collect();
            ipc::decode::<SettingsList>("settings", format!(r#"{{"path":"","refused":null,"settings":[{}]}}"#, settings.join(",")).as_bytes()).expect("a settings list")
        };
        assert_eq!(code_in(&list(&[])), CODE_SHIPS);
        assert_eq!(code_in(&list(&[("code.textSize", 14), ("code.lineHeight", 24), ("code.tabWidth", 2)])), Code { text_size: 14, line_height: 24, tab_width: 2 });
        assert_eq!(code_in(&list(&[("code.lineHeight", 99)])).line_height, 20, "outside the range, what ships");
        assert_eq!(Code { text_size: 16, line_height: 14, tab_width: 4 }.line(), px(16.), "a line stands no lower than its text");
    }

    #[test]
    fn a_forge_patch_is_named_by_the_written_header() {
        let drawn = file_diff_of("src/a.rs", Some("@@ -1,2 +1,2 @@\n-old\n+new\n same"), None);
        assert_eq!(drawn.files.len(), 1);
        assert_eq!(drawn.files[0].path, "src/a.rs");
        let kinds: Vec<_> = drawn.files[0].lines.iter().map(|line| line.kind).collect();
        assert_eq!(kinds, vec![LineKind::Hunk, LineKind::Removed, LineKind::Added, LineKind::Context]);
        assert_eq!(drawn.cut, None);
    }

    #[test]
    fn each_line_is_numbered_on_the_side_it_stands_on_and_a_column_fits_the_largest() {
        let file = file_diff_of("a.rs", Some("@@ -8,3 +8,3 @@\n a\n-b\n+c\n d\n\\ No newline at end of file"), None);
        let lines = &file.files[0].lines;
        assert_eq!(numbers(lines), vec![(None, None), (Some(8), Some(8)), (Some(9), None), (None, Some(9)), (Some(10), Some(10)), (None, None)], "an added line has no old number, a removed one no new one");
        let look = Look::dark();
        let two = number_width(&[(Some(10), None)], CODE_SHIPS, &look);
        assert!(number_width(&[(Some(9), None)], CODE_SHIPS, &look) < two && two < number_width(&[(None, Some(100))], CODE_SHIPS, &look), "a column is as wide as the file's largest number");
    }

    #[test]
    fn an_excerpt_ends_at_the_threads_line_on_its_side() {
        let patch = "@@ -10,6 +10,7 @@\n a\n b\n-c\n+C\n+D\n d\n e\n f";
        let new: Vec<_> = excerpt(patch, 13, false).unwrap().into_iter().map(|line| line.text).collect();
        assert_eq!(new, vec!["@@ -10,6 +10,7 @@", " b", "-c", "+C", "+D"]);
        let old: Vec<_> = excerpt(patch, 12, true).unwrap().into_iter().map(|line| line.text).collect();
        assert_eq!(old, vec!["@@ -10,6 +10,7 @@", " a", " b", "-c"]);
        assert!(excerpt(patch, 40, false).is_none());
    }

    #[test]
    fn a_file_read_whole_is_one_hunk_of_added_or_kept_lines_numbered_at_the_head() {
        let added = file_diff_of("a.rs", Some(&whole_patch("fn a() {}\n\nfn b() {}\n", true)), None);
        let lines = &added.files[0].lines;
        assert_eq!(lines.iter().map(|line| line.text.as_str()).collect::<Vec<_>>(), vec!["@@ -0,0 +1,3 @@", "+fn a() {}", "+", "+fn b() {}"]);
        assert_eq!(places(lines), vec![None, Some((1, false)), Some((2, false)), Some((3, false))]);
        let kept = file_diff_of("a.rs", Some(&whole_patch("one\ntwo", false)), None);
        assert_eq!(kept.files[0].lines.iter().map(|line| line.kind).collect::<Vec<_>>(), vec![LineKind::Hunk, LineKind::Context, LineKind::Context]);
        assert_eq!(places(&kept.files[0].lines)[2], Some((2, false)));
        assert_eq!(whole_patch("", true), "");
    }

    #[test]
    fn no_patch_says_fleets_sentence_or_no_change() {
        assert_eq!(file_diff_of("a", None, Some("Binary file")).empty.as_deref(), Some("Binary file"));
        assert_eq!(file_diff_of("a", None, None).empty.as_deref(), Some(NO_CHANGE));
        assert_eq!(file_diff_of("a", Some(""), None).empty.as_deref(), Some(NO_CHANGE));
    }

    #[test]
    fn a_long_patch_is_cut_and_says_how_much() {
        let body: String = (0..2500).map(|n| format!("+line {n}\n")).collect();
        let drawn = file_diff_of("a", Some(&format!("@@ -0,0 +1,2500 @@\n{body}")), None);
        assert_eq!(drawn.files[0].lines.len(), DRAWN_LINES);
        assert_eq!(drawn.cut.as_deref(), Some("The first 2,000 of 2,501 lines. Open the pull request in the browser for the rest."));
    }

    #[test]
    fn mode_lines_join_as_meta_and_dev_null_keeps_the_header_path() {
        let drawn = drawn_of("diff --git a/x b/x\nnew file mode 100644\n--- /dev/null\n+++ b/x\n@@ -0,0 +1 @@\n+hi", |_, _| String::new());
        assert_eq!(drawn.files[0].path, "x");
        assert_eq!(drawn.files[0].meta.as_deref(), Some("new file mode 100644"));
    }

    #[test]
    fn counts_take_thousands_marks() {
        assert_eq!(grouped(999), "999");
        assert_eq!(grouped(2000), "2,000");
        assert_eq!(grouped(1234567), "1,234,567");
    }
}
