//! A document a Job wrote as blocks (`ipc::blocks`), drawn here rather than in a web view: a page whose path ends in `.json`.
//!
//! | Part | Draws |
//! |---|---|
//! | Contents | At the left: Search, then every level-2 heading, the section the words are at marked (`contents.rs`) |
//! | Header | The title, one quiet line, and what changed as one line with Show (`header.rs`) |
//! | Blocks | Each block by its `type`, on its surface, in grids and stacks (`layout.rs` and a file a group) |
//! | Notes | His requests at the top, then each margin thread level with its words, a line joining them (`notes.rs`) |
//!
//! A narrow pane folds the contents into a strip above the words and puts each note under its paragraph. The page is
//! read from Fleet by the Job view (`sync.rs`), which hands it what Fleet holds besides: the threads, the votes, and the
//! Jobs and pull requests its cards name.

mod buttons;
mod cards;
mod chart;
mod contents;
mod header;
mod layout;
mod notes;
mod sync;
mod table;
mod takes;
mod text;
mod theme;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use gpui::{div, prelude::*, px, AnyElement, Bounds, Context, Entity, EventEmitter, Pixels, Role, ScrollHandle, SharedString, Subscription, Window};
use gpui_component::input::{InputEvent, InputState};
use gpui_component::text::TextViewState;
use ipc::blocks::{BlockBody, BlockDocument};

pub(super) use sync::Held;

use crate::graph::compile::Chart;
use crate::labels::labelled;
use crate::look::{token, ActiveLook, Look, Token};
use theme::Shape;

/// Where a block page is drawn: in its Job's tab, or in the review sheet. Each has a page of its own, so the two never
/// share an element.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Place {
    Tab,
    Sheet,
}

/// The page as read from Fleet.
enum Read {
    Waiting,
    Ready(Rc<BlockDocument>),
    Refused(SharedString),
}

/// What a press in the page asks of the Job view, which holds the wire and the margin.
#[derive(Clone, Debug)]
pub(super) enum BlockEvent {
    /// Send pick on a takes block.
    Vote { block: String, take: String },
    /// Comment or Request change on words he selected, or Ask for changes on a takes block. `at` is where the words stand
    /// in the page, so the comment opens under them.
    Comment { quote: String, block: String, section: String, at: Option<Bounds<Pixels>> },
    /// A note pressed: its thread opens.
    Note { thread: String, at: Option<Bounds<Pixels>> },
    /// His requests' Send.
    SendHeld,
    OpenJob(String),
    OpenPull(u64),
    /// A link to a place outside the document.
    Link(String),
}

/// One margin thread as a note shows it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Note {
    pub thread: String,
    pub block: String,
    pub quote: String,
    /// Held to go with his other requests.
    pub request: bool,
    /// His first words on it.
    pub said: String,
    /// The agent's newest answer, where it has one.
    pub answer: Option<String>,
}

/// What a Job or pull request card draws, from Fleet where Fleet has it, else from the snapshot.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct CardFacts {
    pub title: String,
    pub glyph: &'static str,
    pub word: SharedString,
    pub hue: Token,
    /// How far along, 0 to 1, where Fleet says.
    pub progress: Option<f32>,
    pub line: Option<String>,
    /// Fleet has it, so a press opens it.
    pub live: bool,
}

/// What the Job view knows that the document does not: where it stands, its talk, its votes and what its cards name.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct World {
    pub project: Option<String>,
    /// The day the newest revision was written, as `3 Dec`.
    pub when: Option<String>,
    /// The Job that writes it is still at work.
    pub live: bool,
    /// The open margin threads, oldest first. None where this place has no margin.
    pub notes: Option<Vec<Note>>,
    /// The newest pick cast on each takes block, by its id.
    pub votes: HashMap<String, String>,
    pub jobs: HashMap<String, CardFacts>,
    pub pulls: HashMap<u64, CardFacts>,
}

