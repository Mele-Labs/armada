//! The open Job, in the middle of the Jobs screen: its head, its thread and its message box
//! (`docs/spikes/native-jobs-inventory/job-view.md`, sections 0 to 4).
//!
//! **A screen draws a Fleet view.** The thread is `get_job_thread` folded by Fleet and kept
//! current by `job_thread.tail` (`crate::fleet::HeldThread`); this file draws it and works nothing
//! out. What Fleet does not carry yet, the words of a run of calls, is `calls.rs`, ported from
//! Electron's `calls-line.ts`.
//!
//! Every Job keeps its place: its list, its open folds and its draft stay in a [`Page`] while the
//! person is in another Job, so a switch is a swap of what is drawn and nothing is read or measured
//! again. A page is made on the first visit.

mod aa;
mod acts;
mod artifacts_tab;
mod ask_card;
mod ask_line;
mod first_card;
mod for_you_tab;
mod questions;
mod reader_sheet;
mod band_card;
mod bands;
mod bar;
mod calls;
mod call_tabs;
mod callchip;
mod choose;
mod claim_waits;
mod moving;
mod slot_wait;
pub(crate) use moving::{moving_said, name_of};
mod cards;
pub(crate) mod composer;
mod deck;
mod delivery_line;
mod draft_doc;
mod dock;
mod stuck_row;
mod needs_card;
mod done;
mod now;
mod open;
mod deferred;
mod watching;
mod edit;
mod find;
mod fork;
mod handoff;
pub(crate) mod format;
pub(crate) mod head;
mod judge;
mod judge_cards;
mod look_dock;
mod run_mac;
mod look_done;
mod look_mix;
mod look_question;
mod listening;
mod keys;
mod lines;
mod menus;
pub(crate) mod offer;
pub(crate) mod rich_note;
pub(crate) mod ask_tools;
mod perm;
mod picture_view;
pub(crate) mod pictures;
mod pinned;
mod thread_rail;
mod place;
mod plan;
mod plan_brief;
mod plan_edit;
mod plan_marks;
mod plan_sketches;
pub(crate) mod plan_small;
mod plan_track;
mod pop;
mod quick;
mod ready_card;
mod on_page;
mod todo_strip;
mod ready_compact;
mod teach;
mod pr_checks;
mod records;
mod refs;
mod review;
mod prototype_tab;
mod row_tabs;
mod web_pages;
mod page_tab;
mod parts_card;
mod parts_fold;
mod parts_reader;
mod live_pill;
mod page_graphs;
mod page_sketches;
mod reader;
mod reader_draw;
mod reader_edit;
mod reader_page;
mod reader_page_edit;
mod reader_share;
mod web_walk;
pub(crate) mod rows;
mod row_views;
mod judge_tab;
mod lanes;
mod lanes_copy;
mod ledger;
mod mods_made;
mod mod_panel;
#[cfg(test)]
mod operator_harness;
mod report;
pub(crate) mod sketch_pad;
mod sketch_card;
mod sketch_notes;
mod sketch_read;
mod subagent_read;
mod zoom;
mod zoomer;
mod panes;
mod panel_tab;
mod pane_store;
pub(crate) mod pane_tree;
mod panes_place;
mod place_drag;
mod place_draw;
mod place_menu;
pub(crate) mod pulls;
mod issues;
mod system;
mod bays;
mod beside;
mod column_bands;
pub(crate) mod column_strip;
mod children_tab;
mod job_map;
mod job_map_draw;
mod now_acts;
mod pr_files;
mod pr_notes;
mod pr_panel;
mod pr_review;
mod pr_tools;
mod report_brief;
mod side;
mod step_tabs;
mod side_chat;
mod spine;
pub(crate) mod story;
pub(crate) mod kind_chip;
mod spoken;
mod start_card;
mod workflow;
mod tabs;
mod view_tabs;
// The Job browser's files sit beside the Job view's, as a child of it, so they read its panes and send its messages.
#[path = "../job_browser/mod.rs"]
mod job_browser;
mod loadout_tab;
mod feature_tab;
mod tokens_tab;
mod graph_card;
mod api_client_tab;
pub use listening::scene as listen_scene;
pub use view_tabs::{offer_tab, on_job_shown, JobShown, TabAct, TabOffer, TabOffers, ViewPane, ViewTab};
pub use judge_cards::{ask_judge_choice, ask_judge_tab, choose_to_judge};
pub use mods_made::OpenMod;
pub use review::{open_over, walk_scene, OperatorRead};
pub use on_page::{ready_key_on_page, ready_on_page};
pub use beside::{DrawRaised, Leave, OperatorPane, Say, UNSTARTED};
pub use on_page::{operator_answered, operator_focus, operator_has_keys, operator_list, operator_tag, operator_thread_on_page, operator_to_last_reply, operator_untag, operator_words};
#[cfg(test)]
pub use on_page::{operator_drawn_for, operator_who, operator_tagged, operator_unechoed, posted_to_mock, sent_to_job};
#[cfg(test)]
pub use on_page::ready_sent_on_page;
pub use mod_panel::{ModPanel, ModPanelAsked, OpenJobFrom};
pub use teach::notice_name;
mod runs;
pub(crate) mod talk;
mod tool_icons;
mod tune;
pub(crate) mod wire;
mod waits_for;
mod walks_tab;
mod workflow_card;

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use gpui::{
    actions, canvas, div, list, prelude::*, Animation, AnimationExt, AnyElement, App, Context, Entity, FocusHandle, FollowMode,
    KeyBinding, ListAlignment, ListOffset, ListState, Role, SharedString, Subscription, Window,
};
use ipc::{JobState, PlanCardState, SessionId, SessionRecord, SessionRow, SessionState, SessionVoice, ThreadHead, ThreadItem, ViewSession};

use crate::fleet::{FleetConnection, HeldThread};
use crate::jobs::JobsList;
use crate::labels::labelled;
use crate::log::Note;
use crate::look::{token, ActiveLook, Look};

actions!(job_view, [PageUp, PageDown, ToStart, ToEnd]);

/// Each Job's panes kept in a file on this Mac from now on, so a restart brings them back. The live app's alone.
pub fn keep_arrangements(cx: &mut App) {
    if let Some(store) = pane_store::FileStore::live() {
        pane_store::install(store, cx);
    }
}

/// A walk's Jobs kept with layouts of their own, as an earlier run left them: in the `plan-tab` walk two Jobs on their Plan
/// tab, and one kept with Spine, Done and Open, which the Plan tab took in, beside Workflow and Deferred. Held in memory.
pub fn keep_walk_arrangements(scenario: &str, cx: &mut App) {
    if scenario != "plan-tab" {
        return;
    }
    let kept = |column: &[&str]| {
        let mut arrangement = pane_tree::build(&pane_tree::Shape::split(pane_tree::Dir::Row, 0.62, pane_tree::Shape::pane(&["thread"]), pane_tree::Shape::pane(column)), Some(column[0]), &[]);
        // Placed already, so Story, Artifacts and the bands' moves leave it as kept.
        arrangement.offered.extend(["story", "story_column", "artifacts", "made", "bands", "children"].map(String::from));
        arrangement
    };
    pane_store::write(&pane_store::job_key("plan-tab-1"), &kept(&["plan", "artifacts", "pulls"]), cx);
    pane_store::write(&pane_store::job_key("plan-tab-2"), &kept(&["plan", "artifacts", "pulls"]), cx);
    pane_store::write(&pane_store::job_key("plan-tab-3"), &kept(&["spine", "done", "open", "workflow", "deferred"]), cx);
}

/// The thread's own keys, which the registry does not carry: Electron lets the browser scroll a
/// focused scroller on these (`SessionThread.tsx`, A1.5).
pub fn bind(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("pageup", PageUp, Some("thread_scroll")),
        KeyBinding::new("pagedown", PageDown, Some("thread_scroll")),
        KeyBinding::new("home", ToStart, Some("thread_scroll")),
        KeyBinding::new("end", ToEnd, Some("thread_scroll")),
    ]);
    review::bind(cx);
    head::bind(cx);
    lanes_copy::bind(cx);
    web_walk::bind(cx);
    story::init(cx);
    job_browser::bind(cx);
}

/// What a page draws after the thread's items: what stands over the whole thread, the person's
/// words not yet taken by Fleet, and the working line (A1.4).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Extra {
    /// The Judged card of selected words while the Judge reads them: the reading's id (`judge_cards`).
    Judging(String),
    Plan(PlanCardState),
    Sketch(String),
    /// The run being done now, when a card that waits on him stands over the thread: it is drawn here, under that card,
    /// where its item draws nothing (`extras_of`).
    Live,
    Pending(usize),
    Working,
    /// What runs past a turn that has ended: a card holding the "In the background" section alone.
    Background,
    /// The agent's last word: what it made and the two ways on (`DoneBody`).
    End,
    /// Where a moved Job went, at the foot of its thread (`movedRowsOf`'s tail).
    MovedTo,
    /// The thread held is being read again (`transcript: "refreshing"`).
    Refreshing,
    /// What the Job waits on that is not the person, last of all.
    Waiting,
    /// The sends that wait for the Mac the Job runs on (`crate::waiting_sends`).
    WaitsFor,
    /// The tracker items the Job waits on because another holds them (`claim_waits`).
    ClaimWaits,
    /// The Job is moving to his other Mac: its steps, the one it is at filled in (`moving`).
    Moving,
    /// The Job waits for a worktree slot: its place, and Add and Free (`slot_wait`).
    SlotWait,
    /// A card of what Listen said, by its id, and whether it could not be spoken: the card is taller then.
    Spoken(u64, bool),
    /// The Job's one compact card of builds to try, pinned at the thread's end while any build is open or put off (`ready_compact`).
    Ready,
    /// The card of one revision of an artifact that holds parts, at the foot of the thread: the artifact's id and the revision (`parts_card`).
    Parts(String, u32),
    /// What he sent from the sheet on an ask no card of the thread stands for, by its key (`ask_line::answer_key`).
    Answer(String),
    /// The Job's first open ask in Fleet's order, by its card's key (`first_key`): the one ask that stands as a card, under a bar of the steps
    /// it leads (`first_card`).
    First(String),
    /// A card the Operator raised in the talk, by id, drawn whole by its page (`beside`).
    Raised(String),
}

