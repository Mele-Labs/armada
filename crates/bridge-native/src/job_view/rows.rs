//! What the thread draws for each item Fleet serves (`job-view.md`, A0 to A7). Spacious take: the
//! words in one centred column, each row a quiet line or a card, folded where Electron folds.
//!
//! This file holds the frame, the messages and the shared pieces; `lines.rs` holds the other rows.
//! Cards that put something to the person (plan, sketch, document, draft, ask, judged) are the next
//! slice and draw as one row naming their kind, in their place in the order.

use chrono::{DateTime, Local};
use gpui::{
    canvas, div, prelude::*, relative, svg, Animation, AnimationExt, AnyElement, App, Context, ElementId, FontWeight, Hsla,
    Role, SharedString, Transformation, Window,
};
use gpui_component::text::{markdown_ast, InlineElement, InlineRenderContext, MarkdownExtensions, MarkdownNode, MarkdownParseContext, MarkdownPlugin, TextView};
use ipc::{SessionCheckState, SessionRow, SessionTag, SessionVoice, TagKind, ThreadItem};

use std::cell::Cell;
use std::rc::Rc;

use super::acts::refusal;
use super::runs::running_now;
use super::menus::notice_entries;
use super::quick::{Spacing, TextSize};
use super::{Extra, JobView, Page};
use crate::assets::icon_path;
use crate::labels::labelled;
use crate::look::{token, ActiveLook, Look, Token};

/// The widest the words go, in units of the largest space token (960 px at the default spacing).

/// A time in the owner's clock, with the day when it is not today (`Stamp`, A1.11).
pub(super) fn clock(at: &str, now: DateTime<Local>) -> Option<String> {
    let then = DateTime::parse_from_rfc3339(at).ok()?.with_timezone(&Local);
    Some(crate::settings::time::stamp_of(then, crate::settings::time::held(), now))
}

/// A time as how long ago it was: `<1m ago`, `5m ago`, `3h ago`, `2d ago`.
pub(crate) fn age(at: &str, now: DateTime<Local>) -> Option<String> {
    let then = DateTime::parse_from_rfc3339(at).ok()?;
    let minutes = (now.with_timezone(&chrono::Utc) - then.with_timezone(&chrono::Utc)).num_minutes();
    Some(match minutes {
        ..=0 => "<1m ago".to_string(),
        1..=59 => format!("{minutes}m ago"),
        60..=1439 => format!("{}h ago", minutes / 60),
        _ => format!("{}d ago", minutes / 1440),
    })
}

/// How long a thing ran: `7s`, `1m 05s`, `1h 02m`.
pub(super) fn elapsed_words(from: &str, to: &str) -> Option<String> {
    let from = DateTime::parse_from_rfc3339(from).ok()?;
    let to = DateTime::parse_from_rfc3339(to).ok()?;
    let secs = (to - from).num_seconds().max(0);
    Some(match secs {
        0..=59 => format!("{secs}s"),
        60..=3599 => format!("{}m {:02}s", secs / 60, secs % 60),
        _ => format!("{}h {:02}m", secs / 3600, secs % 3600 / 60),
    })
}

/// One Manifest's link table, and each prose text it has linked (`JobView::linked`).
pub(super) struct Linked {
    refs: super::refs::Refs,
    /// What the table was read from (`link_key`).
    key: u64,
    said: std::collections::HashMap<String, String>,
    /// The list or Fleet moved since the table was read: it is read again before the next use where
    /// what it is read from changed (a restart's catch-up, and a working Job's thread, move both often).
    stale: bool,
}

impl Linked {
    pub(super) fn stale(&mut self) {
        self.stale = true;
    }
}

/// A lone line break kept as a break, as Electron's Prose draws it (`remark-breaks`): each line that
/// another line follows in the same paragraph ends in a hard break, outside fenced code.
pub(super) fn with_breaks(text: &str) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut fenced = false;
    let mut out = String::with_capacity(text.len() + lines.len() * 2);
    for (at, line) in lines.iter().enumerate() {
        let trimmed = line.trim_start();
        let fence = trimmed.starts_with("```") || trimmed.starts_with("~~~");
        if fence {
            fenced = !fenced;
        }
        out.push_str(line);
        let Some(next) = lines.get(at + 1) else { break };
        let opens_fence = next.trim_start().starts_with("```") || next.trim_start().starts_with("~~~");
        if !fenced && !fence && !line.trim().is_empty() && !next.trim().is_empty() && !opens_fence && !line.ends_with("  ") && !line.ends_with('\\') {
            out.push_str("  ");
        }
        out.push('\n');
    }
    out
}

/// When an item began, where it says: a run's end is the next item's start.
pub(super) fn began(item: &ThreadItem) -> Option<&ipc::Instant> {
    match item {
        ThreadItem::Row { row } => Some(row.at()),
        ThreadItem::Calls { rows, .. } | ThreadItem::Checks { rows, .. } => rows.first().map(SessionRow::at),
        ThreadItem::FleetTurn { notice, .. } => Some(notice.at()),
        ThreadItem::Subagent { at, .. }
        | ThreadItem::File { at, .. }
        | ThreadItem::Change { at, .. }
        | ThreadItem::NotStarted { at, .. }
        | ThreadItem::Judged { at, .. } => Some(at),
        ThreadItem::ReadyToTry(card) => Some(&card.at),
        ThreadItem::Margin(card) => Some(&card.at),
        ThreadItem::Graph(card) => Some(&card.at),
        ThreadItem::Sketch(_) | ThreadItem::Document(_) | ThreadItem::Plan(_) => None,
    }
}

/// Where a moved Job went, as the row at the foot of its thread names it: a repository, or his other Mac.
enum Went {
    Repository(String),
    Mac(crate::pairing::Chip),
}

/// What a person's message says when it answers or approves instead of talking (`Did`, A2.4).
#[derive(Debug, PartialEq)]
enum Act<'a> {
    Approved(&'a str),
    /// Ship it on a walk: approved, and landed without a preview.
    Shipped(&'a str),
    Answered { target: &'a str, said: &'a str },
    /// He did what a To do asked, with his note.
    Done { target: &'a str, said: &'a str },
}

const CLOSING: [&str; 2] = [
    "Fleet took this off your waiting list.",
    "This settles the item, so Fleet took it off your waiting list. Do not add it back.",
];

/// Whether his words are an approval or an answer, drawn as an act rather than a bubble.
pub(super) fn is_act(text: &str) -> bool {
    act_of(text).is_some()
}

fn act_of(text: &str) -> Option<Act<'_>> {
    if let Some(address) = text.strip_prefix("Approved: ") {
        if !address.is_empty() && !address.contains(char::is_whitespace) {
            return Some(Act::Approved(address));
        }
    }
    if let Some(address) = text.strip_prefix("Shipped: ") {
        if !address.is_empty() && !address.contains(char::is_whitespace) {
            return Some(Act::Shipped(address));
        }
    }
    // Fleet's `done_told`: the To do, and his note under it.
    if let Some(rest) = text.strip_prefix("Done: ") {
        let (target, said) = rest.split_once('\n').unwrap_or((rest, ""));
        return (!target.trim().is_empty()).then(|| Act::Done { target: target.trim(), said: said.trim() });
    }
    let rest = text.strip_prefix("Re: ")?;
    let (target, said) = rest.split_once('\n').unwrap_or((rest, ""));
    let mut said = said.trim();
    for closing in CLOSING {
        said = said.strip_suffix(closing).map_or(said, str::trim_end);
    }
    Some(Act::Answered { target, said })
}

/// What an approval quotes: the title the Job gave the window it approved, and the take's name where it
/// approved one take of several, never the address. A window the thread no longer holds reads "a walk".
fn approved_name(address: &str, rows: &[SessionRow]) -> String {
    let walk = walk_of(address);
    let take = query(address, "take");
    for row in rows.iter().rev() {
        let SessionRow::Window { url, title, variations, .. } = row else { continue };
        if let Some(one) = variations.iter().find(|one| one.url == address) {
            return format!("{title} \u{00B7} {}", one.name);
        }
        if url == address || (walk.is_some() && walk_of(url) == walk) {
            return match take {
                Some(take) => format!("{title} \u{00B7} take {take}"),
                None => title.clone(),
            };
        }
    }
    "a walk".to_string()
}

/// The address an approval of a walk quotes, where these words are one.
pub(super) fn approved_address(text: &str) -> Option<&str> {
    match act_of(text)? {
        Act::Approved(address) | Act::Shipped(address) => Some(address),
        _ => None,
    }
}

/// The walk an address opens: `?walk=` in a page's address, or the name after `armada://walk/`.
pub(super) fn walk_of(address: &str) -> Option<&str> {
    query(address, "walk").or_else(|| address.strip_prefix("armada://walk/").map(|rest| rest.split(['?', '#']).next().unwrap_or(rest)))
}

fn query<'a>(address: &'a str, key: &str) -> Option<&'a str> {
    let (_, query) = address.split_once('?')?;
    query.split(['&', '#']).find_map(|pair| pair.strip_prefix(key)?.strip_prefix('=')).filter(|value| !value.is_empty())
}

pub(crate) fn mono(look: &Look) -> SharedString {
    look.font_stack(token::FONT_MONO).into_iter().next().unwrap_or_default()
}

/// The glyph sizes the thread draws at.
#[derive(Clone, Copy)]
pub(crate) enum Size {
    /// 12 px.
    Small,
    /// 14 px.
    Large,
    /// 16 px.
    Mark,
}

impl Size {
    fn of(self, look: &Look) -> gpui::Pixels {
        match self {
            Size::Small => look.length(token::SPACE_3),
            Size::Large => look.length(token::SPACE_4) - look.length(token::BORDER_WIDTH) * 2.,
            Size::Mark => look.length(token::SPACE_4),
        }
    }
}

pub(crate) fn glyph(look: &Look, name: &'static str, size: Size, ink: Hsla) -> gpui::Svg {
    svg().path(icon_path(name)).flex_none().size(size.of(look)).text_color(ink)
}

/// The mark at the head of a fold: right while shut, down while open, as the reasoning row draws it.
pub(super) fn chevron(look: &Look, open: bool) -> AnyElement {
    glyph(look, if open { "chevron-down" } else { "chevron-right" }, Size::Small, look.color(token::FG_MUTED)).into_any_element()
}

pub(crate) fn tip(said: impl Into<SharedString>) -> impl Fn(&mut Window, &mut gpui::App) -> gpui::AnyView {
    let said: SharedString = said.into();
    move |window, cx| gpui_component::tooltip::Tooltip::new(said.clone()).build(window, cx)
}

pub(super) fn eyebrow(look: &Look, said: &str) -> gpui::Div {
    div()
        .flex_none()
        .text_size(look.length(token::TEXT_2XS))
        .line_height(look.length(token::LEADING_2XS))
        .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
        .child(said.to_uppercase())
}

pub(super) fn check_look(state: SessionCheckState) -> (&'static str, Token, &'static str) {
    match state {
        SessionCheckState::Running => ("circle-dot", token::STEP_RUNNING, "running"),
        SessionCheckState::Passed => ("check", token::STEP_ADVANCED, "passed"),
        SessionCheckState::Failed => ("x", token::STEP_FAILED, "failed"),
        SessionCheckState::TimedOut => ("x", token::STEP_FAILED, "timed out"),
    }
}

impl JobView {
    /// Aa's Spacing: the gap under each row of the thread, the Show earlier row among them.
    pub(super) fn row_gap(&self, look: &Look) -> gpui::Pixels {
        match self.composer.quick.thread().spacing {
            Spacing::Compact => look.length(token::SPACE_4),
            Spacing::Default => look.length(token::SPACE_6) + look.length(token::SPACE_2),
            Spacing::Roomy => look.length(token::SPACE_8) + look.length(token::SPACE_2),
        }
    }

