//! What waits on the person, over the message box: the Needs you band and the panel that opens from
//! it (`job-view.md`, B7). The question deck is `deck.rs` and the permission card `perm.rs`.
//!
//! **What the band and the panel draw is Fleet's own grouping** (`GET /sessions/needs_you`, `ipc::NeedsYou`): its
//! sections in its order under its labels, each row with the mark, the press and the put-away it names. This file
//! maps those to pictures and handlers and sorts, filters and places nothing.
//!
//! **Electron draws a question or a permission in this panel, not in the thread.** The thread's tail
//! holds the plan and the pinned sketch; a question, a permission and the lapsed questions are here,
//! where `1` to `9` and the four `⌥` keys reach them with the caret still in the box.

use std::collections::{HashMap, HashSet};

use std::rc::Rc;

use gpui::{anchored, Animation, AnimationExt as _, canvas, deferred, div, point, prelude::*, Anchor, AnyElement, Context, FocusHandle, Focusable as _, FontWeight, KeyDownEvent, Pixels, Role, SharedString, Subscription, Window};
use gpui_component::input::InputEvent;
use gpui_component::text::TextView;
use ipc::{
    BuildSource, ConfirmWaiting, DismissWaiting, DoneWaiting, Lapsed, NeedsYou, NeedsYouAct, NeedsYouDismiss, NeedsYouGlyphKind, NeedsYouRow, NeedsYouSectionKind,
    AnswerWaiting, ReachesTo, SessionId, ThreadAsk, WaitingSource,
};

use super::acts::Mode;
use super::deck::Deck;
use super::rich_note::{kept_of, RichNote};
use super::perm::Perm;
use super::rows::{glyph, tip, Size};
use crate::job_parts::glyphs::RichTip;
use super::JobView;
use crate::dropdown::Entry;
use crate::labels::labelled;
use crate::look::{token, ActiveLook, Look};
use crate::card::press::{press, Weight};
use crate::ways;

/// What the panel remembers of one Job.
#[derive(Default)]
pub(super) struct DockState {
    /// The person's say on whether the panel is open; absent, it is shut.
    pub open: Option<bool>,
    /// The thing the panel is showing whole.
    pub detail: Option<String>,
    /// Questions that already opened the panel, so one opens it once.
    pub seen: HashSet<String>,
    pub decks: HashMap<String, Deck>,
    /// Answered rows of a quiz's page whose More like this went to the Job, by `<page>|<row>`.
    pub more_asked: HashSet<String>,
    pub perms: HashMap<String, Perm>,
    /// Lapsed questions answered or skipped.
    pub hidden: HashSet<String>,
    /// Sentences read from a reply that the person said are questions, before Fleet's row says so.
    pub confirmed: HashSet<String>,
    pub said: HashMap<String, SharedString>,
    /// Findings of a leftovers card settled here, by `<item>|<finding>`, until Fleet raises the card without them.
    pub leftovers: HashMap<String, super::leftovers_card::Settled>,
    /// Leftovers cards whose held runs he let go on, by item.
    pub leftovers_released: HashSet<String>,
    /// Findings of a leftovers card he opened, by `<item>|<finding>`. Each starts shut.
    pub leftovers_open: HashSet<String>,
    /// Checks of an Ask me card he unticked, by `<item>|<check>`. Each starts ticked.
    pub check_unticked: HashSet<String>,
    /// Where the Needs you card is scrolled, so the Waive box opened under a finding is brought into view.
    pub ask_scroll: gpui::ScrollHandle,
    /// How many more draws bring the Waive box into view on the card.
    pub ask_reveal: Rc<std::cell::Cell<u8>>,
    /// Where each command pressed here stands, by the command: a restart's key and a run item's row.
    pub runs: HashMap<String, RunMark>,
    /// The one-line box open under a row: a reason for putting it away, or a note for its Done.
    pub row_box: Option<RowBox>,
    /// Where the panel is scrolled, so a run started from a row is brought into view under it.
    pub scroll: gpui::ScrollHandle,
    /// The option under the pointer in a question's buttons, as (item, option): its sentence stands under it.
    pub tip: Option<(String, usize)>,
    /// The run item's command whose run is being brought into view, and for how many more draws.
    pub reveal: Option<(String, Rc<std::cell::Cell<u8>>)>,
    /// What he reads when he takes a Job's work in as pictures: the stills, the parts taken, the done card's lead.
    pub looked: super::look_dock::Looked,
    /// A question asked in pictures, open over the thread from the band's Look and choose.
    pub choosing: Option<super::choose::Choosing>,
    /// The question the message box answers, from the sheet's Answer in words, until he sends or presses Esc.
    pub answering: Option<String>,
    /// How wide the band's row for a question asked in pictures was last drawn: it decides how many thumbnails fit.
    pub look_row: Rc<std::cell::Cell<f32>>,
    /// The question on the card in front, stepped to; absent, or answered, it is the first (`needs_card.rs`).
    pub front: Option<String>,
    /// The ask brought to the front of the Needs you card; absent, it is the first (`one_ask.rs`). Answered or gone, the ask that
    /// takes its place in the queue is.
    pub ask_front: Option<String>,
    /// Where the ask in front stood in the queue when it was last drawn, which the next one takes when it goes.
    pub ask_front_at: std::cell::Cell<usize>,
    /// When the New chip was first drawn for the asks that came in while the band was folded: its entrance plays once from then,
    /// and is not played again where the Job is left and come back to.
    pub new_chip_at: std::cell::Cell<Option<std::time::Instant>>,
    /// What the panel would show whole, with nothing pressed, when Fleet last changed what waits: a second thing arriving keeps it open.
    pub showing: Option<String>,
    /// Whether Esc folded the Needs you card to its band.
    pub ask_folded: bool,
    /// The asks that came in while the band stood folded, oldest first, by item id: the band marks them New until he opens the card.
    pub new_since_fold: Vec<String>,
    /// The ids the card held when the Job's asks were last read, so an ask not among them has just come in. Absent until read once.
    pub asks_known: Option<HashSet<String>>,
    /// The draft whose whole body the card shows, by its ask's id.
    pub ask_body_open: Option<String>,
    /// How tall the draft's whole body was last drawn, so the card knows whether it is cut.
    pub ask_body_tall: Rc<std::cell::Cell<gpui::Pixels>>,
}

/// How many draws a run started from a row is kept in view for.
pub(super) const REVEAL_DRAWS: u8 = 12;

/// What a row's open box is for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum RowBoxFor {
    /// A reason that goes to the agent with the removal.
    Reason,
    /// A note that goes with Done.
    Note,
    /// His own words for a question, in place of a button: Answer in words.
    Words,
    /// His line of reason for waiving a finding on the leftovers card. The row is `<item>|<finding>`.
    Waive,
}

/// The box under a row: Enter sends it, Esc puts it away.
pub(super) struct RowBox {
    pub row: String,
    pub what: RowBoxFor,
    _enter: Subscription,
    /// Keeps what is typed in a Words box, which a Reason or a Note does not.
    _typing: Option<Subscription>,
}

/// How far the New chip's entrance swells past its size, once: 1.0 to 1.15 and back.
const SWELL: f32 = 0.15;

/// Which corners a restart key rounds: none, the band's top right, where it ends the band, or all four, as a key in the card.
#[derive(Clone, Copy)]
pub(super) enum Round {
    None,
    TopRight(Pixels),
    All(Pixels),
}

/// Where a command pressed in the panel stands, as Electron's `RestartKey` marks it.
#[derive(Clone)]
pub(super) enum RunMark {
    Running,
    Passed,
    Failed(SharedString),
}

impl RunMark {
    /// Its glyph and its words.
    pub(super) fn look(&self) -> (&'static str, SharedString) {
        match self {
            RunMark::Running => ("loader-circle", "Running".into()),
            RunMark::Passed => ("circle-check", "Passed".into()),
            RunMark::Failed(why) => ("circle-x", why.clone()),
        }
    }
}

/// Whether a thing is Fleet's row for a Ready to try card.
fn is_ready(thing: &Thing) -> bool {
    matches!(thing, Thing::Row(row) if row.source == ipc::WaitingSource::ReadyToTry)
}

/// Whether a row is a To do: something he does, then presses Done on.
pub(super) fn is_todo(row: &NeedsYouRow) -> bool {
    matches!(row.act, NeedsYouAct::Done { .. })
}

/// One thing the panel lists.
pub(super) enum Thing<'a> {
    Ask(&'a ThreadAsk),
    Lapsed(&'a Lapsed),
    /// A row of Fleet's Needs you.
    Row(&'a NeedsYouRow),
    /// An ask the review sheet holds: one line here. A press brings the thread to its card, or opens the sheet where it has none.
    Sheet(super::review::Item),
}

/// A section of the list as Fleet sent it, with its rows as things.
pub(super) struct Group<'a> {
    pub kind: NeedsYouSectionKind,
    pub label: &'a str,
    pub things: Vec<Thing<'a>>,
}

/// The choices a row asks, where its act is an answer.
pub(super) fn row_options(row: &NeedsYouRow) -> &[ipc::WaitingOption] {
    match &row.act {
        NeedsYouAct::Answer { options, .. } => options,
        _ => &[],
    }
}

pub(super) fn first_line(text: &str) -> &str {
    text.lines().next().unwrap_or("")
}

/// The menu of a sentence Fleet read from a reply: A question, unless it was said already, and Not a question.
fn misread_entries(confirmed: bool) -> Vec<Entry> {
    let mut entries = Vec::new();
    if !confirmed {
        entries.push(Entry::Act { id: "yes", label: "A question".into(), icon: Some("thumbs-up"), danger: false });
    }
    entries.push(Entry::Act { id: "no", label: "Not a question".into(), icon: Some("thumbs-down"), danger: false });
    entries
}

/// A row of the list: a filled, rounded press the panel's width, edged in the band's hue on hover.
pub(super) fn filled(look: &Look, row: gpui::Stateful<gpui::Div>) -> gpui::Stateful<gpui::Div> {
    row.flex()
        .items_center()
        .gap(look.length(token::SPACE_3))
        .px(look.length(token::SPACE_3))
        .py(look.length(token::SPACE_2))
        .rounded(look.length(token::RADIUS_MD))
        .border(look.length(token::BORDER_WIDTH))
        .border_color(look.color(token::BORDER_SUBTLE))
        .bg(look.color(token::BG_HOVER))
        .cursor_pointer()
        .text_size(look.length(token::TEXT_SM))
        .line_height(look.length(token::LEADING_SM))
        .text_color(look.color(token::FG_DEFAULT))
        .hover(|style| style.border_color(look.color(token::STEP_WAITING)))
}

/// The picture of each mark Fleet names, by the registry's glyph.
pub(super) fn icon_of(kind: NeedsYouGlyphKind) -> &'static str {
    match kind {
        NeedsYouGlyphKind::Question => "message-circle-question-mark",
        NeedsYouGlyphKind::Reply => "reply",
        NeedsYouGlyphKind::ReadFromReply => "scan-text",
        NeedsYouGlyphKind::Walk => "app-window",
        NeedsYouGlyphKind::Answer => "message-square",
        NeedsYouGlyphKind::PullRequest => "git-pull-request-arrow",
        NeedsYouGlyphKind::Run => "terminal",
        NeedsYouGlyphKind::Message => "square-pen",
        NeedsYouGlyphKind::Steps => "list-checks",
        NeedsYouGlyphKind::Waiting => "bell-ring",
        NeedsYouGlyphKind::LinkedJob => "link",
        NeedsYouGlyphKind::Todo => "square-check-big",
        NeedsYouGlyphKind::Plan => "list-checks",
        NeedsYouGlyphKind::Sketch => "pencil-ruler",
        NeedsYouGlyphKind::Draft | NeedsYouGlyphKind::Document => "file-text",
        NeedsYouGlyphKind::Restart => "rotate-cw",
        NeedsYouGlyphKind::Done => "circle-check",
    }
}

/// What the mark of a row says on hover: the word for the mark, what a press on the row does, and for a To do what follows.
/// A row with no Fleet row is an ask of the thread, which a press opens.
fn mark_tip(icon: &'static str, said: SharedString, row: Option<&NeedsYouRow>, building: bool) -> RichTip {
    if building {
        return RichTip::new(icon, said, "Fleet is still building the page.").then("A press opens it once it is ready.");
    }
    let Some(row) = row else { return RichTip::new(icon, said, "Opens the question.") };
    let does = match &row.act {
        NeedsYouAct::OpenPlan => "Opens the plan.",
        NeedsYouAct::OpenSketch { .. } => "Opens the sketch.",
        NeedsYouAct::OpenDocument { .. } => "Opens the page.",
        NeedsYouAct::OpenDraft { .. } => "Opens the draft.",
        NeedsYouAct::Walk { .. } => "Opens the page in the walk window.",
        NeedsYouAct::Answer { .. } => "Opens the question.",
        NeedsYouAct::Reply => "Opens the box for your words.",
        NeedsYouAct::Run { .. } => "Runs the command where the Job works.",
        NeedsYouAct::Steps { command: Some(_), .. } => "Runs the command where the Job works.",
        NeedsYouAct::Steps { command: None, .. } => "Opens the steps.",
        NeedsYouAct::ApprovePr { .. } => "Opens the pull request.",
        NeedsYouAct::OpenJob { .. } => "Opens that Job.",
        NeedsYouAct::Message => "Goes to the message box.",
        NeedsYouAct::QueueStuck { .. } => "The buttons on the row act on the queue.",
        NeedsYouAct::Restart { .. } => "Switches the build.",
        NeedsYouAct::Done { .. } => "Opens a note box.",
        NeedsYouAct::None => "Nothing to press.",
    };
    let tip = RichTip::new(icon, said, does);
    match &row.act {
        NeedsYouAct::Done { .. } => tip.then("The Job is told it is done."),
        _ => tip,
    }
}

/// What the thread's ask says it asks: the first question, or the command's first line.
pub(super) fn ask_text(ask: &ThreadAsk) -> String {
    ask.call.questions.first().map(|question| question.question.clone()).unwrap_or_else(|| first_line(&ask.command).to_string())
}