/// One block document, drawn natively. **Render only reads**: what it draws is worked out as the page arrives.
pub(super) struct BlockPage {
    pub job: SharedString,
    pub page: String,
    /// The revision wanted, the newest the thread names.
    pub revision: u32,
    read: Read,
    /// The words of each prose, callout, quote and take, by block id (a take's as `block/take`), each a view of its own
    /// so a selection and the marks on it are kept.
    texts: HashMap<String, Entity<TextViewState>>,
    /// Each chart block's drawing, or why it has none.
    charts: HashMap<String, Result<Rc<Chart>, String>>,
    /// Where each block was laid out, in the window: a note stands level with its block, and a jump scrolls to it.
    bounds: HashMap<String, Rc<Cell<Bounds<Pixels>>>>,
    /// The page's own frame in the window, and the width it was laid out at.
    frame: Rc<Cell<Bounds<Pixels>>>,
    scroll: ScrollHandle,
    pub world: World,
    show_changes: bool,
    /// The thread whose note, line and words are lit.
    lit: Option<String>,
    /// Where the notes' words and cards were laid out.
    gutter: notes::Gutter,
    /// The marks each view was last given, so a view is told only when they move: its notify comes back here.
    painted: HashMap<String, Vec<(std::ops::Range<usize>, gpui::Hsla)>>,
    /// The take he chose on each takes block, before he sends it.
    picks: HashMap<String, String>,
    /// Picks sent from here that Fleet's list has not caught up with.
    sent: HashMap<String, String>,
    /// A takes block whose vote is on its way.
    sending: Option<String>,
    /// What Fleet said when it refused a vote.
    said: Option<SharedString>,
    /// Words he selected, and the block they are in.
    selected: Option<(String, String)>,
    search: Entity<InputState>,
    query: String,
    /// The block the search last went to.
    found: Option<String>,
    shape: RefCell<Option<(Look, Rc<Shape>)>>,
    /// Watches the Job's graphs while a chart names one of them.
    book: Option<Subscription>,
    _watch: Vec<Subscription>,
}

impl EventEmitter<BlockEvent> for BlockPage {}

impl BlockPage {
    pub(super) fn new(job: SharedString, page: String, revision: u32, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search"));
        let typed = cx.subscribe_in(&search, window, |this: &mut BlockPage, search, event: &InputEvent, _, cx| match event {
            InputEvent::Change => {
                this.query = search.read(cx).value().trim().to_string();
                this.found = None;
                this.search_next(cx);
            }
            InputEvent::PressEnter { .. } => this.search_next(cx),
            _ => {}
        });
        BlockPage {
            job,
            page,
            revision,
            read: Read::Waiting,
            texts: HashMap::new(),
            charts: HashMap::new(),
            bounds: HashMap::from([(layout::COLUMN.to_string(), Rc::new(Cell::new(Bounds::default())))]),
            frame: Rc::new(Cell::new(Bounds::default())),
            scroll: ScrollHandle::new(),
            world: World::default(),
            show_changes: false,
            lit: None,
            painted: HashMap::new(),
            gutter: notes::Gutter::default(),
            picks: HashMap::new(),
            sent: HashMap::new(),
            sending: None,
            said: None,
            selected: None,
            search,
            query: String::new(),
            found: None,
            shape: RefCell::new(None),
            book: None,
            _watch: vec![typed],
        }
    }

    /// The document, once it has come.
    pub(super) fn document(&self) -> Option<&Rc<BlockDocument>> {
        match &self.read {
            Read::Ready(document) => Some(document),
            _ => None,
        }
    }

    /// Fleet's answer: the document, its words made into views and its charts drawn, or why it did not read.
    pub(super) fn arrived(&mut self, read: Result<BlockDocument, String>, cx: &mut Context<Self>) {
        let document = match read {
            Ok(document) => Rc::new(document),
            Err(why) => {
                self.read = Read::Refused(why.into());
                cx.notify();
                return;
            }
        };
        let mut texts = HashMap::new();
        let mut watch = Vec::new();
        for block in document.every_block() {
            let id = key_of(block);
            self.bounds.entry(id.clone()).or_insert_with(|| Rc::new(Cell::new(Bounds::default())));
            let mut words = |key: String, source: &str| {
                let state = cx.new(|cx| TextViewState::markdown(source, cx));
                watch.push(cx.observe(&state, move |this: &mut BlockPage, state, cx| this.text_moved(&state, cx)));
                texts.insert(key, state);
            };
            match &block.body {
                BlockBody::Prose { text, .. } | BlockBody::Callout { text, .. } | BlockBody::Quote { text, .. } => words(id.clone(), text),
                BlockBody::Takes { takes, .. } => {
                    for take in takes {
                        if let Some(text) = &take.text {
                            words(format!("{id}/{}", take.id), text);
                        }
                    }
                }
                _ => {}
            }
        }
        self.gutter.words = texts.keys().map(|key| (key.clone(), Rc::default())).collect();
        self.gutter.cards.clear();
        self.texts = texts;
        self.painted.clear();
        self._watch.truncate(1);
        self._watch.extend(watch);
        self.read = Read::Ready(document);
        self.draw_charts(cx);
        self.paint(cx);
        cx.notify();
    }