    /// One element of the shown Job's list: an item, or what stands after the items.
    pub(super) fn render_entry(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let nothing = || div().h(gpui::px(0.)).into_any_element();
        let Some(id) = self.shown.clone() else { return nothing() };
        // The compact card of builds to try stands after the items: its element is where the shots are read.
        let ready_here = self.pages.get(&id).and_then(|page| page.ready_at().map(|at| page.entry(at))) == Some(ix);
        // A picture his message carried is read the first time its row is drawn.
        let wanted = match (self.pages.get(&id), self.thread(&id, cx)) {
            (Some(page), Some(held)) => match ix.checked_sub(page.lead + page.before).and_then(|at| held.items.get(at)) {
                Some(ThreadItem::Row { row: SessionRow::Message { files, .. } | SessionRow::Sent { files, .. } })
                    if files.iter().any(super::pictures::is_picture) =>
                {
                    Some((files.clone(), Some(false)))
                }
                // And a picture a `Read` call looked at, the first time its run is drawn.
                Some(ThreadItem::Calls { rows, .. }) => {
                    let read: Vec<ipc::SentFile> = rows
                        .iter()
                        .filter_map(|row| match row {
                            SessionRow::Tool { image: Some(path), .. } => super::pictures::read_picture(path),
                            _ => None,
                        })
                        .collect();
                    (!read.is_empty()).then_some((read, Some(true)))
                }
                // And the shots of the builds on the compact card at the thread's end, read from the Job's own tree as a `Read` call's are.
                None if ready_here => {
                    let shots = super::ready_compact::shots(&held.items);
                    (!shots.is_empty()).then_some((shots, Some(true)))
                }
                // And a picture the Job showed, as Fleet keeps it.
                Some(ThreadItem::File { path, .. }) => super::pictures::read_picture(path).map(|picture| (vec![picture], None)),
                _ => None,
            },
            _ => None,
        };
        match wanted {
            Some((files, None)) => self.want_shown_pictures(&id, &files, window, cx),
            Some((files, Some(false))) => self.want_pictures(&id, &files, window, cx),
            Some((files, Some(true))) => self.want_read_pictures(&id, &files, window, cx),
            None => {}
        }
        // A card the Operator raised in the talk is drawn by its page, whole and inset under the talk's line.
        if let Some(card) = self.raised_of(ix) {
            let look = cx.look().clone();
            let Some(card) = self.raised_card(&card, window, cx) else { return nothing() };
            return div()
                .w_full()
                .flex()
                .justify_center()
                .px(look.length(token::SPACE_4) + super::bleed(&look))
                .pb(self.row_gap(&look))
                .child(div().w_full().min_w_0().max_w(self.column(&look)).child(div().pl(look.length(token::SPACE_6)).child(card)))
                .into_any_element();
        }
        let (Some(page), Some(held)) = (self.pages.get(&id), self.thread(&id, cx)) else { return nothing() };
        let look = cx.look();
        let working = self.working(&id, cx);
        let now = Local::now();
        if ix < page.lead {
            // The row a move put at the head comes after Show earlier.
            let moved_from = self.moved(&id, "forked_from", cx);
            return match moved_from {
                Some(moved) if ix + 1 == page.lead => div()
                    .w_full()
                    .flex()
                    .justify_center()
                    .px(look.length(token::SPACE_4) + super::bleed(look))
                    .pb(self.row_gap(look))
                    .child(div().w_full().min_w_0().max_w(self.column(look)).child(self.moved_row(&id, "from", moved.0, Went::Repository(self.repository_word(&moved.1, cx)), look, cx)))
                    .into_any_element(),
                _ => self.earlier_row(&id, look, cx),
            };
        }
        // The Job this one took the place of: its items, then a plain rule, read only.
        if ix - page.lead < page.before {
            return self.earlier_entry(&id, ix - page.lead, look, now, window, cx);
        }
        let ix = ix - page.lead - page.before;
        let drawn = if ix < page.items {
            let Some(item) = held.items.get(ix) else { return nothing() };
            let last = ix + 1 == page.items;
            let asking = held.head.asked.is_some();
            // A finished run's last call ended when the item after it began.
            let after = held.items.get(ix + 1);
            match item {
                ThreadItem::Row { row: SessionRow::Reasoning { id, text, .. } } => {
                    let (seconds, open) = super::lines::reasoning_reading(&held.items, ix);
                    Some(self.reasoning(ix, id, text, seconds, open, page, look, cx))
                }
                // The live run stands under the card that waits on him (`Extra::Live`); its own place stays, drawing nothing.
                ThreadItem::Calls { .. } if last && page.extras.contains(&Extra::Live) => None,
                _ => self.item(ix, item, last && working && !asking, after, page, look, now, window, cx),
            }
        } else {
            self.extra(&held.head, &held.items, page, ix - page.items, look, now, cx)
        };
        // The cards of artifacts kept after this item stand under it, in the element it is drawn in.
        let mut kept: Vec<AnyElement> = if ix < page.items { page.anchors.iter().filter(|held| held.item == ix).filter_map(|held| self.parts_card(ix, &held.artifact, held.revision, false, false, page, look, cx)).collect() } else { Vec::new() };
        // His answers no card stands for, under the item before them.
        if ix < page.items {
            if let Some(record) = self.record(&id, cx) {
                kept.extend(page.answered.iter().filter(|held| held.item == ix).filter_map(|held| record.answers.iter().find(|one| super::ask_line::answer_key(one) == held.artifact)).map(|answer| self.answer_card(answer, look, cx)));
            }
        }
        let drawn = if kept.is_empty() { drawn } else { Some(div().w_full().flex().flex_col().gap(self.row_gap(look)).children(drawn).children(kept).into_any_element()) };
        let Some(drawn) = drawn else { return nothing() };
        // Aa's Spacing: the gap under each row, and the room a message takes above itself and above the row after it.
        let spacing = self.composer.quick.thread().spacing;
        let gap = self.row_gap(look);
        let room = match spacing {
            Spacing::Compact => look.length(token::SPACE_1),
            Spacing::Default => look.length(token::SPACE_2),
            Spacing::Roomy => look.length(token::SPACE_4),
        };
        let is_message = |at: usize| matches!(held.items.get(at), Some(ThreadItem::Row { row: SessionRow::Message { .. } }));
        let roomy = ix > 0 && ix < page.items && (is_message(ix) || is_message(ix - 1));
        let row = div()
            .id(SharedString::from(format!("entry:{id}:{ix}")))
            .w_full()
            .flex()
            .justify_center()
            .px(look.length(token::SPACE_4) + super::bleed(look))
            .pb(gap)
            .when(roomy, |row| row.pt(room))
            .child(div().w_full().min_w_0().max_w(self.column(look)).child(drawn));
        // The person's own words are drawn whole the frame they are sent: a fade from nothing here made a
        // send look like it drew nothing, and made Fleet's echo of a pending row blink out and back.
        let own = match held.items.get(ix) {
            Some(ThreadItem::Row { row: SessionRow::Message { from: SessionVoice::You, .. } }) => true,
            Some(ThreadItem::Document(card)) => page.made_pages.contains(&card.page),
            _ => false,
        };
        if !page.arrived.contains(&ix) || own {
            return row.into_any_element();
        }
        // A row that came in after the first draw rises from `space-2` below, from nothing (A1.8).
        let rise = look.length(token::SPACE_2);
        row.relative()
            .with_animation(
                SharedString::from(format!("arrive:{id}:{ix}")),
                Animation::new(look.duration(token::DURATION_ENTER)).with_easing(gpui::ease_out_quint()),
                move |row, delta| row.opacity(delta).top(rise * (1. - delta)),
            )
            .into_any_element()
    }

