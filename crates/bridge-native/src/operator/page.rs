//! The page's state and acts: the card in front, the cards queued behind it in Next up, the talk about a card, and what the
//! Operator is allowed to do unasked. Every press answers at once: the page moves first and takes Fleet's page when it
//! comes. A refusal puts the card back and says why on it.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

use gpui::{App, AppContext as _, Bounds, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable as _, Pixels, ScrollHandle, SharedString, Subscription, Task, Window};
use ipc::operator_board::{DispatchWay, OperatorDispatched};
use ipc::operator_talk::TalkToOperator;
use ipc::operator_page::{OperatorAnswer, OperatorAnswerPress, OperatorAnswered, OperatorPage, OperatorThen, OperatorTurnItem};
use ipc::{OperatorActs, ParkedIdea, SessionId, WaitingAct};

use super::face;
use super::parked::{ParkedAsked, ParkedIdeas};
use super::scenes::{self, MockFleet};
use super::wire::{Failed, Wire};
use crate::dropdown::{Dropdown, Entry, Picked, Row};
use crate::fleet::FleetConnection;
use crate::keymap::Act;
use crate::log::Note;
use crate::look::ActiveLook as _;

/// What the page asks of the window around it: a place it does not draw.
#[derive(Clone, Debug, PartialEq)]
pub enum Opened {
    /// The act of an item Fleet cannot do itself, such as a walk to open or a pull request, from the
    /// Job that holds it.
    Act(WaitingAct, Option<SessionId>),
    /// A Job, from a row of the feed.
    Job(SessionId),
    /// A plan, sketch, page or draft a Job holds, from its card: the Review panel opens over the page with it chosen, the
    /// Operator's reading and pick beside it.
    Review(ipc::ItemRef, Option<(SharedString, Option<SharedString>)>),
}

/// Items that joined the queue since the page was last read, oldest first: what raises a toast. Jobs
/// screens own toasts (`banner.rs`, `notify.rs`) and subscribe to this on [`super::live`].
#[derive(Clone, Debug, PartialEq)]
pub struct Arrived(pub Vec<OperatorTurnItem>);

impl EventEmitter<Opened> for OperatorPageView {}
impl EventEmitter<Arrived> for OperatorPageView {}

/// A talk about a card: his words with its tag, and the cards the Operator raises about it, in the talk under the card.
#[derive(Clone, Debug, PartialEq)]
pub struct Talk {
    /// The card's id.
    pub about: String,
    /// The card's title, for the tag in the box and the talk's About row.
    pub title: SharedString,
}

/// Where each press that opens a menu was drawn, by name.
pub(super) type Bounded = Rc<RefCell<HashMap<&'static str, Bounds<Pixels>>>>;

pub struct OperatorPageView {
    pub(super) wire: Wire,
    /// Fleet's page, with this sitting's presses already on it. `None` until it is read: a skeleton.
    pub(super) page: Option<OperatorPage>,
    /// The card in front, by id: where he brought one from Next up, else the first.
    pub(super) open: Option<String>,
    /// The cards settled here, which stay out of the queue though Fleet keeps one whose act it left to him to open.
    pub(super) settled: BTreeSet<String>,
    /// The cards whose press is in flight.
    pub(super) pending: BTreeSet<String>,
    /// A press Fleet refused, on that card, with why.
    pub(super) refused: Option<(String, SharedString)>,
    /// The Jobs' titles, by id, which a card's chips read.
    pub(super) titles: HashMap<String, String>,
    pub(super) talk: Option<Talk>,
    /// The ideas the Operator kept for later: Next up lists them after the cards.
    pub(super) parked: Entity<ParkedIdeas>,
    /// The kept idea brought to the front from Next up, by id, drawn as a card in place of the Operator's own.
    pub(super) idea_front: Option<String>,
    /// The card in the feed's working entries brought to the front to be read, by id: it is picked, so it takes no press.
    pub(super) working_front: Option<String>,
    parked_reading: bool,
    /// The Operator's own session as Fleet holds it, which the status card reads. `None` is a session not started.
    pub(super) session: Option<ipc::SessionRecord>,
    /// Restart is in flight: the switch goes off and on again, and the card reads Starting until it is done.
    pub(super) restarting: bool,
    /// The session that was running when Restart was pressed.
    restart_from: Option<SessionId>,
    /// Why Fleet refused the switch that restarts the Operator.
    pub(super) restart_refused: Option<SharedString>,
    pub focus: FocusHandle,
    /// Every time on the page read as its age, with the clock in its tooltip; a press on one flips them together, as the thread's do.
    pub(super) aged: bool,
    /// The clock the page reads its times against: the walk's 13:05, else this Mac's.
    pub(super) clock_now: Option<chrono::DateTime<chrono::Local>>,
    /// Switch on or Switch off pressed, and Fleet has not answered; or why it refused.
    pub(super) switching: bool,
    /// The press in flight is Switch off.
    pub(super) switching_off: bool,
    pub(super) switch_refused: Option<SharedString>,
    pub(super) switch_off_refused: Option<SharedString>,
    /// A Mac waiting to pair whose Confirm or Decline is in flight, by its call's key.
    pub(super) pairing_pending: BTreeSet<String>,
    /// What the Gateway refused on a Mac waiting to pair, by its call's key, with its sentence.
    pub(super) pairing_refused: Option<(String, SharedString)>,
    /// The Mac waiting to pair whose card a banner brought to the front.
    pub(super) pairing_front: Option<String>,
    /// The front pairing card's Confirm, where a banner's press puts the keys.
    pub(super) pairing_focus: FocusHandle,
    /// The front card waits to be scrolled to and given the keys at the next frame.
    pub(super) pairing_reveal: bool,
    pub(super) main_scroll: ScrollHandle,
    /// The Operator's thread and box under the card, drawn by the Job view this frame for the column to take.
    pub(super) thread_drawn: RefCell<Option<gpui::AnyElement>>,
    /// The talk has overflowed its space: the card in front folds to one line from then on.
    pub(super) talk_long: Rc<Cell<bool>>,
    /// How tall the talk's rows are together, as last drawn.
    pub(super) talk_tall: Rc<Cell<gpui::Pixels>>,
    /// He opened the folded card. It folds again when the talk grows or he sends.
    pub(super) unfolded: bool,
    /// The cards that would have taken the front while it was folded or the talk in use, oldest first: the new-card strip.
    pub(super) fresh: Vec<String>,
    /// The page's first tab stop, its first pill: where Tab goes from the page itself.
    pub(super) first_stop: FocusHandle,
    /// The open card's Snooze, so a test can put the keys on a press.
    pub(super) later_focus: FocusHandle,
    /// The option rows' focus handles, by card and place: a row lifts while it has the keys.
    pub(super) option_focus: RefCell<HashMap<String, FocusHandle>>,
    /// The Ready to try card in front, drawn from the Job view this frame for the card's body to take.
    pub(super) ready_drawn: RefCell<Option<gpui::AnyElement>>,
    /// Where each press that opens a menu was drawn, by name, so the menu opens under it.
    pub(super) drawn: Bounded,
    /// Snooze's menu of when the card comes back, while it is open.
    pub(super) later_menu: Option<(Entity<Dropdown>, [Subscription; 2])>,
    /// The menu of what the Operator may do unasked, while it is open.
    pub(super) acts_menu: Option<(Entity<Dropdown>, [Subscription; 2])>,
    /// Fleet's sentence where it refused the last change of that value.
    pub(super) acts_refused: Option<SharedString>,
    /// Next up, the cards queued behind the one in front and the kept ideas, while it is open.
    pub(super) next_open: bool,
    /// Next up's head, where the keys come back to when it folds.
    pub(super) next_head: FocusHandle,
    /// Next up's first row, where the keys go when it opens.
    pub(super) next_first: FocusHandle,
    /// Everything Next up draws, so the page can tell the keys are inside it.
    pub(super) next_group: FocusHandle,
    /// A host screen draws the page's chrome: it draws as the right side of that screen, with its own header row, the card and
    /// the talk in one centred column, and no padding or ground of its own.
    pub(super) embedded: bool,
    /// Whether the side column (Next up and the feed) was drawn last frame, so a pane that turns out narrower than the first
    /// guess folds it at once.
    pub(super) side_drawn: Rc<Cell<bool>>,
    /// The project the walk's window shows, standing for the title bar's scope, which the walk has none of: `Some(None)` is All.
    pub(super) walk_scope: Option<Option<String>>,
    /// The turn ids already seen, so a new one is told once. `None` before the first read.
    seen: Option<BTreeSet<String>>,
    read_at: u64,
    reading: bool,
    subs: Vec<Subscription>,
}

impl OperatorPageView {
    fn new(wire: Wire, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut subs = Vec::new();
        // Whenever the window gains focus or is shown: Fleet keeps when he was last in front.
        subs.push(cx.observe_window_activation(window, |this, window, cx| {
            if window.is_window_active() {
                this.in_front(cx);
            }
        }));
        let parked = cx.new(|_| ParkedIdeas::new());
        subs.push(cx.subscribe(&parked, |this, _, asked: &ParkedAsked, cx| this.idea_asked(asked, cx)));
        OperatorPageView {
            wire,
            page: None,
            open: None,
            settled: BTreeSet::new(),
            pending: BTreeSet::new(),
            refused: None,
            titles: HashMap::new(),
            talk: None,
            parked,
            idea_front: None,
            working_front: None,
            parked_reading: false,
            session: None,
            restarting: false,
            restart_from: None,
            restart_refused: None,
            focus: cx.focus_handle(),
            aged: true,
            clock_now: None,
            switching: false,
            switching_off: false,
            switch_refused: None,
            switch_off_refused: None,
            pairing_pending: BTreeSet::new(),
            pairing_refused: None,
            pairing_front: None,
            pairing_focus: cx.focus_handle(),
            pairing_reveal: false,
            main_scroll: ScrollHandle::new(),
            thread_drawn: RefCell::new(None),
            talk_long: Rc::new(Cell::new(false)),
            talk_tall: Rc::new(Cell::new(gpui::px(0.))),
            unfolded: false,
            fresh: Vec::new(),
            first_stop: cx.focus_handle(),
            later_focus: cx.focus_handle(),
            option_focus: RefCell::new(HashMap::new()),
            ready_drawn: RefCell::new(None),
            drawn: Default::default(),
            later_menu: None,
            acts_menu: None,
            acts_refused: None,
            next_open: false,
            next_head: cx.focus_handle(),
            next_first: cx.focus_handle(),
            next_group: cx.focus_handle(),
            embedded: false,
            side_drawn: Rc::new(Cell::new(true)),
            walk_scope: None,
            seen: None,
            read_at: 0,
            reading: false,
            subs,
        }
    }

    /// The page as the right side of a host screen: the host draws the title and the chrome around it.
    pub fn embedded(mut self) -> Self {
        self.embedded = true;
        self
    }

    #[cfg(test)]
    pub(super) fn is_embedded(&self) -> bool {
        self.embedded
    }

    /// The caret goes to the box under the card: the Cockpit's ⌘J with no Job open.
    pub fn focus_box(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        crate::job_view::operator_focus(window, cx);
    }

    /// Where the host turns embedding on or off after the page is built.
    pub fn set_embedded(&mut self, embedded: bool, cx: &mut Context<Self>) {
        if self.embedded != embedded {
            self.embedded = embedded;
            cx.notify();
        }
    }

    /// The page on the owner's Fleet: read when the port is known, and again on each `operator.page_changed`.
    pub fn live(fleet: &Entity<FleetConnection>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut this = Self::new(Wire::Live(fleet.clone()), window, cx);
        this.session = super::status::session_of(&fleet.read(cx).held().jobs).cloned();
        this.subs.push(cx.observe(fleet, |this, fleet, cx| {
            let held = fleet.read(cx).held();
            // A Mac confirmed or declined stays pressed until Fleet's calls drop it.
            let waiting: Vec<String> = held.calls.iter().flat_map(|calls| calls.calls.iter()).filter(|call| call.kind == ipc::StandingCallKind::MacPairing).map(|call| call.key.clone()).collect();
            this.pairing_pending.retain(|key| waiting.contains(key));
            let moved = held.operator_page_moved;
            let ready = held.port().is_some();
            let session = super::status::session_of(&held.jobs).cloned();
            if session != this.session {
                // A restart is done once the session is a new one.
                if this.restarting && session.as_ref().is_some_and(|new| this.restart_from.as_ref() != Some(&new.id)) {
                    this.restarting = false;
                }
                this.session = session;
                cx.notify();
            }
            if ready && (moved != this.read_at || (this.page.is_none() && !this.reading)) {
                this.read_at = moved;
                this.read(cx);
            }
            if ready && !this.parked.read(cx).is_read() && !this.parked_reading {
                this.read_parked(cx);
            }
        }));
        // An idea kept for later is on the list as the Operator says it was kept.
        this.subs.push(cx.subscribe(fleet, |this, _, done: &crate::fleet::Dispatched, cx| {
            if done.0.iter().any(|one| one.way == DispatchWay::Parked) {
                this.read_parked(cx);
            }
        }));
        if window.is_window_active() {
            this.in_front(cx);
        }
        this.read(cx);
        this
    }

    /// The page on the walk's Fleet, at 13:05 as the sketch drew it.
    pub fn mock(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut this = Self::new(Wire::Mock(Box::new(MockFleet::new())), window, cx);
        this.clock_now = Some(scenes::now());
        this.titles = scenes::titles();
        this.session = this.mock_fleet().and_then(|mock| mock.session.clone());
        this.read(cx);
        this.read_parked(cx);
        this
    }

    pub fn mock_fleet(&mut self) -> Option<&mut MockFleet> {
        match &mut self.wire {
            Wire::Mock(mock) => Some(mock),
            Wire::Live(_) => None,
        }
    }

    /// The owner's Fleet, where the page reads from it; `None` on the walk's.
    pub fn fleet(&self) -> Option<&Entity<FleetConnection>> {
        match &self.wire {
            Wire::Live(fleet) => Some(fleet),
            Wire::Mock(_) => None,
        }
    }

    /// Whether Fleet's page has been read once: before it, the queue is not known to be empty.
    pub fn is_read(&self) -> bool {
        self.page.is_some()
    }

    /// Everything Fleet queues: the card in front, then the cards waiting, and the cards raised in a talk.
    pub fn items(&self) -> &[OperatorTurnItem] {
        self.page.as_ref().map_or(&[], |page| page.turn.as_slice())
    }

    /// A card the Operator raised in the talk now open: it carries on from the card he is talking about.
    pub(super) fn is_talk_card(&self, turn: &OperatorTurnItem) -> bool {
        let (Some(talk), Some(card)) = (&self.talk, &turn.card) else { return false };
        card.talk_of.as_deref() == Some(talk.about.as_str())
    }

    /// The cards in line, the talk's own left out.
    pub(super) fn queue(&self) -> Vec<&OperatorTurnItem> {
        self.items().iter().filter(|turn| !self.is_talk_card(turn)).collect()
    }

    /// The card in front: the one he brought there, else the first in line.
    pub fn open_item(&self) -> Option<&OperatorTurnItem> {
        let queue = self.queue();
        // A card waiting in the new-card strip is not in front until he shows it.
        self.open.as_deref().and_then(|open| queue.iter().copied().find(|turn| turn.id == open)).or_else(|| queue.iter().copied().find(|turn| !self.fresh.contains(&turn.id)))
    }

    /// The cards waiting behind the one in front, in the order Fleet queues them.
    pub fn waiting(&self) -> Vec<&OperatorTurnItem> {
        let front = self.open_item().map(|turn| turn.id.clone());
        self.queue().into_iter().filter(|turn| Some(&turn.id) != front.as_ref()).collect()
    }

    /// The cards the Operator raised in the talk, oldest first.
    pub(super) fn talk_cards(&self) -> Vec<&OperatorTurnItem> {
        self.items().iter().filter(|turn| self.is_talk_card(turn)).collect()
    }

    /// The card the keys act on: the newest the Operator raised in the talk, else the one in front.
    pub fn target(&self) -> Option<&OperatorTurnItem> {
        self.talk_cards().last().copied().or_else(|| self.open_item())
    }

    /// The Job whose Ready to try is the card in front, drawn whole with its own answers: the window opens that Job in the Job
    /// view without a pick, which holds the card's state.
    pub fn ready_in_front(&self) -> Option<SessionId> {
        if self.idea_front.is_some() || self.working_front.is_some() {
            return None;
        }
        self.open_item().filter(|turn| face::answers_on_card(turn)).and_then(|turn| turn.session_id.clone())
    }

    /// A Job's title, as the card's chip says it.
    pub(super) fn title_of_job(&self, id: &SessionId) -> SharedString {
        self.titles.get(id.as_str()).cloned().map_or_else(|| id.as_str().to_string().into(), SharedString::from)
    }

    // -- whose Operator ----------------------------------------------------------------------------

    /// The project the window shows, by Fleet's id: none on All, or on one repository in no project.
    pub fn window_project(&self, cx: &App) -> Option<String> {
        match &self.walk_scope {
            Some(scoped) => scoped.clone(),
            None => crate::dispatch::screen::scope(cx).and_then(|(id, _)| id).map(|id| id.to_string()),
        }
    }

    fn operators(&self) -> &[ipc::ProjectOperatorSettings] {
        self.page.as_ref().map_or(&[], |page| page.operators.as_slice())
    }

    /// The Operator his words go to: the project's where the window shows one, the only one where there is one. On All with
    /// several, Fleet decides whose hears them, so none.
    pub(super) fn talking_to(&self, cx: &App) -> Option<&ipc::ProjectOperatorSettings> {
        let operators = self.operators();
        match self.window_project(cx) {
            Some(project) => operators.iter().find(|one| one.project == project),
            None => (operators.len() == 1).then(|| operators.first()).flatten(),
        }
    }

    /// The Operator whose thread the page draws: the one his words go to, else on All the one Fleet heard from last, else the
    /// first with a session running.
    pub(super) fn thread_of(&self, cx: &App) -> Option<&ipc::ProjectOperatorSettings> {
        if let Some(one) = self.talking_to(cx) {
            return Some(one);
        }
        if self.window_project(cx).is_some() {
            return None;
        }
        let operators = self.operators();
        let heard = self.session.as_ref().map(|record| &record.id);
        operators.iter().find(|one| one.session_id.is_some() && one.session_id.as_ref() == heard).or_else(|| operators.iter().find(|one| one.session_id.is_some()))
    }

    /// Whose a card, a feed line or a toast is, from the tag Fleet put on it, with its project named as the page has it.
    pub(crate) fn who_of(&self, tag: Option<&ipc::OperatorTag>, look: &crate::look::Look) -> Option<super::hue::Who> {
        let tag = tag?;
        let name = self.operators().iter().find(|one| one.project == tag.project).map(|one| one.project_name.as_str());
        Some(super::hue::Who::of_tag(tag, name, look))
    }