    /// A new revision is wanted: the words stand until it comes.
    pub(super) fn newer(&mut self, revision: u32) -> bool {
        if self.revision == revision {
            return false;
        }
        self.revision = revision;
        true
    }

    /// What Fleet holds besides the document moved: drawn again, the marks too.
    pub(super) fn set_world(&mut self, world: World, cx: &mut Context<Self>) {
        if self.world == world {
            return;
        }
        // A pick Fleet now lists is Fleet's to say.
        self.sent.retain(|block, take| world.votes.get(block) != Some(take));
        self.world = world;
        self.paint(cx);
        cx.notify();
    }

    /// A vote went: the takes show it. A refusal keeps his pick and says why.
    pub(super) fn voted(&mut self, block: &str, take: Result<String, String>, cx: &mut Context<Self>) {
        self.sending = None;
        match take {
            Ok(take) => {
                self.sent.insert(block.to_string(), take);
                self.said = None;
            }
            Err(why) => self.said = Some(why.into()),
        }
        cx.notify();
    }

    /// The look the document is drawn in, worked out again only when the app's theme moves.
    fn shape(&self, app: &Look) -> Rc<Shape> {
        let mut held = self.shape.borrow_mut();
        if let Some((seen, shape)) = held.as_ref().filter(|(seen, _)| seen == app) {
            let _ = seen;
            return shape.clone();
        }
        let theme = self.document().map(|document| document.theme.clone()).unwrap_or_default();
        let shape = Rc::new(Shape::of(&theme, app));
        *held = Some((app.clone(), shape.clone()));
        shape
    }

    /// A text view moved, by a selection or a layout: the selection is read, and the marks laid again once its words are.
    fn text_moved(&mut self, state: &Entity<TextViewState>, cx: &mut Context<Self>) {
        let Some(key) = self.texts.iter().find(|(_, one)| *one == state).map(|(key, _)| key.clone()) else { return };
        let words = state.read(cx).selected_text();
        let block = key.split('/').next().unwrap_or_default().to_string();
        if !words.trim().is_empty() {
            if self.selected.as_ref().is_none_or(|(on, said)| *on != block || *said != words) {
                self.selected = Some((block, words));
                cx.notify();
            }
        } else if self.selected.as_ref().is_some_and(|(on, _)| *on == block) && !state.read(cx).is_selecting() {
            self.selected = None;
            cx.notify();
        }
        self.paint_one(&key, state, cx);
    }

    /// Every view's marks laid again.
    fn paint(&mut self, cx: &mut Context<Self>) {
        let all: Vec<(String, Entity<TextViewState>)> = self.texts.iter().map(|(key, state)| (key.clone(), state.clone())).collect();
        for (key, state) in all {
            self.paint_one(&key, &state, cx);
        }
    }

    /// One view's marks: each note's words in its hue, lit while its note is, and what the search found.
    fn paint_one(&mut self, key: &str, state: &Entity<TextViewState>, cx: &mut Context<Self>) {
        use gpui_component::text::RangeHighlight;
        let look = cx.look().clone();
        let text = state.read(cx).rendered_text().as_str().to_string();
        if text.is_empty() {
            return;
        }
        let mut marks: Vec<(std::ops::Range<usize>, gpui::Hsla)> = Vec::new();
        for note in self.world.notes.iter().flatten().filter(|note| note.block == key) {
            let Some(range) = super::reader::locate(&text, &note.quote) else { continue };
            let lit = self.lit.as_deref() == Some(note.thread.as_str());
            marks.push((range, note_ink(&look, note.request).opacity(if lit { 0.4 } else { 0.2 })));
        }
        if self.query.chars().count() > 1 {
            let lower = text.to_lowercase();
            let wanted = self.query.to_lowercase();
            // Lower casing can move a byte offset; a hit is kept only where the words are the same length both ways.
            if lower.len() == text.len() {
                for (at, _) in lower.match_indices(&wanted) {
                    marks.push((at..at + wanted.len(), look.color(token::STATUS_AWAITING_REVIEW).opacity(0.35)));
                }
            }
        }
        if self.painted.get(key).map_or(marks.is_empty(), |was| *was == marks) {
            return;
        }
        self.painted.insert(key.to_string(), marks.clone());
        state.update(cx, |state, cx| {
            if marks.is_empty() {
                state.clear_range_highlights(cx);
            } else {
                state.set_range_highlights(marks.into_iter().map(|(range, ink)| RangeHighlight::new(range, ink)).collect::<Vec<_>>(), cx).ok();
            }
        });
    }