    /// An element of the Job the shown one took the place of: one of its items, or the plain rule
    /// under the last of them, as Electron's `replaces` divider draws it.
    #[allow(clippy::too_many_arguments)]
    fn earlier_entry(&self, id: &SharedString, at: usize, look: &Look, now: DateTime<Local>, window: &mut Window, cx: &Context<Self>) -> AnyElement {
        let nothing = || div().h(gpui::px(0.)).into_any_element();
        let (Some(page), Some(earlier)) = (self.pages.get(id), self.earlier_of(id, cx)) else { return nothing() };
        let Some(held) = self.thread(&earlier, cx) else { return nothing() };
        let column = |child: AnyElement| {
            div()
                .w_full()
                .flex()
                .justify_center()
                .px(look.length(token::SPACE_4) + super::bleed(look))
                .child(div().w_full().min_w_0().max_w(self.column(look)).child(child))
        };
        let Some(item) = held.items.get(at) else {
            let rule = div().id(SharedString::from(format!("handed-on:{id}"))).h(gpui::px(0.)).my(look.length(token::SPACE_4)).border_t(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_SUBTLE));
            return column(labelled(rule, Role::Splitter, "Handed on").into_any_element()).into_any_element();
        };
        // Its own index runs below the shown Job's, so a fold it opens measures this element again.
        let ix = at.wrapping_sub(page.before);
        let after = held.items.get(at + 1);
        let Some(drawn) = self.item(ix, item, false, after, page, look, now, window, cx) else { return nothing() };
        column(drawn).pb(self.row_gap(look)).into_any_element()
    }

    /// The row that opens the list when Fleet has older items: one press reads them (A1.6).
    fn earlier_row(&self, id: &SharedString, look: &Look, cx: &Context<Self>) -> AnyElement {
        let older = self.older_of(id, cx);
        let reading = self.fleet.as_ref().is_some_and(|fleet| fleet.read(cx).reading_older(&older));
        let job = id.clone();
        div()
            .w_full()
            .flex()
            .justify_center()
            .pb(self.row_gap(look))
            .child(labelled(
                super::acts::button(look, "show-earlier", "Show earlier", super::acts::Tone::Ghost, false, None, !reading)
                    .tooltip(tip("Show earlier"))
                    .on_click(cx.listener(move |this, _, _, cx| this.want_earlier(&job, cx))),
                Role::Button,
                "Show earlier",
            ))
            .into_any_element()
    }

    /// A time as the thread reads it now: the clock, or its age once a press has flipped every stamp.
    pub(super) fn stamp(&self, at: &ipc::Instant, look: &Look, now: DateTime<Local>, still: bool, cx: &Context<Self>) -> AnyElement {
        // Aa's Show times: no stamp is drawn, whatever a press has flipped them to.
        if !self.composer.quick.thread().show_times {
            return gpui::Empty.into_any_element();
        }
        self.stamp_sized(at, look, now, still, (token::TEXT_XS, token::LEADING_XS), cx)
    }

    /// A stamp outside the thread, whatever Aa's Show times says, in the size of the line it sits in: a gate's
    /// closing time in the plan's stretches (`Stamp`).
    pub(super) fn stamp_sized(&self, at: &ipc::Instant, look: &Look, now: DateTime<Local>, still: bool, (size, leading): (Token, Token), cx: &Context<Self>) -> AnyElement {
        let (on_clock, ago) = (clock(at.as_str(), now), age(at.as_str(), now));
        let (shown, other) = if self.aged { (ago, on_clock) } else { (on_clock, ago) };
        let Some(shown) = shown else {
            // Not an instant: the text as it came, no button.
            return div().flex_none().child(at.as_str().to_string()).into_any_element();
        };
        let base = div()
            .id(SharedString::from(format!("stamp:{}", at.as_str())))
            .flex_none()
            .text_size(look.length(size))
            .line_height(look.length(leading))
            .text_color(look.color(token::FG_SUBTLE))
            .child(shown);
        if still {
            return base.into_any_element();
        }
        labelled(
            base.cursor_pointer()
                .hover(|style| style.text_color(look.color(token::FG_DEFAULT)))
                .on_click(cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.flip_stamps(cx)
                }))
                .tooltip(tip(other.unwrap_or_default())),
            Role::Button,
            "Time",
        )
        .into_any_element()
    }

    /// Markdown at the thread's body size: 15 over 24 unless Aa's Text size says another.
    pub(super) fn prose(&self, key: String, text: &str, look: &Look, cx: &Context<Self>) -> AnyElement {
        self.prose_in(key, text, token::FG_DEFAULT, look, cx)
    }

    /// Prose in `colour`: a fold's body reads muted, as Electron's `armada-session-fold__body` has it.
    pub(super) fn prose_in(&self, key: String, text: &str, colour: crate::look::Token, look: &Look, cx: &Context<Self>) -> AnyElement {
        self.prose_tagged(key, text, colour, &[], look, cx)
    }

    /// [`Self::prose_in`] with `tags` drawn where his words wrote them (`placeTags`): each an `InlineTag` chip held
    /// in the line as one object, so the words around it stay selectable and a selection copies `@title`.
    pub(super) fn prose_tagged(&self, key: String, text: &str, colour: crate::look::Token, tags: &[SessionTag], look: &Look, cx: &Context<Self>) -> AnyElement {
        self.prose_drawn(key, text, colour, tags, None, look, cx)
    }

    /// A pull request's words in the PR tab: its `#N` read in the Manifest of the pull request open there.
    pub(super) fn pull_prose(&self, key: String, text: &str, look: &Look, cx: &Context<Self>) -> AnyElement {
        let manifest = self.pull_panel().and_then(|panel| panel.pull.manifest.clone());
        self.prose_drawn(key, text, token::FG_DEFAULT, &[], manifest.as_deref(), look, cx)
    }

    /// Prose whose `#N` is read in `manifest`, or the shown Job's where None.
    #[allow(clippy::too_many_arguments)]
    fn prose_drawn(&self, key: String, text: &str, colour: crate::look::Token, tags: &[SessionTag], manifest: Option<&str>, look: &Look, cx: &Context<Self>) -> AnyElement {
        let job = self.shown.clone().unwrap_or_default();
        let view = cx.weak_entity();
        let size = match self.composer.quick.thread().text_size {
            TextSize::Xs => token::TEXT_XS,
            TextSize::Sm => token::TEXT_SM,
            TextSize::Base => token::TEXT_BASE,
            TextSize::Lg => token::TEXT_LG,
        };
        let source = self.prose_source_in(text, manifest, cx);
        // While the find bar has a match in these words they are drawn through its view, which paints the marks.
        let found = if tags.is_empty() { self.found_prose(&key, &source) } else { None };
        // A block that runs takes Run beside Copy, and its words stop short of both.
        let acts = if source.lines().any(|line| ["```bash", "```sh", "```zsh", "```shell", "```console"].contains(&line.trim())) { 2. } else { 1. };
        let words = |id: String, source: String, base: usize, found: Option<gpui::Entity<gpui_component::text::TextViewState>>| match found {
            Some(state) => TextView::new(&state),
            None => TextView::markdown(ElementId::Name(id.into()), source),
        }
            .w_full()
            .text_size(look.length(size))
            .line_height(relative(1.6))
            .text_color(look.color(colour))
            // `.armada-prose__quote`: a faint accent box, an accent bar on its left, its right corners rounded.
            .blockquote_style(
                gpui::StyleRefinement::default()
                    .px(look.length(token::SPACE_3))
                    .py(look.length(token::SPACE_2))
                    .border_l(look.length(token::BORDER_WIDTH) * 2.)
                    .border_color(look.color(token::ACCENT))
                    .rounded_r(look.length(token::RADIUS_SM))
                    .bg(look.color(token::ACCENT_FAINT))
                    .text_color(look.color(token::FG_DEFAULT)),
            )
            .selectable(true)
            // `.armada-prose__block[data-acts="1"]`: the block's words stop short of the Copy over its corner.
            .style(gpui_component::text::TextViewStyle {
                code_block: gpui::StyleRefinement::default().pr(look.length(token::H_CONTROL_SM) * acts + look.length(token::SPACE_1) * (acts - 1.) + look.length(token::SPACE_2)),
                ..Default::default()
            })
            .code_block_actions(code_copy(look, job.to_string(), key.clone(), base))
            .when(!tags.is_empty(), |words| words.markdown_extensions(tag_extensions(tags, look)))
            // No surface navigates (design-system.md, hard rule 2): a Job opens here, a forge pull request in the
            // PR tab, any other address in the browser.
            .on_link_click({
                let view = view.clone();
                move |address, _, window, cx| match super::refs::Refs::job_of(address) {
                    Some(id) => {
                        view.update(cx, |this, cx| this.open_job(id, cx)).ok();
                    }
                    None if super::refs::Refs::file_of(address).is_some() => {
                        let path = super::refs::Refs::file_of(address).unwrap_or_default();
                        view.update(cx, |this, cx| this.open_file(path, window, cx)).ok();
                    }
                    None => {
                        if !view.update(cx, |this, cx| this.open_pull_address(address, window, cx)).unwrap_or(false) {
                            cx.open_url(address);
                        }
                    }
                }
            });
        // A run a block of these words started is drawn right under that block (`InlineTerminal`): the words part there.
        let ran = crate::terminal::run::in_thread(&job, cx)
            .filter(|(block, end, _)| block.rsplit_once(crate::terminal::run::AT).is_some_and(|(of, _)| of == key) && *end <= source.len() && source.is_char_boundary(*end));
        let Some((_, end, run)) = ran else {
            return div().w_full().group(PROSE_GROUP).child(words(format!("md:{job}:{key}"), source, 0, found)).into_any_element();
        };
        let after = source[end..].trim_start_matches('\n').to_string();
        let gap = source.len() - end - after.len();
        div()
            .w_full()
            .group(PROSE_GROUP)
            .flex()
            .flex_col()
            .child(words(format!("md:{job}:{key}"), source[..end].to_string(), 0, None))
            .child(div().mt(look.length(token::SPACE_3)).child(run))
            .when(!after.trim().is_empty(), |line| line.child(div().mt(look.length(token::SPACE_3)).child(words(format!("md:{job}:{key}:after"), after, end + gap, None))))
            .into_any_element()
    }

    /// The markdown a prose's words are drawn from: a Job they name as a link to it, as Electron's
    /// `SessionRefs` draws a thread's words, and each lone line break kept.
    pub(super) fn prose_source(&self, text: &str, cx: &App) -> String {
        self.prose_source_in(text, None, cx)
    }

    /// [`Self::prose_source`] with `#N` linked where it is a pull request known in `manifest`, or in the
    /// shown Job's Manifest where None.
    fn prose_source_in(&self, text: &str, manifest: Option<&str>, cx: &App) -> String {
        let shown = || self.shown.as_ref().and_then(|id| self.record(id, cx)).and_then(|record| record.manifest_id.as_ref()).map(|id| id.as_str());
        let manifest = manifest.or_else(shown);
        let refs = || super::refs::Refs::of(self.list.read(cx).records()).with_pulls(manifest.map(|manifest| self.known_pulls(manifest, cx)).unwrap_or_default());
        let mut linked = self.linked.borrow_mut();
        let held = linked
            .entry(manifest.unwrap_or_default().to_string())
            .or_insert_with(|| Linked { refs: refs(), key: self.link_key(manifest, cx), said: std::collections::HashMap::new(), stale: false });
        if held.stale {
            let key = self.link_key(manifest, cx);
            if key != held.key {
                *held = Linked { refs: refs(), key, said: std::collections::HashMap::new(), stale: false };
            }
            held.stale = false;
        }
        if let Some(said) = held.said.get(text) {
            return said.clone();
        }
        let said = with_breaks(&held.refs.linked(text));
        held.said.insert(text.to_string(), said.clone());
        said
    }

    /// A disclosure: a line that opens a body under it on a press, and shuts it on the next. The
    /// open ones are kept in the page, so scrolling away and back finds them as they were.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn fold(
        &self,
        ix: usize,
        key: String,
        label: String,
        head: Vec<AnyElement>,
        body: Option<AnyElement>,
        page: &Page,
        look: &Look,
        cx: &Context<Self>,
    ) -> AnyElement {
        self.fold_from(ix, key, label, head, body, false, page, look, cx)
    }

    /// A fold that may start open: then a press shuts it, and the page keeps that it was pressed.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn fold_from(
        &self,
        ix: usize,
        key: String,
        label: String,
        head: Vec<AnyElement>,
        body: Option<AnyElement>,
        first_open: bool,
        page: &Page,
        look: &Look,
        cx: &Context<Self>,
    ) -> AnyElement {
        let open = first_open != page.opened.contains(&key);
        let name = SharedString::from(key.clone());
        let spot = page.keys.spot(&key, cx);
        let line = labelled(
            div()
                .id(name)
                .track_focus(&spot.focus)
                .focus_visible(|style| style.bg(look.color(token::BG_HOVER)).text_color(look.color(token::FG_DEFAULT)))
                .rounded(look.length(token::RADIUS_SM))
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .w_full()
                .min_w_0()
                .cursor_pointer()
                .text_size(look.length(token::TEXT_XS))
                .line_height(look.length(token::LEADING_SM))
                .text_color(look.color(if open { token::FG_DEFAULT } else { token::FG_MUTED }))
                .hover(|style| style.text_color(look.color(token::FG_DEFAULT)))
                .children(head)
                .on_click(cx.listener(move |this, _, _, cx| this.toggle(ix, key.clone(), cx))),
            Role::Button,
            label,
        );
        div()
            .flex()
            .flex_col()
            .min_w_0()
            .child(line)
            .children(body.filter(|_| open).map(|body| div().mt(look.length(token::SPACE_1)).pl(look.length(token::SPACE_4)).child(body)))
            .into_any_element()
    }

    /// A line that is not a press: its glyph, its words, its time.
    pub(super) fn plain(&self, id: String, label: String, look: &Look, parts: Vec<AnyElement>) -> AnyElement {
        labelled(
            div()
                .id(SharedString::from(id))
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .min_w_0()
                .text_size(look.length(token::TEXT_XS))
                .line_height(look.length(token::LEADING_SM))
                .children(parts),
            Role::Label,
            label,
        )
        .into_any_element()
    }

    /// A row that opens another Job on a press.
    pub(super) fn opens(&self, job: &str, id: String, label: String, cx: &Context<Self>, row: gpui::Div) -> AnyElement {
        let job = job.to_string();
        labelled(
            row.id(SharedString::from(id)).cursor_pointer().on_click(cx.listener(move |this, _, _, cx| this.open_job(job.clone(), cx))),
            Role::Button,
            label,
        )
        .into_any_element()
    }

    /// The padding a bar or a bordered line takes.
    pub(super) fn padded(look: &Look, bar: gpui::Div) -> gpui::Div {
        bar.px(look.length(token::SPACE_3)).py(look.length(token::SPACE_2)).rounded(look.length(token::RADIUS_MD))
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn item(
        &self,
        ix: usize,
        item: &ThreadItem,
        live: bool,
        after: Option<&ThreadItem>,
        page: &Page,
        look: &Look,
        now: DateTime<Local>,
        window: &mut Window,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let next = after.and_then(began);
        // A round of margin talk stands just after the message that sent it, and is drawn in that message's place.
        if let (ThreadItem::Row { row }, Some(ThreadItem::Margin(card))) = (item, after) {
            if card.replaces.as_deref() == Some(row.id()) {
                return None;
            }
        }
        // The sketch, page and draft that joined an artifact of parts are its parts: its one card draws them.
        if let Some(job) = &self.shown {
            let joined = match item {
                ThreadItem::Sketch(card) => self.is_part(job, &card.sketch),
                ThreadItem::Document(card) => self.is_part(job, &card.page),
                ThreadItem::Row { row: SessionRow::Draft { title, .. } } => self.is_part(job, &format!("draft:{title}")),
                _ => false,
            };
            if joined {
                return None;
            }
        }
        if let Some(line) = self.asking_line(item, page, look, cx) {
            return Some(line);
        }
        Some(match item {
            ThreadItem::Row { row } => return self.row(ix, row, page, look, now, window, cx),
            ThreadItem::Calls { id, rows, .. } => {
                // A dispute the agent called is one item, the record's, so its call is not drawn twice.
                let rows = match (after, rows.split_last()) {
                    (Some(ThreadItem::Row { row: SessionRow::Disputed { spotted: ipc::DisputeSpotted::Called, .. } }), Some((SessionRow::Tool { text, .. }, rest))) if super::calls::is_dispute(text) => rest,
                    _ => rows.as_slice(),
                };
                if rows.is_empty() {
                    return None;
                }
                self.calls(ix, id, rows, live, next, page, look, cx)
            }
            ThreadItem::Subagent { id, subagent, .. } => self.subagent(id, subagent, look, cx),
            ThreadItem::Checks { id, rows } => self.checks(ix, id, rows, page, look, now, cx),
            ThreadItem::FleetTurn { id, notice, rows, handled } => self.fleet_turn(ix, id, notice, rows, *handled, page, look, cx),
            ThreadItem::Sketch(card) => self.sketch(ix, card, page, look, now, cx),
            ThreadItem::File { id, path, name, .. } => self.file_row(id, path, name, look, cx),
            ThreadItem::Document(card) => self.document(ix, card, page, look, now, cx),
            ThreadItem::Plan(plan) => self.plan_card(ix, plan, page, look, now, cx),
            ThreadItem::Judged { id, at, artifact, .. } => self.judged_row(id, artifact, at, page, look, now, cx),
            ThreadItem::Change { id, at, what, from, to } => self.change(id, at, *what, from, to, look, now, cx),
            ThreadItem::NotStarted { id, at, cause, log } => self.not_started(ix, id, at, cause, log, page, look, now, cx),
            ThreadItem::ReadyToTry(card) => return self.ready_card(card, look, now, page),
            ThreadItem::Margin(card) => self.margin_round(card, look, cx),
            ThreadItem::Graph(item) => return self.graph_item(item, look, cx),
        })
    }

    /// What stands after the items (A1.4).
    fn extra(&self, head: &ipc::ThreadHead, items: &[ThreadItem], page: &Page, at: usize, look: &Look, now: DateTime<Local>, cx: &Context<Self>) -> Option<AnyElement> {
        Some(match page.extras.get(at)? {
            Extra::Plan(_) => self.plan_card(page.items + at, head.plan.as_ref()?, page, look, now, cx),
            Extra::Sketch(_) => self.sketch_pin(page.items + at, head.sketch.as_ref()?, page, look, cx),
            // The thread's last run, drawn as it is in place, with its keys and ids, so its folds and animations carry over.
            Extra::Live => match items.last()? {
                ThreadItem::Calls { id, rows, .. } if !rows.is_empty() => return Some(self.calls(page.items + at, id, rows, true, None, page, look, cx)),
                _ => return None,
            },
            Extra::Answer(key) => {
                let job = self.shown.as_ref()?;
                let answer = self.record(job, cx)?.answers.iter().find(|one| super::ask_line::answer_key(one) == *key)?;
                return Some(self.answer_card(answer, look, cx));
            }
            Extra::First(_) => return self.first_card(page.items + at, page, look, cx),
            Extra::Parts(artifact, revision) => return self.parts_card(page.items + at, artifact, *revision, false, false, page, look, cx),
            Extra::Judging(reading) => return Some(self.judging_card(reading, look, cx)),
            Extra::Pending(i) => {
                let one = page.pending.get(*i)?;
                let delivery = if one.failed { Delivery::NotSent(one.key) } else { Delivery::Sending };
                let words = self.you(page.items + at, page, &format!("pending:{}", one.key), &one.text, &[], &[], &one.tags, None, Some(delivery), false, false, None, None, look, now, cx);
                // His words to the Operator about another card than his last stand under an About row.
                let last = match i.checked_sub(1).and_then(|before| page.pending.get(before)) {
                    Some(before) => before.about.as_ref().map(|(card, _)| card.clone()),
                    None => self.about_before(items, items.len()),
                };
                match one.about.as_ref().filter(|(card, _)| self.beside_in() && last.as_ref() != Some(card)) {
                    Some((_, title)) => div().flex().flex_col().child(self.about_row(&format!("pending:{}", one.key), title, cx)).child(words).into_any_element(),
                    None => words,
                }
            }
            Extra::Raised(_) => return None,
            Extra::Working => {
                // Drawn with no Job shown too, as the line always was: it then says Thinking with no time.
                let id = self.shown.clone().unwrap_or_default();
                let job = self.record(&id, cx);
                let words = working_words(job.and_then(|job| job.activity.as_ref()).and_then(|activity| activity.now.as_deref()));
                let since = job.and_then(|job| job.turn_since.as_ref()).map(|since| since.as_str().to_string());
                let key = id.to_string();
                let time = since.map(|since| {
                    div().id("working-time").flex_none().font_family(mono(look)).text_color(look.color(token::FG_SUBTLE)).with_animation(
                        "working-count",
                        Animation::new(std::time::Duration::from_secs(1)).repeat(),
                        move |time, _| time.child(SharedString::from(elapsed_words(since.as_str(), &running_now(&key).to_rfc3339()).unwrap_or_default())),
                    )
                });
                // A pill the busy ring travels, as Pocket draws it: what the agent does, the turn's time, and Stop. With work running
                // past the line it grows into a card, that work listed under the line.
                // Stop's control with room around it, as the thread's other cards have. The Operator's talk holds no Stop
                // (it stands in its box's bar) and is short, so its line keeps the one-line height.
                let height = if self.beside_in() {
                    look.length(token::LEADING_SM) + look.length(token::SPACE_1) * 2.
                } else {
                    look.length(token::H_CONTROL_SM) + look.length(token::SPACE_2) * 2.
                };
                let behind = self.background_section(&id, true, look, cx);
                let radius = if behind.is_some() { look.length(token::RADIUS_LG) } else { height / 2. };
                let line = div()
                    .flex()
                    .min_w_0()
                    .items_center()
                    .gap(look.length(token::SPACE_2))
                    .h(height)
                    .pl(look.length(token::SPACE_4))
                    .pr(look.length(if self.beside_in() { token::SPACE_4 } else { token::SPACE_2 }))
                    .text_size(look.length(token::TEXT_XS))
                    .line_height(look.length(token::LEADING_SM))
                    .text_color(look.color(token::FG_MUTED))
                    .child(div().min_w_0().when(behind.is_some(), |words| words.flex_1()).truncate().child(words))
                    .children(time)
                    // The Operator's Stop stands in its box's bar.
                    .when(!self.beside_in(), |line| line.child(self.stop_button(look, cx)));
                let pill = labelled(
                    div()
                        .id("working")
                        .relative()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .when(behind.is_some(), |card| card.w_full().pb(look.length(token::SPACE_3)))
                        .rounded(radius)
                        .child(line)
                        .children(behind.map(|section| div().min_w_0().px(look.length(token::SPACE_4)).child(section)))
                        .child(crate::parts::ring::ring_overlay(look, "working-ring", radius, look.color(token::STATUS_RUNNING))),
                    Role::Status,
                    "Working",
                );
                div().flex().when(!self.beside_in(), |line| line.py(look.length(token::SPACE_2))).child(pill).into_any_element()
            }
            Extra::Background => return self.background_card(look, cx),
            Extra::Waiting => return self.waiting_card(&self.shown.clone()?, look, cx),
            Extra::End => return self.end_card(&self.shown.clone()?, look, cx),
            Extra::Ready => return self.ready_pinned(page.items + at, page, look, now, cx),
            Extra::WaitsFor => return self.waits_for_card(&self.shown.clone()?, look, cx),
            Extra::ClaimWaits => return self.claim_waits_card(&self.shown.clone()?, look, cx),
            Extra::Moving => return self.moving_card(&self.shown.clone()?, look, cx),
            Extra::SlotWait => return self.slot_wait_card(&self.shown.clone()?, look, cx),
            Extra::Spoken(card, _) => return self.spoken_card(*card, look, cx),
            Extra::MovedTo => {
                let id = self.shown.clone()?;
                // A Job that went to his other Mac says so as a move to another repository does; the Job is the same id there.
                if let Some(chip) = self.record(&id, cx).filter(|job| crate::move_to_mac::moved(job)).and_then(|_| crate::pairing::chip(crate::move_to_mac::went_to(crate::pairing::macs(cx)), cx)) {
                    return Some(self.moved_row(&id, "to", id.to_string(), Went::Mac(chip), look, cx));
                }
                let moved = self.moved(&id, "forked_to", cx)?;
                return Some(self.moved_row(&id, "to", moved.0, Went::Repository(self.repository_word(&moved.1, cx)), look, cx));
            }
            Extra::Refreshing => div()
                .flex()
                .py(look.length(token::SPACE_1))
                .child(labelled(
                    div().id("refreshing").flex_none().tooltip(tip("Loading new messages")).child(
                        glyph(look, "loader-circle", Size::Small, look.color(token::FG_MUTED)).with_animation(
                            "refreshing-turn",
                            Animation::new(look.duration(token::DURATION_PULSE)).repeat(),
                            |mark, delta| mark.with_transformation(gpui::Transformation::rotate(gpui::percentage(delta))),
                        ),
                    ),
                    Role::Image,
                    "Loading new messages",
                ))
                .into_any_element(),
        })
    }

    /// Where a moved Job went, at the foot of its thread, or where it came from, at the head of the new
    /// one (`MovedRow`): a press opens the other.
    fn moved_row(&self, id: &SharedString, way: &'static str, other: String, went: Went, look: &Look, cx: &Context<Self>) -> AnyElement {
        let said = match &went {
            Went::Repository(repository) => format!("Moved {way} {repository}"),
            Went::Mac(chip) => format!("Moved {way} {}", chip.name),
        };
        let press = div()
            .id(SharedString::from(format!("moved-{way}:{id}")))
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .min_w_0()
            .px(look.length(token::SPACE_3))
            .py(look.length(token::SPACE_2))
            .rounded(look.length(token::RADIUS_MD))
            .bg(look.color(token::BG_RAISED))
            .text_size(look.length(token::TEXT_XS))
            .line_height(look.length(token::LEADING_XS))
            .text_color(look.color(token::FG_MUTED))
            .cursor_pointer()
            .hover(|style| style.text_color(look.color(token::FG_DEFAULT)))
            .when(matches!(went, Went::Repository(_)), |press| press.child(glyph(look, "folder-git-2", Size::Small, look.color(token::FG_MUTED))))
            .child(format!("Moved {way}"))
            .child(match &went {
                Went::Repository(repository) => div().min_w_0().truncate().font_family(look.font_stack(token::FONT_MONO).into_iter().next().unwrap_or_default()).child(repository.clone()).into_any_element(),
                Went::Mac(chip) => crate::pairing::pill(look, SharedString::from(format!("moved-mac:{id}")), chip),
            })
            .child(glyph(look, "chevron-right", Size::Small, look.color(token::FG_MUTED)))
            .on_click(cx.listener(move |this, _, _, cx| this.open_job(other.clone(), cx)));
        div().w_full().flex().child(labelled(press, Role::Button, said)).into_any_element()
    }

    /// A card the next slice draws whole: its kind, and what it is about, in its place.
    pub(super) fn card(&self, id: &str, kind: &str, about: Option<&String>, icon: &'static str, look: &Look) -> AnyElement {
        let said = match about {
            Some(about) => format!("{kind}: {about}"),
            None => kind.to_string(),
        };
        labelled(
            div()
                .id(SharedString::from(format!("card:{id}")))
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .w_full()
                .px(look.length(token::SPACE_4))
                .py(look.length(token::SPACE_3))
                .rounded(look.length(token::RADIUS_LG))
                .bg(look.color(token::FG_DEFAULT).opacity(0.04))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::FG_DEFAULT).opacity(0.07))
                .text_size(look.length(token::TEXT_SM))
                .line_height(look.length(token::LEADING_SM))
                .text_color(look.color(token::FG_DEFAULT))
                .child(glyph(look, icon, Size::Mark, look.color(token::FG_MUTED)))
                .child(div().flex_1().min_w_0().truncate().child(said.clone())),
            Role::Row,
            said,
        )
        .into_any_element()
    }

    /// The person's words: a bubble at the right, its band under it (A2.1).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn you(
        &self,
        ix: usize,
        page: &Page,
        id: &str,
        text: &str,
        files: &[ipc::SentFile],
        sketches: &[ipc::SentSketch],
        tags: &[SessionTag],
        at: Option<&ipc::Instant>,
        delivery: Option<Delivery>,
        queued: bool,
        editable: bool,
        edited: Option<&ipc::Instant>,
        aside: Option<&str>,
        look: &Look,
        now: DateTime<Local>,
        cx: &Context<Self>,
    ) -> AnyElement {
        let (said, debug) = split_debug(text);
        let debug = debug.map(|facts| {
            let key = format!("debug:{id}");
            let open = page.opened.contains(&key);
            let head = vec![
                glyph(look, if open { "chevron-down" } else { "chevron-right" }, Size::Small, look.color(token::FG_MUTED)).into_any_element(),
                div().child("Debug info").into_any_element(),
            ];
            self.fold(ix, key.clone(), "Debug info".into(), head, Some(self.prose(key, facts, look, cx)), page, look, cx)
        });
        let band = div()
            .flex()
            .items_center()
            .justify_end()
            .gap(look.length(token::SPACE_2))
            .px(look.length(token::SPACE_2))
            .text_color(look.color(token::FG_SUBTLE))
            .when(delivery == Some(Delivery::Sending), |band| {
                band.child(labelled(
                    div()
                        .id(SharedString::from(format!("sending:{id}")))
                        .child(
                            svg()
                                .path(icon_path("loader-circle"))
                                .flex_none()
                                .size(look.length(token::SPACE_3))
                                .text_color(look.color(token::FG_SUBTLE))
                                .with_animation(
                                    SharedString::from(format!("sending-turn:{id}")),
                                    Animation::new(look.duration(token::DURATION_PULSE)).repeat(),
                                    |mark, delta| mark.with_transformation(Transformation::rotate(gpui::percentage(delta))),
                                ),
                        )
                        .tooltip(tip("Sending")),
                    Role::Image,
                    "Sending",
                ))
            })
            // Fleet did not take it: a cross, as `Delivery` draws one.
            .when(matches!(delivery, Some(Delivery::NotSent(_))), |band| {
                band.child(labelled(
                    div()
                        .id(SharedString::from(format!("not-sent:{id}")))
                        .flex()
                        .child(glyph(look, "x", Size::Small, look.color(token::FG_SUBTLE)))
                        .tooltip(tip("Not sent")),
                    Role::Image,
                    "Not sent",
                ))
            })
            .when(queued, |band| {
                band.child(
                    div()
                        .id(SharedString::from(format!("queued:{id}")))
                        .flex()
                        .items_center()
                        .gap(look.length(token::SPACE_1))
                        .text_size(look.length(token::TEXT_2XS))
                        .line_height(look.length(token::LEADING_2XS))
                        .text_color(look.color(token::FG_MUTED))
                        .child(glyph(look, "clock", Size::Small, look.color(token::FG_MUTED)))
                        .child("Queued")
                        .tooltip(tip("Queued until the subagent returns")),
                )
            })
            .when_some(edited, |band, edited| {
                let said = clock(edited.as_str(), now).map_or_else(|| "Edited".to_string(), |when| format!("Edited {when}"));
                band.child(labelled(
                    div()
                        .id(SharedString::from(format!("edited:{id}")))
                        .text_size(look.length(token::TEXT_2XS))
                        .line_height(look.length(token::LEADING_2XS))
                        .text_color(look.color(token::FG_MUTED))
                        .child("edited")
                        .tooltip(tip(said)),
                    Role::Group,
                    "Edited",
                ))
            })
            .children(at.map(|at| self.stamp(at, look, now, false, cx)));
        let (said_parts, loose) = place_tags(said, tags);
        // What the message was sent with, under its words inside the bubble (`Sent`): each picture drawn, the
        // other files, the sketches and the tags the words did not place as chips, each after its kind.
        let sent = (!files.is_empty() || !sketches.is_empty() || !loose.is_empty()).then(|| {
            div()
                .flex()
                .flex_wrap()
                .items_start()
                .gap(look.length(token::SPACE_2))
                .children(files.iter().map(|file| {
                    self.picture_tile(file, look, cx).unwrap_or_else(|| self.chip(None, &file.name, look).into_any_element())
                }))
                .children(sketches.iter().map(|one| {
                    let said = format!("Sketch · {}", one.title);
                    labelled(self.chip(Some("Sketch"), &one.title, look).id(SharedString::from(format!("sketch:{id}:{}", one.id))), Role::Group, said).into_any_element()
                }))
                .children(loose.iter().map(|tag| {
                    let said = format!("{} · {}", tag_kind(tag.kind), tag.title);
                    labelled(self.chip(Some(tag_kind(tag.kind)), &tag.title, look).id(SharedString::from(format!("loose:{id}:{}", tag.id))), Role::Group, said).into_any_element()
                }))
        });
        // Where Fleet did not take it, Retry sends it again; gone while it goes.
        let retry = match delivery {
            Some(Delivery::NotSent(key)) => self.shown.clone().map(|job| {
                div().flex().child(labelled(
                    super::acts::button(look, SharedString::from(format!("retry:{id}")), "Retry", super::acts::Tone::Secondary, false, None, true)
                        .h(look.length(token::H_CONTROL_SM))
                        .px(look.length(token::SPACE_2))
                        .text_size(look.length(token::TEXT_XS))
                        .line_height(look.length(token::LEADING_XS))
                        .on_click(cx.listener(move |this, _, window, cx| this.retry(&job, key, window, cx))),
                    Role::Button,
                    "Retry",
                ))
            }),
            _ => None,
        };
        let editing = editable.then(|| self.edit_box(id, look, cx)).flatten();
        let open = editing.is_some();
        // A question of his that a reply answers carries that answer folded under his words (`questions.rs`).
        let answer = (!open).then(|| self.folded_answer(page, id, look, now, cx)).flatten();
        let words = match editing {
            Some(field) => field,
            None => match said_parts {
                // Where his words place a tag, the tag is a chip in its line (`armada-session-said`).
                Some(parts) => {
                    let words = self.prose_tagged(format!("you:{id}"), &tagged_words(&parts, tags), token::FG_DEFAULT, tags, look, cx);
                    self.block(page, id, labelled(div().id(SharedString::from(format!("said:{id}"))).child(words), Role::Group, "Message said").into_any_element(), cx)
                }
                None => self.block(page, id, self.prose(format!("you:{id}"), said, look, cx), cx),
            },
        };
        let kind = self.kind_chip(page, id, look, cx);
        let region = div()
            .id(SharedString::from(format!("you:{id}")))
            .flex()
            .flex_col()
            .items_end()
            .when(delivery == Some(Delivery::Sending), |row| row.opacity(0.6));
        let region = if editable {
            let spot = self.spot(page, &format!("you:{id}"), cx);
            let region = region.track_focus(&spot.focus);
            self.menu_on(region, &spot, "Your message", spot.focus.clone(), Rc::new(super::edit::entries), self.edit_pick(ix, id, text), cx)
        } else {
            region
        };
        // A told side question says where his words came from; a press opens it in the side chat.
        let from_side = aside.map(|aside_id| {
            let aside_id = aside_id.to_string();
            labelled(
                div()
                    .id(SharedString::from(format!("told-aside:{id}")))
                    .track_focus(&self.spot(page, &format!("told-aside:{id}"), cx).focus)
                    .pb(look.length(token::SPACE_1))
                    .px(look.length(token::SPACE_2))
                    .text_size(look.length(token::TEXT_XS))
                    .line_height(look.length(token::LEADING_XS))
                    .text_color(look.color(token::FG_MUTED))
                    .cursor_pointer()
                    .hover(|style| style.text_color(look.color(token::FG_DEFAULT)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.open_aside(&aside_id, window, cx)
                    }))
                    .child("You, from side chat"),
                Role::Button,
                "You, from side chat",
            )
        });
        labelled(
            region
                .children(from_side)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_end()
                        .gap(look.length(token::SPACE_2))
                        .min_w_0()
                        .max_w(relative(0.8))
                        // Open for new words, the bubble takes the room it may, so the box is not a sliver.
                        .when(open, |column| column.w(relative(0.8)).items_stretch())
                        .child(labelled(
                            bubble(look)
                                .id(SharedString::from(format!("words:{id}")))
                                .when(open, |words| words.border(look.length(token::BORDER_WIDTH)).border_color(look.color(token::FOCUS_RING)))
                                .child(words)
                                .children(debug)
                                .children(sent)
                                .children(retry)
                                .children(answer),
                            Role::Group,
                            "Message words",
                        ))
                        .children(kind)
                        .child(band),
                ),
            Role::Region,
            "Your message",
        )
        .into_any_element()
    }

}

