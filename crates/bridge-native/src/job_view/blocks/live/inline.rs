//! A piece's inline Markdown read as the words he sees: each character drawn, where it stands in the source, and the marks
//! on it. Markers, escapes and the `> ` or indent that opens a piece's later lines are not drawn, so typing, deleting and
//! ⌘B work on the drawn words and change the source only where they say.

use std::ops::Range;

/// The marks a character carries, as bits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Marks(u8);

impl Marks {
    pub const BOLD: Marks = Marks(1);
    pub const ITALIC: Marks = Marks(2);
    pub const CODE: Marks = Marks(4);
    pub const STRIKE: Marks = Marks(8);
    pub const LINK: Marks = Marks(16);

    pub fn has(self, mark: Marks) -> bool {
        self.0 & mark.0 != 0
    }

    pub fn with(self, mark: Marks) -> Marks {
        Marks(self.0 | mark.0)
    }

    pub fn without(self, mark: Marks) -> Marks {
        Marks(self.0 & !mark.0)
    }

    pub fn toggled(self, mark: Marks) -> Marks {
        Marks(self.0 ^ mark.0)
    }

    /// Each mark set, one at a time, outermost first as Markdown nests them.
    pub fn each(self) -> impl Iterator<Item = Marks> {
        [Marks::LINK, Marks::BOLD, Marks::ITALIC, Marks::STRIKE, Marks::CODE].into_iter().filter(move |mark| self.has(*mark))
    }
}

/// One drawn character.
#[derive(Clone, Debug, PartialEq)]
pub struct Ch {
    /// Where it stands in the drawn words, in bytes.
    pub at: usize,
    pub one: char,
    /// The source it is read from: an escape's two bytes, or a line break and the lead after it.
    pub src: Range<usize>,
    pub marks: Marks,
    /// The link it is in, by its place in [`Inline::spans`].
    pub link: Option<usize>,
}

/// A run of marked words: its characters, and the source it holds with its markers.
#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    pub mark: Marks,
    pub chars: Range<usize>,
    pub src: Range<usize>,
    pub url: Option<String>,
    /// An `armada://` link: drawn as one chip, stepped over and deleted whole.
    pub atom: bool,
}

/// What opens a piece's later lines in its source.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum Lead {
    /// Spaces: a paragraph's, or a list item's indent.
    #[default]
    Spaces,
    /// A quote's `>` and the space after it.
    Quote,
}

/// A piece's words as drawn, and where each stands in the source.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Inline {
    pub text: String,
    pub chars: Vec<Ch>,
    pub spans: Vec<Span>,
    /// The piece's words in the source, its block's markers left out.
    pub src: Range<usize>,
}

/// Reads `source[src]`, a piece whose later lines open with `lead`.
pub fn read(source: &str, src: Range<usize>, lead: &Lead) -> Inline {
    let mut out = Inline { src: src.clone(), ..Default::default() };
    run(source, src, Marks::default(), None, lead, &mut out);
    out
}

fn push(out: &mut Inline, one: char, src: Range<usize>, marks: Marks, link: Option<usize>) {
    out.chars.push(Ch { at: out.text.len(), one, src, marks, link });
    out.text.push(one);
}

/// Past a line's lead, from `at`, no further than `end`.
fn past_lead(source: &str, at: usize, end: usize, lead: &Lead) -> usize {
    let bytes = source.as_bytes();
    let mut at = at;
    while at < end && bytes[at] == b' ' {
        at += 1;
    }
    if *lead == Lead::Quote && at < end && bytes[at] == b'>' {
        at += 1;
        if at < end && bytes[at] == b' ' {
            at += 1;
        }
    }
    at
}

fn run_of(source: &str, at: usize, end: usize, mark: u8) -> usize {
    source.as_bytes()[at..end].iter().take_while(|one| **one == mark).count()
}

/// Where a code span opened by `ticks` backticks at `from` closes.
fn ticks_close(source: &str, from: usize, end: usize, ticks: usize) -> Option<usize> {
    let mut at = from;
    while at < end {
        if source.as_bytes()[at] == b'`' {
            let run = run_of(source, at, end, b'`');
            if run == ticks {
                return Some(at);
            }
            at += run;
        } else {
            at += 1;
        }
    }
    None
}