/// The person's words, drawn in the thread the moment they are sent and until Fleet's own row for
/// them arrives (`outgoing.ts`).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Pending {
    key: u64,
    text: String,
    /// How many of the person's messages in the thread already read this, so Fleet's row for
    /// these words is the one that makes it more.
    seen: usize,
    /// What it tags, drawn in its words as Fleet's row will draw them.
    tags: Vec<ipc::SessionTag>,
    /// The body posted, so Retry sends it again as it first went. `None` until its files are read.
    body: Option<String>,
    /// Fleet did not take it: it stays in the thread marked Not sent, with a Retry.
    failed: bool,
    /// The card his words to the Operator are about, by id and title, for the About row over them.
    about: Option<(String, SharedString)>,
}

/// Whether Fleet's row `row` reads `words` now, so the edit drawn over it can go.
fn edit_read(items: &[ThreadItem], row: &str, words: &str) -> bool {
    items.iter().any(|item| matches!(item, ThreadItem::Row { row: SessionRow::Message { id, text, .. } } if id == row && text == words))
}

/// One Job's place: kept while it is not on screen.
struct Page {
    list: ListState,
    /// How many of the list's elements are the thread's items; the rest are [`Extra`]s.
    items: usize,
    /// Whether the list opens with the Show earlier row (1) or not (0): older items are served.
    lead: usize,
    /// The elements the Job this one took the place of stands for above this Job's own items: its
    /// items and the plain rule under them. Drawn once this Job's own older items are all read.
    before: usize,
    /// That earlier Job's thread version the list was last measured for.
    earlier_version: Option<u64>,
    count: usize,
    extras: Vec<Extra>,
    /// The cards of artifacts of parts kept before later items of the thread, each drawn under the item it follows.
    anchors: Vec<parts_fold::Anchor>,
    /// His answers from the sheet that no card of the thread stands for, each under the item before later ones (`ask_line`).
    answered: Vec<parts_fold::Anchor>,
    /// What the sheet holds of this Job and what he answered, as last measured: a question draws as a line while the
    /// sheet holds it, so a change measures the thread's end again.
    asks: Vec<String>,
    /// The thread version the list was last measured for.
    version: Option<u64>,
    /// The folds the person opened, by item id.
    opened: HashSet<String>,
    pending: Vec<Pending>,
    /// Fleet's reason for the last send it refused.
    refused: Option<SharedString>,
    /// What the cards in this Job's thread remember.
    cards: acts::CardState,
    /// What the Needs you panel remembers of this Job.
    dock: dock::DockState,
    /// What the tools, ending and waiting bands remember of this Job.
    bands: bands::BandState,
    /// The cards here that wait, and what the four thread keys do to each.
    keys: Rc<keys::Cards>,
    /// Items that came in after the first draw, at most four at once: they fade and slide in (A1.8).
    arrived: std::ops::Range<usize>,
    /// The review sheet, while it is open on this Job.
    review: review::ReviewState,
    /// His marks on the plan, not sent yet, and the field open on it.
    plan_edit: plan_edit::EditState,
    side: side::SideState,
    /// The whole Job's Judge pane, while it is open.
    judge: Option<judge_tab::JudgePane>,
    /// What Fleet last said of each build to try, and where its item stands, so the thread measures again where one changed.
    ready: Vec<(usize, String, ipc::ReadyState)>,
    /// His bubble open for new words.
    editing: Option<edit::Editing>,
    /// New words saved on his messages, by row id, drawn until Fleet's row reads them.
    edits: HashMap<String, String>,
    /// The path of the page a draft became, gone to once its card is in the thread.
    made: Option<String>,
    /// The pages his own press made, drawn whole when their card comes in, as his own words are.
    made_pages: HashSet<String>,
}

impl Page {
    fn new() -> Self {
        let list = ListState::new(0, ListAlignment::Top, gpui::px(600.));
        // The thread opens at its newest row and stays there until the person scrolls up.
        list.set_follow_mode(FollowMode::Tail);
        Page { list, items: 0, lead: 0, before: 0, earlier_version: None, count: 0, extras: Vec::new(), anchors: Vec::new(), answered: Vec::new(), asks: Vec::new(), version: None, opened: HashSet::new(), pending: Vec::new(), refused: None, cards: acts::CardState::default(), dock: dock::DockState::default(), bands: bands::BandState::default(), keys: Rc::default(), arrived: 0..0, review: review::ReviewState::default(), plan_edit: plan_edit::EditState::default(), side: side::SideState::default(), judge: None, ready: Vec::new(), editing: None, edits: HashMap::new(), made: None, made_pages: HashSet::new() }
    }

    /// The list element of this Job's item `at`. An item of the earlier Job above is drawn with an
    /// `at` that wraps below zero, so it comes back to its own element here.
    fn entry(&self, at: usize) -> usize {
        at.wrapping_add(self.lead + self.before)
    }

    /// Measure item `at`'s element again. An item drawn outside the list, as the fork's fold
    /// draws its origin's, has no element, and nothing is measured.
    fn remeasure(&self, at: usize) {
        let at = self.entry(at);
        if at < self.count {
            self.list.remeasure_items(at..at + 1);
        }
    }
}

/// The thread's head and foot fade into the panel: 32px at the top, 16px at the bottom (A1.3). The words
/// are not masked as Electron does; a gradient of the panel's own colour is laid over them, which reads
/// the same on a flat panel.
fn fade(look: &Look, top: bool) -> gpui::Div {
    let panel = look.color(token::BG_RAISED);
    let clear = panel.opacity(0.);
    let edge = if top { gpui::linear_color_stop(panel, 0.) } else { gpui::linear_color_stop(clear, 0.) };
    let far = if top { gpui::linear_color_stop(clear, 1.) } else { gpui::linear_color_stop(panel, 1.) };
    let band = div().absolute().left_0().right_0().bg(gpui::linear_gradient(180., edge, far));
    if top {
        band.top_0().h(look.length(token::SPACE_8))
    } else {
        band.bottom_0().h(look.length(token::SPACE_4))
    }
}

/// What the thread draws after its items, from what Fleet says stands over it (A1.4 steps 7 and 8).
fn extras_of(head: &ThreadHead, items: &[ThreadItem], pending: &[Pending], working: bool, moved_to: bool, refreshing: bool) -> Vec<Extra> {
    let mut extras = Vec::new();
    if moved_to {
        extras.push(Extra::MovedTo);
    }
    if let Some(plan) = &head.plan {
        if plan.state != PlanCardState::Approved {
            extras.push(Extra::Plan(plan.state));
        }
    }
    if let Some(sketch) = &head.sketch {
        extras.push(Extra::Sketch(sketch.title.clone()));
    }
    // Work being done stands under what waits on him, so a card that asks him is not pushed up by it.
    let waits_on_him = extras.iter().any(|extra| matches!(extra, Extra::Plan(PlanCardState::Waiting) | Extra::Sketch(_)));
    if waits_on_him && working && head.asked.is_none() && matches!(items.last(), Some(ThreadItem::Calls { .. })) {
        extras.push(Extra::Live);
    }
    extras.extend((0..pending.len()).map(Extra::Pending));
    if refreshing {
        extras.push(Extra::Refreshing);
    }
    let ends_in_calls = matches!(items.last(), Some(ThreadItem::Calls { .. }));
    if working && (!ends_in_calls || head.asked.is_some()) {
        extras.push(Extra::Working);
    }
    extras
}

/// How many of the person's own messages read exactly `text`. Fleet echoes his words to the Operator under the card's tag.
fn echoed(items: &[ThreadItem], text: &str) -> usize {
    items
        .iter()
        .filter(|item| matches!(item, ThreadItem::Row { row: SessionRow::Message { from: SessionVoice::You, text: said, .. } } if crate::operator::talk::tag_of(said).map_or(said.as_str(), |(.., words)| words).trim() == text))
        .count()
}

/// The Job kept open at the last run, for the list to open once Fleet lists it.
pub(crate) fn place_kept_open() -> Option<String> {
    place::Kept::read().open
}

/// What a walk's reopen builds the next screen from: where the Job view stands now.
pub(crate) fn hand_over_place(cx: &mut App) {
    if let Some(view) = JobView::live(cx) {
        let kept = view.update(cx, |view, cx| view.place_now(cx));
        cx.set_global(place::Reopened(kept));
    }
}

/// The Job a walk's reopen left open, for the screen it builds to open again.
pub(crate) fn reopened_job(cx: &App) -> Option<String> {
    place::reopened(cx).and_then(|kept| kept.open)
}

/// Tell Fleet a Job's view is on screen or off it (`view_session`).
fn tell_fleet(port: Option<u16>, job: &str, on: bool, cx: &mut App) {
    Note::info("a Job's view was told to Fleet").field("job", job).field("on", on).emit();
    let body = ipc::encode(&ViewSession { session_id: SessionId::carried(job), on }).map_err(|why| why.why);
    crate::jobs::send(port, "/sessions/view", body, cx);
}