/// His words' bubble, as the thread draws it: the Operator's talk draws his words in the same one.
pub(crate) fn bubble(look: &Look) -> gpui::Div {
    div()
        // Held to the column, so a long line or list item wraps inside it rather than widening the bubble past the thread's edge.
        .min_w_0()
        .max_w_full()
        .px(look.length(token::SPACE_4) + look.length(token::SPACE_1))
        .py(look.length(token::SPACE_3))
        .rounded(look.length(token::RADIUS_LG))
        .bg(look.color(token::FG_DEFAULT).opacity(0.07))
        .flex()
        .flex_col()
        .gap(look.length(token::SPACE_2))
}

impl JobView {
    /// A name drawn as a read-only chip: a file, or a tag the words did not place after its kind.
    fn chip(&self, from: Option<&str>, said: &str, look: &Look) -> gpui::Div {
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_1))
            .max_w_full()
            .overflow_hidden()
            .px(look.length(token::SPACE_2))
            .py(look.length(token::SPACE_1))
            .rounded(look.length(token::RADIUS_SM))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_DEFAULT))
            .bg(look.color(token::BG_SUNKEN))
            .text_size(look.length(token::TEXT_XS))
            .line_height(look.length(token::LEADING_XS))
            .text_color(look.color(token::FG_DEFAULT))
            .children(from.map(|from| div().flex_none().text_color(look.color(token::FG_SUBTLE)).child(format!("{from} ·"))))
            .child(div().min_w_0().truncate().child(said.to_string()))
    }

    /// The agent's words, with the bar under them that shows on hover (A2.3).
    #[allow(clippy::too_many_arguments)]
    fn agent(&self, id: &str, text: &str, at: &ipc::Instant, page: &Page, look: &Look, now: DateTime<Local>, window: &Window, cx: &Context<Self>) -> AnyElement {
        let group = SharedString::from(format!("agent:{id}"));
        let judge = self.judge_on_reply(id, page, look, cx);
        let (judge_press, judge_notes) = judge.map_or((None, None), |judge| (Some(judge.press), judge.notes));
        div()
            .group(group)
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_2))
            .min_w_0()
            .child(labelled(div().id(SharedString::from(format!("agent-words:{id}"))).child(self.block(page, id, self.prose(format!("agent:{id}"), text, look, cx), cx)), Role::Group, "Agent message"))
            .child(self.message_bar(id, text, at, judge_press, page, look, now, window, cx))
            .children(judge_notes)
            .into_any_element()
    }

    /// Over the first of the Operator's words after anything he said: its round mark and its name in its hue, so a reply on All
    /// is never read as another Operator's. None in a Job's thread, and over the words that follow its own.
    fn reply_head(&self, ix: usize, id: &str, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let who = self.beside_in().then(|| self.beside.as_ref()?.who.clone()).flatten()?;
        let items = self.shown.as_ref().and_then(|job| self.thread(job, cx)).map_or(&[][..], |held| held.items.as_slice());
        let before = items[..ix.min(items.len())].iter().rev().find_map(|item| match item {
            // Fleet's notices to the Operator are not drawn in its talk.
            ThreadItem::Row { row: SessionRow::Message { from: SessionVoice::You, notice: Some(_), .. } } => None,
            ThreadItem::Row { row: SessionRow::Message { from, .. } } => Some(matches!(from, SessionVoice::Agent)),
            _ => None,
        });
        (before != Some(true)).then(|| labelled(div().id(SharedString::from(format!("reply-head:{id}"))).flex().child(who.signed(&format!("reply:{id}"), look)), Role::Group, format!("Reply from {}", who.name)).into_any_element())
    }

    /// The person's act: an approval or an answer, drawn as his own bubble on the right (his pick, 13 Nov): a
    /// gold band with the act's glyph and time, what it answers quoted in quiet sans, then his answer.
    fn did(&self, id: &str, act: Act<'_>, at: &ipc::Instant, look: &Look, now: DateTime<Local>, cx: &Context<Self>) -> AnyElement {
        let quoted = if matches!(act, Act::Done { .. }) { "To do" } else { "Question" };
        let (label, icon, target, said) = match act {
            Act::Approved(address) => ("You approved", "check", approved_name(address, &self.shown.as_ref().map(|job| self.thread_rows(job, cx)).unwrap_or_default()), ""),
            Act::Shipped(address) => ("You shipped", "check", approved_name(address, &self.shown.as_ref().map(|job| self.thread_rows(job, cx)).unwrap_or_default()), ""),
            Act::Answered { target, said } => ("You answered", "reply", target.to_string(), said),
            Act::Done { target, said } => ("Completed", "square-check-big", target.to_string(), said),
        };
        let you = look.color(token::YOU);
        let edge = look.color(token::YOU_EDGE);
        // A narrow bubble puts the time on a line of its own rather than cutting it.
        let band = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(look.length(token::SPACE_2))
            .gap_y(look.length(token::SPACE_1))
            .px(look.length(token::SPACE_3))
            .py(look.length(token::SPACE_1) * 1.5)
            .bg(you.opacity(0.1))
            .border_b(look.length(token::BORDER_WIDTH))
            .border_color(edge)
            .text_size(look.length(token::TEXT_XS))
            .line_height(look.length(token::LEADING_XS))
            .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
            .text_color(you)
            .child(glyph(look, icon, Size::Small, you))
            .child(div().flex_none().whitespace_nowrap().child(label))
            .child(div().flex_1())
            .child(div().flex_none().whitespace_nowrap().child(self.stamp(at, look, now, true, cx)));
        let quote = (!target.is_empty()).then(|| {
            labelled(
                div()
                    .id(SharedString::from(format!("did-quote:{id}")))
                    .mx(look.length(token::SPACE_3))
                    .mt(look.length(token::SPACE_2) + look.length(token::SPACE_1) * 0.5)
                    .pl(look.length(token::SPACE_2) + look.length(token::SPACE_1) * 0.5)
                    .border_l(look.length(token::BORDER_WIDTH) * 2.)
                    .border_color(look.color(token::BORDER_DEFAULT))
                    .text_size(look.length(token::TEXT_SM))
                    .line_height(look.length(token::LEADING_SM))
                    .text_color(look.color(token::FG_MUTED))
                    .child(target),
                Role::Group,
                quoted,
            )
        });
        let answer = (!said.is_empty()).then(|| {
            div()
                .px(look.length(token::SPACE_3))
                .pt(look.length(token::SPACE_2))
                .text_size(look.length(token::TEXT_BASE))
                .line_height(look.length(token::LEADING_BASE))
                .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                .text_color(look.color(token::FG_DEFAULT))
                .child(said.to_string())
        });
        div()
            .flex()
            .justify_end()
            .child(labelled(
                div()
                    .id(SharedString::from(format!("did:{id}")))
                    .flex()
                    .flex_col()
                    .flex_none()
                    .max_w(relative(0.8))
                    .pb(look.length(token::SPACE_3))
                    .overflow_hidden()
                    .rounded(look.length(token::RADIUS_LG))
                    .border(look.length(token::BORDER_WIDTH))
                    .border_color(edge)
                    .bg(look.color(token::BG_RAISED))
                    .child(band)
                    .children(quote)
                    .children(answer),
                Role::Region,
                label,
            ))
            .into_any_element()
    }

    /// The messages, from the person, the agent and another Job (A2).
    pub(super) fn message(&self, ix: usize, row: &SessionRow, page: &Page, look: &Look, now: DateTime<Local>, window: &Window, cx: &Context<Self>) -> Option<AnyElement> {
        Some(match row {
            // Fleet's notices to the Operator are not his words, and its talk leaves them out.
            SessionRow::Message { from: SessionVoice::You, notice: Some(_), .. } if self.beside_in() => return None,
            SessionRow::Message { id, at, from: SessionVoice::You, text, files, sketches, tags, queued, edited_at, aside, .. } => {
                if let Some(act) = act_of(text) {
                    return Some(self.did(id, act, at, look, now, cx));
                }
                let text = page.edits.get(id).unwrap_or(text);
                // His words to the Operator carry the card they are about in a tag: an About row stands over them where the
                // talk turns to another card, and the words are drawn without it.
                let tagged = self.beside_in().then(|| crate::operator::talk::tag_of(text)).flatten();
                let Some((card, title, words)) = tagged else {
                    return Some(self.you(ix, page, id, text, files, sketches, tags, Some(at), None, *queued, true, edited_at.as_ref(), aside.as_deref(), look, now, cx));
                };
                let items = self.shown.as_ref().and_then(|job| self.thread(job, cx)).map_or(&[][..], |held| held.items.as_slice());
                let turned = self.about_before(items, ix).as_deref() != Some(card);
                let words = self.you(ix, page, id, words, files, sketches, tags, Some(at), None, *queued, true, edited_at.as_ref(), aside.as_deref(), look, now, cx);
                if !turned {
                    return Some(words);
                }
                div().flex().flex_col().child(self.about_row(id, title, cx)).child(words).into_any_element()
            }
            SessionRow::Message { id, at, from: SessionVoice::Agent, text, .. } => {
                let words = self.agent(id, text, at, page, look, now, window, cx);
                match self.reply_head(ix, id, look, cx) {
                    Some(head) => div().flex().flex_col().gap(look.length(token::SPACE_2)).child(head).child(words).into_any_element(),
                    None => words,
                }
            }
            SessionRow::Message { id, at, from: SessionVoice::Session { id: sender, title, .. }, text, notice, .. } => {
                // At a narrow width the id gives way faster than the title, so the title stays. Squeezed to
                // fewer than a few characters it leaves the band, and comes back once the band has that much
                // more room than it had then. Both widths are the last frame's.
                let band_spot = self.spot(page, &format!("from:{id}"), cx);
                let id_spot = self.spot(page, &format!("from-id:{id}"), cx);
                let few = {
                    let start: String = sender.chars().take(4).chain(std::iter::once('…')).collect();
                    let font = gpui::font(mono(look));
                    window.text_system().shape_line(start.clone().into(), look.length(token::TEXT_2XS), &[gpui::TextRun { len: start.len(), font, ..Default::default() }], None).width
                };
                let (band_wide, id_wide) = (band_spot.bounds.get().size.width, id_spot.bounds.get().size.width);
                let cramped_key = format!("from-id:{id}");
                let mut cramped = page.keys.cramped.borrow_mut();
                let shows_id = match cramped.get(&cramped_key).copied() {
                    Some(then) if band_wide <= then + few => false,
                    Some(_) => {
                        cramped.remove(&cramped_key);
                        true
                    }
                    None if band_wide > gpui::px(0.) && id_wide < few => {
                        cramped.insert(cramped_key, band_wide);
                        false
                    }
                    None => true,
                };
                drop(cramped);
                let measure = |cell: Rc<Cell<gpui::Bounds<gpui::Pixels>>>| {
                    canvas(
                        move |bounds, window, _| {
                            if cell.get().size.width != bounds.size.width {
                                cell.set(bounds);
                                window.refresh();
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                };
                let band = div()
                    .relative()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_2))
                    .w_full()
                    .px(look.length(token::SPACE_3))
                    .py(look.length(token::SPACE_1))
                    .bg(look.color(token::ACCENT_FAINT))
                    .text_size(look.length(token::TEXT_XS))
                    .line_height(look.length(token::LEADING_SM))
                    .text_color(look.color(token::FG_DEFAULT))
                    .child(measure(band_spot.bounds.clone()))
                    .child(glyph(look, "square-terminal", Size::Small, look.color(token::FG_MUTED)))
                    .when(shows_id, |band| {
                        band.child(
                            div()
                                .relative()
                                .min_w_0()
                                .flex_shrink(4.)
                                .truncate()
                                .font_family(mono(look))
                                .text_size(look.length(token::TEXT_2XS))
                                .text_color(look.color(token::FG_MUTED))
                                .child(sender.clone())
                                .child(measure(id_spot.bounds.clone())),
                        )
                    })
                    .child(
                        div()
                            .flex_auto()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                            .child(title.clone()),
                    )
                    .child(self.stamp(at, look, now, true, cx));
                let band = if sender == "fleet" {
                    labelled(band.id(SharedString::from(format!("from:{id}"))).track_focus(&band_spot.focus), Role::Button, format!("Fleet notice {title}")).into_any_element()
                } else {
                    self.opens(sender, format!("from:{id}"), format!("Open Job {title}"), cx, band)
                };
                let card_spot = self.spot(page, &format!("from-card:{id}"), cx);
                let said = page.cards.said.get(&format!("notice:{id}")).cloned();
                let card = div()
                    .id(SharedString::from(format!("from-card:{id}")))
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .rounded(look.length(token::RADIUS_MD))
                    .border(look.length(token::BORDER_WIDTH))
                    .border_color(look.color(token::ACCENT))
                    .bg(look.color(token::BG_RAISED))
                    .child(band)
                    .child(
                        div()
                            .px(look.length(token::SPACE_3))
                            .py(look.length(token::SPACE_2))
                            .child(self.block(page, id, self.prose(format!("from:{id}"), text, look, cx), cx)),
                    )
                    .children(said.map(|why| refusal(look, &format!("notice:{id}"), why)));
                let card = if sender == "fleet" {
                    self.menu_on(
                        card,
                        &card_spot,
                        "Fleet notice",
                        band_spot.focus.clone(),
                        Rc::new({
                            let word = notice.clone();
                            move || notice_entries(word.as_deref())
                        }),
                        self.notice_pick(&format!("notice:{id}"), text.clone(), Some(at.clone()), notice.clone()),
                        cx,
                    )
                } else {
                    card
                };
                labelled(card, Role::Region, format!("Message from {title}")).into_any_element()
            }
            _ => return None,
        })
    }
}

