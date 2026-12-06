//! A document a Job wrote as blocks (`ipc::blocks`), drawn here rather than in a web view: a page whose path ends in `.json`.
//!
//! | Part | Draws |
//! |---|---|
//! | Find | ⌘F's box in the reader's controls, each match marked and stepped through (`find.rs`) |
//! | Header | The title, one quiet line, and what changed as one line with Show (`header.rs`) |
//! | Blocks | Each block by its `type`, on its surface, in grids and stacks (`layout.rs` and a file a group) |
//! | Notes | His requests at the top, then each margin thread level with its words, a line joining them (`notes.rs`) |
//! | Quiz | On a quiz's page, More like this on a row is the open round's own toggle, or on an answered row a message to the Job (`quiz_rows.rs`) |
//!
//! The contents are a menu in the reader's controls (`sync.rs`). A narrow pane puts each note under its paragraph. The page is
//! read from Fleet by the Job view (`sync.rs`), which hands it what Fleet holds besides: the threads, the votes, and the
//! Jobs and pull requests its cards name.

mod buttons;
mod card;
mod cards;
mod chart;
mod controls;
mod draft;
mod draft_edit;
mod draft_notes;
mod find;
mod header;
mod layout;
mod live;
mod notes;
mod quiz_rows;
pub(crate) mod rank;
mod selectable;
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

pub(super) use draft::{as_written, sent_said, typed_of, BlockSlice};
pub(super) use notes::{Talk, TalkCard};
pub(super) use sync::Held;
use find::find_key;

use crate::graph::compile::Chart;
use crate::labels::labelled;
use crate::look::{token, ActiveLook, Look, Token};
use theme::Shape;

/// Where a block page is drawn: in its Job's tab, in the review sheet, or as the miniature on its card in the thread; or a
/// draft's blocks, whole on its card or a block at a time in the reader (`draft.rs`), denser on the Needs you card
/// (`Preview`), or whole in the review sheet with his notes beside them (`draft_notes.rs`). Each has a page of its own, so
/// no two share an element.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Place {
    Tab,
    Sheet,
    Card,
    Draft,
    Preview,
    Noted,
}

/// How large a card's miniature draws the page.
const MINIATURE: f32 = 0.72;
/// How large the Needs you card's draft draws its words: denser than the thread's card, still read at a glance.
const PREVIEW: f32 = 0.75;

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
    /// Run on a code block the Job offers to run: the command, run on his Mac as a thread's run is.
    Run(String),
    /// A note kept on a draft's words, to go with his Ask for changes. `on` is the key of the words he selected them in.
    Noted { block: String, quote: String, text: String, request: bool, on: Option<String> },
    /// His words changed in the draft he edits in place: its whole text now.
    Edited { text: String },
    /// Esc in the draft's words: they let go of the keys.
    EditLeft,
    /// More like this on a table's row: on or off for its question in the open round, or a message to the Job for an answered one.
    More { row: String },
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
    /// The key of the words he selected them in, where this page knows it: a markdown block's words may stand twice in it,
    /// in its code and in a cell of its table, and the note stands on those he selected.
    pub on: Option<String>,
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
    /// Each command run from the Job's view, by its words: its glyph and its words, as a thread's run reads.
    pub runs: HashMap<String, (&'static str, SharedString)>,
    pub jobs: HashMap<String, CardFacts>,
    pub pulls: HashMap<u64, CardFacts>,
    /// On a quiz's page, More like this on each row by its id: the open round's toggle, or an answered row's ask.
    pub more: HashMap<String, More>,
    /// The talk open over this page, where this page holds it: its card stands open in the gutter.
    pub open: Option<Open>,
}

/// What More like this is on one row of a quiz's page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum More {
    /// The question waits in the open round: on or off, and it goes with his round.
    Round { on: bool },
    /// The question is answered: it sends the Job a message, and reads sent once it has.
    Answered { sent: bool },
}