pub struct JobView {
    list: Entity<JobsList>,
    fleet: Option<Entity<FleetConnection>>,
    /// The threads of a mock scenario, which never change but by the person's own words.
    mock: HashMap<String, HeldThread>,
    /// What the mock's Needs you says for each Job, as Fleet's view would: grouped from the record.
    mock_needs: HashMap<String, ipc::NeedsYou>,
    /// The sends the mock keeps for a Mac asleep, as Fleet's `GET /queued` would answer.
    mock_queued: ipc::QueuedList,
    /// Every answer to a Ready to try card the mock Fleet took, oldest first.
    mock_ready: Vec<ipc::AnswerReadyToTry>,
    /// Every act the mock Fleet was posted, as its path and body, oldest first, for a test to read.
    #[cfg(test)]
    mock_posted: Vec<(String, String)>,
    /// Posts whose body holds the first of a pair are refused by the mock Fleet with the second, for a test of a refusal.
    #[cfg(test)]
    mock_refusing: Vec<(String, String)>,
    /// How many more sends the mock refuses, so a walk can show a message Fleet did not take.
    mock_refusals: usize,
    /// The workflow changes of a mock scenario, by id, as Fleet's `workflow_changes` holds them live.
    mock_changes: std::collections::BTreeMap<i64, ipc::WorkflowChange>,
    /// The Job on screen.
    shown: Option<SharedString>,
    /// What Fleet refused a terminal Job's Compact for, by Job, until Compact is pressed again.
    compact_refused: HashMap<SharedString, SharedString>,
    pages: HashMap<SharedString, Page>,
    head: head::Head,
    composer: composer::Composer,
    /// What a person has settled on a held Job's start card that Fleet has not answered.
    starts: start_card::Starts,
    /// Every stamp in the thread reads as an age, not a clock (a press flips them all).
    aged: bool,
    /// How Done lists what was made, for the run.
    ledger_view: done::LedgerView,
    /// The bands over the right column he hid, for every Job.
    bands: column_bands::Hidden,
    /// What each Job's artifacts list holds, and the first screens of its pages.
    artifacts: artifacts_tab::Artifacts,
    /// What each Job's For you holds, as Fleet last read it, and what a refusal said on a row.
    for_you: for_you_tab::ForYouTab,
    /// His questions to each Job and their answers, as Fleet last read them.
    questions: questions::Questions,
    /// Mod switches he pressed that Fleet's list has not caught up with: was, then pressed.
    mod_switch: HashMap<String, (bool, bool)>,
    /// The Job fleet was last told is on screen.
    visiting: Option<SharedString>,
    switched: Option<std::time::Instant>,
    /// How wide the thread was last drawn: the words' column grows with it, as Electron's does with its pane.
    pane: Option<gpui::Pixels>,
    /// The height of the shown thread's list when it was last drawn: a pinned sketch is cut to it.
    pane_height: Option<gpui::Pixels>,
    /// Which Jobs' maps are open under the header, and a mock scenario's maps.
    job_maps_state: job_map::MapState,
    /// How wide each sketch drawn inside a plan was last drawn, by its key: its drawing is sized to it.
    plan_columns: HashMap<String, gpui::Pixels>,
    /// The list's pick count last acted on: a new pick puts the keys in the box (his word, 10 Nov).
    picked: u64,
    /// Each Job's panes as an arrangement, the pane zoomed over the Job, and the steps back.
    arranged: panes_place::Arranged,
    /// The menu + or a tab's right press opened, while it is open.
    tabs_menu: Option<tabs::AddMenu>,
    /// Tabs another part of the app opened on a Job, each drawing its own view.
    view_tabs: view_tabs::ViewTabs,
    /// Each Job's side chat, kept as long as the app runs so what was asked stays when its tab is put away.
    side_chats: HashMap<String, Entity<side_chat::SideChat>>,
    /// The tabs beside each Job's thread: a draft, a document or a walk.
    row_tabs: HashMap<SharedString, row_tabs::RowTabs>,
    /// Each Job's Job browser pages, and the acts running on them.
    browsers: job_browser::Browsers,
    /// The body of the tab beside the thread in front, which takes the keys when it opens.
    row_focus: FocusHandle,
    /// The room the review panel leaves its detail, as last drawn: what a picture and a row of takes are sized to.
    sheet: std::cell::Cell<gpui::Size<gpui::Pixels>>,
    /// The scroll of an artifact's tab body: its parts and the note under one are read by scrolling it.
    body_scroll: gpui::ScrollHandle,
    /// Where he left off, kept between runs.
    place: place::Place,
    focus: FocusHandle,
    /// The menu a thread element opened, if one is open.
    pop: Option<pop::Pop>,
    /// The find bar over the thread, while it is open.
    find: Option<find::Find>,
    /// The Needs you panel, so its keys work once focus is in it.
    dock_focus: FocusHandle,
    /// The options of a question asked in pictures, open over the thread (`choose.rs`).
    choose_focus: FocusHandle,
    /// A thread scroll key ran in the frame now drawing: a row it carries out of the list keeps the keys nearby.
    scroll_keys: bool,
    /// The code Fleet refused the last answered act with (`WireError.code`), read by the `done` that answers it.
    refused_code: Option<String>,
    /// What each web page's last Open that did not draw it came to: a walk's tab, and the live page in Now.
    pages_open: web_pages::PagesOpen,
    /// The dialog a thread key opens to ask which card it goes to.
    confirm: Option<keys::Confirm>,
    /// The bar under agent messages: its responses, what was just copied, and the editor of a response.
    bar: bar::Bar,
    /// Words selected in the thread and the bar over them.
    fork: fork::Fork,
    /// The Judge's box on a plan, while it is open.
    judge: Option<judge::Open>,
    /// The judge types read for each repository and project a box was opened for.
    judge_types: crate::judge_types::Held,
    /// The Report dialog, while it is open over the Job.
    reporting: Option<report::Report>,
    /// The Draw sketch sheet is up, over the Job's pad.
    sketch_open: bool,
    /// The pad the sheet draws on, for the Job it was opened in.
    pad: Option<(SharedString, Entity<sketch_pad::SketchPad>, Subscription)>,
    /// The Workflow tab's canvas: where each Job's lanes are looked at, and whether the keys are on it.
    lanes: lanes::Lanes,
    /// The Teach panel, while it is open, Fleet's refusal of its last call, and the count that tells its answers apart.
    teach: Option<teach::Open>,
    teach_said: Option<SharedString>,
    teach_clock: u64,
    confirm_focus: FocusHandle,
    /// The confirm dialog's two buttons, which Tab goes round with its body.
    confirm_stops: [FocusHandle; 2],
    /// The review sheet's focus stops, and where its rows were drawn.
    review_focus: review::Focuses,
    review_rows: review::Rows,
    /// The pictures his messages carried, and the one open over the window.
    pictures: pictures::Pictures,
    /// The sketch open over the window, read on its own.
    sketch_reading: Option<sketch_read::Reading>,
    /// The zoom of the drawing the review panel's detail holds in place, and the scene key it draws under.
    detail_zoom: Option<reader_sheet::DetailZoom>,
    /// Where the keys were when a press asked to read an artifact, before anything it does moved them: the panel gives them back.
    review_from: Option<FocusHandle>,
    /// What the Operator read of an item the panel was opened for, by the item's key: drawn above its notes, never an answer.
    operator_reads: HashMap<String, review::OperatorRead>,
    /// His notes on a sketch's parts, held until he sends them, by the sketch they are on (`sketch:<job>:<card>`).
    sketch_notes: HashMap<String, Vec<sketch_notes::Held>>,
    /// The last subagent threads read, newest last.
    subagents_read: Vec<(String, subagent_read::SubagentRead)>,
    /// The subagents a press on a thread's row opened as tabs, by `{job}/{subagent}`, for those the Job's ledger does not hold.
    subagents_opened: HashMap<String, ipc::ToolSubagent>,
    /// The origin's thread as it stood where a fork began (`upto`), by origin and message: Fleet keeps no such read.
    forks_read: HashMap<String, Vec<ThreadItem>>,
    /// The reads kept going for subagents open as tabs beside the thread, by `job/subagent`.
    subagent_tab_polls: HashMap<String, gpui::Task<()>>,
    /// The Plan, Changes, Files and Checks bodies' state, and the panel one of their rows opened.
    panes: panes::Panes,
    /// The Spine's folds, scroll and keys.
    spine: spine::Spine,
    /// The Jobs a walk reads again for a moment when they come on screen, standing in for Fleet's read.
    mock_reading: HashSet<String>,
    /// Listen: what is read out, and the Jobs as they were when it was last looked at.
    listen: Entity<crate::listen::engine::Listener>,
    heard: crate::listen::Seen,
    /// A walk's Jobs as its scenes have changed them, standing in for the records Fleet would send.
    mock_records: Option<Vec<SessionRecord>>,
    /// Prose as linked, by Manifest then by its words: every frame of a pulse draws the thread again, and
    /// scanning each row against every Job and pull request held a core. Read again when the list or Fleet moves.
    linked: RefCell<HashMap<String, rows::Linked>>,
    /// One more each time this view is drawn whole, so a frame drawn from its cache is told apart (`labels::kept`).
    drawn: Rc<std::cell::Cell<u64>>,
    /// The thread's rows as views of their own, so a pulse draws its row and not the thread (`row_views`).
    rows: row_views::Rows,
    /// The Operator's session, drawn beside the Job on screen on the Operator's page.
    beside: Option<beside::Beside>,
    _subscriptions: Vec<Subscription>,
}

/// How far cards, code and his bubbles reach past the words either side, so their own words line up with the prose
/// (`--spacious-bleed`).
pub(super) fn bleed(look: &Look) -> gpui::Pixels {
    look.length(token::SPACE_4) + look.length(token::SPACE_1)
}

impl JobView {
    /// The words' column, as Electron's `--spacious-column`: 70% of the pane, from 680 to 960 wide.
    pub(super) fn column(&self, look: &Look) -> gpui::Pixels {
        let (least, most) = (look.length(token::SPACE_12) * 14. + look.length(token::SPACE_2), look.length(token::SPACE_12) * 32.);
        self.pane.map_or(most, |pane| gpui::px((f32::from(pane) * 0.94).clamp(f32::from(least), f32::from(most))))
    }