/// The words before a line that reads `## Debug info`, and the facts after it.
pub(super) fn split_debug(text: &str) -> (&str, Option<&str>) {
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        if line.trim_end_matches(['\r', '\n']) == "## Debug info" {
            let facts = text[at + line.len()..].trim();
            return (text[..at].trim_end(), Some(facts).filter(|facts| !facts.is_empty()));
        }
        at += line.len();
    }
    (text, None)
}

/// How long a block's Copy reads "Copied" after a press, as the message bar's.
const CODE_COPIED_FOR: std::time::Duration = std::time::Duration::from_millis(1500);

/// Copy over a fenced block's corner, as Electron's `CopyAct`: shown while the pointer is on the
/// words, a check and "Copied" for a moment after a press. The fence's closing newline is not copied.
fn code_copy(look: &Look, job: String, key: String, base: usize) -> impl Fn(&gpui_base::text::CodeBlock, &mut Window, &mut gpui::App) -> AnyElement + Send + Sync + 'static {
    let (size, glyph_size, radius) = (look.length(token::H_CONTROL_SM), look.length(token::SPACE_4), look.length(token::RADIUS_MD));
    let (ink, hover) = (look.color(token::FG_SUBTLE), look.color(token::BG_HOVER));
    move |block, window, cx| {
        let at = block.span.map(|span| span.start).unwrap_or_default();
        let copied = window.use_keyed_state(ElementId::Name(format!("code-copied:{at}").into()), cx, |_, _| false);
        let shown = *copied.read(cx);
        let name: SharedString = if shown { "Copied" } else { "Copy" }.into();
        let code = block.code().trim_end_matches('\n').to_string();
        let copy = labelled(
            div()
                .id("copy")
                .flex()
                .items_center()
                .justify_center()
                .size(size)
                .rounded(radius)
                .cursor_pointer()
                .opacity(if shown { 1. } else { 0. })
                .group_hover(PROSE_GROUP, |style| style.opacity(1.))
                .hover(|style| style.bg(hover))
                .tooltip(tip(name.clone()))
                .child(svg().path(icon_path(if shown { "check" } else { "copy" })).size(glyph_size).text_color(ink))
                .on_click(move |_, _, cx| {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(code.clone()));
                    copied.update(cx, |copied, cx| {
                        *copied = true;
                        cx.notify();
                    });
                    let copied = copied.clone();
                    cx.spawn(async move |cx| {
                        cx.background_executor().timer(CODE_COPIED_FOR).await;
                        copied.update(cx, |copied, cx| {
                            *copied = false;
                            cx.notify();
                        });
                    })
                    .detach();
                }),
            Role::Button,
            name,
        )
        .into_any_element();
        // Run beside Copy on a shell block, as Electron's `RunnableBlock` (`terminal::run`).
        let (start, end) = block.span.map_or((0, 0), |span| (base + span.start, base + span.end));
        let command = crate::terminal::run::command_of(block.lang().as_deref(), &block.code());
        let look = cx.look().clone();
        crate::terminal::run::block_acts(&job, format!("{key}{}{start}", crate::terminal::run::AT), end, command, copy, PROSE_GROUP, &look, cx)
    }
}