/// Where emphasis of `take` `mark`s opened before `from` closes: the last `take` of a run of them after words, so
/// `***` closes an inner run and its outer one in turn.
fn emphasis_close(source: &str, from: usize, end: usize, mark: u8, take: usize) -> Option<usize> {
    let bytes = source.as_bytes();
    let mut at = from;
    while at < end {
        match bytes[at] {
            b'\\' => at += 2,
            b'`' => {
                let run = run_of(source, at, end, b'`');
                at = ticks_close(source, at + run, end, run).map_or(at + run, |close| close + run);
            }
            one if one == mark => {
                let run = run_of(source, at, end, mark);
                let after_words = at > from && !bytes[at - 1].is_ascii_whitespace();
                let fits = if take == 1 { run != 2 } else { run >= 2 };
                let past = at + run;
                let word_after = mark == b'_' && past < end && bytes[past].is_ascii_alphanumeric();
                if after_words && fits && !word_after {
                    return Some(past - take);
                }
                at = past;
            }
            _ => at += 1,
        }
    }
    None
}

/// A link's `]` and its `)`, where `[` at `at` opens one.
fn link_close(source: &str, at: usize, end: usize) -> Option<(usize, usize)> {
    let bytes = source.as_bytes();
    let (mut depth, mut close, mut on) = (0usize, None, at + 1);
    while on < end {
        match bytes[on] {
            b'\\' => on += 1,
            b'[' => depth += 1,
            b']' if depth == 0 => {
                close = Some(on);
                break;
            }
            b']' => depth -= 1,
            _ => {}
        }
        on += 1;
    }
    let close = close?;
    if bytes.get(close + 1) != Some(&b'(') {
        return None;
    }
    let paren = (close + 2..end).find(|one| bytes[*one] == b')')?;
    Some((close, paren))
}

fn run(source: &str, range: Range<usize>, marks: Marks, link: Option<usize>, lead: &Lead, out: &mut Inline) {
    let bytes = source.as_bytes();
    let (mut at, end) = (range.start, range.end);
    while at < end {
        let Some(one) = source[at..].chars().next() else { break };
        let width = one.len_utf8();
        match one {
            '\\' if at + 1 < end && bytes[at + 1].is_ascii_punctuation() => {
                push(out, bytes[at + 1] as char, at..at + 2, marks, link);
                at += 2;
            }
            '\n' => {
                let past = past_lead(source, at + 1, end, lead);
                push(out, '\n', at..past, marks, link);
                at = past;
            }
            // A space kept at a line's start (`kept_spaces`).
            '&' if source[at..end].starts_with(SPACE) => {
                push(out, ' ', at..at + SPACE.len(), marks, link);
                at += SPACE.len();
            }
            '`' => {
                let ticks = run_of(source, at, end, b'`');
                match ticks_close(source, at + ticks, end, ticks).filter(|close| *close > at + ticks) {
                    Some(close) => {
                        let first = out.chars.len();
                        let inner = marks.with(Marks::CODE);
                        let mut on = at + ticks;
                        while on < close {
                            let Some(one) = source[on..].chars().next() else { break };
                            if one == '\n' {
                                let past = past_lead(source, on + 1, close, lead);
                                push(out, '\n', on..past, inner, link);
                                on = past;
                            } else {
                                push(out, one, on..on + one.len_utf8(), inner, link);
                                on += one.len_utf8();
                            }
                        }
                        out.spans.push(Span { mark: Marks::CODE, chars: first..out.chars.len(), src: at..close + ticks, url: None, atom: false });
                        at = close + ticks;
                    }
                    None => {
                        for tick in 0..ticks {
                            push(out, '`', at + tick..at + tick + 1, marks, link);
                        }
                        at += ticks;
                    }
                }
            }
            '*' | '_' | '~' => {
                let mark = one as u8;
                let count = run_of(source, at, end, mark);
                let (kind, take) = match (one, count) {
                    ('~', 2..) => (Some(Marks::STRIKE), 2),
                    ('~', _) => (None, 1),
                    (_, 2..) => (Some(Marks::BOLD), 2),
                    _ => (Some(Marks::ITALIC), 1),
                };
                let opens = bytes.get(at + take).is_some_and(|next| !next.is_ascii_whitespace()) && !(one == '_' && at > range.start && bytes[at - 1].is_ascii_alphanumeric());
                match kind.filter(|_| opens).and_then(|kind| emphasis_close(source, at + take, end, mark, take).filter(|close| *close > at + take).map(|close| (kind, close))) {
                    Some((kind, close)) => {
                        let first = out.chars.len();
                        let span = out.spans.len();
                        out.spans.push(Span { mark: kind, chars: first..first, src: at..close + take, url: None, atom: false });
                        run(source, at + take..close, marks.with(kind), link, lead, out);
                        out.spans[span].chars.end = out.chars.len();
                        at = close + take;
                    }
                    None => {
                        push(out, one, at..at + 1, marks, link);
                        at += 1;
                    }
                }
            }
            '[' => match link_close(source, at, end) {
                Some((close, paren)) => {
                    let url = source[close + 2..paren].trim().to_string();
                    let first = out.chars.len();
                    let span = out.spans.len();
                    let atom = url.starts_with("armada://");
                    out.spans.push(Span { mark: Marks::LINK, chars: first..first, src: at..paren + 1, url: Some(url), atom });
                    run(source, at + 1..close, marks.with(Marks::LINK), Some(span), lead, out);
                    out.spans[span].chars.end = out.chars.len();
                    at = paren + 1;
                }
                None => {
                    push(out, '[', at..at + 1, marks, link);
                    at += 1;
                }
            },
            _ => {
                push(out, one, at..at + width, marks, link);
                at += width;
            }
        }
    }
}