    /// The note of thread `thread` lit, or none.
    fn light(&mut self, thread: Option<String>, cx: &mut Context<Self>) {
        if self.lit == thread {
            return;
        }
        self.lit = thread;
        self.paint(cx);
        cx.notify();
    }

    /// The next block that holds what he searched for, scrolled to.
    fn search_next(&mut self, cx: &mut Context<Self>) {
        self.paint(cx);
        let Some(document) = self.document().cloned() else { return };
        if self.query.chars().count() < 2 {
            cx.notify();
            return;
        }
        let wanted = self.query.to_lowercase();
        let holding: Vec<String> = document.every_block().into_iter().filter(|block| words_of(block).to_lowercase().contains(&wanted)).map(key_of).collect();
        let next = match self.found.as_ref().and_then(|found| holding.iter().position(|one| one == found)) {
            Some(at) => holding.get(at + 1).or(holding.first()).cloned(),
            None => holding.first().cloned(),
        };
        if let Some(next) = next {
            self.go_to(&next, cx);
            self.found = Some(next);
        }
        cx.notify();
    }

    /// The page scrolled so block `block` stands at the top of the view.
    pub(super) fn go_to(&mut self, block: &str, cx: &mut Context<Self>) {
        let Some(bounds) = self.bounds.get(block).map(|cell| cell.get()) else { return };
        let view = self.scroll.bounds();
        let offset = self.scroll.offset();
        let into = bounds.top() - view.top() - offset.y;
        let room = cx.look().length(token::SPACE_4);
        self.scroll.set_offset(gpui::point(offset.x, -(into - room).max(px(0.))));
        cx.notify();
    }

    /// The level-2 headings, by id and words: the contents.
    fn heads(&self) -> Vec<(String, String)> {
        let Some(document) = self.document() else { return Vec::new() };
        document
            .every_block()
            .into_iter()
            .filter_map(|block| match &block.body {
                BlockBody::Heading { text, level: 2 } => Some((key_of(block), text.clone())),
                _ => None,
            })
            .collect()
    }

    /// The heading the words are at: the last whose top has reached the top of the view.
    fn on_head(&self, heads: &[(String, String)], look: &Look) -> Option<String> {
        let top = self.scroll.bounds().top() + look.length(token::SPACE_6);
        let mut on = heads.first().map(|(id, _)| id.clone());
        for (id, _) in heads {
            if self.bounds.get(id).is_some_and(|bounds| bounds.get().top() <= top && bounds.get().size.height > px(0.)) {
                on = Some(id.clone());
            }
        }
        // At the foot of the page the last sections cannot reach the top: the last is marked there.
        let (at, most) = (self.scroll.offset().y, self.scroll.max_offset().y);
        if most > px(0.) && -at >= most - px(1.) {
            on = heads.last().map(|(id, _)| id.clone()).or(on);
        }
        on
    }

    /// Where the words of block `block` stand, in the page's own frame.
    fn spot(&self, block: &str) -> Option<Bounds<Pixels>> {
        let bounds = self.bounds.get(block)?.get();
        let frame = self.frame.get();
        Some(Bounds { origin: bounds.origin - frame.origin, size: bounds.size })
    }

    /// The section a block stands under, by its heading's words.
    fn section_of(&self, block: &str) -> String {
        let Some(document) = self.document() else { return String::new() };
        let mut section = String::new();
        for one in document.every_block() {
            if let BlockBody::Heading { text, level: 2 } = &one.body {
                section = text.clone();
            }
            if key_of(one) == block {
                break;
            }
        }
        section
    }
}

/// A block's key: its id, or for one the Job left unnamed, where it lies in the page held, which does not move while the
/// page is held. Its words, bounds and marks are kept under it.
pub(super) fn key_of(block: &ipc::blocks::Block) -> String {
    block.id.clone().unwrap_or_else(|| format!("~b{:x}", block as *const ipc::blocks::Block as usize))
}