    /// The Operator his words go to, drawn: its name and hue.
    pub(super) fn who_talked_to(&self, look: &crate::look::Look, cx: &App) -> Option<super::hue::Who> {
        self.talking_to(cx).map(|one| super::hue::Who::of_settings(one, look))
    }

    /// A request's follow-up runs to its end however the page moves on: each holds the page weakly.
    fn track(&mut self, task: Task<()>) {
        task.detach();
    }

    // -- reading -----------------------------------------------------------------------------------

    pub fn read(&mut self, cx: &mut Context<Self>) {
        self.reading = true;
        let task = self.wire.page(cx);
        let task = cx.spawn(async move |this, cx| {
            let read = task.await;
            let _ = this.update(cx, |this, cx| {
                this.reading = false;
                match read {
                    Ok(page) => this.set_page(page, cx),
                    Err(why) => Note::warn("the Operator's page could not be read").field("why", why).emit(),
                }
            });
        });
        self.track(task);
    }

    /// The cards waiting on him as Fleet's page last said them, for the Project place's Needs you block.
    pub fn turn(&self) -> &[OperatorTurnItem] {
        self.page.as_ref().map_or(&[], |page| page.turn.as_slice())
    }

    /// Fleet's page replaces the one held. The card in front stays where it is still there, and a card not seen before
    /// is told once. A card he settled here stays out of the queue, though Fleet keeps one whose act it left to him
    /// to open until he does it.
    pub fn set_page(&mut self, mut page: OperatorPage, cx: &mut Context<Self>) {
        // While the card is folded or the talk in use, a card that would take the front waits in the strip instead.
        let holds = self.page.is_some() && self.holds_front(cx);
        let was_front = self.open_item().map(|turn| turn.id.clone());
        // A card whose press is in flight stays in the feed's working entries, though Fleet's page may be older than the press.
        let local: Vec<OperatorTurnItem> = self
            .page
            .as_ref()
            .map(|old| old.working.iter().filter(|held| self.pending.contains(&held.id) && !page.working.iter().any(|one| one.id == held.id)).cloned().collect())
            .unwrap_or_default();
        page.working.splice(0..0, local);
        let was_back: BTreeSet<String> = self.page.as_ref().map(|old| old.turn.iter().filter(|turn| face::returned(turn)).map(|turn| turn.id.clone()).collect()).unwrap_or_default();
        let came_back = page.turn.iter().find(|turn| face::returned(turn) && !was_back.contains(&turn.id) && !self.settled.contains(&turn.id)).map(|turn| turn.id.clone());
        let ids: BTreeSet<String> = page.turn.iter().map(|turn| turn.id.clone()).collect();
        let mut new_ids: Vec<String> = Vec::new();
        if let Some(seen) = &self.seen {
            let new: Vec<OperatorTurnItem> = page.turn.iter().filter(|turn| !seen.contains(&turn.id)).cloned().collect();
            new_ids = new.iter().map(|turn| turn.id.clone()).collect();
            if !new.is_empty() {
                cx.emit(Arrived(new));
            }
        }
        self.seen = Some(ids);
        page.turn.retain(|turn| !self.settled.contains(&turn.id));
        let ids: BTreeSet<String> = page.turn.iter().map(|turn| turn.id.clone()).collect();
        self.settled.retain(|id| ids.contains(id) || self.pending.contains(id));
        self.page = Some(page);
        // A talk lasts until its card is settled or put back.
        if self.talk.as_ref().is_some_and(|talk| !ids.contains(&talk.about)) {
            self.talk = None;
        }
        let queued: Vec<String> = self.queue().iter().map(|turn| turn.id.clone()).collect();
        self.fresh.retain(|id| queued.contains(id));
        if holds {
            // What would have come in front: a card that came back, or the first new one where nothing was in front.
            let would = came_back.clone().or_else(|| was_front.is_none().then(|| queued.iter().find(|id| new_ids.contains(id)).cloned()).flatten());
            if let Some(id) = would.filter(|id| !self.fresh.contains(id) && Some(id) != was_front.as_ref()) {
                self.fresh.push(id);
            }
        }
        let keep = self.open.as_ref().filter(|open| queued.contains(open)).cloned();
        self.open = keep.or_else(|| queued.iter().find(|id| !self.fresh.contains(id)).cloned());
        // A card that came back stands ahead of the rest, and what went wrong needs his eyes: it takes the front, unless the
        // card there is folded or the talk in use, where it waits in the strip.
        if let Some(id) = came_back.filter(|_| !holds) {
            self.open = Some(id);
            self.idea_front = None;
            self.working_front = None;
            self.main_scroll.set_offset(gpui::Point::default());
        }
        let working = self.page.as_ref().map_or(&[][..], |page| page.working.as_slice());
        self.working_front = self.working_front.take().filter(|id| working.iter().any(|one| one.id == *id));
        cx.notify();
    }

    // -- the keys and presses ----------------------------------------------------------------------

    pub fn on_act(&mut self, act: &Act, window: &mut Window, cx: &mut Context<Self>) {
        // ⌥M puts the caret in the box from anywhere on the page, as it does in a Job's view.
        if act.is("message_job") {
            return crate::job_view::operator_focus(window, cx);
        }
        // ⌘Enter is Show where the new-card strip stands and the box holds no words to send.
        if act.is("send_message") && !self.fresh.is_empty() && crate::job_view::operator_words(cx).trim().is_empty() {
            return self.show_fresh(window, cx);
        }
        // The box takes its own acts, as a Job's does: every other one goes on.
        if crate::job_view::operator_has_keys(window, cx) {
            return cx.propagate();
        }
        // Inside Next up the arrows, j, k, Enter and Esc are its own: they go on to its rows.
        if self.next_open && self.next_group.contains_focused(window, cx) {
            return cx.propagate();
        }
        // Esc puts the Operator's own card back where a kept idea, or a card he picked, is in front.
        if act.is("close") && (self.idea_front.take().is_some() || self.working_front.take().is_some()) {
            cx.notify();
            return;
        }
        // A stopped Operator stands in front of the queued card: its keys wait until it is back.
        if self.stopped_in_front() && matches!(act.id, "call_yes" | "call_send" | "call_snooze" | "call_ask" | "call_pick") {
            return;
        }
        match act.id {
            // The registry's slots are j, k, ↓, ↑: even slots go down. They go through the cards waiting.
            "call_move_focus" => self.step(if act.slot % 2 == 0 { 1 } else { -1 }, cx),
            "call_yes" => self.answer(OperatorAnswer::Yes, window, cx),
            "call_send" => self.enter(window, cx),
            "call_snooze" => self.open_later(true, window, cx),
            // `/` is Discuss, which the registry knows as Ask the Operator.
            "call_ask" => self.discuss(window, cx),
            "call_pick" => {
                let digit = act.digit.unwrap_or(0) as usize;
                if !self.ready_key(digit, window, cx) {
                    self.digit(digit, cx);
                }
            }
            _ => cx.propagate(),
        }
    }

    /// 1, 2 and 3 on a Job's build to try in front answer it on the Job's own card, as on the Job's thread. Whether they did.
    fn ready_key(&mut self, digit: usize, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.idea_front.is_some() || self.working_front.is_some() {
            return false;
        }
        let Some(turn) = self.target().filter(|turn| face::answers_on_card(turn)) else { return false };
        let (Some(job), item) = (turn.session_id.clone(), turn.item.id.clone()) else { return false };
        crate::job_view::ready_key_on_page(job.as_str(), &item, &digit.to_string(), window, cx)
    }