impl Inline {
    /// The same words, their source moved `by` bytes: text before them grew or shrank.
    pub fn shift(&mut self, by: isize) {
        let moved = |range: &mut Range<usize>| *range = range.start.saturating_add_signed(by)..range.end.saturating_add_signed(by);
        moved(&mut self.src);
        self.chars.iter_mut().for_each(|one| moved(&mut one.src));
        self.spans.iter_mut().for_each(|span| moved(&mut span.src));
    }

    /// How many spaces start the words that are written as `&#32;` (`kept_spaces`): spaces he typed there.
    pub fn kept_lead(&self) -> usize {
        self.chars.iter().take_while(|one| one.one == ' ' && one.src.len() == SPACE.len()).count()
    }

    /// The character at drawn offset `at`: how many stand before it.
    pub fn index(&self, at: usize) -> usize {
        self.chars.partition_point(|one| one.at < at)
    }

    /// The drawn offset of character `index`, or the end.
    pub fn offset(&self, index: usize) -> usize {
        self.chars.get(index).map_or(self.text.len(), |one| one.at)
    }

    /// The atom the character at `index` is in.
    pub fn atom_of(&self, index: usize) -> Option<&Span> {
        self.chars.get(index)?.link.map(|span| &self.spans[span]).filter(|span| span.atom)
    }

    /// A drawn offset moved off the inside of an atom: to its end going right, its start going left.
    pub fn snapped(&self, at: usize, right: bool) -> usize {
        let index = self.index(at);
        match self.atom_of(index).filter(|span| span.chars.start < index) {
            Some(span) => self.offset(if right { span.chars.end } else { span.chars.start }),
            None => at,
        }
    }

    /// Where words typed at drawn offset `at` go in the source: just after the character before it, inside its marks,
    /// so words typed in a marked run take its marks. Past an atom, after its whole link.
    pub fn typed_at(&self, at: usize) -> usize {
        let index = self.index(at);
        if index == 0 {
            return match self.chars.first() {
                Some(_) if self.atom_of(0).is_some() => self.atom_of(0).map_or(self.src.start, |span| span.src.start),
                Some(first) => first.src.start,
                None => self.src.start,
            };
        }
        match self.atom_of(index - 1) {
            Some(span) => span.src.end,
            None => self.chars[index - 1].src.end,
        }
    }