/// What stands open in the gutter: a thread, or the comment he is writing.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Open {
    Thread(String),
    New,
}

/// One block document, drawn natively. **Render only reads**: what it draws is worked out as the page arrives.
pub(super) struct BlockPage {
    pub place: Place,
    pub job: SharedString,
    pub page: String,
    /// The revision wanted, the newest the thread names.
    pub revision: u32,
    read: Read,
    /// The words of each prose, callout, quote and take, by block id (a take's as `block/take`), each a view of its own
    /// so a selection and the marks on it are kept.
    texts: HashMap<String, Entity<TextViewState>>,
    /// Each markdown block's Markdown read into the blocks it draws as, by its key, each read block keyed `<its key>/<n>`:
    /// a note on its words names the markdown block, as one on a table's cell names the table.
    marked: HashMap<String, Vec<ipc::blocks::Block>>,
    /// The words of each plain piece a note can be on, a table's cell or a code block's, by its key (`find::piece`), with
    /// its place in reading order.
    plain: HashMap<String, (u64, String)>,
    /// This page's first place in the window's reading order, which its plain words count on from.
    first_order: u64,
    /// The key of every piece of words, a view's or plain, in reading order.
    reading: Vec<String>,
    /// Where each note's words stand: the key of the words they are in, and where in them.
    placed: HashMap<String, (String, std::ops::Range<usize>)>,
    /// Each chart block's drawing, or why it has none.
    charts: HashMap<String, Result<Rc<Chart>, String>>,
    /// Where each block was laid out, in the window: a note stands level with its block, and a jump scrolls to it.
    bounds: HashMap<String, Rc<Cell<Bounds<Pixels>>>>,
    /// The page's own frame in the window, and the width it was laid out at.
    frame: Rc<Cell<Bounds<Pixels>>>,
    scroll: ScrollHandle,
    /// A note just kept, scrolled into the view whole once its card is laid out.
    reveal: Option<String>,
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
    /// The key of the words he last selected in, a cell's or a list item's, for the note he takes on them.
    selected_in: Option<String>,
    /// Where the pointer went down, while a drag may be selecting words.
    down: Option<gpui::Point<Pixels>>,
    search: Entity<InputState>,
    query: String,
    /// Whether the find box is open.
    pub finding: bool,
    /// Every place the find box's words were found, in the page's order: a text view's key and the words' range in it.
    matches: Vec<(String, std::ops::Range<usize>)>,
    /// The match the page went to.
    at_match: usize,
    shape: RefCell<Option<(Look, Rc<Shape>)>>,
    /// The note he is writing on a draft's words.
    writing: Option<draft_notes::Writing>,
    /// The review sheet's draft sent as text, its words edited where they are drawn.
    live: Option<draft_edit::Live>,
    /// The code block whose Copy reads Copied, for a moment.
    copied: Option<String>,
    _copied: Option<gpui::Task<()>>,
    /// Watches the Job's graphs while a chart names one of them.
    book: Option<Subscription>,
    /// What the page wrote when last drawn whole, and one more each time it is: the review sheet draws it from gpui's
    /// cache, so the caret's blink draws the caret alone (`labels::kept`).
    kept: Rc<RefCell<crate::labels::KeptView>>,
    drawn: Rc<Cell<u64>>,
    _watch: Vec<Subscription>,
}

impl EventEmitter<BlockEvent> for BlockPage {}