/// The group a message's words hover as, so a block's Copy shows while the pointer is on them.
const PROSE_GROUP: &str = "prose";

/// Where one of his messages stands while Fleet has not taken it (`Delivery`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Delivery {
    Sending,
    /// Fleet did not take it; the pending message's key, for Retry.
    NotSent(u64),
}

/// One stretch of his words: as written, or a tag at the place it was written.
#[derive(Debug, PartialEq)]
pub(super) enum Said<'a> {
    Words(&'a str),
    Tag(&'a SessionTag),
}

/// His words with each tag at its `@title`, found in order after the one before (`placeTags`): `None`
/// where no tag is found, and the tags that were not.
pub(super) fn place_tags<'a>(text: &'a str, tags: &'a [SessionTag]) -> (Option<Vec<Said<'a>>>, Vec<&'a SessionTag>) {
    let mut parts = Vec::new();
    let mut loose = Vec::new();
    let mut from = 0;
    for tag in tags {
        let needle = format!("@{}", tag.title);
        match text[from..].find(&needle) {
            None => loose.push(tag),
            Some(found) => {
                let at = from + found;
                if at > from {
                    parts.push(Said::Words(&text[from..at]));
                }
                parts.push(Said::Tag(tag));
                from = at + needle.len();
            }
        }
    }
    if parts.is_empty() {
        return (None, loose);
    }
    if from < text.len() {
        parts.push(Said::Words(&text[from..]));
    }
    (Some(parts), loose)
}