    /// Where the source between characters `index - 1` and `index` stands outside every run that ends there.
    pub fn between(&self, index: usize) -> usize {
        if index == 0 {
            return self.src.start;
        }
        if index >= self.chars.len() {
            return self.src.end;
        }
        self.spans.iter().filter(|span| span.chars.end == index && span.chars.start < index).map(|span| span.src.end).fold(self.chars[index - 1].src.end, usize::max)
    }

    /// The smallest run of characters holding `chars` that no span crosses the edge of, and the source it covers.
    pub fn closed(&self, chars: Range<usize>) -> (Range<usize>, Range<usize>) {
        let (mut low, mut high) = (chars.start, chars.end);
        loop {
            let crossing = self.spans.iter().find(|span| {
                let (start, end) = (span.chars.start, span.chars.end);
                let meets = if low == high { start < low && end > low } else { start < high && end > low };
                start < end && meets && (start < low || end > high)
            });
            match crossing {
                Some(span) => {
                    low = low.min(span.chars.start);
                    high = high.max(span.chars.end);
                }
                None => break,
            }
        }
        let inside = |span: &&Span| !span.chars.is_empty() && span.chars.start >= low && span.chars.end <= high;
        let start = self.spans.iter().filter(inside).filter(|span| span.chars.start == low).map(|span| span.src.start).fold(if low < self.chars.len() { self.chars[low].src.start } else { self.between(low) }, usize::min);
        let end = self.spans.iter().filter(inside).filter(|span| span.chars.end == high).map(|span| span.src.end).fold(if high > low { self.chars[high - 1].src.end } else { start }, usize::max);
        (low..high, start..end.max(start))
    }

    /// The source ranges deleting characters `chars` takes, an atom it touches whole, and a run it empties with its
    /// markers. Disjoint, in order.
    pub fn deleted(&self, chars: Range<usize>) -> Vec<Range<usize>> {
        let (mut low, mut high) = (chars.start, chars.end);
        for span in self.spans.iter().filter(|span| span.atom) {
            if span.chars.start < high && span.chars.end > low {
                low = low.min(span.chars.start);
                high = high.max(span.chars.end);
            }
        }
        let mut ranges: Vec<Range<usize>> = self.chars[low..high].iter().map(|one| one.src.clone()).collect();
        ranges.extend(self.spans.iter().filter(|span| !span.chars.is_empty() && span.chars.start >= low && span.chars.end <= high).map(|span| span.src.clone()));
        ranges.sort_by_key(|range| range.start);
        let mut out: Vec<Range<usize>> = Vec::new();
        for range in ranges {
            match out.last_mut() {
                Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
                _ => out.push(range),
            }
        }
        out
    }

    /// The characters `chars` with their marks and links, as [`written`] takes them.
    pub fn styled(&self, chars: Range<usize>) -> Vec<(char, Marks, Option<String>)> {
        self.chars[chars].iter().map(|one| (one.one, one.marks, one.link.and_then(|span| self.spans[span].url.clone()))).collect()
    }
}

/// A space written so Markdown keeps it where it would drop a bare one.
const SPACE: &str = "&#32;";

/// Markdown whose spaces at its start are kept: each written as `&#32;`. For words that start a line, where Markdown drops
/// a bare space.
pub fn kept_spaces(markdown: &str) -> String {
    let bare = markdown.trim_start_matches(' ');
    format!("{}{bare}", SPACE.repeat(markdown.len() - bare.len()))
}

/// Markdown with the spaces `kept_spaces` wrote where words start taken out: what is sent, copied or noted, so he never
/// sees the escape. A space is kept only while the caret is where he typed it.
pub fn bare_spaces(markdown: &str) -> String {
    let mut out = String::with_capacity(markdown.len());
    // Where words start: a line's start, past its quote, indent and list marker, or a cell's start.
    let mut starts = true;
    let mut rest = markdown;
    while let Some(one) = rest.chars().next() {
        if starts && rest.starts_with(SPACE) {
            rest = &rest[SPACE.len()..];
            continue;
        }
        rest = &rest[one.len_utf8()..];
        out.push(one);
        starts = match one {
            '\n' | '|' => true,
            ' ' | '\t' | '>' => starts,
            '0'..='9' => starts,
            '-' | '*' | '+' | '.' | ')' => starts && rest.starts_with(' '),
            '#' => starts && (rest.starts_with('#') || rest.starts_with(' ')),
            _ => false,
        };
    }
    out
}