impl BlockPage {
    pub(super) fn new(place: Place, job: SharedString, page: String, revision: u32, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Find"));
        let typed = cx.subscribe_in(&search, window, |this: &mut BlockPage, search, event: &InputEvent, _, cx| match event {
            // The box says it changed when its words did not, too: only new words find again, so a step is not undone.
            InputEvent::Change => {
                let query = search.read(cx).value().trim().to_string();
                if query != this.query {
                    this.query = query;
                    crate::drafts::keep(&find_key(&this.job, &this.page), &this.query, cx);
                    this.find(cx);
                }
            }
            InputEvent::PressEnter { shift, .. } => this.find_step(if *shift { -1 } else { 1 }, cx),
            _ => {}
        });
        BlockPage {
            place,
            job,
            page,
            revision,
            read: Read::Waiting,
            texts: HashMap::new(),
            marked: HashMap::new(),
            plain: HashMap::new(),
            first_order: selectable::first_order(),
            reading: Vec::new(),
            placed: HashMap::new(),
            charts: HashMap::new(),
            bounds: HashMap::from([(layout::COLUMN.to_string(), Rc::new(Cell::new(Bounds::default())))]),
            frame: Rc::new(Cell::new(Bounds::default())),
            scroll: ScrollHandle::new(),
            reveal: None,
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
            selected_in: None,
            down: None,
            search,
            query: String::new(),
            finding: false,
            matches: Vec::new(),
            at_match: 0,
            shape: RefCell::new(None),
            writing: None,
            live: None,
            copied: None,
            _copied: None,
            book: None,
            kept: Rc::default(),
            drawn: Rc::default(),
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
        let marked = marked_of(&document);
        self.go_live(&document, cx);
        let under = self.live.as_ref().map(|live| format!("{}/", live.block));
        for block in with_marked(&document, &marked) {
            let id = key_of(block);
            self.bounds.entry(id.clone()).or_insert_with(|| Rc::new(Cell::new(Bounds::default())));
            // The words he edits in place are the editor's.
            if under.as_ref().is_some_and(|under| id.starts_with(under.as_str())) {
                continue;
            }
            let mut words = |key: String, source: &str| {
                let state = cx.new(|cx| TextViewState::markdown(source, cx));
                watch.push(cx.observe(&state, move |this: &mut BlockPage, state, cx| this.text_moved(&state, cx)));
                texts.insert(key, state);
            };
            match &block.body {
                BlockBody::Prose { text, .. } | BlockBody::Callout { text, .. } | BlockBody::Quote { text, .. } => words(id.clone(), text),
                BlockBody::List { items, .. } => {
                    for (at, item) in items.iter().enumerate() {
                        words(format!("{id}/{at}"), item);
                    }
                }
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
        self.gutter.cards.clear();
        self.texts = texts;
        self.marked = marked;
        self.painted.clear();
        self._watch.truncate(1);
        self._watch.extend(watch);
        self.read = Read::Ready(document);
        self.plain = self.notable().into_iter().collect();
        self.reading = self.pieces_order();
        let live: Vec<String> = self.reading.iter().filter(|key| self.live_key(key).is_some()).cloned().collect();
        // Where words were laid out is kept for those still here, so a note does not jump while he types.
        let mut was = std::mem::take(&mut self.gutter.words);
        self.gutter.words = self.texts.keys().chain(self.plain.keys()).chain(&live).map(|key| (key.clone(), was.remove(key).unwrap_or_default())).collect();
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
        // A note the page had none of before is one he just kept; the notes a page opens with are not.
        if let (Some(was), Some(now)) = (&self.world.notes, &world.notes) {
            if let Some(new) = now.iter().rev().find(|note| !was.iter().any(|one| one.thread == note.thread)) {
                self.reveal = Some(new.thread.clone());
            }
        }
        if self.world.open != world.open {
            self.turned(world.open.clone(), cx);
        }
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
        let mut shape = Shape::of(&theme, app);
        match self.place {
            Place::Card => shape.look = shape.look.scaled(MINIATURE),
            Place::Preview => shape.look = shape.look.scaled(PREVIEW),
            _ => {}
        }
        let shape = Rc::new(shape);
        *held = Some((app.clone(), shape.clone()));
        shape
    }

    /// A text view moved, by a selection or a layout: its marks are laid again once its words are.
    fn text_moved(&mut self, state: &Entity<TextViewState>, cx: &mut Context<Self>) {
        let Some(key) = self.texts.iter().find(|(_, one)| *one == state).map(|(key, _)| key.clone()) else { return };
        // Its words may have come only now, so the notes are placed again.
        self.place_notes(cx);
        self.paint_one(&key, state, cx);
    }

    /// Every view's marks laid again, once each note is placed in the words it is on.
    fn paint(&mut self, cx: &mut Context<Self>) {
        self.place_notes(cx);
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
        // A draft's notes in the reader are his, in his colour.
        let drafted = self.place == Place::Draft;
        for note in self.world.notes.iter().flatten() {
            let Some((_, range)) = self.placed.get(&note.thread).filter(|(on, _)| on == key).cloned() else { continue };
            let lit = self.lit.as_deref() == Some(note.thread.as_str());
            let ink = if drafted { look.color(token::YOU).opacity(0.28) } else { note_ink(&look, note.request).opacity(if lit { 0.4 } else { 0.2 }) };
            marks.push((range, ink));
        }
        for (at, (_, range)) in self.matches.iter().enumerate().filter(|(_, (on, _))| on == key) {
            let current = at == self.at_match;
            marks.push((range.clone(), look.color(token::STATUS_AWAITING_REVIEW).opacity(if current { 0.75 } else { 0.3 })));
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

    /// The words of the view or the plain piece kept under `key`.
    fn words_of(&self, key: &str, cx: &gpui::App) -> Option<String> {
        if let Some(words) = self.live_words(key, cx) {
            return Some(words);
        }
        match self.texts.get(key) {
            Some(state) => Some(state.read(cx).rendered_text().as_str().to_string()),
            None => self.plain.get(key).map(|(_, words)| words.clone()),
        }
    }

    /// Each note placed in the first words of its block, in reading order, that hold what it quotes: its prose, or a
    /// cell of its table, its code, a take.
    fn place_notes(&mut self, cx: &gpui::App) {
        let mut placed = HashMap::new();
        let drafted = self.place == Place::Draft;
        let order = &self.reading;
        for note in self.world.notes.iter().flatten() {
            // The reader's draft cuts each of its blocks into blocks of its own, `b3-1` and on, which the note on `b3` is on.
            let ours = |key: &&String| key.as_str() == note.block || key.strip_prefix(note.block.as_str()).is_some_and(|rest| rest.starts_with(['/', '#']) || drafted && rest.starts_with('-'));
            // The words he selected them in first, then the block's others in reading order.
            let first = note.on.iter().filter(|key| order.contains(key));
            for key in first.chain(order.iter().filter(ours)) {
                let Some(words) = self.words_of(key, cx) else { continue };
                if let Some(range) = super::reader::locate(&words, &note.quote) {
                    placed.insert(note.thread.clone(), (key.clone(), range));
                    break;
                }
            }
        }
        self.placed = placed;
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

    /// The note just kept, where its card runs past the view's foot: the page scrolled up so it is whole, its top kept in
    /// sight. Its card is measured a frame after it is drawn, so this waits for that.
    fn reveal_kept(&mut self, cx: &gpui::App) {
        let Some(thread) = self.reveal.clone() else { return };
        let Some(card) = self.gutter.cards.get(&thread).map(|cell| cell.get()) else { return };
        if card.size.height <= px(0.) {
            return;
        }
        self.reveal = None;
        let view = self.scroll.bounds();
        let room = cx.look().length(token::SPACE_4);
        let over = (card.bottom() + room - view.bottom()).min(card.top() - view.top() - room);
        if over > px(0.) && card.top() < view.bottom() {
            let offset = self.scroll.offset();
            self.scroll.set_offset(gpui::point(offset.x, offset.y - over));
        }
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

    /// Every block, a layout block before what it holds and a markdown block before the blocks its Markdown reads as.
    pub(super) fn every(&self) -> Vec<&ipc::blocks::Block> {
        self.document().map(|document| with_marked(document, &self.marked)).unwrap_or_default()
    }

    /// The level-2 headings, by id and words: the contents.
    fn heads(&self) -> Vec<(String, String)> {
        self.every()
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
    /// Where a piece of words was laid out, in the page's frame. None until it is.
    fn piece_spot(&self, key: &str) -> Option<Bounds<Pixels>> {
        let bounds = self.gutter.words.get(key)?.get().0;
        (bounds.size.width > px(0.)).then(|| Bounds { origin: bounds.origin - self.frame.get().origin, size: bounds.size })
    }

    fn spot(&self, block: &str) -> Option<Bounds<Pixels>> {
        let bounds = self.bounds.get(block)?.get();
        let frame = self.frame.get();
        Some(Bounds { origin: bounds.origin - frame.origin, size: bounds.size })
    }

    /// The section a block stands under, by its heading's words.
    fn section_of(&self, block: &str) -> String {
        let mut section = String::new();
        for one in self.every() {
            if let BlockBody::Heading { text, level: 2 } = &one.body {
                section = text.clone();
            }
            // A table's row stands where its table does.
            if key_of(one) == block || matches!(&one.body, BlockBody::Table { row_ids, .. } if row_ids.iter().any(|row| row == block)) {
                break;
            }
        }
        section
    }
}

/// A document drawn as the miniature on its card, from a document on hand rather than read from Fleet: the Design place's
/// cards draw each component this way, on fixture data. `page` names it, and no two drawn at once may share one.
pub(crate) fn miniature(page: &str, document: BlockDocument, window: &mut Window, cx: &mut gpui::App) -> gpui::AnyView {
    let page = page.to_string();
    cx.new(|cx| {
        let mut drawn = BlockPage::new(Place::Card, SharedString::from("design"), page, 1, window, cx);
        drawn.arrived(Ok(document), cx);
        drawn
    })
    .into()
}

/// A block's key: its id, or for one the Job left unnamed, where it lies in the page held, which does not move while the
/// page is held. Its words, bounds and marks are kept under it.
pub(super) fn key_of(block: &ipc::blocks::Block) -> String {
    block.id.clone().unwrap_or_else(|| format!("~b{:x}", block as *const ipc::blocks::Block as usize))
}

/// Each markdown block's Markdown read into blocks, by the block's key, each read block keyed `<its key>/<n>`.
fn marked_of(document: &BlockDocument) -> HashMap<String, Vec<ipc::blocks::Block>> {
    document
        .every_block()
        .into_iter()
        .filter_map(|block| match &block.body {
            BlockBody::Markdown { text } => {
                let key = key_of(block);
                let read = ipc::blocks::markdown::blocks_of(text).into_iter().enumerate().map(|(at, one)| ipc::blocks::Block { id: Some(format!("{key}/{}", at + 1)), ..one }).collect();
                Some((key, read))
            }
            _ => None,
        })
        .collect()
}

/// The document's every block with each markdown block's read blocks after it, in reading order.
fn with_marked<'a>(document: &'a BlockDocument, marked: &'a HashMap<String, Vec<ipc::blocks::Block>>) -> Vec<&'a ipc::blocks::Block> {
    let mut all = Vec::new();
    for block in document.every_block() {
        all.push(block);
        if let Some(read) = marked.get(&key_of(block)) {
            all.extend(read.iter());
        }
    }
    all
}

/// A note's hue: his requests in the review hue, comments in the accent.
fn note_ink(look: &Look, request: bool) -> gpui::Hsla {
    look.color(if request { token::STATUS_AWAITING_REVIEW } else { token::ACCENT })
}

/// How wide the pane is, as it decides what draws.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Room {
    /// The words with the notes beside them.
    Wide,
    /// Each note under its paragraph.
    Narrow,
}

impl Room {
    fn of(width: Pixels, look: &Look) -> Room {
        let column = look.length(token::SPACE_12) * 12.;
        let gutter = look.length(token::SPACE_12) * 5.;
        if width >= column + gutter + look.length(token::SPACE_8) * 3. {
            Room::Wide
        } else {
            Room::Narrow
        }
    }
}

impl Render for BlockPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.drawn.set(self.drawn.get() + 1);
        let app = cx.look().clone();
        let shape = self.shape(&app);
        // A draft has no notes, head or scroll of its own: its card or the reader holds it.
        if matches!(self.place, Place::Draft | Place::Preview) {
            return self.drafted_column(&shape, cx);
        }
        self.measure(&shape, window, cx);
        self.reveal_kept(cx);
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
        let root = div()
            .id(SharedString::from(format!("blocks:{}", self.page)))
            .relative()
            .size_full()
            .flex()
            .bg(look.color(token::BG_BASE))
            .text_color(look.color(token::FG_DEFAULT))
            .font_family(look.font_stack(token::FONT_SANS).into_iter().next().unwrap_or_default())
            // The window holds the selection: where the drag began and ended says which words, and where the bar stands.
            // A press starts a selection afresh. One whose release a button took never ended, and a drag after it
            // would select from where that press was.
            // A press in the draft's words he edits is theirs and never reaches the page, so it leaves no place down.
            .capture_any_mouse_down(cx.listener(|this, event: &gpui::MouseDownEvent, window, cx| {
                this.down = None;
                if event.button == gpui::MouseButton::Left && event.click_count == 1 && !event.modifiers.shift {
                    gpui_base::TextSelection::clear(window, cx);
                }
            }))
            .on_mouse_down(gpui::MouseButton::Left, cx.listener(|this, event: &gpui::MouseDownEvent, _, _| this.down = Some(event.position)))
            .on_mouse_up(gpui::MouseButton::Left, cx.listener(|this, event: &gpui::MouseUpEvent, window, cx| this.released(event.position, window, cx)))
            .child(probe);
        let document = match &self.read {
            Read::Ready(document) => document.clone(),
            Read::Waiting => return root.child(self.skeleton(look)).into_any_element(),
            Read::Refused(why) => {
                return root.child(div().p(look.length(token::SPACE_8)).child(super::acts::refusal(look, &format!("blocks:{}", self.page), why.clone()))).into_any_element();
            }
        };
        if self.place == Place::Card {
            return root.child(self.miniature(&document, &shape, cx)).into_any_element();
        }
        let column = self.column(&document, &shape, room, cx);
        let said = if self.place == Place::Noted { "Draft words" } else { "Document" };
        labelled(root.child(column), Role::Region, format!("{said}: {}", document.title)).into_any_element()
    }
}

impl BlockPage {
    /// A card's miniature: the lead, then the first block that shows what the page is, a chart, a table, cards or
    /// takes. The card clips it and takes its presses.
    fn miniature(&self, document: &Rc<BlockDocument>, shape: &Rc<Shape>, cx: &Context<Self>) -> AnyElement {
        let look = &shape.look;
        let pad = look.length(token::SPACE_6);
        let width = (self.frame.get().size.width - pad * 2.).max(px(0.));
        let lead = document.blocks.iter().find(|block| matches!(block.body, BlockBody::Prose { .. }));
        let rich = document.blocks.iter().find(|block| {
            matches!(block.body, BlockBody::Chart { .. } | BlockBody::Table { .. } | BlockBody::Takes { .. } | BlockBody::Grid { .. } | BlockBody::Stack { .. } | BlockBody::Job { .. } | BlockBody::Pr { .. })
        });
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(shape.gap() + look.length(token::SPACE_2))
            .px(pad)
            .pt(look.length(token::SPACE_4))
            .children(lead.into_iter().chain(rich).map(|block| self.block(block, shape, Room::Wide, width, cx)))
            .into_any_element()
    }

    /// The document's kind, as its card names it, once it has come.
    pub(super) fn kind(&self) -> Option<String> {
        let kind = self.document()?.kind.trim().to_string();
        let mut chars = kind.chars();
        chars.next().map(|first| first.to_uppercase().chain(chars).collect())
    }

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