pub(super) fn ask_label(ask: &ThreadAsk) -> String {
    let call = &ask.call;
    if call.questions.is_empty() {
        return match call.reaches_to {
            Some(ReachesTo::Read) => "Permission to read".into(),
            Some(ReachesTo::Write) => "Permission to write".into(),
            Some(ReachesTo::Run) => "Permission to run".into(),
            None => "Permission".into(),
        };
    }
    let header = call.questions[0].header.trim();
    if header.is_empty() { "Question".into() } else { header.to_string() }
}

/// A Needs you item in three parts: the head and the foot stay put while the body scrolls between them.
pub(super) struct Pinned {
    /// Drawn beside the back key at the top.
    pub stepper: Option<AnyElement>,
    pub head: Option<AnyElement>,
    pub body: AnyElement,
    /// The item's acts, on the composer's top edge.
    pub foot: Option<AnyElement>,
}

impl Pinned {
    pub fn body(body: AnyElement) -> Self {
        Self { stepper: None, head: None, body, foot: None }
    }
}

impl JobView {
    pub(super) fn dock_of(&self, id: &str) -> Option<&DockState> {
        self.pages.get(id).map(|page| &page.dock)
    }

    pub(super) fn dock_mut(&mut self) -> Option<&mut DockState> {
        let id = self.shown.clone()?;
        self.pages.get_mut(&id).map(|page| &mut page.dock)
    }

    /// Fleet's Needs you for the Job: what it last grouped, or on mock data the mock's own grouping.
    pub(super) fn needs_of<'a>(&'a self, id: &str, cx: &'a gpui::App) -> Option<&'a NeedsYou> {
        match &self.fleet {
            Some(fleet) => fleet.read(cx).held().needs.get(id).map(|held| &held.view),
            None => self.mock_needs.get(id),
        }
    }

    /// Ask for the Job's Needs you again when its record's `waiting_for` is not the list the view was read
    /// for. Only the Job on screen is read; another is read when it comes on screen.
    pub(super) fn want_needs(&mut self, id: &SharedString, cx: &mut Context<Self>) {
        if self.shown.as_ref() != Some(id) {
            return;
        }
        let Some(record) = self.record(id, cx) else { return };
        let Some(fleet) = self.fleet.clone() else {
            let hidden = self.dock_of(id).map(|dock| dock.hidden.clone()).unwrap_or_default();
            let view = crate::mock::needs_you(id, &record.waiting_for, &|item| hidden.contains(item));
            self.mock_needs.insert(id.to_string(), view);
            return;
        };
        let key = self.needs_read_key(id, record, cx);
        if fleet.read(cx).held().needs_current(id, &key) {
            // A row put away that Fleet's view no longer holds is Fleet's now: it may come back, as a walk shown again does.
            let lapsed = self.thread(id, cx).and_then(|held| held.head.lapsed.as_ref().map(|lapsed| lapsed.id.clone()));
            // A call he answered stays put away while the head still asks it.
            let asked = self.thread(id, cx).and_then(|held| held.head.asked.as_ref().map(|ask| super::one_ask::call_key(&ask.call.call)));
            let held: Vec<String> = fleet.read(cx).held().needs.get(id.as_str()).into_iter().flat_map(|held| held.view.sections.iter().flat_map(|section| section.rows.iter().map(|row| row.id.clone()))).collect();
            if let Some(dock) = self.pages.get_mut(id).map(|page| &mut page.dock) {
                dock.hidden.retain(|away| held.contains(away) || lapsed.as_ref() == Some(away) || asked.as_ref() == Some(away));
            }
            return;
        }
        fleet.update(cx, |fleet, cx| fleet.read_needs(id, key, cx));
    }

    /// What the Job's Needs you is read for now: its own `waiting_for`, and that of each Job below a row of the
    /// held view names in `from`, whose asks Fleet joins in. A Job below that has no record reads as an empty list.
    pub(super) fn needs_read_key(&self, id: &str, record: &ipc::SessionRecord, cx: &gpui::App) -> crate::fleet::NeedsKey {
        let below = self.fleet.as_ref().and_then(|fleet| fleet.read(cx).held().needs.get(id)).map(|held| crate::fleet::jobs_below(&held.view)).unwrap_or_default();
        crate::fleet::NeedsKey { own: record.waiting_for.clone(), below: below.into_iter().map(|job| { let waiting = self.record(&job, cx).map(|below| below.waiting_for.clone()).unwrap_or_default(); (job, waiting) }).collect() }
    }

    /// The sections of the list, in Fleet's order and under Fleet's labels, each row a thing to press.
    /// **Nothing here is sorted or placed by this crate.** What the thread's head holds beyond Fleet's rows, the
    /// question open now and the lapsed ones, goes first in Questions; a row Fleet gives for the open question
    /// stands in that question's place.
    pub(super) fn groups<'a>(&'a self, id: &str, cx: &'a gpui::App) -> Vec<Group<'a>> {
        use NeedsYouSectionKind as Kind;
        let hidden = self.dock_of(id).map(|dock| &dock.hidden);
        let held = self.thread(id, cx);
        let asked = held.and_then(|held| held.head.asked.as_ref());
        let carries = |row: &NeedsYouRow| asked.is_some_and(|ask| row.id == format!("ask:{}", ask.call.call) || row.id == format!("perm:{}", ask.call.call));
        // While the list and the head disagree, half of an update come, a question of a call the head does not ask yet waits
        // for the head, and a call the list no longer holds is not drawn again from the head.
        let agree = self.asks_agree(id, cx);
        let waits_for_head = |row: &NeedsYouRow| !agree && row.from.is_none() && row.id.starts_with("ask:") && super::one_ask::call_of(&row.id) != asked.map(|ask| ask.call.call.as_str());
        let listed = |call: &str| self.record(id, cx).is_some_and(|record| record.waiting_for.iter().any(|one| super::one_ask::call_of(&one.id) == Some(call)));
        let answered = |call: &str| hidden.is_some_and(|hidden| hidden.contains(&super::one_ask::call_key(call)));
        let mut carried = false;
        let mut groups: Vec<Group<'a>> = Vec::new();
        for section in self.needs_of(id, cx).map(|view| view.sections.as_slice()).unwrap_or_default() {
            if matches!(section.kind, Kind::Restart | Kind::Done) {
                continue;
            }
            let things: Vec<Thing<'a>> = section
                .rows
                .iter()
                .filter(|row| !hidden.is_some_and(|hidden| hidden.contains(&row.id)))
                // A To do stands in its own strip over the box (`todo_strip.rs`).
                .filter(|row| !is_todo(row))
                // The lapsed questions' deck, from the thread's head, says them: a row each would repeat it.
                .filter(|row| row.source != ipc::WaitingSource::LapsedAsk)
                .filter(|row| !waits_for_head(row))
                .filter_map(|row| match asked {
                    Some(ask) if carries(row) => (!std::mem::replace(&mut carried, true)).then_some(Thing::Ask(ask)),
                    _ => Some(Thing::Row(row)),
                })
                .collect();
            if !things.is_empty() {
                groups.push(Group { kind: section.kind, label: &section.label, things });
            }
        }
        let mut head: Vec<Thing<'a>> = Vec::new();
        if let Some(held) = held {
            match (&held.head.asked, &held.head.lapsed) {
                (Some(ask), _) if !carried => {
                    if !answered(&ask.call.call) && (agree || listed(&ask.call.call)) {
                        head.push(Thing::Ask(ask));
                    }
                }
                (None, Some(lapsed)) if self.dock_of(id).is_none_or(|dock| !dock.hidden.contains(&lapsed.id)) => head.push(Thing::Lapsed(lapsed)),
                _ => {}
            }
        }
        if !head.is_empty() {
            match groups.iter_mut().find(|group| group.kind == Kind::Questions) {
                Some(group) => {
                    let rows = std::mem::take(&mut group.things);
                    group.things = head.into_iter().chain(rows).collect();
                }
                None => groups.insert(0, Group { kind: Kind::Questions, label: "Questions", things: head }),
            }
        }
        // What the sheet holds is one line each, which goes to its card in the thread or opens the sheet on it.
        // A card's questions come both as the head's ask and as Fleet's rows for each: each is listed once.
        let mut listed: HashSet<String> = HashSet::new();
        for group in &mut groups {
            // The To review section is the band's Review already, one line that opens the sheet on its pages.
            if group.kind == NeedsYouSectionKind::ToReview {
                continue;
            }
            let things = std::mem::take(&mut group.things);
            group.things = things
                .into_iter()
                .flat_map(|thing| self.held_by_sheet(id, thing, cx))
                .filter(|thing| match thing {
                    Thing::Sheet(item) => listed.insert(item.id.clone()),
                    _ => true,
                })
                .collect();
        }
        groups.retain(|group| !group.things.is_empty());
        groups
    }