    pub fn new(
        list: Entity<JobsList>,
        mock: Option<HashMap<String, ipc::JobThread>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let fleet = list.read(cx).fleet();
        if let Some(threads) = mock.as_ref().filter(|_| fleet.is_none()) {
            runs::start_mock_clock(threads);
        }
        let remember = list.read(cx).remembers();
        let (mut composer, mut subscriptions) = composer::build(remember, window, cx);
        if let Some(models) = crate::mock::models() {
            composer.catalog.models = Some(models);
            composer.catalog.models_asked = true;
        }
        if let Some(catalogue) = crate::mock::catalogue() {
            composer.catalog.mock_files = catalogue.files;
            composer.catalog.issues.insert(catalogue.issues.manifest_id.as_str().to_string(), catalogue.issues.issues);
            composer.quick = quick::Quick::mock(catalogue.look, catalogue.quick);
            composer.catalog.scripts = catalogue.talk;
        }
        // Told it changed, the view draws its rows whole next; a frame that only moves a pulse takes them from the cache.
        subscriptions.push(cx.observe_self(|this, cx| {
            this.rows.changed();
            this.beside_changed(cx);
        }));
        // A key where the Operator's thread or box holds the keys is answered with its parts in place.
        let keyed = cx.weak_entity();
        subscriptions.push(cx.intercept_keystrokes(move |_, window, cx| {
            if keyed.update(cx, |this, cx| this.beside_keys(window, cx)).unwrap_or(false) {
                let keyed = keyed.clone();
                cx.defer(move |cx| {
                    keyed.update(cx, |this, _| this.beside_leave()).ok();
                });
            }
        }));
        // Each draws this view again: it is drawn from a cache (`JobsScreen::render`).
        subscriptions.push(cx.observe_in(&list, window, |this, _, window, cx| {
            this.followed(window, cx);
            cx.notify();
        }));
        let speaker = if mock.is_some() && fleet.is_none() { crate::listen::Speaker::Mock(crate::listen::scenes::begin()) } else { crate::listen::Speaker::Helper };
        let listen = cx.new(|_| crate::listen::engine::Listener::new(speaker));
        subscriptions.push(cx.observe(&listen, |_, _, cx| cx.notify()));
        subscriptions.push(cx.subscribe(&listen, |this, _, _: &crate::listen::engine::Changed, cx| this.listen_changed(cx)));
        let lanes = lanes::Lanes::new(cx);
        subscriptions.push(cx.on_focus(&lanes.canvas.frame, window, |this, _, cx| {
            this.lanes.canvas.keyed.set(true);
            cx.notify();
        }));
        subscriptions.push(cx.on_blur(&lanes.canvas.frame, window, |this, _, cx| {
            this.lanes.canvas.keyed.set(false);
            cx.notify();
        }));
        if let Some(fleet) = &fleet {
            subscriptions.push(cx.observe_in(fleet, window, |this, _, window, cx| {
                this.synced(cx);
                this.review_sync(window, cx);
                this.questions_replied(window, cx);
                cx.notify();
            }));
            subscriptions.push(cx.subscribe(fleet, |this, _, moved: &crate::fleet::SubagentsMoved, cx| this.subagents_moved(&moved.0, cx)));
            subscriptions.push(cx.subscribe_in(fleet, window, |this, _, moved: &crate::fleet::ForYouMoved, window, cx| this.for_you_moved(&moved.0, window, cx)));
            subscriptions.push(cx.subscribe_in(fleet, window, |this, _, moved: &crate::fleet::StoryMoved, window, cx| this.questions_moved(&moved.0, window, cx)));
            subscriptions.push(cx.subscribe(fleet, |this, _, moved: &crate::fleet::AsidesMoved, cx| this.asides_moved(&moved.0, cx)));
            subscriptions.push(cx.subscribe_in(fleet, window, |this, _, moved: &crate::fleet::ReviewRunsMoved, window, cx| this.review_runs_moved(moved, window, cx)));
            subscriptions.push(job_browser::follow(fleet, window, cx));
        }
        subscriptions.push(cx.observe_window_activation(window, |this, window, cx| {
            // Back from Settings, the card that sent him there goes.
            if window.is_window_active() {
                this.talk_put_away(cx);
            }
            let on = window.is_window_active().then(|| this.shown.clone()).flatten();
            this.visit(on, cx);
        }));
        // A press that takes away the thing the keys were on leaves them on nothing drawn, where no
        // key reaches anything: they go to the message box, where a zone did not take them first. A row a
        // scroll key carried out of the list hands them to what holds it, as Classic's focused row keeps them.
        subscriptions.push(cx.on_focus_lost(window, |this, window, cx| {
            if std::mem::take(&mut this.scroll_keys) {
                if let Some(near) = window.focus_lost_restore_target(cx) {
                    window.focus(&near, cx);
                    return;
                }
            }
            let keys = gpui::Focusable::focus_handle(this.composer.input.read(cx), cx);
            if this.composer.frame.contains(&keys, window) {
                window.focus(&keys, cx);
            } else if this.shown.is_some() && this.zoomed().is_some() {
                // The box is not drawn under a zoomed pane: the keys go to that pane's tab in front, unless
                // whatever took the press has given them somewhere by then.
                let view = cx.entity();
                window.defer(cx, move |window, cx| {
                    if window.focused(cx).is_none() {
                        view.update(cx, |this, cx| {
                            if let Some(pane) = this.zoomed() {
                                this.focus_in_pane(&pane, window, cx);
                            }
                        });
                    }
                });
            }
        }));
        subscriptions.push(cx.on_release(|this, cx| {
            if let Some(job) = this.visiting.take() {
                let port = this.fleet.as_ref().and_then(|fleet| fleet.read(cx).held().port());
                tell_fleet(port, &job, false, cx);
            }
        }));
        // Where he is is noted on each change, which is cheap where nothing moved, and written a moment later.
        let own = cx.entity();
        subscriptions.push(cx.observe(&own, |this, _, cx| this.keep_place(cx)));
        Self::offer_open_mod(cx);
        cx.set_global(view_tabs::LiveJobView(cx.weak_entity()));
        let mock_changes = match &mock {
            Some(_) => crate::mock::workflow_changes().unwrap_or_else(|why| {
                crate::log::Note::warn("the mock's workflow changes did not decode").field("why", why).emit();
                Default::default()
            }),
            None => Default::default(),
        };
        let mock_on = mock.is_some();
        let mock = mock
            .unwrap_or_default()
            .into_iter()
            .map(|(id, thread)| (id, HeldThread::from_read(thread, 1)))
            .collect();
        JobView {
            list,
            fleet,
            mock,
            mock_needs: HashMap::new(),
            mock_queued: if mock_on { crate::mock::queued() } else { Default::default() },
            mock_ready: Vec::new(),
            #[cfg(test)]
            mock_posted: Vec::new(),
            #[cfg(test)]
            mock_refusing: Vec::new(),
            mock_refusals: crate::mock::refusals(),
            mock_changes,
            shown: None,
            compact_refused: HashMap::new(),
            pages: HashMap::new(),
            head: head::Head::new(cx),
            starts: start_card::Starts::default(),
            composer,
            aged: false,
            artifacts: artifacts_tab::Artifacts::default(),
            for_you: for_you_tab::ForYouTab::mock(if mock_on { crate::mock::for_you() } else { None }),
            questions: questions::Questions::mock(if mock_on { crate::mock::questions() } else { None }),
            ledger_view: if remember { done::read_ledger_view() } else { done::LedgerView::default() },
            bands: if remember { column_bands::read_hidden() } else { column_bands::Hidden::default() },
            mod_switch: HashMap::new(),
            visiting: None,
            switched: None,
            pane: None,
            pane_height: None,
            job_maps_state: job_map::MapState { open: if mock_on { job_map::fixture::open() } else { Default::default() }, mock: if mock_on { job_map::fixture::maps() } else { Vec::new() } },
            plan_columns: HashMap::new(),
            picked: 0,
            arranged: panes_place::Arranged::default(),
            tabs_menu: None,
            view_tabs: Default::default(),
            side_chats: HashMap::new(),
            row_tabs: HashMap::new(),
            browsers: Default::default(),
            row_focus: cx.focus_handle(),
            sheet: std::cell::Cell::new(gpui::Size::default()),
            body_scroll: gpui::ScrollHandle::new(),
            place: place::Place::begin(remember, cx),
            focus: cx.focus_handle(),
            pop: None,
            dock_focus: cx.focus_handle(),
            choose_focus: cx.focus_handle(),
            scroll_keys: false,
            refused_code: None,
            pages_open: Default::default(),
            confirm: None,
            bar: bar::Bar::new(),
            fork: fork::Fork::default(),
            judge: None,
            judge_types: Default::default(),
            reporting: None,
            sketch_open: false,
            pad: None,
            lanes,
            teach: None,
            teach_said: None,
            teach_clock: 0,
            confirm_focus: cx.focus_handle(),
            confirm_stops: [cx.focus_handle(), cx.focus_handle()],
            review_focus: review::Focuses::new(cx),
            review_rows: Rc::new(RefCell::new(HashMap::new())),
            pictures: pictures::Pictures::default(),
            sketch_reading: None,
            detail_zoom: None,
            review_from: None,
            operator_reads: HashMap::new(),
            sketch_notes: HashMap::new(),
            subagents_read: Vec::new(),
            subagents_opened: HashMap::new(),
            forks_read: HashMap::new(),
            subagent_tab_polls: HashMap::new(),
            panes: panes::Panes::default(),
            spine: spine::Spine::new(cx),
            mock_reading: HashSet::new(),
            listen,
            heard: crate::listen::Seen::default(),
            mock_records: None,
            find: None,
            linked: Default::default(),
            drawn: Rc::default(),
            rows: Default::default(),
            beside: None,
            _subscriptions: subscriptions,
        }
    }

    /// The thread Fleet (or the mock scenario) holds for a Job.
    fn thread<'a>(&'a self, id: &str, cx: &'a App) -> Option<&'a HeldThread> {
        match &self.fleet {
            Some(fleet) => fleet.read(cx).held().threads.get(id),
            None => self.mock.get(id),
        }
    }