/// What a tag's kind is called (`TAG_KIND`).
pub(super) fn tag_kind(kind: TagKind) -> &'static str {
    match kind {
        TagKind::Session => "Job",
        TagKind::PullRequest => "Pull request",
        TagKind::Branch => "Branch",
        TagKind::Issue => "Issue",
        TagKind::Report => "Reported bug",
        TagKind::Terminal => "Terminal",
        TagKind::Tool => "Tool",
        TagKind::Request => "Request",
        TagKind::Feature => "Feature",
    }
}

/// What marks a tag in the markdown his words are drawn from: inline code that reads this and the tag's place.
const TAG_MARK: char = '\u{E000}';

/// His words with each placed tag written as its mark, a Job's inside a link to it, so the markdown carries it.
fn tagged_words(parts: &[Said], tags: &[SessionTag]) -> String {
    let mut words = String::new();
    for part in parts {
        match part {
            Said::Words(text) => words.push_str(text),
            Said::Tag(tag) => {
                let at = tags.iter().position(|one| std::ptr::eq(one, *tag)).unwrap_or_default();
                match tag.kind {
                    TagKind::Session => words.push_str(&format!("[`{TAG_MARK}{at}`](armada-ref:session/{})", tag.id)),
                    _ => words.push_str(&format!("`{TAG_MARK}{at}`")),
                }
            }
        }
    }
    words
}

/// The markdown extension that draws each tag's mark as its chip.
fn tag_extensions(tags: &[SessionTag], look: &Look) -> MarkdownExtensions {
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    for tag in tags {
        std::hash::Hash::hash(&(&tag.id, &tag.title, tag_kind(tag.kind)), &mut hash);
    }
    let revision = std::hash::Hasher::finish(&hash) | 1;
    MarkdownExtensions::default().plugin(TagPlugin { tags: tags.to_vec(), paint: TagPaint::of(look), tools: super::ask_tools::painted(look) }).parser_revision(revision)
}

/// The look an `InlineTag` chip is drawn with, read once so the plugin holds no `Look`.
#[derive(Clone, Copy)]
struct TagPaint {
    accent: Hsla,
    ink: Hsla,
    glyph: Hsla,
    border: Hsla,
    fill: Hsla,
    gap: gpui::Pixels,
    pad: gpui::Pixels,
    radius: gpui::Pixels,
    rule: gpui::Pixels,
    size: gpui::Pixels,
    leading: gpui::Pixels,
    icon: gpui::Pixels,
}

impl TagPaint {
    fn of(look: &Look) -> Self {
        TagPaint {
            accent: look.color(token::ACCENT),
            ink: look.color(token::FG_DEFAULT),
            glyph: look.color(token::FG_MUTED),
            border: look.color(token::BORDER_DEFAULT),
            fill: look.color(token::BG_RAISED),
            gap: look.length(token::SPACE_1),
            pad: look.length(token::SPACE_1),
            radius: look.length(token::RADIUS_MD),
            rule: look.length(token::BORDER_WIDTH),
            size: look.length(token::TEXT_XS),
            leading: look.length(token::LEADING_XS),
            icon: Size::Small.of(look),
        }
    }
}

/// A tag in his words as `InlineTag` draws it: its kind's glyph and title in one unit. A Job's is accent, a link
/// the markdown carries, with its kind and title on hover.
struct TagPlugin {
    tags: Vec<SessionTag>,
    paint: TagPaint,
    /// Each of Armada's tools by id, with its glyph and hue: a tool's chip is tinted in it.
    tools: Vec<(&'static str, &'static str, Hsla)>,
}

impl MarkdownPlugin for TagPlugin {
    fn name(&self) -> &str {
        "armada-tag"
    }

    fn parse(&self, node: &markdown_ast::Node, _: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        let markdown_ast::Node::InlineCode(code) = node else { return None };
        let tag = self.tags.get(code.value.strip_prefix(TAG_MARK)?.parse::<usize>().ok()?)?;
        let said = format!("@{}", tag.title);
        Some(MarkdownNode::new("armada-tag", tag.clone()).text(said.clone()).markdown(said).accessibility_label(tag.title.clone()))
    }

    fn render_inline(&self, node: &MarkdownNode, _: &InlineRenderContext, _: &mut Window, _: &mut App) -> Option<InlineElement> {
        let tag = node.data::<SessionTag>()?;
        let paint = self.paint;
        let link = tag.kind == TagKind::Session;
        let ink = if link { paint.accent } else { paint.ink };
        let tool = match tag.kind {
            TagKind::Tool => self.tools.iter().find(|(id, ..)| *id == tag.id),
            TagKind::Request => self.tools.iter().find(|(id, ..)| *id == super::ask_tools::API_CLIENT),
            _ => None,
        };
        // A request's chip reads its tool and its name.
        let words = if tag.kind == TagKind::Request { super::ask_tools::request_words(&tag.title) } else { tag.title.clone() };
        let glyph = tool.map_or(tag_glyph(tag.kind), |(_, glyph, _)| *glyph);
        let (edge, fill, glyph_ink) = match tool {
            Some((_, _, hue)) => (hue.opacity(0.6), hue.opacity(0.16), *hue),
            None => (paint.border, paint.fill, if link { ink } else { paint.glyph }),
        };
        let chip = div()
            .id(SharedString::from(format!("tag:{}:{}", tag_kind(tag.kind), tag.id)))
            .flex()
            .items_center()
            .gap(paint.gap)
            .px(paint.pad)
            .rounded(paint.radius)
            .border(paint.rule)
            .border_color(edge)
            .bg(fill)
            .text_size(paint.size)
            .line_height(paint.leading)
            .text_color(ink)
            .text_decoration_0()
            .text_decoration_color(gpui::transparent_black())
            .whitespace_nowrap()
            .child(svg().path(icon_path(glyph)).flex_none().size(paint.icon).text_color(glyph_ink))
            .child(words.clone());
        let chip = if link {
            labelled(chip.cursor_pointer().tooltip(tip(format!("{} · {}", tag_kind(tag.kind), tag.title))), Role::Link, words).into_any_element()
        } else {
            labelled(chip, Role::Group, words).into_any_element()
        };
        Some(InlineElement::new(chip))
    }
}

/// A tag kind's glyph (`TAG_GLYPH`).
fn tag_glyph(kind: TagKind) -> &'static str {
    match kind {
        TagKind::Session => "square-terminal",
        TagKind::PullRequest => "git-pull-request",
        TagKind::Branch => "git-branch",
        TagKind::Issue => "ticket",
        TagKind::Report => "bug",
        TagKind::Terminal => "terminal",
        TagKind::Tool => "wrench",
        TagKind::Request => "arrow-right-left",
        TagKind::Feature => "layers",
    }
}