    /// A thing as the sheet's items where the sheet holds it: a row by its item, a card by each question that still waits.
    /// A card to try, a handoff, a permission and a question that lapsed stay as they are.
    fn held_by_sheet<'a>(&'a self, id: &str, thing: Thing<'a>, cx: &'a gpui::App) -> Vec<Thing<'a>> {
        match thing {
            Thing::Row(row) if !matches!(row.source, WaitingSource::ReadyToTry | WaitingSource::Handoff | WaitingSource::Permission) => match self.sheet_item(id, &row.id, cx) {
                Some(item) => vec![Thing::Sheet(item)],
                None => vec![thing],
            },
            Thing::Ask(ask) if !ask.call.questions.is_empty() => {
                let items = self.card_sheet_items(id, &ask.call.call, cx);
                // Once he has answered each question Fleet named, the card is gone, though its call has not ended yet.
                let named: Vec<&str> = self.record(id, cx).map(|record| record.waiting_for.iter().filter(|one| super::ask_line::of_card(&one.id, &ask.call.call)).map(|one| one.id.as_str()).collect()).unwrap_or_default();
                let answered = self.dock_of(id).is_some_and(|dock| dock.hidden.contains(&super::one_ask::call_key(&ask.call.call)) || (!named.is_empty() && named.iter().all(|one| dock.hidden.contains(*one))));
                if items.is_empty() && !answered {
                    vec![thing]
                } else {
                    items.into_iter().map(Thing::Sheet).collect()
                }
            }
            thing => vec![thing],
        }
    }

    /// Whether the band offers the review sheet: where Fleet says so, and wherever a page waits on him at all. Fleet keeps a
    /// lone plan, sketch or draft on its thread card, which can sit far up a long thread; he looks for it here (16 Nov).
    pub(super) fn band_reviews(&self, id: &str, cx: &gpui::App) -> bool {
        self.needs_of(id, cx).is_some_and(|view| {
            let pages = view.sections.iter().any(|section| section.kind == NeedsYouSectionKind::ToReview && section.rows.iter().any(|row| row.source != ipc::WaitingSource::ReadyToTry));
            pages || view.review_in_band
        })
    }

    /// The things the panel lists, and the pages the band names for review: the To review rows, wherever the band
    /// offers the sheet.
    pub(super) fn things<'a>(&'a self, id: &str, cx: &'a gpui::App) -> (Vec<Thing<'a>>, Vec<&'a NeedsYouRow>) {
        let in_band = self.band_reviews(id, cx);
        let mut things = Vec::new();
        let mut review = Vec::new();
        // Every ask stands on the Needs you card (`one_ask.rs`), so the panel lists only what is not one.
        let carded = !self.ask_queue(id, cx).is_empty();
        for group in self.groups(id, cx) {
            if carded && group.kind == NeedsYouSectionKind::ToReview {
                continue;
            }
            if group.kind != NeedsYouSectionKind::ToReview {
                things.extend(group.things.into_iter().filter(|thing| !(carded && matches!(thing, Thing::Sheet(_)))));
                continue;
            }
            // A card to try is a row of the panel, not of the review sheet's pages: the sheet holds no body for it.
            let (cards, group_things): (Vec<Thing>, Vec<Thing>) = group.things.into_iter().partition(is_ready);
            things.extend(cards);
            let group = Group { kind: group.kind, label: group.label, things: group_things };
            if !in_band && crate::ways::looks() {
                // In Look a sketch to review is an item of the panel, opened whole there.
                things.extend(group.things.into_iter().filter(|thing| matches!(thing, Thing::Row(row) if matches!(row.act, NeedsYouAct::OpenSketch { .. }))));
            } else if in_band {
                review.extend(group.things.into_iter().filter_map(|thing| match thing {
                    Thing::Row(row) => Some(row),
                    _ => None,
                }));
            }
        }
        // A round of a quiz is one ask of the card (`quiz_asks`), never a row here, so the panel draws no quiz beside the card. With
        // quizzes switched off a round Fleet sent before the switch moved draws nowhere.
        things.retain(|thing| !matches!(thing, Thing::Row(row) if row.source == WaitingSource::Quiz));
        (things, review)
    }

    /// Whether the band has a list to open: Fleet's `fold`, or a question the thread's head holds that Fleet's
    /// rows do not.
    pub(super) fn folds(&self, id: &str, cx: &gpui::App) -> bool {
        let (things, _) = self.things(id, cx);
        let fleet_folds = self.needs_of(id, cx).is_some_and(|view| view.fold);
        things.iter().any(|thing| !matches!(thing, Thing::Row(_))) || (fleet_folds && !things.is_empty())
    }

    /// The restarts the Job's items ask for, one key per command: Fleet's Restart section, whichever items ask it.
    pub(super) fn restarts(&self, id: &str, cx: &gpui::App) -> Vec<(String, BuildSource, bool, SharedString)> {
        let mut keys: Vec<(String, BuildSource, bool, SharedString)> = Vec::new();
        let Some(view) = self.needs_of(id, cx) else { return keys };
        let hidden = self.dock_of(id).map(|dock| &dock.hidden);
        for section in view.sections.iter().filter(|section| section.kind == NeedsYouSectionKind::Restart) {
            for row in section.rows.iter().filter(|row| !hidden.is_some_and(|hidden| hidden.contains(&row.id))) {
                if let NeedsYouAct::Restart { label, build, adopt, command } = &row.act {
                    if !keys.iter().any(|(held, ..)| held == command) {
                        keys.push((command.clone(), *build, *adopt, label.clone().into()));
                    }
                }
            }
        }
        keys
    }

    /// The thing the panel shows whole with nothing pressed: a lone question.
    fn only_key(things: &[Thing], review: &[&NeedsYouRow]) -> Option<String> {
        let only = things.len() == 1 && review.is_empty() && matches!(things[0], Thing::Ask(_) | Thing::Lapsed(_));
        only.then(|| Self::thing_key(&things[0]))
    }

    /// Whether he has started on the thing under `key` (`item:` or `question:` then its deck's key).
    fn started_on(decks: &HashMap<String, Deck>, key: &str) -> bool {
        key.split_once(':').and_then(|(_, raw)| decks.get(raw)).is_some_and(Deck::started)
    }

    /// Whether he has typed in the round under `key`: a note or Other's words under any of its questions, or its end.
    fn typed_on(&self, id: &str, key: &str, cx: &gpui::App) -> bool {
        let (Some((_, raw)), Some(page)) = (key.split_once(':'), self.pages.get(id)) else { return false };
        let ours = |box_key: &str| [format!("dnote:{raw}:"), format!("dock:{raw}:")].iter().any(|lead| box_key.starts_with(lead.as_str()));
        page.cards.notes.iter().any(|(box_key, note)| ours(box_key) && !note.read(cx).sent(cx).trim().is_empty())
            || page.cards.boxes.iter().any(|(box_key, area)| ours(box_key) && !area.read(cx).value().trim().is_empty())
    }

    pub(super) fn thing_key(thing: &Thing) -> String {
        match thing {
            Thing::Ask(ask) => format!("question:{}", ask.call.call),
            Thing::Lapsed(lapsed) => format!("question:{}", lapsed.id),
            Thing::Row(row) => format!("item:{}", row.id),
            Thing::Sheet(item) => format!("sheet:{}", item.id),
        }
    }

    /// A question that has not opened the panel yet opens it, once. `older` says the thread changed by older items read in front of
    /// it, which are never a new ask: their questions are marked seen and open nothing, so a fold he made holds.
    pub(super) fn arrive(&mut self, id: &SharedString, older: bool, cx: &gpui::App) {
        // While he types, a new ask is not seen yet and opens no panel over him: it does once he stops (`typing.rs`).
        if self.typing_in(id) {
            return;
        }
        // Nothing missing forgets that the tools band was put away.
        if self.record(id, cx).is_some_and(|record| record.tools_missing.is_none()) {
            if let Some(page) = self.pages.get_mut(id) {
                page.bands.tools_away = None;
            }
        }
        // Every question there now is seen at once: one answered on its card leaves the next where it stood, with no panel over it.
        let keys: Vec<String> = {
            let (things, _) = self.things(id, cx);
            things
                .iter()
                .filter_map(|thing| match thing {
                    Thing::Ask(ask) => Some(ask.call.call.clone()),
                    Thing::Lapsed(lapsed) => Some(lapsed.id.clone()),
                    // An open card's question the sheet holds opens the panel once, as the card did.
                    Thing::Sheet(item) if item.kind == super::review::Kind::Question && item.id.starts_with("ask:") => Some(item.id.clone()),
                    Thing::Row(_) | Thing::Sheet(_) => None,
                })
                .collect()
        };
        // What he has started on stays in front until he answers it, skips it or moves away himself: a new ask joins the list
        // and takes the panel's lone round or question from under him only where he has not touched it. The card's front holds
        // the same way, pinned when he starts on it (`one_ask.rs`, `hold_front`), so Fleet's order alone still moves it.
        let (whole, present) = {
            let (things, review) = self.things(id, cx);
            (Self::only_key(&things, &review), things.iter().map(Self::thing_key).collect::<HashSet<String>>())
        };
        let up = self.needs_up(id, cx);
        let typed = self.dock_of(id).and_then(|dock| dock.showing.as_deref()).is_some_and(|was| self.typed_on(id, was, cx));
        if let Some(dock) = self.pages.get_mut(id).map(|page| &mut page.dock) {
            let was = dock.showing.take();
            if up && dock.detail.is_none() && whole.is_none() {
                dock.detail = was.filter(|was| present.contains(was) && (typed || Self::started_on(&dock.decks, was)));
            }
            // Kept folded too: the arrive that opens the panel reads it folded, and the next must still know what it showed.
            dock.showing = whole;
        }
        // The thread's first card already stands for the Job's first ask, so a new question opens no panel over it (his note
        // of 26 Nov: the list kept opening with the card behind it).
        let carded = self.first_ask(id, cx).is_some();
        if let Some(page) = self.pages.get_mut(id) {
            let mut new = false;
            for key in keys {
                new |= page.dock.seen.insert(key);
            }
            if new && !carded && !older {
                page.dock.open = Some(true);
            }
        }
    }

    pub(super) fn set_needs(&mut self, open: bool, detail: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(dock) = self.dock_mut() {
            dock.open = Some(open);
            dock.detail = detail;
        }
        if open {
            window.focus(&self.dock_focus, cx);
        } else if self.shown.as_ref().is_some_and(|id| !self.closed(id, cx)) {
            self.composer.input.update(cx, |input, cx| input.focus(window, cx));
        } else {
            window.focus(&self.focus, cx);
        }
        cx.notify();
    }

    /// ⌥⌘Y: the Needs you panel opens or folds from anywhere in the Job, where ⇧⌘Y would open the review sheet.
    pub(super) fn toggle_needs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.shown.clone() else { return };
        if self.review_open() {
            return;
        }
        // One card: while it is in front the key folds it to the band and opens it again, whatever else the Job holds.
        if self.press_card(&id, window, cx) {
            return;
        }
        // Pages to review alone have no list to open: the band's press opens the sheet (`NeedsYouPanel`).
        if !self.folds(&id, cx) {
            return;
        }
        let up = self.needs_up(&id, cx);
        self.set_needs(!up, None, window, cx);
    }

    /// Whether the list is up over the thread now. With only pages to review it has nothing to list and
    /// stays folded, as Electron's does, however it was left. **While a card is in front there is no list** (his rule, 4 Dec):
    /// the panel is that one card with its dots, open or folded to the band, and nothing opens a list over or beside it.
    pub(super) fn needs_up(&self, id: &str, cx: &gpui::App) -> bool {
        self.folds(id, cx) && self.dock_of(id).and_then(|dock| dock.open).unwrap_or(false) && self.ask_queue(id, cx).is_empty()
    }

    /// The thread dims while the panel is up; a press on it, or a scroll of it, folds the panel so the
    /// thread can be read (his word, 10 Nov). The scroll goes on to the thread.
    pub(super) fn render_scrim(&self, id: &SharedString, cx: &Context<Self>) -> Option<AnyElement> {
        if !self.needs_up(id, cx) {
            return None;
        }
        let look = cx.look();
        Some(
            div()
                .id("needs-scrim")
                .absolute()
                .inset_0()
                .bg(look.color(token::BG_BASE).opacity(0.5))
                .on_click(cx.listener(|this, _, window, cx| this.fold_over_thread(window, cx)))
                .on_scroll(cx.listener(|this, _, window, cx| this.fold_over_thread(window, cx)))
                .into_any_element(),
        )
    }

    fn fold_over_thread(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_needs(false, None, window, cx);
    }

    /// The band, and over it the panel when it is open.
    pub(super) fn render_needs(&self, id: &SharedString, room: Pixels, cx: &Context<Self>) -> Option<AnyElement> {
        let look = cx.look();
        let (mut things, review) = self.things(id, cx);
        // A walk the thread draws a card for is no part of this band: its row in the column and the card say it.
        let walk_card = |row: &NeedsYouRow| matches!(&row.act, NeedsYouAct::Walk { url } if self.walk_card_stands(id, url));
        things.retain(|thing| !matches!(thing, Thing::Row(row) if walk_card(row)));
        // The marks on the band's head are Fleet's, in its order; the question the thread's head holds that Fleet's
        // rows do not carry comes first.
        let view = self.needs_of(id, cx);
        // The card holds every ask: the band names them by its dots, not by Fleet's marks.
        let carded = !self.ask_queue(id, cx).is_empty();
        // A restart is one of the card's items, with its key inside the card: the band keeps it only where no card stands.
        let restarts = if carded { Vec::new() } else { self.restarts(id, cx) };
        let on_a_row = |call: &str| view.is_some_and(|view| view.sections.iter().flat_map(|section| &section.rows).any(|row| row.id == format!("ask:{call}") || row.id == format!("perm:{call}")));
        let marks: Vec<(&'static str, String)> = things
            .iter()
            .filter_map(|thing| match thing {
                Thing::Ask(ask) if on_a_row(&ask.call.call) => None,
                Thing::Ask(ask) => Some(("message-circle-question-mark", ask_label(ask))),
                Thing::Lapsed(_) => Some(("message-circle-question-mark", "Unanswered".to_string())),
                Thing::Row(_) | Thing::Sheet(_) => None,
            })
            .chain(view.into_iter().flat_map(|view| {
                // Fleet names a row's mark by the row's words or by the mark's own; a walk with a card has none on the band.
                let mut walk_marks: Vec<&str> = view.sections.iter().flat_map(|section| &section.rows).filter(|row| walk_card(row)).flat_map(|row| [row.text.as_str(), row.glyph.said.as_str()]).collect();
                view.glyphs
                    .iter()
                    .filter(|glyph| glyph.kind != NeedsYouGlyphKind::Todo)
                    .filter(move |glyph| !(glyph.kind == NeedsYouGlyphKind::Walk && walk_marks.iter().position(|said| *said == glyph.said).is_some_and(|at| { walk_marks.swap_remove(at); true })))
                    .map(|glyph| (icon_of(glyph.kind), glyph.said.clone()))
            }))
            // Fleet leaves a lone page's mark off its glyphs; the band names it all the same.
            .chain(
                view.filter(|view| !view.review_in_band)
                    .into_iter()
                    .flat_map(|view| view.sections.iter())
                    .filter(|section| section.kind == NeedsYouSectionKind::ToReview)
                    .flat_map(|section| section.rows.iter())
                    .filter(|row| row.source != ipc::WaitingSource::ReadyToTry)
                    .map(|row| (icon_of(row.glyph.kind), row.glyph.said.clone())),
            )
            .collect();
        let marks: Vec<(&'static str, String)> = if carded { Vec::new() } else { marks };
        if marks.is_empty() && restarts.is_empty() && !carded {
            if let Some(page) = self.pages.get(id) {
                page.keys.mark("question:");
                page.keys.sweep();
            }
            return None;
        }
        let folds = self.folds(id, cx);
        // A band with nothing to list, a restart or pages to review alone, is never drawn open and has no fold.
        let open = self.needs_up(id, cx);
        // The chevron says which way the press goes: down while the card stands open, up once it is folded to the band.
        let chevron_open = if carded { !self.ask_folded(id) } else { open };
        let hue = look.color(token::STEP_WAITING);
        let glyphs: Vec<AnyElement> = marks
            .into_iter()
            .enumerate()
            .map(|(at, (icon, said))| {
                div()
                    .id(SharedString::from(format!("needs-glyph:{at}")))
                    .child(glyph(look, icon, Size::Small, look.color(token::FG_INVERSE)))
                    .tooltip(RichTip::new(icon, said, "Opens the list of what waits on you.").build())
                    .into_any_element()
            })
            .collect();
        let folded_ask: Option<SharedString> = (carded && self.ask_folded(id)).then(|| self.front_ask_name(id, cx)).flatten();
        // A new ask came in while the band was folded: a chip stands before the name, dark against the amber so it is seen.
        let new_chip = (folded_ask.is_some() && self.dock_of(id).is_some_and(|dock| !dock.new_since_fold.is_empty())).then(|| {
            let enter = look.duration(token::DURATION_ENTER);
            // One welcome: it plays in the frames after the chip first appears and never again, where the band is drawn again or
            // the Job is left and come back to. The band is drawn for the Job in front alone.
            let dock = self.dock_of(id);
            let began = dock.and_then(|dock| dock.new_chip_at.get()).unwrap_or_else(|| {
                let now = std::time::Instant::now();
                dock.inspect(|dock| dock.new_chip_at.set(Some(now)));
                now
            });
            let welcome = began.elapsed() < enter;
            let (pad, size) = (look.length(token::SPACE_2), look.length(token::TEXT_2XS));
            let chip = div().rounded_full().bg(look.color(token::BG_BASE)).text_color(look.color(token::FG_INVERSE)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).child("New");
            // gpui draws no scaled box, so the chip grows by its words and its padding, 1.0 to 1.15 and back, as one swell.
            let chip = if welcome {
                chip.with_animation("needs-new-welcome", Animation::new(enter), move |chip, at| {
                    let scale = 1. + SWELL * (at * std::f32::consts::PI).sin();
                    chip.px(pad * scale).text_size(size * scale)
                })
                .into_any_element()
            } else {
                chip.px(pad).text_size(size).into_any_element()
            };
            labelled(div().id("needs-new").flex_none().child(chip), Role::Status, "New")
        });
        // An open item of Look is headed by the band itself: Back, where it stands, and the way to its neighbours.
        let item = if open && crate::ways::looks() { self.look_place(id, cx) } else { None };
        let mut item_keys = item.map(|place| {
            let keys = self.look_band_keys(place, look, cx);
            ItemKeys { back: Some(keys.back), stands: Some(keys.stands), previous: Some(keys.previous), next: Some(keys.next) }
        });
        let trigger = labelled(
            div()
                .id("needs-trigger")
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .items_center()
                // With an item open the band also holds Back, ↑, ↓ and Fold, so the narrowest panel keeps all four by drawing
                // the rest closer: nothing in the band may lie over a key.
                .gap(look.length(if item.is_some() { token::SPACE_1 } else { token::SPACE_2 }))
                .px(look.length(if item.is_some() { token::SPACE_1 } else { token::SPACE_3 }))
                .overflow_hidden()
                .cursor_pointer()
                .child(glyph(look, "bell-ring", Size::Small, look.color(token::FG_INVERSE)))
                .child(div().text_size(look.length(token::TEXT_XS)).font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))).child("Needs you"))
                .children(item_keys.as_mut().and_then(|keys| keys.stands.take()))
                .child(div().flex().items_center().gap(look.length(token::SPACE_1)).children(glyphs))
                .children(carded.then(|| self.ask_dots(id, look, cx)).flatten())
                // Folded, the band still names the ask in front.
                // Sized to its words, so the spacer after it takes only what is left and the name is cut only when it must be.
                .children(new_chip)
                .children(folded_ask.map(|said| div().min_w_0().truncate().text_size(look.length(token::TEXT_XS)).child(said)))
                .child(div().flex_1())
                .when(folds && item.is_none(), |trigger| {
                    trigger.child(glyph(look, if chevron_open { "chevron-down" } else { "chevron-up" }, Size::Small, look.color(token::FG_INVERSE)))
                })
                .on_click(cx.listener(|this, _, window, cx| this.press_needs_band(window, cx))),
            Role::Button,
            "Needs you",
        );
        let high = look.length(token::SPACE_6) + look.length(token::SPACE_1);
        let edge = look.length(token::BORDER_WIDTH);
        // Folded or open, the band lies over the frame's edge and draws that edge itself, over the key at
        // its end, so the frame's amber line runs unbroken round the corner. gpui clips a child to a square
        // box, so the key at the band's end takes the corner itself.
        let corner = look.length(token::RADIUS_LG);
        let last = restarts.len().checked_sub(1);
        // One press puts every ask the sheet holds to him there; a line in the list brings the thread to its card.
        let review_all = (self.review_applies(id, cx) || !self.artifact_items(id, None).is_empty() || carded || self.started_review(id, cx).is_some()).then(|| {
            labelled(
                div()
                    .id("needs-review-all")
                    .flex_none()
                    .h_full()
                    .flex()
                    .items_center()
                    .px(look.length(token::SPACE_3))
                    .when(last.is_none(), |key| key.rounded_tr(corner - edge))
                    .text_size(look.length(token::TEXT_XS))
                    .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                    .cursor_pointer()
                    .hover(|style| style.bg(look.color(token::FG_INVERSE).opacity(0.2)))
                    .child("Review all")
                    .tooltip(RichTip::new("panel-right-open", "Review all", "Opens the review sheet on every ask of this Job.").then("Nothing is sent until you answer.").build())
                    .on_click(cx.listener(|this, _, window, cx| {
                        cx.stop_propagation();
                        this.review_all(window, cx);
                    })),
                Role::Button,
                "Review all",
            )
        });
        let band = div()
            .flex_none()
            .h(high + edge)
            .border_t(edge)
            .border_l(edge)
            .border_r(edge)
            .border_color(hue)
            .flex()
            .items_center()
            .rounded_t(corner)
            .bg(hue)
            .text_color(look.color(token::FG_INVERSE))
            .overflow_hidden()
            .children(item_keys.as_mut().and_then(|keys| keys.back.take()))
            .child(trigger)
            .children(item_keys.as_mut().and_then(|keys| keys.previous.take()))
            .children(item_keys.as_mut().and_then(|keys| keys.next.take()))
            .when(item.is_some() && folds, |band| {
                band.child(labelled(
                    div()
                        .id("needs-fold")
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(look.length(token::H_CONTROL_SM))
                        .rounded(look.length(token::RADIUS_MD))
                        .cursor_pointer()
                        .hover(|style| style.bg(look.color(token::FG_INVERSE).opacity(0.2)))
                        .tooltip(
                            if open {
                                RichTip::new("chevron-down", "Fold", "Hides the list and keeps the band.")
                            } else {
                                RichTip::new("chevron-up", "Open", "Shows the list of what waits on you.")
                            }
                            .build(),
                        )
                        .child(glyph(look, if open { "chevron-down" } else { "chevron-up" }, Size::Small, look.color(token::FG_INVERSE)))
                        .on_click(cx.listener(|this, _, window, cx| this.press_needs_band(window, cx))),
                    Role::Button,
                    "Fold Needs you",
                ))
            })
            .children(review_all)
            .children(restarts.into_iter().enumerate().map(|(at, (command, build, adopt, label))| {
                self.restart_key(id, command, build, adopt, label, if Some(at) == last { Round::TopRight(corner - edge) } else { Round::None }, look, cx)
            }));
        let keys = self.pages.get(id).map(|page| page.keys.clone());
        if let Some(keys) = &keys {
            keys.mark("question:");
        }
        let panel = open.then(|| self.render_panel(id, &things, &review, room, look, cx));
        // The ask in front stands whole under the band, inside the box's frame, so the thread above stays readable. A round of a
        // quiz there sets its question's keys, so it is drawn before the sweep.
        // One at a time: the list he opened stands in the card's place, and folding it brings the card back.
        let card = if open { None } else { self.render_one_ask(id, room, cx) };
        if let Some(keys) = &keys {
            keys.sweep();
        }
        // The band heads the composer's frame. Open, it rises over the thread with the panel under it,
        // and the box below stays where it was.
        let slot = div().relative().flex_none().w_full().h(high);
        let slot = match panel {
            Some(panel) => slot.child(
                div()
                    .absolute()
                    .bottom_0()
                    .left(-edge)
                    .right(-edge)
                    .flex()
                    .flex_col()
                    .child(band)
                    .child(panel),
            ),
            None => slot.child(div().absolute().top(-edge).left(-edge).right(-edge).child(band)),
        };
        Some(div().flex_none().flex().flex_col().child(slot).children(card).into_any_element())
    }

    /// Review all: the panel folds and the sheet opens on every ask of the Job, at the ask in front of the card.
    pub(super) fn review_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_needs(false, None, window, cx);
        let below = self.shown.clone().and_then(|id| self.started_review(&id, cx));
        match self.front_ask(cx).or(below) {
            Some((job, item)) => self.open_review_from(&job, &item, window, cx),
            None => self.open_review(window, cx),
        }
    }

    /// The first page to review that a Job below `id` asks and `id`'s own sheet does not hold, as the Job and its item. Such a
    /// page is a mark on the band and a row of no list, so the band opens the sheet on every Job's asks for it.
    pub(super) fn started_review(&self, id: &str, cx: &gpui::App) -> Option<(String, String)> {
        let view = self.needs_of(id, cx)?;
        let hidden = self.dock_of(id).map(|dock| &dock.hidden);
        view.sections
            .iter()
            .filter(|section| section.kind == NeedsYouSectionKind::ToReview)
            .flat_map(|section| &section.rows)
            .filter(|row| row.source != WaitingSource::ReadyToTry && !hidden.is_some_and(|hidden| hidden.contains(&row.id)))
            .find_map(|row| row.from.as_ref().map(|from| (from.session_id.as_str().to_string(), row.id.clone())))
    }

    /// The band's press while a card is in front: the card folds to the band, and a press on the folded band opens it again. The
    /// list is never drawn over it or instead of it, and none is left waiting to appear when the card goes. False where no card
    /// stands, and the press is the list's.
    fn press_card(&mut self, id: &SharedString, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.ask_queue(id, cx).is_empty() {
            return false;
        }
        if let Some(dock) = self.pages.get_mut(id).map(|page| &mut page.dock) {
            dock.open = Some(false);
        }
        let folded = self.ask_folded(id);
        self.fold_ask(!folded, window, cx);
        true
    }

    /// A press on the band: it folds or opens the panel, or with nothing else to answer opens the sheet.
    fn press_needs_band(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.shown.clone() else { return };
        // A page only a Job below asks is no list to open: the press goes to the sheet that holds it.
        if !self.folds(&id, cx) && self.ask_queue(&id, cx).is_empty() && !self.review_applies(&id, cx) {
            if let Some((job, item)) = self.started_review(&id, cx) {
                self.set_needs(false, None, window, cx);
                self.open_review_from(&job, &item, window, cx);
                return;
            }
        }
        let alone = !self.folds(&id, cx) && self.review_applies(&id, cx);
        if self.press_card(&id, window, cx) {
            return;
        }
        if alone {
            self.review_press(window, cx);
        } else {
            let up = self.needs_up(&id, cx);
            self.set_needs(!up, None, window, cx);
        }
    }

    /// A restart's key at the band's end, as Electron's `RestartKey`: its mark and its label, pressed
    /// folded or open. Nothing starts it again while it runs or once it passed; a failure leaves it
    /// to press again.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn restart_key(&self, id: &str, command: String, build: BuildSource, adopt: bool, label: SharedString, round: Round, look: &Look, cx: &Context<Self>) -> AnyElement {
        let mark = self.dock_of(id).and_then(|dock| dock.runs.get(&command).cloned());
        // A preview rebuild under way, from this key or any other Refresh preview, holds the key at its stage until Fleet is back.
        let refreshing = if build == BuildSource::Preview { self.preview_refreshing(cx) } else { None };
        let held = refreshing.is_some() || matches!(mark, Some(RunMark::Running | RunMark::Passed));
        let (icon, said) = mark.as_ref().map_or(("rotate-cw", SharedString::from(command.clone())), RunMark::look);
        let said = refreshing.as_ref().map_or(said, |now| SharedString::from(now.tip(crate::pairing::macs(cx))));
        let label = if refreshing.is_some() { SharedString::from("Refreshing") } else { label };
        let ink = look.color(token::FG_INVERSE);
        let mark: AnyElement = if refreshing.is_some() {
            crate::titlebar::parts::spinner(SharedString::from(format!("needs-refreshing:{command}")), look.length(token::TEXT_XS), ink, cx).into_any_element()
        } else {
            glyph(look, icon, Size::Small, ink).into_any_element()
        };
        let accent = look.color(token::ACCENT);
        let hover = look.color(token::ACCENT_HOVER);
        labelled(
            div()
                .id(SharedString::from(format!("needs-restart:{command}")))
                .flex_none()
                .h_full()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .px(look.length(token::SPACE_3))
                .bg(accent)
                .map(|key| match round {
                    Round::None => key,
                    Round::TopRight(corner) => key.rounded_tr(corner),
                    Round::All(corner) => key.rounded(corner),
                })
                .text_size(look.length(token::TEXT_XS))
                .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                .when(!held, move |key| key.cursor_pointer().hover(move |style| style.bg(hover)))
                .child(mark)
                .child(label.clone())
                .tooltip(tip(said.to_string()))
                .when(!held, |key| {
                    key.on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.restart(command.clone(), build, adopt, window, cx);
                    }))
                }),
            Role::Button,
            label,
        )
        .into_any_element()
    }

    /// Mark a command pressed in the shown Job.
    fn mark_run(&mut self, job: &SharedString, command: &str, mark: Option<RunMark>, cx: &mut Context<Self>) {
        if let Some(page) = self.pages.get_mut(job) {
            match mark {
                Some(mark) => page.dock.runs.insert(command.to_string(), mark),
                None => page.dock.runs.remove(command),
            };
        }
        // A block document's Run reads the same mark.
        self.blocks_worlds(cx);
        cx.notify();
    }

    /// The restart key: Fleet's build switch, pressed as the title bar's Refresh preview presses it
    /// (`sessions-wired.tsx` `switching`). Fleet answering that it began is the pass.
    fn restart(&mut self, command: String, build: BuildSource, adopt: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = self.shown.clone() else { return };
        // A plain preview refresh is the Refresh row's act, both Macs where another is paired.
        let (route, body) = match (build, adopt) {
            (BuildSource::Preview, false) => {
                let act = crate::pairing::refresh_act(crate::pairing::macs(cx));
                (act.route(), act.body().unwrap_or_else(|| Err("no body".into())))
            }
            _ => ("/fleet/build/change", ipc::encode(&ipc::ChangeFleetBuild { build, adopt, clear: None }).map_err(|why| format!("{why:?}"))),
        };
        self.mark_run(&job, &command, Some(RunMark::Running), cx);
        let Some(port) = self.fleet.as_ref().and_then(|fleet| fleet.read(cx).held().port()) else {
            self.mark_run(&job, &command, Some(RunMark::Failed("Fleet is not connected".into())), cx);
            return;
        };
        cx.spawn_in(window, async move |this, cx| {
            let answer = cx
                .background_executor()
                .spawn(async move {
                    let body = body?;
                    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|why| why.to_string())?;
                    let (status, bytes) = runtime.block_on(crate::transport::post(port, route, body))?;
                    if (200..300).contains(&status) {
                        return Ok(());
                    }
                    Err(ipc::decode::<ipc::WireError>("WireError", &bytes).map_or_else(|_| format!("Fleet answered {status}"), |error| error.message))
                })
                .await;
            let took = answer.is_ok();
            let mark = match answer {
                Ok(()) => RunMark::Passed,
                Err(why) => RunMark::Failed(why.into()),
            };
            let _ = this.update(cx, |this, cx| {
                // Every other Refresh preview reads the rebuild from Fleet's build report, so it is marked there at once.
                if let Some(fleet) = this.fleet.clone().filter(|_| took) {
                    fleet.update(cx, |fleet, cx| fleet.restarting(build, cx));
                }
                this.mark_run(&job, &command, Some(mark), cx)
            });
        })
        .detach();
    }

    /// A run item pressed: its command runs where the Job works (`start_session_run`) on a terminal held under its
    /// row (`terminal::run`), and its row is marked until the run exits. A clean exit is settled by Fleet, which takes
    /// the item off the list. A press while it runs, or once it passed, does nothing (`answers.ts:339-346`); a slash
    /// command goes to the Job as a reply (`answers.ts:523-532`).
    pub(super) fn run_item(&mut self, command: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = self.shown.clone() else { return };
        if self.dock_of(&job).and_then(|dock| dock.runs.get(&command)).is_some_and(|mark| matches!(mark, RunMark::Running | RunMark::Passed)) {
            return;
        }
        if command.trim_start().starts_with('/') {
            self.send_line(command.trim().to_string(), window, cx);
            return;
        }
        self.mark_run(&job, &command, Some(RunMark::Running), cx);
        let view = cx.weak_entity();
        let (held, said) = (job.clone(), command.clone());
        let ended = Rc::new(move |code: Option<i32>, stopped: bool, cx: &mut gpui::App| {
            let mark = match code {
                Some(0) => RunMark::Passed,
                Some(code) => RunMark::Failed(format!("Exited {code}").into()),
                None if stopped => RunMark::Failed("Stopped".into()),
                None => RunMark::Failed("Ended by a signal".into()),
            };
            view.update(cx, |this, cx| this.mark_run(&held, &said, Some(mark), cx)).ok();
        });
        crate::terminal::run::run_item(&job, &command, ended, cx);
        // Brought into view under its row over its first draws: its first output arrives a draw or two after it opens.
        if let Some(page) = self.pages.get_mut(&job) {
            page.dock.reveal = Some((command, Rc::new(std::cell::Cell::new(REVEAL_DRAWS))));
        }
    }

    fn render_panel(&self, id: &SharedString, things: &[Thing], review: &[&NeedsYouRow], room: Pixels, look: &Look, cx: &Context<Self>) -> AnyElement {
        let hue = look.color(token::STEP_WAITING);
        let detail = self.dock_of(id).and_then(|dock| dock.detail.clone());
        let only = Self::only_key(things, review);
        let detail = detail.or_else(|| only.clone());
        let content = match detail.as_ref().and_then(|key| things.iter().find(|thing| &Self::thing_key(thing) == key)) {
            Some(thing) => self.render_detail(id, thing, only.is_some(), look, cx),
            None => Pinned::body(self.render_list(id, look, cx)),
        };
        // Up to 95% of the thread, band included, so the Job's head always shows (`NeedsYouPanel.css`, `__body`). Before the
        // thread has a height it is half the window, a little under Classic's 55vh stand-in, which would cover the tab strip here.
        let thread = self.pages.get(id).map(|page| page.list.viewport_bounds().size.height).unwrap_or_default();
        let band = look.length(token::SPACE_6) + look.length(token::SPACE_1);
        let most = if thread > band { thread * 0.95 - band } else { room * 0.5 - band };
        let scroll = self.dock_of(id).map(|dock| dock.scroll.clone()).unwrap_or_default();
        // A run just started from a row shows whole under it, from where it was last drawn.
        if let Some((command, left)) = self.dock_of(id).and_then(|dock| dock.reveal.clone()).filter(|(_, left)| left.get() > 0) {
            left.set(left.get() - 1);
            if let Some(run) = crate::terminal::run::item_drawn(id, &command, cx) {
                let below = run.bottom() - scroll.bounds().bottom() + look.length(token::SPACE_4);
                if below > gpui::px(0.) {
                    let at = scroll.offset();
                    scroll.set_offset(gpui::point(at.x, at.y - below));
                }
            }
        }
        // A hairline under the head and over the foot once the body scrolls; a layout that changes it draws again.
        let over = scroll.max_offset().y > gpui::px(0.);
        let watched = scroll.clone();
        let watch = gpui::canvas(
            move |_, window, _| {
                if (watched.max_offset().y > gpui::px(0.)) != over {
                    window.refresh();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_0();
        let rule = look.color(token::BORDER_DEFAULT);
        let (has_head, has_foot) = (content.head.is_some(), content.foot.is_some());
        div()
            .id("needs-panel")
            .track_focus(&self.dock_focus)
            .occlude()
            .on_key_down(cx.listener(Self::on_panel_key))
            .relative()
            .max_h(most)
            .flex()
            .flex_col()
            .border_x(look.length(token::BORDER_WIDTH))
            .border_color(hue)
            .bg(look.color(token::BG_RAISED))
            .children(content.head.map(|head| {
                div()
                    .flex_none()
                    .px(look.length(token::SPACE_4))
                    .pt(look.length(token::SPACE_3))
                    .pb(look.length(token::SPACE_3))
                    .border_b(look.length(token::BORDER_WIDTH))
                    .border_color(if over { rule } else { gpui::transparent_black() })
                    .child(head)
            }))
            .child(
                div()
                    .id("needs-body")
                    .track_scroll(&scroll)
                    .min_h_0()
                    .flex_shrink(1.)
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(look.length(token::SPACE_3))
                    .px(look.length(token::SPACE_4))
                    .pt(if has_head { look.length(token::SPACE_1) } else { look.length(token::SPACE_3) })
                    .pb(if has_foot { look.length(token::SPACE_3) } else { look.length(token::SPACE_4) })
                    .child(content.body),
            )
            .children(content.foot.map(|foot| {
                div()
                    .flex_none()
                    .px(look.length(token::SPACE_4))
                    .pt(look.length(token::SPACE_3))
                    .pb(look.length(token::SPACE_4))
                    .border_t(look.length(token::BORDER_WIDTH))
                    .border_color(if over { rule } else { gpui::transparent_black() })
                    .child(foot)
            }))
            .child(watch)
            .into_any_element()
    }

    fn on_panel_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.shown.clone() else { return };
        let typing = self.dock_typing(window, cx);
        match event.keystroke.key.as_str() {
            // A list open over the words of Answer in words is closed by Esc first; the box shuts on the next.
            "escape" if self.note_offering(cx) => {}
            "escape" if self.dock_of(&id).is_some_and(|dock| dock.row_box.is_some()) => {
                self.close_row_box(window, cx);
                cx.stop_propagation();
            }
            "escape" => {
                let in_detail = self.dock_of(&id).is_some_and(|dock| dock.detail.is_some());
                self.set_needs(in_detail, None, window, cx);
                cx.stop_propagation();
            }
            "backspace" if !typing && self.dock_of(&id).is_some_and(|dock| dock.detail.is_some()) => {
                self.set_needs(true, None, window, cx);
                cx.stop_propagation();
            }
            // In Look an open item goes back on ←, moves on ↑ ↓, and sends the mix on Return, where the panel itself holds the keys.
            "left" | "up" | "down" | "enter" if crate::ways::looks() && !typing && !event.keystroke.modifiers.modified() && self.dock_of(&id).is_some_and(|dock| dock.detail.is_some()) => {
                let item = |this: &Self| this.dock_of(&id).and_then(|dock| dock.detail.clone());
                let was = item(self);
                match event.keystroke.key.as_str() {
                    "left" => self.set_needs(true, None, window, cx),
                    "up" | "down" => {
                        self.look_step(if event.keystroke.key == "up" { -1 } else { 1 }, window, cx);
                        if item(self) != was {
                            crate::ui_sounds::moved();
                        }
                    }
                    _ if self.dock_focus.is_focused(window) => {
                        let item = self.dock_of(&id).and_then(|dock| dock.detail.as_ref()).and_then(|key| key.strip_prefix("item:")).map(str::to_string);
                        if let Some(item) = item {
                            self.look_send_mix(&item, window, cx);
                        }
                    }
                    _ => return,
                }
                cx.stop_propagation();
            }
            "b" if !typing && !event.keystroke.modifiers.modified() && self.keyed_handoff(&id, cx).is_some() => {
                if let Some(row) = self.keyed_handoff(&id, cx) {
                    self.flip_handoff_brief(&row, super::handoff::Place::Needs, cx);
                }
                cx.stop_propagation();
            }
            key if !typing && key.len() == 1 && key.chars().all(|c| c.is_ascii_digit()) && !event.keystroke.modifiers.alt => {
                let n = key.parse::<usize>().unwrap_or(0);
                if n >= 1 {
                    if !(crate::ways::looks() && self.look_digit(n, window, cx)) {
                        self.pick_digit(n, window, cx);
                    }
                    cx.stop_propagation();
                }
            }
            _ => {}
        }
    }

    /// The caret is in a box of the panel.
    fn dock_typing(&self, window: &Window, cx: &gpui::App) -> bool {
        let Some(id) = self.shown.as_ref() else { return false };
        self.pages
            .get(id)
            .is_some_and(|page| page.cards.boxes.iter().any(|(name, area)| name.starts_with("dock:") && area.read(cx).focus_handle(cx).contains_focused(window, cx)))
    }

    /// The list: Fleet's sections in its order, each under its label, each row as Fleet gave it. The questions on the
    /// card are one card, where the one in front stands; the others wait behind it.
    fn render_list(&self, id: &SharedString, look: &Look, cx: &Context<Self>) -> AnyElement {
        let in_band = self.band_reviews(id, cx);
        let front = self.front_question(id, cx).map(|row| row.id.clone());
        let listed = |thing: &Thing| match thing {
            Thing::Sheet(item) => Some(self.ask_pointer(&Self::thing_key(thing), item, super::ask_line::Stands::List, look, cx)),
            Thing::Row(row) if super::needs_card::on_card(row) => (front.as_deref() == Some(row.id.as_str())).then(|| self.needs_card(id, row, true, look, cx)),
            _ => Some(self.thing_row(id, thing, look, cx)),
        };
        // The open list stands in the card's place, so it holds every ask in Fleet's sections, the card's own among them.
        div()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_4))
            .children(self.groups(id, cx).into_iter().filter_map(|group| {
                let label = SharedString::from(group.label.to_string());
                // A card to try is its own row beside the review sheet's: the sheet holds no body for it.
                let (cards, rest): (Vec<Thing>, Vec<Thing>) = group.things.into_iter().partition(is_ready);
                let rows: Vec<AnyElement> = if group.kind == NeedsYouSectionKind::ToReview && in_band {
                    let sheet = (!rest.is_empty()).then(|| self.sheet_row(&rest, look, cx));
                    sheet.into_iter().chain(cards.iter().filter_map(listed)).collect()
                } else {
                    rest.iter().chain(cards.iter()).filter_map(listed).collect()
                };
                // A section that held only questions waiting behind the card has nothing of its own to show.
                if rows.is_empty() {
                    return None;
                }
                Some(labelled(
                    div()
                        .id(SharedString::from(format!("needs-group:{label}")))
                        .flex()
                        .flex_col()
                        .gap(look.length(token::SPACE_2))
                        // A ring around the section stands off its heading and rows, as a row's does.
                        .p(look.length(token::SPACE_2))
                        .m(-look.length(token::SPACE_2))
                        .child(
                            div()
                                .text_size(look.length(token::TEXT_2XS))
                                .line_height(look.length(token::LEADING_2XS))
                                .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                                .text_color(look.color(token::FG_MUTED))
                                .child(label.clone()),
                        )
                        .children(rows),
                    Role::Region,
                    label,
                ))
            }))
            .into_any_element()
    }

    /// Where Fleet's band offers the review sheet, the pages to read are one row: a mark for each, and a press
    /// that opens the sheet (Electron's Review row).
    fn sheet_row(&self, pages: &[Thing], look: &Look, cx: &Context<Self>) -> AnyElement {
        let rows: Vec<&NeedsYouRow> = pages.iter().filter_map(|thing| if let Thing::Row(row) = thing { Some(*row) } else { None }).collect();
        let said = rows.iter().map(|row| row.text.as_str()).collect::<Vec<_>>().join(", ");
        let marks = rows.iter().map(|row| glyph(look, icon_of(row.glyph.kind), Size::Mark, look.color(token::FG_MUTED)));
        labelled(
            filled(look, div().id("needs-row:review"))
                .child(labelled(div().id("needs-mark:review").flex_none().flex().items_center().gap(look.length(token::SPACE_1)).children(marks).tooltip(RichTip::new("panel-right-open", "Review", "Opens the review sheet on the pages listed here.").then("Nothing is sent until you answer.").build()), Role::Image, "Review"))
                .child(div().flex_1().min_w_0().truncate().child(SharedString::from(said)))
                .tab_index(0)
                .focus_visible(|style| style.border_color(look.color(token::ACCENT)))
                .on_click(cx.listener(|this, _, window, cx| this.review_press(window, cx))),
            Role::Button,
            "Review",
        )
        .into_any_element()
    }

    /// One thing of the list as a row.
    pub(super) fn thing_row(&self, id: &SharedString, thing: &Thing, look: &Look, cx: &Context<Self>) -> AnyElement {
        let key = Self::thing_key(thing);
        match thing {
            Thing::Sheet(item) => self.ask_pointer(&key, item, super::ask_line::Stands::List, look, cx),
            Thing::Ask(ask) => {
                let open = key.clone();
                self.list_row(id, &key, "message-circle-question-mark", ask_label(ask).into(), ask_text(ask), Box::new(move |this, window, cx| this.set_needs(true, Some(open.clone()), window, cx)), None, look, cx)
            }
            Thing::Lapsed(lapsed) => {
                let open = key.clone();
                let text = lapsed.questions.first().map(|q| q.question.clone()).unwrap_or_default();
                self.list_row(id, &key, "message-circle-question-mark", "Unanswered".into(), text, Box::new(move |this, window, cx| this.set_needs(true, Some(open.clone()), window, cx)), None, look, cx)
            }
            Thing::Row(row) => {
                // A walk the thread draws a card for is one small row here, which brings the thread to its card.
                if let NeedsYouAct::Walk { url } = &row.act {
                    if let Some(small) = self.walk_card_stands(id, url).then(|| self.walk_needs_row(url, look, cx)).flatten() {
                        return small;
                    }
                }
                // Fleet's handoff card is drawn as the thread draws it, in place of a question's row.
                if let Some(card) = (row.source == WaitingSource::Handoff).then(|| self.handoff_in_needs(id, row, look, cx)).flatten() {
                    return card;
                }
                let command = match &row.act {
                    NeedsYouAct::Run { command } | NeedsYouAct::Restart { command, .. } | NeedsYouAct::Steps { command: Some(command), .. } => Some(command),
                    _ => None,
                };
                let ran = command.and_then(|command| self.dock_of(id)?.runs.get(command)).map(RunMark::look);
                // A command meant for another Mac is never run from here: in Look its press opens it whole, with no
                // Run, and otherwise it copies the command, to paste on that Mac.
                let away = command.and(super::run_mac::elsewhere(crate::pairing::macs(cx), row.on.as_deref()));
                let copies = (away.is_some() && !crate::ways::looks()).then(|| command.cloned()).flatten();
                let (icon, said) = match (ran, &away) {
                    (Some(ran), _) => ran,
                    (None, Some(name)) if copies.is_some() => (icon_of(row.glyph.kind), format!("On {name}. Press to copy").into()),
                    (None, Some(name)) => (icon_of(row.glyph.kind), format!("On {name}").into()),
                    (None, None) => (icon_of(row.glyph.kind), row.glyph.said.clone().into()),
                };
                let (act, item) = (row.act.clone(), row.id.clone());
                let open = key.clone();
                let press: Box<dyn Fn(&mut Self, &mut Window, &mut Context<Self>)> = match copies {
                    Some(command) => Box::new(move |_, _, cx| cx.write_to_clipboard(gpui::ClipboardItem::new_string(command.clone()))),
                    None => Box::new(move |this, window, cx| this.press_row(&open, &item, &act, window, cx)),
                };
                self.list_row(id, &key, icon, said, row.text.clone(), press, Some(row), look, cx)
            }
        }
    }

    /// What a press on a row does, as Fleet's `act` says.
    pub(super) fn press_row(&mut self, key: &str, item: &str, act: &NeedsYouAct, window: &mut Window, cx: &mut Context<Self>) {
        // In Look a sketch and a command open whole before anything is done to them; a walk starts at once.
        if crate::ways::looks() && super::look_dock::opens_whole(act) {
            self.set_needs(true, Some(key.to_string()), window, cx);
            return;
        }
        match act {
            // A page he is only to read opens in the reader at once, beside whatever else is owed.
            NeedsYouAct::OpenDocument { path } if item.starts_with("read:") => {
                self.set_needs(false, None, window, cx);
                self.open_document(path, window, cx);
            }
            NeedsYouAct::OpenPlan | NeedsYouAct::OpenSketch { .. } | NeedsYouAct::OpenDocument { .. } | NeedsYouAct::OpenDraft { .. } => {
                // Where the band offers the sheet it opens; else the page is on the thread's card.
                let sheet = self.shown.clone().is_some_and(|id| self.band_reviews(&id, cx));
                if sheet {
                    self.review_press_item(Some(item), window, cx);
                } else if let NeedsYouAct::OpenDraft { row } = act {
                    // A draft opens its card as a tab of the Job (`openDraftCard`).
                    self.set_needs(false, None, window, cx);
                    self.open_draft_tab(row, window, cx);
                } else {
                    self.set_needs(false, None, window, cx);
                    self.pin_shown();
                    cx.notify();
                }
            }
            NeedsYouAct::Answer { options, .. } if !options.is_empty() => self.set_needs(true, Some(key.to_string()), window, cx),
            // A procedure with its command runs it where the Job works, as a command does.
            NeedsYouAct::Run { command } | NeedsYouAct::Steps { command: Some(command), .. } => self.run_item(command.clone(), window, cx),
            NeedsYouAct::Restart { command, build, adopt, .. } => self.restart(command.clone(), *build, *adopt, window, cx),
            NeedsYouAct::Reply | NeedsYouAct::Message => {
                self.set_needs(false, None, window, cx);
                self.to_composer(window, cx);
            }
            NeedsYouAct::OpenJob { id } => self.open_job(id.clone(), cx),
            NeedsYouAct::Done { .. } => self.open_row_box(item, RowBoxFor::Note, window, cx),
            NeedsYouAct::Walk { url } => {
                self.set_needs(false, None, window, cx);
                self.press_walk(url, window, cx);
            }
            NeedsYouAct::Answer { .. } | NeedsYouAct::Steps { command: None, .. } | NeedsYouAct::ApprovePr { .. } => self.set_needs(false, None, window, cx),
            // The row's own buttons do its acts; a press on the row itself does nothing.
            NeedsYouAct::None | NeedsYouAct::QueueStuck { .. } => {}
        }
    }

    /// A row of the list: its mark, its words, and at its end what Fleet says can be done to it.
    #[allow(clippy::too_many_arguments)]
    fn list_row(
        &self,
        id: &SharedString,
        key: &str,
        icon: &'static str,
        said: SharedString,
        text: String,
        press: Box<dyn Fn(&mut JobView, &mut Window, &mut Context<JobView>)>,
        row: Option<&NeedsYouRow>,
        look: &Look,
        cx: &Context<Self>,
    ) -> AnyElement {
        let name = text.clone();
        let dock = self.dock_of(id);
        let page = self.pages.get(id);
        // What the item names, to open: pressed on the row where the row has no act of its own, else on its words.
        let artifact = row.and_then(|row| self.row_artifact(id, &row.id, cx));
        let gone = artifact.as_deref().is_some_and(|named| self.artifact_gone(id, named));
        let own = row.is_some_and(|row| !matches!(row.act, NeedsYouAct::None));
        // A card to try opens in the review panel, whatever act Fleet gave its row: Message would only go to the box.
        let card = row.is_some_and(|row| row.source == ipc::WaitingSource::ReadyToTry);
        let press: Box<dyn Fn(&mut JobView, &mut Window, &mut Context<JobView>)> = match &artifact {
            Some(named) if !own || card => {
                let named = named.clone();
                Box::new(move |this, window, cx| {
                    this.open_named(&named, window, cx);
                })
            }
            _ => press,
        };
        let misread = row.filter(|row| row.dismiss == NeedsYouDismiss::NotAQuestion);
        let spot = misread.zip(page).map(|(_, page)| page.keys.spot(&format!("needs-row:{key}"), cx));
        let refused = row.and(dock).and_then(|dock| dock.said.get(key).cloned());
        let confirmed = misread.is_some_and(|row| self.item_confirmed(id, &row.id, cx) || dock.is_some_and(|dock| dock.confirmed.contains(&row.id)));
        let thumbs = misread.zip(spot.as_ref()).map(|(row, spot)| self.thumbs(&row.id, confirmed, spot.focus.clone(), look, cx));
        let done = row.filter(|row| matches!(row.act, NeedsYouAct::Done { .. })).map(|row| self.done_button(row, look, cx));
        let away = row.and_then(|row| self.away_button(row, look, cx));
        let steps = match row.map(|row| &row.act) {
            Some(NeedsYouAct::Done { steps }) if !steps.is_empty() => Some(self.step_lines(key, steps, look)),
            _ => None,
        };
        let boxed = row.and_then(|row| self.row_box_under(id, &row.id, look, cx));
        let stuck = row.and_then(|row| self.stuck_acts(row, look, cx));
        let buttons = row.filter(|row| ways::answers_with_buttons() && !row_options(row).is_empty()).map(|row| {
            let keyed = self.keyed_row(id, cx).is_some_and(|(item, _)| item == row.id);
            self.answer_buttons(row, keyed, look, cx)
        });
        let words = match artifact.as_ref().filter(|_| own && !gone && !card) {
            Some(named) => self.artifact_words(id, named, text, buttons.is_none(), look, cx),
            // A To do row's words are selectable, so he can copy what he is asked to do. A press on them only
            // selects: the row's press would open the note box, whose field then takes ⌘C and copies nothing.
            None if done.is_some() => div()
                .id(SharedString::from(format!("needs-words:{key}")))
                .flex_1()
                .min_w_0()
                .cursor_text()
                .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(|_, _, cx| cx.stop_propagation())
                .child(TextView::markdown(gpui::ElementId::Name(format!("needs-words:{key}").into()), text).w_full().selectable(true))
                .into_any_element(),
            None => div().flex_1().min_w_0().when(buttons.is_none(), |words| words.truncate()).child(SharedString::from(text)).into_any_element(),
        };
        // A walk Fleet is still building is owed him at once and reads Building until it is ready.
        let building = row.and_then(|row| match &row.act {
            NeedsYouAct::Walk { url } => Some(url),
            _ => None,
        });
        let building = building.is_some_and(|url| self.walk_building(id, url, cx));
        let (mark_glyph, said) = if building {
            (super::walks_tab::spinning(glyph(look, "loader-circle", Size::Mark, look.color(token::STEP_RUNNING)), key, look), SharedString::from("Building"))
        } else {
            (glyph(look, icon, Size::Mark, look.color(token::FG_MUTED)).into_any_element(), said)
        };
        let mark = div().id(SharedString::from(format!("needs-mark:{key}"))).flex_none().child(mark_glyph).tooltip(mark_tip(if building { "loader-circle" } else { icon }, said.clone(), row, building).build());
        // The mark is named as its tooltip reads; on a To do it is also where a press opens the note box.
        let mark = labelled(mark, Role::Image, said).into_any_element();
        let line = filled(look, div().id(SharedString::from(format!("needs-row:{key}"))))
            .child(mark)
            .child(words)
            .children(building.then(|| div().id(SharedString::from(format!("needs-building:{key}"))).flex_none().text_color(look.color(token::STEP_RUNNING)).child("Building")))
            .children(thumbs)
            .children(done)
            .children(away)
            .on_click(cx.listener(move |this, _, window, cx| press(this, window, cx)));
        let line = if spot.is_none() { line.tab_index(0).focus_visible(|style| style.border_color(look.color(token::ACCENT))) } else { line };
        // A sentence Fleet read from a reply: a right press offers A question and Not a question.
        let line = match (misread, spot.as_ref()) {
            (Some(row), Some(spot)) => {
                let item_id = row.id.clone();
                self.menu_on(
                    line.track_focus(&spot.focus),
                    spot,
                    "Question",
                    spot.focus.clone(),
                    Rc::new(move || misread_entries(confirmed)),
                    Rc::new(move |this, choice, window, cx| match choice {
                        "yes" => this.misread_yes(&item_id, window, cx),
                        _ => this.misread_no(&item_id, window, cx),
                    }),
                    cx,
                )
            }
            _ => line,
        };
        let line = labelled(line, Role::Button, if building { format!("Open {name}, Building") } else { format!("Open {name}") }).into_any_element();
        // A run item's run, under its row while it is held (`HeldTerminal`).
        let ran = row
            .and_then(|row| match &row.act {
                NeedsYouAct::Run { command } | NeedsYouAct::Steps { command: Some(command), .. } => Some(command.clone()),
                _ => None,
            })
            .and_then(|command| crate::terminal::run::under_item(id, &command, cx));
        let unheld = gone.then(|| {
            labelled(
                div().id(SharedString::from(format!("needs-gone:{key}"))).px(look.length(token::SPACE_3)).text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_SM)).text_color(look.color(token::FG_MUTED)).child("No longer held"),
                Role::Label,
                "No longer held",
            )
            .into_any_element()
        });
        if steps.is_none() && boxed.is_none() && refused.is_none() && ran.is_none() && buttons.is_none() && unheld.is_none() && stuck.is_none() {
            return line;
        }
        div()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_1))
            .child(line)
            .children(unheld)
            .children(buttons)
            .children(stuck)
            .children(steps)
            .children(boxed)
            .children(refused.map(|why| super::acts::refusal(look, key, why)))
            .children(ran)
            .into_any_element()
    }

    /// Whether Fleet's record says the sentence read from a reply was said to be a question.
    fn item_confirmed(&self, id: &str, item: &str, cx: &gpui::App) -> bool {
        self.record(id, cx).and_then(|record| record.waiting_for.iter().find(|one| one.id == item)).is_some_and(|one| one.confirmed)
    }

    /// The procedure a To do row carries, one numbered line each, under the row.
    fn step_lines(&self, key: &str, steps: &[String], look: &Look) -> AnyElement {
        // Markdown, so the words can be selected and copied, and a command in backticks reads as code.
        let source = steps.iter().enumerate().map(|(at, step)| format!("{}. {step}", at + 1)).collect::<Vec<_>>().join("\n");
        div()
            .id(SharedString::from(format!("needs-steps:{key}")))
            .px(look.length(token::SPACE_3))
            .child(
                TextView::markdown(gpui::ElementId::Name(format!("needs-steps-words:{key}").into()), source)
                    .w_full()
                    .text_size(look.length(token::TEXT_XS))
                    .line_height(look.length(token::LEADING_SM))
                    .text_color(look.color(token::FG_MUTED))
                    .selectable(true),
            )
            .into_any_element()
    }

    /// A small press at a row's end, a tab stop that Enter and Space press.
    fn row_control(&self, id: impl Into<gpui::ElementId>, primary: bool, look: &Look, cx: &gpui::App) -> gpui::Stateful<gpui::Div> {
        let control = div()
            .id(id)
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .h(look.length(token::H_CONTROL_SM))
            .min_w(look.length(token::H_CONTROL_SM))
            .rounded(look.length(token::RADIUS_MD))
            .cursor_pointer()
            .text_size(look.length(token::TEXT_XS))
            .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
            .tab_index(0)
            .focus_visible(|style| style.border_1().border_color(look.color(token::ACCENT)));
        let control = if primary {
            control.bg(look.color(token::ACCENT)).text_color(look.color(token::TEXT_ON_ACCENT)).hover(|style| style.bg(look.color(token::ACCENT_HOVER)))
        } else {
            control.text_color(look.color(token::FG_MUTED)).hover(|style| style.bg(look.color(token::BG_RAISED)).text_color(look.color(token::FG_DEFAULT)))
        };
        // On a Job that runs on another Mac the control is off, and its tooltip says where it runs.
        super::acts::gated(control, self.off_shown(cx))
    }

    /// Done on a To do row: he did it. The row goes at once with whatever note is in its box.
    fn done_button(&self, row: &NeedsYouRow, look: &Look, cx: &Context<Self>) -> AnyElement {
        let item = row.id.clone();
        labelled(
            self.row_control(SharedString::from(format!("needs-done:{}", row.id)), true, look, cx)
                .px(look.length(token::SPACE_3))
                .child("Done")
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    let note = this.typed_in(&format!("dock:row:{item}"), Mode::Note, cx);
                    this.done_row(&item, Some(note), window, cx);
                })),
            Role::Button,
            "Done",
        )
        .into_any_element()
    }

    /// How a row is put away, as Fleet's `dismiss` says: nothing, a ×, Skip, or a × that takes a reason.
    /// A sentence read from a reply is put away by the thumbs, drawn beside it.
    fn away_button(&self, row: &NeedsYouRow, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let item = row.id.clone();
        let name = format!("Remove {}", row.text);
        match row.dismiss {
            NeedsYouDismiss::None | NeedsYouDismiss::NotAQuestion => None,
            NeedsYouDismiss::Plain => Some(
                labelled(
                    self.row_control(SharedString::from(format!("needs-remove:{}", row.id)), false, look, cx)
                        .size(look.length(token::H_CONTROL_SM))
                        .when(self.off_shown(cx).is_none(), |control| control.tooltip(tip("Remove")))
                        .child(glyph(look, "x", Size::Small, look.color(token::FG_MUTED)))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.dismiss_row(&item, None, false, window, cx);
                        })),
                    Role::Button,
                    name,
                )
                .into_any_element(),
            ),
            NeedsYouDismiss::Skip => Some(
                labelled(
                    self.row_control(SharedString::from(format!("needs-skip:{}", row.id)), false, look, cx)
                        .px(look.length(token::SPACE_3))
                        .child("Skip")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.dismiss_row(&item, None, false, window, cx);
                        })),
                    Role::Button,
                    "Skip",
                )
                .into_any_element(),
            ),
            NeedsYouDismiss::Reason => Some(
                labelled(
                    self.row_control(SharedString::from(format!("needs-remove:{}", row.id)), false, look, cx)
                        .size(look.length(token::H_CONTROL_SM))
                        .when(self.off_shown(cx).is_none(), |control| control.tooltip(tip("Remove")))
                        .child(glyph(look, "x", Size::Small, look.color(token::FG_MUTED)))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.open_row_box(&item, RowBoxFor::Reason, window, cx);
                        })),
                    Role::Button,
                    name,
                )
                .into_any_element(),
            ),
        }
    }

    /// Open the one-line box under a row for its reason or its note, or put it away if it is open for that.
    pub(super) fn open_row_box(&mut self, row: &str, what: RowBoxFor, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.shown.clone() else { return };
        if self.dock_of(&id).and_then(|dock| dock.row_box.as_ref()).is_some_and(|open| open.row == row && open.what == what) {
            self.close_row_box(window, cx);
            return;
        }
        self.drop_row_box();
        let area = cx.new(|cx| gpui_component::input::TextareaState::new(window, cx).auto_grow(1, 3).submit_on_enter(true));
        // His words for a question are kept as he types them, under Classic's `waiting:<job>:<item>`, and his reason for
        // waiving a finding under `waive:<job>:<item>|<finding>`.
        let kept = match what {
            RowBoxFor::Words => Some(format!("waiting:{id}:{row}")),
            RowBoxFor::Waive => Some(format!("waive:{id}:{row}")),
            _ => None,
        };
        if let Some(kept) = kept.as_ref().filter(|_| what == RowBoxFor::Waive) {
            let draft = self.draft_of(kept);
            if !draft.text.is_empty() {
                area.update(cx, |area, cx| area.set_value(draft.content(), window, cx));
            }
        }
        // Answer in words carries pictures, tags and formatting; the other two boxes are one plain line.
        let note = (what == RowBoxFor::Words).then(|| {
            let draft = self.draft_of(&format!("waiting:{id}:{row}"));
            if !draft.text.is_empty() {
                area.update(cx, |area, cx| area.set_value(draft.content(), window, cx));
            }
            let scope = self.note_scope(cx);
            cx.new(|cx| RichNote::new(area.clone(), "Answer in words", scope, window, cx))
        });
        let typing = kept.map(|kept| {
            cx.subscribe_in(&area, window, move |this, area, event: &InputEvent, _, cx| {
                if let InputEvent::Change = event {
                    this.keep_draft(&kept, kept_of(area, cx), cx);
                }
            })
        });
        let enter = cx.subscribe_in(&area, window, |this, _, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::PressEnter { shift: false, .. }) {
                this.send_row_box(window, cx);
            }
        });
        area.update(cx, |area, cx| area.focus(window, cx));
        if let Some(page) = self.pages.get_mut(&id) {
            page.cards.boxes.insert(format!("dock:row:{row}:{:?}", Mode::Note), area);
            if let Some(note) = note {
                page.cards.notes.insert(format!("dock:row:{row}:{:?}", Mode::Note), note);
            }
            page.dock.row_box = Some(RowBox { row: row.to_string(), what, _enter: enter, _typing: typing });
        }
        cx.notify();
    }

    /// Forget the open box and what was typed in it.
    fn drop_row_box(&mut self) {
        let Some(id) = self.shown.clone() else { return };
        if let Some(page) = self.pages.get_mut(&id) {
            if page.dock.row_box.take().is_some() {
                page.cards.boxes.retain(|name, _| !name.starts_with("dock:row:"));
                page.cards.notes.retain(|name, _| !name.starts_with("dock:row:"));
            }
        }
    }

    /// Esc: the box goes, nothing is sent, and the keys are the panel's again.
    pub(super) fn close_row_box(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.drop_row_box();
        self.row_home(window, cx);
        cx.notify();
    }

    /// Where the keys go once a row's box is done with: the panel while it is up, else the message box, as a
    /// To do's strip is drawn only with the panel down.
    fn row_home(&self, window: &mut Window, cx: &mut Context<Self>) {
        match self.shown.as_ref() {
            Some(id) if !self.needs_up(id, cx) && !self.closed(id, cx) => self.composer.input.update(cx, |input, cx| input.focus(window, cx)),
            _ => window.focus(&self.dock_focus, cx),
        }
    }

    /// Enter in the box: the reason removes the row, the note is done.
    fn send_row_box(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.shown.clone() else { return };
        let Some((row, what)) = self.dock_of(&id).and_then(|dock| dock.row_box.as_ref()).map(|open| (open.row.clone(), open.what)) else { return };
        let words = self.typed_in(&format!("dock:row:{row}"), Mode::Note, cx);
        let extras = self.extras_of(&format!("dock:row:{row}"), Mode::Note, cx);
        match what {
            RowBoxFor::Reason => self.dismiss_row(&row, Some(words), false, window, cx),
            RowBoxFor::Note => self.done_row(&row, Some(words), window, cx),
            RowBoxFor::Words => self.answer_row_words(&row, words, extras, window, cx),
            RowBoxFor::Waive => {
                if words.trim().is_empty() {
                    return;
                }
                self.keep_words(&format!("waive:{id}:{row}"), "", cx);
                self.drop_row_box();
                self.waive_leftover(&row, words, window, cx);
            }
        }
        self.row_home(window, cx);
    }

    /// The Job a row of the shown Job's Needs you waits in: a Job it started where the row is one of its asks, else the shown Job.
    fn shown_ask_owner(&self, item: &str, cx: &gpui::App) -> String {
        let shown = self.shown.clone().unwrap_or_default();
        self.ask_owner(&shown, item, cx)
    }

    /// Put a row away. It leaves the list at once; Fleet's refusal puts it back with its words, except that nothing is waiting
    /// under it any more, which leaves it away.
    pub(super) fn dismiss_row(&mut self, item: &str, reason: Option<String>, misread: bool, window: &mut Window, cx: &mut Context<Self>) {
        let reason = reason.map(|words| words.trim().to_string()).filter(|words| !words.is_empty());
        let body = ipc::encode(&DismissWaiting { session_id: SessionId::carried(self.shown_ask_owner(item, cx)), item_id: item.to_string(), reason, misread });
        self.settle_row(item, "/sessions/waiting/dismiss", body.map_err(|why| format!("{why:?}")), window, cx);
    }

    /// He did what a To do row asked: `done_waiting`, with his note if he gave one.
    pub(super) fn done_row(&mut self, item: &str, note: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let note = note.map(|words| words.trim().to_string()).filter(|words| !words.is_empty());
        let body = ipc::encode(&DoneWaiting { session_id: SessionId::carried(self.shown_ask_owner(item, cx)), item_id: item.to_string(), note });
        self.settle_row(item, "/sessions/waiting/done", body.map_err(|why| format!("{why:?}")), window, cx);
    }

    /// The row goes now; a refusal takes that back and says Fleet's reason under it. Fleet saying nothing waits under the row
    /// (`SESSION_WAITING_UNHELD`) is no refusal of his: the row stays gone and nothing is said.
    pub(super) fn settle_row(&mut self, item: &str, route: &'static str, body: Result<String, String>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = self.shown.clone() else { return };
        self.drop_row_box();
        // The last question of a card answered, the call stays put away until the thread head drops it: the head comes after
        // the list, and in between it would draw the card again.
        let call = super::one_ask::call_of(item).filter(|call| {
            let others = self.record(&job, cx).map(|record| record.waiting_for.iter().filter(|one| super::one_ask::call_of(&one.id) == Some(*call) && one.id != item).map(|one| one.id.clone()).collect::<Vec<_>>()).unwrap_or_default();
            others.iter().all(|one| self.dock_of(&job).is_some_and(|dock| dock.hidden.contains(one)))
        });
        let call = call.map(super::one_ask::call_key);
        if let Some(dock) = self.dock_mut() {
            dock.hidden.insert(item.to_string());
            dock.hidden.extend(call.clone());
            if dock.detail.as_deref() == Some(&format!("item:{item}")) {
                dock.detail = None;
            }
            dock.said.remove(&format!("item:{item}"));
        }
        // On mock data nothing answers, so the view is grouped again without the row.
        self.want_needs(&job, cx);
        let (back, item) = (job.clone(), item.to_string());
        self.post_with(
            job,
            route,
            body,
            move |this, why, cx| {
                if this.refused_unheld() {
                    cx.notify();
                    return;
                }
                if let Some(page) = this.pages.get_mut(&back) {
                    page.dock.hidden.remove(&item);
                    if let Some(call) = &call {
                        page.dock.hidden.remove(call);
                    }
                    page.dock.said.insert(format!("item:{item}"), why);
                }
                cx.notify();
            },
            window,
            cx,
        );
        self.row_home(window, cx);
        cx.notify();
    }

    /// The box open under a row, as its press opened it: Enter sends it and Esc puts it away.
    pub(super) fn row_box_under(&self, id: &SharedString, row: &str, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let open = self.dock_of(id)?.row_box.as_ref().filter(|open| open.row == row)?;
        let name = match open.what {
            RowBoxFor::Reason => "Reason",
            RowBoxFor::Note => "Note with Done",
            RowBoxFor::Words => "Answer in words",
            RowBoxFor::Waive => "Reason for waiving",
        };
        let area = self.box_of(&format!("dock:row:{row}"), Mode::Note, name, look, cx)?;
        // Enter sends it, as the cap beside the page's other boxes says.
        Some(div().flex().items_center().gap(look.length(token::SPACE_2)).child(div().flex_1().min_w_0().child(area)).child(super::acts::kbd(look, "\u{21b5}")).into_any_element())
    }

    /// A question's options as presses, when he answers with buttons: only each option's name, the Job's pick as
    /// "My pick: <name>" filled, what choosing means in the tooltip, and under them Answer in words while it is on.
    /// `keyed` puts 1 to 9 on them: the keys press the options of one question at a time.
    fn answer_buttons(&self, row: &NeedsYouRow, keyed: bool, look: &Look, cx: &Context<Self>) -> AnyElement {
        let options = row_options(row);
        let pick = ways::pick_of(options);
        let page = self.shown.as_ref().and_then(|id| self.pages.get(id));
        let group = page.map(|page| page.keys.spot(&format!("answers-group:{}", row.id), cx));
        let tip_card = page.zip(self.shown.as_ref()).and_then(|(page, id)| {
            let (_, at) = self.dock_of(id)?.tip.clone().filter(|(item, _)| *item == row.id)?;
            let said = ways::button_tip(options, at)?;
            let group = page.keys.spot_of(&format!("answers-group:{}", row.id))?.bounds.get();
            let button = page.keys.spot_of(&format!("answer-btn:{}:{at}", row.id))?.bounds.get();
            (group.size.width > gpui::px(0.)).then(|| answer_tip_card(said, group, button, look))
        });
        let buttons = (0..options.len()).map(|at| {
            let word: SharedString = ways::button_word(options, at).into();
            let (weight, icon) = if pick == Some(at) { (Weight::JobPick, Some("check")) } else { (Weight::Plain, None) };
            let cap = (keyed && at < 9).then(|| SharedString::from((at + 1).to_string()));
            let mut button = press(format!("answer:{}:{at}", row.id), word.clone(), icon, cap, weight, look).max_w_full();
            // The sentence is drawn by this view under the button and no wider than the panel, where a tooltip runs to the window's edge.
            if ways::button_tip(options, at).is_some() {
                let over = row.id.clone();
                button = button.on_hover(cx.listener(move |this, over_it: &bool, _, cx| this.answer_tip(&over, at, *over_it, cx)));
            }
            if let Some(spot) = page.map(|page| page.keys.spot(&format!("answer-btn:{}:{at}", row.id), cx)) {
                let drawn = spot.bounds.clone();
                button = button.child(canvas(move |bounds, _, _| drawn.set(bounds), |_, _, _, _| {}).absolute().top_0().left_0().size_full());
            }
            let (item, by_key) = (row.id.clone(), row.id.clone());
            let button = button
                .on_click(cx.listener(move |this, _, window, cx| this.answer_row(&item, at, window, cx)))
                .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                    let key = &event.keystroke;
                    if matches!(key.key.as_str(), "enter" | "space") && !key.modifiers.modified() {
                        cx.stop_propagation();
                        this.answer_row(&by_key, at, window, cx);
                    }
                }));
            labelled(button, Role::Button, word).into_any_element()
        });
        // Options the asker drew as stills show them above the buttons; a press on a still opens it large, its words answer as its button does.
        let stills = crate::option_pictures::stills(&row.id, options, None, self.port(cx), look.color(token::STEP_WAITING), look, &|at| {
            let item = row.id.clone();
            Box::new(cx.listener(move |this, _, window, cx| this.answer_row(&item, at, window, cx)))
        }, cx);
        let words = ways::words_under_buttons().then(|| {
            let item = row.id.clone();
            labelled(
                press(format!("answer-words:{}", row.id), "Answer in words".into(), None, None, Weight::Bare, look)
                    .on_click(cx.listener(move |this, _, window, cx| this.open_row_box(&item, RowBoxFor::Words, window, cx))),
                Role::Button,
                "Answer in words",
            )
        });
        labelled(
            div()
                .id(SharedString::from(format!("answers:{}", row.id)))
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_2))
                .children(stills)
                .child(div().flex().flex_wrap().items_center().gap(look.length(token::SPACE_2)).children(buttons))
                .children(words)
                .children(group.map(|group| {
                    let drawn = group.bounds.clone();
                    canvas(move |bounds, _, _| drawn.set(bounds), |_, _, _, _| {}).absolute().top_0().left_0().size_full()
                }))
                .children(tip_card),
            Role::Group,
            "Answers",
        )
        .into_any_element()
    }

    /// The pointer came onto a button, or left it.
    fn answer_tip(&mut self, item: &str, at: usize, over: bool, cx: &mut Context<Self>) {
        let Some(dock) = self.dock_mut() else { return };
        let this_one = (item.to_string(), at);
        let next = if over { Some(this_one) } else { dock.tip.clone().filter(|one| *one != this_one) };
        if dock.tip != next {
            dock.tip = next;
            cx.notify();
        }
    }

    /// The question the number keys press now, and how many options it has: the one open, else the first the list
    /// shows. A question the thread asks, which has its own deck, keeps the keys while it is up.
    pub(super) fn keyed_row(&self, id: &str, cx: &gpui::App) -> Option<(String, usize)> {
        if !ways::answers_with_buttons() {
            return None;
        }
        let (things, _) = self.things(id, cx);
        let asking = |thing: &Thing| match thing {
            Thing::Row(row) if !row_options(row).is_empty() => Some((row.id.clone(), row_options(row).len())),
            _ => None,
        };
        match self.dock_of(id).and_then(|dock| dock.detail.clone()) {
            Some(open) => things.iter().find(|thing| Self::thing_key(thing) == open).and_then(asking),
            None if things.iter().any(|thing| matches!(thing, Thing::Ask(_) | Thing::Lapsed(_))) => None,
            // The questions on the card stand as one: the keys are on the one in front.
            None => match things.iter().find(|thing| asking(thing).is_some()) {
                Some(Thing::Row(row)) if super::needs_card::on_card(row) => self.front_question(id, cx).map(|row| (row.id.clone(), row_options(row).len())),
                first => first.and_then(asking),
            },
        }
    }

    /// The handoff card the number keys and B press now: the item open, else the first question the list
    /// shows, where that is a handoff. Its thread row's id.
    pub(super) fn keyed_handoff(&self, id: &str, cx: &gpui::App) -> Option<String> {
        let (things, _) = self.things(id, cx);
        let asking = |thing: &Thing<'_>| match thing {
            Thing::Row(row) if !row_options(row).is_empty() => Some(row.id.clone()),
            _ => None,
        };
        let item = match self.dock_of(id).and_then(|dock| dock.detail.clone()) {
            Some(open) => things.iter().find(|thing| Self::thing_key(thing) == open).and_then(asking),
            None if things.iter().any(|thing| matches!(thing, Thing::Ask(_) | Thing::Lapsed(_))) => None,
            None => things.iter().find_map(asking),
        }?;
        item.strip_prefix(super::handoff::ITEM_PREFIX).map(str::to_string)
    }

    /// A handoff item drawn as its card, read off the thread's row. None where the thread does not hold it yet.
    fn handoff_in_needs(&self, id: &str, row: &NeedsYouRow, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let card = self.handoff_of(id, row.id.strip_prefix(super::handoff::ITEM_PREFIX)?, cx)?;
        let page = self.pages.get(id)?;
        Some(self.handoff_card(&card, super::handoff::Place::Needs, page, look, cx))
    }

    /// A button pressed: the option goes to Fleet as the whole pick and the row goes at once.
    pub(super) fn answer_row(&mut self, item: &str, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.shown.clone() else { return };
        let body = ipc::encode(&AnswerWaiting { session_id: SessionId::carried(self.ask_owner(&id, item, cx)), item_id: item.to_string(), choice: u32::try_from(at).ok(), text: None, mode: None, fixed: None, extras: Default::default() });
        self.settle_row(item, "/sessions/waiting/answer", body.map_err(|why| format!("{why:?}")), window, cx);
    }

    /// Answer in words: what he typed goes as his own words, and what was kept for the box goes.
    pub(super) fn answer_row_words(&mut self, item: &str, words: String, extras: ipc::AnswerExtras, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.shown.clone() else { return };
        let words = words.trim().to_string();
        if words.is_empty() {
            return;
        }
        self.keep_words(&format!("waiting:{id}:{item}"), "", cx);
        let body = ipc::encode(&AnswerWaiting { session_id: SessionId::carried(self.ask_owner(&id, item, cx)), item_id: item.to_string(), choice: None, text: Some(words), mode: None, fixed: None, extras });
        self.settle_row(item, "/sessions/waiting/answer", body.map_err(|why| format!("{why:?}")), window, cx);
    }

    /// The thread goes to its end.
    pub(super) fn pin_shown(&mut self) {
        if let Some(id) = self.shown.clone() {
            self.pin(&id);
        }
    }

    /// The two thumbs at the end of a sentence Fleet read from a reply: A question, and Not a question.
    /// Confirmed, Fleet has nothing left to ask, so there are none.
    pub(super) fn thumbs(&self, item: &str, confirmed: bool, back: FocusHandle, look: &Look, cx: &Context<Self>) -> AnyElement {
        let thumb = |id: &'static str, said: &'static str, icon: &'static str, yes: bool| {
            let (item, back) = (item.to_string(), back.clone());
            labelled(
                div()
                    .id(SharedString::from(format!("{id}:{item}")))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(look.length(token::H_CONTROL_SM))
                    .rounded(look.length(token::RADIUS_MD))
                    .cursor_pointer()
                    .hover(|style| style.bg(look.color(token::BG_HOVER)))
                    .tooltip(tip(said))
                    .child(glyph(look, icon, Size::Small, look.color(token::FG_MUTED)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        if yes {
                            this.misread_yes(&item, window, cx);
                            window.focus(&back, cx);
                        } else {
                            this.misread_no(&item, window, cx);
                        }
                    })),
                Role::Button,
                said,
            )
        };
        div()
            .flex_none()
            .flex()
            .items_center()
            .children((!confirmed).then(|| thumb("misread-yes", "A question", "thumbs-up", true)))
            .child(thumb("misread-no", "Not a question", "thumbs-down", false))
            .into_any_element()
    }

    /// Thumbs up: the sentence is a question. It reads confirmed at once; a refusal takes that back.
    pub(super) fn misread_yes(&mut self, item: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = self.shown.clone() else { return };
        if let Some(dock) = self.dock_mut() {
            dock.confirmed.insert(item.to_string());
            dock.said.remove(&format!("item:{item}"));
        }
        let body = ipc::encode(&ConfirmWaiting { session_id: SessionId::carried(self.ask_owner(&job, item, cx)), item_id: item.to_string() }).map_err(|why| format!("{why:?}"));
        let (back, item) = (job.clone(), item.to_string());
        self.post_with(
            job,
            "/sessions/waiting/confirm",
            body,
            move |this, why, cx| {
                if let Some(page) = this.pages.get_mut(&back) {
                    page.dock.confirmed.remove(&item);
                    page.dock.said.insert(format!("item:{item}"), why);
                }
                cx.notify();
            },
            window,
            cx,
        );
        cx.notify();
    }

    /// Thumbs down: the sentence asked nothing. It leaves the list at once; a refusal puts it back.
    pub(super) fn misread_no(&mut self, item: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.dismiss_row(item, None, true, window, cx);
    }

    /// What an open thing draws: its head, its answers and its foot, each in the place the panel's item view and the card give it.
    pub(super) fn thing_pinned(&self, id: &SharedString, thing: &Thing, look: &Look, cx: &Context<Self>) -> Pinned {
        match thing {
            Thing::Sheet(item) => Pinned::body(self.ask_pointer(&Self::thing_key(thing), item, super::ask_line::Stands::List, look, cx)),
            Thing::Ask(ask) if ask.call.questions.is_empty() => self.permission(id, ask, look, cx),
            Thing::Ask(ask) => self.deck(id, &ask.call.call, &ask.call.questions, true, false, super::deck::Source::Call(ask.call.call.clone()), look, cx),
            Thing::Lapsed(lapsed) => self.deck(id, &lapsed.id, &lapsed.questions, true, false, super::deck::Source::Lapsed(lapsed.id.clone()), look, cx),
            // A Job's builds to try are never a question: its newest open build is drawn whole, with its own answers.
            Thing::Row(row) if row.source == WaitingSource::ReadyToTry => Pinned::body(self.ready_in_band(id, look, cx)),
            Thing::Row(row) if super::needs_card::on_card(row) => Pinned::body(self.needs_card(id, row, false, look, cx)),
            Thing::Row(row) if ways::answers_with_buttons() && !row_options(row).is_empty() => {
                let keyed = self.keyed_row(id, cx).is_some_and(|(item, _)| item == row.id);
                let ask = div().text_size(look.length(token::TEXT_BASE)).line_height(look.length(token::LEADING_BASE)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(row.text.clone()));
                let buttons = div().flex().flex_col().gap(look.length(token::SPACE_3)).child(self.answer_buttons(row, keyed, look, cx)).children(self.row_box_under(id, &row.id, look, cx));
                Pinned { stepper: None, head: Some(ask.into_any_element()), body: buttons.into_any_element(), foot: None }
            }
            Thing::Row(row) => {
                let questions = vec![ipc::AskedQuestion {
                    question: row.text.clone(),
                    header: String::new(),
                    multi_select: false,
                    options: row_options(row)
                        .iter()
                        .map(|option| ipc::AskedChoice { label: option.label.clone(), description: option.description.clone().unwrap_or_default(), preview: String::new() })
                        .collect(),
                }];
                self.deck_with(id, &row.id, &questions, row_options(row), false, true, super::deck::Source::Waiting(row.id.clone()), look, cx)
            }
        }
    }

    fn render_detail(&self, id: &SharedString, thing: &Thing, only: bool, look: &Look, cx: &Context<Self>) -> Pinned {
        // In Look an item has the Needs you head, and a sketch, a walk, a command or a picture question its own page.
        if crate::ways::looks() {
            if let Thing::Row(row) = thing {
                if let Some(page) = self.look_body(id, row, look, cx) {
                    let said = self.dock_of(id).and_then(|dock| dock.said.get(&Self::thing_key(thing)).cloned());
                    return Pinned::body(div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap(look.length(token::SPACE_3))
                        .child(page)
                        .children(said.map(|why| super::acts::refusal(look, "dock", why)))
                        .into_any_element());
                }
            }
        }
        if let Thing::Row(row) = thing {
            if let Some(card) = (row.source == WaitingSource::Handoff).then(|| self.handoff_in_needs(id, row, look, cx)).flatten() {
                return Pinned::body(card);
            }
        }
        let back = labelled(
            div()
                .id("needs-back")
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .size(look.length(token::H_CONTROL_SM))
                .rounded(look.length(token::RADIUS_MD))
                .cursor_pointer()
                .hover(|style| style.bg(look.color(token::BG_HOVER)))
                .tooltip(tip("Back"))
                .child(glyph(look, "chevron-left", Size::Mark, look.color(token::FG_MUTED)))
                .on_click(cx.listener(move |this, _, window, cx| this.set_needs(!only, None, window, cx))),
            Role::Button,
            "Back",
        );
        let body = self.thing_pinned(id, thing, look, cx);
        let said = self.dock_of(id).and_then(|dock| dock.said.get(&Self::thing_key(thing)).cloned());
        // A sentence Fleet read from a reply carries its thumbs in the head too.
        let head_thumbs = match thing {
            Thing::Row(row) if row.dismiss == NeedsYouDismiss::NotAQuestion => {
                let confirmed = self.item_confirmed(id, &row.id, cx) || self.dock_of(id).is_some_and(|dock| dock.confirmed.contains(&row.id));
                Some(self.thumbs(&row.id, confirmed, self.focus.clone(), look, cx))
            }
            _ => None,
        };
        // The back key and the stepper, then the item's own head, stay at the top; its acts stay at the foot.
        let head = div()
            .flex()
            .flex_col()
            .items_start()
            .gap(look.length(token::SPACE_2))
            .child(div().w_full().flex().items_center().gap(look.length(token::SPACE_2)).child(back).children(head_thumbs).children(body.stepper))
            .children(body.head)
            .into_any_element();
        let inside = div().w_full().min_w_0().flex().flex_col().gap(look.length(token::SPACE_2)).child(body.body).children(said.map(|why| super::acts::refusal(look, "dock", why))).into_any_element();
        Pinned { stepper: None, head: Some(head), body: inside, foot: body.foot }
    }
}