    fn record<'a>(&self, id: &str, cx: &'a App) -> Option<&'a SessionRecord> {
        self.list.read(cx).record(id)
    }

    /// The paired Mac that holds Job `id`, by id, where it is another Mac.
    pub fn mac_of(&self, id: &str, cx: &App) -> Option<String> {
        self.record(id, cx).and_then(|job| job.mac.clone())
    }

    /// The shown Job's thread in front of its pane, and the keys in its message box: a Job ⌘T started.
    pub fn onto_thread(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.front_thread();
        self.keys_to_box(window, cx);
        cx.notify();
    }

    /// The Job this one took the place of when it was handed on: its turns stand above this one's,
    /// over a plain rule, as Electron's `replaces` draws them.
    /// A Job moved here carries the one it was moved from the same way, under its Moved from row and
    /// with no rule, as Electron's `carried` origin rows.
    fn earlier_of(&self, id: &str, cx: &App) -> Option<String> {
        let record = self.record(id, cx)?;
        record.attachments.iter().find(|one| one.kind == "replaces").map(|one| one.target.clone()).or_else(|| self.moved(id, "forked_from", cx).map(|(from, _)| from))
    }

    /// The Job a move took this one to (`forked_to`) or brought it from (`forked_from`), and the
    /// repository it names there, as `movedTo` and `movedFrom` read the ledger's fork pair.
    fn moved(&self, id: &str, kind: &str, cx: &App) -> Option<(String, String)> {
        let fork = self.record(id, cx)?.attachments.iter().find(|one| one.kind == kind && one.detail.contains_key("moved"))?;
        Some((fork.target.clone(), fork.detail.get("moved")?.clone()))
    }

    /// A repository by the word the picker names it by, or its id where none is served (`manifestLabel`).
    fn repository_word(&self, manifest: &str, cx: &App) -> String {
        let served = match &self.fleet {
            Some(fleet) => fleet.read(cx).held().repositories.clone().unwrap_or_default(),
            None => crate::mock::repositories(),
        };
        served
            .iter()
            .find(|one| one.manifest.as_ref().map(|held| held.id.as_str()).or(one.implicit_id.as_ref().map(|id| id.as_str())) == Some(manifest))
            .map_or_else(
                || manifest.to_string(),
                |one| one.manifest.as_ref().map_or_else(|| one.root.rsplit('/').find(|part| !part.is_empty()).unwrap_or(&one.root).to_string(), |held| held.repository.clone()),
            )
    }

    /// Whether the thread held is being read again now.
    fn refreshing(&self, id: &str, cx: &App) -> bool {
        self.mock_reading.contains(id) || self.fleet.as_ref().is_some_and(|fleet| fleet.read(cx).reading(id))
    }

    /// A walk's stand-in for Fleet's read: the Job reads again for a moment, then holds what it held.
    fn read_slowly(&mut self, id: &SharedString, cx: &mut Context<Self>) {
        const READ_FOR: std::time::Duration = std::time::Duration::from_millis(1000);
        self.mock_reading.insert(id.to_string());
        let id = id.clone();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(READ_FOR).await;
            let _ = this.update(cx, |this, cx| {
                this.mock_reading.remove(id.as_ref());
                this.sync(&id, cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Whether the agent's turn is running, as the record says (`session.turn.state`).
    fn working(&self, id: &str, cx: &App) -> bool {
        !self.head.stopped(id)
            && self.record(id, cx).is_some_and(|job| match &job.hosted {
            Some(hosted) => matches!(hosted.turn, ipc::SessionTurn::Working { .. }),
            None => job.mark.is_some_and(|mark| mark.state == JobState::Working),
        })
    }

    /// The Job's message box is not drawn once it has ended or gone quiet (`session.dead`). The Operator's on its page always
    /// is: words sent with no session running start one.
    fn closed(&self, id: &str, cx: &App) -> bool {
        !self.is_beside(id)
            && self.record(id, cx).is_none_or(|job| {
            job.state == SessionState::Ended || job.mark.is_some_and(|mark| matches!(mark.state, JobState::Ended | JobState::Quiet))
        })
    }

    /// The count `render` adds one to, for the screen that draws this view from a cache.
    pub(crate) fn drawn(&self) -> Rc<std::cell::Cell<u64>> {
        self.drawn.clone()
    }

    /// The list opened another Job, or the same Job's record moved.
    fn followed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.beside_leave();
        self.linked.get_mut().values_mut().for_each(rows::Linked::stale);
        self.listen_sync(cx);
        let (opened, picks) = {
            let list = self.list.read(cx);
            (list.opened_id(), list.picks())
        };
        if opened != self.shown {
            self.switch(opened, window, cx);
        } else {
            self.synced(cx);
            self.review_sync(window, cx);
            self.pull_row_sync(window, cx);
        }
        if picks != self.picked {
            self.picked = picks;
            self.to_composer(window, cx);
        }
        // A Job `session.removed` took away leaves nothing of its tabs or page behind.
        for id in self.list.update(cx, |list, _| list.take_gone()) {
            self.pages.remove(&id);
            self.row_tabs.remove(&id);
            self.forget_browsers(&id, cx);
            self.mock.remove(id.as_ref());
            self.mock_needs.remove(id.as_ref());
            self.compact_refused.remove(&id);
        }
        self.follow_steps(window, cx);
    }

    /// Why acts on the Job on screen are off, as [`Self::off_here`] says for the one shown.
    pub(super) fn off_shown(&self, cx: &App) -> Option<SharedString> {
        self.shown.as_ref().and_then(|id| self.off_here(id, cx))
    }

    /// Why acts on the Job on screen are off, where it runs on another Mac (`crate::pairing`).
    pub(super) fn off_here(&self, id: &str, cx: &App) -> Option<SharedString> {
        self.list.read(cx).record(id).and_then(|job| crate::pairing::refusal(job, cx)).map(Into::into)
    }

    /// Why the act posted to `path` is off for the Job, where it runs on another Mac and Fleet does not carry it there.
    pub(super) fn off_to(&self, id: &str, path: &str, cx: &App) -> Option<SharedString> {
        self.list.read(cx).record(id).and_then(|job| crate::pairing::refusal_to(job, path, cx)).map(Into::into)
    }

    /// [`Self::off_to`] for the Job on screen.
    pub(super) fn off_shown_to(&self, path: &str, cx: &App) -> Option<SharedString> {
        self.shown.as_ref().and_then(|id| self.off_to(id, path, cx))
    }

    /// Put another Job on screen: its place was kept, so this swaps what is drawn and the box's
    /// words, tells Fleet who is looking, and reads the thread if it is not held.
    fn switch(&mut self, to: Option<SharedString>, window: &mut Window, cx: &mut Context<Self>) {
        let started = std::time::Instant::now();
        // The sheet is the Job's: it shuts when another Job comes on screen.
        self.close_review(window, cx);
        self.composer_leave(cx);
        // A zoom is where he was looking on that Job: another Job on screen ends it.
        self.end_zoom();
        self.shown = to.clone();
        self.switched = Some(started);
        if let Some(id) = &to {
            // Each Job has its own panes, kept by the store; the tab kept in front of its top pane comes forward the first time.
            self.ensure_placed(id, cx);
            self.place_arrive(id, cx);
            self.pages.entry(id.clone()).or_insert_with(Page::new);
            if let Some(fleet) = self.fleet.clone() {
                let id = id.clone();
                fleet.update(cx, |fleet, cx| fleet.read_thread(&id, true, cx));
            } else if let Some(started) = self.list.read(cx).record(id).filter(|_| self.list.read(cx).made_here(id) && !self.mock.contains_key(id.as_ref())).map(|job| job.started_at.as_str().to_string()) {
                // A Job a walk started has nothing in its thread yet, as Fleet answers for a Job just begun.
                match crate::mock::empty_thread(id, &started) {
                    Ok(read) => {
                        self.mock.insert(id.to_string(), HeldThread::from_read(read, 1));
                    }
                    Err(why) => cx.defer(move |cx| crate::toasts::tell(why, cx)),
                }
            } else if let Some(why) = crate::mock::thread_refused(id) {
                cx.defer(move |cx| crate::toasts::tell(why, cx));
            } else if crate::mock::reads_slowly() {
                self.read_slowly(id, cx);
            }
            self.sync(id, cx);
        }
        self.composer_enter(to.as_ref(), window, cx);
        self.want_pane_reads(window, cx);
        let on = window.is_window_active().then(|| to.clone()).flatten();
        self.visit(on, cx);
        self.tell_job_shown(window, cx);
        self.front_judge_tab(window, cx);
        self.front_judge_choice(window, cx);
        cx.notify();
    }

    /// Tell Fleet which Job is on screen: off the one it was told of, on the one now (`view_session`,
    /// as `useViewing` does, once on and once off so Fleet's count of places stays even).
    fn visit(&mut self, to: Option<SharedString>, cx: &mut Context<Self>) {
        if self.visiting == to {
            return;
        }
        let port = self.fleet.as_ref().and_then(|fleet| fleet.read(cx).held().port());
        for (job, on) in [(self.visiting.take(), false), (to.clone(), true)] {
            if let Some(job) = job {
                tell_fleet(port, &job, on, cx);
            }
        }
        self.visiting = to;
    }

    /// Fleet or the list moved: draw the pages again where they changed.
    fn synced(&mut self, cx: &mut Context<Self>) {
        self.beside_leave();
        self.linked.get_mut().values_mut().for_each(rows::Linked::stale);
        self.listen_sync(cx);
        let ids: Vec<SharedString> = self.pages.keys().cloned().collect();
        for id in ids {
            self.sync(&id, cx);
        }
        self.want_look(cx);
        if let Some(id) = self.shown.clone() {
            self.judge_read(&id, cx);
        }
        self.quick_follow(cx);
        self.read_workflow_changes(cx);
        if let Some(fleet) = self.fleet.clone() {
            fleet.update(cx, |fleet, cx| fleet.retry_woken(cx));
        }
        // A Fleet that was not there when the Job opened is asked again once it is.
        if let (Some(id), Some(fleet)) = (self.shown.clone(), self.fleet.clone()) {
            if self.thread(&id, cx).is_none() {
                fleet.update(cx, |fleet, cx| fleet.read_thread(&id, false, cx));
            }
        }
        cx.notify();
    }

    /// Bring a page's list in step with the thread held: measure again from the first item that
    /// changed and from no earlier, so a tail does not cost a thread's worth of layout.
    fn sync(&mut self, id: &SharedString, cx: &mut Context<Self>) {
        self.want_needs(id, cx);
        self.want_looks(id, cx);
        self.want_watches(id, cx);
        self.want_graphs(id, cx);
        self.want_job_map(id, cx);
        let dirty = self.fleet.as_ref().and_then(|fleet| fleet.update(cx, |fleet, _| fleet.take_dirty(id)));
        let added = self.fleet.as_ref().map_or(0, |fleet| fleet.update(cx, |fleet, _| fleet.take_prepended(id)));
        let working = self.working(id, cx);
        let settled: Vec<u64> = match (self.thread(id, cx), self.pages.get(id)) {
            (Some(held), Some(page)) => {
                page.pending.iter().filter(|one| echoed(&held.items, &one.text) > one.seen).map(|one| one.key).collect()
            }
            _ => Vec::new(),
        };
        let read: Vec<String> = match (self.thread(id, cx), self.pages.get(id)) {
            (Some(held), Some(page)) => page.edits.iter().filter(|(row, words)| edit_read(&held.items, row, words)).map(|(row, _)| row.clone()).collect(),
            _ => Vec::new(),
        };
        if let Some(page) = self.pages.get_mut(id) {
            page.pending.retain(|one| !settled.contains(&one.key));
            page.edits.retain(|row, _| !read.contains(row));
        }
        // Once this Job's own older items are all read, the Job it took the place of stands above them.
        let own_older = self.thread(id, cx).is_some_and(|held| held.older.is_some());
        let earlier = if own_older { None } else { self.earlier_of(id, cx) };
        let earlier_read = earlier.as_deref().and_then(|earlier| self.thread(earlier, cx)).map(|held| (held.version, held.items.len(), held.older.is_some()));
        if let (Some(earlier), None, Some(fleet)) = (&earlier, earlier_read, self.fleet.clone()) {
            let earlier = earlier.clone();
            fleet.update(cx, |fleet, cx| fleet.read_thread(&earlier, false, cx));
        }
        let added_earlier = match (&earlier, &self.fleet) {
            (Some(earlier), Some(fleet)) => fleet.update(cx, |fleet, _| fleet.take_prepended(earlier)),
            _ => 0,
        };
        let Some(page) = self.pages.get(id) else { return };
        let Some(held) = self.thread(id, cx) else { return };
        let (version, items) = (held.version, held.items.len());
        let lead = usize::from(own_older || earlier_read.is_some_and(|(_, _, older)| older)) + usize::from(self.moved(id, "forked_from", cx).is_some());
        // A Job handed on stands over a rule; one moved here runs straight into this one's.
        let rule = usize::from(self.record(id, cx).is_some_and(|job| job.attachments.iter().any(|one| one.kind == "replaces")));
        let before = earlier_read.map_or(0, |(_, items, _)| items + rule);
        let earlier_version = earlier_read.map(|(version, ..)| version);
        let mut extras = extras_of(&held.head, &held.items, &page.pending, working, self.moved(id, "forked_to", cx).is_some() || self.record(id, cx).is_some_and(crate::move_to_mac::moved), self.refreshing(id, cx));
        // Each revision of an artifact that holds parts has a card where it was kept: under the item before later ones, else before what the Job is doing now. The sketch, page and draft that joined it are its parts and draw no card of their own.
        let kept: Vec<(String, u32, ipc::Instant)> = self.parts_artifacts(id).iter().flat_map(|one| one.revisions.iter().map(|revision| (one.id.clone(), revision.number, revision.at.clone()))).collect();
        let (anchors, tail) = parts_fold::place(&held.items, &kept);
        let mut cards: Vec<Extra> = tail.into_iter().map(|(artifact, revision)| Extra::Parts(artifact, revision)).collect();
        // His answers stand on the card they were asked on; one no card stands for stands where he gave it.
        let parts: Vec<String> = self.parts_artifacts(id).iter().map(|one| one.id.clone()).collect();
        let loose: Vec<(String, u32, ipc::Instant)> = self
            .record(id, cx)
            .map(|record| record.answers.iter().filter(|one| !ask_line::answer_in_place(one, &held.head, &held.items, &parts)).map(|one| (ask_line::answer_key(one), 0, one.at.clone())).collect())
            .unwrap_or_default();
        let (answered, loose_tail) = parts_fold::place(&held.items, &loose);
        cards.extend(loose_tail.into_iter().map(|(key, _)| Extra::Answer(key)));
        // Of all he is asked, only the first in Fleet's order stands as a card; the next takes its place once it is answered.
        let first = self.first_ask(id, cx);
        if let Some(first) = &first {
            cards.push(Extra::First(first_card::first_key(first)));
        }
        // The waiting plan and the pinned sketch stand over the thread only once they no longer ask: while the plan is first the
        // first card is its one place, else its card is a line (`plan_card`), and the sketch's own card in the thread is.
        let first_is_plan = first.as_ref().is_some_and(|first| first.kind == review::Kind::Plan);
        let pin = held.head.sketch.as_ref().map(|one| one.sketch.clone());
        extras.retain(|extra| match extra {
            Extra::Plan(state) => !(first_is_plan && *state == PlanCardState::Waiting),
            Extra::Sketch(_) => pin.as_deref().is_none_or(|ledger| self.open_ask_of(id, ledger, cx).is_none()),
            _ => true,
        });
        let asks: Vec<String> = self
            .review_items(id, cx)
            .into_iter()
            .chain(self.artifact_items(id, None))
            .map(|item| item.id)
            .filter(|item| self.dock_of(id).is_none_or(|dock| !dock.hidden.contains(item)))
            .chain(self.record(id, cx).into_iter().flat_map(|record| record.answers.iter().map(ask_line::answer_key)))
            .collect();
        // The builds still to try are one compact card at the thread's end, so pressing one never takes him up into the history.
        if ready_compact::asks(&held.items) && !first.as_ref().is_some_and(|first| first.kind == review::Kind::Build) {
            cards.push(Extra::Ready);
        }
        // Words the Judge is reading stand at the thread's end as the card their reading will be, ahead of the builds.
        let reading = cards.iter().position(|card| matches!(card, Extra::Ready)).unwrap_or(cards.len());
        cards.splice(reading..reading, self.judging_words(id, cx));
        // What runs past a turn that is not working has no line to stand under, so it is a card of its own.
        if !working && !self.behind(id, cx).is_empty() {
            extras.push(Extra::Background);
        }
        let stands = extras.iter().position(|extra| matches!(extra, Extra::Live | Extra::Pending(_) | Extra::Refreshing | Extra::Working | Extra::Background)).unwrap_or(extras.len());
        extras.splice(stands..stands, cards);
        // The cards the Operator raised in the talk stand after his words and before what it is doing now.
        if let Some(beside) = self.beside.as_ref().filter(|beside| beside.id == *id) {
            let working = extras.iter().position(|extra| matches!(extra, Extra::Live | Extra::Refreshing | Extra::Working | Extra::Background)).unwrap_or(extras.len());
            extras.splice(working..working, beside.raised.iter().cloned().map(Extra::Raised));
        }
        // The pin is keyed by the sketch's ledger id, which a revision drawn against an earlier title keeps while its title changes.
        let pinned = held.head.sketch.as_ref().map(|one| one.sketch.as_str());
        extras.retain(|extra| !(matches!(extra, Extra::Sketch(_)) && pinned.is_some_and(|ledger| self.is_part(id, ledger))));
        let bands = self.bands_of(id, cx);
        if bands.waiting {
            extras.push(Extra::Waiting);
        }
        if bands.end {
            extras.push(Extra::End);
        }
        // The items it waits on that another holds stand with its other waits.
        if self.record(id, cx).is_some_and(|job| !job.claim_waits.is_empty()) {
            extras.push(Extra::ClaimWaits);
        }
        // What he sent that waits for the Job's Mac is the newest thing he did, so it stands after the Job's own cards. The
        // Operator never runs on another Mac.
        if !self.is_beside(id) && !self.sends_waiting(id, cx).is_empty() {
            extras.push(Extra::WaitsFor);
        }
        // A wait for a slot asks him nothing, and stands with the Job's other waits.
        if self.record(id, cx).is_some_and(|job| job.slot_wait.is_some()) {
            extras.push(Extra::SlotWait);
        }
        // A move he pressed is the newest thing of all, and the card has no act: Fleet's move cannot be cancelled.
        if self.record(id, cx).is_some_and(moving::on_its_way) {
            extras.push(Extra::Moving);
        }
        // What was said is the newest thing in the thread, so it stands last and the thread follows it.
        extras.extend(self.listen.read(cx).cards_of(id).map(|card| Extra::Spoken(card.id, card.failed())));
        // The Operator's asks and its waits are the page's own cards, so its talk does not draw them again.
        if self.is_beside(id) {
            extras.retain(|extra| !matches!(extra, Extra::First(_) | Extra::Answer(_) | Extra::Waiting | Extra::End | Extra::ClaimWaits | Extra::SlotWait | Extra::Moving | Extra::Ready));
        }
        // Where a build changed, its item measures again: it draws a line when settled and nothing while it is listed on the card.
        let ready = ready_compact::signature(&held.items);
        let page = self.pages.get_mut(id).expect("the page was just read");
        let above = (lead, before, earlier_version);
        let above_was = (page.lead, page.before, page.earlier_version);
        if page.version == Some(version) && page.extras == extras && page.anchors == anchors && page.answered == answered && page.asks == asks && dirty.is_none() && above == above_was && page.ready == ready {
            return;
        }
        let total = lead + before + items + extras.len();
        let from = if page.version.is_none() { 0 } else { dirty.unwrap_or(page.items).min(page.items).min(items) };
        let from = ready_compact::first_change(&page.ready, &ready).map_or(from, |at| from.min(at));
        // A card kept under an item that is not new changes that item's element, so the list measures from there.
        let from = parts_fold::first_difference(&page.anchors, &anchors).map_or(from, |at| from.min(at));
        let from = parts_fold::first_difference(&page.answered, &answered).map_or(from, |at| from.min(at));
        // What the sheet holds or he answered moved: the cards that ask, at the thread's end, draw again.
        let from = if page.asks == asks { from } else { from.min(items) };
        let from_list = if above != above_was || from == 0 { 0 } else { lead + before + from };
        // Items put in front, of this Job or the one above it, leave the person where they were reading. So
        // does a row drawn again under the top: gpui's splice puts the top at the range's start otherwise.
        let shift = (lead + before + added) as isize - (page.lead + page.before) as isize;
        // A thread that follows its tail needs no top kept: putting one back would stop it following.
        let top = (page.version.is_some() && !page.list.is_following_tail()).then(|| page.list.logical_scroll_top());
        page.list.splice(from_list..page.count, total - from_list);
        if let Some(top) = top.filter(|top| shift != 0 || added_earlier > 0 || top.item_ix >= from_list) {
            let item_ix = ((top.item_ix as isize + shift).max(0) as usize).min(total.saturating_sub(1));
            page.list.scroll_to(ListOffset { item_ix, offset_in_item: top.offset_in_item });
        }
        page.before = before;
        page.earlier_version = earlier_version;
        let first = page.version.is_none();
        let grown = items.saturating_sub(page.items);
        let arrived = (!first && added == 0 && (1..=4).contains(&grown)).then(|| page.items..items);
        page.items = items;
        page.lead = lead;
        page.count = total;
        page.extras = extras;
        page.anchors = anchors;
        page.answered = answered;
        page.asks = asks;
        page.version = Some(version);
        page.ready = ready;
        if first {
            // Within a screen of the top, the older items are read: the row says so when it draws.
            let (weak, job) = (cx.weak_entity(), id.clone());
            page.list.set_scroll_handler(move |event, _, cx| {
                if event.visible_range.start <= 1 {
                    weak.update(cx, |this, cx| this.want_earlier(&job, cx)).ok();
                }
            });
            self.place_scroll(id, cx);
        }
        if let Some(arrived) = arrived {
            if let Some(page) = self.pages.get_mut(id) {
                page.arrived = arrived;
            }
            // The animation is over after its own time; the rows are plain again.
            let (job, over) = (id.clone(), cx.look().duration(token::DURATION_ENTER));
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(over).await;
                this.update(cx, |this, _| {
                    if let Some(page) = this.pages.get_mut(&job) {
                        page.arrived = 0..0;
                    }
                })
                .ok();
            })
            .detach();
        }
        self.arrive(id, cx);
        self.open_made(id, cx);
        self.find_thread_changed(id, cx);
    }

    /// A message from the person puts the thread at its end again (A1.5).
    pub(super) fn pin(&mut self, id: &SharedString) {
        if let Some(page) = self.pages.get(id) {
            page.list.set_follow_mode(FollowMode::Tail);
        }
    }

    fn scroll_by(&mut self, pages: f32, cx: &mut Context<Self>) {
        let Some(page) = self.shown.as_ref().and_then(|id| self.pages.get(id)) else { return };
        let height = page.list.viewport_bounds().size.height;
        page.list.scroll_by(height * pages);
        cx.notify();
    }

    /// Marks the next frame drawn, the one where a row this key moves out of the list stops being drawn.
    fn scrolled_by_key(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.scroll_keys = true;
        let view = cx.entity().downgrade();
        window.on_next_frame(move |window, _| {
            window.on_next_frame(move |_, cx| {
                let _ = view.update(cx, |this, _| this.scroll_keys = false);
            })
        });
    }

    fn on_page_up(&mut self, _: &PageUp, window: &mut Window, cx: &mut Context<Self>) {
        self.scrolled_by_key(window, cx);
        self.scroll_by(-0.9, cx);
    }

    fn on_page_down(&mut self, _: &PageDown, window: &mut Window, cx: &mut Context<Self>) {
        self.scrolled_by_key(window, cx);
        self.scroll_by(0.9, cx);
    }

    /// Read the thread's older items when the top comes near, and when the row is pressed.
    pub(crate) fn want_earlier(&mut self, id: &SharedString, cx: &mut Context<Self>) {
        let Some(fleet) = self.fleet.clone() else { return };
        if self.thread(id, cx).is_some_and(|held| held.older.is_some()) {
            fleet.update(cx, |fleet, cx| fleet.read_older(id, cx));
        } else if let Some(earlier) = self.earlier_of(id, cx) {
            fleet.update(cx, |fleet, cx| fleet.read_older(&earlier, cx));
        }
    }

    /// The Job whose older items the top row reads: this one's, else the one it took the place of.
    pub(crate) fn older_of(&self, id: &str, cx: &App) -> String {
        match self.thread(id, cx).is_some_and(|held| held.older.is_some()) {
            true => id.to_string(),
            false => self.earlier_of(id, cx).unwrap_or_else(|| id.to_string()),
        }
    }

    fn on_to_start(&mut self, _: &ToStart, window: &mut Window, cx: &mut Context<Self>) {
        self.scrolled_by_key(window, cx);
        if let Some(page) = self.shown.as_ref().and_then(|id| self.pages.get(id)) {
            page.list.scroll_to(ListOffset { item_ix: 0, offset_in_item: gpui::px(0.) });
        }
        cx.notify();
    }

    fn on_to_end(&mut self, _: &ToEnd, window: &mut Window, cx: &mut Context<Self>) {
        self.scrolled_by_key(window, cx);
        if let Some(id) = self.shown.clone() {
            self.pin(&id);
        }
        cx.notify();
    }

    /// A fold in the thread opened or shut: that element measures again.
    pub(crate) fn toggle(&mut self, at: usize, key: String, cx: &mut Context<Self>) {
        let Some(page) = self.shown.as_ref().and_then(|id| self.pages.get_mut(id)) else { return };
        if !page.opened.remove(&key) {
            page.opened.insert(key);
        }
        page.remeasure(at);
        cx.notify();
    }

    pub(crate) fn flip_stamps(&mut self, cx: &mut Context<Self>) {
        self.aged = !self.aged;
        cx.notify();
    }

    /// Another Job from a row of this one: the list opens it.
    pub(crate) fn open_job(&mut self, id: String, cx: &mut Context<Self>) {
        self.list.update(cx, |list, cx| list.open(id.into(), cx));
    }

    /// The shapes a thread draws while Fleet has not answered (A1.7): the person's turn, then the agent's.
    fn render_skeleton(&self, look: &Look) -> AnyElement {
        let bar = |width: f32| {
            div()
                .h(look.length(token::SPACE_2))
                .w(gpui::relative(width))
                .rounded(look.length(token::RADIUS_SM))
                .bg(look.color(token::FG_DEFAULT).opacity(0.07))
        };
        let bars = |widths: &[f32]| {
            div().flex().flex_col().gap(look.length(token::SPACE_2)).w_full().children(widths.iter().map(|width| bar(*width)))
        };
        let turn = |you: &[f32], agent: &[f32]| {
            div()
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_3))
                .child(
                    div()
                        .p(look.length(token::SPACE_3))
                        .border(look.length(token::BORDER_WIDTH))
                        .border_color(look.color(token::BORDER_DEFAULT))
                        .rounded(look.length(token::RADIUS_LG))
                        .bg(look.color(token::BG_RAISED))
                        .child(bars(you)),
                )
                .child(div().flex().flex_col().gap(look.length(token::SPACE_3)).child(bar(0.15)).child(bars(agent)))
        };
        let body = div()
            .size_full()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_6))
            .child(turn(&[0.7, 0.45], &[0.92, 0.8, 0.86, 0.4]))
            .child(turn(&[0.55], &[0.88, 0.64]))
            .with_animation(
                "skeleton",
                Animation::new(look.duration(token::DURATION_PULSE)).repeat().with_easing(gpui::pulsating_between(0.5, 1.)),
                |shapes, at| shapes.opacity(at),
            );
        labelled(
            div()
                .id("thread-loading")
                .size_full()
                .flex()
                .justify_center()
                .px(look.length(token::SPACE_4) + bleed(look))
                .pt(look.length(token::SPACE_4))
                .child(div().w_full().max_w(self.column(look)).child(body)),
            Role::Status,
            "Loading",
        )
        .into_any_element()
    }

}