    /// Enter where the page itself has the keys: the Operator's pick. A press with the keys, such as Later or a row, takes
    /// Enter itself and does what a click does: gpui runs the binding first, so it is handed on.
    fn enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.focus.is_focused(window) {
            self.answer(OperatorAnswer::Yes, window, cx);
        } else {
            cx.propagate();
        }
    }

    /// A press on a time: every time on the page reads the other way.
    pub fn flip_stamps(&mut self, cx: &mut Context<Self>) {
        self.aged = !self.aged;
        cx.notify();
    }

    /// Switch on, where the page says the Operator is off: the setting Electron's Permissions tab saves.
    /// The page reads on at once, and goes back with why if Fleet refuses. Saved, Fleet's
    /// `operator.page_changed` redraws it; the mock sends no event, so it is read in its place.
    pub fn switch_on(&mut self, cx: &mut Context<Self>) {
        self.set_switch(true, cx);
    }

    /// Switch off, from the page's head: the same setting the other way. The page reads off at once, and
    /// goes back on with why if Fleet refuses.
    pub fn switch_off(&mut self, cx: &mut Context<Self>) {
        self.set_switch(false, cx);
    }

    fn set_switch(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.switching {
            return;
        }
        self.switching = true;
        self.switching_off = !on;
        self.switch_refused = None;
        self.switch_off_refused = None;
        if let Some(page) = self.page.as_mut() {
            page.on = on;
        }
        cx.notify();
        let task = self.wire.switch(on, cx);
        let task = cx.spawn(async move |this, cx| {
            let saved = task.await;
            let _ = this.update(cx, |this, cx| {
                this.switching = false;
                match saved {
                    Ok(()) if !this.wire.is_live() => this.read(cx),
                    Ok(()) => cx.notify(),
                    Err(why) => {
                        if let Some(page) = this.page.as_mut() {
                            page.on = !on;
                        }
                        if on {
                            this.switch_refused = Some(why.into());
                        } else {
                            this.switch_off_refused = Some(why.into());
                        }
                        cx.notify();
                    }
                }
            });
        });
        self.track(task);
    }

    // -- the card in front and the cards waiting ---------------------------------------------------

    /// ↓ and ↑: the next or the previous card in line comes to the front.
    pub fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let queue: Vec<String> = self.queue().iter().map(|turn| turn.id.clone()).collect();
        if queue.is_empty() {
            return;
        }
        let at = self.open_item().and_then(|front| queue.iter().position(|id| *id == front.id)).unwrap_or(0) as isize;
        let to = (at + by).clamp(0, queue.len() as isize - 1) as usize;
        if to as isize != at {
            crate::ui_sounds::moved();
        }
        self.bring(&queue[to], cx);
    }

    /// A card comes to the front. A talk about the card that was there ends: its card is still waiting.
    pub fn bring(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.queue().iter().all(|turn| turn.id != id) {
            return;
        }
        if self.open.as_deref() != Some(id) {
            self.talk = None;
            crate::job_view::operator_untag(cx);
        }
        self.open = Some(id.to_string());
        self.fresh.retain(|one| one != id);
        self.idea_front = None;
        self.working_front = None;
        self.main_scroll.set_offset(gpui::Point::default());
        cx.notify();
    }

    /// Show, on the new-card strip, or ⌘Enter while it stands: the newest card comes in front, unfolded, and the strip goes.
    pub fn show_fresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.fresh.last().cloned() else { return };
        self.bring(&id, cx);
        self.fresh.clear();
        self.unfolded = true;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// The card he picked that the Operator is working on, where it is brought to the front to be read.
    pub(super) fn front_working(&self) -> Option<&OperatorTurnItem> {
        let id = self.working_front.as_deref()?;
        self.page.as_ref()?.working.iter().find(|turn| turn.id == id)
    }

    /// The cards he picked that the Operator has not settled, newest pick first.
    pub fn working(&self) -> &[OperatorTurnItem] {
        self.page.as_ref().map_or(&[], |page| page.working.as_slice())
    }

    /// A card from the feed's working entries comes to the front, read only: its pick and its steps with it. A talk about the
    /// card that was there ends: its card is still waiting. Esc puts that card back.
    pub fn bring_working(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.working().iter().all(|turn| turn.id != id) {
            return;
        }
        if self.talk.take().is_some() {
            crate::job_view::operator_untag(cx);
        }
        self.idea_front = None;
        self.working_front = Some(id.to_string());
        self.main_scroll.set_offset(gpui::Point::default());
        cx.notify();
    }

    /// The old name of a press on a card that is not the open one.
    pub fn open_id(&mut self, id: &str, cx: &mut Context<Self>) {
        self.bring(id, cx);
        // Come from its toast or banner, the card stands open over the talk until he acts on it.
        if self.open.as_deref() == Some(id) {
            self.unfolded = true;
        }
    }

    /// Next up opens, with the keys on its first row, or folds, with the keys back on its head.
    pub fn toggle_next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.next_open && self.next_count(cx) == 0 {
            return;
        }
        self.next_open = !self.next_open;
        if self.next_open {
            let keys = self.next_first.clone();
            window.defer(cx, move |window, cx| window.focus(&keys, cx));
        } else {
            window.focus(&self.next_head, cx);
        }
        cx.notify();
    }

    /// Esc inside Next up folds it.
    pub fn close_next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.next_open) {
            window.focus(&self.next_head, cx);
            cx.notify();
        }
    }

    /// The kept ideas, newest first.
    pub(super) fn ideas(&self, cx: &App) -> Vec<ParkedIdea> {
        self.parked.read(cx).ideas().into_iter().cloned().collect()
    }

    /// What Next up counts: the cards queued behind the one in front, and the kept ideas.
    pub fn next_count(&self, cx: &App) -> usize {
        self.waiting().len() + self.parked.read(cx).ideas().len()
    }

    /// The kept idea in front, while it is still kept.
    pub(super) fn front_idea(&self, cx: &App) -> Option<ParkedIdea> {
        let id = self.idea_front.as_deref()?;
        self.parked.read(cx).ideas().into_iter().find(|idea| idea.id == id).cloned()
    }

    /// A kept idea comes to the front as a card. A talk about the card that was there ends: its card is still waiting.
    pub fn bring_idea(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.parked.read(cx).ideas().iter().all(|idea| idea.id != id) {
            return;
        }
        if self.talk.take().is_some() {
            crate::job_view::operator_untag(cx);
        }
        self.idea_front = Some(id.to_string());
        self.working_front = None;
        self.main_scroll.set_offset(gpui::Point::default());
        cx.notify();
    }

    /// The front idea's press: Start sends it as a dispatch, Remove lets it go. The page answers both as it answers
    /// a press on the idea's own row, once Fleet has the dispatch or the removal.
    pub fn ask_idea(&mut self, asked: ParkedAsked, cx: &mut Context<Self>) {
        self.parked.update(cx, |_, cx| cx.emit(asked));
    }

    // -- settling ----------------------------------------------------------------------------------

    /// A digit: the option in that place settles the card; on a go-ahead to file, the Then in that place.
    pub fn digit(&mut self, digit: usize, cx: &mut Context<Self>) {
        // A kept idea in front has two options: 1 starts it and 2 lets it go.
        if let Some(idea) = self.front_idea(cx) {
            match digit {
                1 => self.ask_idea(ParkedAsked::Start(idea), cx),
                2 => self.ask_idea(ParkedAsked::Remove(idea.id), cx),
                _ => {}
            }
            return;
        }
        // A card he picked is read only: it takes no press.
        if self.working_front.is_some() {
            return;
        }
        let Some(turn) = self.target().cloned() else { return };
        let Some(at) = digit.checked_sub(1) else { return };
        // Takes in its form are the card's options: the digit picks the take in that place.
        if let Some(takes) = face::takes_of(&turn) {
            if let Some(option) = takes.get(at).and_then(|take| face::option_of_take(&turn, &take.id)) {
                self.settle_option(&turn.id, &option, cx);
            }
            return;
        }
        if face::chooses(&turn) {
            if let Some(option) = turn.item.options.get(at) {
                self.settle_option(&turn.id, &option.label.clone(), cx);
            }
        } else if let Some(offer) = turn.then.get(at) {
            self.settle_then(&turn.id, offer.then, cx);
        } else if at == 0 && face::goes_to_review(&turn) {
            self.review(&turn, cx);
        } else if at == 0 && turn.then.is_empty() && !face::answers_on_card(&turn) {
            self.settle(&turn.id, None, None, cx);
        }
    }

    /// The card's item opens in the Review panel over the page, with what the Operator read of it.
    fn review(&mut self, turn: &OperatorTurnItem, cx: &mut Context<Self>) {
        let Some(session_id) = turn.session_id.clone() else { return };
        let read = turn.read.as_ref().map(|read| (SharedString::from(read.read.clone()), Some(read.pick.trim()).filter(|pick| !pick.is_empty()).map(|pick| SharedString::from(pick.to_string()))));
        cx.emit(Opened::Review(ipc::ItemRef { session_id, item: turn.item.id.clone() }, read));
    }

    /// A press on card `id`'s form: a take settles the card with its option, the page opens in the Review panel over the
    /// page as a Job's page part opens, and a button is pressed as a Job's buttons part presses it.
    pub fn form_act(&mut self, id: &str, act: crate::to_review_form::FormAct, _window: &mut Window, cx: &mut Context<Self>) {
        use crate::to_review_form::FormAct;
        let Some(turn) = self.items().iter().find(|turn| turn.id == id).cloned() else { return };
        let Some(form) = face::form_of(&turn).cloned() else { return };
        match act {
            FormAct::Pick { take } => {
                if let Some(option) = face::option_of_take(&turn, &take) {
                    self.settle_option(id, &option, cx);
                }
            }
            FormAct::OpenPage { .. } => {
                if let Some(session_id) = self.session_id() {
                    cx.emit(Opened::Review(ipc::ItemRef { session_id, item: form.artifact }, None));
                }
            }
            FormAct::Press { action } => {
                let Some(session_id) = self.session_id() else { return };
                let press = ipc::PressPageAction { session_id, artifact: form.artifact, revision: form.part.revision, action, words: None };
                self.refused = None;
                let task = self.wire.press(press, cx);
                let id = id.to_string();
                let task = cx.spawn(async move |this, cx| {
                    let pressed = task.await;
                    let _ = this.update(cx, |this, cx| {
                        if let Err(why) = pressed {
                            this.refused = Some((id, why.into()));
                            cx.notify();
                        }
                    });
                });
                self.track(task);
            }
        }
    }

    /// The card settles at once on the option named.
    pub fn settle_option(&mut self, id: &str, label: &str, cx: &mut Context<Self>) {
        self.settle(id, Some(label.to_string()), None, cx);
    }

    /// The card settles at once on a Then, on a go-ahead to file.
    pub fn settle_then(&mut self, id: &str, then: OperatorThen, cx: &mut Context<Self>) {
        self.settle(id, None, Some(then), cx);
    }

    /// Yes: the Operator's pick, on the card the keys act on. A walk is his to look at, so it opens its Job and answers nothing.
    pub fn answer(&mut self, answer: OperatorAnswer, _window: &mut Window, cx: &mut Context<Self>) {
        if self.idea_front.is_some() || self.working_front.is_some() {
            return;
        }
        let Some(turn) = self.target().cloned() else { return };
        if answer != OperatorAnswer::Yes {
            return;
        }
        // A walk is his to look at, not to say Yes to: the press opens its Job, where the walk is, and nothing
        // is answered. The item leaves the queue when he approves the walk there.
        if face::goes_to_look(&turn) {
            if let Some(job) = turn.session_id.clone() {
                cx.emit(Opened::Job(job));
            }
            return;
        }
        // A plan, sketch, page or draft is read and answered in the Review panel; a Ready to try on its own card's buttons.
        if face::goes_to_review(&turn) {
            return self.review(&turn, cx);
        }
        if face::answers_on_card(&turn) {
            return;
        }
        // A pick of Later is done by Yes: the card goes Later, nothing is answered.
        if face::picks_later(&turn) {
            return self.later(None, cx);
        }
        let option = face::chooses(&turn).then(|| face::pick_of(&turn).filter(|pick| turn.item.options.iter().any(|one| one.label == pick.as_ref())).or_else(|| turn.item.options.first().map(|one| SharedString::from(one.label.clone())))).flatten();
        let then = turn.then.iter().find(|offer| offer.pick).or(turn.then.first()).map(|offer| offer.then);
        self.settle(&turn.id, option.map(|label| label.to_string()), then, cx);
    }

    /// The press goes to Fleet and its card leaves the queue at once, once however often it is sent. The next card comes
    /// to the front.
    fn settle(&mut self, id: &str, option: Option<String>, then: Option<OperatorThen>, cx: &mut Context<Self>) {
        let Some(turn) = self.items().iter().find(|turn| turn.id == id).cloned() else { return };
        if self.pending.contains(id) {
            return;
        }
        // A card the Operator raised in a talk carries the talk on: settling it ends the talk and the card it was about.
        let base = turn.card.as_ref().and_then(|card| card.talk_of.clone()).filter(|about| self.talk.as_ref().is_some_and(|talk| &talk.about == about)).unwrap_or_else(|| id.to_string());
        let at = self.queue().iter().position(|one| one.id == base).unwrap_or(0);
        let was_front = self.open_item().is_some_and(|front| front.id == base);
        self.settled.insert(id.to_string());
        self.pending.insert(id.to_string());
        if self.talk.as_ref().is_some_and(|talk| talk.about == base) {
            self.talk = None;
            crate::job_view::operator_untag(cx);
        }
        if let Some(page) = self.page.as_mut() {
            page.turn.retain(|one| one.id != id && one.id != base);
        }
        // A card moves to the feed's working entries at once, as Fleet puts it there: the next card is in front before it answers.
        self.start_working(&turn, option.as_deref());
        self.refused = None;
        if was_front || self.open.is_none() {
            let queue: Vec<String> = self.queue().iter().map(|one| one.id.clone()).collect();
            self.open = queue.get(at).or(queue.last()).cloned();
            self.main_scroll.set_offset(gpui::Point::default());
            // He answered the card he had open: the next folds again while the talk overflows.
            self.unfolded = false;
        }
        let press = OperatorAnswerPress { id: id.to_string(), answer: OperatorAnswer::Yes, then, option, project: None };
        self.send(turn, press, cx);
        cx.notify();
    }

    /// His press on a card picks it: it shows at the top of the feed's working entries, with no steps yet, until Fleet's page says what
    /// became of it.
    fn start_working(&mut self, turn: &OperatorTurnItem, option: Option<&str>) {
        let Some(option) = option.map(str::to_string).or_else(|| face::pick_of(turn).map(|pick| pick.to_string())) else { return };
        let at = self.clock_now.unwrap_or_else(chrono::Local::now).to_rfc3339();
        let Some(picked) = face::picked_card(turn, &option, &at) else { return };
        if let Some(page) = self.page.as_mut() {
            page.working.retain(|one| one.id != turn.id);
            page.working.insert(0, picked);
        }
    }

    fn send(&mut self, turn: OperatorTurnItem, press: OperatorAnswerPress, cx: &mut Context<Self>) {
        self.settled.insert(turn.id.clone());
        self.pending.insert(turn.id.clone());
        let task = self.wire.answer(press.clone(), cx);
        let task = cx.spawn(async move |this, cx| {
            let answered = task.await;
            let _ = this.update(cx, |this, cx| this.answered(&turn, &press, answered, cx));
        });
        self.track(task);
    }

    fn answered(&mut self, turn: &OperatorTurnItem, press: &OperatorAnswerPress, answered: Result<OperatorAnswered, Failed>, cx: &mut Context<Self>) {
        self.pending.remove(&turn.id);
        match answered {
            Ok(answered) => {
                if let Some(act) = answered.open.clone() {
                    cx.emit(Opened::Act(act, turn.session_id.clone()));
                }
                self.set_page(answered.page, cx);
            }
            Err(failed) => {
                // Back where it was, in front: with Fleet's why under it, or a toast to send it again.
                self.settled.remove(&turn.id);
                if let Some(page) = self.page.as_mut() {
                    page.working.retain(|one| one.id != turn.id);
                    if !page.turn.iter().any(|one| one.id == turn.id) {
                        page.turn.insert(0, turn.clone());
                    }
                }
                self.open = Some(turn.id.clone());
                match failed {
                    Failed::Refused(why) => self.refused = Some((turn.id.clone(), why.into())),
                    Failed::Lost(why) => {
                        let page = cx.entity().downgrade();
                        let (turn, press) = (turn.clone(), press.clone());
                        let sentence = format!("Your answer to {} did not reach Fleet: {why}", face::card_title(&turn));
                        let retry: crate::toasts::Retry = std::rc::Rc::new(move |cx: &mut App| {
                            let (turn, press) = (turn.clone(), press.clone());
                            let _ = page.update(cx, |page, cx| {
                                page.settled.insert(turn.id.clone());
                                page.pending.insert(turn.id.clone());
                                page.start_working(&turn, press.option.as_deref());
                                if let Some(page) = page.page.as_mut() {
                                    page.turn.retain(|one| one.id != turn.id);
                                }
                                page.send(turn, press, cx);
                                cx.notify();
                            });
                        });
                        cx.defer(move |cx| crate::toasts::tell_retry(sentence, retry, cx));
                    }
                }
                cx.notify();
            }
        }
    }

    // -- Snooze -----------------------------------------------------------------------------

    /// Snooze's menu, under its press: when the card comes back. From the keys, they rest on its first choice;
    /// picked, the card goes back until then.
    pub fn open_later(&mut self, from_keys: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.idea_front.is_some() || self.working_front.is_some() {
            return;
        }
        let Some(turn) = self.target().cloned() else { return };
        let Some(bounds) = self.drawn.borrow().get("later").copied() else { return };
        let now = self.clock_now.unwrap_or_else(chrono::Local::now);
        let choices = face::later_choices(now);
        let entries = choices.iter().map(|(id, label, at)| Entry::Row(Row::new(id, *label).detail(face::back_at(*at, now)))).collect();
        let gap = cx.look().length(crate::look::token::SPACE_1);
        let at = gpui::point(bounds.origin.x + bounds.size.width, bounds.origin.y + bounds.size.height + gap);
        let menu = cx.new(|cx| Dropdown::new("Snooze", entries, at, gpui::Anchor::TopRight, from_keys, cx));
        let id = turn.id.clone();
        let picked = cx.subscribe_in(&menu, window, move |this, _, picked: &Picked, window, cx| {
            let Picked::Entry { id: choice, .. } = picked;
            this.later_menu = None;
            // The menu goes with the keys on it: they come back to the page, as Esc brings them.
            window.focus(&this.focus, cx);
            let until = choices.iter().find(|(id, ..)| id == choice).map(|(_, _, at)| *at);
            if until.is_some() && this.target().is_some_and(|turn| turn.id == id) {
                this.later(until, cx);
            }
            cx.notify();
        });
        let shut = cx.subscribe_in(&menu, window, |this, _, _: &DismissEvent, window, cx| {
            this.later_menu = None;
            window.focus(&this.focus, cx);
            cx.notify();
        });
        let keys = menu.read(cx).focus_handle(cx);
        window.defer(cx, move |window, cx| window.focus(&keys, cx));
        self.later_menu = Some((menu, [picked, shut]));
        cx.notify();
    }

    /// Snooze: the card goes back until `until`, or for the rest of the day, and the next one comes to the front.
    pub fn later(&mut self, until: Option<chrono::DateTime<chrono::Local>>, cx: &mut Context<Self>) {
        if self.idea_front.is_some() || self.working_front.is_some() {
            return;
        }
        let Some(turn) = self.target().cloned() else { return };
        let at = self.queue().iter().position(|one| one.id == turn.id).unwrap_or(0);
        let until = until.map(|until| until.to_rfc3339());
        // Fleet leaves a card put back out of the queue until its time.
        if let Some(page) = self.page.as_mut() {
            page.turn.retain(|one| one.id != turn.id);
        }
        self.settled.insert(turn.id.clone());
        if self.talk.as_ref().is_some_and(|talk| talk.about == turn.id) {
            self.talk = None;
            crate::job_view::operator_untag(cx);
        }
        if self.open.as_deref() == Some(turn.id.as_str()) || self.open.is_none() {
            let queue: Vec<String> = self.queue().iter().map(|one| one.id.clone()).collect();
            self.open = queue.get(at).or(queue.last()).cloned();
            self.unfolded = false;
        }
        self.refused = None;
        cx.notify();
        let task = self.wire.later(&turn.id, until, cx);
        // Refused, as a time already passed is, the card comes back in front where Fleet keeps it, saying why.
        let task = cx.spawn(async move |this, cx| {
            let later = task.await;
            let _ = this.update(cx, |this, cx| match later {
                Ok(page) => {
                    this.settled.remove(&turn.id);
                    this.set_page(page, cx)
                }
                Err(why) => {
                    this.settled.remove(&turn.id);
                    this.refused = Some((turn.id.clone(), why.into()));
                    this.open = Some(turn.id.clone());
                    this.read(cx);
                }
            });
        });
        self.track(task);
    }

    // -- Discuss -----------------------------------------------------------------------------------

    /// Discuss: the box under the card takes the keys, with a tag naming the card in it. The card stays in sight.
    pub fn discuss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A kept idea has no Discuss: the keys go to the box, untagged.
        let target = if self.idea_front.is_some() || self.working_front.is_some() { None } else { self.target().cloned() };
        let Some(turn) = target else { return crate::job_view::operator_focus(window, cx) };
        let title = face::card_title(&turn);
        crate::job_view::operator_tag(turn.id.clone(), title, window, cx);
        cx.notify();
    }

    /// What the Operator's box sent, as key `key` of its thread: a talk about the card its tag names, or about none.
    fn talk_to(&mut self, talk: TalkToOperator, key: u64, window: &mut Window, cx: &mut Context<Self>) {
        match talk.about.clone() {
            Some(about) => self.talk_about(talk, about, key, window, cx),
            None => self.talk_loose(talk, key, window, cx),
        }
    }

    /// The talk about a card, as he sent words with its tag: the card folds and the Operator's thread runs under it.
    fn talk_about(&mut self, talk: TalkToOperator, about: String, key: u64, window: &mut Window, cx: &mut Context<Self>) {
        let title = self.items().iter().find(|turn| turn.id == about).map(face::card_title).unwrap_or_else(|| about.clone().into());
        // He is talking about the front card, or one the Operator raised in the talk.
        if self.talk.as_ref().map(|talk| talk.about.as_str()) != Some(about.as_str()) && self.is_front(&about) {
            self.talk = Some(Talk { about: about.clone(), title });
        }
        // A send folds the card he had opened.
        self.unfolded = false;
        cx.notify();
        self.say(talk, key, window, cx);
    }

    /// A talk to the Operator about no card, as he sent words with no tag: they go in the talk under the card with no
    /// About row, and no card folds or settles for them.
    fn talk_loose(&mut self, talk: TalkToOperator, key: u64, window: &mut Window, cx: &mut Context<Self>) {
        self.say(talk, key, window, cx);
    }

    /// `POST /operator/talk`, and its answer to the thread's send: a refusal leaves it there marked Not sent.
    fn say(&mut self, talk: TalkToOperator, key: u64, window: &mut Window, cx: &mut Context<Self>) {
        // Fleet routes his words by the project the window shows, then the Job he has open (`talk_to_operator`).
        let project = talk.project.clone().or_else(|| self.window_project(cx));
        let looking_at = talk.looking_at.clone().or_else(|| super::screen::looking_at(cx));
        let talk = TalkToOperator { project, looking_at, ..talk };
        let Some(task) = self.wire.say(talk, cx) else {
            // The mock holds the Operator's answer until a scene gives one.
            return crate::job_view::operator_answered(key, Ok(()), cx);
        };
        cx.spawn_in(window, async move |_, cx| {
            let said = task.await.map(|_| ());
            let _ = cx.update(|_, cx| crate::job_view::operator_answered(key, said, cx));
        })
        .detach();
    }

    fn is_front(&self, id: &str) -> bool {
        self.open_item().is_some_and(|turn| turn.id == id) || self.items().iter().any(|turn| turn.id == id && self.is_talk_card(turn))
    }

    /// A press on the folded card: it opens above the talk until the talk grows or he sends.
    pub fn unfold(&mut self, cx: &mut Context<Self>) {
        self.unfolded = true;
        cx.notify();
    }

    /// The card in front is folded to one line: the talk has overflowed its space and he has not opened it since. A card
    /// that says the Operator is off or stopped, or a Mac asking to pair, never folds.
    pub fn is_folded(&self) -> bool {
        self.talk_long.get() && !self.unfolded && !matches!(self.status(), super::status::Status::Off) && !self.stopped_in_front() && self.pairing_front.is_none()
    }

    /// A stopped Operator stands in front, in red, ahead of any queued card. A kept idea or picked card he brought is his own.
    pub(super) fn stopped_in_front(&self) -> bool {
        matches!(self.status(), super::status::Status::Stopped { .. }) && self.idea_front.is_none() && self.working_front.is_none()
    }

    /// The card in front is folded, or the talk is in use: his words are about a card, or wait in the box.
    pub(super) fn holds_front(&self, cx: &App) -> bool {
        !matches!(self.status(), super::status::Status::Off) && !self.stopped_in_front() && (self.is_folded() || self.talk.is_some() || !crate::job_view::operator_words(cx).trim().is_empty())
    }

    // -- what the Operator may do unasked -----------------------------------------------------------

    /// The project the head's value is for: the one the window is scoped to, else the first Fleet lists. On All there is
    /// none: the value is each project's own, and the chip says so.
    pub fn acts_project(&self, cx: &App) -> Option<ipc::ProjectOperatorActs> {
        let list = &self.page.as_ref()?.operator_acts;
        let (scoped, _) = crate::dispatch::screen::scope(cx)?;
        scoped.and_then(|id| list.iter().find(|one| one.project == id.as_ref())).or_else(|| list.first()).cloned()
    }

    /// The window is on All and Fleet lists projects: the chip is for every project at once.
    pub fn acts_on_all(&self, cx: &App) -> bool {
        self.page.as_ref().is_some_and(|page| !page.operator_acts.is_empty()) && crate::dispatch::screen::scope(cx).is_none()
    }

    /// The menu of values, under the chip. On All each project is a header with its three values under it.
    pub fn open_acts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let on_all = self.acts_on_all(cx);
        let Some(bounds) = self.drawn.borrow().get("acts").copied() else { return };
        let gap = cx.look().length(crate::look::token::SPACE_1);
        let at = gpui::point(bounds.origin.x + bounds.size.width, bounds.origin.y + bounds.size.height + gap);
        // Each pick by its id: the project it is for, and the value.
        let mut picks: Vec<(&'static str, String, OperatorActs)> = Vec::new();
        let entries: Vec<Entry> = if on_all {
            let list = self.page.as_ref().map(|page| page.operator_acts.clone()).unwrap_or_default();
            list.iter()
                .flat_map(|project| {
                    let head = Entry::Label(interned(project.name.clone()));
                    let values: Vec<Entry> = ACTS
                        .iter()
                        .map(|(word, acts, label, _)| {
                            let id = interned(format!("{}:{word}", project.project));
                            picks.push((id, project.project.clone(), *acts));
                            Entry::Row(Row::new(id, *label).member().ticked(project.acts == Some(*acts)))
                        })
                        .collect();
                    std::iter::once(head).chain(values)
                })
                .collect()
        } else {
            let Some(project) = self.acts_project(cx) else { return };
            ACTS.iter()
                .map(|(id, acts, label, _)| {
                    picks.push((id, project.project.clone(), *acts));
                    Entry::Choice { id, label: (*label).into(), on: project.acts == Some(*acts) }
                })
                .collect()
        };
        let menu = cx.new(|cx| Dropdown::new("What the Operator does unasked", entries, at, gpui::Anchor::TopRight, true, cx));
        let picked = cx.subscribe_in(&menu, window, move |this, _, picked: &Picked, window, cx| {
            let Picked::Entry { id: choice, .. } = picked;
            this.acts_menu = None;
            window.focus(&this.focus, cx);
            if let Some((_, project, acts)) = picks.iter().find(|(word, ..)| word == choice) {
                this.set_acts(project.clone(), Some(*acts), cx);
            }
            cx.notify();
        });
        let shut = cx.subscribe_in(&menu, window, |this, _, _: &DismissEvent, window, cx| {
            this.acts_menu = None;
            window.focus(&this.focus, cx);
            cx.notify();
        });
        let keys = menu.read(cx).focus_handle(cx);
        window.defer(cx, move |window, cx| window.focus(&keys, cx));
        self.acts_menu = Some((menu, [picked, shut]));
        cx.notify();
    }

    /// The value is set at once, and goes back with Fleet's sentence where it refuses.
    pub fn set_acts(&mut self, project: String, acts: Option<OperatorActs>, cx: &mut Context<Self>) {
        let was = self.page.as_ref().and_then(|page| page.operator_acts.iter().find(|one| one.project == project)).map(|one| one.acts);
        self.put_acts(&project, acts);
        self.acts_refused = None;
        cx.notify();
        let task = self.wire.set_acts(project.clone(), acts, cx);
        let task = cx.spawn(async move |this, cx| {
            let set = task.await;
            let _ = this.update(cx, |this, cx| {
                match set {
                    Ok(list) => {
                        if let Some(page) = this.page.as_mut() {
                            page.operator_acts = list.projects;
                        }
                    }
                    Err(why) => {
                        if let Some(was) = was {
                            this.put_acts(&project, was);
                        }
                        this.acts_refused = Some(why.into());
                    }
                }
                cx.notify();
            });
        });
        self.track(task);
    }

    fn put_acts(&mut self, project: &str, acts: Option<OperatorActs>) {
        if let Some(one) = self.page.as_mut().and_then(|page| page.operator_acts.iter_mut().find(|one| one.project == project)) {
            one.acts = acts;
        }
    }

    // -- in front ----------------------------------------------------------------------------------

    /// `operator_in_front`, sent each time the window gains focus or is shown.
    pub fn in_front(&mut self, cx: &mut Context<Self>) {
        let task = self.wire.in_front(cx);
        let task = cx.spawn(async move |_, _| {
            if let Err(why) = task.await {
                Note::info("Fleet was not told the window came to the front").field("why", why).emit();
            }
        });
        self.track(task);
    }

    /// A feed row's press: its Job opens.
    pub fn open_job(&mut self, id: SessionId, cx: &mut Context<Self>) {
        cx.emit(Opened::Job(id));
    }

    // -- the Operator's own session ----------------------------------------------------------------

    /// Whether the page reads the Operator switched off: the Cockpit draws its floor plan in the page's place. Restart's
    /// moment between off and on is not off, so the Cockpit does not flash in.
    pub fn is_off(&self) -> bool {
        !self.restarting && self.page.as_ref().is_some_and(|page| !page.on)
    }

    /// A switch is in flight, and which way it goes.
    pub fn switching(&self) -> Option<bool> {
        self.switching.then_some(!self.switching_off)
    }

    /// Why Fleet refused the last Switch on, where it did.
    pub fn switch_refused(&self) -> Option<&str> {
        self.switch_refused.as_deref()
    }

    /// The Operator's session, where Fleet holds one.
    pub fn session_id(&self) -> Option<SessionId> {
        self.session.as_ref().map(|session| session.id.clone())
    }

    /// Where the Operator's session stands, as its record reads. While Restart is in flight it reads Starting; with the
    /// switch off, Off.
    pub fn status(&self) -> super::status::Status {
        if self.restarting {
            return super::status::Status::Starting;
        }
        if self.page.as_ref().is_some_and(|page| !page.on) {
            return super::status::Status::Off;
        }
        super::status::status_of(self.session.as_ref())
    }

    /// Restart, on a stopped Operator. Fleet has no act that starts a stopped Operator's session again: it ends the session when
    /// `features.operator` goes off and starts one as soon as it is on, so the switch goes off and on.
    /// The card reads Starting until the new session is held, or for half a minute where none comes.
    pub fn restart(&mut self, cx: &mut Context<Self>) {
        if self.restarting || self.switching {
            return;
        }
        self.restarting = true;
        self.restart_from = self.session_id();
        self.restart_refused = None;
        cx.notify();
        let off = self.wire.switch(false, cx);
        let task = cx.spawn(async move |this, cx| {
            let on = match off.await {
                Ok(()) => this.update(cx, |this, cx| this.wire.switch(true, cx)).ok(),
                Err(why) => {
                    let _ = this.update(cx, |this, cx| this.restart_refused_by(why, cx));
                    return;
                }
            };
            let Some(on) = on else { return };
            match on.await {
                Ok(()) => {
                    let live = this
                        .update(cx, |this, cx| {
                            // The walk's Fleet sends no event, so it is read in its place and holds no session yet.
                            if !this.wire.is_live() {
                                this.restarting = false;
                                this.session = this.mock_fleet().and_then(|mock| mock.session.clone());
                                this.read(cx);
                            }
                            cx.notify();
                            this.wire.is_live()
                        })
                        .unwrap_or(false);
                    if !live {
                        return;
                    }
                    cx.background_executor().timer(std::time::Duration::from_secs(30)).await;
                    let _ = this.update(cx, |this, cx| {
                        if std::mem::take(&mut this.restarting) {
                            cx.notify();
                        }
                    });
                }
                Err(why) => {
                    let _ = this.update(cx, |this, cx| this.restart_refused_by(format!("switched off but not on again: {why}"), cx));
                }
            }
        });
        self.track(task);
    }

    fn restart_refused_by(&mut self, why: String, cx: &mut Context<Self>) {
        self.restarting = false;
        self.restart_refused = Some(why.into());
        cx.notify();
    }

    // -- the box and the ideas ---------------------------------------------------------------------

    /// Every Job's title, ended ones too: the chips on a card read them.
    pub fn set_titles(&mut self, titles: HashMap<String, String>, cx: &mut Context<Self>) {
        if self.titles != titles {
            self.titles = titles;
            cx.notify();
        }
    }

    /// The Operator's thread and box as the Job view draws them under the card: its session, the cards it raised in the talk,
    /// and what a send and Esc do here. Drawn whenever the switch is on, whatever state the session is in: keyed by the live
    /// session, else the newest one, else no session at all, whose thread is empty. Words sent with none running start one.
    /// None before the page is read, and with the switch off.
    pub(super) fn operator_pane(&self, cx: &Context<Self>) -> Option<crate::job_view::OperatorPane> {
        let read = self.page.as_ref()?;
        if self.is_off() {
            return None;
        }
        // Each project's Operator has a thread of its own: the one the page draws, else, before Fleet lists them or on All with none
        // running, the first running session or the newest.
        let shown = self.thread_of(cx);
        let session: Option<SharedString> = match shown {
            Some(one) => one.session_id.as_ref().or(read.talk_session_id.as_ref().filter(|_| self.window_project(cx).is_none())),
            None if self.window_project(cx).is_some() && !read.operators.is_empty() => None,
            None => read.session_id.as_ref().or(read.talk_session_id.as_ref()),
        }
        .map(|id| id.as_str().to_string().into());
        let look = cx.look();
        let who = shown.map(|one| super::hue::Who::of_settings(one, look));
        let to = self.who_talked_to(look, cx);
        let page = cx.entity().downgrade();
        let draw: crate::job_view::DrawRaised = {
            let page = page.clone();
            Rc::new(move |id: &str, window: &mut Window, cx: &mut App| {
                let Some(page) = page.upgrade() else { return gpui::IntoElement::into_any_element(gpui::Empty) };
                page.update(cx, |page, cx| {
                    let look = cx.look().clone();
                    match page.items().iter().find(|turn| turn.id == id).cloned() {
                        Some(turn) => page.card(&turn, true, window, &look, cx),
                        None => gpui::IntoElement::into_any_element(gpui::Empty),
                    }
                })
            })
        };
        let say: crate::job_view::Say = {
            let page = page.clone();
            Rc::new(move |talk, key, window: &mut Window, cx: &mut App| {
                let _ = page.update(cx, |page, cx| page.talk_to(talk, key, window, cx));
            })
        };
        let leave: crate::job_view::Leave = Rc::new(move |window: &mut Window, cx: &mut App| {
            let _ = page.update(cx, |page, cx| window.focus(&page.focus, cx));
        });
        let room = if crate::job_view::operator_list(cx).is_some_and(|list| list.item_count() > 0) {
            self.talk_tall.get().min(look.length(crate::look::token::SPACE_12) * 3.).max(look.length(crate::look::token::SPACE_12))
        } else {
            gpui::px(0.)
        };
        let mock = match (&self.wire, &session) {
            (Wire::Mock(mock), Some(id)) => Some(mock.thread_of(id)),
            _ => None,
        };
        // The record the box and its Writing line read: the drawn Operator's own, where Fleet holds it.
        let record = match (&self.wire, &session) {
            (Wire::Live(fleet), Some(id)) => fleet.read(cx).held().jobs.iter().find(|job| job.id.as_str() == id.as_ref()).cloned().or_else(|| self.session.clone()),
            (Wire::Mock(mock), Some(id)) => mock.record_of(id).or_else(|| self.session.clone()),
            // A project whose Operator has no session yet has no record of another's.
            (_, None) if self.window_project(cx).is_some() && !read.operators.is_empty() => None,
            _ => self.session.clone(),
        };
        Some(crate::job_view::OperatorPane {
            session: session.unwrap_or_else(|| crate::job_view::UNSTARTED.into()),
            record,
            who,
            to,
            mock,
            raised: self.talk_cards().into_iter().map(|turn| turn.id.clone()).collect(),
            draw,
            say,
            leave,
            room,
        })
    }

    /// Fleet took a dispatch. With the Operator holding it, or keeping it as an idea, he stays where he is and the toast
    /// that `operator.dispatched` raises says what became of it; the mock sends no event, so its answer brings them.
    /// A Job started with the Operator off opens, as a start from the sheet does.
    fn told(&mut self, done: &ipc::JobDispatched, events: Vec<OperatorDispatched>, words: &str, cx: &mut Context<Self>) {
        if let Some(id) = done.operator.as_deref().or(done.parked.as_deref()) {
            crate::toasts::dispatch_held(id, words, cx);
        }
        let kept = events.iter().any(|one| one.way == DispatchWay::Parked);
        for one in events {
            crate::toasts::dispatched(one, cx);
        }
        if kept || done.parked.is_some() {
            self.read_parked(cx);
        }
        if let Some(record) = &done.session {
            if self.page.as_ref().is_some_and(|page| !page.on) {
                cx.emit(Opened::Job(record.id.clone()));
            }
        }
    }

    /// The ideas Fleet keeps, read again.
    pub fn read_parked(&mut self, cx: &mut Context<Self>) {
        self.parked_reading = true;
        let task = self.wire.parked(cx);
        let task = cx.spawn(async move |this, cx| {
            let read = task.await;
            let _ = this.update(cx, |this, cx| {
                this.parked_reading = false;
                match read {
                    Ok(list) => this.parked.update(cx, |parked, cx| parked.set(list.ideas, cx)),
                    Err(why) => Note::warn("the parked ideas could not be read").field("why", why).emit(),
                }
            });
        });
        self.track(task);
    }

    /// A press on an idea: Remove lets it go; Start sends it as a dispatch, unheld, and lets it go once Fleet has it.
    fn idea_asked(&mut self, asked: &ParkedAsked, cx: &mut Context<Self>) {
        match asked {
            ParkedAsked::Remove(id) => {
                self.parked.update(cx, |parked, cx| parked.busy(id, true, cx));
                self.remove_idea(id.clone(), cx);
            }
            ParkedAsked::Start(idea) => {
                self.parked.update(cx, |parked, cx| parked.busy(&idea.id, true, cx));
                // An idea started is no longer one to keep: asked for as an idea it would be kept again.
                let mut dispatch = idea.dispatch.clone();
                dispatch.start.held = false;
                if dispatch.kind == Some(ipc::DispatchKind::Idea) {
                    dispatch.kind = None;
                }
                let words = dispatch.start.request.clone().unwrap_or_default();
                let id = idea.id.clone();
                let task = self.wire.dispatch(dispatch, cx);
                let task = cx.spawn(async move |this, cx| {
                    let sent = task.await;
                    let _ = this.update(cx, |this, cx| match sent {
                        Ok((done, events)) => {
                            this.told(&done, events, &words, cx);
                            this.remove_idea(id, cx);
                        }
                        Err(why) => this.parked.update(cx, |parked, cx| {
                            parked.busy(&id, false, cx);
                            parked.refuse(why, cx);
                        }),
                    });
                });
                self.track(task);
            }
        }
    }

    fn remove_idea(&mut self, id: String, cx: &mut Context<Self>) {
        let task = self.wire.remove_parked(id.clone(), cx);
        let task = cx.spawn(async move |this, cx| {
            let removed = task.await;
            let _ = this.update(cx, |this, cx| match removed {
                Ok(list) => {
                    // The idea is gone, so the Operator's own card is in front again: its keys and presses are live.
                    if this.idea_front.as_deref() == Some(id.as_str()) {
                        this.idea_front = None;
                    }
                    this.parked.update(cx, |parked, cx| parked.set(list.ideas, cx));
                    cx.notify();
                }
                Err(why) => {
                    this.parked.update(cx, |parked, cx| {
                        parked.busy(&id, false, cx);
                        parked.refuse(why, cx);
                    });
                    this.read_parked(cx);
                }
            });
        });
        self.track(task);
    }

    // -- the walk's scenes -------------------------------------------------------------------------

    /// Move the mock Fleet to a named scene: the Operator answers the talk and raises a card in it (`said`), says more in
    /// it (`replies`), a new card joins the queue (`arrives`) or comes where nothing was in front (`front-arrives`), three join at once (`raised`), the next answer is refused (`refuse`) or its
    /// reply lost (`lose`), four cards come with each kind of form (`forms`), the next change of what it does unasked is refused (`acts-refused`), or it is switched off
    /// (`off`). One scene only scrolls the page: `top`, back to the card.
    pub fn scene(&mut self, name: &str, cx: &mut Context<Self>) -> Result<(), String> {
        match name {
            "top" => {
                self.main_scroll.set_offset(gpui::Point::default());
                cx.notify();
                return Ok(());
            }
            // He scrolls the talk up to the Operator's last words, and it stops following its end.
            "talk-up" => {
                if !crate::job_view::operator_to_last_reply(cx) {
                    return Err("the Operator has said nothing".into());
                }
                cx.notify();
                return Ok(());
            }
            _ => {}
        }
        let mock = self.mock_fleet().ok_or("the page is on a live Fleet")?;
        match name {
            "said" => {
                mock.said().ok_or("nothing was said to the Operator")?;
                let page = mock.page.clone();
                // The card it raised arrives with the page, once, and raises no toast.
                if let Some(seen) = self.seen.as_mut() {
                    seen.extend(page.turn.iter().map(|turn| turn.id.clone()));
                }
                self.set_page(page, cx);
            }
            // The Operator says more in the talk, with no card raised: the talk grows, and a card he opened folds again.
            "replies" => {
                mock.replies();
                cx.notify();
            }
            // A card arrives where nothing was in front, while the card is folded: it waits in the new-card strip.
            "front-arrives" => {
                mock.comes();
                let page = mock.page.clone();
                self.set_page(page, cx);
            }
            // A Job's plan, then its build to try, comes in front unfolded, as a press on the strip's Show brings a card.
            "plan-comes" | "build-comes" => {
                let id = if name == "plan-comes" { mock.plan_comes() } else { mock.build_comes() }.ok_or("the card did not decode")?;
                let (page, session) = (mock.page.clone(), mock.session.clone());
                if let Some(seen) = self.seen.as_mut() {
                    seen.insert(id.clone());
                }
                self.session = session;
                self.set_page(page, cx);
                self.bring(&id, cx);
                self.fresh.clear();
                self.unfolded = true;
            }
            "arrives" => {
                mock.arrives();
                let page = mock.page.clone();
                self.set_page(page, cx);
            }
            // Work asks to pair, and a press on its banner brings the page and its card to the front.
            "pairing" => {
                mock.pairings = vec![super::pairing::waiting("0a0b", "Work", "4821", "2026-11-11T14:08:00-05:00")];
                cx.defer(|cx| super::screen::open_call("mac:0a0b".into(), cx));
            }
            // The Gateway refuses the next Confirm or Decline.
            "pairing-refused" => mock.refuse_pairing = Some("Work's ask ran out. Ask again from Work's Settings.".into()),
            // The Operator reports the oldest card it is working on failed: it comes back first in line, with why.
            "returns" => {
                mock.returns().ok_or("no card is being worked on")?;
                let page = mock.page.clone();
                self.set_page(page, cx);
            }
            // Four cards come in front, one in each way a card's body is drawn, the picture first.
            "forms" => {
                let ids = mock.forms();
                let page = mock.page.clone();
                if let Some(seen) = self.seen.as_mut() {
                    seen.extend(ids.iter().cloned());
                }
                self.set_page(page, cx);
                if let Some(first) = ids.first() {
                    self.bring(first, cx);
                }
                self.fresh.clear();
                self.unfolded = true;
            }
            "raised" => {
                mock.raised();
                let page = mock.page.clone();
                self.set_page(page, cx);
            }
            // Fleet refuses the next answer, or its reply never arrives.
            "refuse" => mock.fail_answer = Some(Failed::Refused("The Operator could not settle the card.".into())),
            "lose" => mock.fail_answer = Some(Failed::Lost("no answer in 30 seconds".into())),
            // Fleet refuses the next Snooze: the time it names has passed by the time it reads it.
            "late" => mock.refuse_later = Some("That time has passed. Pick a later one.".into()),
            "acts-refused" => mock.refuse_acts = Some("No project has that id".into()),
            // Nothing needs him: the page empties, and the Operator is in a turn, between turns, or stopped.
            "quiet" | "working" | "watching" | "stopped" => {
                if name == "quiet" {
                    mock.quiet();
                } else {
                    mock.session = Some(scenes::session(name));
                }
                let (page, session) = (mock.page.clone(), mock.session.clone());
                self.session = session;
                self.set_page(page, cx);
            }
            "off" => {
                mock.switch(false);
                let page = mock.page.clone();
                self.set_page(page, cx);
            }
            // Each project has its own Operator, and what each holds wears its name and accent.
            "operators" => {
                mock.operators();
                let page = mock.page.clone();
                if let Some(seen) = self.seen.as_mut() {
                    seen.extend(page.turn.iter().map(|turn| turn.id.clone()));
                }
                self.set_page(page, cx);
                // storefront's red main comes in front, open.
                self.bring("turn:60", cx);
                self.fresh.clear();
                self.unfolded = true;
            }
            // Fleet could not tell whose his words on All were, and asks: its card comes in front.
            "which-project" => {
                let id = mock.which_project();
                let page = mock.page.clone();
                if let Some(seen) = self.seen.as_mut() {
                    seen.insert(id.clone());
                }
                self.set_page(page, cx);
                self.bring(&id, cx);
                self.fresh.clear();
                self.unfolded = true;
            }
            // His pick took his words to storefront's Operator, which answers: on All its thread is drawn, as the one heard last.
            "till-answers" => {
                mock.till_answers().ok_or("nothing was said to the Operator")?;
                let session = mock.session.clone();
                self.session = session;
                cx.notify();
            }
            // The window shows one project, or All again, as the title bar's scope would.
            "in-storefront" | "in-armada" | "on-all" => {
                let project = name.strip_prefix("in-").map(str::to_string);
                crate::titlebar::scenes::scope_to_project(project.as_deref(), cx);
                self.walk_scope = Some(project);
                cx.notify();
            }
            other => return Err(format!("no Operator scene named {other}")),
        }
        Ok(())
    }
}