/// What choosing a button means, as a card under it: left edge and width the buttons' own, so it wraps inside the panel.
fn answer_tip_card(said: String, group: gpui::Bounds<Pixels>, button: gpui::Bounds<Pixels>, look: &Look) -> AnyElement {
    let card = div()
        .id("answer-tip")
        .w(group.size.width)
        .px(look.length(token::SPACE_3))
        .py(look.length(token::SPACE_2))
        .rounded(look.length(token::RADIUS_MD))
        .border(look.length(token::BORDER_WIDTH))
        .border_color(look.color(token::BORDER_DEFAULT))
        .bg(look.color(token::BG_OVERLAY))
        .shadow(look.shadows(token::SHADOW_OVERLAY))
        .text_size(look.length(token::TEXT_SM))
        .line_height(look.length(token::LEADING_SM))
        .text_color(look.color(token::FG_DEFAULT))
        .child(SharedString::from(said.clone()));
    deferred(
        anchored()
            .position(point(group.left(), button.bottom() + look.length(token::SPACE_1)))
            .anchor(Anchor::TopLeft)
            .snap_to_window_with_margin(look.length(token::SPACE_2))
            .child(labelled(card, Role::Tooltip, said)),
    )
    .with_priority(1)
    .into_any_element()
}

/// The pieces of an open item's head, held until the band takes each into its place.
struct ItemKeys {
    back: Option<AnyElement>,
    stands: Option<AnyElement>,
    previous: Option<AnyElement>,
    next: Option<AnyElement>,
}