/// Words typed as he sees them, made Markdown: a marker character escaped so it stays a character, a pipe too in a cell.
/// `after` is the character drawn before them, so an underscore inside a word stays bare.
pub fn escaped(words: &str, after: Option<char>, cell: bool) -> String {
    let mut out = String::with_capacity(words.len());
    let mut before = after;
    for one in words.chars() {
        let bare_underscore = one == '_' && before.is_some_and(char::is_alphanumeric);
        if matches!(one, '\\' | '*' | '`' | '[' | ']' | '~') || (one == '_' && !bare_underscore) || (cell && one == '|') {
            out.push('\\');
        }
        out.push(one);
        before = Some(one);
    }
    out
}

/// Characters and their marks written as Markdown: each run's markers opened and shut round it, a line break followed by
/// `lead`. Bold is `**`, italic `*`, code a backtick, a strikethrough `~~` and a link `[…](url)`.
pub fn written(chars: &[(char, Marks, Option<String>)], lead: &str, cell: bool) -> String {
    let mut out = String::new();
    let mut open: Vec<(Marks, Option<String>)> = Vec::new();
    let shut = |mark: Marks, url: &Option<String>| match mark {
        Marks::LINK => format!("]({})", url.as_deref().unwrap_or_default()),
        Marks::BOLD => "**".to_string(),
        Marks::ITALIC => "*".to_string(),
        Marks::STRIKE => "~~".to_string(),
        _ => "`".to_string(),
    };
    let mut before: Option<char> = None;
    for (one, marks, url) in chars {
        if let Some(from) = open.iter().position(|(mark, link)| !marks.has(*mark) || (*mark == Marks::LINK && link != url)) {
            for (mark, link) in open.drain(from..).rev() {
                out.push_str(&shut(mark, &link));
            }
        }
        for mark in marks.each() {
            if open.iter().any(|(held, _)| *held == mark) {
                continue;
            }
            out.push_str(match mark {
                Marks::LINK => "[",
                Marks::BOLD => "**",
                Marks::ITALIC => "*",
                Marks::STRIKE => "~~",
                _ => "`",
            });
            open.push((mark, if mark == Marks::LINK { url.clone() } else { None }));
        }
        match one {
            '\n' => {
                out.push('\n');
                out.push_str(lead);
            }
            _ if marks.has(Marks::CODE) => out.push(*one),
            _ => out.push_str(&escaped(&one.to_string(), before, cell)),
        }
        before = Some(*one);
    }
    for (mark, link) in open.drain(..).rev() {
        out.push_str(&shut(mark, &link));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn whole(source: &str) -> Inline {
        read(source, 0..source.len(), &Lead::Spaces)
    }

    #[test]
    fn marks_are_drawn_without_their_markers() {
        let source = "A `markdown` block holds **Markdown** as *written*, ~~not~~ [here](https://x.io) \\*";
        let line = whole(source);
        assert_eq!(line.text, "A markdown block holds Markdown as written, not here *");
        let mark_at = |words: &str| line.chars[line.index(line.text.find(words).expect("drawn"))].marks;
        assert!(mark_at("markdown").has(Marks::CODE));
        assert!(mark_at("Markdown").has(Marks::BOLD));
        assert!(mark_at("written").has(Marks::ITALIC));
        assert!(mark_at("not").has(Marks::STRIKE));
        assert!(mark_at("here").has(Marks::LINK));
        assert_eq!(mark_at("*"), Marks::default(), "an escape draws its character bare");
    }

    #[test]
    fn a_kept_space_is_counted_and_never_sent() {
        assert_eq!(whole("&#32;&#32;Words").kept_lead(), 2, "two spaces he typed where the words start");
        assert_eq!(whole("Words &#32;here").kept_lead(), 0, "one inside the words is not where they start");
        assert_eq!(bare_spaces("&#32;Words"), "Words");
        assert_eq!(bare_spaces("- &#32;A cell keeps to one line\n- b"), "- A cell keeps to one line\n- b", "a list item's words start past its marker");
        assert_eq!(bare_spaces("1. &#32;&#32;One\n> &#32;Quoted"), "1. One\n> Quoted");
        assert_eq!(bare_spaces("## &#32;Launch notes\n#tag &#32;x"), "## Launch notes\n#tag &#32;x", "a heading's words start past its hashes");
        assert_eq!(bare_spaces("| a | b |\n| --- | --- |\n| &#32;c | d |"), "| a | b |\n| --- | --- |\n| c | d |", "and a cell's past its pipe");
        assert_eq!(bare_spaces("Mid &#32;words"), "Mid &#32;words", "one inside the words is his to keep");
    }

    #[test]
    fn bold_and_italic_nest_either_way_round() {
        assert_eq!(whole("**a *b***").text, "a b");
        assert!(whole("**a *b***").chars[2].marks.has(Marks::ITALIC));
        assert_eq!(whole("*a **b***").text, "a b");
        assert!(whole("*a **b***").chars[2].marks.has(Marks::BOLD));
        assert_eq!(whole("snake_case_name").text, "snake_case_name", "an underscore inside a word is a character");
    }

    #[test]
    fn words_typed_inside_a_run_go_inside_its_markers() {
        let source = "plain **bold** end";
        let line = whole(source);
        let after_bold = line.text.find("bold").expect("drawn") + 4;
        assert_eq!(&source[..line.typed_at(after_bold)], "plain **bold", "typed after bold's last character, inside it");
        let mid = line.text.find("old").expect("drawn");
        assert_eq!(&source[..line.typed_at(mid)], "plain **b");
    }

    #[test]
    fn an_armada_link_is_one_atom_stepped_over_and_deleted_whole() {
        let source = "See [the job](armada://job/abc) now";
        let line = whole(source);
        assert_eq!(line.text, "See the job now");
        let inside = line.text.find("job").expect("drawn");
        assert_eq!(line.snapped(inside, true), line.text.find(" now").expect("drawn"), "the caret steps past it");
        assert_eq!(line.snapped(inside, false), 4, "and back to its start");
        let end = line.text.find(" now").expect("drawn");
        assert_eq!(line.typed_at(end), source.find(" now").expect("source"), "words typed after it go after its link");
        let last = line.index(end) - 1;
        let gone = line.deleted(last..last + 1);
        assert_eq!(gone, vec![source.find('[').expect("source")..source.find(" now").expect("source")], "one ⌫ takes the whole link");
        let plain = whole("See [docs](https://x.io) now");
        assert!(plain.atom_of(plain.index(5)).is_none(), "another link stays words");
    }

    #[test]
    fn deleting_a_run_whole_takes_its_markers() {
        let source = "x **ab** y";
        let line = whole(source);
        let start = line.index(line.text.find("ab").expect("drawn"));
        assert_eq!(line.deleted(start..start + 2), vec![2..8]);
        assert_eq!(line.deleted(start..start + 1), vec![4..5], "one character of it leaves the run");
    }

    #[test]
    fn marks_written_back_read_as_the_same_words() {
        let source = "a **b *c*** `d` [e](armada://job/1)";
        let line = whole(source);
        let again = written(&line.styled(0..line.chars.len()), "", false);
        let read_again = whole(&again);
        assert_eq!(read_again.text, line.text);
        assert_eq!(read_again.chars.iter().map(|one| one.marks).collect::<Vec<_>>(), line.chars.iter().map(|one| one.marks).collect::<Vec<_>>());
    }

    #[test]
    fn typed_markers_are_escaped() {
        assert_eq!(escaped("2*3 [x]", Some(' '), false), "2\\*3 \\[x\\]");
        assert_eq!(escaped("a_b", None, false), "a_b");
        assert_eq!(escaped("a | b", None, true), "a \\| b");
    }
}