/// A menu entry's id lives as long as the app: one per project and value, kept once however often the menu opens.
fn interned(text: String) -> &'static str {
    static HELD: std::sync::OnceLock<std::sync::Mutex<HashMap<String, &'static str>>> = std::sync::OnceLock::new();
    let mut held = HELD.get_or_init(Default::default).lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    held.entry(text.clone()).or_insert_with(|| Box::leak(text.into_boxed_str()))
}

/// What the Operator may do unasked, as the menu words it: its wire word, its value, its label and what it means.
pub(crate) const ACTS: [(&str, OperatorActs, &str, &str); 3] = [
    ("act_then_tell", OperatorActs::ActThenTell, "Act then tell", "It acts on what it sees, then tells you"),
    ("ask_before_starting", OperatorActs::AskBeforeStarting, "Ask before starting", "It asks before it starts a Job"),
    ("only_when_told", OperatorActs::OnlyWhenTold, "Only when told", "It does nothing until you say"),
];

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{IntoElement, ParentElement, Render, Styled, TestAppContext, VisualTestContext};

    /// His words as a talk, with nothing sent beside them.
    fn said(words: &str, about: Option<&str>) -> TalkToOperator {
        TalkToOperator { words: words.into(), about: about.map(str::to_string), attachments: Vec::new(), mentions: Vec::new(), project: None, looking_at: None }
    }

    /// The page with the Jobs screen made beside it, as the app holds them: its Job view draws the Operator's thread and box.
    struct WithJobs {
        page: Entity<OperatorPageView>,
        _jobs: Entity<crate::jobs::JobsScreen>,
    }

    impl Render for WithJobs {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            gpui::div().size_full().child(self.page.clone())
        }
    }

    fn open(cx: &mut TestAppContext) -> (Entity<OperatorPageView>, &mut VisualTestContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::look::init(cx);
            crate::keymap::install(&crate::keymap::Rebinding::default(), cx);
        });
        let (host, cx) = cx.add_window_view(|window, cx| WithJobs { page: cx.new(|cx| OperatorPageView::mock(window, cx)), _jobs: jobs_beside(window, cx) });
        let page = host.read_with(cx, |host, _| host.page.clone());
        cx.run_until_parked();
        (page, cx)
    }

    /// The Jobs screen on the walk's Jobs, whose Job view draws the Operator's thread and box on the page.
    fn jobs_beside(window: &mut Window, cx: &mut App) -> Entity<crate::jobs::JobsScreen> {
        let records = crate::mock::jobs("jobs-many").expect("the fixture decodes");
        let list = cx.new(|cx| crate::jobs::JobsList::mock(&records, cx));
        let threads = scenes::page_threads().expect("the threads decode");
        cx.new(|cx| crate::jobs::JobsScreen::new(list, Some(threads), window, cx))
    }

    /// Draws the page again, and once more for what that frame measured.
    fn redraw(cx: &mut VisualTestContext) {
        for _ in 0..2 {
            cx.run_until_parked();
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
        cx.run_until_parked();
    }

    /// The names the window drew with `role`, in order.
    fn names(cx: &mut VisualTestContext, role: gpui::Role) -> Vec<String> {
        cx.update(|window, cx| cx.default_global::<crate::labels::LabelBook>().drawn(window.window_handle().window_id()).iter().filter(|one| one.role == role).map(|one| one.name.to_string()).collect())
    }

    fn acts_of(page: &OperatorPageView, project: &str) -> Option<OperatorActs> {
        page.page.as_ref()?.operator_acts.iter().find(|one| one.project == project)?.acts
    }

    fn front(page: &Entity<OperatorPageView>, cx: &mut VisualTestContext) -> String {
        page.read_with(cx, |page, _| page.open_item().map(|turn| turn.id.clone()).unwrap_or_default())
    }

    /// The page with each project's Operator listed and what each holds tagged with it.
    fn two_operators(cx: &mut TestAppContext) -> (Entity<OperatorPageView>, &mut VisualTestContext) {
        let (page, cx) = open(cx);
        page.update(cx, |page, cx| page.scene("operators", cx).expect("the Operators are listed"));
        redraw(cx);
        (page, cx)
    }

    fn hue(accent: Option<&str>, cx: &mut VisualTestContext) -> super::super::hue::Hue {
        cx.update(|_, cx| super::super::hue::Hue::of(cx.look(), accent))
    }

    #[gpui::test]
    fn a_reply_in_the_talk_stands_under_its_operators_name_in_its_accent(cx: &mut TestAppContext) {
        let (page, cx) = two_operators(cx);
        page.update(cx, |page, cx| page.scene("in-armada", cx).expect("the window shows armada"));
        redraw(cx);
        cx.update(|window, cx| crate::job_view::operator_focus(window, cx));
        cx.simulate_input("Which Jobs are running now?");
        cx.simulate_keystrokes("enter");
        redraw(cx);
        page.update(cx, |page, cx| page.scene("said", cx).expect("the Operator answers"));
        redraw(cx);
        let pilot = hue(Some("#5B8DEF"), cx);
        let who = page.update(cx, |page, cx| page.operator_pane(cx).and_then(|pane| pane.who)).expect("the thread is an Operator's");
        assert_eq!((who.name.as_ref(), who.hue), ("Pilot", pilot), "armada's Operator, in its accent");
        // What heads each reply the thread draws: the drawn header itself is held by the test on All, whose thread had rows before.
        let heads = cx.update(|_, cx| crate::job_view::operator_who(cx)).expect("the thread's replies are headed");
        assert_eq!((heads.name.as_ref(), heads.hue), ("Pilot", pilot));
        assert!(names(cx, gpui::Role::Heading).iter().any(|name| name == "Pilot"), "the head is its");
    }

    #[gpui::test]
    fn a_card_takes_the_accent_its_tag_names_and_bridges_own_where_it_names_none(cx: &mut TestAppContext) {
        let (page, cx) = two_operators(cx);
        let tagged = ipc::OperatorTag { project: "storefront".into(), name: "Till".into(), accent: Some("#E0A43A".into()) };
        let bare = ipc::OperatorTag { accent: None, ..tagged.clone() };
        let (till, own) = cx.update(|_, cx| {
            let page = page.read(cx);
            (page.who_of(Some(&tagged), cx.look()), page.who_of(Some(&bare), cx.look()))
        });
        assert_eq!(till.map(|who| who.hue), Some(hue(Some("#E0A43A"), cx)));
        let own = own.expect("a tag with no accent is still whose");
        assert_eq!(own.hue, hue(None, cx), "with no accent, Bridge's own");
        assert_eq!(own.project.as_ref(), "storefront");
        let card = bounds_named(cx, gpui::Role::Article, "storefront's main is red at 9f2c1e0").expect("storefront's red main is in front");
        let inside = cx.update(|window, cx| {
            let book = cx.default_global::<crate::labels::LabelBook>();
            book.drawn(window.window_handle().window_id()).iter().any(|one| one.role == gpui::Role::Group && one.name.as_ref() == "Operator Till" && card.contains(&one.bounds.center()))
        });
        assert!(inside, "the card's head names its Operator");
    }

    #[gpui::test]
    fn on_all_the_reply_stands_under_the_name_of_the_operator_that_answered(cx: &mut TestAppContext) {
        let (page, cx) = two_operators(cx);
        cx.update(|window, cx| crate::job_view::operator_focus(window, cx));
        cx.simulate_input("Is the coupon fix landed?");
        cx.simulate_keystrokes("enter");
        redraw(cx);
        let talk = page.update(cx, |page, _| page.mock_fleet().expect("the walk's Fleet").talks.last().cloned()).expect("the words went");
        assert_eq!(talk.project, None, "on All no project is named: Fleet decides whose");
        page.update(cx, |page, cx| page.scene("till-answers", cx).expect("Till answers"));
        redraw(cx);
        assert_eq!(cx.update(|_, cx| crate::job_view::operator_drawn_for(cx)).as_deref(), Some(scenes::STOREFRONT_SESSION), "the thread of the Operator that answered");
        let groups = names(cx, gpui::Role::Group);
        assert!(groups.iter().any(|name| name == "Reply from Till"), "its reply is under its name: {groups:?}");
        assert!(!groups.iter().any(|name| name == "Reply from Pilot"));
        assert!(cx.update(|_, cx| crate::job_view::operator_unechoed(cx)).is_empty(), "nothing is left waiting in the other thread");
    }

    #[gpui::test]
    fn the_which_project_cards_option_goes_out_as_his_pick(cx: &mut TestAppContext) {
        let (page, cx) = two_operators(cx);
        page.update(cx, |page, cx| page.scene("which-project", cx).expect("Fleet asks"));
        redraw(cx);
        assert_eq!(front(&page, cx), "fleet-card:which-1", "Fleet's card is in front");
        assert!(names(cx, gpui::Role::Button).iter().any(|name| name == "storefront, Its Operator hears this and nothing of the others"));
        page.update(cx, |page, cx| page.digit(2, cx));
        cx.run_until_parked();
        let pressed = page.update(cx, |page, _| page.mock_fleet().expect("the walk's Fleet").pressed.clone());
        let last = pressed.last().expect("a press");
        assert_eq!((last.id.as_str(), last.answer, last.option.as_deref()), ("fleet-card:which-1", OperatorAnswer::Yes, Some("storefront")));
    }

    #[gpui::test]
    fn one_card_is_in_front_and_four_wait_behind_it(cx: &mut TestAppContext) {
        let (page, cx) = open(cx);
        page.read_with(cx, |page, _| {
            assert_eq!(page.open_item().map(|turn| turn.id.as_str()), Some("turn:31"));
            assert_eq!(page.waiting().iter().map(|turn| turn.id.as_str()).collect::<Vec<_>>(), ["turn:32", "turn:33", "turn:34", "turn:35"]);
        });
    }

    #[gpui::test]
    fn a_press_on_an_option_settles_the_card_at_once_with_yes_and_that_option(cx: &mut TestAppContext) {
        let (page, cx) = open(cx);
        page.update(cx, |page, cx| {
            page.settle_option("turn:31", "Let both run", cx);
            assert_eq!(page.open_item().map(|turn| turn.id.as_str()), Some("turn:32"), "the next card is in front before Fleet answers");
        });
        cx.run_until_parked();
        page.update(cx, |page, _| {
            let pressed = page.mock_fleet().expect("the walk's Fleet").pressed.clone();
            assert_eq!(pressed.len(), 1);
            assert_eq!((pressed[0].id.as_str(), pressed[0].answer, pressed[0].option.as_deref()), ("turn:31", OperatorAnswer::Yes, Some("Let both run")));
            assert_eq!(page.waiting().len(), 3);
        });
    }

    #[gpui::test]
    fn a_click_on_the_operators_pick_settles_the_card_with_it(cx: &mut TestAppContext) {
        let (page, cx) = open(cx);
        let (label, name) = page.read_with(cx, |page, _| {
            let turn = page.open_item().expect("a card in front");
            let pick = face::pick_of(turn).map(|pick| pick.to_string()).unwrap_or_else(|| turn.item.options[0].label.clone());
            let option = turn.item.options.iter().find(|one| one.label == pick).expect("the pick is an option");
            let cost = option.description.clone().filter(|said| !said.is_empty()).map(SharedString::from);
            (pick.clone(), super::super::card::option_name(&pick.into(), cost.as_ref()))
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let at = cx.update(|window, cx| cx.default_global::<crate::labels::LabelBook>().find(window.window_handle().window_id(), gpui::Role::Button, &name).map(|drawn| drawn.bounds)).unwrap_or_else(|| panic!("{name} is drawn"));
        cx.simulate_click(at.center(), gpui::Modifiers::none());
        cx.run_until_parked();
        page.update(cx, |page, _| {
            let pressed = page.mock_fleet().expect("the walk's Fleet").pressed.clone();
            assert_eq!(pressed.first().and_then(|one| one.option.as_deref()), Some(label.as_str()), "the pick's press goes out with the pick");
        });
    }

    #[gpui::test]
    fn a_number_settles_the_option_in_that_place_and_yes_takes_the_operators_pick(cx: &mut TestAppContext) {
        let (page, cx) = open(cx);
        page.update(cx, |page, cx| page.digit(3, cx));
        cx.run_until_parked();
        page.update(cx, |page, _| {
            let pressed = page.mock_fleet().expect("the walk's Fleet").pressed.clone();
            assert_eq!(pressed[0].option.as_deref(), Some("Hand Pocket's change to Jobs screens"));
        });
        page.update_in(cx, |page, window, cx| page.answer(OperatorAnswer::Yes, window, cx));
        cx.run_until_parked();
        page.update(cx, |page, _| {
            let pressed = page.mock_fleet().expect("the walk's Fleet").pressed.clone();
            assert_eq!(pressed[1].id, "turn:32");
            assert!(pressed[1].option.is_some(), "Yes sends the card's pick");
        });
    }

    #[gpui::test]
    fn a_refused_press_puts_the_card_back_in_front_with_fleets_why(cx: &mut TestAppContext) {
        let (page, cx) = open(cx);
        page.update(cx, |page, cx| {
            page.mock_fleet().expect("the walk's Fleet").fail_answer = Some(Failed::Refused("The Operator could not settle the card.".into()));
            page.digit(1, cx);
        });
        cx.run_until_parked();
        assert_eq!(front(&page, cx), "turn:31");
        page.read_with(cx, |page, _| assert_eq!(page.refused.as_ref().map(|(id, why)| (id.as_str(), why.as_ref())), Some(("turn:31", "The Operator could not settle the card."))));
    }

    #[gpui::test]
    fn a_waiting_card_comes_to_the_front_and_the_one_it_replaced_waits(cx: &mut TestAppContext) {
        let (page, cx) = open(cx);
        page.update(cx, |page, cx| page.bring("turn:34", cx));
        assert_eq!(front(&page, cx), "turn:34");
        page.read_with(cx, |page, _| assert!(page.waiting().iter().any(|turn| turn.id == "turn:31")));
    }

    #[gpui::test]
    fn discuss_tags_the_box_with_the_card_and_leaves_the_card_in_front(cx: &mut TestAppContext) {
        let (page, cx) = open(cx);
        redraw(cx);
        page.update_in(cx, |page, window, cx| page.discuss(window, cx));
        let tagged = cx.update(|_, cx| crate::job_view::operator_tagged(cx));
        assert_eq!(tagged.map(|(id, title)| (id, title.to_string())), Some(("turn:31".to_string(), "Two Jobs are changing paging.rs".to_string())));
        assert_eq!(front(&page, cx), "turn:31");
        redraw(cx);
        assert!(drawn(cx, gpui::Role::Group, "About Two Jobs are changing paging.rs"), "the tag chip stands in the box");
        assert!(cx.update(|window, cx| crate::job_view::operator_has_keys(window, cx)), "the box has the keys");
    }

    #[gpui::test]
    fn a_talk_about_a_card_goes_to_the_operator_with_its_id_and_folds_the_card(cx: &mut TestAppContext) {
        let (page, cx) = open(cx);
        page.update_in(cx, |page, window, cx| page.talk_about(said("Why hold Pocket?", Some("turn:31")), "turn:31".into(), 1, window, cx));
        page.update(cx, |page, _| {
            assert_eq!(page.talk.as_ref().map(|talk| talk.about.as_str()), Some("turn:31"));
            assert_eq!(page.mock_fleet().expect("the walk's Fleet").heard, vec![("Why hold Pocket?".to_string(), Some("turn:31".to_string()))]);
        });
    }

    #[gpui::test]
    fn a_talk_about_no_card_goes_with_no_id_settles_nothing_and_its_answer_follows_in_the_talk(cx: &mut TestAppContext) {
        let (page, cx) = open(cx);
        redraw(cx);
        cx.update(|window, cx| crate::job_view::operator_focus(window, cx));
        cx.simulate_input("Which Jobs are running now?");
        cx.simulate_keystrokes("enter");
        redraw(cx);
        page.update(cx, |page, _| {
            assert!(page.talk.is_none(), "no card is talked about");
            assert_eq!(page.mock_fleet().expect("the walk's Fleet").heard, vec![("Which Jobs are running now?".to_string(), None)]);
        });
        let waiting = cx.update(|_, cx| crate::job_view::operator_unechoed(cx));
        assert_eq!(waiting, ["Which Jobs are running now?"], "his words show at once, before the thread echoes them");
        assert!(!names(cx, gpui::Role::Splitter).iter().any(|name| name.starts_with("About:")), "with no About row");
        page.update(cx, |page, cx| page.scene("said", cx).expect("the Operator answers"));
        redraw(cx);
        assert!(cx.update(|_, cx| crate::job_view::operator_unechoed(cx)).is_empty(), "echoed, his words are the thread's, once");
        page.update(cx, |page, _| {
            assert!(page.talk_cards().is_empty(), "no card is raised");
            assert_eq!(page.open_item().map(|turn| turn.id.as_str()), Some("turn:31"), "the card in front stands");
            assert!(page.mock_fleet().expect("the walk's Fleet").pressed.is_empty());
        });
    }

    #[gpui::test]
    fn a_picture_he_sends_the_operator_is_drawn_under_his_words_in_the_talk(cx: &mut TestAppContext) {
        let (page, cx) = open(cx);
        let mut talk = said("This toast is wrong", None);
        talk.attachments = vec![ipc::SessionUpload { name: "Pasted file.png".into(), media_type: "image/png".into(), data: String::new() }];
        page.update_in(cx, |page, window, cx| page.talk_loose(talk, 1, window, cx));
        page.update(cx, |page, cx| page.scene("said", cx).expect("the Operator answers"));
        redraw(cx);
        assert!(drawn(cx, gpui::Role::Button, "Pasted file.png"), "the picture is drawn under his words, as on a Job's thread");
    }

    /// The Operator's thread as the page's mock Fleet holds it: his words, a run of tool calls, then its reply.
    fn thread_with_calls() -> Vec<ipc::ThreadItem> {
        let talk = |id: &str, from: &str, text: &str| serde_json::json!({ "kind": "row", "row": { "kind": "message", "id": id, "at": "2026-11-11T13:09:00-05:00", "from": { "kind": from }, "text": text } });
        let calls = serde_json::json!({ "kind": "calls", "id": "t1", "names": ["Read", "Bash"], "rows": [
            { "kind": "tool", "id": "t1", "at": "2026-11-11T13:09:10-05:00", "text": "Read /jobs/mock-04/plan.md" },
            { "kind": "tool", "id": "t2", "at": "2026-11-11T13:09:12-05:00", "text": "Bash ls /jobs" },
        ] });
        [talk("op-100", "you", "What is Pocket doing?"), calls, talk("op-101", "agent", "Pocket is waiting on the paging.rs Job.")]
            .into_iter()
            .map(|item| ipc::decode::<ipc::ThreadItem>("ThreadItem", item.to_string().as_bytes()).expect("a thread item decodes"))
            .collect()
    }

    #[gpui::test]
    fn tool_calls_the_operator_made_are_drawn_folded_in_its_thread_and_a_press_opens_them(cx: &mut TestAppContext) {
        let (page, cx) = open(cx);
        page.update(cx, |page, cx| {
            page.mock_fleet().expect("the walk's Fleet").thread.items = thread_with_calls();
            cx.notify();
        });
        redraw(cx);
        let folded = "Tool calls: Read, Bash";
        let talk = bounds_named(cx, gpui::Role::Log, "Talk with the Operator").expect("the talk is drawn");
        let calls = bounds_named(cx, gpui::Role::Button, folded).expect("the run of calls is one folded line in the talk");
        assert!(calls.top() >= talk.top() && calls.bottom() <= talk.bottom(), "the line is in the Operator's talk: {calls:?} in {talk:?}");
        assert!(!drawn(cx, gpui::Role::Row, "Read plan.md") && !drawn(cx, gpui::Role::Row, "Ran ls"), "folded, none of its calls has a line of its own");
        cx.simulate_click(calls.center(), gpui::Modifiers::none());
        redraw(cx);
        assert!(drawn(cx, gpui::Role::Row, "Read plan.md") && drawn(cx, gpui::Role::Row, "Ran ls"), "a press opens each call on its own line");
    }

    /// The posts the mock Fleet took, as (path, body), oldest first.
    fn posted(cx: &mut VisualTestContext) -> Vec<(String, String)> {
        cx.update(|_, cx| crate::job_view::posted_to_mock(cx))
    }

    #[gpui::test]
    fn stop_in_the_operators_box_while_it_writes_stops_its_session_and_nothing_else(cx: &mut TestAppContext) {
        let (page, cx) = pane_of(None, false, cx);
        redraw(cx);
        assert!(page.read_with(cx, |page, _| page.session.as_ref().is_some_and(|session| matches!(session.hosted.as_ref().map(|hosted| &hosted.turn), Some(ipc::SessionTurn::Working { .. })))), "the Operator is writing");
        let stop = bounds_named(cx, gpui::Role::Button, "Stop").expect("Stop is drawn in the box's bar while the Operator writes");
        let talk = bounds_named(cx, gpui::Role::Log, "Talk with the Operator").expect("the talk is drawn");
        assert!(stop.top() >= talk.bottom(), "Stop is in the box's bar under the talk: {stop:?} under {talk:?}");
        cx.simulate_click(stop.center(), gpui::Modifiers::none());
        cx.run_until_parked();
        let posted = posted(cx);
        assert_eq!(posted.iter().map(|(path, _)| path.as_str()).collect::<Vec<_>>(), ["/sessions/stop"], "Stop only stops: it does not end or close the session");
        let stopped = ipc::decode::<ipc::StopSession>("StopSession", posted[0].1.as_bytes()).expect("the body reads back");
        assert_eq!(stopped.session_id.as_str(), "mock-op", "it is the Operator's session that stops, not the Job open behind the page");
    }

    #[gpui::test]
    fn stop_is_not_drawn_in_the_operators_box_while_it_is_idle(cx: &mut TestAppContext) {
        let (page, cx) = pane_of(None, false, cx);
        redraw(cx);
        assert!(drawn(cx, gpui::Role::Button, "Stop"), "it is drawn while the Operator writes");
        page.update(cx, |page, cx| page.scene("watching", cx).expect("the Operator is between turns"));
        redraw(cx);
        assert!(drawn(cx, gpui::Role::Button, "Send"), "the box is still drawn");
        assert!(!drawn(cx, gpui::Role::Button, "Stop"), "Stop goes when the Operator is between turns");
    }

    #[gpui::test]
    fn picking_a_model_on_the_operators_chip_saves_models_operator_and_tunes_its_session_on_that_model(cx: &mut TestAppContext) {
        let (_, cx) = pane_of(None, false, cx);
        redraw(cx);
        let chip = bounds_named(cx, gpui::Role::Button, "Model Opus 5.5, effort auto").expect("the Operator's model chip is drawn in its box");
        cx.simulate_click(chip.center(), gpui::Modifiers::none());
        redraw(cx);
        let haiku = bounds_named(cx, gpui::Role::MenuItemCheckBox, "Haiku 5").expect("the picker offers Haiku");
        cx.simulate_click(haiku.center(), gpui::Modifiers::none());
        redraw(cx);
        let posted = posted(cx);
        let at = |route: &str| posted.iter().position(|(path, _)| path == route).unwrap_or_else(|| panic!("{route} was posted: {:?}", posted.iter().map(|(path, _)| path).collect::<Vec<_>>()));
        let saved = ipc::decode::<ipc::SaveSettings>("SaveSettings", posted[at("/settings/save")].1.as_bytes()).expect("the body reads back");
        assert_eq!(
            saved.changes.into_iter().collect::<Vec<_>>(),
            [
                ("effort.operator".to_string(), Some(ipc::SettingValue::Text("harness default".into()))),
                ("models.operator".to_string(), Some(ipc::SettingValue::Text("haiku".into()))),
            ],
            "the settings Settings shows are the Operator's, named, and the effort is the harness's own while none is picked"
        );
        let tuned = ipc::decode::<ipc::TuneSession>("TuneSession", posted[at("/sessions/tune")].1.as_bytes()).expect("the body reads back");
        assert_eq!((tuned.session_id.as_str(), tuned.model.as_deref()), ("mock-op", Some("haiku")), "the session running now is tuned on the model named");
        assert!(at("/settings/save") < at("/sessions/tune"), "the setting is saved before the session restarts on it");
    }

    #[gpui::test]
    fn a_send_carries_the_card_tag_and_the_attached_files_to_the_operator(cx: &mut TestAppContext) {
        let (page, cx) = pane_of(None, false, cx);
        redraw(cx);
        page.update_in(cx, |page, window, cx| page.discuss(window, cx));
        redraw(cx);
        let attach = bounds_named(cx, gpui::Role::Button, "Attach file").expect("the box's Attach is drawn");
        cx.simulate_click(attach.center(), gpui::Modifiers::none());
        redraw(cx);
        cx.update(|window, cx| crate::job_view::operator_focus(window, cx));
        cx.simulate_input("Why hold Pocket?");
        cx.simulate_keystrokes("enter");
        redraw(cx);
        page.update(cx, |page, _| {
            let fleet = page.mock_fleet().expect("the walk's Fleet");
            assert_eq!(fleet.heard, vec![("Why hold Pocket?".to_string(), Some("turn:31".to_string()))], "his words go with the card's id");
            assert_eq!(fleet.heard_files.iter().map(|file| (file.name.as_str(), file.media_type.as_str())).collect::<Vec<_>>(), [("sample.rs", "text/plain"), ("Pasted file.png", "image/png")], "and with the files he attached");
        });
    }

    #[gpui::test]
    fn a_card_the_operator_raises_in_the_talk_is_drawn_in_it_and_settling_it_ends_the_talk(cx: &mut TestAppContext) {
        let (page, cx) = open(cx);
        page.update_in(cx, |page, window, cx| page.talk_about(said("Why hold Pocket?", Some("turn:31")), "turn:31".into(), 1, window, cx));
        page.update(cx, |page, cx| page.scene("said", cx).expect("the Operator answers"));
        redraw(cx);
        let raised = page.read_with(cx, |page, _| {
            assert_eq!(page.talk_cards().iter().map(|turn| turn.id.as_str()).collect::<Vec<_>>(), ["turn:36"]);
            assert_eq!(page.waiting().len(), 4, "the raised card does not wait in line");
            page.talk_cards().first().map(|turn| face::card_title(turn).to_string()).expect("a raised card")
        });
        assert!(names(cx, gpui::Role::Splitter).iter().any(|name| name.starts_with("About: ")), "the About row stands over his words");
        assert!(drawn(cx, gpui::Role::Article, &raised), "the card it raised is drawn in the talk");
        page.update(cx, |page, cx| page.digit(2, cx));
        cx.run_until_parked();
        page.update(cx, |page, _| {
            assert!(page.talk.is_none(), "the talk ends with its card");
            assert_eq!(page.mock_fleet().expect("the walk's Fleet").pressed[0].id, "turn:36");
            assert_eq!(page.open_item().map(|turn| turn.id.as_str()), Some("turn:32"), "the card it was about is settled too, and the next is in front");
        });
    }

    #[gpui::test]
    fn snooze_takes_the_card_out_of_line_and_a_refusal_brings_it_back(cx: &mut TestAppContext) {
        let (page, cx) = open(cx);
        page.update(cx, |page, cx| page.later(None, cx));
        cx.run_until_parked();
        assert_eq!(front(&page, cx), "turn:32");
        page.update(cx, |page, cx| {
            page.mock_fleet().expect("the walk's Fleet").refuse_later = Some("That time has passed. Pick a later one.".into());
            page.later(None, cx);
        });
        cx.run_until_parked();
        assert_eq!(front(&page, cx), "turn:32");
        page.read_with(cx, |page, _| assert_eq!(page.refused.as_ref().map(|(id, _)| id.as_str()), Some("turn:32")));
    }

    #[gpui::test]
    fn a_value_for_what_the_operator_does_unasked_is_set_and_a_refusal_says_why(cx: &mut TestAppContext) {
        let (page, cx) = open(cx);
        page.update(cx, |page, cx| page.set_acts("armada".into(), Some(OperatorActs::OnlyWhenTold), cx));
        cx.run_until_parked();
        page.read_with(cx, |page, _| assert_eq!(acts_of(page, "armada"), Some(OperatorActs::OnlyWhenTold)));
        page.update(cx, |page, cx| {
            page.mock_fleet().expect("the walk's Fleet").refuse_acts = Some("No project has that id".into());
            page.set_acts("armada".into(), Some(OperatorActs::ActThenTell), cx);
        });
        cx.run_until_parked();
        page.read_with(cx, |page, _| {
            assert_eq!(acts_of(page, "armada"), Some(OperatorActs::OnlyWhenTold), "the value stays");
            assert!(page.acts_refused.is_some());
        });
    }

    #[gpui::test]
    fn on_all_the_chip_is_for_every_project_and_its_menu_sets_the_project_a_pick_is_under(cx: &mut TestAppContext) {
        let (page, cx) = open(cx);
        page.read_with(cx, |page, cx| {
            assert!(page.acts_on_all(cx), "the walk's window is on All");
            assert!(page.acts_project(cx).is_none(), "no project stands for All");
        });
        page.update_in(cx, |page, window, cx| {
            page.drawn.borrow_mut().insert("acts", Bounds::default());
            page.open_acts(window, cx);
        });
        let menu = page.read_with(cx, |page, cx| {
            let (menu, _) = page.acts_menu.as_ref().expect("the menu is open");
            // Each project is a header with its three values under it.
            let entries = &menu.read(cx).entries;
            assert_eq!(entries.len(), 8);
            assert!(matches!(entries[0], Entry::Label("armada")) && matches!(entries[4], Entry::Label("storefront")));
            assert!(matches!(&entries[1], Entry::Row(row) if row.ticked == Some(true)), "armada's Act then tell is ticked where it is set");
            assert!(matches!(&entries[5], Entry::Row(row) if row.ticked == Some(false)), "storefront has none set");
            menu.clone()
        });
        menu.update(cx, |_, cx| cx.emit(Picked::Entry { id: "storefront:only_when_told", keep: false }));
        cx.run_until_parked();
        page.read_with(cx, |page, _| {
            assert_eq!(acts_of(page, "storefront"), Some(OperatorActs::OnlyWhenTold));
            assert_eq!(acts_of(page, "armada"), Some(OperatorActs::ActThenTell), "the other project is not touched");
        });
    }

    #[gpui::test]
    fn next_up_counts_the_queue_and_the_kept_ideas_and_an_idea_comes_to_the_front(cx: &mut TestAppContext) {
        let (page, cx) = open(cx);
        page.read_with(cx, |page, cx| {
            assert_eq!(page.next_count(cx), 7, "four queued cards and three kept ideas");
            assert_eq!(page.ideas(cx).iter().map(|idea| idea.id.as_str()).collect::<Vec<_>>(), ["idea:3", "idea:2", "idea:1"], "newest first");
        });
        page.update(cx, |page, cx| page.bring_idea("idea:2", cx));
        page.read_with(cx, |page, cx| assert_eq!(page.front_idea(cx).map(|idea| idea.id), Some("idea:2".to_string())));
        // An idea has no Snooze: the card behind it stays where it is.
        page.update(cx, |page, cx| page.later(None, cx));
        assert_eq!(front(&page, cx), "turn:31");
        // Esc puts the Operator's own card back.
        page.update_in(cx, |page, window, cx| page.on_act(&Act { id: "close", slot: 0, digit: None }, window, cx));
        page.read_with(cx, |page, cx| assert!(page.front_idea(cx).is_none()));
        // A press on a queued card brings it in place of the idea.
        page.update(cx, |page, cx| page.bring_idea("idea:1", cx));
        page.update(cx, |page, cx| page.bring("turn:34", cx));
        page.read_with(cx, |page, cx| assert!(page.front_idea(cx).is_none()));
        assert_eq!(front(&page, cx), "turn:34");
    }

    #[gpui::test]
    fn an_ideas_first_option_starts_it_and_its_second_removes_it(cx: &mut TestAppContext) {
        let (page, cx) = open(cx);
        let parked = page.read_with(cx, |page, _| page.parked.clone());
        let asked = std::rc::Rc::new(RefCell::new(Vec::new()));
        let seen = asked.clone();
        let _held = cx.update(|_, cx| cx.subscribe(&parked, move |_, event: &ParkedAsked, _| seen.borrow_mut().push(event.clone())));
        page.update(cx, |page, cx| page.bring_idea("idea:2", cx));
        page.update(cx, |page, cx| page.digit(1, cx));
        assert!(matches!(asked.borrow().as_slice(), [ParkedAsked::Start(idea)] if idea.id == "idea:2"));
        page.update(cx, |page, cx| page.digit(2, cx));
        cx.run_until_parked();
        assert!(matches!(asked.borrow().as_slice(), [ParkedAsked::Start(_), ParkedAsked::Remove(id)] if id == "idea:2"));
        page.read_with(cx, |page, cx| {
            assert!(page.ideas(cx).iter().all(|idea| idea.id != "idea:2"), "Fleet let it go");
            assert!(page.front_idea(cx).is_none(), "so the Operator's card is back in front");
            assert!(page.idea_front.is_none(), "and its keys, Snooze and Discuss are live again, not held off by the idea that went");
        });
        assert_eq!(front(&page, cx), "turn:31");
    }

    #[gpui::test]
    fn next_up_opens_and_folds_and_takes_the_keys_in(cx: &mut TestAppContext) {
        let (page, cx) = open(cx);
        page.read_with(cx, |page, _| assert!(!page.next_open, "folded until he opens it"));
        page.update_in(cx, |page, window, cx| page.toggle_next(window, cx));
        cx.run_until_parked();
        page.read_with(cx, |page, _| assert!(page.next_open));
        let inside = page.update_in(cx, |page, window, cx| page.next_group.contains_focused(window, cx));
        assert!(inside, "the keys are in it");
        page.update_in(cx, |page, window, cx| page.close_next(window, cx));
        page.read_with(cx, |page, _| assert!(!page.next_open));
    }

    /// Whether an element of that role and name was drawn in the window.
    fn drawn(cx: &mut VisualTestContext, role: gpui::Role, name: &str) -> bool {
        cx.update(|window, cx| cx.default_global::<crate::labels::LabelBook>().find(window.window_handle().window_id(), role, name).is_some())
    }

    fn working_ids(page: &Entity<OperatorPageView>, cx: &mut VisualTestContext) -> Vec<String> {
        page.read_with(cx, |page, _| page.working().iter().map(|turn| turn.id.clone()).collect())
    }

    #[gpui::test]
    fn a_press_moves_the_card_to_working_at_once_with_his_option_and_no_steps(cx: &mut TestAppContext) {
        let (page, cx) = open(cx);
        assert_eq!(working_ids(&page, cx), ["turn:30"], "the Operator is working on one card already");
        page.update(cx, |page, cx| {
            page.settle_option("turn:31", "Let both run", cx);
            // Before Fleet has answered: the card is in the feed, out of the queue, and the next is in front.
            let held = page.working().first().expect("the card is working");
            assert_eq!(held.id, "turn:31");
            let card = held.card.as_ref().expect("a card");
            assert_eq!(card.picked.as_ref().map(|picked| picked.option.as_str()), Some("Let both run"));
            assert!(card.steps.is_empty() && card.returned.is_none());
            assert!(page.items().iter().all(|turn| turn.id != "turn:31"));
            assert_eq!(page.open_item().map(|turn| turn.id.as_str()), Some("turn:32"));
        });
        cx.run_until_parked();
        assert_eq!(working_ids(&page, cx), ["turn:31", "turn:30"], "Fleet's page keeps it, newest pick first");
        assert_eq!(front(&page, cx), "turn:32");
    }

    #[gpui::test]
    fn a_refused_press_takes_the_card_out_of_working_and_puts_it_back_in_front(cx: &mut TestAppContext) {
        let (page, cx) = open(cx);
        page.update(cx, |page, cx| {
            page.mock_fleet().expect("the walk's Fleet").fail_answer = Some(Failed::Refused("The Operator could not settle the card.".into()));
            page.digit(1, cx);
            assert_eq!(page.working().first().map(|turn| turn.id.as_str()), Some("turn:31"), "working until Fleet says no");
        });
        cx.run_until_parked();
        assert_eq!(working_ids(&page, cx), ["turn:30"]);
        assert_eq!(front(&page, cx), "turn:31");
        page.read_with(cx, |page, _| assert_eq!(page.refused.as_ref().map(|(id, why)| (id.as_str(), why.as_ref())), Some(("turn:31", "The Operator could not settle the card."))));
    }

    #[gpui::test]
    fn a_card_that_came_back_is_in_front_with_a_did_not_settle_chip_and_its_why_first_and_a_press_picks_it_anew(cx: &mut TestAppContext) {
        let (page, cx) = open(cx);
        page.update(cx, |page, cx| page.scene("returns", cx).expect("the Operator reports it failed"));
        cx.run_until_parked();
        assert_eq!(front(&page, cx), "turn:30", "a card that came back takes the front");
        assert!(drawn(cx, gpui::Role::Article, "Retry the flaky login test or skip it"));
        assert!(drawn(cx, gpui::Role::Status, "You picked Retry it once. The retry Job stopped before it finished"), "its why leads the read");
        assert!(working_ids(&page, cx).is_empty());
        page.read_with(cx, |page, _| {
            let turn = page.open_item().expect("a card in front");
            assert_eq!(face::kind_of(turn).word, "Did not settle");
            assert_eq!(face::kind_of(turn).hue, crate::look::token::STATUS_COMPLETED_FAILED, "in the danger hue");
            assert_eq!(face::returned_lead(turn).as_deref(), Some("You picked Retry it once. The retry Job stopped before it finished"));
            assert!(page.waiting().iter().any(|turn| turn.id == "turn:31"), "the card it replaced waits");
        });
        // Its options are live: a press picks it anew, with the steps and the reason cleared.
        page.update(cx, |page, cx| {
            page.digit(2, cx);
            let card = page.working().first().and_then(|turn| turn.card.as_ref()).expect("working again");
            assert_eq!(card.picked.as_ref().map(|picked| picked.option.as_str()), Some("Skip it for now"));
            assert!(card.steps.is_empty() && card.returned.is_none());
        });
        cx.run_until_parked();
        page.update(cx, |page, _| assert_eq!(page.mock_fleet().expect("the walk's Fleet").pressed[0].id, "turn:30"));
    }

    #[gpui::test]
    fn a_press_on_a_working_row_brings_the_card_to_the_front_read_only_and_esc_puts_the_front_card_back(cx: &mut TestAppContext) {
        let (page, cx) = open(cx);
        assert!(drawn(cx, gpui::Role::Button, "Retry it once, Retry the flaky login test or skip it"), "the working row is in the feed");
        assert!(!drawn(cx, gpui::Role::Article, "Retry the flaky login test or skip it"));
        page.update(cx, |page, cx| page.bring_working("turn:30", cx));
        cx.run_until_parked();
        assert!(drawn(cx, gpui::Role::Article, "Retry the flaky login test or skip it"), "its card is drawn in front");
        assert!(drawn(cx, gpui::Role::ListItem, "Retry it once, About 5 min of a slot, picked"), "his pick is marked");
        assert!(drawn(cx, gpui::Role::ListItem, "The retry Job is running"), "its steps are drawn");
        page.read_with(cx, |page, _| {
            let turn = page.front_working().expect("the working card is in front");
            assert_eq!((turn.id.as_str(), turn.card.as_ref().map(|card| card.steps.len())), ("turn:30", Some(2)));
        });
        // Picked already: no press settles it.
        page.update(cx, |page, cx| page.digit(1, cx));
        page.update_in(cx, |page, window, cx| page.answer(OperatorAnswer::Yes, window, cx));
        cx.run_until_parked();
        page.update(cx, |page, _| assert!(page.mock_fleet().expect("the walk's Fleet").pressed.is_empty()));
        assert_eq!(working_ids(&page, cx), ["turn:30"]);
        page.update_in(cx, |page, window, cx| page.on_act(&Act { id: "close", slot: 0, digit: None }, window, cx));
        page.read_with(cx, |page, _| assert!(page.front_working().is_none()));
        assert_eq!(front(&page, cx), "turn:31");
    }

    // -- the status card ---------------------------------------------------------------------------

    fn record(wire: &str) -> ipc::SessionRecord {
        let mut all = ipc::decode::<std::collections::BTreeMap<String, ipc::SessionRecord>>("the Operator's sessions", include_bytes!("../../fixtures/operator-session.json")).expect("the fixture decodes");
        all.remove(wire).expect("a record in that state")
    }

    #[test]
    fn the_state_is_read_from_the_shape_of_the_operators_session_record() {
        use super::super::status::{session_of, status_of, Status};
        let now = scenes::now();
        // A turn running is Working, and the line says what Fleet saw it doing with how long the turn has run.
        let working = record("working");
        assert_eq!(status_of(Some(&working)), Status::Working { since: "2026-11-11T12:58:00-05:00".into(), doing: Some("Reading the live Jobs".into()) });
        assert_eq!(status_of(Some(&working)).line(now), "Reading the live Jobs, for 7m");
        assert_eq!(status_of(Some(&working)).chip().0, "Working");
        // With no activity it says it is in a turn.
        let mut quiet = working.clone();
        quiet.activity = None;
        assert_eq!(status_of(Some(&quiet)).line(now), "In a turn, for 7m");
        // Between turns is Watching, from when Fleet last heard, else the last turn, else the last time it saw the session.
        let watching = record("watching");
        assert_eq!(status_of(Some(&watching)).line(now), "Between turns. Last heard from 14m ago");
        let mut heard = watching.clone();
        heard.last_heard_at = Some(ipc::Instant::carried("2026-11-11T13:00:00-05:00"));
        assert_eq!(status_of(Some(&heard)).line(now), "Between turns. Last heard from 5m ago", "a word heard counts first");
        let mut seen = watching.clone();
        seen.last_turn_at = None;
        assert_eq!(status_of(Some(&seen)).line(now), "Between turns. Last heard from 13m ago", "the last time Fleet saw it is the last resort");
        assert_eq!(status_of(Some(&watching)).chip().0, "Watching");
        // Stopped by its standing, by a stop Fleet recorded, or by its session having ended.
        let stopped = record("stopped");
        assert_eq!(status_of(Some(&stopped)).title(now), "The Operator stopped 25m ago");
        assert_eq!(status_of(Some(&stopped)).line(now), "Its process ended");
        assert_eq!(status_of(Some(&stopped)).chip().0, "Stopped");
        let mut by_standing = watching.clone();
        by_standing.standing = Some(ipc::SessionStanding::Stopped);
        assert!(matches!(status_of(Some(&by_standing)), Status::Stopped { .. }));
        let mut by_record = watching.clone();
        by_record.stopped = stopped.stopped.clone();
        assert!(matches!(status_of(Some(&by_record)), Status::Stopped { .. }));
        let mut ended = watching.clone();
        ended.state = ipc::SessionState::Ended;
        assert_eq!(status_of(Some(&ended)).line(now), "Its session ended");
        // Stopped wins over a turn that is still set.
        let mut both = working.clone();
        both.stopped = stopped.stopped.clone();
        assert!(matches!(status_of(Some(&both)), Status::Stopped { .. }));
        // No session yet is Starting, with a neutral chip and no button.
        assert_eq!(status_of(None), Status::Starting);
        assert_eq!(status_of(None).line(now), "Fleet is starting its session");
        // Among Fleet's Jobs the Operator's live session is the one read, over an ended one that was seen later.
        let mut old = watching.clone();
        old.id = ipc::SessionId::carried("old-op");
        old.state = ipc::SessionState::Ended;
        old.last_seen_at = ipc::Instant::carried("2026-11-11T13:00:00-05:00");
        let mut other = watching.clone();
        other.id = ipc::SessionId::carried("a-job");
        other.operator = false;
        let held = [other, old, watching];
        assert_eq!(session_of(&held).map(|job| job.id.as_str()), Some("mock-op"));
        assert_eq!(session_of(&held[..2]).map(|job| job.id.as_str()), Some("old-op"), "an ended session is the one left to read");
        assert_eq!(session_of(&held[..1]), None);
    }

    #[gpui::test]
    fn with_nothing_in_front_a_status_card_stands_in_its_place_in_each_state(cx: &mut TestAppContext) {
        let (page, cx) = open(cx);
        assert!(!drawn(cx, gpui::Role::Region, "Nothing needs you"), "a card in front leaves no status card");
        for (scene, line, title) in [
            ("quiet", "Reading the live Jobs, for 7m", "Nothing needs you"),
            ("watching", "Between turns. Last heard from 14m ago", "Nothing needs you"),
            ("stopped", "Its process ended", "The Operator stopped 25m ago"),
        ] {
            page.update(cx, |page, cx| page.scene(scene, cx).expect("a scene"));
            cx.run_until_parked();
            assert!(page.read_with(cx, |page, _| page.open_item().is_none()), "{scene}");
            assert!(drawn(cx, gpui::Role::Region, title), "{scene}: {title}");
            assert!(drawn(cx, gpui::Role::Status, line), "{scene}: {line}");
        }
        assert!(drawn(cx, gpui::Role::Button, "Restart the Operator"), "the stopped card offers Restart");
        page.update(cx, |page, cx| page.scene("watching", cx).expect("a scene"));
        cx.run_until_parked();
        page.read_with(cx, |page, _| assert!(matches!(page.status(), super::super::status::Status::Watching { .. }) && page.session_id().is_some()));
    }

    #[gpui::test]
    fn the_last_act_is_the_newest_feed_entry_and_the_line_is_left_out_when_the_feed_is_empty(cx: &mut TestAppContext) {
        let (page, cx) = open(cx);
        page.update(cx, |page, cx| page.scene("quiet", cx).expect("a scene"));
        cx.run_until_parked();
        assert!(drawn(cx, gpui::Role::Status, "Last act 1m ago: Fix desktop_unit after #412"), "the feed's first entry, with its age");
        // A newer entry replaces it, and a merged pull request says its number.
        page.update(cx, |page, cx| {
            let mut read = page.page.clone().expect("the page is read");
            read.feed.insert(0, ipc::operator_page::OperatorFeedEntry { at: ipc::Instant::carried("2026-11-11T13:05:00-05:00"), kind: ipc::operator_page::OperatorFeedKind::Merged, title: "Slot meter".into(), session_id: None, number: Some("3414".into()), said: None, operator: None });
            page.set_page(read, cx);
        });
        cx.run_until_parked();
        assert!(drawn(cx, gpui::Role::Status, "Last act <1m ago: #3414 Slot meter"));
        page.update(cx, |page, cx| {
            let mut read = page.page.clone().expect("the page is read");
            read.feed.clear();
            page.set_page(read, cx);
        });
        cx.run_until_parked();
        // With no entry there is nothing to say: the card stands without the line.
        page.read_with(cx, |page, _| assert!(page.page.as_ref().and_then(|page| page.feed.first()).is_none()));
        assert!(drawn(cx, gpui::Role::Region, "Nothing needs you"));
    }

    /// The page as Fleet reads it with `session_id` and `talk_session_id` as given, and the Operator's record as given.
    fn sessions(page: &Entity<OperatorPageView>, cx: &mut VisualTestContext, live: Option<&str>, talk: Option<&str>, record: Option<ipc::SessionRecord>) {
        page.update(cx, |page, cx| {
            let mut read = page.page.clone().expect("the page is read");
            read.session_id = live.map(SessionId::carried);
            read.talk_session_id = talk.map(SessionId::carried);
            page.session = record;
            page.set_page(read, cx);
        });
        redraw(cx);
    }

    fn pane_key(page: &Entity<OperatorPageView>, cx: &mut VisualTestContext) -> Option<String> {
        page.update(cx, |page, cx| page.operator_pane(cx).map(|pane| pane.session.to_string()))
    }

    #[gpui::test]
    fn with_the_switch_on_and_no_operator_session_at_all_the_talk_and_its_box_are_drawn_and_take_words(cx: &mut TestAppContext) {
        let (page, cx) = open(cx);
        sessions(&page, cx, None, None, None);
        assert_eq!(pane_key(&page, cx).as_deref(), Some(crate::job_view::UNSTARTED), "the talk is drawn with no session to read");
        assert_eq!(cx.update(|_, cx| crate::job_view::operator_drawn_for(cx)).as_deref(), Some(crate::job_view::UNSTARTED));
        cx.update(|window, cx| crate::job_view::operator_focus(window, cx));
        redraw(cx);
        assert!(cx.update(|window, cx| crate::job_view::operator_has_keys(window, cx)), "the box is drawn and has the keys");
        cx.simulate_input("Are you there?");
        cx.simulate_keystrokes("enter");
        redraw(cx);
        page.update(cx, |page, _| assert_eq!(page.mock_fleet().expect("the walk's Fleet").heard, vec![("Are you there?".to_string(), None)], "his words go to Fleet, which starts a session for them"));
    }

    #[gpui::test]
    fn with_no_session_running_the_talk_is_the_newest_sessions_and_its_box_stays(cx: &mut TestAppContext) {
        let (page, cx) = open(cx);
        let mut ended = scenes::session("stopped");
        ended.id = SessionId::carried("old-op");
        ended.state = ipc::SessionState::Ended;
        sessions(&page, cx, None, Some("old-op"), Some(ended));
        assert_eq!(pane_key(&page, cx).as_deref(), Some("old-op"), "the talk is the ended session's thread");
        assert_eq!(cx.update(|_, cx| crate::job_view::operator_drawn_for(cx)).as_deref(), Some("old-op"));
        cx.update(|window, cx| crate::job_view::operator_focus(window, cx));
        redraw(cx);
        assert!(cx.update(|window, cx| crate::job_view::operator_has_keys(window, cx)), "an ended session's box is still drawn");
        // A live session takes its place once Fleet names one.
        sessions(&page, cx, Some("mock-op"), Some("mock-op"), Some(scenes::session("working")));
        assert_eq!(pane_key(&page, cx).as_deref(), Some("mock-op"));
    }

    #[gpui::test]
    fn no_state_of_the_status_card_opens_the_operators_session_as_a_job(cx: &mut TestAppContext) {
        let (page, cx) = open(cx);
        for scene in ["quiet", "watching", "stopped"] {
            page.update(cx, |page, cx| page.scene(scene, cx).expect("a scene"));
            redraw(cx);
        }
        page.update(cx, |page, cx| {
            page.session = None;
            cx.notify();
        });
        redraw(cx);
        page.read_with(cx, |page, _| assert_eq!(page.status(), super::super::status::Status::Starting));
        // The test window keeps every frame's labels: none of them drew the button.
        assert!(!drawn(cx, gpui::Role::Button, "See what it is doing"), "working, watching, stopped and starting draw no button that opens the session");
        assert!(drawn(cx, gpui::Role::Button, "Restart the Operator"), "stopped keeps its Restart");
    }

    #[gpui::test]
    fn while_restart_is_in_flight_the_page_never_reads_off(cx: &mut TestAppContext) {
        let (page, cx) = open(cx);
        page.update(cx, |page, cx| page.scene("stopped", cx).expect("a scene"));
        cx.run_until_parked();
        page.update(cx, |page, cx| {
            page.restart(cx);
            // Fleet's page, read between the two saves, says the switch is off.
            if let Some(read) = page.page.as_mut() {
                read.on = false;
            }
            assert!(page.restarting);
            assert!(!page.is_off(), "the Cockpit does not flash in between off and on");
            assert!(page.operator_pane(cx).is_some(), "the talk stays drawn through the restart");
        });
        cx.run_until_parked();
        page.read_with(cx, |page, _| assert!(!page.restarting && !page.is_off()));
    }

    #[gpui::test]
    fn a_plans_review_and_its_number_ask_for_the_review_panel_and_a_build_to_try_takes_no_key(cx: &mut TestAppContext) {
        let (page, cx) = open(cx);
        let asked = std::rc::Rc::new(RefCell::new(Vec::new()));
        let heard = asked.clone();
        let _hearing = cx.update(|_, cx| cx.subscribe(&page, move |_, event: &Opened, _| heard.borrow_mut().push(event.clone())));
        page.update(cx, |page, cx| page.scene("plan-comes", cx).expect("a scene"));
        cx.run_until_parked();
        let review = cx.update(|window, cx| cx.default_global::<crate::labels::LabelBook>().find(window.window_handle().window_id(), gpui::Role::Button, "Review").map(|drawn| drawn.bounds)).expect("Review is drawn");
        cx.simulate_click(review.center(), gpui::Modifiers::none());
        page.update(cx, |page, cx| page.digit(1, cx));
        cx.run_until_parked();
        let read = Some(("It keeps the chip's colour in one place and tests it on a stale branch.".into(), Some("Approve".into())));
        let plan = Opened::Review(ipc::ItemRef { session_id: SessionId::carried("mock-01"), item: "plan:2".into() }, read);
        assert_eq!(*asked.borrow(), [plan.clone(), plan], "the press and 1 each ask for the panel");
        page.read_with(cx, |page, _| assert!(page.pending.is_empty() && page.open_item().is_some_and(|turn| turn.id == "turn:50"), "nothing is answered: the plan stays in front"));
        page.update(cx, |page, cx| page.scene("build-comes", cx).expect("a scene"));
        cx.update(|window, cx| page.update(cx, |page, cx| page.answer(OperatorAnswer::Yes, window, cx)));
        page.update(cx, |page, cx| page.digit(1, cx));
        cx.run_until_parked();
        assert_eq!(asked.borrow().len(), 2, "a build to try asks for nothing");
        page.read_with(cx, |page, _| {
            assert!(page.pending.is_empty(), "nor is it answered: its answers are its own card's");
            assert_eq!(page.ready_in_front().map(|job| job.as_str().to_string()).as_deref(), Some("mock-02"));
        });
    }

    #[gpui::test]
    fn restart_switches_the_operator_off_and_on_and_the_card_reads_starting(cx: &mut TestAppContext) {
        let (page, cx) = open(cx);
        page.update(cx, |page, cx| page.scene("quiet", cx).expect("a scene"));
        page.update(cx, |page, cx| page.scene("stopped", cx).expect("a scene"));
        cx.run_until_parked();
        page.update(cx, |page, cx| page.restart(cx));
        assert!(page.read_with(cx, |page, _| page.restarting), "it reads Starting while the switch goes round");
        cx.run_until_parked();
        page.read_with(cx, |page, _| {
            assert!(!page.restarting && page.session.is_none());
            assert_eq!(page.status(), super::super::status::Status::Starting);
            assert!(page.page.as_ref().is_some_and(|page| page.on), "the Operator is on again");
            assert!(page.items().is_empty(), "the page is as quiet as it was");
        });
        assert!(drawn(cx, gpui::Role::Status, "Fleet is starting its session"));
        // A refused switch is said on the card, which keeps its Restart.
        page.update(cx, |page, cx| page.scene("stopped", cx).expect("a scene"));
        page.update(cx, |page, cx| {
            page.mock_fleet().expect("the walk's Fleet").refuse_switch = Some("Settings are locked".into());
            page.restart(cx);
        });
        cx.run_until_parked();
        assert!(drawn(cx, gpui::Role::Alert, "Not restarted: Settings are locked"));
        assert!(drawn(cx, gpui::Role::Button, "Restart the Operator"));
    }

    /// The walk's four cards with a form in front, picture first, with the takes card's options put in the other order, so a
    /// take's place names another option than its title does.
    fn forms_in_front(page: &Entity<OperatorPageView>, cx: &mut VisualTestContext) {
        page.update(cx, |page, cx| {
            page.scene("forms", cx).expect("a scene");
            let mock = page.mock_fleet().expect("the walk's Fleet");
            let takes = mock.page.turn.iter_mut().find(|turn| turn.id == "turn:61").expect("the takes card");
            takes.item.options.reverse();
            let reordered = mock.page.clone();
            page.set_page(reordered, cx);
        });
        redraw(cx);
    }

    #[gpui::test]
    fn a_card_whose_form_is_takes_draws_tiles_for_its_options_and_a_pick_answers_with_the_option_of_its_title(cx: &mut TestAppContext) {
        let (page, cx) = open(cx);
        forms_in_front(&page, cx);
        page.update(cx, |page, cx| page.bring("turn:61", cx));
        redraw(cx);
        let buttons = names(cx, gpui::Role::Button);
        assert!(["Pick Header, My pick", "Pick Tab bar", "Pick Both"].iter().all(|tile| buttons.iter().any(|one| one == tile)), "{buttons:?}");
        assert!(!buttons.iter().any(|one| one.starts_with("Header, ") || one.starts_with("Both, ")), "the tiles stand in the option rows' place: {buttons:?}");
        press_on(cx, gpui::Role::Button, "Pick Both");
        page.update(cx, |page, _| {
            let pressed = page.mock_fleet().expect("the walk's Fleet").pressed.clone();
            assert_eq!((pressed[0].id.as_str(), pressed[0].option.as_deref()), ("turn:61", Some("Both")), "Both is the first option now, and the third take");
        });
    }

    #[gpui::test]
    fn a_digit_on_a_card_whose_form_is_takes_picks_the_take_in_that_place(cx: &mut TestAppContext) {
        let (page, cx) = open(cx);
        forms_in_front(&page, cx);
        page.update(cx, |page, cx| {
            page.bring("turn:61", cx);
            page.digit(1, cx);
        });
        cx.run_until_parked();
        page.update(cx, |page, _| {
            let pressed = page.mock_fleet().expect("the walk's Fleet").pressed.clone();
            assert_eq!(pressed[0].option.as_deref(), Some("Header"), "1 is the first take, Header, wherever its option stands");
        });
    }

    #[gpui::test]
    fn a_card_whose_form_is_a_picture_draws_it_over_its_read_and_keeps_its_options(cx: &mut TestAppContext) {
        let (page, cx) = open(cx);
        forms_in_front(&page, cx);
        assert_eq!(front(&page, cx), "turn:60");
        assert!(drawn(cx, gpui::Role::Image, "Picture"));
        assert!(drawn(cx, gpui::Role::Paragraph, "To review sits in the header beside the Jobs list. One press opens it from any screen."));
        assert!(drawn(cx, gpui::Role::Button, "Ship it, Lands today"));
    }

    #[gpui::test]
    fn a_card_without_a_form_draws_its_read_and_option_rows_as_before(cx: &mut TestAppContext) {
        let (page, cx) = open(cx);
        redraw(cx);
        let turn = page.read_with(cx, |page, _| page.open_item().cloned().expect("a card in front"));
        assert!(face::form_of(&turn).is_none());
        let buttons = names(cx, gpui::Role::Button);
        for option in &turn.item.options {
            let cost = option.description.clone().filter(|said| !said.is_empty()).map(SharedString::from);
            let name = super::super::card::option_name(&option.label.clone().into(), cost.as_ref());
            assert!(buttons.contains(&name), "{name} is an option row: {buttons:?}");
        }
        assert!(!buttons.iter().any(|one| one.starts_with("Pick ")), "no tiles: {buttons:?}");
        assert!(names(cx, gpui::Role::Paragraph).is_empty(), "My read stands where it stood, not under a form");
        assert!(!drawn(cx, gpui::Role::Image, "Picture") && !drawn(cx, gpui::Role::Table, "Table"));
    }

    /// A press on a labelled element, found where it was drawn.
    fn press_on(cx: &mut VisualTestContext, role: gpui::Role, name: &str) {
        let at = cx.update(|window, cx| cx.default_global::<crate::labels::LabelBook>().find(window.window_handle().window_id(), role, name).map(|drawn| drawn.bounds)).unwrap_or_else(|| panic!("{name} is drawn"));
        cx.simulate_click(at.center(), gpui::Modifiers::none());
        cx.run_until_parked();
    }

    fn act(page: &Entity<OperatorPageView>, cx: &mut VisualTestContext, id: &'static str) {
        page.update_in(cx, |page, window, cx| page.on_act(&crate::keymap::Act { id, slot: 0, digit: None }, window, cx));
        cx.run_until_parked();
    }

    /// The Operator says more, until the talk overflows its room and the frame that measured it is drawn.
    fn talk_overflows(page: &Entity<OperatorPageView>, cx: &mut VisualTestContext) {
        page.update(cx, |page, cx| {
            for _ in 0..12 {
                page.scene("replies", cx).expect("the Operator replies");
            }
        });
        cx.run_until_parked();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
    }

    #[gpui::test]
    fn switched_off_its_card_stands_in_the_front_cards_place_and_switch_on_turns_it_on(cx: &mut TestAppContext) {
        let (page, cx) = open(cx);
        page.update(cx, |page, cx| page.scene("off", cx).expect("a scene"));
        cx.run_until_parked();
        page.read_with(cx, |page, _| assert_eq!(page.status(), super::super::status::Status::Off));
        assert!(drawn(cx, gpui::Role::Region, "The Operator is off"));
        assert!(drawn(cx, gpui::Role::Status, "Every Job asks you directly"));
        press_on(cx, gpui::Role::Button, "Switch the Operator on");
        page.read_with(cx, |page, _| {
            assert!(page.page.as_ref().is_some_and(|page| page.on), "the press switches it on");
            assert_ne!(page.status(), super::super::status::Status::Off);
        });
    }

    #[gpui::test]
    fn a_stopped_operator_comes_in_front_of_the_queued_card_and_the_cards_keys_wait(cx: &mut TestAppContext) {
        let (page, cx) = open(cx);
        page.update(cx, |page, cx| page.scene("stopped", cx).expect("a scene"));
        cx.run_until_parked();
        page.read_with(cx, |page, _| {
            assert_eq!(page.open_item().map(|turn| turn.id.as_str()), Some("turn:31"), "the card still waits");
            assert!(page.stopped_in_front());
        });
        assert!(drawn(cx, gpui::Role::Region, "The Operator stopped 25m ago"));
        assert!(drawn(cx, gpui::Role::Button, "Restart the Operator"));
        act(&page, cx, "call_yes");
        page.update(cx, |page, _| assert!(page.mock_fleet().expect("the walk's Fleet").pressed.is_empty(), "Y settles nothing while it is stopped"));
        // Restarted, the card is in front again and its keys act.
        page.update(cx, |page, cx| page.restart(cx));
        cx.run_until_parked();
        page.read_with(cx, |page, _| assert!(!page.stopped_in_front()));
    }

    #[gpui::test]
    fn the_card_folds_once_the_talk_overflows_and_a_press_opens_it_while_the_talk_grows(cx: &mut TestAppContext) {
        let (page, cx) = open(cx);
        page.read_with(cx, |page, _| assert!(!page.is_folded(), "with no talk the card is open"));
        talk_overflows(&page, cx);
        page.read_with(cx, |page, _| assert!(page.is_folded(), "a talk longer than its room folds the card"));
        assert!(drawn(cx, gpui::Role::Button, "Unfold Two Jobs are changing paging.rs"));
        press_on(cx, gpui::Role::Button, "Unfold Two Jobs are changing paging.rs");
        page.read_with(cx, |page, _| assert!(!page.is_folded(), "the press opens it"));
        page.update(cx, |page, cx| page.scene("replies", cx).expect("the Operator replies"));
        page.read_with(cx, |page, _| assert!(!page.is_folded(), "the talk grew, and the card stays open: only his own act folds it"));
    }

    #[gpui::test]
    fn a_card_opened_from_its_toast_stands_open_over_a_long_talk_until_he_snoozes_it(cx: &mut TestAppContext) {
        let (page, cx) = open(cx);
        talk_overflows(&page, cx);
        let came = page.read_with(cx, |page, _| page.waiting().first().map(|turn| turn.id.clone())).expect("a card waits behind the front");
        page.read_with(cx, |page, _| assert!(page.is_folded(), "the long talk folds the card in front"));
        page.update(cx, |page, cx| page.open_id(&came, cx));
        page.read_with(cx, |page, _| {
            assert_eq!(page.open_item().map(|turn| turn.id.clone()), Some(came.clone()), "the toast's card is in front");
            assert!(!page.is_folded(), "and open over the talk");
        });
        page.update(cx, |page, cx| page.scene("replies", cx).expect("the Operator replies"));
        cx.run_until_parked();
        page.read_with(cx, |page, _| assert!(!page.is_folded(), "the Operator talking leaves it open"));
        page.update(cx, |page, cx| page.later(None, cx));
        page.read_with(cx, |page, _| assert!(page.is_folded(), "snoozed, the next card folds again under the long talk"));
    }

    #[gpui::test]
    fn a_folded_card_says_its_own_ask_and_not_the_operators_last_act(cx: &mut TestAppContext) {
        let (page, cx) = open(cx);
        talk_overflows(&page, cx);
        let ask = page.read_with(cx, |page, _| page.open_item().and_then(face::ask_line)).expect("the card in front asks something");
        page.read_with(cx, |page, _| assert!(page.is_folded()));
        assert!(drawn(cx, gpui::Role::Status, &ask), "the folded line says {ask}");
        let last_act = cx.update(|window, cx| cx.default_global::<crate::labels::LabelBook>().drawn(window.window_handle().window_id()).iter().any(|one| one.name.starts_with("Last act")));
        assert!(!last_act, "the Operator's last act is not the card's line");
    }

    #[gpui::test]
    fn too_narrow_for_the_side_column_next_up_stands_under_the_card(cx: &mut TestAppContext) {
        let (_, cx) = pane_of(None, false, cx);
        cx.simulate_resize(gpui::size(gpui::px(640.), gpui::px(900.)));
        settle(cx);
        assert!(!side_drawn(cx), "a 640 window folds the side column away");
        let next_up = cx.update(|window, cx| cx.default_global::<crate::labels::LabelBook>().drawn(window.window_handle().window_id()).iter().any(|one| one.role == gpui::Role::Button && one.name.starts_with("Next up")));
        assert!(next_up, "Next up is drawn in the main column");
    }

    #[gpui::test]
    fn a_card_that_comes_while_the_card_is_folded_waits_in_the_strip_and_show_brings_it_unfolded(cx: &mut TestAppContext) {
        let (page, cx) = open(cx);
        page.update(cx, |page, cx| page.scene("quiet", cx).expect("a scene"));
        talk_overflows(&page, cx);
        page.update(cx, |page, cx| page.scene("front-arrives", cx).expect("a scene"));
        cx.run_until_parked();
        page.read_with(cx, |page, _| {
            assert_eq!(page.fresh, ["turn:41"], "the card waits in the strip");
            assert!(page.open_item().is_none(), "and does not take the front");
        });
        assert!(drawn(cx, gpui::Role::Region, "New card: Checkout's coupon fix has a walk for you"));
        assert!(drawn(cx, gpui::Role::Status, "A new card"));
        // ⌘Enter with nothing in the box is Show.
        act(&page, cx, "send_message");
        page.read_with(cx, |page, _| {
            assert_eq!(page.open_item().map(|turn| turn.id.as_str()), Some("turn:41"));
            assert!(page.fresh.is_empty() && !page.is_folded(), "it comes in front, open");
        });
    }

    #[gpui::test]
    fn a_card_that_comes_while_the_card_is_open_and_the_talk_idle_takes_the_front(cx: &mut TestAppContext) {
        let (page, cx) = open(cx);
        page.update(cx, |page, cx| page.scene("quiet", cx).expect("a scene"));
        cx.run_until_parked();
        page.update(cx, |page, cx| page.scene("front-arrives", cx).expect("a scene"));
        cx.run_until_parked();
        page.read_with(cx, |page, _| {
            assert!(page.fresh.is_empty(), "no strip");
            assert_eq!(page.open_item().map(|turn| turn.id.as_str()), Some("turn:41"));
        });
    }
    // -- the page in a pane that is part of a screen ---------------------------------------------

    /// A host screen's pane: the page in a box `pane` wide, in a window much wider than it.
    struct Pane {
        page: Entity<OperatorPageView>,
        /// Its width, or the window's own where None.
        pane: Option<f32>,
        _jobs: Entity<crate::jobs::JobsScreen>,
    }

    impl Render for Pane {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let pane = gpui::div().h_full().child(self.page.clone());
            let pane = match self.pane {
                Some(wide) => pane.w(gpui::px(wide)),
                None => pane.w_full(),
            };
            // The window's own root, as the app draws it: it clears the label book before each frame.
            crate::labels::label_root(gpui::div().size_full().flex().child(pane))
        }
    }

    fn pane_of(pane: Option<f32>, embedded: bool, cx: &mut TestAppContext) -> (Entity<OperatorPageView>, &mut VisualTestContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::look::init(cx);
            crate::keymap::install(&crate::keymap::Rebinding::default(), cx);
        });
        let (host, cx) = cx.add_window_view(|window, cx| {
            let page = cx.new(|cx| {
                let page = OperatorPageView::mock(window, cx);
                if embedded { page.embedded() } else { page }
            });
            Pane { page, pane, _jobs: jobs_beside(window, cx) }
        });
        let page = host.read_with(cx, |host, _| host.page.clone());
        cx.simulate_resize(gpui::size(gpui::px(1800.), gpui::px(900.)));
        settle(cx);
        (page, cx)
    }

    /// Draws until the page has measured its pane and drawn again for it.
    fn settle(cx: &mut VisualTestContext) {
        for _ in 0..3 {
            cx.run_until_parked();
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
    }

    fn bounds_named(cx: &mut VisualTestContext, role: gpui::Role, name: &str) -> Option<gpui::Bounds<gpui::Pixels>> {
        cx.update(|window, cx| cx.default_global::<crate::labels::LabelBook>().find(window.window_handle().window_id(), role, name).map(|drawn| drawn.bounds))
    }

    #[gpui::test]
    fn the_cards_he_picked_stand_in_their_own_working_group_apart_from_since_you_last_looked(cx: &mut TestAppContext) {
        let (_, cx) = pane_of(None, false, cx);
        let group = bounds_named(cx, gpui::Role::Region, "Working").expect("Working is drawn");
        let feed = bounds_named(cx, gpui::Role::Region, "Since you last looked").expect("the feed is drawn");
        let row = bounds_named(cx, gpui::Role::Button, "Retry it once, Retry the flaky login test or skip it").expect("the working row is drawn");
        assert!(row.top() >= group.top() && row.bottom() <= group.bottom(), "the row {row:?} is in Working {group:?}");
        assert!(row.bottom() <= feed.top(), "and not in Since you last looked {feed:?}");
    }

    fn side_drawn(cx: &mut VisualTestContext) -> bool {
        cx.update(|window, cx| cx.default_global::<crate::labels::LabelBook>().drawn(window.window_handle().window_id()).iter().any(|one| one.role == gpui::Role::Heading && one.name.starts_with("Since you last looked")))
    }

    #[gpui::test]
    fn a_pane_too_narrow_for_two_columns_folds_the_side_column(cx: &mut TestAppContext) {
        let (_, cx) = pane_of(None, false, cx);
        cx.simulate_resize(gpui::size(gpui::px(1400.), gpui::px(900.)));
        settle(cx);
        assert!(side_drawn(cx), "a roomy window keeps Next up and the feed beside the card");
        cx.simulate_resize(gpui::size(gpui::px(640.), gpui::px(900.)));
        settle(cx);
        assert!(!side_drawn(cx), "a 640 window folds the side column away");
        assert!(bounds_named(cx, gpui::Role::Heading, "Operator").is_some(), "the head stays");
    }

    #[gpui::test]
    fn widths_follow_the_panes_own_bounds_not_the_windows(cx: &mut TestAppContext) {
        // The window is 1800 wide; the pane is 640. The card's room, the side column and the box all go by the 640.
        let (page, cx) = pane_of(Some(640.), true, cx);
        let room = cx.update(|window, cx| page.read(cx).ready_room(window, &cx.look().clone()));
        assert!(room <= 640., "the Ready to try card has {room} points to draw in, in a 640 pane");
        let sent = bounds_named(cx, gpui::Role::Group, "Message box").expect("the box is drawn");
        assert!(sent.right() <= gpui::px(640.) && sent.left() >= gpui::px(0.), "the box {sent:?} stays inside the pane");
    }

    #[gpui::test]
    fn an_embedded_page_draws_the_header_row_and_one_column_centred_at_a_readable_width(cx: &mut TestAppContext) {
        let (page, cx) = pane_of(Some(1800.), true, cx);
        let (word, readable, edge) = cx.update(|_, cx| {
            let look = cx.look().clone();
            (page.read(cx).status().chip().0, f32::from(super::super::view::readable(&look)), f32::from(look.length(crate::look::token::SPACE_12) * 7.5 + look.length(crate::look::token::GAP_PANEL)))
        });
        for (role, name) in [(gpui::Role::Heading, "Operator"), (gpui::Role::Status, word)] {
            assert!(bounds_named(cx, role, name).is_some(), "the header row draws {name}");
        }
        let column = bounds_named(cx, gpui::Role::Group, "Message box").expect("the box is drawn");
        assert!(f32::from(column.size.width) <= readable, "the column is {:?} wide, over {readable}", column.size.width);
        // The main panel is the pane less the side column; the column stands in its middle.
        let middle = (1800. - edge) / 2.;
        assert!((f32::from(column.center().x) - middle).abs() < 2., "the column's middle {:?} is the main panel's {middle}", column.center().x);
    }

    #[gpui::test]
    fn the_standalone_page_keeps_drawing_its_column_as_wide_as_the_panel(cx: &mut TestAppContext) {
        let (_, cx) = pane_of(None, false, cx);
        let column = bounds_named(cx, gpui::Role::Group, "Message box").expect("the box is drawn");
        assert!(f32::from(column.size.width) > 1000., "unchanged: {:?} wide", column.size.width);
    }

    fn drawn_count(cx: &mut VisualTestContext, role: gpui::Role, name: &str) -> usize {
        cx.update(|window, cx| cx.default_global::<crate::labels::LabelBook>().drawn(window.window_handle().window_id()).iter().filter(|one| one.role == role && one.name == name).count())
    }

    /// The Working chips drawn above the Operator's thread, whose own Writing line says Working too.
    fn working_above_talk(cx: &mut VisualTestContext) -> usize {
        let talk = bounds_named(cx, gpui::Role::Log, "Talk with the Operator");
        cx.update(|window, cx| {
            let book = cx.default_global::<crate::labels::LabelBook>();
            book.drawn(window.window_handle().window_id()).iter().filter(|one| one.role == gpui::Role::Status && one.name == "Working" && talk.is_none_or(|talk| !talk.contains(&one.bounds.center()))).count()
        })
    }

    #[gpui::test]
    fn an_embedded_status_card_leaves_out_the_chip_and_the_line_the_header_row_already_says(cx: &mut TestAppContext) {
        let (page, cx) = pane_of(Some(1800.), true, cx);
        page.update(cx, |page, cx| page.scene("quiet", cx).expect("a scene"));
        settle(cx);
        assert!(bounds_named(cx, gpui::Role::Region, "Nothing needs you").is_some(), "the card stands");
        assert_eq!(working_above_talk(cx), 1, "the state chip is the header's alone");
        assert_eq!(drawn_count(cx, gpui::Role::Status, "Reading the live Jobs, for 7m"), 1, "and so is the status line");
        assert_eq!(drawn_count(cx, gpui::Role::Status, "Last act 1m ago: Fix desktop_unit after #412"), 1, "the last act stays in the card");
    }

    #[gpui::test]
    fn the_standalone_status_card_keeps_its_chip_and_its_line(cx: &mut TestAppContext) {
        let (page, cx) = pane_of(None, false, cx);
        page.update(cx, |page, cx| page.scene("quiet", cx).expect("a scene"));
        settle(cx);
        assert_eq!(working_above_talk(cx), 1);
        assert_eq!(drawn_count(cx, gpui::Role::Status, "Reading the live Jobs, for 7m"), 1);
    }
}