/// The working line's words: what Fleet says the Job is doing now, as its Jobs list row says it, or
/// Thinking where Fleet names nothing.
fn working_words(doing: Option<&str>) -> SharedString {
    doing.map(str::trim).filter(|doing| !doing.is_empty()).map_or_else(|| SharedString::from("Thinking"), |doing| SharedString::from(doing.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Job's working line as the thread draws it: the Working status's bounds, and where Stop stands in it.
    fn working_line(cx: &mut gpui::VisualTestContext) -> Option<(gpui::Bounds<gpui::Pixels>, Vec<gpui::Bounds<gpui::Pixels>>)> {
        cx.update(|window, cx| {
            let book = cx.global::<crate::labels::LabelBook>();
            let drawn = book.drawn(window.window_handle().window_id());
            let pill = drawn.iter().find(|one| one.role == Role::Status && one.name == "Working")?;
            let stops = drawn.iter().filter(|one| one.role == Role::Button && one.name == "Stop" && pill.bounds.contains(&one.bounds.center())).map(|one| one.bounds).collect();
            Some((pill.bounds, stops))
        })
    }

    /// The owner-fixes scenario's working Job with `turn_since` and `activity.now` set as given, drawn.
    fn working_job(cx: &mut gpui::TestAppContext, since: Option<&str>, now: Option<&str>) -> Option<(gpui::Bounds<gpui::Pixels>, Vec<gpui::Bounds<gpui::Pixels>>)> {
        let (_, cx) = crate::job_view::parts_fold::rooted_job(cx, "owner-fixes", "mock-02", gpui::size(gpui::px(1400.), gpui::px(900.)), |jobs| {
            let one = jobs.iter_mut().find(|one| one.id.as_str() == "mock-02").expect("the working Job of the owner-fixes scenario");
            one.turn_since = since.map(ipc::Instant::carried);
            one.activity = Some(ipc::SessionActivity { now: now.map(str::to_string), ..Default::default() });
        });
        crate::job_view::parts_fold::redraw(cx);
        working_line(cx)
    }

    /// The pill is one Working status holding the activity words, the turn's time and a Stop that names itself: a pill with a
    /// word, not the square the line drew before.
    #[gpui::test]
    fn the_working_line_is_a_pill_holding_the_words_the_turns_time_and_a_labelled_stop(cx: &mut gpui::TestAppContext) {
        let words = "Reading packages/components/src/PageVotes/page_votes.rs";
        let bare = working_job(cx, None, None).expect("a working Job draws the Working status");
        let with_time = working_job(cx, Some("2026-11-30T09:00:00Z"), None).expect("the Working status is drawn with the turn's time");
        let with_words = working_job(cx, None, Some(words)).expect("the Working status is drawn with the activity words");
        let (stop, height) = (bare.1.first().expect("Stop stands in the Working pill"), bare.0.size.height);
        assert_eq!(bare.1.len(), 1, "one Stop, in the pill");
        assert!(stop.size.width > stop.size.height, "Stop is a pill with its word, not a square: {:?}", stop.size);
        assert!(stop.size.height < height, "Stop sits inside the pill's height");
        assert!(with_time.0.size.width > bare.0.size.width, "the turn's time is drawn from turn_since: {:?} against {:?}", with_time.0.size, bare.0.size);
        assert!(with_words.0.size.width > bare.0.size.width, "the activity words replace Thinking: {:?} against {:?}", with_words.0.size, bare.0.size);
    }

    /// The owner-fixes scenario's working Job with a background command the record lists and a subagent the thread says is
    /// running (the record lists it too, so it must be drawn once), drawn.
    fn behind_job(cx: &mut gpui::TestAppContext) -> (gpui::Entity<JobView>, &mut gpui::VisualTestContext) {
        let since = ipc::Instant::carried("2026-11-30T09:00:00Z");
        let subagent = ipc::ToolSubagent { id: "a1".into(), agent_type: None, task: "Audit the docs".into(), latest: None, state: ipc::ToolSubagentState::Running, since: since.clone(), ended: None, report: None };
        let (view, cx) = crate::job_view::parts_fold::rooted_job_with(
            cx,
            "owner-fixes",
            "mock-02",
            gpui::size(gpui::px(1400.), gpui::px(900.)),
            |jobs| {
                let one = jobs.iter_mut().find(|one| one.id.as_str() == "mock-02").expect("the working Job of the owner-fixes scenario");
                one.turn_since = Some(since.clone());
                one.running = vec![
                    ipc::RunningWork { kind: ipc::RunningKind::BackgroundTask, id: "t1".into(), pid: None, what: "npm run dev".into(), since: since.clone() },
                    ipc::RunningWork { kind: ipc::RunningKind::Subagent, id: "a1".into(), pid: None, what: "Audit the docs".into(), since: since.clone() },
                ];
            },
            |threads| {
                let thread = threads.get_mut("mock-02").expect("the working Job's thread");
                thread.items.push(ipc::ThreadItem::Subagent { id: "a1".into(), at: since.clone(), subagent });
            },
        );
        crate::job_view::parts_fold::redraw(cx);
        (view, cx)
    }

    /// Every labelled element the window drew with this role, by name and bounds.
    fn drawn_all(cx: &mut gpui::VisualTestContext, role: Role) -> Vec<(String, gpui::Bounds<gpui::Pixels>)> {
        cx.update(|window, cx| {
            cx.global::<crate::labels::LabelBook>().drawn(window.window_handle().window_id()).iter().filter(|one| one.role == role).map(|one| (one.name.to_string(), one.bounds)).collect()
        })
    }

    /// Work left running past the line is one section of the live card: a row for each, each with a Stop that names it, and
    /// no card of its own.
    #[gpui::test]
    fn background_work_is_one_section_of_the_live_card_with_a_labelled_stop_on_each_row(cx: &mut gpui::TestAppContext) {
        let (_, cx) = behind_job(cx);
        let sections: Vec<_> = drawn_all(cx, Role::Region).into_iter().filter(|(name, _)| name == "In the background").collect();
        assert_eq!(sections.len(), 1, "one section: {sections:?}");
        let buttons = drawn_all(cx, Role::Button);
        for name in ["Stop npm run dev", "Stop Audit the docs"] {
            let stops: Vec<_> = buttons.iter().filter(|(one, _)| one == name).collect();
            assert_eq!(stops.len(), 1, "one {name} (the subagent is listed twice and drawn once): {buttons:?}");
            assert!(sections[0].1.contains(&stops[0].1.center()), "{name} stands in the section");
        }
        assert!(buttons.iter().any(|(one, _)| one == "Subagent Audit the docs"), "the subagent's name still opens it");
        let cards: Vec<_> = drawn_all(cx, Role::Region).into_iter().chain(drawn_all(cx, Role::Button)).filter(|(name, _)| name.starts_with("Running in the background") || name.starts_with("Running now")).collect();
        assert!(cards.is_empty(), "no separate running card: {cards:?}");
    }

    /// A row's Stop ends that one and never the turn.
    #[gpui::test]
    fn a_rows_stop_sends_stop_running_with_its_id_and_never_the_turns_stop(cx: &mut gpui::TestAppContext) {
        let (view, cx) = behind_job(cx);
        let stop = drawn_all(cx, Role::Button).into_iter().find(|(name, _)| name == "Stop npm run dev").expect("the command's Stop is drawn").1;
        cx.simulate_click(stop.center(), gpui::Modifiers::none());
        crate::job_view::parts_fold::redraw(cx);
        let posted = view.read_with(cx, |view, _| view.mock_posted.clone());
        let paths: Vec<&str> = posted.iter().map(|(path, _)| path.as_str()).collect();
        assert_eq!(paths, ["/sessions/stop_running"], "only the row's stop is sent: {posted:?}");
        let sent = ipc::decode::<ipc::StopRunning>("StopRunning", posted[0].1.as_bytes()).expect("the body is a StopRunning");
        assert_eq!((sent.session_id.as_str(), sent.id.as_str()), ("mock-02", "t1"));
    }

    /// The turn's own Stop is drawn once, as before, whatever runs behind it.
    #[gpui::test]
    fn the_turns_own_stop_is_drawn_once_beside_the_sections(cx: &mut gpui::TestAppContext) {
        let (_, cx) = behind_job(cx);
        let thread = drawn_all(cx, Role::Region).into_iter().find(|(name, _)| name == "Thread").expect("the thread is drawn").1;
        let working = drawn_all(cx, Role::Status).into_iter().find(|(name, _)| name == "Working").expect("the working line holds the section, so it is drawn").1;
        // The head's own Stop stands over the thread; only the thread's are counted.
        let stops: Vec<_> = drawn_all(cx, Role::Button).into_iter().filter(|(name, bounds)| name == "Stop" && thread.contains(&bounds.center())).collect();
        assert_eq!(stops.len(), 1, "{stops:?}");
        assert!(working.contains(&stops[0].1.center()), "the one Stop stands in the working line: {working:?} {stops:?}");
    }

    /// The words are linked once and kept, so a Job the list gains after they were drawn must still
    /// link them the next time: the list moving empties what was kept.
    #[gpui::test]
    fn a_job_the_list_gains_after_the_words_were_drawn_links_them(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::look::init(cx);
        });
        let jobs = crate::mock::jobs("job-for-you").expect("the fixture decodes");
        let list = cx.new(|cx| crate::jobs::JobsList::mock(&jobs, cx));
        let (view, cx) = cx.add_window_view(|window, cx| JobView::new(list.clone(), None, window, cx));
        let said = "Ask Tune the fan curve about it.";
        assert_eq!(view.read_with(cx, |view, cx| view.prose_source(said, cx)), said);
        let mut gained = jobs[0].clone();
        gained.id = ipc::SessionId::carried("fa11c0de-0000-4000-8000-000000000001");
        gained.title = Some("Tune the fan curve".into());
        list.update(cx, |list, cx| list.replace_records(jobs.iter().cloned().chain([gained]).collect(), cx));
        cx.run_until_parked();
        assert_eq!(
            view.read_with(cx, |view, cx| view.prose_source(said, cx)),
            "Ask [Tune the fan curve](armada-ref:session/fa11c0de-0000-4000-8000-000000000001) about it."
        );
    }

    #[test]
    fn the_working_line_says_what_the_job_is_doing_and_thinking_only_when_fleet_names_nothing() {
        assert_eq!(working_words(Some("Running python3")), "Running python3");
        assert_eq!(working_words(None), "Thinking");
        assert_eq!(working_words(Some("  ")), "Thinking");
    }

    #[test]
    fn a_lone_line_break_is_kept_and_code_is_left_as_written() {
        assert_eq!(with_breaks("one\ntwo"), "one  \ntwo");
        assert_eq!(with_breaks("para\n\nnext"), "para\n\nnext");
        assert_eq!(with_breaks("```\na\nb\n```\nafter"), "```\na\nb\n```\nafter");
        assert_eq!(with_breaks("say\n```\ncode\n```"), "say\n```\ncode\n```");
    }

    fn tag(kind: TagKind, id: &str, title: &str) -> SessionTag {
        SessionTag { kind, id: id.into(), title: title.into(), url: None }
    }

    #[test]
    fn a_tag_is_placed_at_its_title_in_order_and_the_rest_are_loose() {
        let tags = [tag(TagKind::Session, "s1", "Native Bridge foundation"), tag(TagKind::PullRequest, "3290", "#3290 Merge line"), tag(TagKind::Session, "s2", "Audit")];
        let (parts, loose) = place_tags("Ask @Native Bridge foundation, then @Audit.", &tags);
        assert_eq!(
            parts,
            Some(vec![Said::Words("Ask "), Said::Tag(&tags[0]), Said::Words(", then "), Said::Tag(&tags[2]), Said::Words(".")])
        );
        assert_eq!(loose, vec![&tags[1]]);
        let (parts, loose) = place_tags("No tag written", &tags[..1]);
        assert_eq!((parts, loose), (None, vec![&tags[0]]));
    }

    #[test]
    fn debug_info_is_split_off_at_its_heading() {
        assert_eq!(split_debug("Fix it\n\n## Debug info\nbuild 12\nmain"), ("Fix it", Some("build 12\nmain")));
        assert_eq!(split_debug("No facts here"), ("No facts here", None));
        assert_eq!(split_debug("Words\n## Debug info"), ("Words", None));
    }

    fn at(text: &str) -> DateTime<Local> {
        DateTime::parse_from_rfc3339(text).expect("an instant").with_timezone(&Local)
    }

    #[test]
    fn an_age_reads_in_the_largest_whole_unit() {
        let now = at("2026-11-09T12:00:00Z");
        assert_eq!(age("2026-11-09T11:59:40Z", now).as_deref(), Some("<1m ago"));
        assert_eq!(age("2026-11-09T11:55:00Z", now).as_deref(), Some("5m ago"));
        assert_eq!(age("2026-11-09T09:00:00Z", now).as_deref(), Some("3h ago"));
        assert_eq!(age("2026-11-07T11:00:00Z", now).as_deref(), Some("2d ago"));
        assert_eq!(age("2026-11-09T12:30:00Z", now).as_deref(), Some("<1m ago"), "ahead of now reads as under a minute");
        assert_eq!(age("not a time", now), None);
    }

    #[test]
    fn a_run_reads_in_seconds_then_minutes_then_hours() {
        assert_eq!(elapsed_words("2026-11-09T10:00:00Z", "2026-11-09T10:00:07Z").as_deref(), Some("7s"));
        assert_eq!(elapsed_words("2026-11-09T10:00:00Z", "2026-11-09T10:01:05Z").as_deref(), Some("1m 05s"));
        assert_eq!(elapsed_words("2026-11-09T10:00:00Z", "2026-11-09T11:02:00Z").as_deref(), Some("1h 02m"));
    }

    #[test]
    fn an_approval_and_an_answer_are_acts_and_other_words_are_not() {
        assert_eq!(act_of("Approved: http://localhost:5173/?walk=abc"), Some(Act::Approved("http://localhost:5173/?walk=abc")));
        assert_eq!(act_of("Approved: two words"), None);
        assert_eq!(act_of("Shipped: armada://walk/jobs-list"), Some(Act::Shipped("armada://walk/jobs-list")));
        assert_eq!(approved_address("Shipped: armada://walk/jobs-list"), Some("armada://walk/jobs-list"));
        assert_eq!(
            act_of("Re: Which branch?\nThe main one.\nFleet took this off your waiting list."),
            Some(Act::Answered { target: "Which branch?", said: "The main one." })
        );
        assert_eq!(act_of("Re: Which branch?"), Some(Act::Answered { target: "Which branch?", said: "" }));
        assert_eq!(act_of("Please go on"), None);
    }

    #[test]
    fn a_done_message_is_an_act_with_his_note_under_it() {
        assert_eq!(act_of("Done: Rotate the key"), Some(Act::Done { target: "Rotate the key", said: "" }));
        assert_eq!(act_of("Done: Rotate the key\n  Used the new vault.  "), Some(Act::Done { target: "Rotate the key", said: "Used the new vault." }));
        assert_eq!(act_of("Done:"), None, "nothing done names no item");
    }

    #[test]
    fn an_approval_quotes_the_window_by_its_title_and_take_never_its_address() {
        let window = |url: &str, takes: serde_json::Value| -> SessionRow {
            serde_json::from_value(serde_json::json!({"kind": "window", "id": "w", "at": "2026-11-09T13:25:55Z", "title": "Merge line chip", "url": url, "variations": takes})).expect("a window row")
        };
        let rows = vec![window("armada://walk/mergeLine", serde_json::json!([]))];
        assert_eq!(approved_name("http://localhost:5173/?walk=mergeLine&take=amber", &rows), "Merge line chip \u{00B7} take amber");
        assert_eq!(approved_name("armada://walk/mergeLine", &rows), "Merge line chip");
        let takes = vec![window("http://localhost:5173/a", serde_json::json!([{"name": "Amber", "url": "http://localhost:5173/a"}, {"name": "Grey", "url": "http://localhost:5173/b"}]))];
        assert_eq!(approved_name("http://localhost:5173/b", &takes), "Merge line chip \u{00B7} Grey");
        assert_eq!(approved_name("http://example.com/x?walk=other", &rows), "a walk");
    }
}