impl Render for JobView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.drawn.set(self.drawn.get() + 1);
        self.beside_leave();
        self.rows.begin(&self.shown);
        let Some(id) = self.shown.clone() else {
            return div().size_full().into_any_element();
        };
        let picture_lost = self.picture_lost(window);
        if self.pages.get(&id).is_some_and(|page| page.keys.begin_frame(window)) || picture_lost {
            // The focused row scrolled out of the list: focus goes to the thread, so keys still reach it.
            window.focus(&self.focus, cx);
        }
        // Focus in a waiting card makes it the target; the Needs you panel keeps the one it answered last; focus
        // anywhere else gives the target back to the newest card.
        let dock_holds = self.dock_focus.contains_focused(window, cx);
        if let Some(page) = self.pages.get_mut(&id) {
            let held = page.keys.focused_card(window, cx);
            if held.is_some() && page.cards.target != held {
                page.cards.target = held;
            } else if held.is_none() && !dock_holds && page.cards.target.is_some() {
                page.cards.target = None;
            }
        }
        if self.pages.get(&id).is_some_and(|page| page.keys.take_changed()) {
            // A card came or went: the cards draw once more, so the chip shows on the target.
            cx.notify();
        }
        self.tend_kept(window, cx);
        self.sync_walk_tabs(&id, cx);
        self.sync_web_walks(&id, window, cx);
        self.sync_page_tabs(&id, window, cx);
        self.sync_browsers(&id, window, cx);
        self.sync_artifacts(&id, window, cx);
        self.sync_for_you(&id, window, cx);
        self.sync_tokens_link(&id, window, cx);
        self.sync_graphs(&id, graph_card::Place::Thread, cx);
        self.sync_questions(&id, window, cx);
        self.tend_parts(&id, window, cx);
        self.follow_reading(cx);
        let look = cx.look();
        // Aa moved how the thread reads (or Fleet's look arrived, or refused a change): measure every list again.
        let drawn = self.composer.quick.thread();
        if self.composer.thread_drawn != Some(drawn) {
            self.composer.thread_drawn = Some(drawn);
            self.pages.values().for_each(|page| page.list.remeasure());
        }
        // The column follows the width the thread was last drawn at; a change draws once more at the new one.
        let region = head::drawn(window, cx, Role::Region, "Thread");
        let pane = region.map(|bounds| bounds.size.width);
        if pane.is_some() && pane != self.pane {
            self.pane = pane;
            self.pages.values().for_each(|page| page.list.remeasure());
            window.request_animation_frame();
        }
        // A pinned sketch is cut to the thread's height, so a change of it measures the thread again.
        // The region's own height, not the list's: the call chip's room is padding inside the region, and a room that shrank
        // with the chip would cut the pin again, measure the list, and so show or hide the chip, every frame.
        let room = region.map(|bounds| bounds.size.height - look.length(token::SPACE_4)).filter(|room| *room > gpui::px(0.));
        if room.is_some() && room != self.pane_height {
            self.pane_height = room;
            if self.thread(&id, cx).is_some_and(|held| held.head.sketch.is_some()) {
                self.pages.values().for_each(|page| page.list.remeasure());
                window.request_animation_frame();
            }
        }
        let loaded = self.thread(&id, cx).is_some() && self.pages.get(&id).is_some_and(|page| page.version.is_some());
        // A refused read was said in a toast: the shapes stop, and the thread draws once a read is answered.
        let refused = !loaded
            && match &self.fleet {
                Some(fleet) => fleet.read(cx).thread_refused(&id),
                None => crate::mock::thread_refused(&id).is_some(),
            };
        // A Mac that cannot be reached gives no thread: one quiet line says so, never an error.
        let unreachable = refused.then(|| crate::pairing::unreachable_line_of(self.list.read(cx).record(&id).and_then(|job| job.mac.as_deref()), cx)).flatten();
        let body = if let Some((said, tip)) = unreachable {
            crate::pairing::quiet_line(&look, said, tip)
        } else if refused {
            div().size_full().into_any_element()
        } else if loaded {
            let state = self.pages[&id].list.clone();
            labelled(
                self.fork_hooks(div().id("thread"), cx)
                    .key_context("thread_scroll")
                    .track_focus(&self.focus)
                    .on_mouse_down(gpui::MouseButton::Left, cx.listener(|this, _, window, cx| {
                        if !this.focus.contains_focused(window, cx) {
                            window.focus(&this.focus, cx);
                        }
                    }))
                    .on_action(cx.listener(Self::on_page_up))
                    .on_action(cx.listener(Self::on_page_down))
                    .on_action(cx.listener(Self::on_to_start))
                    .on_action(cx.listener(Self::on_to_end))
                    .size_full()
                    .pt(look.length(token::SPACE_4))
                    .pb(self.chip_room(&id, cx))
                    // Kept on both sides, so the cards stay clear of the bars and on the composer's centre.
                    .when_some(self.rail_width(&id, cx), |thread, rail| thread.px(rail))
                    .focus_visible(|style| style.border_1().border_color(look.color(token::ACCENT)))
                    .child(list(state, cx.processor(|this, ix: usize, window, cx| this.thread_row(ix, window, cx))).size_full())
                    .child(fade(&look, true))
                    .child(fade(&look, false)),
                Role::Region,
                "Thread",
            )
            .into_any_element()
        } else {
            self.render_skeleton(look)
        };
        // The thread draws where its tab is in front; a closed Thread tab leaves its pane empty under the strip, as Electron's does.
        let thread_body = self.thread_open().then(|| {
            let origin = self.render_origin(&id, window, cx);
            let find = self.render_find(&id, cx);
            let dock = (!self.closed(&id, cx)).then(|| self.render_dock(&id, window, cx));
            let jobs_below = self.render_map_pin(&id, cx);
            div()
                .size_full()
                .flex()
                .flex_col()
                .children(jobs_below)
                .children(origin)
                .children(find)
                .child(div().relative().flex_1().min_h_0().child(body).children(self.render_scrim(&id, cx)).children(self.render_foot(&id, cx)).children(self.render_choose(&id, cx)).children(self.render_thread_rail(&id, cx)))
                .children(self.render_bands(&id, cx))
                .children(dock)
                .into_any_element()
        });
        // What he opened over the Job: menus, sheets and dialogs, laid over the pane that holds the thread.
        let mut popups: Vec<AnyElement> = self.head_popups();
        popups.extend(self.tabs_menu.as_ref().map(|open| open.menu.clone().into_any_element()));
        popups.extend(self.pop.as_ref().map(|pop| pop.menu.clone().into_any_element()));
        popups.extend(self.render_confirm(window, cx).map(IntoElement::into_any_element));
        popups.extend(self.render_editor(window, cx).map(IntoElement::into_any_element));
        popups.extend(self.render_teach(false, cx).map(IntoElement::into_any_element));
        popups.extend(self.render_review(&id, window, cx).map(IntoElement::into_any_element));
        popups.extend(self.render_report(window, cx).map(IntoElement::into_any_element));
        popups.extend(self.render_judge_sheet(&id, window, cx));
        popups.extend(self.render_sketch());
        popups.extend(self.render_picture(window, cx).map(IntoElement::into_any_element));
        popups.extend(self.render_sketch_reading(window, cx).map(IntoElement::into_any_element));
        let panes = self.render_panes(&id, thread_body, popups, window, cx);
        // The time from the press that opened the Job to this frame's paint, once per switch.
        let timing = self.switched.take();
        div()
            .size_full()
            .flex()
            .flex_col()
            .relative()
            .child(panes)
            .child(canvas(
                |_, _, _| (),
                move |_, _, _, _| {
                    if let Some(started) = timing {
                        Note::info("a Job's view was drawn after a switch").field("micros", started.elapsed().as_micros() as i64).emit();
                    }
                },
            ))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thread(wire_items: &str, head: &str) -> (ThreadHead, Vec<ThreadItem>) {
        let wire = format!(r#"{{"session_id":"j","head":{head},"items":[{wire_items}]}}"#);
        let read = ipc::decode::<ipc::JobThread>("thread", wire.as_bytes()).expect("a thread");
        (read.head, read.items)
    }

    const TRAIL: &str = r#""trail":{"started":"2026-11-09T09:00:00Z"}"#;

    fn you(id: &str, text: &str) -> String {
        format!(r#"{{"kind":"row","row":{{"kind":"message","id":"{id}","at":"2026-11-09T10:00:00Z","from":{{"kind":"you"}},"text":"{text}"}}}}"#)
    }

    #[test]
    fn what_stands_over_the_thread_is_drawn_after_its_items_in_electrons_order() {
        let head = format!(r#"{{{TRAIL},"plan":{{"id":"plan:v2","version":2,"state":"waiting"}}}}"#);
        let (head, items) = thread(&you("a", "hi"), &head);
        let pending = [Pending { key: 1, text: "x".into(), seen: 0, tags: Vec::new(), body: None, failed: false, about: None }];
        let extras = extras_of(&head, &items, &pending, true, false, false);
        assert_eq!(extras, [Extra::Plan(PlanCardState::Waiting), Extra::Pending(0), Extra::Working]);
    }

    #[test]
    fn a_live_run_stands_under_a_card_that_waits_on_him_and_in_place_otherwise() {
        let calls = r#"{"kind":"calls","id":"t1","names":["Bash"],"rows":[{"kind":"tool","id":"t1","at":"2026-11-09T10:00:00Z","text":"Bash ls"}]}"#;
        let waiting = format!(r#"{{{TRAIL},"plan":{{"id":"plan:v2","version":2,"state":"waiting"}}}}"#);
        let (head, items) = thread(calls, &waiting);
        let extras = extras_of(&head, &items, &[], true, false, false);
        assert_eq!(extras, [Extra::Plan(PlanCardState::Waiting), Extra::Live]);
        // His unsent words are newer than the run, so they stand after it.
        let pending = [Pending { key: 1, text: "x".into(), seen: 0, tags: Vec::new(), body: None, failed: false, about: None }];
        assert_eq!(extras_of(&head, &items, &pending, true, false, false), [Extra::Plan(PlanCardState::Waiting), Extra::Live, Extra::Pending(0)]);
        // A run that is over, a plan put aside and a thread ending on his words keep the run where it was.
        assert_eq!(extras_of(&head, &items, &[], false, false, false), [Extra::Plan(PlanCardState::Waiting)]);
        let aside = format!(r#"{{{TRAIL},"plan":{{"id":"plan:v2","version":2,"state":"set_aside"}}}}"#);
        let (head, items) = thread(calls, &aside);
        assert_eq!(extras_of(&head, &items, &[], true, false, false), [Extra::Plan(PlanCardState::SetAside)]);
        let (head, items) = thread(&you("a", "hi"), &waiting);
        assert_eq!(extras_of(&head, &items, &[], true, false, false), [Extra::Plan(PlanCardState::Waiting), Extra::Working]);
    }

    #[test]
    fn an_approved_plan_is_an_item_and_not_an_extra() {
        let head = format!(r#"{{{TRAIL},"plan":{{"id":"plan:v1","version":1,"state":"approved"}}}}"#);
        let (head, items) = thread("", &head);
        assert!(extras_of(&head, &items, &[], false, false, false).is_empty());
    }

    #[test]
    fn a_working_thread_that_ends_in_calls_draws_its_live_list_and_no_working_line() {
        let calls = r#"{"kind":"calls","id":"t1","names":["Bash"],"rows":[{"kind":"tool","id":"t1","at":"2026-11-09T10:00:00Z","text":"Bash ls"}]}"#;
        let (head, items) = thread(calls, &format!("{{{TRAIL}}}"));
        assert!(extras_of(&head, &items, &[], true, false, false).is_empty());
        let (head, items) = thread(&you("a", "hi"), &format!("{{{TRAIL}}}"));
        assert_eq!(extras_of(&head, &items, &[], true, false, false), [Extra::Working]);
    }

    #[test]
    fn the_persons_words_are_taken_once_fleets_row_for_them_is_there() {
        let (_, items) = thread(&format!("{},{}", you("a", "go on"), you("b", "other")), &format!("{{{TRAIL}}}"));
        assert_eq!(echoed(&items, "go on"), 1);
        assert_eq!(echoed(&items, "nope"), 0);
    }

    #[test]
    fn saved_words_stand_over_a_message_until_fleets_row_reads_them() {
        let (_, items) = thread(&format!("{},{}", you("a", "first try"), you("b", "other")), &format!("{{{TRAIL}}}"));
        assert!(!edit_read(&items, "a", "second try"), "Fleet's row still reads the old words");
        assert!(edit_read(&items, "a", "first try"));
        assert!(!edit_read(&items, "c", "first try"), "a row not in the thread reads nothing");
    }
}

/// The thread's age of a time, which the Operator's page flips to as the thread does.
pub(crate) use rows::age;
pub(crate) use page_tab::page_in_front;
pub(crate) use bar::plain_of;