/// The words a block holds, as a search reads them.
fn words_of(block: &ipc::blocks::Block) -> String {
    match &block.body {
        BlockBody::Prose { text, .. } | BlockBody::Heading { text, .. } | BlockBody::Callout { text, .. } | BlockBody::Quote { text, .. } | BlockBody::Code { text, .. } => text.clone(),
        BlockBody::Table { columns, rows } => columns.iter().map(|one| one.label().to_string()).chain(rows.iter().flatten().map(|cell| cell.text().to_string())).collect::<Vec<_>>().join(" "),
        BlockBody::Takes { question, takes } => std::iter::once(question.clone()).chain(takes.iter().flat_map(|take| [take.title.clone(), take.text.clone().unwrap_or_default()])).collect::<Vec<_>>().join(" "),
        BlockBody::Pr { snapshot, .. } | BlockBody::Job { snapshot, .. } => snapshot.as_ref().map(|one| one.title.clone()).unwrap_or_default(),
        _ => String::new(),
    }
}

/// A note's hue: his requests in the review hue, comments in the accent.
fn note_ink(look: &Look, request: bool) -> gpui::Hsla {
    look.color(if request { token::STATUS_AWAITING_REVIEW } else { token::ACCENT })
}

/// How wide the pane is, as it decides what draws.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Room {
    /// Contents, words and notes.
    Wide,
    /// A strip of contents above the words, and the notes beside them.
    Medium,
    /// The strip, and each note under its paragraph.
    Narrow,
}

impl Room {
    fn of(width: Pixels, look: &Look) -> Room {
        let column = look.length(token::SPACE_12) * 12.;
        let rail = look.length(token::SPACE_12) * 4.;
        let gutter = look.length(token::SPACE_12) * 5.;
        if width >= column + rail + gutter + look.length(token::SPACE_8) * 4. {
            Room::Wide
        } else if width >= column + gutter {
            Room::Medium
        } else {
            Room::Narrow
        }
    }
}

impl Render for BlockPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let app = cx.look().clone();
        let shape = self.shape(&app);
        self.measure(&shape, window, cx);
        let look = &shape.look;
        let frame = self.frame.clone();
        let me = cx.weak_entity();
        let probe = gpui::canvas(
            move |bounds, _, cx| {
                if (f32::from(frame.get().size.width) - f32::from(bounds.size.width)).abs() > 1. {
                    let me = me.clone();
                    cx.defer(move |cx| {
                        me.update(cx, |_, cx| cx.notify()).ok();
                    });
                }
                frame.set(bounds);
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        let width = self.frame.get().size.width;
        let room = if width > px(0.) { Room::of(width, look) } else { Room::Wide };
        let root = div().id(SharedString::from(format!("blocks:{}", self.page))).relative().size_full().flex().bg(look.color(token::BG_BASE)).text_color(look.color(token::FG_DEFAULT)).font_family(look.font_stack(token::FONT_SANS).into_iter().next().unwrap_or_default()).child(probe);
        let document = match &self.read {
            Read::Ready(document) => document.clone(),
            Read::Waiting => return root.child(self.skeleton(look)).into_any_element(),
            Read::Refused(why) => {
                return root.child(div().p(look.length(token::SPACE_8)).child(super::acts::refusal(look, &format!("blocks:{}", self.page), why.clone()))).into_any_element();
            }
        };
        let column = self.column(&document, &shape, room, cx);
        let rail = (room == Room::Wide).then(|| self.rail(look, cx));
        labelled(root.children(rail).child(column), Role::Region, format!("Document: {}", document.title)).into_any_element()
    }
}

impl BlockPage {
    /// The shapes drawn while the page comes: a title, a line and three paragraphs.
    fn skeleton(&self, look: &Look) -> AnyElement {
        let bar = |wide: f32, tall: Pixels| div().h(tall).w(gpui::relative(wide)).rounded(look.length(token::RADIUS_SM)).bg(look.color(token::FG_DEFAULT).opacity(0.07));
        labelled(
            div()
                .id(SharedString::from(format!("blocks-waiting:{}", self.page)))
                .flex_1()
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_4))
                .max_w(look.length(token::SPACE_12) * 15.)
                .mx_auto()
                .px(look.length(token::SPACE_8))
                .py(look.length(token::SPACE_12))
                .child(bar(0.6, look.length(token::SPACE_8)))
                .child(bar(0.3, look.length(token::SPACE_3)))
                .child(bar(1., look.length(token::SPACE_3)))
                .child(bar(0.9, look.length(token::SPACE_3)))
                .child(bar(0.7, look.length(token::SPACE_3))),
            Role::Status,
            "Loading the document",
        )
        .into_any_element()
    }
}
